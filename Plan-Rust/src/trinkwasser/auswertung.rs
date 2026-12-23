//! Ergebnis eines Strangs: Befunde, Rechenstand, Weg und offene Angaben.
use super::{netz::Ordnung, schritte, Kennwerte, Netz, R};
use crate::detail::Book;
use crate::rechnung::{Herkunft, Lauf, Rechenstand, Zustand};
use std::collections::BTreeSet;

/// Gerechnete Entnahmestelle. Drücke in Pa, Durchfluss in l/h.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub punkt: u32,
    /// Durchfluss der eigenen Anschlussstrecke einschließlich weiterer
    /// Entnahmen dahinter.
    pub durchfluss: f64,
    /// Strecken ab der Übergabe.
    pub weg: Vec<u32>,
    pub weglaenge: f64,
    pub verlust: f64,
    pub hoehendruck: f64,
    pub fliessdruck: f64,
    pub reserve: f64,
}

#[derive(Clone, Debug)]
pub(crate) struct Auswertung {
    pub netz: Netz,
    pub ordnung: Ordnung,
    /// Fehlt, solange ein Befund die Rechnung sperrt.
    pub stand: Option<Rechenstand>,
    /// Was für ein vollständig belegtes Ergebnis fehlt.
    pub offen: Vec<String>,
    /// Weitere Angaben zum Ergebnis, etwa eine unterschrittene Vorgabe.
    pub hinweise: Vec<String>,
}

fn fachmodell(netz: &Netz, k: &Kennwerte, index: &str) -> Herkunft {
    let index = index.trim();
    Herkunft {
        objekt: netz.name.clone(),
        stand: format!(
            "Planindex {} · Eingaben r{}",
            if index.is_empty() { "offen" } else { index },
            k.revision
        ),
    }
}

/// Rechenstand auf Netz und Kennwerte fortschreiben. Nur veraltete Schritte
/// werden gerechnet. Liefert die Schritte, die ungültig geworden waren.
pub(super) fn fortschreiben(
    stand: &mut Rechenstand,
    netz: &Netz,
    ordnung: &Ordnung,
    k: &Kennwerte,
    index: &str,
) -> R<BTreeSet<String>> {
    let modell = schritte::modell(netz, ordnung, k, fachmodell(netz, k, index))?;
    let betroffen = stand.uebernehme(modell)?;
    stand.rechne(schritte::VERFAHREN)?;
    Ok(betroffen)
}

impl Auswertung {
    pub fn neu(netz: Netz, b: &Book) -> Self {
        Self::rechne(netz, &b.trinkwasser, &b.meta.revision)
    }

    pub(super) fn rechne(netz: Netz, k: &Kennwerte, index: &str) -> Self {
        let ordnung = netz.ordne();
        let mut out = Self {
            offen: ordnung
                .befunde
                .iter()
                .filter(|b| b.art != super::netz::Befundart::Richtung)
                .map(|b| b.text.clone())
                .collect(),
            hinweise: ordnung
                .befunde
                .iter()
                .filter(|b| b.art == super::netz::Befundart::Richtung)
                .map(|b| b.text.clone())
                .collect(),
            netz,
            ordnung,
            stand: None,
        };
        out.belege(k);
        if out.ordnung.gesperrt() {
            return out;
        }
        let mut stand = Rechenstand::default();
        match fortschreiben(&mut stand, &out.netz, &out.ordnung, k, index) {
            Ok(_) => {
                for e in stand.ergebnisse.values() {
                    match &e.zustand {
                        // Folgefehler nennen nur den Schritt davor.
                        Zustand::Fehler { meldung } if !meldung.starts_with("Vorstufe ") => {
                            if !out.offen.contains(meldung) {
                                out.offen.push(meldung.clone());
                            }
                        }
                        Zustand::Gueltig => {
                            out.hinweise
                                .extend(e.lauf.iter().flat_map(|l| l.warnungen.iter().cloned()));
                        }
                        _ => {}
                    }
                }
                out.stand = Some(stand);
            }
            Err(e) => out.offen.push(e),
        }
        out
    }

    /// Durchflüsse ohne Quelle und Angaben zu entfernten Netzteilen.
    fn belege(&mut self, k: &Kennwerte) {
        let angabe = k.straenge.get(&self.netz.strang);
        for (id, p) in self.netz.entnahmen() {
            let Some(m) = p.menge else {
                continue;
            };
            let beleg = angabe
                .and_then(|a| a.entnahmen.get(&id))
                .and_then(|a| a.durchfluss.as_ref());
            match beleg {
                None => self
                    .offen
                    .push(format!("Entnahmestelle {id} · Durchfluss ohne Quelle.")),
                Some(b) if !b.passt(p) => self.offen.push(format!(
                    "Entnahmestelle {id} · Quelle gilt für {} l/h bei Gleichzeitigkeit {}, das Netz führt {} l/h bei {}.",
                    b.menge, b.gleichzeitigkeit, m, p.gleichzeitigkeit
                )),
                _ => {}
            }
        }
        let Some(a) = angabe else {
            return;
        };
        for id in a.strecken.keys() {
            if !self.netz.strecken.contains_key(id) {
                self.hinweise
                    .push(format!("Angaben zu entfernter Strecke {id}."));
            }
        }
        for id in a.entnahmen.keys() {
            if !self.netz.entnahmen().any(|(n, _)| n == *id) {
                self.hinweise
                    .push(format!("Angaben zu entfernter Entnahmestelle {id}."));
            }
        }
        for (id, s) in &a.strecken {
            let innen = s
                .rohr
                .as_ref()
                .and_then(|r| k.rohre.get(r))
                .map(|r| r.innen);
            let netz = self.netz.strecken.get(id).map(|s| s.nennmass);
            if let (Some(innen), Some(nennmass)) = (innen, netz) {
                if innen > nennmass {
                    self.hinweise.push(format!(
                        "Strecke {id} · Innendurchmesser {innen} mm größer als die gezeichnete Abmessung {nennmass} mm."
                    ));
                }
            }
        }
    }

    /// Netz eindeutig, alle Werte belegt und gerechnet. Das ist keine
    /// fachliche Freigabe.
    pub fn vollstaendig(&self) -> bool {
        self.offen.is_empty() && self.unguenstigste().is_some()
    }

    fn wert(&self, bezug: &str) -> Option<f64> {
        self.stand.as_ref()?.wert(bezug)
    }
    /// Gültiger Lauf eines Schritts mit allen Eingaben und Zwischenwerten.
    pub fn lauf(&self, schritt: &str) -> Option<&Lauf> {
        self.stand.as_ref()?.ergebnisse.get(schritt)?.gueltig()
    }

    /// Grund, aus dem ein Schritt kein Ergebnis hat.
    pub fn fehler(&self, schritt: &str) -> Option<&str> {
        match &self.stand.as_ref()?.ergebnisse.get(schritt)?.zustand {
            Zustand::Fehler { meldung } => Some(meldung.as_str()),
            _ => None,
        }
    }

    /// Strecken, deren Durchfluss auf einem Wert ohne passende Quelle beruht.
    pub fn unbelegt(&self, k: &Kennwerte) -> BTreeSet<u32> {
        let angabe = k.straenge.get(&self.netz.strang);
        let mut out = BTreeSet::new();
        for (id, p) in self.netz.entnahmen() {
            let belegt = angabe
                .and_then(|a| a.entnahmen.get(&id))
                .and_then(|a| a.durchfluss.as_ref())
                .is_some_and(|b| b.passt(p));
            if !belegt {
                out.extend(self.ordnung.weg(&self.netz, id));
            }
        }
        out
    }

    /// Entnahmestelle mit der kleinsten Reserve. Fehlt, solange auch nur eine
    /// Entnahmestelle nicht gerechnet ist.
    pub fn unguenstigste(&self) -> Option<Zeile> {
        let id = self.wert("vergleich.entnahme")? as u32;
        self.zeile(id)
    }

    pub fn zeile(&self, id: u32) -> Option<Zeile> {
        let v = |n: &str| self.wert(&format!("entnahme_{id}.{n}"));
        let weg = self.ordnung.weg(&self.netz, id);
        let letzte = weg.last()?;
        Some(Zeile {
            punkt: id,
            durchfluss: self.wert(&format!("durchfluss_{letzte}.durchfluss"))? * 1000.,
            weglaenge: weg.iter().map(|s| self.netz.strecken[s].laenge).sum(),
            verlust: v("verlust")?,
            hoehendruck: v("hoehendruck")?,
            fliessdruck: v("fliessdruck")?,
            reserve: v("reserve")?,
            weg,
        })
    }

    /// Gerechnete Entnahmestellen, die ungünstigste zuerst.
    pub fn zeilen(&self) -> Vec<Zeile> {
        let mut out: Vec<Zeile> = self
            .netz
            .entnahmen()
            .filter_map(|(id, _)| self.zeile(id))
            .collect();
        out.sort_by(|a, b| a.reserve.total_cmp(&b.reserve).then(a.punkt.cmp(&b.punkt)));
        out
    }
}
