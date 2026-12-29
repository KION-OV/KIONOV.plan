//! PLN-14 · Gemeinsames Zeichnen von Schnitt und Ansicht. Maßketten, Koten und
//! Schraffuren kommen aus PLN-13. Hier stehen nur die Lage auf dem Papier, das
//! Zusammenfassen gleicher Flächen und das Beiblatt mit Aufbauten und Legende.
use super::hoehe::{self, Angabe, Stand};
use super::kennung::Aufbau;
use super::mass::{Geschrieben, Kette};
use super::rohbau::sammeln;
use super::schraffur::{self, Baustoff};
use super::stift::{self, Stift, Strichart, ANGABE, PAPIER, TINTE, TITEL};
use super::Stil;
use crate::ausbau::geometrie::{aus_kontur, dreiecke, Flaeche};
use crate::detail::Book;
use crate::grundstueck::lageplan::rahmen::Rahmen;
use crate::kern::Pt;
use crate::planblatt::{width, Drawing};
use crate::planbuch::blattarten::Verweis;
use crate::planbuch::Source;
use eframe::egui::{pos2, vec2, Pos2, Vec2};
use std::collections::BTreeSet;

/// Zeichnung mit Lage in Metern: `x` nach rechts, `z` als Höhe über ±0,00.
pub(super) struct Feder {
    pub d: Drawing,
    pub stil: Stil,
    /// Verwendete Höhenkürzel und Baustoffe für die Legende.
    pub kuerzel: BTreeSet<Angabe>,
    pub stoffe: BTreeSet<Baustoff>,
    pub verweise: Vec<Verweis>,
    /// Lagen, an denen die Zeichnung im Bauteil endet. Dort steht keine
    /// Schnittkante.
    pub enden: Vec<f64>,
    pub ketten: Vec<Gezeichnet>,
}

/// Eine Maßkette mit den Zahlen, die auf dem Blatt stehen.
pub(super) struct Gezeichnet {
    pub kette: Kette,
    pub lotrecht: bool,
    pub geschrieben: Geschrieben,
}

/// Fläche aus Ecken in Metern.
pub(super) fn vieleck(ecken: &[[f64; 2]]) -> Flaeche {
    aus_kontur(&ecken.iter().map(|p| Pt::new(p[0], p[1])).collect::<Vec<_>>())
}

impl Feder {
    pub fn neu(stil: Stil) -> Self {
        Self {
            d: Drawing::default(),
            stil,
            kuerzel: BTreeSet::new(),
            stoffe: BTreeSet::new(),
            verweise: Vec::new(),
            enden: Vec::new(),
            ketten: Vec::new(),
        }
    }
    pub fn at(&self, [x, z]: [f64; 2]) -> Pos2 {
        pos2(self.stil.mm(x), -self.stil.mm(z))
    }
    pub fn breite(&self, s: Stift) -> f32 {
        s.mm(self.stil.massstab)
    }
    pub fn strecke(&mut self, a: [f64; 2], b: [f64; 2], art: Strichart, s: Stift) {
        let (a, b, w) = (self.at(a), self.at(b), self.breite(s));
        stift::strecke(&mut self.d, a, b, art, w, TINTE);
    }
    pub fn zug(&mut self, punkte: &[[f64; 2]], art: Strichart, s: Stift) {
        let (p, w) = (punkte.iter().map(|&p| self.at(p)).collect::<Vec<_>>(), self.breite(s));
        stift::zug(&mut self.d, &p, art, w, TINTE);
    }
    /// Papierweiße Fläche, die Dahinterliegendes verdeckt.
    pub fn decken(&mut self, f: &Flaeche) {
        for t in dreiecke(f) {
            let t = t.map(|p| self.at([p.x, p.y]));
            self.d.path(t, PAPIER, 0.);
        }
    }
    /// Schraffur je zusammenhängendem Stück.
    pub fn fuellen(&mut self, f: &Flaeche, stoff: Option<Baustoff>, laengs: Vec2) {
        self.stoffe.extend(stoff);
        for teil in f {
            let ringe: Vec<Vec<Pos2>> = teil.iter().map(|r| r.iter().map(|&p| self.at(p)).collect()).collect();
            schraffur::fuellen(&mut self.d, &self.stil, &ringe, stoff, laengs);
        }
    }
    /// Rand aller Ringe. Am Ende der Schnittlinie steht eine feine Bruchkante.
    pub fn rand(&mut self, f: &Flaeche, s: Stift) {
        for ring in f.iter().flatten() {
            for (i, &p) in ring.iter().enumerate() {
                let q = ring[(i + 1) % ring.len()];
                let bruch = self.enden.iter().any(|e| (p[0] - e).abs() < 1e-3 && (q[0] - e).abs() < 1e-3);
                if bruch {
                    self.strecke(p, q, Strichart::Achse, Stift::Fein);
                } else {
                    self.strecke(p, q, Strichart::Voll, s);
                }
            }
        }
    }
    /// Text, der wandern darf, mit seinem Bezugspunkt.
    pub fn text(&mut self, mitte: Pos2, t: &str, groesse: f32, fett: bool, winkel: f32, schluessel: &str, anker: Pos2) {
        let von = self.d.marks.len();
        stift::schrift(&mut self.d, mitte, t, groesse, fett, winkel);
        super::mass::benannt(&mut self.d, von, schluessel, anker);
    }
    /// Höhenkote, auf Wunsch mit einem ausgeschriebenen Namen dahinter.
    #[allow(clippy::too_many_arguments)]
    pub fn kote(&mut self, spitze: Pos2, z: f64, stand: Stand, angabe: Option<Angabe>, name: &str, von_oben: bool, rechts: bool, schluessel: &str) {
        self.kuerzel.extend(angabe);
        let b = hoehe::kote(&mut self.d, &self.stil, spitze, z, stand, angabe, von_oben, rechts, schluessel);
        if name.is_empty() {
            return;
        }
        let w = width(name, ANGABE, false);
        let seite = if rechts { 1. } else { -1. };
        let y = if von_oben { -1.56 } else { 1.56 };
        stift::schrift(&mut self.d, spitze + vec2(seite * (3.8 + b + w * 0.5), y), name, ANGABE, false, 0.);
        // Name und Zahl bleiben beim Anordnen zusammen.
        if let Some(n) = self.d.namen.last_mut() {
            n.bis = self.d.marks.len();
        }
    }
    /// Lotrechte Höhenkette. `bis` ist der Weg zum Bauteil auf dem Papier.
    pub fn hoehenkette(&mut self, x: f32, stationen: &[f64], bis: f32, schluessel: &str) {
        let k = Kette::neu(pos2(x, 0.), vec2(0., -1.), stationen, schluessel).hilfslinien(vec![vec2(bis, 0.)]);
        self.kette(k, true);
    }
    /// Waagerechte Kette. `bis` zeigt nach oben zum Bauteil.
    pub fn laengskette(&mut self, y: f32, stationen: &[f64], bis: f32, schluessel: &str) {
        let k = Kette::neu(pos2(0., y), vec2(1., 0.), stationen, schluessel).hilfslinien(vec![vec2(0., -bis)]);
        self.kette(k, false);
    }
    fn kette(&mut self, kette: Kette, lotrecht: bool) {
        if let Some(geschrieben) = kette.zeichnen(&mut self.d, &self.stil) {
            self.ketten.push(Gezeichnet { kette, lotrecht, geschrieben });
        }
    }
    pub fn detail(&mut self, ort: [f64; 2], bauteil: u32, schnitt: usize) {
        let ort = self.at(ort);
        self.verweise.push(Verweis { ort, ziel: Source::Detail(bauteil, schnitt), marke: None });
    }

    /// Aufbauten, Baustoffe und Kürzel neben der Zeichnung. Das Blatt selbst
    /// braucht nur diese Angaben: Führt ein Blattaufbau sie in einer eigenen
    /// Spalte, entfällt genau dieser eine Aufruf.
    pub fn beiblatt(&mut self, aufbauten: &[&Aufbau], hinweise: &[String]) {
        let r = self.d.bounds();
        if !r.is_finite() {
            return;
        }
        let x = r.right() + 14.;
        let mut y = r.top() + TITEL;
        let von = self.d.marks.len();
        const ZEILE: f32 = 4.2;
        let titel = |d: &mut Drawing, y: &mut f32, t: &str| {
            d.text(x, *y, t, 3.5, TINTE, true, -1);
            *y += 6.;
        };
        if !aufbauten.is_empty() {
            titel(&mut self.d, &mut y, "Aufbauten");
        }
        let mut richtung = "";
        for a in aufbauten {
            if a.art.richtung() != richtung {
                richtung = a.art.richtung();
                self.d.text(x, y, format!("Schichten {richtung}"), 2.2, TINTE, false, -1);
                y += ZEILE;
            }
            self.d.text(x, y, format!("{}  {}", a.kuerzel, a.titel), ANGABE, TINTE, true, -1);
            y += ZEILE;
            for s in &a.schichten {
                self.d.text(x + 22., y, millimeter(s.mm, self.stil.zahlen), ANGABE, TINTE, false, 1);
                self.d.text(x + 25., y, s.name.as_str(), ANGABE, TINTE, false, -1);
                y += ZEILE;
            }
            if a.schichten.len() > 1 {
                self.d.line(pos2(x + 6., y - 2.4), pos2(x + 22., y - 2.4), Stift::Mass.mm(self.stil.massstab), TINTE);
                self.d.text(x + 22., y, millimeter(a.dicke(), self.stil.zahlen), ANGABE, TINTE, false, 1);
                y += ZEILE;
            }
            y += 1.8;
        }
        if !self.stoffe.is_empty() {
            y += 2.;
            titel(&mut self.d, &mut y, "Baustoffe");
            y = schraffur::legende(&mut self.d, &self.stil, &self.stoffe, pos2(x, y - 2.)).bottom() + 6.;
        }
        if !self.kuerzel.is_empty() {
            titel(&mut self.d, &mut y, "Höhen und Kürzel");
            for a in &self.kuerzel {
                self.d.text(x, y, a.kuerzel(self.stil.sprachraum), ANGABE, TINTE, true, -1);
                self.d.text(x + 14., y, a.erklaerung(self.stil.sprachraum), ANGABE, TINTE, false, -1);
                y += ZEILE;
            }
            for (stand, t) in [(Stand::Fertig, "fertige Höhe"), (Stand::Roh, "Höhe im Rohbau")] {
                hoehe::dreieck(&mut self.d, &self.stil, pos2(x + 3., y + 1.3), stand, true);
                self.d.text(x + 14., y, t, ANGABE, TINTE, false, -1);
                y += ZEILE;
            }
        }
        for t in std::iter::once(self.stil.schreibweise.hinweis().to_owned()).chain(hinweise.iter().cloned()) {
            self.d.text(x, y + 1., t, ANGABE, TINTE, false, -1);
            y += ZEILE;
        }
        self.d.feststellen(von);
    }
}

/// Schichtdicke, etwa `12,5 mm`.
fn millimeter(mm: f64, zahlen: usize) -> String {
    let stellen = usize::from((mm - mm.round()).abs() > 0.04);
    format!("{} mm", crate::planbuch::blattarten::zahl(mm, stellen, zahlen))
}

/// Höhenbezug des Blatts mit der absoluten Höhe von ±0,00, sofern sie belegt
/// ist. Sonst steht sie bei den offenen Angaben.
pub(super) fn hoehenbezug(book: &Book, stil: &Stil, offen: &mut Vec<String>) -> Vec<String> {
    let mut out = vec!["Höhen in m über ±0,000 = Oberkante Fertigfußboden im Bezugsgeschoss".to_owned()];
    let (null, rahmen) = (book.site.projektnull(), Rahmen::aus(book));
    if null.abs() > 1e-9 && rahmen.sperre.is_none() {
        let hoehe = crate::planbuch::blattarten::zahl(null, 3, stil.zahlen);
        out.push(format!("±0,000 = {hoehe} m, Höhenbezug {}", rahmen.hoehenname()));
    } else {
        offen.push("Absolute Höhe: Die Höhe von ±0,00 über dem amtlichen Höhenbezug ist nicht festgelegt.".into());
    }
    out
}

/// Vereinigt Vierecke zu Flächen ohne innere Fugen.
pub(super) fn vereint(teile: &[Flaeche]) -> Flaeche {
    sammeln(teile.iter())
}

/// Liegt der Punkt in der Fläche?
pub(super) fn enthaelt(f: &Flaeche, [x, z]: [f64; 2]) -> bool {
    f.iter().any(|teil| {
        teil.iter().fold(false, |drin, ring| {
            (0..ring.len()).fold(drin, |drin, i| {
                let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
                let quert = (p[1] > z) != (q[1] > z) && x < p[0] + (q[0] - p[0]) * (z - p[1]) / (q[1] - p[1]);
                drin != quert
            })
        })
    })
}
