//! Bereich „Offenliste“. Links Blätter und Rollen mit ihrem Anteil, rechts die
//! Einträge in der Reihenfolge der Bearbeitung. Die Ansicht ändert nichts am
//! Projekt, sie führt nur zur Stelle.
use super::{Anteil, Eintrag, Liste, Rolle, Ziel};
use crate::app::{bold, txt, Plan, EDGE, GUT, INK, RED, SUB, WARNUNG};
use crate::kollision::fenster::{knopf, spalte};
use crate::planbuch::blattangaben;
use eframe::egui::*;

const ID: &str = "offenliste";
/// Höhe einer Zeile. Gleich hohe Zeilen halten auch lange Listen flüssig.
const ZEILE: f32 = 52.;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Auswahl {
    /// Nummer des Blatts, sonst alle.
    pub blatt: Option<String>,
    pub rolle: Option<Rolle>,
    /// Nur was ein Mensch entscheiden muss.
    pub entscheidung: bool,
}
impl Auswahl {
    pub fn passt(&self, e: &Eintrag) -> bool {
        self.blatt.as_ref().is_none_or(|b| e.sperrt_blatt.contains(b) || e.ziel == Ziel::Blatt(b.clone()))
            && self.rolle.is_none_or(|r| r == e.rolle)
            && (!self.entscheidung || e.entscheidung.is_some())
    }
}

enum Tat {
    Zeigen(Eintrag),
    Schliessen,
}

/// Führt ein Knopf von diesem Eintrag weiter?
fn springt(e: &Eintrag) -> bool {
    e.ziel != Ziel::Projekt || e.schluessel.starts_with("projekt/")
}

impl Plan {
    pub(crate) fn offenliste_fach(&mut self,rolle:Option<Rolle>,entscheidung:bool){
        self.offenliste.auswahl=Auswahl{rolle,entscheidung,blatt:None};
        self.offenliste_oeffnen();
    }
    pub(crate) fn offenliste_oeffnen(&mut self) {
        self.offenliste.open = true;
    }
    /// Öffnet die Stelle eines Eintrags im Plan oder im Planbuch.
    pub(crate) fn offenliste_zeigen(&mut self, e: &Eintrag) -> Result<(), String> {
        if self.proposal.is_some() || self.job.is_some() {
            return Err("Bitte zuerst den offenen Vorschlag abschließen.".into());
        }
        if let Some(key)=e.schluessel.strip_prefix("kollision/").filter(|_|e.pruefbar) {
            self.kollision_oeffnen(Some(key.into()));
            self.offenliste.open=false;
            return Ok(());
        }
        if let Some(id)=e.schluessel.strip_prefix("durchbruch/").and_then(|s|s.parse().ok()){
            self.kollision_oeffnen(None);
            self.kollision.durchbruch.zeigen(id);
            self.offenliste.open=false;
            return Ok(());
        }
        if e.schluessel.starts_with("aussenleitung/") {
            use crate::aussenleitungen::{Einstieg,Teil};
            let teil=e.schluessel.split('/').nth(1).and_then(|t|Teil::try_from(t.to_owned()).ok());
            self.aussenleitungen_oeffnen(teil.map_or(Einstieg::Uebersicht,Einstieg::Teil));
            self.offenliste.open=false;
            return Ok(());
        }
        match &e.ziel {
            Ziel::Bauteil { ebene, id } => self.befund_zeigen(&blattangaben::Ziel::Bauteil { ebene: *ebene, id: *id })?,
            Ziel::Raum { ebene, schluessel } => {
                self.befund_zeigen(&blattangaben::Ziel::Raum { ebene: *ebene, schluessel: schluessel.clone() })?
            }
            Ziel::Stelle { ebene, .. } => {
                if *ebene >= self.book.house.as_ref().map_or(1, |h| h.levels.len()) {
                    return Err("Dieses Geschoss gibt es im heutigen Modell nicht mehr.".into());
                }
                if self.book.house.is_some() && !self.switch_floor(*ebene) {
                    return Err("Bitte zuerst die laufende Bearbeitung im Grundriss abschließen.".into());
                }
                self.perspective = false;
                self.fit = true;
                self.note(e.was.clone(), false);
            }
            // Ein fehlendes Blatt legt das Planbuch an.
            Ziel::Blatt(nr) if self.book.sheets.hat(nr) => self.blatt_oeffnen(nr)?,
            Ziel::Blatt(_) | Ziel::Projekt => self.open_sheets(),
        }
        self.offenliste.open = false;
        Ok(())
    }
    pub(crate) fn offenliste_ui(&mut self, c: &Context) {
        if !self.offenliste.open {
            return;
        }
        let id = Id::new(ID);
        let flaeche = vec2(crate::bereich::breite(c, 600.), crate::bereich::hoehe(c, id, 110., 300.));
        let revision = self.modellrevision();
        let mut o = std::mem::take(&mut self.offenliste);
        let mut auswahl = std::mem::take(&mut o.auswahl);
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(flaeche.x);
            inhalt(ui, c, flaeche, &o, revision, &mut auswahl)
        });
        o.auswahl = auswahl;
        self.offenliste = o;
        match antwort.inner {
            Some(Tat::Zeigen(e)) => {
                if let Err(f) = self.offenliste_zeigen(&e) {
                    self.note(f, true);
                }
            }
            Some(Tat::Schliessen) => self.offenliste.open = false,
            None if antwort.should_close() => self.offenliste.open = false,
            None => {}
        }
    }
}

fn prozent(a: Anteil) -> String {
    a.prozent().map_or_else(|| "–".into(), |p| format!("{p} %"))
}

fn inhalt(ui: &mut Ui, c: &Context, flaeche: Vec2, o: &super::Offenliste, revision: [u64; 2], wahl: &mut Auswahl) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Offenliste"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
        });
    });
    let Some(l) = o.letzte() else {
        match o.fehler() {
            Some(f) => ui.label(bold(f, 14.).color(RED)),
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(txt("Die Liste entsteht im Hintergrund.").size(14.));
                })
                .response
            }
        };
        return tat;
    };
    ui.horizontal_wrapped(|ui| {
        let g = l.stand.gesamt;
        if g.noetig > 0 {
            ui.label(bold(format!("{} bis zum Werkplan · {} von {} Angaben erledigt", prozent(g), g.erledigt, g.noetig), 14.));
        }
        if let Some(f) = o.fehler() {
            ui.label(txt(format!("{f} Sie zeigt den vorigen Stand.")).size(13.).color(RED));
        } else if o.liste(revision).is_none() {
            ui.spinner();
            let t = if l.vorlaeufig { "Die Blätter werden noch geprüft." } else { "Die Liste wird nach der Änderung neu berechnet." };
            ui.label(txt(t).size(13.));
        }
    });
    // Ein gelöschtes oder umbenanntes Blatt darf die Liste nicht leeren.
    if wahl.blatt.as_ref().is_some_and(|b| !l.blaetter.iter().any(|x| x.nr == *b)) {
        wahl.blatt = None;
    }
    let schmal = flaeche.x < 820.;
    let links = if schmal { flaeche.x } else { 300. };
    let hoehe = (ui.available_height()).min(flaeche.y).max(240.);
    if schmal {
        spalte(ui, "offen-filter", vec2(links, 190.), |ui| filter(ui, l, wahl));
        ui.separator();
        eintraege(ui, vec2(flaeche.x, hoehe), l, wahl, &mut tat);
    } else {
        ui.horizontal_top(|ui| {
            spalte(ui, "offen-filter", vec2(links, hoehe), |ui| filter(ui, l, wahl));
            ui.separator();
            eintraege(ui, vec2((flaeche.x - links - 24.).max(280.), hoehe), l, wahl, &mut tat);
        });
    }
    tat
}

/// Eine Zeile mit Name links und Anteil rechts.
fn wahlzeile(ui: &mut Ui, an: bool, name: &str, anteil: String) -> bool {
    let breite = ui.available_width();
    let (r, antwort) = ui.allocate_exact_size(vec2(breite, 36.), Sense::click());
    let stil = ui.style().interact_selectable(&antwort, an);
    if an || antwort.hovered() || antwort.has_focus() {
        ui.painter().rect_filled(r, 9, stil.weak_bg_fill);
    }
    let rechts = ui.painter().text(r.right_center() - vec2(10., 0.), Align2::RIGHT_CENTER, &anteil, FontId::proportional(13.), INK);
    let platz = (rechts.left() - r.left() - 20.).max(20.);
    let text = WidgetText::from(txt(name).size(14.).color(INK)).into_galley(ui, Some(TextWrapMode::Truncate), platz, TextStyle::Body);
    ui.painter().galley(pos2(r.left() + 10., r.center().y - text.size().y / 2.), text, INK);
    antwort.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, an, format!("{name}, {anteil}")));
    antwort.on_hover_text(name).clicked()
}

fn filter(ui: &mut Ui, l: &Liste, wahl: &mut Auswahl) {
    ui.spacing_mut().item_spacing.y = 2.;
    ui.checkbox(&mut wahl.entscheidung, "Nur Entscheidungen durch Menschen");
    ui.add_space(6.);
    ui.label(bold("Rolle", 14.));
    if wahlzeile(ui, wahl.rolle.is_none(), "Alle Rollen", prozent(l.stand.gesamt)) {
        wahl.rolle = None;
    }
    for r in Rolle::ALLE {
        let Some(a) = l.stand.je_rolle.get(&r) else { continue };
        if wahlzeile(ui, wahl.rolle == Some(r), r.titel(), prozent(*a)) {
            wahl.rolle = Some(r);
        }
    }
    ui.add_space(10.);
    ui.label(bold("Blatt", 14.));
    if wahlzeile(ui, wahl.blatt.is_none(), "Alle Blätter", String::new()) {
        wahl.blatt = None;
    }
    for b in &l.blaetter {
        let name = if b.angelegt { format!("{} · {}", b.nr, b.name) } else { format!("{} (noch nicht angelegt)", b.name) };
        let anteil = l.stand.je_blatt.get(&b.nr).copied().unwrap_or_default();
        if wahlzeile(ui, wahl.blatt.as_ref() == Some(&b.nr), &name, prozent(anteil)) {
            wahl.blatt = Some(b.nr.clone());
        }
    }
}

/// Zweite Zeile eines Eintrags: Rolle und was ihn aufhält.
fn zusatz(e: &Eintrag) -> String {
    let mut t = vec![e.rolle.titel().to_owned()];
    if let Some(x) = e.entscheidung {
        t.push(format!("Entscheidung durch Menschen: {}", x.titel()));
    }
    if !e.pruefbar {
        t.push("nicht prüfbar".into());
    }
    match e.abhaengig_von.len() {
        0 => {}
        1 => t.push("wartet auf 1 Angabe".into()),
        n => t.push(format!("wartet auf {n} Angaben")),
    }
    match &e.sperrt_blatt[..] {
        [] => {}
        [b] => t.push(format!("für Blatt {b}")),
        b => t.push(format!("für {} Blätter", b.len())),
    }
    t.join(" · ")
}

fn eintraege(ui: &mut Ui, groesse: Vec2, l: &Liste, wahl: &Auswahl, tat: &mut Option<Tat>) {
    let zeilen: Vec<&Eintrag> = l.eintraege.iter().filter(|e| wahl.passt(e)).collect();
    ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
        ui.set_width(groesse.x);
        if zeilen.is_empty() {
            let (t, farbe) = if l.stand.gesamt.noetig == 0 {
                ("Noch keine Angaben nötig. Zeichne die ersten Wände, dann entsteht die Liste.", SUB)
            } else if *wahl == Auswahl::default() {
                ("Alles erledigt.", GUT)
            } else {
                ("In dieser Auswahl ist nichts offen.", GUT)
            };
            ui.label(txt(t).size(14.).color(farbe));
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.;
        let bild = ScrollArea::vertical().id_salt((ID, "eintraege")).max_height(groesse.y).auto_shrink([false, false]);
        bild.show_rows(ui, ZEILE, zeilen.len(), |ui, von_bis| {
            for e in &zeilen[von_bis] {
                if zeile(ui, e) {
                    *tat = Some(Tat::Zeigen((*e).clone()));
                }
            }
        });
    });
}

fn zeile(ui: &mut Ui, e: &Eintrag) -> bool {
    let (r, antwort) = ui.allocate_exact_size(vec2(ui.available_width(), ZEILE), Sense::hover());
    let mut geklickt = false;
    let mut rechts = r.right() - 8.;
    if springt(e) {
        let k = Rect::from_min_size(pos2(r.right() - 88., r.center().y - 18.), vec2(80., 36.));
        geklickt = ui.put(k, knopf("Zeigen", false)).on_hover_text("Zur Stelle im Plan oder im Planbuch").clicked();
        rechts = k.left() - 10.;
    }
    let platz = (rechts - r.left() - 8.).max(40.);
    let farbe = if e.entscheidung.is_some() || !e.pruefbar { WARNUNG } else { SUB };
    for (text, groesse, farbe, y) in [(e.was.clone(), 14., INK, 7.), (zusatz(e), 12.5, farbe, 28.)] {
        let g = WidgetText::from(txt(text).size(groesse)).into_galley(ui, Some(TextWrapMode::Truncate), platz, TextStyle::Body);
        ui.painter().galley_with_override_text_color(pos2(r.left() + 8., r.top() + y), g, farbe);
    }
    ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1_f32, EDGE));
    antwort.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("{}. {}", e.was, zusatz(e))));
    antwort.on_hover_text(format!("{}\n{}", e.was, zusatz(e)));
    geklickt
}
