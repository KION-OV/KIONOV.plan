//! LAND-12 · Was jede Ausgabe enthält und was nicht. Die Oberfläche und der
//! Agent zeigen das vor dem Schreiben.
use super::lagebild::Lagebild;
use super::*;
use crate::ifc_schema::Schema;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Ausgabe {
    #[default]
    Punktliste,
    LandXml,
    Dxf,
    Ifc,
    Pdf,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Umfang {
    pub enthalten: String,
    pub fehlt: Vec<&'static str>,
    /// Was der Empfänger wissen muss.
    pub hinweise: Vec<String>,
    /// Im Projekt selbst noch offen.
    pub offen: Vec<String>,
}

impl Ausgabe {
    pub(crate) const ALLE: [Self; 5] = [Self::Punktliste, Self::LandXml, Self::Dxf, Self::Ifc, Self::Pdf];
    pub(crate) fn name(self) -> &'static str {
        ["Punktliste", "LandXML", "DXF", "IFC", "PDF"][self as usize]
    }
    pub(crate) fn endung(self) -> &'static str {
        ["csv", "xml", "dxf", "ifc", "pdf"][self as usize]
    }

    pub(crate) fn umfang(self, l: &Lagebild) -> Umfang {
        let n = |n: usize, eins: &str, viele: &str| format!("{n} {}", if n == 1 { eins } else { viele });
        let punkte = n(l.punkte.len(), "Absteckpunkt", "Absteckpunkte");
        let mit_hoehe = l.punkte.iter().filter(|p| p.hoehe.is_some()).count();
        let ohne = l.punkte.len() - mit_hoehe;
        let netze = match (&l.bestand, &l.planung) {
            _ if !l.rahmen.hoehen => "kein Gelände",
            (Some(_), Some(_)) => "Gelände als Netz für Bestand und Planung",
            (Some(_), None) => "Gelände als Netz für den Bestand",
            _ => "kein Gelände",
        };
        let ein_netz = match (&l.bestand, &l.planung) {
            _ if !l.rahmen.hoehen => "kein Gelände",
            (_, Some(_)) => "das geplante Gelände",
            (Some(_), None) => "das aufgenommene Gelände",
            _ => "kein Gelände",
        };
        let wege = n(l.wege.len(), "Wegachse", "Wegachsen");
        let mut u = Umfang { offen: l.offen.clone(), ..Default::default() };
        match self {
            Self::Punktliste => {
                u.enthalten = format!("{punkte} mit Nummer, Ost, Nord, Höhe, Art und Beschreibung.");
                u.fehlt = vec!["Gelände", "Wegachsen", "Mengen", "Punkte vorhandener Leitungen"];
                u.hinweise = vec!["Text in UTF-8, getrennt mit Semikolon, Zahlen mit Dezimalpunkt. Eine offene Höhe bleibt leer.".into()];
            }
            Self::LandXml => {
                u.enthalten = format!("{punkte}, {netze}, {wege} mit Lage und Höhe.");
                u.fehlt = vec!["Gebäudeumrisse als Fläche", "Leitungen als Netz", "Querprofile", "Mengen", "Beläge und Bepflanzung"];
                u.hinweise = vec![
                    "LandXML 1.2, Werte als Nord, Ost, Höhe in Metern. Leitungen sind mit ihren Absteckpunkten enthalten.".into(),
                    "Die Planung steht vor dem Bestand, weil manche Programme nur die erste Fläche lesen. Die Uhrzeit der Ausgabe ist nicht gesetzt.".into(),
                ];
                if l.rahmen.epsg.is_none() {
                    u.hinweise.push("Ohne bekannten EPSG-Code trägt die Datei kein Bezugssystem.".into());
                }
                if l.wege.iter().any(|w| w.gradiente.windows(2).any(|g| g[1][0] - g[0][0] < 1e-6)) {
                    u.hinweise.push("Stufen stehen als Rampe von 1 mm Länge.".into());
                }
            }
            Self::Dxf => {
                u.enthalten = format!("{punkte}, {ein_netz}, Gebäude, Wege, Stellplätze, Leitungen und Schnittlinien auf getrennten Layern.");
                u.fehlt = vec!["Bestandsgelände neben einer Planung", "Höhenlinien", "Mengen", "Beläge und Bepflanzung", "Schächte ohne Absteckpunkt"];
                u.hinweise = vec![
                    "ASCII-DXF in Metern, Ost und Nord. DXF kennt kein Feld für das Bezugssystem, es steht als Text in der Zeichnung.".into(),
                    "Gebäude und Schnittlinien liegen auf Höhe 0. Bögen sind Sehnen zwischen den Querschnitten. Für die Rückgabe an PLAN eignet sich LandXML.".into(),
                ];
            }
            Self::Ifc => {
                u.enthalten = format!(
                    "{ein_netz}, Freianlagen, Leitungen mit Durchmesser und Höhe und {} mit Höhe.",
                    n(mit_hoehe, "Absteckpunkt", "Absteckpunkte")
                );
                if let Some(c) = u.enthalten.get(..1) {
                    u.enthalten = c.to_uppercase() + &u.enthalten[1..];
                }
                u.fehlt = vec!["Gebäude, dafür gibt es die eigene IFC-Ausgabe", "Bestandsgelände neben einer Planung", "Wegachsen", "Schnitte"];
                u.hinweise = vec!["IFC4. Grundstück und Gebäude haben denselben Nullpunkt und passen ohne Verschieben zusammen.".into()];
                if ohne > 0 {
                    u.hinweise.push(format!("{} ohne Höhe fehlen.", n(ohne, "Absteckpunkt", "Absteckpunkte")));
                }
                u.hinweise.push(
                    if l.vermessen {
                        "Der Kartenbezug stammt aus der Projektvermessung."
                    } else {
                        "Ohne Projektvermessung trägt die Datei keinen Kartenbezug, das Modell liegt in lokalen Metern."
                    }
                    .into(),
                );
            }
            Self::Pdf => {
                u.enthalten = format!(
                    "Außenanlagen mit Höhen, Absteckplan, {} und {} im Maßstab.",
                    n(l.schnitte.len(), "Geländeschnitt", "Geländeschnitte"),
                    n(l.wege.len(), "Längsprofil", "Längsprofile")
                );
                u.fehlt = vec!["Flurstücke und Umgebung, sie stehen im Lageplan des Planbuchs", "Mengenliste"];
                u.hinweise = vec!["Für einen Plansatz mit Schriftfeld und Ausgaben die Blätter im Planbuch anlegen.".into()];
            }
        }
        u
    }

    /// Inhalt der Datei. Punktliste, LandXML und DXF hängen nur vom Stand ab.
    pub(crate) fn schreiben(self, doc: &Doc, book: &Book) -> R<Vec<u8>> {
        let l = lagebild(doc, book)?;
        l.ausgabe_pruefen()?;
        Ok(match self {
            Self::Punktliste => absteckung::schreiben(&l)?.into_bytes(),
            Self::LandXml => landxml::schreiben(&l, &crate::ausgabe::calendar())?.into_bytes(),
            Self::Dxf => dxf::schreiben(&l)?.into_bytes(),
            Self::Ifc => crate::ifc::lageplan::schreiben(doc, book, &book.meta, &l, Schema::Ifc4)?.into_bytes(),
            Self::Pdf => blatt::pdf(&book.meta, &l)?,
        })
    }
}
