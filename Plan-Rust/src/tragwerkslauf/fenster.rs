//! Fenster „Tragwerk · Probelauf“ mit Annahmen und Ergebnis.
use super::{falltitel, rechnen, Annahmen, Bauteilwert, Ergebnis, Land, R};
use crate::app::{bold, txt, Plan, GUT, RED, SUB, WARNUNG};
use crate::ausbau::ansicht::komma;
use eframe::egui::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, TryRecvError},
    Arc,
};

pub(super) const HINWEIS: &str = "Probelauf. Keine Bemessung und keine Freigabe.";
pub(super) mod pruefwerte;
const ZEILE: f32 = 28.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Reiter {
    #[default]
    Annahmen,
    Ergebnis,
    Pruefwerte,
}
struct Lauf {
    post: Receiver<R<Ergebnis>>,
    stop: Arc<AtomicBool>,
    revision: [u64; 2],
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub(crate) struct Fenster {
    pub offen: bool,
    pub(super) annahmen: Annahmen,
    pub(super) reiter: Reiter,
    pub(super) fall: usize,
    lauf: Option<Lauf>,
    ergebnis: Option<([u64; 2], Arc<Ergebnis>)>,
    pub(super) fehler: Option<String>,
}
enum Tat {
    Ablegen,
    Entfernen,
    Rechnen,
    Abbrechen,
    Zeigen(String),
}

impl Fenster {
    pub(super) fn laeuft(&self) -> bool {
        self.lauf.is_some()
    }
    /// Ergebnis zum heutigen Modell und zu den heutigen Annahmen.
    pub(super) fn gueltig(&self, revision: [u64; 2]) -> Option<&Arc<Ergebnis>> {
        self.ergebnis
            .as_ref()
            .filter(|(r, e)| *r == revision && e.annahmen == self.annahmen)
            .map(|(_, e)| e)
    }
    pub(super) fn gerechnet(&self) -> bool {
        self.ergebnis.is_some()
    }
    fn abholen(&mut self) {
        let Some(l) = &self.lauf else { return };
        let antwort = match l.post.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Die Rechnung ist abgebrochen.".into()),
        };
        let revision = l.revision;
        self.lauf = None;
        match antwort {
            Ok(e) => {
                self.fall = self.fall.min(e.faelle.len().saturating_sub(1));
                self.ergebnis = Some((revision, Arc::new(e)));
                self.reiter = Reiter::Ergebnis;
                self.fehler = None;
            }
            Err(e) => self.fehler = Some(e),
        }
    }
}

impl Plan {
    pub(super) fn tragwerkslauf_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    pub(crate) fn tragwerkslauf_oeffnen(&mut self) {
        self.tragwerkslauf.offen = true;
    }
    /// Annahmen übernehmen und im Hintergrund rechnen.
    pub(crate) fn tragwerkslauf_starten(&mut self, a: Annahmen, c: Option<Context>) -> R<()> {
        let luecken = a.luecken();
        if !luecken.is_empty() {
            return Err(format!("Es fehlen noch: {}.", luecken.join(", ")));
        }
        let revision = self.tragwerkslauf_revision();
        let (doc, book) = (self.doc.clone(), self.book.clone());
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, post) = channel();
        let halt = stop.clone();
        let eingabe = a.clone();
        std::thread::Builder::new()
            .name("tragwerkslauf".into())
            .spawn(move || {
                let _ = tx.send(rechnen(&doc, &book, &eingabe, &halt));
                if let Some(c) = c {
                    c.request_repaint();
                }
            })
            .map_err(|e| format!("Die Rechnung startet nicht. {e}"))?;
        let f = &mut self.tragwerkslauf;
        f.annahmen = a;
        f.fehler = None;
        f.lauf = Some(Lauf {
            post,
            stop,
            revision,
        });
        Ok(())
    }
    /// Wartet auf das Ergebnis. Nur für Prüfungen ohne laufende Oberfläche.
    pub(crate) fn tragwerkslauf_abwarten(&mut self) -> R<()> {
        let bis = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while self.tragwerkslauf.laeuft() {
            self.tragwerkslauf.abholen();
            if std::time::Instant::now() > bis {
                return Err("Die Rechnung dauert zu lange.".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        self.tragwerkslauf.fehler.clone().map_or(Ok(()), Err)
    }

    pub(crate) fn tragwerkslauf_fenster(&mut self, c: &Context) {
        self.tragwerkslauf.abholen();
        if !self.tragwerkslauf.offen || crate::bereich::offen(c) {
            return;
        }
        let revision = self.tragwerkslauf_revision();
        let feld = crate::bereich::feld(c);
        let breite = (feld.width() - 56.).clamp(300., 560.);
        let titel = match self.tragwerkslauf.reiter {
            Reiter::Annahmen | Reiter::Pruefwerte => Default::default(),
            Reiter::Ergebnis => self.tragwerkslauf_titel(),
        };
        let mut offen = true;
        let mut tat = None;
        let f = &mut self.tragwerkslauf;
        Window::new("Tragwerk · Probelauf")
            .id(Id::new("tragwerkslauf"))
            .open(&mut offen)
            .default_pos(pos2(feld.right() - breite - 28., feld.top() + 8.))
            .default_width(breite)
            .max_width(breite)
            .constrain_to(feld)
            .resizable([true, false])
            .collapsible(false)
            .show(c, |ui| {
                ui.label(txt(HINWEIS).color(WARNUNG));
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut f.reiter, Reiter::Annahmen, "Annahmen");
                    ui.selectable_value(&mut f.reiter, Reiter::Ergebnis, "Ergebnis");
                    ui.selectable_value(&mut f.reiter, Reiter::Pruefwerte, "Stabilität und Netzfolge");
                });
                ui.separator();
                let hoehe = (feld.height() - 190.).max(120.);
                match f.reiter {
                    Reiter::Annahmen => tat = annahmen(ui, f, hoehe, self.book.tragannahmen.as_ref()),
                    Reiter::Ergebnis => tat = ergebnis(ui, f, revision, &titel, hoehe),
                    Reiter::Pruefwerte => pruefwerte::zeigen(ui, f, revision, hoehe),
                }
            });
        self.tragwerkslauf.offen = offen;
        match tat {
            Some(aktion @ (Tat::Ablegen | Tat::Entfernen)) => {
                let mut b = self.book.clone();
                b.tragannahmen = matches!(aktion, Tat::Ablegen)
                    .then(|| self.tragwerkslauf.annahmen.clone());
                self.tragwerkslauf.fehler = self.try_commit_all(self.doc.clone(), b, false).err();
            }
            Some(Tat::Rechnen) => {
                let a = self.tragwerkslauf.annahmen.clone();
                if let Err(e) = self.tragwerkslauf_starten(a, Some(c.clone())) {
                    self.tragwerkslauf.fehler = Some(e);
                }
            }
            Some(Tat::Abbrechen) => {
                self.tragwerkslauf.lauf = None;
                self.tragwerkslauf.fehler = Some("Die Rechnung ist abgebrochen.".into());
            }
            Some(Tat::Zeigen(key)) => {
                if let Err(e) = self.tragangabe_zeigen(&key) {
                    self.note(e, true);
                }
            }
            None => {}
        }
    }
    /// Lesbare Namen aller Bauteile mit Geschoss.
    pub(super) fn tragwerkslauf_titel(&self) -> std::collections::HashMap<String, String> {
        crate::tragangaben::bauteile(&self.doc, &self.book)
            .into_iter()
            .map(|t| {
                let name = format!("{} · {}", t.titel, self.book.level_name(t.ebene));
                (t.key, name)
            })
            .collect()
    }
}

fn zahl(ui: &mut Ui, name: &str, einheit: &str, v: &mut f64, schritt: f64) {
    ui.label(txt(name));
    let leer = *v == 0.;
    ui.add(
        DragValue::new(v)
            .speed(schritt)
            .range(0.0..=1e4)
            .max_decimals(3)
            .custom_formatter(move |v, _| {
                if leer && v == 0. {
                    "fehlt".into()
                } else {
                    let s = format!("{v:.3}");
                    s.trim_end_matches('0')
                        .trim_end_matches('.')
                        .replace('.', ",")
                }
            })
            .custom_parser(|s| s.trim().replace(',', ".").parse().ok()),
    );
    ui.label(txt(einheit).color(SUB));
    ui.end_row();
}
fn text(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(txt(name));
    let breite = ui.available_width().clamp(120., 300.);
    ui.add(TextEdit::singleline(v).desired_width(breite));
    ui.end_row();
}

fn annahmen(ui: &mut Ui, f: &mut Fenster, hoehe: f32, gespeichert: Option<&Annahmen>) -> Option<Tat> {
    let mut tat = None;
    let luecken = f.annahmen.luecken();
    let laeuft = f.laeuft();
    ScrollArea::vertical()
        .id_salt("tragwerkslauf.annahmen")
        .max_height((hoehe - 90.).max(100.))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 14.);
            ui.label(txt(
                "PLAN liefert Geometrie und belegte Tragangaben. Diese Werte trägt eine Person ein.",
            ));
            if ui
                .button("Prüfannahmen einsetzen")
                .on_hover_text("Synthetische Werte aus dem Softwarevergleich mit KIONOV.struct")
                .clicked()
            {
                f.annahmen = Annahmen::pruefwerte();
            }
            ui.add_enabled_ui(!laeuft, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let anders = gespeichert != Some(&f.annahmen);
                    if ui.add_enabled(anders && luecken.is_empty(), Button::new("Im Projekt ablegen")).clicked() {
                        tat = Some(Tat::Ablegen);
                    }
                    if let Some(werte) = gespeichert {
                        if ui.add_enabled(anders, Button::new("Aus Projekt laden")).clicked() {
                            f.annahmen = werte.clone();
                        }
                        if ui.button("Ablage entfernen").clicked() {
                            tat = Some(Tat::Entfernen);
                        }
                    }
                });
                ui.small("Nur Eingaben werden abgelegt. Vor jeder Rechnung erneut prüfen und bestätigen.");
            });
            let a = &mut f.annahmen;
            ui.add_enabled_ui(!laeuft, |ui| {
                ui.label(bold("Herkunft", 13.));
                Grid::new("tl.herkunft").num_columns(2).show(ui, |ui| {
                    text(ui, "Quelle", &mut a.quelle);
                    text(ui, "Geprüft von", &mut a.pruefer);
                });
                ui.label(bold("Tragende Wände und Platten", 13.));
                Grid::new("tl.material").num_columns(3).show(ui, |ui| {
                    text(ui, "Material", &mut a.material);
                    zahl(ui, "E-Modul", "GPa", &mut a.e_modul, 0.5);
                    zahl(ui, "Querdehnzahl", "", &mut a.querdehnzahl, 0.01);
                    zahl(ui, "Wichte", "kN/m³", &mut a.wichte, 0.1);
                });
                ui.label(bold("Nicht tragende Wände", 13.));
                Grid::new("tl.trennwand").num_columns(3).show(ui, |ui| {
                    zahl(ui, "Ungeklärt und dünner als", "m", &mut a.trennwand_unter, 0.01);
                    zahl(ui, "Wichte", "kN/m³", &mut a.trennwand_wichte, 0.1);
                });
                ui.label(bold("Lasten", 13.));
                Grid::new("tl.lasten").num_columns(3).show(ui, |ui| {
                    zahl(ui, "Bodenaufbau", "kN/m²", &mut a.aufbau, 0.1);
                    zahl(ui, "Nutzlast", "kN/m²", &mut a.nutzlast, 0.1);
                    zahl(ui, "Dachauflast", "kN/m²", &mut a.dach, 0.1);
                    zahl(ui, "Treppe, ständig", "kN/m²", &mut a.treppe_g, 0.1);
                    zahl(ui, "Treppe, Nutzung", "kN/m²", &mut a.treppe_q, 0.1);
                    zahl(ui, "Fenster und Türen", "kN/m²", &mut a.oeffnung, 0.1);
                });
                // BIM-23
                ui.checkbox(&mut a.dach_mit_gruen, "Dachauflast enthält die Begrünung schon")
                    .on_hover_text("Sonst kommt die wassergesättigte Eigenlast des Gründachs auf der Dachplatte dazu.");
                ui.label(bold("Boden, Kombinationen und Netz", 13.));
                Grid::new("tl.boden").num_columns(3).show(ui, |ui| {
                    zahl(ui, "Bettung", "MN/m³", &mut a.bettung, 0.5);
                    ui.label(txt("Land"));
                    ui.horizontal(|ui| {
                        for (l, name) in [(Land::De, "Deutschland"), (Land::At, "Österreich")] {
                            if ui.selectable_label(a.land == l, name).clicked() && a.land != l {
                                a.land = l;
                                a.region.clear();
                            }
                        }
                    });
                    ui.end_row();
                    ui.label(txt("Bundesland"));
                    let gewaehlt = if a.region.is_empty() { "fehlt" } else { &a.region };
                    ComboBox::from_id_salt("tl.region")
                        .selected_text(gewaehlt.to_owned())
                        .show_ui(ui, |ui| {
                            for r in tragwerk::regionen(a.land.code()) {
                                ui.selectable_value(&mut a.region, (*r).into(), *r);
                            }
                        });
                    ui.end_row();
                    ui.label(txt("Netzteilung"));
                    ui.add(DragValue::new(&mut a.teilung).range(1..=4).speed(0.05));
                    ui.end_row();
                });
                ui.checkbox(&mut a.kontrollnetz, "Zweites Netz mit halber Kantenlänge rechnen");
                pruefwerte::netz(ui,a);
                if let Some(fall) = &a.knickfall {
                    ui.label(format!("Elastische Stabilität · {}", falltitel(fall)));
                    if ui.button("Bezugsfall entfernen").clicked() {
                        a.knickfall=None;
                        a.imperfektion=None;
                    } else {
                        pruefwerte::imperfektion(ui,a);
                    }
                } else {
                    ui.small("Den Bezugsfall für die Stabilität nach dem ersten Lauf im Ergebnis wählen.");
                }
            });
        });
    ui.separator();
    if let Some(e) = &f.fehler {
        ui.label(txt(e).color(RED));
    } else if !luecken.is_empty() {
        ui.label(txt(format!("Es fehlen noch: {}.", luecken.join(", "))).color(SUB));
    }
    ui.horizontal_wrapped(|ui| {
        if laeuft {
            ui.spinner();
            ui.label(txt("Rechnung läuft"));
            if ui.button("Abbrechen").clicked() {
                tat = Some(Tat::Abbrechen);
            }
        } else if ui
            .add_enabled(
                luecken.is_empty(),
                Button::new("Annahmen bestätigen und rechnen"),
            )
            .clicked()
        {
            tat = Some(Tat::Rechnen);
        }
    });
    tat
}

fn ergebnis(
    ui: &mut Ui,
    f: &mut Fenster,
    revision: [u64; 2],
    titel: &std::collections::HashMap<String, String>,
    hoehe: f32,
) -> Option<Tat> {
    let mut tat = None;
    let Some(e) = f.gueltig(revision).cloned() else {
        if f.laeuft() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(txt("Rechnung läuft"));
            });
        } else if f.gerechnet() {
            ui.label(
                txt("Veraltet. Modell oder Annahmen haben sich seit der Rechnung geändert.")
                    .color(WARNUNG),
            );
            if ui.button("Neu rechnen").clicked() {
                tat = Some(Tat::Rechnen);
            }
        } else {
            ui.label(txt("Noch kein Ergebnis. Zuerst die Annahmen eintragen."));
        }
        if let Some(e) = &f.fehler {
            ui.label(txt(e).color(RED));
        }
        return tat;
    };
    let fall = &e.faelle[f.fall.min(e.faelle.len() - 1)];
    ComboBox::from_id_salt("tl.fall")
        .selected_text(falltitel(&fall.name))
        .width(ui.available_width().min(340.))
        .show_ui(ui, |ui| {
            for (i, x) in e.faelle.iter().enumerate() {
                ui.selectable_value(&mut f.fall, i, falltitel(&x.name));
            }
        });
    if let Some(k) = &e.konvergenz {
        ui.colored_label(if k.erreicht {GUT} else {WARNUNG},
            if k.erreicht {"Netzfolge · Rechenziele erreicht"} else {"Netzfolge · Konvergenz offen"});
    }
    if let Some(v) = &fall.vergleich {
        ui.collapsing(format!("Kontrollnetz · {} Knoten · {} Schalen", v.knoten, v.schalen), |ui| {
            ScrollArea::vertical().id_salt("tl.kontrolle").max_height(155.).show(ui, |ui| {
                ui.label(format!("{} gemeinsame Knoten · Rest {:.2e} / {:.2e}", v.gemeinsam, v.rest[0], v.rest[1]));
                ui.small(format!("Lauf {} · Kontrolle {}", e.stand, v.stand));
                ui.label(txt("Spitzenwerte können sich verlagern. Ort und Netzabhängigkeit prüfen. Zwei Netze belegen keine Konvergenz.").color(WARNUNG));
                for z in &v.werte {
                    let zeile = format!("{} · {:.4} → {:.4} {} · Δ Betrag {:+.4} {}",
                        z.name, z.grob, z.fein, z.einheit, z.fein.abs() - z.grob.abs(), z.einheit);
                    ui.label(zeile).on_hover_text(format!(
                        "Ausgangsnetz · {} bei {:.3?} m\nKontrollnetz · {} bei {:.3?} m",
                        z.teil_grob, z.ort_grob, z.teil_fein, z.ort_fein));
                    if let Some(delta) = z.differenz_am_selben_ort {
                        ui.small(format!("Größte örtliche Änderung {delta:.4} {}", z.einheit));
                    }
                }
            });
        });
    }
    if let Some(r) = &fall.stabilitaet {
        match r {
            Ok(s) => {
                ui.label(format!("Elastisch · αcr {:.4} · Rest {:.2e}", s.faktor, s.rest))
                    .on_hover_text(format!("{}\n{}\n{}",s.verfahren, s.grenzen, s.hinweise.join("\n")));
                ui.small("αcr gilt für das ideale System. Keine Traglast.");
                if let Some(v) = &fall.imperfektion {
                    match v {
                        Ok(w) => { ui.label(format!("Mit Imperfektion · A {:.4} mm · B {:.4} mm",w.gesamt_mm[0],w.gesamt_mm[1])); }
                        Err(t) => { ui.colored_label(WARNUNG,t); }
                    }
                }
            }
            Err(grund) => { ui.label(txt(format!("Stabilität offen · {grund}")).color(WARNUNG)); }
        }
    } else if ui.button("Lastfall für Stabilität wählen").clicked() {
        f.annahmen.knickfall=Some(fall.name.clone());
        f.reiter=Reiter::Annahmen;
        return None;
    }
    let ausgeglichen = (fall.last + fall.reaktion).abs() <= 1e-3 * fall.last.abs().max(1.);
    ui.label(
        txt(format!(
            "Lasten {} kN · Auflager {} kN · {}",
            komma(-fall.last, 1),
            komma(fall.reaktion, 1),
            if ausgeglichen {
                "im Gleichgewicht"
            } else {
                "nicht im Gleichgewicht"
            }
        ))
        .color(if ausgeglichen { GUT } else { RED }),
    );
    let mut zeilen: Vec<(&String, &Bauteilwert)> = fall.werte.iter().collect();
    zeilen.sort_by(|a, b| b.1.weg_mm.total_cmp(&a.1.weg_mm));
    let breite = ui.available_width() - 14.;
    let spalten = [breite - 200., 100., 100.];
    let zeile = |ui: &mut Ui, t: [RichText; 3], klick: bool| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.;
            let mut an = false;
            for (i, (t, b)) in t.into_iter().zip(spalten).enumerate() {
                let lage = if i == 0 {
                    Layout::left_to_right(Align::Center)
                } else {
                    Layout::right_to_left(Align::Center)
                };
                ui.allocate_ui_with_layout(vec2(b, ZEILE), lage, |ui| {
                    ui.set_min_size(vec2(b, ZEILE));
                    ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                    if i == 0 && klick {
                        an = ui.link(t).on_hover_text("Im Plan zeigen").clicked();
                    } else {
                        ui.label(t);
                    }
                });
            }
            an
        })
        .inner
    };
    zeile(
        ui,
        ["Bauteil", "Weg, mm", "Moment, kNm/m"].map(|t| txt(t).color(SUB)),
        false,
    );
    ScrollArea::vertical()
        .id_salt("tragwerkslauf.werte")
        .max_height((hoehe - 210.).max(ZEILE * 3.))
        .auto_shrink([false, true])
        .show_rows(ui, ZEILE, zeilen.len(), |ui, sichtbar| {
            for (key, w) in &zeilen[sichtbar] {
                let name = titel.get(*key).cloned().unwrap_or_else(|| (*key).clone());
                let t = [name, komma(w.weg_mm, 2), komma(w.moment_knm_m, 1)].map(txt);
                if zeile(ui, t, true) {
                    tat = Some(Tat::Zeigen((*key).clone()));
                }
            }
        });
    ui.separator();
    ui.label(
        txt(format!(
            "Lineare Rechnung mit {} Knoten und {} Elementen. Momente in Elementmitte.",
            e.knoten, e.elemente
        ))
        .color(SUB),
    );
    for (n, t) in [
        (
            e.ungeklaert.len(),
            "Wände ohne belegte Tragangabe, Zuordnung nur nach Dicke",
        ),
        (e.ecklager.len(), "freie Wandenden mit angenommenem Lager"),
    ] {
        if n > 0 {
            ui.label(txt(format!("{n} {t}")).color(WARNUNG));
        }
    }
    for t in &e.begruenung {
        ui.label(txt(format!("Zusätzlich zur Dachauflast: {t}")).color(SUB));
    }
    if !e.nicht_enthalten.is_empty() {
        let namen = e.nicht_enthalten.join(", ");
        ui.label(txt(format!("Nicht enthalten: {namen}")).color(WARNUNG));
    }
    tat
}
