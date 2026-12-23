//! HEI-01 · Hüllflächen je Raum für andere Fachrechnungen.
//!
//! Liest das Zonenmodell der Analyse und fasst je Raum alle Flächen gleicher
//! Zuordnung zusammen. Eine Fläche zwischen zwei Räumen steht an beiden Räumen
//! mit demselben Schlüssel und derselben Größe. Flächen, Schlüssel und U-Werte
//! stammen unverändert aus Analyse, Bauteilbibliothek und Wandaufbau. Offene
//! Stellen im Zonenmodell werden mitgegeben und hier nicht überbrückt.
use super::huelle::Model;
use super::*;
use crate::library::components::{deck, door, wall, window, Inventory};
use crate::teilgeschoss::schnittflaeche;
use std::collections::BTreeMap;

const KLEIN: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Art {
    Aussenwand,
    Innenwand,
    Fenster,
    Tuer,
    /// Decke zum Raum darüber.
    DeckeOben,
    /// Decke zum Raum darunter.
    DeckeUnten,
    Dach,
    Boden,
}
impl Art {
    pub fn name(self) -> &'static str {
        match self {
            Self::Aussenwand => "Außenwand",
            Self::Innenwand => "Innenwand",
            Self::Fenster => "Fenster",
            Self::Tuer => "Tür",
            Self::DeckeOben => "Decke nach oben",
            Self::DeckeUnten => "Decke nach unten",
            Self::Dach => "Dach oder oberste Decke",
            Self::Boden => "Boden",
        }
    }
}

/// Was auf der anderen Seite der Fläche liegt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Nach {
    Aussen,
    /// Boden des untersten Geschosses. Ob dort wirklich Erdreich liegt, weiß
    /// das Modell nicht.
    Erdreich,
    /// Position in [`Raumhuelle::zonen`].
    Zone(usize),
}

/// Wärmeschutz aus dem Modell. Fehlt er, ist ein U-Wert einzugeben.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Aufbau {
    /// U-Wert mit den Übergangswiderständen der Bauteilbibliothek.
    U {
        wert: f64,
        kennung: String,
        version: String,
        quelle: String,
    },
    /// Innenwandtyp. Summe d/λ in m²K/W ohne Übergangswiderstände.
    Schichten {
        r: f64,
        kennung: String,
        version: String,
        quelle: String,
    },
    /// Ein Aufbau ist zugeordnet, passt aber nicht zum Plan.
    Unpassend(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Teil {
    /// Schlüssel wie in der Bauteilbibliothek, etwa `W-3` oder `F-18`.
    pub key: String,
    pub art: Art,
    pub nach: Nach,
    /// Dauerhafte Kennung des Bauteils für die Herkunft.
    pub objekt: String,
    pub flaeche: f64,
    /// Prüfsumme der Geometrie.
    pub geometrie: String,
    pub aufbau: Option<Aufbau>,
}
impl Teil {
    pub fn name(&self) -> String {
        match self.key.split_once('-').map(|(_, n)| n.parse::<u32>()) {
            Some(Ok(n)) => format!("{} {n}", self.art.name()),
            _ => self.art.name().into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zone {
    /// Raumschlüssel aus dem Raumbuch.
    pub key: String,
    pub ix: usize,
    pub name: String,
    pub flaeche: f64,
    pub hoehe: f64,
    pub volumen: f64,
    pub mitte: Pt,
    pub kontur: Vec<Pt>,
    pub teile: Vec<Teil>,
    /// Gründe, warum Hülle oder Volumen dieses Raums nicht feststehen.
    pub unklar: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Raumhuelle {
    pub kennung: String,
    pub index: String,
    pub zonen: Vec<Zone>,
}

fn kurzhash(data: &impl Serialize) -> String {
    hash(data)[..16].to_string()
}
fn kuerzen(t: &str) -> String {
    let t: String = t.trim().chars().take(90).collect();
    if t.is_empty() {
        "ohne Angabe".into()
    } else {
        t
    }
}

impl Raumhuelle {
    pub fn lesen(doc: &Doc, book: &Book) -> Self {
        let m = Model::from_plan(doc, book);
        let inv = m.inventory();
        let mut out = Self {
            kennung: book.meta.uid.clone(),
            index: book.meta.revision.clone(),
            zonen: m
                .zones
                .iter()
                .map(|z| Zone {
                    key: z.id.clone(),
                    ix: z.floor,
                    name: z.name.clone(),
                    flaeche: z.area,
                    hoehe: z.height,
                    volumen: z.volume,
                    mitte: z.center,
                    kontur: z.contour.clone(),
                    teile: vec![],
                    unklar: vec![],
                })
                .collect(),
        };
        let mut sammler: Vec<Sammler> = m.zones.iter().map(|_| Sammler::default()).collect();
        for f in &m.faces {
            let nach = f.to.map_or(Nach::Aussen, Nach::Zone);
            let aussen = f.to.is_none();
            let key = wall(f.wall, aussen);
            let art = if aussen {
                Art::Aussenwand
            } else {
                Art::Innenwand
            };
            let geo = kurzhash(&(f.a, f.b, f.gross, f.opaque));
            sammler[f.from].dazu(&key, art, nach, &f.token, f.opaque, geo, || {
                aufbau(
                    &m,
                    book,
                    &inv,
                    &key,
                    (!aussen).then_some((f.wall, f.thickness)),
                )
            });
            for o in &f.openings {
                let glas = o.kind == crate::kern::Kind::Window;
                let (key, art) = if glas {
                    (window(o.id), Art::Fenster)
                } else {
                    (door(o.id), Art::Tuer)
                };
                let geo = kurzhash(&(o.a, o.b, o.sill, o.height));
                sammler[f.from].dazu(&key, art, nach, &o.token, o.area, geo, || {
                    aufbau(&m, book, &inv, &key, None)
                });
            }
        }
        for d in m.horizontal.iter().filter(|d| !d.junction) {
            let z = &m.zones[d.from];
            let anderer = d.to.map(|i| m.zones[i].id.as_str());
            let key = deck(&z.id, anderer, d.top);
            let (art, nach) = match (d.to, d.top) {
                (Some(i), true) => (Art::DeckeOben, Nach::Zone(i)),
                (Some(i), false) => (Art::DeckeUnten, Nach::Zone(i)),
                (None, true) => (Art::Dach, Nach::Aussen),
                (None, false) if z.floor == 0 => (Art::Boden, Nach::Erdreich),
                (None, false) => (Art::Boden, Nach::Aussen),
            };
            let objekt = format!("{}/{}", art.name(), kurzhash(&key));
            let geo = kurzhash(&d.area);
            sammler[d.from].dazu(&key, art, nach, &objekt, d.area, geo, || {
                aufbau(&m, book, &inv, &key, None)
            });
        }
        for (z, s) in out.zonen.iter_mut().zip(sammler) {
            z.teile = s.teile();
        }
        out.luecken(&m, book);
        out
    }

    pub fn zone(&self, key: &str) -> Option<&Zone> {
        self.zonen.iter().find(|z| z.key == key)
    }
    /// Alle Teile mit diesem Schlüssel. Innenbauteile kommen zweimal vor.
    pub fn teile<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Teil> + 'a {
        self.zonen
            .iter()
            .flat_map(|z| &z.teile)
            .filter(move |t| t.key == key)
    }

    /// Eine offene Stelle kann einen Raum verstecken. Seine Nachbarn hätten
    /// dann scheinbar eine Außenfläche. Deshalb betrifft sie alle Räume dieser
    /// Ebene und der Ebenen direkt darüber und darunter.
    fn luecken(&mut self, m: &Model, book: &Book) {
        for g in &m.gaps {
            // Meldungen zum ganzen Modell tragen keinen Ort.
            let ueberall = g.position == Pt::default();
            let wand = g.wall.map_or(String::new(), |w| format!(" (Wand {w})"));
            let text = format!("{}{wand} · {}", book.level_name(g.floor), g.reason);
            for z in &mut self.zonen {
                if (ueberall || z.ix.abs_diff(g.floor) <= 1) && !z.unklar.contains(&text) {
                    z.unklar.push(text.clone());
                }
            }
        }
        let t = &book.teilebenen;
        for z in &mut self.zonen {
            let offen = t.abzug(z.ix, &z.kontur) + t.abzug(z.ix + 1, &z.kontur);
            if offen > KLEIN {
                z.unklar.push(
                    "Luftraum oder Rücksprung. Volumen und Deckenflächen bildet die Analyse dafür nicht ab."
                        .into(),
                );
            }
            let geteilt = t
                .teile
                .values()
                .any(|t| t.ebene == z.ix && schnittflaeche(&z.kontur, &t.kontur) > KLEIN);
            if geteilt {
                z.unklar.push(
                    "Teilgeschoss im Raum. Höhe und Volumen bildet die Analyse dafür nicht ab."
                        .into(),
                );
            }
        }
    }
}

/// Fasst Wandabschnitte und Deckenstücke mit gleichem Schlüssel und gleicher
/// Gegenseite zusammen.
#[derive(Default)]
struct Sammler(BTreeMap<(Art, String, Nach), (Teil, Vec<String>)>);
impl Sammler {
    #[allow(clippy::too_many_arguments)]
    fn dazu(
        &mut self,
        key: &str,
        art: Art,
        nach: Nach,
        objekt: &str,
        flaeche: f64,
        geo: String,
        aufbau: impl FnOnce() -> Option<Aufbau>,
    ) {
        if flaeche <= KLEIN {
            return;
        }
        let e = self
            .0
            .entry((art, key.to_owned(), nach))
            .or_insert_with(|| {
                let teil = Teil {
                    key: key.to_owned(),
                    art,
                    nach,
                    objekt: if objekt.trim().is_empty() {
                        key.to_owned()
                    } else {
                        objekt.to_owned()
                    },
                    flaeche: 0.,
                    geometrie: String::new(),
                    aufbau: aufbau(),
                };
                (teil, vec![])
            });
        e.0.flaeche += flaeche;
        e.1.push(geo);
    }
    fn teile(self) -> Vec<Teil> {
        self.0
            .into_values()
            .map(|(mut t, geo)| {
                t.geometrie = kurzhash(&geo);
                t
            })
            .collect()
    }
}

/// Wärmeschutz eines Bauteils. `innenwand` nennt Wand und Dicke im Plan.
fn aufbau(
    m: &Model,
    book: &Book,
    inv: &Inventory,
    key: &str,
    innenwand: Option<(u32, f64)>,
) -> Option<Aufbau> {
    if let Some(s) = m.parts.get(key) {
        let u = inv
            .0
            .get(key)
            .ok_or_else(|| format!("{key} · Bauteil fehlt im Zonenmodell."))
            .and_then(|slot| s.u(slot));
        return Some(match u {
            Ok(wert) => Aufbau::U {
                wert,
                kennung: kuerzen(&s.part.id),
                version: format!("{} · {}", s.part.revision, kurzhash(s)),
                quelle: kuerzen(&s.part.source),
            },
            Err(e) => Aufbau::Unpassend(e),
        });
    }
    let (id, dicke) = innenwand?;
    let s = book.walls.get(&id).filter(|s| s.partition())?;
    let (kern, putz) = (s.layer_material(2)?, s.layer_material(3)?);
    let soll = f64::from(s.total());
    if (soll - dicke * 1000.).abs() >= 0.1 {
        return Some(Aufbau::Unpassend(format!(
            "Wand {id} · Plan {:.1} mm, Wandaufbau {soll:.1} mm",
            dicke * 1000.
        )));
    }
    let mm = |v: f32| f64::from(v) / 1000.;
    Some(Aufbau::Schichten {
        r: mm(s.inside) / putz.lambda + mm(s.core) / kern.lambda + mm(s.outside) / putz.lambda,
        kennung: kuerzen(&format!("{} mit {}", kern.name, putz.name)),
        version: kurzhash(&(kern, putz, s.inside, s.core, s.outside)),
        quelle: kuerzen(&format!("{} · {}", kern.source, putz.source)),
    })
}
