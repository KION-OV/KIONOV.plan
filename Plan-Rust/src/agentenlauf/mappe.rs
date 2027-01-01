//! Vorschlagsmappe. Links die Rollen mit ihren Gruppen, rechts die Vorschläge
//! der gewählten Gruppe. Ins Projekt kommt etwas erst mit „Übernehmen“, je
//! Gruppe als ein Schritt im Änderungsverlauf.
use super::{
    koordinator::lagetext,
    pruefung::anwenden,
    warteschlange::{Eintrag, Phase},
    Agentenlauf, Aufgabe, Beleg, Rolle, R,
};
use crate::{agent::fachauftraege::lauf::Weg, app::*, detail_ui::button};
use eframe::egui::*;
use std::collections::BTreeSet;

const LISTE: f32 = 270.;
const ZEILE: f32 = 36.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Art {
    Vorschlaege,
    Fragen,
    Arbeit,
    Abgelehnt,
}
/// Ein Eintrag der linken Liste.
pub(super) struct Gruppe {
    pub rolle: &'static Rolle,
    pub name: String,
    pub art: Art,
    pub schluessel: Vec<String>,
}
#[derive(Debug, PartialEq)]
enum Aktion {
    Uebernehmen(Vec<String>),
    Ablehnen(Vec<String>),
    Aendern(String),
    Zeigen(usize, u32),
    Erneut(String),
    Vorlegen(String),
    Gespraech,
    Umschalten,
    Schliessen,
    Befund(String),
    Wirkung(super::wirkung::Wirkung),
    Offenliste,
    Fach(Option<crate::offenliste::Rolle>,bool),
    Wiederholen,
    Abbrechen,
}

fn anzahl(n: usize, eins: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {eins}")
    } else {
        format!("{n} {viele}")
    }
}

impl Agentenlauf {
    /// Alle Einträge der Mappe, nach Rolle und Gruppe geordnet.
    pub(super) fn gruppen(&self) -> Vec<Gruppe> {
        let mut aus: Vec<Gruppe> = Vec::new();
        for r in &self.rollen {
            let rolle = r.rolle();
            let mut dazu = |name: &str, art: Art, schluessel: &str| {
                let da = aus.iter_mut().find(|g| g.rolle.name == rolle.name && g.art == art && g.name == name);
                match da {
                    Some(g) => g.schluessel.push(schluessel.into()),
                    None => aus.push(Gruppe { rolle, name: name.into(), art, schluessel: vec![schluessel.into()] }),
                }
            };
            for e in self.liste.eintraege.iter().filter(|e| e.aufgabe.rolle == rolle.name) {
                let s = &e.aufgabe.schluessel;
                match &e.phase {
                    Phase::Vorschlag(v) => dazu(&v.gruppe, Art::Vorschlaege, s),
                    Phase::Frage(_) => dazu("Offene Fragen", Art::Fragen, s),
                    _ => dazu("In Vorbereitung", Art::Arbeit, s),
                }
            }
            for a in self.liste.abgelehnt.iter().filter(|a| a.aufgabe.rolle == rolle.name) {
                dazu("Abgelehnt", Art::Abgelehnt, &a.aufgabe.schluessel);
            }
        }
        // Rollen behalten ihre Reihenfolge, darin stehen Vorschläge zuerst.
        let platz = |g: &Gruppe| self.rollen.iter().position(|r| r.rolle().name == g.rolle.name);
        aus.sort_by_key(|g| (platz(g), g.art));
        aus
    }
    /// Stand für die Statuszeile, etwa „2 Agenten arbeiten · 18 Vorschläge“.
    pub(super) fn statustext(&self, lang: bool) -> String {
        let l = &self.liste;
        let vorschlaege = l.eintraege.iter().filter(|e| e.vorschlag().is_some()).count();
        let fragen = l.eintraege.iter().filter(|e| e.frage().is_some()).count();
        let offen = l.eintraege.iter().any(Eintrag::offen);
        let arbeitet = |e: &&Eintrag| {
            e.arbeiter.is_some()
                || match e.phase {
                    Phase::Anfragen(_) => self.fragt_selbst(),
                    _ => e.offen() && l.wartet_auf(&e.aufgabe).is_empty(),
                }
        };
        let rollen: BTreeSet<&str> = l.eintraege.iter().filter(arbeitet).map(|e| e.aufgabe.rolle.as_str()).collect();
        let mut teile = vec![match rollen.len() {
            _ if !self.an => "Agenten angehalten".to_owned(),
            0 if offen => "Agenten warten".into(),
            0 => "Agenten bereit".into(),
            1 => "1 Agent arbeitet".into(),
            n => format!("{n} Agenten arbeiten"),
        }];
        if vorschlaege > 0 {
            teile.push(anzahl(vorschlaege, "Vorschlag", "Vorschläge"));
        }
        if fragen > 0 {
            teile.push(anzahl(fragen, "offene Frage", "offene Fragen"));
        }
        if !lang && teile.len() > 1 {
            // Im schmalen Fenster zählt, was auf die Person wartet.
            teile.remove(0);
        }
        teile.join(" · ")
    }
}

impl Plan {
    /// Stand der Agenten in der Statuszeile. Ein Klick öffnet die Mappe.
    pub(crate) fn agentenzeile(&mut self, ui: &mut Ui) {
        if !self.agentenlauf.eingerichtet() {
            return;
        }
        let lang = ui.ctx().screen_rect().width() > 1000.;
        let aktuell=self.agentenlauf.abgeglichen(self.modellrevision());
        let mut text = if !aktuell && self.agentenlauf.an {
            if self.agentenlauf.fehler.is_some() {"Agent · Prüfung offen".into()}else{"Agent · Abgleich läuft".into()}
        } else {self.agentenlauf.statustext(lang)};
        if lang {
            if let Some(n)=self.offenliste.liste(self.modellrevision()).and_then(|l|l.stand.gesamt.prozent()) {
                text = format!("Werkplan {n} % · {text}");
            }
        }
        // Ein anderer geöffneter Bereich wird zuerst abgeschlossen.
        let frei = !crate::bereich::offen(ui.ctx()) && self.agentenmappe_erlaubt();
        let knopf = ui
            .add_enabled(frei, Button::new(txt(text).color(INK)))
            .on_hover_text("Vorschläge der Agenten ansehen")
            .on_disabled_hover_text("Zuerst die laufende Bearbeitung abschließen");
        if knopf.clicked() {
            self.agentenlauf.offen = true;
        }
    }
    fn agentenmappe_erlaubt(&self) -> bool {
        !self.agentenlauf_gesperrt() && !self.group_active() && self.bau.inputs.is_none()
    }

    /// Übernimmt die genannten Vorschläge als einen Schritt im Verlauf. Sie
    /// dürfen aus mehreren Fachbereichen stammen.
    pub(crate) fn agenten_uebernehmen(&mut self, schluessel: &[String]) -> R<()> {
        if !self.agentenmappe_erlaubt() {
            return Err("Zuerst die laufende Bearbeitung abschließen.".into());
        }
        let l = &self.agentenlauf;
        if !l.abgeglichen(self.modellrevision()) {
            return Err("Die Mappe wird gerade mit dem heutigen Stand abgeglichen. Bitte gleich noch einmal übernehmen.".into());
        }
        let (mut schritte, mut titel, mut rollen) = (Vec::new(), Vec::new(), BTreeSet::new());
        for s in schluessel {
            let e = l.liste.finde(s).ok_or("Ein Vorschlag liegt nicht mehr vor.")?;
            let v = e.vorschlag().ok_or_else(|| format!("„{}“ ist noch nicht fertig geprüft.", e.aufgabe.was))?;
            schritte.extend(v.schritte.iter().cloned());
            titel.push(v.titel.clone());
            rollen.extend(l.rolle(&e.aufgabe.rolle).map(|r| r.rolle().titel));
        }
        let rollen = rollen.into_iter().collect::<Vec<_>>().join(" und ");
        let auftrag = match titel.as_slice() {
            [] => return Err("Kein Vorschlag gewählt.".into()),
            [t] => format!("Agent {rollen} · {t}"),
            mehr => format!("Agenten {rollen} · {} Vorschläge", mehr.len()),
        };
        self.gemeinsam(&auftrag, |p| anwenden(p, &schritte))?;
        let schritt = self.revision.current();
        self.agentenlauf.als_uebernommen(schluessel, schritt);
        self.note(
            format!("{} übernommen. Strg+Z nimmt alles zusammen zurück.", anzahl(titel.len(), "Vorschlag", "Vorschläge")),
            false,
        );
        Ok(())
    }

    pub(crate) fn agentenmappe_ui(&mut self, c: &Context) {
        if self.fachmappe_ui(c) {return;}
        let id = Id::new("Vorschlagsmappe");
        // Fragt den Weg vorab, damit die Anzeige das Konto nur lesen muss.
        let mut lauf = std::mem::take(&mut self.agentenlauf);
        let weg = lauf.weg(&self.konto);
        let stand = self.offenliste.liste(self.modellrevision());
        let aktuell = lauf.abgeglichen(self.modellrevision());
        let gruppen = if aktuell {lauf.gruppen()}else{Vec::new()};
        let gewaehlt = |w: &Option<(String, String)>| {
            w.as_ref().and_then(|(r, n)| gruppen.iter().position(|g| g.rolle.name == r && g.name == *n))
        };
        let mut wahl = gewaehlt(&lauf.wahl).unwrap_or(0);
        let mut aktion = None;
        let modal = crate::bereich::show(c, id, |ui| {
            let w = crate::bereich::breite(c, 420.);
            let h = crate::bereich::hoehe(c, id, 150., 220.);
            let weit = w >= 778.;
            ui.set_width(w);
            ui.horizontal(|ui| {
                ui.label(crate::bereich::titel(c, "Vorschlagsmappe"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, 100., "Schließen", false).clicked() {
                        aktion = Some(Aktion::Schliessen);
                    }
                    let (text, breite) = if lauf.an { ("Agenten anhalten", 150.) } else { ("Agenten fortsetzen", 160.) };
                    if button(ui, breite, text, false).clicked() {
                        aktion = Some(Aktion::Umschalten);
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                if (self.rahmen.agent.fach.hat_karten() || lauf.fenster.aktiv) && ui.button("Aus dem Gespräch").clicked() {
                    aktion=Some(Aktion::Gespraech);
                }
                if aktuell || !lauf.an {ui.label(bold(lauf.statustext(true), 13.5));}
                if let Some(l)=stand {
                    let manuell=l.eintraege.iter().filter(|e|e.entscheidung.is_some()).count();
                    let unklar=l.eintraege.iter().filter(|e|!e.pruefbar).count();
                    if ui.link(format!("Offenliste · {} offen",l.eintraege.len())).clicked(){aktion=Some(Aktion::Offenliste);}
                    if ui.link(format!("{manuell} Entscheidungen")).clicked(){aktion=Some(Aktion::Fach(None,true));}
                    ui.label(format!("{unklar} nicht prüfbar"));
                    ui.menu_button("Nach Fach",|ui|{
                        for (r,anteil) in &l.stand.je_rolle{
                            let offen=anteil.noetig-anteil.erledigt;
                            if offen>0 && ui.button(format!("{} · {offen}",r.titel())).clicked(){
                                aktion=Some(Aktion::Fach(Some(*r),false));
                            }
                        }
                    });
                }
                if lauf.an && ui.small_button("Lauf abbrechen").clicked(){aktion=Some(Aktion::Abbrechen);}
                if let Some(e) = &lauf.fehler {
                    ui.label(txt(format!("Hinweis: {e}")).color(RED).size(13.));
                    if ui.button("Erneut prüfen").clicked(){aktion=Some(Aktion::Wiederholen);}
                }
            });
            ui.separator();
            if gruppen.is_empty() {
                ui.add_space(24.);
                let text = if !aktuell && lauf.an {
                    "Die Vorschläge werden mit dem aktuellen Modell abgeglichen."
                }else if lauf.an {
                    "Zurzeit liegt nichts vor. Die Agenten bereiten Preise und Details vor, sobald beim Zeichnen etwas offen bleibt."
                } else {
                    "Die Agenten sind angehalten. Mit „Agenten fortsetzen“ bereiten sie beim Zeichnen Preise und Details vor."
                };
                ui.label(txt(text).size(14.));
                return;
            }
            if !weit {
                ComboBox::from_id_salt("Mappengruppe")
                    .width(w - 12.)
                    .selected_text(gruppentitel(&gruppen[wahl]))
                    .show_ui(ui, |ui| {
                        for (i, g) in gruppen.iter().enumerate() {
                            ui.selectable_value(&mut wahl, i, gruppentitel(g));
                        }
                    });
                inhalt(ui, vec2(w, h - ZEILE - 8.), &mut lauf, &self.konto, &weg, &gruppen[wahl], &mut aktion);
            } else {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(LISTE, h), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(LISTE);
                        ui.set_min_height(h);
                        ScrollArea::vertical().id_salt("Mappenrollen").max_height(h).show(ui, |ui| {
                            liste(ui, &lauf, &gruppen, &mut wahl)
                        });
                    });
                    let (strich, _) = ui.allocate_exact_size(vec2(1., h), Sense::hover());
                    ui.painter().rect_filled(strich, 0, EDGE);
                    let platz = vec2(w - LISTE - 32., h);
                    ui.allocate_ui_with_layout(platz, Layout::top_down(Align::Min), |ui| {
                        ui.set_width(platz.x);
                        ui.set_min_height(h);
                        inhalt(ui, platz, &mut lauf, &self.konto, &weg, &gruppen[wahl], &mut aktion);
                    });
                });
            }
            ui.separator();
            // Ein Schritt über alle Rollen, etwa Preise und Details zusammen.
            let mut alle: Vec<&Gruppe> = gruppen.iter().filter(|g| g.art == Art::Vorschlaege).collect();
            ui.horizontal(|ui| {
                if alle.len() > 1 {
                    let schluessel: Vec<String> = alle.drain(..).flat_map(|g| g.schluessel.clone()).collect();
                    let text = format!("Alle {} Vorschläge übernehmen", schluessel.len());
                    if button(ui, 250., &text, false).clicked() {
                        aktion = Some(Aktion::Uebernehmen(schluessel));
                    }
                }
                ui.add(Label::new(txt("Freigaben für Tragwerk, Brandschutz und Abdichtung erteilt eine Person.").size(12.5)).wrap());
            });
        });
        if let Some(g) = gruppen.get(wahl) {
            lauf.wahl = Some((g.rolle.name.into(), g.name.clone()));
        }
        let zu = modal.should_close();
        self.agentenlauf = lauf;
        if let Some(a) = aktion {
            if let Err(e) = self.mappe_aktion(a) {
                self.note(e.clone(), true);
                self.agentenlauf.fehler = Some(e);
            }
        }
        if zu {
            self.agentenlauf.offen = false;
        }
    }

    fn mappe_aktion(&mut self, a: Aktion) -> R<()> {
        self.agentenlauf.fehler = None;
        match a {
            Aktion::Gespraech => self.fachmappe_oeffnen(None),
            Aktion::Uebernehmen(s) => self.agenten_uebernehmen(&s)?,
            Aktion::Ablehnen(s) => s.iter().for_each(|s| self.agentenlauf.liste.ablehnen(s)),
            Aktion::Erneut(s) => {
                self.agentenlauf.liste.erneut(&s);
                self.agentenlauf.neu_abgleichen();
            }
            Aktion::Vorlegen(s) => {
                self.agentenlauf.liste.abgelehnt.retain(|a| a.aufgabe.schluessel != s);
                self.agentenlauf.neu_abgleichen();
            }
            Aktion::Aendern(s) => {
                let oeffnen = self.agentenlauf.liste.finde(&s).and_then(|e| e.vorschlag()?.aendern.clone());
                oeffnen.ok_or("Dieser Vorschlag lässt sich nur übernehmen oder ablehnen.")?(self)?;
                self.agentenlauf.offen = false;
            }
            Aktion::Zeigen(geschoss, id) => {
                self.agentenlauf.offen = false;
                self.meldung_zeigen(geschoss, id);
            }
            Aktion::Umschalten => {
                self.agentenlauf.umschalten().map_err(|e| format!("Die Einstellung wurde nicht gespeichert. {e}"))?
            }
            Aktion::Offenliste => {self.agentenlauf.offen=false;self.offenliste_fach(None,false);}
            Aktion::Fach(r,e) => {self.agentenlauf.offen=false;self.offenliste_fach(r,e);}
            Aktion::Wiederholen => {self.offenliste.wiederholen();self.agentenlauf.neu_abgleichen();}
            Aktion::Abbrechen => {
                self.agentenlauf.abbrechen();
                self.note("Lauf beendet. Die Vorschläge wurden verworfen. Das Projekt bleibt unverändert.",false);
            }
            Aktion::Wirkung(w)=>{self.agentenlauf.offen=false;w.zeigen(self);}
            Aktion::Befund(k) => {
                let e=self.offenliste.liste(self.modellrevision()).and_then(|l|l.finden(&k)).cloned().ok_or("Der Befund hat sich geändert.")?;
                self.agentenlauf.offen=false;
                self.offenliste_zeigen(&e)?;
            }
            Aktion::Schliessen => self.agentenlauf.offen = false,
        }
        Ok(())
    }
}

fn gruppentitel(g: &Gruppe) -> String {
    format!("{} · {} ({})", g.rolle.titel, g.name, g.schluessel.len())
}
fn liste(ui: &mut Ui, lauf: &Agentenlauf, gruppen: &[Gruppe], wahl: &mut usize) {
    for r in &lauf.rollen {
        let r = r.rolle();
        ui.label(bold(r.titel, 14.)).on_hover_text(format!("{}\nAntwort: {}", r.regeln, r.antwortform));
        ui.add(Label::new(txt(r.zustaendig)).wrap());
        let mut leer = true;
        for (i, g) in gruppen.iter().enumerate().filter(|(_, g)| g.rolle.name == r.name) {
            leer = false;
            let text = RichText::new(format!("{}   {}", g.name, g.schluessel.len())).size(13.5).color(INK);
            if ui.add_sized(vec2(LISTE - 12., ZEILE), SelectableLabel::new(*wahl == i, text)).clicked() {
                *wahl = i;
            }
        }
        if leer {
            ui.label(txt("Kein Vorschlag in der Mappe"));
        }
        ui.add_space(12.);
    }
}

#[allow(clippy::too_many_arguments)]
fn inhalt(
    ui: &mut Ui,
    platz: Vec2,
    lauf: &mut Agentenlauf,
    konto: &crate::konto::Konto,
    weg: &R<Weg>,
    g: &Gruppe,
    aktion: &mut Option<Aktion>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(bold(&g.name, 16.));
        if g.art == Art::Vorschlaege {
            ui.label(txt("Vom KI-Agenten vorgeschlagen").size(13.));
            let text = if g.schluessel.len() == 1 { "Übernehmen" } else { "Gruppe übernehmen" };
            if button(ui, 170., text, true).clicked() {
                *aktion = Some(Aktion::Uebernehmen(g.schluessel.clone()));
            }
            if g.schluessel.len() > 1 && button(ui, 140., "Alle ablehnen", false).clicked() {
                *aktion = Some(Aktion::Ablehnen(g.schluessel.clone()));
            }
        }
    });
    if g.art == Art::Arbeit {
        let fragt = |s: &String| lauf.liste.finde(s).is_some_and(|e| matches!(e.phase, Phase::Anfragen(_)));
        if g.schluessel.iter().any(fragt) {
            match weg {
                Err(e) => {
                    ui.label(txt(format!("Ohne Sprachmodell geht es hier nicht weiter. {e}")).size(13.).color(WARNUNG));
                }
                Ok(Weg::Freigabe) if lauf.zur_freigabe() > 0 => {
                    if let Err(e) = lauf.freigabe.zeigen(ui, konto) {
                        lauf.freigabe_beenden();
                        lauf.fehler = Some(e);
                    }
                }
                Ok(_) => {}
            }
        }
    }
    ui.add_space(4.);
    ScrollArea::vertical()
        .id_salt(("Mappeninhalt", g.rolle.name, &g.name))
        .max_height((platz.y - 52.).max(120.))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for s in &g.schluessel {
                if let Some(a) = lauf.liste.abgelehnt.iter().find(|a| a.aufgabe.schluessel == *s) {
                    karte(ui, |ui| {
                        ui.label(bold(&a.aufgabe.was, 14.));
                        ui.label(txt("Kommt von selbst wieder, sobald sich die Werte ändern.").size(13.));
                        ui.horizontal(|ui| {
                            zeigen(ui, &a.aufgabe, aktion);
                            if button(ui, 130., "Wieder vorlegen", false).clicked() {
                                *aktion = Some(Aktion::Vorlegen(s.clone()));
                            }
                        });
                    });
                } else if let Some(e) = lauf.liste.finde(s) {
                    karte(ui, |ui| eintrag(ui, lauf, e, g.schluessel.len() > 1, aktion));
                }
                ui.add_space(8.);
            }
        });
}
fn karte(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PAPER)
        .stroke(Stroke::new(1f32, EDGE))
        .corner_radius(8)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            f(ui)
        });
}
fn zeigen(ui: &mut Ui, a: &Aufgabe, aktion: &mut Option<Aktion>) {
    if let Some((geschoss, id)) = a.ziel {
        if button(ui, 130., "Im Plan zeigen", false).clicked() {
            *aktion = Some(Aktion::Zeigen(geschoss, id));
        }
    }
}
fn absatz(ui: &mut Ui, name: &str, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(bold(name, 13.));
        ui.label(txt(text).size(13.).color(INK));
    });
}
fn eintrag(ui: &mut Ui, lauf: &Agentenlauf, e: &Eintrag, mehrere: bool, aktion: &mut Option<Aktion>) {
    let s = &e.aufgabe.schluessel;
    if e.aufgabe.ziel.is_none() && matches!(e.aufgabe.rolle.as_str(),"ausbau"|"technik"|"koordination"|"plaene") && s!="plaene/ausfuehrung" && ui.link("Zur Stelle").clicked(){
        *aktion=Some(Aktion::Befund(s.clone()));
    }
    let Some(v) = e.vorschlag() else {
        ui.label(bold(&e.aufgabe.was, 14.));
        let farbe = if e.frage().is_some() { WARNUNG } else { SUB };
        ui.add(Label::new(txt(lagetext(&lauf.liste, e)).size(13.).color(farbe)).wrap());
        if let Some(t) = e.anlass.as_ref().filter(|_| e.offen()) {
            ui.add(Label::new(txt(t).size(13.)).wrap());
        }
        ui.horizontal(|ui| {
            zeigen(ui, &e.aufgabe, aktion);
            if e.frage().is_some() {
                if button(ui, 150., "Erneut vorbereiten", false).clicked() {
                    *aktion = Some(Aktion::Erneut(s.clone()));
                }
                if button(ui, 100., "Ablehnen", false).clicked() {
                    *aktion = Some(Aktion::Ablehnen(vec![s.clone()]));
                }
            }
        });
        return;
    };
    ui.label(bold(&v.titel, 14.));
    let plansatz = e.aufgabe.rolle == "plaene";
    if plansatz {
        ui.push_id(s, |ui| super::bilder::zeigen(ui, &v.bilder));
    }
    for s in &v.schritte {
        if let super::Schritt::Trasse(t)=s { t.zeigen(ui); }
    }
    for z in &v.zeilen {
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(&z.titel).size(13.).color(INK));
            match (&z.vorher, &z.nachher) {
                (Some(a), Some(b)) => {
                    ui.label(txt(format!("{a}  →")).size(13.));
                    ui.label(bold(b, 13.));
                }
                (a, b) => {
                    for t in a.iter().chain(b) {
                        ui.label(txt(t).size(13.));
                    }
                }
            }
        });
    }
    absatz(ui, "Grund", &v.grund);
    for b in &v.belege {
        match b {
            Beleg::Quelle(t) => absatz(ui, "Quelle", t),
            Beleg::Annahme(t) => absatz(ui, "Annahme", t),
            Beleg::Wirkung(w) => {
                if ui.link(&w.text).clicked(){*aktion=Some(Aktion::Wirkung(w.clone()));}
            }
        }
    }
    for f in &v.fragen {
        absatz(ui, "Vor der Übernahme klären", f);
    }
    if let Some(t) = &e.anlass {
        ui.add(Label::new(txt(t).size(13.)).wrap());
    }
    ui.horizontal_wrapped(|ui| {
        // In einer Gruppe mit einem Vorschlag steht „Übernehmen“ schon oben.
        if mehrere && button(ui, 150., "Nur diesen", false).on_hover_text("Nur diesen Vorschlag übernehmen").clicked() {
            *aktion = Some(Aktion::Uebernehmen(vec![s.clone()]));
        }
        zeigen(ui, &e.aufgabe, aktion);
        if v.aendern.is_some() && button(ui, 90., "Ändern", false).clicked() {
            *aktion = Some(Aktion::Aendern(s.clone()));
        }
        if button(ui, 100., "Ablehnen", false).clicked() {
            *aktion = Some(Aktion::Ablehnen(vec![s.clone()]));
        }
    });
    // Bei niedrigen Bildschirmen bleiben Rückfragen und Einzelaktionen vor dem Detail sichtbar.
    if !plansatz {
        ui.push_id(s, |ui| super::bilder::zeigen(ui, &v.bilder));
    }
}
