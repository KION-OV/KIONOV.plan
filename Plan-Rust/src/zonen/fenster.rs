//! Fenster „Thermische Zonen“. Jede Eingabe wird ein [`Auftrag`]. Flächen und
//! Summen folgen jeder Zeichenänderung aus dem Hintergrund.
use super::ansicht::farbe;
use super::hintergrund::{Hintergrund, Zustand};
use super::stand::{Grenzart, Stufe, Summen, Ziel, Zonenstand};
use super::uebergabe::Uebergabe;
use super::{zahl, Auftrag, Konditionierung, HINWEIS, R};
use crate::analyse::raumhuelle::Aufbau;
use crate::app::{bold, txt, Plan, Tool, INK, SUB, WARNUNG};
use crate::detail::Book;
use crate::einheiten::Raumbezug;
use crate::einstieg::Action;
use crate::heizlast::Quelle;
use crate::kern::Pt;
use crate::platte::decke::werkzeug::innen;
use eframe::egui::*;

mod liste;

/// Sitzungszustand. Nicht im Projekt gespeichert.
#[derive(Default)]
pub(crate) struct Werkzeug {
    pub(crate) fenster: bool,
    pub(super) hintergrund: Hintergrund,
    eingabe: Eingabe,
    geloest: bool,
}
impl Werkzeug {
    pub(crate) fn andocken(&self, c: &Context) -> bool {
        !self.geloest && c.available_rect().width() >= 1250. && c.available_rect().height() >= 630.
    }
    pub(super) fn hervorgehoben(&self, s: &Zonenstand, raum: usize) -> bool {
        self.fenster && s.raeume.get(raum).is_some_and(|r| self.eingabe.zeiger.as_deref() == Some(r.key.as_str()))
    }
    /// Für Fensterprobe und Bedientest.
    pub(crate) fn zeigen(&mut self, bereich: usize, zone: Option<u32>) {
        self.fenster = true;
        self.eingabe.bereich = [Bereich::Zonen, Bereich::Grenzen, Bereich::Raeume, Bereich::Offen][bereich.min(3)];
        self.eingabe.zone = zone;
    }
    pub(crate) fn stand(&self) -> Option<std::sync::Arc<Zonenstand>> {
        self.hintergrund.stand()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Bereich {
    #[default]
    Zonen,
    Grenzen,
    Raeume,
    Offen,
}
/// Zahl mit Quelle, bis sie jemand übernimmt.
#[derive(Default)]
pub(crate) struct Wertfeld {
    pub(crate) wert: String,
    titel: String,
    stand: String,
}
impl Wertfeld {
    pub(crate) fn lesen(&self) -> R<(f64, Quelle)> {
        let wert = self.wert.trim().replace(',', ".").replace('−', "-").parse().map_err(|_| "Eine Zahl eingeben.")?;
        let quelle = Quelle { titel: self.titel.trim().into(), stand: self.stand.trim().into() };
        quelle.pruefe()?;
        Ok((wert, quelle))
    }
    /// Zeile mit Zahl, Quelle und Knopf. `true` nach dem Klick.
    pub(crate) fn zeile(&mut self, ui: &mut Ui, name: &str, einheit: &str) -> bool {
        ui.horizontal(|ui| {
            ui.add_sized([96., 18.], Label::new(txt(name)));
            ui.add(TextEdit::singleline(&mut self.wert).hint_text(einheit).desired_width(52.));
            ui.add(TextEdit::singleline(&mut self.titel).hint_text("Quelle").desired_width(130.));
            ui.add(TextEdit::singleline(&mut self.stand).hint_text("Stand").desired_width(70.));
            ui.button(txt("Setzen")).on_hover_text(format!("{name} mit Quelle übernehmen")).clicked()
        })
        .inner
    }
}
#[derive(Default)]
struct Eingabe {
    liste: liste::Liste,
    rueckweg: Option<(usize, Option<u32>, Pt, f32)>,
    fehler: Option<String>,
    bereich: Bereich,
    zone: Option<u32>,
    raum: Option<String>,
    /// Zone, deren Angaben in den Feldern stehen.
    fuer: Option<u32>,
    name: String,
    konditionierung: Option<Konditionierung>,
    heiz: Wertfeld,
    kuehl: Wertfeld,
    last: Wertfeld,
    /// Raum unter dem Zeiger, im Plan hervorgehoben.
    zeiger: Option<String>,
    /// Stelle im Plan, deren Zone beim nächsten Ergebnis gewählt wird.
    wunsch: Option<(usize, Pt)>,
}

/// Was nach dem Zeichnen des Fensters geschieht.
#[derive(Default)]
struct Folge {
    pruefen: bool,
    profil: bool,
    zurueck: bool,
    auftrag: Option<Auftrag>,
    sprung: Option<Ziel>,
    fehler: Option<String>,
}

impl Plan {
    pub(crate) fn zonen_oeffnen(&mut self, punkt: Option<Pt>) {
        if punkt.is_none() {
            self.run_entry_action(Action::Plan);
        }
        self.zonen.fenster = true;
        self.zonen.eingabe.wunsch = punkt.map(|p| (self.book.index(), p));
    }
    /// Eintrag im Rechtsklickmenü eines Raums.
    pub(crate) fn kontext_zonen(&mut self, ui: &mut Ui, punkt: Pt) {
        if crate::kontext::punkt(ui, "Thermische Zone …", "") {
            self.zonen_oeffnen(Some(punkt));
        }
    }

    pub(crate) fn zonen_fenster(&mut self, c: &Context, dock: bool) {
        if !self.zonen.fenster {
            self.zonen.eingabe.zeiger = None;
            return;
        }
        let stand = self.zonen.hintergrund.stand();
        let zustand = self.zonen.hintergrund.zustand(self.modellrevision());
        let frei = self.proposal.is_none()
            && self.job.is_none()
            && self.drag.is_none()
            && self.bau.inputs.is_none()
            && !self.group_active()
            && zustand == Zustand::Aktuell;
        let mut e = std::mem::take(&mut self.zonen.eingabe);
        e.zeiger = None;
        if let (Zustand::Aktuell, Some(s), Some((ix, p))) = (&zustand, &stand, e.wunsch) {
            e.wunsch = None;
            let hier = s.raeume.iter().enumerate().filter(|(_, r)| r.ix == ix && innen(&r.kontur, p));
            match hier.min_by(|a, b| a.1.flaeche.total_cmp(&b.1.flaeche)) {
                Some((i, r)) => {
                    e.zone = s.raumzone(i).map(|z| z.id);
                    e.raum = Some(r.key.clone());
                    e.liste.sprung = true;
                    e.last = Default::default();
                }
                None => self.note("An dieser Stelle liegt kein geschlossener Raum.", false),
            }
        }
        let (mut offen, mut folge) = (true, Folge::default());
        if e.liste.probe.as_ref().is_some_and(|v| v.revision != self.modellrevision()) {
            e.liste.probe = None;
        }
        let breite = (c.screen_rect().width() * 0.43).clamp(490., 880.).min(c.screen_rect().width() - 28.);
        let mut geloest = self.zonen.geloest;
        let mut inhalt = |ui: &mut Ui| {
            let hoehe = if dock {
                (ui.available_height() - 127.).max(135.)
            } else {
                (c.screen_rect().height() - 278.).max(135.)
            };
            let n = stand.as_ref().map_or(0, |s| s.offen());
            ui.horizontal_wrapped(|ui| {
                let punkte = if n > 0 { format!("Offene Punkte ({n})") } else { "Offene Punkte".into() };
                for (b, titel) in [
                    (Bereich::Zonen, "Zonen".to_owned()),
                    (Bereich::Grenzen, "Grenzflächen".into()),
                    (Bereich::Raeume, "Lasten und Luft".into()),
                    (Bereich::Offen, punkte),
                ] {
                    if ui.selectable_value(&mut e.bereich, b, txt(titel)).changed() {
                        e.fehler = None;
                    }
                }
                if dock {
                    if ui.small_button("Lösen").on_hover_text("Zonen als verschiebbares Fenster anzeigen").clicked() {
                        geloest = true;
                    }
                } else if geloest
                    && ui
                        .small_button("Andocken")
                        .on_hover_text("Bei ausreichend Platz neben dem Grundriss anzeigen")
                        .clicked()
                {
                    geloest = false;
                }
                if e.rueckweg.is_some() {
                    folge.zurueck = ui.button("Zurück zum Ausgangsort").clicked();
                }
            });
            match &zustand {
                Zustand::Aktuell => {}
                Zustand::Laeuft => {
                    ui.label(txt("Wird im Hintergrund aktualisiert …").size(11.).color(SUB));
                }
                Zustand::Fehler(t) => {
                    ui.label(txt(format!("! {t}")).color(WARNUNG));
                }
            }
            ui.separator();
            let Some(s) = &stand else { return };
            ScrollArea::both().id_salt(("Zoneninhalt", e.bereich as usize)).max_height(hoehe).show(ui, |ui| {
                if s.raeume.is_empty() {
                    ui.label(
                        txt("Noch kein geschlossener Raum. Sobald Wände einen Raum bilden, schlägt PLAN Zonen vor.")
                            .color(SUB),
                    );
                }
                ui.add_enabled_ui(frei, |ui| match e.bereich {
                    Bereich::Zonen => zonen(ui, &self.book, s, &mut e, &mut folge),
                    Bereich::Grenzen => grenzen(ui, s, &mut e, &mut folge),
                    Bereich::Raeume => raeume(ui, &self.book, s, &mut e, &mut folge, hoehe),
                    Bereich::Offen => befunde(ui, &self.book, s, &mut e, &mut folge),
                });
            });
            if let Some(t) = &e.fehler {
                ui.label(txt(t).color(WARNUNG));
            }
            ui.separator();
            ui.horizontal(|ui| {
                let mut sichtbar = self.book.zonen.sichtbar;
                let da = frei && !self.book.zonen.liste.is_empty();
                if ui
                    .add_enabled(da, Checkbox::new(&mut sichtbar, txt("Farben auch ohne dieses Fenster")))
                    .on_hover_text("Zonen im Grundriss und in 3D dauerhaft farbig zeigen")
                    .changed()
                {
                    folge.auftrag = Some(Auftrag::Anzeigen { sichtbar });
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let fertig = zustand == Zustand::Aktuell && !s.zonen.is_empty();
                    if ui
                        .add_enabled(fertig, Button::new(txt("Übergabe kopieren")))
                        .on_hover_text("Zonen, Räume und Grenzflächen als JSON für einen Energiekern")
                        .clicked()
                    {
                        ui.ctx().copy_text(Uebergabe::aus(s).json());
                    }
                });
            });
            ui.label(txt(HINWEIS).size(11.).color(SUB));
        };
        if dock {
            let max = (c.available_rect().width() * 0.54).min(980.);
            SidePanel::right("Thermische Zonen")
                .default_width(breite.min(max))
                .width_range(490. ..=max)
                .resizable(true)
                .frame(Frame::new().fill(crate::app::WHITE).inner_margin(12))
                .show(c, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(bold("Thermische Zonen", 16.));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Schließen").clicked() {
                                offen = false;
                            }
                        });
                    });
                    ui.separator();
                    inhalt(ui);
                });
        } else {
            Window::new("Thermische Zonen")
                .id(Id::new("zonen-fenster"))
                .open(&mut offen)
                .default_pos(pos2((c.screen_rect().right() - breite - 28.).max(0.), 96.))
                .default_width(breite)
                .resizable(false)
                .collapsible(false)
                .show(c, |ui| {
                    ui.set_width(breite);
                    inhalt(ui);
                });
        }
        self.zonen.geloest = geloest;
        if folge.pruefen && frei {
            e.fehler = None;
            e.liste.probe = None;
            if let Some(s) = stand.as_deref() {
                match e.liste.pruefen(self, s) {
                    Ok(v) => e.liste.probe = Some(v),
                    Err(t) => folge.fehler = Some(t),
                }
            }
        } else if folge.profil && frei {
            if let Some(v) = e.liste.probe.take().filter(|v| v.revision == self.modellrevision()) {
                match self.try_commit_all(self.doc.clone(), *v.stand, false) {
                    Ok(_) => {
                        e.fehler = None;
                        self.note(format!("{} Räume geändert · Strg+Z nimmt das Profil zurück.", v.n), false);
                    }
                    Err(t) => folge.fehler = Some(t),
                }
            }
        }
        if folge.zurueck {
            if let Some((ix, id, mitte, skala)) = e.rueckweg {
                if self.objekt_zeigen(ix, id, false) {
                    self.center = mitte;
                    self.scale = skala;
                    self.fit = false;
                    e.rueckweg = None;
                }
            }
        }
        if folge.sprung.is_some() {
            e.rueckweg.get_or_insert((self.book.index(), self.sel, self.center, self.scale));
        }
        self.zonen.fenster = offen;
        self.zonen.eingabe = e;
        if let Some(t) = folge.fehler {
            self.zonen.eingabe.fehler = Some(t.clone());
            self.note(t, true);
        }
        if let Some(a) = folge.auftrag {
            match a.ausfuehren(self) {
                Ok(_) => {
                    let e = &mut self.zonen.eingabe;
                    e.fehler = None;
                    match a {
                        Auftrag::Anlegen { .. } => e.zone = self.book.zonen.liste.keys().last().copied(),
                        // Die vorgeschlagenen Nummern gelten nicht weiter.
                        Auftrag::VorschlagUebernehmen => e.zone = None,
                        Auftrag::Heizsollwert { .. } => e.heiz.wert.clear(),
                        Auftrag::Kuehlsollwert { .. } => e.kuehl.wert.clear(),
                        Auftrag::InnereLast { .. } => e.last.wert.clear(),
                        _ => {}
                    }
                }
                Err(t) => {
                    self.zonen.eingabe.fehler = Some(t.clone());
                    self.note(t, true)
                }
            }
        }
        if let Some(z) = folge.sprung {
            self.zonen_sprung(z);
            self.zonen.fenster = offen;
        }
    }

    /// Führt zur Stelle im Grundriss, auch wenn dort kein Bauteil liegt.
    pub(crate) fn zonen_sprung(&mut self, ziel: Ziel) {
        let (ix, punkt) = match ziel {
            Ziel::Bauteil { ix, id } => return self.meldung_zeigen(ix, id),
            Ziel::Ort { ix, punkt } => (ix, punkt),
        };
        if self.group_active() || self.bau.inputs.is_some() || self.proposal.is_some() || self.job.is_some() {
            self.note("Vor dem Sprung zur Stelle die aktuelle Bearbeitung abschließen.", false);
            return;
        }
        self.run_entry_action(Action::Plan);
        if self.book.index() != ix && !self.switch_floor(ix) {
            return;
        }
        self.tool(Tool::Select);
        self.select(None);
        self.workspace.plan_rect = None;
        self.center = punkt;
        self.scale = 60.;
        self.fit = false;
    }
}

/// Rechtsbündiger Text.
fn rechts(ui: &mut Ui, text: impl Into<String>, farbe: Color32) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(txt(text).color(farbe)));
}
fn menge(v: Option<f64>, einheit: &str) -> String {
    v.map_or_else(|| "offen".into(), |v| format!("{} {einheit}", zahl(v, 0)))
}

fn zonen(ui: &mut Ui, book: &Book, s: &Zonenstand, e: &mut Eingabe, folge: &mut Folge) {
    if s.vorschlag && !s.zonen.is_empty() {
        ui.label(txt("Vorschlag aus Räumen, Nutzung und Sollwerten. Am Projekt ist noch nichts geändert.").color(SUB));
        if ui.button(bold("Vorschlag übernehmen", 12.5)).clicked() {
            folge.auftrag = Some(Auftrag::VorschlagUebernehmen);
        }
    }
    let ohne = s.raeume.iter().filter(|r| r.zone.is_none()).count();
    if ohne > 0 {
        ui.horizontal(|ui| {
            let text = format!("! {} ohne thermische Zone", crate::text::anzahl(ohne, "Raum", "Räume"));
            ui.label(txt(text).color(WARNUNG));
            if ui.button(txt("Zonen ergänzen")).on_hover_text("Diese Räume nach dem Vorschlag verteilen").clicked() {
                folge.auftrag = Some(Auftrag::VorschlagUebernehmen);
            }
        });
    }
    for z in &s.zonen {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
            ui.painter().rect_filled(r, 2_f32, farbe(z));
            if ui.selectable_label(e.zone == Some(z.id), bold(z.name.as_str(), 12.5)).clicked() {
                e.zone = if e.zone == Some(z.id) { None } else { Some(z.id) };
            }
            rechts(ui, format!("{} m²", zahl(z.summen.flaeche, 2)), INK);
        });
        let mut zeile = format!("{} · {}", z.kennung(), z.konditionierung.titel());
        if z.konditionierung.beheizt() {
            zeile += &format!(" · Heizen {}", z.soll.text());
        }
        if z.konditionierung.gekuehlt() {
            let k = z
                .kuehlsoll
                .as_ref()
                .map_or_else(|| "offen".into(), |k| format!("{} °C", super::vorschlag::grad(k.wert)));
            zeile += &format!(" · Kühlen {k}");
        }
        zeile +=
            &format!(" · {} · {} m³", crate::text::anzahl(z.raeume.len(), "Raum", "Räume"), zahl(z.summen.volumen, 1));
        ui.label(txt(zeile).size(11.).color(SUB));
    }
    maske(ui, book, s, e, folge);
}

fn maske(ui: &mut Ui, book: &Book, s: &Zonenstand, e: &mut Eingabe, folge: &mut Folge) {
    // Ein Vorschlag hat noch keine gespeicherte Zone.
    let gewaehlt = e.zone.filter(|_| !s.vorschlag).and_then(|id| book.zonen.liste.get(&id));
    let id = gewaehlt.map(|z| z.id);
    if e.fuer != id {
        e.fuer = id;
        e.name = gewaehlt.map_or_else(String::new, |z| z.name.clone());
        e.konditionierung = gewaehlt.map(|z| z.konditionierung);
    }
    ui.separator();
    let titel = gewaehlt.map_or_else(|| "Neue Zone".to_owned(), |z| format!("{} · {}", z.kennung(), z.name));
    ui.label(bold(titel, 12.5).color(SUB));
    let mut wahl = e.konditionierung.unwrap_or(Konditionierung::Beheizt);
    ui.horizontal(|ui| {
        ui.add(TextEdit::singleline(&mut e.name).hint_text("Name, etwa Wohnbereich").desired_width(200.));
        ComboBox::from_id_salt("zonen.konditionierung").width(150.).selected_text(txt(wahl.titel())).show_ui(
            ui,
            |ui| {
                for k in Konditionierung::ALLE {
                    ui.selectable_value(&mut wahl, *k, txt(k.titel()));
                }
            },
        );
    });
    e.konditionierung = Some(wahl);
    let Some(z) = gewaehlt else {
        if ui.button(txt("Zone anlegen")).clicked() {
            folge.auftrag = Some(Auftrag::Anlegen { name: e.name.clone(), konditionierung: wahl, raeume: Vec::new() });
        }
        return;
    };
    ui.horizontal(|ui| {
        let anders = e.name.trim() != z.name || wahl != z.konditionierung;
        if ui.add_enabled(anders, Button::new(txt("Übernehmen"))).clicked() {
            folge.auftrag =
                Some(Auftrag::Aendern { zone: z.id, name: Some(e.name.clone()), konditionierung: Some(wahl) });
        }
        if ui.button(txt("Zone auflösen")).on_hover_text("Räume, Sollwerte und Lasten bleiben im Projekt").clicked() {
            folge.auftrag = Some(Auftrag::Entfernen { zone: z.id });
        }
    });
    if z.konditionierung.beheizt() && e.heiz.zeile(ui, "Heizsollwert", "°C") {
        match e.heiz.lesen() {
            Ok((wert, quelle)) => folge.auftrag = Some(Auftrag::Heizsollwert { zone: z.id, wert, quelle }),
            Err(t) => folge.fehler = Some(t),
        }
    }
    if z.konditionierung.gekuehlt() && e.kuehl.zeile(ui, "Kühlsollwert", "°C") {
        match e.kuehl.lesen() {
            Ok((wert, quelle)) => folge.auftrag = Some(Auftrag::Kuehlsollwert { zone: z.id, wert, quelle }),
            Err(t) => folge.fehler = Some(t),
        }
    }
    ui.separator();
    ui.label(bold("Räume", 12.5).color(SUB));
    let reset = liste::suchen(ui, &mut e.liste.zuordnung, "Raum oder Geschoss");
    let treffer: Vec<_> = s
        .raeume
        .iter()
        .enumerate()
        .filter(|(_, r)| liste::passt(&e.liste.zuordnung, &format!("{} {}", book.level_name(r.ix), r.name)))
        .collect();
    liste::zeilen(ui, "Zuordnung", treffer.len(), 225., reset.then_some(0), |ui, j| {
        let (i, r) = treffer[j];
        ui.label(txt(book.level_name(r.ix)).size(11.).color(SUB));
        let hier = z.raeume.contains_key(&r.key);
        let mut drin = hier;
        let andere = s.raumzone(i).filter(|a| a.id != z.id && !hier);
        let zusatz = andere.map_or_else(String::new, |a| format!(" · jetzt {}", a.name));
        let a = ui.checkbox(&mut drin, txt(format!("{} · {} m²{zusatz}", r.name, zahl(r.flaeche, 2))));
        if a.hovered() {
            e.zeiger = Some(r.key.clone());
        }
        if a.changed() {
            let raeume = vec![Raumbezug::schluessel(r.ix, &r.key)];
            folge.auftrag =
                Some(if drin { Auftrag::Zuordnen { zone: z.id, raeume } } else { Auftrag::Loesen { raeume } });
        }
    });
    for (key, name) in z.raeume.iter().filter(|(k, _)| !s.raeume.iter().any(|r| r.key == **k)) {
        ui.horizontal(|ui| {
            ui.label(txt(format!("! {name} fehlt im Modell")).color(WARNUNG));
            if ui.button(txt("Lösen")).clicked() {
                folge.auftrag = Some(Auftrag::Loesen { raeume: vec![Raumbezug::schluessel(0, key)] });
            }
        });
    }
}

fn grenzen(ui: &mut Ui, s: &Zonenstand, e: &mut Eingabe, folge: &mut Folge) {
    let spalten = [Grenzart::Aussenluft, Grenzart::Erdreich, Grenzart::Unbeheizt, Grenzart::Nachbarzone];
    ScrollArea::vertical().id_salt("Grenzsummen").max_height(205.).show(ui, |ui| {
        Grid::new("zonen.grenzen").num_columns(5).spacing([10., 5.]).striped(true).show(ui, |ui| {
            ui.label(bold("Flächen in m²", 11.5).color(SUB));
            for a in spalten {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(bold(a.titel(), 11.5).color(SUB)));
            }
            ui.end_row();
            let zeile = |ui: &mut Ui, summen: &Summen| {
                for a in spalten {
                    let v = summen.art(a);
                    rechts(ui, if v > 0. { zahl(v, 2) } else { "–".into() }, INK);
                }
                ui.end_row();
            };
            for z in &s.zonen {
                if ui.selectable_label(e.zone == Some(z.id), txt(z.name.as_str()).size(11.5)).clicked() {
                    e.zone = if e.zone == Some(z.id) { None } else { Some(z.id) };
                }
                zeile(ui, &z.summen);
            }
            ui.label(bold("Gebäude", 11.5));
            zeile(ui, &s.gebaeude);
        });
    });
    ui.label(txt("Eine gemeinsame Fläche steht in beiden Zonen und zählt im Gebäude einmal.").size(11.).color(SUB));
    if let Some(g) = &s.gelaende {
        ui.label(txt(format!("Geländehöhe: {g}")).size(11.).color(SUB));
    }
    ui.separator();
    let Some((ix, z)) = s.zonen.iter().enumerate().find(|(_, z)| e.zone == Some(z.id)) else {
        ui.label(txt("Eine Zone wählen, um ihre Grenzflächen einzeln zu sehen.").color(SUB));
        return;
    };
    ui.label(bold(format!("Grenzflächen von {}", z.name), 12.5).color(SUB));
    let mut neu = false;
    ui.horizontal_wrapped(|ui| {
        neu |= liste::suchen(ui, &mut e.liste.flaeche, "Fläche, Raum oder Herkunft");
        ComboBox::from_id_salt("Grenzart")
            .selected_text(e.liste.art.map_or("Alle Grenzarten", Grenzart::titel))
            .show_ui(ui, |ui| {
                neu |= ui.selectable_value(&mut e.liste.art, None, "Alle Grenzarten").changed();
                for a in Grenzart::ALLE {
                    neu |= ui.selectable_value(&mut e.liste.art, Some(a), a.titel()).changed();
                }
            });
    });
    let treffer: Vec<_> = s
        .grenzen_von(ix)
        .filter(|g| {
            e.liste.art.is_none_or(|a| g.art == a)
                && (e.liste.flaeche.is_empty()
                    || liste::passt(
                        &e.liste.flaeche,
                        &format!("{} {} {} {}", g.art.titel(), g.name, s.raeume[g.raum].name, g.herkunft),
                    ))
        })
        .collect();
    ui.label(txt(format!("{} von {} Grenzflächen", treffer.len(), s.grenzen_von(ix).count())).color(SUB));
    liste::zeilen(
        ui,
        "Grenzflächen",
        treffer.len(),
        (ui.ctx().screen_rect().height() * 0.43).max(125.),
        neu.then_some(0),
        |ui, j| {
            let g = treffer[j];
            let raum = &s.raeume[g.raum];
            if ui.small_button("Zeigen").clicked() {
                folge.sprung = Some(
                    super::stand::wandnummer(&g.bauteil)
                        .map_or(Ziel::Ort { ix: raum.ix, punkt: raum.mitte }, |id| Ziel::Bauteil { ix: raum.ix, id }),
                );
                e.raum = Some(raum.key.clone());
                e.liste.sprung = true;
                e.last = Default::default();
            }
            let text =
                format!("{} · {} · {}{}", g.art.titel(), g.name, raum.name, if g.annahme { " · Annahme" } else { "" });
            let a = ui.add_sized([(ui.available_width() - 238.).max(125.), 20.], Label::new(txt(&text)).truncate());
            if a.hovered() {
                e.zeiger = Some(raum.key.clone());
            }
            a.on_hover_text(format!("{text} · {}", g.herkunft));
            let (u, hinweis) = match &g.aufbau {
                Some(Aufbau::U { wert, kennung, quelle, .. }) => {
                    (format!("U {} W/(m²K)", zahl(*wert, 2)), format!("{kennung} · {quelle}"))
                }
                Some(Aufbau::Schichten { r, kennung, quelle, .. }) => {
                    (format!("R {} m²K/W", zahl(*r, 2)), format!("{kennung} · {quelle}, ohne Übergangswiderstände"))
                }
                Some(Aufbau::Unpassend(t)) => ("Aufbau passt nicht".into(), t.clone()),
                None => ("ohne Aufbau".into(), "Kein Aufbau zugeordnet".into()),
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(txt(format!("{} m²", zahl(g.flaeche, 2))));
                ui.label(txt(u).size(11.).color(SUB)).on_hover_text(hinweis);
            });
        },
    );
}

fn raeume(ui: &mut Ui, book: &Book, s: &Zonenstand, e: &mut Eingabe, folge: &mut Folge, hoehe: f32) {
    // Der Eingabeplatz hat Vorrang vor den Summen und Luftwegen.
    liste::raumliste(ui, book, s, e, folge, hoehe);
    ui.separator();
    ui.label(
        txt("Innere Lasten und Luft gehören zum Raum. Beim Wechsel der Zone zieht der Wert mit und zählt nur einmal.")
            .size(11.)
            .color(SUB),
    );
    ScrollArea::vertical().id_salt("Zonensummen").max_height(145.).show(ui, |ui| {
        Grid::new("zonen.lasten").num_columns(6).spacing([10., 5.]).striped(true).show(ui, |ui| {
            ui.label(bold("Zone", 11.5).color(SUB));
            for t in ["Innere Last", "Zuluft", "Abluft", "Überströmung", "Außenluft"] {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(bold(t, 11.5).color(SUB)));
            }
            ui.end_row();
            for (name, w, zone) in
                s.zonen.iter().map(|z| (z.name.as_str(), &z.summen, true)).chain([("Gebäude", &s.gebaeude, false)])
            {
                ui.label(if zone { txt(name).size(11.5) } else { bold(name, 11.5) });
                rechts(ui, menge(w.last, "W"), INK);
                for v in [w.zuluft, w.abluft] {
                    rechts(ui, menge(v, "m³/h"), INK);
                }
                // Zwischen den Zonen des Hauses hebt sich die Überströmung auf.
                let saldo = match (w.ein, w.aus) {
                    (None, None) => "–".to_owned(),
                    (ein, aus) => format!("{} m³/h", zahl(ein.unwrap_or(0.) - aus.unwrap_or(0.), 0)),
                };
                rechts(ui, saldo, INK);
                rechts(ui, menge(w.aussenluft, "m³/h"), INK);
                ui.end_row();
            }
        });
    });
    ui.separator();
    liste::zeilen(ui, "Luftwege", s.wege.len(), 150., None, |ui, j| {
        let w = &s.wege[j];
        let text = match w.menge {
            Some(m) => {
                let (von, nach) = if m < 0. { (w.nach, w.von) } else { (w.von, w.nach) };
                format!("{} · {} → {} · {} m³/h", w.titel, s.raeume[von].name, s.raeume[nach].name, zahl(m.abs(), 1))
            }
            None => format!("{} · Menge offen", w.titel),
        };
        ui.add(Label::new(txt(&text).size(11.).color(SUB)).truncate()).on_hover_text(text);
    });
}

fn befunde(ui: &mut Ui, book: &Book, s: &Zonenstand, e: &mut Eingabe, folge: &mut Folge) {
    if s.befunde.is_empty() {
        ui.label(txt("Keine Lücke in der Hülle, jeder Raum hat eine Zone."));
        return;
    }
    let mut neu = false;
    ui.horizontal_wrapped(|ui| {
        neu |= liste::suchen(ui, &mut e.liste.befund, "Befund oder Geschoss");
        neu |= ui.selectable_value(&mut e.liste.stufe, None, "Alle").changed();
        neu |= ui.selectable_value(&mut e.liste.stufe, Some(Stufe::Offen), "Zu klären").changed();
        neu |= ui.selectable_value(&mut e.liste.stufe, Some(Stufe::Hinweis), "Hinweise").changed();
    });
    let treffer: Vec<_> = s
        .befunde
        .iter()
        .enumerate()
        .filter(|(_, b)| {
            e.liste.stufe.is_none_or(|a| b.stufe == a)
                && (e.liste.befund.is_empty()
                    || liste::passt(
                        &e.liste.befund,
                        &format!("{} {}", b.text, b.ziel.map(|z| book.level_name(z.geschoss())).unwrap_or_default()),
                    ))
        })
        .collect();
    if neu {
        e.liste.punkt = None;
    }
    ui.label(txt(format!("{} von {} Befunden", treffer.len(), s.befunde.len())).color(SUB));
    liste::zeilen(
        ui,
        "Befunde",
        treffer.len(),
        (ui.ctx().screen_rect().height() * 0.49).max(130.),
        neu.then_some(0),
        |ui, j| {
            let (ix, b) = treffer[j];
            if let Some(z) = b.ziel {
                if ui
                    .small_button("Zeigen")
                    .on_hover_text(format!("Stelle im Geschoss {} zeigen", book.level_name(z.geschoss())))
                    .clicked()
                {
                    folge.sprung = Some(z);
                    e.liste.punkt = Some(ix);
                }
            }
            let titel = if b.stufe == Stufe::Offen { "Offen" } else { "Hinweis" };
            let farbe = if b.stufe == Stufe::Offen { WARNUNG } else { INK };
            if ui
                .add(
                    Button::new(txt(format!("{titel} · {}", b.text)).color(farbe))
                        .fill(if e.liste.punkt == Some(ix) {
                            Color32::from_rgb(212, 240, 236)
                        } else {
                            Color32::TRANSPARENT
                        })
                        .truncate(),
                )
                .on_hover_text(&b.text)
                .clicked()
            {
                e.liste.punkt = Some(ix);
            }
        },
    );
    if let Some(b) = e.liste.punkt.and_then(|i| s.befunde.get(i)) {
        ui.separator();
        ui.label(txt(&b.text));
        if let Some(z) = b.ziel {
            if ui.button(format!("Im Plan zeigen · {}", book.level_name(z.geschoss()))).clicked() {
                folge.sprung = Some(z);
            }
        } else {
            ui.label(txt("Kein einzelner Modellort zugeordnet.").color(SUB));
        }
    }
}
