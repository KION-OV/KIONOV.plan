//! Achsen mit Blasen und Maßen in Grundriss, Druck, Schnitt, Ansicht und 3D,
//! dazu die Tabelle der Achsen in den Mengen. Alle Bilder lesen dieselben
//! Linien aus [`Raster::linie`].
use super::bindung::{orte, Glied};
use super::*;
use crate::ausgabe::Meta;
use crate::detail::Book;
use crate::kern::Doc;
use crate::papier::Bild;
use crate::planblatt::Drawing;
use eframe::egui::{
    epaint::TextShape, pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2,
};

const TINTE: u32 = 0x24343d;
const GRAU: u32 = 0x6f7f88;
const PAPIER: u32 = 0xffffff;
const FARBE_3D: [u8; 3] = [74, 96, 112];

/// Größen in Bildpunkten oder Papiermillimetern.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Masse {
    pub radius: f32,
    /// Vom Rand des Gebäudes bis zur ersten Maßkette.
    pub abstand: f32,
    /// Zwischen zwei Maßketten.
    pub reihe: f32,
}
pub(crate) const BILDSCHIRM: Masse = Masse { radius: 12., abstand: 24., reihe: 20. };
const DRUCK: Masse = Masse { radius: 4., abstand: 7., reihe: 6. };

/// Grundriss des Rasters in Bildkoordinaten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Zeichen {
    Linie { achse: u32, a: Pos2, b: Pos2, zwischen: bool },
    Blase { achse: u32, ort: Pos2, name: String },
    Mass { a: Pos2, b: Pos2, wert: f64 },
}

/// Linien, Blasen am Anfang jeder Achse und davor die Maßketten: innen alle
/// Felder, dann die Hauptachsen, außen das Gesamtmaß. `rahmen` umschließt das
/// Gebäude. Gerade Raster rücken ihre Blasen davor.
pub(crate) fn zeichnung(a: &Achsraster, m: Masse, rahmen: Option<Rect>, map: impl Fn(Pt) -> Pos2) -> Vec<Zeichen> {
    let mut out = Vec::new();
    for r in &a.raster {
        for s in Schar::BEIDE {
            let v = r.schar(s);
            let linien: Vec<(Pos2, Pos2)> = v
                .iter()
                .map(|x| r.linie(s, x.lage))
                .map(|l| (map(l.a), map(l.b)))
                .collect();
            let Some(&(a0, b0)) = linien.first() else { continue };
            let raus = (a0 - b0).normalized();
            let mut ketten: Vec<Vec<(&Achse, &Achse, f64)>> = Vec::new();
            if v.len() > 2 {
                let (lo, hi) = (&v[0], &v[v.len() - 1]);
                ketten.push(vec![(lo, hi, hi.lage - lo.lage)]);
            }
            let haupt = r.felder(s, true);
            let felder = r.felder(s, false);
            if haupt.len() > 1 && haupt.len() != felder.len() {
                ketten.push(haupt);
            }
            ketten.push(felder);
            let fuss = a0.to_vec2().dot(raus);
            let tiefe = m.reihe * (ketten.len() as f32 - 0.4) + m.radius;
            let gerade = r.drehung.rem_euclid(90.) == 0.;
            let rand = rahmen.filter(|_| gerade).map_or(f32::NEG_INFINITY, |k| {
                [k.left_top(), k.right_top(), k.left_bottom(), k.right_bottom()]
                    .into_iter()
                    .map(|p| p.to_vec2().dot(raus))
                    .fold(f32::NEG_INFINITY, f32::max)
            });
            let blase = fuss.max(rand + m.abstand + tiefe);
            let ort = |i: usize, weit: f32| linien[i].0 + raus * (weit - fuss);
            let nr = |x: &Achse| v.iter().position(|y| y.id == x.id).unwrap_or(0);
            let mut davor: Option<Pos2> = None;
            for (i, x) in v.iter().enumerate() {
                let mut c = ort(i, blase);
                // Eng liegende Achsen: Blase eine Reihe weiter nach außen.
                if davor.is_some_and(|d| d.distance(c) < m.radius * 2.1) {
                    c += raus * m.radius * 2.2;
                }
                davor = Some(c);
                out.push(Zeichen::Linie { achse: x.id, a: c - raus * m.radius, b: linien[i].1, zwischen: x.zwischen });
                out.push(Zeichen::Blase { achse: x.id, ort: c, name: x.name.clone() });
            }
            for (k, kette) in ketten.iter().enumerate() {
                let weit = blase - m.radius - m.reihe * (k as f32 + 0.6);
                for (von, bis, wert) in kette {
                    out.push(Zeichen::Mass { a: ort(nr(von), weit), b: ort(nr(bis), weit), wert: *wert });
                }
            }
        }
    }
    out
}

/// Strichpunktlinie als Folge kurzer Strecken, begrenzt auf `sicht`.
fn strichpunkt(a: Pos2, b: Pos2, einheit: f32, sicht: Option<Rect>) -> Vec<[Pos2; 2]> {
    let lang = a.distance(b);
    let (mut von, mut bis) = (0f32, lang);
    if lang < 1e-3 {
        return Vec::new();
    }
    let u = (b - a) / lang;
    if let Some(k) = sicht {
        for (p, d, lo, hi) in [(a.x, u.x, k.left(), k.right()), (a.y, u.y, k.top(), k.bottom())] {
            if d.abs() < 1e-6 {
                if p < lo || p > hi {
                    return Vec::new();
                }
            } else {
                let (s, t) = ((lo - p) / d, (hi - p) / d);
                von = von.max(s.min(t));
                bis = bis.min(s.max(t));
            }
        }
    }
    let muster = [(0., 12.), (14.5, 16.)];
    let takt = 18.5 * einheit;
    let mut out = Vec::new();
    let mut n = (von / takt).floor() * takt;
    while n < bis && out.len() < 4000 {
        for (s, t) in muster {
            let (s, t) = ((n + s * einheit).max(von), (n + t * einheit).min(bis));
            if t > s {
                out.push([a + u * s, a + u * t]);
            }
        }
        n += takt;
    }
    out
}

fn farbe(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
/// Zwei Stellen, bei Millimetermaßen drei.
pub(crate) fn mass(v: f64) -> String {
    zahl(v, if (v * 100. - (v * 100.).round()).abs() > 1e-5 { 3 } else { 2 })
}

/// Zeichnet das Raster am Bildschirm. `hervor` ist die gewählte Achse.
pub(crate) fn malen(p: &Painter, z: &[Zeichen], hervor: Option<u32>, zart: bool) {
    let ton = |achse: u32| {
        if hervor == Some(achse) {
            crate::app::TEAL
        } else if zart {
            farbe(GRAU).gamma_multiply(0.75)
        } else {
            crate::app::TEAL.gamma_multiply(0.8)
        }
    };
    for x in z {
        match x {
            Zeichen::Linie { achse, a, b, zwischen } => {
                let dick = if hervor == Some(*achse) { 1.8f32 } else if *zwischen { 0.7 } else { 1. };
                for s in strichpunkt(*a, *b, 1., Some(p.clip_rect())) {
                    p.line_segment(s, Stroke::new(dick, ton(*achse)));
                }
            }
            Zeichen::Blase { achse, ort, name } => {
                let an = hervor == Some(*achse);
                p.circle(*ort, BILDSCHIRM.radius, if an { crate::app::TEAL } else { crate::app::WHITE }, Stroke::new(1.3f32, ton(*achse)));
                let g = if name.chars().count() > 2 { 9.5 } else { 12.5 };
                let schrift = if an { crate::app::WHITE } else { crate::app::INK };
                p.text(*ort, Align2::CENTER_CENTER, name, crate::app::sem(g), schrift);
            }
            Zeichen::Mass { a, b, wert } => {
                let (lang, u) = (a.distance(*b), (*b - *a).normalized());
                if lang < 4. {
                    continue;
                }
                let u = if u.x < -1e-3 || (u.x.abs() < 1e-3 && u.y > 0.) { -u } else { u };
                let quer = vec2(u.y, -u.x);
                let stift = Stroke::new(0.9f32, farbe(GRAU));
                p.line_segment([*a, *b], stift);
                for q in [a, b] {
                    let t = (u + quer) * 3.5;
                    p.line_segment([*q - t, *q + t], Stroke::new(1.2f32, farbe(TINTE)));
                }
                let t = p.layout_no_wrap(mass(*wert), FontId::proportional(11.5), crate::app::INK);
                let g = t.size();
                // Passt die Zahl nicht ins Feld, entfällt sie. Das Fenster nennt sie.
                if g.x + 4. > lang {
                    continue;
                }
                let mitte = *a + (*b - *a) * 0.5 + quer * (g.y * 0.5 + 1.);
                let ecke = mitte - u * (g.x * 0.5) + quer * (g.y * 0.5);
                let mut form = TextShape::new(ecke, t, crate::app::INK);
                form.angle = u.angle();
                p.add(form);
            }
        }
    }
}

/// Raster im gedruckten Grundriss. Blasen und Ketten stehen vor allem, was
/// schon gezeichnet ist.
pub(crate) fn drucken(d: &mut Drawing, book: &Book, m: &Meta, map: impl Fn(Pt) -> Pos2) {
    if book.achsen.raster.is_empty() {
        return;
    }
    let rahmen = Some(d.bounds()).filter(|r| r.is_finite());
    for z in zeichnung(&book.achsen, DRUCK, rahmen, map) {
        match z {
            Zeichen::Linie { a, b, zwischen, .. } => {
                for [s, t] in strichpunkt(a, b, 0.5, None) {
                    d.line(s, t, if zwischen { 0.13 } else { 0.18 }, GRAU);
                }
            }
            Zeichen::Blase { ort, name, .. } => papierblase(d, ort, &name),
            Zeichen::Mass { a, b, wert } => crate::planblatt::dimension(d, m, a, b, wert, None),
        }
    }
}
fn papierblase(d: &mut Drawing, ort: Pos2, name: &str) {
    d.circle(ort, DRUCK.radius, PAPIER, 0.);
    d.circle(ort, DRUCK.radius, TINTE, 0.25);
    let g = if name.chars().count() > 2 { 2.7 } else { 3.6 };
    d.text(ort.x, ort.y, name, g, TINTE, true, 0);
}

/// Achse, die eine Schnittlinie kreuzt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Station {
    pub achse: u32,
    pub name: String,
    /// Weg ab dem Anfang der Schnittlinie.
    pub weg: f64,
    /// Raster und Schar, falls die Achse rechtwinklig kreuzt. Nur zwischen
    /// solchen Achsen ist der Weg auch das Achsmaß.
    recht: Option<(u32, Schar)>,
}
fn feld(a: &Station, b: &Station) -> Option<f64> {
    (a.recht.is_some() && a.recht == b.recht).then_some(b.weg - a.weg)
}

/// Achsen quer zur Strecke von `a` nach `b`, in dieser Reihenfolge. Achsen
/// unter 10° Neigung zur Schnittlinie wären im Bild nicht lesbar.
pub(crate) fn stationen(book: &Book, a: Pt, b: Pt) -> Vec<Station> {
    let lang = a.dist(b);
    let u = (b - a) * lang.max(1e-9).recip();
    let mut v: Vec<Station> = book
        .achsen
        .alle()
        .filter_map(|(r, s, x, l)| {
            let steil = punktprodukt(l.n, u);
            let weg = -l.abstand(a) / steil;
            let ok = steil.abs() > 0.17 && (-GENAU..=lang + GENAU).contains(&weg) && l.daneben(a + u * weg);
            ok.then(|| Station {
                achse: x.id,
                name: x.name.clone(),
                weg,
                recht: (steil.abs() > 1. - 1e-9).then_some((r.id, s)),
            })
        })
        .collect();
    v.sort_by(|a, b| a.weg.total_cmp(&b.weg));
    v
}

/// Achsen im Schnittbild: Linie über alle Geschosse, Blase darüber und das
/// Achsmaß zwischen benachbarten Blasen.
pub(crate) fn schnitt_zeichnen(b: &mut Bild, book: &Book, [von, bis]: [Pt; 2], x: impl Fn(f64) -> f32, oben: f32, unten: f32) {
    const R: f32 = 8.5;
    let st = stationen(book, von, bis);
    let y = oben - 17.;
    for s in &st {
        let sx = x(s.weg);
        for [p, q] in strichpunkt(pos2(sx, y + R), pos2(sx, unten + 6.), 0.8, None) {
            b.line([p.x, p.y], [q.x, q.y], 0.7, GRAU);
        }
    }
    for w in st.windows(2) {
        let (l, r) = (x(w[0].weg) + R, x(w[1].weg) - R);
        let Some(m) = feld(&w[0], &w[1]).filter(|_| r - l > 4.) else { continue };
        let text = mass(m);
        let breit = text.chars().count() as f32 * 6.2 + 6.;
        let mitte = (l + r) * 0.5;
        // PLN-07: In einem schmalen Feld steht die Zahl neben der Linie.
        if r - l < breit {
            b.line([l, y], [r, y], 0.6, GRAU);
        } else {
            b.line([l, y], [mitte - breit * 0.5, y], 0.6, GRAU);
            b.line([mitte + breit * 0.5, y], [r, y], 0.6, GRAU);
        }
        let marke = b.marks.len();
        b.text(mitte, y - if r - l < breit { 15. } else { 0. }, text, 10.5, TINTE, false, 0);
        b.gruppe(marke, format!("achsmass:{}-{}", w[0].name, w[1].name), [mitte, y]);
    }
    for s in &st {
        let c = [x(s.weg), y];
        let marke = b.marks.len();
        b.circle(c, R, PAPIER, TINTE, 0.9);
        b.text(c[0], c[1], s.name.clone(), if s.name.chars().count() > 2 { 7. } else { 10. }, TINTE, true, 0);
        b.gruppe_fest(marke, c);
    }
}

/// Achsen in einer Ansicht. `achse` liefert Bildachse und Tiefe eines Punkts.
/// Sichtbar sind die Achsen, die in Blickrichtung laufen.
pub(crate) fn ansicht_zeichnen(d: &mut Drawing, book: &Book, achse: impl Fn(Pt) -> (f64, f64), x: impl Fn(f64) -> f32, englisch: bool) {
    let mut st: Vec<(f64, (u32, Schar), String)> = book
        .achsen
        .alle()
        .filter_map(|(r, s, a, l)| {
            let (p, q) = (achse(l.a).0, achse(l.b).0);
            ((p - q).abs() < 1e-6).then(|| (p, (r.id, s), a.name.clone()))
        })
        .collect();
    st.sort_by(|a, b| a.0.total_cmp(&b.0));
    let r = d.bounds();
    if st.is_empty() || !r.is_finite() {
        return;
    }
    let y = r.top() - 9.;
    let rad = DRUCK.radius;
    for (s, _, _) in &st {
        for [p, q] in strichpunkt(pos2(x(*s), y + rad), pos2(x(*s), r.bottom() + 2.), 0.5, None) {
            d.line(p, q, 0.15, GRAU);
        }
    }
    for w in st.windows(2) {
        let (l, r) = (x(w[0].0) + rad, x(w[1].0) - rad);
        let mut text = mass(w[1].0 - w[0].0);
        if englisch {
            text = text.replace(',', ".");
        }
        let breit = crate::planblatt::width(&text, 2.65, false) + 1.6;
        if w[0].1 != w[1].1 || r - l < breit {
            continue;
        }
        let mitte = (l + r) * 0.5;
        d.line(pos2(l, y), pos2(mitte - breit * 0.5, y), 0.15, GRAU);
        d.line(pos2(mitte + breit * 0.5, y), pos2(r, y), 0.15, GRAU);
        d.text(mitte, y, text, 2.65, TINTE, false, 0);
    }
    for (s, _, name) in &st {
        papierblase(d, pos2(x(*s), y), name);
    }
}

/// Fußbodenhöhe, auf der die Achsen in 3D liegen: das unterste Geschoss oder
/// im Einzelgeschoss das gezeigte.
fn boden(book: &Book, gap: f64, einzeln: Option<usize>) -> f64 {
    let i = einzeln.unwrap_or(0);
    book.house.as_ref().map_or(0., |h| h.z(i)) + gap * i as f64
}
/// Achslinien als schmale Streifen am Boden der 3D-Ansicht.
pub(crate) fn flaechen(book: &Book, gap: f64, einzeln: Option<usize>, mut f: impl FnMut([(Pt, f64); 3], [u8; 3])) {
    const BREITE: f64 = 0.03;
    let z = boden(book, gap, einzeln) + 0.01;
    for (_, _, _, l) in book.achsen.alle() {
        let (a, b) = (pos2(l.a.x as f32, l.a.y as f32), pos2(l.b.x as f32, l.b.y as f32));
        let q = l.n * (BREITE * 0.5);
        for [s, t] in strichpunkt(a, b, 0.07, None) {
            let (s, t) = (Pt::new(s.x as f64, s.y as f64), Pt::new(t.x as f64, t.y as f64));
            let e = [s - q, t - q, t + q, s + q].map(|p| (p, z));
            // Beide Seiten, damit der Streifen auch von unten sichtbar bleibt.
            for tri in [[e[0], e[1], e[2]], [e[0], e[2], e[3]], [e[2], e[1], e[0]], [e[3], e[2], e[0]]] {
                f(tri, FARBE_3D);
            }
        }
    }
}

/// Blasen und Achsmaße über dem 3D-Bild. `bild` projiziert einen Punkt. Je
/// Schar gilt das Ende der Achsen, das dem Betrachter näher liegt.
pub(crate) fn blasen_3d(p: &Painter, book: &Book, gap: f64, einzeln: Option<usize>, bild: impl Fn(Pt, f64) -> Pos2) {
    let z = boden(book, gap, einzeln) + 0.01;
    for r in &book.achsen.raster {
        for s in Schar::BEIDE {
            let enden: Vec<(Pos2, Pos2)> = r
                .schar(s)
                .iter()
                .map(|x| r.linie(s, x.lage))
                .map(|l| (bild(l.a, z), bild(l.b, z)))
                .collect();
            let summe = enden.iter().fold(Vec2::ZERO, |v, (a, b)| v + (*a - *b));
            let orte: Vec<Pos2> = enden.iter().map(|(a, b)| if summe.y >= 0. { *a } else { *b }).collect();
            for (w, (_, _, wert)) in orte.windows(2).zip(r.felder(s, false)) {
                let text = mass(wert);
                if w[0].distance(w[1]) < 30. + text.len() as f32 * 6. {
                    continue;
                }
                p.line_segment([w[0], w[1]], Stroke::new(0.8f32, farbe(GRAU)));
                let g = p.layout_no_wrap(text, FontId::proportional(11.), crate::app::INK);
                let k = Rect::from_center_size(w[0] + (w[1] - w[0]) * 0.5, g.size() + vec2(6., 2.));
                p.rect_filled(k, 3, crate::app::WHITE.gamma_multiply(0.85));
                p.galley(k.min + vec2(3., 1.), g, crate::app::INK);
            }
            for (x, c) in r.schar(s).iter().zip(&orte) {
                p.circle(*c, 10.5, crate::app::WHITE, Stroke::new(1.2f32, farbe(TINTE)));
                let g = if x.name.chars().count() > 2 { 8.5 } else { 11.5 };
                p.text(*c, Align2::CENTER_CENTER, &x.name, crate::app::sem(g), crate::app::INK);
            }
        }
    }
}

/// Liste der Achsen mit Lage, Feld und gebundenen Bauteilen.
pub(crate) fn tabelle(doc: &Doc, book: &Book, m: &Meta) -> Option<crate::mengen::Table> {
    let a = &book.achsen;
    if a.raster.is_empty() {
        return None;
    }
    let n = |v: f64| if m.lang == 2 { mass(v).replace(',', ".") } else { mass(v) };
    let da = orte(doc, book);
    let zaehle = |id: u32, passt: fn(&Glied) -> bool| {
        let k = a.bindungen.iter().filter(|(g, b)| passt(g) && da.contains_key(*g) && b.achsen().any(|x| x == id)).count();
        k.to_string()
    };
    let mut rows = Vec::new();
    for r in &a.raster {
        for s in Schar::BEIDE {
            let felder = r.felder(s, false);
            for (i, x) in r.schar(s).iter().enumerate() {
                rows.push(vec![
                    r.name.clone(),
                    x.name.clone(),
                    n(x.lage),
                    felder.get(i).map_or(String::new(), |f| n(f.2)),
                    zaehle(x.id, |g| matches!(g, Glied::Wand(_))),
                    zaehle(x.id, |g| matches!(g, Glied::Stuetze(_))),
                    zaehle(x.id, |g| matches!(g, Glied::Traeger(_))),
                    zaehle(x.id, |g| matches!(g, Glied::Fundament(_))),
                ]);
            }
        }
    }
    Some(crate::mengen::Table {
        title: m.t("Achsraster", "Griglia degli assi", "Structural grid", "Trame d’axes").into(),
        columns: [
            m.t("Raster", "Griglia", "Grid", "Trame"),
            m.t("Achse", "Asse", "Axis", "Axe"),
            m.t("Lage m", "Posizione m", "Position m", "Position m"),
            m.t("Feld m", "Campata m", "Bay m", "Travée m"),
            m.t("Wände", "Pareti", "Walls", "Murs"),
            m.t("Stützen", "Pilastri", "Columns", "Poteaux"),
            m.t("Träger", "Travi", "Beams", "Poutres"),
            m.t("Fundamente", "Fondazioni", "Footings", "Fondations"),
        ]
        .map(String::from)
        .to_vec(),
        rows,
        info: m
            .t(
                "Lage ab dem Ursprung des Rasters. Feld bis zur nächsten Achse. Bauteile zählen an jeder Achse, an der sie hängen.",
                "Posizione dall’origine della griglia. Campata fino all’asse successivo. Gli elementi contano per ogni asse a cui sono vincolati.",
                "Position from the grid origin. Bay to the next axis. Elements count at every axis they are tied to.",
                "Position depuis l’origine de la trame. Travée jusqu’à l’axe suivant. Les éléments comptent pour chaque axe auquel ils sont liés.",
            )
            .into(),
    })
}
