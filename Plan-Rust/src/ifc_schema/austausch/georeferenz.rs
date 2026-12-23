//! IFC-09 · Georeferenz einer IFC-Datei: Koordinatenoperation, Bezugssystem,
//! geografischer Norden und der Ersatz im Eigenschaftssatz KIONOV.
use super::{Austausch, Rohdaten};
use crate::ifc_check::lesebericht::{number, reference};
use ifc_lite_core::{attribute_names_for_schema, parse_entity, Token};

/// Name, unter dem der ersatzweise geschriebene Kartenbezug erscheint.
pub const ERSATZ: &str = "Eigenschaftssatz KIONOV";

/// Abbildung vom Projektursprung in das Kartensystem. Eingabe in der
/// Längeneinheit des Projekts, Ausgabe in der Einheit des Bezugssystems.
#[derive(Clone, Debug, PartialEq)]
pub struct Kartenbezug {
    pub klasse: String,
    pub crs: String,
    pub hoehenbezug: String,
    pub versatz: [f64; 3],
    /// Richtung der lokalen X-Achse im Kartensystem, auf Länge 1 gebracht.
    pub achse: [f64; 2],
    /// Scale mal FactorX, FactorY und FactorZ.
    pub faktor: [f64; 3],
}
impl Kartenbezug {
    pub fn abbilden(&self, p: [f64; 3]) -> [f64; 3] {
        let [cos, sin] = self.achse;
        let [x, y, z] = [0, 1, 2].map(|i| p[i] * self.faktor[i]);
        [
            self.versatz[0] + cos * x - sin * y,
            self.versatz[1] + sin * x + cos * y,
            self.versatz[2] + z,
        ]
    }
    pub fn winkel(&self) -> f64 {
        self.achse[1].atan2(self.achse[0]).to_degrees()
    }
}

/// Rohwerte einer Koordinatenoperation, bevor das Bezugssystem aufgelöst ist.
pub(super) struct Operation {
    step: u32,
    klasse: String,
    ziel: Option<u32>,
    versatz: [Option<f64>; 3],
    achse: [Option<f64>; 2],
    masse: [Option<f64>; 4],
}

/// Attribut nach seinem Namen im Schema, damit Verschiebungen zwischen den
/// Schemata nicht zu falschen Werten führen.
pub(super) fn feld<'a, 't>(
    schema: &str,
    klasse: &str,
    t: &'a [Token<'t>],
    name: &str,
) -> Option<&'a Token<'t>> {
    let namen = attribute_names_for_schema(schema, klasse)?;
    t.get(namen.iter().position(|n| n.eq_ignore_ascii_case(name))?)
}
/// Text auch aus einem typisierten Wert wie IFCTEXT('…').
pub(super) fn wort(t: Option<&Token>) -> String {
    match t {
        Some(Token::String(raw)) => {
            ifc_lite_core::decode_ifc_string(&String::from_utf8_lossy(raw).replace("''", "'"))
                .chars()
                .filter(|c| !c.is_control())
                .take(255)
                .collect()
        }
        Some(Token::TypedValue(_, werte)) => wort(werte.first()),
        _ => String::new(),
    }
}
pub(super) fn zahl(v: f64) -> String {
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    let s = if s == "-0" { "0" } else { s };
    s.replace('.', ",")
}
/// Grad, Minuten, Sekunden und Millionstelsekunden als Dezimalgrad.
pub(super) fn winkel(t: Option<&Token>) -> Option<f64> {
    let Some(Token::List(teile)) = t else {
        return None;
    };
    let mut summe = 0.;
    for (wert, teiler) in teile.iter().zip([1., 60., 3600., 3.6e9]) {
        summe += number(Some(wert))? / teiler;
    }
    (!teile.is_empty()).then_some(summe)
}
impl Austausch {
    pub(super) fn karte(&mut self, roh: &Rohdaten, data: &[u8]) {
        for o in &roh.operationen {
            let (crs, hoehenbezug, rest) = o
                .ziel
                .and_then(|z| roh.crs.get(&z))
                .cloned()
                .unwrap_or_default();
            if crs.is_empty() {
                self.georeferenz.push(format!(
                    "#{} {} · Bezugssystem fehlt oder ist unbenannt",
                    o.step, o.klasse
                ));
            }
            let [Some(ost), Some(nord), Some(hoehe)] = o.versatz else {
                self.georeferenz.push(format!(
                    "#{} {} · Verschiebung unvollständig, Kartenbezug nicht übernommen",
                    o.step, o.klasse
                ));
                continue;
            };
            let [x, y] = [o.achse[0].unwrap_or(1.), o.achse[1].unwrap_or(0.)];
            let l = x.hypot(y);
            let [s, fx, fy, fz] = o.masse.map(|m| m.unwrap_or(1.));
            let faktor = [s * fx, s * fy, s * fz];
            if !(l > 0.) || faktor.iter().any(|f| !f.is_finite() || *f <= 0.) {
                self.georeferenz.push(format!(
                    "#{} {} · Achse oder Faktor ungültig, Kartenbezug nicht übernommen",
                    o.step, o.klasse
                ));
                continue;
            }
            self.bezuege.push(Kartenbezug {
                klasse: o.klasse.clone(),
                crs,
                hoehenbezug,
                versatz: [ost, nord, hoehe],
                achse: [x / l, y / l],
                faktor,
            });
            if !rest.is_empty() {
                self.georeferenz.push(rest);
            }
        }
        if self.bezuege.is_empty() {
            self.bezuege.extend(roh.ersatzbezug());
        }
        for (step, (name, _, _)) in &roh.crs {
            if !roh.operationen.iter().any(|o| o.ziel == Some(*step)) {
                self.georeferenz.push(format!(
                    "Bezugssystem #{step} {name} ohne Koordinatenoperation"
                ));
            }
        }
        let zeilen: Vec<String> = self.bezuege.iter().map(beschreibung).collect();
        self.georeferenz.splice(0..0, zeilen);
        for id in &roh.nord {
            let richtung = roh
                .richtungen
                .get(id)
                .and_then(|&(von, bis)| parse_entity(&data[von..bis]).ok())
                .and_then(|(_, _, t)| match t.first() {
                    Some(Token::List(v)) => Some([number(v.first())?, number(v.get(1))?]),
                    _ => None,
                });
            match richtung {
                Some([x, y]) if x.hypot(y) > 0. => {
                    self.georeferenz.push(format!(
                        "Geografischer Norden: {}° im Uhrzeigersinn von der lokalen Y-Achse",
                        zahl(x.atan2(y).to_degrees())
                    ));
                    self.nord.get_or_insert([x, y]);
                }
                _ => self
                    .georeferenz
                    .push(format!("Geografischer Norden #{id} ist unlesbar")),
            }
        }
        self.georeferenz.extend(roh.grundstuecke.iter().cloned());
        if self.georeferenz.is_empty() {
            self.georeferenz
                .push("Kein Kartenbezug. Das Modell liegt nur in lokalen Koordinaten vor.".into());
        }
    }
}

fn beschreibung(b: &Kartenbezug) -> String {
    let [e, n, h] = b.abbilden([0.; 3]);
    let system = if b.crs.is_empty() {
        "ohne Namen"
    } else {
        b.crs.as_str()
    };
    let hoehe = if b.hoehenbezug.is_empty() {
        "ohne Höhenbezug"
    } else {
        b.hoehenbezug.as_str()
    };
    format!(
        "{} · {system} · {hoehe} · Ursprung {} / {} / {} · Drehung {}° · Faktor {} / {} / {}",
        b.klasse,
        zahl(e),
        zahl(n),
        zahl(h),
        zahl(b.winkel()),
        zahl(b.faktor[0]),
        zahl(b.faktor[1]),
        zahl(b.faktor[2])
    )
}

impl Rohdaten {
    pub(super) fn bezug(&mut self, schema: &str, id: u32, klasse: &str, t: &[Token]) {
        let wert = |name| feld(schema, klasse, t, name);
        let z = |name| number(wert(name));
        match klasse {
            "IFCGEOMETRICREPRESENTATIONCONTEXT" => self.nord.extend(reference(wert("TrueNorth"))),
            "IFCPROJECTEDCRS" | "IFCGEOGRAPHICCRS" => {
                let mut rest = Vec::new();
                for (name, titel) in [
                    ("Description", "Beschreibung"),
                    ("GeodeticDatum", "Datum"),
                    ("MapProjection", "Abbildung"),
                    ("MapZone", "Zone"),
                    ("PrimeMeridian", "Nullmeridian"),
                ] {
                    let s = wort(wert(name));
                    if !s.is_empty() {
                        rest.push(format!("{titel} {s}"));
                    }
                }
                if klasse == "IFCGEOGRAPHICCRS" {
                    rest.push("Winkelkoordinaten, keine Umrechnung".into());
                }
                let rest = if rest.is_empty() {
                    String::new()
                } else {
                    format!("Bezugssystem #{id}: {}", rest.join(" · "))
                };
                self.crs
                    .insert(id, (wort(wert("Name")), wort(wert("VerticalDatum")), rest));
            }
            "IFCMAPCONVERSION" | "IFCMAPCONVERSIONSCALED" => self.operationen.push(Operation {
                step: id,
                klasse: klasse.to_owned(),
                ziel: reference(wert("TargetCRS")),
                versatz: ["Eastings", "Northings", "OrthogonalHeight"].map(z),
                achse: ["XAxisAbscissa", "XAxisOrdinate"].map(z),
                masse: ["Scale", "FactorX", "FactorY", "FactorZ"].map(z),
            }),
            "IFCRIGIDOPERATION" => self.operationen.push(Operation {
                step: id,
                klasse: klasse.to_owned(),
                ziel: reference(wert("TargetCRS")),
                versatz: [
                    z("FirstCoordinate"),
                    z("SecondCoordinate"),
                    Some(z("Height").unwrap_or(0.)),
                ],
                achse: [None; 2],
                masse: [None; 4],
            }),
            "IFCPROPERTYSINGLEVALUE" => {
                let v = wert("NominalValue");
                self.ersatz.insert(wort(t.first()), (wort(v), number(v)));
            }
            _ => {}
        }
    }
    /// Kartenbezug aus dem Eigenschaftssatz, wenn IFC4 den Faktor nicht fasst.
    fn ersatzbezug(&self) -> Option<Kartenbezug> {
        let z = |name: &str| self.ersatz.get(name).and_then(|v| v.1);
        let s = |name: &str| {
            self.ersatz
                .get(name)
                .map(|v| v.0.clone())
                .unwrap_or_default()
        };
        let (sin, cos) = z("KIONOV_RotationDegreesCCW")?.to_radians().sin_cos();
        let k = z("KIONOV_HorizontalFactor")?;
        Some(Kartenbezug {
            klasse: ERSATZ.into(),
            crs: s("KIONOV_CRS"),
            hoehenbezug: s("KIONOV_HeightDatum"),
            versatz: [
                z("KIONOV_Easting")?,
                z("KIONOV_Northing")?,
                z("KIONOV_OrthogonalHeight")?,
            ],
            achse: [cos, sin],
            faktor: [k, k, 1.],
        })
    }
}
