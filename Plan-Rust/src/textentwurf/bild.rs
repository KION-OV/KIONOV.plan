//! KI-08 · Abbildungen für den Prüfbericht, nur auf Verlangen:
//!
//! `KI08_BILDER=Ordner cargo test textentwurf::bild -- --ignored`
//!
//! Die Grundrisse zeigen das gebaute Modell und nicht die Maße des Entwurfs.
use super::{
    bauen::{varianten, Fertig},
    Angaben, Verstaendnis,
};
use crate::{
    app::Plan,
    kern::Kind,
    mitrechnung::{
        entscheidung::{
            lauf,
            vergleich::{fachname, Lage, FAECHER},
        },
        rechner, Abbruch, Modellstand,
    },
};
use eframe::egui::{epaint::Primitive, Context, ImageData, RawInput, Rect, TextureId};
use std::{collections::HashMap, fmt::Write, path::PathBuf};

const TEXT: &str = "Mehrfamilienhaus mit sechs Wohnungen, zwei davon barrierefrei, Hanglage, Holzbau";

fn ordner() -> PathBuf {
    let p = PathBuf::from(std::env::var("KI08_BILDER").expect("KI08_BILDER nennt den Zielordner"));
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// Alle Geschosse einer Variante untereinander, 1 m = 24 Punkte.
fn grundrisse(f: &Fertig) -> String {
    const M: f64 = 24.;
    let h = f.book.house.as_ref().unwrap();
    let r = crate::einheiten::rechnen(&f.doc, &f.book);
    let hoch = (f.entwurf.tiefe + 3.4) * M;
    let breite = (f.entwurf.breite + 2.) * M;
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {breite:.0} {:.0}\" font-family=\"sans-serif\" fill=\"#112033\">\n<title>{}</title>\n<rect width=\"100%\" height=\"100%\" fill=\"#fff\"/>\n",
        hoch * h.levels.len() as f64 + 10.,
        f.entwurf.name
    );
    for (reihe, ix) in (0..h.levels.len()).rev().enumerate() {
        let (dx, dy) = (M, reihe as f64 * hoch + 1.9 * M);
        let p = |x: f64, y: f64| (dx + x * M, dy + y * M);
        let d = h.doc(&f.doc, ix);
        let (x, y) = p(-0.2, -0.75);
        let _ = writeln!(s, "<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"14\" font-weight=\"600\">{}</text>", f.entwurf.geschossname(ix));
        for i in d.items.iter().filter(|i| i.kind == Kind::Wall || i.kind.is_opening()) {
            let ((ax, ay), (bx, by)) = (p(i.a.x, i.a.y), p(i.b.x, i.b.y));
            let (farbe, dick, ende) = match i.kind {
                Kind::Wall => ("#112033", i.thick * M, "square"),
                Kind::Window => ("#8fdbe8", i.thick * M, "butt"),
                _ => ("#ffffff", i.thick * M, "butt"),
            };
            let _ = writeln!(s, "<path d=\"M{ax:.1} {ay:.1}L{bx:.1} {by:.1}\" stroke=\"{farbe}\" stroke-width=\"{dick:.1}\" stroke-linecap=\"{ende}\"/>");
        }
        for q in r.raeume.iter().filter(|q| q.ebene == ix && q.flaeche > 1.9) {
            let name = f.entwurf.geschosse[ix].raeume.iter().find(|g| g.nummer == q.nummer);
            let (x, y) = name.map_or(p(q.mitte.x, q.mitte.y), |g| p(g.punkt.x, g.punkt.y));
            let kurz = name.map_or("", |g| g.name.split([',', ' ']).next().unwrap_or(""));
            let _ = writeln!(
                s,
                "<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"8\" text-anchor=\"middle\">{kurz}<tspan x=\"{x:.1}\" dy=\"10\">{} m²</tspan></text>",
                super::zahl(q.flaeche, 1)
            );
        }
    }
    s.push_str("</svg>\n");
    s
}

/// Malt ein Bild der Oberfläche ohne Grafikkarte. Genügt zur Sichtprüfung.
type Texturen = HashMap<TextureId, image::RgbaImage>;
fn malen(c: &Context, p: &mut Plan, texturen: &mut Texturen, groesse: [usize; 2]) -> image::RgbaImage {
    let mut letzte = None;
    for _ in 0..4 {
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Default::default(), [groesse[0] as f32, groesse[1] as f32].into())),
            ..Default::default()
        };
        let aus = c.run(eingabe, |c| p.ui(c));
        for (id, delta) in &aus.textures_delta.set {
            let [w, h] = delta.image.size();
            let punkte: Vec<[u8; 4]> = match &delta.image {
                ImageData::Color(i) => i.pixels.iter().map(|q| q.to_array()).collect(),
                ImageData::Font(i) => i.srgba_pixels(None).map(|q| q.to_array()).collect(),
            };
            let (x0, y0) = delta.pos.map_or((0, 0), |q| (q[0], q[1]));
            let ziel = texturen.entry(*id).or_default();
            if delta.pos.is_none() {
                *ziel = image::RgbaImage::new(w as u32, h as u32);
            }
            for (i, q) in punkte.into_iter().enumerate() {
                ziel.put_pixel((x0 + i % w) as u32, (y0 + i / w) as u32, image::Rgba(q));
            }
        }
        letzte = Some(aus);
    }
    let aus = letzte.unwrap();
    let mut bild = image::RgbaImage::from_pixel(groesse[0] as u32, groesse[1] as u32, image::Rgba([247, 248, 250, 255]));
    for teil in c.tessellate(aus.shapes, aus.pixels_per_point) {
        let Primitive::Mesh(m) = teil.primitive else { continue };
        let Some(t) = texturen.get(&m.texture_id) else { continue };
        let k = teil.clip_rect;
        for d in m.indices.chunks_exact(3) {
            let [a, b, e] = [d[0], d[1], d[2]].map(|i| m.vertices[i as usize]);
            let kreuz = |p: [f32; 2], q: [f32; 2], x: f32, y: f32| (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
            let [pa, pb, pe] = [a, b, e].map(|v| [v.pos.x, v.pos.y]);
            let ganz = kreuz(pa, pb, pe[0], pe[1]);
            if ganz.abs() < 1e-6 {
                continue;
            }
            let grenze = |i: usize, von: f32, bis: f32, max: usize| {
                let lo = pa[i].min(pb[i]).min(pe[i]).max(von).max(0.).floor() as u32;
                let hi = (pa[i].max(pb[i]).max(pe[i]).min(bis).ceil().max(0.) as u32).min(max as u32);
                lo..hi
            };
            for y in grenze(1, k.min.y, k.max.y, groesse[1]) {
                for x in grenze(0, k.min.x, k.max.x, groesse[0]) {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let g = [kreuz(pb, pe, fx, fy) / ganz, kreuz(pe, pa, fx, fy) / ganz, kreuz(pa, pb, fx, fy) / ganz];
                    if g.iter().any(|v| *v < 0.) || !k.contains([fx, fy].into()) {
                        continue;
                    }
                    let misch = |f: &dyn Fn(usize) -> f32| g[0] * f(0) + g[1] * f(1) + g[2] * f(2);
                    let v = [a, b, e];
                    let u = misch(&|i| v[i].uv.x) * t.width() as f32;
                    let w = misch(&|i| v[i].uv.y) * t.height() as f32;
                    let q = t.get_pixel((u as u32).min(t.width() - 1), (w as u32).min(t.height() - 1)).0;
                    let farbe = |j: usize| misch(&|i| v[i].color.to_array()[j] as f32) * q[j] as f32 / 255.;
                    let deckung = farbe(3) / 255.;
                    let alt = bild.get_pixel(x, y).0;
                    let neu = |j: usize| (farbe(j) + alt[j] as f32 * (1. - deckung)).clamp(0., 255.) as u8;
                    bild.put_pixel(x, y, image::Rgba([neu(0), neu(1), neu(2), 255]));
                }
            }
        }
    }
    bild
}

#[test]
#[ignore = "schreibt Abbildungen für den Prüfbericht"]
fn abbildungen() {
    let ziel = ordner();
    let keine = Angaben::default();
    let v = Verstaendnis::neu(TEXT, &keine, &keine).unwrap();
    let mut blatt = String::from("Gebaeude;Gruppe;Angabe;Wert\n");
    for f in varianten(&v).unwrap() {
        let kurz = format!("{:?}", f.entwurf.typ);
        std::fs::write(ziel.join(format!("{kurz}.svg")), grundrisse(&f)).unwrap();
        for (gruppe, zeilen) in
            [("Flächen", f.bilanz.flaechen()), ("Raumprogramm", f.bilanz.programm()), ("Tageslicht", f.bilanz.tageslicht())]
        {
            for (t, w) in zeilen {
                let _ = writeln!(blatt, "{kurz};{gruppe};{t};{w}");
            }
        }
        let m = Modellstand { doc: f.doc.clone(), book: f.book.clone(), revision: [1, 1] };
        let g = lauf::rechnen(&m, &rechner(), &Abbruch::default()).unwrap();
        for fach in FAECHER {
            let titel = fachname(fach);
            match g.lage(fach) {
                Lage::Da(s) | Lage::Offen(s) => {
                    for k in &s.werte {
                        let _ = writeln!(blatt, "{kurz};{titel};{};{} {}", k.name, super::zahl(k.wert, 1), k.einheit);
                    }
                    for m in &s.meldungen {
                        let _ = writeln!(blatt, "{kurz};{titel};Meldung;{}", m.text);
                    }
                    for o in &s.offen {
                        let _ = writeln!(blatt, "{kurz};{titel};offen;{o}");
                    }
                }
                Lage::Fehler(t) => {
                    let _ = writeln!(blatt, "{kurz};{titel};Fehler;{t}");
                }
                _ => {}
            }
        }
    }
    std::fs::write(ziel.join("Bilanz.csv"), blatt).unwrap();

    let c = Context::default();
    let mut texturen = Texturen::new();
    let mut p = Box::new(Plan::new(&c));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.textentwurf_oeffnen();
    p.textentwurf_schreiben(TEXT);
    malen(&c, &mut p, &mut texturen, [1440, 900]).save(ziel.join("1-Annahmen.png")).unwrap();
    p.textentwurf_starten(&c).unwrap();
    p.textentwurf_warten();
    malen(&c, &mut p, &mut texturen, [1440, 900]).save(ziel.join("2-Varianten.png")).unwrap();
    malen(&c, &mut p, &mut texturen, [1280, 720]).save(ziel.join("3-Varianten-1280.png")).unwrap();
    malen(&c, &mut p, &mut texturen, [720, 900]).save(ziel.join("4-Schmal.png")).unwrap();
    p.textentwurf_ganz_uebernehmen(0).unwrap();
    malen(&c, &mut p, &mut texturen, [1440, 900]).save(ziel.join("5-Uebernommen.png")).unwrap();
}
