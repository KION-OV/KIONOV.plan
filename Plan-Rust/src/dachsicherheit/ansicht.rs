//! Darstellung in der Dachaufsicht, Mengen und belegte Flächen für andere
//! Planungen auf demselben Dach.
use super::flaeche::*;
use super::koerper::{BLAU, GRAU, ORANGE};
use super::kontrolle::baender;
use super::*;
use crate::app::{sem, Plan, INK, RED, WHITE};
use crate::baukoerper::dach::daecher;
use crate::detail::Book;
use crate::kern::Doc;
use eframe::egui::{vec2, Color32, Galley, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::rc::Rc;
use std::sync::Arc;

pub(super) fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Wartungsweg oder Anschlagpunkt, die andere Planungen freihalten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Belegt {
    pub bauteil: String,
    pub name: String,
    /// Dachfläche nach Dachteil und Traufkante, beim Weg in der Mitte des
    /// Wegstücks. Ein Weg über den First belegt beide Seiten, maßgebend ist
    /// der Ring.
    pub teil: usize,
    pub kante: usize,
    /// Freizuhaltende Fläche im Grundriss. Beim Anschlagpunkt leer, solange
    /// der Freiraum nicht belegt ist.
    pub ring: Vec<Pt>,
    /// Lage des Anschlagpunkts.
    pub ort: Option<Pt>,
}

/// Flächen eines Dachs, die Wartungswege und Anschlagpunkte belegen. Gedacht
/// für die Belegung mit Solarmodulen und für die Begrünung.
pub(crate) fn belegte_flaechen(b: &Book, dach: &str) -> Vec<Belegt> {
    /// Ecken des Vielecks um den runden Freiraum.
    const ECKEN: usize = 24;
    let s = &b.dachsicherheit;
    let Some(h) = daecher(b).iter().find(|d| d.id == dach).and_then(|d| Haut::neu(d).ok()) else {
        return Vec::new();
    };
    let frei = s.grenze(dach, Grenze::Freiraum);
    let mut out = Vec::new();
    for t in s.bauteile.iter().filter(|t| t.dach == dach) {
        let mut neu = |(teil, kante), ring, ort| {
            out.push(Belegt { bauteil: t.id.clone(), name: t.name.clone(), teil, kante, ring, ort });
        };
        match &t.lage {
            Lage::Anschlagpunkt { ort } => {
                let Some(f) = h.flaeche_an(ort.ort) else { continue };
                // Das Vieleck umschließt den Kreis in der Dachfläche.
                let aussen = std::f64::consts::PI / ECKEN as f64;
                let ecke = |r: f64, i: usize| {
                    let w = std::f64::consts::TAU * i as f64 / ECKEN as f64;
                    let g = f.ebene.steigung();
                    let k = g.dist(Pt::default());
                    let auf = if k > 1e-12 { g * (1. / k) } else { Pt::new(0., 1.) };
                    let (x, y) = (w.cos() * r / aussen.cos(), w.sin() * r / aussen.cos());
                    ort.ort + Pt::new(-auf.y, auf.x) * x + auf * (y / 1f64.hypot(k))
                };
                let ring = frei.map_or(Vec::new(), |r| (0..ECKEN).map(|i| ecke(r, i)).collect());
                neu((f.teil, f.kante), ring, Some(ort.ort));
            }
            Lage::Wartungsweg { breite, punkte } => {
                let achse: Vec<Pt> = punkte.iter().map(|p| p.ort).collect();
                for (i, v) in baender(&h, &achse, *breite).into_iter().enumerate() {
                    let f = h.flaeche_an((achse[i] + achse[i + 1]) * 0.5);
                    let k = f.map_or((punkte[i].teil, punkte[i].kante), |f| (f.teil, f.kante));
                    neu(k, v.to_vec(), None);
                }
            }
            _ => {}
        }
    }
    out
}

/// Bauteile eines Dachs im Grundriss. `wahl` hebt eines hervor.
pub(super) fn malen(p: &Painter, d: &Dachstand, scale: f32, wahl: Option<&str>, map: impl Fn(Pt) -> Pos2) {
    let (orange, blau, grau) = (rgb(ORANGE), rgb(BLAU), rgb(GRAU));
    let stift = |id: &str, w: f32, farbe: Color32| {
        Stroke::new(if wahl == Some(id) { w + 2. } else { w }, farbe)
    };
    for w in &d.wege {
        for v in &w.baender {
            let e: Vec<Pos2> = v.iter().map(|q| map(*q)).collect();
            p.add(Shape::convex_polygon(e, grau.gamma_multiply(0.35), stift(&w.id, 1., grau)));
        }
        for u in &w.unterbrechungen {
            p.line_segment([map(u.von), map(u.bis)], Stroke::new((w.breite as f32 * scale * 0.5).clamp(3., 14.), RED));
        }
    }
    // Kurze Querstriche unterscheiden Geländer und Schneefang von Dachlinien.
    let quer = |a: Pos2, b: Pos2, s: Stroke, halb: f32| {
        let l = a.distance(b);
        let u = (b - a) / l.max(1e-3);
        let n = ((l / 14.) as usize).clamp(1, 400);
        for i in 0..=n {
            let q = a + (b - a) * (i as f32 / n as f32);
            p.line_segment([q - u.rot90() * halb, q + u.rot90() * halb], Stroke::new(1.2_f32, s.color));
        }
        p.line_segment([a, b], s);
    };
    for g in &d.gelaender {
        for r in &g.strecken {
            quer(map(r.von), map(r.bis), stift(&g.id, 2.5, orange), 4.);
        }
    }
    for f in &d.faenge {
        quer(map(f.von), map(f.bis), stift(&f.id, 2.5, blau), 3.);
    }
    for s in &d.seile {
        for w in s.ecken.windows(2) {
            p.extend(Shape::dashed_line(&[map(w[0]), map(w[1])], stift(&s.id, 2., orange), 7., 4.));
        }
    }
    for x in &d.punkte {
        let q = map(x.ort);
        let farbe = if x.gueltig { orange } else { RED };
        let r = (scale * 0.12).clamp(4., 8.);
        p.circle_filled(q, r, WHITE);
        p.circle_stroke(q, r, stift(&x.id, 2., farbe));
        for u in [vec2(r, 0.), vec2(0., r)] {
            p.line_segment([q - u, q + u], Stroke::new(1.5_f32, farbe));
        }
    }
    for (r, g, farbe) in schilder(p, d, scale, map) {
        p.rect_filled(r, 2, WHITE.gamma_multiply(0.9));
        p.galley(r.min + vec2(3., 1.), g, farbe);
    }
}

/// Namen der Bauteile. Im kleinen Maßstab fehlt der Platz dafür.
fn schilder(p: &Painter, d: &Dachstand, scale: f32, map: impl Fn(Pt) -> Pos2) -> Vec<(Rect, Arc<Galley>, Color32)> {
    if scale < 22. {
        return Vec::new();
    }
    let schild = |text: String, ort: Pos2, versatz: Vec2, farbe: Color32| {
        let g = p.layout_no_wrap(text, sem(10.5), farbe);
        let r = Rect::from_min_size(ort + versatz, g.size() + vec2(6., 2.));
        (r, g, farbe)
    };
    let mut out: Vec<_> =
        d.punkte.iter().map(|x| schild(x.name.clone(), map(x.ort), vec2(9., -7.), if x.gueltig { INK } else { RED })).collect();
    for w in &d.wege {
        if let Some(v) = w.baender.first() {
            let mitte = (v[0] + v[2]) * 0.5;
            out.push(schild(w.name.clone(), map(mitte), vec2(6., 6.), if w.unterbrechungen.is_empty() { INK } else { RED }));
        }
    }
    for f in &d.faenge {
        let text = format!("{} · {} m", f.name, zahl(f.laenge, 2));
        out.push(schild(text, map((f.von + f.bis) * 0.5), vec2(4., 5.), rgb(BLAU)));
    }
    out
}

impl Plan {
    pub(super) fn dachsicherheit_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    /// Auswertung zum aktuellen Planstand. Gerechnet wird nur nach Änderungen.
    pub(crate) fn dachsicherheit_stand(&self) -> Rc<Auswertung> {
        let revision = self.dachsicherheit_revision();
        let mut merker = self.dachsicherheit.stand.borrow_mut();
        match &*merker {
            Some((r, a)) if *r == revision => a.clone(),
            _ => {
                let a = Rc::new(auswerten(&self.doc, &self.book));
                *merker = Some((revision, a.clone()));
                a
            }
        }
    }
    /// Beschriftungen, denen die Raumschilder ausweichen.
    pub(crate) fn dachsicherheit_schilder(&self, p: &Painter, o: Pos2, scale: f32) -> Vec<Rect> {
        if self.book.dachsicherheit.bauteile.is_empty() {
            return Vec::new();
        }
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let stand = self.dachsicherheit_stand();
        let hier = stand.daecher.iter().filter(|d| d.ebene == Some(self.book.index()));
        hier.flat_map(|d| schilder(p, d, scale, map)).map(|x| x.0).collect()
    }
    /// Bauteile in der Dachaufsicht des aktiven Geschosses.
    pub(crate) fn dachsicherheit_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        if self.book.dachsicherheit.bauteile.is_empty() {
            return;
        }
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        for d in &self.dachsicherheit_stand().daecher {
            if d.ebene == Some(self.book.index()) {
                malen(p, d, scale, None, map);
            }
        }
    }
}

/// Eine Zeile je Bauteil.
pub(crate) fn tabelle(doc: &Doc, b: &Book, m: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    if b.dachsicherheit.bauteile.is_empty() {
        return None;
    }
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    let wert = |v: f64| {
        let t = zahl(v, 2);
        if m.lang == 2 {
            t.replace(',', ".")
        } else {
            t
        }
    };
    let strich = || "–".to_owned();
    let mut rows = Vec::new();
    for d in &auswerten(doc, b).daecher {
        let mut zeile = |id: &str, name: &str, art: String, anzahl: usize, laenge: Option<f64>, mass: Option<f64>, flaeche: Option<f64>| {
            let mangel = d.fehler.is_some()
                || d.befunde.iter().any(|x| x.stufe == Stufe::Mangel && x.bauteil.as_deref() == Some(id));
            let hinweis = if mangel { s("Lage prüfen", "verificare la posizione", "check position", "vérifier la position") } else { String::new() };
            rows.push(vec![
                d.ebene.map_or_else(strich, |i| b.level_label(i, m.lang, false)),
                format!("{} · {name}", d.name),
                art,
                anzahl.to_string(),
                laenge.map_or_else(strich, wert),
                mass.map_or_else(strich, wert),
                flaeche.map_or_else(strich, wert),
                hinweis,
            ]);
        };
        for x in &d.punkte {
            let art = s("Anschlagpunkt", "Punto di ancoraggio", "Anchor point", "Point d’ancrage");
            zeile(&x.id, &x.name, art, 1, None, None, None);
        }
        for x in &d.seile {
            let art = s("Seilsystem", "Linea vita", "Lifeline", "Ligne de vie");
            zeile(&x.id, &x.name, art, 1, Some(x.laenge), None, None);
        }
        for x in &d.gelaender {
            let art = s("Geländer", "Parapetto", "Guardrail", "Garde-corps");
            zeile(&x.id, &x.name, art, x.strecken.len(), Some(x.laenge), Some(x.hoehe), None);
        }
        for x in &d.wege {
            let art = s("Wartungsweg", "Camminamento", "Maintenance walkway", "Chemin d’entretien");
            zeile(&x.id, &x.name, art, 1, Some(x.laenge), Some(x.breite), Some(x.laenge * x.breite));
        }
        for x in &d.faenge {
            let art = s("Schneefang", "Paraneve", "Snow guard", "Arrêt de neige");
            zeile(&x.id, &x.name, art, 1, Some(x.laenge), None, None);
        }
    }
    // Fehlt das Dach, gibt es nichts zu zählen.
    if rows.is_empty() {
        return None;
    }
    Some(crate::mengen::Table {
        title: s("Absturzsicherung und Schneefang", "Anticaduta e paraneve", "Fall protection and snow guards", "Protection antichute et arrêts de neige"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Bauteil", "Elemento", "Component", "Élément"),
            s("Art", "Tipo", "Type", "Type"),
            s("Anzahl", "Quantità", "Count", "Nombre"),
            s("Länge m", "Lunghezza m", "Length m", "Longueur m"),
            s("Höhe oder Breite m", "Altezza o larghezza m", "Height or width m", "Hauteur ou largeur m"),
            s("Fläche m²", "Superficie m²", "Area m²", "Surface m²"),
            s("Hinweis", "Nota", "Note", "Remarque"),
        ],
        rows,
        info: s(
            "Längen in der Dachfläche. Nur geometrische Kontrolle, kein Nachweis der Absturzsicherung und keine Bemessung.",
            "Lunghezze sulla falda. Solo controllo geometrico, nessuna verifica del sistema anticaduta e nessun dimensionamento.",
            "Lengths measured on the roof surface. Geometric check only, no verification of fall protection and no design.",
            "Longueurs mesurées sur le pan de toiture. Contrôle géométrique uniquement, ni justification de la protection antichute ni dimensionnement.",
        ),
    })
}
