use super::blattarten::{self, Verweis, Vorlage};
use super::ausfuehrungsblatt::{self, Rahmen, Status};
use super::blattangaben::{Befund, Befundart, Blattangaben};
use super::fassung::Basis as Vorlauf;
use super::vergleich::{self, Art, Bereich, Lesart, Vergleich};
use super::vorpruefung::{self, Punkt};
use super::*;
use crate::{
    papier::{Bild, Mark as Vektor},
    schnittbild,
    text::schild::{Abbildung, Ansicht, Hand, Name},
};
use std::cell::RefCell;
use std::collections::BTreeMap;

const BLACK: u32 = 0x172b3b;
const BLUE: u32 = 0x00788c;
const GREY: u32 = 0x526775;
const LIGHT: u32 = 0xbdced4;
const REJECT: u32 = 0xb43d31;
const NONE: u32 = 0xffffffff;
pub(super) const SPALTE_VOLL: &str = "Die rechte Spalte fasst Legende und Aufbauten nicht. Bitte ein größeres Blatt wählen.";

pub(super) struct Window {
    pub rect: Rect,
    pub inside: Rect,
    pub source: Source,
    pub hash: String,
    pub stamp: String,
    pub pins: Vec<Verweis>,
}
pub(super) struct Layout {
    pub page: Page,
    pub windows: Vec<Window>,
    pub errors: Vec<String>,
    /// PLN-05: Ansichten, die im heutigen Modell anders aussehen.
    pub veraltet: Vec<String>,
    /// Der festgehaltene Stand ist nicht lesbar. Gezeigt wird das Modell.
    pub ohne_stand: bool,
    /// PLN-11: Unterschied zur letzten Ausgabe.
    pub abgleich: Abgleich,
    /// PLN-18: Offene Punkte eines Ausführungsplans.
    pub offen: Vec<Punkt>,
    /// PLN-18: Nur bei Ausführungsplänen.
    pub status: Option<Status>,
    /// KI-16: Was die Zeichnungen eines Ausführungsplans mitliefern.
    pub angaben: Vec<Blattangaben>,
}
/// PLN-11: Was sich auf einem Blatt seit der letzten Ausgabe geändert hat.
#[derive(Default)]
pub(super) struct Abgleich {
    /// Titel der Ansicht und was an ihr anders ist.
    pub was: Vec<(String, String)>,
    pub bereiche: Vec<Bereich>,
    /// Die letzte Ausgabe kennt nur Prüfsummen, keine einzelnen Bereiche.
    pub grob: bool,
}
/// PLN-11: Woher die Markierungen eines Blatts kommen.
pub(super) enum Marken<'a> {
    /// Aus dem Vergleich mit der letzten Ausgabe.
    Vergleich,
    /// Eine ausgegebene Fassung zeigt die Markierungen von damals.
    Fest(&'a BTreeMap<String, Vec<Bereich>>),
    /// KI-16: Das Blatt im festgehaltenen Stand, ohne jeden Vergleich.
    Stand,
    /// KI-16: Dasselbe Blatt, als wäre es gerade nachgeführt.
    Heute,
}
/// Wie ein Schnitt seine Beschriftungen setzt.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Textlage {
    /// Mit den von Hand versetzten Beschriftungen der Linie A–A.
    VonHand,
    Automatisch,
    /// PLN-11: An der natürlichen Stelle, ohne Anordnung.
    Offen,
}

/// Texte eines Schnitts laufen auf dem Blatt zwischen 1,8 und 2,5 mm hoch.
/// Eine Grafikeinheit ist dafür 0,15 bis 0,208 mm groß, bei 12 Einheiten
/// Schriftgröße.
const TEXTEINHEIT: (f32, f32) = (0.15, 0.208);

fn from_image(b: Bild, scale: u32, lang: usize, numbers: usize) -> Result<(Drawing, f32), String> {
    if b.units_per_mm <= 0. || !b.units_per_mm.is_finite() {
        return Err("Die verknüpfte Ansicht ist leer.".into());
    }
    let k = 1. / (b.units_per_mm * scale as f32);
    let mut d = Drawing::default();
    let fest = b.fest;
    // PLN-07: Koten, Marken und Tabellen folgen der Schriftgröße, nicht dem
    // Maßstab der Zeichnung. Sie wachsen um ihren Bezugspunkt.
    let f = b.nullpunkt.map_or(1., |_| k.clamp(TEXTEINHEIT.0, TEXTEINHEIT.1) / k);
    let mut stellen = Vec::with_capacity(b.marks.len());
    for (i, mark) in b.marks.into_iter().enumerate() {
        stellen.push(d.marks.len());
        let gruppe = |_| b.gruppen.iter().find(|g| (g.von..g.bis).contains(&i)).map(|g| g.anker);
        let anker = b.nullpunkt.and_then(gruppe);
        let at = |q: [f32; 2]| match anker {
            Some(a) => pos2((a[0] + (q[0] - a[0]) * f) * k, (a[1] + (q[1] - a[1]) * f) * k),
            None => pos2(q[0] * k, q[1] * k),
        };
        let kr = if anker.is_some() { k * f } else { k };
        match mark {
            Vektor::Line(a, c, w, col) => {
                if col != NONE && w > 0. {
                    d.line(at(a), at(c), (w * k).max(0.06), col)
                }
            }
            Vektor::Poly(ps, fill, col, w) => {
                let mut points = ps.into_iter().map(at).collect::<Vec<_>>();
                if points.len() < 2 {
                    continue;
                }
                if fill != NONE {
                    d.path(points.clone(), fill, 0.);
                }
                if col != NONE && w > 0. {
                    points.push(points[0]);
                    d.path(points, col, (w * k).max(0.06));
                }
            }
            Vektor::Circle(c, r, fill, col, w) => {
                if fill != NONE {
                    d.circle(at(c), r * kr, fill, 0.);
                }
                if w > 0. && col != NONE {
                    d.circle(at(c), r * kr, col, (w * k).max(0.06))
                }
            }
            Vektor::Text(q, text, size, col, bold, align) => {
                let (p, k) = (at(q), k * f);
                if col != NONE && fest {
                    d.text(p.x, p.y, text, size * k, col, bold, align)
                } else if col != NONE {
                    let t = super::sprache::label(&text, lang, numbers);
                    let ratio = ((text.chars().count() + 1) as f32
                        / (t.chars().count() + 1) as f32)
                        .clamp(0.78, 1.);
                    d.text(p.x, p.y, t, size * k * ratio, col, bold, align)
                }
            }
        }
    }
    stellen.push(d.marks.len());
    for g in b.gruppen {
        let anker = Some(pos2(g.anker[0] * k, g.anker[1] * k));
        let (faden, fadenteile) = match g.faden {
            Some(f) => (Some(stellen[f.start]), stellen[f.end] - stellen[f.start]),
            None => (None, 0),
        };
        d.namen.push(Name { fest: g.fest, faden, fadenteile, ..Name::neu(stellen[g.von], stellen[g.bis], g.schluessel, anker) });
    }
    Ok((d, k))
}

/// BIM-46: Wand mit eigener Gestalt. Unter einem Dach zählt nur eine Oberkante,
/// die entlang der Wand steigt oder fällt.
fn wandform(b: &Book, level: &Doc, w: &crate::kern::Item) -> Option<crate::baukoerper::wandform::Wall> {
    b.volumes.forms.0.get(&w.id)?;
    if b.glaswaende.zu(w.id).is_some() {
        return None;
    }
    let holes: Vec<_> = level.items.iter().filter(|o| o.host == w.id && o.kind.is_opening()).collect();
    let f = crate::baukoerper::wandform::schichtung::geformt(b, w, &holes)?;
    let schraeg = (f.top(0., 0.) - f.top(f.length(), 0.)).abs() > 1e-3;
    (schraeg || f.profile.verformt(w.thick) || f.profile.end_height.is_some()).then_some(f)
}
/// Umfang einer Ansicht. Abgeleitete Blätter tragen Höhenkoten und
/// Verweiszeichen, laufende Blätter behalten ihren bisherigen Platzbedarf.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Umfang {
    Laufend,
    Abgeleitet,
}

fn elevation(doc: &Doc, b: &Book, dir: u8, scale: u32, sprache: Sprache, umfang: Umfang) -> Result<Drawing, String> {
    let mut d = Drawing::default();
    let ax = |p: Pt| match dir {
        0 => (p.x, p.y),
        1 => (p.y, -p.x),
        2 => (-p.x, -p.y),
        _ => (-p.y, p.x),
    };
    let unit = 1000. / scale as f32;
    // Fester Bezug: Der Wechsel des aktiven Geschosses ändert die Zeichnung nicht.
    let bezug = b.house.as_ref().map_or(doc, |h| h.doc(doc, h.datum.ground));
    let x0 = bezug
        .items
        .iter()
        .find(|i| i.kind == Kind::Wall)
        .map_or(0., |i| ax(i.a).0);
    let x = |p: Pt| ((ax(p).0 - x0) as f32) * unit;
    let h = b.house.as_ref();
    // BIM-13: Unter einem Dach reichen Wand und Sockel wie der Giebel bis zur
    // Außenkante, der Putz deckt den Rand der Dachplatte.
    let giebel = crate::baukoerper::dach::giebel_ansicht(doc, b, ax);
    let bis_aussen = |s: f64| (s - x0) as f32 * unit;
    // PLN-05: Dachflächen hinter und vor den Wänden.
    let daecher = super::dachbild::koerper(doc, b, ax);
    let dach = |d: &mut Drawing, hinten: bool| {
        let q = |[s, z]: [f64; 2]| pos2(bis_aussen(s), -z as f32 * unit);
        for k in daecher.iter().filter(|k| k.hinten == hinten) {
            for (tri, farbe) in &k.dreiecke {
                d.path(tri.map(q), *farbe, 0.);
            }
            for &[von, bis] in &k.kanten {
                d.line(q(von), q(bis), 0.2, BLACK);
            }
        }
    };
    dach(&mut d, true);
    for i in 0..h.map_or(1, |h| h.levels.len()) {
        let level = h.map_or(doc, |h| h.doc(doc, i));
        let z = h.map_or(0., |h| h.z(i)) as f32;
        let mut walls = level
            .items
            .iter()
            .filter(|w| w.kind == Kind::Wall && ((x(w.a) - x(w.b)).abs() > 0.01 || wandform(b, level, w).is_some()))
            .collect::<Vec<_>>();
        let depth = |a: Pt, b: Pt| ax(a).1 + ax(b).1;
        walls.sort_by(|a, b| depth(a.a, a.b).total_cmp(&depth(b.a, b.b)));
        if let Some(h) = h {
            let plate = &h.levels[i].plate;
            let left = plate
                .outline
                .iter()
                .map(|&p| x(p))
                .fold(f32::INFINITY, f32::min);
            let right = plate
                .outline
                .iter()
                .map(|&p| x(p))
                .fold(f32::NEG_INFINITY, f32::max);
            let (l, r) = giebel.iter().filter(|t| t.wand.0 == i).fold((left, right), |(l, r), t| {
                let [s0, s1, _] = t.umfang();
                (l.min(bis_aussen(s0)), r.max(bis_aussen(s1)))
            });
            let r = Rect::from_min_max(
                pos2(l, -z * unit),
                pos2(r, (plate.depth() as f32 - z) * unit),
            );
            d.fill(r, 0xe5e8e7);
            d.border(r, GREY, 0.15);
            if i + 1 == h.levels.len() {
                let top = -(z + h.levels[i].clear as f32) * unit;
                let r = Rect::from_min_max(
                    pos2(left, top - h.roof.depth() as f32 * unit),
                    pos2(right, top),
                );
                d.fill(r, 0xb4c7cf);
                d.border(r, BLACK, 0.24);
            }
        }
        for w in walls {
            let rect = |a: Pt, b: Pt, sill: f64, height: f64| {
                Rect::from_two_pos(
                    pos2(x(a), -(z + sill as f32) * unit),
                    pos2(x(b), -(z + (sill + height) as f32) * unit),
                )
            };
            // BIM-46: Alle Seiten in ihrer wirklichen Gestalt, die vordere zuletzt.
            if let Some(form) = wandform(b, level, w) {
                let q = |&(p, h): &(Pt, f64)| pos2(x(p), -(z + h as f32) * unit);
                for f in form.ansicht(|p| ax(p).1) {
                    let (farbe, rand) = match f.oeffnung {
                        None => (0xf5f2ea, 0.26),
                        Some(Kind::Window) => (0xdbecef, 0.23),
                        Some(_) => (0xdcc4a5, 0.23),
                    };
                    for t in &f.streifen {
                        let mut t: Vec<_> = t.iter().map(q).collect();
                        d.path(t.clone(), farbe, 0.);
                        t.push(t[0]);
                        d.path(t, farbe, 0.05); // Schließt die Naht zum Nachbarstreifen.
                    }
                    d.path(f.rand.iter().map(q).collect::<Vec<_>>(), BLACK, rand);
                    if f.oeffnung == Some(Kind::Window) {
                        d.path(f.fuss.iter().map(q).collect::<Vec<_>>(), BLUE, 0.35);
                    }
                }
                continue;
            }
            let mut r = rect(w.a, w.b, 0., w.height);
            // Ein Dach über einem Teil der Wand verkürzt sie nicht.
            if let Some(t) = giebel.iter().find(|t| t.wand == (i, w.id) && !t.flaechen.is_empty()) {
                let [s0, s1, krone] = t.umfang();
                r = r.union(Rect::from_two_pos(pos2(bis_aussen(s0), -z * unit), pos2(bis_aussen(s1), -krone as f32 * unit)));
            }
            d.fill(r, 0xf5f2ea);
            d.border(r, BLACK, 0.26);
            // BIM-39: Raster einer Glastrennwand.
            if let Some(raster) = crate::glaswand::raster(level, b, w) {
                let e = (w.b - w.a) * (1. / w.a.dist(w.b).max(1e-9));
                for t in &raster.teile {
                    let q = rect(w.a + e * t.x[0], w.a + e * t.x[1], t.z[0], t.z[1] - t.z[0]);
                    let glas = t.art == crate::glaswand::Teilart::Glas;
                    d.fill(q, if glas { crate::glaswand::ansicht::GLAS } else { crate::glaswand::ansicht::PROFIL });
                    d.border(q, GREY, 0.1);
                }
            }
            for item in level
                .items
                .iter()
                .filter(|o| o.kind.is_opening() && o.host == w.id)
            {
                let q = rect(item.a, item.b, item.sill, item.height);
                let win = item.kind == Kind::Window;
                d.fill(q, if win { 0xdbecef } else { 0xdcc4a5 });
                d.border(q, BLACK, 0.23);
                let f = (unit * 0.065).min(q.width().min(q.height()) * 0.2);
                d.border(q.shrink(f), GREY, 0.15);
                if win {
                    d.line(q.center_top(), q.center_bottom(), 0.18, GREY);
                    d.line(q.left_bottom(), q.right_bottom(), 0.35, BLUE);
                } else {
                    d.line(
                        q.left_center(),
                        q.left_center() + vec2(0.2 * unit, 0.),
                        0.32,
                        GREY,
                    );
                }
            }
        }
    }
    // BIM-13: Wände über der Wandkrone mit ihren Fenstern.
    for t in giebel {
        let q = |[s, z]: [f64; 2]| pos2(bis_aussen(s), -z as f32 * unit);
        for f in t.flaechen {
            d.path(f.into_iter().map(q).collect::<Vec<_>>(), 0xf5f2ea, 0.);
        }
        for [von, bis] in t.kanten {
            d.line(q(von), q(bis), 0.26, BLACK);
        }
        for ([von, bis], fenster) in t.oeffnungen {
            let r = Rect::from_two_pos(q(von), q(bis));
            d.fill(r, if fenster { 0xdbecef } else { 0xc9d3d6 });
            d.border(r, BLACK, 0.23);
            if fenster {
                d.border(r.shrink((unit * 0.065).min(r.width().min(r.height()) * 0.2)), GREY, 0.15);
                d.line(r.center_top(), r.center_bottom(), 0.18, GREY);
                d.line(r.left_bottom(), r.right_bottom(), 0.35, BLUE);
            }
        }
    }
    dach(&mut d, false);
    // BIM-15: Bekleidung, Pfosten und Riegel vor den Wänden dieser Ansicht.
    for t in crate::fassade::ansicht::ansicht(doc, b, ax) {
        let q = |[s, z]: [f64; 2]| pos2((s - x0) as f32 * unit, -z as f32 * unit);
        for tri in t.dreiecke {
            d.path(tri.map(q), t.farbe, 0.);
        }
        for [von, bis] in t.kanten {
            d.line(q(von), q(bis), 0.15, GREY);
        }
    }
    // BIM-38: Vordächer und Glasdächer der Wintergärten.
    for (umriss, farbe) in crate::vorbau::ansicht(doc, b, ax) {
        let mut q: Vec<_> = umriss.iter().map(|&[s, z]| pos2((s - x0) as f32 * unit, -z as f32 * unit)).collect();
        d.path(q.clone(), farbe, 0.);
        q.extend(q.first().copied());
        d.path(q, GREY, 0.15);
    }
    // BIM-42: Wand- und Dachplatten der Hallen.
    for t in crate::halle::ansicht(b, ax) {
        let q = |[s, z]: [f64; 2]| pos2((s - x0) as f32 * unit, -z as f32 * unit);
        for tri in t.dreiecke {
            d.path(tri.map(q), t.farbe, 0.);
        }
        for [von, bis] in t.kanten {
            d.line(q(von), q(bis), 0.15, GREY);
        }
    }
    // BIM-32: Balkone vor der Fassade, von hinten nach vorn.
    for t in crate::balkon::ansicht(doc, b, ax) {
        let q = |s: f64, z: f64| pos2((s - x0) as f32 * unit, -z as f32 * unit);
        let r = Rect::from_two_pos(q(t.s[0], t.z[0]), q(t.s[1], t.z[1]));
        d.fill(r, t.farbe);
        d.border(r, GREY, 0.15);
    }
    if d.marks.is_empty() {
        return Err("Keine projizierbare Fassade.".into());
    }
    let r = d.bounds();
    crate::achsen::ansicht::ansicht_zeichnen(&mut d, b, ax, bis_aussen, sprache.zahlen == 2); // BIM-33
    if umfang == Umfang::Abgeleitet {
        let mut koten = super::dachbild::koten(b, &daecher);
        for k in &mut koten {
            k.text = sprache.begriff(&k.text);
        }
        super::hoehen::kotenreihe(&mut d, r.left() - 5., &|z| -z as f32 * unit, &koten, sprache.zahlen);
    }
    d.line(
        r.left_bottom() - vec2(4., 0.),
        r.right_bottom() + vec2(4., 0.),
        0.35,
        BLACK,
    );
    Ok(d)
}

/// Senkrechter Schnitt mit Verweisen auf die Anschlussdetails.
pub(super) fn schnitt(
    doc: &Doc,
    b: &Book,
    axis: crate::querschnitt::Axis,
    ix: usize,
    scale: u32,
    lang: usize,
    numbers: usize,
    texte: Textlage,
) -> Result<(Drawing, Vec<Verweis>), String> {
    if !axis.valid() {
        return Err("Schnittlinie fehlt.".into());
    }
    let (mut model, mut book) = (doc.clone(), b.clone());
    if ix >= b.house.as_ref().map_or(1, |h| h.levels.len()) {
        return Err("Bezugsebene fehlt.".into());
    }
    if let Some(h) = &mut book.house {
        h.switch(&mut model, ix);
    }
    let p = crate::schnitt::berechne(&model, axis.a, axis.b);
    let (img, hits) = schnittbild::zeichne(&model, &book, &p, None);
    let null = img.nullpunkt;
    let (mut d, k) = from_image(img, scale, lang, numbers)?;
    let hand = null.filter(|_| texte == Textlage::VonHand).map(|[x, y]| Hand {
        ansicht: Ansicht::Schnitt,
        texte: &b.texte,
        abbildung: Abbildung { null: pos2(x * k, y * k), je_m: vec2(1000., -1000.) / scale as f32 },
    });
    if texte != Textlage::Offen {
        crate::text::papierbild::ordnen(&mut d, hand.as_ref(), None);
    }
    let mut links = Vec::new();
    for hit in hits {
        let Some(i) = CUTS.iter().position(|c| *c == hit.cut) else {
            continue;
        };
        links.push(Verweis { ort: pos2(hit.x * k, hit.y * k), ziel: Source::Detail(hit.id, i), marke: None });
    }
    Ok((d, links))
}
/// Anschlussdetail eines Bauteils. DET-05 ordnet die Schrift selbst an. Erst
/// eine von Hand versetzte Beschriftung (DET-06) oder `ordnen` führt die
/// Zeichnung durch die gemeinsame Anordnung, sonst bleibt das Blatt, wie es war.
#[allow(clippy::too_many_arguments)]
pub(super) fn detail(
    doc: &Doc,
    b: &Book,
    id: u32,
    i: usize,
    scale: u32,
    lang: usize,
    numbers: usize,
    ordnen: bool,
) -> Result<Drawing, String> {
    let mut basis = Basis::read(b.plan(doc, id), id).ok_or("Das verknüpfte Bauteil fehlt.")?;
    b.locate(&mut basis);
    let cut = *CUTS.get(i).ok_or("Unbekannter Anschluss.")?;
    if !b.menus(&basis).contains(&cut) {
        return Err("Anschluss passt nicht zu Bauteil oder Geschoss.".into());
    }
    let s = b.spec(&basis);
    s.validate(&basis)?;
    if (s.total() - basis.thickness).abs() > 0.05 {
        return Err("Detailstärke weicht vom Modell ab.".into());
    }
    // DET-05: Alle Maßstäbe lesen dieselben Fachdaten des Fensters.
    let bild = if cut.opening() {
        let stufe = crate::detailstufe::Stufe::neu(scale).ok_or("Unbekannter Maßstab.")?;
        let daten = crate::anschlusskante::aus(&basis, &s, b, b.freiraeume.zu(id))?;
        let sprache = Sprache { lang, zahlen: numbers };
        let zusatz = crate::anschlussdetail::zusatz(doc, b, id, cut, sprache); // DET-03
        crate::detailstufe::zeichne_mit(&daten, &s, cut, stufe, zusatz.as_ref())?
    } else {
        Bild::build(cut, &s, &basis)
    };
    let (mut d, _) = from_image(bild, scale, lang, numbers)?;
    let ansicht = Ansicht::Detail { fenster: id, schnitt: i, massstab: scale };
    if ordnen || b.texte.lagen.values().any(|l| l.ansicht == ansicht) {
        let abbildung = Abbildung { null: Pos2::ZERO, je_m: Vec2::splat(1000. / scale as f32) };
        crate::text::papierbild::ordnen(&mut d, Some(&Hand { ansicht, texte: &b.texte, abbildung }), None);
    }
    Ok(d)
}
/// PLN-05: Schnittlinien mit Verweis an beiden Enden, für Grundriss und
/// Lageplan. Gezeichnet sind nur die Enden, das Haus bleibt frei. Mit `frei`
/// rücken die Zeichen in Richtung der Schnittlinie aus diesem Rechteck, etwa
/// vor die äußerste Maßkette des Ausführungsgrundrisses.
pub(crate) fn schnittmarken(d: &mut Drawing, b: &Book, at: &dyn Fn(Pt) -> Pos2, frei: Option<Rect>) -> Vec<Verweis> {
    let ebene = b.house.as_ref().map_or(0, |h| h.datum.ground);
    let mut linien = Vec::new();
    if let Some(a) = b.section {
        linien.push((a, Source::Section(ebene), "A".to_owned()));
    }
    for (name, a) in &b.section_lines {
        let ziel = Source::Fach(super::schnittlinie::NAME.into(), name.clone());
        linien.push((*a, ziel, super::schnittlinie::marke(name)));
    }
    let mut out = Vec::new();
    for (a, ziel, marke) in linien.into_iter().filter(|l| l.0.valid()) {
        let (von, bis) = (at(a.a), at(a.b));
        let u = (bis - von).normalized();
        for (p, u) in [(von, u), (bis, -u)] {
            let p = frei.map_or(p, |r| p - u * hinaus(p, -u, r.expand(12.5)));
            d.line(p + u * 5., p + u * 12., 0.5, BLACK);
            out.push(Verweis { ort: p, ziel: ziel.clone(), marke: Some(marke.clone()) });
        }
    }
    out
}
/// Weg von `p` in Richtung `u` bis zum Rand des Rechtecks, außerhalb null.
fn hinaus(p: Pos2, u: Vec2, r: Rect) -> f32 {
    let weg = |p: f32, u: f32, von: f32, bis: f32| if u.abs() < 1e-4 { f32::INFINITY } else { ((if u > 0. { bis } else { von }) - p) / u };
    weg(p.x, u.x, r.left(), r.right()).min(weg(p.y, u.y, r.top(), r.bottom())).max(0.)
}
/// Verweise auf die vier Ansichten außen an einem Rechteck.
pub(crate) fn ansichtsmarken(r: Rect, lang: usize) -> Vec<Verweis> {
    let orte = [r.center_bottom(), r.left_center(), r.center_top(), r.right_center()];
    let marken = [["S", "S", "S", "S"], ["W", "O", "W", "O"], ["N", "N", "N", "N"], ["O", "E", "E", "E"]];
    let marken = marken.map(|m| Some(m[lang.min(3)].to_owned()));
    let mut out = Vec::new();
    for (dir, (ort, marke)) in (0u8..).zip(orte.into_iter().zip(marken)) {
        out.push(Verweis { ort, ziel: Source::Elevation(dir), marke });
    }
    out
}
/// Alle Verweise eines abgeleiteten Grundrisses.
fn grundrissverweise(doc: &Doc, b: &Book, ix: usize, m: &Meta, s: &Sheets, d: &mut Drawing) -> Vec<Verweis> {
    let model = b.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
    let at = crate::planblatt::lage(model, m.scale);
    let mut out = schnittmarken(d, b, &at, None);
    let r = out.iter().fold(d.bounds(), |r, v| r.union(zeichenplatz(v))).expand(8.);
    out.extend(ansichtsmarken(r, m.lang));
    let platziert = s.pages.iter().flat_map(|p| &p.views).filter_map(|v| match &v.source {
        Source::Fach(art, key) if art == super::abwicklung::NAME => Some(key.as_str()),
        _ => None,
    });
    out.extend(super::abwicklung::verweise(doc, b, ix, platziert, &at));
    out
}

/// Zeichnung, ihre Verweise und was sie für Legende und Prüfung mitbringt.
type Quellbild = (Drawing, Vec<Verweis>, Blattangaben);
fn source(doc: &Doc, b: &Book, v: &View, s: &Sheets, umfang: Umfang) -> Result<Quellbild, String> {
    zeichnen(doc, b, v, s, umfang, false)
}
/// Zeichnet eine Ansicht. `offen` lässt die Texte an ihrer natürlichen Stelle,
/// damit der Vergleich in PLN-11 nur das Modell sieht.
fn zeichnen(
    doc: &Doc,
    b: &Book,
    v: &View,
    s: &Sheets,
    umfang: Umfang,
    offen: bool,
) -> Result<Quellbild, String> {
    let mut m = b.meta.clone();
    m.lang = s.terms.unwrap_or(m.lang);
    let numbers = s.numbers.unwrap_or(b.meta.lang);
    m.scale = v.scale;
    if v.source.token(b) != v.token {
        return Err("Die ursprüngliche Bauteilzuordnung fehlt.".into());
    }
    let mut links = Vec::new();
    let mut angaben = Blattangaben::default();
    let mut d = match v.source {
        Source::Plan(ix) => {
            let mut d = crate::planblatt::grundriss_offen(doc, b, &m, ix)?;
            if umfang == Umfang::Abgeleitet {
                links = grundrissverweise(doc, b, ix, &m, s, &mut d);
            }
            d
        }
        Source::Elevation(dir) => elevation(doc, b, dir, v.scale, Sprache { lang: m.lang, zahlen: numbers }, umfang)?,
        Source::Section(ix) => {
            let axis = b.section.ok_or("Schnittlinie fehlt.")?;
            let texte = if offen { Textlage::Offen } else { Textlage::VonHand };
            let (d, treffer) = schnitt(doc, b, axis, ix, v.scale, m.lang, numbers, texte)?;
            links = treffer;
            d
        }
        Source::Detail(id, i) => detail(doc, b, id, i, v.scale, m.lang, numbers, false)?,
        // PLN-18: Die Planliste liest das Planbuch.
        ref q if super::planliste::ist(q) => super::planliste::zeichnung(s, &m, s.dates.unwrap_or(b.meta.lang)),
        // PLN-05: Zeichnungsarten der Fachmodule.
        Source::Fach(ref art, ref objekt) => {
            let art = blattarten::finden(art).ok_or("Diese Blattart kennt die Programmversion nicht.")?;
            let vorlage = Vorlage { doc, book: b, objekt, massstab: v.scale, meta: &m, zahlen: numbers };
            let z = if offen && art.name == super::schnittlinie::NAME {
                super::schnittlinie::zeichnen_mit(&vorlage, Textlage::Offen)?
            } else {
                (art.zeichnen)(&vorlage)?
            };
            links = z.verweise;
            angaben = z.angaben;
            angaben.befunde.extend(z.offen.iter().map(|t| Befund::neu(Befundart::Angabe, t.clone(), None, None)));
            let mut d = z.bild;
            offene_angaben(&mut d, &z.offen);
            d
        }
        // PLN-08
        Source::Liste(l) => {
            if !offen && s.fortsetzung_fehlt(doc, b, &l) {
                return Err("Die Liste ist länger geworden. Bitte erneut auf Planblätter legen.".into());
            }
            let mut zahlen = m.clone();
            zahlen.lang = numbers;
            crate::listen::blatt::zeichnen(doc, b, &m, &zahlen, &l)?
        }
    };
    for mark in &mut d.marks {
        if let Mark::Text(_, t, ..) = mark {
            if matches!(v.source, Source::Plan(_))
                && t.trim().chars().next().is_some_and(|c| c.is_ascii_digit())
                && t.trim()
                    .trim_end_matches("m²")
                    .trim_end_matches('m')
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | ' '))
            {
                *t = super::sprache::label(t, 0, numbers);
            }
        }
        if let Mark::Path(_, _, w) = mark {
            *w *= v.pen / 0.25;
        }
    }
    if offen {
        return Ok((d, links, angaben));
    }
    // PLN-07: Alle Ansichten außer den Details, die `detail` anordnet.
    for z in links.iter().filter(|z| z.marke.is_some()) {
        d.freihalten(zeichenplatz(z));
    }
    match v.source {
        Source::Detail(..) | Source::Liste(_) => {} // PLN-08: Tabellen stehen fest
        ref q if super::planliste::ist(q) => {} // PLN-18
        Source::Plan(ix) => crate::planblatt::grundriss_ordnen(&mut d, doc, b, &m, ix),
        // PLN-13: Von Hand versetzte Texte gelten auch im Ausführungsgrundriss.
        _ => {
            let hand = angaben.grundriss.as_ref().map(|g| Hand {
                ansicht: Ansicht::Grundriss { ebene: g.ebene },
                texte: &b.texte,
                abbildung: g.abbildung,
            });
            let ausfuehrung = matches!(&v.source, Source::Fach(art, _) if blattarten::finden(art).is_some_and(|a| a.ausfuehrung));
            if ausfuehrung {
                crate::text::papierbild::ordnen_ausfuehrung(&mut d, hand.as_ref())
            } else {
                crate::text::papierbild::ordnen(&mut d, hand.as_ref(), None)
            }
        }
    }
    Ok((d, links, angaben))
}
/// Fehlende Angaben stehen unter der Zeichnung.
fn offene_angaben(d: &mut Drawing, offen: &[String]) {
    let r = d.bounds();
    if !r.is_finite() {
        return;
    }
    for (i, t) in offen.iter().enumerate() {
        d.text(r.left(), r.bottom() + 5. + 4. * i as f32, format!("Offen · {t}"), 2.5, REJECT, false, -1);
    }
}
/// Platz eines Verweiszeichens mit Marke.
pub(super) fn zeichenplatz(v: &Verweis) -> Rect {
    Rect::from_center_size(v.ort, vec2(11., 11.))
}
/// Kreis mit Marke, darunter die Nummer des Zielblatts. Ohne Zielblatt steht
/// dort ein Strich.
fn verweiszeichen(d: &mut Drawing, v: &Verweis, marke: &str, nr: Option<&str>) {
    let (p, r) = (v.ort, 5.);
    d.circle(p, r, 0xffffff, 0.);
    d.circle(p, r, BLUE, 0.3);
    d.line(p - vec2(r, 0.), p + vec2(r, 0.), 0.2, BLUE);
    d.text(p.x, p.y - 2.1, marke, 2.8, BLUE, true, 0);
    let nr = nr.unwrap_or("–");
    let groesse = (2.4 * 8. / crate::planblatt::width(nr, 2.4, true).max(8.)).max(1.4);
    d.text(p.x, p.y + 2.1, nr, groesse, BLACK, true, 0);
}
/// Zeichnung mit Verweiszeichen. Die Zeichen brauchen Platz, zählen aber
/// nicht zum Stand des Modells: Ihre Blattnummer folgt dem Planbuch.
fn umriss(d: &Drawing, pins: &[Verweis]) -> Rect {
    pins.iter().filter(|p| p.marke.is_some()).fold(d.bounds(), |r, p| r.union(zeichenplatz(p)))
}
fn blattmass(umriss: Rect) -> Vec2 {
    vec2((umriss.width() + 6.).max(66.), umriss.height() + 15.)
}
/// Platzbedarf einer abgeleiteten Ansicht auf dem Blatt.
pub(super) fn groesse(doc: &Doc, b: &Book, v: &View, s: &Sheets) -> Result<Vec2, String> {
    bedarf(doc, b, v, s).map(|x| x.0)
}
/// PLN-18: Platzbedarf mit den Angaben für die rechte Spalte.
pub(super) fn bedarf(doc: &Doc, b: &Book, v: &View, s: &Sheets) -> Result<(Vec2, Blattangaben), String> {
    let (d, pins, angaben) = source(doc, b, v, s, Umfang::Abgeleitet)?;
    let r = umriss(&d, &pins);
    if r.is_finite() { Ok((blattmass(r), angaben)) } else { Err("Keine gültige Ansicht.".into()) }
}
/// KI-16: Prüfung einer Zeichnung, die noch auf keinem Blatt liegt.
pub(super) fn vorschau(doc: &Doc, b: &Book, s: &Sheets, v: &View) -> Result<(Vec<Befund>, Blattangaben), String> {
    let (d, _, angaben) = source(doc, b, v, s, Umfang::Abgeleitet)?;
    Ok((vorpruefung::ansicht(doc, b, &v.source, &d, &angaben), angaben))
}
pub(super) fn vergleich(doc: &Doc, b: &Book, q: &Source, massstab: u32) -> Result<(String, Drawing), String> {
    let v = View::new(q.clone(), b, 0., 0., massstab);
    let (d, _, _) = zeichnen(doc, b, &v, &b.sheets, Umfang::Abgeleitet, true)?;
    Ok((fingerprint(&d), d))
}

fn fingerprint(d: &Drawing) -> String {
    let mut tmp = Vec::new();
    for row in &d.marks {
        match row {
            Mark::Path(ps, c, w) => {
                tmp.push(1);
                tmp.extend(c.to_le_bytes());
                tmp.extend(w.to_le_bytes());
                tmp.extend((ps.len() as u32).to_le_bytes());
                for p in ps {
                    tmp.extend(p.x.to_le_bytes());
                    tmp.extend(p.y.to_le_bytes());
                }
            }
            Mark::Text(p, t, size, c, bold, rot) => {
                tmp.push(2);
                for n in [p.x, p.y, *size, *rot] {
                    tmp.extend(n.to_le_bytes());
                }
                tmp.extend(c.to_le_bytes());
                tmp.push(*bold as u8);
                tmp.extend((t.len() as u32).to_le_bytes());
                tmp.extend(t.as_bytes());
            }
        }
    }
    crate::referenzen::sha256(&tmp)
}
thread_local! {
    /// Zuletzt verglichene Ansichten. Beim Ziehen am Blatt ändert sich nichts.
    static VERGLICHEN: RefCell<Vec<(String, Vergleich)>> = const { RefCell::new(Vec::new()) };
}
/// PLN-11: Unterschied einer Ansicht zu ihrer Fassung im Modellstand `alt`.
/// Beide Seiten zeichnet das Programm mit heutigem Maßstab und Stift.
fn unterschied(
    (doc, b): (&Doc, &Book),
    (stand, alt): (&str, &(Doc, Book)),
    v: &View,
    s: &Sheets,
    umfang: Umfang,
    fertig: &Drawing,
    hash: &str,
) -> Vergleich {
    let ableiten = umfang == Umfang::Abgeleitet;
    let schluessel = super::revision::digest(&(
        (stand, hash, &v.source, &v.token, v.scale),
        (s.terms, s.numbers, &b.meta, &b.texte.lagen, ableiten),
    ));
    let da = VERGLICHEN.with_borrow(|l| l.iter().find(|e| e.0 == schluessel).map(|e| e.1.clone()));
    if let Some(da) = da {
        return da;
    }
    let frueher = super::stand::ansicht(v, &alt.1);
    let bilder = zeichnen(&alt.0, &alt.1, &frueher, s, umfang, true)
        .and_then(|a| Ok((a.0, zeichnen(doc, b, v, s, umfang, true)?.0)));
    let out = match bilder {
        Ok((a, n)) => vergleich::vergleichen(&a, &n, fertig, Lesart::von(&v.source)),
        Err(_) => Vergleich::ganz(),
    };
    VERGLICHEN.with_borrow_mut(|l| {
        l.insert(0, (schluessel, out.clone()));
        l.truncate(256);
    });
    out
}
/// Zahl der Markierungen in Worten.
fn befund(neu: &[Bereich], v: &Vergleich) -> String {
    let zahl = |art: Art| neu.iter().filter(|b| b.art == art).count();
    let mut t = Vec::new();
    match zahl(Art::Form) {
        0 => {}
        1 => t.push("1 Bereich".to_owned()),
        n => t.push(format!("{n} Bereiche")),
    }
    match zahl(Art::Angabe) {
        0 => {}
        1 => t.push("1 Angabe".to_owned()),
        n => t.push(format!("{n} Angaben")),
    }
    if v.entfallen {
        t.push("Einträge entfallen".into());
    }
    if v.ganz {
        t.push("ganze Ansicht, nicht im Einzelnen vergleichbar".into());
    }
    // Entfallenes kann außerhalb der heutigen Ansicht liegen.
    if t.is_empty() {
        t.push("Inhalt entfallen".into());
    }
    t.join(", ")
}
pub(super) fn linked(s: &Sheets, target: &Source) -> Option<(usize, usize)> {
    let suche = |passt: &dyn Fn(&Source) -> bool| {
        s.pages.iter().enumerate().find_map(|(i, p)| p.views.iter().position(|v| passt(&v.source)).map(|j| (i, j)))
    };
    // Der Schnitt A–A ist derselbe, gleich mit welchem Bezugsgeschoss.
    suche(&|q| q == target)
        .or_else(|| matches!(target, Source::Section(_)).then(|| suche(&|q| matches!(q, Source::Section(_))))?)
}
/// Auf Ausführungsplänen führen Schnitt- und Ansichtszeichen zum
/// Ausführungsblatt. `None`, solange es fehlt. Dann gilt der Entwurf.
fn ausfuehrungsziel(s: &Sheets, target: &Source) -> Option<Source> {
    use crate::ausfuehrung::{ansicht, schnitt};
    let (art, gegenstand) = match target {
        Source::Section(_) => (schnitt::NAME, schnitt::gegenstand(None)),
        Source::Fach(art, linie) if art == super::schnittlinie::NAME => (schnitt::NAME, schnitt::gegenstand(Some(linie))),
        Source::Elevation(dir) => (ansicht::NAME, dir.to_string()),
        _ => return None,
    };
    let ziel = Source::Fach(art.into(), gegenstand);
    linked(s, &ziel).is_some().then_some(ziel)
}
/// Breite der Revisionstabelle im Plankopf.
pub(super) const REVISIONEN: f32 = 93.;
/// Die letzten vier Ausgaben des Blatts, die neueste oben. Kopf und Zeilen
/// sind je 6 mm hoch, zusammen so hoch wie das Schriftfeld.
fn revisionstabelle(d: &mut Drawing, m: &Meta, p: &Sheet, x: f32, y: f32, unten: f32, date_lang: usize) {
    const SPALTEN: [f32; 4] = [0., 9., 27., 71.];
    const ZEILE: f32 = 6.;
    let kopf = [
        m.t("Ind.", "Ind.", "Rev.", "Ind."),
        m.t("Datum", "Data", "Date", "Date"),
        m.t("Änderung", "Modifica", "Change", "Modification"),
        m.t("Geprüft", "Verificato", "Checked", "Vérifié"),
    ];
    for s in SPALTEN {
        d.line(pos2(x + s, y), pos2(x + s, unten), 0.18, LIGHT);
    }
    let breit = |i: usize| SPALTEN.get(i + 1).copied().unwrap_or(REVISIONEN) - SPALTEN[i] - 2.4;
    for (i, t) in kopf.into_iter().enumerate() {
        d.field(x + SPALTEN[i] + 1.2, y + ZEILE * 0.5, t, 2.45, breit(i), true);
    }
    for (z, r) in p.revisionen.iter().rev().take(4).enumerate() {
        let oben = y + ZEILE * (z + 1) as f32;
        d.line(pos2(x, oben), pos2(x + REVISIONEN, oben), 0.13, LIGHT);
        let datum = super::sprache::datum(&r.datum, date_lang);
        for (i, t) in [&r.index, &datum, &r.text, &r.geprueft].into_iter().enumerate() {
            d.field(x + SPALTEN[i] + 1.2, oben + ZEILE * 0.5, t, 2.5, breit(i), i == 0);
        }
    }
}
fn titles(s: &Sheets, p: &Sheet, m: &Meta, w: f32, h: f32, d: &mut Drawing, date_lang: usize, veraltet: bool) {
    let frame = Rect::from_min_max(pos2(8., 8.), pos2(w - 8., h - 8.));
    d.border(frame, BLACK, 0.24);
    d.text(14., 15.5, "KIONOV   /   PLAN", 3., BLUE, true, -1);
    d.field(70., 15.5, &p.name, 3.8, w - 150., true);
    d.text(
        w - 14.,
        15.5,
        m.t("ENTWURF", "BOZZA", "DRAFT", "ÉTUDE"),
        2.7,
        GREY,
        true,
        1,
    );
    if veraltet {
        let t = m.t("VERALTET", "SUPERATA", "OUT OF DATE", "PÉRIMÉ");
        d.text(w - 42., 15.5, t, 3.2, REJECT, true, 1);
    }
    d.line(pos2(8., 22.), pos2(w - 8., 22.), 0.2, BLACK);
    let y = h - 38.;
    d.line(pos2(8., y), pos2(w - 8., y), 0.3, BLACK);
    let listen = p.nur_listen(); // PLN-08: ohne Maßstabsleiste
    let gezeichnet = p.views.iter().find(|v| listen || !matches!(v.source, Source::Liste(_)));
    let bar = gezeichnet.map_or(50, |v| v.scale);
    let len = if bar == 1 {
        50.
    } else if bar < 20 {
        200.
    } else if bar == 20 {
        1000.
    } else if bar < 500 {
        2000.
    } else {
        20_000.
    };
    let size = len / bar as f32;
    let x = 15.;
    for i in 0..if listen { 0 } else { 4 } {
        let r = Rect::from_min_size(
            pos2(x + size * i as f32 / 4., y + 13.),
            vec2(size / 4., 2.2),
        );
        if i % 2 == 0 {
            d.fill(r, BLACK)
        }
        d.border(r, BLACK, 0.15);
    }
    d.text(
        x,
        y + 7.,
        if listen {
            m.t("Ohne Maßstab", "Senza scala", "Not to scale", "Sans échelle").to_owned()
        } else {
            format!("1:{bar}   ·   {len:.0} mm")
        },
        2.8,
        BLACK,
        true,
        -1,
    );
    d.text(
        x,
        y + 22.,
        m.t(
            "Druck 100 %",
            "Stampa 100 %",
            "Print 100 %",
            "Imprimer à 100 %",
        ),
        2.45,
        GREY,
        false,
        -1,
    );
    let split = w - 179.;
    for at in [78., split, w - 75.] {
        d.line(pos2(at, y), pos2(at, h - 8.), 0.18, LIGHT);
    }
    // PLN-11: Die Revisionstabelle steht zwischen Projekt und Blattangaben.
    let projekt = if p.revisionen.is_empty() { split } else { split - REVISIONEN };
    if !p.revisionen.is_empty() {
        revisionstabelle(d, m, p, projekt, y, h - 8., date_lang);
    }
    let breit = projekt - 91.;
    d.field(84., y + 8., &m.project, 4., breit, true);
    d.field(
        84.,
        y + 16.,
        &format!("{}   /   {}", m.code, p.name),
        3.,
        breit,
        false,
    );
    d.field(84., y + 23., &m.author, 2.7, breit, false);
    d.text(
        split + 6.,
        y + 7.,
        format!("A{}   ·   {} × {} mm", 3 - p.format, w, h),
        3.,
        BLACK,
        true,
        -1,
    );
    d.text(
        split + 6.,
        y + 15.,
        super::sprache::datum(&m.date, date_lang),
        2.8,
        GREY,
        false,
        -1,
    );
    d.text(
        split + 6.,
        y + 23.,
        format!(
            "{}   /   {} {}",
            LANG[m.lang],
            m.t("Index", "Indice", "Revision", "Indice"),
            p.index
        ),
        2.8,
        GREY,
        false,
        -1,
    );
    d.fill(
        Rect::from_min_max(pos2(w - 75., y), pos2(w - 8., h - 8.)),
        0xe7f4f4,
    );
    d.field(w - 69., y + 11., &p.nr, 6., 55., true);
    d.text(
        w - 69.,
        y + 22.,
        format!(
            "{}   ·   {} {}",
            m.t("Planbuch", "Tavole", "Drawing set", "Carnet"),
            s.pages.len(),
            m.t("Blätter", "tavole", "sheets", "feuilles")
        ),
        2.7,
        BLUE,
        false,
        -1,
    );
    // PLN-05: Herkunft eines abgeleiteten Blatts.
    if let Some(stand) = p.stand.and_then(|nr| s.staende.iter().find(|x| x.nr == nr)) {
        let mut t = format!("{} {:02}", m.t("Modellstand", "Stato modello", "Model state", "État du modèle"), stand.nr);
        if !stand.datum.is_empty() {
            t = format!("{t}   ·   {}", super::sprache::datum(&stand.datum, date_lang));
        }
        d.text(w - 69., y + 27., t, 2.5, if veraltet { REJECT } else { GREY }, false, -1);
    }
}
pub(super) fn compose(doc: &Doc, b: &Book, s: &Sheets, ix: usize) -> Result<Layout, String> {
    compose_mit(doc, b, s, ix, &Marken::Vergleich)
}
pub(super) fn compose_mit(doc: &Doc, b: &Book, s: &Sheets, ix: usize, marken: &Marken<'_>) -> Result<Layout, String> {
    let sheet = s.pages.get(ix).ok_or("Blatt fehlt.")?;
    let Vec2 { x: w, y: h } = sheet.groesse().ok_or("Format fehlt.")?;
    // PLN-18: Ausführungspläne haben einen eigenen Blattaufbau.
    let papier = sheet.ausfuehrung.as_ref().map(|a| a.papier);
    let mut angaben: Vec<Blattangaben> = Vec::new();
    let mut offen: Vec<Punkt> = Vec::new();
    let mut meta = b.meta.clone();
    meta.lang = s.terms.unwrap_or(meta.lang);
    let m = &meta;
    let mut drawing = Drawing::default();
    let mut errors = vec![];
    let mut windows: Vec<Window> = vec![];
    if sheet.views.is_empty() {
        errors.push("Das Blatt ist leer.".into())
    }
    let safe = papier.map_or_else(
        || Rect::from_min_max(pos2(10., 23.), pos2(w - 10., h - 40.)),
        |p| p.zeichenflaeche().expand(0.1),
    );
    // PLN-05: Ein abgeleitetes Blatt zeichnet aus seinem Modellstand.
    let mut veraltet = Vec::new();
    let mut ohne_stand = false;
    let heute = matches!(marken, Marken::Heute);
    let modell = if heute { Ok(None) } else { super::stand::modell(s, sheet, b) }.unwrap_or_else(|e| {
        errors.push(e);
        ohne_stand = true;
        None
    });
    let (dz, bz) = modell.as_ref().map_or((doc, b), |m| (&m.0, &m.1));
    let umfang = if sheet.stand.is_some() { Umfang::Abgeleitet } else { Umfang::Laufend };
    // PLN-11: Vergleich mit der letzten Ausgabe.
    let basis = match marken {
        Marken::Vergleich => super::fassung::basis(s, &sheet.nr, b),
        _ => Vorlauf::Keine,
    };
    let (paare, entfallen) = match &basis {
        Vorlauf::Blatt { blatt, .. } => vergleich::paare(blatt, sheet),
        _ => (Vec::new(), Vec::new()),
    };
    let mut abgleich = Abgleich { grob: matches!(basis, Vorlauf::Pruefsummen), ..Default::default() };
    for (i, platz) in sheet.views.iter().enumerate() {
        let im_stand;
        let v = if modell.is_some() || heute {
            im_stand = super::stand::ansicht(platz, bz);
            &im_stand
        } else {
            platz
        };
        let label = v.source.label(m, bz);
        let gezeichnet = source(dz, bz, v, s, umfang);
        if modell.is_some() && !matches!(marken, Marken::Stand) {
            // Verglichen wird die fertige Zeichnung, nicht das ganze Modell.
            let heute = source(doc, b, &super::stand::ansicht(platz, b), s, umfang);
            let gleich = match (&gezeichnet, &heute) {
                (Ok(a), Ok(b)) => fingerprint(&a.0) == fingerprint(&b.0),
                (Err(_), Err(_)) => true,
                _ => false,
            };
            if !gleich {
                veraltet.push(label.clone());
            }
        }
        let lesbar = gezeichnet.is_ok();
        let (mut d, mut pins, angabe) = match gezeichnet {
            Ok(ink) => ink,
            Err(e) => {
                errors.push(format!("{label} · {e}"));
                let mut d = Drawing::default();
                d.text(0., 0., "Quelle prüfen", 3., REJECT, true, -1);
                (d, Vec::new(), Blattangaben::default())
            }
        };
        // PLN-18: Die Planliste folgt dem Planbuch und gilt nie als geändertes
        // Modell. Ihren Index setzt die Ausgabe.
        let hash = if super::planliste::ist(&v.source) {
            super::revision::digest(&super::planliste::NAME)
        } else {
            fingerprint(&d)
        };
        let box0 = umriss(&d, &pins);
        if !box0.is_finite() {
            return Err(format!("{label} · Keine gültige Ansicht."));
        }
        let pos = pos2(v.x, v.y);
        let rect = Rect::from_min_size(pos, blattmass(box0));
        let inside = Rect::from_min_size(pos + vec2(3., 11.), box0.size());
        if !safe.contains_rect(rect) {
            errors.push(format!(
                "{} · {label} ragt über die Zeichenfläche.",
                sheet.nr
            ));
        }
        if let Some(other) = windows.iter().find(|o| o.rect.intersects(rect)) {
            errors.push(format!(
                "{label} überschneidet sich mit {}.",
                other.source.label(m, bz)
            ));
        }
        let offset = inside.min - box0.min;
        // Der Vergleich braucht die Zeichnung vor dem Verschieben.
        let mut neu: Vec<Bereich> = Vec::new();
        let mut was: Vec<String> = Vec::new();
        match (&basis, paare.get(i).copied().flatten()) {
            (Vorlauf::Blatt { blatt, stand, modell: frueher }, Some(j)) if lesbar => {
                let u = unterschied((dz, bz), (stand.as_str(), &**frueher), v, s, umfang, &d, &hash);
                let feld = inside.expand(vergleich::RAND);
                neu.extend(u.bereiche.iter().filter_map(|x| x.auf_blatt(offset, feld)));
                if u.ganz {
                    neu.push(Bereich::neu(Art::Ansicht, rect));
                }
                if !u.gleich() {
                    was.push(befund(&neu, &u));
                }
                let (dazu, weg) = vergleich::ergaenzungen(&blatt.views[j].marks, &platz.marks);
                for n in dazu.iter().map(|n| &platz.marks[*n]) {
                    let at = |p: [f32; 2]| inside.min + vec2(p[0], p[1]) / platz.scale as f32;
                    let mut r = Rect::from_two_pos(at(n.a), at(n.b));
                    if !n.text.is_empty() {
                        let breit = super::druck::text_width(&n.text, 2.7, true);
                        r = r.union(Rect::from_center_size(at(n.b) - vec2(0., 2.), vec2(breit, 3.4)));
                    }
                    neu.push(Bereich::neu(Art::Angabe, r.expand(0.8)));
                }
                if weg || !dazu.is_empty() {
                    was.push("Ergänzungen geändert".into());
                }
            }
            (Vorlauf::Blatt { .. }, None) => {
                neu.push(Bereich::neu(Art::Ansicht, rect));
                was.push("neue Ansicht".into());
            }
            _ => {}
        }
        if papier.is_some() {
            if lesbar {
                let punkte = vorpruefung::ansicht(dz, bz, &v.source, &d, &angabe);
                offen.extend(punkte.into_iter().map(|x| Punkt::auf_blatt(i, x, offset)));
            }
            angaben.push(angabe);
        }
        d.translate(offset);
        drawing.marks.append(&mut d.marks);
        drawing.masslinien.append(&mut d.masslinien);
        for pin in &mut pins {
            pin.ort += offset;
            if modell.is_some() {
                pin.ziel = super::stand::ziel(&pin.ziel, bz, b);
            }
            if let Some(blatt) = papier.and_then(|_| ausfuehrungsziel(s, &pin.ziel)) {
                pin.ziel = blatt;
            }
            let ziel = linked(s, &pin.ziel).map(|(i, _)| s.pages[i].nr.as_str());
            match &pin.marke {
                Some(marke) => {
                    verweiszeichen(&mut drawing, pin, marke, ziel);
                    if papier.is_some() && ziel.is_none() {
                        let t = format!("Verweis {marke}: „{}“ ist auf keinem Blatt.", pin.ziel.label(m, b));
                        offen.push(Punkt::auf_blatt(i, Befund::neu(Befundart::Verweis, t, Some(pin.ort), None), Vec2::ZERO));
                    }
                }
                None if ziel.is_some() => drawing.circle(pin.ort, 3.8, BLUE, 0.32),
                None => {}
            }
        }
        let heading = if let Some(lang) = s.secondary.filter(|l| *l != m.lang) {
            let mut second = m.clone();
            second.lang = lang;
            format!("{}   /   {}", label, v.source.label(&second, bz))
        } else {
            label.clone()
        };
        drawing.text(
            pos.x + 2.,
            pos.y + 4.,
            format!("{:02}", i + 1),
            2.9,
            BLUE,
            true,
            -1,
        );
        drawing.field(
            pos.x + 11.,
            pos.y + 4.,
            &heading,
            3.,
            rect.width() - 34.,
            true,
        );
        drawing.text(
            rect.right() - 2.,
            pos.y + 4.,
            if super::planliste::ohne_massstab(&v.source) { String::new() } else { format!("1:{}", v.scale) },
            2.8,
            BLUE,
            true,
            1,
        );
        drawing.line(
            pos + vec2(2., 8.),
            pos2(rect.right() - 2., pos.y + 8.),
            0.17,
            LIGHT,
        );
        for n in &v.marks {
            let at = |p: [f32; 2]| inside.min + vec2(p[0], p[1]) / v.scale as f32;
            let (a, c) = (at(n.a), at(n.b));
            if n.basis != hash || !inside.contains(a) || !inside.contains(c) {
                errors.push(format!(
                    "{} · Ergänzung nach Modelländerung prüfen.",
                    sheet.nr
                ));
            }
            drawing.line(a, c, 0.28, if n.basis == hash { BLUE } else { REJECT });
            drawing.circle(a, 0.65, BLUE, 0.22);
            if !n.text.is_empty() {
                let half = super::druck::text_width(&n.text, 2.7, true) * 0.5;
                let bounds = Rect::from_center_size(c - vec2(0., 2.), vec2(half * 2., 3.4));
                if !inside.contains_rect(bounds) {
                    errors.push(format!(
                        "{} · Beschriftung der Ergänzung ragt aus der Ansicht.",
                        sheet.nr
                    ));
                }
                drawing.text(c.x, c.y - 2., &n.text, 2.7, BLUE, true, 0);
            }
        }
        let stamp = super::revision::digest(&(&hash, platz));
        if matches!(basis, Vorlauf::Pruefsummen) && super::revision::changed(s, &sheet.nr, i, &stamp) {
            neu.push(Bereich::neu(Art::Ansicht, rect));
            was.push("ganze Ansicht".into());
        }
        if !was.is_empty() {
            abgleich.was.push((label, was.join(", ")));
        }
        abgleich.bereiche.append(&mut neu);
        windows.push(Window {
            rect,
            inside,
            source: platz.source.clone(),
            hash,
            stamp,
            pins,
        });
    }
    match &basis {
        Vorlauf::Blatt { blatt, modell, .. } => {
            for j in entfallen {
                abgleich.was.push((blatt.views[j].source.label(m, &modell.1), "Ansicht entfallen".into()));
            }
        }
        Vorlauf::Pruefsummen if super::revision::weniger(s, &sheet.nr, sheet.views.len()) => {
            abgleich.was.push((sheet.name.clone(), "Ansicht entfallen".into()));
        }
        _ => {}
    }
    let (bereiche, zeichen) = match marken {
        Marken::Fest(alle) => (alle.get(&sheet.nr).map_or(&[][..], |v| &v[..]), sheet.index.clone()),
        _ => (&abgleich.bereiche[..], super::revision::kuenftig(s, sheet)),
    };
    vergleich::markieren(&mut drawing, bereiche, &zeichen, safe);
    let datum = s.dates.unwrap_or(b.meta.lang);
    let mut status = None;
    if let Some(papier) = papier {
        let mut rahmen = Rahmen {
            kopf: &s.kopf,
            p: sheet,
            papier,
            m,
            doc: dz,
            b: bz,
            zahlen: s.numbers.unwrap_or(b.meta.lang),
            datum,
            angaben: &angaben,
            quellen: sheet.views.iter().map(|v| (&v.source, v.scale)).collect(),
            status: Status::ZurPruefung,
            veraltet: !veraltet.is_empty(),
        };
        offen.extend(vorpruefung::plankopf(s, m, bz, papier.plankopf(), &rahmen.nur_quellen(), &angaben));
        if !rahmen.spalte_reicht() {
            offen.push(Punkt::blatt(Befundart::Angabe, SPALTE_VOLL, Some(papier.spalte().center())));
        }
        let mut ansichten: Vec<String> = windows.iter().map(|w| w.stamp.clone()).collect();
        if super::planliste::auf(sheet) {
            ansichten.push(super::planliste::inhalt(s));
        }
        rahmen.status = ausfuehrungsblatt::status(&s.kopf, sheet, m, &ansichten, offen.len() + errors.len());
        rahmen.zeichnen(&mut drawing);
        status = Some(rahmen.status);
    } else {
        titles(s, sheet, m, w, h, &mut drawing, datum, !veraltet.is_empty());
    }
    Ok(Layout {
        page: Page { w, h, d: drawing },
        windows,
        errors,
        veraltet,
        ohne_stand,
        abgleich,
        offen,
        status,
        angaben,
    })
}
pub(super) fn pdf(doc: &Doc, b: &Book, s: &Sheets) -> Result<Vec<u8>, String> {
    pdf_mit(doc, b, s, &Marken::Vergleich)
}
pub(super) fn pdf_mit(doc: &Doc, b: &Book, s: &Sheets, marken: &Marken<'_>) -> Result<Vec<u8>, String> {
    s.validate()?;
    let mut pages = Vec::new();
    for ix in 0..s.pages.len() {
        let l = compose_mit(doc, b, s, ix, marken)?;
        if let Some(error) = l.errors.first() {
            return Err(format!("{} · {error}", s.pages[ix].nr));
        }
        pages.push(l);
    }
    super::druck::write(&pages, s)
}
