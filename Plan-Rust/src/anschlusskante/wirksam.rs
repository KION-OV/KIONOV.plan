//! DET-05 · Wirksame Einbaumaße für Zeichnung, Schnitt und Wandmodell.
//!
//! Alle Darstellungen lesen Fuge, Anschlag und Rahmentiefe hier. Ohne
//! Fenstertyp und ohne Eingabe entspricht jeder Wert dem Aufbau.
use super::{einbau, Einbau, Herkunft, Wert};
use crate::{
    detail::{Basis, Book, Cut, Spec},
    detailauftrag::Anschluss,
    oeffnung::Kastenlage,
    papier::Bild,
};

/// Felder in `detail::FIELDS`.
const RAHMENTIEFE: usize = 4;
const FUGE: usize = 6;
const ANSCHLAG: usize = 7;

/// Fensteranschluss zum Detailschnitt.
pub(crate) fn fensteranschluss(cut: Cut) -> Option<Anschluss> {
    match cut {
        Cut::Sill => Some(Anschluss::Fensterbank),
        Cut::Jamb => Some(Anschluss::Laibung),
        Cut::Head => Some(Anschluss::Sturz),
        Cut::Base | Cut::Slab => None,
    }
}

impl Wert {
    /// Der Wert kommt nicht aus dem Aufbau und lässt sich dort nicht ändern.
    pub(super) fn eigenstaendig(&self) -> bool {
        matches!(self.herkunft, Herkunft::Eingabe | Herkunft::Fenstertyp)
    }
}

impl Einbau {
    /// Fuge und, außer an der Sohlbank, Anschlag eines Anschlusses.
    pub(crate) fn am(&self, a: Anschluss) -> Option<(Wert, Option<Wert>)> {
        match a {
            Anschluss::Fensterbank => Some((self.fuge_unten, None)),
            Anschluss::Laibung => Some((self.fuge_seitlich, Some(self.anschlag_seitlich))),
            Anschluss::Sturz => Some((self.fuge_oben, Some(self.anschlag_oben))),
            Anschluss::Sockel | Anschluss::Deckenrand => None,
        }
    }
    /// Aufbau mit den Maßen dieses Anschlusses und die Felder, die nicht aus
    /// dem Aufbau stammen.
    pub(crate) fn einsetzen(&self, s: &Spec, a: Anschluss) -> (Spec, Vec<usize>) {
        let (mut spec, mut fest) = (s.clone(), Vec::new());
        let Some((fuge, anschlag)) = self.am(a) else {
            return (spec, fest);
        };
        for (feld, wert) in [(RAHMENTIEFE, Some(self.rahmentiefe)), (FUGE, Some(fuge)), (ANSCHLAG, anschlag)] {
            if let Some(w) = wert.filter(Wert::eigenstaendig) {
                *spec.value(feld) = w.mm as f32;
                fest.push(feld);
            }
        }
        (spec, fest)
    }
}

/// Aufbau, wie ihn die Detailzeichnung zeigt, und die dort nicht
/// verstellbaren Felder. Sockel und Deckenrand bleiben unverändert.
pub(crate) fn gezeichnet(cut: Cut, s: &Spec, b: &Basis, book: &Book) -> (Spec, Vec<usize>) {
    match fensteranschluss(cut).filter(|_| b.window()) {
        Some(a) => einbau(b.id, b.wall, s, book, book.freiraeume.zu(b.id)).einsetzen(s, a),
        None => (s.clone(), Vec::new()),
    }
}

/// Detailzeichnung mit den tatsächlichen Fugen und Anschlägen.
pub(crate) fn bild(cut: Cut, s: &Spec, b: &Basis, book: &Book) -> Bild {
    Bild::build(cut, &gezeichnet(cut, s, b, book).0, b)
}

/// Einbaumaße in Metern für Wandmodell, Gebäudeschnitt und 3D.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Einbaulage {
    pub fuge_seitlich: f64,
    pub fuge_oben: f64,
    pub fuge_unten: f64,
    pub anschlag_seitlich: f64,
    pub anschlag_oben: f64,
    pub rahmentiefe: f64,
    /// Höhe eines Kastens auf dem Stock, sonst 0.
    pub aufsatz: f64,
}

/// `s` ist der Aufbau, aus dem Fuge und Rahmen ohne eigene Angabe folgen.
pub(crate) fn einbaulage(book: &Book, fenster: u32, wand: u32, s: &Spec) -> Einbaulage {
    let e = einbau(fenster, wand, s, book, book.freiraeume.zu(fenster));
    // Werte aus dem Aufbau unverändert übernehmen, damit bestehende Projekte
    // bis auf das letzte Bit dieselbe Geometrie behalten.
    let m = |w: Wert, aufbau: f32| if w.eigenstaendig() { w.mm / 1000. } else { aufbau as f64 / 1000. };
    let kasten = book.oeffnungen.zu(fenster).and_then(|a| a.verschattung).and_then(|v| v.kasten);
    Einbaulage {
        fuge_seitlich: m(e.fuge_seitlich, s.gap),
        fuge_oben: m(e.fuge_oben, s.gap),
        fuge_unten: m(e.fuge_unten, s.gap),
        anschlag_seitlich: m(e.anschlag_seitlich, s.overlap),
        anschlag_oben: m(e.anschlag_oben, s.overlap),
        rahmentiefe: m(e.rahmentiefe, s.frame),
        aufsatz: kasten.filter(|k| k.lage == Kastenlage::Aufsatz).map_or(0., |k| k.hoehe),
    }
}

/// Fugen einer ausgestatteten Öffnung `[seitlich, oben, unten]` in Metern.
/// Eine Eingabe geht vor das Rahmenprofil des Fenstertyps.
pub(crate) fn fugen(book: &Book, oeffnung: u32, typ: [f64; 3]) -> [f64; 3] {
    let Some(f) = book.freiraeume.zu(oeffnung) else {
        return typ;
    };
    let wahl = |mm: Option<f64>, m: f64| mm.map_or(m, |v| v / 1000.);
    [wahl(f.fuge_seitlich, typ[0]), wahl(f.fuge_oben, typ[1]), wahl(f.fuge_unten, typ[2])]
}
