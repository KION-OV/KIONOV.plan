//! KI-10 · Darstellung im Agentenpanel: Karte eines Fachauftrags, Auswahl des
//! Fachauftrags und die Freigabe vor dem Senden.
use super::*;
use crate::agent::fachauftraege::VERZEICHNIS;
use bp::model::Lang;

impl Plan {
    /// Karte mit Anlass, Betroffenem, Änderungen, Unsicherheiten und
    /// Entscheidung.
    pub(in crate::rahmen::agent) fn fach_karte(
        &self,
        ui: &mut Ui,
        k: &Karte,
        f: &Fachkarte,
        wahl: &mut Option<Wahl>,
    ) {
        let l = if f.italienisch { Lang::It } else { Lang::De };
        let z = &self.rahmen.agent.fach;
        let hier = z.finden(f.nr).filter(|_| k.zustand == Zustand::Offen);
        let offen = hier.is_some();
        let aktuell = hier.is_some_and(|o| Stand::neu(self, o.fach).is_ok_and(|s| s == o.stand));
        let mut aktion = None;
        let ziel = wahl;
        let wahl = &mut aktion;
        let letzte = self.fach_ruecknehmbar().filter(|l| l.karte == *k);
        let rechnet = offen && z.rechnung.is_some() && z.offen.as_ref().is_some_and(|o| o.nr == f.nr);
        let (status, farbe) = if rechnet {
            (l.t("Rechnung läuft", "Calcolo in corso"), TEAL)
        } else if f.auskunft {
            (l.t("Auskunft", "Informazione"), SUB)
        } else if offen && !aktuell {
            (l.t("veraltet", "non aggiornato"), RED)
        } else if offen {
            (
                l.t("noch nicht übernommen", "in attesa di conferma"),
                WARNUNG,
            )
        } else if k.zustand != Zustand::Angenommen {
            (l.t("abgelehnt", "rifiutato"), SUB)
        } else if f.zurueck && letzte.is_none() {
            (l.t("zurückgenommen", "annullato"), SUB)
        } else {
            (l.t("angenommen", "accettato"), GUT)
        };
        Frame::new()
            .fill(WHITE)
            .stroke(Stroke::new(1f32, if aktuell { TEAL } else { EDGE }))
            .corner_radius(9)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.;
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(&f.titel, 14.));
                    ui.label(bold(status, 12.).color(farbe));
                });
                // STR-17: Einzelauswahl, solange der Vorschlag übernehmbar ist.
                let auswahl = match hier {
                    Some(o) if aktuell => o.gewaehlt.as_slice(),
                    _ => &[],
                };
                inhalt(l, ui, k, f, auswahl, wahl);
                ui.add_space(2.);
                if rechnet {
                    if knopf(
                        ui,
                        l.t("Rechnung abbrechen", "Interrompi calcolo"),
                        false,
                        180.,
                    )
                    .clicked()
                    {
                        *wahl = Some(Wahl::Fach(Fachwahl::Verwerfen));
                    }
                } else if offen && !z.arbeitet() {
                    self.fach_bild_karte(ui, f.nr, aktuell, wahl);
                    entscheidung(l, ui, aktuell, wahl);
                } else if let Some(last) = letzte {
                    let hinweis = match last.fach.ruecknahme {
                        Ruecknahme::Verlauf => l.t(
                            "Nimmt diesen Schritt zurück, wie Strg+Z.",
                            "Annulla questo passaggio come Ctrl+Z.",
                        ),
                        Ruecknahme::Eigen(_) => {
                            "Nimmt den Schritt im Fachbereich zurück. Strg+Z gilt hier nicht."
                        }
                    };
                    if knopf(ui, l.t("Zurücknehmen", "Annulla"), false, 130.)
                        .on_hover_text(hinweis)
                        .clicked()
                    {
                        *wahl = Some(Wahl::Fach(Fachwahl::Zuruecknehmen));
                    }
                }
            });
        if let Some(w) = aktion {
            *ziel = Some(match w {
                Wahl::Fach(t) if offen => Wahl::FachNr(f.nr, t),
                t => t,
            });
        }
    }

    /// Auswahl des Fachauftrags und die Freigabe, beides über der Eingabe.
    pub(in crate::rahmen::agent) fn fach_eingabe(&mut self, ui: &mut Ui) {
        if let Some(a) = self.rahmen.agent.fach.anfrage.clone() {
            let paket = self.fach_paket(&a);
            let ergebnis = ScrollArea::vertical()
                .id_salt("fachauftrag-freigabe")
                .max_height(260.)
                .show(ui, |ui| {
                    let z = &mut self.rahmen.agent.fach;
                    z.freigabe.show(ui, &self.konto, paket)
                })
                .inner;
            if let Err(e) = ergebnis {
                let agent = &mut self.rahmen.agent;
                agent.fach.freigabe.cancel();
                agent.fach.anfrage = None;
                agent.sagen(Rolle::Fehler, e);
                self.fach_eingabe_zurueck(&a.auftrag);
            }
            ui.separator();
        }
        let gewaehlt = self.rahmen.agent.fach.gewaehlt;
        let l = self.auftragssprache();
        let it = physik::sprache(self) == Lang::It;
        let label = |f: &'static Fachauftrag| {
            if it && f.name == physik::AUFTRAG.name {
                "Fisica tecnica"
            } else {
                f.titel
            }
        };
        let mut neu: Option<Option<&'static Fachauftrag>> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            let titel = gewaehlt.map_or("Fachauftrag …", label);
            let r = ui.menu_button(bold(titel, 12.5).color(TEAL), |ui| {
                ui.set_min_width(200.);
                for f in VERZEICHNIS.iter().copied() {
                    if ui
                        .button(label(f))
                        .on_hover_text(if it && f.name==physik::AUFTRAG.name {
                           "Larghezza della finestra, fonti, varianti, calcoli e risultati del modello corrente."
                        }else{f.beschreibung})
                        .clicked()
                    {
                        neu = Some(Some(f));
                        ui.close_menu();
                    }
                }
            });
            #[cfg(test)]
            ui.ctx().data_mut(|d| {
                d.insert_temp(
                    Id::new(("Agent", "Fachauftrag".to_owned())),
                    r.response.rect,
                )
            });
            r.response.on_hover_text(
                l.t("Einen Fachauftrag wählen, zum Beispiel Trinkwasser oder BCF-Aufgaben. Ohne KI lässt sich ein fertiger Auftrag als JSON einfügen.","Scegli un incarico. Puoi usare i comandi locali anche senza un modello linguistico."),
            );
            if gewaehlt.is_some() && ui.small_button(l.t("Zurück zum Zeichnen","Torna al disegno")).clicked() {
                neu = Some(None);
            }
        });
        if let Some(f) = neu {
            self.fach_waehlen(f);
        }
    }
}

fn inhalt(
    l: Lang,
    ui: &mut Ui,
    k: &Karte,
    f: &Fachkarte,
    auswahl: &[bool],
    wahl: &mut Option<Wahl>,
) {
    let kopf = |ui: &mut Ui, t: &str| ui.label(bold(t, 12.).color(SUB));
    kopf(ui, l.t("Anlass", "Motivo"));
    ui.label(RichText::new(&f.anlass).size(12.5).color(INK));
    if !f.betroffen.is_empty() {
        kopf(ui, l.t("Betroffen", "Oggetti interessati"));
        ui.label(RichText::new(f.betroffen.join(" · ")).size(12.5).color(INK));
    }
    if !k.zeilen.is_empty() {
        kopf(
            ui,
            if f.auskunft {
                l.t("Ergebnis", "Risultato")
            } else {
                l.t("Änderungen", "Modifiche")
            },
        );
        for (n, z) in k.zeilen.iter().enumerate() {
            if let Some(an) = auswahl.get(n) {
                let mut an = *an;
                let r = ui
                    .checkbox(&mut an, bold(&z.titel, 12.5).color(TEAL))
                    .on_hover_text("Nur angewählte Vorschläge werden übernommen.");
                #[cfg(test)]
                ui.ctx().data_mut(|d| {
                    d.insert_temp(Id::new(("Agent", format!("Vorschlag {}", n + 1))), r.rect)
                });
                if r.changed() {
                    *wahl = Some(Wahl::Fach(Fachwahl::Auswahl(n)));
                }
            } else {
                ui.label(bold(&z.titel, 12.5).color(TEAL));
            }
            fachzeile(ui, z, l, f.auskunft && f.name == physik::AUFTRAG.name);
        }
        if !auswahl.is_empty() {
            let an = auswahl.iter().filter(|a| **a).count();
            ui.label(txt(format!("Ausgewählt: {an} von {}", auswahl.len())));
        }
    }
    if f.auskunft && k.zeilen.is_empty() && f.unsicher.is_empty(){
        ui.small(l.t("Für diesen Stand liefert die Fachprüfung keine vergleichbaren Werte.","La verifica non fornisce valori confrontabili per questo stato."));
    }
    if let Some(h) = &k.hinweis {
        ui.label(txt(h));
    }
    kopf(ui, l.t("Unsicherheiten", "Aspetti da verificare"));
    if f.unsicher.is_empty() {
        ui.label(txt(l.t(
            "Der Agent nennt keine. Bitte trotzdem prüfen.",
            "Nessuno segnalato. Verificare comunque.",
        )));
    }
    for t in &f.unsicher {
        ui.label(RichText::new(t).size(12.5).color(WARNUNG));
    }
}

/// Annehmen gibt es nur auf dem Stand der Vorschau.
fn entscheidung(l: Lang, ui: &mut Ui, aktuell: bool, wahl: &mut Option<Wahl>) {
    if !aktuell {
        ui.label(txt(l.t("Das Projekt hat sich seit der Vorschau geändert. Dieser Vorschlag lässt sich nicht mehr übernehmen.","Il progetto è cambiato dopo l’anteprima. La proposta non è più applicabile.")));
    }
    let b = ((ui.available_width() - 6.) / 2.).max(60.);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        let (text, w) = if aktuell {
            (l.t("Annehmen", "Accetta"), Fachwahl::Uebernehmen)
        } else {
            (l.t("Erneut prüfen", "Riverifica"), Fachwahl::Erneut)
        };
        if knopf(ui, text, true, b).clicked() {
            *wahl = Some(Wahl::Fach(w));
        }
        if knopf(ui, l.t("Ablehnen", "Rifiuta"), false, b).clicked() {
            *wahl = Some(Wahl::Fach(Fachwahl::Verwerfen));
        }
    });
}
