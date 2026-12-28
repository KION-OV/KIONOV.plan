//! Planblatt „Gründach“: je begrüntem Dach eine maßstäbliche Aufsicht auf A3
//! mit Schichten, Streifen, Abläufen, Eigenlast und offenen Punkten.
use super::*;
use crate::ausgabe::Meta;
use crate::baukoerper::dach::{linien, Linienart};
use crate::planblatt::{document, width, Drawing, Page};
use crate::trinkwasser::block::Stufe;
use eframe::egui::{pos2, Pos2, Rect};
use ergebnis::zahl;

const BLATT: (f32, f32) = (420., 297.);
/// Zeichenfläche in Millimetern.
const FELD_MM: Rect = Rect { min: pos2(24., 26.), max: pos2(288., 272.) };
const RECHTS: f32 = 300.;
const SPALTE: f32 = 108.;
const MASSSTAEBE: [u32; 6] = [20, 50, 100, 200, 500, 1000];
const TINTE: u32 = 0x1c2b33;
const GRAU: u32 = 0x5e6b73;
const BLAU: u32 = 0x3468a8;
const ROT: u32 = 0xa8321f;

fn rgb([r, g, b]: [u8; 3]) -> u32 {
    (r as u32) << 16 | (g as u32) << 8 | b as u32
}
/// Mit Weiß aufgehellt, damit Beschriftung und Linien lesbar bleiben.
fn hell(c: [u8; 3]) -> u32 {
    rgb(c.map(|v| 255 - (255 - v) / 2))
}

/// Alle begrünten Dächer als ein PDF. `None` ohne Begrünung.
pub(super) fn pdf(b: &Book) -> R<Option<Vec<u8>>> {
    let mut seiten = Vec::new();
    for g in alle(b).iter().filter(|g| !g.felder.is_empty()) {
        seiten.push(blatt(&b.meta, dach(b, &g.dach)?, g, &auswerten(b, g)?)?);
    }
    if seiten.is_empty() {
        return Ok(None);
    }
    document(seiten).map(Some)
}

/// Bricht einen Text auf die Spaltenbreite um und liefert die nächste Zeile.
fn absatz(z: &mut Drawing, y: f32, text: &str, groesse: f32, farbe: u32, fett: bool) -> f32 {
    let mut y = y;
    let mut zeile = String::new();
    let mut schreibe = |zeile: &mut String, y: &mut f32| {
        z.text(RECHTS, *y, std::mem::take(zeile), groesse, farbe, fett, -1);
        *y += groesse * 1.45;
    };
    for wort in text.split_whitespace() {
        let probe = if zeile.is_empty() { wort.to_string() } else { format!("{zeile} {wort}") };
        if !zeile.is_empty() && width(&probe, groesse, fett) > SPALTE {
            schreibe(&mut zeile, &mut y);
            zeile = wort.into();
        } else {
            zeile = probe;
        }
    }
    if !zeile.is_empty() {
        schreibe(&mut zeile, &mut y);
    }
    y
}

fn blatt(m: &Meta, d: &Dach, g: &Gruendach, e: &Ergebnis) -> R<Page> {
    let a = &e.aufteilung;
    let punkte = || a.dach.iter().flat_map(|f| f.ring.iter().copied()).chain(d.umriss.iter().copied());
    let lo = punkte().reduce(|a, b| Pt::new(a.x.min(b.x), a.y.min(b.y))).ok_or("Das Dach hat keine Fläche.")?;
    let hi = punkte().reduce(|a, b| Pt::new(a.x.max(b.x), a.y.max(b.y))).ok_or("Das Dach hat keine Fläche.")?;
    let gross = hi - lo;
    let passt = |s: &u32| gross.x * 1000. / *s as f64 <= FELD_MM.width() as f64 && gross.y * 1000. / *s as f64 <= FELD_MM.height() as f64;
    let massstab = MASSSTAEBE.into_iter().find(passt).ok_or("Das Dach ist für ein Blatt A3 zu groß.")?;
    let mm = 1000. / massstab as f64;
    let mitte = (lo + hi) * 0.5;
    let map = |p: Pt| -> Pos2 {
        let q = (p - mitte) * mm;
        pos2(FELD_MM.center().x + q.x as f32, FELD_MM.center().y + q.y as f32)
    };
    let mut z = Drawing::default();

    // Flächen. Der Rand in derselben Farbe schließt die Fugen im PDF.
    let fuellen = |z: &mut Drawing, b: Bereich, farbe: u32| {
        for s in a.in_bereich(b) {
            let mut r: Vec<Pos2> = s.ring.iter().map(|p| map(*p)).collect();
            z.path(r.clone(), farbe, 0.);
            r.push(r[0]);
            z.path(r, farbe, 0.08);
        }
    };
    fuellen(&mut z, Bereich::Kies, hell(ansicht::KIES));
    for (i, f) in g.felder.iter().enumerate() {
        fuellen(&mut z, Bereich::Feld(i), hell(ansicht::farbe(f.art)));
    }
    // Kies auch im Schwarzweißdruck erkennbar: Punkte in 3 mm Teilung.
    let schritt = 3. / mm;
    for s in a.in_bereich(Bereich::Kies) {
        let (u, o) = s.ring.iter().fold((s.ring[0], s.ring[0]), |(u, o), p| {
            (Pt::new(u.x.min(p.x), u.y.min(p.y)), Pt::new(o.x.max(p.x), o.y.max(p.y)))
        });
        let reihe = |von: f64, bis: f64| (von / schritt).ceil() as i64..=(bis / schritt).floor() as i64;
        for j in reihe(u.y, o.y) {
            for i in reihe(u.x, o.x) {
                let p = Pt::new(i as f64 * schritt, j as f64 * schritt);
                if crate::baukoerper::dach::innen(&s.ring, p) {
                    z.circle(map(p), 0.22, GRAU, 0.12);
                }
            }
        }
    }
    for i in 0..g.felder.len() {
        for (_, p, q) in a.rand(Bereich::Feld(i)) {
            z.line(map(p), map(q), 0.25, TINTE);
        }
    }
    for (i, f) in g.felder.iter().enumerate() {
        for s in f.schwellen.map_or(Vec::new(), |s| a.schwellen(i, s.abstand)) {
            strichlinie(&mut z, map(s.a), map(s.b), 0.35, TINTE);
        }
    }
    for l in linien(&a.dach) {
        let w = if matches!(l.art, Linienart::First | Linienart::Knick | Linienart::Grat | Linienart::Kehle) { 0.25 } else { 0.5 };
        z.line(map(l.a), map(l.b), w, TINTE);
    }
    if d.attika.is_some() {
        let mut r: Vec<Pos2> = d.umriss.iter().map(|p| map(*p)).collect();
        r.push(r[0]);
        z.path(r, TINTE, 0.5);
        // Innenkante der Attika ringsum gleich stark, auch an der Tiefseite.
        for (_, _, p, q) in a.dachkanten() {
            z.line(map(p), map(q), 0.5, TINTE);
        }
    } else if g.rand.is_some() {
        for (_, _, p, q) in a.dachkanten() {
            z.line(map(p), map(q), 0.9, TINTE);
        }
    }
    for x in &d.gauben {
        let mut r: Vec<Pos2> = x.rahmen(d)?.ecken().map(map).to_vec();
        z.path(r.clone(), 0xffffff, 0.);
        r.push(r[0]);
        z.path(r, TINTE, 0.35);
    }
    for x in &g.durchdringungen {
        let r: Vec<Pos2> = x.ring(0.).into_iter().map(map).collect();
        z.path(r.clone(), 0xffffff, 0.);
        z.line(r[0], r[2], 0.18, GRAU);
        z.line(r[1], r[3], 0.18, GRAU);
        z.path([&r[..], &r[..1]].concat(), TINTE, 0.35);
        schild(&mut z, pos2(map(x.ort).x, r[2].y + 3.), &x.name, 2.6, TINTE);
    }
    // BIM-24, BIM-26: Dacheinbauten und Wartungswege.
    for x in &a.fremd {
        let r: Vec<Pos2> = x.ring.iter().map(|q| map(*q)).collect();
        z.path(r.clone(), 0xffffff, 0.);
        let (farbe, breite) = if x.einbau { (TINTE, 0.35) } else { (GRAU, 0.18) };
        z.path([&r[..], &r[..1]].concat(), farbe, breite);
        let unten = r.iter().map(|q| q.y).fold(f32::MIN, f32::max);
        let mitte = r.iter().map(|q| q.x).sum::<f32>() / r.len() as f32;
        schild(&mut z, pos2(mitte, unten + 3.), &x.name, 2.6, TINTE);
    }
    for x in &d.ablaeufe {
        let p = map(x.ort);
        let r = x.durchmesser.map_or(1., |d| (d / 2000. * mm) as f32).max(0.8);
        z.circle(p, r, BLAU, 0.4);
        let text = x.durchmesser.map_or(x.name.clone(), |d| format!("{} · Ø {} mm", x.name, zahl(d, 0)));
        schild(&mut z, pos2(p.x, p.y - r - 3.), &text, 2.6, BLAU);
    }
    for (i, f) in g.felder.iter().enumerate() {
        let Some(q) = ansicht::schildpunkt(a, Bereich::Feld(i)) else { continue };
        let p = map(q);
        schild(&mut z, p, &f.name, 3.2, TINTE);
        let text = format!("{} mm · {} m²", zahl(f.schichten.dicke() * 1000., 0), zahl(a.grund(Bereich::Feld(i)), 2));
        schild(&mut z, pos2(p.x, p.y + 4.4), &text, 2.8, TINTE);
    }
    // Gesamtmaße.
    let (o, u) = (map(lo), map(hi));
    mass(&mut z, pos2(o.x, o.y - 7.), pos2(u.x, o.y - 7.), &format!("{} m", zahl(gross.x, 2)));
    mass(&mut z, pos2(o.x - 7., u.y), pos2(o.x - 7., o.y), &format!("{} m", zahl(gross.y, 2)));

    // Rechte Spalte.
    z.border(Rect::from_min_max(pos2(10., 10.), pos2(BLATT.0 - 10., BLATT.1 - 10.)), TINTE, 0.35);
    z.line(pos2(RECHTS - 5., 10.), pos2(RECHTS - 5., BLATT.1 - 10.), 0.35, TINTE);
    let mut y = absatz(&mut z, 18., "Gründach · Aufsicht", 5., TINTE, true);
    y = absatz(&mut z, y, &format!("{} · {}", m.project, d.name), 3.4, TINTE, false);
    y = absatz(&mut z, y, &format!("Maßstab 1:{massstab} · A3 · Index {}", m.revision), 3.2, GRAU, false);
    y += 3.;
    for (f, w) in g.felder.iter().zip(&e.felder) {
        y = absatz(&mut z, y, &format!("{} · {}", f.name, f.art.name()), 3.4, TINTE, true);
        for l in &w.lagen {
            y = absatz(&mut z, y, &format!("{} · {} mm · {} m³", l.name, zahl(l.mm, 0), zahl(l.volumen, 3)), 2.9, TINTE, false);
        }
        if let (Some(s), Some(w)) = (f.schwellen, w.schwellen) {
            let t = format!("Schubschwellen {} × {} mm, Abstand {} m, zusammen {} m", zahl(s.breite, 0), zahl(s.hoehe, 0), zahl(s.abstand, 2), zahl(w.laenge, 2));
            y = absatz(&mut z, y, &t, 2.9, TINTE, false);
        }
        y += 1.5;
    }
    y = absatz(&mut z, y, "Streifen und Rand", 3.4, TINTE, true);
    if g.kies > 0. {
        y = absatz(&mut z, y, &format!("Kies · {} mm · {} m²", zahl(g.kies, 0), zahl(e.kies, 2)), 2.9, TINTE, false);
    }
    for f in &DACH.felder[..3] {
        if let Some(w) = g.angaben.wert(f.key) {
            y = absatz(&mut z, y, &format!("{} · {} m", f.name, zahl(w, 2)), 2.9, TINTE, false);
        }
    }
    match (d.attika, g.rand) {
        (Some(_), _) => {
            if let Some(x) = e.attika {
                y = absatz(&mut z, y, &format!("Attika über Aufbau · {} cm", zahl(x * 100., 1)), 2.9, TINTE, false);
            }
        }
        (None, Some(r)) => {
            let t = format!("Randprofil {} × {} mm · {} m", zahl(r.breite, 1), zahl(r.hoehe, 0), zahl(e.dachkante, 2));
            y = absatz(&mut z, y, &t, 2.9, TINTE, false);
        }
        _ => {}
    }
    y += 1.5;
    y = absatz(&mut z, y, "Eigenlast", 3.4, TINTE, true);
    for (name, nass) in [("trocken", false), ("wassergesättigt", true)] {
        let w = e.last(nass).map_or("offen".into(), |v| format!("{} kN", zahl(v, 2)));
        y = absatz(&mut z, y, &format!("{name} · {w}"), 2.9, TINTE, false);
    }
    y += 1.5;
    let ende = BLATT.1 - 26.;
    if y > ende {
        return Err("Die begrünten Flächen brauchen mehr Platz als ein Blatt A3.".into());
    }
    if !e.meldungen.is_empty() {
        y = absatz(&mut z, y, "Offen und zu prüfen", 3.4, TINTE, true);
        for (i, x) in e.meldungen.iter().enumerate() {
            let text = format!("{} · {}", x.stufe.name(), x.text);
            // Platz für diesen Text und eine Zeile mit dem Rest.
            let zeilen = (width(&text, 2.7, false) / (SPALTE * 0.85)).ceil();
            if y + (zeilen + 1.) * 2.7 * 1.45 > ende {
                absatz(&mut z, y, &format!("und {} weitere, siehe Gruendach.txt", e.meldungen.len() - i), 2.7, ROT, false);
                break;
            }
            let farbe = if x.stufe == Stufe::Hinweis { GRAU } else { ROT };
            y = absatz(&mut z, y, &text, 2.7, farbe, false);
        }
    }
    absatz(&mut z, BLATT.1 - 20., "Entwurf. Kein Nachweis und keine fachliche Freigabe. Quellen der Kennwerte in Gruendach.txt.", 2.7, GRAU, false);
    Ok(Page { w: BLATT.0, h: BLATT.1, d: z })
}

/// Text mittig auf weißem Grund.
fn schild(z: &mut Drawing, p: Pos2, text: &str, groesse: f32, farbe: u32) {
    let b = width(text, groesse, false);
    z.fill(Rect::from_center_size(p, eframe::egui::vec2(b + 1.4, groesse * 1.4)), 0xffffff);
    z.text(p.x, p.y, text, groesse, farbe, false, 0);
}
fn strichlinie(z: &mut Drawing, a: Pos2, b: Pos2, w: f32, farbe: u32) {
    let l = a.distance(b);
    let n = (l / 4.).ceil().max(1.) as usize;
    for i in 0..n {
        let t = |x: f32| a + (b - a) * (x / n as f32);
        z.line(t(i as f32), t(i as f32 + 0.62), w, farbe);
    }
}
/// Maßlinie mit Schrägstrichen, Text mittig darüber oder links daneben.
fn mass(z: &mut Drawing, a: Pos2, b: Pos2, text: &str) {
    z.line(a, b, 0.18, TINTE);
    for p in [a, b] {
        z.line(p + eframe::egui::vec2(-1., 1.), p + eframe::egui::vec2(1., -1.), 0.35, TINTE);
    }
    let m = a + (b - a) * 0.5;
    if (a.y - b.y).abs() < 0.01 {
        z.text(m.x, m.y - 2.6, text, 3., TINTE, false, 0);
    } else {
        let drehung = -std::f32::consts::FRAC_PI_2;
        z.marks.push(crate::planblatt::Mark::Text(pos2(m.x - 2.6, m.y), text.into(), 3., TINTE, false, drehung));
    }
}
