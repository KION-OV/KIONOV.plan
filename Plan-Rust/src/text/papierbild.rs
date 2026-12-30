//! PLN-07 · Beschriftungen einer Planzeichnung in Papiermillimetern ordnen.
//! Grundriss, Schnitt, Ansicht und alle übrigen Quellen des Planbuchs laufen
//! durch [`ordnen`]. Auf dem Papier fehlt kein Text. Ausführungspläne nehmen
//! [`ordnen_ausfuehrung`]: Dort meiden Texte auch Linien, und was auf einer
//! Linie steht, bekommt einen hellen Grund.
use super::anordnung::{Feld, Linie, Raster, Regeln};
use super::schild::{self, Hand, Teil};
use crate::planblatt::{width, Drawing, Mark};
use eframe::egui::{vec2, Pos2, Rect};

const PAPIER: u32 = 0xffffff;
const LINIE: u32 = 0x536b79;
/// Kleiner Rand um jede Textzeile.
const LAUFWEITE: f32 = 1.02;
/// Ein Text darf bis zu 25 cm wandern. Vorher findet er in jedem Plan Platz.
const WEITE: f32 = 250.;
/// So weit rückt ein Text höchstens, um von einer Linie wegzukommen.
const UMKREIS: f32 = 12.;
/// Bis zu dieser Entfernung ist auf Ausführungsplänen ohne Hinweislinie klar,
/// wozu ein Text gehört.
const NAHE: f32 = 4.;
/// Gewicht einer Maßlinie. Andere Linien wiegen nach ihrer Strichstärke.
const MASSLINIE: f32 = 4.;
/// Der Grund mehrzeiliger Texte reicht so weit über jede Zeile hinaus.
const ZEILENLUFT: f32 = 0.6;

/// Feld einer Textzeile auf dem Papier.
pub(crate) fn feld(mitte: Pos2, t: &str, fs: f32, fett: bool, winkel: f32) -> Feld {
    Feld { mitte, halb: vec2(width(t, fs, fett) * 0.5 * LAUFWEITE, fs * 0.55), winkel }
}

fn hell(c: u32) -> bool {
    let [_, r, g, b] = c.to_be_bytes();
    r as u32 * 3 + g as u32 * 6 + b as u32 > 2200
}

fn teil(m: &Mark) -> Teil<'_> {
    match m {
        Mark::Text(p, t, fs, _, fett, w) => Teil::Text(feld(*p, t, *fs, *fett, *w), *fs, t),
        Mark::Path(pts, _, w) => {
            let r = || Rect::from_points(pts);
            if pts.len() >= 20 && pts[0].distance(pts[pts.len() - 1]) < 0.01 {
                Teil::Kreis(r().center(), r().width() * 0.5)
            } else if *w == 0. && (4..=5).contains(&pts.len()) {
                Teil::Grund(r())
            } else {
                Teil::Sonst
            }
        }
    }
}

/// Ordnet alle Texte an und zeichnet versetzte mit hellem Grund und
/// Hinweislinie zuletzt. Ein zweiter Aufruf ändert nichts mehr.
pub(crate) fn ordnen(d: &mut Drawing, hand: Option<&Hand>, grenze: Option<Rect>) {
    ordnen_mit(d, hand, grenze, false);
}
/// Wie [`ordnen`], die Texte meiden zusätzlich die Linien der Zeichnung.
pub(crate) fn ordnen_ausfuehrung(d: &mut Drawing, hand: Option<&Hand>) {
    ordnen_mit(d, hand, None, true);
}

/// 0,13 mm wiegen 0,3 und 0,5 mm wiegen 3,5. Dazwischen steigt es gleichmäßig.
fn gewicht(breite: f32) -> f32 {
    (0.3 + (breite - 0.13) * 3.2 / 0.37).clamp(0.3, 3.5)
}
/// Grund eines Texts, der gleich darauf folgt.
fn textgrund(marks: &[Mark], i: usize) -> bool {
    let Mark::Path(pts, PAPIER, 0.) = &marks[i] else { return false };
    let r = Rect::from_points(pts);
    marks[i + 1..].iter().take(3).any(|m| match m {
        Mark::Text(p, _, fs, ..) => r.contains(*p) && r.width().min(r.height()) < 8. * fs,
        Mark::Path(..) => false,
    })
}
/// Zwei Texte einer Zeile, etwa „LH“ und die Zahl dahinter. Sie bekommen einen
/// gemeinsamen Grund.
fn nebeneinander(a: &Feld, b: &Feld) -> bool {
    let u = eframe::egui::Vec2::angled(a.winkel);
    let d = b.mitte - a.mitte;
    let quer = (u.x * d.y - u.y * d.x).abs();
    (a.winkel - b.winkel).abs() < 1e-3 && quer < a.halb.y.max(b.halb.y) * 0.8 && d.dot(u).abs() - a.halb.x - b.halb.x < 3.
}
/// Teile der Strecke außerhalb eines Vielecks, als Anteile zwischen 0 und 1.
fn ausserhalb([a, b]: [Pos2; 2], ring: &[Pos2]) -> Vec<[f32; 2]> {
    let kreuz = |u: eframe::egui::Vec2, v: eframe::egui::Vec2| u.x * v.y - u.y * v.x;
    let d = b - a;
    let mut bei = vec![0., 1.];
    for i in 0..ring.len() {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        let e = q - p;
        let n = kreuz(d, e);
        if n.abs() > 1e-9 {
            let (t, s) = (kreuz(p - a, e) / n, kreuz(p - a, d) / n);
            if (0. ..=1.).contains(&s) && t > 0. && t < 1. {
                bei.push(t);
            }
        }
    }
    bei.sort_by(f32::total_cmp);
    let innen = |p: Pos2| {
        (0..ring.len()).fold(false, |drin, i| {
            let (u, v) = (ring[i], ring[(i + 1) % ring.len()]);
            drin != ((u.y > p.y) != (v.y > p.y) && p.x < (v.x - u.x) * (p.y - u.y) / (v.y - u.y) + u.x)
        })
    };
    bei.windows(2).map(|w| [w[0], w[1]]).filter(|[s, t]| t - s > 1e-5 && !innen(a + d * ((s + t) * 0.5))).collect()
}
/// Alle Linien, die am Ende zu sehen sind. Spätere Flächen verdecken frühere
/// Linien. Den Grund unter einem Text zählt das nicht mit, denn er wandert.
/// Zeichen, die zu einem Text gehören und mit ihm wandern, bleiben außen vor.
fn sichtbare(d: &Drawing, eigene: &[bool]) -> Vec<Linie> {
    let mut out: Vec<Linie> = d.masslinien.iter().map(|s| Linie { strecke: *s, gewicht: MASSLINIE }).collect();
    let flaechen: Vec<(usize, Rect, &[Pos2])> = (0..d.marks.len())
        .filter_map(|i| match &d.marks[i] {
            Mark::Path(pts, _, 0.) if pts.len() > 2 && !textgrund(&d.marks, i) => Some((i, Rect::from_points(pts), pts.as_slice())),
            _ => None,
        })
        .collect();
    let rahmen = d.bounds();
    if !rahmen.is_finite() {
        return out;
    }
    let mut raster = Raster::neu(rahmen, 10.);
    for (k, (_, r, _)) in flaechen.iter().enumerate() {
        raster.eintragen(*r, k as u32);
    }
    for (i, m) in d.marks.iter().enumerate() {
        let Mark::Path(pts, c, w) = m else { continue };
        if eigene[i] || *c == PAPIER || (*w == 0. && hell(*c)) {
            continue;
        }
        for s in pts.windows(2) {
            let r = Rect::from_two_pos(s[0], s[1]);
            let mut darueber = Vec::new();
            raster.suchen(r, |k| {
                let (nr, f, _) = &flaechen[k as usize];
                if *nr > i && f.intersects(r) {
                    darueber.push(k);
                }
                false
            });
            darueber.sort_unstable();
            darueber.dedup();
            let mut teile = vec![[s[0], s[1]]];
            for k in darueber {
                let ring = flaechen[k as usize].2;
                teile = teile
                    .into_iter()
                    .flat_map(|t| ausserhalb(t, ring).into_iter().map(move |[u, v]| [t[0] + (t[1] - t[0]) * u, t[0] + (t[1] - t[0]) * v]))
                    .collect();
            }
            out.extend(teile.into_iter().map(|strecke| Linie { strecke, gewicht: gewicht(*w) }));
        }
    }
    out
}

fn ordnen_mit(d: &mut Drawing, hand: Option<&Hand>, grenze: Option<Rect>, meiden: bool) {
    if std::mem::replace(&mut d.geordnet, true) {
        return;
    }
    let namen = std::mem::take(&mut d.namen);
    // Zeichen eines benannten Texts, etwa die Dreiecke im Raumstempel.
    let mut eigene = vec![false; d.marks.len()];
    for n in namen.iter().filter(|n| meiden && !n.fest) {
        for (e, m) in eigene.iter_mut().zip(&d.marks).take(n.bis).skip(n.von) {
            *e |= matches!(m, Mark::Path(..));
        }
    }
    let sperren = d.sperren.iter().map(|r| Teil::Sperre(*r));
    let teile: Vec<Teil> = d.marks.iter().map(teil).chain(sperren).collect();
    let regeln = Regeln {
        spalt: 0.3,
        weite: WEITE,
        linie_ab: if meiden { NAHE } else { 1.6 },
        grenze,
        rand: Some(d.bounds()).filter(|r| r.is_finite()),
        hand_halten: true,
        meiden: meiden.then_some(UMKREIS),
    };
    let bild: &Drawing = d;
    let marks = &bild.marks;
    let linien = || {
        if meiden {
            return sichtbare(bild, &eigene);
        }
        let mut v = Vec::new();
        for m in marks {
            if let Mark::Path(pts, c, w) = m {
                if *c != PAPIER && (*w > 0. || !hell(*c)) {
                    v.extend(pts.windows(2).map(|s| Linie::from([s[0], s[1]])));
                }
            }
        }
        v
    };
    let schild::Ordnung { bloecke, plaetze, schilder } = schild::ordnen(&teile, &namen, hand, &regeln, None, linien);
    let mut weg = vec![false; d.marks.len()];
    let (mut striche, mut gruende, mut oben) = (Vec::new(), Vec::new(), Vec::new());
    for (b, p) in bloecke.iter().zip(&plaetze) {
        if !p.versetzt && !p.grund {
            continue;
        }
        let um = p.mitte - b.feld.mitte;
        weg.iter_mut().take(b.faden.end).skip(b.faden.start).for_each(|w| *w = true);
        for s in &p.linie {
            striche.push(Mark::Path(s.to_vec(), LINIE, 0.13));
        }
        if let Some([_, ziel]) = p.linie.last() {
            let n = 20;
            let kreis = (0..=n).map(|i| *ziel + eframe::egui::Vec2::angled(std::f32::consts::TAU * i as f32 / n as f32) * 0.3);
            striche.push(Mark::Path(kreis.collect(), LINIE, 0.));
        }
        // Auf Ausführungsplänen liegt der Grund zeilenweise unter allen Texten.
        // So verdeckt kein Grund einen Nachbarn.
        if meiden && p.grund && !b.grund {
            // Zwischen zwei Zeilen scheint keine Linie durch.
            let mehrzeilig = b.zeilen.len() > 1 && b.feld.halb.y > 2.3;
            let mut zeilen: Vec<Feld> = Vec::new();
            for &i in &b.teile {
                if let Mark::Text(q, t, fs, _, fett, w) = &d.marks[i] {
                    let f = feld(*q + um, t, *fs, *fett, *w);
                    match zeilen.last_mut() {
                        Some(z) if nebeneinander(z, &f) => *z = schild::vereint(z, &f),
                        _ => zeilen.push(f),
                    }
                }
            }
            for mut f in zeilen {
                f.halb += vec2(0.2, if mehrzeilig { ZEILENLUFT } else { -0.1 * f.halb.y });
                gruende.push(Mark::Path(f.ecken().to_vec(), PAPIER, 0.));
            }
        } else if p.grund && !b.grund {
            let f = Feld { mitte: p.mitte, ..b.feld };
            oben.push(Mark::Path(f.ecken().to_vec(), PAPIER, 0.));
        }
        // Dreiecke und andere Zeichen im selben Namen wandern mit.
        let zeichen = b.name.map_or(0..0, |n| namen[n].von..namen[n].bis.min(d.marks.len()));
        let zeichen: Vec<usize> = zeichen.filter(|i| eigene[*i] && !b.teile.contains(i)).collect();
        for &i in zeichen.iter().chain(&b.teile) {
            weg[i] = true;
            let mut m = d.marks[i].clone();
            match &mut m {
                Mark::Path(pts, ..) => pts.iter_mut().for_each(|q| *q += um),
                Mark::Text(q, ..) => *q += um,
            }
            if meiden && matches!(m, Mark::Path(_, PAPIER, _)) {
                gruende.push(m);
            } else {
                oben.push(m);
            }
        }
    }
    drop((bloecke, teile));
    d.schilder = schilder;
    let mut i = 0;
    d.marks.retain(|_| {
        i += 1;
        !weg[i - 1]
    });
    d.marks.append(&mut striche);
    d.marks.append(&mut gruende);
    d.marks.append(&mut oben);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    /// Zeichen 11 × 11 mm über einem Text von 2,5 mm. Halbe Texthöhe 2,5 ×
    /// 0,55 = 1,375. Nötig sind 5,5 + 1,375 + 0,3 = 7,175 mm. Die Ringe liegen
    /// bei 0,7 × 1,375 = 0,9625 mm, der achte bei 7,7 mm reicht als erster.
    #[test]
    fn text_macht_platz_fuer_ein_verweiszeichen() {
        let mut d = Drawing::default();
        d.marks.push(Mark::Text(pos2(0., 0.), "12,40".into(), 2.5, 0, false, 0.));
        d.freihalten(Rect::from_center_size(pos2(0., 0.), vec2(11., 11.)));
        ordnen(&mut d, None, None);
        // Die Sperre selbst ist keine Beschriftung.
        assert_eq!(d.schilder.len(), 1);
        let ort = d.schilder[0].feld.mitte;
        assert!(d.schilder[0].frei && ort.distance(pos2(0., -7.7)) < 0.01, "{ort:?}");
    }
}
