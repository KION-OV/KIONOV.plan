//! Angaben zum Strangbeispiel für Fensterprobe und Tests, frei gewählt.
//! Das Leitungsnetz dazu steht in `netze::trinkwasser::strangbeispiel`.
use super::blatt::Wahl;
use super::*;
use crate::app::Plan;
use crate::trinkwasser::{Angabe, Quelle};

pub(super) fn quelle() -> Quelle {
    Quelle {
        titel: "Synthetischer Prüfwert".into(),
        stand: "Fensterprobe".into(),
        fundstelle: "frei gewählt".into(),
    }
}
pub(super) fn nennweite(werte: &[(&str, f64)]) -> Block {
    let angabe = |wert| Angabe {
        wert,
        quelle: quelle(),
    };
    let werte = werte.iter().map(|(k, v)| (k.to_string(), angabe(*v)));
    Block {
        angaben: werte.collect(),
        ..Default::default()
    }
}
pub(super) fn wahl(key: &str, wert: &str) -> Block {
    Block {
        wahl: BTreeMap::from([(key.to_string(), wert.to_string())]),
        ..Default::default()
    }
}
/// Medium, zwei Kennzeichen und Nennweiten. Einige Strecken bleiben offen.
pub(super) fn vorgaenge() -> Vec<Vorgang> {
    let mut out = vec![
        Vorgang::Medium {
            netz: 1,
            angabe: wahl("medium", "kalt"),
        },
        Vorgang::Kennzeichen {
            strecke: 33,
            angabe: wahl("kennzeichen", "K-A"),
        },
        Vorgang::Kennzeichen {
            strecke: 52,
            angabe: wahl("kennzeichen", "S-1"),
        },
    ];
    let nennweiten: [(&[u32], &[(&str, f64)]); 6] = [
        (&[32, 33, 35, 36, 37], &[("dn", 25.)]),
        (&[34, 38, 41, 45, 48, 49], &[("dn", 20.)]),
        (&[39, 40, 42, 43], &[("dn", 15.)]),
        (&[46, 47], &[("dn", 20.), ("dn_rueck", 12.)]),
        (&[50, 51, 52, 53, 54, 55, 56, 57], &[("dn", 100.)]),
        (&[58], &[("dn", 70.)]),
    ];
    for (strecken, werte) in nennweiten {
        out.extend(strecken.iter().map(|&strecke| Vorgang::Nennweite {
            strecke,
            angabe: nennweite(werte),
        }));
    }
    out
}

impl Plan {
    /// Angaben übernehmen, Stand festhalten und den Bereich öffnen. Mit
    /// `veraltet` kommt danach eine Entnahmestelle im Leitungsnetz dazu.
    pub(crate) fn strangschema_beispiel(&mut self, veraltet: bool) -> R<()> {
        let (d, mut b) = (self.doc.clone(), self.book.clone());
        let warm = b.trinkwasser.warm.entry(2).or_default();
        warm.kreis.bezug = [45, 46, 47].map(|n: u32| n.to_string()).into();
        self.try_commit_all(d, b, false)?;
        self.strangschema_ausfuehren(&vorgaenge())?;
        self.strangschema_ausfuehren(&[Vorgang::Festhalten])?;
        if veraltet {
            let (d, mut b) = (self.doc.clone(), self.book.clone());
            let ort = (2, crate::kern::Pt::new(12.2, 1.6), 0.6);
            let mut netz = b.network.clone();
            netz.entnahme_anschliessen(&b, 1, 8, ort, "Waschmaschine")?;
            b.network = netz;
            self.try_commit_all(d, b, false)?;
        }
        self.strangschema_oeffnen();
        self.strangschema.wahl = Some(if veraltet {
            Wahl::Strecke(44)
        } else {
            Wahl::Strang(36)
        });
        self.strangschema.zeige = true;
        Ok(())
    }
    /// Anderen Strang wählen und in den Ausschnitt holen.
    pub(crate) fn strangschema_zeigen(&mut self, strecke: u32) {
        self.strangschema.wahl = Some(Wahl::Strang(strecke));
        self.strangschema.zeige = true;
    }
}
