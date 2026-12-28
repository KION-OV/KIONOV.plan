//! LAND-15 · Was eine Austauschdatei enthält und was nicht. Die Oberfläche
//! zeigt das vor dem Schreiben, die Datei nennt die wichtigsten Punkte selbst.
use super::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Umfang {
    pub enthalten: String,
    /// Bleibt im Projekt und fehlt in der Datei.
    pub fehlt: Vec<String>,
    /// Steht in der Datei, kommt in anderen Programmen aber nur
    /// eingeschränkt an.
    pub eingeschraenkt: Vec<String>,
    /// Im Projekt selbst nicht bekannt.
    pub offen: Vec<String>,
}

fn zahl(n: usize, eins: &str, viele: &str) -> String {
    format!("{n} {}", if n == 1 { eins } else { viele })
}

impl Kopf {
    /// Kurze Hinweise für Menschen, die die Datei in einem anderen Programm
    /// öffnen.
    pub(super) fn hinweise(&self) -> Vec<String> {
        let mut t = vec![
            format!("Bezugssystem {}, Achsen Ost und Nord, Einheit Meter.", self.bezug.text()),
            format!("Kataster: {}. Der Stand ist nicht eingetragen.", self.quelle.hinweis.trim_end_matches('.')),
        ];
        if !self.entwurf.is_empty() {
            t.push("Entwürfe sind keine amtlichen Flurstücke. Wirksam werden sie erst mit Vermessung und Eintrag.".into());
        }
        t
    }
}

impl Grundstueck {
    /// Nennt den Umfang der Datei im gewählten Format. `stand` ist das
    /// Ergebnis von [`Grundstueck::parzellen`].
    pub(crate) fn umfang(&self, format: Format, stand: &[Parzelle]) -> Umfang {
        let mut u = Umfang::default();
        let amtlich = self.kataster.as_ref().map_or(0, |k| k.flurstuecke.len());
        let entwuerfe = stand.iter().filter(|p| p.entwurf).count();
        let objekte: usize = self.ebenen.iter().map(|e| e.objekte.len()).sum();
        u.enthalten = format!(
            "{}, {} und {} in {}. {}, Einheit Meter.",
            zahl(amtlich, "amtliches Flurstück", "amtliche Flurstücke"),
            zahl(entwuerfe, "Entwurf", "Entwürfe"),
            zahl(objekte, "Objekt", "Objekte"),
            zahl(self.ebenen.len(), "Ebene", "Ebenen"),
            self.bezug.text()
        );

        let a = &self.auflagen;
        for (n, eins, viele) in [
            (a.liste.len(), "Auflage", "Auflagen"),
            (a.ausnahmen.len(), "Ausnahme", "Ausnahmen"),
            (a.freigaben.len(), "Freigabe", "Freigaben"),
        ] {
            if n > 0 {
                u.fehlt.push(zahl(n, eins, viele));
            }
        }
        if !a.baugrundstueck.is_empty() {
            u.fehlt.push("Festlegung des Baugrundstücks".into());
        }
        u.fehlt.extend(self.kontext.iter().map(|k| format!("Kontextdatei {}", k.quelle.datei)));
        u.fehlt.extend(self.ebenen.iter().filter(|e| e.bild.is_some()).map(|e| format!("Bild zu {}, enthalten sind nur Rahmen und Lage", e.name)));

        let hoehen = self.ebenen.iter().flat_map(|e| &e.objekte).any(|o| o.hoehen != Hoehen::default());
        let ringe = self.kataster.iter().flat_map(|k| &k.flurstuecke).chain(stand.iter().map(|p| &p.flurstueck)).any(|f| !f.innen.is_empty());
        let e = &mut u.eingeschraenkt;
        match format {
            Format::Dxf => {
                e.push("DXF hat kein Feld für das Bezugssystem. Es steht als Text in der Zeichnung und muss im anderen Programm gewählt werden.".into());
                if ringe {
                    e.push("Innenringe sind eigene Linien auf einem eigenen Layer. Die Fläche ist dort noch nicht abgezogen.".into());
                }
                if hoehen {
                    e.push("Höhen stehen in Beschriftung und Zusatzdaten. Die Linien selbst haben keine Höhe.".into());
                }
                if self.ebenen.len() > self.ebenen.iter().map(|x| x.art).collect::<BTreeSet<_>>().len() {
                    e.push("Ebenen gleicher Art teilen sich einen Layer. Der Name der Ebene steht in den Zusatzdaten.".into());
                }
            }
            Format::Gml => {
                e.push("Die Objektarten sind eigene von PLAN, ohne veröffentlichtes Schema. Das ist kein amtliches Katasterformat.".into());
                if hoehen {
                    e.push("Höhen stehen als Angaben am Objekt, nicht in den Koordinaten.".into());
                }
            }
            _ => e.push("Das Bezugssystem steht im Feld „crs“. Manche Programme erwarten in GeoJSON nur Länge und Breite und lesen es nicht.".into()),
        }
        let nur_plan = [
            (!self.entwurf.is_empty(), "Entwurfsschritte"),
            (!self.flaechen.is_empty(), "Flächenangaben"),
            (!self.kontrollen.is_empty(), "Kontrollstrecken"),
            (!self.auswahl.is_empty(), "Auswahl"),
            (self.lage.is_some(), "Lage im Projekt"),
        ];
        let nur_plan: Vec<&str> = nur_plan.into_iter().filter(|x| x.0).map(|x| x.1).collect();
        if !nur_plan.is_empty() {
            e.push(format!("Nur PLAN liest: {}.", nur_plan.join(", ")));
        }

        u.offen.push("Stand des Katasters".into());
        u.offen.extend(self.ebenen.iter().filter(|e| e.stand.is_empty()).map(|e| format!("Stand der Ebene {}", e.name)));
        u
    }
}
