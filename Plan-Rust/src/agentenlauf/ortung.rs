//! KI-12 · Ortungsbedarf nur an den vom Fachkern ermittelten Stellen.
//! Eine Annahme ergänzt die interne Ortungsliste. Es wird nichts versandt.
use super::*;
use crate::aussenleitungen::{self, Einstieg, Teil, Vorgang};

#[derive(Debug)]
pub(super) struct Ortung {
    teil: Teil,
    stellen: Vec<(f64, Vorgang)>,
}
pub(super) type Bedarf = BTreeMap<String, Ortung>;
fn bedarf(l: &Lage) -> Bedarf {
    let b = &l.stand.book;
    let mut aus = Bedarf::new();
    if b.aussenleitungen.is_empty() {
        return aus;
    }
    let bericht = aussenleitungen::pruefen(&l.stand.doc, b);
    let datum = crate::bestand::ansicht::heute();
    for x in bericht.bedarf {
        let teil = Teil::Leitung(x.leitung);
        if b.aussenleitungen
            .ortungen
            .values()
            .any(|o| o.leitung == x.leitung && o.ort.dist(x.ort) < 0.5)
        {
            continue;
        }
        let prefix = format!("aussenleitung/{}/", teil.kennung());
        let Some(e) = l
            .offen
            .eintraege
            .iter()
            .find(|e| e.schluessel.starts_with(&prefix) && e.pruefbar && e.entscheidung.is_none())
        else {
            continue;
        };
        let eintrag = aus
            .entry(e.schluessel.clone())
            .or_insert_with(|| Ortung { teil, stellen: vec![] });
        if eintrag
            .stellen
            .iter()
            .any(|(_, v)| matches!(v,Vorgang::OrtungAnfordern{ort,..} if ort.dist(x.ort)<0.5))
        {
            continue;
        }
        eintrag.stellen.push((
            x.station,
            Vorgang::OrtungAnfordern {
                teil,
                ort: x.ort,
                grund: x.grund,
                datum: datum.clone(),
            },
        ));
    }
    aus
}
pub(super) fn zu<'a>(l: &'a Lage, a: &Aufgabe) -> Option<&'a Ortung> {
    l.ortungen.get_or_init(|| bedarf(l)).get(&a.schluessel)
}
pub(super) fn vorbereiten(l: &Lage, a: &Aufgabe, mut v: Vorschlag) -> R<Arbeit> {
    let Some(o) = zu(l, a) else {
        return Ok(Arbeit::Frage(
            if a.schluessel.starts_with("durchbruch/") {
                "Die Öffnung wurde abgelehnt. Bitte eine andere Trasse mit der Technik abstimmen."
            } else {
                "Lage und Höhenbezug am angegebenen Teil prüfen. Messwerte nur aus einem Protokoll übernehmen."
            }
            .into(),
        ));
    };
    let teil = o.teil;
    v.titel = format!("{} · Ortungsliste ergänzen", teil.kennung());
    v.grund="An diesen Stellen fehlt die Tiefe für die Prüfung. PLAN merkt die Messpunkte im Projekt vor. Es wird nichts versandt.".into();
    for (station, auftrag) in &o.stellen {
        if let Vorgang::OrtungAnfordern { ort, grund, datum, .. } = auftrag {
            v.zeilen.push(Zeile {
                titel: format!("Station {station:.2} m · X {:.2} m · Y {:.2} m", ort.x, ort.y),
                vorher: None,
                nachher: Some(format!("{grund} · {datum}")),
            });
        }
        let schritt = auftrag.clone();
        v.schritte
            .push(Schritt::Operation(Arc::new(move |p| schritt.ausfuehren(p))));
    }
    v.aendern = Some(Arc::new(move |p| {
        p.aussenleitungen_oeffnen(Einstieg::Teil(teil));
        Ok(())
    }));
    v.belege.push(Beleg::Quelle(
        "Außenleitungen · Ortungsbedarf im aktuellen Gelände".into(),
    ));
    v.fragen
        .push("Messung vor Ort veranlassen und Protokoll im Leitungsprofil eintragen.".into());
    Ok(Arbeit::Vorschlag(v))
}
