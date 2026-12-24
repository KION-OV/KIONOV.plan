//! BRA-04 · Abschottungen im Fenster „Brandabschnitte“ und im Grundriss.
//! Durchdringungen auswählen, einer Abschottung zuordnen, Nachweis und
//! Fachprüfung eintragen.
use super::abschottung::{verwaist, Durchbruch, Schott, Stelle, Vorgang};
use super::ansicht::{marke, zahl};
use super::dialog::{feldzeile, Belegeingabe};
use super::grenze::{ebenenname, paartitel};
use super::Auftrag;
use crate::app::{bold, txt, INK, RED, SUB, TEAL, WARNUNG};
use crate::detail::Book;
use crate::kern::Pt;
use eframe::egui::*;
use std::collections::BTreeSet;

/// Sitzungszustand. Nicht im Projekt gespeichert.
#[derive(Default)]
pub(super) struct Eingabe {
    /// Angehakte Durchdringungen.
    auswahl: BTreeSet<String>,
    schott: Option<u32>,
    bezeichnung: String,
    nachweis: Belegeingabe,
    person: String,
    datum: String,
    vermerk: String,
}

impl Eingabe {
    /// Nach einem ausgeführten Auftrag: neue Abschottung wählen, Auswahl leeren.
    pub(super) fn uebernommen(&mut self, a: &Auftrag, book: &Book) {
        let Auftrag::Abschottung { vorgang } = a else {
            return;
        };
        match vorgang {
            Vorgang::Anlegen { .. } => {
                self.schott = book.brandschutz.schotts.keys().last().copied();
                self.bezeichnung.clear();
                self.auswahl.clear();
            }
            Vorgang::Zuordnen { .. } | Vorgang::Loesen { .. } => self.auswahl.clear(),
            _ => {}
        }
    }

    /// Stellen im Geschoss: angehakte eingekreist, offene mit ihrem Grund.
    pub(super) fn zeichnen(
        &self,
        p: &Painter,
        stellen: &[Stelle],
        ebene: usize,
        map: &dyn Fn(Pt) -> Pos2,
    ) {
        // Eine Decke betrifft das Geschoss darüber und das darunter.
        let hier = |s: &Stelle| {
            let d = &s.durchgang;
            d.ebene == ebene || (d.wand.is_none() && d.ebene == ebene + 1)
        };
        for s in stellen.iter().filter(|s| hier(s)) {
            let ort = map(s.durchgang.ort);
            let gewaehlt = self.auswahl.contains(&s.durchgang.key)
                || (s.schott.is_some() && s.schott == self.schott);
            if gewaehlt {
                p.circle_stroke(ort, 13_f32, Stroke::new(2.5_f32, TEAL));
            }
            let Some(m) = s.maengel.first() else { continue };
            let mehr = match s.maengel.len() {
                1 => String::new(),
                n => format!(" +{}", n - 1),
            };
            let text = format!("{} {}{mehr}", s.durchgang.kennung(), m.titel());
            marke(p, ort + vec2(0., -20.), &text, farbe(s));
        }
    }
}

fn farbe(s: &Stelle) -> Color32 {
    if s.maengel.is_empty() {
        INK
    } else if s.abweichend() {
        RED
    } else {
        WARNUNG
    }
}

pub(super) fn zeigen(
    ui: &mut Ui,
    book: &Book,
    stellen: &[Stelle],
    e: &mut Eingabe,
    sofort: &mut Option<Auftrag>,
) {
    let b = &book.brandschutz;
    e.auswahl
        .retain(|k| stellen.iter().any(|s| s.durchgang.key == *k));
    let mut neu = None;
    ui.label(bold("Leitungen durch Abschnittsgrenzen", 12.5).color(SUB));
    if b.abschnitte.is_empty() {
        ui.label(txt("Noch kein Brandabschnitt. Zuerst unter „Abschnitte“ anlegen.").color(SUB));
    } else if stellen.is_empty() {
        ui.label(txt("Keine Leitung läuft durch eine Abschnittsgrenze.").color(SUB));
    }
    for s in stellen {
        stellenzeile(ui, book, s, e, &mut neu);
    }
    if !e.auswahl.is_empty() {
        feldzeile(
            ui,
            "Name",
            &mut e.bezeichnung,
            "Bezeichnung der Abschottung",
        );
        if !e.bezeichnung.trim().is_empty() && ui.button(txt("Abschottung anlegen")).clicked() {
            neu = Some(Vorgang::Anlegen {
                bezeichnung: e.bezeichnung.clone(),
                stellen: e.auswahl.clone(),
            });
        }
    }
    if !b.schotts.is_empty() {
        ui.separator();
        ui.label(bold("Abschottungen", 12.5).color(SUB));
    }
    for s in b.schotts.values() {
        let gewaehlt = e.schott == Some(s.id);
        let zeile = format!("{} · {} Durchdringungen", s.titel(), s.stellen.len());
        if ui.selectable_label(gewaehlt, txt(zeile)).clicked() {
            e.schott = (!gewaehlt).then_some(s.id);
        }
        if e.schott == Some(s.id) {
            schottfelder(ui, s, e, &mut neu);
        }
    }
    for h in verwaist(book, stellen) {
        ui.label(txt(format!("! {h}")).color(WARNUNG));
    }
    ui.add_space(4.);
    ui.label(
        txt("Vergleich belegter Angaben. Ob eine Abschottung geeignet ist, entscheidet die Fachprüfung.")
            .size(11.)
            .color(SUB),
    );
    if let Some(vorgang) = neu {
        *sofort = Some(Auftrag::Abschottung { vorgang });
    }
}

fn stellenzeile(ui: &mut Ui, book: &Book, s: &Stelle, e: &mut Eingabe, neu: &mut Option<Vorgang>) {
    let d = &s.durchgang;
    let mut an = e.auswahl.contains(&d.key);
    let text = format!(
        "{} · {} · {}",
        d.kennung(),
        d.titel,
        ebenenname(book, d.ebene)
    );
    if ui.checkbox(&mut an, txt(text)).changed() {
        if an {
            e.auswahl.insert(d.key.clone());
        } else {
            e.auswahl.remove(&d.key);
        }
    }
    ui.indent(("bra-stelle", &d.key), |ui| {
        ui.label(txt(s.status()).color(farbe(s)));
        ui.label(
            txt(format!(
                "{} · x {} y {} z {} m · {}",
                paartitel(d.paar),
                zahl(d.ort.x, 2),
                zahl(d.ort.y, 2),
                zahl(d.z, 2),
                s.durchbruch.titel()
            ))
            .color(SUB),
        );
        if s.durchbruch == Durchbruch::Fehlt {
            ui.label(txt("Den Durchbruch in der Leitungskoordination anfragen oder in der Decke als Öffnung anlegen.").color(SUB));
        }
        if let Some(w) = &s.anforderung {
            ui.label(txt(format!("Gefordert {} · {}", w.anzeige(), w.herkunft())).color(SUB));
        }
        let schott = s.schott.and_then(|id| book.brandschutz.schotts.get(&id));
        if let Some(x) = schott {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(format!("Zugeordnet: {}", x.titel())));
                let knopf = Button::new(txt(format!("{} lösen", d.kennung())));
                if ui.add(knopf).clicked() {
                    *neu = Some(Vorgang::Loesen {
                        stellen: [d.key.clone()].into(),
                    });
                }
            });
        }
    });
}

fn schottfelder(ui: &mut Ui, s: &Schott, e: &mut Eingabe, neu: &mut Option<Vorgang>) {
    let schott = s.id;
    ui.horizontal_wrapped(|ui| {
        if !e.auswahl.is_empty() && ui.button(txt("Auswahl zuordnen")).clicked() {
            *neu = Some(Vorgang::Zuordnen {
                schott,
                stellen: e.auswahl.clone(),
            });
        }
        if ui.button(txt("Abschottung entfernen")).clicked() {
            *neu = Some(Vorgang::Entfernen { schott });
        }
    });
    let text = s.nachweis.as_ref().map_or_else(
        || "offen".to_string(),
        |w| format!("{} · {}", w.anzeige(), w.herkunft()),
    );
    ui.horizontal_wrapped(|ui| {
        ui.label(txt(format!("Nachweis: {text}")));
        if s.nachweis.is_some() && ui.button(txt("Nachweis entfernen")).clicked() {
            *neu = Some(Vorgang::NachweisEntfernen { schott });
        }
    });
    e.nachweis.felder(ui);
    match e.nachweis.wert() {
        Ok(wert) => {
            if ui.button(txt("Nachweis eintragen")).clicked() {
                *neu = Some(Vorgang::Nachweisen { schott, wert });
            }
        }
        Err(t) => {
            ui.label(txt(t).color(SUB));
        }
    }
    let text = s.pruefung.as_ref().map_or_else(
        || "offen".to_string(),
        |p| {
            let vermerk = if p.vermerk.is_empty() {
                String::new()
            } else {
                format!(" · {}", p.vermerk)
            };
            format!("{} · {}{vermerk}", p.person, p.datum)
        },
    );
    ui.label(txt(format!("Fachprüfung: {text}")));
    if s.nachweis.is_none() {
        return;
    }
    for (titel, feld, hinweis) in [
        ("Person", &mut e.person, "Name der Fachperson"),
        ("Datum", &mut e.datum, "JJJJ-MM-TT"),
        ("Vermerk", &mut e.vermerk, "Ergebnis, freiwillig"),
    ] {
        feldzeile(ui, titel, feld, hinweis);
    }
    if !e.person.trim().is_empty()
        && !e.datum.trim().is_empty()
        && ui.button(txt("Fachprüfung eintragen")).clicked()
    {
        *neu = Some(Vorgang::Pruefen {
            schott,
            person: e.person.clone(),
            datum: e.datum.clone(),
            vermerk: e.vermerk.clone(),
        });
    }
}
