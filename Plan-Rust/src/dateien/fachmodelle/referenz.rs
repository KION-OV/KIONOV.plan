//! KOD-03 · Referenzstände im Dialog „Fachmodelle“. Jede Zeile zeigt, ob die
//! verknüpfte Quelle noch zum freigegebenen Stand passt. Externe Dateien werden
//! außerhalb der Oberfläche gelesen.
use super::*;
use crate::modellkern::fachstand::{
    ausrichtung::{ausrichten, zahl, Ausrichtung, Toleranz},
    referenz::{
        bewerten, ist_projekt, quelle_pruefen, Quelle, Quellzustand, Referenzstand, Zustand,
        OHNE_BEZUG,
    },
};
use std::{
    collections::BTreeMap,
    sync::mpsc::{channel, Receiver, TryRecvError},
};

type Befunde = Vec<(Fachmodell, Quellzustand)>;
/// So viele Gründe zeigt eine Zeile. Der Rest wird gezählt.
const GRUENDE: usize = 6;

#[derive(Default)]
pub(super) struct Referenzen {
    pub formular: Option<Formular>,
    befunde: BTreeMap<Fachmodell, Quellzustand>,
    vergleich: Option<Receiver<Befunde>>,
    pruefung: Option<Receiver<Res<Quelle>>>,
}
#[derive(Default)]
pub(super) struct Formular {
    datei: Option<PathBuf>,
    bericht: Option<PathBuf>,
    lage: String,
    hoehe: String,
    beleg: String,
    ergebnis: Option<Res<Quelle>>,
}
pub(super) enum Wunsch {
    ImProjekt,
    Formular,
    Datei,
    Bericht,
    Pruefen,
    Verknuepfen,
    Abbrechen,
    Loesen,
    Vergleichen,
}
fn millimeter(s: &str) -> f64 {
    s.trim().replace(',', ".").parse().unwrap_or(f64::NAN)
}
impl Formular {
    fn toleranz(&self) -> Toleranz {
        Toleranz {
            lage_mm: millimeter(&self.lage),
            hoehe_mm: millimeter(&self.hoehe),
            beleg: self.beleg.trim().into(),
        }
    }
    fn bereit(&self) -> bool {
        self.datei
            .as_deref()
            .is_some_and(|d| ist_projekt(d) || self.bericht.is_some())
    }
}
fn dateiname(p: Option<&PathBuf>) -> String {
    p.and_then(|p| p.file_name())
        .map_or("noch nicht gewählt".into(), |n| {
            n.to_string_lossy().into_owned()
        })
}
fn lagetext(a: &Ausrichtung) -> String {
    let [x, y, z] = a.versatz.map(|n| zahl(n, 3));
    format!(
        "Nullpunkt der Quelle im Projekt: X {x} m, Y {y} m, Z {z} m. Drehung {}°. Maßstab {}. Kontrollpunkte: {}. Größte Abweichung: Lage {} mm, Höhe {} mm.",
        zahl(a.drehung, 4),
        zahl(a.faktor, 6),
        a.kontrollen,
        zahl(a.lage_mm, 1),
        zahl(a.hoehe_mm, 1)
    )
}
fn gruende_ui(ui: &mut Ui, gruende: &[String], farbe: Color32) {
    for g in gruende.iter().take(GRUENDE) {
        ui.label(txt(format!("• {g}")).color(farbe));
    }
    if gruende.len() > GRUENDE {
        ui.label(txt(format!("und {} weitere", gruende.len() - GRUENDE)).color(farbe));
    }
}
fn quellentext(r: &Referenzstand) -> String {
    let kurz: String = r.fingerabdruck().chars().take(12).collect();
    match &r.quelle {
        Some(q) => format!(
            "Stand {} · Quelle „{}“ · Fingerabdruck {kurz}",
            r.freigabe, q.datei.name
        ),
        None => format!(
            "Stand {} · in diesem Projekt geführt · Fingerabdruck {kurz}",
            r.freigabe
        ),
    }
}
impl Plan {
    /// Vergleicht die verknüpften Quellen. Ohne `alle` nur Dateien unterhalb
    /// des Projektordners. Andere Orte erst auf ausdrücklichen Wunsch.
    pub(super) fn quellen_vergleichen(&mut self, alle: bool) {
        let Some(projekt) = self.files.project_path().map(Path::to_path_buf) else {
            return;
        };
        let r = &mut self.files.fach.referenz;
        r.befunde.clear();
        r.vergleich = None;
        let Some(Ok(Some(u))) = &self.files.fach.lage else {
            return;
        };
        let liste: Vec<(Fachmodell, Quelle)> = u
            .faecher
            .iter()
            .filter_map(|l| Some((l.fach, l.referenz.as_ref()?.quelle.clone()?)))
            .filter(|(_, q)| alle || q.innen())
            .collect();
        if liste.is_empty() {
            return;
        }
        let (senden, empfang) = channel();
        std::thread::spawn(move || {
            let befunde: Befunde = liste
                .into_iter()
                .map(|(fach, q)| (fach, quelle_pruefen(&projekt, &q)))
                .collect();
            let _ = senden.send(befunde);
        });
        self.files.fach.referenz.vergleich = Some(empfang);
    }
    /// Holt fertige Ergebnisse ab, ohne die Oberfläche anzuhalten.
    pub(super) fn quellen_abholen(&mut self, c: &Context) {
        let r = &mut self.files.fach.referenz;
        let stand = r.vergleich.as_ref().map(Receiver::try_recv);
        match stand {
            Some(Ok(befunde)) => {
                r.befunde.extend(befunde);
                r.vergleich = None;
            }
            Some(Err(TryRecvError::Disconnected)) => r.vergleich = None,
            _ => {}
        }
        let stand = r.pruefung.as_ref().map(Receiver::try_recv);
        let ergebnis = match stand {
            Some(Ok(q)) => Some(q),
            Some(Err(TryRecvError::Disconnected)) => {
                Some(Err("Die Prüfung der Quelle wurde unterbrochen.".into()))
            }
            _ => None,
        };
        if let Some(e) = ergebnis {
            r.pruefung = None;
            if let Some(f) = &mut r.formular {
                f.ergebnis = Some(e);
            }
        }
        if r.vergleich.is_some() || r.pruefung.is_some() {
            c.request_repaint_after(Duration::from_millis(100));
        }
    }
    fn referenz_setzen(&mut self, quelle: Option<Quelle>) -> Res<()> {
        let r = self
            .files
            .fach
            .zugriff
            .as_mut()
            .ok_or("Für dieses Projekt wird kein Schreibrecht gehalten.")?
            .referenz_setzen(quelle)?;
        self.note(
            format!("Referenzstand verknüpft. {}.", quellentext(&r)),
            false,
        );
        Ok(())
    }
    pub(super) fn referenz_ausfuehren(&mut self, w: Wunsch) {
        self.files.fach.fehler.clear();
        let ergebnis = match w {
            Wunsch::Formular => {
                self.files.fach.referenz.formular = Some(Formular::default());
                return;
            }
            Wunsch::Abbrechen => {
                self.files.fach.referenz.formular = None;
                self.files.fach.referenz.pruefung = None;
                return;
            }
            Wunsch::Vergleichen => {
                self.quellen_vergleichen(true);
                return;
            }
            Wunsch::Datei | Wunsch::Bericht => {
                let bericht = matches!(w, Wunsch::Bericht);
                let mut wahl = rfd::FileDialog::new();
                if bericht {
                    wahl = wahl.add_filter("Vermessungsbericht", &["json"]);
                }
                if let (Some(p), Some(f)) =
                    (wahl.pick_file(), &mut self.files.fach.referenz.formular)
                {
                    let ziel = if bericht {
                        &mut f.bericht
                    } else {
                        &mut f.datei
                    };
                    *ziel = Some(p);
                    f.ergebnis = None;
                }
                return;
            }
            Wunsch::Pruefen => {
                self.quelle_lesen();
                return;
            }
            Wunsch::Verknuepfen => {
                let quelle = self
                    .files
                    .fach
                    .referenz
                    .formular
                    .as_ref()
                    .and_then(|f| f.ergebnis.as_ref())
                    .and_then(|e| e.as_ref().ok())
                    .cloned();
                match quelle {
                    Some(q) => self.referenz_setzen(Some(q)),
                    None => Err("Bitte zuerst die Quelle prüfen.".into()),
                }
            }
            Wunsch::ImProjekt => self.referenz_setzen(None),
            Wunsch::Loesen => match &mut self.files.fach.zugriff {
                Some(z) => z.referenz_loesen(),
                None => Err("Für dieses Projekt wird kein Schreibrecht gehalten.".into()),
            },
        };
        let gelungen = ergebnis.is_ok();
        self.files.fach.fehler = ergebnis.err().unwrap_or_default();
        self.fachmodelle_lesen();
        if gelungen {
            self.files.fach.referenz.formular = None;
            // Das Verknüpfen hat die eigene Quelle gerade erst verglichen.
            if let Some(z) = &self.files.fach.zugriff {
                let fach = z.fach();
                self.files
                    .fach
                    .referenz
                    .befunde
                    .insert(fach, Quellzustand::Gleich);
            }
        }
    }
    fn quelle_lesen(&mut self) {
        let Some(projekt) = self.files.project_path().map(Path::to_path_buf) else {
            return;
        };
        let r = &mut self.files.fach.referenz;
        let Some(f) = &mut r.formular else {
            return;
        };
        let Some(datei) = f.datei.clone() else {
            return;
        };
        let (bericht, toleranz) = (f.bericht.clone(), f.toleranz());
        f.ergebnis = None;
        let (senden, empfang) = channel();
        std::thread::spawn(move || {
            let _ = senden.send(Quelle::lesen(
                &projekt,
                &datei,
                bericht.as_deref(),
                toleranz,
            ));
        });
        r.pruefung = Some(empfang);
    }
    /// Zustand des Referenzstands unter der Zeile eines Fachmodells.
    pub(super) fn referenz_ui(
        &self,
        ui: &mut Ui,
        u: &Uebersicht,
        l: &Lage,
        eigen: bool,
        formular: &mut Option<Formular>,
        wunsch: &mut Option<super::Wunsch>,
    ) {
        let buehne = &self.files.fach.referenz;
        let mut gewaehlt = None;
        match &l.referenz {
            None => {
                ui.label(txt("Kein Referenzstand verknüpft."));
            }
            Some(r) => {
                let b = bewerten(r, l, u.bezug.as_ref(), buehne.befunde.get(&l.fach));
                let (titel, farbe) = match b.zustand {
                    Zustand::Aktuell => ("Referenzstand aktuell", TEAL),
                    Zustand::Ungeprueft if buehne.vergleich.is_some() => {
                        ("Referenzstand wird geprüft …", SUB)
                    }
                    Zustand::Ungeprueft => ("Referenzstand nicht geprüft", WARNUNG),
                    Zustand::Veraltet => ("Referenzstand veraltet", WARNUNG),
                    Zustand::Blockiert => ("Referenzstand blockiert", RED),
                };
                ui.label(bold(titel, 13.).color(farbe));
                ui.label(txt(quellentext(r)));
                gruende_ui(ui, &b.gruende, farbe);
                if let Some(a) = &b.ausrichtung {
                    ui.label(txt(lagetext(a)));
                }
                let offen = !buehne.befunde.contains_key(&l.fach);
                if r.quelle.is_some()
                    && offen
                    && buehne.vergleich.is_none()
                    && ui.button("Quelle vergleichen").clicked()
                {
                    gewaehlt = Some(Wunsch::Vergleichen);
                }
            }
        }
        if eigen {
            if let Some(f) = formular {
                self.formular_ui(ui, u, f, &mut gewaehlt);
            } else if l.offen || self.dirty() {
                ui.label(txt("Verknüpfen lässt sich nur ein veröffentlichter Stand."));
            } else {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("Diesen Stand verknüpfen")
                        .on_hover_text("Das Fachmodell wird direkt in diesem Projekt geführt.")
                        .clicked()
                    {
                        gewaehlt = Some(Wunsch::ImProjekt);
                    }
                    if ui
                        .button("Mit externer Quelle verknüpfen …")
                        .on_hover_text("Datei des Fachplaners mit eigenem Nullpunkt")
                        .clicked()
                    {
                        gewaehlt = Some(Wunsch::Formular);
                    }
                    if l.referenz.is_some() && ui.button("Verknüpfung lösen").clicked() {
                        gewaehlt = Some(Wunsch::Loesen);
                    }
                });
            }
        }
        if let Some(w) = gewaehlt {
            *wunsch = Some(super::Wunsch::Referenz(w));
        }
    }
    fn formular_ui(
        &self,
        ui: &mut Ui,
        u: &Uebersicht,
        f: &mut Formular,
        wunsch: &mut Option<Wunsch>,
    ) {
        let laeuft = self.files.fach.referenz.pruefung.is_some();
        ui.add_space(6.);
        ui.label(bold("Externe Quelle", 14.));
        ui.add_enabled_ui(!laeuft, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Quelldatei wählen …").clicked() {
                    *wunsch = Some(Wunsch::Datei);
                }
                ui.label(txt(dateiname(f.datei.as_ref())));
            });
            if f.datei.as_deref().is_some_and(ist_projekt) {
                ui.label(txt(
                    "Nullpunkt und Kontrollpunkte stammen aus der Vermessung dieser Projektdatei.",
                ));
            } else {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("Vermessungsbericht wählen …")
                        .on_hover_text("„Vermessung.json“ aus Grundstück → Vermessung → Bericht sichern. Der Bericht muss den Nullpunkt der Quelle beschreiben.")
                        .clicked()
                    {
                        *wunsch = Some(Wunsch::Bericht);
                    }
                    ui.label(txt(dateiname(f.bericht.as_ref())));
                });
            }
            let mut neu = false;
            ui.horizontal_wrapped(|ui| {
                ui.label(txt("Zulässige Abweichung: Lage"));
                neu |= ui
                    .add(TextEdit::singleline(&mut f.lage).desired_width(56.))
                    .changed();
                ui.label(txt("mm, Höhe"));
                neu |= ui
                    .add(TextEdit::singleline(&mut f.hoehe).desired_width(56.))
                    .changed();
                ui.label(txt("mm"));
            });
            neu |= ui
                .add(
                    TextEdit::singleline(&mut f.beleg)
                        .desired_width(f32::INFINITY)
                        .char_limit(180)
                        .hint_text("Woher stammt die zulässige Abweichung?"),
                )
                .changed();
            if neu {
                f.ergebnis = None;
            }
        });
        let mut passt = false;
        match &f.ergebnis {
            None if laeuft => {
                ui.label(txt("Quelle wird gelesen …"));
            }
            None => {}
            Some(Err(e)) => {
                ui.label(txt(e).color(RED));
            }
            Some(Ok(q)) => {
                let ergebnis = match &u.bezug {
                    Some(p) => ausrichten(&q.bezug, p, &q.toleranz),
                    None => Err(vec![OHNE_BEZUG.into()]),
                };
                match ergebnis {
                    Ok(a) => {
                        passt = true;
                        ui.label(bold("Ausrichtung passt", 13.).color(TEAL));
                        ui.label(txt(lagetext(&a)));
                    }
                    Err(g) => {
                        ui.label(bold("Blockiert", 13.).color(RED));
                        gruende_ui(ui, &g, RED);
                    }
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            if passt {
                if button(ui, 150., "Verknüpfen", true).clicked() {
                    *wunsch = Some(Wunsch::Verknuepfen);
                }
            } else {
                ui.add_enabled_ui(f.bereit() && !laeuft, |ui| {
                    if button(ui, 150., "Quelle prüfen", true).clicked() {
                        *wunsch = Some(Wunsch::Pruefen);
                    }
                });
            }
            if ui.button("Abbrechen").clicked() {
                *wunsch = Some(Wunsch::Abbrechen);
            }
        });
    }
}
