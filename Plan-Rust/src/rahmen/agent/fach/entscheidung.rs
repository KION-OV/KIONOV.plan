//! KI-10 · Entscheidung über einen Fachvorschlag: Übernehmen nur auf dem Stand
//! der Vorschau, erneut prüfen, ablehnen und zurücknehmen.
use super::*;

impl Plan {
    /// Gehört der offene Fachvorschlag noch zum aktuellen Stand?
    pub(crate) fn fach_aktuell(&self) -> bool {
        let offen = self.rahmen.agent.fach.offen.as_ref();
        offen.is_some_and(|o| Stand::neu(self, o.fach).is_ok_and(|s| s == o.stand))
    }
    /// Übernimmt den offenen Vorschlag über die Fachoperation des Moduls.
    pub(crate) fn fach_uebernehmen(&mut self) -> R<()> {
        let o = self.rahmen.agent.fach.offen.clone();
        let o = o.ok_or("Es liegt kein Fachvorschlag vor.")?;
        if self.proposal.is_some()
            || self.job.is_some()
            || self.drag.is_some()
            || self.group.previewing()
        {
            return Err("Zuerst die laufende Bearbeitung abschließen.".into());
        }
        // Stand und Folgen müssen genau dem entsprechen, was die Karte zeigt.
        if !self.fach_aktuell() || (o.fach.vorschau)(self, &o.json)? != o.vorschau {
            return Err("Das Projekt hat sich seit der Vorschau geändert. Der Vorschlag ist veraltet. Bitte erneut prüfen.".into());
        }
        let vorher = self.revision.current();
        let meldung = (o.fach.ausfuehren)(self, &o.json)?;
        let geaendert = self.revision.current() != vorher;
        if matches!(o.fach.ruecknahme, Ruecknahme::Verlauf) && !geaendert {
            let a = &mut self.rahmen.agent;
            a.fach_schliessen(Zustand::Abgelehnt, None);
            a.sagen(
                Rolle::Agent,
                "Dieser Stand ist schon eingetragen. Es gab nichts zu ändern.",
            );
            return Ok(());
        }
        let mut stand = None;
        if geaendert {
            // UX-06: Der eine Rücknahmeschritt trägt die Herkunft „Agent“.
            if let Some(schritt) = self.back.last_mut() {
                schritt.agent = Some(o.auftrag.clone());
                stand = Some(schritt.revisions);
            }
        }
        let danach = Stand::neu(self, o.fach).ok();
        let a = &mut self.rahmen.agent;
        let karte = a.fach_schliessen(Zustand::Angenommen, stand);
        a.fach.letzte = karte.zip(danach).map(|(karte, stand)| Letzte {
            karte,
            fach: o.fach,
            stand,
        });
        a.sagen(Rolle::Agent, meldung);
        Ok(())
    }
    pub(crate) fn fach_verwerfen(&mut self) {
        self.rahmen.agent.fach_schliessen(Zustand::Abgelehnt, None);
    }
    /// Prüft den offenen Vorschlag ausdrücklich gegen den aktuellen Stand. Die
    /// alte Karte ist damit erledigt.
    pub(crate) fn fach_erneut(&mut self) -> R<()> {
        let o = self.rahmen.agent.fach.offen.clone();
        let o = o.ok_or("Es liegt kein Fachvorschlag vor.")?;
        self.fach_verwerfen();
        self.fach_empfangen(o.fach, Some(&o.auftrag), &o.antwort, None)
    }
    /// Der letzte Fachauftrag, solange danach nichts weiter geschehen ist.
    pub(super) fn fach_ruecknehmbar(&self) -> Option<&Letzte> {
        let l = self.rahmen.agent.fach.letzte.as_ref()?;
        let gleich = Stand::neu(self, l.fach).is_ok_and(|s| s == l.stand);
        gleich.then_some(l)
    }
    /// Nimmt den zuletzt übernommenen Fachauftrag zurück.
    pub(crate) fn fach_zuruecknehmen(&mut self) -> R<()> {
        let l = self.fach_ruecknehmbar().cloned().ok_or(
            "Danach wurde weitergearbeitet. Bitte die späteren Schritte zuerst zurücknehmen.",
        )?;
        match l.fach.ruecknahme {
            Ruecknahme::Verlauf => {
                let vorher = self.revision.current();
                self.history(false);
                if self.revision.current() == vorher {
                    return Err("Der Schritt ließ sich nicht zurücknehmen.".into());
                }
            }
            Ruecknahme::Eigen(zurueck) => zurueck(self)?,
        }
        let a = &mut self.rahmen.agent;
        let mut karten = a.verlauf.iter_mut().rev().filter_map(|e| e.karte.as_mut());
        if let Some(k) = karten.find(|k| **k == l.karte) {
            if let Some(f) = &mut k.fach {
                f.zurueck = true;
            }
            // Stellt Strg+Y den Schritt wieder her, gilt die Karte erneut.
            a.fach.letzte = Some(Letzte {
                karte: k.clone(),
                fach: l.fach,
                stand: l.stand,
            });
        }
        a.sagen(
            Rolle::Agent,
            "Zurückgenommen. Der vorige Stand gilt wieder.",
        );
        Ok(())
    }
    pub(in crate::rahmen::agent) fn fach_entscheiden(&mut self, w: Fachwahl) {
        let ergebnis = match w {
            Fachwahl::Uebernehmen => self.fach_uebernehmen(),
            Fachwahl::Verwerfen => {
                self.fach_verwerfen();
                Ok(())
            }
            Fachwahl::Erneut => self.fach_erneut(),
            Fachwahl::Zuruecknehmen => self.fach_zuruecknehmen(),
        };
        if let Err(e) = ergebnis {
            self.rahmen.agent.sagen(Rolle::Fehler, e);
        }
    }
}
