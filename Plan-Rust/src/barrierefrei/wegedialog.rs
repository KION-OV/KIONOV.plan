//! BAA-02 · Breiten und Höhen im Fenster „Bewegungsflächen“ und im
//! Grundriss. Jede Änderung wird ein [`Wegauftrag`].
use super::breiten::{
    breitenstand, raumschritt, tuerschritt, Breitenstand, Raumbefund, Tuerbefund,
};
use super::wege::{Groesse, Wegauftrag, Wege};
use super::{komma, R};
use crate::app::{bold, txt, Plan, INK, RED, SUB, TEAL, WARNUNG};
use crate::detail::Book;
use crate::kern::Pt;
use crate::wegsuche::ansicht::{engstelle_zeichnen, marke};
use crate::wegsuche::ebenenname;
use crate::wegsuche::grenzwert::{self, Urteil};
use crate::wegsuche::Engstelle;
use eframe::egui::*;
use std::cell::RefCell;
use std::sync::Arc;

#[derive(Clone, Copy, Default, PartialEq)]
enum Bereich {
    #[default]
    Flaechen,
    Breiten,
}

/// Gewählte Zeile, ihre Stelle steht im Grundriss.
#[derive(Clone, PartialEq)]
enum Wahl {
    Tuer(u32),
    Raum(String),
}

type Gemerkt<T> = RefCell<Option<(u64, R<Arc<T>>)>>;

/// Sitzungszustand. Nicht im Projekt gespeichert.
#[derive(Default)]
pub(super) struct Eingabe {
    bereich: Bereich,
    wahl: Option<Wahl>,
    groesse: Groesse,
    grenzwert: grenzwert::Eingabe,
    breiten: Gemerkt<Breitenstand>,
}
impl Eingabe {
    pub(super) fn zu_den_flaechen(&mut self) {
        self.bereich = Bereich::Flaechen;
    }
    /// Umschalter oben im Fenster.
    pub(super) fn bereiche(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (b, titel) in [
                (Bereich::Flaechen, "Flächen"),
                (Bereich::Breiten, "Breiten und Höhen"),
            ] {
                ui.selectable_value(&mut self.bereich, b, txt(titel));
            }
        });
    }
}

/// Ausgewerteter Bereich für ein Bild.
pub(super) enum Ansicht {
    Breiten(R<Arc<Breitenstand>>),
}

/// Rechnet einmal je Modellstand. Nach einer Änderung am Plan bleibt kein
/// altes Ergebnis stehen.
fn gemerkt<T>(cache: &Gemerkt<T>, epoche: u64, neu: impl FnOnce() -> R<T>) -> R<Arc<T>> {
    let mut cache = cache.borrow_mut();
    if let Some((e, s)) = cache.as_ref() {
        if *e == epoche {
            return s.clone();
        }
    }
    let s = neu().map(Arc::new);
    *cache = Some((epoche, s.clone()));
    s
}

impl Plan {
    pub(super) fn breiten_stand(&self) -> R<Arc<Breitenstand>> {
        gemerkt(
            &self.barrierefrei.wege.breiten,
            self.revision.epoch(),
            || breitenstand(&self.doc, &self.book),
        )
    }

    /// Offener Bereich neben den Bewegungsflächen. Gerechnet wird nur er.
    pub(super) fn barrierewege_ansicht(&self) -> Option<Ansicht> {
        match self.barrierefrei.wege.bereich {
            Bereich::Flaechen => None,
            Bereich::Breiten => Some(Ansicht::Breiten(self.breiten_stand())),
        }
    }

    /// Gewählte Stelle im aktiven Geschoss.
    pub(super) fn barrierewege_zeichnen(&self, p: &Painter, map: &dyn Fn(Pt) -> Pos2) {
        let ebene = self.book.index();
        if let Some(Ansicht::Breiten(Ok(s))) = self.barrierewege_ansicht() {
            match &self.barrierefrei.wege.wahl {
                Some(Wahl::Tuer(id)) => {
                    let t = s.tueren.iter().find(|t| t.id == *id && t.ebene == ebene);
                    if let Some(t) = t {
                        tuer_zeichnen(p, t, map);
                    }
                }
                Some(Wahl::Raum(key)) => {
                    let r = s.raeume.iter().find(|r| r.key == *key && r.ebene == ebene);
                    if let Some(r) = r {
                        raum_zeichnen(p, r, map);
                    }
                }
                None => {}
            }
        }
    }
}

/// Kein Urteil steht im Plan in Weiß oder Schwarz, damit die Marke lesbar bleibt.
fn markenfarbe(u: &Urteil) -> Color32 {
    match u {
        Urteil::Eingehalten => TEAL,
        andere => andere.farbe(),
    }
}

fn tuer_zeichnen(p: &Painter, t: &Tuerbefund, map: &dyn Fn(Pt) -> Pos2) {
    let stelle = Engstelle {
        ebene: t.ebene,
        von: t.von,
        bis: t.bis,
        breite: t.licht.map_or(t.rohbau[0], |l| l[0]),
        name: format!("Tür #{}", t.id),
        tuer: Some(t.id),
        roh: t.licht.is_none(),
    };
    engstelle_zeichnen(p, &stelle, markenfarbe(&t.breite), map);
}

fn raum_zeichnen(p: &Painter, r: &Raumbefund, map: &dyn Fn(Pt) -> Pos2) {
    if let (Some(e), Some(u)) = (&r.engste, &r.breite) {
        engstelle_zeichnen(p, e, markenfarbe(u), map);
    }
    let text = format!("lichte Höhe {} m", komma(r.hoehe.frei(), 2));
    marke(p, map(r.niedrig), &text, markenfarbe(&r.raumhoehe));
}

impl Ansicht {
    pub(super) fn zeigen(
        &self,
        ui: &mut Ui,
        book: &Book,
        e: &mut Eingabe,
        neu: &mut Option<Wegauftrag>,
    ) {
        match self {
            Self::Breiten(Ok(s)) => breiten(ui, book, s, e, neu),
            Self::Breiten(Err(t)) => {
                ui.label(txt(t.as_str()).color(RED));
            }
        }
    }
}

fn urteil(ui: &mut Ui, was: &str, u: &Urteil) {
    ui.label(txt(format!("{was}: {}", u.text())).color(u.farbe()));
}

fn breiten(
    ui: &mut Ui,
    book: &Book,
    s: &Breitenstand,
    e: &mut Eingabe,
    neu: &mut Option<Wegauftrag>,
) {
    ui.label(bold("Türen", 12.5).color(SUB));
    if s.tueren.is_empty() {
        ui.label(txt("Im Modell gibt es noch keine Tür.").color(SUB));
    }
    for t in &s.tueren {
        let u = t.schwerstes();
        let mass = t.licht.map_or_else(
            || format!("Rohbau {} m", komma(t.rohbau[0], 3)),
            |l| format!("licht {} m", komma(l[0], 3)),
        );
        let titel = format!(
            "Tür #{} · {} · {mass} · {}",
            t.id,
            ebenenname(book, t.ebene),
            u.titel()
        );
        if zeile(ui, titel, u, &mut e.wahl, Wahl::Tuer(t.id)) {
            ui.label(txt(t.masse()).color(INK));
            urteil(ui, Groesse::Tuerbreite.kurz(), &t.breite);
            urteil(ui, Groesse::Tuerhoehe.kurz(), &t.hoehe);
            reserve(ui, s, &tuerschritt(t.id));
        }
    }
    ui.separator();
    ui.label(bold("Räume und Flure", 12.5).color(SUB));
    if s.raeume.is_empty() {
        ui.label(txt("Im Modell gibt es noch keinen geschlossenen Raum.").color(SUB));
    }
    for r in &s.raeume {
        let u = r.schwerstes();
        let eng = r.engste.as_ref().map_or(String::new(), |x| {
            format!("engste Stelle {} m · ", komma(x.breite, 3))
        });
        let titel = format!(
            "{} · {} · {eng}Höhe {} m · {}",
            r.label,
            ebenenname(book, r.ebene),
            komma(r.hoehe.frei(), 3),
            u.titel()
        );
        if zeile(ui, titel, u, &mut e.wahl, Wahl::Raum(r.key.clone())) {
            raumtext(ui, r);
            reserve(ui, s, &raumschritt(&r.key));
        }
    }
    for h in &s.hinweise {
        ui.label(txt(format!("! {h}")).color(WARNUNG));
    }
    ui.separator();
    ui.label(bold("Grenzwerte", 12.5).color(SUB));
    grenzwerte(ui, book, &book.barrierefrei.wege, &Groesse::ALLE, e, neu);
    ui.add_space(4.);
    ui.label(
        txt("Verglichen wird die lichte Öffnung zwischen den Rahmen, nicht das Rohbaumaß und nicht der Flügel. Ein offenes Türblatt oder ein Griff kann sie weiter verengen, beides ist nicht modelliert. Vorbemessung, keine Aussage zur Erfüllung einer Norm.")
            .size(11.)
            .color(SUB),
    );
}

/// Abstand zum Grenzwert aus dem Rechenstand.
fn reserve(ui: &mut Ui, s: &Breitenstand, schritt: &str) {
    let teile: Vec<String> = [("Breite", "reserve_breite"), ("Höhe", "reserve_hoehe")]
        .into_iter()
        .filter_map(|(was, n)| {
            let v = s.rechnung.wert(&format!("{schritt}.{n}"))?;
            Some(format!("{was} {} m", komma(v, 3)))
        })
        .collect();
    if !teile.is_empty() {
        let text = format!("Abstand zum Grenzwert: {}", teile.join(", "));
        ui.label(txt(text).color(SUB));
    }
}

fn raumtext(ui: &mut Ui, r: &Raumbefund) {
    if let (Some(x), Some((a, b))) = (&r.engste, r.zwischen) {
        let m = x.mitte();
        ui.label(txt(format!(
            "Engste Stelle zwischen Tür #{a} und Tür #{b} bei x {} m, y {} m",
            komma(m.x, 2),
            komma(m.y, 2)
        )));
    }
    match &r.breite {
        Some(u) => urteil(ui, Groesse::Durchgangsbreite.kurz(), u),
        None => {
            ui.label(txt("Durchgangsbreite: nicht gemessen, weniger als zwei Türen").color(SUB));
        }
    }
    urteil(ui, Groesse::Raumhoehe.kurz(), &r.raumhoehe);
}

/// Wählbare Zeile. `true`, wenn darunter die Einzelheiten stehen.
fn zeile(ui: &mut Ui, titel: String, u: &Urteil, wahl: &mut Option<Wahl>, hier: Wahl) -> bool {
    let aktiv = wahl.as_ref() == Some(&hier);
    if ui
        .selectable_label(aktiv, txt(titel).color(u.farbe()))
        .on_hover_text("Stelle im Grundriss zeigen")
        .clicked()
    {
        *wahl = (!aktiv).then_some(hier);
    }
    aktiv
}

/// Grenzwerte der genannten Größen lesen, eintragen und entfernen.
fn grenzwerte(
    ui: &mut Ui,
    book: &Book,
    w: &Wege,
    groessen: &[Groesse],
    e: &mut Eingabe,
    neu: &mut Option<Wegauftrag>,
) {
    for groesse in groessen.iter().copied() {
        let g = w.grenzwerte.get(&groesse);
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
                *neu = Some(Wegauftrag::GrenzwertEntfernen { groesse });
            }
        });
    }
    if !groessen.contains(&e.groesse) {
        e.groesse = groessen[0];
    }
    ui.horizontal_wrapped(|ui| {
        for g in groessen.iter().copied() {
            ui.selectable_value(&mut e.groesse, g, txt(g.kurz()));
        }
    });
    if !e.grenzwert.zeigen(ui, book) {
        return;
    }
    match e.grenzwert.angabe() {
        Ok(angabe) => {
            if ui.button(txt("Grenzwert eintragen")).clicked() {
                *neu = Some(Wegauftrag::GrenzwertSetzen {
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
