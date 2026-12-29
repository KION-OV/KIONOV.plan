//! PLN-05 · Wandabwicklung eines Raums. Die Wände stehen von innen gesehen im
//! Uhrzeigersinn nebeneinander, in den lichten Maßen des Modells.
use super::blattarten::{Angebot, Blattart, Verweis, Vorlage, Zeichnung};
use super::hoehen::{kotenreihe, Kote};
use super::Source;
use crate::{
    ausgabe::Meta,
    detail::Book,
    kern::{Doc, Item, Kind, Pt},
    planblatt::{width, Drawing},
    raeume::Raum,
};
use eframe::egui::{pos2, vec2, Pos2, Rect};

pub(super) const NAME: &str = "abwicklung";
const INK: u32 = 0x172b3b;
const SUB: u32 = 0x526775;
const WAND: u32 = 0xf5f2ea;
const FENSTER: u32 = 0xdbecef;
const TUER: u32 = 0xdcc4a5;

pub(crate) static BLATTART: Blattart = Blattart {
    name: NAME,
    kuerzel: "W",
    massstaebe: &[20, 50, 100],
    titel,
    angebot,
    zeichnen,
    ausfuehrung: false,
};

/// Ein Raum mit Geschoss, dauerhaftem Schlüssel und Bezeichnung.
pub(crate) struct Raumort {
    pub ix: usize,
    pub key: String,
    pub nummer: String,
    pub name: String,
    pub label: String,
    pub raum: Raum,
}
pub(crate) fn raeume(doc: &Doc, b: &Book) -> Vec<Raumort> {
    let mut out = Vec::new();
    for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        let d = b.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
        let raeume = crate::teilgeschoss::raeume(d, b, ix);
        let stempel = crate::raumdaten::stamps(b, ix, &raeume);
        for (raum, s) in raeume.into_iter().zip(stempel) {
            out.push(Raumort { ix, key: s.key, nummer: s.info.number.clone(), name: s.info.name.clone(), label: s.info.label(), raum });
        }
    }
    out
}
fn mit_schluessel(doc: &Doc, b: &Book, key: &str) -> Option<Raumort> {
    raeume(doc, b).into_iter().find(|r| r.key == key)
}
/// Raum nach Schlüssel, Bezeichnung, Nummer oder Name.
pub(crate) fn suchen(doc: &Doc, b: &Book, text: &str) -> Result<Raumort, String> {
    let t = text.trim();
    let mut alle = raeume(doc, b);
    if let Some(i) = alle.iter().position(|r| r.key == t) {
        return Ok(alle.swap_remove(i));
    }
    let gleich = |a: &str| !a.is_empty() && a.to_lowercase() == t.to_lowercase();
    alle.retain(|r| gleich(&r.label) || gleich(&r.nummer) || gleich(&r.name));
    match alle.len() {
        1 => Ok(alle.remove(0)),
        0 => Err(format!("Den Raum „{t}“ gibt es im Modell nicht.")),
        n => Err(format!("„{t}“ passt auf {n} Räume. Bitte den Raum genauer angeben.")),
    }
}
fn titel(m: &Meta, b: &Book, key: &str) -> String {
    let art = m.t("Wandabwicklung", "Sviluppo pareti", "Wall development", "Développé des murs");
    // Benannte Räume stehen im Raumbuch, die übrigen führt erst das Modell.
    match b.rooms.named_rooms().find(|r| r.1 == key) {
        Some((ix, _, name)) => format!("{art}  ·  {}  ·  {name}", b.level_name(ix)),
        None => art.into(),
    }
}
fn angebot(doc: &Doc, b: &Book) -> Vec<Angebot> {
    raeume(doc, b).into_iter().map(|r| Angebot { objekt: r.key, massstab: 50, im_satz: false }).collect()
}

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
/// Wandseiten der lichten Kontur im Uhrzeigersinn, gerade Stücke vereint.
pub(crate) fn seiten(punkte: &[Pt]) -> Vec<(Pt, Pt)> {
    let mut p = punkte.to_vec();
    let n = p.len();
    let flaeche: f64 = (0..n).map(|i| cross(p[i], p[(i + 1) % n])).sum();
    // Im Plan zeigt y nach unten, eine positive Fläche läuft im Uhrzeigersinn.
    if flaeche < 0. {
        p.reverse();
    }
    let ecke = |i: usize| {
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        cross(b - a, c - b).abs() > 1e-6 * a.dist(b).max(1e-6) * b.dist(c).max(1e-6)
    };
    let ecken: Vec<Pt> = (0..n).filter(|&i| ecke(i)).map(|i| p[i]).collect();
    let n = ecken.len();
    (0..n).map(|i| (ecken[i], ecken[(i + 1) % n])).filter(|(a, b)| a.dist(*b) > 0.01).collect()
}
/// Öffnungen einer Wandseite mit Anfang und Ende in Metern ab ihrer Ecke.
pub(crate) fn oeffnungen<'a>(d: &'a Doc, raum: &Raum, a: Pt, b: Pt) -> Vec<([f64; 2], &'a Item)> {
    let len = a.dist(b);
    let u = (b - a) * (1. / len);
    let mut out = Vec::new();
    for o in d.items.iter().filter(|o| o.kind.is_opening() && raum.waende.contains(&o.host)) {
        let Some(w) = d.items.iter().find(|w| w.id == o.host) else { continue };
        // Die Achse der Wand liegt um die halbe Dicke außerhalb der Kontur.
        let neben = |p: Pt| (-cross(u, p - a) - w.thick * 0.5).abs() < 0.06;
        if !neben(o.a) || !neben(o.b) {
            continue;
        }
        let (s, t) = (dot(o.a - a, u), dot(o.b - a, u));
        let (von, bis) = (s.min(t).max(0.), s.max(t).min(len));
        if bis - von > 0.01 {
            out.push(([von, bis], o));
        }
    }
    out.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    out
}
pub(crate) fn buchstabe(i: usize) -> String {
    let c = char::from(b'a' + (i % 26) as u8);
    if i < 26 { c.to_string() } else { format!("{c}{}", i / 26) }
}
/// Maß unter der Wand. Passt die Zahl nicht zwischen die Striche, steht sie
/// eine Zeile tiefer.
fn mass(d: &mut Drawing, x: [f32; 2], y: f32, text: String) {
    d.line(pos2(x[0], y), pos2(x[1], y), 0.13, SUB);
    for x in x {
        d.line(pos2(x - 0.7, y + 0.7), pos2(x + 0.7, y - 0.7), 0.25, INK);
    }
    let passt = width(&text, 2.2, false) + 0.8 <= x[1] - x[0];
    d.text((x[0] + x[1]) * 0.5, if passt { y - 1.6 } else { y + 1.8 }, text, 2.2, INK, false, 0);
}

fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let ort = mit_schluessel(v.doc, v.book, v.objekt).ok_or("Diesen Raum gibt es im Modell nicht mehr.")?;
    let haus = v.book.house.as_ref();
    let d = haus.map_or(v.doc, |h| h.doc(v.doc, ort.ix));
    let z0 = haus.map_or(0., |h| h.z(ort.ix));
    let wandhoehen: Vec<f64> =
        d.items.iter().filter(|w| w.kind == Kind::Wall && ort.raum.waende.contains(&w.id)).map(|w| w.height).collect();
    let hoch = haus.map_or_else(|| wandhoehen.iter().copied().fold(0., f64::max), |h| h.levels[ort.ix].clear);
    if ort.raum.punkte.len() < 3 || hoch <= 0. {
        return Err("Die Kontur dieses Raums ist nicht geschlossen.".into());
    }
    let mut z = Zeichnung::default();
    if !ort.raum.innen {
        z.offen.push("Die Innenkanten sind nicht bestimmt. Gezeichnet sind die Wandachsen.".into());
    }
    if wandhoehen.iter().any(|w| (w - hoch).abs() > 0.01) {
        z.offen.push("Einzelne Wände sind nicht so hoch wie das Geschoss.".into());
    }
    if let Some(h) = haus {
        let decke = h.levels.get(ort.ix + 1).map_or(&h.roof.outline, |l| &l.plate.outline);
        if decke.len() < 3 || !crate::gelaende::contains_path(decke, &[ort.raum.mitte]) {
            z.offen.push("Über dem Raum liegt keine Geschossdecke. Gezeichnet ist die lichte Geschosshöhe.".into());
        }
    }

    let y = |m: f64| -v.mm(m);
    let seiten = seiten(&ort.raum.punkte);
    let mut x0 = 0f32;
    for (i, &(a, b)) in seiten.iter().enumerate() {
        let len = a.dist(b);
        let x1 = x0 + v.mm(len);
        let bild = &mut z.bild;
        let wand = Rect::from_min_max(pos2(x0, y(hoch)), pos2(x1, 0.));
        bild.fill(wand, WAND);
        let mut ketten = vec![0.];
        for ([von, bis], o) in oeffnungen(d, &ort.raum, a, b) {
            let r = Rect::from_min_max(pos2(x0 + v.mm(von), y((o.sill + o.height).min(hoch))), pos2(x0 + v.mm(bis), y(o.sill)));
            let fenster = o.kind == Kind::Window;
            bild.fill(r, if fenster { FENSTER } else { TUER });
            bild.border(r, INK, 0.25);
            let innen = (v.mm(0.065)).min(r.width().min(r.height()) * 0.2);
            bild.border(r.shrink(innen), SUB, 0.13);
            // Breite, Höhe und Brüstung in der Öffnung, soweit Platz ist.
            let mut zeilen = vec![format!("{} × {}", v.zahl(bis - von, 2), v.zahl(o.height, 2))];
            if o.sill > 0.0005 {
                zeilen.push(format!("{} {}", v.meta.t("BR", "Par.", "Sill", "All."), v.zahl(o.sill, 2)));
            }
            let breit = zeilen.iter().map(|t| width(t, 2.2, false)).fold(0., f32::max);
            let groesse = (2.2 * (r.width() - 2. * innen - 0.8) / breit.max(0.1)).clamp(1.6, 2.2);
            for (j, t) in zeilen.iter().enumerate() {
                let m = r.center().y + (j as f32 - (zeilen.len() - 1) as f32 * 0.5) * 3.;
                bild.text(r.center().x, m, t.as_str(), groesse, INK, false, 0);
            }
            ketten.extend([von, bis]);
        }
        ketten.push(len);
        ketten.dedup_by(|a, b| (*a - *b).abs() < 0.0005);
        bild.border(wand, INK, 0.35);
        if ketten.len() > 2 {
            for w in ketten.windows(2) {
                mass(bild, [x0 + v.mm(w[0]), x0 + v.mm(w[1])], 6., v.zahl(w[1] - w[0], 2));
            }
        }
        mass(bild, [x0, x1], 13., v.zahl(len, 2));
        let m = pos2((x0 + x1) * 0.5, y(hoch) - 5.);
        bild.circle(m, 2.6, INK, 0.2);
        bild.text(m.x, m.y, buchstabe(i), 2.8, INK, true, 0);
        x0 = x1;
    }
    z.bild.line(pos2(-3., 0.), pos2(x0 + 3., 0.), 0.5, INK);
    let begriff = |t: &str| super::sprache::label(t, v.meta.lang, v.zahlen);
    let koten = [Kote { z: z0, text: begriff("FFB") }, Kote { z: z0 + hoch, text: begriff("UK Decke") }];
    kotenreihe(&mut z.bild, -3., &|h| y(h - z0), &koten, v.zahlen);

    // Kleiner Grundriss mit denselben Buchstaben.
    let (mut lo, mut hi) = (Pt::new(f64::INFINITY, f64::INFINITY), Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
    for p in &ort.raum.punkte {
        lo = Pt::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Pt::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    let k = 24. / (hi.x - lo.x).max(hi.y - lo.y).max(0.01) as f32;
    let links = x0 + 16.;
    let oben = y(hoch).min(-24.);
    let at = |p: Pt| -> Pos2 { pos2(links + (p.x - lo.x) as f32 * k, oben + (p.y - lo.y) as f32 * k) };
    let mut ring: Vec<Pos2> = ort.raum.punkte.iter().map(|&p| at(p)).collect();
    ring.push(ring[0]);
    z.bild.path(ring, INK, 0.3);
    for (i, &(a, b)) in seiten.iter().enumerate() {
        let u = (b - a) * (1. / a.dist(b));
        let m = at((a + b) * 0.5) + vec2(u.y as f32, -u.x as f32) * 2.4;
        z.bild.text(m.x, m.y, buchstabe(i), 2.4, SUB, true, 0);
    }
    let marke = v.meta.t("G", "P", "P", "P");
    z.verweise.push(Verweis { ort: pos2(links + 12., oben + 38.), ziel: Source::Plan(ort.ix), marke: Some(marke.into()) });
    Ok(z)
}

/// Verweise vom Grundriss eines Geschosses auf die platzierten Abwicklungen.
pub(super) fn verweise<'a>(doc: &Doc, b: &Book, ix: usize, keys: impl Iterator<Item = &'a str>, at: impl Fn(Pt) -> Pos2) -> Vec<Verweis> {
    let mut keys: Vec<&str> = keys.collect();
    keys.sort_unstable();
    keys.dedup();
    if keys.is_empty() {
        return Vec::new();
    }
    let marke = b.meta.t("W", "SP", "WD", "DM");
    raeume(doc, b)
        .into_iter()
        .filter(|r| r.ix == ix && keys.contains(&r.key.as_str()))
        .map(|r| Verweis { ort: at(r.raum.mitte) + vec2(0., 14.), ziel: Source::Fach(NAME.into(), r.key), marke: Some(marke.into()) })
        .collect()
}
