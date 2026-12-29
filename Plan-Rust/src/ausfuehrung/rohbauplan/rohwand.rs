//! Wände, wie sie der Rohbauplan braucht: Rohbaukanten aus dem gemeinsamen
//! Wandmodell der Ausführungspläne, dazu Tragfunktion und Auflager der Decke.
use crate::{
    ausbau::geometrie::Flaeche,
    ausfuehrung::rohbau::{self, Rohbau},
    detail::Book,
    kern::{Doc, Pt},
};
use std::ops::Deref;

pub(super) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
pub(super) fn quer(u: Pt) -> Pt {
    Pt::new(-u.y, u.x)
}

/// Aussage zur Tragfunktion. Ohne Beleg bleibt sie offen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tragend {
    Ja,
    Nein,
    Offen,
}
impl Tragend {
    fn aus(book: &Book, schluessel: &str) -> Self {
        match book.tragangaben.zu(schluessel) {
            Some(a) if a.tragend => Self::Ja,
            Some(_) => Self::Nein,
            None => Self::Offen,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Rohwand {
    roh: rohbau::Rohwand,
    pub tragend: Tragend,
    /// Rohbau unter der Decke. Leer, wenn die Wand nicht bis dorthin reicht.
    pub kopf: Flaeche,
    /// Gebogene, geneigte oder abgestufte Wand.
    pub form: bool,
}
impl Deref for Rohwand {
    type Target = rohbau::Rohwand;
    fn deref(&self) -> &Self::Target {
        &self.roh
    }
}
impl Rohwand {
    pub fn name(&self) -> String {
        format!("W-{:02}", self.id)
    }
    pub fn laenge(&self) -> f64 {
        self.a.dist(self.b)
    }
    /// Rechteck des Rohbaus zwischen zwei Stationen auf der Achse.
    pub fn feld(&self, von: f64, bis: f64) -> Vec<Pt> {
        let [a, b] = self.quer;
        vec![self.ort(von, a), self.ort(bis, a), self.ort(bis, b), self.ort(von, b)]
    }
    /// Abschnitt der Achse von `self`, den der Rohbau von `o` belegt.
    pub fn kreuzung(&self, o: &Self) -> Option<[f64; 2]> {
        // Wandachsen enden am Stoß oft genau auf der anderen Achse.
        const UEBERSTAND: f64 = 0.01;
        // Eine Wand in derselben Flucht bildet keine Kante.
        if dot(self.u, o.u).abs() > 0.98 {
            return None;
        }
        let ring = o.feld(-UEBERSTAND, o.laenge() + UEBERSTAND);
        let mut s = [f64::MAX, f64::MIN];
        for (i, p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let (h, k) = (dot(*p - self.a, self.v), dot(q - self.a, self.v));
            if (h > 0.) != (k > 0.) {
                let x = dot(*p + (q - *p) * (h / (h - k)) - self.a, self.u);
                s = [s[0].min(x), s[1].max(x)];
            }
        }
        let nah = UEBERSTAND + o.kerndicke();
        (s[0] < s[1] && s[1] > -nah && s[0] < self.laenge() + nah).then_some(s)
    }
}

/// Rohbau aller massiven Wände des Geschosses. `unter` ist die Unterkante der
/// Decke über dem Fertigfußboden. Glaswände fehlen.
pub(crate) fn waende(plan: &Doc, book: &Book, unter: f64) -> Vec<Rohwand> {
    let hoehe = |id: u32| plan.items.iter().find(|w| w.id == id).map_or(0., |w| w.height);
    Rohbau::lesen(plan, book)
        .waende
        .into_iter()
        .filter(|w| !w.glas)
        .map(|roh| Rohwand {
            tragend: Tragend::aus(book, &crate::tragangaben::wand(book, roh.id)),
            kopf: if hoehe(roh.id) > unter - super::decke::GLEICH { roh.voll.clone() } else { Flaeche::new() },
            form: book.volumes.forms.0.contains_key(&roh.id),
            roh,
        })
        .collect()
}
