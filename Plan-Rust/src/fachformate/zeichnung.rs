//! Grundriss eines Geschosses als SVG oder DXF. Den Plan schreibt `export`,
//! von hier kommen Kopfangaben, Achsraster, Stützen, Träger, Raumbeschriftung
//! und freie Texte. Texte sind wie im Planblatt für den Projektmaßstab
//! bemessen.
use super::angaben::{Achsen, Angaben};
use super::{geschosse, klar, R};
use crate::{
    detail::Book,
    export::{self, Ebene, Schrift, Seite, Zusatz},
    kern::{Doc, Pt},
    text::{self, Ausrichtung},
};

/// Papiermillimeter wie im Planblatt.
const BLASE: f64 = 4.;
const ACHSNAME: f64 = 3.6;
const ACHSNAME_LANG: f64 = 2.7;
const RAUM: f64 = 2.5;
/// Zeilenabstand der Raumbeschriftung je Schriftgröße.
const ZEILE: f64 = 1.4;

fn ebene(name: &'static str, svg: &'static str, dxf: u8, strich: f64) -> Ebene {
    Ebene { name, svg, dxf, strich, linien: Vec::new(), kreise: Vec::new(), texte: Vec::new() }
}
fn ring(e: &mut Ebene, punkte: &[Pt]) {
    let naechste = punkte.iter().cycle().skip(1);
    e.linien.extend(punkte.iter().zip(naechste).map(|(a, b)| (*a, *b)));
}

/// `book` zeigt bereits das Geschoss `ix`, `doc` ist sein Plan.
fn zusatz(doc: &Doc, book: &Book, ix: usize, kopf: Vec<String>) -> Zusatz {
    let mm = text::mm_zu_m(book.meta.scale);
    let mut achsen = ebene("ACHSEN", "#6f7f88", 8, 0.009);
    for (_, _, a, l) in book.achsen.alle() {
        achsen.linien.push((l.a, l.b));
        let laenge = l.a.dist(l.b);
        if laenge < 1e-9 {
            continue;
        }
        let ort = l.a + (l.a - l.b) * (BLASE * mm / laenge);
        achsen.kreise.push((ort, BLASE * mm));
        let g = if a.name.chars().count() > 2 { ACHSNAME_LANG } else { ACHSNAME };
        achsen.texte.push(Schrift { ort, drehung: 0., groesse: g * mm, seite: Seite::Mitte, text: klar(&a.name) });
    }
    let mut stuetzen = ebene("STUETZEN", "#263846", 7, 0.021);
    for s in book.tragwerk.stuetzen.values().filter(|s| s.ebene == ix) {
        ring(&mut stuetzen, &s.kontur());
    }
    let mut traeger = ebene("TRAEGER", "#778b9c", 8, 0.010);
    for t in book.tragwerk.traeger.values().filter(|t| t.ebene == ix) {
        ring(&mut traeger, &t.kontur());
    }
    let mut raeume = ebene("RAUMTEXT", "#24343d", 7, 0.009);
    let rooms = crate::raeume::im_projekt(doc, book, ix);
    for (s, r) in crate::raumdaten::stamps(book, ix, &rooms).into_iter().zip(&rooms) {
        let mut zeilen = vec![format!("{} {}", s.info.number, s.info.name).trim().to_owned()];
        // Offene Umrisse reichen nur bis zur Wandachse, ihre Fläche gilt nicht.
        if r.innen {
            zeilen.push(format!("{} m²", crate::mengen::number(&book.meta, r.flaeche, 2)));
        }
        let mitte = (zeilen.len() - 1) as f64 * 0.5;
        for (k, z) in zeilen.iter().enumerate() {
            raeume.texte.push(Schrift {
                ort: r.mitte + Pt::new(0., (k as f64 - mitte) * RAUM * ZEILE * mm),
                drehung: 0.,
                groesse: RAUM * mm,
                seite: Seite::Mitte,
                text: klar(z),
            });
        }
    }
    let mut texte = ebene("TEXT", "#24343d", 7, 0.009);
    for (_, t) in book.texte.auf_ebene(ix) {
        let lage = text::lage(doc, book, t);
        let g = text::zeichnen::geometrie(t, &lage, book.meta.scale);
        if t.rahmen {
            ring(&mut texte, &g.rahmen);
        }
        texte.linien.extend(g.linie);
        if let Some(p) = g.pfeil {
            ring(&mut texte, &p);
        }
        let seite = match t.ausrichtung {
            Ausrichtung::Links => Seite::Links,
            Ausrichtung::Mitte => Seite::Mitte,
            Ausrichtung::Rechts => Seite::Rechts,
        };
        for (z, ort) in g.zeilen.iter().filter(|(z, _)| !z.trim().is_empty()) {
            texte.texte.push(Schrift { ort: *ort, drehung: t.drehung, groesse: g.hoehe, seite, text: klar(z) });
        }
    }
    Zusatz { kopf, ebenen: vec![achsen, traeger, stuetzen, raeume, texte] }
}

fn geschoss(doc: &Doc, book: &Book, ix: usize, a: &Angaben, achsen: Achsen, schreiben: fn(&Doc, &Book, &Zusatz) -> String) -> R<String> {
    if ix >= geschosse(book) {
        return Err("Dieses Geschoss gibt es nicht.".into());
    }
    let m = &book.meta;
    let mut kopf = a.kopf(achsen);
    kopf.push(format!("{}: {}", m.t("Geschoss", "Piano", "Level", "Niveau"), klar(&book.level_label(ix, m.lang, false))));
    kopf.push(format!("{}: 1:{}", m.t("Schriftgröße für Maßstab", "Testo per scala", "Text size for scale", "Texte pour échelle"), m.scale));
    if book.index() == ix {
        return Ok(schreiben(doc, book, &zusatz(doc, book, ix, kopf)));
    }
    let (mut d, mut b) = (doc.clone(), book.clone());
    if let Some(h) = &mut b.house {
        h.switch(&mut d, ix);
    }
    Ok(schreiben(&d, &b, &zusatz(&d, &b, ix, kopf)))
}
pub(crate) fn svg(doc: &Doc, book: &Book, ix: usize, a: &Angaben) -> R<String> {
    geschoss(doc, book, ix, a, Achsen::Svg, export::svg_mit)
}
pub(crate) fn dxf(doc: &Doc, book: &Book, ix: usize, a: &Angaben) -> R<String> {
    geschoss(doc, book, ix, a, Achsen::Zeichnung, export::dxf_mit)
}
