//! ELT-06 bis ELT-08 · Ansicht „Bemessung“: Prüfungen je Stromkreis mit Grund,
//! Zwischenwerte, Sprung zum Bauteil und die belegten Kennwerte.
use super::ansicht::{Auswahl, Editor};
use super::eingaben::{quellenfelder, sprung, Angabefeld, Folge};
use super::kennwert::{Kennwert, GRUPPEN};
use super::laengen::leitung_schritt;
use super::leitungsansicht::{als_angabe, querschnitt};
use super::nachweis::{Nachweis, Pruefung};
use super::schmal::{self, Stand};
use super::spannungsfall::massgebend;
use super::tabellen::zahl;
use super::*;
use crate::app::{bold, txt, GUT, INK, RED, TEAL, WARNUNG};
use eframe::egui::*;

/// Seite der Eigenschaften eines Stromkreises.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Blatt {
    #[default]
    Nachweise,
    Eingaben,
}

fn farbe(p: Pruefung) -> Color32 {
    match p {
        Pruefung::Offen => WARNUNG,
        Pruefung::Erfuellt => GUT,
        Pruefung::NichtErfuellt => RED,
    }
}

/// Zusammenfassung aller Prüfungen eines Stromkreises mit den Gründen.
fn gesamt(nachweise: &[Option<Nachweis>]) -> (String, Pruefung, String) {
    let (mut offen, mut verletzt) = (0, 0);
    let mut gruende = Vec::new();
    for n in nachweise {
        let Some(n) = n else {
            return (
                "Rechnung prüfen".into(),
                Pruefung::NichtErfuellt,
                "Ein Rechenschritt hat kein gültiges Ergebnis.".into(),
            );
        };
        for (titel, p, grund) in n.pruefungen() {
            match p {
                Pruefung::Erfuellt => continue,
                Pruefung::Offen => offen += 1,
                Pruefung::NichtErfuellt => verletzt += 1,
            }
            gruende.push(format!("{titel} · {}. {grund}", p.titel()));
        }
    }
    let (text, p) = match (verletzt, offen) {
        (0, 0) => ("alle erfüllt".to_string(), Pruefung::Erfuellt),
        (0, n) => (format!("{n} offen"), Pruefung::Offen),
        (n, 0) => (format!("{n} nicht erfüllt"), Pruefung::NichtErfuellt),
        (n, o) => (
            format!("{n} nicht erfüllt · {o} offen"),
            Pruefung::NichtErfuellt,
        ),
    };
    (text, p, gruende.join("\n"))
}

/// Spalten der Tabelle: Überschrift, Nachweis, Ergebnis, Nachkommastellen,
/// Einheit und zugehörige Prüfung.
type Spalte = (
    &'static str,
    usize,
    &'static str,
    usize,
    &'static str,
    &'static str,
);
const SPALTEN: &[Spalte] = &[
    (
        "Betriebsstrom",
        0,
        "betriebsstrom",
        2,
        "A",
        "pruef_belastbarkeit",
    ),
    (
        "Belastbarkeit",
        0,
        "belastbarkeit",
        2,
        "A",
        "pruef_belastbarkeit",
    ),
    (
        "Spannungsfall",
        0,
        "spannungsfall",
        2,
        "%",
        "pruef_spannungsfall",
    ),
    ("Grenze", 0, "grenze", 2, "%", "pruef_spannungsfall"),
    ("Vorschlag", 0, "vorschlag", 2, "mm²", "pruef_vorschlag"),
    ("Ik max. Anfang", 1, "ikmax_anfang", 0, "A", "pruef_stroeme"),
    ("Ik min. Ende", 1, "ikmin_ende", 0, "A", "pruef_stroeme"),
    ("Nennstrom", 2, "nennstrom", 2, "A", "pruef_ueberlast"),
];

/// Alle Verteiler und Stromkreise mit Kernwerten und Stand der Prüfungen.
pub(super) fn bemessung(e: &Editor, ui: &mut Ui, schmal: bool) -> Option<Auswahl> {
    let mut wahl = None;
    if e.entwurf.kreise.is_empty() {
        ui.label(bold("Noch keine Stromkreise", 16.));
        ui.label(txt(
            "Übernimm Zentralen und Gruppen aus dem Modell. Danach lassen sich Kennwerte und Prüfungen ergänzen.",
        ));
        return None;
    }
    if schmal {
        return schmal::bemessung(e, ui);
    }
    Grid::new("elektro.bemessung")
        .striped(true)
        .min_col_width(30.)
        .spacing(vec2(12., 8.))
        .show(ui, |ui| {
            ui.label(bold("Verteiler und Stromkreis", 13.));
            ui.label(bold("Prüfungen", 13.));
            ui.label(bold("Querschnitt", 13.));
            for s in SPALTEN {
                ui.label(bold(s.0, 13.));
            }
            ui.end_row();
            for (&id, v) in &e.entwurf.verteiler {
                let a = Auswahl::Verteiler(id);
                if ui
                    .selectable_label(e.auswahl == a, bold(&v.name, 14.))
                    .clicked()
                {
                    wahl = Some(a);
                }
                if v.einspeisung.is_some() {
                    zusammenfassung(&[e.nachweise.verteiler(id)]).zeige(ui);
                }
                ui.end_row();
                for (&nr, k) in e.entwurf.kreise.iter().filter(|(_, k)| k.verteiler == id) {
                    let a = Auswahl::Kreis(nr);
                    if ui
                        .selectable_label(
                            e.auswahl == a,
                            txt(format!("    {}  {}", kreisname(nr), k.name)).color(INK),
                        )
                        .clicked()
                    {
                        wahl = Some(a);
                    }
                    kreiszeile(e, ui, nr, k);
                    ui.end_row();
                }
            }
        });
    wahl
}

/// Stand aller Prüfungen mit den Gründen als Erklärung.
pub(super) fn zusammenfassung(nachweise: &[Option<Nachweis>]) -> Stand {
    let (text, p, hinweis) = gesamt(nachweise);
    Stand {
        text,
        farbe: farbe(p),
        hinweis,
    }
}
fn kreiszeile(e: &Editor, ui: &mut Ui, nr: u16, k: &Stromkreis) {
    let nachweise = e.nachweise.kreis(nr);
    zusammenfassung(&nachweise).zeige(ui);
    match &k.leitung.querschnitt {
        Some(q) => zahl(ui, 76., mit_einheit(q.wert, "mm²"), INK),
        None => zahl(ui, 76., "offen".into(), WARNUNG),
    }
    for &(_, ix, name, stellen, einheit, pruefung) in SPALTEN {
        let n = nachweise.get(ix).copied().flatten();
        match n.and_then(|n| n.wert(name).map(|v| (n, v))) {
            Some((n, v)) => {
                let farbe = match n.pruefung(pruefung) {
                    Pruefung::NichtErfuellt => RED,
                    _ => INK,
                };
                zahl(ui, 88., format!("{} {einheit}", komma(v, stellen)), farbe);
            }
            None => zahl(ui, 88., "offen".into(), WARNUNG),
        }
    }
}

/// Verbraucher am Ende des längsten Wegs. Dort gilt der Spannungsfall.
fn entferntester(e: &Editor, nr: u16) -> Option<&bestand::Verbraucher> {
    let lauf = e.wegstand.ergebnisse.get(&leitung_schritt(nr))?.gueltig()?;
    let (key, _) = lauf
        .zwischenwerte
        .iter()
        .filter_map(|(k, (v, _))| k.strip_prefix("weg/").map(|k| (k, *v)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    e.modell.verbraucher.get(key)
}

fn blattwahl(ui: &mut Ui, blatt: &mut Blatt) {
    ui.horizontal(|ui| {
        ui.selectable_value(blatt, Blatt::Nachweise, "Nachweise");
        ui.selectable_value(blatt, Blatt::Eingaben, "Eingaben");
    });
    ui.separator();
}

/// Eigenschaften eines Stromkreises in der Ansicht „Bemessung“.
pub(super) fn kreis(e: &mut Editor, ui: &mut Ui, nr: u16) -> Folge {
    let mut folge = Folge::default();
    let Some(k) = e.entwurf.kreise.get(&nr).cloned() else {
        folge.auswahl = Some(Auswahl::Nichts);
        return folge;
    };
    ui.label(bold(format!("{} · {}", kreisname(nr), k.name), 16.));
    blattwahl(ui, &mut e.blatt);
    match e.blatt {
        Blatt::Nachweise => kreisnachweise(e, ui, nr, &k, &mut folge),
        Blatt::Eingaben => kreiseingaben(e, ui, nr, &k, &mut folge),
    }
    folge
}

fn kreisnachweise(e: &Editor, ui: &mut Ui, nr: u16, k: &Stromkreis, folge: &mut Folge) {
    let nachweise = e.nachweise.kreis(nr);
    freigabestand(ui, &e.nachweise.sperren(&e.entwurf, nr));
    vorschlag(ui, nr, k, nachweise.first().copied().flatten(), folge);
    let pending = e.pending();
    if let Some((v, p)) = e
        .entwurf
        .verteiler
        .get(&k.verteiler)
        .and_then(|v| v.netzpunkt.map(|p| (v, p)))
        .filter(|(_, p)| e.modell.zentralen.contains_key(p))
    {
        ui.label(txt(format!("Verteiler · {}", v.name)).color(INK));
        ui.push_id("anfang", |ui| {
            sprung(ui, pending, Ziel::Netzpunkt(p), folge)
        });
    }
    if let Some(v) = entferntester(e, nr) {
        ui.label(txt(format!("Ende des längsten Wegs · {}", v.name)).color(INK));
        ui.label(txt(v.ort()));
        ui.push_id("ende", |ui| sprung(ui, pending, v.ziel, folge));
    }
    ui.separator();
    pruefungen(ui, &nachweise);
}

/// Sperre der Fachfreigabe mit allen Gründen, auch aus den Zuleitungen.
fn freigabestand(ui: &mut Ui, sperren: &[String]) {
    if sperren.is_empty() {
        ui.label(txt("Bereit zur fachlichen Prüfung").color(GUT));
        ui.label(txt(
            "Alle Prüfungen sind erfüllt. Die Freigabe erteilt eine Elektrofachkraft.",
        ));
        return;
    }
    ui.label(txt("Fachfreigabe gesperrt").color(WARNUNG));
    CollapsingHeader::new(txt(format!("Gründe · {}", sperren.len())).color(INK))
        .id_salt("elektro.sperren")
        .show(ui, |ui| {
            for s in sperren {
                ui.label(txt(s));
            }
        });
}

/// Kleinster ausreichender Querschnitt mit seiner maßgebenden Bedingung.
fn vorschlag(ui: &mut Ui, nr: u16, k: &Stromkreis, n: Option<Nachweis>, folge: &mut Folge) {
    let Some((n, s)) = n.and_then(|n| n.wert("vorschlag").map(|s| (n, s))) else {
        return;
    };
    ui.label(
        bold(
            format!("Kleinster Querschnitt {}", mit_einheit(s, "mm²")),
            15.,
        )
        .color(TEAL),
    );
    ui.label(txt(format!(
        "Maßgebend: {}. Verglichen sind die eingetragenen Stufen.",
        massgebend(n.wert("massgebend").unwrap_or_default())
    )));
    if k.leitung.querschnitt.as_ref().map(|q| q.wert) != Some(s)
        && ui.button("Vorschlag als Querschnitt ansetzen").clicked()
    {
        folge.vorgaenge.push(Vorgang::QuerschnittSetzen {
            kreis: nr,
            beleg: Some(Beleg {
                wert: s,
                quelle: "Vorschlag der Vorbemessung in KIONOV.plan".into(),
                stand: format!("Eingabestand {}", n.eingaben()),
            }),
        });
    }
    ui.add_space(4.);
}

/// Prüfungen mit Grund, darunter Zwischenwerte und Eingaben zum Aufklappen.
fn pruefungen(ui: &mut Ui, nachweise: &[Option<Nachweis>]) {
    for (i, n) in nachweise.iter().enumerate() {
        let Some(n) = n else {
            ui.label(txt("Kein gültiges Ergebnis. Eingaben prüfen.").color(RED));
            continue;
        };
        for (titel, p, grund) in n.pruefungen() {
            ui.horizontal(|ui| {
                ui.label(txt(titel).color(INK));
                ui.label(txt(p.titel()).color(farbe(p)));
            });
            if !grund.is_empty() {
                ui.label(txt(grund).color(farbe(p)));
            }
        }
        ui.push_id(("elektro.nachweis", i), |ui| protokoll(ui, n));
        ui.add_space(6.);
    }
}

fn protokoll(ui: &mut Ui, n: &Nachweis) {
    let l = n.lauf;
    CollapsingHeader::new(txt("Zwischenwerte").color(INK))
        .id_salt("zwischenwerte")
        .show(ui, |ui| {
            ui.label(txt(format!(
                "{} · Version {} · Eingabestand {}",
                l.methode.name,
                l.methode.version,
                n.eingaben()
            )));
            Grid::new("werte")
                .striped(true)
                .spacing(vec2(12., 4.))
                .show(ui, |ui| {
                    for g in n
                        .groessen
                        .iter()
                        .filter(|g| !g.name.starts_with("pruef_") && g.name != "massgebend")
                    {
                        if let Some(v) = n.wert(g.name) {
                            zeile(ui, g.titel, v, g.einheit);
                        }
                    }
                    for (name, (v, einheit)) in &l.zwischenwerte {
                        zeile(ui, &name.replace('_', " "), *v, einheit);
                    }
                });
        });
    CollapsingHeader::new(txt("Eingaben und Quellen").color(INK))
        .id_salt("eingaben")
        .show(ui, |ui| {
            for (key, x) in &l.eingaben {
                let fehlt = key.contains("/fehlt/");
                let wert = if fehlt {
                    "offen".into()
                } else {
                    mit_einheit(x.wert, &x.einheit)
                };
                ui.label(
                    txt(format!("{} · {wert}", x.herkunft.objekt)).color(if fehlt {
                        WARNUNG
                    } else {
                        INK
                    }),
                );
                ui.label(txt(&x.herkunft.stand));
            }
        });
}
fn zeile(ui: &mut Ui, titel: &str, v: f64, einheit: &str) {
    ui.label(txt(titel));
    let einheit = if einheit == "1" { "" } else { einheit };
    ui.label(txt(format!("{} {einheit}", komma(v, 4))).color(INK));
    ui.end_row();
}

/// Ein Kennwert zum Aufklappen. Die Kopfzeile zeigt den wirksamen Wert.
fn kennwertfeld(
    ui: &mut Ui,
    f: &mut Angabefeld,
    kw: Kennwert,
    eigen: Option<&Beleg>,
    vorgabe: Option<(&Beleg, String)>,
) -> Option<Option<Beleg>> {
    let m = kw.merkmal();
    let gilt = eigen.or(vorgabe.as_ref().map(|v| v.0));
    let kopf = match gilt {
        Some(b) => format!("{} · {}", m.titel, mit_einheit(b.wert, m.einheit)),
        None => format!("{} · offen", m.titel),
    };
    let mut out = None;
    CollapsingHeader::new(txt(kopf).color(if gilt.is_some() { INK } else { WARNUNG }))
        .id_salt(("elektro.kennwert", m.name))
        .show(ui, |ui| {
            ui.label(txt(m.hinweis));
            if let (None, Some((b, wo))) = (eigen, &vorgabe) {
                ui.label(txt(format!("Vorgabe aus „{wo}“ · {}", b.text())).color(GUT));
            }
            let hinweis = match m.einheit {
                "1" => "Wert ohne Einheit".to_string(),
                einheit => format!("Wert in {einheit}"),
            };
            ui.add(
                TextEdit::singleline(&mut f.text)
                    .char_limit(24)
                    .desired_width(170.)
                    .hint_text(hinweis),
            );
            quellenfelder(ui, &mut f.quelle, &mut f.stand);
            ui.horizontal(|ui| {
                let wert = zahlwert(&f.text).filter(|v| kw.wert_ok(*v));
                let bereit = wert.is_some() && text_ok(&f.quelle, 120) && text_ok(&f.stand, 40);
                if ui
                    .add_enabled(bereit, Button::new("Ansetzen"))
                    .on_disabled_hover_text("Gültigen Wert, Quelle und Stand angeben.")
                    .clicked()
                {
                    out = wert.map(|wert| Some(als_beleg(wert, f)));
                }
                if eigen.is_some() && ui.button("Zurücknehmen").clicked() {
                    out = Some(None);
                }
            });
        });
    out
}
/// Zahl aus dem Textfeld, mit Komma oder Punkt.
pub(super) fn zahlwert(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite())
}
fn als_beleg(wert: f64, f: &Angabefeld) -> Beleg {
    Beleg {
        wert,
        quelle: f.quelle.trim().into(),
        stand: f.stand.trim().into(),
    }
}

fn kreiseingaben(e: &mut Editor, ui: &mut Ui, nr: u16, k: &Stromkreis, folge: &mut Folge) {
    ui.label(txt(
        "Werte für mehrere Stromkreise am Verteiler vorgeben. Ein eigener Wert geht vor.",
    ));
    for (i, (titel, liste)) in GRUPPEN.iter().enumerate() {
        ui.add_space(6.);
        gruppe(ui, i, titel, |ui| {
            if i == SCHUTZGRUPPE {
                organfeld(e, ui, Stelle::Kreis(nr), folge);
            }
            for &kw in liste.iter().filter(|kw| kw.am_kreis()) {
                let vorgabe = kw
                    .als_vorgabe()
                    .then(|| e.entwurf.kennwert_am_verteiler(k.verteiler, kw))
                    .flatten();
                let f = e.felder.kennwerte.entry(kw).or_default();
                if let Some(beleg) =
                    kennwertfeld(ui, f, kw, k.bemessung.kennwerte.get(&kw), vorgabe)
                {
                    folge.vorgaenge.push(Vorgang::KreisKennwert {
                        kreis: nr,
                        kennwert: kw,
                        beleg,
                    });
                }
            }
            // Die Belastbarkeit gehört zur ersten Gruppe.
            if i == 0 {
                belastbarkeit(e, ui, nr, k, folge);
            }
            if i == SCHUTZGRUPPE {
                ausnahmefeld(e, ui, nr, k, folge);
                selektivfeld(e, ui, Stelle::Kreis(nr), folge);
            }
        });
    }
}

/// Stelle der Gruppe „Schutz“ in [`GRUPPEN`].
const SCHUTZGRUPPE: usize = 2;

/// Eine Gruppe der Eingaben. Nur die erste ist zu Beginn offen.
fn gruppe(ui: &mut Ui, i: usize, titel: &str, inhalt: impl FnOnce(&mut Ui)) {
    CollapsingHeader::new(bold(titel, 14.))
        .id_salt(("elektro.gruppe", i))
        .default_open(i == 0)
        .show_unindented(ui, inhalt);
}

/// Aufklappbare Angabe mit Quelle. `Some(true)` setzt sie, `Some(false)`
/// nimmt sie zurück.
pub(super) fn klappfeld(
    ui: &mut Ui,
    titel: &str,
    gesetzt: Option<String>,
    (hinweis, platzhalter): (&str, &str),
    f: &mut Angabefeld,
    gueltig: impl Fn(&str) -> bool,
) -> Option<bool> {
    klappfeld_mit(ui, (titel, titel, true), gesetzt, hinweis, f, |ui, f| {
        ui.add(
            TextEdit::singleline(&mut f.text)
                .char_limit(96)
                .desired_width(292.)
                .hint_text(platzhalter),
        );
        gueltig(&f.text)
    })
}
/// Wie [`klappfeld`], mit eigener Eingabe über Quelle und Stand. `inhalt`
/// liefert, ob die Eingabe vollständig ist. `noetig` kennzeichnet eine
/// fehlende Angabe als offen.
pub(super) fn klappfeld_mit(
    ui: &mut Ui,
    (titel, kennung, noetig): (&str, &str, bool),
    gesetzt: Option<String>,
    hinweis: &str,
    f: &mut Angabefeld,
    inhalt: impl FnOnce(&mut Ui, &mut Angabefeld) -> bool,
) -> Option<bool> {
    let kopf = match &gesetzt {
        Some(t) if t.chars().count() > 24 => {
            format!("{titel} · {} …", t.chars().take(22).collect::<String>())
        }
        Some(t) => format!("{titel} · {t}"),
        None if noetig => format!("{titel} · offen"),
        None => format!("{titel} · keine Angabe"),
    };
    let farbe = if gesetzt.is_some() || !noetig {
        INK
    } else {
        WARNUNG
    };
    let mut out = None;
    CollapsingHeader::new(txt(kopf).color(farbe))
        .id_salt(("elektro.angabe", kennung))
        .show(ui, |ui| {
            ui.label(txt(hinweis));
            let vollstaendig = inhalt(ui, f);
            quellenfelder(ui, &mut f.quelle, &mut f.stand);
            ui.horizontal(|ui| {
                let bereit = vollstaendig && text_ok(&f.quelle, 120) && text_ok(&f.stand, 40);
                if ui
                    .add_enabled(bereit, Button::new("Ansetzen"))
                    .on_disabled_hover_text("Angabe, Quelle und Stand eintragen.")
                    .clicked()
                {
                    out = Some(true);
                }
                if gesetzt.is_some() && ui.button("Zurücknehmen").clicked() {
                    out = Some(false);
                }
            });
        });
    out
}
fn organfeld(e: &mut Editor, ui: &mut Ui, stelle: Stelle, folge: &mut Folge) {
    let gesetzt = e
        .entwurf
        .bemessung(stelle)
        .and_then(|b| b.organ.as_ref())
        .map(|a| a.text.trim().to_string());
    let f = &mut e.felder.organ;
    if let Some(setzen) = klappfeld(
        ui,
        "Schutzorgan",
        gesetzt,
        (
            "Ein anderes Organ nimmt die Gerätedaten des bisherigen zurück.",
            "Typ und Bezeichnung",
        ),
        f,
        |t| text_ok(t, 96),
    ) {
        folge.vorgaenge.push(Vorgang::OrganSetzen {
            stelle,
            angabe: setzen.then(|| als_angabe(f)),
        });
    }
}
fn ausnahmefeld(e: &mut Editor, ui: &mut Ui, nr: u16, k: &Stromkreis, folge: &mut Folge) {
    let gesetzt = k.bemessung.ohne_fehlerstrom.as_ref();
    // Mit eingetragenem Fehlerstromschutz braucht es keine Ausnahme.
    if gesetzt.is_none() && k.bemessung.kennwerte.contains_key(&Kennwert::Fehlerstrom) {
        return;
    }
    let f = &mut e.felder.ausnahme;
    if let Some(setzen) = klappfeld(
        ui,
        "Ausnahme Fehlerstrom",
        gesetzt.map(|a| a.text.trim().to_string()),
        (
            "Nur, wenn für diesen Stromkreis kein Fehlerstromschutz nötig ist.",
            "Begründung",
        ),
        f,
        |t| text_ok(t, 96),
    ) {
        folge.vorgaenge.push(Vorgang::FehlerstromAusnahme {
            kreis: nr,
            angabe: setzen.then(|| als_angabe(f)),
        });
    }
}
fn selektivfeld(e: &mut Editor, ui: &mut Ui, stelle: Stelle, folge: &mut Folge) {
    let paar = e.entwurf.organpaar(stelle);
    let veraltet = e
        .entwurf
        .bemessung(stelle)
        .is_some_and(|b| b.selektivitaet.is_some())
        && e.entwurf.selektivitaet(stelle).is_none();
    let gesetzt = e
        .entwurf
        .selektivitaet(stelle)
        .map(|b| mit_einheit(b.wert, "A"));
    let hinweis = match &paar {
        None => "Zuerst das Schutzorgan hier und in der Zuleitung eintragen.".to_string(),
        Some((vor, nach)) if veraltet => {
            format!("Die bisherige Grenze galt für ein anderes Gerätepaar. Jetzt {vor} vor {nach}.")
        }
        Some((vor, nach)) => format!("Herstellerangabe für {vor} vor {nach}."),
    };
    let f = &mut e.felder.selektivitaet;
    if let Some(setzen) = klappfeld(
        ui,
        "Selektivität bis",
        gesetzt,
        (hinweis.as_str(), "Grenze in A"),
        f,
        |t| paar.is_some() && zahlwert(t).is_some_and(|v| v > 0.),
    ) {
        folge.vorgaenge.push(Vorgang::SelektivitaetSetzen {
            stelle,
            beleg: zahlwert(&f.text)
                .filter(|_| setzen)
                .map(|wert| als_beleg(wert, f)),
        });
    }
}

/// Zulässige Ströme je Querschnitt. Aus dieser Reihe kommt der Vorschlag.
fn belastbarkeit(e: &mut Editor, ui: &mut Ui, nr: u16, k: &Stromkreis, folge: &mut Folge) {
    ui.add_space(6.);
    ui.label(bold("Belastbarkeit je Querschnitt", 14.));
    ui.label(txt(
        "Zulässiger Dauerstrom für diese Verlegung, mit allen Minderungen für Häufung und Temperatur.",
    ));
    for s in &k.bemessung.belastbarkeit {
        ui.horizontal(|ui| {
            ui.label(
                txt(format!(
                    "{} · {}",
                    mit_einheit(s.querschnitt, "mm²"),
                    mit_einheit(s.strom.wert, "A")
                ))
                .color(INK),
            )
            .on_hover_text(s.strom.text());
            if ui.small_button("Entfernen").clicked() {
                folge.vorgaenge.push(Vorgang::BelastbarkeitSetzen {
                    kreis: nr,
                    querschnitt: s.querschnitt,
                    beleg: None,
                });
            }
        });
    }
    let (flaeche, f) = &mut e.felder.stufe;
    ui.push_id("elektro.stufe", |ui| {
        ui.add(
            TextEdit::singleline(flaeche)
                .char_limit(12)
                .desired_width(170.)
                .hint_text("Querschnitt in mm²"),
        );
        ui.add(
            TextEdit::singleline(&mut f.text)
                .char_limit(12)
                .desired_width(170.)
                .hint_text("Belastbarkeit in A"),
        );
        quellenfelder(ui, &mut f.quelle, &mut f.stand);
        let mm2 = querschnitt(flaeche);
        let strom = zahlwert(&f.text).filter(|v| *v > 0.);
        let bereit =
            mm2.is_some() && strom.is_some() && text_ok(&f.quelle, 120) && text_ok(&f.stand, 40);
        if ui
            .add_enabled(bereit, Button::new("Stufe eintragen"))
            .on_disabled_hover_text("Querschnitt, Strom, Quelle und Stand angeben.")
            .clicked()
        {
            if let (Some(querschnitt), Some(wert)) = (mm2, strom) {
                folge.vorgaenge.push(Vorgang::BelastbarkeitSetzen {
                    kreis: nr,
                    querschnitt,
                    beleg: Some(als_beleg(wert, f)),
                });
            }
        }
    });
    ui.label(txt(
        "Den gewählten Querschnitt trägst du unter „Leitungen“ ein.",
    ));
}

/// Vorgaben am Verteiler in der Ansicht „Bemessung“.
pub(super) fn verteiler(e: &mut Editor, ui: &mut Ui, id: u32) -> Folge {
    let mut folge = Folge::default();
    let Some(v) = e.entwurf.verteiler.get(&id).cloned() else {
        folge.auswahl = Some(Auswahl::Nichts);
        return folge;
    };
    ui.label(bold(&v.name, 16.));
    if let Some(p) = v.netzpunkt.filter(|p| e.modell.zentralen.contains_key(p)) {
        sprung(ui, e.pending(), Ziel::Netzpunkt(p), &mut folge);
    }
    if v.einspeisung.is_some() {
        ui.separator();
        ui.label(bold("Schutz der Zuleitung", 14.));
        pruefungen(ui, &[e.nachweise.verteiler(id)]);
    }
    ui.separator();
    ui.label(txt(
        "Vorgaben gelten für alle Stromkreise dieses Verteilers und für nachgeordnete Verteiler.",
    ));
    for (i, (titel, liste)) in GRUPPEN.iter().enumerate() {
        ui.add_space(6.);
        gruppe(ui, i, titel, |ui| {
            if i == SCHUTZGRUPPE {
                ui.label(txt("Organ in der Zuleitung dieses Verteilers"));
                organfeld(e, ui, Stelle::Verteiler(id), &mut folge);
            }
            for &kw in liste.iter().filter(|kw| kw.am_verteiler()) {
                let vorgabe = e.entwurf.kennwert_am_verteiler(id, kw);
                let f = e.felder.kennwerte.entry(kw).or_default();
                if let Some(beleg) =
                    kennwertfeld(ui, f, kw, v.bemessung.kennwerte.get(&kw), vorgabe)
                {
                    folge.vorgaenge.push(Vorgang::VerteilerKennwert {
                        verteiler: id,
                        kennwert: kw,
                        beleg,
                    });
                }
            }
            if i == SCHUTZGRUPPE && v.einspeisung.is_some() {
                selektivfeld(e, ui, Stelle::Verteiler(id), &mut folge);
            }
        });
    }
    folge
}
