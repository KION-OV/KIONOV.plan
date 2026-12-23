//! Räume und Türen aus dem Modell. Die Raumschlüssel kommen aus dem Raumbuch
//! und bleiben beim Umbenennen erhalten.
use super::*;
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::platte::decke::werkzeug::innen;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub(super) struct Raumort {
    pub ix: usize,
    pub key: String,
    /// Kurzer Name für den Rechenstand, siehe [`kurz`].
    pub kurz: String,
    pub name: String,
    pub flaeche: f64,
    pub mitte: Pt,
    pub kontur: Vec<Pt>,
}
#[derive(Clone, Debug)]
pub(super) struct Tuerort {
    pub id: u32,
    pub kennung: String,
    pub mitte: Pt,
    /// Einheitsvektor quer zur Wand, zur ersten Seite gerichtet.
    pub quer: Pt,
    /// Räume beiderseits als Position in [`Modell::raeume`].
    pub seiten: [Option<usize>; 2],
}
#[derive(Clone, Debug)]
pub(super) struct Geschossort {
    pub name: String,
    /// Dauerhafte Kennung wie im Raumschlüssel.
    pub teil: String,
}
#[derive(Clone, Debug, Default)]
pub(super) struct Modell {
    pub kennung: String,
    pub index: String,
    pub geschosse: Vec<Geschossort>,
    pub raeume: Vec<Raumort>,
    pub tueren: Vec<Tuerort>,
}

/// Raumschlüssel nennen alle Wände und können sehr lang sein. Im Rechenstand
/// steht deshalb eine Prüfsumme als kurzer, stabiler Name.
pub(super) fn kurz(key: &str) -> String {
    format!("r{}", &crate::rechnung::pruefsumme(&key)[..12])
}

impl Modell {
    pub fn lesen(doc: &Doc, book: &Book) -> Self {
        let anzahl = book.house.as_ref().map_or(1, |h| h.levels.len());
        let mut m = Self {
            kennung: book.meta.uid.clone(),
            index: book.meta.revision.clone(),
            ..Default::default()
        };
        for ix in 0..anzahl {
            let d = match &book.house {
                Some(h) => h.doc(doc, ix),
                None => doc,
            };
            m.geschosse.push(Geschossort {
                name: book.level_name(ix),
                teil: book.identity.part("storey", ix),
            });
            let ab = m.raeume.len();
            let raeume = crate::teilgeschoss::raeume(d, book, ix);
            let stempel = crate::raumdaten::stamps(book, ix, &raeume);
            for (s, r) in stempel.into_iter().zip(raeume) {
                let mut name = s.info.label();
                if anzahl > 1 && !s.custom {
                    name = format!("{name} ({})", book.level_name(ix));
                }
                m.raeume.push(Raumort {
                    ix,
                    kurz: kurz(&s.key),
                    key: s.key,
                    name,
                    flaeche: r.flaeche,
                    mitte: r.mitte,
                    kontur: r.punkte,
                });
            }
            let dicken: HashMap<u32, f64> = d
                .items
                .iter()
                .filter(|i| i.kind == Kind::Wall)
                .map(|i| (i.id, i.thick))
                .collect();
            for t in d.items.iter().filter(|i| i.kind == Kind::Door) {
                let dicke = dicken.get(&t.host).copied().unwrap_or(t.thick);
                let seiten = tuerseiten(t, dicke, &m.raeume[ab..]).map(|s| s.map(|i| i + ab));
                m.tueren.push(Tuerort {
                    id: t.id,
                    kennung: book.identity.key(&format!("item/{}", t.id)),
                    mitte: (t.a + t.b) * 0.5,
                    quer: normale(t),
                    seiten,
                });
            }
        }
        m
    }
    pub fn raum(&self, key: &str) -> Option<&Raumort> {
        self.raeume.iter().find(|r| r.key == key)
    }
    pub fn tuer(&self, id: u32) -> Option<&Tuerort> {
        self.tueren.iter().find(|t| t.id == id)
    }
    /// Räume beiderseits einer Tür. Eine Außentür ist kein Überströmweg.
    pub fn tuerraeume(&self, id: u32) -> R<[&Raumort; 2]> {
        let t = self
            .tuer(id)
            .ok_or_else(|| format!("Tür {id} fehlt im Modell."))?;
        match t.seiten {
            [Some(a), Some(b)] if a != b => Ok([&self.raeume[a], &self.raeume[b]]),
            [Some(_), Some(_)] => Err(format!("Tür {id} liegt innerhalb eines Raums.")),
            _ => Err(format!(
                "Tür {id} führt ins Freie oder in keinen geschlossenen Raum."
            )),
        }
    }
    /// Passt der Weg noch zu Tür und Räumen im Modell?
    pub fn passt(&self, w: &Weg) -> R<()> {
        for key in [&w.von, &w.nach] {
            if self.raum(key).is_none() {
                return Err("Ein verbundener Raum fehlt im Modell.".into());
            }
        }
        let Some(t) = &w.tuer else {
            return Ok(());
        };
        if self.tuer(t.id).is_none_or(|o| o.kennung != t.kennung) {
            return Err(format!("Tür {} fehlt oder wurde ersetzt.", t.id));
        }
        let [a, b] = self.tuerraeume(t.id)?;
        if (a.key == w.von && b.key == w.nach) || (a.key == w.nach && b.key == w.von) {
            Ok(())
        } else {
            Err(format!("Tür {} verbindet inzwischen andere Räume.", t.id))
        }
    }
    /// Geschoss eines Raumschlüssels, auch wenn der Raum nicht mehr besteht.
    pub fn geschoss(&self, key: &str) -> Option<usize> {
        if let Some(r) = self.raum(key) {
            return Some(r.ix);
        }
        let teil = key.split('/').nth(1)?;
        self.geschosse.iter().position(|g| g.teil == teil)
    }
}

fn normale(t: &Item) -> Pt {
    let l = t.a.dist(t.b).max(1e-9);
    Pt::new(-(t.b.y - t.a.y) / l, (t.b.x - t.a.x) / l)
}

/// Punkte knapp vor beiden Wandflächen auf Höhe der Türmitte. Bei einer
/// gekrümmten Wand liegt die Türsehne neben der Achse, daher mehrere Abstände.
fn tuerseiten(t: &Item, dicke: f64, raeume: &[Raumort]) -> [Option<usize>; 2] {
    let mitte = (t.a + t.b) * 0.5;
    let n = normale(t);
    [1.0_f64, -1.0].map(|seite| {
        [0.05, 0.15, 0.30].into_iter().find_map(|abstand| {
            let p = mitte + n * (seite * (dicke * 0.5 + abstand));
            raeume
                .iter()
                .enumerate()
                .filter(|(_, r)| innen(&r.kontur, p))
                .min_by(|a, b| a.1.flaeche.total_cmp(&b.1.flaeche))
                .map(|(i, _)| i)
        })
    })
}
