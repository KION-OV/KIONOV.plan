//! Material, Klassifikation und Zugehörigkeit zu einem größeren Ganzen.
//!
//! Ketten und Mengen aus fremden Dateien sind begrenzt. Was darüber hinausgeht
//! oder auf fehlende Einträge verweist, gilt als nicht vollständig lesbar.
use super::{text, verweis, verweise, Modell, Objekt, MAX_ZUORDNUNGEN};
use ifc_lite_core::{attribute_names_for_schema, Token};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::atomic::{AtomicBool, Ordering},
};

const MAX_KETTE: usize = 2000;
const MAX_STUFEN: usize = 64;

/// Die Beziehungen, die IDS 1.0 für `partOf` vorsieht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ids) enum Weg {
    Zusammensetzung,
    Gruppe,
    Ort,
    Verschachtelung,
    /// Öffnung im Bauteil und Füllung der Öffnung gelten in IDS als ein Weg.
    Oeffnung,
}
impl Weg {
    pub(in crate::ids) fn lesen(s: &str) -> Option<Self> {
        Some(match s {
            "IFCRELAGGREGATES" => Self::Zusammensetzung,
            "IFCRELASSIGNSTOGROUP" => Self::Gruppe,
            "IFCRELCONTAINEDINSPATIALSTRUCTURE" => Self::Ort,
            "IFCRELNESTS" => Self::Verschachtelung,
            "IFCRELVOIDSELEMENT IFCRELFILLSELEMENT" => Self::Oeffnung,
            _ => return None,
        })
    }
    pub(in crate::ids) fn text(self) -> &'static str {
        match self {
            Self::Zusammensetzung => "Zusammensetzung",
            Self::Gruppe => "Gruppe",
            Self::Ort => "räumliche Zuordnung",
            Self::Verschachtelung => "Verschachtelung",
            Self::Oeffnung => "Öffnung",
        }
    }
}

/// Alle Namen und Kategorien eines zugeordneten Materials samt Schichten,
/// Profilen und Bestandteilen.
pub(in crate::ids) struct Material {
    pub texte: BTreeSet<String>,
    pub lesbar: bool,
}
/// Eine zugeordnete Klassifikation mit ihrem Code und allen Obergruppen.
pub(in crate::ids) struct Einordnung {
    /// `None`, wenn die Datei kein System oder keinen Namen dazu nennt.
    pub system: Option<String>,
    pub kennungen: Vec<String>,
    pub lesbar: bool,
}

/// Verweise eines einzelnen Objekts.
#[derive(Default)]
pub(super) struct Bezug {
    /// Übergeordnete Objekte. `None` steht für ein Ziel, das hier fehlt.
    ganze: Vec<(Weg, Option<usize>)>,
    stoffe: Vec<u32>,
    stellen: Vec<u32>,
}
#[derive(Clone, Copy)]
enum Art {
    Ganzes(Weg),
    Material,
    Klassifikation,
}
struct Zuordnung {
    art: Art,
    teile: Vec<u32>,
    an: Option<u32>,
}
struct Stoff {
    texte: Vec<String>,
    teile: Vec<u32>,
    lesbar: bool,
}
enum Eintrag {
    System(Option<String>),
    Code {
        kennung: Option<String>,
        ueber: Option<u32>,
    },
}
#[derive(Default)]
pub(super) struct Bezuege {
    stoffe: HashMap<u32, Stoff>,
    eintraege: HashMap<u32, Eintrag>,
    zuordnungen: Vec<Zuordnung>,
    materialien: HashMap<u32, Material>,
    einordnungen: HashMap<u32, Einordnung>,
}

/// Art der Beziehung, Stelle der Teile und Stelle des Ziels. Die Stellen sind
/// in IFC2X3, IFC4 und IFC4.3 gleich.
fn beziehung(klasse: &str) -> Option<(Art, usize, usize)> {
    Some(match klasse {
        "IFCRELAGGREGATES" => (Art::Ganzes(Weg::Zusammensetzung), 5, 4),
        "IFCRELNESTS" => (Art::Ganzes(Weg::Verschachtelung), 5, 4),
        "IFCRELVOIDSELEMENT" | "IFCRELFILLSELEMENT" => (Art::Ganzes(Weg::Oeffnung), 5, 4),
        "IFCRELCONTAINEDINSPATIALSTRUCTURE" => (Art::Ganzes(Weg::Ort), 4, 5),
        "IFCRELASSIGNSTOGROUP" | "IFCRELASSIGNSTOGROUPBYFACTOR" => (Art::Ganzes(Weg::Gruppe), 4, 6),
        "IFCRELASSOCIATESMATERIAL" => (Art::Material, 4, 5),
        "IFCRELASSOCIATESCLASSIFICATION" => (Art::Klassifikation, 4, 5),
        _ => return None,
    })
}
/// Klassen, die [`Bezuege::merken`] auswertet.
pub(super) fn gemeint(klasse: &str) -> bool {
    beziehung(klasse).is_some()
        || matches!(
            klasse,
            "IFCCLASSIFICATION"
                | "IFCCLASSIFICATIONREFERENCE"
                | "IFCMATERIAL"
                | "IFCMATERIALLIST"
                | "IFCMATERIALLAYER"
                | "IFCMATERIALLAYERWITHOFFSETS"
                | "IFCMATERIALLAYERSET"
                | "IFCMATERIALLAYERSETUSAGE"
                | "IFCMATERIALPROFILE"
                | "IFCMATERIALPROFILEWITHOFFSETS"
                | "IFCMATERIALPROFILESET"
                | "IFCMATERIALPROFILESETUSAGE"
                | "IFCMATERIALPROFILESETUSAGETAPERING"
                | "IFCMATERIALCONSTITUENT"
                | "IFCMATERIALCONSTITUENTSET"
        )
}
fn inhalt(t: Option<&Token>) -> Option<String> {
    Some(text(t)).filter(|s| !s.trim().is_empty())
}

impl Bezuege {
    pub(super) fn merken(&mut self, schema: &str, id: u32, klasse: &str, t: &[Token]) {
        if let Some((art, teile_an, ziel_an)) = beziehung(klasse) {
            let mut teile = Vec::new();
            verweise(t.get(teile_an), &mut teile);
            self.zuordnungen.push(Zuordnung {
                art,
                teile,
                an: verweis(t.get(ziel_an)),
            });
            return;
        }
        // Material und Klassifikation sind je Schema anders aufgebaut.
        let namen = attribute_names_for_schema(schema, klasse);
        let angabe = |name: &str| {
            let stelle = namen?.iter().position(|n| *n == name)?;
            t.get(stelle)
        };
        match klasse {
            "IFCCLASSIFICATION" => {
                let system = inhalt(angabe("Name"));
                self.eintraege.insert(id, Eintrag::System(system));
            }
            "IFCCLASSIFICATIONREFERENCE" => {
                // In IFC2X3 heißt der Code ItemReference.
                let kennung = angabe("Identification").or_else(|| angabe("ItemReference"));
                let code = Eintrag::Code {
                    kennung: inhalt(kennung),
                    ueber: verweis(angabe("ReferencedSource")),
                };
                self.eintraege.insert(id, code);
            }
            _ => {
                let mut texte = Vec::new();
                for n in ["Name", "Category", "LayerSetName"] {
                    texte.extend(inhalt(angabe(n)));
                }
                let mut teile = Vec::new();
                for n in [
                    "Material",
                    "Materials",
                    "MaterialLayers",
                    "ForLayerSet",
                    "MaterialProfiles",
                    "ForProfileSet",
                    "ForProfileEndSet",
                    "MaterialConstituents",
                ] {
                    verweise(angabe(n), &mut teile);
                }
                let stoff = Stoff {
                    texte,
                    teile,
                    // Eine Klasse aus einem anderen Schema hat hier keine Namen.
                    lesbar: namen.is_some(),
                };
                self.stoffe.insert(id, stoff);
            }
        }
    }
    /// Trägt die Beziehungen an den Objekten ein. `schritte` führt von der
    /// Nummer in der Datei zur Stelle in `objekte`.
    pub(super) fn abschliessen(
        &mut self,
        schritte: &HashMap<u32, usize>,
        objekte: &mut [Objekt],
        stop: &AtomicBool,
    ) -> Result<(), String> {
        let mut zahl = 0usize;
        for z in std::mem::take(&mut self.zuordnungen) {
            if stop.load(Ordering::Relaxed) {
                return Err("Abgebrochen.".into());
            }
            zahl = zahl.saturating_add(z.teile.len());
            if zahl > MAX_ZUORDNUNGEN {
                return Err(
                    "Die IFC-Datei enthält zu viele Beziehungen zwischen Bauteilen.".into(),
                );
            }
            let Some(an) = z.an else { continue };
            match z.art {
                Art::Material if !self.materialien.contains_key(&an) => {
                    let m = self.material(an);
                    self.materialien.insert(an, m);
                }
                Art::Klassifikation if !self.einordnungen.contains_key(&an) => {
                    let e = self.einordnung(an);
                    self.einordnungen.insert(an, e);
                }
                _ => {}
            }
            let ziel = schritte.get(&an).copied();
            for i in z.teile.iter().filter_map(|n| schritte.get(n)) {
                let bezug = &mut objekte[*i].bezug;
                match z.art {
                    Art::Ganzes(weg) => bezug.ganze.push((weg, ziel)),
                    Art::Material => bezug.stoffe.push(an),
                    Art::Klassifikation => bezug.stellen.push(an),
                }
            }
        }
        // Ab hier zählen nur noch die aufgelösten Angaben.
        self.stoffe = HashMap::new();
        self.eintraege = HashMap::new();
        Ok(())
    }
    fn material(&self, an: u32) -> Material {
        let mut m = Material {
            texte: BTreeSet::new(),
            lesbar: true,
        };
        let mut gesehen = HashSet::from([an]);
        let mut offen = vec![an];
        while let Some(n) = offen.pop() {
            let Some(stoff) = self.stoffe.get(&n) else {
                m.lesbar = false;
                continue;
            };
            m.lesbar &= stoff.lesbar;
            m.texte.extend(stoff.texte.iter().cloned());
            for teil in &stoff.teile {
                if gesehen.len() >= MAX_KETTE {
                    m.lesbar = false;
                    break;
                }
                if gesehen.insert(*teil) {
                    offen.push(*teil);
                }
            }
        }
        m
    }
    fn einordnung(&self, an: u32) -> Einordnung {
        let mut e = Einordnung {
            system: None,
            kennungen: Vec::new(),
            lesbar: true,
        };
        let mut n = an;
        for _ in 0..MAX_STUFEN {
            match self.eintraege.get(&n) {
                Some(Eintrag::System(name)) => {
                    e.system.clone_from(name);
                    return e;
                }
                Some(Eintrag::Code { kennung, ueber }) => {
                    e.kennungen.extend(kennung.clone());
                    match ueber {
                        Some(oben) => n = *oben,
                        None => return e,
                    }
                }
                None => break,
            }
        }
        // Kette im Kreis, zu lang oder mit einem Eintrag, der hier fehlt.
        e.lesbar = false;
        e
    }
}

impl Modell {
    /// Eigenes Material geht dem des Typs vor.
    pub(in crate::ids) fn material(&self, o: &Objekt) -> Vec<&Material> {
        let mut liste = &o.bezug.stoffe;
        if let (true, Some(typ)) = (liste.is_empty(), o.typ) {
            liste = &self.objekte[typ].bezug.stoffe;
        }
        liste
            .iter()
            .filter_map(|n| self.bezuege.materialien.get(n))
            .collect()
    }
    /// Eigene Klassifikationen ersetzen die des Typs nur im selben System.
    pub(in crate::ids) fn einordnungen(&self, o: &Objekt) -> Vec<&Einordnung> {
        let mut liste = self.eigene_einordnungen(o);
        let eigene = liste.len();
        if let Some(typ) = o.typ {
            for e in self.eigene_einordnungen(&self.objekte[typ]) {
                let ersetzt =
                    e.system.is_some() && liste[..eigene].iter().any(|x| x.system == e.system);
                if !ersetzt {
                    liste.push(e);
                }
            }
        }
        liste
    }
    fn eigene_einordnungen(&self, o: &Objekt) -> Vec<&Einordnung> {
        o.bezug
            .stellen
            .iter()
            .filter_map(|n| self.bezuege.einordnungen.get(n))
            .collect()
    }
    /// Alle übergeordneten Objekte, die nächsten zuerst. `false` heißt: Die
    /// Liste ist nicht vollständig.
    pub(in crate::ids) fn ganze<'a>(
        &'a self,
        o: &'a Objekt,
        weg: Option<Weg>,
    ) -> (Vec<(Weg, &'a Objekt)>, bool) {
        let mut funde = Vec::<(Weg, &'a Objekt)>::new();
        let mut vollstaendig = true;
        let mut gesehen = HashSet::new();
        let mut teil = o;
        let mut naechstes = 0;
        loop {
            for (w, ziel) in &teil.bezug.ganze {
                if weg.is_some_and(|x| x != *w) {
                    continue;
                }
                let Some(i) = ziel else {
                    vollstaendig = false;
                    continue;
                };
                if gesehen.len() >= MAX_KETTE {
                    return (funde, false);
                }
                let ganzes = &self.objekte[*i];
                // Ein Kreis in der Datei macht das Bauteil nicht zu seinem Teil.
                if gesehen.insert(*i) && !std::ptr::eq(ganzes, o) {
                    funde.push((*w, ganzes));
                }
            }
            let Some((_, weiter)) = funde.get(naechstes) else {
                return (funde, vollstaendig);
            };
            teil = *weiter;
            naechstes += 1;
        }
    }
}
