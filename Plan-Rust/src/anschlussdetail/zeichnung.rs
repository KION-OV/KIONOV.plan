//! Ergebnisse als Ergänzung zur Anschlusszeichnung (DET-05). Fenster und
//! Planbuch zeigen dieselbe Zeichnung.
use super::{
    verlauf::{self, Ebene, Verlauf},
    Abdichtung, Freigabestand, Grundlage,
};
use crate::{
    anschlusskante::{fensteranschluss, zahl},
    detail::{Book, Cut},
    detailstufe::{Fund, Linie, Zusatz},
    kern::Doc,
};

fn farbe(e: Ebene) -> u32 {
    match e {
        Ebene::Daemmung => 0xc27c0e,
        Ebene::Innen => 0x00788c,
        Ebene::Aussen => 0x2b4fa0,
    }
}

/// Kurzer Stand für den Fuß der Zeichnung.
pub(super) fn schluss(paket: &str, offen: usize, f: &Freigabestand) -> String {
    match (offen, f) {
        (0, Freigabestand::Gueltig(name)) => format!("{paket}: freigegeben von {name}"),
        (0, Freigabestand::Veraltet(_)) => format!("{paket}: Freigabe veraltet"),
        (0, Freigabestand::Offen) => format!("{paket}: Vorschlag, nicht freigegeben"),
        (n, Freigabestand::Offen) => format!("{paket}: {n} offen"),
        (n, _) => format!("{paket}: {n} offen, Freigabe veraltet"),
    }
}

/// Verlauf der Ebenen und Fundstellen. Die Nummern folgen der Liste der Stellen.
pub(super) fn abdichtung(v: &Verlauf, a: &Abdichtung, f: &Freigabestand) -> Zusatz {
    let linien = v
        .zuege
        .iter()
        .map(|z| Linie {
            seite: z.seite,
            punkte: z.punkte.clone(),
            farbe: farbe(z.ebene),
            belegt: z.belegt,
            name: z.ebene.titel().into(),
            text: z.text.clone(),
        })
        .collect();
    let funde = v
        .stellen
        .iter()
        .enumerate()
        .filter(|(_, s)| s.art.sperrt())
        .map(|(i, s)| {
            let teile = [s.ebene.map(|e| e.titel().to_owned()), s.mm.map(|m| format!("{} mm", zahl(m)))];
            Fund {
                seite: s.seite,
                nr: i + 1,
                ort: [(s.von[0] + s.bis[0]) * 0.5, (s.von[1] + s.bis[1]) * 0.5],
                name: s.art.titel().into(),
                text: teile.into_iter().flatten().collect::<Vec<_>>().join(" · "),
            }
        })
        .collect();
    Zusatz { linien, funde, schluss: schluss("Abdichtung", v.sperren(a).len(), f) }
}

/// Ergänzung für ein Blatt des Planbuchs. Ohne eigene Angaben bleibt das Blatt
/// unverändert, damit bestehende Planstände gültig bleiben.
pub(crate) fn zusatz(doc: &Doc, book: &Book, id: u32, cut: Cut) -> Option<Zusatz> {
    let d = book.anschlussdetails.zu(id)?;
    let anschluss = fensteranschluss(cut)?;
    let g = Grundlage::neu(doc, book, id).ok()?;
    let v = verlauf::ableiten(&g, &d.abdichtung, anschluss);
    Some(abdichtung(&v, &d.abdichtung, &v.freigabe(Some(d))))
}
