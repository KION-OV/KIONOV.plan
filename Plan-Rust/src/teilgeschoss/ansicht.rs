//! Flächen je Ebene. Jeder Raum gehört zu seinem Geschoss oder zu der
//! Halbebene, in der sein Schwerpunkt liegt. Lufträume und Rücksprünge der
//! Geschosse darunter werden abgezogen, damit die Fläche nur dort zählt, wo
//! ein Boden liegt. Boden, 3D und Schnitt der Halbebene kommen aus ihrer
//! mehrschichtigen Decke (BIM-12).
use super::{Hoehen, Teilebenen};
use crate::detail::Book;
use crate::kern::{Doc, Pt};

/// Eine Zeile der Flächenübersicht.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub(crate) ebene: usize,
    /// Halbebene oder `None` für das Geschoss selbst.
    pub(crate) teil: Option<u32>,
    /// Fertigfußboden absolut.
    pub(crate) okff: f64,
    pub(crate) raeume: usize,
    /// Raumfläche vor dem Abzug.
    pub(crate) flaeche: f64,
    /// Anteil über Lufträumen und Rücksprüngen.
    pub(crate) abzug: f64,
    pub(crate) licht: f64,
    /// Ohne erkannten Raum steht die Fläche der Kontur der Halbebene.
    pub(crate) aus_kontur: bool,
}
impl Zeile {
    pub(crate) fn zaehlt(&self) -> f64 {
        (self.flaeche - self.abzug).max(0.)
    }
}

fn plan<'a>(doc: &'a Doc, book: &'a Book, ebene: usize) -> &'a Doc {
    book.house.as_ref().map_or(doc, |h| h.doc(doc, ebene))
}

/// Flächen aller Geschosse und Halbebenen von unten nach oben.
pub(crate) fn flaechen(doc: &Doc, book: &Book) -> Vec<Zeile> {
    let h = Hoehen::aus(book);
    let m = &book.teilebenen;
    let mut out = Vec::new();
    for ebene in 0..h.anzahl() {
        let rooms = crate::raeume::mit_oeffnung(plan(doc, book, ebene), book.house.as_ref(), ebene);
        let mut geschoss = Zeile {
            ebene,
            teil: None,
            okff: h.z(ebene),
            raeume: 0,
            flaeche: 0.,
            abzug: 0.,
            licht: h.decke_unten(ebene) - h.z(ebene),
            aus_kontur: false,
        };
        let mut teile: Vec<Zeile> = m
            .teile_auf(ebene)
            .map(|t| Zeile {
                ebene,
                teil: Some(t.id),
                okff: t.z(&h),
                raeume: 0,
                flaeche: 0.,
                abzug: 0.,
                licht: t.licht(&h),
                aus_kontur: false,
            })
            .collect();
        for r in &rooms {
            let ziel = m
                .teil_bei(ebene, r.mitte)
                .and_then(|t| teile.iter_mut().find(|z| z.teil == Some(t.id)))
                .unwrap_or(&mut geschoss);
            ziel.raeume += 1;
            ziel.flaeche += r.flaeche;
            ziel.abzug += m.abzug(ebene, &r.punkte).min(r.flaeche);
        }
        for z in &mut teile {
            if z.raeume == 0 {
                let t = &m.teile[&z.teil.unwrap()];
                z.flaeche = t.flaeche();
                z.abzug = m.abzug(ebene, &t.kontur);
                z.aus_kontur = true;
            }
        }
        out.push(geschoss);
        out.extend(teile);
    }
    out
}

/// Gezählte Fläche des ganzen Gebäudes.
pub(crate) fn summe(doc: &Doc, book: &Book) -> f64 {
    flaechen(doc, book).iter().map(Zeile::zaehlt).sum()
}

/// Vierecke (Abstand ab A, Höhe) der Böden aller Halbebenen im Schnitt A–B
/// mit ihrer Halbebene. Grundlage der Podestkontrolle in zwei Schnitten.
pub(crate) fn schnitt(book: &Book, a: Pt, b: Pt) -> Vec<(u32, f64, f64, f64)> {
    let mut out = Vec::new();
    for t in book.teilebenen.teile.values() {
        let Some(d) = t.decke.and_then(|d| book.decken.get(d)) else {
            continue;
        };
        let Ok(teile) = crate::platte::decke::geometrie::schnitt(d, a, b) else {
            continue;
        };
        // Oberste Schicht: ihre Oberkante ist der Fertigfußboden.
        let oben = teile.iter().map(|s| s.oben[0].max(s.oben[1])).fold(f64::MIN, f64::max);
        let von = teile.iter().map(|s| s.von).fold(f64::MAX, f64::min);
        let bis = teile.iter().map(|s| s.bis).fold(f64::MIN, f64::max);
        if !teile.is_empty() {
            out.push((t.id, von, bis, oben));
        }
    }
    out
}

/// Zwischenpodest der Treppe ab `lower` im Schnitt A–B: Abstand ab A von,
/// bis und absolute Oberkante. `None`, wenn der Schnitt es nicht trifft.
pub(crate) fn podest_im_schnitt(book: &Book, k: impl Into<crate::treppe::Kennung>, a: Pt, b: Pt) -> Option<(f64, f64, f64)> {
    let h = Hoehen::aus(book);
    let k: crate::treppe::Kennung = k.into();
    let ecken = super::podestflaeche(book, k)?;
    let z = h.z(k.lower) + super::podesthoehe(book, k)?;
    let (von, bis) = crate::platte::strecken(&ecken, a, b).into_iter().next()?;
    Some((von, bis, z))
}

fn bezeichnung(m: &Teilebenen, z: &Zeile, book: &Book, lang: usize) -> (String, String) {
    let ebene = book.level_label(z.ebene, lang, false);
    match z.teil.and_then(|id| m.teile.get(&id)) {
        Some(t) => (ebene, t.titel()),
        None => (ebene, String::new()),
    }
}

/// Tabelle „Ebenen und Lufträume“ für den Mengenauszug. `None`, wenn das
/// Projekt weder Halbebenen noch Lufträume hat.
pub(crate) fn tabelle(doc: &Doc, book: &Book, m: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    let modell = &book.teilebenen;
    if modell.teile.is_empty() && modell.freie().next().is_none() {
        return None; // Schacht und Rampe haben eine eigene Tabelle (BIM-16).
    }
    let zahl = |v: f64, n: usize| {
        let s = format!("{v:.n$}");
        if m.lang == 2 {
            s
        } else {
            s.replace('.', ",")
        }
    };
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    let mut rows: Vec<Vec<String>> = flaechen(doc, book)
        .iter()
        .map(|z| {
            let (ebene, teil) = bezeichnung(modell, z, book, m.lang);
            vec![
                ebene,
                if z.teil.is_some() {
                    format!("{} · {teil}", m.t("Teilgeschoss", "Piano sfalsato", "Split level", "Demi-niveau"))
                } else {
                    s("Geschoss", "Piano", "Storey", "Étage")
                },
                zahl(z.okff, 3),
                if z.aus_kontur {
                    s("Kontur", "Contorno", "Outline", "Contour")
                } else {
                    z.raeume.to_string()
                },
                zahl(z.flaeche, 2),
                zahl(z.abzug, 2),
                zahl(z.zaehlt(), 2),
                zahl(z.licht, 2),
            ]
        })
        .collect();
    let h = Hoehen::aus(book);
    for b in modell.freie() {
        rows.push(vec![
            format!(
                "{} – {}",
                book.level_label(b.ebene, m.lang, false),
                book.level_label(b.bis, m.lang, false)
            ),
            format!(
                "{} · {}",
                match b.art {
                    super::Art::Luftraum => m.t("Luftraum", "Vuoto", "Void", "Vide"),
                    super::Art::Ruecksprung => m.t("Rücksprung", "Arretramento", "Setback", "Retrait"),
                    // BIM-16: kommen hier nicht vor, siehe Tabelle „Rampen und Schächte“.
                    super::Art::Schacht | super::Art::Rampe => b.art.label(),
                },
                b.kennung()
            ),
            zahl(h.z(b.ebene), 3),
            String::new(),
            zahl(b.flaeche(), 2),
            String::new(),
            format!(
                "{} {}",
                m.t("Boden nur", "Solaio solo", "Floor only", "Sol uniquement"),
                book.level_label(b.ebene, m.lang, false)
            ),
            zahl(h.decke_unten(b.bis) - h.z(b.ebene), 2),
        ]);
    }
    Some(crate::mengen::Table {
        title: s("Ebenen und Lufträume", "Livelli e vuoti", "Levels and voids", "Niveaux et vides"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Bereich", "Zona", "Zone", "Zone"),
            s("OKFF m", "Quota m", "FFL m", "Niveau fini m"),
            s("Räume", "Vani", "Rooms", "Pièces"),
            s("Fläche m²", "Area m²", "Area m²", "Surface m²"),
            s("Luftraum m²", "Vuoto m²", "Void m²", "Vide m²"),
            s("Zählt m²", "Computata m²", "Counted m²", "Comptée m²"),
            s("Lichte Höhe m", "Altezza netta m", "Clear height m", "Hauteur libre m"),
        ],
        rows,
        info: s(
            "Räume zählen in dem Geschoss oder Teilgeschoss, in dem ihr Schwerpunkt liegt. Über Lufträumen und Rücksprüngen zählt die Fläche nur dort, wo ein Boden vorhanden ist.",
            "I vani contano nel piano o piano sfalsato in cui si trova il baricentro. Sopra vuoti e arretramenti l'area conta solo dove esiste un solaio.",
            "Rooms count on the storey or split level containing their centroid. Above voids and setbacks area counts only where a floor exists.",
            "Les pièces comptent à l'étage ou au demi-niveau de leur centre. Au-dessus des vides et retraits, la surface ne compte que là où un sol existe.",
        ),
    })
}

/// Höhenkoten der Halbebenen im Schnitt A–B: Abstand ab A in der Mitte der
/// geschnittenen Strecke, Höhe des Fertigfußbodens und Beschriftung.
pub(crate) fn schnittkoten(book: &Book, a: Pt, b: Pt) -> Vec<(f64, f64, String)> {
    schnitt(book, a, b)
        .into_iter()
        .filter_map(|(id, von, bis, z)| {
            let t = book.teilebenen.teile.get(&id)?;
            Some(((von + bis) / 2., z, format!("{} {}", t.kennung(), crate::gebaeude::elevation(z))))
        })
        .collect()
}
