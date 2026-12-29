//! Räumliches Modell für OBJ und glTF.
//!
//! Die Körper kommen aus dem geprüften IFC4-Export und seiner Auswertung.
//! So stehen in allen drei Formaten dieselben Bauteile mit derselben Kennung,
//! und es gibt keinen zweiten Weg vom Projekt zum Körper.
use super::{abgebrochen, R};
use crate::{detail::Book, ifc_check, ifc_modell, kern::Doc};
use ifc_lite_core::{parse_entity, EntityScanner, Token};
use std::{
    collections::{BTreeMap, HashMap},
    sync::atomic::AtomicBool,
};

pub(super) type V = [f64; 3];

pub(super) struct Teil {
    /// GlobalId wie im IFC.
    pub kennung: String,
    /// IFC-Klasse in Großbuchstaben, zum Beispiel `IFCWALL`.
    pub klasse: String,
    pub name: String,
    /// Stelle in [`Modell::geschosse`]. `None` für Bauteile am Grundstück.
    pub geschoss: Option<usize>,
    /// Dreiecke in Metern, X rechts, Y im Plan nach oben, Z in die Höhe. Von
    /// außen gesehen laufen die Ecken gegen den Uhrzeigersinn.
    pub tri: Vec<[V; 3]>,
}
pub(super) struct Modell {
    pub geschosse: Vec<String>,
    pub teile: Vec<Teil>,
    /// Bauteile ohne lesbaren Körper.
    pub hinweise: Vec<String>,
}

pub(super) fn bauen(doc: &Doc, book: &Book, stop: &AtomicBool) -> R<Modell> {
    let (ifc, _) = ifc_check::checked(doc, book, &book.meta)?;
    abgebrochen(stop)?;
    let bau = Gliederung::lesen(&ifc)?;
    let (netze, hinweise) = ifc_modell::netze(ifc.into_bytes(), stop)?;
    let teile: Vec<Teil> = netze
        .into_iter()
        // Räume sind Luft und würden jedes Haus füllen.
        .filter(|n| n.klasse != "IFCSPACE")
        .map(|n| Teil {
            geschoss: bau.geschoss(n.step),
            kennung: n.kennung,
            klasse: n.klasse,
            name: super::klar(&n.name),
            tri: aussen(n.tri),
        })
        .collect();
    if teile.is_empty() {
        return Err("Es gibt noch kein Bauteil mit einem Körper.".into());
    }
    Ok(Modell { geschosse: bau.geschosse.into_iter().map(|(_, n)| super::klar(&n)).collect(), teile, hinweise })
}

/// Sechsfaches Volumen mit Vorzeichen, bezogen auf eine Ecke des Körpers.
fn volumen6(tri: &[[V; 3]]) -> f64 {
    let o = tri.first().map_or([0.; 3], |t| t[0]);
    tri.iter()
        .map(|t| {
            let [a, b, c] = t.map(|p| [p[0] - o[0], p[1] - o[1], p[2] - o[2]]);
            a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum()
}
fn aussen(mut tri: Vec<[V; 3]>) -> Vec<[V; 3]> {
    if volumen6(&tri) < 0. {
        for t in &mut tri {
            t.swap(1, 2);
        }
    }
    tri
}

/// Geschosse der Datei und der Weg jedes Bauteils dorthin.
struct Gliederung {
    /// Schrittnummer und Name in der Reihenfolge der Datei.
    geschosse: Vec<(u32, String)>,
    eltern: HashMap<u32, u32>,
}
impl Gliederung {
    fn lesen(ifc: &str) -> R<Self> {
        let daten = ifc.as_bytes();
        let mut geschosse = BTreeMap::new();
        let mut eltern = HashMap::new();
        let mut leser = EntityScanner::new(daten);
        while let Some((id, art, a, b)) = leser.next_entity() {
            // Stelle des Ganzen und Stelle der Teile.
            let bezug = match art.to_ascii_uppercase().as_str() {
                "IFCBUILDINGSTOREY" => None,
                "IFCRELCONTAINEDINSPATIALSTRUCTURE" => Some((5, 4)),
                "IFCRELAGGREGATES" => Some((4, 5)),
                _ => continue,
            };
            let (_, _, t) = parse_entity(&daten[a..b]).map_err(|_| format!("STEP-Eintrag #{id} ist unlesbar."))?;
            match bezug {
                None => {
                    geschosse.insert(id, wort(t.get(2)));
                }
                Some((ganzes, teile)) => {
                    if let (Some(Token::EntityRef(g)), Some(Token::List(v))) = (t.get(ganzes), t.get(teile)) {
                        eltern.extend(v.iter().filter_map(|t| match t {
                            Token::EntityRef(n) => Some((*n, *g)),
                            _ => None,
                        }));
                    }
                }
            }
        }
        Ok(Self { geschosse: geschosse.into_iter().collect(), eltern })
    }
    fn geschoss(&self, step: u32) -> Option<usize> {
        let mut n = step;
        for _ in 0..32 {
            n = *self.eltern.get(&n)?;
            if let Some(i) = self.geschosse.iter().position(|(g, _)| *g == n) {
                return Some(i);
            }
        }
        None
    }
}
fn wort(t: Option<&Token>) -> String {
    match t {
        Some(Token::String(roh)) => {
            ifc_lite_core::decode_ifc_string(&String::from_utf8_lossy(roh).replace("''", "'")).into_owned()
        }
        _ => String::new(),
    }
}

/// Eckpunkte ohne Wiederholung, auf 0,01 mm gerundet, und Dreiecke darauf.
pub(super) fn ecken(tri: &[[V; 3]]) -> (Vec<V>, Vec<[u32; 3]>) {
    let mut stelle: HashMap<[i64; 3], u32> = HashMap::new();
    let mut punkte: Vec<V> = Vec::new();
    let mut flaechen = Vec::with_capacity(tri.len());
    for t in tri {
        let f = t.map(|p| {
            let k = p.map(|v| (v * 1e5).round() as i64);
            *stelle.entry(k).or_insert_with(|| {
                punkte.push(k.map(|v| v as f64 / 1e5));
                punkte.len() as u32 - 1
            })
        });
        if f[0] != f[1] && f[1] != f[2] && f[0] != f[2] {
            flaechen.push(f);
        }
    }
    (punkte, flaechen)
}
