//! IFC-09 · Liest Georeferenz, Typbezüge, Zuordnungen und GlobalIds aus einer
//! STEP-Datei und stuft jede vorkommende Klasse nach der Abdeckungstabelle
//! ein. Nur lesend: das Modell bleibt unverändert.
use super::{
    tabelle::{zeile, Umfang},
    Schema,
};
use crate::ifc_check::lesebericht::{number, reference, references};
use ifc_lite_core::{
    declared_schema_bounded, entity_info_for_schema, is_subtype_of_for_schema, parse_entity,
    EntityScanner, Token,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod georeferenz;
pub use georeferenz::Kartenbezug;
#[cfg(test)]
pub use georeferenz::ERSATZ;
use georeferenz::{feld, winkel, wort, zahl, Operation};

#[derive(Clone, Debug, PartialEq)]
pub struct Typbezug {
    pub guid: String,
    pub klasse: String,
    pub name: String,
    /// GlobalIds der Bauteile dieses Typs.
    pub bauteile: BTreeSet<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Austausch {
    pub kennung: String,
    pub bezuege: Vec<Kartenbezug>,
    /// Richtung des geografischen Nordens im lokalen System.
    pub nord: Option<[f64; 2]>,
    pub typen: Vec<Typbezug>,
    /// GlobalId des Geschosses und der enthaltenen Bauteile.
    pub geschosse: BTreeMap<String, BTreeSet<String>>,
    /// Name der Anlage und GlobalIds ihrer Bauteile.
    pub systeme: BTreeMap<String, BTreeSet<String>>,
    /// GlobalId und Klasse aller Objekte mit Kennung.
    pub guids: BTreeMap<String, String>,
    pub klassen: BTreeMap<String, usize>,
    georeferenz: Vec<String>,
    typbezuege: Vec<String>,
    zuordnung: Vec<String>,
    kennungen: Vec<String>,
    abdeckung: Vec<String>,
}

#[derive(Clone, Copy)]
struct Art {
    bekannt: bool,
    wurzel: bool,
    produkt: bool,
    typ: bool,
    gruppe: bool,
    geo: bool,
}
impl Art {
    fn aus(schema: &str, klasse: &str) -> Self {
        let ist = |eltern| is_subtype_of_for_schema(schema, klasse, eltern);
        Self {
            bekannt: entity_info_for_schema(schema, klasse).is_some(),
            wurzel: ist("IfcRoot"),
            produkt: ist("IfcProduct"),
            typ: ist("IfcTypeObject"),
            gruppe: ist("IfcGroup"),
            geo: matches!(
                klasse,
                "IFCGEOMETRICREPRESENTATIONCONTEXT"
                    | "IFCMAPCONVERSION"
                    | "IFCMAPCONVERSIONSCALED"
                    | "IFCRIGIDOPERATION"
                    | "IFCPROJECTEDCRS"
                    | "IFCGEOGRAPHICCRS"
            ),
        }
    }
}

struct Objekt {
    guid: String,
    klasse: String,
    name: String,
}

#[derive(Default)]
struct Rohdaten {
    objekte: HashMap<u32, Objekt>,
    typen: BTreeMap<u32, BTreeSet<u32>>,
    geschosse: Vec<(u32, Vec<u32>)>,
    systeme: Vec<(u32, Vec<u32>)>,
    operationen: Vec<Operation>,
    /// Name, Höhenbezug und die übrigen Angaben des Bezugssystems.
    crs: BTreeMap<u32, (String, String, String)>,
    nord: Vec<u32>,
    richtungen: HashMap<u32, (usize, usize)>,
    ersatz: BTreeMap<String, (String, Option<f64>)>,
    grundstuecke: Vec<String>,
}

fn gueltig(guid: &str) -> bool {
    guid.len() == 22
        && matches!(guid.as_bytes()[0], b'0'..=b'3')
        && guid
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_$".contains(&c))
}
fn enthaelt(daten: &[u8], muster: &[u8]) -> bool {
    daten.windows(muster.len()).any(|w| w == muster)
}

impl Austausch {
    pub fn lesen(data: &[u8]) -> Self {
        let schema = declared_schema_bounded(data).unwrap_or_default();
        let mut a = Self {
            kennung: schema.clone(),
            ..Default::default()
        };
        let mut roh = Rohdaten::default();
        let mut arten = HashMap::<String, Art>::new();
        let mut unlesbar = Vec::new();
        let mut scanner = EntityScanner::new(data);
        while let Some((id, name, von, bis)) = scanner.next_entity() {
            let klasse = name.to_ascii_uppercase();
            *a.klassen.entry(klasse.clone()).or_default() += 1;
            let art = *arten
                .entry(klasse.clone())
                .or_insert_with(|| Art::aus(&schema, &klasse));
            let zeile = &data[von..bis];
            if klasse == "IFCDIRECTION" {
                roh.richtungen.insert(id, (von, bis));
                continue;
            }
            let ersatz = klasse == "IFCPROPERTYSINGLEVALUE" && enthaelt(zeile, b"'KIONOV_");
            if !(art.wurzel || art.geo || ersatz) {
                continue;
            }
            match parse_entity(zeile) {
                Ok((_, _, t)) => {
                    if art.wurzel {
                        a.objekt(&mut roh, &schema, id, &klasse, art, &t);
                    } else {
                        roh.bezug(&schema, id, &klasse, &t);
                    }
                }
                Err(_) => unlesbar.push(format!("#{id} {klasse} · STEP-Eintrag unlesbar")),
            }
        }
        a.karte(&roh, data);
        a.beziehungen(&roh);
        a.einstufen(&arten, unlesbar);
        a
    }

    fn objekt(
        &mut self,
        roh: &mut Rohdaten,
        schema: &str,
        id: u32,
        klasse: &str,
        art: Art,
        t: &[Token],
    ) {
        let guid = wort(t.first());
        if !gueltig(&guid) {
            self.kennungen
                .push(format!("#{id} {klasse} · GlobalId „{guid}“ ist ungültig"));
        } else if let Some(erste) = self.guids.insert(guid.clone(), klasse.to_owned()) {
            self.kennungen.push(format!(
                "#{id} {klasse} · GlobalId {guid} kommt mehrfach vor, zuerst bei {erste}"
            ));
        }
        match klasse {
            "IFCRELDEFINESBYTYPE" => {
                if let Some(typ) = reference(t.get(5)) {
                    roh.typen
                        .entry(typ)
                        .or_default()
                        .extend(references(t.get(4)));
                }
            }
            "IFCRELCONTAINEDINSPATIALSTRUCTURE" => {
                if let Some(ort) = reference(t.get(5)) {
                    roh.geschosse.push((ort, references(t.get(4))));
                }
            }
            "IFCRELASSIGNSTOGROUP" => {
                if let Some(gruppe) = reference(t.get(6)) {
                    roh.systeme.push((gruppe, references(t.get(4))));
                }
            }
            "IFCSITE" => {
                let wert = |name| feld(schema, klasse, t, name);
                let breite = winkel(wert("RefLatitude"));
                let laenge = winkel(wert("RefLongitude"));
                let hoehe = number(wert("RefElevation"));
                if breite.is_some() || laenge.is_some() || hoehe.is_some() {
                    let z = |v: Option<f64>| v.map_or("ohne Angabe".into(), zahl);
                    roh.grundstuecke.push(format!(
                        "Grundstück #{id}: Breite {}° · Länge {}° · Höhe {}",
                        z(breite),
                        z(laenge),
                        z(hoehe)
                    ));
                }
            }
            _ => {}
        }
        if art.typ {
            // Auch ein Typ ohne Bauteile erscheint in der Liste.
            roh.typen.entry(id).or_default();
        }
        if art.produkt || art.typ || art.gruppe {
            roh.objekte.insert(
                id,
                Objekt {
                    guid,
                    klasse: klasse.to_owned(),
                    name: wort(t.get(2)),
                },
            );
        }
    }

    fn beziehungen(&mut self, roh: &Rohdaten) {
        let kennung = |id: &u32| roh.objekte.get(id).map(|o| o.guid.clone());
        let mut je_bauteil = BTreeMap::<u32, usize>::new();
        for (typ, teile) in &roh.typen {
            for t in teile {
                *je_bauteil.entry(*t).or_default() += 1;
            }
            let Some(o) = roh.objekte.get(typ) else {
                self.typbezuege.push(format!(
                    "Typ #{typ} fehlt · {} Bauteile ohne Typ",
                    teile.len()
                ));
                continue;
            };
            let bauteile: BTreeSet<String> = teile.iter().filter_map(kennung).collect();
            if bauteile.len() != teile.len() {
                self.typbezuege.push(format!(
                    "Typ #{typ} · {} Bezüge ohne lesbares Bauteil",
                    teile.len() - bauteile.len()
                ));
            }
            let bezug = Typbezug {
                guid: o.guid.clone(),
                klasse: o.klasse.clone(),
                name: o.name.clone(),
                bauteile,
            };
            self.typbezuege.push(format!(
                "{} {} ({}) · {} Bauteile",
                bezug.klasse,
                bezug.name,
                bezug.guid,
                bezug.bauteile.len()
            ));
            self.typen.push(bezug);
        }
        for (id, n) in je_bauteil.into_iter().filter(|(_, n)| *n > 1) {
            self.typbezuege.push(format!(
                "#{id} gehört zu {n} Typen, der Typbezug ist mehrdeutig"
            ));
        }
        if self.typbezuege.is_empty() {
            self.typbezuege.push("Keine Typbezüge.".into());
        }
        for (ort, teile) in &roh.geschosse {
            match roh.objekte.get(ort) {
                Some(o) if o.klasse == "IFCBUILDINGSTOREY" => self
                    .geschosse
                    .entry(o.guid.clone())
                    .or_default()
                    .extend(teile.iter().filter_map(kennung)),
                Some(o) => self.zuordnung.push(format!(
                    "{} Bauteile an {} {} statt an einem Geschoss",
                    teile.len(),
                    o.klasse,
                    o.name
                )),
                None => self.zuordnung.push(format!(
                    "{} Bauteile an unbekanntem Ort #{ort}",
                    teile.len()
                )),
            }
        }
        for o in roh.objekte.values() {
            if o.klasse == "IFCBUILDINGSTOREY" {
                let n = self.geschosse.entry(o.guid.clone()).or_default().len();
                self.zuordnung
                    .push(format!("Geschoss {} ({}) · {n} Bauteile", o.name, o.guid));
            }
        }
        for (gruppe, teile) in &roh.systeme {
            let Some(o) = roh.objekte.get(gruppe) else {
                self.zuordnung
                    .push(format!("Anlage #{gruppe} fehlt · {} Bauteile", teile.len()));
                continue;
            };
            self.systeme
                .entry(o.name.clone())
                .or_default()
                .extend(teile.iter().filter_map(kennung));
            self.zuordnung.push(format!(
                "{} {} ({}) · {} Bauteile",
                o.klasse,
                o.name,
                o.guid,
                teile.len()
            ));
        }
        self.zuordnung.sort();
        self.kennungen.insert(
            0,
            format!(
                "{} eindeutige GlobalIds · {} Bauteile, Typen und Anlagen",
                self.guids.len(),
                roh.objekte.len()
            ),
        );
    }

    /// Nennt jede Klasse, die nicht vollständig ausgewertet wurde.
    fn einstufen(&mut self, arten: &HashMap<String, Art>, unlesbar: Vec<String>) {
        let spalte = Schema::aus_kennung(&self.kennung).map(Schema::spalte);
        let mut fremd = Vec::new();
        let mut nicht = Vec::new();
        let mut teil = Vec::new();
        let mut voll = 0;
        for (klasse, n) in &self.klassen {
            let art = arten[klasse];
            if !art.bekannt {
                fremd.push(format!(
                    "{klasse} · {n} · in {} unbekannt, nicht gelesen",
                    self.kennung
                ));
                continue;
            }
            let eintrag = spalte.and_then(|s| zeile(klasse).map(|z| (z.lesen[s], z.hinweis)));
            match eintrag {
                Some((Umfang::Voll, _)) => voll += 1,
                Some((Umfang::Teil, hinweis)) => {
                    teil.push(format!("{klasse} · {n} · teilweise · {hinweis}"))
                }
                Some((_, hinweis)) => {
                    nicht.push(format!("{klasse} · {n} · nicht ausgewertet · {hinweis}"))
                }
                None if art.typ => teil.push(format!(
                    "{klasse} · {n} · ohne eigene Einstufung · Typbezug und Name gelesen"
                )),
                None if art.produkt => teil.push(format!(
                    "{klasse} · {n} · ohne eigene Einstufung · Kennung, Lage und Form, soweit unterstützt"
                )),
                None => nicht.push(format!("{klasse} · {n} · ohne eigene Einstufung")),
            }
        }
        if spalte.is_none() {
            self.abdeckung.push(format!(
                "Für {} gibt es keine eigene Abdeckungstabelle, nur für IFC4 und IFC4.3.",
                self.kennung
            ));
        }
        self.abdeckung.push(format!(
            "Klassen: {voll} vollständig · {} teilweise · {} nicht ausgewertet · {} unbekannt",
            teil.len(),
            nicht.len(),
            fremd.len()
        ));
        for liste in [unlesbar, fremd, nicht, teil] {
            self.abdeckung.extend(liste);
        }
    }

    pub fn abschnitte(&self) -> [(&'static str, &[String]); 5] {
        [
            ("Georeferenz", &self.georeferenz),
            ("Typbezüge", &self.typbezuege),
            ("Geschosse und Anlagen", &self.zuordnung),
            ("GlobalIds", &self.kennungen),
            ("Abdeckung beim Lesen", &self.abdeckung),
        ]
    }
}
