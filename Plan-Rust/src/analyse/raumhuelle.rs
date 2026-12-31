//! HEI-01 · Hüllflächen je Raum für andere Fachrechnungen.
//!
//! Liest das Zonenmodell der Analyse und fasst je Raum alle Flächen gleicher
//! Zuordnung zusammen. Eine Fläche zwischen zwei Räumen steht an beiden Räumen
//! mit demselben Schlüssel und derselben Größe. Flächen, Schlüssel und U-Werte
//! stammen unverändert aus Analyse, Bauteilbibliothek und Wandaufbau. Offene
//! Stellen im Zonenmodell werden mitgegeben und hier nicht überbrückt.
//!
//! Was auf der anderen Seite liegt, sagt das Zonenmodell nur für Nachbarräume.
//! Unter einem geneigten Dach und an den Wänden eines Untergeschosses steht
//! deshalb eine eigene Gegenseite, deren Temperatur einzugeben ist.
//!
//! Die Randbedingungen der Analyse gelten auch hier: Ein als gedämmt gewähltes
//! Dach bildet die Hülle, erdberührte Wände liegen nicht an Außenluft.
use super::huelle::Model;
use super::*;
use crate::baukoerper::Kind as Koerper;
use crate::library::components::{deck, door, wall, window, Inventory};
use crate::mengen::room_cut;
use crate::teilgeschoss::schnittflaeche;
use std::collections::BTreeMap;

mod shedglas; // BIM-36
pub(crate) use shedglas::Glas;
mod zonenbasis; // ENE-01, KUE-01
pub(crate) use zonenbasis::Zonenbasis;
mod lage; // ENE-02, ENE-03
pub(crate) use lage::{planwinkel, Lage, Unklar};

const KLEIN: f64 = 1e-6;
/// Bis zu dieser Neigung in Grad gilt ein Dach als flach, wie in
/// `baukoerper::dach`.
const FLACH_BIS: f64 = 5.;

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
    // BIM-38
    /// Verglastes Dach eines Wintergartens.
    Glasdach,
    /// Dreiecke zwischen Seitenwand und Glasdach.
    Giebel,
    /// Lichtband oder Glasdach in der Dachfläche.
    Lichtband,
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
            Self::Glasdach => "Glasdach",
            Self::Giebel => "Giebelverglasung",
            Self::Lichtband => "Verglasung im Dach",
        }
    }
}

/// Was auf der anderen Seite der Fläche liegt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Nach {
    Aussen,
    /// Boden ohne Geschoss darunter, im Erdgeschoss oder tiefer. Ob dort
    /// wirklich Erdreich liegt, weiß das Modell nicht.
    Erdreich,
    /// Außenwand unterhalb des Erdgeschosses oder in der Analyse als
    /// erdberührt gewählt. Je nach Gelände liegt dort Erdreich oder Außenluft
    /// an.
    Untergeschoss,
    /// Oberste Decke unter einem geneigten Dach, das nicht selbst die Hülle ist.
    Dachraum,
    /// BIM-40: Haustrennwand vor dem beheizten Bereich eines Nachbarhauses.
    /// Dessen Temperatur ist einzugeben, Außenluft liegt dort nicht an.
    Nachbarhaus,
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
    /// BIM-36: Lage und Kennwerte einer Glasfläche im Sheddach.
    pub glas: Option<Glas>,
}
impl Teil {
    pub fn name(&self) -> String {
        if let Some(g) = &self.glas {
            return g.name.clone();
        }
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
    /// Was die Flächen dieses Raums nicht enthalten.
    pub hinweise: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Raumhuelle {
    pub kennung: String,
    pub index: String,
    pub zonen: Vec<Zone>,
}

/// LIVE-03: Raumhülle für den Überschlag mit allem, was zum Ergänzen fehlender
/// Aufbauten nötig ist.
pub(crate) struct Ueberschlag {
    pub huelle: Raumhuelle,
    pub inventar: Inventory,
    /// Name ohne Geschoss und Nutzung je Raumschlüssel.
    pub raeume: BTreeMap<String, (String, String)>,
    /// Im Projekt zugeordnete Aufbauten.
    pub aufbauten: BTreeMap<String, crate::library::components::Spec>,
    /// Außennormale je Bauteil in Grad, ab Planoben rechtsherum.
    pub richtung: BTreeMap<String, f64>,
    /// In der Analyse als unbeheizt gewählte Räume.
    pub unbeheizt: Vec<String>,
    /// U-Werte der Analyse für Fenster, Tür, Boden und Dach, nur mit Quelle
    /// und Version.
    pub huellwerte: Option<([f64; 4], String, String)>,
    /// Offene Stellen, über die nur der Überschlag hinwegsieht.
    pub vorlaeufig: Vec<String>,
    /// ENE-03: Anschlusslinien und was zum Einordnen nötig ist.
    pub lage: Lage,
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
        Self::aus(&Model::from_plan(doc, book), (doc, book), &mut None)
    }
    /// LIVE-03: Lesart für den Überschlag beim Zeichnen. Offene Stellen, die
    /// dabei ständig vorkommen, sperren keinen Raum, sondern stehen einzeln in
    /// `vorlaeufig`. Für Nachweis und Fachfenster gilt nur [`Self::lesen`].
    pub fn ueberschlag(doc: &Doc, book: &Book) -> Ueberschlag {
        let m = Model::from_plan(doc, book);
        let mut vorlaeufig = Some(vec![]);
        let huelle = Self::aus(&m, (doc, book), &mut vorlaeufig);
        let mut richtung = BTreeMap::new();
        for f in m.faces.iter().filter(|f| f.to.is_none()) {
            richtung.insert(wall(f.wall, true), f.plan_angle_deg);
            for o in &f.openings {
                let glas = o.kind == crate::kern::Kind::Window;
                let key = if glas { window(o.id) } else { door(o.id) };
                richtung.insert(key, f.plan_angle_deg);
            }
        }
        let inventar = m.inventory();
        let aufbauten = (inventar.0.keys())
            .filter_map(|k| Some((k.clone(), m.parts.get(k)?.clone())))
            .collect();
        let raeume = (m.zones.iter())
            .map(|z| {
                let ebene = format!("{} · ", book.level_name(z.floor));
                let name = z.name.strip_prefix(&ebene).unwrap_or(&z.name);
                (z.id.clone(), (name.to_owned(), z.usage.clone()))
            })
            .collect();
        Ueberschlag {
            huelle,
            inventar,
            raeume,
            aufbauten,
            richtung,
            unbeheizt: m.shell.boundary.unheated.iter().cloned().collect(),
            huellwerte: book.analysis.values::<8>(0).ok().map(|v| {
                let g = &book.analysis.groups[0];
                ([v[4], v[5], v[6], v[7]], kuerzen(&g.source), kuerzen(&g.version))
            }),
            vorlaeufig: vorlaeufig.unwrap_or_default(),
            lage: Lage::lesen(&m, doc, book), // ENE-03
        }
    }
    /// `vorlaeufig` sammelt im Überschlag, was sonst den Raum sperrt.
    fn aus(m: &Model, (doc, book): (&Doc, &Book), vorlaeufig: &mut Option<Vec<String>>) -> Self {
        let inv = m.inventory();
        let erdgeschoss = book.house.as_ref().map_or(0, |h| h.datum.ground);
        let rand = &m.shell.boundary;
        let oben = m.shell.levels.len().saturating_sub(1);
        // Passt das gewählte Dach nicht, meldet das Zonenmodell eine Lücke.
        let unter_dachhuelle = |ix: usize| rand.insulated_roof.is_some() && ix == oben;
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
                    // Analyse, Bauphysik und Luftwechsel beziehen sich je
                    // Raum auf dasselbe Volumen, auch über Treppenöffnungen.
                    volumen: z.volume,
                    mitte: z.center,
                    kontur: z.contour.clone(),
                    teile: vec![],
                    unklar: vec![],
                    hinweise: vec![],
                })
                .collect(),
        };
        let nachbarn = crate::hausgruppe::fuge::warme_nachbarn(doc, book); // BIM-40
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
            // BIM-40: Der Teil vor einem beheizten Nachbarhaus steht für sich.
            let z = m.zones[f.from].z;
            let hoch = [z, z + f.gross / f.a.dist(f.b).max(KLEIN)];
            let nachbar = if aussen && !nachbarn.is_empty() {
                crate::hausgruppe::fuge::an_nachbar(&nachbarn, f.a, f.b, f.outward, f.thickness, hoch).min(f.opaque)
            } else {
                0.
            };
            let frei = f.opaque - nachbar;
            let geo = if nachbar > KLEIN {
                kurzhash(&(f.a, f.b, f.gross, f.opaque, nachbar))
            } else {
                kurzhash(&(f.a, f.b, f.gross, f.opaque))
            };
            // Fenster und Türen eines Untergeschosses liegen an Außenluft.
            let unten = m.zones[f.from].floor < erdgeschoss || rand.buried.contains(&f.wall);
            let wandseite = if aussen && unten {
                Nach::Untergeschoss
            } else {
                nach
            };
            for (seite, q) in [(Nach::Nachbarhaus, nachbar), (wandseite, frei)] {
                // Eine Wand ganz vor dem Nachbarn hat keinen Teil außen.
                if q <= KLEIN && (seite == Nach::Nachbarhaus || nachbar > KLEIN) {
                    continue;
                }
                sammler[f.from].dazu(&key, art, seite, &f.token, q, geo.clone(), || {
                    aufbau(
                        m,
                        book,
                        &inv,
                        &key,
                        (!aussen).then_some((f.wall, f.thickness)),
                    )
                });
            }
            for o in &f.openings {
                let glas = o.kind == crate::kern::Kind::Window;
                let (key, art) = if glas {
                    (window(o.id), Art::Fenster)
                } else {
                    (door(o.id), Art::Tuer)
                };
                let geo = kurzhash(&(o.a, o.b, o.sill, o.height));
                sammler[f.from].dazu(&key, art, nach, &o.token, o.area, geo, || {
                    aufbau(m, book, &inv, &key, None)
                });
            }
        }
        // BIM-38: Glasflächen im Dach mit ihrem Anteil an der Dachebene.
        let lichter: Vec<_> = crate::dacheinbau::auswerten(book)
            .into_iter()
            .filter(|s| s.gueltig() && s.einbau.art.verglast())
            .collect();
        let dachraum: Vec<bool> = (m.zones.iter())
            .map(|z| !unter_dachhuelle(z.floor) && geneigtes_dach(book, z))
            .collect();
        for d in m.horizontal.iter().filter(|d| !d.junction) {
            let z = &m.zones[d.from];
            let anderer = d.to.map(|i| m.zones[i].id.as_str());
            let key = deck(&z.id, anderer, d.top);
            let (art, nach) = match (d.to, d.top) {
                (Some(i), true) => (Art::DeckeOben, Nach::Zone(i)),
                (Some(i), false) => (Art::DeckeUnten, Nach::Zone(i)),
                (None, true) if dachraum[d.from] => (Art::Dach, Nach::Dachraum),
                (None, true) => (Art::Dach, Nach::Aussen),
                // Bei einem Teilkeller liegt auch das Erdgeschoss auf dem Boden.
                (None, false) if z.floor <= erdgeschoss => (Art::Boden, Nach::Erdreich),
                (None, false) => (Art::Boden, Nach::Aussen),
            };
            let mut flaeche = d.area;
            if let Some(form) = m.vorbau.get(&d.from).filter(|_| d.top && d.to.is_none()) {
                for (art, a) in [(Art::Glasdach, d.area - form.giebel), (Art::Giebel, form.giebel)] {
                    let objekt = format!("{}/{}", art.name(), kurzhash(&key));
                    sammler[d.from].dazu(&key, art, Nach::Aussen, &objekt, a, kurzhash(&a), || {
                        aufbau(m, book, &inv, &key, None).or_else(|| produktwert(form.produkt.as_ref()))
                    });
                }
                continue;
            }
            if nach == Nach::Aussen && d.top {
                for s in lichter.iter().filter(|s| s.ebene == Some(z.floor)) {
                    let grund = crate::platte::flaeche(&s.umriss).max(KLEIN);
                    let a = schnittflaeche(&z.contour, &s.umriss) * s.flaeche / grund;
                    let a = a.min(flaeche);
                    flaeche -= a;
                    let key = format!("R-{}", s.einbau.id);
                    let geo = kurzhash(&(&s.umriss, a));
                    sammler[d.from].dazu(&key, Art::Lichtband, nach, &s.einbau.id, a, geo, || {
                        aufbau(m, book, &inv, &key, None).or_else(|| produktwert(s.einbau.produkt.as_ref()))
                    });
                }
            }
            let objekt = format!("{}/{}", art.name(), kurzhash(&key));
            let geo = kurzhash(&flaeche);
            sammler[d.from].dazu(&key, art, nach, &objekt, flaeche, geo, || {
                aufbau(m, book, &inv, &key, None)
            });
        }
        let mut shedglas = shedglas::lesen(m, book).into_iter(); // BIM-36
        for (z, s) in out.zonen.iter_mut().zip(sammler) {
            z.teile = s.teile();
            shedglas::eintragen(z, shedglas.next());
        }
        out.luecken(m, book, vorlaeufig);
        out.grenzen(m, book);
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
    fn luecken(&mut self, m: &Model, book: &Book, vorlaeufig: &mut Option<Vec<String>>) {
        for g in &m.gaps {
            // Meldungen zum ganzen Modell tragen keinen Ort.
            let ueberall = g.position == Pt::default();
            let wand = g.wall.map_or(String::new(), |w| format!(" (Wand {w})"));
            let text = format!("{}{wand} · {}", book.level_name(g.floor), g.reason);
            if let Some(v) = vorlaeufig.as_mut().filter(|_| g.vorlaeufig()) {
                let text = if g.reason == super::huelle::INNENFLAECHE {
                    format!("{text} Gerechnet ist die Fläche bis zu den Wandachsen.")
                } else {
                    text
                };
                if !v.contains(&text) {
                    v.push(text);
                }
                continue;
            }
            for z in &mut self.zonen {
                if (ueberall || z.ix.abs_diff(g.floor) <= 1) && !z.unklar.contains(&text) {
                    z.unklar.push(text.clone());
                }
            }
        }
        for f in &m.faces {
            let form = book.volumes.forms.0.get(&f.wall).is_some_and(|p| {
                p.bow != 0.
                    || p.lean != 0.
                    || p.end_depth.is_some()
                    || p.end_height.is_some()
                    || p.head.is_some()
            });
            let text = format!(
                "Wand {} ist gebogen, geneigt oder nicht überall gleich dick und hoch. Diese Form bildet die Analyse nicht ab.",
                f.wall
            );
            let ziel = match vorlaeufig {
                Some(v) => v,
                None => &mut self.zonen[f.from].unklar,
            };
            if form && !ziel.contains(&text) {
                ziel.push(text);
            }
        }
        let t = &book.teilebenen;
        for (i, z) in self.zonen.iter_mut().enumerate() {
            for b in t.bereiche.values().filter(|b| b.offen_auf(z.ix) || b.offen_auf(z.ix + 1)) {
                if schnittflaeche(&b.kontur, &z.kontur) <= KLEIN {
                    continue;
                }
                if let Some(a) = m.schaechte.iter().find(|a| a.raum == i && a.bereich == b.id) {
                    z.hinweise.push(format!(
                        "{} · {:.4} m² je Deckenöffnung. Bezugsfläche wie im Raumbuch, ohne automatischen Luftaustausch. Grube und Überfahrt außerhalb der lichten Höhe sind nicht bilanziert.",
                        b.oeffnung(), a.flaeche
                    ));
                } else {
                    z.unklar.push(match b.art {
                        crate::teilgeschoss::Art::Schacht => format!("{} · Zuordnung der Schachtöffnung in beiden Geschossen prüfen.", b.oeffnung()),
                        crate::teilgeschoss::Art::Rampe => format!("{} · Die Analyse bildet die Rampenöffnung nicht ab.", b.oeffnung()),
                        _ => "Luftraum oder Rücksprung. Volumen und Deckenflächen bildet die Analyse dafür nicht ab.".into(),
                    });
                }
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

impl Raumhuelle {
    /// Nennt, was die Flächen eines Raums nicht enthalten. Das Ergebnis bleibt
    /// nutzbar, die Lücke ist aber sichtbar.
    fn grenzen(&mut self, m: &Model, book: &Book) {
        let loecher = |i: usize| book.house.as_ref().map_or(vec![], |h| h.loecher(i));
        for (i, z) in self.zonen.iter_mut().enumerate() {
            let verdeckt: f64 = m
                .horizontal
                .iter()
                .filter(|d| d.junction && d.from == i)
                .map(|d| d.area)
                .sum();
            // Halbe letzte angezeigte Stelle.
            if verdeckt >= 0.005 {
                let menge = format!("{verdeckt:.2}").replace('.', ",");
                z.hinweise.push(format!(
                    "{menge} m² Decke oder Boden liegen an Wänden der Nachbarebene und fehlen in der Hülle."
                ));
            }
            let treppe = [z.ix, z.ix + 1]
                .into_iter()
                .flat_map(loecher)
                .any(|l| room_cut(&z.kontur, l) > KLEIN);
            if treppe {
                z.hinweise.push(
                    "Offene Treppe zum Nachbargeschoss. Der Luftaustausch darüber ist nicht angesetzt."
                        .into(),
                );
            }
            let rand = &m.shell.boundary;
            if rand.insulated_roof.is_some() && z.ix + 1 == m.shell.levels.len() {
                z.hinweise.push(
                    "Das gedämmte Dach aus der Analyse ist die Hülle. Dachfläche, Wände und Volumen reichen bis zur Schräge."
                        .into(),
                );
            }
            if rand.unheated.contains(&z.key) {
                z.hinweise
                    .push("In der Analyse gilt dieser Raum als unbeheizt.".into());
            }
            let auf_boden = z.teile.iter().any(|t| t.nach == Nach::Erdreich);
            let keller =
                book.volumes.bodies.iter().any(|v| {
                    v.kind == Koerper::Basement && schnittflaeche(&z.kontur, &v.ring) > KLEIN
                });
            if auf_boden && keller {
                z.hinweise.push(
                    "Unter dem Raum liegt ein Untergeschoss als Baukörper ohne Räume. Die Temperatur unter dem Boden muss dazu passen."
                        .into(),
                );
            }
        }
    }
}

/// Liegt über dem Raum ein geneigtes Dach? Die Dächer höherer Geschosse ragen
/// mit ihrem Überstand auch über niedrigere Räume. Sie setzen aber erst über
/// dem nächsten Geschoss an und zählen hier nicht.
fn geneigtes_dach(book: &Book, z: &super::huelle::Zone) -> bool {
    let decke = z.z + z.height;
    let grenze = book
        .house
        .as_ref()
        .and_then(|h| {
            let oben = h.levels.get(z.floor + 1)?;
            Some(h.z(z.floor + 1) + oben.clear / 2.)
        })
        .unwrap_or(f64::INFINITY);
    book.volumes.bodies.iter().any(|v| {
        let traufe = v.z(book);
        v.kind == Koerper::Roof
            && v.pitch > FLACH_BIS
            && traufe < grenze
            && traufe + v.summit() > decke
            && schnittflaeche(&z.contour, &v.ring) > KLEIN
    })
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
                    glas: None,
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

/// BIM-38: U-Wert aus den belegten Produktdaten einer Verglasung.
fn produktwert(p: Option<&crate::dacheinbau::Produkt>) -> Option<Aufbau> {
    let p = p?;
    Some(Aufbau::U {
        wert: p.u_wert?,
        kennung: kuerzen(&format!("{} {}", p.hersteller.trim(), p.bezeichnung.trim())),
        version: kurzhash(p),
        quelle: kuerzen(&p.beleg.text()),
    })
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
