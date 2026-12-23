//! Rechte Seite: Auswahl, Prüfergebnis und Varianten.
use super::super::rueckgabe::{Stand, Zeile};
use super::*;
use crate::app::{SUB, WARNUNG};
use eframe::egui::{Color32, Label, TextEdit};

fn farbe(s: Stand) -> Color32 {
    match s {
        Stand::Unveraendert => SUB,
        Stand::Geaendert => GUT,
        Stand::Fehlt => WARNUNG,
        Stand::Gesperrt => RED,
    }
}
fn absatz(ui: &mut Ui, t: impl Into<String>) {
    ui.add(Label::new(txt(t)).wrap());
}

impl Editor {
    pub(super) fn liste(&mut self, ui: &mut Ui, p: &Plan, w: f32, h: f32, tat: &mut Option<Tat>) {
        ScrollArea::vertical()
            .id_salt(("blender.liste", self.seite as u8))
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(w - 16.);
                match self.seite {
                    Seite::Abgeben => self.abgeben(ui),
                    Seite::Pruefen => self.pruefen(ui),
                    Seite::Varianten => self.varianten(ui, p, tat),
                }
            });
    }

    fn abgeben(&mut self, ui: &mut Ui) {
        ui.label(bold("Teile für Blender", 15.));
        if self.angebote.is_empty() {
            absatz(ui, "Im Projekt gibt es noch keine Freiformteile. Einen Körper aus einem Profil erzeugen oder im Standort eine Freiformreferenz einlesen.");
            return;
        }
        for a in &self.angebote {
            ui.horizontal(|ui| {
                let mut an = self.wahl.contains(&a.quelle);
                let ok = a.netz.is_ok();
                let kasten = ui.add_enabled_ui(ok, |ui| ui.checkbox(&mut an, "")).inner;
                if kasten.changed() {
                    if an {
                        self.wahl.insert(a.quelle.clone());
                    } else {
                        self.wahl.remove(&a.quelle);
                    }
                    self.fokus = Some(a.quelle.clone());
                }
                let aktiv = self.fokus.as_ref() == Some(&a.quelle);
                if ui.selectable_label(aktiv, &a.name).clicked() {
                    self.fokus = Some(a.quelle.clone());
                }
            });
            let art = match &a.netz {
                Ok(n) => format!(
                    "{} · {} · {} Dreiecke",
                    a.quelle.titel(),
                    a.ort,
                    n.flaechen.len()
                ),
                Err(e) => format!("{} · {e}", a.quelle.titel()),
            };
            absatz(ui, art);
        }
        ui.add_space(10.);
        ui.label(bold("In Blender", 14.));
        absatz(ui, "Beim Import und Export Vorwärts Y, Oben Z und Skalierung 1 einstellen. Materialien mit exportieren.");
        absatz(ui, "Objektnamen und das Objekt mit der Endung REF unverändert lassen. Daran erkennt PLAN die Teile, die Einheit und die Achsen.");
    }

    fn pruefen(&mut self, ui: &mut Ui) {
        let Some(q) = self.pruefung.clone() else {
            ui.label(bold("Rückgabe aus Blender", 15.));
            absatz(ui, "Die in Blender exportierte OBJ-Datei öffnen. PLAN vergleicht sie mit der Abgabe und zeigt die Unterschiede, bevor etwas übernommen wird.");
            return;
        };
        ui.label(bold(&q.datei, 15.));
        absatz(
            ui,
            format!(
                "Abgabe {} · {} geändert · {} unverändert · {} fehlen · {} gesperrt",
                q.abgabe,
                q.anzahl(Stand::Geaendert),
                q.anzahl(Stand::Unveraendert),
                q.anzahl(Stand::Fehlt),
                q.anzahl(Stand::Gesperrt)
            ),
        );
        for t in &q.sperren {
            ui.add(Label::new(bold(format!("Gesperrt · {t}"), 13.).color(RED)).wrap());
        }
        for t in &q.hinweise {
            ui.add(Label::new(txt(format!("Hinweis · {t}")).color(WARNUNG)).wrap());
        }
        ui.add_space(6.);
        for z in &q.zeilen {
            ui.horizontal(|ui| {
                if q.uebernehmbar(z.nr) {
                    let mut an = self.nehmen.contains(&z.nr);
                    if ui.checkbox(&mut an, "").changed() {
                        if an {
                            self.nehmen.insert(z.nr);
                        } else {
                            self.nehmen.remove(&z.nr);
                        }
                        self.nr = z.nr;
                    }
                }
                ui.label(bold(z.stand.titel(), 12.).color(farbe(z.stand)));
                if ui.selectable_label(self.nr == z.nr, &z.name).clicked() {
                    self.nr = z.nr;
                }
            });
            if self.nr == z.nr {
                ui.indent(("blender.zeile", z.nr), |ui| einzelheiten(ui, z));
            }
        }
    }

    fn varianten(&mut self, ui: &mut Ui, p: &Plan, tat: &mut Option<Tat>) {
        let a = &p.book.blender;
        ui.label(bold("Varianten", 15.));
        if a.varianten.is_empty() {
            absatz(
                ui,
                "Noch keine Variante. Sie entsteht aus einer geprüften Rückgabe.",
            );
        }
        for v in &a.varianten {
            ui.horizontal(|ui| {
                let mut an = v.sichtbar;
                if ui
                    .checkbox(&mut an, "")
                    .on_hover_text("Im 3D-Modell zeigen")
                    .changed()
                {
                    *tat = Some(Tat::Fach(Vorgang::Zeigen {
                        variante: v.id.clone(),
                        sichtbar: an,
                    }));
                }
                if ui
                    .selectable_label(self.variante == v.id, &v.name)
                    .clicked()
                {
                    self.variante = v.id.clone();
                    self.name = v.name.clone();
                }
            });
            if self.variante != v.id {
                continue;
            }
            ui.indent(("blender.variante", &v.id), |ui| {
                absatz(
                    ui,
                    format!(
                        "{} · aus {} vom {} · Abgabe {}",
                        v.quelle.titel(),
                        v.datei,
                        v.datum,
                        v.abgabe
                    ),
                );
                absatz(
                    ui,
                    format!(
                        "{} · {} Dreiecke",
                        v.netz.zustand().volumentext(),
                        v.netz.flaechen.len()
                    ),
                );
                ui.add(
                    TextEdit::singleline(&mut self.name)
                        .desired_width(300.)
                        .char_limit(120),
                );
                ui.horizontal(|ui| {
                    let neu = self.name.trim();
                    ui.add_enabled_ui(!neu.is_empty() && neu != v.name, |ui| {
                        if button(ui, 120., "Umbenennen", false).clicked() {
                            *tat = Some(Tat::Fach(Vorgang::Umbenennen {
                                variante: v.id.clone(),
                                name: neu.to_owned(),
                            }));
                        }
                    });
                    if button(ui, 110., "Entfernen", false).clicked() {
                        *tat = Some(Tat::Fach(Vorgang::Entfernen {
                            variante: v.id.clone(),
                        }));
                    }
                });
            });
        }
        ui.add_space(12.);
        ui.label(bold("Abgaben", 15.));
        if a.abgaben.is_empty() {
            absatz(ui, "Noch nichts an Blender abgegeben.");
        }
        for g in &a.abgaben {
            let n = a.varianten.iter().filter(|v| v.abgabe == g.id).count();
            absatz(
                ui,
                format!(
                    "{} vom {} · {} Teile · {n} Varianten",
                    g.id,
                    g.datum,
                    g.teile.len()
                ),
            );
            if n == 0
                && ui
                    .small_button("Abgabe entfernen")
                    .on_hover_text("Danach lässt sich diese Datei nicht mehr zurückgeben.")
                    .clicked()
            {
                *tat = Some(Tat::Fach(Vorgang::AbgabeEntfernen {
                    abgabe: g.id.clone(),
                }));
            }
        }
    }
}

fn einzelheiten(ui: &mut Ui, z: &Zeile) {
    for t in &z.fehler {
        ui.add(Label::new(txt(format!("Fehler · {t}")).color(RED)).wrap());
    }
    for t in &z.hinweise {
        ui.add(Label::new(txt(format!("Hinweis · {t}")).color(WARNUNG)).wrap());
    }
    if let Some(v) = &z.vergleich {
        absatz(ui, format!("Form {}", v.text()));
    }
    let Some(n) = &z.nachher else {
        absatz(ui, format!("Abgegeben: {}", z.vorher.volumentext()));
        return;
    };
    absatz(
        ui,
        format!("Volumen {} → {}", z.vorher.volumentext(), n.volumentext()),
    );
    absatz(
        ui,
        format!(
            "Oberfläche {} → {} m²",
            zahl(z.vorher.flaeche, 3),
            zahl(n.flaeche, 3)
        ),
    );
}
