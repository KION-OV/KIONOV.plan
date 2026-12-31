//! Türorte an echten Wandabschnitten zwischen zwei Räumen ermitteln.
//! Am T-Anschluss bleibt die Tür einschließlich seitlicher Luft frei.
use super::*;
mod freiraum;
use crate::entwurf::{skizze::zugang, varianten::near_edge};
use freiraum::Feld;

struct Abschnitt {
    wand: usize,
    id: u32,
    mitte: f64,
    pixel: f64,
    laenge: f64,
    seitlich: f64,
    feld: Feld,
    raeume: [usize; 2],
}

/// Kontrolle der bereits gesetzten Flügel in den Varianten mit Diele.
pub(super) fn frei(d: &Doc) -> bool {
    let mut belegt = Vec::<Feld>::new();
    for t in d.items.iter().filter(|o| o.kind == Kind::Door) {
        let f = Feld::bestand(t);
        if !f.frei(d, t.host) || belegt.iter().any(|&a| !f.getrennt(a)) {
            return false;
        }
        belegt.push(f);
    }
    true
}

mod ergaenzen;

enum Aufgabe<'a> {
    Aufteilen,
    Ergaenzen(&'a Doc),
}
struct Auswahl {
    optionen: Vec<Abschnitt>,
    eingang: Vec<usize>,
    belegt: Vec<Feld>,
}

/// Im Vorschaufenster enthält das Geschoss auch Bauteile aus dem Bestand.
/// Nur neu gezeichnete Innenwände dürfen eine zusätzliche Tür erhalten.
fn orte(
    s: &Sketch,
    v: &Vorlage,
    d: &Doc,
    r: &[crate::raeume::Raum],
    breite: f64,
    aufgabe: Aufgabe<'_>,
) -> R<Auswahl> {
    let n = s.lines.ring.len();
    let mut optionen = Vec::new();
    let room = |p: Pt| {
        r.iter()
            .enumerate()
            .filter(|(_, r)| near_edge(p, &r.achsen))
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    };
    let mut eingang = Vec::new();
    let mut belegt = Vec::<Feld>::new();
    for t in d.items.iter().filter(|w| w.kind == Kind::Door) {
        let feld = Feld::bestand(t);
        if matches!(aufgabe, Aufgabe::Aufteilen) && !feld.frei(d, t.host) {
            return Err("Eine Wand liegt vor der vorhandenen Tür.".into());
        }
        belegt.push(feld);
        let seiten = room((t.a + t.b) * 0.5);
        if let [nr] = seiten.as_slice() {
            eingang.push(*nr);
        }
    }
    for (j, &paar) in s.lines.inside.iter().enumerate() {
        let [a, b] = paar.map(|p| v.world(p));
        let laenge = a.dist(b);
        if laenge < breite {
            continue;
        }
        let host = n + j;
        let id = match aufgabe {
            Aufgabe::Aufteilen => host as u32 + 1,
            Aufgabe::Ergaenzen(alt) => {
                let mut passende = d
                    .items
                    .iter()
                    .filter(|w| w.kind == Kind::Wall && w.a.dist(a) < 1e-6 && w.b.dist(b) < 1e-6);
                let Some(w) = passende.next() else { continue };
                if passende.next().is_some() || alt.items.iter().any(|o| o.id == w.id) {
                    continue;
                }
                w.id
            }
        };
        let mut trennung = vec![0., 1.];
        for &p in s.lines.inside.iter().flatten() {
            let q = v.world(p);
            if quelle::distance(q, a, b) < 1e-5 {
                trennung.push(a.dist(q) / laenge);
            }
        }
        trennung.sort_by(f64::total_cmp);
        trennung.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
        for grenzen in trennung.windows(2) {
            let platz = (grenzen[1] - grenzen[0]) * laenge;
            if platz < breite + s.widths[1] + 0.12 {
                continue;
            }
            // Zunächst den Mittelpunkt, dann seitliche Lagen bis zur
            // letzten freien Position testen. Die übrigen Wände können
            // vor einer Laibung näher als eine Flügelbreite liegen.
            let halb = (b - a) * (breite * 0.5 / laenge);
            let mitte = (grenzen[1] + grenzen[0]) * 0.5;
            let platz_frei = (platz - breite - s.widths[1] - 0.12) * 0.5;
            let schritte = (platz_frei / 0.12).ceil().clamp(1., 16.) as i32;
            for nr in 0..=2 * schritte {
                let faktor = if nr % 2 == 0 { nr / 2 } else { -(nr + 1) / 2 };
                let seitlich = platz_frei * faktor as f64 / schritte as f64;
                let stelle = mitte + seitlich / laenge;
                let p = a + (b - a) * stelle;
                let randfrei = [p - halb, p + halb].into_iter().all(|q| {
                    d.items
                        .iter()
                        .filter(|o| o.kind == Kind::Wall && o.id != id)
                        .all(|o| quelle::distance(q, o.a, o.b) >= o.thick * 0.5 + 0.06 - 1e-7)
                });
                let feld = Feld::beide(p, halb);
                if !randfrei || !feld.frei(d, id) || !belegt.iter().all(|&q| feld.getrennt(q)) {
                    continue;
                }
                let seiten = room(p);
                let &[l, r] = seiten.as_slice() else { continue };
                optionen.push(Abschnitt {
                    wand: host,
                    id,
                    mitte: stelle,
                    pixel: breite / s.wandmass(paar)?,
                    laenge: platz,
                    seitlich: seitlich.abs(),
                    feld,
                    raeume: [l, r],
                });
            }
        }
    }
    Ok(Auswahl {
        optionen,
        eingang,
        belegt,
    })
}

pub(super) fn verbinden(
    s: &mut Sketch,
    v: &Vorlage,
    d: &Doc,
    r: &[crate::raeume::Raum],
    kosten: &[f64],
    breite: f64,
) -> R<f64> {
    let Auswahl {
        optionen,
        eingang,
        mut belegt,
    } = orte(s, v, d, r, breite, Aufgabe::Aufteilen)?;
    // Einen Weg vom Zugang aufbauen. Wohnräume sind als Verteiler günstiger
    // als Schlafräume oder Bäder. Ohne Außentür bleibt die Zugangsfrage offen.
    let wurzel = eingang
        .iter()
        .copied()
        .min_by(|&a, &b| kosten[a].total_cmp(&kosten[b]))
        .or_else(|| (0..r.len()).min_by(|&a, &b| kosten[a].total_cmp(&kosten[b])))
        .ok_or("Kein erreichbarer Raum.")?;
    if kosten[wurzel] >= ENDPUNKT && r.len() > 1 {
        return Err("Angrenzenden Raum am Eingang prüfen.".into());
    }
    let mut offen = vec![false; r.len()];
    offen[wurzel] = true;
    let mut wert = if eingang.is_empty() {
        0.
    } else {
        kosten[wurzel]
    };
    for _ in 1..r.len() {
        let (kostenpunkt, zugang, neuer) = optionen
            .iter()
            .filter_map(|z| {
                let [a, b] = z.raeume;
                if offen[a] == offen[b] || !belegt.iter().all(|&f| z.feld.getrennt(f)) {
                    return None;
                }
                let (alt, neu) = if offen[a] { (a, b) } else { (b, a) };
                if kosten[alt] >= ENDPUNKT {
                    return None;
                }
                Some((
                    kosten[alt] + 0.001 / z.laenge + 0.00005 * z.seitlich,
                    z,
                    neu,
                ))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .ok_or("Keine freie Tür zwischen den Räumen.")?;
        s.lines
            .cuts
            .push((zugang.wand, zugang.mitte, zugang.pixel, false));
        belegt.push(zugang.feld);
        offen[neuer] = true;
        wert += kostenpunkt;
    }
    let (mit_tueren, raeume) = s.grundriss(v)?;
    let wege = zugang::verbindungen(&mit_tueren, &raeume);
    if raeume.len() != r.len()
        || wege.contains(&zugang::Verbindung::KeineTuer)
        || !eingang.is_empty() && wege.iter().any(|w| *w != zugang::Verbindung::Zugang)
    {
        return Err("Raumverbindung nicht eindeutig.".into());
    }
    Ok(wert)
}
