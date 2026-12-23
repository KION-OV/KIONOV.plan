//! Verzweigtes Netz aus Punkten und Strecken. Die Fließrichtung ergibt sich
//! aus der Lage zur Übergabe, nicht aus der Zeichenrichtung.
use crate::kern::Pt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Punktart {
    #[default]
    Abzweig,
    Uebergabe,
    Entnahme,
    Offen,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Punkt {
    pub name: String,
    pub art: Punktart,
    pub geschoss: usize,
    pub ebene: String,
    pub raum: Option<String>,
    pub ort: Pt,
    /// Höhe im Gebäude in m.
    pub hoehe: f64,
    /// Durchfluss in l/h, nur an Entnahmestellen.
    pub menge: Option<f64>,
    pub gleichzeitigkeit: f64,
    /// Grund, falls Geschoss oder Wandbindung nicht mehr stimmt.
    pub bezug: Option<String>,
    /// Sanitärobjekt aus einem gebundenen Wandanschluss.
    pub objekt: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Strecke {
    pub von: u32,
    pub nach: u32,
    /// Räumliche Länge in m.
    pub laenge: f64,
    /// Im Leitungsnetz gezeichnete Abmessung in mm.
    pub nennmass: f64,
}
impl Strecke {
    pub fn anderes_ende(&self, punkt: u32) -> u32 {
        if self.von == punkt {
            self.nach
        } else {
            self.von
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Netz {
    pub strang: u16,
    pub name: String,
    pub punkte: BTreeMap<u32, Punkt>,
    pub strecken: BTreeMap<u32, Strecke>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Befundart {
    Uebergabe,
    Bezug,
    Laenge,
    Ring,
    OhneZulauf,
    OffenesEnde,
    Richtung,
}
impl Befundart {
    /// Ohne eindeutigen Fließweg gibt es keine Zahlen. Ein offenes Ende
    /// führt kein Wasser und ändert die übrigen Wege nicht.
    pub fn sperrt(self) -> bool {
        !matches!(self, Self::OffenesEnde | Self::Richtung)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub art: Befundart,
    pub punkte: Vec<u32>,
    pub strecken: Vec<u32>,
    pub text: String,
}

/// Netz als Baum ab der Übergabe, dazu alle Befunde.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ordnung {
    pub befunde: Vec<Befund>,
    pub uebergabe: Option<u32>,
    /// Zuführende Strecke je Punkt.
    pub zulauf: BTreeMap<u32, u32>,
    /// Abgehende Strecken je Punkt in Fließrichtung.
    pub abgang: BTreeMap<u32, Vec<u32>>,
}
impl Ordnung {
    pub fn gesperrt(&self) -> bool {
        self.befunde.iter().any(|b| b.art.sperrt())
    }
    fn melde(&mut self, art: Befundart, punkte: Vec<u32>, strecken: Vec<u32>, text: String) {
        self.befunde.push(Befund {
            art,
            punkte,
            strecken,
            text,
        });
    }
    /// Strecken von der Wurzel des Teilnetzes bis zum Punkt.
    pub fn weg(&self, netz: &Netz, punkt: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let mut p = punkt;
        while let Some(&s) = self.zulauf.get(&p) {
            out.push(s);
            p = netz.strecken[&s].anderes_ende(p);
        }
        out.reverse();
        out
    }
    /// Punkte auf demselben Weg, beginnend an der Wurzel.
    pub fn wegpunkte(&self, netz: &Netz, punkt: u32) -> Vec<u32> {
        let mut out = vec![punkt];
        let mut p = punkt;
        while let Some(&s) = self.zulauf.get(&p) {
            p = netz.strecken[&s].anderes_ende(p);
            out.push(p);
        }
        out.reverse();
        out
    }
}

fn liste(v: &[u32]) -> String {
    v.iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

impl Netz {
    pub fn entnahmen(&self) -> impl Iterator<Item = (u32, &Punkt)> {
        self.punkte
            .iter()
            .filter(|(_, p)| p.art == Punktart::Entnahme)
            .map(|(id, p)| (*id, p))
    }

    /// Fließwege, Ringe, offene Enden und fehlende Zuläufe bestimmen.
    pub fn ordne(&self) -> Ordnung {
        let mut o = Ordnung::default();
        for (&id, p) in &self.punkte {
            let grund = match &p.bezug {
                Some(g) => g.as_str(),
                None if !p.hoehe.is_finite() => "Höhe fehlt.",
                None => continue,
            };
            let text = format!("Punkt {id} · {grund}");
            o.melde(Befundart::Bezug, vec![id], vec![], text);
        }
        let mut nachbarn: BTreeMap<u32, Vec<(u32, u32)>> = BTreeMap::new();
        for (&id, s) in &self.strecken {
            if !self.punkte.contains_key(&s.von) || !self.punkte.contains_key(&s.nach) {
                let text = format!("Strecke {id} · Anschluss fehlt.");
                o.melde(Befundart::Bezug, vec![], vec![id], text);
                continue;
            }
            if !(s.laenge.is_finite() && s.laenge >= 0.001) {
                let text = format!("Strecke {id} ohne Länge.");
                o.melde(Befundart::Laenge, vec![], vec![id], text);
            }
            nachbarn.entry(s.von).or_default().push((id, s.nach));
            nachbarn.entry(s.nach).or_default().push((id, s.von));
        }
        let quellen: Vec<u32> = self
            .punkte
            .iter()
            .filter(|(_, p)| p.art == Punktart::Uebergabe)
            .map(|(id, _)| *id)
            .collect();
        if quellen.is_empty() {
            let text = "Übergabepunkt fehlt.".to_string();
            o.melde(Befundart::Uebergabe, vec![], vec![], text);
        } else if quellen.len() == 1 {
            o.uebergabe = Some(quellen[0]);
        } else {
            let text = format!(
                "Mehrere Übergaben {}. Je Übergabe eine eigene Strangnummer vergeben.",
                liste(&quellen)
            );
            o.melde(Befundart::Uebergabe, quellen.clone(), vec![], text);
        }
        // Breitensuche je Teilnetz, zuerst ab den Übergaben.
        let mut besucht = BTreeSet::new();
        let mut erledigt = BTreeSet::new();
        for &start in quellen.iter().chain(self.punkte.keys()) {
            if !besucht.insert(start) {
                continue;
            }
            let mut teil = vec![start];
            let mut offen = VecDeque::from([start]);
            while let Some(p) = offen.pop_front() {
                for &(s, ziel) in nachbarn.get(&p).into_iter().flatten() {
                    if !erledigt.insert(s) {
                        continue;
                    }
                    if besucht.insert(ziel) {
                        o.zulauf.insert(ziel, s);
                        o.abgang.entry(p).or_default().push(s);
                        teil.push(ziel);
                        offen.push_back(ziel);
                    } else {
                        self.ring(&mut o, p, ziel, s);
                    }
                }
            }
            if !quellen.is_empty() && self.punkte[&start].art != Punktart::Uebergabe {
                teil.sort_unstable();
                let text = format!("Punkte {} ohne Verbindung zur Übergabe.", liste(&teil));
                o.melde(Befundart::OhneZulauf, teil, vec![], text);
            }
        }
        for (&id, p) in &self.punkte {
            let grad = nachbarn.get(&id).map_or(0, |v| v.len());
            let offen = match p.art {
                Punktart::Offen => true,
                Punktart::Abzweig => grad < 2,
                Punktart::Uebergabe => grad == 0,
                Punktart::Entnahme => false,
            };
            if offen {
                let strecken: Vec<u32> = o.zulauf.get(&id).copied().into_iter().collect();
                let text = format!("Offenes Ende an Punkt {id} · {}", p.name);
                o.melde(Befundart::OffenesEnde, vec![id], strecken, text);
            }
        }
        // Die Zeichenrichtung ist nur ein Hinweis.
        if !o.gesperrt() {
            let gegen: Vec<u32> = o
                .zulauf
                .iter()
                .filter(|(p, s)| self.strecken[*s].von == **p)
                .map(|(_, s)| *s)
                .collect();
            for s in gegen {
                let text = format!("Strecke {s} ist gegen die Fließrichtung gezeichnet.");
                o.melde(Befundart::Richtung, vec![], vec![s], text);
            }
        }
        o.befunde
            .sort_by(|a, b| (a.art, &a.punkte, &a.strecken).cmp(&(b.art, &b.punkte, &b.strecken)));
        o
    }

    /// Die Strecke `s` schließt einen Ring zwischen zwei bereits erreichten
    /// Punkten. Genannt werden nur die Strecken und Punkte des Rings.
    fn ring(&self, o: &mut Ordnung, a: u32, b: u32, s: u32) {
        let (wa, wb) = (o.weg(self, a), o.weg(self, b));
        let gleich = wa.iter().zip(&wb).take_while(|(x, y)| x == y).count();
        let mut strecken: Vec<u32> = wa[gleich..].to_vec();
        strecken.extend_from_slice(&wb[gleich..]);
        strecken.push(s);
        strecken.sort_unstable();
        let mut punkte = Vec::new();
        for id in &strecken {
            punkte.push(self.strecken[id].von);
            punkte.push(self.strecken[id].nach);
        }
        punkte.sort_unstable();
        punkte.dedup();
        let text = format!(
            "Ring über Strecken {}. Die Aufteilung des Durchflusses ist nicht eindeutig.",
            liste(&strecken)
        );
        o.melde(Befundart::Ring, punkte, strecken, text);
    }
}
