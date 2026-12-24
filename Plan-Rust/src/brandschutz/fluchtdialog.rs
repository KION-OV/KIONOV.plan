//! BRA-03 · Fluchtwege im Fenster „Brandabschnitte“ und im Grundriss.
//! Ausgänge, gesicherte Bereiche, Sperren und Grenzwerte festlegen, Befunde
//! je Raum mit Stelle und Grund lesen.
use super::fluchtrechnung::schritt;
use super::fluchtwege::{fluchtstand, Fluchtstand, Fluchtwege, Groesse, Vorgang, Wegbefund};
use super::{Auftrag, R};
use crate::app::{bold, txt, Plan, INK, NAVY, RED, SUB, TEAL, WARNUNG};
use crate::detail::Book;
use crate::kern::Pt;
use crate::wegsuche::ansicht::{engstelle_zeichnen, unterbrechung_zeichnen, weg_zeichnen, zahl};
use crate::wegsuche::ebenenname;
use crate::wegsuche::grenzwert::{self, Urteil};
use eframe::egui::*;
use std::cell::RefCell;
use std::sync::Arc;

/// Sitzungszustand. Nicht im Projekt gespeichert.
#[derive(Default)]
pub(super) struct Eingabe {
    /// Gewählter Raum, sein Weg steht im Grundriss.
    raum: Option<String>,
    groesse: Groesse,
    grenzwert: grenzwert::Eingabe,
    cache: RefCell<Option<(u64, R<Arc<Fluchtstand>>)>>,
}

impl Plan {
    /// Fluchtwege zum aktuellen Modell. Nach jeder Änderung am Plan wird neu
    /// gesucht, ein alter Weg bleibt nie stehen.
    pub(crate) fn fluchtwege_stand(&self) -> R<Arc<Fluchtstand>> {
        let epoche = self.revision.epoch();
        let mut cache = self.brandschutz.flucht.cache.borrow_mut();
        if let Some((e, s)) = cache.as_ref() {
            if *e == epoche {
                return s.clone();
            }
        }
        let s = fluchtstand(&self.doc, &self.book).map(Arc::new);
        *cache = Some((epoche, s.clone()));
        s
    }

    /// Weg des gewählten Raums im aktiven Geschoss.
    pub(super) fn fluchtweg_zeichnen(&self, p: &Painter, map: &dyn Fn(Pt) -> Pos2) {
        let Some(key) = &self.brandschutz.flucht.raum else {
            return;
        };
        let Ok(s) = self.fluchtwege_stand() else {
            return;
        };
        let ebene = self.book.index();
        for a in &s.ausgaenge {
            for z in a.stellen.iter().filter(|z| z.ebene == ebene) {
                p.circle_stroke(map(z.ort), 9_f32, Stroke::new(2.5_f32, NAVY));
            }
        }
        let Some(b) = s.befunde.iter().find(|b| b.key == *key) else {
            return;
        };
        if let Some(z) = &b.zweiter {
            weg_zeichnen(p, &s.netz, &z.weg, ebene, "2. Weg", NAVY, true, map);
        }
        if let Some(w) = &b.erster {
            weg_zeichnen(p, &s.netz, w, ebene, "1. Weg", TEAL, false, map);
            let stelle = b.zu_schmal.as_ref().or(w.engste.as_ref());
            if let Some(e) = stelle.filter(|e| e.ebene == ebene) {
                let farbe = if b.zu_schmal.is_some() { RED } else { TEAL };
                engstelle_zeichnen(p, e, farbe, map);
            }
        } else if b.ebene == ebene {
            unterbrechung_zeichnen(p, map(b.mitte), "kein Weg zu einem Ausgang");
        }
    }
}

/// Eingaben und Befunde. Jede Änderung kommt als Auftrag zurück.
pub(super) fn zeigen(
    ui: &mut Ui,
    book: &Book,
    stand: &R<Arc<Fluchtstand>>,
    e: &mut Eingabe,
    sofort: &mut Option<Auftrag>,
) {
    let s = match stand {
        Ok(s) => s,
        Err(t) => {
            ui.label(txt(t.as_str()).color(RED));
            return;
        }
    };
    let f = &book.brandschutz.fluchtwege;
    let mut neu = None;
    ui.label(bold("Fluchtweg je Raum", 12.5).color(SUB));
    if s.ausgaenge.is_empty() {
        ui.label(
            txt("Noch kein Ausgang. Unten eine Tür ins Freie als Ausgang oder einen Raum als gesicherten Bereich festlegen.")
                .color(WARNUNG),
        );
    }
    for b in &s.befunde {
        raumzeile(ui, book, s, b, &mut e.raum);
    }
    for h in &s.hinweise {
        ui.label(txt(format!("! {h}")).color(WARNUNG));
    }
    ui.separator();
    ui.label(bold("Grenzwerte", 12.5).color(SUB));
    grenzwerte(ui, book, f, e, &mut neu);
    ui.separator();
    ui.label(bold("Türen", 12.5).color(SUB));
    tueren(ui, book, s, f, &mut neu);
    ui.separator();
    ui.label(bold("Gesicherte Bereiche", 12.5).color(SUB));
    for r in s.netz.raeume.iter().filter(|r| r.boden) {
        let mut an = f.gesichert.contains_key(&r.key);
        let text = format!("{} · {}", r.label, ebenenname(book, r.ebene));
        if ui.checkbox(&mut an, txt(text)).changed() {
            let raum = r.key.clone();
            neu = Some(if an {
                Vorgang::BereichSichern { raum }
            } else {
                Vorgang::BereichLoesen { raum }
            });
        }
    }
    ui.add_space(4.);
    ui.label(
        txt("Kürzester Weg entlang der Bauteile ab dem entferntesten Punkt des Raums. Vorbemessung, keine Aussage zur Zulässigkeit.")
            .size(11.)
            .color(SUB),
    );
    if let Some(vorgang) = neu {
        *sofort = Some(Auftrag::Fluchtweg { vorgang });
    }
}

fn raumzeile(
    ui: &mut Ui,
    book: &Book,
    s: &Fluchtstand,
    b: &Wegbefund,
    gewaehlt: &mut Option<String>,
) {
    let aktiv = gewaehlt.as_deref() == Some(b.key.as_str());
    let schwer = b.schwerstes();
    let laenge = b.erster.as_ref().map_or_else(
        || "kein Weg".to_string(),
        |w| format!("{} m", zahl(w.laenge, 2)),
    );
    let text = format!(
        "{} · {} · {laenge} · {}",
        b.label,
        ebenenname(book, b.ebene),
        schwer.titel()
    );
    if ui
        .selectable_label(aktiv, txt(text).color(schwer.farbe()))
        .on_hover_text("Weg im Grundriss zeigen")
        .clicked()
    {
        *gewaehlt = (!aktiv).then(|| b.key.clone());
    }
    if !aktiv {
        return;
    }
    let ziel = |n: usize| s.ausgaenge.get(n).map_or("", |a| a.titel.as_str());
    if let Some(w) = &b.erster {
        ui.label(txt(format!("1. Weg {laenge} bis {}", ziel(w.ziel))).color(INK));
        if let Some(e) = &w.engste {
            let mass = if e.roh { ", Rohbaumaß" } else { "" };
            let text = format!("Engste Stelle {} · {} m{mass}", e.name, zahl(e.breite, 2));
            ui.label(txt(text).color(INK));
        }
        if let Some(r) = s
            .rechnung
            .wert(&format!("{}.reserve", schritt(&b.key, false)))
        {
            ui.label(txt(format!("Reserve zur Weglänge {} m", zahl(r, 2))).color(SUB));
        }
    }
    if let Some(z) = &b.zweiter {
        let teil = if z.gemeinsam.is_empty() {
            "ohne gemeinsame Tür oder Treppe".to_string()
        } else {
            format!("gemeinsam mit dem ersten: {}", z.gemeinsam.join(", "))
        };
        let text = format!(
            "2. Weg {} m bis {}, {teil}",
            zahl(z.weg.laenge, 2),
            ziel(z.weg.ziel)
        );
        ui.label(txt(text).color(INK));
    }
    for (g, u) in b.urteile() {
        ui.label(txt(format!("{}: {}", g.titel(), u.text())).color(u.farbe()));
    }
    if let Some(p) = b.abgeschnitten {
        ui.label(
            txt(format!(
                "Ein Teil des Raums hat keinen Weg, etwa bei x {} m, y {} m.",
                zahl(p.x, 2),
                zahl(p.y, 2)
            ))
            .color(WARNUNG),
        );
    }
}

fn grenzwerte(
    ui: &mut Ui,
    book: &Book,
    f: &Fluchtwege,
    e: &mut Eingabe,
    neu: &mut Option<Vorgang>,
) {
    for groesse in Groesse::ALLE {
        let g = f.grenzwerte.get(&groesse);
        let (text, farbe) = match g {
            None => ("offen".to_string(), WARNUNG),
            Some(g) => match g.gilt(&book.regelwerk) {
                Ok(()) => (g.anzeige(), INK),
                Err(t) => (Urteil::Offen(t).text(), WARNUNG),
            },
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(format!("{}: {text}", groesse.titel())).color(farbe));
            if g.is_some() && ui.button(txt("Grenzwert entfernen")).clicked() {
                *neu = Some(Vorgang::GrenzwertEntfernen { groesse });
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        for g in Groesse::ALLE {
            ui.selectable_value(&mut e.groesse, g, txt(g.titel()));
        }
    });
    if !e.grenzwert.zeigen(ui, book) {
        return;
    }
    match e.grenzwert.angabe() {
        Ok(angabe) => {
            if ui.button(txt("Grenzwert eintragen")).clicked() {
                *neu = Some(Vorgang::GrenzwertSetzen {
                    groesse: e.groesse,
                    angabe,
                });
            }
        }
        Err(t) => {
            ui.label(txt(t).color(SUB));
        }
    }
}

fn tueren(ui: &mut Ui, book: &Book, s: &Fluchtstand, f: &Fluchtwege, neu: &mut Option<Vorgang>) {
    for t in &s.netz.tueren {
        let id = t.id;
        ui.horizontal_wrapped(|ui| {
            let licht = t.licht.map_or_else(
                || format!("Rohbau {} m, lichte Breite offen", zahl(t.rohbau(), 2)),
                |l| format!("licht {} m", zahl(l, 2)),
            );
            ui.label(txt(format!(
                "Tür #{id} · {} · {licht}",
                ebenenname(book, t.ebene)
            )));
            let mut ausgang = f.ausgaenge.contains_key(&id);
            if (t.nach_aussen() || ausgang)
                && ui
                    .checkbox(&mut ausgang, txt(format!("Ausgang #{id}")))
                    .changed()
            {
                *neu = Some(if ausgang {
                    Vorgang::AusgangSetzen {
                        tuer: id,
                        name: String::new(),
                    }
                } else {
                    Vorgang::AusgangEntfernen { tuer: id }
                });
            }
            let mut zu = f.gesperrt.contains_key(&id);
            if ui
                .checkbox(&mut zu, txt(format!("gesperrt #{id}")))
                .on_hover_text("Aus dem Wegenetz nehmen und alle Wege neu suchen")
                .changed()
            {
                *neu = Some(if zu {
                    Vorgang::TuerSperren {
                        tuer: id,
                        grund: String::new(),
                    }
                } else {
                    Vorgang::TuerFreigeben { tuer: id }
                });
            }
        });
    }
    if s.netz.tueren.is_empty() {
        ui.label(txt("Im Modell gibt es noch keine Tür.").color(WARNUNG));
    }
}
