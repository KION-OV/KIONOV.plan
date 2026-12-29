use super::*;
use crate::{
    papier::{Bild, Mark as Vektor},
    schnittbild,
    text::schild::{Abbildung, Ansicht, Hand, Name},
};

const BLACK: u32 = 0x172b3b;
const BLUE: u32 = 0x00788c;
const GREY: u32 = 0x526775;
const LIGHT: u32 = 0xbdced4;
const REJECT: u32 = 0xb43d31;
const NONE: u32 = 0xffffffff;

pub(super) struct Window {
    pub rect: Rect,
    pub inside: Rect,
    pub source: Source,
    pub hash: String,
    pub stamp: String,
    pub pins: Vec<(Pos2, Source)>,
}
pub(super) struct Layout {
    pub page: Page,
    pub windows: Vec<Window>,
    pub errors: Vec<String>,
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
        let anker = b.gruppen.iter().find(|g| (g.von..g.bis).contains(&i)).map(|g| g.anker);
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
        d.namen.push(Name { fest: g.fest, ..Name::neu(stellen[g.von], stellen[g.bis], g.schluessel, anker) });
    }
    Ok((d, k))
}

fn elevation(doc: &Doc, b: &Book, dir: u8, scale: u32, numbers: usize) -> Result<Drawing, String> {
    let mut d = Drawing::default();
    let ax = |p: Pt| match dir {
        0 => (p.x, p.y),
        1 => (p.y, -p.x),
        2 => (-p.x, -p.y),
        _ => (-p.y, p.x),
    };
    let unit = 1000. / scale as f32;
    let x0 = doc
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
    for i in 0..h.map_or(1, |h| h.levels.len()) {
        let level = h.map_or(doc, |h| h.doc(doc, i));
        let z = h.map_or(0., |h| h.z(i)) as f32;
        let mut walls = level
            .items
            .iter()
            .filter(|w| w.kind == Kind::Wall && (x(w.a) - x(w.b)).abs() > 0.01)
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
    crate::achsen::ansicht::ansicht_zeichnen(&mut d, b, ax, bis_aussen, numbers == 2); // BIM-33
    d.line(
        r.left_bottom() - vec2(4., 0.),
        r.right_bottom() + vec2(4., 0.),
        0.35,
        BLACK,
    );
    Ok(d)
}

/// Gebäudeschnitt A–A in Papiermillimetern mit geordneten Beschriftungen.
pub(super) fn schnitt(
    doc: &Doc,
    b: &Book,
    ix: usize,
    scale: u32,
    lang: usize,
    numbers: usize,
) -> Result<(Drawing, f32, Vec<schnittbild::Treffer>), String> {
    let axis = b
        .section
        .filter(|a| a.valid())
        .ok_or("Schnittlinie fehlt.")?;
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
    let hand = null.map(|[x, y]| Hand {
        ansicht: Ansicht::Schnitt,
        texte: &b.texte,
        abbildung: Abbildung { null: pos2(x * k, y * k), je_m: vec2(1000., -1000.) / scale as f32 },
    });
    crate::text::papierbild::ordnen(&mut d, hand.as_ref(), None);
    Ok((d, k, hits))
}

fn source(
    doc: &Doc,
    b: &Book,
    v: &View,
    s: &Sheets,
) -> Result<(Drawing, Vec<(Pos2, Source)>), String> {
    let mut m = b.meta.clone();
    m.lang = s.terms.unwrap_or(m.lang);
    let numbers = s.numbers.unwrap_or(b.meta.lang);
    m.scale = v.scale;
    if v.source.token(b) != v.token {
        return Err("Die ursprüngliche Bauteilzuordnung fehlt.".into());
    }
    let mut links = Vec::new();
    let mut d = match v.source {
        Source::Plan(ix) => crate::planblatt::grundriss_offen(doc, b, &m, ix)?,
        Source::Elevation(dir) => elevation(doc, b, dir, v.scale, numbers)?,
        Source::Section(ix) => {
            let (d, k, hits) = schnitt(doc, b, ix, v.scale, m.lang, numbers)?;
            for hit in hits {
                let Some(i) = CUTS.iter().position(|c| *c == hit.cut) else {
                    continue;
                };
                links.push((pos2(hit.x * k, hit.y * k), Source::Detail(hit.id, i)));
            }
            d
        }
        Source::Detail(id, i) => {
            let mut basis =
                Basis::read(b.plan(doc, id), id).ok_or("Das verknüpfte Bauteil fehlt.")?;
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
                let stufe = crate::detailstufe::Stufe::neu(v.scale).ok_or("Unbekannter Maßstab.")?;
                let daten = crate::anschlusskante::aus(&basis, &s, b, b.freiraeume.zu(id))?;
                let sprache = Sprache { lang: m.lang, zahlen: numbers };
                let zusatz = crate::anschlussdetail::zusatz(doc, b, id, cut, sprache); // DET-03
                crate::detailstufe::zeichne_mit(&daten, &s, cut, stufe, zusatz.as_ref())?
            } else {
                Bild::build(cut, &s, &basis)
            };
            from_image(bild, v.scale, m.lang, numbers)?.0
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
    // PLN-07: Alle Ansichten außer den Details, die DET-05 selbst anordnet.
    match v.source {
        Source::Detail(..) => {}
        Source::Plan(ix) => crate::planblatt::grundriss_ordnen(&mut d, doc, b, &m, ix),
        _ => crate::text::papierbild::ordnen(&mut d, None, None),
    }
    Ok((d, links))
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
pub(super) fn linked(s: &Sheets, target: Source) -> Option<(usize, usize)> {
    s.pages.iter().enumerate().find_map(|(i, p)| {
        p.views
            .iter()
            .position(|v| v.source == target)
            .map(|j| (i, j))
    })
}
fn titles(s: &Sheets, p: &Sheet, m: &Meta, w: f32, h: f32, d: &mut Drawing, date_lang: usize) {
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
    d.line(pos2(8., 22.), pos2(w - 8., 22.), 0.2, BLACK);
    let y = h - 38.;
    d.line(pos2(8., y), pos2(w - 8., y), 0.3, BLACK);
    let bar = p.views.first().map_or(50, |v| v.scale);
    let len = if bar == 1 {
        50.
    } else if bar < 20 {
        200.
    } else if bar == 20 {
        1000.
    } else {
        2000.
    };
    let size = len / bar as f32;
    let x = 15.;
    for i in 0..4 {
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
        format!("1:{bar}   ·   {len:.0} mm"),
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
    d.field(84., y + 8., &m.project, 4., split - 91., true);
    d.field(
        84.,
        y + 16.,
        &format!("{}   /   {}", m.code, p.name),
        3.,
        split - 91.,
        false,
    );
    d.field(84., y + 23., &m.author, 2.7, split - 91., false);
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
}
pub(super) fn compose(doc: &Doc, b: &Book, s: &Sheets, ix: usize) -> Result<Layout, String> {
    let sheet = s.pages.get(ix).ok_or("Blatt fehlt.")?;
    let (w, h) = *SIZES.get(sheet.format).ok_or("Format fehlt.")?;
    let mut meta = b.meta.clone();
    meta.lang = s.terms.unwrap_or(meta.lang);
    let m = &meta;
    let mut drawing = Drawing::default();
    let mut errors = vec![];
    let mut windows: Vec<Window> = vec![];
    if sheet.views.is_empty() {
        errors.push("Das Blatt ist leer.".into())
    }
    let safe = Rect::from_min_max(pos2(10., 23.), pos2(w - 10., h - 40.));
    for (i, v) in sheet.views.iter().enumerate() {
        let label = v.source.label(m, b);
        let (mut d, mut pins) = match source(doc, b, v, s) {
            Ok(ink) => ink,
            Err(e) => {
                errors.push(format!("{label} · {e}"));
                let mut d = Drawing::default();
                d.text(0., 0., "Quelle prüfen", 3., REJECT, true, -1);
                (d, Vec::new())
            }
        };
        let hash = fingerprint(&d);
        let box0 = d.bounds();
        if !box0.is_finite() {
            return Err(format!("{label} · Keine gültige Ansicht."));
        }
        let pos = pos2(v.x, v.y);
        let rect =
            Rect::from_min_size(pos, vec2((box0.width() + 6.).max(66.), box0.height() + 15.));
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
                other.source.label(m, b)
            ));
        }
        let offset = inside.min - box0.min;
        d.translate(offset);
        drawing.marks.append(&mut d.marks);
        for (pt, target) in &mut pins {
            *pt += offset;
            if linked(s, *target).is_some() {
                drawing.circle(*pt, 3.8, BLUE, 0.32);
            }
        }
        let heading = if let Some(lang) = s.secondary.filter(|l| *l != m.lang) {
            let mut second = m.clone();
            second.lang = lang;
            format!("{}   /   {}", label, v.source.label(&second, b))
        } else {
            label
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
            format!("1:{}", v.scale),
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
        let stamp = super::revision::digest(&(&hash, v));
        if safe.contains_rect(rect) && super::revision::changed(s, &sheet.nr, i, &stamp) {
            super::revision::cloud(&mut drawing, rect);
        }
        windows.push(Window {
            rect,
            inside,
            source: v.source,
            hash,
            stamp,
            pins,
        });
    }
    titles(
        s,
        sheet,
        m,
        w,
        h,
        &mut drawing,
        s.dates.unwrap_or(b.meta.lang),
    );
    Ok(Layout {
        page: Page { w, h, d: drawing },
        windows,
        errors,
    })
}
pub(super) fn pdf(doc: &Doc, b: &Book, s: &Sheets) -> Result<Vec<u8>, String> {
    s.validate()?;
    let mut pages = Vec::new();
    for ix in 0..s.pages.len() {
        let l = compose(doc, b, s, ix)?;
        if let Some(error) = l.errors.first() {
            return Err(format!("{} · {error}", s.pages[ix].nr));
        }
        pages.push(l);
    }
    super::druck::write(&pages, s)
}
