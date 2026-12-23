//! Strang aus dem Leitungsnetz und seine Struktur. Ein Strang ist ein Baum
//! mit genau einem Gerät. Ringe und Vermaschungen werden nicht gerechnet.
use super::*;
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::lueftung::grundlage::{Modell, Raumort};
use crate::platte::decke::werkzeug::innen;
use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Punktart {
    Geraet,
    Formteil,
    Auslass,
    Offen,
}
#[derive(Clone, Debug)]
pub(crate) struct Punkt {
    pub name: String,
    pub art: Punktart,
    /// Im Leitungsnetz als Bogen gekennzeichnet.
    pub bogen: bool,
    pub geschoss: usize,
    pub ort: Pt,
    /// Höhe in m im Projekt.
    pub hoehe: f64,
    /// Im Leitungsnetz eingetragene Luftmenge. Nur zum Vergleich.
    pub menge: Option<f64>,
    pub hinweis: Option<String>,
}
#[derive(Clone, Debug)]
pub(crate) struct Strecke {
    /// Ende zum Gerät hin, unabhängig von der Strömungsrichtung.
    pub von: u32,
    /// Ende zum Auslass hin.
    pub nach: u32,
    pub laenge: f64,
    /// Platzbedarf im Leitungsnetz in mm. Kein Beleg für Innenmaße.
    pub aussen: [f64; 2],
}
impl Strecke {
    /// Endpunkte, kleinere Nummer zuerst.
    pub(super) fn enden(&self) -> [u32; 2] {
        [self.von.min(self.nach), self.von.max(self.nach)]
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Kanalnetz {
    /// `zu-1` oder `ab-1`
    pub kennung: String,
    pub name: String,
    pub zuluft: bool,
    pub punkte: BTreeMap<u32, Punkt>,
    pub strecken: BTreeMap<u32, Strecke>,
}

/// Geprüfter Verlauf vom Gerät aus.
#[derive(Clone, Debug, Default)]
pub(super) struct Baum {
    /// Strecke, über die ein Punkt am Gerät hängt.
    pub zu: BTreeMap<u32, u32>,
    /// Strecken, die an einem Punkt weiterführen.
    pub ab: BTreeMap<u32, Vec<u32>>,
}

fn nummern(ids: &[u32]) -> String {
    let alle: Vec<String> = ids.iter().take(8).map(|i| i.to_string()).collect();
    let text = alle.join(", ");
    if ids.len() > 8 {
        format!("{text} und {} weitere", ids.len() - 8)
    } else {
        text
    }
}

impl Kanalnetz {
    pub(super) fn baum(&self) -> R<Baum> {
        for (id, p) in &self.punkte {
            if let Some(h) = &p.hinweis {
                return Err(format!("Punkt {id} · {h}"));
            }
        }
        let geraete: Vec<u32> = self
            .punkte
            .iter()
            .filter(|(_, p)| p.art == Punktart::Geraet)
            .map(|(id, _)| *id)
            .collect();
        let geraet = match geraete.as_slice() {
            [g] => *g,
            [] => return Err("Im Strang fehlt die Zentrale.".into()),
            g => {
                return Err(format!(
                    "Mehrere Zentralen im Strang: Punkte {}.",
                    nummern(g)
                ))
            }
        };
        let mut b = Baum::default();
        for (id, s) in &self.strecken {
            let (Some(von), Some(nach)) = (self.punkte.get(&s.von), self.punkte.get(&s.nach))
            else {
                return Err(format!("Strecke {id} · Ein Anschluss fehlt."));
            };
            if s.laenge.is_nan() || s.laenge < 0.001 {
                return Err(format!("Strecke {id} · Länge fehlt."));
            }
            if nach.art == Punktart::Geraet
                || matches!(von.art, Punktart::Auslass | Punktart::Offen)
            {
                return Err(format!(
                    "Strecke {id} · Strömungsrichtung im Leitungsnetz prüfen."
                ));
            }
            if b.zu.insert(s.nach, *id).is_some() {
                return Err(format!(
                    "Punkt {} hat mehrere Zuleitungen. Ringe und Vermaschungen werden nicht gerechnet.",
                    s.nach
                ));
            }
            b.ab.entry(s.von).or_default().push(*id);
        }
        let mut erreicht = BTreeSet::from([geraet]);
        let mut offen = VecDeque::from([geraet]);
        while let Some(p) = offen.pop_front() {
            for s in b.ab.get(&p).into_iter().flatten() {
                let n = self.strecken[s].nach;
                if erreicht.insert(n) {
                    offen.push_back(n);
                }
            }
        }
        let lose: Vec<u32> = self
            .punkte
            .keys()
            .copied()
            .filter(|k| !erreicht.contains(k))
            .collect();
        if !lose.is_empty() {
            return Err(format!(
                "Ohne Verbindung zur Zentrale: Punkte {}.",
                nummern(&lose)
            ));
        }
        Ok(b)
    }
    /// Strecken vom Gerät bis zu diesem Punkt.
    pub(super) fn weg(&self, b: &Baum, punkt: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let mut p = punkt;
        while let Some(s) = b.zu.get(&p) {
            out.push(*s);
            p = self.strecken[s].von;
        }
        out.reverse();
        out
    }
    /// Zweigt der Kanal am geräteseitigen Ende dieser Strecke ab oder ändert
    /// er dort seine Richtung? Dann gehört an diesen Punkt ein
    /// Einzelwiderstand.
    pub(super) fn formteilstelle(&self, b: &Baum, strecke: u32) -> Option<u32> {
        let s = &self.strecken[&strecke];
        let vor = &self.strecken[b.zu.get(&s.von)?];
        let verzweigt = b.ab.get(&s.von).is_some_and(|v| v.len() > 1);
        let lage = |id: u32| {
            let p = &self.punkte[&id];
            [p.ort.x, p.ort.y, p.hoehe]
        };
        let (a, m, z) = (lage(vor.von), lage(s.von), lage(s.nach));
        let (mut skalar, mut la, mut lz) = (0_f64, 0_f64, 0_f64);
        for i in 0..3 {
            let (u, v) = (m[i] - a[i], z[i] - m[i]);
            skalar += u * v;
            la += u * u;
            lz += v * v;
        }
        // Bis etwa ein Grad gilt der Verlauf als gerade.
        let knick = skalar < 0.999_85 * (la * lz).sqrt();
        (verzweigt || knick || self.punkte[&s.von].bogen).then_some(s.von)
    }
    /// Ist der Einzelwiderstand an dieser Stelle erfasst? An einem Abzweig
    /// braucht jede weiterführende Strecke ihren eigenen Beiwert.
    pub(super) fn erfasst(&self, b: &Baum, k: &Kanaele, strecke: u32, punkt: u32) -> bool {
        let hat = |s: u32| {
            k.strecken
                .get(&s)
                .is_some_and(|k| k.formteile.values().any(|f| f.punkt == Some(punkt)))
        };
        let allein = b.ab.get(&punkt).is_some_and(|v| v.len() == 1);
        hat(strecke) || (allein && b.zu.get(&punkt).is_some_and(|s| hat(*s)))
    }
}

/// Stränge und Räume des Modells.
#[derive(Clone, Debug, Default)]
pub(super) struct Lage {
    pub netze: Vec<Kanalnetz>,
    pub modell: Modell,
}
impl Lage {
    pub fn lesen(doc: &Doc, book: &Book) -> Self {
        Self {
            netze: crate::netze::luftkanal::kanalnetze(doc, book),
            modell: Modell::lesen(doc, book),
        }
    }
    pub fn netz(&self, kennung: &str) -> Option<&Kanalnetz> {
        self.netze.iter().find(|n| n.kennung == kennung)
    }
    pub fn strecke(&self, id: u32) -> Option<&Strecke> {
        self.netze.iter().find_map(|n| n.strecken.get(&id))
    }
    pub fn auslass(&self, id: u32) -> Option<&Punkt> {
        self.netze
            .iter()
            .find_map(|n| n.punkte.get(&id))
            .filter(|p| p.art == Punktart::Auslass)
    }
    /// Raum, in dem der Punkt liegt. Bei Überlagerung gilt der kleinere.
    pub fn raum(&self, p: &Punkt) -> Option<&Raumort> {
        self.modell
            .raeume
            .iter()
            .filter(|r| r.ix == p.geschoss && innen(&r.kontur, p.ort))
            .min_by(|a, b| a.flaeche.total_cmp(&b.flaeche))
    }
}
