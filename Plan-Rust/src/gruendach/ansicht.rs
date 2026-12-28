//! Begrünung in Dachaufsicht, 3D, Schnitt und Mengen. Alle Ansichten lesen
//! dieselbe [`Aufteilung`].
use super::*;
use crate::app::{sem, INK, SUB, WHITE};
use crate::ausgabe::Meta;
use crate::baukoerper::dach::{innen, wand};
use crate::baukoerper::Face;
use eframe::egui::epaint::{Mesh, Vertex, WHITE_UV};
use eframe::egui::{Align2, Color32, Painter, Pos2, Shape, Stroke};

pub(super) const KIES: [u8; 3] = [196, 190, 176];
const ERDE: [u8; 3] = [122, 98, 74];
const HOLZ: [u8; 3] = [186, 148, 98];
const PROFIL: [u8; 3] = [150, 156, 160];

pub(super) fn farbe(a: Art) -> [u8; 3] {
    match a {
        Art::Extensiv => [142, 170, 98],
        Art::Intensiv => [84, 136, 74],
        Art::Retention => [88, 150, 134],
    }
}
pub(super) fn ton([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}
/// Punkt im größten Stück, für Beschriftungen.
pub(super) fn schildpunkt(a: &Aufteilung, b: Bereich) -> Option<Pt> {
    let groesse = |s: &flaechen::Stueck| {
        let lo = s.ring.iter().fold(Pt::new(f64::MAX, f64::MAX), |m, p| Pt::new(m.x.min(p.x), m.y.min(p.y)));
        let hi = s.ring.iter().fold(Pt::new(f64::MIN, f64::MIN), |m, p| Pt::new(m.x.max(p.x), m.y.max(p.y)));
        (hi.x - lo.x).min(hi.y - lo.y)
    };
    let s = a.in_bereich(b).max_by(|x, y| groesse(x).total_cmp(&groesse(y)))?;
    Some(s.ring.iter().fold(Pt::default(), |m, p| m + *p) * (1. / s.ring.len() as f64))
}

/// Füllung ohne Fugen zwischen den Stücken.
fn fuellen(p: &Painter, a: &Aufteilung, b: Bereich, farbe: Color32, map: &impl Fn(Pt) -> Pos2) {
    let mut m = Mesh::default();
    for s in a.in_bereich(b) {
        let i = m.vertices.len() as u32;
        m.vertices.extend(s.ring.iter().map(|q| Vertex { pos: map(*q), uv: WHITE_UV, color: farbe }));
        for k in 2..s.ring.len() as u32 {
            m.indices.extend([i, i + k - 1, i + k]);
        }
    }
    if !m.indices.is_empty() {
        p.add(Shape::mesh(m));
    }
}
/// Kiespunkte in festem Muster. Entfällt, wenn die Punkte zu dicht stünden.
fn koernung(p: &Painter, a: &Aufteilung, map: &impl Fn(Pt) -> Pos2) {
    const TEILUNG: f64 = 0.16;
    let pixel = (map(Pt::new(TEILUNG, 0.)) - map(Pt::default())).length();
    if pixel < 5. {
        return;
    }
    let sicht = p.clip_rect();
    let mut n = 0;
    for s in a.in_bereich(Bereich::Kies) {
        let lo = s.ring.iter().fold([f64::MAX; 2], |m, q| [m[0].min(q.x), m[1].min(q.y)]);
        let hi = s.ring.iter().fold([f64::MIN; 2], |m, q| [m[0].max(q.x), m[1].max(q.y)]);
        let bis = |v: f64| (v / TEILUNG).ceil() as i64;
        for i in bis(lo[0])..=bis(hi[0]) {
            for j in bis(lo[1])..=bis(hi[1]) {
                // Versatz aus der Rasterlage, damit kein Karomuster entsteht.
                let v = (i.wrapping_mul(73) ^ j.wrapping_mul(151)).rem_euclid(17) as f64 / 17. - 0.5;
                let q = Pt::new((i as f64 + v * 0.7) * TEILUNG, (j as f64 - v * 0.6) * TEILUNG);
                let at = map(q);
                if n < 5000 && sicht.contains(at) && innen(&s.ring, q) {
                    p.circle_filled(at, 1. + (v as f32 + 0.5) * 0.7, Color32::from_rgb(142, 134, 116));
                    n += 1;
                }
            }
        }
    }
}

/// Aufsicht eines begrünten Dachs. `wahl` hebt ein Feld hervor.
pub(super) fn aufsicht(p: &Painter, g: &Gruendach, a: &Aufteilung, wahl: Option<usize>, map: &impl Fn(Pt) -> Pos2) {
    fuellen(p, a, Bereich::Kies, ton(KIES).gamma_multiply(0.55), map);
    koernung(p, a, map);
    for (i, f) in g.felder.iter().enumerate() {
        let an = wahl == Some(i);
        let b = Bereich::Feld(i);
        fuellen(p, a, b, ton(farbe(f.art)).gamma_multiply(if an { 0.75 } else { 0.5 }), map);
        let stift = Stroke::new(if an { 2.4_f32 } else { 1. }, if an { INK } else { ton(ERDE) });
        for (_, x, y) in a.rand(b) {
            p.line_segment([map(x), map(y)], stift);
        }
    }
    for x in &g.durchdringungen {
        let r: Vec<Pos2> = x.ring(0.).into_iter().map(map).collect();
        p.add(Shape::convex_polygon(r.clone(), WHITE, Stroke::new(1.5_f32, INK)));
        p.line_segment([r[0], r[2]], Stroke::new(0.8_f32, SUB));
        p.line_segment([r[1], r[3]], Stroke::new(0.8_f32, SUB));
    }
    for x in &a.fremd {
        let r: Vec<Pos2> = x.ring.iter().map(|q| map(*q)).collect();
        let stift = if x.einbau { Stroke::new(1.5_f32, INK) } else { Stroke::new(0.8_f32, SUB) };
        p.add(Shape::convex_polygon(r, WHITE, stift));
    }
    for (i, f) in g.felder.iter().enumerate() {
        for s in f.schwellen.map_or(Vec::new(), |s| a.schwellen(i, s.abstand)) {
            p.add(Shape::dashed_line(&[map(s.a), map(s.b)], Stroke::new(1.6_f32, ton(ERDE)), 8., 4.));
        }
    }
    let meter = (map(Pt::new(1., 0.)) - map(Pt::default())).length();
    if meter < 16. {
        return;
    }
    for (i, f) in g.felder.iter().enumerate() {
        let b = Bereich::Feld(i);
        let Some(q) = schildpunkt(a, b) else { continue };
        let text = format!("{}\n{} · {} mm · {} m²", f.name, f.art.name(), ergebnis::zahl(f.schichten.dicke() * 1000., 0), ergebnis::zahl(a.grund(b), 2));
        let galerie = p.layout_no_wrap(text, sem(11.), INK);
        let r = Align2::CENTER_CENTER.anchor_size(map(q), galerie.size());
        p.rect_filled(r.expand(3.), 3, WHITE.gamma_multiply(0.85));
        p.galley(r.min, galerie, INK);
    }
}

/// Randprofil an der freien Dachkante als kräftige Linie.
pub(super) fn randprofil(p: &Painter, d: &Dach, g: &Gruendach, a: &Aufteilung, map: &impl Fn(Pt) -> Pos2) {
    if g.rand.is_some() && d.attika.is_none() {
        for (_, _, x, y) in a.dachkanten() {
            p.line_segment([map(x), map(y)], Stroke::new(3.4_f32, INK));
        }
    }
}

/// Begrünung eines Dachs im Grundriss. Dachlinien und Abläufe zeichnet das
/// Dachwerkzeug darüber.
pub(crate) fn zeichnen(p: &Painter, b: &Book, d: &Dach, map: impl Fn(Pt) -> Pos2) {
    let Some(g) = finden(b, &d.id) else { return };
    if let Ok(a) = aufteilen(b, d, g) {
        aufsicht(p, g, &a, None, &map);
        randprofil(p, d, g, &a, &map);
    }
}

/// Dicke eines Bereichs in Metern, senkrecht zur Dachfläche.
pub(super) fn dicke(g: &Gruendach, b: Bereich) -> f64 {
    match b {
        Bereich::Feld(i) => g.felder[i].schichten.dicke(),
        Bereich::Kies => g.kies / 1000.,
        Bereich::Durchdringung | Bereich::Gaube | Bereich::Weg | Bereich::Rest => 0.,
    }
}
fn bereiche(g: &Gruendach) -> Vec<Bereich> {
    let mut v = vec![Bereich::Kies];
    v.extend((0..g.felder.len()).map(Bereich::Feld));
    v
}

/// Geschlossener Körper eines Bereichs zwischen zwei Abständen von der
/// Dachhaut, senkrecht zur Dachfläche gemessen. Ohne Boden für die 3D-Ansicht.
fn koerper(a: &Aufteilung, b: Bereich, z: f64, (u, o): (f64, f64), oben: [u8; 3], seite: [u8; 3], boden: bool, out: &mut Vec<Face>) {
    for s in a.in_bereich(b) {
        let h = |p: Pt, t: f64| (p, z + a.dach[s.flaeche].ebene.at(p) + t / a.cos(s));
        for k in 2..s.ring.len() {
            let [p, q, r] = [s.ring[0], s.ring[k - 1], s.ring[k]];
            out.push(Face { points: [h(p, o), h(q, o), h(r, o)], color: oben });
            if boden {
                out.push(Face { points: [h(p, u), h(r, u), h(q, u)], color: seite });
            }
        }
    }
    for (i, p, q) in a.rand(b) {
        let f = &a.dach[i];
        let cos = f.neigung.to_radians().cos();
        let h = |p: Pt, t: f64| (p, z + f.ebene.at(p) + t / cos);
        out.push(Face { points: [h(p, u), h(q, u), h(q, o)], color: seite });
        out.push(Face { points: [h(p, u), h(q, o), h(p, o)], color: seite });
    }
}
/// Leiste auf der Dachfläche von `p` nach `q`, um `quer` verbreitert.
fn leiste(a: &Aufteilung, i: usize, p: Pt, q: Pt, quer: Pt, hoehe: f64, z: f64, farbe: [u8; 3], out: &mut Vec<Face>) {
    let f = &a.dach[i];
    let t = hoehe / f.neigung.to_radians().cos();
    let ring = crate::baukoerper::dach::ccw(vec![p, q, q + quer, p + quer]);
    let h = |k: usize, t: f64| (ring[k % 4], z + f.ebene.at(ring[k % 4]) + t);
    let mut viereck = |e: [(Pt, f64); 4]| {
        out.push(Face { points: [e[0], e[1], e[2]], color: farbe });
        out.push(Face { points: [e[0], e[2], e[3]], color: farbe });
    };
    viereck([h(0, t), h(1, t), h(2, t), h(3, t)]);
    viereck([h(3, 0.), h(2, 0.), h(1, 0.), h(0, 0.)]);
    for k in 0..4 {
        viereck([h(k, 0.), h(k + 1, 0.), h(k + 1, t), h(k, t)]);
    }
}
/// Randprofil außen an der freien Dachkante.
fn profilnetz(d: &Dach, g: &Gruendach, a: &Aufteilung, z: f64) -> Vec<Face> {
    let mut out = Vec::new();
    if let Some(r) = g.rand.filter(|_| d.attika.is_none()) {
        for (_, i, p, q) in a.dachkanten() {
            let u = (q - p) * (1. / p.dist(q));
            leiste(a, i, p, q, Pt::new(u.y, -u.x) * (r.breite / 1000.), r.hoehe / 1000., z, PROFIL, &mut out);
        }
    }
    out
}
/// Grundriss einer Schubschwelle: Anfang quer zum Gefälle und halbe Breite.
fn schwellenbreite(a: &Aufteilung, s: &flaechen::Schwelle, breite: f64) -> Pt {
    s.auf * (breite / 1000. * a.dach[s.flaeche].neigung.to_radians().cos())
}

/// Bauteil der Begrünung für den IFC-Export.
pub(crate) struct Fachteil {
    pub key: String,
    pub name: String,
    /// Flächige Schicht. Sonst eine Leiste.
    pub schicht: bool,
    pub farbe: [u8; 3],
    /// Geschlossene Körper über dem Bezugsgeschoss des Dachs.
    pub netz: Vec<Face>,
    pub dach: String,
    /// Dicke in m, Fläche in m² und Volumen in m³ einer Schicht.
    pub mengen: [f64; 3],
    /// Gesamte Länge einer Leiste in m.
    pub laenge: f64,
}
/// Schichten, Kies, Schubschwellen und Randprofil der Dächer eines Geschosses.
pub(crate) fn fachteile(b: &Book, ebene: usize) -> Vec<Fachteil> {
    let mut out = Vec::new();
    for d in daecher(b).iter().filter(|d| wand::ebene_von(b, d) == Some(ebene)) {
        let Some(g) = finden(b, &d.id) else { continue };
        let Ok(a) = aufteilen(b, d, g) else { continue };
        let mut schicht = |bereich: Bereich, key: String, name: String, farbe, unten: f64, mm: f64| {
            let flaeche = a.dachflaeche(bereich);
            if mm <= 0. || flaeche <= 1e-4 {
                return;
            }
            let t = mm / 1000.;
            let mut netz = Vec::new();
            koerper(&a, bereich, 0., (unten, unten + t), farbe, farbe, true, &mut netz);
            out.push(Fachteil { key, name, schicht: true, farbe, netz, dach: d.name.clone(), mengen: [t, flaeche, flaeche * t], laenge: 0. });
        };
        for (i, f) in g.felder.iter().enumerate() {
            let mut unten = 0.;
            for ((lage, name), mm) in LAGEN.iter().zip(f.schichten.werte()).rev() {
                let farbe = if *lage == "substrat" { farbe(f.art) } else { ERDE };
                schicht(Bereich::Feld(i), format!("{}/{lage}", f.id), format!("{name} · {}", f.name), farbe, unten, mm);
                unten += mm / 1000.;
            }
        }
        schicht(Bereich::Kies, "kies".into(), "Kiesstreifen".into(), KIES, 0., g.kies);
        let mut stab = |key: String, name: String, farbe, netz: Vec<Face>, laenge: f64| {
            if !netz.is_empty() {
                out.push(Fachteil { key, name, schicht: false, farbe, netz, dach: d.name.clone(), mengen: [0.; 3], laenge });
            }
        };
        for (i, f) in g.felder.iter().enumerate() {
            let Some(s) = f.schwellen else { continue };
            let liste = a.schwellen(i, s.abstand);
            let mut netz = Vec::new();
            for x in &liste {
                let quer = schwellenbreite(&a, x, s.breite);
                let halb = quer * 0.5;
                leiste(&a, x.flaeche, x.a - halb, x.b - halb, quer, s.hoehe / 1000., 0., HOLZ, &mut netz);
            }
            let laenge = liste.iter().map(|x| x.a.dist(x.b)).sum();
            stab(format!("{}/schwellen", f.id), format!("Schubschwellen · {}", f.name), HOLZ, netz, laenge);
        }
        let laenge = a.dachkanten().iter().map(|&(_, i, p, q)| a.laenge(i, p, q)).sum();
        stab("randprofil".into(), "Randprofil".into(), PROFIL, profilnetz(d, g, &a, 0.), laenge);
        for x in out.iter_mut().filter(|x| !x.key.starts_with("gruendach/")) {
            x.key = format!("gruendach/{}/{}", d.id, x.key);
        }
    }
    out
}

/// Begrünung und Kies als Körper auf der Dachhaut.
pub(crate) fn flaechennetz(b: &Book, gruendaecher: &[Gruendach], d: &Dach, z: f64) -> Vec<Face> {
    let Some(g) = gruendaecher.iter().find(|g| g.dach == d.id) else { return Vec::new() };
    let Ok(a) = aufteilen(b, d, g) else { return Vec::new() };
    let mut out = Vec::new();
    for b in bereiche(g) {
        let t = dicke(g, b);
        if t <= 0. {
            continue;
        }
        let (oben, seite) = match b {
            Bereich::Feld(i) => (farbe(g.felder[i].art), ERDE),
            _ => (KIES, KIES),
        };
        koerper(&a, b, z, (0., t), oben, seite, false, &mut out);
    }
    out.extend(profilnetz(d, g, &a, z));
    out
}

/// Geschnittene Schicht auf der Dachhaut, in Modellhöhen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Schnittlage {
    pub name: &'static str,
    pub x0: f64,
    pub x1: f64,
    /// Unterseite an `x0` und `x1`.
    pub unten: [f64; 2],
    /// Senkrechte Dicke.
    pub dicke: f64,
}

/// Schichten aller Gründächer entlang a → e, je Fläche von unten nach oben.
pub(crate) fn schnitt(b: &Book, a: Pt, e: Pt) -> Vec<Schnittlage> {
    let mut out = Vec::new();
    let laenge = a.dist(e);
    if laenge < 1e-6 {
        return out;
    }
    let u = (e - a) * (1. / laenge);
    for d in daecher(b) {
        let Some(g) = finden(b, &d.id) else { continue };
        let (Ok(auf), Some(ix)) = (aufteilen(b, d, g), wand::ebene_von(b, d)) else { continue };
        let z = wand::hoehe_von(b, ix);
        for bereich in bereiche(g) {
            let lagen: Vec<(&'static str, f64)> = match bereich {
                Bereich::Feld(i) => g.felder[i].schichten.geplant(),
                _ if g.kies > 0. => vec![("Kies", g.kies)],
                _ => continue,
            };
            // Strecken je Dachfläche. Aneinanderstoßende Stücke ergeben eine
            // durchgehende Schicht ohne Fuge.
            let mut strecken: Vec<(usize, f64, f64)> = auf
                .in_bereich(bereich)
                .flat_map(|s| crate::platte::strecken(&s.ring, a, e).into_iter().map(|(x, y)| (s.flaeche, x, y)))
                .filter(|s| s.2 - s.1 > 1e-6)
                .collect();
            strecken.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)));
            let mut ganz: Vec<(usize, f64, f64)> = Vec::new();
            for s in strecken {
                match ganz.last_mut() {
                    Some(l) if l.0 == s.0 && s.1 <= l.2 + 1e-6 => l.2 = l.2.max(s.2),
                    _ => ganz.push(s),
                }
            }
            for (i, x0, x1) in ganz {
                let f = &auf.dach[i];
                let cos = f.neigung.to_radians().cos();
                let mut unten = [x0, x1].map(|x| z + f.ebene.at(a + u * x));
                for &(name, mm) in lagen.iter().rev() {
                    let dicke = mm / 1000. / cos;
                    out.push(Schnittlage { name, x0, x1, unten, dicke });
                    unten = unten.map(|h| h + dicke);
                }
            }
        }
        // Leisten zuletzt, sie liegen im Schnitt vor den Schichten.
        let mut leiste = |i: usize, ring: Vec<Pt>, name: &'static str, mm: f64| {
            let f = &auf.dach[i];
            for (x0, x1) in crate::platte::strecken(&ring, a, e) {
                if x1 - x0 > 1e-6 {
                    let unten = [x0, x1].map(|x| z + f.ebene.at(a + u * x));
                    out.push(Schnittlage { name, x0, x1, unten, dicke: mm / 1000. / f.neigung.to_radians().cos() });
                }
            }
        };
        for (i, f) in g.felder.iter().enumerate() {
            let Some(s) = f.schwellen else { continue };
            for x in auf.schwellen(i, s.abstand) {
                let quer = schwellenbreite(&auf, &x, s.breite);
                let (p, q) = (x.a - quer * 0.5, x.b - quer * 0.5);
                leiste(x.flaeche, vec![p, q, q + quer, p + quer], "Schubschwelle", s.hoehe);
            }
        }
        if let Some(r) = g.rand.filter(|_| d.attika.is_none()) {
            for (_, i, p, q) in auf.dachkanten() {
                let v = (q - p) * (1. / p.dist(q));
                let quer = Pt::new(v.y, -v.x) * (r.breite / 1000.);
                leiste(i, vec![p, q, q + quer, p + quer], "Randprofil", r.hoehe);
            }
        }
    }
    out
}
/// Höchste Stelle der Begrünung im Schnitt.
pub(crate) fn hoechster_punkt(lagen: &[Schnittlage]) -> Option<f64> {
    lagen.iter().map(|l| l.unten[0].max(l.unten[1]) + l.dicke).reduce(f64::max)
}

/// Zeile der Mengenliste. Die Fläche ist die wahre Dachfläche.
pub(crate) struct Mengenzeile {
    pub ebene: usize,
    pub name: String,
    pub geometrie: String,
    /// Schichtdicke in Metern.
    pub dicke: f64,
    pub flaeche: f64,
    /// KOS-02 · Dauerhafte Kennung von Dach oder Fläche, dazu die Lage auf Deutsch.
    pub kennung: String,
    pub lage: &'static str,
}
fn lagenname(m: &Meta, name: &'static str) -> &'static str {
    match name {
        "Substrat" => m.t("Substrat", "Substrato", "Growing medium", "Substrat"),
        "Dränschicht" => m.t("Dränschicht", "Strato drenante", "Drainage layer", "Couche drainante"),
        "Retentionslage" => m.t("Retentionslage", "Strato di ritenzione", "Retention layer", "Couche de rétention"),
        "Schutzlage" => m.t("Schutzlage", "Strato protettivo", "Protection layer", "Couche de protection"),
        "Wurzelschutzbahn" => m.t("Wurzelschutzbahn", "Guaina antiradice", "Root barrier", "Membrane anti-racines"),
        n => n,
    }
}
/// Schubschwellen und Randprofile mit Querschnitt und Länge.
pub(crate) fn tabelle(b: &Book, m: &Meta) -> Option<crate::mengen::Table> {
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    let wert = |v: f64, n: usize| {
        let t = ergebnis::zahl(v, n);
        if m.lang == 2 { t.replace(',', ".") } else { t }
    };
    let mut rows = Vec::new();
    for d in daecher(b) {
        let Some(g) = finden(b, &d.id) else { continue };
        let (Ok(e), Some(ebene)) = (auswerten(b, g), wand::ebene_von(b, d)) else { continue };
        let mut zeile = |name: String, breite: f64, hoehe: f64, laenge: f64| {
            rows.push(vec![b.level_label(ebene, m.lang, false), format!("{} · {name}", d.name), wert(breite, 1), wert(hoehe, 0), wert(laenge, 2)]);
        };
        for (f, w) in g.felder.iter().zip(&e.felder) {
            if let (Some(p), Some(x)) = (f.schwellen, w.schwellen.filter(|x| x.anzahl > 0)) {
                let name = m.t("Schubschwellen", "Listelli antiscivolo", "Shear barriers", "Butées anti-glissement");
                zeile(format!("{} · {name}", f.name), p.breite, p.hoehe, x.laenge);
            }
        }
        if let Some(r) = g.rand.filter(|_| e.dachkante > 0.) {
            zeile(s("Randprofil", "Profilo di bordo", "Edge profile", "Profilé de rive"), r.breite, r.hoehe, e.dachkante);
        }
    }
    (!rows.is_empty()).then(|| crate::mengen::Table {
        title: s("Gründach, Leisten und Profile", "Tetto verde, listelli e profili", "Green roof, battens and profiles", "Toiture végétalisée, liteaux et profilés"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Bauteil", "Elemento", "Element", "Élément"),
            s("Breite mm", "Larghezza mm", "Width mm", "Largeur mm"),
            s("Höhe mm", "Altezza mm", "Height mm", "Hauteur mm"),
            s("Länge m", "Lunghezza m", "Length m", "Longueur m"),
        ],
        rows,
        info: s(
            "Länge in der Dachfläche ohne Stöße und Verschnitt. Das Volumen der Schwellen ist im Substrat nicht abgezogen.",
            "Lunghezza sulla falda senza giunti e sfrido. Il volume dei listelli non è detratto dal substrato.",
            "Length along the roof surface without joints or waste. Batten volume is not deducted from the growing medium.",
            "Longueur dans le plan du toit, sans joints ni chutes. Le volume des liteaux n’est pas déduit du substrat.",
        ),
    })
}
pub(crate) fn mengenzeilen(b: &Book, m: &Meta) -> Vec<Mengenzeile> {
    let mut out = Vec::new();
    for d in daecher(b) {
        let Some(g) = finden(b, &d.id) else { continue };
        let (Ok(e), Some(ebene)) = (auswerten(b, g), wand::ebene_von(b, d)) else { continue };
        for f in &e.felder {
            let art = match f.art {
                Art::Extensiv => m.t("Extensiv", "Estensivo", "Extensive", "Extensive"),
                Art::Intensiv => m.t("Intensiv", "Intensivo", "Intensive", "Intensive"),
                Art::Retention => m.t("Retentionsdach", "Tetto a ritenzione", "Retention roof", "Toiture à rétention"),
            };
            for l in &f.lagen {
                out.push(Mengenzeile {
                    ebene,
                    name: format!("{} · {} · {}", d.name, f.name, lagenname(m, l.name)),
                    geometrie: art.into(),
                    dicke: l.mm / 1000.,
                    flaeche: f.dach,
                    kennung: format!("{}/{}", d.id, f.id),
                    lage: l.name,
                });
            }
        }
        let kies = e.aufteilung.dachflaeche(Bereich::Kies);
        if kies > 1e-4 && g.kies > 0. {
            out.push(Mengenzeile {
                ebene,
                name: format!("{} · {}", d.name, m.t("Kies", "Ghiaia", "Gravel", "Gravier")),
                geometrie: m.t("Vegetationsfreier Streifen", "Fascia senza vegetazione", "Vegetation-free strip", "Bande stérile").into(),
                dicke: g.kies / 1000.,
                flaeche: kies,
                kennung: d.id.clone(),
                lage: "Kies",
            });
        }
    }
    out
}
