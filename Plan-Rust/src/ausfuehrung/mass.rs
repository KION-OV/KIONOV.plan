//! Maße auf der Baustelle: Schreibweise der Zahlen, Maßkette aus Stationen und
//! Kontrolle der Summe.
//!
//! Gerundet wird jede Station ab dem Anfang der Kette, nie der einzelne
//! Abschnitt. Die geschriebenen Zahlen einer Kette ergeben deshalb immer genau
//! das geschriebene Gesamtmaß.
use super::stift::{self, lesbar, oben, Stift, ANGABE, GRAU, KLEINST, PAPIER, TINTE};
use super::Stil;
use crate::planblatt::{width, Drawing, Mark};
use crate::text::schild::Name;
use eframe::egui::{Pos2, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Schreibweise {
    /// Ab 1 m in Metern mit zwei Stellen, darunter in Zentimetern. Millimeter
    /// hochgestellt.
    #[default]
    Baumass,
    Millimeter,
}
impl Schreibweise {
    pub const ALLE: [Self; 2] = [Self::Baumass, Self::Millimeter];
    pub(super) fn vorgabe(&self) -> bool {
        *self == Self::default()
    }
    pub fn titel(self) -> &'static str {
        match self {
            Self::Baumass => "Meter und Zentimeter",
            Self::Millimeter => "Millimeter",
        }
    }
    /// Hinweis für Plankopf und Legende.
    pub fn hinweis(self) -> &'static str {
        match self {
            Self::Baumass => "Rohbaumaße: ab 1 m in m, darunter in cm, hochgestellt in mm",
            Self::Millimeter => "Rohbaumaße in mm",
        }
    }
}

/// Geschriebene Zahl mit hochgestellten Millimetern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Zahl {
    pub text: String,
    pub hoch: String,
}

/// Ganze Millimeter eines Maßes in Metern.
pub(crate) fn mm(meter: f64) -> i64 {
    // Ein Anteil weit unter der Zeichengenauigkeit entscheidet nicht über die
    // Rundung: 0,0025 m sind auch als 0,002499999999 m drei Millimeter.
    (meter * 1000. + 1e-6 * meter.signum()).round() as i64
}

pub(crate) fn schreiben(mm: i64, stil: &Stil) -> Zahl {
    if stil.schreibweise == Schreibweise::Millimeter {
        return Zahl { text: mm.to_string(), hoch: String::new() };
    }
    let n = mm.unsigned_abs();
    let vorzeichen = if mm < 0 { "-" } else { "" };
    let (cm, rest) = (n / 10, n % 10);
    let text = if n >= 1000 {
        let komma = if stil.zahlen == 2 { '.' } else { ',' };
        format!("{vorzeichen}{}{komma}{:02}", cm / 100, cm % 100)
    } else {
        format!("{vorzeichen}{cm}")
    };
    Zahl { text, hoch: if rest == 0 { String::new() } else { rest.to_string() } }
}

/// Liest eine geschriebene Zahl zurück in Millimeter.
pub(crate) fn lesen(z: &Zahl, schreibweise: Schreibweise) -> Option<i64> {
    let (minus, t) = z.text.strip_prefix('-').map_or((false, z.text.as_str()), |t| (true, t));
    let ziffern = |t: &str| -> Option<i64> {
        if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        t.parse().ok()
    };
    let n = if schreibweise == Schreibweise::Millimeter {
        ziffern(t)?
    } else {
        let hoch = if z.hoch.is_empty() { 0 } else { ziffern(&z.hoch).filter(|h| *h < 10)? };
        let cm = match t.split_once([',', '.']) {
            Some((m, cm)) if cm.len() == 2 => ziffern(m)? * 100 + ziffern(cm)?,
            Some(_) => return None,
            None => ziffern(t)?,
        };
        cm * 10 + hoch
    };
    Some(if minus { -n } else { n })
}

/// Maß im Fließtext und in Listen, etwa `1,135 m`, `36,5 cm` oder `1135 mm`.
pub(crate) fn klartext(mm: i64, stil: &Stil) -> String {
    if stil.schreibweise == Schreibweise::Millimeter {
        return format!("{mm} mm");
    }
    let meter = mm.abs() >= 1000;
    let (wert, einheit) = if meter { (mm as f64 / 1000., "m") } else { (mm as f64 / 10., "cm") };
    let stellen = if meter { 2 } else { 0 } + usize::from(mm % 10 != 0);
    format!("{} {einheit}", crate::planbuch::blattarten::zahl(wert, stellen, stil.zahlen))
}

fn hochgroesse(groesse: f32) -> f32 {
    (groesse * 0.7).max(KLEINST)
}
/// Breite der Zahl auf dem Papier.
pub(crate) fn breite(z: &Zahl, groesse: f32) -> f32 {
    let hoch = if z.hoch.is_empty() { 0. } else { 0.25 + width(&z.hoch, hochgroesse(groesse), false) };
    width(&z.text, groesse, false) + hoch
}

/// Schreibt eine Zahl mit ihrer Mitte an `mitte`. Darf sie wandern, benennt der
/// Aufrufer die Marken mit [`benannt`].
pub(crate) fn zahl_zeichnen(d: &mut Drawing, mitte: Pos2, z: &Zahl, groesse: f32, winkel: f32) {
    let u = Vec2::angled(winkel);
    let ganz = breite(z, groesse);
    let b = width(&z.text, groesse, false);
    d.marks.push(Mark::Text(mitte + u * ((b - ganz) * 0.5), z.text.clone(), groesse, TINTE, false, winkel));
    if !z.hoch.is_empty() {
        let h = hochgroesse(groesse);
        let ort = mitte + u * ((ganz - width(&z.hoch, h, false)) * 0.5) + oben(u) * (groesse * 0.36);
        d.marks.push(Mark::Text(ort, z.hoch.clone(), h, TINTE, false, winkel));
    }
}

/// Benennt alles ab Marke `von` als eine Beschriftung mit Bezugspunkt. Sie
/// wandert als Ganzes, wenn der Platz belegt ist.
pub(crate) fn benannt(d: &mut Drawing, von: usize, schluessel: impl Into<String>, anker: Pos2) {
    let bis = d.marks.len();
    d.namen.push(Name::neu(von, bis, schluessel, Some(anker)));
}

/// Geschriebene Länge jedes Abschnitts in Millimetern.
pub(crate) fn abschnitte(stationen: &[f64]) -> Vec<i64> {
    let Some(&null) = stationen.first() else { return Vec::new() };
    stationen.windows(2).map(|w| mm(w[1] - null) - mm(w[0] - null)).collect()
}
/// Abschnitte, deren geschriebenes Maß vom eigenen gerundeten Maß abweicht.
/// Das kommt nur vor, wenn Bauteile nicht auf vollen Millimetern liegen.
pub(crate) fn ungenau(stationen: &[f64]) -> Vec<usize> {
    let teile = abschnitte(stationen);
    (0..teile.len()).filter(|&i| mm(stationen[i + 1] - stationen[i]) != teile[i]).collect()
}
/// Ordnet Stationen und entfernt doppelte. Abstände unter einem halben
/// Millimeter gelten als dieselbe Kante.
pub(crate) fn ordnen(mut stationen: Vec<f64>) -> Vec<f64> {
    stationen.retain(|s| s.is_finite());
    stationen.sort_by(f64::total_cmp);
    stationen.dedup_by(|a, b| (*a - *b).abs() < 0.0005);
    stationen
}

/// Abstand zweier Maßketten auf dem Papier. Er lässt Platz für zwei Zeilen
/// über und eine Zeile unter der Maßlinie.
pub(crate) const KETTENABSTAND: f32 = 12.;
const ZEILE: f32 = 3.1;
const UEBER: f32 = 1.95;

/// Eine Maßkette mit Stationen in Metern entlang `richtung`. Station null liegt
/// an `null`.
#[derive(Clone, Debug)]
pub(crate) struct Kette {
    null: Pos2,
    richtung: Vec2,
    stationen: Vec<f64>,
    hoehen: Vec<Option<i64>>,
    hilfslinien: Vec<Vec2>,
    hinterlegt: bool,
    schluessel: String,
}
/// Was von einer Kette in der Zeichnung steht.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Geschrieben {
    pub schluessel: String,
    /// Zahl je Abschnitt.
    pub zahlen: Vec<Zahl>,
    /// Höhe der Öffnung je Abschnitt unter der Maßlinie.
    pub hoehen: Vec<Option<Zahl>>,
}
impl Kette {
    /// `schluessel` benennt die Kette dauerhaft, etwa `aussen:sued:1`.
    pub fn neu(null: Pos2, richtung: Vec2, stationen: &[f64], schluessel: impl Into<String>) -> Self {
        Self {
            null,
            richtung: richtung.normalized(),
            stationen: ordnen(stationen.to_vec()),
            hoehen: Vec::new(),
            hilfslinien: Vec::new(),
            hinterlegt: false,
            schluessel: schluessel.into(),
        }
    }
    /// Höhe einer Öffnung zwischen den Stationen `von` und `bis`, in Metern.
    /// Sie steht unter der Maßlinie. Ohne passenden Abschnitt bleibt sie weg.
    pub fn hoehe(mut self, von: f64, bis: f64, hoehe: f64) -> Self {
        let (von, bis) = (von.min(bis), von.max(bis));
        self.hoehen.resize(self.stationen.len().saturating_sub(1), None);
        let passt = |w: &[f64]| (w[0] - von).abs() < 0.001 && (w[1] - bis).abs() < 0.001;
        if let Some(i) = self.stationen.windows(2).position(passt) {
            self.hoehen[i] = Some(mm(hoehe));
        }
        self
    }
    /// Hilfslinie je Station von der Maßlinie zum Bauteil, als Vektor auf dem
    /// Papier. Ein einzelner Vektor gilt für alle Stationen.
    pub fn hilfslinien(mut self, v: Vec<Vec2>) -> Self {
        self.hilfslinien = v;
        self
    }
    /// Papiergrund hinter jeder Zahl, für Ketten über Wänden und Belägen.
    pub fn hinterlegt(mut self) -> Self {
        self.hinterlegt = true;
        self
    }
    pub fn stationen(&self) -> &[f64] {
        &self.stationen
    }
    pub fn ort(&self, stil: &Stil, s: f64) -> Pos2 {
        self.null + self.richtung * stil.mm(s)
    }
    /// Zeichnet die Kette und liefert die geschriebenen Zahlen. Weniger als
    /// zwei Stationen ergeben keine Kette.
    pub fn zeichnen(&self, d: &mut Drawing, stil: &Stil) -> Option<Geschrieben> {
        if self.stationen.len() < 2 {
            return None;
        }
        let (erste, letzte) = (self.stationen[0], self.stationen[self.stationen.len() - 1]);
        let fein = Stift::Fein.mm(stil.massstab);
        let u = lesbar(self.richtung);
        let hoch = oben(u);
        d.line(self.ort(stil, erste), self.ort(stil, letzte), Stift::Mass.mm(stil.massstab), TINTE);
        d.masslinien.push([self.ort(stil, erste), self.ort(stil, letzte)]);
        for (i, &s) in self.stationen.iter().enumerate() {
            let p = self.ort(stil, s);
            let alle = if self.hilfslinien.len() == 1 { self.hilfslinien.first() } else { None };
            match self.hilfslinien.get(i).or(alle) {
                // Vor dem Bauteil bleibt ein Spalt, hinter der Maßlinie ein Überstand.
                Some(v) if v.length() > 2.4 => {
                    let r = v.normalized();
                    d.line(p - r * 1.2, p + *v - r, fein, GRAU);
                }
                _ => d.line(p - hoch * 1.2, p + hoch * 1.2, fein, GRAU),
            }
            let strich = (u + hoch) * 0.9;
            d.line(p - strich, p + strich, Stift::Schnitt.mm(stil.massstab), TINTE);
        }
        let zahlen: Vec<Zahl> = abschnitte(&self.stationen).into_iter().map(|n| schreiben(n, stil)).collect();
        for (i, zeile) in self.zeilen(&zahlen, stil).into_iter().enumerate() {
            let anker = self.mitte(stil, i);
            let von = d.marks.len();
            let mitte = anker + hoch * (UEBER + ZEILE * zeile as f32);
            self.grund(d, mitte, &zahlen[i], u);
            zahl_zeichnen(d, mitte, &zahlen[i], ANGABE, u.angle());
            benannt(d, von, format!("{}:{i}", self.schluessel), anker);
            self.gleiten(d, i, &zahlen[i], stil);
        }
        let hoehen: Vec<Option<Zahl>> =
            (0..zahlen.len()).map(|i| self.hoehen.get(i).copied().flatten().map(|n| schreiben(n, stil))).collect();
        for (i, z) in hoehen.iter().enumerate() {
            let Some(z) = z else { continue };
            let anker = self.mitte(stil, i);
            let von = d.marks.len();
            self.grund(d, anker - hoch * UEBER, z, u);
            zahl_zeichnen(d, anker - hoch * UEBER, z, ANGABE, u.angle());
            benannt(d, von, format!("{}:{i}:hoehe", self.schluessel), anker);
            self.gleiten(d, i, z, stil);
        }
        Some(Geschrieben { schluessel: self.schluessel.clone(), zahlen, hoehen })
    }
    fn grund(&self, d: &mut Drawing, mitte: Pos2, z: &Zahl, u: Vec2) {
        if self.hinterlegt {
            let (x, y) = (u * (breite(z, ANGABE) * 0.53 + 0.2), oben(u) * (ANGABE * 0.5 + 0.15));
            d.path([mitte - x - y, mitte + x - y, mitte + x + y, mitte - x + y], PAPIER, 0.);
        }
    }
    /// Die zuletzt benannte Zahl darf in ihrem Abschnitt gleiten, aber nie über
    /// seine Enden hinaus.
    fn gleiten(&self, d: &mut Drawing, i: usize, z: &Zahl, stil: &Stil) {
        let lang = stil.mm(self.stationen[i + 1] - self.stationen[i]);
        d.gleiten(self.richtung, lang, breite(z, ANGABE));
    }
    fn mitte(&self, stil: &Stil, i: usize) -> Pos2 {
        self.ort(stil, (self.stationen[i] + self.stationen[i + 1]) * 0.5)
    }
    /// Zeile über der Maßlinie je Zahl. Zahlen mit genug Platz stehen in der
    /// ersten, schmale Abschnitte weichen nach oben aus.
    fn zeilen(&self, zahlen: &[Zahl], stil: &Stil) -> Vec<usize> {
        let feld = |i: usize| {
            let m = stil.mm((self.stationen[i] + self.stationen[i + 1]) * 0.5);
            let halb = breite(&zahlen[i], ANGABE) * 0.55 + 0.3;
            [m - halb, m + halb]
        };
        let passt = |i: usize| {
            let [a, b] = feld(i);
            b - a <= stil.mm(self.stationen[i + 1] - self.stationen[i])
        };
        let mut belegt: [Vec<[f32; 2]>; 3] = Default::default();
        let mut out = vec![0; zahlen.len()];
        belegt[0].extend((0..zahlen.len()).filter(|&i| passt(i)).map(feld));
        for i in (0..zahlen.len()).filter(|&i| !passt(i)) {
            let [a, b] = feld(i);
            let frei = |z: usize| belegt[z].iter().all(|[c, e]| b <= *c || *e <= a);
            let zeile = (0..3).find(|&z| frei(z)).unwrap_or(2);
            belegt[zeile].push([a, b]);
            out[i] = zeile;
        }
        out
    }
}

/// Einzelnes Maß mit Vorsatz, etwa `BRH 90` oder `UK 2,26`, mit seiner Mitte an
/// `mitte`. Liefert die Breite auf dem Papier.
#[allow(clippy::too_many_arguments)]
pub(crate) fn angabe(d: &mut Drawing, stil: &Stil, mitte: Pos2, vorsatz: &str, mm: i64, winkel: f32, schluessel: &str, anker: Pos2) -> f32 {
    let z = schreiben(mm, stil);
    let luecke = if vorsatz.is_empty() { 0. } else { 0.8 };
    let (a, b) = (width(vorsatz, ANGABE, false), breite(&z, ANGABE));
    let ganz = a + luecke + b;
    let u = Vec2::angled(winkel);
    let von = d.marks.len();
    if !vorsatz.is_empty() {
        stift::schrift(d, mitte - u * ((ganz - a) * 0.5), vorsatz, ANGABE, false, winkel);
    }
    zahl_zeichnen(d, mitte + u * ((ganz - b) * 0.5), &z, ANGABE, winkel);
    benannt(d, von, schluessel, anker);
    ganz
}
