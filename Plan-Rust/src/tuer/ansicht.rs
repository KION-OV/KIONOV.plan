//! Darstellung der Türarten aus BIM-39: Symbol im Grundriss, Linien in der
//! Ansicht und Körper für 3D, Schnitt und IFC. Alle Körper kommen aus
//! [`teile`], damit jede Ausgabe dieselben Maße zeigt.
use super::pruefung::einlauf;
use super::tor;
use crate::kern::{Item, Pt};
use crate::oeffnung::{Ausstattung, Fluegelart, Lage, Masse, Seite};
use eframe::egui::{vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};

/// Quader in Ansichtskoordinaten der Öffnung: `x` ab ihrer Mitte nach rechts
/// von innen gesehen, `t` ab der Wandachse zur Laufseite, `z` über OK FFB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Teil {
    pub x: [f64; 2],
    pub t: [f64; 2],
    pub z: [f64; 2],
    pub rgb: [u8; 3],
}

const SCHIENE: [u8; 3] = [150, 155, 160];
const KASTEN: [u8; 3] = [205, 209, 212];
/// Profilmaß der gezeichneten Laufschienen. Nur Darstellung.
const PROFIL: f64 = 0.05;

/// Schienen, Welle oder Rollkasten eines Tors. Leer ohne Raumbedarf: Dann ist
/// kein Maß bekannt, das sich zeichnen ließe.
pub(crate) fn teile(item: &Item, a: &Ausstattung, dicke: f64) -> Vec<Teil> {
    let (Some(art), Some(r)) = (tor(a), &a.tuer.raumbedarf) else { return vec![] };
    let b = item.a.dist(item.b) / 2.;
    let h = dicke / 2.;
    let sturz = item.sill + item.height;
    let tiefe = einlauf(art, item, r);
    let breit = PROFIL.min(r.seite);
    let mut out = Vec::new();
    let mut dazu = |x: [f64; 2], t: [f64; 2], z: [f64; 2], rgb| {
        if x[1] - x[0] > 1e-6 && t[1] - t[0] > 1e-6 && z[1] - z[0] > 1e-6 {
            out.push(Teil { x, t, z, rgb });
        }
    };
    let seiten = [[-b - breit, -b], [b, b + breit]];
    for x in seiten {
        dazu(x, [h, h + PROFIL], [item.sill, sturz], SCHIENE);
    }
    if art == Fluegelart::Roll {
        dazu([-b - r.seite, b + r.seite], [h, h + tiefe], [sturz, sturz + r.sturz], KASTEN);
        return out;
    }
    let hoch = PROFIL.min(r.sturz);
    for x in seiten {
        dazu(x, [h, h + tiefe], [sturz, sturz + hoch], SCHIENE);
    }
    if art == Fluegelart::Sektional {
        // Federwelle am oberen Ende des Sturzraums.
        let z = (sturz + r.sturz - 0.1).max(sturz + hoch);
        dazu([-b, b], [h + 0.01, h + 0.11], [z, sturz + r.sturz], KASTEN);
    }
    out
}

/// Ein Quader als Ecke, Maße und Farbe.
type Quader = ([f64; 3], [f64; 3], u32);

/// Dieselben Teile in Koordinaten der Wand für den IFC-Export: x entlang der
/// Wand ab Türmitte, y quer dazu wie im gespiegelten Export, z ab Türunterkante.
pub(crate) fn wandteile(book: &crate::detail::Book, wand: &Item, item: &Item) -> Vec<Quader> {
    let Some(a) = book.oeffnungen.zu(item.id) else { return vec![] };
    let lage = Lage::neu(item, wand, a.aussen);
    let auf = if crate::oeffnung::anschlag(item, wand, a).1 == crate::oeffnung::Richtung::Aussen { 1. } else { -1. };
    let u = (wand.b - wand.a) * (1. / wand.a.dist(wand.b).max(1e-12));
    let lokal = |x: f64, t: f64| {
        let d = lage.punkt(x, auf * t) - lage.mitte;
        [d.x * u.x + d.y * u.y, d.x * u.y - d.y * u.x]
    };
    teile(item, a, wand.thick)
        .into_iter()
        .map(|t| {
            let (p, q) = (lokal(t.x[0], t.t[0]), lokal(t.x[1], t.t[1]));
            (
                [p[0].min(q[0]), p[1].min(q[1]), t.z[0] - item.sill],
                [(p[0] - q[0]).abs(), (p[1] - q[1]).abs(), t.z[1] - t.z[0]],
                u32::from_be_bytes([0, t.rgb[0], t.rgb[1], t.rgb[2]]),
            )
        })
        .collect()
}

/// Grenzen der Sektionen eines Tors zwischen `unten` und `oben`. Nur Teilung
/// der Darstellung in etwa 50 cm hohe Felder.
fn fugen(art: Fluegelart, [unten, oben]: [f64; 2]) -> Vec<f64> {
    let schritt = match art {
        Fluegelart::Sektional => 0.5,
        Fluegelart::Roll => 0.1,
        _ => return vec![],
    };
    let n = ((oben - unten) / schritt).round().max(1.) as usize;
    (1..n).map(|k| unten + (oben - unten) * k as f64 / n as f64).collect()
}

/// Sichtbare Fugen im Torblatt als schmale Leisten auf beiden Seiten.
pub(crate) fn blattfugen(a: &Ausstattung, x: [f64; 2], tf: f64, z: [f64; 2]) -> Vec<Teil> {
    let Some(art) = tor(a) else { return vec![] };
    let rgb = [120, 100, 76];
    fugen(art, z)
        .into_iter()
        .map(|h| Teil { x, t: [tf - 0.0265, tf + 0.0265], z: [h - 0.004, h + 0.004], rgb })
        .collect()
}

/// Symbol eines Flügels im Grundriss. `x` sind die Flügelkanten, `tf` die
/// Rahmenlage und `auf` die Öffnungsseite. Was über der Schnittebene liegt,
/// ist punktiert.
#[allow(clippy::too_many_arguments)]
pub(crate) fn grundriss(
    p: &Painter,
    map: &impl Fn(Pt) -> Pos2,
    lage: &Lage,
    item: &Item,
    a: &Ausstattung,
    m: &Masse,
    k: usize,
    tf: f64,
    auf: f64,
    farbe: Color32,
) {
    let f = &a.fluegel[k];
    let (x0, w) = m.fluegel[k];
    let (xl, xr) = (-m.stock[0] / 2. + x0, -m.stock[0] / 2. + x0 + w);
    let ort = |x: f64, t: f64| map(lage.punkt(x, t));
    let stark = Stroke::new(1.8f32, farbe);
    let duenn = Stroke::new(0.8f32, farbe.gamma_multiply(0.75));
    let (band, frei) = if f.band == Seite::Links { (xl, xr) } else { (xr, xl) };
    let s = if f.band == Seite::Links { -1. } else { 1. };
    match f.art {
        Fluegelart::Pendel => {
            // Voller Halbkreis: Der Flügel schlägt nach beiden Seiten.
            let bogen: Vec<Pos2> = (0..=28)
                .map(|i| {
                    let g = std::f64::consts::PI * i as f64 / 28.;
                    ort(band - s * w * g.sin(), tf + w * g.cos())
                })
                .collect();
            p.add(Shape::line(bogen, duenn));
            p.line_segment([ort(band, tf), ort(band, tf + auf * w)], stark);
            p.extend(Shape::dashed_line(&[ort(band, tf), ort(band, tf - auf * w)], stark, 5., 3.));
            p.circle_filled(ort(band, tf), 1.8, farbe);
        }
        Fluegelart::Falt => {
            // Zwei gleich breite Hälften, zu drei Vierteln geöffnet.
            let halb = w / 2.;
            let (lang, hoch) = (halb * 0.5, halb * 0.75f64.sqrt());
            let knick = ort(band - s * lang, tf + auf * hoch);
            p.line_segment([ort(band, tf), knick], stark);
            p.line_segment([knick, ort(band - s * 2. * lang, tf)], stark);
            p.extend(Shape::dashed_line(&[ort(band - s * 2. * lang, tf), ort(frei, tf)], duenn, 4., 3.));
            p.circle_filled(knick, 1.6, farbe);
        }
        Fluegelart::Tasche => {
            // Geschlossen in der Öffnung, offen gestrichelt in der Wand.
            p.line_segment([ort(xl, tf), ort(xr, tf)], stark);
            let e = 0.025;
            let (a0, a1) = (band, band + s * w);
            let ring = [ort(a0, tf - e), ort(a1, tf - e), ort(a1, tf + e), ort(a0, tf + e), ort(a0, tf - e)];
            p.extend(Shape::dashed_line(&ring, Stroke::new(1f32, Color32::WHITE), 5., 3.));
            p.extend(Shape::dashed_line(&ring, duenn, 5., 3.));
            let mitte = (xl + xr) / 2.;
            let (von, nach) = (ort(mitte - s * w * 0.3, tf + 0.08), ort(mitte + s * w * 0.3, tf + 0.08));
            p.line_segment([von, nach], duenn);
            let d = (nach - von).normalized();
            for q in [-3., 3.] {
                p.line_segment([nach, nach - d * 6. + vec2(-d.y, d.x) * q], duenn);
            }
        }
        _ => {
            p.line_segment([ort(xl, tf), ort(xr, tf)], stark);
            let Some(r) = &a.tuer.raumbedarf else { return };
            let h = lage.dicke / 2.;
            let t = einlauf(f.art, item, r);
            let b = if f.art == Fluegelart::Roll { m.rohbau[0] / 2. + r.seite } else { m.rohbau[0] / 2. };
            let ring = [
                ort(-b, auf * h),
                ort(-b, auf * (h + t)),
                ort(b, auf * (h + t)),
                ort(b, auf * h),
                ort(-b, auf * h),
            ];
            p.extend(Shape::dotted_line(&ring, farbe, 4., 0.8));
        }
    }
}

/// Zeichen in der Ansicht von innen.
pub(crate) fn ansicht(p: &Painter, feld: Rect, art: Fluegelart, band: Seite, z: [f64; 2], strich: Stroke) {
    match art {
        Fluegelart::Pendel => {
            let (b, g) = if band == Seite::Links { (feld.left(), feld.right()) } else { (feld.right(), feld.left()) };
            let spitze = Pos2::new(g, feld.center().y);
            for y in [feld.top(), feld.bottom()] {
                p.line_segment([Pos2::new(b, y), spitze], strich);
                p.extend(Shape::dashed_line(&[Pos2::new(b, y), spitze], Stroke::new(2f32, Color32::WHITE), 4., 6.));
            }
        }
        Fluegelart::Falt => {
            let x = feld.center().x;
            p.line_segment([Pos2::new(x, feld.top()), Pos2::new(x, feld.bottom())], strich);
        }
        Fluegelart::Sektional | Fluegelart::Roll => {
            for h in fugen(art, z) {
                let y = feld.bottom() - feld.height() * ((h - z[0]) / (z[1] - z[0])) as f32;
                p.line_segment([Pos2::new(feld.left(), y), Pos2::new(feld.right(), y)], strich);
            }
        }
        _ => {}
    }
    if art.tor() {
        // Pfeil nach oben: Das Tor läuft unter oder über den Sturz.
        let c = feld.center();
        let (von, nach) = (c + vec2(0., feld.height() * 0.25), c - vec2(0., feld.height() * 0.25));
        let s = Stroke::new(1.4f32, strich.color);
        p.line_segment([von, nach], s);
        for q in [-4., 4.] {
            p.line_segment([nach, nach + vec2(q, 7.)], s);
        }
    }
}
