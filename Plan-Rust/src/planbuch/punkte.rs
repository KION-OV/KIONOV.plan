//! PLN-18 · Bedienung der Ausführungspläne im Planbuch: Satz anlegen, Papier
//! und Plankopf, offene Punkte unter der Vorschau und der Sprung zur Stelle.
use super::ausfuehrungsblatt::Status;
use super::blattangaben::{Befundart, Ziel};
use super::format::{Papier, FORMATE, STUFEN};
use super::revision::Blattabgleich;
use super::vorpruefung::Punkt;
use super::*;
use crate::app::{Tool, GUT, WARNUNG};

fn titel(art: Befundart, m: &Meta) -> &'static str {
    match art {
        Befundart::Mass => m.t("Maß", "Quota", "Dimension", "Cote"),
        Befundart::Kette => m.t("Maßkette", "Catena", "Chain", "Chaîne"),
        Befundart::Oeffnung => m.t("Öffnung", "Apertura", "Opening", "Ouverture"),
        Befundart::Baustoff => m.t("Baustoff", "Materiale", "Material", "Matériau"),
        Befundart::Aufbau => m.t("Aufbau", "Stratigrafia", "Build-up", "Composition"),
        Befundart::Verweis => m.t("Verweis", "Rimando", "Reference", "Renvoi"),
        Befundart::Schrift => m.t("Schrift", "Testo", "Text", "Texte"),
        Befundart::Angabe => m.t("Angabe", "Dato", "Information", "Donnée"),
    }
}
fn stand(s: &Status, m: &Meta, datum: usize) -> (String, Color32) {
    match s {
        Status::Vorabzug(1) => (m.t("Vorabzug · 1 offener Punkt", "Bozza · 1 punto aperto", "Preliminary · 1 open item", "Provisoire · 1 point ouvert").into(), WARNUNG),
        Status::Vorabzug(n) => {
            let was = m.t("offene Punkte", "punti aperti", "open items", "points ouverts");
            (format!("{} · {n} {was}", m.t("Vorabzug", "Bozza", "Preliminary", "Provisoire")), WARNUNG)
        }
        Status::ZurPruefung => (
            m.t(
                "Keine offenen Punkte. Freigeben kann eine Person unter „Ausgabestand …“.",
                "Nessun punto aperto. Una persona può approvare in «Nuova emissione …».",
                "No open items. A person can approve under “Issue package …”.",
                "Aucun point ouvert. Une personne peut approuver sous « Émission … ».",
            )
            .into(),
            TEAL,
        ),
        Status::Freigegeben { person, datum: tag } => {
            let was = m.t("Zur Ausführung freigegeben von", "Approvato per l'esecuzione da", "Approved for construction by", "Approuvé pour exécution par");
            (format!("{was} {person} · {}", super::sprache::datum(tag, datum)), GUT)
        }
    }
}

impl Editor {
    /// Seitenleiste: Satz anlegen und Plankopf ausfüllen.
    pub(super) fn ausfuehrung_ui(&mut self, ui: &mut Ui, doc: &Doc, b: &Book, m: &Meta) {
        ui.collapsing(m.t("Ausführungspläne", "Elaborati esecutivi", "Construction drawings", "Plans d'exécution"), |ui| {
            if ui
                .button(m.t("Ausführungspläne anlegen", "Crea elaborati esecutivi", "Create construction set", "Créer les plans d'exécution"))
                .on_hover_text(m.t(
                    "Alle Ausführungspläne, die das Modell hergibt, mit Planliste. Vorhandene Blätter bleiben.",
                    "Tutti gli elaborati esecutivi ricavabili dal modello, con elenco. Le tavole esistenti restano.",
                    "All construction drawings the model supports, with drawing list. Existing sheets remain.",
                    "Tous les plans d'exécution possibles, avec liste. Les feuilles existantes restent.",
                ))
                .clicked()
            {
                self.wunsch = Some(Auftrag::Ausfuehrungssatz);
            }
            ComboBox::from_id_salt("paper-ausfuehrungsblatt")
                .width(186.)
                .selected_text(m.t("Einzelnen Plan anlegen …", "Crea singolo elaborato …", "Create single drawing …", "Créer un seul plan …"))
                .show_ui(ui, |ui| {
                    for (zeichnung, gegenstand, name) in super::ausfuehrungssatz::auswahl(doc, b, &self.draft, m) {
                        if ui.selectable_label(false, name).clicked() {
                            self.wunsch = Some(Auftrag::Ausfuehrungsblatt { zeichnung: zeichnung.into(), gegenstand });
                        }
                    }
                });
            self.vorgaben_ui(ui, b, m); // PLN-13
            let kopf = &mut self.draft.kopf;
            ui.label(txt(m.t("Bauherrschaft", "Committente", "Client", "Maître d'ouvrage")));
            ui.add(TextEdit::singleline(&mut kopf.bauherrschaft).id_salt("paper-bauherr").char_limit(80).desired_width(186.));
            ui.label(txt(m.t("Gezeichnet", "Disegnato", "Drawn by", "Dessiné par")));
            ui.add(TextEdit::singleline(&mut kopf.gezeichnet).id_salt("paper-gezeichnet").char_limit(40).desired_width(186.));
            ui.label(txt(m.t("Eigene Hinweise, je Zeile einer", "Note proprie, una per riga", "Own notes, one per line", "Notes propres, une par ligne")));
            let mut text = kopf.hinweise.join("\n");
            let feld = ui.add(TextEdit::multiline(&mut text).id_salt("paper-hinweise").desired_rows(2).desired_width(186.));
            if feld.changed() {
                kopf.hinweise = if text.is_empty() { Vec::new() } else { text.split('\n').map(str::to_owned).collect() };
            }
            if feld.lost_focus() {
                kopf.ordnen();
            }
        });
    }
    /// PLN-13: Schreibweise der Maße und Kürzel, für das ganze Projekt.
    fn vorgaben_ui(&mut self, ui: &mut Ui, b: &Book, m: &Meta) {
        use crate::ausfuehrung::{auftrag::Auftrag as Wahl, Schreibweise, Sprachraum};
        let da = b.ausfuehrung;
        ui.label(txt(m.t("Schreibweise der Maße", "Scrittura delle quote", "Dimension style", "Écriture des cotes")));
        ComboBox::from_id_salt("paper-schreibweise").width(186.).selected_text(da.schreibweise.titel()).show_ui(ui, |ui| {
            for x in Schreibweise::ALLE {
                if ui.selectable_label(da.schreibweise == x, x.titel()).clicked() && da.schreibweise != x {
                    self.vorgaben = Some(Wahl::Vorgaben { schreibweise: Some(x), sprachraum: None });
                }
            }
        });
        ui.label(txt(m.t("Kürzel für Höhen", "Sigle delle quote altimetriche", "Level abbreviations", "Abréviations des niveaux")));
        ComboBox::from_id_salt("paper-sprachraum").width(186.).selected_text(da.sprachraum.titel()).show_ui(ui, |ui| {
            for x in Sprachraum::ALLE {
                if ui.selectable_label(da.sprachraum == x, x.titel()).clicked() && da.sprachraum != x {
                    self.vorgaben = Some(Wahl::Vorgaben { schreibweise: None, sprachraum: Some(x) });
                }
            }
        });
    }
    /// Papier eines Ausführungsplans. Die Zeichnungen rücken mit.
    pub(super) fn papier_ui(&mut self, ui: &mut Ui, m: &Meta) {
        let p = &self.draft.pages[self.page];
        let (nr, gewaehlt) = (p.nr.clone(), p.ausfuehrung.as_ref().map(|a| a.papier));
        let mut wahl = None;
        ComboBox::from_id_salt("paper-format").width(59.).selected_text(p.formatname()).show_ui(ui, |ui| {
            if ui.selectable_label(false, m.t("Passend", "Adatto", "Best fit", "Adapté")).clicked() {
                wahl = Some((None, 0));
            }
            for (format, (name, ..)) in FORMATE.iter().enumerate() {
                for laenger in 0..=STUFEN {
                    let x = Papier { format, laenger };
                    if x.gueltig() && ui.selectable_label(gewaehlt == Some(x), x.name()).clicked() && gewaehlt != Some(x) {
                        wahl = Some((Some((*name).to_owned()), laenger));
                    }
                }
            }
        });
        if let Some((format, laenger)) = wahl {
            self.wunsch = Some(Auftrag::Blattformat { blatt: nr, format, laenger });
        }
    }

    /// Höhe der Liste unter der Vorschau.
    pub(super) fn punktehoehe(offen: &[Punkt], frei: f32) -> f32 {
        if offen.is_empty() { 30. } else { 160f32.min(frei * 0.4) }
    }
    /// Offene Punkte des gezeigten Blatts. Ein Klick markiert die Stelle auf
    /// dem Blatt, der zweite Knopf führt ins Modell.
    pub(super) fn punkte_ui(&mut self, ui: &mut Ui, area: Rect, m: &Meta, status: &Status, offen: &[Punkt], datum: usize) {
        let mut u = ui.new_child(UiBuilder::new().max_rect(area).id_salt("paper-punkte"));
        let (t, farbe) = stand(status, m, datum);
        u.label(bold(t, 13.).color(farbe));
        ScrollArea::vertical().id_salt("paper-punkte-liste").auto_shrink(false).show(&mut u, |ui| {
            for x in offen {
                let da = self.punkt.as_ref().is_some_and(|(seite, p)| *seite == self.page && p == x);
                ui.horizontal(|ui| {
                    let platz = (ui.available_width() - 132.).max(80.);
                    let text = format!("{} · {}", titel(x.befund.art, m), x.befund.text);
                    let grund = if da { ui.visuals().selection.bg_fill } else { Color32::TRANSPARENT };
                    let knopf = Button::new(RichText::new(&text).size(12.)).selected(da).fill(grund).min_size(vec2(platz, 22.)).truncate();
                    // Eigene Fläche, damit der Text links steht und nicht breiter wird als sein Platz.
                    let links = eframe::egui::Layout::left_to_right(eframe::egui::Align::Center);
                    let zeile = ui.allocate_ui_with_layout(vec2(platz, 22.), links, |ui| ui.add(knopf)).inner.on_hover_text(&text);
                    if zeile.clicked() {
                        self.punkt = Some((self.page, x.clone()));
                        if let Some(i) = x.ansicht {
                            self.active = i;
                        }
                    }
                    if let Some(z) = &x.befund.ziel {
                        if ui.small_button(m.t("Im Modell zeigen", "Mostra nel modello", "Show in model", "Voir le modèle")).clicked() {
                            self.zeigen = Some(z.clone());
                        }
                    }
                });
            }
        });
    }
    /// Ring um die Stelle des gewählten Punkts. Ohne eigene Stelle gilt die
    /// ganze Ansicht.
    pub(super) fn punkt_malen(&self, pen: &Painter, paper: Rect, k: f32, l: &[Rect], offen: &[Punkt]) {
        let Some((_, x)) = self.punkt.as_ref().filter(|(seite, x)| *seite == self.page && offen.contains(x)) else { return };
        let at = |q: Pos2| paper.min + q.to_vec2() * k;
        if let Some(ort) = x.befund.ort {
            let r = (7. * k).max(13.);
            pen.circle_stroke(at(ort), r + 1.5, Stroke::new(4_f32, Color32::WHITE));
            pen.circle_stroke(at(ort), r, Stroke::new(2.5_f32, WARNUNG));
        } else if let Some(r) = x.ansicht.and_then(|i| l.get(i)) {
            pen.rect_stroke(Rect::from_min_max(at(r.min), at(r.max)), 3, Stroke::new(2.5_f32, WARNUNG), StrokeKind::Outside);
        }
    }
}

/// Stand und offene Punkte in der Übersicht vor der Ausgabe. Liefert den
/// angeklickten Punkt. Das Häkchen setzt nur eine Person.
pub(super) fn vor_der_ausgabe(ui: &mut Ui, m: &Meta, a: &Blattabgleich, frei: &mut BTreeSet<String>, datum: usize) -> Option<Punkt> {
    let status = a.status.as_ref()?;
    let (t, farbe) = stand(status, m, datum);
    ui.label(bold(t, 12.).color(farbe));
    let mut wahl = None;
    if !a.offen.is_empty() {
        let was = m.t("Offene Punkte", "Punti aperti", "Open items", "Points ouverts");
        CollapsingHeader::new(format!("{was} · {}", a.offen.len())).id_salt(("paper-offen", &a.nr)).show(ui, |ui| {
            for x in &a.offen {
                if ui.link(RichText::new(format!("{} · {}", titel(x.befund.art, m), x.befund.text)).size(12.)).clicked() {
                    wahl = Some(x.clone());
                }
            }
        });
    } else {
        let mut an = frei.contains(&a.nr);
        let was = m.t("Zur Ausführung freigeben", "Approva per l'esecuzione", "Approve for construction", "Approuver pour exécution");
        if ui.checkbox(&mut an, was).changed() {
            if an {
                frei.insert(a.nr.clone());
            } else {
                frei.remove(&a.nr);
            }
        }
    }
    wahl
}

impl Plan {
    /// Öffnet die Stelle eines offenen Punkts im Grundriss.
    pub(super) fn befund_zeigen(&mut self, ziel: &Ziel) -> Result<(), String> {
        if self.proposal.is_some() || self.job.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        let (Ziel::Bauteil { ebene, .. } | Ziel::Raum { ebene, .. }) = ziel;
        if *ebene >= self.book.house.as_ref().map_or(1, |h| h.levels.len()) {
            return Err("Dieses Geschoss gibt es im heutigen Modell nicht mehr.".into());
        }
        self.tool(Tool::Select);
        if self.book.house.is_some() && !self.switch_floor(*ebene) {
            return Err("Bitte zuerst die laufende Bearbeitung im Grundriss abschließen.".into());
        }
        self.perspective = false;
        match ziel {
            Ziel::Bauteil { id, .. } => {
                self.select(Some(*id));
                self.fit = true;
                if self.sel.is_none() {
                    self.note("Dieses Bauteil gibt es im heutigen Modell nicht mehr. Sein Geschoss ist geöffnet.", false);
                }
            }
            Ziel::Raum { ebene, schluessel } => {
                self.select(None);
                self.fit = true;
                let raeume = crate::raeume::im_projekt(self.current(), &self.book, *ebene);
                let da = crate::raumdaten::stamps(&self.book, *ebene, &raeume).into_iter().find(|s| s.key == *schluessel);
                match da {
                    Some(s) => self.note(format!("Raum {} {} · Aufbau im Raumbuch oder am Bauteil ergänzen.", s.info.number, s.info.name), false),
                    None => self.note("Diesen Raum gibt es im heutigen Modell nicht mehr. Sein Geschoss ist geöffnet.", false),
                }
            }
        }
        Ok(())
    }
}
