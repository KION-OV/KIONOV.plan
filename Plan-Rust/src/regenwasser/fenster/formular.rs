//! Eingabeformular für genau eine Änderung, mit Vorschau der Summen.
use super::uebersicht::{farbpunkt, ohne_ablauf, wert};
use super::*;
use crate::app::{SUB, TEAL, WARNUNG};

/// Überschrift und Beschriftung der Übernahme.
fn titel(e: &Entwurf, b: &Book) -> (String, &'static str) {
    let dachname = |id: &str| -> String {
        daecher(b)
            .iter()
            .find(|d| d.id == id)
            .map_or("Dach fehlt".into(), |d| d.name.clone())
    };
    let w = &b.regenwasser;
    match e {
        Entwurf::Wasser(v) => match v {
            Vorgang::Regen { .. } => ("Regenspende".into(), "Übernehmen"),
            Vorgang::RegenEntfernen => ("Regenspende entfernen".into(), "Entfernen"),
            Vorgang::Beiwert { dach, .. } => (
                format!("Abflussbeiwert für {}", dachname(dach)),
                "Übernehmen",
            ),
            Vorgang::BeiwertEntfernen { dach } => (
                format!("Abflussbeiwert für {} entfernen", dachname(dach)),
                "Entfernen",
            ),
            Vorgang::Rinne { .. } => ("Rinne".into(), "Übernehmen"),
            Vorgang::RinneEntfernen { id } => {
                let r = w.rinnen.iter().find(|r| r.id == *id);
                let name = r.map_or("Rinne", |r| r.name.as_str());
                (format!("{name} entfernen"), "Entfernen")
            }
            Vorgang::Fallrohr { .. } => ("Fallrohr".into(), "Übernehmen"),
            Vorgang::FallrohrEntfernen { id } => {
                let f = w.fallrohre.iter().find(|f| f.id == *id);
                let name = f.map_or("Fallrohr", |f| f.name.as_str());
                (format!("{name} entfernen"), "Entfernen")
            }
            Vorgang::Vorschlag { dach } => {
                (format!("Vorschlag für {}", dachname(dach)), "Übernehmen")
            }
            // REG-02: Anlagen haben eine eigene Seite mit Maske.
            Vorgang::Rueckhaltung { .. } => ("Rückhaltung".into(), "Übernehmen"),
            Vorgang::Versickerung { .. } => ("Versickerung".into(), "Übernehmen"),
            // REG-04: Das Netz hat eine eigene Seite.
            Vorgang::NetzzielSetzen { .. }
            | Vorgang::NetzzielEntfernen { .. }
            | Vorgang::NetzbeiwertSetzen { .. }
            | Vorgang::NetzbeiwertEntfernen { .. }
            | Vorgang::Netzzuordnung => ("Grundstück".into(), "Übernehmen"),
        },
        Entwurf::Ablauf { .. } => ("Ablauf".into(), "Übernehmen"),
        Entwurf::AblaufEntfernen { dach, id } => {
            let a = daecher(b)
                .iter()
                .filter(|d| d.id == *dach)
                .flat_map(|d| &d.ablaeufe)
                .find(|a| a.id == *id);
            let name = a.map_or("Ablauf", |a| a.name.as_str());
            (format!("{name} entfernen"), "Entfernen")
        }
    }
}

pub(super) fn zeigen(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let Editor {
        formular,
        bild,
        verwerfen,
        ..
    } = e;
    let f = formular.as_mut()?;
    let bild = bild.as_ref()?;
    let netz = &bild.gezeigt()?.netz;
    let (titel, aktion) = titel(&f.entwurf, u.book);
    ScrollArea::vertical()
        .id_salt("regen-formular")
        .max_height((h - 50.).max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(bold(titel, 18.));
            felder(ui, u, netz, f);
            ui.add_space(8.);
            match &bild.vorschau {
                Some(Ok(v)) => {
                    ui.label(txt(format!("Vorschau: {}", v.text)).size(13.).color(TEAL));
                    match &v.ergebnis {
                        Ok(neu) => vergleich(ui, neu, bild.bisher.as_ref().ok()),
                        Err(g) => {
                            ui.label(txt(g.as_str()).color(WARNUNG));
                        }
                    }
                }
                Some(Err(g)) => {
                    // Ein eben geöffnetes Formular ist noch kein Fehler.
                    let farbe = if f.geaendert() { WARNUNG } else { SUB };
                    ui.label(txt(g.as_str()).size(13.).color(farbe));
                }
                None => {}
            }
        });
    let mut tat = None;
    ui.horizontal_wrapped(|ui| {
        if *verwerfen {
            ui.label(bold("Eingaben verwerfen?", 14.).color(RED));
            if ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
            if ui.add(knopf("Weiter bearbeiten", true)).clicked() {
                tat = Some(Tat::Weiter);
            }
            return;
        }
        if ui.add(knopf("Abbrechen", false)).clicked() {
            tat = Some(Tat::Verwerfen);
        }
        let bereit = matches!(bild.vorschau, Some(Ok(_)));
        if ui.add_enabled(bereit, knopf(aktion, true)).clicked() {
            tat = Some(Tat::Uebernehmen);
        }
    });
    tat
}

pub(super) fn textfeld(ui: &mut Ui, name: &str, hinweis: &str, wert: &mut String) {
    let l = ui.label(bold(name, 13.));
    ui.add(
        TextEdit::singleline(wert)
            .hint_text(hinweis)
            .desired_width(300.),
    )
    .labelled_by(l.id);
}
pub(super) fn belegfelder(ui: &mut Ui, b: &mut Beleg) {
    textfeld(
        ui,
        "Quelle",
        "Regelwerk, Datensatz oder Festlegung",
        &mut b.quelle,
    );
    textfeld(ui, "Stand der Quelle", "Ausgabe oder Datum", &mut b.stand);
}
fn haken<T: PartialEq>(ui: &mut Ui, liste: &mut Vec<T>, wert: T, text: String) {
    let mut an = liste.contains(&wert);
    if ui.checkbox(&mut an, text).changed() {
        umschalten(liste, wert);
    }
}
/// Auswahl eines Dachs. Meldet einen Wechsel.
fn dachwahl(ui: &mut Ui, b: &Book, wahl: &mut String) -> bool {
    let vorher = wahl.clone();
    let name = daecher(b)
        .iter()
        .find(|d| d.id == vorher)
        .map_or("Dach wählen", |d| d.name.as_str());
    ui.label(bold("Dach", 13.));
    ComboBox::from_id_salt("regen-dach")
        .selected_text(name)
        .width(260.)
        .show_ui(ui, |ui| {
            for d in daecher(b) {
                ui.selectable_value(wahl, d.id.clone(), d.name.as_str());
            }
        });
    *wahl != vorher
}

fn felder(ui: &mut Ui, u: &Umfeld, netz: &Netz, f: &mut Formular) {
    let Formular {
        entwurf,
        zahlen,
        durchmesser,
        ..
    } = f;
    let [eins, zwei] = zahlen;
    match entwurf {
        Entwurf::Wasser(Vorgang::Regen { regen }) => {
            textfeld(ui, "Regenspende in l/(s·ha)", "Wert in l/(s·ha)", eins);
            textfeld(ui, "Regendauer in min", "Wert in min", zwei);
            belegfelder(ui, &mut regen.beleg);
        }
        Entwurf::Wasser(Vorgang::Beiwert { beleg, .. }) => {
            textfeld(ui, "Abflussbeiwert", "Wert über 0 bis 1", eins);
            belegfelder(ui, beleg);
        }
        Entwurf::Wasser(Vorgang::Rinne { rinne }) => rinnenfelder(ui, u, netz, rinne),
        Entwurf::Wasser(Vorgang::Fallrohr { fallrohr }) => {
            fallrohrfelder(ui, u, netz, fallrohr);
            if matches!(fallrohr.ziel, Some(Ziel::Dach { .. })) {
                ui.label(txt("Auslauf im Grundriss anklicken oder eingeben"));
                textfeld(ui, "Auslauf X in m", "X-Koordinate", eins);
                textfeld(ui, "Auslauf Y in m", "Y-Koordinate", zwei);
            }
        }
        Entwurf::Ablauf { dach, ablauf } => {
            ui.label(txt("Lage im Grundriss anklicken oder eingeben"));
            textfeld(ui, "Lage X in m", "X-Koordinate", eins);
            textfeld(ui, "Lage Y in m", "Y-Koordinate", zwei);
            textfeld(ui, "Durchmesser in mm", "offen", durchmesser);
            textfeld(ui, "Name", "wird sonst ergänzt", &mut ablauf.name);
            // Ein vorhandener Ablauf bleibt bei seinem Dach.
            let vorhanden = daecher(u.book)
                .iter()
                .any(|d| d.ablaeufe.iter().any(|a| a.id == ablauf.id));
            if !vorhanden {
                dachwahl(ui, u.book, dach);
            }
        }
        Entwurf::Wasser(Vorgang::Vorschlag { .. }) => {
            ui.label(txt(
                "Jede Traufe ohne Rinne erhält eine Rinne zum nächstgelegenen Ablauf, jeder Ablauf ohne Fallrohr ein Fallrohr. Vorhandene Angaben bleiben, die Einleitstellen bleiben offen.",
            ));
        }
        Entwurf::Wasser(
            Vorgang::Rueckhaltung { .. }
            | Vorgang::Versickerung { .. }
            | Vorgang::NetzzielSetzen { .. }
            | Vorgang::NetzzielEntfernen { .. }
            | Vorgang::NetzbeiwertSetzen { .. }
            | Vorgang::NetzbeiwertEntfernen { .. }
            | Vorgang::Netzzuordnung,
        ) => {}
        Entwurf::Wasser(
            Vorgang::RegenEntfernen
            | Vorgang::BeiwertEntfernen { .. }
            | Vorgang::RinneEntfernen { .. }
            | Vorgang::FallrohrEntfernen { .. },
        )
        | Entwurf::AblaufEntfernen { .. } => {
            ui.label(txt("Die Vorschau zeigt die Summen ohne diese Angabe."));
        }
    }
}

fn rinnenfelder(ui: &mut Ui, u: &Umfeld, netz: &Netz, r: &mut Rinne) {
    textfeld(ui, "Name", "", &mut r.name);
    let vorhanden = u.book.regenwasser.rinnen.iter().any(|x| x.id == r.id);
    if !vorhanden && dachwahl(ui, u.book, &mut r.dach) {
        r.traufen.clear();
        r.ablaeufe.clear();
    }
    ui.label(bold("Angeschlossene Teilflächen", 13.));
    ui.label(txt("Auch im Grundriss anklickbar"));
    for t in netz.teilflaechen.iter().filter(|t| t.dach == r.dach) {
        let text = format!("{} · {} m²", traufname(t.traufe), zahl(t.grund, 2));
        haken(ui, &mut r.traufen, t.traufe, text);
    }
    // Bezüge auf ein geändertes Dach bleiben sichtbar und abwählbar.
    let fehlt: Vec<Traufe> = r
        .traufen
        .iter()
        .filter(|t| {
            !netz
                .teilflaechen
                .iter()
                .any(|x| x.dach == r.dach && x.traufe == **t)
        })
        .copied()
        .collect();
    for t in fehlt {
        let text = format!("{} · fehlt im Dachmodell", traufname(t));
        haken(ui, &mut r.traufen, t, text);
    }
    ui.label(bold("Rinne läuft zu", 13.));
    let am_dach: Vec<_> = netz.ablaeufe.iter().filter(|a| a.dach == r.dach).collect();
    if am_dach.is_empty() {
        ui.label(txt("Dieses Dach hat noch keinen Ablauf.").color(WARNUNG));
    }
    for a in &am_dach {
        haken(ui, &mut r.ablaeufe, a.id.clone(), a.name.clone());
    }
    let fehlt = r
        .ablaeufe
        .iter()
        .filter(|id| !am_dach.iter().any(|a| a.id == **id))
        .cloned()
        .collect();
    fehlende_ablaeufe(ui, &mut r.ablaeufe, fehlt);
}

fn fehlende_ablaeufe(ui: &mut Ui, liste: &mut Vec<String>, fehlt: Vec<String>) {
    for (i, id) in fehlt.into_iter().enumerate() {
        let text = format!("Fehlender Ablauf {} · nicht im Dachmodell", i + 1);
        haken(ui, liste, id, text);
    }
}

fn fallrohrfelder(ui: &mut Ui, u: &Umfeld, netz: &Netz, f: &mut Fallrohr) {
    textfeld(ui, "Name", "", &mut f.name);
    ui.label(bold("Angeschlossene Abläufe", 13.));
    ui.label(txt("Auch im Grundriss anklickbar"));
    for a in &netz.ablaeufe {
        let dach = daecher(u.book).iter().find(|d| d.id == a.dach);
        let text = format!("{} · {}", a.name, dach.map_or("", |d| d.name.as_str()));
        haken(ui, &mut f.ablaeufe, a.id.clone(), text);
    }
    let fehlt = f
        .ablaeufe
        .iter()
        .filter(|id| !netz.ablaeufe.iter().any(|a| a.id == **id))
        .cloned()
        .collect();
    fehlende_ablaeufe(ui, &mut f.ablaeufe, fehlt);
    ui.label(bold("Entwässert in", 13.));
    ui.horizontal_wrapped(|ui| {
        if ui.radio(f.ziel.is_none(), "noch offen").clicked() {
            f.ziel = None;
        }
        let an = matches!(f.ziel, Some(Ziel::Einleitung { .. }));
        if ui.radio(an, "Einleitstelle").clicked() && !an {
            f.ziel = Some(Ziel::Einleitung {
                name: String::new(),
            });
        }
        let an = matches!(f.ziel, Some(Ziel::Dach { .. }));
        if ui.radio(an, "tieferes Dach").clicked() && !an {
            // Das eigene Dach kommt als Ziel nicht infrage.
            let eigen = |id: &str| {
                netz.ablaeufe
                    .iter()
                    .any(|a| a.dach == id && f.ablaeufe.contains(&a.id))
            };
            let dach = daecher(u.book).iter().find(|d| !eigen(&d.id));
            f.ziel = Some(Ziel::Dach {
                dach: dach.map_or(String::new(), |d| d.id.clone()),
                ort: Pt::default(),
            });
        }
    });
    match &mut f.ziel {
        Some(Ziel::Einleitung { name }) => {
            textfeld(ui, "Einleitstelle", "Kanal, Versickerung, Zisterne …", name)
        }
        Some(Ziel::Dach { dach, .. }) => {
            dachwahl(ui, u.book, dach);
        }
        None => {}
    }
}

/// Summen nach der Änderung. Der bisherige Wert steht dabei, wo er abweicht.
fn vergleich(ui: &mut Ui, neu: &Auswertung, alt: Option<&Auswertung>) {
    ui.add_space(6.);
    ui.label(bold("Summen mit dieser Änderung", 14.));
    let zeile = |name: &str, neu: String, alt: Option<String>| match alt {
        Some(alt) if alt != neu => format!("{name} {neu} (bisher {alt})"),
        _ => format!("{name} {neu}"),
    };
    let flaeche = |a: &Auswertung| format!("{} m²", zahl(ohne_ablauf(a), 2));
    let text = zeile("Ohne Ablauf", flaeche(neu), alt.map(flaeche));
    let farbe = if ohne_ablauf(neu) > 0. { RED } else { INK };
    ui.label(txt(text).size(13.).color(farbe));
    for (i, s) in neu.fallrohre.iter().enumerate() {
        let vorher = alt.and_then(|a| a.fallrohre.iter().find(|f| f.id == s.id));
        ui.horizontal(|ui| {
            farbpunkt(ui, i);
            ui.label(bold(s.name.as_str(), 13.));
            if alt.is_some() && vorher.is_none() {
                ui.label(txt("neu").color(TEAL));
            }
        });
        let grund = |s: &rechenstand::Summe| wert(s.grund, 2, "m²");
        let abfluss = |s: &rechenstand::Summe| wert(s.abfluss, 2, "l/s");
        ui.label(txt(zeile("Grundfläche", grund(s), vorher.map(grund))));
        ui.label(txt(zeile("Abfluss", abfluss(s), vorher.map(abfluss))));
        if let Some(m) = &s.meldung {
            ui.label(txt(m.as_str()).color(WARNUNG));
        }
    }
    let weg = alt.into_iter().flat_map(|a| &a.fallrohre);
    for s in weg.filter(|s| !neu.fallrohre.iter().any(|n| n.id == s.id)) {
        ui.label(txt(format!("{} entfällt", s.name)).color(WARNUNG));
    }
}
