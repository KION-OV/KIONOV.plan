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
    let rb = geometrie::rohbau_mit_oeffnungen(d, book, ix);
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
    let rooms = crate::raeume::im_modell(d, book);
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
        Art::Wand | Art::Sockel => t.ansicht,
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
            // HEI-03: Auf Wunsch bleiben die Rohre im beheizten Boden sichtbar.
            let ab = crate::fussbodenheizung::freigelegt(book, ix, &l);
            for t in l.teile.iter().filter(|t| !t.stoff.hohl() && t.unten < ab) {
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
            for (k, farbe) in linien3d(&l) {
                koerper(&mut f, &k, farbe, dz);
            }
        }
    }
}

/// BIM-41: Fugen des Rasters und Rand der Revisionsöffnungen als flache
/// Streifen auf der sichtbaren Seite. Nur Anzeige, ohne Menge.
fn linien3d(l: &Lage) -> Vec<(geometrie::Koerper, [u8; 3])> {
    let Some(z) = l.teile.last().map(|t| if l.art == Art::Boden { t.oben } else { t.unten }) else { return vec![] };
    let (unten, oben) = if l.art == Art::Boden { (z, z + 0.002) } else { (z - 0.002, z) };
    let streifen = |a: Pt, b: Pt, breit: f64| {
        let n = Pt::new(-(b.y - a.y), b.x - a.x) * (breit * 0.5 / a.dist(b).max(1e-9));
        geometrie::Koerper { flaeche: geometrie::aus_kontur(&[a - n, b - n, b + n, a + n]), unten, oben }
    };
    let fugen = l.felder.iter().flat_map(|f| &f.fugen).map(|(a, b)| (streifen(*a, *b, 0.012), [176, 182, 186]));
    let luken = l
        .luken
        .iter()
        .flat_map(|k| (0..4).map(move |i| (k.ecken[i], k.ecken[(i + 1) % 4])))
        .map(|(a, b)| (streifen(a, b, 0.03), [70, 95, 108]));
    fugen.chain(luken).collect()
}

/// Umriss einer Raumhöhe als Text, etwa „lichte Höhe 2,600 m“.
fn hoehentext(l: &Lage, lagen: &[(u32, R<Lage>)], punkt: Pt) -> String {
    let h = geometrie::raumhoehe(lagen, l.hoehen, punkt);
    let mut t = format!("lichte Höhe {} m", komma(h.frei(), 3));
    if l.art == Art::Boden && h.versatz.abs() > 5e-4 {
        t.push_str(&format!(" · OK FF {:+.0} mm", h.versatz * 1000.));
    }
    t
}

/// Prisma mit Deckel, Boden und Mantel.
pub(crate) fn koerper(f: &mut impl FnMut([(Pt, f64); 3], [u8; 3]), k: &geometrie::Koerper, farbe: [u8; 3], dz: f64) {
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
    /// BIM-41: Dauerhafte Kennung der Position, etwa „A-03/2“.
    pub kennung: String,
    /// Menge mit Einheit, an der eine Preisposition hängen kann.
    pub menge: f64,
    pub einheit: &'static str,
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
                        kennung: a.name(),
                        menge: 0.,
                        einheit: "m²",
                    });
                    continue;
                }
            };
            let hinweis = match (l.art, &a.ort) {
                (Art::Wand, _) => {
                    let mut t = format!("Abwicklung {} m · Höhe {} m", komma(l.laenge, 2), komma(l.teile.first().map_or(0., |t| t.oben - t.unten), 2));
                    if l.fenster > 0. {
                        t.push_str(&format!(" · Fenster −{} m²", komma(l.fenster, 2)));
                    }
                    if !l.hinweis.is_empty() {
                        t.push_str(&format!(" · {}", l.hinweis));
                    }
                    t
                }
                (Art::Sockel, _) => format!(
                    "Umfang {} m · Öffnungen −{} m · Höhe {} mm",
                    komma(l.umfang, 2),
                    komma(l.umfang - l.laenge, 2),
                    komma(l.teile.first().map_or(0., |t| t.oben - t.unten) * 1000., 0)
                ),
                (_, Ort::Raum { punkt }) if l.hinweis.is_empty() => hoehentext(l, &lagen, *punkt),
                (_, Ort::Raum { punkt }) => format!("{} · {}", hoehentext(l, &lagen, *punkt), l.hinweis),
                _ => l.hinweis.clone(),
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
                    kennung: format!("{}/{}", a.name(), t.schicht + 1),
                    menge: if l.art == Art::Sockel { l.laenge } else { fl },
                    einheit: if l.art == Art::Sockel { "m" } else { "m²" },
                });
            }
            // BIM-41: Felder und Revisionsöffnungen zählen als Stück.
            let deckschicht = l.teile.iter().rev().find(|t| !t.stoff.hohl());
            let mm = |v: [f64; 2]| format!("{} × {} mm", komma(v[0] * 1000., 0), komma(v[1] * 1000., 0));
            if let (Some(f), Some(t)) = (&l.felder, deckschicht) {
                out.push(Zeile {
                    ebene: ix,
                    bauteil: bauteil.clone(),
                    schicht: format!("Felder {}", mm(f.mass)),
                    stoff: t.stoff,
                    flaeche: inhalt(&l.umriss),
                    dicke: t.dicke,
                    volumen: None,
                    hinweis: format!("{} ganze Felder · {} Randfelder", f.ganz, f.rand),
                    kennung: format!("{}/F", a.name()),
                    menge: (f.ganz + f.rand) as f64,
                    einheit: "Stück",
                });
            }
            if let (false, Some(t)) = (l.luken.is_empty(), deckschicht) {
                out.push(Zeile {
                    ebene: ix,
                    bauteil: bauteil.clone(),
                    schicht: "Revisionsöffnungen".into(),
                    stoff: t.stoff,
                    flaeche: l.luken.iter().map(|k| k.mass[0] * k.mass[1]).sum(),
                    dicke: t.dicke,
                    volumen: None,
                    hinweis: l.luken.iter().map(|k| mm(k.mass)).collect::<Vec<_>>().join(" · "),
                    kennung: format!("{}/R", a.name()),
                    menge: l.luken.len() as f64,
                    einheit: "Stück",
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
                    kennung: format!("{}/L", a.name()),
                    menge: flaeche,
                    einheit: "m²",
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
    let einheit = |e: &'static str| if e == "Stück" { m.t("Stück", "pz.", "pcs", "pce") } else { e };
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
                format!("{} {}", zahl(z.menge, if z.einheit == "Stück" { 0 } else { 2 }), einheit(z.einheit)),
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
            s("Menge", "Quantità", "Quantity", "Quantité"),
        ],
        rows,
        info: s(
            "Fußbodenaufbau auf der Rohdecke bis zur Wandinnenseite bzw. Bekleidung. Wandbekleidung als Abwicklung ohne Türbreiten × Höhe von OK Rohdecke bis UK Rohdecke, abzüglich Fenster. Hohlräume ohne Volumen. Sockelleisten ohne Öffnungsbreiten. Eine Bekleidung mit eigener Höhe beginnt auf dem fertigen Fußboden.",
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
                let hoehe: f64 = l.teile.iter().map(|t| t.dicke).sum();
                // BIM-41: Fugen des Rasters, Revisionsöffnungen mit Diagonalen.
                for (x, y) in l.felder.iter().flat_map(|f| &f.fugen) {
                    p.line_segment([map(*x), map(*y)], Stroke::new(0.5_f32, SUB.gamma_multiply(0.55)));
                }
                for k in &l.luken {
                    let e = k.ecken.map(&map);
                    let s = Stroke::new(1.3_f32, if k.passt { rand } else { RED });
                    for (i, j) in [(0, 1), (1, 2), (2, 3), (3, 0), (0, 2), (1, 3)] {
                        p.line_segment([e[i], e[j]], s);
                    }
                }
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
                    Art::Sockel => {
                        fuellen(&l.umriss, farbe(l.teile.last().map_or([200; 3], |t| t.stoff.rgb()), 0.95));
                        for (x, y) in raender(&l.umriss) {
                            p.line_segment([map(x), map(y)], Stroke::new(if an { 1.2_f32 } else { 0.6 }, rand));
                        }
                    }
                    Art::Boden => {
                        let belag = l.teile.last().map_or([200, 200, 200], |t| t.stoff.rgb());
                        fuellen(&l.umriss, farbe(belag, 0.22));
                        if let Some(c) = mitte(&l.umriss) {
                            p.text(
                                map(c) + eframe::egui::vec2(0., 26.),
                                Align2::CENTER_CENTER,
                                format!("{} · {:.0} mm", a.typ.id, hoehe * 1000.),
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
                                format!("{} · UK −{:.0} mm", a.typ.id, hoehe * 1000.),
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
