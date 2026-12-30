//! Fenster „Hüllflächen und Wärmebrücken“. Jede Eingabe wird ein [`Auftrag`].
//! Flächen und Längen folgen jeder Zeichenänderung aus dem Hintergrund.
mod arbeitsraum;
use super::anschluesse::Typ;
use super::bilanz::Kennwert;
use super::flaechen::Flaeche;
use super::hintergrund::{Hintergrund, Zustand};
use super::stand::{Huellstand, NICHT_ERFASST};
use super::uebergabe::Uebergabe;
use super::{Auftrag, Bezug, Waermebruecken, HINWEIS};
use crate::app::{bold, txt, Plan, INK, SUB, WARNUNG};
use crate::detail::Book;
use crate::einstieg::Action;
use crate::mitrechnung::energie::himmelsrichtung;
use crate::text::anzahl;
use crate::zonen::stand::{Grenzart, Stufe, Ziel};
use crate::zonen::{zahl, Wertfeld};
use eframe::egui::*;

/// So viele Zeilen zeigt eine Liste höchstens.
const ZEILEN: usize = 200;

/// Sitzungszustand. Nicht im Projekt gespeichert.
#[derive(Default)]
pub(crate) struct Werkzeug {
    pub(crate) fenster: bool,
    pub(super) hintergrund: Hintergrund,
    eingabe: Eingabe,
}
impl Werkzeug {
    pub(crate) fn ansicht(&self)->(usize,Option<String>){
        let e=&self.eingabe;
        (e.bereich as usize,e.typ.clone())
    }
    /// Bereich und Anschlusstyp ohne Änderung der Eingaben zeigen.
    pub(crate) fn zeigen(&mut self, bereich: usize, typ: Option<String>) {
        self.fenster = true;
        self.eingabe.bereich = [Bereich::Flaechen, Bereich::Anschluesse, Bereich::Offen][bereich.min(2)];
        self.eingabe.typ = typ;
    }
    pub(crate) fn stand(&self) -> Option<std::sync::Arc<Huellstand>> {
        self.hintergrund.stand()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Bereich {
    #[default]
    Flaechen,
    Anschluesse,
    Offen,
}
#[derive(Default)]
struct Eingabe {
    bereich: Bereich,
    /// Gewählter Anschlusstyp.
    typ: Option<String>,
    ziel:Option<(usize,u32)>,
    stelle:Option<usize>,
    sichtbar:Option<usize>,
    fehler:String,
    psi: Wertfeld,
    bezug: Option<Bezug>,
    zuschlag: Wertfeld,
}

/// Was nach dem Zeichnen des Fensters geschieht.
#[derive(Default)]
struct Folge {
    auftrag: Option<Auftrag>,
    sprung: Option<Ziel>,
    fachlinie: Option<usize>,
    fehler: Option<String>,
}

impl Plan {
    pub(crate) fn huelle_oeffnen(&mut self) {
        self.run_entry_action(Action::Plan);
        self.gebaeudehuelle.fenster = true;
        let e=&mut self.gebaeudehuelle.eingabe;
        if !e.offen(){
            e.bereich=Bereich::Anschluesse;
            e.ziel=self.sel.map(|id|(self.book.index(),id));
        }
    }

    pub(crate) fn huelle_fenster(&mut self, c: &Context) {
        if !self.gebaeudehuelle.fenster {
            return;
        }
        let stand = self.gebaeudehuelle.hintergrund.stand();
        let zustand = self.gebaeudehuelle.hintergrund.zustand(self.modellrevision());
        let frei = self.proposal.is_none() && self.job.is_none();
        let mut e = std::mem::take(&mut self.gebaeudehuelle.eingabe);
        let (mut offen, mut folge) = (true, Folge::default());
        let id=Id::new("huelle-fenster");
        let w=crate::bereich::arbeitsbreite(c,520.);
        let h=crate::bereich::hoehe(c,id,142.,240.);
        let antwort=crate::bereich::show(c,id,|ui|{
            ui.set_width(w);
            crate::rahmen::arbeitsraum::leiste(ui,"Bauphysik · Gebäudehülle","Hüllflächen und Wärmebrücken",|ui|{
                if ui.button("Schließen").clicked(){offen=false;}
            });
                let n = stand.as_ref().map_or(0, |s| s.offen());
                ui.horizontal(|ui| {
                    let punkte = if n > 0 { format!("Offene Punkte ({n})") } else { "Offene Punkte".into() };
                    for (b, titel) in [
                        (Bereich::Flaechen, "Hüllflächen".to_owned()),
                        (Bereich::Anschluesse, "Anschlüsse".into()),
                        (Bereich::Offen, punkte),
                    ] {
                        ui.selectable_value(&mut e.bereich, b, txt(titel));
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
                if zustand!=Zustand::Aktuell{return}
                let Some(s)=&stand else{return};
                if let Some(ziel)=e.ziel.take(){
                    if let Some((j,a))=s.anschluesse.iter().enumerate().find(|(_,a)|a.bauteil()==Some(ziel)){
                        e.waehlen(Some(a.typ.clone()),Some(j));
                    }else{
                        e.fehler="Für die Auswahl wurde keine Anschlusslinie erkannt.".into();
                    }
                }
                let w=&self.book.waermebruecken;
                if e.offen() || !e.fehler.is_empty(){
                    ui.horizontal_wrapped(|ui|{
                        ui.label(txt(if e.fehler.is_empty(){"Eingabe offen"}else{&e.fehler}).color(WARNUNG));
                        if ui.button("Eingabe verwerfen").clicked(){
                            e.psi=Default::default();e.zuschlag=Default::default();e.fehler.clear();
                        }
                    });
                }
                ui.add_enabled_ui(frei,|ui|{
                    ui.set_height(h);
                    ScrollArea::vertical().id_salt("Hüllbereich").max_height(h).auto_shrink([false,false]).show(ui,|ui|{
                        arbeitsraum::zeigen(ui,&self.book,s,&mut e,&mut folge,h);
                    });
                });
                ui.separator();
                ui.horizontal(|ui|ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let fertig = zustand == Zustand::Aktuell && !s.flaechen.is_empty();
                    if ui
                        .add_enabled(fertig, Button::new(txt("Übergabe kopieren")))
                        .on_hover_text("Hüllflächen und Anschlüsse als JSON für einen Energiekern")
                        .clicked()
                    {
                        ui.ctx().copy_text(Uebergabe::aus(s, w).json());
                    }
                    if e.bereich == Bereich::Anschluesse {
                        if let Some(j) = e.stelle.filter(|&j| s.anschluesse.get(j).is_some_and(|a| Some(&a.typ) == e.typ.as_ref())) {
                            let bereit = frei && !e.offen() && !self.analysis.open && !self.analysis.pending();
                            if ui.add_enabled(bereit, Button::new(txt("In der Bauphysik öffnen")))
                                .on_hover_text("Den gewählten Anschluss mit Raum, Bauteilen und Endpunkten prüfen")
                                .on_disabled_hover_text("Zuerst die laufende Bearbeitung abschließen oder offene Eingaben verwerfen.")
                                .clicked()
                            {
                                folge.fachlinie = Some(j);
                            }
                        }
                    }
                }));
                ui.label(txt(HINWEIS).size(11.).color(SUB));
            });
        offen &= !antwort.should_close();
        if (!offen || folge.sprung.is_some() || folge.fachlinie.is_some()) && e.offen(){
            offen=true;
            folge.sprung=None;
            folge.fachlinie=None;
            e.fehler="Bitte die offene Eingabe zuerst setzen oder verwerfen.".into();
        }
        self.gebaeudehuelle.fenster = offen;
        self.gebaeudehuelle.eingabe = e;
        if let Some(t) = folge.fehler {
            self.gebaeudehuelle.eingabe.fehler=t;
        }
        if offen && folge.auftrag.is_none() && folge.sprung.is_none() {
            if let (Some(j), Some(s)) = (folge.fachlinie, stand) {
                let e = &self.gebaeudehuelle.eingabe;
                let linie = s.anschluesse.get(j).filter(|a| {
                    self.gebaeudehuelle.hintergrund.zustand(self.modellrevision()) == Zustand::Aktuell
                        && s.projekt == self.book.meta.uid && s.index == self.book.meta.revision
                        && e.stelle == Some(j) && e.typ.as_ref() == Some(&a.typ)
                });
                let ergebnis = match linie {
                    Some(a) => {
                        let ids: Vec<_> = a.raeume.iter().filter_map(|&i| s.raeume.get(i).map(|r| r.key.as_str())).collect();
                        self.bauphysik_am_anschluss(a, &ids)
                    }
                    None => Err("Modell geändert. Bitte die Linie erneut wählen.".into()),
                };
                match ergebnis {
                    Ok(()) => {
                        self.gebaeudehuelle.eingabe.fehler.clear();
                        self.gebaeudehuelle.fenster=false;
                        c.request_repaint();
                    }
                    Err(grund) => self.gebaeudehuelle.eingabe.fehler=grund,
                }
                return;
            }
        }
        if let Some(a) = folge.auftrag {
            match a.ausfuehren(self) {
                Ok(_) => {
                    let e = &mut self.gebaeudehuelle.eingabe;
                    e.fehler.clear();
                    match a {
                        Auftrag::Kennwert { .. } => e.psi.wert.clear(),
                        Auftrag::Pauschale { .. } => e.zuschlag.wert.clear(),
                        _ => {}
                    }
                }
                Err(t) => self.gebaeudehuelle.eingabe.fehler=t,
            }
        }
        if let Some(z) = folge.sprung {
            self.gebaeudehuelle.fenster=false;
            match z {
                Ziel::Bauteil{ix,id}=>{if !self.objekt_zeigen(ix,Some(id),true){self.gebaeudehuelle.fenster=true;}},
                _=>self.zonen_sprung(z)
            }
        }
    }
}

/// Rechtsbündiger Text.
fn rechts(ui: &mut Ui, text: impl Into<String>, farbe: Color32) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(txt(text).color(farbe)));
}
/// „Nord, 90°“ oder ohne Nordrichtung „Planrichtung 180°, 90°“.
fn ausrichtung(f: &Flaeche) -> String {
    let neigung = f.neigung.map_or_else(|| "Neigung offen".into(), |n| format!("{}°", zahl(n, 0)));
    let richtung = match (f.azimut, f.planwinkel) {
        (Some(a), _) => format!("{}, ", himmelsrichtung(a)),
        (None, Some(w)) => format!("Planrichtung {}°, ", zahl(w, 0)),
        (None, None) => String::new(),
    };
    format!("{richtung}Neigung {neigung}").replace("Neigung Neigung", "Neigung")
}

fn flaechen(ui: &mut Ui, book: &Book, s: &Huellstand, folge: &mut Folge) {
    Grid::new("huelle.bereiche").num_columns(4).spacing([14., 5.]).striped(true).show(ui, |ui| {
        ui.label(bold("Beheizte Räume an", 11.5).color(SUB));
        for t in ["Fläche", "Leitwert U · A", "ohne U-Wert"] {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(bold(t, 11.5).color(SUB)));
        }
        ui.end_row();
        for b in &s.bereiche {
            ui.label(txt(b.art.titel()));
            rechts(ui, format!("{} m²", zahl(b.flaeche, 2)), INK);
            let da = b.flaeche - b.ohne_u > 1e-6;
            rechts(ui, if da { format!("{} W/K", zahl(b.leitwert, 2)) } else { "offen".into() }, if da { INK } else { SUB });
            rechts(ui, if b.ohne_u > 0. { format!("{} m²", zahl(b.ohne_u, 2)) } else { "–".into() }, SUB);
            ui.end_row();
        }
        ui.label(bold("Beheizte Hülle", 11.5));
        rechts(ui, format!("{} m²", zahl(s.huelle, 2)), INK);
        ui.end_row();
    });
    ui.label(txt("Öffnungen sind abgezogen. Eine gemeinsame Fläche zählt einmal, die Fläche zwischen zwei beheizten Zonen gehört nicht zur Hülle.").size(11.).color(SUB));
    for (huelle, titel) in [(true, "Flächen der beheizten Hülle"), (false, "Übrige Flächen")] {
        let liste: Vec<&Flaeche> = s.flaechen.iter().filter(|f| f.huelle == huelle).collect();
        if liste.is_empty() {
            continue;
        }
        ui.separator();
        ui.label(bold(format!("{titel} ({})", liste.len()), 12.5).color(SUB));
        let mut kopf: Option<(usize, Grenzart)> = None;
        for f in liste.iter().take(ZEILEN) {
            let r = &s.raeume[f.raum];
            if kopf != Some((r.ix, f.bereich)) {
                kopf = Some((r.ix, f.bereich));
                ui.label(txt(format!("{} · {}", book.level_name(r.ix), f.bereich.titel())).size(11.).color(SUB));
            }
            ui.horizontal(|ui| {
                if ui.small_button("Zeigen").clicked() {
                    folge.sprung = Some(s.ziel(f));
                }
                let zusatz = if f.annahme { " · Annahme" } else { "" };
                let a = ui.add_sized([150., 18.], Label::new(txt(format!("{} · {}{zusatz}", f.name, r.name))).truncate());
                a.on_hover_text(f.herkunft.as_str());
                ui.label(txt(ausrichtung(f)).size(11.).color(SUB));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(txt(format!("{} m²", zahl(f.flaeche, 2))));
                    let (u, hinweis, farbe) = match &f.u {
                        Ok(u) => (format!("U {}", zahl(u.wert, 2)), &u.quelle, SUB),
                        Err(t) => ("U offen".into(), t, if f.huelle { WARNUNG } else { SUB }),
                    };
                    ui.label(txt(u).size(11.).color(farbe)).on_hover_text(hinweis);
                });
            });
        }
        if liste.len() > ZEILEN {
            ui.label(txt(format!("Weitere {} Flächen stehen in der Übergabe.", liste.len() - ZEILEN)).size(11.).color(SUB));
        }
    }
}

fn anschluesse(ui: &mut Ui, book: &Book, s: &Huellstand, e: &mut Eingabe, folge: &mut Folge) {
    let w = &book.waermebruecken;

    ui.separator();
    ui.label(bold("Anschlüsse nach Art und Aufbau", 12.5).color(SUB));
    ui.label(txt("Einen Anschluss wählen, um seinen Kennwert einzutragen und die Stellen im Plan zu sehen.").size(11.).color(SUB));
    for t in s.typen.iter().take(ZEILEN) {
        let gewaehlt = e.typ.as_deref() == Some(t.kennung.as_str());
        let k = Kennwert::von(t, w);
        ui.horizontal(|ui| {
            let (text, farbe) = match k {
                Kennwert::Nutzbar(p) => (format!("ψ {}", zahl(p.wert, 3)), INK),
                Kennwert::AndererBezug(p) => (format!("ψ für {}", p.bezug.titel()), WARNUNG),
                Kennwert::Offen => ("ψ offen".into(), SUB),
            };
            let winkel = t.winkel.map_or_else(String::new, |w| format!(" {w:.0}°"));
            let a = ui.selectable_label(gewaehlt, txt(format!("{}{winkel}", t.art.titel())));
            if a.on_hover_text(t.aufbau.as_str()).clicked() {
                e.waehlen(Some(t.kennung.clone()),None);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_sized([70., 18.], Label::new(txt(format!("{} m", zahl(s.laenge(t), 2)))));
                ui.label(txt(text).size(11.).color(farbe));
            });
        });
        ui.label(txt(t.aufbau.as_str()).size(11.).color(SUB));

    }
    if s.typen.is_empty() {
        ui.label(txt("Kein Anschluss an beheizten Räumen.").color(SUB));
    }
    if !s.ungenutzt.is_empty() {
        ui.separator();
        ui.label(bold("Kennwerte ohne Anschluss", 12.5).color(SUB));
        ui.label(txt("Der Anschluss fehlt im Modell oder hat jetzt einen anderen Aufbau. Diese Werte zählen nicht.").size(11.).color(SUB));
        for (typ, p) in &s.ungenutzt {
            ui.horizontal(|ui| {
                if ui.small_button("Entfernen").clicked() {
                    folge.auftrag = Some(Auftrag::KennwertEntfernen { typ: typ.clone() });
                }
                ui.add(Label::new(txt(format!("ψ {} · {}", zahl(p.wert, 3), p.titel))).truncate()).on_hover_text(p.stand());
            });
        }
    }
    ui.separator();
    ui.label(txt(NICHT_ERFASST).size(11.).color(SUB));
}

/// Was im Gebäude gilt und warum.
fn ansatz(ui: &mut Ui, s: &Huellstand, w: &Waermebruecken, e: &mut Eingabe, folge: &mut Folge) {
    let a = &s.ansatz;
    ui.horizontal(|ui| {
        ui.label(bold("Leitwert der Wärmebrücken", 12.5));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(bold(format!("{} W/K", zahl(s.waermebruecken(), 2)), 12.5));
        });
    });
    if a.einzeln {
        ui.label(txt("Alle erkannten Anschlüsse haben einen Kennwert. Gerechnet ist Kennwert mal Länge.").color(SUB));
    } else {
        let art = if a.zuschlag.annahme { "Annahme, pauschal" } else { "Pauschal" };
        let text = format!("{art}: {} W/(m²K) auf {} m² Hülle.", zahl(a.zuschlag.wert, 3), zahl(s.huelle, 2));
        ui.label(txt(text).color(if a.zuschlag.annahme { WARNUNG } else { INK })).on_hover_text(a.zuschlag.quelle.as_str());
        let warum = if a.offen > 0 {
            format!("Bei {} von {} fehlt ein nutzbarer Kennwert.", a.offen, anzahl(a.typen, "Anschlusstyp", "Anschlusstypen"))
        } else {
            "Nicht jede Stelle ließ sich zuordnen, siehe offene Punkte.".into()
        };
        ui.label(txt(format!("{warum} Belegt sind bisher {} W/K, sie zählen nicht zusätzlich.", zahl(s.belegt, 2))).size(11.).color(SUB));
        ui.label(txt(format!("Quelle: {}", a.zuschlag.quelle)).size(11.).color(SUB));
    }
    if e.zuschlag.zeile(ui, "Eigener Zuschlag", "W/m²K") {
        match e.zuschlag.lesen() {
            Ok((wert, quelle)) => folge.auftrag = Some(Auftrag::Pauschale { wert, quelle }),
            Err(t) => folge.fehler = Some(t),
        }
    }
    if w.pauschale.is_some() && ui.small_button("Zurück zur Startannahme").clicked() {
        folge.auftrag = Some(Auftrag::PauschaleZuruecksetzen);
    }
}

fn maske(ui: &mut Ui, book: &Book, s: &Huellstand, t: &Typ, k: Kennwert, e: &mut Eingabe, folge: &mut Folge) {
    Frame::group(ui.style()).show(ui, |ui| {
        let mut bezug = e.bezug.unwrap_or(Bezug::Plan);
        ui.horizontal(|ui| {
            ui.add_sized([96., 18.], Label::new(txt("Gilt für")));
            ComboBox::from_id_salt("huelle.bezug").width(190.).selected_text(txt(bezug.titel())).show_ui(ui, |ui| {
                for b in Bezug::ALLE {
                    ui.selectable_value(&mut bezug, *b, txt(b.titel()));
                }
            });
        });
        e.bezug = Some(bezug);
        let hinweis = if t.art.nur_oeffnung() {
            "Dieser Kennwert hängt nur an der Öffnung und zählt bei jedem Flächenmaß."
        } else {
            "Ein Kennwert gilt nur mit den Flächenmaßen seiner Quelle. PLAN rechnet Wände im Achsmaß."
        };
        ui.label(txt(hinweis).size(11.).color(SUB));
        if e.psi.zeile(ui, "Kennwert ψ", "W/mK") {
            match e.psi.lesen() {
                Ok((wert, quelle)) => {
                    folge.auftrag = Some(Auftrag::Kennwert { typ: t.kennung.clone(), wert, bezug, quelle });
                }
                Err(t) => folge.fehler = Some(t),
            }
        }
        if let Kennwert::Nutzbar(p) | Kennwert::AndererBezug(p) = k {
            ui.horizontal(|ui| {
                if ui.small_button("Entfernen").clicked() {
                    folge.auftrag = Some(Auftrag::KennwertEntfernen { typ: t.kennung.clone() });
                }
                ui.add(Label::new(txt(p.stand()).size(11.).color(SUB)).truncate());
            });
        }
        ui.collapsing("Stellen im Plan",|ui|for i in t.stellen.iter().take(ZEILEN) {
            let a = &s.anschluesse[*i];
            ui.horizontal(|ui| {
                if ui.small_button("Zeigen").clicked() {
                    folge.sprung = Some(s.stelle(a));
                }
                let raeume: Vec<&str> = a.raeume.iter().map(|r| s.raeume[*r].name.as_str()).collect();
                let text = format!("{} · {}", book.level_name(a.ix), raeume.join(", "));
                ui.add_sized([290., 18.], Label::new(txt(text)).truncate());
                rechts(ui, format!("{} m", zahl(a.laenge, 2)), INK);
            });
        });
    });
}

fn befunde(ui: &mut Ui, book: &Book, s: &Huellstand, folge: &mut Folge) {
    if s.befunde.is_empty() {
        ui.label(txt("Keine Lücke in der Hülle, alle Kennwerte sind belegt."));
        return;
    }
    for (stufe, titel) in [(Stufe::Offen, "Zu klären"), (Stufe::Hinweis, "Hinweise")] {
        let liste: Vec<_> = s.befunde.iter().filter(|b| b.stufe == stufe).collect();
        if liste.is_empty() {
            continue;
        }
        ui.label(bold(format!("{titel} ({})", liste.len()), 12.5).color(SUB));
        for b in liste.iter().take(ZEILEN) {
            ui.horizontal_wrapped(|ui| {
                if let Some(z) = b.ziel {
                    let wo = format!("Stelle im Geschoss {} zeigen", book.level_name(z.geschoss()));
                    if ui.small_button("Zeigen").on_hover_text(wo).clicked() {
                        folge.sprung = Some(z);
                    }
                }
                ui.label(txt(b.text.as_str()).color(if stufe == Stufe::Offen { WARNUNG } else { INK }));
            });
        }
        if liste.len() > ZEILEN {
            ui.label(txt(format!("Weitere {} Punkte stehen in der Übergabe.", liste.len() - ZEILEN)).color(SUB));
        }
    }
}
