//! Eingabemaske für einen [`Block`]. Eingaben bleiben Text, bis sie lesbar und
//! belegt sind. Warmwasser, Zirkulation, Entwässerung, Rückhaltung und
//! Versickerung nutzen dieselbe Maske.
use super::block::{beschriftung, Block, Form, Posten};
use super::editor::{feld, quellenfelder, wertzeile};
use super::felder::{eingabetext, lesen, Quellfelder, Wertfeld};
use super::{Angabe, Quelle, R};
use crate::app::{bold, txt, RED};
use eframe::egui::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq)]
struct Zeile {
    name: String,
    werte: BTreeMap<String, String>,
    quelle: Quellfelder,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Texte {
    werte: BTreeMap<String, Wertfeld>,
    posten: Vec<Zeile>,
    wahl: BTreeMap<String, String>,
    bezug: BTreeSet<String>,
}
impl Texte {
    /// Alle Schlüssel der Form sind von Anfang an vorhanden. Sonst sähe schon
    /// das Zeichnen wie eine Änderung aus.
    fn von(form: &Form, b: &Block) -> Self {
        let mut t = Self {
            bezug: b.bezug.clone(),
            ..Default::default()
        };
        for f in form.felder {
            let w = match b.angaben.get(f.key) {
                Some(a) => Wertfeld {
                    wert: eingabetext(a.wert),
                    quelle: Quellfelder::von(&a.quelle),
                },
                None => Wertfeld::default(),
            };
            t.werte.insert(f.key.to_string(), w);
        }
        for (key, _) in form.wahl {
            let wert = b.text(key).unwrap_or_default().to_string();
            t.wahl.insert(key.to_string(), wert);
        }
        for p in &b.posten {
            let mut z = Zeile::leer(form);
            z.name = p.name.clone();
            z.quelle = Quellfelder::von(&p.quelle);
            for (k, v) in &p.werte {
                z.werte.insert(k.clone(), eingabetext(*v));
            }
            t.posten.push(z);
        }
        t
    }
}
impl Zeile {
    fn leer(form: &Form) -> Self {
        let mut z = Self::default();
        for f in form.spalten {
            z.werte.insert(f.key.to_string(), String::new());
        }
        z
    }
}

/// Kennung und Beschriftung eines wählbaren Eintrags.
pub(crate) type Eintrag = (String, String);

#[derive(Default)]
pub(crate) struct Maske {
    ziel: Option<String>,
    texte: Texte,
    /// Texte nach dem Laden. Daran ist eine Änderung erkennbar.
    geladen: Texte,
    letzte: Option<Quelle>,
    pub fehler: Option<String>,
}
impl Maske {
    pub fn geaendert(&self) -> bool {
        self.texte != self.geladen
    }
    /// Aus dem aktuellen Stand füllen, sofern nichts eingetippt ist.
    pub fn nachladen(&mut self) {
        if !self.geaendert() {
            self.ziel = None;
        }
    }
    pub fn zuruecksetzen(&mut self) {
        self.texte = self.geladen.clone();
        self.fehler = None;
        self.ziel = None;
    }
    /// Nach der Aufnahme in den Entwurf gilt der neue Stand als geladen.
    pub fn abschliessen(&mut self) {
        self.geladen = self.texte.clone();
        self.fehler = None;
        self.ziel = None;
    }
    pub fn laden(&mut self, ziel: &str, form: &Form, b: Option<&Block>) {
        if self.ziel.as_deref() == Some(ziel) {
            return;
        }
        self.ziel = Some(ziel.to_string());
        self.texte = match b {
            Some(b) => Texte::von(form, b),
            None => Texte::von(form, &Block::default()),
        };
        self.geladen = self.texte.clone();
        self.fehler = None;
    }

    /// BIM-23: Bietet die unterste vollständige Quelle dieser Maske als
    /// „Letzte Quelle“ an. Für Masken ohne „Vormerken“.
    pub fn quelle_merken(&mut self, form: &Form) {
        let texte = form.felder.iter().filter_map(|f| self.texte.werte.get(f.key));
        self.letzte = texte.rev().find_map(|w| w.quelle.quelle("Quelle").ok());
    }

    /// Eingaben als geprüfter Block. Leere Felder ohne Quelle bleiben offen.
    pub fn block(&self, form: &Form) -> R<Block> {
        let mut out = Block::default();
        for f in form.felder {
            let Some(w) = self.texte.werte.get(f.key) else {
                continue;
            };
            if w.wert.trim().is_empty() && w.quelle.leer() {
                continue;
            }
            let angabe = Angabe {
                wert: lesen(&w.wert, &beschriftung(f))?,
                quelle: w.quelle.quelle(f.name)?,
            };
            out.angaben.insert(f.key.to_string(), angabe);
        }
        for z in &self.texte.posten {
            let name = z.name.trim().to_string();
            if name.is_empty() {
                return Err("Bezeichnung der Zeile eingeben.".into());
            }
            let mut werte = BTreeMap::new();
            for f in form.spalten {
                let t = z.werte.get(f.key).map(String::as_str).unwrap_or("");
                let v = lesen(t, &format!("{name} · {}", beschriftung(f)))?;
                werte.insert(f.key.to_string(), v);
            }
            let quelle = z.quelle.quelle(&name)?;
            out.posten.push(Posten {
                name,
                werte,
                quelle,
            });
        }
        for (k, t) in &self.texte.wahl {
            if !t.trim().is_empty() {
                out.wahl.insert(k.clone(), t.trim().to_string());
            }
        }
        out.bezug = self.texte.bezug.clone();
        out.pruefe(form, form.titel)?;
        Ok(out)
    }

    /// Felder der Form. `auswahl` nennt je Schlüssel die wählbaren Einträge.
    /// Ein Schlüssel ohne Einträge ist ein freier Text.
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        form: &Form,
        auswahl: &[(&str, Vec<Eintrag>)],
        bezuege: &[Eintrag],
    ) {
        let letzte = self.letzte.clone();
        let t = &mut self.texte;
        ui.label(bold(form.titel, 14.));
        for &(key, name) in form.wahl {
            let wert = t.wahl.entry(key.to_string()).or_default();
            let liste = auswahl.iter().find(|a| a.0 == key).map(|a| &a.1);
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(name, 12.5));
                match liste {
                    Some(liste) => wahlfeld(ui, (form.titel, key), wert, liste),
                    None => feld(ui, wert, name, 230.),
                }
            });
        }
        for f in form.felder {
            if let Some(w) = t.werte.get_mut(f.key) {
                let einheit = if f.einheit == "1" { "" } else { f.einheit };
                ui.push_id((form.titel, f.key), |ui| {
                    wertzeile(ui, f.name, einheit, w, letzte.as_ref());
                });
            }
        }
        if !form.spalten.is_empty() {
            ui.add_space(4.);
            ui.label(bold(form.liste, 12.5));
            let mut weg = None;
            for (n, z) in t.posten.iter_mut().enumerate() {
                ui.push_id((form.titel, "zeile", n), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        feld(ui, &mut z.name, "Bezeichnung", 130.);
                        for f in form.spalten {
                            ui.label(txt(beschriftung(f)));
                            let w = z.werte.entry(f.key.to_string()).or_default();
                            feld(ui, w, "offen", 56.);
                        }
                        if ui.button("Entfernen").clicked() {
                            weg = Some(n);
                        }
                    });
                    quellenfelder(ui, &mut z.quelle, letzte.as_ref());
                });
            }
            if let Some(n) = weg {
                t.posten.remove(n);
            }
            if ui.button("Zeile ergänzen").clicked() {
                t.posten.push(Zeile::leer(form));
            }
        }
        if !form.bezug.is_empty() {
            ui.add_space(4.);
            ui.label(bold(form.bezug, 12.5));
            if bezuege.is_empty() {
                ui.label(txt("Noch nichts vorhanden, das sich zuordnen lässt."));
            }
            // Entfernte Bezüge bleiben sichtbar und abwählbar.
            let mut alle: Vec<Eintrag> = bezuege.to_vec();
            for b in &t.bezug {
                if !bezuege.iter().any(|e| e.0 == *b) {
                    alle.push((b.clone(), format!("{b} · fehlt inzwischen")));
                }
            }
            for (k, name) in alle {
                let mut an = t.bezug.contains(&k);
                if ui.checkbox(&mut an, name).changed() {
                    if an {
                        t.bezug.insert(k);
                    } else {
                        t.bezug.remove(&k);
                    }
                }
            }
        }
    }

    /// Fehlermeldung, „Vormerken“ und „Zurücksetzen“. Liefert den geprüften
    /// Block, sobald er vorgemerkt werden soll.
    pub fn knoepfe(&mut self, ui: &mut Ui, form: &Form) -> Option<Block> {
        if let Some(e) = &self.fehler {
            ui.label(txt(e.as_str()).color(RED));
        }
        let neu = self.geaendert();
        let mut vormerken = false;
        let mut zurueck = false;
        ui.horizontal(|ui| {
            vormerken = ui
                .add_enabled(neu, Button::new("Vormerken"))
                .on_hover_text("Prüfen und in die Vorschau legen. Der Plan bleibt unverändert.")
                .on_disabled_hover_text("Noch keine Angabe geändert.")
                .clicked();
            zurueck = ui.add_enabled(neu, Button::new("Zurücksetzen")).clicked();
        });
        if zurueck {
            self.zuruecksetzen();
        }
        if !vormerken {
            return None;
        }
        match self.block(form) {
            Ok(b) => {
                let zeile = b.posten.last().map(|p| p.quelle.clone());
                let einzeln = b.angaben.values().next_back().map(|a| a.quelle.clone());
                if let Some(q) = zeile.or(einzeln) {
                    self.letzte = Some(q);
                }
                self.fehler = None;
                Some(b)
            }
            Err(e) => {
                self.fehler = Some(e);
                None
            }
        }
    }
}

fn wahlfeld(ui: &mut Ui, salz: (&str, &str), wert: &mut String, liste: &[Eintrag]) {
    let text = liste
        .iter()
        .find(|e| e.0 == *wert)
        .map_or("nicht gewählt", |e| e.1.as_str());
    ComboBox::from_id_salt(salz)
        .selected_text(text)
        .width(230.)
        .show_ui(ui, |ui| {
            ui.selectable_value(wert, String::new(), "nicht gewählt");
            for (k, name) in liste {
                ui.selectable_value(wert, k.clone(), name.as_str());
            }
        });
}
