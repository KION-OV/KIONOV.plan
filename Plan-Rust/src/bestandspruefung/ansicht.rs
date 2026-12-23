//! Abschnitt „Bestandsprüfung“ in den Eigenschaften von Wand, Fenster und
//! Tür. Die Eingabe wird zu einer [`Kontrollmessung`] und geht denselben Weg
//! wie beim Agenten: erst Vorschau, dann Übernahme. Das Fenster mit allen
//! Lücken steht in [`uebersicht`](super::uebersicht).
use super::{befehl::Geraet, *};
use crate::{
    app::{bold, txt, GUT, RED, SUB, WARNUNG},
    detailauftrag::Durch,
};
use eframe::egui::*;
use std::sync::Arc;

/// Spätestens nach dieser Zeit wird neu geprüft, auch wenn sich der
/// Projektstand nicht erkennbar geändert hat.
const FRISCH: f64 = 3.;

/// Letzter Bericht, damit nicht jedes Bild neu abgleicht.
#[derive(Clone)]
struct Ablage {
    projekt: (String, u64, usize),
    zeit: f64,
    bericht: Arc<R<Bericht>>,
}

/// Offene Eingabe mit ihrer Vorschau.
#[derive(Clone)]
struct Eingabe {
    messung: Kontrollmessung,
    vorschau: Option<Vorschau>,
    fehler: String,
}

enum Wunsch {
    Zeigen(Stelle),
    Alle(Stelle),
    Uebernehmen(Kontrollmessung),
}

pub(super) fn farbe(s: Stand) -> Color32 {
    match s {
        Stand::Widerspruch => RED,
        Stand::Veraltet | Stand::Unklar | Stand::Angenommen => WARNUNG,
        Stand::Gestuetzt => SUB,
        Stand::Belegt => GUT,
    }
}
fn eingabe_id(s: &Stelle) -> Id {
    Id::new(("bestandspruefung-eingabe", format!("{s:?}")))
}

impl Plan {
    pub(crate) fn bestandspruefung_eigenschaften(&mut self, ui: &mut Ui, id: u32) {
        let Some(kind) = find(&self.doc, id).map(|i| i.kind) else {
            return;
        };
        let auswahl = Merkmal::an(kind);
        let Some(erstes) = auswahl.first() else {
            return;
        };
        let stelle = Stelle::neu(id, *erstes);
        let mut wunsch = None;
        ui.add_space(4.);
        CollapsingHeader::new("Bestandsprüfung")
            .id_salt(("bestandspruefung", id))
            .show(ui, |ui| {
                let bericht = self.bestandsbericht(ui.ctx());
                match &*bericht {
                    Ok(b) => wunsch = self.lage(ui, id, b),
                    Err(e) => {
                        ui.label(txt(e.clone()).color(RED));
                    }
                }
                if let Some(k) = messen(self, ui, &stelle, auswahl) {
                    wunsch = Some(Wunsch::Uebernehmen(k));
                }
            });
        match wunsch {
            Some(Wunsch::Zeigen(s)) => {
                self.stelle_zeigen(ui.ctx(), &s);
            }
            Some(Wunsch::Alle(s)) => self.bestandsluecken_oeffnen(Some(s)),
            Some(Wunsch::Uebernehmen(k)) => self.messung_eintragen(ui.ctx(), &stelle, &k),
            None => {}
        }
    }

    /// Übernimmt eine Eingabe aus [`messen`] und leert sie danach.
    pub(super) fn messung_eintragen(&mut self, c: &Context, s: &Stelle, k: &Kontrollmessung) {
        match self.kontrollmessung_uebernehmen(k) {
            Ok(v) => {
                c.data_mut(|d| d.remove::<Eingabe>(eingabe_id(s)));
                self.note(
                    format!(
                        "Messung ergänzt. {} Vorschläge geändert. Strg+Z nimmt sie zurück.",
                        v.aenderungen.len()
                    ),
                    false,
                )
            }
            Err(e) => self.note(e, true),
        }
    }

    pub(super) fn bestandsbericht(&self, c: &Context) -> Arc<R<Bericht>> {
        let ort = Id::new("bestandspruefung-bericht");
        let projekt = (
            self.book.meta.uid.clone(),
            self.revision.current(),
            self.book.index(),
        );
        let zeit = c.input(|i| i.time);
        if let Some(a) = c.data(|d| d.get_temp::<Ablage>(ort)) {
            if a.projekt == projekt && (0.0..FRISCH).contains(&(zeit - a.zeit)) {
                return a.bericht;
            }
        }
        let bericht = Arc::new(pruefen(&self.doc, &self.book, &[]));
        c.data_mut(|d| {
            d.insert_temp(
                ort,
                Ablage {
                    projekt,
                    zeit,
                    bericht: bericht.clone(),
                },
            )
        });
        bericht
    }

    /// Stand des Bauteils und die Lücke, die im Projekt zuerst zählt.
    fn lage(&self, ui: &mut Ui, id: u32, b: &Bericht) -> Option<Wunsch> {
        let mut wunsch = None;
        let mut eigene = b
            .vorschlaege
            .iter()
            .filter(|v| v.stelle.bauteil == id)
            .peekable();
        if eigene.peek().is_none() {
            ui.label(txt(
                "Noch kein Bestandsbezug. Mit der ersten Messung wird das Maß hier geprüft.",
            ));
        }
        for v in eigene {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(v.stelle.merkmal.name(), 12.));
                if let Some(mm) = v.plan_mm {
                    ui.label(txt(format!("{} mm", zahl(mm))));
                }
                ui.label(txt(v.stand.titel()).color(farbe(v.stand)));
            })
            .response
            .on_hover_text(format!("{}\n{}", v.grund, v.belege.join("\n")));
            if v.stand.ungeklaert() {
                ui.label(txt(&v.schritt));
            }
        }
        if let Some(l) = b.luecken.first() {
            ui.add_space(4.);
            ui.label(bold("Im Projekt zuerst klären", 12.));
            ui.label(txt(format!("{} · {}", l.titel, l.stand.titel())).color(farbe(l.stand)))
                .on_hover_text(&l.warum);
            for e in &l.entscheidungen {
                ui.label(txt(format!("{}: {}", e.stufe.titel(), e.text)));
            }
            ui.horizontal_wrapped(|ui| {
                if l.stelle.bauteil != id && ui.button("Bauteil zeigen").clicked() {
                    wunsch = Some(Wunsch::Zeigen(l.stelle.clone()));
                }
                if ui.button("Alle Lücken …").clicked() {
                    wunsch = Some(Wunsch::Alle(l.stelle.clone()));
                }
            });
            ui.label(txt(b.text()));
        }
        for h in &b.hinweise {
            ui.label(txt(h).color(WARNUNG));
        }
        wunsch
    }
}

/// Eingabe einer Kontrollmessung an einem Bauteil oder Scankandidaten.
/// Liefert sie erst nach „Messung übernehmen“.
pub(super) fn messen(
    p: &Plan,
    ui: &mut Ui,
    stelle: &Stelle,
    auswahl: &[Merkmal],
) -> Option<Kontrollmessung> {
    let ort = eingabe_id(stelle);
    let mut e = ui
        .data(|d| d.get_temp::<Eingabe>(ort))
        .unwrap_or_else(|| Eingabe {
            // Messwert und Unsicherheit bleiben leer, nie mit dem Planwert vorbelegt.
            messung: Kontrollmessung {
                bauteil: stelle.bauteil,
                kandidat: stelle.kandidat,
                merkmal: stelle.merkmal,
                mm: 0.,
                unsicherheit_mm: 0.,
                geraet: Geraet::default(),
                beleg: String::new(),
                durch: Durch::Hand,
                marke: None,
            },
            vorschau: None,
            fehler: String::new(),
        });
    let vorher = e.messung.clone();
    let mut fertig = None;
    ui.add_space(4.);
    ui.label(bold("Kontrollmessung", 12.));
    let k = &mut e.messung;
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_id_salt(ort.with("merkmal"))
            .selected_text(k.merkmal.name())
            .show_ui(ui, |ui| {
                for m in auswahl {
                    ui.selectable_value(&mut k.merkmal, *m, m.name());
                }
            });
        ComboBox::from_id_salt(ort.with("geraet"))
            .selected_text(k.geraet.titel())
            .show_ui(ui, |ui| {
                for g in Geraet::ALLE {
                    ui.selectable_value(&mut k.geraet, g, g.titel());
                }
            });
    });
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(&mut k.mm)
                .range(0.0..=1e6)
                .prefix("Gemessen ")
                .suffix(" mm"),
        );
        ui.add(
            DragValue::new(&mut k.unsicherheit_mm)
                .range(0.0..=1e4)
                .speed(0.1)
                .prefix("± ")
                .suffix(" mm"),
        );
    });
    ui.add(TextEdit::singleline(&mut k.beleg).hint_text("Blatt, Foto oder Protokoll"));
    if *k != vorher {
        e.vorschau = None;
        e.fehler.clear();
    }
    if ui.button("Vorschau").clicked() {
        match p.kontrollmessung_vorschau(&e.messung) {
            Ok(v) => {
                e.vorschau = Some(v);
                e.fehler.clear();
            }
            Err(t) => {
                e.vorschau = None;
                e.fehler = t;
            }
        }
    }
    if !e.fehler.is_empty() {
        ui.label(txt(&e.fehler).color(RED));
    }
    if let Some(v) = &e.vorschau {
        ui.label(txt(v.text()));
        ui.label(txt(
            "Das Modell bleibt unverändert. Neu ist nur der Messbeleg.",
        ));
        if ui.button("Messung übernehmen").clicked() {
            fertig = Some(Kontrollmessung {
                marke: Some(v.marke.clone()),
                ..e.messung.clone()
            });
        }
    }
    ui.data_mut(|d| d.insert_temp(ort, e));
    fertig
}
