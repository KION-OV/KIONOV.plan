//! Arbeitsbereich „Bestandslücken“: alle offenen Stellen nach Dringlichkeit.
//!
//! Die Reihenfolge kommt unverändert aus [`rangfolge`](super::rangfolge). Von
//! jeder Lücke führt ein Sprung zum Bauteil. Messungen gehen denselben Weg wie
//! in den Eigenschaften und beim Agenten.
use super::{
    ansicht::{farbe, messen},
    bauteilscan::lesen,
    befehl::Ablehnung,
    *,
};
use crate::{
    app::{bold, txt, Tool, EDGE, INK, RED, SOFT, SUB, TEAL, WARNUNG},
    detail_ui::button,
    einstieg::Action,
    kern::Pt,
    stuetze::Teil,
};
use eframe::egui::*;

/// Darunter stehen Liste und Details abwechselnd statt nebeneinander.
const SCHMAL: f32 = 861.;
const ZEILE: f32 = 46.;

#[derive(Default)]
pub(crate) struct Uebersicht {
    pub open: bool,
    auswahl: Option<Stelle>,
    /// Im schmalen Fenster sind die Details statt der Liste sichtbar.
    details: bool,
    nur_kritisch: bool,
    ablehnung: Option<Entwurf>,
}
/// Begonnenes Verwerfen einer Kontrollmessung.
struct Entwurf {
    ablehnung: Ablehnung,
    vorschau: Option<Vorschau>,
    fehler: String,
}
enum Wunsch {
    Schliessen,
    Zeigen(Stelle),
    Scan,
    Messen(Stelle, Kontrollmessung),
    Verwerfen(Ablehnung),
}

impl Uebersicht {
    fn kopf(&mut self, ui: &mut Ui, b: &Bericht, w: f32) {
        ui.label(txt(b.text()));
        for h in &b.hinweise {
            ui.label(txt(h).color(WARNUNG));
        }
        ui.horizontal_wrapped(|ui| {
            if w < SCHMAL {
                ui.selectable_value(&mut self.details, false, "Liste");
                ui.selectable_value(&mut self.details, true, "Details");
                ui.separator();
            }
            ui.checkbox(
                &mut self.nur_kritisch,
                "Nur mit Folgen für Ausführung oder Detail",
            );
        });
        ui.separator();
    }

    fn inhalt(&mut self, ui: &mut Ui, p: &Plan, b: &Bericht, w: f32, h: f32) -> Option<Wunsch> {
        let liste: Vec<&Luecke> = b
            .luecken
            .iter()
            .filter(|l| l.kritisch || !self.nur_kritisch)
            .collect();
        let Some(erste) = liste.first() else {
            ui.add_space(8.);
            ui.label(bold(leer(b), 14.));
            return None;
        };
        let luecke = *liste
            .iter()
            .find(|l| Some(&l.stelle) == self.auswahl.as_ref())
            .unwrap_or(erste);
        self.auswahl = Some(luecke.stelle.clone());
        // Ein Klick in der Liste wechselt erst im nächsten Bild zu den Details.
        let schmal = w < SCHMAL;
        let details = self.details;
        let links = if schmal { w } else { (w * 0.46).max(400.) };
        let mut wunsch = None;
        ui.horizontal_top(|ui| {
            if !schmal || !details {
                ui.allocate_ui_with_layout(vec2(links, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(links);
                    ui.set_height(h);
                    self.zeilen(ui, b, &liste);
                });
            }
            if !schmal || details {
                let rest = ui.available_width();
                ui.allocate_ui_with_layout(vec2(rest, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(rest);
                    ui.set_height(h);
                    wunsch = self.angaben(ui, p, b, luecke);
                });
            }
        });
        wunsch
    }

    fn zeilen(&mut self, ui: &mut Ui, b: &Bericht, liste: &[&Luecke]) {
        ScrollArea::vertical()
            .id_salt("Bestandslücken-Liste")
            .auto_shrink([false, false])
            .show_rows(ui, ZEILE, liste.len(), |ui, sichtbar| {
                for l in &liste[sichtbar] {
                    let an = self.auswahl.as_ref() == Some(&l.stelle);
                    if zeile(ui, l, geschoss(b, l), an).clicked() {
                        self.auswahl = Some(l.stelle.clone());
                        self.ablehnung = None;
                        self.details = true;
                    }
                }
            });
    }

    fn angaben(&mut self, ui: &mut Ui, p: &Plan, b: &Bericht, l: &Luecke) -> Option<Wunsch> {
        let v = b.vorschlaege.iter().find(|v| v.stelle == l.stelle)?;
        let mut wunsch = None;
        ScrollArea::vertical()
            .id_salt("Bestandslücken-Details")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(bold(&l.titel, 18.));
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(l.stand.titel(), 13.).color(farbe(l.stand)));
                    ui.label(txt(&v.geschoss));
                });
                ui.add_space(4.);
                ui.horizontal_wrapped(|ui| {
                    if button(ui, 140., "Im Plan zeigen", true).clicked() {
                        wunsch = Some(Wunsch::Zeigen(l.stelle.clone()));
                    }
                    if l.stelle.kandidat.is_some()
                        && button(ui, 120., "Scan öffnen", false).clicked()
                    {
                        wunsch = Some(Wunsch::Scan);
                    }
                });
                absatz(ui, "Was offen ist", [v.grund.as_str()]);
                absatz(ui, "Nächster Schritt", [l.schritt.as_str()]);
                let folgen: Vec<String> = l
                    .entscheidungen
                    .iter()
                    .map(|e| format!("{}: {}", e.stufe.titel(), e.text))
                    .collect();
                if folgen.is_empty() {
                    absatz(ui, "Daran hängt", ["Im Projekt noch keine Entscheidung."]);
                } else {
                    absatz(ui, "Daran hängt", folgen.iter().map(String::as_str));
                }
                if !l.klaert_mit.is_empty() {
                    absatz(
                        ui,
                        "Klärt sich mit",
                        l.klaert_mit.iter().map(String::as_str),
                    );
                }
                absatz(ui, "Belege", v.belege.iter().map(String::as_str));
                absatz(ui, "Warum an dieser Stelle", [l.warum.as_str()]);
                if let Some(k) = self.messung(ui, p, &l.stelle) {
                    wunsch = Some(Wunsch::Messen(l.stelle.clone(), k));
                }
                if let Some(a) = self.verwerfen(ui, p, &l.stelle) {
                    wunsch = Some(Wunsch::Verwerfen(a));
                }
            });
        wunsch
    }

    fn messung(&self, ui: &mut Ui, p: &Plan, s: &Stelle) -> Option<Kontrollmessung> {
        let auswahl: Vec<Merkmal> = match s.kandidat {
            Some(k) => {
                let k = lesen(p.book.kandidaten.eintraege.get(&k)?);
                k.masse.iter().map(|m| m.merkmal).collect()
            }
            None => match find(&p.doc, s.bauteil) {
                Some(i) => Merkmal::an(i.kind).to_vec(),
                None => {
                    ui.add_space(8.);
                    ui.label(txt(
                        "Zum Messen das Bauteil zuerst im Plan zeigen. Es liegt in einem anderen Geschoss.",
                    ));
                    return None;
                }
            },
        };
        // Klasse, Lücke und verdeckter Verlauf lassen sich nicht messen.
        if !auswahl.contains(&s.merkmal) {
            return None;
        }
        ui.add_space(8.);
        ui.separator();
        messen(p, ui, s, &auswahl)
    }

    /// Gültige Kontrollmessungen am Scankandidaten einzeln verwerfen. Bei
    /// Wand, Fenster und Tür geht das über „Quellen am Bauteil“.
    fn verwerfen(&mut self, ui: &mut Ui, p: &Plan, s: &Stelle) -> Option<Ablehnung> {
        let scan = &p.book.kandidaten.eintraege.get(&s.kandidat?)?.scan;
        let messungen = p.book.kontrollen.gueltig(s.kandidat?, scan, s.merkmal);
        if messungen.is_empty() {
            return None;
        }
        ui.add_space(8.);
        ui.label(bold("Messung verwerfen", 12.));
        for m in &messungen {
            let an = self
                .ablehnung
                .as_ref()
                .is_some_and(|e| e.ablehnung.messung == m.id);
            if ui.selectable_label(an, m.text()).clicked() {
                self.ablehnung = (!an).then(|| Entwurf {
                    ablehnung: Ablehnung {
                        messung: m.id,
                        grund: String::new(),
                        marke: None,
                    },
                    vorschau: None,
                    fehler: String::new(),
                });
            }
        }
        let e = self
            .ablehnung
            .as_mut()
            .filter(|e| messungen.iter().any(|m| m.id == e.ablehnung.messung))?;
        let feld = TextEdit::singleline(&mut e.ablehnung.grund).hint_text("Grund");
        if ui.add(feld).changed() {
            e.vorschau = None;
            e.fehler.clear();
        }
        if ui.button("Vorschau zum Verwerfen").clicked() {
            match p.messung_verwerfen_vorschau(&e.ablehnung) {
                Ok(v) => e.vorschau = Some(v),
                Err(t) => e.fehler = t,
            }
        }
        if !e.fehler.is_empty() {
            ui.label(txt(&e.fehler).color(RED));
        }
        let v = e.vorschau.as_ref()?;
        ui.label(txt(v.text()));
        ui.button("Messung verwerfen").clicked().then(|| Ablehnung {
            marke: Some(v.marke.clone()),
            ..e.ablehnung.clone()
        })
    }
}

fn leer(b: &Bericht) -> &'static str {
    if b.vorschlaege.is_empty() {
        "Noch kein Bestandsbezug. Einen Raum oder ein Bauteil aus einem Scan übernehmen oder eine Wand messen."
    } else if b.luecken.is_empty() {
        "Im geprüften Bestand ist keine Lücke offen."
    } else {
        "Keine Lücke mit Folgen für Ausführung oder Detail. Ohne Filter erscheinen alle."
    }
}
fn geschoss<'a>(b: &'a Bericht, l: &Luecke) -> &'a str {
    b.vorschlaege
        .iter()
        .find(|v| v.stelle == l.stelle)
        .map_or("", |v| &v.geschoss)
}
fn absatz<'a>(ui: &mut Ui, titel: &str, zeilen: impl IntoIterator<Item = &'a str>) {
    ui.add_space(6.);
    ui.label(bold(titel, 12.));
    for z in zeilen {
        ui.add(Label::new(txt(z)).wrap());
    }
}

/// Eine Lücke mit Rang, Titel und Stand, darunter Geschoss und erste Folge.
fn zeile(ui: &mut Ui, l: &Luecke, geschoss: &str, an: bool) -> Response {
    let groesse = vec2(ui.available_width() - 8., ZEILE);
    let (r, resp) = ui.allocate_exact_size(groesse, Sense::click());
    resp.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, an, &l.titel));
    if ui.is_rect_visible(r) {
        let maler = ui.painter_at(r.expand(2.));
        if an || resp.hovered() {
            maler.rect_filled(r, 2., SOFT);
        }
        if an {
            maler.rect_filled(Rect::from_min_size(r.min, vec2(3., ZEILE)), 2., TEAL);
        }
        maler.hline(r.x_range(), r.bottom(), Stroke::new(1f32, EDGE));
        if resp.has_focus() {
            maler.rect_stroke(r, 2., Stroke::new(2f32, TEAL), StrokeKind::Inside);
        }
        let stand = maler.text(
            pos2(r.right() - 8., r.top() + 14.),
            Align2::RIGHT_CENTER,
            l.stand.titel(),
            crate::app::sem(12.),
            farbe(l.stand),
        );
        maler.text(
            pos2(r.left() + 12., r.top() + 14.),
            Align2::LEFT_CENTER,
            l.rang.to_string(),
            crate::app::sem(12.),
            SUB,
        );
        let links = r.left() + 42.;
        let text = |inhalt: RichText, breite: f32| {
            WidgetText::from(inhalt).into_galley(
                ui,
                Some(TextWrapMode::Truncate),
                breite.max(20.),
                TextStyle::Body,
            )
        };
        let titel = text(bold(&l.titel, 13.), stand.left() - links - 8.);
        maler.galley(pos2(links, r.top() + 6.), titel, INK);
        let folge = l
            .entscheidungen
            .first()
            .map_or(l.schritt.as_str(), |e| e.text.as_str());
        let unten = text(txt(format!("{geschoss} · {folge}")), r.right() - links - 8.);
        maler.galley(pos2(links, r.top() + 25.), unten, SUB);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(&l.warum)
}

impl Plan {
    /// Öffnet die Übersicht, bei Bedarf gleich mit einer gewählten Lücke.
    pub(crate) fn bestandsluecken_oeffnen(&mut self, stelle: Option<Stelle>) {
        let u = &mut self.bestandsluecken;
        u.open = true;
        u.ablehnung = None;
        u.details = stelle.is_some();
        if stelle.is_some() {
            u.nur_kritisch = false;
            u.auswahl = stelle;
        }
    }

    pub(crate) fn bestandsluecken_ui(&mut self, c: &Context) {
        let mut u = std::mem::take(&mut self.bestandsluecken);
        let bericht = self.bestandsbericht(c);
        let id = Id::new("Bestandslücken");
        let mut wunsch = None;
        let bereich = crate::bereich::show(c, id, |ui| {
            let w = crate::bereich::breite(c, 300.);
            let h = crate::bereich::hoehe(c, id, 170., 180.);
            ui.set_width(w);
            ui.label(crate::bereich::titel(c, "Bestandslücken"));
            match &*bericht {
                Ok(b) => {
                    u.kopf(ui, b, w);
                    wunsch = u.inhalt(ui, self, b, w, h);
                }
                Err(e) => {
                    ui.label(txt(e).color(RED));
                }
            }
            ui.separator();
            if button(ui, 100., "Zum Plan", false).clicked() {
                wunsch = Some(Wunsch::Schliessen);
            }
        });
        if bereich.should_close() {
            wunsch = Some(Wunsch::Schliessen);
        }
        self.bestandsluecken = u;
        match wunsch {
            None => {}
            Some(Wunsch::Schliessen) => self.bestandsluecken.open = false,
            Some(Wunsch::Zeigen(s)) => {
                self.bestandsluecken.open = !self.stelle_zeigen(c, &s);
            }
            Some(Wunsch::Scan) => {
                self.bestandsluecken.open = false;
                self.open_scans(c);
            }
            Some(Wunsch::Messen(s, k)) => self.messung_eintragen(c, &s, &k),
            Some(Wunsch::Verwerfen(a)) => match self.messung_verwerfen(&a) {
                Ok(v) => {
                    self.bestandsluecken.ablehnung = None;
                    self.note(
                        format!(
                            "Messung verworfen. {} Vorschläge geändert. Strg+Z nimmt es zurück.",
                            v.aenderungen.len()
                        ),
                        false,
                    )
                }
                Err(e) => self.note(e, true),
            },
        }
    }

    /// Springt zum Bauteil, bei Bedarf in ein anderes Geschoss. Ein Kandidat
    /// ohne Bauteil wird an seiner Lage im Plan oder im Scan gezeigt. Liefert,
    /// ob der Sprung möglich war.
    pub(super) fn stelle_zeigen(&mut self, c: &Context, s: &Stelle) -> bool {
        let Some(nummer) = s.kandidat else {
            self.run_entry_action(Action::Focus(self.book.level(s.bauteil), s.bauteil));
            return self.sel == Some(s.bauteil);
        };
        let Some(e) = self.book.kandidaten.eintraege.get(&nummer) else {
            self.note("Diesen Scankandidaten gibt es nicht mehr.", true);
            return false;
        };
        if self.group_active()
            || self.bau.inputs.is_some()
            || self.proposal.is_some()
            || self.job.is_some()
        {
            self.note("Zuerst die aktuelle Bearbeitung abschließen.", false);
            return false;
        }
        let k = lesen(e);
        let t = &self.book.tragwerk;
        let lage = k.teil.and_then(|teil| match teil {
            Teil::Stuetze(id) => t.stuetzen.get(&id).map(|x| (teil, x.ebene, x.fuss, x.fuss)),
            Teil::Traeger(id) => t.traeger.get(&id).map(|x| (teil, x.ebene, x.a, x.b)),
        });
        let plan: &Plan = self;
        let im_plan = |p| crate::laserscan::im_plan(plan, &e.scan, &e.bezug, p);
        let enden = im_plan(e.kandidat.anfang()).zip(im_plan(e.kandidat.ende()));
        if let Some((teil, ebene, a, z)) = lage {
            if self.book.index() != ebene && !self.switch_floor(ebene) {
                return false;
            }
            self.auf_stelle(a, z);
            self.decke.gewaehlt = None;
            self.stuetze.gewaehlt = Some(teil);
        } else if let Some((a, z)) = enden {
            self.auf_stelle(Pt::new(a[0], a[1]), Pt::new(z[0], z[1]));
            self.note(
                format!(
                    "{} liegt in der Bildmitte und ist noch kein Bauteil im Plan.",
                    k.titel()
                ),
                false,
            );
        } else {
            self.open_scans(c);
            self.note(
                format!(
                    "Die Lage des Scans im Plan ist offen. {} steht im Scan unter „Bauteile“.",
                    k.titel()
                ),
                false,
            );
        }
        true
    }
    fn auf_stelle(&mut self, a: Pt, z: Pt) {
        self.tool(Tool::Select);
        self.select(None);
        self.ng.agenda = false;
        self.workspace.plan_rect = None;
        self.center = (a + z) * 0.5;
        self.scale = (294. / a.dist(z).max(1.5) as f32).clamp(0.0005, 170.);
        self.fit = false;
    }
}
