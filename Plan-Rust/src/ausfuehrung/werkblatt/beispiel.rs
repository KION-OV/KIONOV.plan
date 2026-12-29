//! PLN-16 · Ausgestattetes Bad im Referenzhotel. Prüffall und Fensterprobe
//! nutzen dieselbe Einrichtung, siehe `Test/PLN-16/Handrechnung.md`.
use crate::app::Plan;
use crate::ausbau::{auftrag::Auftrag as Ausbau, Ort};
use crate::barrierefrei::{Angaben, Auftrag as Flaeche, Bezug, Form, Quelle};
use crate::kern::Pt;
use crate::moebel::sanitaerstueck;
use crate::netze::trinkwasser::badanschluss;
use crate::referenzgebaeude::{geschoss, wand};

/// Geschoss des Bads 101.B.
pub(crate) const EBENE: usize = 1;
/// Mitte des Bads.
pub(crate) const MITTE: Pt = Pt { x: 4.02, y: 4.88 };

/// Raumschlüssel des Bads.
pub(crate) fn raum(p: &Plan) -> Result<String, String> {
    p.raum_im_plansatz(EBENE, MITTE).ok_or_else(|| "Das Bad 101.B fehlt.".into())
}
/// Vorwand, Fliesen, Sanitärobjekte, Anschlüsse und Bewegungsfläche.
pub(crate) fn einrichten(p: &mut Plan) -> Result<(), String> {
    geschoss(p, EBENE)?;
    let pt = Pt::new;
    let nord = wand(p, (pt(3., 3.8), pt(5., 3.8)))?;
    let ost = wand(p, (pt(5., 3.8), pt(5., 6.)))?;
    let sued = wand(p, (pt(0., 6.), pt(36., 6.)))?;
    let west = wand(p, (pt(3., 0.), pt(3., 6.)))?;
    let bekleiden = |typ: &str, waende: Vec<u32>| Ausbau::Anlegen {
        ebene: EBENE,
        typ: typ.into(),
        ort: Ort::Raum { punkt: MITTE },
        waende,
    };
    Ausbau::ausfuehren_alle(&[bekleiden("WB-03", vec![nord]), bekleiden("WB-04", vec![ost, sued, west])], p)?;

    let mut book = p.book.clone();
    let wc = sanitaerstueck(&book, EBENE, "WC", [0.40, 0.68], pt(3.45, 4.35), 0.)?;
    let tisch = sanitaerstueck(&book, EBENE, "Waschtisch", [0.78, 0.49], pt(4.30, 4.255), 0.)?;
    let dusche = sanitaerstueck(&book, EBENE, "Dusche", [0.95, 0.95], pt(3.575, 5.425), 180.)?;
    let objekt = tisch.id.clone();
    book.volumes.furniture.extend([wc, tisch, dusche]);
    book.network = badanschluss(&book, EBENE, pt(4.30, 4.01), [0.55, 0.50])?;
    p.install_ready(p.doc.clone(), book, false);

    let angaben = Angaben {
        name: "Vor dem Waschtisch".into(),
        form: Form::Rechteck { breite: 0.60, tiefe: 0.40 },
        bezug: Bezug::Objekt { objekt, quer: 0., vor: 0. },
        drehung: 0.,
        quelle: Quelle::default(),
    };
    Flaeche::Anlegen { ebene: EBENE, angaben }.ausfuehren(p).map(|_| ())
}
