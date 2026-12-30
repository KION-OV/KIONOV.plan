//! HEI-02 · Heizkreise, Heizflächen und Deckung im Fenster „Heizlast je Raum“.
use super::anzeige::feld;
use super::*;
use crate::app::{bold, txt, GUT, RED, SUB, WARNUNG};
use crate::heizlast::auftrag::anwenden;
use crate::heizlast::bilanz::{Deckung, Raumzeile};
use crate::heizlast::heizflaeche::{Flaechenangabe, Flaechenart, AUS_VERLEGUNG};
use crate::heizlast::heizflaeche::{Front, Lage};
use eframe::egui::*;

/// Prüfbedingung der Normleistung nach EN 442: Vorlauf, Rücklauf, Raumluft.
const PRUEFPUNKT: [(Groesse, &str); 3] = [
    (Groesse::Pruefvorlauf, "75"),
    (Groesse::Pruefruecklauf, "65"),
    (Groesse::Pruefraum, "20"),
];

/// Formular für eine neue oder gewählte Heizfläche.
struct Formular {
    nr: Option<u32>,
    front: Option<Frontfelder>,
    art: Flaechenart,
    name: String,
    kreis: Option<u32>,
    werte: BTreeMap<Groesse, String>,
}
#[derive(Default)]
struct Frontfelder {
    masse: [String; 6],
    quelle: Quelle,
}
impl Frontfelder {
    fn aus(v: &Front) -> Self {
        let [a, b] = v.kante;
        Self {
            masse: [a.x, a.y, b.x, b.y, v.unten, v.hoehe].map(knapp),
            quelle: v.quelle.clone(),
        }
    }
    fn lesen(&self) -> R<Front> {
        let mut m = [0.; 6];
        for (z, t) in m.iter_mut().zip(&self.masse) {
            *z = wert_lesen(t)?
                .ok_or("Beide Endpunkte, Unterkante und Höhe des Heizkörpers angeben.")?;
        }
        let [x, y, u, v, unten, hoehe] = m;
        Ok(Front {
            kante: [crate::kern::Pt::new(x, y), crate::kern::Pt::new(u, v)],
            unten,
            hoehe,
            quelle: self.quelle.clone(),
        })
    }
    fn zeigen(&mut self, ui: &mut Ui) {
        ui.small("Vorderkante im Grundriss und Höhen über dem Geschossboden, alles in Metern. Rückseite und Anschlüsse bleiben offen.");
        for (namen, gruppe) in [["Start X", "Y"], ["Ende X", "Y"], ["Unterkante", "Höhe"]]
            .iter()
            .zip(self.masse.chunks_mut(2))
        {
            ui.horizontal_wrapped(|ui| {
                for (name, t) in namen.iter().zip(gruppe) {
                    ui.label(*name);
                    feld(ui, t, "m", 100.);
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Quelle der Lage");
            feld(ui, &mut self.quelle.titel, "Aufmaß oder Plan", 170.);
            ui.label("Stand");
            feld(ui, &mut self.quelle.stand, "Datum oder Index", 120.);
        });
    }
}
/// Formular für einen neuen oder gewählten Heizkreis.
#[derive(Default)]
struct Kreisformular {
    nr: Option<u32>,
    name: String,
    vorlauf: String,
    ruecklauf: String,
}
#[derive(Default)]
pub(in crate::heizlast) struct Flaechenfelder {
    flaeche: Option<Formular>,
    kreis: Kreisformular,
}
impl Flaechenfelder {
    /// Das Formular gehört zu einem Raum und schließt mit ihm.
    pub(super) fn raum_gewechselt(&mut self) {
        self.flaeche = None;
    }
}

impl Formular {
    fn neu(art: Flaechenart, b: &Bild, key: &str) -> Self {
        let zahl = b.heizung.raeume.get(key).map_or(0, |r| {
            r.heizflaechen.values().filter(|f| f.art == art).count()
        });
        let mut kreise = b.heizung.kreise.keys();
        Self {
            nr: None,
            front: None,
            art,
            name: format!("{} {}", art.name(), zahl + 1),
            // Gibt es nur einen Heizkreis, ist er gemeint.
            kreis: kreise.next().copied().filter(|_| kreise.next().is_none()),
            werte: BTreeMap::new(),
        }
    }
    fn aus(b: &Bild, key: &str, nr: u32) -> Option<Self> {
        let f = b.heizung.raeume.get(key)?.heizflaechen.get(&nr)?;
        Some(Self {
            nr: Some(nr),
            front: f.front.as_ref().map(Frontfelder::aus),
            art: f.art,
            name: f.name.clone(),
            kreis: f.kreis,
            werte: f.werte.iter().map(|(g, k)| (*g, knapp(k.wert))).collect(),
        })
    }
    fn auftrag(&self, key: &str, quelle: Option<Quelle>) -> R<Auftrag> {
        let mut werte = BTreeMap::new();
        for (g, t) in &self.werte {
            if let Some(v) = wert_lesen(t).map_err(|e| format!("{} · {e}", g.name()))? {
                werte.insert(*g, v);
            }
        }
        Ok(Auftrag::Heizflaeche {
            raum: key.into(),
            nr: self.nr,
            heizflaeche: Flaechenangabe {
                lage: Some(match &self.front {
                    Some(v) => Lage::Setzen(v.lesen()?),
                    None => Lage::Entfernen,
                }),
                art: self.art,
                name: self.name.trim().into(),
                kreis: self.kreis,
                werte,
                quelle,
            },
        })
    }
}

impl Felder {
    /// Ohne Eintrag im Kopf gibt es keine Quelle. Unveränderte Werte brauchen
    /// auch keine neue.
    fn wahlweise_quelle(&self) -> R<Option<Quelle>> {
        if self.titel.trim().is_empty() && self.stand.trim().is_empty() {
            Ok(None)
        } else {
            self.quelle().map(Some)
        }
    }
    /// Prüft den Auftrag vor dem Vormerken. Bei einem Fehler bleibt das
    /// Formular stehen.
    fn geprueft(&mut self, b: &Bild, a: R<Auftrag>, taten: &mut Vec<Tat>) -> bool {
        let a = a.and_then(|a| {
            anwenden(std::slice::from_ref(&a), &b.modell, &b.heizung)?;
            Ok(a)
        });
        let gut = a.is_ok();
        self.senden(a, taten);
        gut
    }
}

pub(in crate::heizlast) fn kreis_editor(
    ui: &mut Ui,
    f: &mut Felder,
    b: &Bild,
    taten: &mut Vec<Tat>,
) {
    CollapsingHeader::new("Heizkreise")
        .id_salt("heizlast-kreise")
        .show(ui, |ui| {
            for (nr, k) in &b.heizung.kreise {
                ui.horizontal_wrapped(|ui| {
                    let an = f.flaechen.kreis.nr == Some(*nr);
                    if ui.selectable_label(an, k.titel()).clicked() {
                        f.flaechen.kreis = if an {
                            Kreisformular::default()
                        } else {
                            Kreisformular {
                                nr: Some(*nr),
                                name: k.name.clone(),
                                vorlauf: knapp(k.vorlauf.wert),
                                ruecklauf: knapp(k.ruecklauf.wert),
                            }
                        };
                    }
                    ui.label(txt(k.vorlauf.stand()).color(SUB));
                    if ui.small_button("Entfernen").clicked()
                        && f.geprueft(b, Ok(Auftrag::HeizkreisEntfernen { nr: *nr }), taten)
                    {
                        f.flaechen.kreis = Kreisformular::default();
                    }
                });
            }
            let k = &mut f.flaechen.kreis;
            ui.horizontal_wrapped(|ui| {
                ui.label("Heizkreis");
                feld(ui, &mut k.name, "Name", 130.);
                ui.label("Vorlauf");
                feld(ui, &mut k.vorlauf, "offen", 60.);
                ui.label("Rücklauf");
                feld(ui, &mut k.ruecklauf, "offen", 60.);
                ui.label("°C");
            });
            let text = if k.nr.is_some() {
                "Heizkreis ändern"
            } else {
                "Heizkreis anlegen"
            };
            if ui
                .button(text)
                .on_hover_text("Eine Änderung wirkt auf alle Heizflächen an diesem Heizkreis.")
                .clicked()
            {
                let a = kreis_auftrag(f);
                if f.geprueft(b, a, taten) {
                    f.flaechen.kreis = Kreisformular::default();
                }
            }
        });
}
fn kreis_auftrag(f: &Felder) -> R<Auftrag> {
    let k = &f.flaechen.kreis;
    Ok(Auftrag::Heizkreis {
        nr: k.nr,
        name: k.name.trim().into(),
        vorlauf: gebraucht(&k.vorlauf, Groesse::Vorlauftemperatur)?,
        ruecklauf: gebraucht(&k.ruecklauf, Groesse::Ruecklauftemperatur)?,
        quelle: f.quelle()?,
    })
}

/// Deckung und Heizflächen des gewählten Raums.
pub(super) fn flaechen_editor(
    ui: &mut Ui,
    f: &mut Felder,
    b: &Bild,
    z: &Raumzeile,
    taten: &mut Vec<Tat>,
) {
    ui.add_space(6.);
    ui.label(bold("Heizflächen", 13.));
    match &z.deckung {
        Some(d) => {
            urteil(ui, d);
            tabelle(ui, f, b, z, d, taten);
        }
        None => {
            ui.label(txt(
                "Noch keine Heizfläche. Mit einem Heizkörper oder einer Fußbodenheizung zeigt der Raum, ob die Leistung reicht.",
            ));
        }
    }
    ui.horizontal_wrapped(|ui| {
        for (text, art) in [
            ("Heizkörper hinzufügen", Flaechenart::Heizkoerper),
            ("Fußbodenheizung hinzufügen", Flaechenart::Fussbodenheizung),
        ] {
            if ui.button(text).clicked() {
                f.flaechen.flaeche = Some(Formular::neu(art, b, &z.key));
            }
        }
    });
    formular(ui, f, b, &z.key, taten);
}

pub(in crate::heizlast) fn farbe(d: &Deckung) -> Color32 {
    match d.deckt() {
        Some(true) => GUT,
        Some(false) => RED,
        None => WARNUNG,
    }
}
fn urteil(ui: &mut Ui, d: &Deckung) {
    let mut text = d.text();
    if let Some(a) = d.anteil {
        text += &format!(" ({} %)", zahl(a, 0));
    }
    ui.label(bold(text, 13.).color(farbe(d)));
    for t in d.offen.iter().skip(1) {
        ui.label(txt(format!("Offen · {t}")).color(WARNUNG));
    }
    for t in &d.hinweise {
        ui.label(txt(t).color(WARNUNG));
    }
}

fn tabelle(
    ui: &mut Ui,
    f: &mut Felder,
    b: &Bild,
    z: &Raumzeile,
    d: &Deckung,
    taten: &mut Vec<Tat>,
) {
    let wert = |v: Option<f64>, n: usize| v.map_or_else(|| "–".to_string(), |v| zahl(v, n));
    let (mut waehlen, mut weg) = (None, None);
    ScrollArea::horizontal()
        .id_salt("heizlast-flaechen-scroll")
        .show(ui, |ui| {
            Grid::new("heizlast-flaechen")
                .striped(true)
                .num_columns(5)
                .spacing([12., 4.])
                .show(ui, |ui| {
                    for t in [
                        "Heizfläche",
                        "Heizkreis",
                        "Übertemperatur K",
                        "Leistung W",
                        "",
                    ] {
                        ui.label(txt(t).strong());
                    }
                    ui.end_row();
                    for x in &d.flaechen {
                        let an = f
                            .flaechen
                            .flaeche
                            .as_ref()
                            .is_some_and(|a| a.nr == Some(x.nr));
                        // HEI-03: Diese Fläche folgt aus den verlegten Kreisen.
                        let verlegt = x.nr >= AUS_VERLEGUNG;
                        if verlegt {
                            ui.label(&x.name);
                        } else if ui.selectable_label(an, &x.name).clicked() {
                            waehlen = Some((!an).then_some(x.nr));
                        }
                        ui.label(txt(x.kreis.as_deref().unwrap_or("offen")));
                        ui.label(wert(x.uebertemperatur, 1));
                        ui.label(bold(wert(x.leistung, 1), 12.5));
                        if verlegt {
                            ui.label(txt("aus den Kreisen").color(SUB))
                                .on_hover_text("Ändern unter „Fußbodenheizung …“");
                        } else if ui.small_button("Entfernen").clicked() {
                            weg = Some(x.nr);
                        }
                        ui.end_row();
                    }
                });
        });
    for x in &d.flaechen {
        if let (Some(q), Some(t)) = (x.stromdichte, x.boden) {
            ui.label(txt(format!(
                "{} · {} W/m², Boden im Mittel {} °C warm",
                x.name,
                zahl(q, 1),
                zahl(t, 1)
            )));
        }
        for t in &x.hinweise {
            ui.label(txt(format!("{} · {t}", x.name)).color(WARNUNG));
        }
        // Der erste Grund steht schon im Urteil.
        for t in x.offen.iter().skip(1) {
            ui.label(txt(format!("Offen · {}: {t}", x.name)).color(WARNUNG));
        }
    }
    if let Some(nr) = waehlen {
        f.flaechen.flaeche = nr.and_then(|nr| Formular::aus(b, &z.key, nr));
    }
    if let Some(nr) = weg {
        let raum = z.key.clone();
        if f.geprueft(b, Ok(Auftrag::HeizflaecheEntfernen { raum, nr }), taten) {
            f.flaechen.flaeche = None;
        }
    }
}

fn formular(ui: &mut Ui, f: &mut Felder, b: &Bild, key: &str, taten: &mut Vec<Tat>) {
    let Some(mut a) = f.flaechen.flaeche.take() else {
        return;
    };
    let mut bleibt = true;
    ui.add_space(4.);
    ui.label(bold(a.art.name(), 13.));
    ui.horizontal_wrapped(|ui| {
        ui.label("Name");
        feld(ui, &mut a.name, "Name", 160.);
        ui.label("Heizkreis");
        let titel = (a.kreis.and_then(|k| b.heizung.kreise.get(&k)))
            .map_or_else(|| "wählen …".to_string(), |k| k.titel());
        ComboBox::from_id_salt("heizlast-flaeche-kreis")
            .width(190.)
            .selected_text(titel)
            .show_ui(ui, |ui| {
                for (nr, k) in &b.heizung.kreise {
                    ui.selectable_value(&mut a.kreis, Some(*nr), k.titel());
                }
            });
    });
    if b.heizung.kreise.is_empty() {
        ui.label(
            txt("Zuerst oben unter „Heizkreise“ Vorlauf und Rücklauf eintragen.").color(WARNUNG),
        );
    }
    for g in a.art.groessen() {
        ui.horizontal_wrapped(|ui| {
            ui.label(g.name());
            let hinweis = if a.art.noetig().contains(&g) {
                "offen"
            } else {
                "frei"
            };
            feld(ui, a.werte.entry(g).or_default(), hinweis, 80.);
            if g != Groesse::Exponent {
                ui.label(g.einheit());
            }
        });
    }
    ui.label(txt(match a.art {
        Flaechenart::Heizkoerper => "Alle Werte stehen im Datenblatt des Heizkörpers.",
        Flaechenart::Fussbodenheizung => {
            "K_H und Grenzwärmestromdichte nennt der Hersteller für Verlegeabstand und Bodenbelag. Feste Einbauten gehören nicht zur belegten Fläche."
        }
    }));
    ui.horizontal_wrapped(|ui| {
        if ui.button("Heizfläche vormerken").clicked() {
            let auftrag = (f.wahlweise_quelle()).and_then(|q| a.auftrag(key, q));
            bleibt = !f.geprueft(b, auftrag, taten);
        }
        if a.art == Flaechenart::Heizkoerper
            && ui
                .button("Prüfung bei 75/65/20 °C")
                .on_hover_text("Übliche Prüfbedingung der Normleistung nach EN 442. Mit dem Datenblatt vergleichen.")
                .clicked()
        {
            for (g, t) in PRUEFPUNKT {
                a.werte.insert(g, t.into());
            }
        }
        if ui.button("Abbrechen").clicked() {
            bleibt = false;
        }
    });
    if a.art == Flaechenart::Heizkoerper {
        ui.collapsing("Lage der Heizkörperfront", |ui| {
            if let Some(v) = &mut a.front {
                v.zeigen(ui);
                if ui.button("Lage lösen").clicked() {
                    a.front = None;
                }
            } else if ui.button("Vorderkante im Raum eingeben").clicked() {
                a.front = Some(Frontfelder::default());
            }
        });
    }
    if bleibt {
        f.flaechen.flaeche = Some(a);
    }
}
