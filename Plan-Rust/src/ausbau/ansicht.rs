//! Darstellung des Innenausbaus: Grundriss, 3D und Mengen. Der Schnitt liegt
//! bei den Schichtzellen in `schnittbild::ausbau`.
use super::geometrie::{self, dreiecke, inhalt, raender, Lage};
use super::*;
use crate::detail::Book;
use crate::kern::{Doc, Item};
use std::cell::RefCell;

/// Nur in der 3D-Ansicht: Abstand zur gleich hohen Geschossplatte.
pub(crate) const ANZEIGE_VERSATZ: f64 = 0.003;

type Ebene = Vec<(u32, R<Lage>)>;

thread_local! {
    /// Letzte Auswertung je Ebene für den Grundriss, der in jedem Bild zeichnet.
    static ZULETZT: RefCell<Option<(usize, Vec<Item>, Innenausbau, geometrie::Hoehen, geometrie::Rohbau, Ebene)>> = const { RefCell::new(None) };
}

/// Auswertung der Ebene mit Zwischenspeicher. Gleiche Wände, gleicher
/// Ausbau und gleiche Höhen liefern dasselbe Ergebnis.
pub(crate) fn ebene(doc: &Doc, book: &Book, ix: usize) -> Ebene {
    let Some(d) = geometrie::ebenen_doc(doc, book, ix) else {
        return vec![];
    };
    let h = geometrie::hoehen(doc, book, ix);
    let rb = geometrie::rohbau(d, book);
    ZULETZT.with(|z| {
        if let Some((i, items, a, hh, r, e)) = &*z.borrow() {
            if *i == ix && *hh == h && *a == book.ausbau && *items == d.items && *r == rb {
                return e.clone();
            }
        }
        let e = geometrie::auswerten(d, &book.ausbau, ix, h, &rb);
        *z.borrow_mut() = Some((ix, d.items.clone(), book.ausbau.clone(), h, rb, e.clone()));
        e
    })
}

/// Raumnummer und -name am Punkt aus dem Raumbuch, sonst die Fläche.
pub(crate) fn raumname(doc: &Doc, book: &Book, ix: usize, punkt: Pt) -> String {
    let Some(d) = geometrie::ebenen_doc(doc, book, ix) else {
        return String::new();
    };
    let rooms = crate::raeume::erkennen(d);
    let stamps = crate::raumdaten::stamps(book, ix, &rooms);
    rooms
        .iter()
        .zip(stamps)
        .filter(|(r, _)| crate::platte::decke::werkzeug::innen(&r.punkte, punkt))
        .min_by(|a, b| a.0.flaeche.total_cmp(&b.0.flaeche))
        .map(|(r, s)| {
            let t = [s.info.number.as_str(), s.info.name.as_str()]
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            if t.is_empty() {
                format!("Raum {} m²", komma(r.flaeche, 2))
            } else {
                format!("Raum {t}")
            }
        })
        .unwrap_or_else(|| "ohne Raum".into())
}

pub(crate) fn komma(v: f64, n: usize) -> String {
    format!("{v:.n$}").replace('.', ",")
}

fn ort_text(doc: &Doc, book: &Book, a: &Ausbau) -> String {
    match &a.ort {
        Ort::Raum { punkt } => raumname(doc, book, a.ebene, *punkt),
        Ort::Bereich { kontur } => format!("Bereich {} m²", komma(crate::platte::flaeche(kontur), 2)),
    }
}

/// Fläche einer Schicht für Mengen. Wandbekleidung als Ansichtsfläche.
pub(crate) fn schichtflaeche(l: &Lage, t: &geometrie::Teil) -> f64 {
    match l.art {
        Art::Wand => t.ansicht,
        _ => inhalt(&t.flaeche),
    }
}

/// Dreiecke aller Schichtkörper mit absoluter Höhe. Bei der Explosionsansicht
/// rückt jede Ebene um `gap` nach oben. `single` zeigt nur eine Ebene.
pub(crate) fn flaechen(doc: &Doc, book: &Book, gap: f64, single: Option<usize>, mut f: impl FnMut([(Pt, f64); 3], [u8; 3])) {
    if book.ausbau.is_empty() {
        return;
    }
    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len());
    for ix in (0..ebenen).filter(|i| single.is_none_or(|s| s == *i)) {
        for (_, l) in geometrie::ebene(doc, book, ix) {
            let Ok(l) = l else { continue };
            let dz = gap * ix as f64 + if l.art == Art::Boden { ANZEIGE_VERSATZ } else { 0. };
            for t in l.teile.iter().filter(|t| !t.stoff.hohl()) {
                // Wandbekleidung in Höhenscheiben, damit Fenster frei bleiben.
                for k in l.scheiben(t) {
                    koerper(&mut f, &k, t.stoff.rgb(), dz);
                }
            }
            for b in &l.laibungen {
                for k in &b.koerper {
                    koerper(&mut f, k, b.stoff.rgb(), dz);
                }
            }
        }
    }
}

/// Prisma mit Deckel, Boden und Mantel.
fn koerper(f: &mut impl FnMut([(Pt, f64); 3], [u8; 3]), k: &geometrie::Koerper, farbe: [u8; 3], dz: f64) {
    let (u, o) = (k.unten + dz, k.oben + dz);
    for tri in dreiecke(&k.flaeche) {
        f(tri.map(|p| (p, o)), farbe);
        f([(tri[0], u), (tri[2], u), (tri[1], u)], farbe);
    }
    let seite = farbe.map(|c| (c as f32 * 0.84) as u8);
    for (a, b) in raender(&k.flaeche) {
        f([(a, u), (b, u), (b, o)], seite);
        f([(a, u), (b, o), (a, o)], seite);
    }
}

/// Eine Mengenzeile je Bauteil und Schicht.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub ebene: usize,
    pub bauteil: String,
    pub schicht: String,
    pub stoff: Stoff,
    pub flaeche: f64,
    pub dicke: f64,
    /// Leer für Hohlräume.
    pub volumen: Option<f64>,
    pub hinweis: String,
}

pub(crate) fn mengenzeilen(doc: &Doc, book: &Book) -> Vec<Zeile> {
    let mut out = Vec::new();
    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len());
    for ix in 0..ebenen {
        let lagen = geometrie::ebene(doc, book, ix);
        for (id, r) in &lagen {
            let Some(a) = book.ausbau.get(*id) else { continue };
            let bauteil = format!("{} · {} {} · {}", a.name(), a.typ.id, a.typ.name, ort_text(doc, book, a));
            let l = match r {
                Ok(l) => l,
                Err(e) => {
                    out.push(Zeile {
                        ebene: ix,
                        bauteil,
                        schicht: String::new(),
                        stoff: Stoff::Hohlraum,
                        flaeche: 0.,
                        dicke: a.typ.dicke(),
                        volumen: None,
                        hinweis: e.clone(),
                    });
                    continue;
                }
            };
            let hinweis = match (l.art, &a.ort) {
                (Art::Wand, _) => {
                    let mut t = format!("Abwicklung {} m · Höhe {} m", komma(l.laenge, 2), komma(l.hoehen.decke - l.hoehen.rohdecke, 2));
                    if l.fenster > 0. {
                        t.push_str(&format!(" · Fenster −{} m²", komma(l.fenster, 2)));
                    }
                    if !l.hinweis.is_empty() {
                        t.push_str(&format!(" · {}", l.hinweis));
                    }
                    t
                }
                (_, Ort::Raum { punkt }) => {
                    let h = geometrie::raumhoehe(&lagen, l.hoehen, *punkt);
                    let mut t = format!("lichte Höhe {} m", komma(h.frei(), 3));
                    if l.art == Art::Boden && h.versatz.abs() > 5e-4 {
                        t.push_str(&format!(" · OK FF {:+.0} mm", h.versatz * 1000.));
                    }
                    t
                }
                _ => String::new(),
            };
            let n = l.teile.len();
            for t in &l.teile {
                let fl = schichtflaeche(l, t);
                out.push(Zeile {
                    ebene: ix,
                    bauteil: bauteil.clone(),
                    schicht: format!("{}/{} {}", t.schicht + 1, n, t.name),
                    stoff: t.stoff,
                    flaeche: fl,
                    dicke: t.dicke,
                    volumen: (!t.stoff.hohl()).then_some(fl * t.dicke),
                    hinweis: hinweis.clone(),
                });
            }
            // Laibungen je Material in einer Zeile.
            if !l.laibungen.is_empty() {
                let b = &l.laibungen[0];
                let flaeche: f64 = l.laibungen.iter().map(|b| b.flaeche).sum();
                let nur = l.laibungen.iter().filter(|b| b.nur_bruestung).count();
                let mut text = format!("{} Fensterlaibungen", l.laibungen.len());
                if nur > 0 {
                    text.push_str(&format!(" · {nur} nur Brüstung, Seiten und Sturz verputzt die Wand"));
                }
                out.push(Zeile {
                    ebene: ix,
                    bauteil: bauteil.clone(),
                    schicht: format!("Laibung {}", b.name),
                    stoff: b.stoff,
                    flaeche,
                    dicke: b.dicke,
                    volumen: Some(flaeche * b.dicke),
                    hinweis: text,
                });
            }
        }
    }
    out
}

pub(crate) fn tabelle(doc: &Doc, book: &Book, m: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    if book.ausbau.is_empty() {
        return None;
    }
    let zahl = |v: f64, n: usize| {
        let s = format!("{v:.n$}");
        if m.lang == 2 { s } else { s.replace('.', ",") }
    };
    let rows = mengenzeilen(doc, book)
        .into_iter()
        .map(|z| {
            vec![
                book.level_label(z.ebene, m.lang, false),
                z.bauteil,
                z.schicht,
                zahl(z.flaeche, 2),
                zahl(z.dicke * 1000., 1),
                z.volumen.map_or("–".into(), |v| zahl(v, 3)),
                z.hinweis,
                String::new(),
            ]
        })
        .collect();
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(crate::mengen::Table {
        title: s("Innenausbau", "Finiture interne", "Interior finishes", "Second œuvre"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Bauteil · Raum", "Elemento · Locale", "Element · Room", "Élément · Pièce"),
            s("Schicht", "Strato", "Layer", "Couche"),
            s("Fläche m²", "Superficie m²", "Area m²", "Surface m²"),
            s("Dicke mm", "Spessore mm", "Thickness mm", "Épaisseur mm"),
            s("Volumen m³", "Volume m³", "Volume m³", "Volume m³"),
            s("Kennwert", "Valore", "Value", "Valeur"),
            String::new(),
        ],
        rows,
        info: s(
            "Fußbodenaufbau auf der Rohdecke bis zur Wandinnenseite bzw. Bekleidung. Wandbekleidung als Abwicklung ohne Türbreiten × Höhe von OK Rohdecke bis UK Rohdecke, abzüglich Fenster. Hohlräume ohne Volumen.",
            "Sottofondo sul solaio grezzo fino al filo interno della parete o del rivestimento. Rivestimento a parete come sviluppo senza porte × altezza tra i solai grezzi, meno le finestre. Intercapedini senza volume.",
            "Floor build-up on the structural slab up to the inner wall face or lining. Wall lining as developed length without doors × height between structural slabs, less windows. Cavities without volume.",
            "Complexe de sol sur dalle brute jusqu'au nu intérieur du mur ou du doublage. Doublage en développé sans portes × hauteur entre dalles brutes, moins les fenêtres. Vides sans volume.",
        ),
    })
}

/// Grundriss: Bänder der Wandbekleidung gefüllt, Fußbodenaufbau als leichte
/// Fläche mit Kennung, Deckenbekleidung gestrichelt wie oberhalb der
/// Schnittebene. Verwaiste Zuordnungen rot am Bezugspunkt.
pub(crate) fn grundriss(
    p: &eframe::egui::Painter,
    doc: &Doc,
    book: &Book,
    ix: usize,
    gewaehlt: Option<Pt>,
    map: impl Fn(Pt) -> eframe::egui::Pos2,
) {
    use crate::app::{INK, RED, SUB, TEAL};
    use eframe::egui::{epaint::Mesh, Align2, Color32, FontId, Shape, Stroke};
    if book.ausbau.auf_ebene(ix).next().is_none() {
        return;
    }
    let farbe = |c: [u8; 3], a: f32| Color32::from_rgb(c[0], c[1], c[2]).gamma_multiply(a);
    let fuellen = |f: &geometrie::Flaeche, c: Color32| {
        let mut mesh = Mesh::default();
        for t in dreiecke(f) {
            let i = mesh.vertices.len() as u32;
            for q in t {
                mesh.colored_vertex(map(q), c);
            }
            mesh.add_triangle(i, i + 1, i + 2);
        }
        p.add(Shape::mesh(mesh));
    };
    let mitte = |f: &geometrie::Flaeche| {
        let (mut s, mut w) = (Pt::new(0., 0.), 0.);
        for t in dreiecke(f) {
            let a = crate::platte::flaeche(&t);
            s = s + (t[0] + t[1] + t[2]) * (a / 3.);
            w += a;
        }
        (w > 0.).then(|| s * w.recip())
    };
    let gewaehlt_in = |f: &geometrie::Flaeche| gewaehlt.is_some_and(|g| geometrie::strecken(f, g - Pt::new(1e-3, 0.), g + Pt::new(1e-3, 0.)).len() == 1);
    for (id, r) in ebene(doc, book, ix) {
        let Some(a) = book.ausbau.get(id) else { continue };
        match r {
            Ok(l) => {
                let an = gewaehlt_in(&l.umriss);
                let rand = if an { TEAL } else { SUB };
                match l.art {
                    Art::Wand => {
                        // Schnitthöhe 1 m über FFB: Fenster unterbrechen das Band.
                        let z = l.hoehen.ffb + 1.0;
                        for t in l.teile.iter().filter(|t| !t.stoff.hohl()) {
                            fuellen(&l.scheibe(&t.flaeche, z), farbe(t.stoff.rgb(), 0.95));
                        }
                        for b in &l.laibungen {
                            for k in b.koerper.iter().filter(|k| k.unten < z && k.oben > z) {
                                fuellen(&k.flaeche, farbe(b.stoff.rgb(), 0.95));
                                for (x, y) in raender(&k.flaeche) {
                                    p.line_segment([map(x), map(y)], Stroke::new(0.6_f32, SUB));
                                }
                            }
                        }
                        for (x, y) in raender(&l.scheibe(&l.umriss, z)) {
                            p.line_segment([map(x), map(y)], Stroke::new(if an { 1.4_f32 } else { 0.8 }, rand));
                        }
                    }
                    Art::Boden => {
                        let belag = l.teile.last().map_or([200, 200, 200], |t| t.stoff.rgb());
                        fuellen(&l.umriss, farbe(belag, 0.22));
                        if let Some(c) = mitte(&l.umriss) {
                            p.text(
                                map(c) + eframe::egui::vec2(0., 26.),
                                Align2::CENTER_CENTER,
                                format!("{} · {:.0} mm", a.typ.id, a.typ.dicke() * 1000.),
                                FontId::proportional(10.5),
                                if an { TEAL } else { INK.gamma_multiply(0.75) },
                            );
                        }
                    }
                    Art::Decke => {
                        for (x, y) in raender(&l.umriss) {
                            p.extend(Shape::dashed_line(&[map(x), map(y)], Stroke::new(if an { 1.6_f32 } else { 1.0 }, rand), 7., 5.));
                        }
                        if let Some(c) = mitte(&l.umriss) {
                            p.text(
                                map(c) + eframe::egui::vec2(0., 40.),
                                Align2::CENTER_CENTER,
                                format!("{} · UK −{:.0} mm", a.typ.id, a.typ.dicke() * 1000.),
                                FontId::proportional(10.5),
                                if an { TEAL } else { SUB },
                            );
                        }
                    }
                }
            }
            Err(e) => {
                let at = match &a.ort {
                    Ort::Raum { punkt } => *punkt,
                    Ort::Bereich { kontur } => kontur[0],
                };
                p.circle_stroke(map(at), 6., Stroke::new(1.8_f32, RED));
                p.text(
                    map(at) + eframe::egui::vec2(10., -10.),
                    Align2::LEFT_BOTTOM,
                    format!("{} · {}", a.name(), e),
                    FontId::proportional(10.5),
                    RED,
                );
            }
        }
    }
}
