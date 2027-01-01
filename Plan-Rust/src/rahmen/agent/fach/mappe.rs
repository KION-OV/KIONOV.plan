//! Gemeinsame Entscheidung über offene Aufträge des Gesprächs.
use super::*;
use crate::agentenlauf::folge;
use std::collections::BTreeSet;

type Marke = ([u64; 2], u64, bool, usize);
fn marke(p: &Plan) -> Marke {
    (
        p.modellrevision(),
        crate::richtpreise::bestand::fassung(),
        p.linked,
        p.book.index(),
    )
}

#[derive(Default)]
pub(super) struct Fachmappe {
    sichtbar: bool,
    auswahl: BTreeSet<u64>,
    plaene: bool,
    lauf: Option<folge::Lauf>,
    ergebnis: Option<R<folge::Ergebnis>>,
    stand: Option<Marke>,
}
impl Fachmappe {
    pub(super) fn entfernen(&mut self, nr: u64) {
        if self.auswahl.remove(&nr) {
            self.leeren();
        }
    }
    fn leeren(&mut self) {
        self.lauf = None;
        self.ergebnis = None;
        self.stand = None;
    }
}

impl Fachzustand {
    pub(super) fn alle(&self) -> impl Iterator<Item = &Offen> {
        self.weitere.iter().chain(self.offen.iter())
    }
    pub(crate) fn hat_karten(&self) -> bool {
        self.offen.is_some()
    }
    pub(super) fn finden(&self, nr: u64) -> Option<&Offen> {
        self.alle().find(|o| o.nr == nr)
    }
    pub(in crate::rahmen::agent) fn aktivieren(&mut self, nr: u64) -> bool {
        if self.offen.as_ref().is_some_and(|o| o.nr == nr) {
            return true;
        }
        if self.arbeitet() {
            return false;
        }
        let Some(i) = self.weitere.iter().position(|o| o.nr == nr) else {
            return false;
        };
        let o = self.weitere.remove(i);
        if let Some(alt) = self.offen.replace(o) {
            self.weitere.push(alt);
        }
        true
    }
}
impl Plan {
    fn fachgruppe(&self) -> R<Vec<folge::Auftrag>> {
        let z = &self.rahmen.agent.fach;
        z.mappe
            .auswahl
            .iter()
            .map(|nr| {
                let o = z.finden(*nr).ok_or("Fachkarte fehlt.")?;
                if !folge::gemeinsam(o.fach) || Stand::neu(self, o.fach)? != o.stand {
                    return Err(format!("{} bitte auf der Karte neu prüfen.", o.fach.titel));
                }
                if o.gewaehlt.contains(&false) {
                    let s = sammlung(o.fach).ok_or("Auswahl nicht verfügbar.")?;
                    let json = (s.auswahl)(&o.json, &o.gewaehlt)?;
                    let erwartet = (o.fach.vorschau)(self, &json)?;
                    Ok(folge::Auftrag {
                        fach: o.fach,
                        json,
                        erwartet,
                    })
                } else {
                    Ok(folge::Auftrag {
                        fach: o.fach,
                        json: o.json.clone(),
                        erwartet: o.vorschau.clone(),
                    })
                }
            })
            .collect()
    }
    pub(super) fn fachfolge_start(&mut self, vor: u64, plaene: bool) {
        let z = &mut self.rahmen.agent.fach;
        z.mappe.auswahl = (vor + 1..=z.zaehler).collect();
        z.mappe.plaene = plaene;
        self.fach_prueflauf();
        self.fachmappe_oeffnen(None);
    }
    pub(super) fn fachgruppe_erneut(&mut self) -> R<()> {
        let z = &self.rahmen.agent.fach;
        let mut aktuell = Vec::new();
        for nr in &z.mappe.auswahl {
            let o = z.finden(*nr).ok_or("Karte fehlt.")?;
            let stand = Stand::neu(self, o.fach)?;
            if !o.stand.gleicher_bezug(&stand)
                || !folge::gemeinsam(o.fach)
                || (o.fach.vorschau)(self, &o.json)? != o.vorschau
            {
                return Err(format!("{} hat sich geändert. Bitte einzeln prüfen.", o.fach.titel));
            }
            aktuell.push((*nr, stand));
        }
        let z = &mut self.rahmen.agent.fach;
        for (nr, stand) in aktuell {
            if let Some(o) = z.offen.iter_mut().chain(&mut z.weitere).find(|o| o.nr == nr) {
                o.stand = stand;
            }
        }
        self.fach_prueflauf();
        Ok(())
    }
    fn fach_prueflauf(&mut self) {
        let stand = marke(self);
        let z = &mut self.rahmen.agent.fach;
        z.mappe.leeren();
        if z.mappe.auswahl.is_empty() {
            return;
        }
        z.mappe.stand = Some(stand);
        let (ctx, plaene) = (z.ctx.clone(), z.mappe.plaene);
        let r = self
            .fachgruppe()
            .and_then(|gruppe| folge::Lauf::starten(self, ctx, gruppe, plaene));
        let m = &mut self.rahmen.agent.fach.mappe;
        match r {
            Ok(l) => m.lauf = Some(l),
            Err(e) => m.ergebnis = Some(Err(e)),
        }
    }
    pub(super) fn fach_bild_start(&mut self, nr: u64) {
        let z = &mut self.rahmen.agent.fach;
        if !z.finden(nr).is_some_and(|o| folge::gemeinsam(o.fach)) {
            return;
        }
        if !z.mappe.auswahl.contains(&nr) {
            z.mappe.auswahl = BTreeSet::from([nr]);
            z.mappe.plaene = false;
        }
        self.fach_prueflauf();
    }
    pub(super) fn fach_bild_abholen(&mut self) {
        let m = &self.rahmen.agent.fach.mappe;
        if m.stand.is_some_and(|s| s != marke(self)) {
            self.fach_prueflauf();
            return;
        }
        let m = &mut self.rahmen.agent.fach.mappe;
        if let Some(r) = m.lauf.as_ref().and_then(folge::Lauf::holen) {
            m.lauf = None;
            m.ergebnis = Some(r);
        }
    }
    pub(super) fn fach_bild_karte(&self, ui: &mut Ui, nr: u64, aktuell: bool, wahl: &mut Option<Wahl>) {
        let z = &self.rahmen.agent.fach;
        if !aktuell || !z.finden(nr).is_some_and(|o| folge::gemeinsam(o.fach)) {
            return;
        }
        let m = &z.mappe;
        if m.auswahl.len() == 1 && m.auswahl.contains(&nr) && m.stand == Some(marke(self)) {
            match &m.ergebnis {
                None => {
                    ui.spinner();
                }
                Some(Ok(v)) => {
                    ui.collapsing("Vergleich am Modell", |ui| v.folge.zeigen(ui));
                }
                Some(Err(e)) => {
                    ui.small(e);
                }
            }
        }
        if ui.link("Vorschlagsmappe · Folgen und Pläne").clicked() {
            *wahl = Some(Wahl::Fachmappe(nr));
        }
    }
    /// Folgefragen lesen die vorhandenen, geprüften Karten. Die Formulierung
    /// kann nur die Vorschau öffnen, nie eine Änderung bestätigen.
    pub(in crate::rahmen::agent) fn fachfolgen_frage(&mut self, text: &str, modell: bool) -> Option<String> {
        let t = text.to_lowercase();
        let hat = |teile: &[&str]| teile.iter().any(|x| t.contains(x));
        let z = &self.rahmen.agent.fach;
        if !z.hat_karten() || self.agentenlauf.fenster.aktiv || hat(&["fenster", "window", "finestre"]) {
            return None;
        }
        let plaene = hat(&["pläne", "plaene", "disegni", "plans", "drawings"])
            && hat(&["bereit", "nachführ", "aktualisier", "prepar", "update"]);
        let bezug = hat(&[
            "beide",
            "zusammen",
            "gemeinsam",
            "dafür",
            "dadurch",
            "betroffen",
            "daraus",
            "dazu",
            "vorschlag",
            "vorschläge",
            "cosa cambia",
            "what changes",
            "together",
            "insieme",
        ]);
        if !modell
            && !(bezug
                && (plaene
                    || hat(&[
                        "folgen",
                        "ändert sich",
                        "auswirkung",
                        "cosa cambia",
                        "what changes",
                        "konsequenz",
                    ])))
        {
            return None;
        }
        let mut ids = z
            .alle()
            .filter(|o| folge::gemeinsam(o.fach))
            .map(|o| o.nr)
            .collect::<BTreeSet<_>>();
        let mut antwort = "Die Mappe zeigt die Folgen am vorgeschlagenen Modell. Im Projekt bleibt alles unverändert.";
        if ids.is_empty() {
            return Some(
                "Diese Aufträge benötigen eine eigene Prüfung. Die Fachkarten zeigen die Werte und offenen Angaben."
                    .into(),
            );
        }
        let zusammen = hat(&[
            "beide",
            "zusammen",
            "gemeinsam",
            "alle vorschläge",
            "together",
            "insieme",
        ]);
        if !zusammen && !z.mappe.auswahl.is_empty() && z.mappe.auswahl.is_subset(&ids) {
            ids = z.mappe.auswahl.clone();
        } else if ids.len() > 1 && (!zusammen || hat(&["beide"]) && ids.len() != 2) {
            ids.clear();
            antwort = "Welche Vorschläge gehören zusammen? Wähle sie in der Mappe aus.";
        }
        let m = &mut self.rahmen.agent.fach.mappe;
        let mit_plan = plaene && !modell && !super::super::gespraech::nur_zeigen(text);
        if m.auswahl != ids || mit_plan && !m.plaene {
            m.auswahl = ids;
            m.plaene = mit_plan;
            self.fach_prueflauf();
        }
        self.fachmappe_oeffnen(None);
        Some(antwort.into())
    }
    pub(crate) fn fachmappe_oeffnen(&mut self, nr: Option<u64>) {
        if let Some(n) = nr {
            if !self.rahmen.agent.fach.mappe.auswahl.contains(&n) {
                self.fach_bild_start(n);
            }
        }
        self.rahmen.agent.fach.mappe.sichtbar = true;
        self.agentenlauf.offen = true;
    }
    pub(super) fn fachgruppe_entscheiden(&mut self, annehmen: bool) -> R<()> {
        let z = &self.rahmen.agent.fach;
        if z.arbeitet() || z.mappe.auswahl.is_empty() {
            return Err("Zurzeit ist keine Entscheidung möglich.".into());
        }
        let ids = z.mappe.auswahl.clone();
        let mut stand = None;
        if annehmen {
            if z.mappe.stand != Some(marke(self)) {
                return Err("Bitte die Folge neu prüfen.".into());
            }
            let gruppe = self.fachgruppe()?;
            let r = self
                .rahmen
                .agent
                .fach
                .mappe
                .ergebnis
                .take()
                .ok_or("Die Vorschau fehlt.")??;
            if let Err(e) = r.annehmen(self) {
                self.fach_prueflauf();
                return Err(e);
            }
            stand = self.back.last().map(|s| s.revisions);
            for (nr, o) in ids.iter().zip(gruppe) {
                let a = &mut self.rahmen.agent;
                if let Some(x) = a.fach.finden(*nr).filter(|x| x.gewaehlt.contains(&false)).cloned() {
                    a.fach_kuerzen(&x, &o.erwartet);
                }
            }
        }
        let a = &mut self.rahmen.agent;
        for nr in ids {
            if a.fach.aktivieren(nr) {
                a.fach_schliessen(
                    if annehmen {
                        Zustand::Angenommen
                    } else {
                        Zustand::Abgelehnt
                    },
                    stand,
                );
            }
        }
        a.sagen(
            Rolle::Agent,
            if annehmen {
                "Auswahl übernommen. Strg+Z nimmt die Gruppe gemeinsam zurück."
            } else {
                "Auswahl verworfen."
            },
        );
        a.fach.mappe.plaene = false;
        self.agent_abgleichen();
        Ok(())
    }
    pub(crate) fn fachmappe_ui(&mut self, c: &Context) -> bool {
        if !self.rahmen.agent.fach.mappe.sichtbar {
            return false;
        }
        let id = Id::new("Vorschlagsmappe");
        let mut zu = false;
        let mut zurueck = false;
        let mut entscheidung = None;
        let mut heizung = None;
        let mut pruefen = false;
        let mut sprung = None;
        let mut neu = None;
        let modal = crate::bereich::show(c, id, |ui| {
            let breite = crate::bereich::arbeitsbreite(c, 420.);
            let fenster = self.fenster_planfolge().is_some();
            let geteilt = breite >= 980. && (fenster || !self.rahmen.agent.fach.mappe.auswahl.is_empty());
            let w = if geteilt {
                breite
            } else {
                crate::bereich::breite(c, 420.)
            };
            ui.set_width(w);
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::bereich::titel(c, "Vorschlagsmappe · Gespräch"));
                zurueck = ui.button("Hintergrundaufträge").clicked();
                zu = ui.button("Schließen").clicked();
            });
            ui.separator();
            let h = crate::bereich::hoehe(c, id, 90., 240.);
            let links = if geteilt { (w * 0.42).clamp(420., 760.) } else { w };
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(eframe::egui::vec2(links, h), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(links);
                    ui.set_min_height(h);
                    eframe::egui::ScrollArea::vertical()
                        .id_salt("Aufträge")
                        .max_height(h)
                        .show(ui, |ui| {
                            ui.set_width((links - 20.).max(260.));
                            if let Some(t) = self.fenster_panel(ui) {
                                self.rahmen.agent.sagen(Rolle::Agent, t);
                            }
                            let z = &self.rahmen.agent.fach;
                            let m = &z.mappe;
                            let mut ids = m.auswahl.clone();
                            let mut plaene = m.plaene;
                            let mut alle = z.alle().collect::<Vec<_>>();
                            alle.sort_by_key(|o| o.nr);
                            for o in alle {
                                ui.separator();
                                if !folge::gemeinsam(o.fach) {
                                    ui.label(format!(
                                        "{} · getrennte Entscheidung über die Fachkarte im Gespräch",
                                        o.fach.titel
                                    ));
                                    continue;
                                }
                                let mut an = ids.contains(&o.nr);
                                let aktuell = Stand::neu(self, o.fach).is_ok_and(|s| s == o.stand);
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .checkbox(&mut an, format!("{} · {}", o.fach.titel, o.auftrag))
                                        .changed()
                                    {
                                        if an {
                                            ids.insert(o.nr);
                                        } else {
                                            ids.remove(&o.nr);
                                        }
                                    }
                                    if !aktuell && !z.arbeitet() && ui.button("Neu prüfen").clicked() {
                                        neu = Some(o.nr);
                                    }
                                });
                            }
                            if !ids.is_empty() {
                                ui.checkbox(&mut plaene, "Betroffene Pläne vorbereiten");
                                let gleich = ids == m.auswahl && plaene == m.plaene && m.stand == Some(marke(self));
                                let mut bereit = false;
                                match m.ergebnis.as_ref().filter(|_| gleich) {
                                    None => {
                                        ui.spinner();
                                        ui.label("Ich prüfe die Folge am Modell.");
                                    }
                                    Some(Err(e)) => {
                                        ui.colored_label(crate::app::RED, e);
                                        if !z.arbeitet() && ui.button("Auswahl auf aktuellem Stand prüfen").clicked() {
                                            pruefen = true;
                                        }
                                    }
                                    Some(Ok(r)) => {
                                        bereit = r.folge.bereit();
                                        r.werte(ui);
                                        if let Some(nr) = r.heizflaeche() {
                                            if ui.link(format!("{nr} · Fußbodenheizung prüfen")).clicked() {
                                                heizung = Some(Some(nr));
                                            }
                                        }
                                        for (text, nr) in &r.technik {
                                            if ui.link(text).clicked() {
                                                heizung = Some(nr.clone());
                                            }
                                        }
                                        ui.separator();
                                        if geteilt && !fenster {
                                            ui.label(&r.folge.befund);
                                        } else {
                                            r.folge.zeigen(ui);
                                        }
                                        if ui.link(&r.kosten).clicked() {
                                            sprung = Some(None);
                                        }
                                        for w in &r.wirkung {
                                            if ui.link(&w.text).clicked() {
                                                sprung = Some(Some(w.clone()));
                                            }
                                        }
                                    }
                                }
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .add_enabled(bereit && !z.arbeitet(), Button::new("Auswahl zusammen annehmen"))
                                        .clicked()
                                    {
                                        entscheidung = Some(true);
                                    }
                                    if ui
                                        .add_enabled(!z.arbeitet(), Button::new("Auswahl verwerfen"))
                                        .clicked()
                                    {
                                        entscheidung = Some(false);
                                    }
                                });
                            }
                            if ids != m.auswahl || plaene != m.plaene || (!ids.is_empty() && m.stand.is_none()) {
                                let m = &mut self.rahmen.agent.fach.mappe;
                                (m.auswahl, m.plaene) = (ids, plaene);
                                self.fach_prueflauf();
                            }
                        });
                });
                if geteilt {
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_width((w - links - 36.).max(240.));
                        let m = &self.rahmen.agent.fach.mappe;
                        if let Some(f) = self.fenster_planfolge() {
                            f.gross(ui, h);
                        } else if m.stand == Some(marke(self)) {
                            if let Some(Ok(r)) = &m.ergebnis {
                                r.folge.gross(ui, h);
                            }
                        }
                    });
                }
            });
        });
        if let Some(nr) = heizung {
            zu = true;
            if let Some(nr) = nr {
                self.heizflaeche_zeigen(&nr);
            } else {
                self.run_entry_action(crate::einstieg::Action::Fussbodenheizung);
            }
        } else if pruefen {
            if let Err(e) = self.fachgruppe_erneut() {
                self.note(e, true);
            }
        } else if let Some(nr) = neu {
            if self.rahmen.agent.fach.aktivieren(nr) {
                if let Err(e) = self.fach_erneut() {
                    self.note(e, true);
                }
            }
        } else if let Some(an) = entscheidung {
            match self.fachgruppe_entscheiden(an) {
                Ok(()) => zu = true,
                Err(e) => self.note(e, true),
            }
        } else if let Some(w) = sprung {
            zu = true;
            if let Some(w) = w {
                w.zeigen(self);
            } else {
                self.run_entry_action(crate::einstieg::Action::Costs);
            }
        }
        if zu || zurueck || modal.should_close() {
            self.agentenlauf.offen = zurueck;
            self.rahmen.agent.fach.mappe.sichtbar = false;
        }
        true
    }
}

// Derselbe Programmeinstieg wie beim Einfügen fertiger Fachaufträge.
impl Plan {
    pub(super) fn buerobeispiel(&mut self) -> R<crate::kern::Pt> {
        use crate::{detail::Book, kern::Pt, raumdaten::RoomBook};
        let d = crate::beispiel::haus();
        let mut b = Book {
            house: Some(crate::gebaeude::House::new(&d).unwrap()),
            ..Default::default()
        };
        let punkt = Pt::new(5., 1.6);
        b.rooms = RoomBook::from_labels(&d, &b, &[(punkt, "Büro".into()), (Pt::new(6.2, 1.6), "Büro".into())])?;
        self.load_project(d, b, "Büroumbau");
        self.agent_abgleichen();
        self.entry.open = false;
        self.ng.auto = false;
        self.agent_oeffnen();
        Ok(punkt)
    }
    pub(crate) fn raumfolge_probe(&mut self, c: &Context) -> R<()> {
        use crate::ausbau::{Auftrag, Ort};
        use serde_json::json;
        let punkt = self.buerobeispiel()?;
        let ausbau = &crate::ausbau::FACHAUFTRAG;
        let raum = &crate::raumdaten::FACHAUFTRAG;
        let boden = Auftrag::Anlegen {
            ebene: 0,
            typ: "FB-01".into(),
            ort: Ort::Raum { punkt },
            waende: vec![],
        };
        self.fach_waehlen(Some(ausbau));
        self.prompt=json!({"fachauftrag":ausbau.name,"anlass":"Bodenaufbau FB-01 im linken Büro","unsicherheiten":[],"auftrag":boden}).to_string();
        self.agent_senden(c);
        let id = self.rahmen.agent.fach.offen.as_ref().ok_or("Bodenvorschlag fehlt.")?.nr;
        self.fach_waehlen(Some(raum));
        self.prompt = json!({"fachauftrag":raum.name,"frage":"Welcher Raum soll umbenannt werden?"}).to_string();
        self.agent_senden(c);
        let umbenennen =
            json!({"auftrag":"benennen","raeume":[{"geschoss":0,"raum":{"punkt":punkt},"name":"Besprechung"}]});
        self.fach_auskunft(c, raum, "Nur anzeigen", &umbenennen.to_string());
        assert_eq!(self.rahmen.agent.fach.offen.as_ref().unwrap().nr, id);
        self.prompt=json!({"fachauftrag":raum.name,"anlass":"Linkes Büro in Besprechung umbenennen","unsicherheiten":[],"auftrag":umbenennen}).to_string();
        self.agent_senden(c);
        self.fach_waehlen(None);
        let z = &mut self.rahmen.agent.fach;
        assert_eq!(z.alle().count(), 2);
        self.prompt = "Prüfe beide Vorschläge zusammen und bereite die betroffenen Pläne vor.".into();
        self.agent_senden(c);
        let m = &self.rahmen.agent.fach.mappe;
        assert!(m.sichtbar && m.auswahl.len() == 2 && m.plaene);
        Ok(())
    }
    pub(super) fn heizflaeche_zeigen(&mut self, nr: &str) {
        if self.fussbodenheizung.pending() {
            self.note("Bitte zuerst die offene Eingabe der Fußbodenheizung abschließen.", true);
            return;
        }
        crate::werkbereich::bearbeiten::<crate::fussbodenheizung::Bereich>(self, nr);
    }
    pub(super) fn sprachgruppe(&self) -> (usize, bool, bool) {
        let m = &self.rahmen.agent.fach.mappe;
        (m.auswahl.len(), m.plaene, m.sichtbar)
    }
    pub(super) fn sprachstand(&self) -> R<Option<&folge::Ergebnis>> {
        let m = &self.rahmen.agent.fach.mappe;
        m.ergebnis
            .as_ref()
            .map(|r| r.as_ref().map_err(Clone::clone))
            .transpose()
    }
    pub(super) fn sprachmappe_schliessen(&mut self) {
        self.rahmen.agent.fach.mappe.sichtbar = false;
        self.agentenlauf.offen = false;
    }
    pub(crate) fn raumfolge_bereit(&self) -> bool {
        self.rahmen.agent.fach.mappe.ergebnis.is_some()
    }
    pub(crate) fn raumfolge_abschluss(&mut self) -> R<()> {
        let r = self
            .rahmen
            .agent
            .fach
            .mappe
            .ergebnis
            .as_ref()
            .unwrap()
            .as_ref()
            .map_err(Clone::clone)?;
        println!("Raumbuch und Ausbau · {}", r.folge.befund);
        let vorher = (
            self.book.rooms.clone(),
            self.book.sheets.clone(),
            self.book.ausbau.clone(),
            self.revision.current(),
        );
        self.fachgruppe_entscheiden(true)?;
        assert!(self.book.rooms != vorher.0 && self.book.sheets != vorher.1 && self.book.ausbau.liste.len() == 1);
        assert!(!self.rahmen.agent.fach.hat_karten());
        self.history(false);
        assert!(
            self.book.rooms == vorher.0
                && self.book.sheets == vorher.1
                && self.book.ausbau == vorher.2
                && self.revision.current() == vorher.3
        );
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raumfolge() -> R<()> {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.konto.starten(true);
        p.raumfolge_probe(&c)?;
        let start = std::time::Instant::now();
        while !p.raumfolge_bereit() {
            p.fach_bild_abholen();
            assert!(start.elapsed().as_secs() < 120);
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        // Eine konkurrierende Blattänderung zwischen Prüfung und Schreiben
        // muss auch bereits ausgeführte Teilschritte zurückrollen.
        let r = p.rahmen.agent.fach.mappe.ergebnis.take().unwrap()?;
        let mut b = p.book.clone();
        b.meta.revision = "B".into();
        p.try_commit_all(p.doc.clone(), b, false)?;
        let alt = (p.book.clone(), p.doc.clone(), p.revision.current(), p.back.len());
        assert!(r.annehmen(&mut p).is_err());
        assert!(p.book == alt.0 && p.doc == alt.1 && p.revision.current() == alt.2 && p.back.len() == alt.3);
        assert!(p.fachgruppe_entscheiden(true).is_err());
        assert!(p.apply_step(false)?);
        p.fach_prueflauf();
        while !p.raumfolge_bereit() {
            p.fach_bild_abholen();
            assert!(start.elapsed().as_secs() < 180);
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        p.raumfolge_abschluss()?;
        p.raumfolge_probe(&c)?;
        let z = &mut p.rahmen.agent.fach;
        let id = z.weitere[0].nr;
        z.mappe.auswahl = BTreeSet::from([id]);
        p.fach_prueflauf();
        p.fachgruppe_entscheiden(false)?;
        assert_eq!(p.rahmen.agent.fach.alle().count(), 1);
        assert!(p.rahmen.agent.fach.finden(id).is_none());
        Ok(())
    }
}
