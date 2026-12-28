//! Darstellung in Grundriss, Dachaufsicht, 3D und Schnitt, dazu die Mengen.
//! Alles liest dieselbe Auswertung.
use super::*;
use crate::app::{sem, Plan, INK, RED, WHITE};
use crate::baukoerper::dach::{innen, wand};
use eframe::egui::{pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Shape, Stroke};
use std::rc::Rc;

/// Einbau im Grundriss. Ungültige sind rot und durchgekreuzt.
pub(super) fn malen(p: &Painter, s: &Stand, scale: f32, betont: bool, map: impl Fn(Pt) -> Pos2) {
    if s.umriss.is_empty() {
        return;
    }
    let ecken: Vec<Pos2> = s.umriss.iter().map(|q| map(*q)).collect();
    let mitte = map(s.einbau.ort);
    let art = s.einbau.art;
    let (fuellung, stift) = if s.gueltig() {
        let [r, g, b] = match art {
            Art::Dachfenster | Art::Lichtkuppel | Art::Lichtband | Art::Glasdach => Farbe::Glas.rgb(),
            Art::Dachausstieg => Farbe::Deckel.rgb(),
            Art::Luefter | Art::Kamin => [255; 3],
        };
        (Color32::from_rgb(r, g, b), Stroke::new(1.4_f32, INK))
    } else {
        (RED.gamma_multiply(0.25), Stroke::new(1.8_f32, RED))
    };
    p.add(Shape::convex_polygon(ecken.clone(), fuellung, stift));
    let duenn = Stroke::new(0.9_f32, stift.color);
    // Gegenüberliegende Punkte, beim runden Einbau vier Ecken im Quadrat.
    let n = ecken.len();
    let diagonalen = [(0, n / 2), (n / 4, n / 4 + n / 2)].map(|(i, j)| [ecken[i], ecken[j]]);
    if !s.gueltig() || art.lotrecht() || art == Art::Lichtkuppel {
        for d in diagonalen {
            p.line_segment(d, duenn);
        }
    }
    // BIM-38: Randprofil und Sprossen in der Teilung, sonst eine Innenkante.
    if let (true, Some(l), Some(v)) = (s.gueltig(), &s.lage, &s.einbau.verglasung) {
        let e = &s.einbau;
        let (b, t, r) = (e.breite, e.laenge, v.rand);
        let ecke = |x: f64, y: f64| map(l.grund(x - b * 0.5, (y - t * 0.5) * l.cos));
        let mut linien = vec![[r, b - r, r, t - r]];
        linien.extend(v.sprossen(b, t));
        for [x0, x1, y0, y1] in linien {
            let ring = vec![ecke(x0, y0), ecke(x1, y0), ecke(x1, y1), ecke(x0, y1)];
            p.add(Shape::closed_line(ring, duenn));
        }
        for [x0, x1, y0, y1] in v.fluegel(b, t) {
            let spitze = ecke((x0 + x1) * 0.5, y1);
            p.line_segment([ecke(x0, y0), spitze], duenn);
            p.line_segment([spitze, ecke(x1, y0)], duenn);
        }
    } else if s.gueltig() && !art.lotrecht() {
        // Innenkante von Rahmen oder Kranz.
        let innen = ecken.iter().map(|e| mitte + (*e - mitte) * 0.84).collect();
        p.add(Shape::closed_line(innen, duenn));
    }
    if betont {
        p.add(Shape::closed_line(ecken, Stroke::new(3_f32, Color32::from_rgb(67, 213, 230))));
    }
    if let Some((r, g, farbe)) = schild(p, s, scale, map) {
        p.rect_filled(r, 2, WHITE.gamma_multiply(0.9));
        p.galley(r.min + vec2(4., 1.), g, farbe);
    }
}
/// Beschriftung über einem Einbau. Im kleinen Maßstab fehlt der Platz dafür.
fn schild(
    p: &Painter,
    s: &Stand,
    scale: f32,
    map: impl Fn(Pt) -> Pos2,
) -> Option<(Rect, std::sync::Arc<eframe::egui::Galley>, Color32)> {
    if scale < 22. || s.umriss.is_empty() {
        return None;
    }
    let (text, farbe) = if s.gueltig() {
        (s.einbau.name.clone(), INK)
    } else {
        (format!("{} · ungültig", s.einbau.name), RED)
    };
    let g = p.layout_no_wrap(text, sem(11.), farbe);
    let oben = s.umriss.iter().map(|q| map(*q).y).fold(f32::MAX, f32::min);
    let r = Align2::CENTER_BOTTOM.anchor_size(pos2(map(s.einbau.ort).x, oben - 4.), g.size());
    Some((r.expand2(vec2(4., 1.)), g, farbe))
}

impl Plan {
    pub(super) fn dacheinbau_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    /// Auswertung zum aktuellen Planstand. Gerechnet wird nur nach Änderungen.
    pub(crate) fn dacheinbau_stand(&self) -> Rc<Vec<Stand>> {
        let revision = self.dacheinbau_revision();
        let mut merker = self.dacheinbau.stand.borrow_mut();
        match &*merker {
            Some((r, a)) if *r == revision => a.clone(),
            _ => {
                let a = Rc::new(auswerten(&self.book));
                *merker = Some((revision, a.clone()));
                a
            }
        }
    }
    /// Einbauten des aktiven Geschosses im Grundriss.
    pub(crate) fn dacheinbau_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        if self.book.dacheinbauten.is_empty() {
            return;
        }
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        for s in self.dacheinbau_stand().iter().filter(|s| !s.gefuehrt && s.ebene == Some(self.book.index())) {
            malen(p, s, scale, false, map);
        }
    }
    /// Beschriftungen der Einbauten, damit Raumschilder ausweichen.
    pub(crate) fn dacheinbau_schilder(&self, p: &Painter, o: Pos2, scale: f32) -> Vec<Rect> {
        if self.book.dacheinbauten.is_empty() {
            return Vec::new();
        }
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        let stand = self.dacheinbau_stand();
        let hier = stand.iter().filter(|s| !s.gefuehrt && s.ebene == Some(self.book.index()));
        hier.filter_map(|s| schild(p, s, scale, map)).map(|x| x.0).collect()
    }
    /// Einbau unter dem Zeiger, als Nummer in der Liste. `tol` in Metern
    /// erleichtert den Griff nach kleinen Durchdringungen.
    pub(crate) fn dacheinbau_bei(&self, q: Pt, tol: f64) -> Option<usize> {
        if self.book.dacheinbauten.is_empty() {
            return None;
        }
        let stand = self.dacheinbau_stand();
        let hier = |s: &Stand| !s.gefuehrt && s.ebene == Some(self.book.index());
        stand.iter().position(|s| hier(s) && (innen(&s.umriss, q) || s.einbau.ort.dist(q) < tol))
    }
}

/// Einbauten als Dreiecke für die 3D-Ansicht. `gap` rückt Geschosse
/// auseinander, die Einbauten folgen dabei ihrem Dach.
pub(crate) fn flaechen(b: &Book, gap: f64, mut melden: impl FnMut([(Pt, f64); 3], [u8; 3])) {
    for s in auswerten(b) {
        let Some(ix) = s.ebene else { continue };
        let z = wand::hoehe_von(b, ix) + gap * (ix + 1) as f64;
        for f in koerper(&s).iter().flat_map(|k| k.dreiecke(z)) {
            melden(f.points, f.color);
        }
    }
}

/// Schnittfiguren entlang a → b mit Weg, Höhe über Projekt-Null und Farbe.
pub(crate) fn schnitt(b: &Book, a: Pt, e: Pt) -> Vec<(Vec<[f64; 2]>, u32)> {
    let mut out = Vec::new();
    for s in auswerten(b) {
        let Some(ix) = s.ebene else { continue };
        let z = wand::hoehe_von(b, ix);
        for k in koerper(&s) {
            let p = k.schnitt(a, e, z);
            if !p.is_empty() {
                out.push((p, k.farbe.zahl()));
            }
        }
    }
    out
}

/// Öffnungen im Mengenbericht eines Dachs.
pub(crate) fn berichtszeilen(b: &Book, dach: &str) -> String {
    let mut t = String::new();
    for s in auswerten(b).iter().filter(|s| s.einbau.dach == dach) {
        t += &match s.meldung() {
            Some(m) => format!("{m} · ohne Öffnung\n"),
            None => format!("{} · {} · Öffnung {} m²\n", s.einbau.name, s.einbau.masstext(), zahl(s.flaeche, 3)),
        };
    }
    t
}

/// Mengen je Einbau.
pub(crate) fn tabelle(b: &Book, m: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    if b.dacheinbauten.is_empty() {
        return None;
    }
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    let offen = || s("offen", "da definire", "open", "à définir");
    let punkt = |t: String| if m.lang == 2 { t.replace(',', ".") } else { t };
    let art = |a: Art| match a {
        Art::Dachfenster => s("Dachfenster", "Finestra da tetto", "Roof window", "Fenêtre de toit"),
        Art::Lichtkuppel => s("Lichtkuppel", "Cupola", "Rooflight dome", "Coupole"),
        Art::Dachausstieg => s("Dachausstieg", "Botola", "Roof hatch", "Trappe de toit"),
        Art::Luefter => s("Lüfter", "Sfiato", "Vent", "Ventilation"),
        Art::Kamin => s("Kamin", "Camino", "Chimney", "Cheminée"),
        Art::Lichtband => s("Lichtband", "Lucernario continuo", "Continuous rooflight", "Lanterneau filant"),
        Art::Glasdach => s("Glasdach", "Copertura vetrata", "Glazed roof", "Verrière"),
    };
    let fluegel = |o: Oeffnung| match o {
        Oeffnung::Fest => s("fest", "fissa", "fixed", "fixe"),
        Oeffnung::Schwing => s("Schwingflügel", "a bilico", "centre pivot", "à rotation"),
        Oeffnung::Klapp => s("Klappflügel", "a vasistas", "top hung", "à projection"),
        Oeffnung::KlappSchwing => {
            s("Klapp-Schwingflügel", "a vasistas e bilico", "top hung and pivot", "à projection et rotation")
        }
        Oeffnung::Aufstellbar => s("aufstellbar", "apribile", "openable", "ouvrant"),
    };
    let rows = auswerten(b)
        .iter()
        .filter(|x| !x.gefuehrt) // BIM-37
        .map(|x| {
            let e = &x.einbau;
            let mut hinweis = Vec::new();
            if !x.gueltig() {
                hinweis.push(s(
                    "ungültig, ohne Öffnung",
                    "non valido, senza foro",
                    "invalid, no opening",
                    "non valide, sans ouverture",
                ));
            }
            if e.abstand.is_none() {
                hinweis.push(s(
                    "Mindestabstand offen",
                    "distanza minima da definire",
                    "minimum distance open",
                    "distance minimale à définir",
                ));
            }
            vec![
                x.ebene.map_or_else(|| "–".into(), |i| b.level_label(i, m.lang, false)),
                format!("{} · {}", x.dachname, e.name),
                art(e.art),
                punkt(e.masstext()),
                if x.gueltig() { punkt(zahl(x.flaeche, 3)) } else { "–".into() },
                punkt(komma(mm(e.hoehe))),
                punkt(zahl(x.neigung, 1)),
                match e.oeffnung {
                    _ if e.art.lotrecht() => "–".into(),
                    // BIM-38: Anzahl der Lüftungsflügel in der Verglasung.
                    _ if e.verglasung.is_some() => match e.verglasung.as_ref().map_or(0, |v| v.lueftung.len()) {
                        0 => fluegel(Oeffnung::Fest),
                        n => format!("{n} × {}", fluegel(Oeffnung::Aufstellbar)),
                    },
                    Some(o) => fluegel(o),
                    None => offen(),
                },
                e.produkt.as_ref().map_or_else(offen, |p| punkt(p.text())),
                hinweis.join(" · "),
            ]
        })
        .collect();
    Some(crate::mengen::Table {
        title: s("Dacheinbauten", "Elementi in copertura", "Roof elements", "Éléments de toiture"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Einbau", "Elemento", "Element", "Élément"),
            s("Art", "Tipo", "Type", "Type"),
            s("Maß", "Dimensioni", "Size", "Dimensions"),
            s("Öffnung m²", "Foro m²", "Opening m²", "Ouverture m²"),
            s("Aufsatz mm", "Rialzo mm", "Upstand mm", "Costière mm"),
            s("Neigung °", "Inclinazione °", "Pitch °", "Pente °"),
            s("Öffnungsart", "Apertura", "Operation", "Ouvrant"),
            s("Produkt", "Prodotto", "Product", "Produit"),
            s("Hinweis", "Nota", "Note", "Remarque"),
        ],
        rows,
        info: s(
            "Öffnung in der Dachebene gemessen und von Dachfläche und Schichten abgezogen. Kennwerte nur aus belegten Angaben. Kein Nachweis.",
            "Foro misurato nel piano della falda e detratto da superficie e strati. Valori solo da dati documentati. Nessuna verifica.",
            "Opening measured in the roof plane and deducted from roof area and layers. Values from documented data only. No verification.",
            "Ouverture mesurée dans le plan du toit et déduite de la surface et des couches. Valeurs documentées uniquement. Aucune vérification.",
        ),
    })
}

/// Kennwerte eines Einbaus für die Spalte.
pub(super) fn kennwerte(s: &Stand) -> Vec<String> {
    let e = &s.einbau;
    let mut out = vec![
        format!("{} · {}", s.dachname, s.flaechenname),
        format!("{} · {} {} mm", e.masstext(), e.art.hoehenname(), komma(mm(e.hoehe))),
    ];
    if s.gueltig() {
        out.push(format!("Öffnung in der Dachfläche {} m²", zahl(s.flaeche, 3)));
    }
    if let Some(d) = &s.platte {
        out.push(format!("Öffnung in der Dachplatte {} m², {} mm dick", zahl(d.flaeche, 3), komma(mm(d.oben - d.unten))));
    }
    if let Some(o) = e.oeffnung {
        out.push(o.titel().into());
    }
    if let (Some(v), Some(g)) = (&e.verglasung, s.glas()) {
        out.push(v.text());
        out.push(format!("Glas {} m² · Rahmen und Sprossen {} m²", zahl(g.glas, 3), zahl(g.rahmen, 3)));
    }
    if !s.abstaende.is_empty() {
        let t: Vec<_> = s.abstaende.iter().map(|a| format!("{}: {} m", a.zu, zahl(a.meter, 2))).collect();
        out.push(format!("Abstände in der Dachfläche · {}", t.join(" · ")));
    }
    out
}
