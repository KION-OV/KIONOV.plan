//! Listen des Arbeitsbereichs im schmalen Fenster. Statt einer Tabelle, die
//! rechts abgeschnitten wäre, steht jeder Eintrag in mehreren Zeilen. Oben
//! Kennung und Ergebnis, darunter Absicherung und Leitung, danach die Werte.
//! Was hier fehlt, zeigen die Eigenschaften daneben.
use super::ansicht::{Auswahl, Editor};
use super::bestand::Verbraucher;
use super::laengen::Laenge;
use super::leitungsansicht::{laengenstand, meter};
use super::nachweis::Nachweis;
use super::nachweisansicht::zusammenfassung;
use super::rechnung::{kreis_schritt, verteiler_schritt, Bilanz};
use super::tabellen::{bilanzstand, quellenstand, watt};
use super::*;
use crate::app::{bold, txt, INK, RED, SUB, TEAL, WARNUNG};
use eframe::egui::*;

/// Unter dieser Breite der Liste ersetzen mehrzeilige Einträge die Tabelle.
const TABELLE_AB: f32 = 760.;
/// Mindestbreite eines Werts mit seiner Bezeichnung.
const WERT: f32 = 150.;

pub(super) fn gilt(liste: f32) -> bool {
    liste < TABELLE_AB
}

/// Kurzer Zustand mit Erklärung beim Zeigen.
pub(super) struct Stand {
    pub text: String,
    pub farbe: Color32,
    pub hinweis: String,
}
impl Stand {
    pub fn neu(text: impl Into<String>, farbe: Color32) -> Self {
        Self {
            text: text.into(),
            farbe,
            hinweis: String::new(),
        }
    }
    pub fn zeige(self, ui: &mut Ui) {
        let feld = ui.label(txt(self.text).color(self.farbe));
        if !self.hinweis.is_empty() {
            feld.on_hover_text(self.hinweis);
        }
    }
}

struct Wert {
    titel: &'static str,
    stand: Stand,
}
fn wert(titel: &'static str, text: impl Into<String>, farbe: Color32) -> Wert {
    Wert {
        titel,
        stand: Stand::neu(text, farbe),
    }
}
/// Wert oder „offen“.
fn oder_offen(titel: &'static str, text: Option<String>) -> Wert {
    match text {
        Some(t) => wert(titel, t, INK),
        None => wert(titel, "offen", WARNUNG),
    }
}
fn zeige(ui: &mut Ui, w: Wert) {
    ui.horizontal(|ui| {
        ui.label(txt(w.titel).color(SUB));
        let feld = ui.add(Label::new(txt(w.stand.text).color(w.stand.farbe)).truncate());
        if !w.stand.hinweis.is_empty() {
            feld.on_hover_text(w.stand.hinweis);
        }
    });
}

/// Zahlenwert und Bezeichnung mit Quelle. Fehlende Teile stehen als offen da.
fn paar(
    titel: &'static str,
    (zahlname, einheit, zahl): (&str, &str, Option<&Beleg>),
    (textname, text): (&str, Option<&Angabe>),
) -> Wert {
    let offen = zahl.is_none() || text.is_none();
    let anzeige = match (zahl, text) {
        (None, None) => "offen".into(),
        (z, t) => format!(
            "{} · {}",
            z.map_or_else(|| "offen".into(), |z| mit_einheit(z.wert, einheit)),
            t.map_or_else(|| format!("{textname} offen"), |t| t.text.trim().into()),
        ),
    };
    let zahl = zahl.map_or_else(
        || format!("{zahlname} offen"),
        |z| format!("{zahlname} {} · {}", mit_einheit(z.wert, einheit), z.text()),
    );
    let text = text.map_or_else(
        || format!("{textname} offen"),
        |t| format!("{textname} {} · {}", t.text.trim(), t.herkunft()),
    );
    let mut w = wert(titel, anzeige, if offen { WARNUNG } else { INK });
    w.stand.hinweis = format!("{zahl}\n{text}");
    w
}
fn absicherung(e: &Editor, stelle: Stelle) -> Wert {
    let b = e.entwurf.bemessung(stelle);
    paar(
        "Absicherung",
        (
            "Nennstrom",
            "A",
            b.and_then(|b| b.kennwerte.get(&Kennwert::Nennstrom)),
        ),
        ("Organ", b.and_then(|b| b.organ.as_ref())),
    )
}
fn leitung(k: &Stromkreis) -> Wert {
    paar(
        "Leitung",
        ("Querschnitt", "mm²", k.leitung.querschnitt.as_ref()),
        ("Typ", k.leitung.typ.as_ref()),
    )
}

fn kopf(ui: &mut Ui, links: &str, rechts: &str) {
    ui.horizontal(|ui| {
        ui.label(bold(links, 13.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(bold(rechts, 13.));
        });
    });
}

/// Ein Eintrag der Liste.
struct Eintrag {
    kennung: RichText,
    gewaehlt: bool,
    ergebnis: Stand,
    /// Stehen nebeneinander über die halbe Breite.
    haupt: Vec<Wert>,
    werte: Vec<Wert>,
    /// Lange Texte über die ganze Breite.
    zeile: Option<Wert>,
}
impl Eintrag {
    fn zeige(self, ui: &mut Ui) -> bool {
        ui.separator();
        ui.spacing_mut().item_spacing.y = 3.;
        let klick = ui
            .horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.ergebnis.zeige(ui);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                        ui.selectable_label(self.gewaehlt, self.kennung).clicked()
                    })
                    .inner
                })
                .inner
            })
            .inner;
        reihen(ui, 2, self.haupt);
        let spalten = ((ui.available_width() / WERT) as usize).clamp(1, 4);
        reihen(ui, spalten, self.werte);
        if let Some(w) = self.zeile {
            zeige(ui, w);
        }
        klick
    }
}
fn reihen(ui: &mut Ui, spalten: usize, werte: Vec<Wert>) {
    let mut werte = werte.into_iter().peekable();
    while werte.peek().is_some() {
        ui.columns(spalten, |felder| {
            for (ui, w) in felder.iter_mut().zip(werte.by_ref()) {
                zeige(ui, w);
            }
        });
    }
}

/// Verteiler mit ihren Stromkreisen, je Eintrag ein eigener Bereich.
fn je_verteiler(
    e: &Editor,
    ui: &mut Ui,
    verteiler: impl Fn(u32, &Verteiler) -> Eintrag,
    kreis: impl Fn(u16, &Stromkreis) -> Eintrag,
) -> Option<Auswahl> {
    let mut wahl = None;
    for (&id, v) in &e.entwurf.verteiler {
        let klick = ui.push_id(("verteiler", id), |ui| verteiler(id, v).zeige(ui));
        if klick.inner {
            wahl = Some(Auswahl::Verteiler(id));
        }
        for (&nr, k) in e.entwurf.kreise.iter().filter(|(_, k)| k.verteiler == id) {
            if ui.push_id(("kreis", nr), |ui| kreis(nr, k).zeige(ui)).inner {
                wahl = Some(Auswahl::Kreis(nr));
            }
        }
    }
    wahl
}
fn kreiskennung(nr: u16, k: &Stromkreis) -> RichText {
    txt(format!("    {}  {}", kreisname(nr), k.name)).color(INK)
}
/// Organ der Zuleitung. Der oberste Verteiler hat hier keine.
fn zuleitung(e: &Editor, id: u32, v: &Verteiler) -> Vec<Wert> {
    v.einspeisung
        .and_then(|x| e.entwurf.verteiler.get(&x))
        .map(|vor| {
            vec![
                absicherung(e, Stelle::Verteiler(id)),
                wert("Einspeisung", format!("aus {}", vor.name), INK),
            ]
        })
        .unwrap_or_default()
}

fn leistungen(b: &Bilanz, g: Option<&Beleg>) -> Vec<Wert> {
    vec![
        wert("Summe", watt(b.summe), TEAL),
        wert("Anschluss", watt(b.anschluss), INK),
        oder_offen("Gleichz.", g.map(|g| komma(g.wert, 2))),
    ]
}
pub(super) fn verteilung(e: &Editor, ui: &mut Ui) -> Option<Auswahl> {
    kopf(ui, "Verteiler und Stromkreis", "Stand");
    let kein_lauf = || Stand::neu("Rechnung prüfen", RED);
    je_verteiler(
        e,
        ui,
        |id, v| {
            let b = Bilanz::lies(&e.stand, &verteiler_schritt(id));
            Eintrag {
                kennung: bold(&v.name, 14.),
                gewaehlt: e.auswahl == Auswahl::Verteiler(id),
                ergebnis: b.as_ref().map_or_else(kein_lauf, bilanzstand),
                haupt: zuleitung(e, id, v),
                werte: b
                    .as_ref()
                    .map_or_else(Vec::new, |b| leistungen(b, v.gleichzeitigkeit.as_ref())),
                zeile: b.as_ref().map(|b| {
                    let mut text = ["L1", "L2", "L3"]
                        .iter()
                        .zip(&b.nach)
                        .map(|(t, v)| format!("{t} {}", watt(*v)))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    let offen = b.luecken[2] > 0;
                    if offen {
                        text = format!("offen {} · {text}", watt(b.nach[3]));
                    }
                    wert("Phasen", text, if offen { WARNUNG } else { INK })
                }),
            }
        },
        |nr, k| {
            let b = Bilanz::lies(&e.stand, &kreis_schritt(nr));
            let mut werte = b
                .as_ref()
                .map_or_else(Vec::new, |b| leistungen(b, k.gleichzeitigkeit.as_ref()));
            werte.push(oder_offen("Phase", k.phase.map(|p| p.titel().into())));
            Eintrag {
                kennung: kreiskennung(nr, k),
                gewaehlt: e.auswahl == Auswahl::Kreis(nr),
                ergebnis: b.as_ref().map_or_else(kein_lauf, bilanzstand),
                haupt: vec![absicherung(e, Stelle::Kreis(nr)), leitung(k)],
                werte,
                zeile: None,
            }
        },
    )
}

pub(super) fn leitungen(e: &Editor, ui: &mut Ui) -> Option<Auswahl> {
    let mut wahl = None;
    kopf(ui, "Stromkreis", "Stand");
    for (&nr, k) in &e.entwurf.kreise {
        let laenge = Laenge::lies(&e.wegstand, nr);
        let strecke = |titel, v: Option<f64>| match v {
            Some(v) => wert(titel, meter(v), INK),
            None => wert(titel, "prüfen", RED),
        };
        let l = laenge.as_ref();
        let art = k.leitung.verlegeart.as_ref();
        let mut verlegeart = oder_offen("Verlegeart", art.map(|a| a.text.clone()));
        verlegeart.stand.hinweis = art.map(Angabe::herkunft).unwrap_or_default();
        let eintrag = Eintrag {
            kennung: txt(format!("{}  {}", kreisname(nr), k.name)).color(INK),
            gewaehlt: e.auswahl == Auswahl::Kreis(nr),
            ergebnis: laengenstand(l),
            haupt: vec![absicherung(e, Stelle::Kreis(nr)), leitung(k)],
            werte: vec![
                strecke("Länge", l.map(|l| l.gesamt)),
                strecke("Steigstrecke", l.map(|l| l.steigstrecke)),
                strecke("Längster Weg", l.map(|l| l.laengster_weg)),
            ],
            zeile: Some(verlegeart),
        };
        if ui.push_id(("kreis", nr), |ui| eintrag.zeige(ui)).inner {
            wahl = Some(Auswahl::Kreis(nr));
        }
    }
    wahl
}

/// Kernwerte der Bemessung. Kurzschlussströme und Vorschlag stehen mit allen
/// Zwischenwerten in den Nachweisen daneben.
const KERNWERTE: &[(&str, &str, &str)] = &[
    ("Betriebsstrom", "betriebsstrom", "A"),
    ("Belastbarkeit", "belastbarkeit", "A"),
    ("Spannungsfall", "spannungsfall", "%"),
    ("Grenze", "grenze", "%"),
];
pub(super) fn bemessung(e: &Editor, ui: &mut Ui) -> Option<Auswahl> {
    kopf(ui, "Verteiler und Stromkreis", "Prüfungen");
    je_verteiler(
        e,
        ui,
        |id, v| Eintrag {
            kennung: bold(&v.name, 14.),
            gewaehlt: e.auswahl == Auswahl::Verteiler(id),
            ergebnis: if v.einspeisung.is_some() {
                zusammenfassung(&[e.nachweise.verteiler(id)])
            } else {
                Stand::neu("", INK)
            },
            haupt: zuleitung(e, id, v),
            werte: Vec::new(),
            zeile: None,
        },
        |nr, k| {
            let nachweise = e.nachweise.kreis(nr);
            let n: Option<Nachweis> = nachweise.first().copied().flatten();
            Eintrag {
                kennung: kreiskennung(nr, k),
                gewaehlt: e.auswahl == Auswahl::Kreis(nr),
                ergebnis: zusammenfassung(&nachweise),
                haupt: vec![absicherung(e, Stelle::Kreis(nr)), leitung(k)],
                werte: KERNWERTE
                    .iter()
                    .map(|&(titel, name, einheit)| {
                        let v = n.and_then(|n| n.wert(name));
                        oder_offen(titel, v.map(|v| format!("{} {einheit}", komma(v, 2))))
                    })
                    .collect(),
                zeile: None,
            }
        },
    )
}

pub(super) fn verbraucher(
    e: &Editor,
    ui: &mut Ui,
    treffer: &[(&String, Option<&Verbraucher>, Option<&Zuordnung>)],
) -> Option<Auswahl> {
    let mut wahl = None;
    kopf(ui, "Verbraucher", "Stromkreis");
    for &(key, v, z) in treffer {
        let a = Auswahl::Verbraucher(key.clone());
        let eintrag = Eintrag {
            kennung: txt(v.map_or("Objekt fehlt", |v| v.name.as_str())).color(if v.is_some() {
                INK
            } else {
                RED
            }),
            gewaehlt: e.auswahl == a,
            ergebnis: match z {
                Some(z) => Stand::neu(kreisname(z.kreis), INK),
                None => Stand::neu("offen", WARNUNG),
            },
            haupt: vec![
                wert("Ort", v.map_or_else(String::new, |v| v.ort()), INK),
                match v.and_then(|v| v.leistung) {
                    Some(p) => wert("Leistung", watt(p), INK),
                    None => wert("Leistung", "fehlt", RED),
                },
            ],
            werte: vec![
                oder_offen(
                    "Phase",
                    z.and_then(|z| e.entwurf.phase(z)).map(|p| p.titel().into()),
                ),
                wert(
                    "Faktor",
                    v.map_or_else(String::new, |v| komma(v.faktor, 2)),
                    INK,
                ),
            ],
            zeile: Some(Wert {
                titel: "Quelle der Leistung",
                stand: quellenstand(v, z),
            }),
        };
        if ui.push_id(key, |ui| eintrag.zeige(ui)).inner {
            wahl = Some(a);
        }
    }
    wahl
}
