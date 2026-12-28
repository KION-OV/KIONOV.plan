//! BIM-33 · Achsraster für Gebäude. Ein Raster hat nummerierte Achsen (1, 2,
//! 3) und Achsen mit Buchstaben (A, B, C). Beide Scharen liegen als Abstand in
//! Metern ab dem Ursprung des Rasters fest, das Raster selbst darf gedreht
//! sein. Mehrere Raster bilden Teilraster.
//!
//! Wände, Stützen, Träger und Fundamente hängen über eine [`Bindung`] an den
//! Achsen. Verschiebt sich eine Achse, rücken ihre Bauteile in allen
//! Geschossen mit. Freie Bauteile bleiben stehen. Jede Änderung läuft über
//! [`auftrag::Auftrag`] und ist ein Schritt im Verlauf.
//!
//! Drehung in Grad im Uhrzeigersinn im Plan, wie bei Stützen und
//! Stützenrastern. Die Zeichenebene hat y nach unten.
use crate::kern::Pt;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod ansicht;
pub(crate) mod auftrag;
pub(crate) mod bedienung;
pub(crate) mod bindung;
mod fachauftrag;
mod fenster;
mod folgen;
pub(crate) mod uebernahme;
#[cfg(test)]
mod tests;
pub(crate) mod werkzeug;

pub(crate) use ansicht::tabelle;
pub(crate) use auftrag::Auftrag;
pub(crate) use bindung::{abgleichen, Bindung, Glied};
pub(crate) use fachauftrag::FACHAUFTRAG;

pub(crate) type R<T> = Result<T, String>;

/// Unterhalb dieses Abstands liegt ein Punkt genau auf der Achse.
pub(crate) const GENAU: f64 = 1e-6;
/// Kleinster Abstand zweier Achsen einer Schar.
pub(crate) const MINDEST: f64 = 0.1;
/// Größter Abstand vom Ursprung des Rasters.
const WEIT: f64 = 2_000.;
/// Achsen je Schar und Raster im Projekt.
pub(crate) const ACHSEN: usize = 60;
pub(crate) const RASTER: usize = 20;
/// Überstand neuer Achslinien.
pub(crate) const UEBERSTAND: f64 = 2.;

/// Welche der beiden Scharen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Schar {
    /// 1, 2, 3 von links nach rechts. Die Linien laufen von oben nach unten.
    Zahlen,
    /// A, B, C von oben nach unten. Die Linien laufen von links nach rechts.
    Buchstaben,
}
impl Schar {
    pub(crate) const BEIDE: [Self; 2] = [Self::Zahlen, Self::Buchstaben];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Zahlen => "Achsen 1, 2, 3",
            Self::Buchstaben => "Achsen A, B, C",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Achse {
    /// Dauerhafte Kennung, im ganzen Projekt eindeutig.
    pub id: u32,
    pub name: String,
    /// Abstand ab dem Ursprung des Rasters in Metern.
    pub lage: f64,
    /// Zwischenachse. Sie zählt nicht in der Hauptmaßkette.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub zwischen: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Raster {
    pub id: u32,
    pub name: String,
    pub ursprung: Pt,
    #[serde(default)]
    pub drehung: f64,
    /// Aufsteigend nach der Lage.
    pub zahlen: Vec<Achse>,
    pub buchstaben: Vec<Achse>,
    /// So weit stehen die Achslinien über das Raster hinaus.
    pub ueberstand: f64,
}

/// Achse als Gerade n · p = c mit den Enden der gezeichneten Linie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Linie {
    pub n: Pt,
    pub c: f64,
    pub a: Pt,
    pub b: Pt,
}
impl Linie {
    /// Abstand mit Vorzeichen, positiv zu höheren Achsen hin.
    pub(crate) fn abstand(&self, p: Pt) -> f64 {
        punktprodukt(self.n, p) - self.c
    }
    /// Der Punkt liegt neben der gezeichneten Linie, nicht in ihrer Verlängerung.
    pub(crate) fn daneben(&self, p: Pt) -> bool {
        let (d, l) = (self.b - self.a, self.a.dist(self.b));
        (-GENAU..=l + GENAU).contains(&(punktprodukt(p - self.a, d) / l.max(1e-12)))
    }
    /// Beide Achsen laufen in dieselbe Richtung.
    pub(crate) fn parallel(&self, o: &Self) -> bool {
        (self.n.x * o.n.y - self.n.y * o.n.x).abs() < 1e-6
    }
    pub(crate) fn schnitt(&self, o: &Self) -> Option<Pt> {
        loesen((self.n, self.c), (o.n, o.c))
    }
}

pub(crate) fn punktprodukt(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
/// Punkt auf beiden Geraden n · p = c.
pub(crate) fn loesen((n, c): (Pt, f64), (m, d): (Pt, f64)) -> Option<Pt> {
    let det = n.x * m.y - n.y * m.x;
    (det.abs() > 1e-6).then(|| Pt::new((c * m.y - d * n.y) / det, (n.x * d - m.x * c) / det))
}
/// Sinus und Cosinus. Viertelkreise sind genau, damit gerade Raster ohne
/// Rundung rechnen.
fn winkel(grad: f64) -> (f64, f64) {
    match grad.rem_euclid(360.) {
        0. => (0., 1.),
        90. => (1., 0.),
        180. => (0., -1.),
        270. => (-1., 0.),
        g => g.to_radians().sin_cos(),
    }
}

impl Raster {
    pub(crate) fn schar(&self, s: Schar) -> &[Achse] {
        match s {
            Schar::Zahlen => &self.zahlen,
            Schar::Buchstaben => &self.buchstaben,
        }
    }
    pub(crate) fn schar_mut(&mut self, s: Schar) -> &mut Vec<Achse> {
        match s {
            Schar::Zahlen => &mut self.zahlen,
            Schar::Buchstaben => &mut self.buchstaben,
        }
    }
    /// Von Rasterkoordinaten in die Zeichenebene.
    pub(crate) fn welt(&self, p: Pt) -> Pt {
        let (s, c) = winkel(self.drehung);
        self.ursprung + Pt::new(p.x * c - p.y * s, p.x * s + p.y * c)
    }
    /// Von der Zeichenebene in Rasterkoordinaten.
    pub(crate) fn lokal(&self, p: Pt) -> Pt {
        let (s, c) = winkel(self.drehung);
        let d = p - self.ursprung;
        Pt::new(d.x * c + d.y * s, d.y * c - d.x * s)
    }
    /// Richtung steigender Lagen einer Schar.
    pub(crate) fn normale(&self, s: Schar) -> Pt {
        let (sin, cos) = winkel(self.drehung);
        match s {
            Schar::Zahlen => Pt::new(cos, sin),
            Schar::Buchstaben => Pt::new(-sin, cos),
        }
    }
    /// Kleinste und größte Lage einer Schar.
    pub(crate) fn spanne(&self, s: Schar) -> (f64, f64) {
        let v = self.schar(s);
        (v.first().map_or(0., |a| a.lage), v.last().map_or(0., |a| a.lage))
    }
    pub(crate) fn linie(&self, s: Schar, lage: f64) -> Linie {
        let n = self.normale(s);
        let quer = match s {
            Schar::Zahlen => Schar::Buchstaben,
            Schar::Buchstaben => Schar::Zahlen,
        };
        let (lo, hi) = self.spanne(quer);
        let ort = |w: f64| match s {
            Schar::Zahlen => self.welt(Pt::new(lage, w)),
            Schar::Buchstaben => self.welt(Pt::new(w, lage)),
        };
        Linie {
            n,
            c: punktprodukt(n, self.ursprung) + lage,
            a: ort(lo - self.ueberstand),
            b: ort(hi + self.ueberstand),
        }
    }
    /// Alle Achsen mit Schar und Linie.
    pub(crate) fn linien(&self) -> impl Iterator<Item = (Schar, &Achse, Linie)> {
        Schar::BEIDE.into_iter().flat_map(move |s| self.schar(s).iter().map(move |a| (s, a, self.linie(s, a.lage))))
    }
    /// Feldweiten zwischen benachbarten Achsen, wahlweise nur Hauptachsen.
    pub(crate) fn felder(&self, s: Schar, haupt: bool) -> Vec<(&Achse, &Achse, f64)> {
        let v: Vec<&Achse> = self.schar(s).iter().filter(|a| !haupt || !a.zwischen).collect();
        v.windows(2).map(|w| (w[0], w[1], w[1].lage - w[0].lage)).collect()
    }
}

/// Alle Raster und Bindungen des Projekts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Achsraster {
    pub raster: Vec<Raster>,
    pub bindungen: BTreeMap<Glied, Bindung>,
    /// Neue und verschobene Bauteile, die genau auf Achsen liegen, werden gebunden.
    pub automatisch: bool,
}
impl Default for Achsraster {
    fn default() -> Self {
        Self { raster: Vec::new(), bindungen: BTreeMap::new(), automatisch: true }
    }
}
impl Achsraster {
    pub(crate) fn is_empty(&self) -> bool {
        self.raster.is_empty() && self.bindungen.is_empty() && self.automatisch
    }
    pub(crate) fn raster(&self, id: u32) -> R<&Raster> {
        self.raster.iter().find(|r| r.id == id).ok_or_else(|| format!("Raster {id} gibt es nicht."))
    }
    pub(crate) fn raster_mut(&mut self, id: u32) -> R<&mut Raster> {
        self.raster.iter_mut().find(|r| r.id == id).ok_or_else(|| format!("Raster {id} gibt es nicht."))
    }
    pub(crate) fn alle(&self) -> impl Iterator<Item = (&Raster, Schar, &Achse, Linie)> {
        self.raster.iter().flat_map(|r| r.linien().map(move |(s, a, l)| (r, s, a, l)))
    }
    /// Achse mit dieser Bezeichnung.
    pub(crate) fn achse(&self, name: &str) -> R<(&Raster, Schar, &Achse)> {
        let name = name.trim();
        self.alle()
            .find(|(_, _, a, _)| gleich(&a.name, name))
            .map(|(r, s, a, _)| (r, s, a))
            .ok_or_else(|| format!("Achse „{name}“ gibt es nicht."))
    }
    pub(crate) fn linien(&self) -> BTreeMap<u32, Linie> {
        self.alle().map(|(_, _, a, l)| (a.id, l)).collect()
    }
    /// Bauteile, die an dieser Achse hängen.
    pub(crate) fn gebunden(&self, achse: u32) -> usize {
        self.bindungen.values().filter(|b| b.achsen().any(|a| a == achse)).count()
    }
    fn naechste_id(&self) -> u32 {
        self.alle().map(|(_, _, a, _)| a.id).max().unwrap_or(0) + 1
    }
    fn namen(&self) -> BTreeSet<String> {
        self.alle().map(|(_, _, a, _)| a.name.to_lowercase()).collect()
    }

    /// Prüft einen gespeicherten Stand, ohne etwas zu verändern.
    pub(crate) fn pruefe(&self) -> R<()> {
        if self.raster.len() > RASTER {
            return Err(format!("Ein Projekt hat höchstens {RASTER} Achsraster."));
        }
        let (mut raster, mut ids, mut namen) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for r in &self.raster {
            if r.id == 0 || !raster.insert(r.id) {
                return Err("Zwei Achsraster haben dieselbe Kennung.".into());
            }
            if r.name.trim().is_empty() || r.name.chars().count() > 40 || r.name.chars().any(char::is_control) {
                return Err("Ein Achsraster braucht einen Namen mit höchstens 40 Zeichen.".into());
            }
            if !crate::stuetze::gueltig(r.ursprung) || !r.drehung.is_finite() {
                return Err(format!("{}: Ursprung oder Drehung ist keine gültige Zahl.", r.name));
            }
            if !(0. ..=20.).contains(&r.ueberstand) {
                return Err(format!("{}: Der Überstand der Achslinien liegt zwischen 0 und 20 m.", r.name));
            }
            for s in Schar::BEIDE {
                let v = r.schar(s);
                if v.is_empty() {
                    return Err(format!("{} braucht in jeder Richtung mindestens eine Achse.", r.name));
                }
                if v.len() > ACHSEN {
                    return Err(format!("{} hat höchstens {ACHSEN} Achsen je Richtung.", r.name));
                }
                for a in v {
                    pruefe_name(&a.name)?;
                    if a.id == 0 || !ids.insert(a.id) {
                        return Err(format!("Achse {} hat eine doppelte Kennung.", a.name));
                    }
                    if !namen.insert(a.name.to_lowercase()) {
                        return Err(format!("Die Bezeichnung {} ist schon vergeben. Jede Achse braucht einen eigenen Namen.", a.name));
                    }
                    if !a.lage.is_finite() || a.lage.abs() > WEIT {
                        return Err(format!("Achse {} liegt mehr als {WEIT:.0} m vom Ursprung entfernt.", a.name));
                    }
                }
                for w in v.windows(2) {
                    if w[1].lage - w[0].lage < MINDEST - 1e-9 {
                        return Err(format!(
                            "Zwischen den Achsen {} und {} bleiben weniger als 10 cm. Den Abstand vergrößern.",
                            w[0].name, w[1].name
                        ));
                    }
                }
                if v.first().is_some_and(|a| a.zwischen) || v.last().is_some_and(|a| a.zwischen) {
                    return Err(format!("{}: Eine Zwischenachse liegt immer zwischen zwei Hauptachsen.", r.name));
                }
            }
        }
        for (g, b) in &self.bindungen {
            b.pruefe(g, &ids)?;
        }
        Ok(())
    }
}

/// Bezeichnungen vergleichen ohne Groß- und Kleinschreibung.
fn gleich(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}
fn pruefe_name(n: &str) -> R<()> {
    let ok = (1..=8).contains(&n.chars().count()) && n.chars().all(|c| c.is_alphanumeric() || ".'-/".contains(c));
    ok.then_some(()).ok_or_else(|| format!("„{n}“ passt nicht als Achsname. Möglich sind 1 bis 8 Zeichen, etwa 3, B oder 2.1."))
}

/// Ohne I und O, die sich mit 1 und 0 verwechseln lassen.
const ALPHABET: &[u8; 24] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
/// 0 ergibt A, 23 ergibt Z, 24 ergibt AA.
fn buchstabe(mut n: usize) -> String {
    let mut t = Vec::new();
    loop {
        t.push(ALPHABET[n % 24]);
        n /= 24;
        if n == 0 {
            break;
        }
        n -= 1;
    }
    t.into_iter().rev().map(char::from).collect()
}
fn hauptname(s: Schar, n: usize) -> String {
    match s {
        Schar::Zahlen => (n + 1).to_string(),
        Schar::Buchstaben => buchstabe(n),
    }
}
/// Nächster freier Name nach dem höchsten automatisch vergebenen.
fn freier_name(s: Schar, vergeben: &BTreeSet<String>) -> String {
    let hoechster = (0..RASTER * ACHSEN).rev().find(|&n| vergeben.contains(&hauptname(s, n).to_lowercase()));
    hauptname(s, hoechster.map_or(0, |n| n + 1))
}

/// Zahl mit Komma und fester Stellenzahl.
pub(crate) fn zahl(v: f64, n: usize) -> String {
    let v = if v.abs() < 0.5 * 10f64.powi(-(n as i32)) { 0. } else { v };
    format!("{v:.n$}").replace('.', ",")
}
