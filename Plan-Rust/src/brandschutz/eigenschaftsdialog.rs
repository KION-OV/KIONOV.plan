//! BRA-02 · Eigenschaften im Fenster „Brandabschnitte“: Abweichungen als
//! Liste mit Stelle und die Eingabe am gewählten Bauteil.
use super::eigenschaften::{Befund, Inhalt, Merkmal, Merkmalswert, Status};
use super::{Auftrag, Auswertung, Belegart};
use crate::app::{bold, txt, INK, RED, SUB, WARNUNG};
use crate::detail::Book;
use eframe::egui::*;

/// Sitzungszustand der Eingabe.
#[derive(Default)]
pub(super) struct Eingabe {
    merkmal: Merkmal,
    art: Belegart,
    klasse: String,
    /// `None`, solange nichts gewählt ist. Es gibt keine Vorbelegung.
    ja: Option<bool>,
    quelle: String,
    stand: String,
}
impl Eingabe {
    fn wert(&self) -> Option<Merkmalswert> {
        let inhalt = match (self.merkmal, self.ja) {
            (Merkmal::Baustoff, Some(false)) if self.art == Belegart::Anforderung => Inhalt::Nein,
            (Merkmal::Baustoff, _) => Inhalt::Klasse(self.klasse.trim().into()),
            (_, Some(true)) => Inhalt::Ja,
            (_, Some(false)) => Inhalt::Nein,
            (_, None) => return None,
        };
        Some(Merkmalswert {
            inhalt,
            quelle: self.quelle.trim().into(),
            stand: self.stand.trim().into(),
        })
    }
}

/// Bauteile, deren Nachweis abweicht, mit Stelle und Grund.
pub(super) fn abweichungen(
    ui: &mut Ui,
    book: &Book,
    a: &Auswertung,
    gewaehlt: &mut Option<String>,
) {
    let liste: Vec<&Befund> = a.befunde.iter().filter(|b| b.abweichend() > 0).collect();
    if liste.is_empty() {
        return;
    }
    ui.label(bold("Abweichende Nachweise", 12.5).color(SUB));
    for b in liste {
        let aktiv = gewaehlt.as_deref() == Some(b.bauteil.key.as_str());
        if ui
            .selectable_label(aktiv, txt(b.anzeige(book)).color(RED))
            .on_hover_text("Bauteil wählen und im Grundriss hervorheben")
            .clicked()
        {
            *gewaehlt = (!aktiv).then(|| b.bauteil.key.clone());
        }
    }
    ui.add_space(4.);
}

pub(super) fn zeigen(
    ui: &mut Ui,
    book: &Book,
    b: &Befund,
    e: &mut Eingabe,
    pruefen: &mut Option<Auftrag>,
) {
    ui.add_space(4.);
    ui.label(bold("Weitere Eigenschaften", 12.).color(SUB));
    let angaben = book.brandschutz.eigenschaften.get(&b.bauteil.key);
    for z in &b.zeilen {
        let Some(m) = z.merkmal else { continue };
        let farbe = match z.status {
            Status::Offen(_) => WARNUNG,
            Status::Abweichung => RED,
            _ => INK,
        };
        ui.label(txt(format!("{}: {}", m.titel(), z.status.titel())).color(farbe));
        let Some(a) = angaben.and_then(|a| a.get(&m)) else {
            continue;
        };
        for (art, wert) in [
            (Belegart::Anforderung, &a.anforderung),
            (Belegart::Vorhanden, &a.vorhanden),
        ] {
            let Some(w) = wert else { continue };
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(format!(
                    "{}: {} · {}",
                    art.seite(),
                    w.anzeige(art),
                    w.quelle()
                )));
                if ui
                    .button(txt("Entfernen"))
                    .on_hover_text(format!("{} · {} entfernen", m.titel(), art.seite()))
                    .clicked()
                {
                    *pruefen = Some(Auftrag::EigenschaftEntfernen {
                        bauteil: b.bauteil.key.clone(),
                        merkmal: m,
                        art,
                    });
                }
            });
        }
    }
    eingabe(ui, b, e, pruefen);
}

fn eingabe(ui: &mut Ui, b: &Befund, e: &mut Eingabe, pruefen: &mut Option<Auftrag>) {
    if !e.merkmal.fuer(b.bauteil.art) {
        e.merkmal = Merkmal::Baustoff;
    }
    ui.horizontal_wrapped(|ui| {
        for m in Merkmal::ALLE.into_iter().filter(|m| m.fuer(b.bauteil.art)) {
            if ui
                .selectable_label(e.merkmal == m, txt(m.titel()))
                .clicked()
            {
                e.merkmal = m;
                e.ja = None;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        for art in Belegart::ALLE {
            if ui
                .selectable_label(e.art == art, txt(art.seite()))
                .clicked()
            {
                e.art = art;
                e.ja = None;
            }
        }
    });
    let (ja, nein) = match e.art {
        Belegart::Anforderung => ("gefordert", "nicht gefordert"),
        Belegart::Vorhanden => ("vorhanden", "nicht vorhanden"),
    };
    let baustoff = e.merkmal == Merkmal::Baustoff;
    if !baustoff || e.art == Belegart::Anforderung {
        ui.horizontal(|ui| {
            for (wert, titel) in [(true, ja), (false, nein)] {
                if ui
                    .selectable_label(e.ja == Some(wert), txt(titel))
                    .clicked()
                {
                    e.ja = Some(wert);
                }
            }
        });
    }
    let feld = |ui: &mut Ui, titel: &str, text: &mut String, hinweis: &str| {
        ui.horizontal(|ui| {
            ui.add_sized([70., 20.], Label::new(txt(titel).color(SUB)));
            ui.add(
                TextEdit::singleline(text)
                    .id_salt(("eigenschaft", titel))
                    .hint_text(hinweis)
                    .desired_width(230.),
            );
        });
    };
    if baustoff && !(e.art == Belegart::Anforderung && e.ja == Some(false)) {
        feld(ui, "Klasse", &mut e.klasse, "Wortlaut aus dem Beleg");
    }
    feld(ui, "Quelle", &mut e.quelle, "Dokument oder Prüfzeugnis");
    feld(ui, "Stand", &mut e.stand, "Ausgabe, Revision oder Datum");
    let Some(wert) = e.wert() else {
        ui.label(txt(format!("„{ja}“ oder „{nein}“ wählen.")).color(SUB));
        return;
    };
    match wert.pruefe(e.merkmal, e.art) {
        Ok(()) => {
            if ui.button(txt("Eigenschaft prüfen")).clicked() {
                *pruefen = Some(Auftrag::EigenschaftBelegen {
                    bauteil: b.bauteil.key.clone(),
                    merkmal: e.merkmal,
                    art: e.art,
                    wert,
                });
            }
        }
        Err(grund) => {
            ui.label(txt(grund).color(SUB));
        }
    }
}
