//! Darstellung in Dachaufsicht und 3D, Mengen und Angaben für das Tragwerk.
//! Alles liest dieselbe Auswertung.
use super::belegung::{auswerten, Auswertung, Feldstand, Platz};
use super::flaeche::blick;
use super::*;
use crate::app::{sem, Plan, INK, RED, WHITE};
use crate::baukoerper::dach::wand;
use crate::detail::Book;
use crate::kern::Pt;
use eframe::egui::{pos2, vec2, Align2, Color32, Galley, Painter, Pos2, Rect, Shape, Stroke};
use std::{rc::Rc, sync::Arc};

/// Abstand der Module von der Dachhaut in 3D. Nur Darstellung, die Höhe der
/// Unterkonstruktion ist nicht Teil der Angaben.
const LUFT: f64 = 0.06;
/// Dargestellte Dicke, solange das Datenblatt keine nennt.
const DICKE: f64 = 0.04;

pub(super) fn farbe(art: Art) -> [u8; 3] {
    match art {
        Art::Photovoltaik => [30, 48, 88],
        Art::Solarthermie => [142, 78, 36],
    }
}
pub(super) fn rgb(art: Art) -> Color32 {
    let [r, g, b] = farbe(art);
    Color32::from_rgb(r, g, b)
}

/// Was beim Zeichnen eines Felds hervortritt.
#[derive(Clone, Copy, Default)]
pub(super) struct Betonung<'a> {
    pub feld: bool,
    /// Gewählte Plätze dieses Felds.
    pub plaetze: &'a [[u32; 2]],
}

/// Module eines Felds im Grundriss. Ungültige sind rot und durchgekreuzt.
pub(super) fn malen(p: &Painter, f: &Feldstand, scale: f32, b: Betonung, map: impl Fn(Pt) -> Pos2) {
    let grund = rgb(f.art);
    for x in &f.plaetze {
        let e: Vec<Pos2> = x.ecken.iter().map(|q| map(*q)).collect();
        let gewaehlt = b.plaetze.contains(&x.platz);
        let (fuellung, stift) = match &x.grund {
            Some(_) => (RED.gamma_multiply(0.25), Stroke::new(1.6_f32, RED)),
            None => (grund.gamma_multiply(if b.feld { 0.95 } else { 0.8 }), Stroke::new(1_f32, WHITE)),
        };
        p.add(Shape::convex_polygon(e.clone(), fuellung, stift));
        if x.grund.is_some() {
            p.line_segment([e[0], e[2]], stift);
            p.line_segment([e[1], e[3]], stift);
        } else if f.reihen.is_some() {
            // Dicke Kante oben, dort steht das aufgeständerte Modul hoch.
            let oben = if x.seite == 1 { [e[0], e[1]] } else { [e[2], e[3]] };
            p.line_segment(oben, Stroke::new(2.5_f32, WHITE.gamma_multiply(0.85)));
        }
        if gewaehlt {
            p.add(Shape::closed_line(e, Stroke::new(3_f32, Color32::from_rgb(67, 213, 230))));
        }
    }
    if b.feld {
        for x in &f.plaetze {
            let e = x.ecken.map(&map).to_vec();
            p.add(Shape::closed_line(e, Stroke::new(1_f32, INK)));
        }
    }
    if let Some((r, g, farbe)) = schild(p, f, scale, map) {
        p.rect_filled(r.expand2(vec2(4., 1.)), 2, WHITE.gamma_multiply(0.9));
        p.galley(r.min, g, farbe);
    }
}
/// Beschriftung über dem Feld, wenn der Maßstab dafür reicht.
fn schild(p: &Painter, f: &Feldstand, scale: f32, map: impl Fn(Pt) -> Pos2) -> Option<(Rect, Arc<Galley>, Color32)> {
    if scale < 14. || f.plaetze.is_empty() {
        return None;
    }
    let mut text = format!("{} · {} × {}", f.name, f.anzahl, f.art.kurz());
    if f.ungueltig() > 0 {
        text += &format!(" · {} ungültig", f.ungueltig());
    }
    let farbe = if f.ungueltig() > 0 { RED } else { INK };
    let g = p.layout_no_wrap(text, sem(11.), farbe);
    let (min, max) = rahmen(f.plaetze.iter().flat_map(|x| x.ecken));
    let (a, z) = (map(min), map(max));
    let r = Align2::CENTER_BOTTOM.anchor_size(pos2((a.x + z.x) * 0.5, a.y - 4.), g.size());
    Some((r, g, farbe))
}

/// Umschließendes Rechteck im Grundriss.
pub(super) fn rahmen(p: impl Iterator<Item = Pt>) -> (Pt, Pt) {
    p.fold((Pt::new(f64::MAX, f64::MAX), Pt::new(f64::MIN, f64::MIN)), |(a, b), q| {
        (Pt::new(a.x.min(q.x), a.y.min(q.y)), Pt::new(b.x.max(q.x), b.y.max(q.y)))
    })
}

impl Plan {
    pub(super) fn solar_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    /// Auswertung zum aktuellen Planstand. Gerechnet wird nur nach Änderungen.
    pub(crate) fn solar_stand(&self) -> Rc<Auswertung> {
        let revision = self.solar_revision();
        let mut merker = self.solar.stand.borrow_mut();
        match &*merker {
            Some((r, a)) if *r == revision => a.clone(),
            _ => {
                let a = Rc::new(auswerten(&self.book));
                *merker = Some((revision, a.clone()));
                a
            }
        }
    }
    /// Beschriftungen der Modulfelder in Metern. Raumstempel halten sie frei.
    pub(crate) fn solar_schilder(&self, p: &Painter, scale: f32) -> Vec<(Pt, Pt)> {
        if self.book.solar.felder.is_empty() {
            return Vec::new();
        }
        let map = |a: Pt| pos2(a.x as f32, a.y as f32) * scale;
        let m = |q: Pos2| Pt::new((q.x / scale) as f64, (q.y / scale) as f64);
        let a = self.solar_stand();
        let hier = a.felder.iter().filter(|f| f.ebene == Some(self.book.index()));
        hier.filter_map(|f| schild(p, f, scale, map)).map(|(r, ..)| (m(r.min), m(r.max))).collect()
    }
    /// Module in der Dachaufsicht des aktiven Geschosses.
    pub(crate) fn solar_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        if self.book.solar.felder.is_empty() {
            return;
        }
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        for f in &self.solar_stand().felder {
            if f.ebene == Some(self.book.index()) {
                malen(p, f, scale, Betonung::default(), map);
            }
        }
    }
}

/// Module als Dreiecke für die 3D-Ansicht. `gap` rückt Geschosse auseinander,
/// die Anlage folgt dabei ihrem Dach.
pub(crate) fn flaechen(b: &Book, gap: f64, mut melden: impl FnMut([(Pt, f64); 3], [u8; 3])) {
    if b.solar.felder.is_empty() {
        return;
    }
    for f in &auswerten(b).felder {
        let Some(ix) = f.ebene else { continue };
        let z = wand::hoehe_von(b, ix) + gap * (ix + 1) as f64;
        for x in &f.plaetze {
            modulkoerper(f, x, z, &mut melden);
        }
    }
}
/// Ein Modul als Körper mit Rahmen, `z` ist die Höhe des Bezugsgeschosses.
pub(crate) fn modulkoerper(f: &Feldstand, x: &Platz, z: f64, mut melden: impl FnMut([(Pt, f64); 3], [u8; 3])) {
    const RAHMEN: [u8; 3] = [150, 156, 164];
    let oben = if x.grund.is_some() { [196, 44, 32] } else { farbe(f.art) };
    let dicke = f.dicke.unwrap_or(DICKE);
    let unten = |i: usize| (x.ecken[i], z + x.hoehen[i] + LUFT);
    let deck = |i: usize| (x.ecken[i], z + x.hoehen[i] + LUFT + dicke);
    let mut viereck = |a, b, c, d, farbe| {
        melden([a, b, c], farbe);
        melden([a, c, d], farbe);
    };
    viereck(deck(0), deck(1), deck(2), deck(3), oben);
    viereck(unten(3), unten(2), unten(1), unten(0), RAHMEN);
    for i in 0..4 {
        let j = (i + 1) % 4;
        viereck(unten(i), unten(j), deck(j), deck(i), RAHMEN);
    }
    // Seitliche Stützdreiecke, damit aufgeständerte Module nicht schweben.
    if let Some(r) = &f.reihen {
        let paare = if x.seite == 1 { [(3, 0), (2, 1)] } else { [(0, 3), (1, 2)] };
        for (vorn, hinten) in paare {
            let (p, h) = unten(hinten);
            melden([unten(vorn), (p, h), (p, h - r.hoehe)], RAHMEN);
        }
    }
}

/// Belegte Eigenlasten je Feld für die Übergabe an das Tragwerk.
pub(crate) fn eigenlasten(b: &Book) -> Vec<String> {
    if b.solar.felder.is_empty() {
        return Vec::new();
    }
    let zeile = |f: &Feldstand| {
        let kopf = format!("{} · {}", f.dachname, f.name);
        if let Some(e) = &f.fehler {
            return format!("{kopf} · nicht prüfbar: {e}");
        }
        let a = b.solar.feld(&f.id).map(|x| &x.angabe);
        let modul = a.and_then(|a| b.solar.modul(&a.modul));
        let module = match (f.last_module, modul) {
            (Some(l), Some(m)) => format!("Module {} kN ({})", zahl(l, 2), m.beleg.text()),
            _ => "Eigenlast der Module offen".into(),
        };
        let unterbau = match (f.last_unterbau, a.and_then(|a| a.unterbau.as_ref())) {
            (Some(l), Some(u)) => format!("Unterkonstruktion {} kN ({})", zahl(l, 2), u.beleg.text()),
            _ => "Eigenlast der Unterkonstruktion offen".into(),
        };
        let mut t = format!("{kopf} · {module} · {unterbau} · {} m² belegt", zahl(f.belegt, 2));
        if let Some(l) = f.last().filter(|_| f.belegt > 0.) {
            t += &format!(" · {} kN/m²", zahl(l / f.belegt, 3));
        }
        if f.ungueltig() > 0 {
            t += &format!(" · ohne {} ungültige Module", f.ungueltig());
        }
        t
    };
    auswerten(b).felder.iter().map(zeile).collect()
}

/// Mengen je Modulfeld.
pub(crate) fn tabelle(b: &Book, m: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    if b.solar.felder.is_empty() {
        return None;
    }
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    let offen = || s("offen", "da definire", "open", "à définir");
    let wert = |v: f64, n: usize| {
        let t = zahl(v, n);
        if m.lang == 2 {
            t.replace(',', ".")
        } else {
            t
        }
    };
    let rows = auswerten(b)
        .felder
        .iter()
        .map(|f| {
            let mut hinweis = Vec::new();
            if f.fehler.is_some() {
                hinweis.push(s("nicht prüfbar", "non verificabile", "cannot be checked", "non vérifiable"));
            }
            if f.ungueltig() > 0 {
                let t = m.t("ungültige Module", "moduli non validi", "invalid modules", "modules non valides");
                hinweis.push(format!("{t}: {}", f.ungueltig()));
            }
            if b.solar.feld(&f.id).is_some_and(|x| x.angabe.brandschutz.is_none()) {
                hinweis.push(s(
                    "Brandschutzabstand offen",
                    "distanza antincendio da definire",
                    "fire safety distance open",
                    "distance de sécurité incendie à définir",
                ));
            }
            vec![
                f.ebene.map_or_else(|| "–".into(), |i| b.level_label(i, m.lang, false)),
                format!("{} · {}", f.dachname, f.name),
                match f.art {
                    Art::Photovoltaik => s("Photovoltaik", "Fotovoltaico", "Photovoltaics", "Photovoltaïque"),
                    Art::Solarthermie => s("Solarthermie", "Solare termico", "Solar thermal", "Solaire thermique"),
                },
                f.modul.clone(),
                f.anzahl.to_string(),
                wert(f.modulflaeche, 2),
                wert(f.belegt, 2),
                wert(f.neigung, 1),
                {
                    let a: Option<Vec<_>> = f.seiten.iter().map(|s| s.azimut.map(|a| wert(a, 0))).collect();
                    a.filter(|a| !a.is_empty()).map_or_else(offen, |a| a.join(" / "))
                },
                f.reihen.map_or_else(|| "–".into(), |r| wert(r.abstand, 3)),
                match (f.art, f.leistung) {
                    (Art::Solarthermie, _) => "–".into(),
                    (_, Some(l)) => wert(l, 2),
                    _ => offen(),
                },
                f.last().map_or_else(offen, |l| wert(l, 2)),
                hinweis.join(" · "),
            ]
        })
        .collect();
    Some(crate::mengen::Table {
        title: s("Solaranlage", "Impianto solare", "Solar installation", "Installation solaire"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Modulfeld", "Campo moduli", "Module field", "Champ de modules"),
            s("Art", "Tipo", "Type", "Type"),
            s("Modul", "Modulo", "Module", "Module"),
            s("Anzahl", "Quantità", "Count", "Nombre"),
            s("Modulfläche m²", "Superficie moduli m²", "Module area m²", "Surface des modules m²"),
            s("Belegt m²", "Occupata m²", "Occupied m²", "Occupée m²"),
            s("Neigung °", "Inclinazione °", "Tilt °", "Inclinaison °"),
            s("Azimut °", "Azimut °", "Azimuth °", "Azimut °"),
            s("Reihenabstand m", "Interasse file m", "Row spacing m", "Entraxe des rangées m"),
            s("Leistung kWp", "Potenza kWp", "Power kWp", "Puissance kWc"),
            s("Eigenlast kN", "Peso proprio kN", "Self-weight kN", "Poids propre kN"),
            s("Hinweis", "Nota", "Note", "Remarque"),
        ],
        rows,
        info: s(
            "Summen ohne ungültige Module. Leistung und Eigenlast nur aus belegten Angaben. Belegte Fläche auf dem Flachdach im Grundriss. Kein Ertrag und kein Nachweis.",
            "Somme senza moduli non validi. Potenza e peso proprio solo da dati documentati. Superficie occupata su tetto piano in pianta. Nessuna resa e nessuna verifica.",
            "Totals exclude invalid modules. Power and self-weight from documented data only. Occupied area on flat roofs measured in plan. No yield and no verification.",
            "Totaux sans les modules non valides. Puissance et poids propre uniquement selon des données documentées. Surface occupée en plan sur toiture plate. Ni rendement ni vérification.",
        ),
    })
}

/// Pfeil je Blickrichtung der Module.
pub(super) fn richtungspfeil(p: &Painter, f: &Feldstand, mitte: Pos2, laenge: f32, farbe: Color32) {
    for s in &f.seiten {
        let v = blick(s.plan);
        let d = vec2(v.x as f32, v.y as f32) * laenge;
        // Zwei Pfeile gehen von der Mitte weg, einer liegt mittig.
        let von = if f.doppelt() { mitte + d * 0.1 } else { mitte - d * 0.5 };
        p.arrow(von, d, Stroke::new(2_f32, farbe));
    }
}
