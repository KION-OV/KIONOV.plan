//! Abbild für den Probelauf. STR-13 und der historische STRUCT-Import behalten
//! ihre bisherigen internen Teilnummern.
use super::{annahmen::im_ring, *};
use tragwerk::lauf::flaechen::{Eingabe, Funktion};

pub(super) fn lesen(doc: &Doc, book: &Book, a: &Annahmen, stop: &AtomicBool) -> R<Gebaeude> {
    mit_nummer(doc, book, a, 0, stop)
}

pub(super) fn mit_nummer(
    doc: &Doc,
    book: &Book,
    a: &Annahmen,
    nummer: u64,
    stop: &AtomicBool,
) -> R<Gebaeude> {
    let mut b = book.clone();
    b.tragannahmen = None;
    let mut bild = crate::modellkern::tragwerksabbild(doc, &b)?;
    bild.nummer = nummer;
    let mut p = Gebaeude::lesen(&bild, stop)?;
    super::fundament::lesen(&mut p, doc, book)?;
    // Objektkennung und geometrische Seite statt der Importreihenfolge.
    let mut keys = std::collections::BTreeSet::new();
    for t in &mut p.teile {
        if t.frei() {
            let r = &t.fach.kontur;
            if t.art == "Dachfläche" && t.token.matches('/').count() > 1 {
                let body = t.token.rsplit_once('/').unwrap().0;
                let k = book
                    .volumes
                    .bodies
                    .iter()
                    .find(|k| body == format!("koerper/{}", k.id))
                    .ok_or("Dachbezug fehlt.")?;
                let (s, c) = k.angle.to_radians().sin_cos();
                let (lo, hi) = k
                    .ring
                    .iter()
                    .map(|q| c * q.y - s * q.x)
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                        (a.min(v), b.max(v))
                    });
                let first = (lo + (hi - lo) * k.ridge) * p.klimaeinheit;
                let seite = if r.iter().any(|q| c * q[1] - s * q[0] > first + 1e-7) {
                    "plus"
                } else {
                    "minus"
                };
                t.token = format!("{body}/first-{seite}");
            } else if t.art == "Kellerwand" {
                t.token = format!(
                    "{}/wand/{}",
                    t.kennung(),
                    crate::rechnung::pruefsumme(&[t.a, t.b])
                );
            }
        }
        if !keys.insert(t.token.clone()) {
            return Err(format!(
                "{} · Teilflächen nicht eindeutig. Baukörper teilen.",
                t.token
            ));
        }
    }
    for v in crate::tragangaben::bauteile(doc, book) {
        let Some(stab) = v.stab else { continue };
        if p.index(&v.key).is_some() {
            continue;
        }
        let z = p.geschosse.get(v.ebene).ok_or("Dachgeschoss fehlt.")?.ffb;
        let [von, bis] = [stab.von, stab.bis].map(|mut q| {
            q[2] += z;
            q
        });
        let [breite, hoehe] = a
            .staebe
            .get(&v.key)
            .map(|d| d.dachquerschnitt)
            .unwrap_or_default();
        let beleg = book
            .tragangaben
            .zu(&v.key)
            .map(|a| (a.tragend, a.quelle.clone(), a.stand.clone()));
        p.dachstab(v.key, v.titel, v.ebene, [von, bis], breite, hoehe, beleg)?;
    }
    Ok(p)
}

/// Nur für den expliziten synthetischen Prüfauftrag. Es gibt keine automatische
/// Tragentscheidung für einen neuen Baukörper.
pub(super) fn probe(p: &Gebaeude, historisch: bool) -> Annahmen {
    let mut a = Annahmen::basiswerte();
    for t in p.teile.iter().filter(|t| t.frei()) {
        let mut d = Eingabe {
            quelle: a.quelle.clone(),
            material: a.material.clone(),
            e_gpa: a.e_modul,
            nu: a.querdehnzahl,
            wichte: a.wichte,
            richtung: [0., 0., -1.],
            ..Default::default()
        };
        if historisch {
            d.funktion = Funktion::Ausschluss;
            d.quelle = "Historischer STRUCT-Vergleich ohne freie Baukörper.".into();
        } else if t.hoehe == 0. {
            let z = t
                .fach
                .kontur
                .iter()
                .map(|q| q[2])
                .fold(f64::INFINITY, f64::min);
            if let Some(ziel) = p
                .teile
                .iter()
                .filter(|q| {
                    matches!(q.art.as_str(), "Gründung" | "Decke" | "Dach")
                        && !q.fach.kontur.is_empty()
                })
                .min_by(|a, b| {
                    (a.fach.kontur[0][2] - z)
                        .abs()
                        .total_cmp(&(b.fach.kontur[0][2] - z).abs())
                })
            {
                d.ziel = ziel.token.clone();
                d.funktion = Funktion::Schale;
                if t.art == "Dachfläche" {
                    // Die Dachauflast liegt schon auf der oberen Geschossplatte.
                    // Die geneigten Flächen bringen hier nur ihr Eigengewicht.
                    d.quelle.push_str(
                        " Dachauflast bereits auf der Dachplatte. Hier nur Eigengewicht.",
                    );
                    d.arme = ziel
                        .fach
                        .kontur
                        .iter()
                        .filter(|&&q| im_ring(&t.fach.kontur, q))
                        .map(|q| [q[0], q[1]])
                        .collect();
                    if d.arme.is_empty()
                        && !t.fach.kontur.iter().any(|&q| im_ring(&ziel.fach.kontur, q))
                    {
                        // Synthetischer Anschluss des frei auskragenden
                        // Dachs an eine durchlaufende waagrechte Wandkante.
                        if let Some((w, linie)) = p
                            .teile
                            .iter()
                            .filter(|w| {
                                w.art == "Wand"
                                    && w.geschoss == t.geschoss
                                    && w.dicke >= a.trennwand_unter
                            })
                            .filter_map(|w| {
                                let xy = [w.a, w.b].map(|q| [q.x, q.y]);
                                let [x, y] = xy;
                                if xy
                                    .iter()
                                    .any(|&[a, b]| !im_ring(&t.fach.kontur, [a, b, 0.]))
                                {
                                    return None;
                                }
                                let z = |v| {
                                    tragwerk::lauf::flaechen::projektion(&t.fach.kontur, v)
                                        .map(|p| p[2])
                                };
                                ((z(x)? - z(y)?).abs() < 1e-8).then_some((w, xy))
                            })
                            .max_by(|a, b| a.0.laenge().total_cmp(&b.0.laenge()))
                        {
                            d.verbund.push(linie);
                            d.ziel = w.token.clone();
                            d.g = a.dach;
                            d.quelle="Synthetische Prüfannahme · Dach als Kragplatte am starren Wandkopf. Auflast je m² geneigter Fläche, da hier keine Geschossplatte angesetzt ist. Anschluss und Lasten gesondert klären.".into();
                        }
                    }
                } else {
                    d.versatz_z = ziel.fach.kontur[0][2] - z;
                    if p.geschosse
                        .get(t.geschoss)
                        .is_some_and(|g| g.platte == ziel.token)
                    {
                        d.bettung = a.bettung;
                        d.g = a.aufbau;
                        d.q = a.nutzlast;
                    } else {
                        d.g = a.dach;
                    }
                }
            }
        }
        a.flaechen.insert(t.token.clone(), d);
    }
    if !historisch {
        super::fundament::probe(p, &mut a);
    }
    a
}
