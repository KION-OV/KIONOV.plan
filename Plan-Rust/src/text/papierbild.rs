//! PLN-07 · Beschriftungen einer Planzeichnung in Papiermillimetern ordnen.
//! Grundriss, Schnitt, Ansicht und alle übrigen Quellen des Planbuchs laufen
//! durch [`ordnen`]. Auf dem Papier fehlt kein Text.
use super::anordnung::{Feld, Regeln};
use super::schild::{self, Hand, Teil};
use crate::planblatt::{width, Drawing, Mark};
use eframe::egui::{vec2, Pos2, Rect};

const PAPIER: u32 = 0xffffff;
const LINIE: u32 = 0x536b79;
/// Inter im PDF läuft bis 9 % breiter als die Helvetica-Tabelle.
const LAUFWEITE: f32 = 1.1;
/// Ein Text darf bis zu 25 cm wandern. Vorher findet er in jedem Plan Platz.
const WEITE: f32 = 250.;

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
    if std::mem::replace(&mut d.geordnet, true) {
        return;
    }
    let namen = std::mem::take(&mut d.namen);
    let sperren = d.sperren.iter().map(|r| Teil::Sperre(*r));
    let teile: Vec<Teil> = d.marks.iter().map(teil).chain(sperren).collect();
    let regeln = Regeln {
        spalt: 0.3,
        weite: WEITE,
        linie_ab: 1.6,
        grenze,
        rand: Some(d.bounds()).filter(|r| r.is_finite()),
        hand_halten: true,
    };
    let marks = &d.marks;
    let linien = || {
        let mut v = Vec::new();
        for m in marks {
            if let Mark::Path(pts, c, w) = m {
                if *c != PAPIER && (*w > 0. || !hell(*c)) {
                    v.extend(pts.windows(2).map(|s| [s[0], s[1]]));
                }
            }
        }
        v
    };
    let schild::Ordnung { bloecke, plaetze, schilder } = schild::ordnen(&teile, &namen, hand, &regeln, None, linien);
    let mut weg = vec![false; d.marks.len()];
    let (mut striche, mut oben) = (Vec::new(), Vec::new());
    for (b, p) in bloecke.iter().zip(&plaetze) {
        if !p.versetzt {
            continue;
        }
        let um = p.mitte - b.feld.mitte;
        if let Some(w) = b.faden.and_then(|i| weg.get_mut(i)) {
            *w = true;
        }
        for s in &p.linie {
            striche.push(Mark::Path(s.to_vec(), LINIE, 0.13));
        }
        if let Some([_, ziel]) = p.linie.last() {
            let n = 20;
            let kreis = (0..=n).map(|i| *ziel + eframe::egui::Vec2::angled(std::f32::consts::TAU * i as f32 / n as f32) * 0.3);
            striche.push(Mark::Path(kreis.collect(), LINIE, 0.));
        }
        if p.grund && !b.grund {
            let f = Feld { mitte: p.mitte, ..b.feld };
            oben.push(Mark::Path(f.ecken().to_vec(), PAPIER, 0.));
        }
        for &i in &b.teile {
            weg[i] = true;
            let mut m = d.marks[i].clone();
            match &mut m {
                Mark::Path(pts, ..) => pts.iter_mut().for_each(|q| *q += um),
                Mark::Text(q, ..) => *q += um,
            }
            oben.push(m);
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
