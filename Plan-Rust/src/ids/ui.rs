//! Ergebnisliste der IDS-Prüfung. Gerechnet wird im Hintergrund, einmal je
//! IDS-Datei und Modellstand. Auswahl und Filter bleiben beim Zurückkehren.
use super::{
    anforderung::Ids,
    modell::Modell,
    pruefung::{pruefen, Ergebnis, Gesamt, Stand, Zeile},
};
use crate::app::{bold, txt, INK, RED, SOFT, SUB, TEAL, WHITE};
use eframe::egui::*;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};

const BERNSTEIN: Color32 = Color32::from_rgb(182, 90, 20);
const ZEILE: f32 = 38.;

pub(crate) enum Aktion {
    /// Bauteil in der 3D-Ansicht der Referenzen freistellen.
    Zeigen(String),
    /// Bauteil des eigenen Modells im Grundriss auswählen.
    Grundriss(String),
}
type Ziel = (u64, String);
type Auswahl = (usize, Option<usize>, String);
type Sicht = (Option<Stand>, Option<usize>, String);

#[derive(Default)]
pub(crate) struct Pruefung {
    datei: Option<(String, Arc<Ids>)>,
    nummer: u64,
    lauf: Option<Lauf>,
    ergebnis: Option<(Ziel, Result<Ergebnis, String>)>,
    filter: Option<Stand>,
    spec: Option<usize>,
    suche: String,
    auswahl: Option<Auswahl>,
    sicht: Option<(Sicht, Vec<usize>)>,
}
struct Lauf {
    ziel: Ziel,
    rx: mpsc::Receiver<Result<Ergebnis, String>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
fn farbe(s: Stand) -> Color32 {
    match s {
        Stand::Erfuellt => TEAL,
        Stand::Verletzt | Stand::Fehlt => RED,
        Stand::Ungeklaert => BERNSTEIN,
        Stand::NichtUnterstuetzt => SUB,
    }
}
fn gesamtfarbe(g: Gesamt) -> Color32 {
    match g {
        Gesamt::Erfuellt => TEAL,
        Gesamt::NichtErfuellt => RED,
        Gesamt::Unvollstaendig => BERNSTEIN,
        Gesamt::KeinBauteil => SUB,
    }
}
fn schluessel(z: &Zeile) -> Auswahl {
    (z.spec, z.regel, z.guid.clone())
}

fn gleich(a: &Auswahl, z: &Zeile) -> bool {
    a.0 == z.spec && a.1 == z.regel && a.2 == z.guid
}

impl Pruefung {
    pub(crate) fn laden(&mut self, name: &str, raw: &[u8]) -> Result<(), String> {
        let ids = Ids::lesen(raw)?;
        *self = Self {
            datei: Some((name.into(), Arc::new(ids))),
            nummer: self.nummer + 1,
            ..Default::default()
        };
        Ok(())
    }
    pub(crate) fn geladen(&self) -> bool {
        self.datei.is_some()
    }
    /// Eine Zeile je Ergebnis, sobald der Hintergrundlauf fertig ist.
    #[cfg(test)]
    pub(crate) fn kurzfassung(&self) -> Option<String> {
        let (_, ergebnis) = self.ergebnis.as_ref()?;
        Some(match ergebnis {
            Ok(e) => e
                .zeilen
                .iter()
                .map(|z| format!("{} {} {}", z.stand.text(), z.guid, z.text))
                .collect::<Vec<_>>()
                .join("\n"),
            Err(grund) => format!("Fehler: {grund}"),
        })
    }
    /// Hält Ergebnis und Quelle zusammen. Ein Wechsel bricht den alten Lauf ab.
    fn abgleichen(&mut self, c: &Context, fingerabdruck: &str, modell: &Arc<Modell>) {
        let Some((_, ids)) = &self.datei else { return };
        let ziel = (self.nummer, fingerabdruck.to_owned());
        if self.ergebnis.as_ref().is_some_and(|(z, _)| *z == ziel) {
            return;
        }
        if let Some(lauf) = self.lauf.as_ref().filter(|l| l.ziel == ziel) {
            let mut antwort = match lauf.rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => {
                    c.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                Err(_) => Err("Die Prüfung ist unterbrochen worden.".into()),
            };
            if let Ok(e) = &mut antwort {
                // Offene Punkte zuerst, sonst die Reihenfolge der IDS.
                e.zeilen
                    .sort_by_key(|z| Stand::ALLE.iter().position(|s| *s == z.stand));
            }
            self.lauf = None;
            self.sicht = None;
            self.ergebnis = Some((ziel, antwort));
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let (ids, modell, halt) = (ids.clone(), modell.clone(), stop.clone());
        std::thread::spawn(move || {
            let ergebnis =
                pruefen(&ids, &modell, &halt).ok_or_else(|| "Die Prüfung ist abgebrochen.".into());
            let _ = tx.send(ergebnis);
        });
        self.ergebnis = None;
        self.lauf = Some(Lauf { ziel, rx, stop });
        c.request_repaint_after(Duration::from_millis(30));
    }

    /// `quelle` ist der Fingerabdruck mit den Sachangaben der gewählten Datei.
    /// `eigenes` gilt für das offene Projekt. Nur dort gibt es einen Grundriss.
    pub(crate) fn ui(
        &mut self,
        ui: &mut Ui,
        quelle: Option<(&str, &Result<Arc<Modell>, String>)>,
        eigenes: bool,
    ) -> Option<Aktion> {
        let (name, ids) = match &self.datei {
            Some((name, ids)) => (name.clone(), ids.clone()),
            None => {
                ui.label(txt("Eine IDS-Datei laden oder eine Vorlage wählen."));
                return None;
            }
        };
        let titel = if ids.titel.is_empty() {
            &name
        } else {
            &ids.titel
        };
        ui.add(Label::new(bold(titel, 13.)).truncate())
            .on_hover_text(&name);
        let Some((fingerabdruck, modell)) = quelle else {
            ui.label(txt("Zum Prüfen eine Quelle laden."));
            return None;
        };
        let modell = match modell {
            Ok(m) => m,
            Err(grund) => {
                ui.label(
                    txt(format!(
                        "Die Eigenschaften dieser Quelle sind nicht lesbar. {grund}"
                    ))
                    .color(RED),
                );
                return None;
            }
        };
        self.abgleichen(ui.ctx(), fingerabdruck, modell);
        let Self {
            ergebnis,
            filter,
            spec,
            suche,
            auswahl,
            sicht,
            ..
        } = self;
        let ergebnis = match ergebnis {
            Some((_, Ok(e))) => &*e,
            Some((_, Err(grund))) => {
                ui.label(txt(grund.as_str()).color(RED));
                return None;
            }
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(txt("Anforderungen werden geprüft …"));
                });
                return None;
            }
        };
        uebersicht(ui, &ids, ergebnis, spec);
        ui.horizontal_wrapped(|ui| {
            let zahl = |s: Stand| match *spec {
                Some(i) => ergebnis.specs[i].anzahl(s),
                None => ergebnis.anzahl(s),
            };
            let alle = Stand::ALLE.iter().map(|s| zahl(*s)).sum::<usize>();
            ui.selectable_value(filter, None, format!("Alle {alle}"));
            for s in Stand::ALLE {
                let n = zahl(s);
                let text = RichText::new(format!("{} {n}", s.text())).color(farbe(s));
                ui.selectable_value(filter, Some(s), text);
            }
        });
        ui.add(
            TextEdit::singleline(suche)
                .hint_text("Bauteil, Klasse, GlobalId oder Eigenschaft suchen")
                .char_limit(200)
                .desired_width(f32::INFINITY),
        );
        let jetzt = (*filter, *spec, suche.trim().to_lowercase());
        if sicht.as_ref().is_none_or(|(alt, _)| *alt != jetzt) {
            let treffer = ergebnis
                .zeilen
                .iter()
                .enumerate()
                .filter(|(_, z)| {
                    jetzt.0.is_none_or(|s| s == z.stand)
                        && jetzt.1.is_none_or(|i| i == z.spec)
                        && (jetzt.2.is_empty()
                            || [&z.name, &z.klasse, &z.guid, &z.text]
                                .iter()
                                .any(|t| t.to_lowercase().contains(&jetzt.2)))
                })
                .map(|(i, _)| i)
                .collect();
            *sicht = Some((jetzt, treffer));
        }
        let treffer = sicht.as_ref().map_or(&[][..], |(_, t)| t.as_slice());
        if treffer.is_empty() {
            ui.label(txt("Kein Eintrag für diese Auswahl."));
        }
        let mut aktion = None;
        ScrollArea::vertical()
            .id_salt("ids_ergebnisse")
            .max_height(190.)
            .show_rows(ui, ZEILE, treffer.len(), |ui, bereich| {
                for z in treffer[bereich].iter().map(|i| &ergebnis.zeilen[*i]) {
                    let aktiv = auswahl.as_ref().is_some_and(|a| gleich(a, z));
                    let ort = if z.guid.is_empty() {
                        "Gesamte Datei"
                    } else if z.name.is_empty() {
                        z.klasse.as_str()
                    } else {
                        z.name.as_str()
                    };
                    let mut text = text::LayoutJob::default();
                    let font = crate::app::sem(12.);
                    let zeile = |farbe| text::TextFormat::simple(font.clone(), farbe);
                    text.append(z.stand.text(), 0., zeile(farbe(z.stand)));
                    text.append(ort, 8., zeile(INK));
                    text.append(
                        &z.text,
                        8.,
                        text::TextFormat::simple(FontId::proportional(12.), SUB),
                    );
                    if ui
                        .add_sized(
                            vec2(ui.available_width() - 5., ZEILE),
                            Button::new(text)
                                .fill(if aktiv { SOFT } else { WHITE })
                                .truncate(),
                        )
                        .on_hover_text(format!("{} · {ort}\n{}", z.stand.text(), z.text))
                        .clicked()
                    {
                        *auswahl = Some(schluessel(z));
                        if !z.guid.is_empty() {
                            aktion = Some(Aktion::Zeigen(z.guid.clone()));
                        }
                    }
                }
            });
        if ergebnis.gekuerzt {
            ui.label(
                txt("Die Liste ist gekürzt. Die Zahlen darüber zählen alle Ergebnisse.")
                    .color(BERNSTEIN),
            );
        }
        let gewaehlt = auswahl
            .as_ref()
            .and_then(|a| ergebnis.zeilen.iter().find(|z| gleich(a, z)));
        if let Some(z) = gewaehlt {
            ui.separator();
            aktion = einzelheiten(ui, &ids, z, eigenes).or(aktion);
        }
        aktion
    }
}
fn uebersicht(ui: &mut Ui, ids: &Ids, e: &Ergebnis, spec: &mut Option<usize>) {
    if spec.is_some_and(|i| i >= e.specs.len()) {
        *spec = None;
    }
    let teile = [
        Gesamt::NichtErfuellt,
        Gesamt::Unvollstaendig,
        Gesamt::KeinBauteil,
        Gesamt::Erfuellt,
    ];
    ui.horizontal_wrapped(|ui| {
        for g in teile {
            let n = e.specs.iter().filter(|s| s.gesamt == g).count();
            if n > 0 {
                ui.label(bold(format!("{n} {}", g.text()), 13.).color(gesamtfarbe(g)));
            }
        }
    });
    let gewaehlt = spec.map_or_else(
        || format!("Alle {} Spezifikationen", ids.specs.len()),
        |i| ids.specs[i].name.clone(),
    );
    ComboBox::from_id_salt("ids_spezifikation")
        .selected_text(gewaehlt)
        .width(ui.available_width() - 4.)
        .truncate()
        .show_ui(ui, |ui| {
            ui.selectable_value(spec, None, "Alle Spezifikationen");
            for (i, s) in ids.specs.iter().enumerate() {
                let text = format!("{} · {}", s.name, e.specs[i].gesamt.text());
                ui.selectable_value(spec, Some(i), text);
            }
        });
    if let Some(i) = *spec {
        let (soll, ist) = (&ids.specs[i], &e.specs[i]);
        ui.label(txt(format!(
            "{} · {} Bauteile betroffen · {}",
            soll.anzahl.text(),
            ist.betroffen,
            ist.gesamt.text()
        )));
        for text in soll.geltung.iter().map(|f| f.text()) {
            ui.label(txt(format!("Gilt für {text}")));
        }
        if !soll.beschreibung.is_empty() {
            ui.label(txt(soll.beschreibung.as_str()));
        }
        for h in &ist.hinweise {
            ui.label(txt(h.as_str()).color(BERNSTEIN));
        }
    }
    for h in &e.hinweise {
        ui.label(txt(h.as_str()).color(BERNSTEIN));
    }
}
fn einzelheiten(ui: &mut Ui, ids: &Ids, z: &Zeile, eigenes: bool) -> Option<Aktion> {
    let spec = &ids.specs[z.spec];
    let mut aktion = None;
    ui.label(bold(z.stand.text(), 13.).color(farbe(z.stand)));
    ui.label(txt(z.text.as_str()));
    ui.label(txt(format!("Spezifikation: {}", spec.name)));
    if let Some(r) = z.regel.map(|i| &spec.regeln[i]) {
        ui.label(txt(format!("{}: {}", r.anzahl.text(), r.forderung.text())));
        if !r.anweisung.is_empty() {
            ui.label(txt(format!("Hinweis aus der IDS: {}", r.anweisung)));
        }
    }
    if z.guid.is_empty() {
        return None;
    }
    ui.label(txt(format!("{} · {}", z.klasse, z.name)));
    ui.label(RichText::new(&z.guid).monospace().size(12.).color(SUB));
    ui.horizontal_wrapped(|ui| {
        if ui.button("In 3D freistellen").clicked() {
            aktion = Some(Aktion::Zeigen(z.guid.clone()));
        }
        if ui
            .add_enabled(eigenes, Button::new("Im Grundriss zeigen"))
            .on_disabled_hover_text("Nur Bauteile des offenen Projekts haben einen Grundriss.")
            .clicked()
        {
            aktion = Some(Aktion::Grundriss(z.guid.clone()));
        }
    });
    aktion
}
