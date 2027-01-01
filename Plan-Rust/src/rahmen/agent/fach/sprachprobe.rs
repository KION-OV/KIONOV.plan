//! Opt-in im isolierten Programmeinstieg. Alle Nutzereingaben gehen durchs
//! Panel. Die Antwort der eingebauten KI wird weder vorgegeben noch ersetzt.
use super::*;
use crate::{fensterprobe::fussbodenbild as heizung, fussbodenheizung as fbh, werkbereich::Fach};
use std::time::Instant;

impl Plan {
    pub(crate) fn sprachfolge_bereit(&self, i: usize) -> bool {
        let z = &self.rahmen.agent.fach;
        assert!(z.sprachprobe, "Prüfprojekt wurde zwischenzeitlich geschlossen");
        assert!(self.konto.builtin() && z.anfrage.is_none(), "Eingebautes Modell erforderlich");
        if z.arbeitet() {
            return false;
        }
        if let Some(e) = self.rahmen.agent.verlauf.last().filter(|e| e.rolle == Rolle::Fehler) {
            panic!("Sprachprobe {i} · {}", e.text);
        }
        match i {
            0 => {
                assert!(
                    z.raumfolge.is_some() && !z.hat_karten() && self.book.ausbau.is_empty(),
                    "Rückfrage fehlt · {:?}",
                    self.rahmen.agent.verlauf.last().map(|e| &e.text)
                );
                true
            }
            5 => self.fussbodenheizung.open,
            _ => {
                assert_eq!(
                    self.sprachgruppe(),
                    (if i < 3 { 2 } else { 1 }, true, true),
                    "Sprachgruppe {i} · {:?}",
                    self.rahmen.agent.verlauf.last().map(|e| &e.text)
                );
                self.sprachstand().expect("Vergleich").is_some()
            }
        }
    }
    pub(crate) fn sprachfolge_probe(&mut self, c: &Context, i: usize) -> R<()> {
        let sagen = |p: &mut Plan, t: &str| {
            println!("Eingabe · {t}");
            p.prompt = t.into();
            p.agent_senden(c);
        };
        match i {
            0 => {
                self.buerobeispiel()?;
                self.konto.lokale_sprachprobe();
                self.rahmen.agent.fach.sprachprobe = true;
                assert!(self.ausbau.bereich.is_none());
                let start = Instant::now();
                self.server = Some(std::sync::Arc::new(crate::lokal::Backend::launch()?));
                println!("Modell bereit nach {:.2} s", start.elapsed().as_secs_f64());
                sagen(self,"Das Büro links wird unser Besprechungsraum. Nimm dafür den Bodenaufbau, den ich gerade ausgewählt habe, und zieh die betroffenen Pläne mit.");
                assert!(self.rahmen.agent.fach.lauf.is_some());
            }
            1 => {
                println!("Rückfrage · {}", self.rahmen.agent.verlauf.last().unwrap().text);
                sagen(self, "Nimm bitte FB-01.");
            }
            2 => {
                assert!(self.book.ausbau.is_empty() && self.back.is_empty());
                self.sprachmappe_schliessen();
                sagen(self, "Was ändert sich an Kosten und Technik?");
                assert!(self.rahmen.agent.fach.lauf.is_some());
            }
            3 => {
                let r = self.sprachstand()?.ok_or("Keine Raumfolge.")?;
                println!("{} · {:?} · {} · {:?}", r.kosten, r.technik, r.folge.befund, r.wirkung);
                assert!(matches!(r.technik.as_slice(), [(_, None)]));
                assert!(
                    self.rahmen.agent.fach.alle().count() == 2 && self.book.ausbau.is_empty() && self.back.is_empty()
                );
                self.fachgruppe_entscheiden(true)?;
                let raeume = crate::raeume::im_projekt(&self.doc, &self.book, 0);
                let stempel = crate::raumdaten::stamps(&self.book, 0, &raeume);
                let links = crate::kern::Pt::new(5., 1.6);
                let rechts = crate::kern::Pt::new(6.2, 1.6);
                for (punkt, name) in [(links, "Besprechungsraum"), (rechts, "Büro")] {
                    let n = raeume
                        .iter()
                        .position(|r| crate::platte::decke::werkzeug::innen(&r.punkte, punkt))
                        .unwrap();
                    assert_eq!(stempel[n].info.name, name);
                    let b = crate::ausbau::dialog::im_raum(
                        &self.doc,
                        &self.book.ausbau,
                        0,
                        crate::ausbau::Art::Boden,
                        punkt,
                    );
                    assert_eq!(b.map(|x| x.typ.id.as_str()), (punkt == links).then_some("FB-01"));
                }
                assert!(self.back.len() == 1 && self.book.sheets != Default::default());
                println!("Büro links und FB-01 · {}", self.back.len());
                self.history(false);
                assert!(self.back.is_empty() && self.book.ausbau.is_empty() && self.book.sheets == Default::default());
                self.sprachmappe_schliessen();
                heizung::grundlage(self, "Heizungsplanung");
                let mut vorgaben = heizung::vorgaben();
                vorgaben["angabe"].as_object_mut().unwrap().remove("boden_aufenthalt");
                for v in [
                    vorgaben,
                    heizung::verteiler_flur(),
                    heizung::verteiler_wohnraum(),
                    heizung::wohnraum(),
                    heizung::bad(),
                ] {
                    heizung::tu(self, &v);
                }
                use crate::ausfuehrung::installation;
                let blatt = crate::planbuch::auftrag::Auftrag::Ausfuehrungsblatt {
                    zeichnung: installation::HEIZUNG.name.into(),
                    gegenstand: installation::kennung(&self.book, 0),
                };
                println!("Vorhandener Heizungsplan · {}", blatt.ausfuehren(self)?);
                self.ng.auto = false;
                self.entry.open = false;
                self.agent_abgleichen();
                self.agent_oeffnen();
                self.rahmen.agent.fach.sprachprobe = true;
                assert!(self.server.is_some() && self.konto.builtin());
                sagen(
                    self,
                    "Ändere bei der Fußbodenheizung BH-03 den Verlegeabstand auf 12 cm. Führe den Heizungsplan nach.",
                );
                assert!(self.rahmen.agent.fach.lauf.is_some());
            }
            4 => {
                let r = self.sprachstand()?.unwrap();
                println!("Heizung · {}", r.folge.befund);
                assert_eq!(r.heizflaeche().as_deref(), Some("BH-03"));
                let mut b = self.book.clone();
                b.meta.revision = "B".into();
                self.try_commit_all(self.doc.clone(), b, false)?;
                assert!(self.fachgruppe_entscheiden(true).is_err());
                self.fachgruppe_erneut()?;
            }
            5 => {
                let vor = self.book.clone();
                let d = self.doc.clone();
                let nr = self.revision.current();
                let rohr = |p: &Plan| {
                    fbh::verlegung(&p.doc, &p.book)
                        .raeume
                        .iter()
                        .find(|r| r.id == 3)
                        .unwrap()
                        .rohrlaenge()
                };
                let alt = rohr(self);
                let o = self.rahmen.agent.fach.offen.as_ref().unwrap();
                println!("Heizung · {:?}", o.vorschau);
                assert!(!o.vorschau.unsicher.is_empty());
                let ziel = self.sprachstand()?.unwrap().heizflaeche().unwrap();
                self.fachgruppe_entscheiden(true)?;
                let f = &self.book.fussbodenheizung;
                assert!((f.raeume[&3].abstand - 0.12).abs() < 1e-8 && f.raeume[&4] == vor.fussbodenheizung.raeume[&4]);
                assert!(self.book.sheets != vor.sheets && self.book.meta.revision == vor.meta.revision);
                let neu = rohr(self);
                let offen = fbh::Bereich::bericht(&self.doc, &self.book).befunde;
                println!("BH-03 · Rohrlänge {alt:?} → {neu:?} m · {} offene Befunde", offen.len());
                assert!(alt.is_some() && neu.is_some() && alt != neu && !offen.is_empty());
                self.history(false);
                let mut vergleich = self.book.clone();
                vergleich.agent = vor.agent.clone();
                assert!(vergleich == vor && self.doc == d && self.revision.current() == nr);
                self.sprachmappe_schliessen();
                self.heizflaeche_zeigen(&ziel);
                assert!(self.fussbodenheizung.open);
            }
            _ => println!("Sprachprobe · Büro, Folgen, BH-03 und vollständige Rücknahme geprüft."),
        }
        Ok(())
    }
}
