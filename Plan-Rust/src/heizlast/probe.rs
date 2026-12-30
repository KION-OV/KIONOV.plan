//! HEI-02 · Synthetische Angaben für das Prüfbild „Heizflaechen“. Die Zahlen
//! sind frei gewählt und stehen für kein Produkt und keine Norm.
use super::auftrag::Auftrag;
use super::heizflaeche::{Flaechenangabe, Flaechenart};
use super::*;
use crate::analyse::raumhuelle::{Aufbau, Nach, Raumhuelle};
use crate::kern::Pt;
use std::collections::BTreeSet;

impl crate::app::Plan {
    /// Übernimmt Beispielwerte für alle Räume, einen Heizkörper für den
    /// größten Raum der Ebene und eine Fußbodenheizung für den zweitgrößten.
    pub(crate) fn heizflaechen_beispiel(&mut self) -> R<()> {
        let quelle = Quelle {
            titel: "Synthetischer Prüfwert".into(),
            stand: "Fensterprobe".into(),
        };
        let m = Raumhuelle::lesen(&self.doc, &self.book);
        let projekt = |groesse, wert| Auftrag::Projektwert {
            groesse,
            wert,
            quelle: quelle.clone(),
        };
        let raeume: Vec<_> = m.zonen.iter().map(|z| z.key.clone()).collect();
        let teile = || m.zonen.iter().flat_map(|z| &z.teile);
        let ohne_aufbau: BTreeSet<_> = teile()
            .filter(|t| !matches!(t.aufbau, Some(Aufbau::U { .. } | Aufbau::Schichten { .. })))
            .map(|t| t.key.clone())
            .collect();
        let am_rand: BTreeSet<_> = teile().map(|t| t.key.clone()).collect();
        let innen: BTreeSet<_> = teile()
            .filter(|t| matches!(t.nach, Nach::Zone(_)))
            .map(|t| t.key.clone())
            .collect();
        let mut liste = vec![
            projekt(Groesse::Aussentemperatur, -10.),
            projekt(Groesse::Erdreichtemperatur, 9.),
            projekt(Groesse::Luftwaerme, 0.35),
            projekt(Groesse::Uebergang, 0.125),
            Auftrag::Raumtemperatur {
                raeume: raeume.clone(),
                wert: 20.,
                quelle: quelle.clone(),
            },
            Auftrag::Luftwechsel {
                raeume,
                wert: 0.4,
                quelle: quelle.clone(),
            },
            Auftrag::Gegenseite {
                bauteile: am_rand.difference(&innen).cloned().collect(),
                wert: -5.,
                quelle: quelle.clone(),
            },
        ];
        if !ohne_aufbau.is_empty() {
            liste.push(Auftrag::UWert {
                bauteile: ohne_aufbau.into_iter().collect(),
                wert: 0.3,
                quelle: quelle.clone(),
            });
        }
        for (name, vorlauf, ruecklauf) in [("Heizkörper", 55., 45.), ("Fußboden", 35., 28.)] {
            liste.push(Auftrag::Heizkreis {
                nr: None,
                name: name.into(),
                vorlauf,
                ruecklauf,
                quelle: quelle.clone(),
            });
        }
        let ix = self.book.index();
        let mut ebene: Vec<_> = m.zonen.iter().filter(|z| z.ix == ix).collect();
        ebene.sort_by(|a, b| b.flaeche.total_cmp(&a.flaeche));
        let koerper = [
            (Groesse::Normleistung, 1400.),
            (Groesse::Exponent, 1.3),
            (Groesse::Pruefvorlauf, 75.),
            (Groesse::Pruefruecklauf, 65.),
            (Groesse::Pruefraum, 20.),
        ];
        for (nr, (z, art)) in (1..).zip(
            (ebene.iter()).zip([Flaechenart::Heizkoerper, Flaechenart::Fussbodenheizung]),
        ) {
            let werte = match art {
                Flaechenart::Heizkoerper => BTreeMap::from(koerper),
                Flaechenart::Fussbodenheizung => BTreeMap::from([
                    (Groesse::Heizflaeche, (z.flaeche * 8.).floor() / 10.),
                    (Groesse::Waermekennwert, 5.),
                    (Groesse::Grenzwaermestrom, 100.),
                ]),
            };
            liste.push(Auftrag::Heizflaeche {
                raum: z.key.clone(),
                nr: None,
                heizflaeche: Flaechenangabe {
                    lage: None,
                    art,
                    name: format!("{} 1", art.name()),
                    kreis: Some(nr),
                    werte,
                    quelle: Some(quelle.clone()),
                },
            });
        }
        let raum = ebene.first().map(|z| z.key.clone());
        self.heizlast_ausfuehren(&liste)?;
        self.heizlast_oeffnen(None);
        self.heizlast.raum = raum;
        Ok(())
    }

    /// HEI-03: Angaben der Handrechnung zur Fußbodenheizung. `raeume` nennt je
    /// Raum eine Stelle und seine Temperatur, `kreise` Vorlauf und Rücklauf.
    pub(crate) fn heizlast_handrechnung(&mut self, raeume: &[(Pt, f64)], kreise: &[(&str, f64, f64)]) -> R<()> {
        use crate::analyse::raumhuelle::Art;
        let quelle = Quelle { titel: "Synthetischer Prüfwert".into(), stand: "HEI-03".into() };
        let m = Raumhuelle::lesen(&self.doc, &self.book);
        let mut liste = Vec::new();
        for (groesse, wert) in
            [(Groesse::Aussentemperatur, -12.), (Groesse::Erdreichtemperatur, 8.), (Groesse::Luftwaerme, 0.35)]
        {
            liste.push(Auftrag::Projektwert { groesse, wert, quelle: quelle.clone() });
        }
        for (p, wert) in raeume {
            let z = m.zonen.iter().find(|z| crate::platte::decke::werkzeug::innen(&z.kontur, *p));
            let key = z.ok_or("Der Raum fehlt.")?.key.clone();
            liste.push(Auftrag::Raumtemperatur { raeume: vec![key.clone()], wert: *wert, quelle: quelle.clone() });
            liste.push(Auftrag::Luftwechsel { raeume: vec![key], wert: 0.5, quelle: quelle.clone() });
        }
        for (art, wert) in
            [(Art::Aussenwand, 0.25), (Art::Innenwand, 1.5), (Art::Tuer, 2.), (Art::Dach, 0.2), (Art::Boden, 0.3)]
        {
            let teile = m.zonen.iter().flat_map(|z| &z.teile).filter(|t| t.art == art);
            let bauteile: BTreeSet<String> = teile.map(|t| t.key.clone()).collect();
            liste.push(Auftrag::UWert { bauteile: bauteile.into_iter().collect(), wert, quelle: quelle.clone() });
        }
        for (name, vorlauf, ruecklauf) in kreise {
            let (nr, name) = (None, (*name).to_owned());
            liste.push(Auftrag::Heizkreis { nr, name, vorlauf: *vorlauf, ruecklauf: *ruecklauf, quelle: quelle.clone() });
        }
        self.heizlast_ausfuehren(&liste).map(|_| ())
    }
}
