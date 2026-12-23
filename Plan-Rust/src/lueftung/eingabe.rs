//! Eingabefelder eines Raums: Zu- und Abluft mit Quelle, Überströmwege über
//! Türen, offene Verbindungen und die Zuordnung verwaister Eingaben.
use super::auftrag::Auftrag;
use super::fenster::{Bild, Tat};
use super::grundlage::Raumort;
use super::*;
use crate::app::{bold, txt, RED, WARNUNG};
use eframe::egui::*;

#[derive(Default)]
pub(super) struct Felder {
    /// Raum, zu dem die Texte gehören.
    raum: Option<String>,
    pub zu: String,
    pub ab: String,
    pub titel: String,
    pub stand: String,
    /// Texte nach dem Laden. Daran ist eine Änderung erkennbar.
    geladen: [String; 4],
    /// Eingetippte Menge je bestehendem Weg.
    wegmengen: BTreeMap<u32, String>,
    tuer: Option<u32>,
    offener_name: String,
    offenes_ziel: Option<String>,
    herein: bool,
    neue_menge: String,
    ersatz: Option<String>,
    fehler: Option<String>,
}

/// Menge in m³/h. Leer heißt offen. Ein Punkt wird abgelehnt, weil „1.200“
/// sonst als 1,2 gelesen würde.
pub(super) fn menge_lesen(t: &str) -> R<Option<f64>> {
    let t = t.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if t.contains('.') {
        return Err(
            "Menge mit Komma und ohne Tausenderpunkt eingeben, etwa 1200 oder 42,5.".into(),
        );
    }
    match t.replace(',', ".").parse::<f64>() {
        Ok(v) if (0.0..=GRENZE).contains(&v) => Ok(Some(v)),
        _ => Err("Luftmenge ab 0 m³/h als Zahl eingeben.".into()),
    }
}
/// Ungerundet, damit ein erneutes Lesen denselben Wert ergibt.
fn eingabetext(s: &Option<Sollwert>) -> String {
    s.as_ref()
        .map(|s| s.wert.to_string().replace('.', ","))
        .unwrap_or_default()
}

impl Felder {
    /// Beim nächsten Bild aus dem aktuellen Stand füllen.
    pub fn neu_laden(&mut self) {
        self.raum = None;
    }
    pub fn laden(&mut self, key: &str, luft: &Lueftung) {
        if self.raum.as_deref() == Some(key) {
            return;
        }
        let e = luft.raeume.get(key);
        self.raum = Some(key.into());
        self.zu = e.map(|e| eingabetext(&e.zuluft)).unwrap_or_default();
        self.ab = e.map(|e| eingabetext(&e.abluft)).unwrap_or_default();
        // Ohne eigene Quelle bleibt die zuletzt getippte sichtbar stehen.
        if let Some(s) = e.and_then(|e| e.zuluft.as_ref().or(e.abluft.as_ref())) {
            self.titel = s.quelle.titel.clone();
            self.stand = s.quelle.stand.clone();
        }
        self.geladen = self.texte();
        self.wegmengen.clear();
        self.tuer = None;
        self.offener_name.clear();
        self.offenes_ziel = None;
        self.herein = false;
        self.neue_menge.clear();
        self.ersatz = None;
        self.fehler = None;
    }
    fn texte(&self) -> [String; 4] {
        [&self.zu, &self.ab, &self.titel, &self.stand].map(|t| t.trim().to_owned())
    }
    fn quelle(&self) -> Quelle {
        Quelle {
            titel: self.titel.trim().into(),
            stand: self.stand.trim().into(),
        }
    }
    /// Nur geänderte Mengen erhalten die Quelle aus dem Feld. Ist allein die
    /// Quelle neu, gilt sie für beide vorhandenen Mengen.
    pub fn raum_auftrag(&self, key: &str) -> R<Auftrag> {
        let (zu, ab) = (menge_lesen(&self.zu)?, menge_lesen(&self.ab)?);
        let jetzt = self.texte();
        let neu = [0_usize, 1].map(|i| jetzt[i] != self.geladen[i]);
        for i in [0_usize, 1] {
            if jetzt[i].is_empty() && !self.geladen[i].is_empty() {
                return Err(
                    "Eine vorhandene Menge lässt sich ändern oder mit „Raum leeren“ entfernen."
                        .into(),
                );
            }
        }
        let quelle_neu = jetzt[2..] != self.geladen[2..];
        let nur_quelle = quelle_neu && neu == [false, false];
        let (zuluft, abluft) = (
            zu.filter(|_| neu[0] || nur_quelle),
            ab.filter(|_| neu[1] || nur_quelle),
        );
        if zuluft.is_none() && abluft.is_none() {
            return Err("Zuluft oder Abluft eingeben oder ändern.".into());
        }
        let quelle = self.quelle();
        quelle.pruefe()?;
        Ok(Auftrag::Raum {
            raum: key.into(),
            zuluft,
            abluft,
            quelle,
        })
    }
    /// Menge eines Wegs mit Quelle. Ohne Menge entfällt auch die Quelle.
    fn belegt(&self, text: &str) -> R<(Option<f64>, Option<Quelle>)> {
        let menge = menge_lesen(text)?;
        let quelle = menge.map(|_| self.quelle());
        if let Some(q) = &quelle {
            q.pruefe()?;
        }
        Ok((menge, quelle))
    }
    fn senden(&mut self, a: R<Auftrag>, taten: &mut Vec<Tat>) {
        match a {
            Ok(a) => {
                self.fehler = None;
                taten.push(Tat::Vormerken(a));
            }
            Err(e) => self.fehler = Some(e),
        }
    }
}

fn feld(ui: &mut Ui, text: &mut String, hinweis: &str, breite: f32) {
    ui.add(
        TextEdit::singleline(text)
            .hint_text(hinweis)
            .desired_width(breite),
    );
}

pub(super) fn raum_editor(ui: &mut Ui, f: &mut Felder, b: &Bild, key: &str, taten: &mut Vec<Tat>) {
    f.laden(key, &b.luft);
    let Some(zeile) = b.bilanz.raum(key) else {
        return;
    };
    let ort = b.modell.raum(key);
    ui.label(bold(&zeile.name, 14.));
    if let Some(o) = ort {
        ui.label(txt(format!("{} m²", zahl(o.flaeche))));
        mengen(ui, f, key, b.luft.raeume.contains_key(key), taten);
    } else {
        verwaist(ui, f, b, key, taten);
    }
    wege(ui, f, b, key, taten);
    if let Some(o) = ort {
        neuer_tuerweg(ui, f, b, o, taten);
        neue_verbindung(ui, f, b, key, taten);
    }
    if let Some(e) = &f.fehler {
        ui.label(txt(e).color(RED));
    }
}

fn mengen(ui: &mut Ui, f: &mut Felder, key: &str, vorhanden: bool, taten: &mut Vec<Tat>) {
    Grid::new("luft-mengen").num_columns(4).show(ui, |ui| {
        ui.label("Zuluft m³/h");
        feld(ui, &mut f.zu, "offen", 90.);
        ui.label("Abluft m³/h");
        feld(ui, &mut f.ab, "offen", 90.);
        ui.end_row();
        ui.label("Quelle");
        feld(ui, &mut f.titel, "etwa Lüftungskonzept", 210.);
        ui.label("Stand");
        feld(ui, &mut f.stand, "Datum oder Index", 130.);
        ui.end_row();
    });
    ui.label(txt(
        "Die Quelle gilt für geänderte Mengen. Ist nur die Quelle geändert, gilt sie für beide.",
    ));
    ui.horizontal(|ui| {
        if ui.button("Vormerken").clicked() {
            let a = f.raum_auftrag(key);
            f.senden(a, taten);
        }
        if ui
            .add_enabled(vorhanden, Button::new("Raum leeren"))
            .on_hover_text("Zu- und Abluft dieses Raums entfernen. Überströmwege bleiben.")
            .clicked()
        {
            f.senden(Ok(Auftrag::RaumLeeren { raum: key.into() }), taten);
        }
    });
}

fn verwaist(ui: &mut Ui, f: &mut Felder, b: &Bild, key: &str, taten: &mut Vec<Tat>) {
    ui.label(
        txt("Dieser Raum ist im Modell nicht mehr vorhanden. Seine Eingaben bleiben erhalten, bis sie zugeordnet oder entfernt sind.")
            .color(WARNUNG),
    );
    let name = |k: &str| b.modell.raum(k).map(|r| r.name.clone());
    ui.horizontal(|ui| {
        let titel = f.ersatz.as_deref().and_then(name);
        ComboBox::from_id_salt("luft-ersatz")
            .width(220.)
            .selected_text(titel.unwrap_or_else(|| "Neuer Raum …".into()))
            .show_ui(ui, |ui| {
                let frei = |r: &&Raumort| !b.luft.raeume.contains_key(&r.key);
                for r in b.modell.raeume.iter().filter(frei) {
                    let an = f.ersatz.as_ref() == Some(&r.key);
                    if ui.selectable_label(an, &r.name).clicked() {
                        f.ersatz = Some(r.key.clone());
                    }
                }
            });
        if ui
            .add_enabled(f.ersatz.is_some(), Button::new("Zuordnen"))
            .clicked()
        {
            if let Some(neu) = f.ersatz.clone() {
                let a = Auftrag::RaumZuordnen {
                    alt: key.into(),
                    neu,
                };
                f.senden(Ok(a), taten);
            }
        }
        if ui
            .add_enabled(
                b.luft.raeume.contains_key(key),
                Button::new("Eingaben entfernen"),
            )
            .clicked()
        {
            f.senden(Ok(Auftrag::RaumLeeren { raum: key.into() }), taten);
        }
    });
}

fn wege(ui: &mut Ui, f: &mut Felder, b: &Bild, key: &str, taten: &mut Vec<Tat>) {
    ui.add_space(6.);
    ui.label(bold("Überströmwege", 13.));
    let hier: Vec<_> = b
        .bilanz
        .wege
        .iter()
        .filter(|w| w.enden.iter().any(|e| e == key))
        .collect();
    if hier.is_empty() {
        ui.label(txt("Kein Überströmweg an diesem Raum."));
    }
    for w in hier {
        let hinaus = w.enden[0] == key;
        let (wort, anderer) = if hinaus {
            ("nach", &w.namen[1])
        } else {
            ("aus", &w.namen[0])
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(&w.titel, 12.5));
            ui.label(format!("{wort} {anderer}"));
            match w.menge {
                Some(v) => ui.label(format!("{} m³/h", zahl(v))),
                None => ui.label(txt("Menge offen").color(WARNUNG)),
            };
            ui.label(txt(w.quelle.as_deref().unwrap_or("aus den Raumbilanzen")));
        });
        if let Some(t) = &w.offen {
            ui.label(txt(t).color(WARNUNG));
        }
        ui.horizontal_wrapped(|ui| {
            let alt = b.luft.wege.get(&w.id).map(|w| eingabetext(&w.menge));
            let text = f
                .wegmengen
                .entry(w.id)
                .or_insert_with(|| alt.unwrap_or_default());
            feld(ui, text, "belegte Menge", 110.);
            let text = text.clone();
            if ui
                .button("Menge setzen")
                .on_hover_text("Mit Quelle und Stand aus den Feldern oben. Leer heißt: aus den Raumbilanzen ermitteln.")
                .clicked()
            {
                let a = f.belegt(&text).map(|(menge, quelle)| Auftrag::WegMenge {
                    weg: w.id,
                    menge,
                    quelle,
                });
                f.senden(a, taten);
            }
            if ui.button("Umkehren").clicked() {
                f.senden(Ok(Auftrag::WegUmkehren { weg: w.id }), taten);
            }
            if ui.button("Entfernen").clicked() {
                f.senden(Ok(Auftrag::WegEntfernen { weg: w.id }), taten);
            }
        });
    }
}

fn richtung(ui: &mut Ui, f: &mut Felder) {
    ui.selectable_value(&mut f.herein, false, "hinaus");
    ui.selectable_value(&mut f.herein, true, "herein");
    feld(ui, &mut f.neue_menge, "Menge aus Bilanz", 120.);
}

fn neuer_tuerweg(ui: &mut Ui, f: &mut Felder, b: &Bild, raum: &Raumort, taten: &mut Vec<Tat>) {
    // Freie Türen dieses Raums mit dem Raum auf der anderen Seite.
    let tueren: Vec<(u32, &Raumort)> = b
        .modell
        .tueren
        .iter()
        .filter(|t| {
            let belegt = |w: &Weg| w.tuer.as_ref().is_some_and(|x| x.kennung == t.kennung);
            !b.luft.wege.values().any(belegt)
        })
        .filter_map(|t| {
            let [x, y] = b.modell.tuerraeume(t.id).ok()?;
            if x.key == raum.key {
                Some((t.id, y))
            } else if y.key == raum.key {
                Some((t.id, x))
            } else {
                None
            }
        })
        .collect();
    if tueren.is_empty() {
        ui.label(txt("Keine weitere Innentür an diesem Raum."));
        return;
    }
    let titel = |id: u32| {
        tueren
            .iter()
            .find(|t| t.0 == id)
            .map(|(id, r)| format!("Tür {id} · {}", r.name))
    };
    ui.horizontal_wrapped(|ui| {
        ui.label("Über Tür");
        ComboBox::from_id_salt("luft-tuer")
            .width(200.)
            .selected_text(f.tuer.and_then(titel).unwrap_or_else(|| "wählen …".into()))
            .show_ui(ui, |ui| {
                for (id, _) in &tueren {
                    let text = titel(*id).unwrap_or_default();
                    ui.selectable_value(&mut f.tuer, Some(*id), text);
                }
            });
        richtung(ui, f);
        let wahl = f
            .tuer
            .and_then(|id| tueren.iter().find(|t| t.0 == id).copied());
        if ui
            .add_enabled(wahl.is_some(), Button::new("Weg vormerken"))
            .clicked()
        {
            if let Some((tuer, anderer)) = wahl {
                let von = if f.herein { &anderer.key } else { &raum.key };
                let a = f
                    .belegt(&f.neue_menge)
                    .map(|(menge, quelle)| Auftrag::WegUeberTuer {
                        tuer,
                        von: von.clone(),
                        menge,
                        quelle,
                    });
                f.senden(a, taten);
            }
        }
    });
}

fn neue_verbindung(ui: &mut Ui, f: &mut Felder, b: &Bild, key: &str, taten: &mut Vec<Tat>) {
    CollapsingHeader::new("Offene Verbindung ohne Tür")
        .id_salt("luft-verbindung")
        .show(ui, |ui| {
            ui.label(txt(
                "Etwa ein Treppenauge oder ein Wanddurchbruch, auch zwischen zwei Geschossen. Ob die Öffnung im Modell besteht, wird nicht geprüft.",
            ));
            ui.horizontal_wrapped(|ui| {
                feld(ui, &mut f.offener_name, "Bezeichnung", 130.);
                let titel = f
                    .offenes_ziel
                    .as_deref()
                    .and_then(|k| b.modell.raum(k))
                    .map_or_else(|| "anderer Raum …".to_string(), |r| r.name.clone());
                ComboBox::from_id_salt("luft-ziel")
                    .width(200.)
                    .selected_text(titel)
                    .show_ui(ui, |ui| {
                        for r in b.modell.raeume.iter().filter(|r| r.key != key) {
                            let wert = Some(r.key.clone());
                            ui.selectable_value(&mut f.offenes_ziel, wert, &r.name);
                        }
                    });
                richtung(ui, f);
                if ui
                    .add_enabled(f.offenes_ziel.is_some(), Button::new("Verbindung vormerken"))
                    .clicked()
                {
                    if let Some(ziel) = f.offenes_ziel.clone() {
                        let (von, nach) = if f.herein {
                            (ziel, key.to_owned())
                        } else {
                            (key.to_owned(), ziel)
                        };
                        let name = f.offener_name.trim().to_owned();
                        let a = f.belegt(&f.neue_menge).map(|(menge, quelle)| Auftrag::WegOffen {
                            name,
                            von,
                            nach,
                            menge,
                            quelle,
                        });
                        f.senden(a, taten);
                    }
                }
            });
        });
}
