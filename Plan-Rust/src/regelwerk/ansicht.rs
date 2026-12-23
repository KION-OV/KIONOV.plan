//! Arbeitsbereich „Regelprofile“: ansehen, wählen, einfrieren und sehen,
//! warum eine fachliche Freigabe gesperrt ist. Jede Änderung ist ein
//! [`Vorgang`] und lässt sich mit Strg+Z zurücknehmen.
use super::stand::{sperren, unterschiede};
use super::*;
use crate::app::{bold, txt, Plan, GUT, HAUPT, INK, PAPER, RED, SUB, TEAL, WARNUNG, WHITE};
use eframe::egui::*;
use std::io::Read;

mod detail;
mod rahmen;
use detail::{liste_profile, liste_staende, profil_detail, stand_detail};
use rahmen::{formular_ui, kopf};

#[derive(Clone, Copy, Default, PartialEq)]
enum Reiter {
    #[default]
    Profile,
    Staende,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    reiter: Reiter,
    /// Kennung und Fassung des angezeigten Profils.
    profil: Option<(String, String)>,
    stand: Option<u32>,
    /// Vorgang im Formular und sein Ausgangswert.
    pub(super) formular: Option<Vorgang>,
    start: Option<Vorgang>,
    verwerfen: bool,
    fehler: String,
}
impl Editor {
    /// Eingaben im Formular, die noch nicht übernommen sind.
    pub fn pending(&self) -> bool {
        self.open && self.formular != self.start
    }
    pub(super) fn beginnen(&mut self, v: Vorgang) {
        self.start = Some(v.clone());
        self.formular = Some(v);
        self.verwerfen = false;
        self.fehler.clear();
    }
    fn beenden(&mut self) {
        self.start = None;
        self.formular = None;
        self.verwerfen = false;
        self.fehler.clear();
    }
}

/// Was ein Klick in Liste oder Detail auslöst.
enum Tat {
    Sofort(Vec<Vorgang>),
    Formular(Vorgang),
    Oeffnen,
    Sichern(RuleProfile),
}

fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}
fn gruende(n: usize) -> String {
    if n == 1 {
        "1 Grund".into()
    } else {
        format!("{n} Gründe")
    }
}
/// Zustand eines Stands in Worten. Die Farbe ergänzt nur.
fn zustand(s: &Regelstand) -> (String, Color32) {
    let offen = s.sperren().len();
    match &s.freigabe {
        Some(f) if f.widerruf.is_some() => ("Freigabe widerrufen".into(), RED),
        Some(f) if offen == 0 => (
            format!("Freigegeben am {} durch {}", f.datum, f.person),
            GUT,
        ),
        _ if offen > 0 => (format!("Gesperrt · {}", gruende(offen)), WARNUNG),
        _ => ("Freigabefähig, noch nicht freigegeben".into(), TEAL),
    }
}

fn sperrliste(ui: &mut Ui, offen: &[Sperre], mit_profil: bool) {
    Frame::new()
        .fill(PAPER)
        .corner_radius(9)
        .inner_margin(12)
        .show(ui, |ui| {
            if offen.is_empty() {
                ui.label(bold("Keine Sperrgründe", 15.).color(GUT));
                ui.label(txt(
                    "Alle Angaben sind belegt. Die Freigabe entscheidet eine zuständige Person.",
                ));
                return;
            }
            ui.label(
                bold(
                    format!("Fachliche Freigabe gesperrt · {}", gruende(offen.len())),
                    15.,
                )
                .color(WARNUNG),
            );
            for s in offen {
                ui.add_space(4.);
                let text = if mit_profil {
                    s.zeile()
                } else {
                    s.text.clone()
                };
                ui.label(RichText::new(text).size(14.).color(INK));
                ui.label(txt(s.abhilfe));
            }
        });
}

/// Liste und Detail nebeneinander, im schmalen Fenster untereinander.
fn spalten(ui: &mut Ui, w: f32, h: f32, liste: impl FnOnce(&mut Ui), detail: impl FnOnce(&mut Ui)) {
    let scroll = |salt: &'static str, h: f32| {
        ScrollArea::vertical()
            .id_salt(salt)
            .max_height(h)
            .auto_shrink([false, false])
    };
    if w < 860. {
        let oben = (h * 0.38).max(110.);
        scroll("regel-liste", oben).show(ui, liste);
        ui.separator();
        scroll("regel-detail", (h - oben - 12.).max(150.)).show(ui, detail);
        return;
    }
    let links = 330.;
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(links, h), Layout::top_down(Align::Min), |ui| {
            ui.set_width(links);
            scroll("regel-liste", h).show(ui, liste);
        });
        ui.add_space(16.);
        let rechts = w - links - 32.;
        ui.allocate_ui_with_layout(vec2(rechts, h), Layout::top_down(Align::Min), |ui| {
            ui.set_width(rechts);
            scroll("regel-detail", h).show(ui, detail);
        });
    });
}

fn profile_ui(ui: &mut Ui, w: f32, h: f32, rw: &Regelwerk, e: &mut Editor) -> Option<Tat> {
    let mut tat = None;
    let mut wahl = None;
    let gezeigt = e
        .profil
        .as_ref()
        .and_then(|(k, f)| rw.profil(k, f))
        .or_else(|| rw.profile.first());
    spalten(
        ui,
        w,
        (h - 48.).max(200.),
        |ui| wahl = liste_profile(ui, rw, gezeigt),
        |ui| match gezeigt {
            Some(p) => tat = profil_detail(ui, rw, p),
            None => {
                ui.label(bold("Noch keine Regelprofile", 16.));
                ui.label(
                    "Ein Profil verweist auf ein Regelwerk und nennt Quelle, Lizenz, Gebiet, \
                     Gültigkeit, Prüfmethode, Ausnahmen und Zuständigkeit.",
                );
                ui.label(txt(
                    "Öffne eine Profildatei oder sieh dir die synthetischen Beispiele an.",
                ));
            }
        },
    );
    if wahl.is_some() {
        e.profil = wahl;
    }
    ui.horizontal_wrapped(|ui| {
        let ohne = rw.auswahl.is_empty();
        let grund = if ohne {
            "Zuerst mindestens ein Profil für das Projekt wählen."
        } else {
            "Der letzte Regelstand enthält bereits genau diese Auswahl."
        };
        let bereit = !ohne && (rw.aktuell().is_none() || rw.abweichend());
        if ui
            .add_enabled(bereit, knopf("Regelstand einfrieren …", true))
            .on_disabled_hover_text(grund)
            .clicked()
        {
            tat = Some(Tat::Formular(formular::einfrieren()));
        }
        if ui.add(knopf("Profil öffnen …", false)).clicked() {
            tat = Some(Tat::Oeffnen);
        }
        let mut neu: Vec<Vorgang> = beispiele::profile()
            .into_iter()
            .filter(|p| rw.profil(&p.kennung, &p.fassung).is_none())
            .map(|p| Vorgang::Aufnehmen {
                profil: Box::new(p),
            })
            .collect();
        if !neu.is_empty() && ui.add(knopf("Beispielprofile laden", false)).clicked() {
            if rw.bezug == Projektbezug::default() {
                neu.push(Vorgang::Bezug {
                    bezug: beispiele::bezug(),
                });
            }
            tat = Some(Tat::Sofort(neu));
        }
        if !bereit {
            ui.label(txt(grund));
        }
    });
    tat
}

fn staende_ui(ui: &mut Ui, w: f32, h: f32, rw: &Regelwerk, e: &mut Editor) -> Option<Tat> {
    let mut tat = None;
    let mut wahl = None;
    let gezeigt = e.stand.and_then(|n| rw.stand(n)).or_else(|| rw.aktuell());
    spalten(
        ui,
        w,
        h,
        |ui| wahl = liste_staende(ui, rw, gezeigt),
        |ui| match gezeigt {
            Some(s) => tat = stand_detail(ui, rw, s),
            None => {
                ui.label(bold("Noch kein Regelstand", 16.));
                ui.label("Wähle unter „Profile“ die Regeln für das Projekt und friere sie ein.");
            }
        },
    );
    if wahl.is_some() {
        e.stand = wahl;
    }
    tat
}

fn oeffnen(pfad: &std::path::Path) -> R<Vorgang> {
    let mut bytes = Vec::new();
    std::fs::File::open(pfad)
        .and_then(|f| {
            f.take(super::profil::DATEI as u64 + 1)
                .read_to_end(&mut bytes)
        })
        .map_err(|e| e.to_string())?;
    RuleProfile::lesen(&bytes).map(|p| Vorgang::Aufnehmen {
        profil: Box::new(p),
    })
}
fn sichern(pfad: &std::path::Path, p: &RuleProfile) -> R<()> {
    crate::dateien::publish(pfad, &p.schreiben()?, |b| {
        if RuleProfile::lesen(b)? == *p {
            Ok(())
        } else {
            Err("Das gesicherte Regelprofil stimmt nicht überein.".into())
        }
    })
}

impl Plan {
    pub(crate) fn open_regeln(&mut self) {
        if !self.regeln.open {
            self.regeln = Editor {
                open: true,
                ..Default::default()
            };
        }
    }
    pub(crate) fn regeln_ui(&mut self, c: &Context) {
        if !self.regeln.open {
            return;
        }
        let mut e = std::mem::take(&mut self.regeln);
        let id = Id::new("regelwerk");
        let w = crate::bereich::breite(c, 600.);
        let h = crate::bereich::hoehe(c, id, 120., 300.);
        let mut tat = None;
        let mut zu = false;
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(w);
            let rw = &self.book.regelwerk;
            zu = kopf(ui, c, rw, &mut e);
            ui.separator();
            tat = if e.formular.is_some() {
                formular_ui(ui, h, rw, &mut e).map(|v| Tat::Sofort(vec![v]))
            } else {
                match e.reiter {
                    Reiter::Profile => profile_ui(ui, w, h, rw, &mut e),
                    Reiter::Staende => staende_ui(ui, w, h, rw, &mut e),
                }
            };
            if !e.fehler.is_empty() {
                ui.label(RichText::new(e.fehler.as_str()).size(14.).color(RED));
            }
        });
        if let Some(t) = tat {
            if let Err(f) = self.regeln_tat(&mut e, t) {
                e.fehler = f;
            }
        }
        if zu || antwort.should_close() {
            if e.pending() {
                e.verwerfen = true;
            } else {
                return;
            }
        }
        self.regeln = e;
    }
    fn regeln_tat(&mut self, e: &mut Editor, tat: Tat) -> R<()> {
        let liste = match tat {
            Tat::Formular(v) => {
                e.beginnen(v);
                return Ok(());
            }
            Tat::Sichern(p) => {
                let ziel = rfd::FileDialog::new()
                    .add_filter("Regelprofil", &["json"])
                    .set_file_name(format!("{}.regelprofil.json", p.kennung))
                    .save_file();
                if let Some(pfad) = ziel {
                    sichern(&pfad, &p)?;
                    self.note("Regelprofil gesichert.", false);
                }
                return Ok(());
            }
            Tat::Oeffnen => {
                let quelle = rfd::FileDialog::new()
                    .add_filter("Regelprofil", &["json"])
                    .pick_file();
                match quelle {
                    Some(pfad) => vec![oeffnen(&pfad)?],
                    None => return Ok(()),
                }
            }
            Tat::Sofort(liste) => liste,
        };
        self.regelwerk_ausfuehren(&liste)?;
        e.beenden();
        match liste.last() {
            Some(Vorgang::Einfrieren { .. }) => {
                e.reiter = Reiter::Staende;
                e.stand = self.book.regelwerk.aktuell().map(|s| s.nummer);
            }
            Some(Vorgang::Aufnehmen { profil }) => {
                e.profil = Some((profil.kennung.clone(), profil.fassung.clone()));
            }
            _ => {}
        }
        Ok(())
    }
}
