//! Schachtgrube des Aufzugs unter dem untersten Halt.
//!
//! Die Grube schneidet die Geschossplatte samt Bodenaufbau an der lichten
//! Kontur aus. Darunter stehen die Grubenwände, unten schließt die Sohle über
//! die Außenkante der Wände ab. Endet die Grube noch in der Platte, bleibt
//! deren Rest als Sohle stehen. Gespeichert sind nur die Angaben des Aufzugs,
//! alles andere entsteht hier am aktuellen Modell.
use super::*;

/// Grube am aktuellen Modell mit absoluten Höhen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Grube {
    /// Ausschnitt in Platte und Bodenaufbau.
    pub kontur: Vec<Pt>,
    pub waende: Vec<Koerper>,
    pub sohle: Vec<Koerper>,
    /// Dicke der Grubenwände, `None` ist offen.
    pub wand: Option<f64>,
    /// Gesamte Dicke der Sohle unter dem lichten Schacht, `None` ist offen.
    pub dicke: Option<f64>,
}
impl Grube {
    /// Angaben, die für ein vollständiges Bauteil fehlen.
    pub fn offen(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.wand.is_none() {
            out.push("Die Dicke der Grubenwände ist offen");
        }
        if self.dicke.is_none() {
            out.push("Die Dicke der Grubensohle ist offen");
        }
        out
    }
    pub fn volumen(teile: &[Koerper]) -> f64 {
        teile.iter().map(Koerper::volumen).sum()
    }
    /// Größte Fläche der Sohle im Grundriss.
    pub fn sohlflaeche(&self) -> f64 {
        let flaeche = |k: &Koerper| crate::platte::flaeche(&k.ecken);
        let tief = self.sohle.iter().map(|k| k.unten[0]).fold(f64::MAX, f64::min);
        self.sohle.iter().filter(|k| k.unten[0] < tief + EPS).map(flaeche).sum()
    }
    pub fn koerper(&self) -> impl Iterator<Item = &Koerper> {
        self.waende.iter().chain(&self.sohle)
    }
}

/// Waagrechte Platte über dieser Kontur. Ein Viereck bleibt ein Stück.
fn platte(kontur: &[Pt], u: f64, o: f64) -> Vec<Koerper> {
    if o - u <= EPS {
        return Vec::new();
    }
    let stueck = |ecken| Koerper { ecken, unten: [u; 4], oben: [o; 4] };
    match kontur {
        &[a, b, c, d] => vec![stueck([a, b, c, d])],
        k => crate::platte::dreiecke(k).into_iter().map(|[a, b, c]| stueck([a, b, c, c])).collect(),
    }
}

impl Schachtangabe {
    /// `None` ohne Aufzug, ohne Grube oder ohne Geschossplatte.
    pub(crate) fn grube(&self, book: &Book, h: &Hoehen) -> Option<Grube> {
        let a = self.aufzug.as_ref().filter(|a| a.grube > EPS)?;
        let tief = book.house.as_ref()?.levels.get(self.von)?.plate.depth();
        let boden = h.z(self.von) - a.grube;
        let platte_unten = h.z(self.von) - tief;
        // Unter der Platte braucht die Grube eigene Wände.
        let frei = boden < platte_unten - EPS;
        let wand = a.grubenwand.or((self.wand > EPS).then_some(self.wand));
        let aussen = wand.and_then(|w| self.aussen_mit(w).ok());
        let mut waende = Vec::new();
        if let Some(k) = aussen.as_ref().filter(|_| frei) {
            let n = k.len();
            for i in 0..n {
                let j = (i + 1) % n;
                let ecken = [self.kontur[i], self.kontur[j], k[j], k[i]];
                waende.push(Koerper { ecken, unten: [boden; 4], oben: [platte_unten; 4] });
            }
        }
        // Rest der Platte unter einer flachen Grube.
        let rest = (boden - platte_unten).max(0.);
        let mut sohle = platte(&self.kontur, platte_unten, platte_unten + rest);
        if let Some(d) = a.sohle {
            let k = aussen.as_deref().unwrap_or(&self.kontur);
            sohle.extend(platte(k, boden - d, boden.min(platte_unten)));
        }
        let dicke = match a.sohle {
            Some(d) => Some(d.max(rest)),
            None => (rest > EPS).then_some(rest),
        };
        // Ohne eigene Wände ist deren Dicke keine offene Frage.
        let wand = if frei { wand } else { Some(0.) };
        Some(Grube { kontur: self.kontur.clone(), waende, sohle, wand, dicke })
    }
}

/// Schächte, deren Grube die Platte von `ebene` ausschneidet.
pub(crate) fn auf_ebene(book: &Book, ebene: usize) -> Vec<(&Schacht, Grube)> {
    let schaechte = &book.erschliessung.schaechte;
    if schaechte.is_empty() {
        return Vec::new();
    }
    let h = Hoehen::aus(book);
    let hier = schaechte.values().filter(|s| s.angabe.von == ebene);
    hier.filter_map(|s| Some((s, s.angabe.grube(book, &h)?))).collect()
}
/// Ausschnitte in Platte und Bodenaufbau von `ebene`.
pub(crate) fn loecher(book: &Book, ebene: usize) -> Vec<Vec<Pt>> {
    auf_ebene(book, ebene).into_iter().map(|(_, g)| g.kontur).collect()
}
