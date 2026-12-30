//! PLN-14 · Gemeinsames Zeichnen von Schnitt und Ansicht. Maßketten, Koten und
//! Schraffuren kommen aus PLN-13. Hier stehen nur die Lage auf dem Papier, das
//! Zusammenfassen gleicher Flächen und die Angaben für Legende, Aufbauten und
//! Prüfung des Blatts.
use super::hoehe::{self, Angabe, Stand};
use super::kennung::Verzeichnis;
use super::mass::{self, Geschrieben, Kette};
use super::rohbau::sammeln;
use super::schraffur::{self, Baustoff};
use super::stift::{self, Stift, Strichart, ANGABE, PAPIER, TINTE};
use super::Stil;
use crate::ausbau::geometrie::{aus_kontur, dreiecke, Flaeche};
use crate::detail::Book;
use crate::kern::Pt;
use crate::planblatt::{width, Drawing, Mark};
use crate::planbuch::blattangaben::{self as angaben, Bereich, Blattangaben, Gruppe, Legende, Messstelle, Ziel, MUSTERFELD};
use crate::planbuch::blattarten::Verweis;
use crate::planbuch::Source;
use crate::text::anordnung::Spielraum;
use eframe::egui::{pos2, vec2, Pos2, Vec2};
use std::collections::{BTreeMap, BTreeSet};

/// Linie mit eigener Bedeutung auf dem Blatt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Linie {
    /// Ende der Schnittlinie im Bauteil.
    Bruch,
    Verdeckt,
    Achse,
    Bestand,
    Planung,
}
impl Linie {
    fn art(self) -> Strichart {
        match self {
            Self::Bruch | Self::Achse => Strichart::Achse,
            Self::Verdeckt | Self::Bestand => Strichart::Verdeckt,
            Self::Planung => Strichart::Voll,
        }
    }
    /// Dauerhafter Schlüssel und Text der Legende.
    fn erklaerung(self) -> [&'static str; 2] {
        match self {
            Self::Bruch => ["bruch", "Bauteil läuft weiter"],
            Self::Verdeckt => ["verdeckt", "Verdeckte Kante"],
            Self::Achse => ["achse", "Bauachse"],
            Self::Bestand => ["gelaende-bestand", "Gelände Bestand"],
            Self::Planung => ["gelaende-planung", "Gelände Planung"],
        }
    }
}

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
    linien: BTreeMap<Linie, Stift>,
    /// Gezeichnete Dreiecke, fertig und roh.
    staende: [bool; 2],
    /// Gemessene Bauteile je Kette.
    teile: BTreeMap<String, Vec<(f64, u32)>>,
    zu_messen: Vec<Messstelle>,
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
            linien: BTreeMap::new(),
            staende: [false; 2],
            teile: BTreeMap::new(),
            zu_messen: Vec::new(),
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
            // Ein feiner Rand schließt die Fuge zwischen zwei Dreiecken.
            // Sonst scheinen dort verdeckte Linien als Punkte durch.
            self.d.path([t[0], t[1], t[2], t[0]], PAPIER, 0.08);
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
                    self.linienzug(&[p, q], Linie::Bruch, Stift::Fein);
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
        mass::benannt(&mut self.d, von, schluessel, anker);
    }
    /// Höhenkote, auf Wunsch mit einem ausgeschriebenen Namen dahinter.
    #[allow(clippy::too_many_arguments)]
    pub fn kote(&mut self, spitze: Pos2, z: f64, stand: Stand, angabe: Option<Angabe>, name: &str, von_oben: bool, rechts: bool, schluessel: &str) {
        self.kuerzel.extend(angabe);
        self.staende[usize::from(stand == Stand::Roh)] = true;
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
        self.d.spielraum(Spielraum::Seiten(vec2(-seite * (6.2 + b + w), 0.)));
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

    /// Linie, die in der Legende erklärt wird.
    pub fn linienzug(&mut self, punkte: &[[f64; 2]], linie: Linie, s: Stift) {
        if punkte.len() > 1 {
            self.linien.entry(linie).or_insert(s);
            self.zug(punkte, linie.art(), s);
        }
    }
    /// Bauachsen in der Lage `ax`.
    pub fn achsen(&mut self, book: &Book, ax: impl Fn(Pt) -> (f64, f64)) {
        let (von, stil) = (self.d.marks.len(), self.stil);
        crate::achsen::ansicht::ansicht_zeichnen(&mut self.d, book, ax, |s| stil.mm(s), stil.zahlen == 2);
        if self.d.marks.len() > von {
            self.linien.insert(Linie::Achse, Stift::Ansicht);
        }
    }
    /// Welche Bauteile die Kette `schluessel` misst: Lage in Metern und Nummer.
    pub fn misst(&mut self, schluessel: &str, teile: impl IntoIterator<Item = (f64, u32)>) {
        self.teile.entry(schluessel.to_owned()).or_default().extend(teile);
    }
    /// Kante, die in einer Maßkette stehen muss. Die Prüfung vor der Ausgabe
    /// meldet sie sonst als offen.
    pub fn soll(&mut self, was: String, lotrecht: bool, ort: [f64; 2], teil: u32, ziel: Option<Ziel>) {
        let bei = if lotrecht { ort[1] } else { ort[0] };
        let ort = self.at(ort);
        self.zu_messen.push(Messstelle { was, richtung: richtung(lotrecht), bei, teil, ort, ziel });
    }
    /// Hinweise unter der Zeichnung. Legende und Aufbauten stehen in der
    /// rechten Spalte des Blatts, die absolute Höhe im Plankopf.
    pub fn fusszeilen(&mut self, hinweise: &[String]) {
        let r = self.d.bounds();
        if !r.is_finite() {
            return;
        }
        let von = self.d.marks.len();
        let erste = format!("{}.", self.stil.schreibweise.hinweis());
        for (i, t) in std::iter::once(&erste).chain(hinweise).enumerate() {
            self.d.text(r.left(), r.bottom() + 6. + 4. * i as f32, t.as_str(), ANGABE, TINTE, false, -1);
        }
        self.d.feststellen(von);
    }

    /// Alles, was wirklich auf dem Blatt steht, für Legende und Prüfung.
    pub fn angaben(&self, v: &Verzeichnis, bereich: Bereich) -> Blattangaben {
        Blattangaben {
            legende: self.legende(),
            aufbauten: self.aufbauten(v),
            ketten: self.blattketten(),
            zu_messen: self.zu_messen.clone(),
            bereich: Some(bereich),
            ..Default::default()
        }
    }
    fn texte(&self) -> impl Iterator<Item = &str> {
        self.d.marks.iter().filter_map(|m| match m {
            Mark::Text(_, t, ..) => Some(t.as_str()),
            _ => None,
        })
    }
    /// Schlüssel und Texte wie im Ausführungsgrundriss. Gleiche Zeilen stehen
    /// deshalb nur einmal auf einem gemeinsamen Blatt.
    fn legende(&self) -> Vec<Legende> {
        let [b, h] = MUSTERFELD;
        let mut out = Vec::new();
        let ring = vec![pos2(0., 0.), pos2(b, 0.), pos2(b, h), pos2(0., h)];
        for s in &self.stoffe {
            let mut d = Drawing::default();
            schraffur::fuellen(&mut d, &self.stil, std::slice::from_ref(&ring), Some(*s), vec2(1., 0.));
            let kante = if s.tragend() { Stift::Tragend } else { Stift::Schnitt };
            stift::umriss(&mut d, &ring, Strichart::Voll, self.breite(kante), TINTE);
            out.push(Legende::muster(Gruppe::Schraffur, format!("{s:?}").to_lowercase(), s.titel(), d));
        }
        for (l, s) in &self.linien {
            let [schluessel, text] = l.erklaerung();
            let mut d = Drawing::default();
            stift::strecke(&mut d, pos2(0., h * 0.5), pos2(b, h * 0.5), l.art(), self.breite(*s), TINTE);
            out.push(Legende::muster(Gruppe::Linie, schluessel, text, d));
        }
        let staende =
            [(Stand::Fertig, "hoehe-fertig", "Fertige Höhe über ±0,00"), (Stand::Roh, "hoehe-roh", "Rohe Höhe über ±0,00")];
        for (stand, schluessel, text) in staende.into_iter().filter(|s| self.staende[usize::from(s.0 == Stand::Roh)]) {
            let mut d = Drawing::default();
            hoehe::dreieck(&mut d, &self.stil, pos2(b * 0.5, h * 0.75), stand, true);
            out.push(Legende::muster(Gruppe::Zeichen, schluessel, text, d));
        }
        let land = self.stil.sprachraum;
        out.extend(self.kuerzel.iter().map(|a| Legende::kuerzel(a.kuerzel(land), a.erklaerung(land))));
        for (k, t) in [("OK", "Oberkante"), ("UK", "Unterkante"), ("Stg", "Steigungen, Höhe / Auftritt")] {
            if self.texte().any(|x| x.split_whitespace().any(|w| w == k)) {
                out.push(Legende::kuerzel(k, t));
            }
        }
        out
    }
    /// Nur Aufbauten, deren Kürzel auf dem Blatt steht.
    fn aufbauten(&self, v: &Verzeichnis) -> Vec<angaben::Aufbau> {
        v.aufbauten
            .iter()
            .filter(|a| self.texte().any(|t| t.contains(&a.kuerzel)))
            .map(|a| angaben::Aufbau {
                kuerzel: a.kuerzel.clone(),
                name: format!("{}, {}", a.titel, a.art.richtung()),
                schichten: a
                    .schichten
                    .iter()
                    .map(|s| angaben::Schicht { name: s.name.clone(), dicke: (s.mm > 0.).then_some(s.mm / 1000.) })
                    .collect(),
            })
            .collect()
    }
    fn blattketten(&self) -> Vec<angaben::Kette> {
        let nah = |a: f64, b: f64| (a - b).abs() < 0.0005;
        // Gelesen wird die Zahl vom Blatt, nicht der Wert aus dem Modell.
        let gelesen = |k: &Gezeichnet, i: usize| -> Option<angaben::Mass> {
            let s = k.kette.stationen();
            let mm = mass::lesen(k.geschrieben.zahlen.get(i)?, self.stil.schreibweise)?;
            Some(angaben::Mass { wert: mm as f64 / 1000., ort: k.kette.ort(&self.stil, (s[i] + s[i + 1]) * 0.5) })
        };
        // Eine einzelne Zahl über dieselbe Strecke ist das Gesamtmaß.
        let gesamt = |k: &Gezeichnet| -> Option<angaben::Mass> {
            let s = k.kette.stationen();
            if s.len() < 3 {
                return None;
            }
            let ganz = self.ketten.iter().find(|x| {
                let t = x.kette.stationen();
                x.lotrecht == k.lotrecht && t.len() == 2 && nah(t[0], s[0]) && nah(t[1], s[s.len() - 1])
            })?;
            gelesen(ganz, 0)
        };
        self.ketten
            .iter()
            .map(|k| {
                let schluessel = &k.geschrieben.schluessel;
                let teile = self.teile.get(schluessel).map(Vec::as_slice).unwrap_or_default();
                let station = |&bei: &f64| {
                    let da: BTreeSet<u32> = teile.iter().filter(|t| nah(t.0, bei)).map(|t| t.1).collect();
                    angaben::Station { bei, teile: da.into_iter().collect() }
                };
                angaben::Kette {
                    name: kettenname(schluessel),
                    richtung: richtung(k.lotrecht),
                    stationen: k.kette.stationen().iter().map(station).collect(),
                    masse: (0..k.geschrieben.zahlen.len()).map(|i| gelesen(k, i)).collect(),
                    gesamt: gesamt(k),
                }
            })
            .collect()
    }
}

/// Messrichtung in der Zeichenebene: Höhe oder Länge.
fn richtung(lotrecht: bool) -> Pt {
    if lotrecht { Pt::new(0., 1.) } else { Pt::new(1., 0.) }
}
/// Name einer Kette in den Meldungen der Prüfung.
fn kettenname(schluessel: &str) -> String {
    let teile: Vec<&str> = schluessel.split(':').collect();
    let name = match (teile[0], teile[teile.len() - 1]) {
        ("hoehen", "links") => "Höhenkette links",
        ("hoehen", "rechts") => "Höhenkette rechts",
        ("hoehen", "rohbau") => "Höhenkette Rohbau",
        ("hoehen", "fertig") => "Höhenkette Fertighöhen",
        ("hoehen", "geschoss") => "Höhenkette Geschosshöhen",
        ("hoehen", _) => "Höhenkette ganzes Haus",
        ("raum", _) => "Höhenkette im Raum",
        ("oeffnung", _) => "Höhenkette an der Öffnung",
        ("treppe", _) => "Durchgangshöhe der Treppe",
        ("dach", _) => "Kniestock",
        ("fundament", "breite") => "Fundamentbreite",
        ("fundament", _) => "Fundamenttiefe",
        ("tragwerk", _) => "Höhenkette am Unterzug",
        ("laengs", "roh") => "Rohbaukette waagerecht",
        _ => "Kette mit Putz und Dämmung",
    };
    name.to_owned()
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

/// Höhenkoten am Rand. Liegen zwei zu dicht übereinander, rückt die spätere
/// eine Spalte nach außen.
#[derive(Default)]
pub(super) struct Kotenspalten(Vec<Vec<f32>>);
impl Kotenspalten {
    /// Weg nach außen für eine Kote auf der Höhe `y` des Blatts.
    pub fn versatz(&mut self, y: f32, von_oben: bool) -> f32 {
        const BREITE: f32 = 36.;
        let text = if von_oben { y - 1.56 } else { y + 1.56 };
        let frei = self.0.iter().position(|s| s.iter().all(|t| (t - text).abs() > 2.9));
        let i = frei.unwrap_or_else(|| {
            self.0.push(Vec::new());
            self.0.len() - 1
        });
        self.0[i].push(text);
        i as f32 * BREITE
    }
}
