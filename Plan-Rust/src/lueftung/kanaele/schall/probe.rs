//! Synthetische Angaben für das Prüfbild „Schall-Luftnetz“. Die Zahlen sind
//! frei gewählt und stehen für kein Produkt und keine Norm.
use super::*;
use crate::lueftung::kanaele::auftrag::Kanalauftrag;
use crate::lueftung::kanaele::auswertung::Auswertung;
use crate::lueftung::kanaele::netz::Lage;
use crate::rechnung::Rechenstand;

const MENGE: f64 = 40.;

impl crate::app::Plan {
    /// Belegt den ersten rechenbaren Luftstrang mit 40 m³/h je Auslass und
    /// öffnet die Ansicht „Schall“.
    pub(crate) fn schall_beispiel(&mut self) -> R<()> {
        let quelle = Some(Quelle {
            titel: "Synthetischer Prüfwert".into(),
            stand: "Fensterprobe".into(),
        });
        let lage = Lage::lesen(&self.doc, &self.book);
        self.luft.kanaele.ansicht_zeigen(4);
        let Some((netz, baum)) = (lage.netze.iter()).find_map(|n| Some((n, n.baum().ok()?))) else {
            return Ok(());
        };
        self.luft.kanaele.strang = netz.kennung.clone();
        let mut book = self.book.clone();
        let l = &mut book.lueftung;
        l.eingabe += 1;
        let eingabe = l.eingabe;
        let mut mengen: BTreeMap<String, f64> = BTreeMap::new();
        let mut eigene = Vec::new();
        for n in lage.netze.iter().filter(|n| n.zuluft == netz.zuluft) {
            for (id, p) in n.punkte.iter().filter(|(_, p)| p.art == Punktart::Auslass) {
                let Some(r) = lage.raum(p) else { continue };
                *mengen.entry(r.key.clone()).or_default() += MENGE;
                l.raeume.entry(r.key.clone()).or_default().name = r.name.clone();
                eigene.push(Kanalauftrag::Auslass {
                    punkt: *id,
                    menge: Some(MENGE),
                    quelle: quelle.clone(),
                });
            }
        }
        for (key, wert) in mengen {
            let soll = Sollwert {
                wert,
                quelle: quelle.clone().ok_or("Quelle fehlt.")?,
                eingabe,
                flaeche: None,
            };
            let r = l.raeume.entry(key).or_default();
            if netz.zuluft {
                r.zuluft = Some(soll);
            } else {
                r.abluft = Some(soll);
            }
        }
        self.try_commit_all(self.doc.clone(), book, false)?;
        let mut liste: Vec<Kanalauftrag> = (netz.strecken.keys())
            .map(|id| Kanalauftrag::Querschnitt {
                strecke: *id,
                form: Querschnitt::Rechteck { b: 200., h: 100. },
                frei: None,
                quelle: quelle.clone(),
            })
            .chain(eigene)
            .collect();
        self.kanal_ausfuehren(&liste)?;
        let w = Auswertung::neu(
            &lage,
            &netz.kennung,
            &self.book.lueftung,
            &mut Rechenstand::default(),
        )?;
        let mut schall = Vec::new();
        let mut summe = 0.;
        for z in &w.strecken {
            let menge = z.menge.unwrap_or(0.);
            if netz.weg(&baum, netz.strecken[&z.id].nach).len() == 1 {
                summe += menge;
            }
            schall.push(Schallauftrag::Kanal {
                strecke: z.id,
                daempfung: [0.6, 0.6, 0.4, 0.3, 0.3, 0.3, 0.3, 0.3].map(Some),
                quelle: quelle.clone(),
            });
            // Belegte Umlenkung, damit der Schallweg ganz gerechnet wird.
            if let Some(p) = netz.formteilstelle(&baum, z.id) {
                schall.push(Schallauftrag::Teil {
                    strecke: z.id,
                    nummer: None,
                    name: "Umlenkung".into(),
                    teilart: Teilart::Formteil,
                    punkt: Some(p),
                    daempfung: [0., 0., 1., 2., 3., 3., 3., 3.].map(Some),
                    geraeusch: None,
                    quelle: quelle.clone(),
                });
            }
        }
        if summe > 0. {
            schall.push(Schallauftrag::Geraet {
                strang: netz.kennung.clone(),
                leistung: [70., 68., 62., 55., 50., 46., 40., 34.].map(Some),
                menge: summe,
                quelle: quelle.clone(),
            });
        }
        let mut raeume: Vec<String> = Vec::new();
        for z in &w.auslaesse {
            schall.push(Schallauftrag::Auslass {
                punkt: z.id,
                name: "Prüfauslass".into(),
                daempfung: [16., 11., 6., 3., 1., 0., 0., 0.].map(Some),
                geraeusch: (z.menge).filter(|m| *m > 0.).map(|menge| Geraeusch {
                    werte: [30., 29., 28., 26., 23., 19., 14., 10.].map(Some),
                    menge,
                }),
                abstand: Some(1.5),
                richtfaktor: Some(2.),
                oeffnung: Some(0.02),
                quelle: quelle.clone(),
            });
            let Some(r) = lage.auslass(z.id).and_then(|p| lage.raum(p)) else {
                continue;
            };
            if raeume.contains(&r.key) {
                continue;
            }
            raeume.push(r.key.clone());
            schall.push(Schallauftrag::Absorption {
                raum: r.key.clone(),
                flaeche: [5., 6., 7., 8., 9., 10., 10., 10.].map(Some),
                quelle: quelle.clone(),
            });
            schall.push(Schallauftrag::Grenze {
                raum: r.key.clone(),
                wert: Some(35.),
                quelle: quelle.clone(),
            });
        }
        if let [a, b, ..] = raeume.as_slice() {
            schall.push(Schallauftrag::Raumpaar {
                nummer: None,
                von: a.clone(),
                nach: b.clone(),
                mindest: None,
                quelle: None,
            });
        }
        liste = (schall.into_iter())
            .map(|angabe| Kanalauftrag::Schall { angabe })
            .collect();
        self.kanal_ausfuehren(&liste)?;
        Ok(())
    }
}
