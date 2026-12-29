//! Eingabefelder für Luftdichte, Teilstrecke und Auslass. Jede Gruppe wird
//! einzeln vorgemerkt und erhält die Quelle aus den Feldern darüber.
use super::aufbau::sname;
use super::auftrag::Kanalauftrag;
use super::fenster::{Kanalbild, Tat, Wahl};
use super::*;
use crate::app::{bold, txt, RED, WARNUNG};
use crate::rechnung::Rechenstand;
use eframe::egui::*;

/// Womit die Reibung einer Strecke beschrieben ist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Reibart {
    #[default]
    Zahl,
    Gefaelle,
    Rauheit,
}

#[derive(Default)]
pub(super) struct Felder {
    /// Strecke oder Auslass, zu dem die Texte gehören.
    geladen: Option<Wahl>,
    /// Zuletzt gezeigte Wahl. Beim bloßen Neuladen bleibt die Quelle stehen.
    zuletzt: Option<Wahl>,
    strang: Option<String>,
    pub titel: String,
    pub stand: String,
    pub dichte: String,
    pub zaehigkeit: String,
    pub eckig: bool,
    /// Durchmesser oder Breite in mm.
    pub mass: String,
    pub hoehe: String,
    pub frei: String,
    pub reibart: Reibart,
    pub reibwert: String,
    pub bei: String,
    pub teil: String,
    pub anzahl: String,
    pub beiwert: String,
    pub bezug: String,
    pub punkt: Option<u32>,
    /// Formteil, das gerade geändert wird.
    pub nummer: Option<u32>,
    pub menge: String,
    /// LUE-06: weiterer Verlust und Gerätekennlinie
    pub zusatz: [String; 3],
    pub geraet: String,
    pub bezugsdichte: String,
    pub punkte: String,
    /// LUE-07: Bauteil und Drosselorgan am Auslass, zulässige Abweichung
    pub bauteil: [String; 3],
    pub drossel: [String; 5],
    pub toleranz: String,
    /// LUE-08
    pub schall: schall::Schallfelder,
    pub fehler: Option<String>,
}

/// Zahl mit Komma. Leer heißt nicht angegeben. Ein Punkt wird abgelehnt, weil
/// „1.200“ sonst als 1,2 gelesen würde.
pub(super) fn zahl_lesen(t: &str, was: &str) -> R<Option<f64>> {
    let t = t.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if t.contains('.') {
        return Err(format!(
            "{was} mit Komma und ohne Tausenderpunkt eingeben, etwa 1200 oder 0,25."
        ));
    }
    match t.replace(',', ".").replace('−', "-").parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(Some(v)),
        _ => Err(format!("{was} als Zahl eingeben.")),
    }
}
pub(super) fn pflicht(t: &str, was: &str) -> R<f64> {
    zahl_lesen(t, was)?.ok_or_else(|| format!("{was} fehlt."))
}
pub(super) fn oder_leer(v: Option<f64>) -> String {
    v.map(glatt).unwrap_or_default()
}

impl Felder {
    /// Beim nächsten Bild aus dem aktuellen Stand füllen.
    pub fn neu_laden(&mut self) {
        self.geladen = None;
        self.strang = None;
        self.schall.neu_laden();
    }
    /// Titel und Stand der Quelle. Beide leer heißt ohne Quelle.
    pub fn quelle(&self) -> R<Option<Quelle>> {
        let q = Quelle {
            titel: self.titel.trim().into(),
            stand: self.stand.trim().into(),
        };
        if q.titel.is_empty() && q.stand.is_empty() {
            return Ok(None);
        }
        q.pruefe()?;
        Ok(Some(q))
    }
    /// Quelle beim Wechsel auf eine andere Strecke oder einen Auslass.
    fn gewechselt(&mut self, w: Wahl, b: Option<&Beleg>) {
        if self.zuletzt != Some(w) {
            self.zuletzt = Some(w);
            self.quelle_laden(b);
        }
    }
    pub(super) fn quelle_laden(&mut self, b: Option<&Beleg>) {
        // Ohne eigene Quelle bleibt die zuletzt getippte sichtbar stehen.
        if let Some(q) = b.and_then(|b| b.quelle.as_ref()) {
            self.titel = q.titel.clone();
            self.stand = q.stand.clone();
        }
    }
    pub fn strecke_laden(&mut self, id: u32, k: &Kanaele) {
        if self.geladen == Some(Wahl::Strecke(id)) {
            return;
        }
        self.geladen = Some(Wahl::Strecke(id));
        self.fehler = None;
        let e = k.strecken.get(&id);
        let innen = e.and_then(|e| e.innen.as_ref());
        (self.eckig, self.mass, self.hoehe) = match innen.map(|i| i.form) {
            Some(Querschnitt::Rund { d }) => (false, glatt(d), String::new()),
            Some(Querschnitt::Rechteck { b, h }) => (true, glatt(b), glatt(h)),
            None => (self.eckig, String::new(), String::new()),
        };
        self.frei = oder_leer(innen.and_then(|i| i.frei));
        let reibung = e.and_then(|e| e.reibung.as_ref());
        (self.reibart, self.reibwert, self.bei) = match reibung.map(|r| r.angabe) {
            Some(Reibwert::Druckgefaelle { wert, menge }) => {
                (Reibart::Gefaelle, glatt(wert), glatt(menge))
            }
            Some(Reibwert::Reibungszahl { wert }) => (Reibart::Zahl, glatt(wert), String::new()),
            Some(Reibwert::Rauheit { wert }) => (Reibart::Rauheit, glatt(wert), String::new()),
            None => (self.reibart, String::new(), String::new()),
        };
        self.formteil_leeren();
        let beleg = innen.map(|i| &i.beleg).or(reibung.map(|r| &r.beleg));
        self.gewechselt(Wahl::Strecke(id), beleg);
    }
    pub fn auslass_laden(&mut self, id: u32, k: &Kanaele) {
        if self.geladen == Some(Wahl::Auslass(id)) {
            return;
        }
        self.geladen = Some(Wahl::Auslass(id));
        self.fehler = None;
        let eigen = k.auslaesse.get(&id);
        self.menge = oder_leer(eigen.map(|a| a.wert));
        let t = k.auslassteile.get(&id);
        self.auslassteile_laden(t);
        let beleg = eigen
            .map(|a| &a.beleg)
            .or_else(|| t?.bauteil.as_ref().map(|b| &b.beleg))
            .or_else(|| t?.drossel.as_ref().map(|d| &d.beleg));
        self.gewechselt(Wahl::Auslass(id), beleg);
    }
    fn formteil_leeren(&mut self) {
        self.nummer = None;
        self.teil.clear();
        self.anzahl = "1".into();
        self.beiwert.clear();
        self.bezug.clear();
        self.punkt = None;
    }
    fn formteil_laden(&mut self, nr: u32, f: &Formteil) {
        self.nummer = Some(nr);
        self.teil = f.name.clone();
        self.anzahl = f.anzahl.to_string();
        self.beiwert = glatt(f.beiwert);
        self.bezug = oder_leer(f.bezug);
        self.punkt = f.punkt;
        self.quelle_laden(Some(&f.beleg));
    }
    pub fn querschnitt(&self, strecke: u32) -> R<Kanalauftrag> {
        let form = if self.eckig {
            Querschnitt::Rechteck {
                b: pflicht(&self.mass, "Breite")?,
                h: pflicht(&self.hoehe, "Höhe")?,
            }
        } else {
            Querschnitt::Rund {
                d: pflicht(&self.mass, "Durchmesser")?,
            }
        };
        Ok(Kanalauftrag::Querschnitt {
            strecke,
            form,
            frei: zahl_lesen(&self.frei, "Freier Querschnitt")?,
            quelle: self.quelle()?,
        })
    }
    pub fn reibung(&self, strecke: u32) -> R<Kanalauftrag> {
        let angabe = match self.reibart {
            Reibart::Gefaelle => Reibwert::Druckgefaelle {
                wert: pflicht(&self.reibwert, "Druckgefälle")?,
                menge: pflicht(&self.bei, "Luftmenge zum Druckgefälle")?,
            },
            Reibart::Zahl => Reibwert::Reibungszahl {
                wert: pflicht(&self.reibwert, "Reibungszahl")?,
            },
            Reibart::Rauheit => Reibwert::Rauheit {
                wert: pflicht(&self.reibwert, "Rauheit")?,
            },
        };
        Ok(Kanalauftrag::Reibung {
            strecke,
            angabe,
            quelle: self.quelle()?,
        })
    }
    pub fn formteil(&self, strecke: u32) -> R<Kanalauftrag> {
        let anzahl = self
            .anzahl
            .trim()
            .parse::<u16>()
            .map_err(|_| "Anzahl als ganze Zahl eingeben.".to_string())?;
        Ok(Kanalauftrag::Formteil {
            strecke,
            nummer: self.nummer,
            name: self.teil.trim().into(),
            anzahl,
            beiwert: pflicht(&self.beiwert, "Widerstandsbeiwert")?,
            bezug: zahl_lesen(&self.bezug, "Bezugsquerschnitt")?,
            punkt: self.punkt,
            quelle: self.quelle()?,
        })
    }
    pub fn senden(&mut self, a: R<Kanalauftrag>, taten: &mut Vec<Tat>) {
        match a {
            Ok(a) => {
                self.fehler = None;
                taten.push(Tat::Vormerken(a));
            }
            Err(e) => self.fehler = Some(e),
        }
    }
}

pub(super) fn feld(ui: &mut Ui, text: &mut String, hinweis: &str, breite: f32) {
    ui.add(
        TextEdit::singleline(text)
            .hint_text(hinweis)
            .desired_width(breite),
    );
}
fn quellenfelder(ui: &mut Ui, f: &mut Felder) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Quelle");
        feld(
            ui,
            &mut f.titel,
            "etwa Datenblatt oder Plan",
            230.,
        );
        ui.label("Stand");
        feld(ui, &mut f.stand, "Datum oder Index", 130.);
    });
    if f.titel.trim().is_empty() && f.stand.trim().is_empty() {
        ui.label(
            txt("Ohne Quelle wird die Angabe gespeichert, das Ergebnis bleibt ungeklärt.")
                .color(WARNUNG),
        );
    }
}
fn fehler(ui: &mut Ui, f: &Felder) {
    if let Some(e) = &f.fehler {
        ui.label(txt(e).color(RED));
    }
}

pub(super) fn dichte_editor(
    ui: &mut Ui,
    f: &mut Felder,
    b: &Kanalbild,
    strang: &str,
    taten: &mut Vec<Tat>,
) {
    let a = b.luft.kanaele.dichten.get(strang);
    if f.strang.as_deref() != Some(strang) {
        f.strang = Some(strang.into());
        f.dichte = oder_leer(a.map(|a| a.wert));
        let z = b.luft.kanaele.zaehigkeiten.get(strang);
        f.zaehigkeit = oder_leer(z.map(|a| a.wert));
        f.geraet_laden(b.luft.kanaele.anlagen.get(strang));
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Luftdichte kg/m³");
        feld(ui, &mut f.dichte, "offen", 80.);
        if ui
            .button("Dichte vormerken")
            .on_hover_text("Mit Quelle und Stand aus diesen Feldern")
            .clicked()
        {
            let a = pflicht(&f.dichte, "Luftdichte").and_then(|wert| {
                Ok(Kanalauftrag::Dichte {
                    strang: strang.into(),
                    wert,
                    quelle: f.quelle()?,
                })
            });
            f.senden(a, taten);
        }
        ui.label(txt(
            a.map_or_else(|| "keine Angabe".into(), |a| a.beleg.stand())
        ));
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Zähigkeit mm²/s");
        feld(ui, &mut f.zaehigkeit, "nur für Rauheit", 110.);
        if ui
            .button("Zähigkeit vormerken")
            .on_hover_text("Kinematische Zähigkeit der Luft. Nötig, wenn die Reibungszahl aus der Rauheit folgt.")
            .clicked()
        {
            let a = pflicht(&f.zaehigkeit, "Zähigkeit").and_then(|wert| {
                Ok(Kanalauftrag::Zaehigkeit {
                    strang: strang.into(),
                    wert,
                    quelle: f.quelle()?,
                })
            });
            f.senden(a, taten);
        }
        let z = b.luft.kanaele.zaehigkeiten.get(strang);
        ui.label(txt(
            z.map_or_else(|| "keine Angabe".into(), |a| a.beleg.stand())
        ));
    });
    quellenfelder(ui, f);
    fehler(ui, f);
}

pub(super) fn strecken_editor(
    ui: &mut Ui,
    f: &mut Felder,
    b: &Kanalbild,
    id: u32,
    taten: &mut Vec<Tat>,
) {
    let k = &b.luft.kanaele;
    f.strecke_laden(id, k);
    let zeile = b.werte.as_ref().and_then(|w| w.strecke(id));
    let vorhanden = k.strecken.get(&id);
    let Some(z) = zeile else {
        ui.label(bold(format!("Strecke {id}"), 14.));
        ui.label(
            txt("Diese Strecke gehört nicht zum gewählten Strang oder fehlt im Leitungsnetz.")
                .color(WARNUNG),
        );
        leeren(ui, f, id, vorhanden.is_some(), taten);
        fehler(ui, f);
        return;
    };
    ui.label(bold(
        format!("Strecke {id} · {} nach {}", z.namen[0], z.namen[1]),
        14.,
    ));
    ui.label(txt("Quelle und Stand stehen oben bei der Luftdichte. Sie gelten für die Angabe, die gerade vorgemerkt wird."));

    ui.horizontal_wrapped(|ui| {
        ui.label(bold("Innenmaß", 12.5));
        ui.selectable_value(&mut f.eckig, false, "rund");
        ui.selectable_value(&mut f.eckig, true, "rechteckig");
        if f.eckig {
            feld(ui, &mut f.mass, "Breite mm", 90.);
            feld(ui, &mut f.hoehe, "Höhe mm", 90.);
        } else {
            feld(ui, &mut f.mass, "Durchmesser mm", 120.);
        }
        feld(ui, &mut f.frei, "frei m², falls kleiner", 140.);
        if ui.button("Querschnitt vormerken").clicked() {
            let a = f.querschnitt(id);
            f.senden(a, taten);
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(bold("Reibung", 12.5));
        ui.selectable_value(&mut f.reibart, Reibart::Rauheit, "Rauheit");
        ui.selectable_value(&mut f.reibart, Reibart::Zahl, "Reibungszahl");
        ui.selectable_value(&mut f.reibart, Reibart::Gefaelle, "Druckgefälle");
        match f.reibart {
            Reibart::Gefaelle => {
                feld(ui, &mut f.reibwert, "Pa/m", 80.);
                ui.label("bei");
                feld(ui, &mut f.bei, "m³/h", 80.);
            }
            Reibart::Zahl => feld(ui, &mut f.reibwert, "ohne Einheit", 100.),
            Reibart::Rauheit => feld(ui, &mut f.reibwert, "Rauheit mm", 100.),
        }
        if ui.button("Reibung vormerken").clicked() {
            let a = f.reibung(id);
            f.senden(a, taten);
        }
    });
    formteile(ui, f, b, id, z.enden, taten);
    leeren(ui, f, id, vorhanden.is_some(), taten);
    fehler(ui, f);
    let schritte: Vec<String> = [
        "querschnitt",
        "luft",
        "geschwindigkeit",
        "reibungszahl",
        "druck",
    ]
    .iter()
    .map(|art| format!("{art}_{}", sname(id)))
    .collect();
    laeufe(ui, b, "Rechenstand dieser Strecke", &schritte);
}

fn leeren(ui: &mut Ui, f: &mut Felder, id: u32, moeglich: bool, taten: &mut Vec<Tat>) {
    if ui
        .add_enabled(moeglich, Button::new("Angaben entfernen"))
        .on_hover_text("Innenmaß, Reibung und Formteile dieser Strecke. Das Leitungsnetz bleibt.")
        .clicked()
    {
        f.senden(Ok(Kanalauftrag::StreckeLeeren { strecke: id }), taten);
    }
}

fn formteile(
    ui: &mut Ui,
    f: &mut Felder,
    b: &Kanalbild,
    id: u32,
    enden: [u32; 2],
    taten: &mut Vec<Tat>,
) {
    ui.label(bold("Formteile und Einzelwiderstände", 12.5));
    let liste = b.luft.kanaele.strecken.get(&id).map(|k| &k.formteile);
    for (nr, t) in liste.into_iter().flatten() {
        ui.horizontal_wrapped(|ui| {
            let ort = t
                .punkt
                .map_or_else(|| "auf der Strecke".into(), |p| format!("an Punkt {p}"));
            let bezug = t
                .bezug
                .map(|a| format!(", bezogen auf {} m²", glatt(a)))
                .unwrap_or_default();
            ui.label(format!(
                "{} × {} {ort} · Beiwert {}{bezug}",
                t.anzahl,
                t.name,
                glatt(t.beiwert)
            ));
            ui.label(txt(t.beleg.stand()));
            if ui.button("Ändern").clicked() {
                f.formteil_laden(*nr, t);
            }
            if ui.button("Entfernen").clicked() {
                let a = Kanalauftrag::FormteilEntfernen {
                    strecke: id,
                    nummer: *nr,
                };
                f.senden(Ok(a), taten);
            }
        });
    }
    if liste.is_none_or(BTreeMap::is_empty) {
        ui.label(txt(
            "Noch kein Einzelwiderstand. Auch eine Strecke ohne Formteil braucht eine belegte Angabe mit Beiwert 0.",
        ));
    }
    ui.horizontal_wrapped(|ui| {
        feld(ui, &mut f.anzahl, "Anzahl", 50.);
        ui.label("×");
        feld(ui, &mut f.teil, "Bezeichnung", 140.);
        feld(ui, &mut f.beiwert, "Beiwert", 70.);
        feld(ui, &mut f.bezug, "Bezug m², falls abweichend", 170.);
        let ort = |p: Option<u32>| {
            p.map_or_else(|| "auf der Strecke".to_string(), |p| format!("Punkt {p}"))
        };
        ComboBox::from_id_salt("kanal-punkt")
            .width(130.)
            .selected_text(ort(f.punkt))
            .show_ui(ui, |ui| {
                for p in [None, Some(enden[0]), Some(enden[1])] {
                    ui.selectable_value(&mut f.punkt, p, ort(p));
                }
            });
        let titel = if f.nummer.is_some() {
            "Änderung vormerken"
        } else {
            "Formteil vormerken"
        };
        if ui.button(titel).clicked() {
            let a = f.formteil(id);
            f.senden(a, taten);
        }
        if f.nummer.is_some() && ui.button("Neues Formteil").clicked() {
            f.formteil_leeren();
        }
    });
}

pub(super) fn auslass_editor(
    ui: &mut Ui,
    f: &mut Felder,
    b: &Kanalbild,
    id: u32,
    taten: &mut Vec<Tat>,
) {
    let eigen = b.luft.kanaele.auslaesse.get(&id);
    f.auslass_laden(id, &b.luft.kanaele);
    let da = b.lage.auslass(id);
    ui.label(bold(
        da.map_or_else(|| format!("Auslass {id} fehlt"), |p| p.name.clone()),
        14.,
    ));
    ui.label(txt("Die Luftmenge folgt aus dem Raum. Hat er mehrere Auslässe derselben Luftart, braucht jeder bis auf einen eine eigene Angabe. Quelle und Stand stehen oben bei der Luftdichte."));
    ui.horizontal_wrapped(|ui| {
        ui.label("Eigene Luftmenge m³/h");
        feld(ui, &mut f.menge, "aus dem Raum", 110.);
        if ui
            .add_enabled(da.is_some(), Button::new("Luftmenge vormerken"))
            .clicked()
        {
            let a = pflicht(&f.menge, "Luftmenge").and_then(|v| {
                Ok(Kanalauftrag::Auslass {
                    punkt: id,
                    menge: Some(v),
                    quelle: f.quelle()?,
                })
            });
            f.senden(a, taten);
        }
        if ui
            .add_enabled(eigen.is_some(), Button::new("Aus dem Raum übernehmen"))
            .clicked()
        {
            let a = Kanalauftrag::Auslass {
                punkt: id,
                menge: None,
                quelle: None,
            };
            f.senden(Ok(a), taten);
        }
    });
    fehler(ui, f);
}

/// Eingaben, Zwischenwerte und Kennung der Läufe zum Aufklappen. Schritte,
/// die es im Rechenmodell nicht gibt, bleiben weg.
pub(super) fn laeufe(ui: &mut Ui, b: &Kanalbild, titel: &str, schritte: &[String]) {
    laeufe_aus(ui, &b.stand, titel, schritte);
}
pub(super) fn laeufe_aus(ui: &mut Ui, stand: &Rechenstand, titel: &str, schritte: &[String]) {
    CollapsingHeader::new(titel)
        .id_salt(("kanal-rechenstand", titel))
        .show(ui, |ui| {
            for schritt in schritte {
                let Some(e) = stand.ergebnisse.get(schritt) else {
                    continue;
                };
                let Some(l) = e.gueltig() else {
                    ui.label(txt(format!("{schritt} · kein gültiges Ergebnis")));
                    continue;
                };
                ui.label(bold(
                    format!("{} v{}", l.methode.name, l.methode.version),
                    12.5,
                ));
                ui.label(txt(format!(
                    "{} {} · {} · Lauf {}",
                    l.regel.regelwerk,
                    l.regel.stand,
                    l.programmversion,
                    l.id.chars().take(12).collect::<String>()
                )));
                Grid::new(("kanal-lauf", schritt))
                    .striped(true)
                    .num_columns(3)
                    .show(ui, |ui| {
                        for (k, e) in &l.eingaben {
                            ui.label(txt(format!("Eingabe {k}")));
                            ui.label(format!("{} {}", fest(e.wert, 4), e.einheit));
                            ui.label(txt(&e.herkunft.stand))
                                .on_hover_text(&e.herkunft.objekt);
                            ui.end_row();
                        }
                        for (art, werte) in
                            [("Zwischenwert", &l.zwischenwerte), ("Ergebnis", &l.werte)]
                        {
                            for (k, (v, einheit)) in werte {
                                ui.label(txt(format!("{art} {k}")));
                                ui.label(format!("{} {einheit}", fest(*v, 4)));
                                ui.end_row();
                            }
                        }
                    });
            }
        });
}
