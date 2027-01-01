//! KI-10 · Entscheidung über einen Fachvorschlag: Übernehmen nur auf dem Stand
//! der Vorschau, erneut prüfen, ablehnen und zurücknehmen.
use super::*;

impl Panel {
    /// STR-17: Die offene Karte zeigt nach der Übernahme nur noch, was
    /// übernommen wurde.
    pub(super) fn fach_kuerzen(&mut self, o: &Offen, v: &Vorschau) {
        let mut karten = self.verlauf.iter_mut().rev();
        let Some((k, f)) = karten.find_map(|e| {
            let k = e.karte.as_mut()?;
            (k.zustand == Zustand::Offen && k.fach.as_ref()?.nr == o.nr).then_some(())?;
            let f = k.fach.take()?;
            Some((k, f))
        }) else {
            return;
        };
        let mut f = f;
        f.betroffen = v.betroffen.iter().take(GRENZE_KARTE).cloned().collect();
        f.unsicher.retain(|t| !o.vorschau.unsicher.contains(t));
        f.unsicher.extend(v.unsicher.iter().cloned());
        k.fach = Some(f);
        k.zeilen = v.aenderungen.iter().take(GRENZE_KARTE).cloned().collect();
        k.hinweis = Some(format!(
            "Übernommen: {} von {} Vorschlägen. Die übrigen wurden abgewählt.",
            v.aenderungen.len(),
            o.vorschau.aenderungen.len()
        ));
    }
}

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
        let it =
            o.fach.name == physik::AUFTRAG.name && physik::sprache(self) == bp::model::Lang::It;
        if self.proposal.is_some()
            || self.job.is_some()
            || self.drag.is_some()
            || self.group.previewing()
        {
            if it {
                return Err("Completa prima la modifica in corso.".into());
            }
            return Err("Zuerst die laufende Bearbeitung abschließen.".into());
        }
        // Stand und Folgen müssen genau dem entsprechen, was die Karte zeigt.
        if !self.fach_aktuell() || (o.fach.vorschau)(self, &o.json)? != o.vorschau {
            if it {
                return Err(
                    "Progetto modificato. La proposta non è più attuale. Ripeti la verifica."
                        .into(),
                );
            }
            return Err("Das Projekt hat sich seit der Vorschau geändert. Der Vorschlag ist veraltet. Bitte erneut prüfen.".into());
        }
        // STR-17: Nur die gewählten Vorschläge einer Sammlung.
        let teil = match sammlung(o.fach) {
            Some(s) if o.gewaehlt.contains(&false) => {
                let json = (s.auswahl)(&o.json, &o.gewaehlt)?;
                let v = (o.fach.vorschau)(self, &json)?;
                Some((json, v))
            }
            _ => None,
        };
        let json = teil.as_ref().map_or(&o.json, |(json, _)| json);
        let vorher = self.revision.current();
        let meldung = (o.fach.ausfuehren)(self, json)?;
        if self.rahmen.agent.fach.rechnung.is_some() {
            // The accepted local job is committed once, after its final
            // model and file checks, by the same decision path.
            self.rahmen.agent.sagen(Rolle::Agent, meldung);
            return Ok(());
        }
        let geaendert = self.revision.current() != vorher;
        if matches!(o.fach.ruecknahme, Ruecknahme::Verlauf) && !geaendert {
            let a = &mut self.rahmen.agent;
            a.fach_schliessen(Zustand::Abgelehnt, None);
            a.sagen(
                Rolle::Agent,
                if it {
                    "Dati già presenti. Nessuna modifica."
                } else {
                    "Dieser Stand ist schon eingetragen. Es gab nichts zu ändern."
                },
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
        if let Some((_, v)) = &teil {
            a.fach_kuerzen(&o, v);
        }
        let karte = a.fach_schliessen(Zustand::Angenommen, stand);
        a.fach.letzte = karte.zip(danach).map(|(karte, stand)| Letzte {
            karte,
            fach: o.fach,
            stand,
        });
        a.sagen(Rolle::Agent, meldung);
        Ok(())
    }
    /// STR-17: Wählt einen Vorschlag der offenen Sammlung an oder ab.
    pub(crate) fn fach_auswaehlen(&mut self, n: usize) {
        if let Some(o) = &mut self.rahmen.agent.fach.offen {
            if let Some(an) = o.gewaehlt.get_mut(n) {
                *an = !*an;
                let nr = o.nr;
                self.fach_bild_start(nr);
            }
        }
    }
    pub(crate) fn fach_verwerfen(&mut self) {
        self.rahmen.agent.fach_schliessen(Zustand::Abgelehnt, None);
    }
    /// Prüft den offenen Vorschlag ausdrücklich gegen den aktuellen Stand. Die
    /// alte Karte ist damit erledigt.
    pub(crate) fn fach_erneut(&mut self) -> R<()> {
        let o = self.rahmen.agent.fach.offen.clone();
        let o = o.ok_or("Es liegt kein Fachvorschlag vor.")?;
        self.fach_empfangen(o.fach, Some(&o.auftrag), &o.antwort, None)?;
        let neu = self.rahmen.agent.fach.offen.as_ref().map(|x| x.nr);
        if neu != Some(o.nr) && self.rahmen.agent.fach.aktivieren(o.nr) {
            self.fach_verwerfen();
            if let Some(nr) = neu { self.rahmen.agent.fach.aktivieren(nr); }
        }
        Ok(())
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
                self.projektschritt(false); // STR-13: auch bei offenem Tragwerk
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
            if l.karte.fach.as_ref().is_some_and(|f| f.italienisch) {
                "Modifica annullata. È stato ripristinato lo stato precedente."
            } else {
                "Zurückgenommen. Der vorige Stand gilt wieder."
            },
        );
        Ok(())
    }
    pub(in crate::rahmen::agent) fn fach_entscheiden(&mut self, w: Fachwahl) {
        let ergebnis = match w {
            Fachwahl::Uebernehmen => self.fach_uebernehmen(),
            Fachwahl::Auswahl(n) => {
                self.fach_auswaehlen(n);
                Ok(())
            }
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
