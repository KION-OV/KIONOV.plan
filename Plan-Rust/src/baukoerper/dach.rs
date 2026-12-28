//! BIM-13 · Dach und Gaube.
//!
//! Ein Dach besteht aus konvexen Dachteilen mit einer Rolle je Umrisskante
//! (Traufe, Giebel, Pultfirst oder innerer Anschluss). Jede Traufe spannt eine
//! Dachebene auf. Innerhalb eines Teils gilt die niedrigste Ebene, über mehrere
//! Teile die höchste. So entstehen Grat, Kehle und First von selbst, auch beim
//! L-förmigen Anbau mit Rücksprung.
//!
//! Die sichtbaren Dachflächen werden als ebene Dachkörper (`Body`, Art
//! `Roof`) ins Projekt geschrieben. 3D, Schnitt, Mengen, IFC und der
//! Dachanschluss der Wände (BIM-10) verwenden damit dieselbe Geometrie.
//! Geändert wird ein Dach nur über die Fachoperation in `vorgang.rs`.
use super::{uid, valid_id, Body, Cut, Kind as BodyKind};
use crate::{detail::Book, kern::Pt};
use serde::{Deserialize, Serialize};

mod flaechen;
mod ansicht;
pub(crate) mod auswechslung; // BIM-36
#[cfg(test)]
mod auswechseltest; // BIM-36
mod fachauftrag;
mod formauftrag; // BIM-36
#[cfg(test)]
mod formtest; // BIM-36
#[cfg(test)]
mod tonnentest; // BIM-36
mod formen; // BIM-36
mod formleiste; // BIM-36
mod gaube;
pub(crate) mod giebel;
mod giebelfenster;
pub(crate) mod innenwand;
pub(crate) mod nachzug; // BIM-33
pub(crate) mod rand;
pub(crate) mod randfenster;
mod shed; // BIM-36
pub(crate) mod shedglas; // BIM-36
pub(crate) mod sparren; // BIM-36
pub(crate) mod tonne; // BIM-36
mod umriss;
mod vorgang;
pub(crate) mod wand;
pub(crate) mod werkzeug;
#[cfg(test)]
mod bedientest;
#[cfg(test)]
mod giebeltest;
#[cfg(test)]
mod randtest;
#[cfg(test)]
mod traufetest;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wandtest;

pub(crate) use flaechen::{ccw, innen, linien, signed, Art as Linienart, Flaeche, Linie}; // BIM-22, BIM-23
pub(crate) use umriss::an_waenden; // BIM-34
pub(crate) use flaechen::{bereinigen, clip, konvex, umschliesst, Ebene}; // BIM-24, BIM-25, BIM-36
pub(crate) use formauftrag::FACHAUFTRAG as FORMAUFTRAG; // BIM-36
pub(crate) use formen::{Formmasse, Profil, Richtung}; // BIM-36
pub(crate) use vorgang::{neu_erzeugen, Aenderung}; // neu_erzeugen: BIM-24
pub(crate) use rand::traufe::{Fusspfette, Traufbrett, Traufholz}; // BIM-13
pub(crate) use umriss::{aus_waenden, versatz}; // BIM-37, KOS-02
pub(crate) use {ansicht::giebel_ansicht, fachauftrag::FACHAUFTRAG}; // BIM-13

/// Vorgabe des Dachwerkzeugs für eine Dachform auf dem aktiven Geschoss.
pub(crate) fn vorgabe(p: &crate::app::Plan, form: Form) -> vorgang::Vorgabe {
    let mut v = vorgang::Vorgabe { form, neigung: form.startneigung(), ueberstand: form.startueberstand(), ..Default::default() };
    v.typ = typ_fuer(form, p.book.house.is_some()).into();
    v.traufe = p.dach_auflage(p.book.index(), Dachtyp::finden(&v.typ).unwrap_or(&TYPEN[0]), v.anfangsneigung());
    v
}
/// Üblicher Dachtyp einer Dachform. Mit Dachplatte gehört der Beton schon
/// zum Gebäude.
pub(crate) fn typ_fuer(form: Form, dachplatte: bool) -> &'static str {
    match (form, dachplatte) {
        (Form::Flach, true) => AUF_PLATTE,
        (Form::Flach, false) => "flach-beton-warm",
        // Blech folgt dem Bogen, Ziegel lägen am Scheitel fast flach.
        (Form::Tonne, _) => TYPEN[1].key,
        _ => TYPEN[0].key,
    }
}

type R<T> = Result<T, String>;

/// Neigung eines Flachdachs: 2 % Gefälle zur Ablaufseite.
pub(crate) const FLACH: f64 = 1.1457628381751035;
/// Bis zu dieser Neigung gilt eine Fläche als flach (Abläufe nach Einzugsfeld).
const FLACH_BIS: f64 = 5.;

/// Rolle einer Umrisskante. Die Umrisskante liegt in der Außenwandflucht.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kante {
    /// Untere, waagerechte Dachkante. Spannt eine Dachebene auf.
    Traufe,
    /// Seitlicher Abschluss (Ortgang). Beim Flachdach der Dachrand.
    Giebel,
    /// Obere Kante eines Pultdachs.
    Pultfirst,
    /// Innere Kante eines Anbaus, die im Hauptdach liegt. Ohne Überstand.
    Anschluss,
    /// BIM-36: Giebel, über dem ein Walm auf halber Höhe beginnt.
    Krueppelwalm,
}
impl Kante {
    pub const ALLE: [Self; 4] = [Self::Traufe, Self::Giebel, Self::Pultfirst, Self::Krueppelwalm];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Traufe => "Traufe",
            Self::Giebel => "Giebel",
            Self::Pultfirst => "Pultfirst",
            Self::Anschluss => "Anschluss",
            Self::Krueppelwalm => "Krüppelwalm",
        }
    }
}

/// Dachform als Vorgabe für das Werkzeug und für die Fachoperation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Form {
    Flach,
    Pult,
    #[default]
    Sattel,
    Walm,
    /// Hauptdach als Walm, Anbauten als Sattel.
    Kombiniert,
    // BIM-36
    Zelt,
    Krueppelwalm,
    Mansard,
    Shed,
    Tonne,
}
impl Form {
    pub const ALLE: [Self; 10] = [
        Self::Flach,
        Self::Pult,
        Self::Sattel,
        Self::Walm,
        Self::Kombiniert,
        Self::Zelt,
        Self::Krueppelwalm,
        Self::Mansard,
        Self::Shed,
        Self::Tonne,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Flach => "Flachdach",
            Self::Pult => "Pultdach",
            Self::Sattel => "Satteldach",
            Self::Walm => "Walmdach",
            Self::Kombiniert => "Walm mit Sattelanbau",
            Self::Zelt => "Zeltdach",
            Self::Krueppelwalm => "Krüppelwalmdach",
            Self::Mansard => "Mansarddach",
            Self::Shed => "Sheddach",
            Self::Tonne => "Tonnendach",
        }
    }
    pub fn kurz(self) -> &'static str {
        match self {
            Self::Flach => "Flach",
            Self::Pult => "Pult",
            Self::Sattel => "Sattel",
            Self::Walm => "Walm",
            Self::Kombiniert => "Kombiniert",
            Self::Zelt => "Zelt",
            Self::Krueppelwalm => "Krüppelwalm",
            Self::Mansard => "Mansard",
            Self::Shed => "Shed",
            Self::Tonne => "Tonne",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Teil {
    /// Konvexer Umriss in der Außenwandflucht, gegen den Uhrzeigersinn.
    /// Nur ein Dach aus einem einzigen Teil darf konkav sein.
    pub ring: Vec<Pt>,
    pub kanten: Vec<Kante>,
    /// Dachneigung in Grad. Am Mansarddach gilt sie unten, am Tonnendach an
    /// der Traufe, am Zeltdach für die steilste Seite.
    pub neigung: f64,
    /// BIM-36: Lage der Ebenen über den Kanten. Ohne Angabe steigt über jeder
    /// Traufe eine Ebene mit der Dachneigung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profil: Option<Profil>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Gaubenart {
    /// Schleppgaube: ein flacher geneigtes Pultdach.
    Schlepp,
    /// Satteldachgaube mit First quer zur Traufe.
    Sattel,
}
impl Gaubenart {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Schlepp => "Schleppgaube",
            Self::Sattel => "Satteldachgaube",
        }
    }
}

/// Gaube als Öffnung in der Dachfläche einer Traufe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Gaube {
    pub id: String,
    pub art: Gaubenart,
    pub teil: usize,
    /// Index der Traufkante im Teil.
    pub kante: usize,
    /// Mitte der Gaube entlang der Traufe, ab dem Kantenanfang.
    pub mitte: f64,
    /// Waagerechter Abstand der Gaubenfront von der Wandflucht.
    pub abstand: f64,
    pub breite: f64,
    /// Lichte Höhe der Gaubenfront über der Dachfläche.
    pub hoehe: f64,
    /// Neigung des Gaubendachs in Grad.
    pub neigung: f64,
}

/// Dachablauf oder Fallrohr. Die Dachteilflächen werden zugeordnet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ablauf {
    pub id: String,
    pub name: String,
    pub ort: Pt,
    /// BIM-23: Durchmesser des Ablaufs in der Dachfläche in Millimetern, soweit
    /// bekannt. Er bestimmt nur den freien Streifen. Nennweite und Maß des
    /// Fallrohrs stehen in der Entwässerung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub durchmesser: Option<f64>,
}

/// Aufkantung der Außenwand am Flachdach. Das Dach endet an ihrer Innenseite.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Attika {
    /// Oberkante über der höchsten Dachhaut.
    pub hoehe: f64,
    /// Breite ab der Außenwandflucht, in der Regel die Wanddicke.
    pub breite: f64,
    /// Ohne Angabe bleibt die Abdeckung offen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abdeckung: Option<Abdeckung>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Abdeckungsart {
    Blech,
    Platte,
}
impl Abdeckungsart {
    pub const ALLE: [Self; 2] = [Self::Blech, Self::Platte];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Blech => "Blech",
            Self::Platte => "Platte",
        }
    }
}

/// Abdeckung der Attikakrone. Maße in mm. Was fehlt, bleibt offen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Abdeckung {
    pub art: Abdeckungsart,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dicke: Option<f64>,
    /// Überstand über die Innenseite der Attika.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub innen: Option<f64>,
    /// Überstand über die Außenwandflucht.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aussen: Option<f64>,
    /// Beim Blech die Höhe der Abkantung an beiden Rändern, bei der Platte
    /// der Abstand der Wassernase vom Rand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tropfkante: Option<f64>,
    /// Gefälle zum Dach hin in Prozent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gefaelle: Option<f64>,
}
impl Abdeckung {
    pub fn neu(art: Abdeckungsart) -> Self {
        Self { art, dicke: None, innen: None, aussen: None, tropfkante: None, gefaelle: None }
    }
    fn pruefen(&self) -> R<()> {
        let dick = match self.art {
            Abdeckungsart::Blech => (0.3, 10.),
            Abdeckungsart::Platte => (5., 300.),
        };
        for (wert, von, bis, was) in [
            (self.dicke, dick.0, dick.1, "Dicke in mm"),
            (self.innen, 0., 300., "Überstand innen in mm"),
            (self.aussen, 0., 300., "Überstand außen in mm"),
            (self.tropfkante, 1., 300., "Tropfkante in mm"),
            (self.gefaelle, 0., 60., "Gefälle in Prozent"),
        ] {
            if wert.is_some_and(|v| !(von..=bis).contains(&v)) {
                return Err(format!("Attikaabdeckung · {was} zwischen {von} und {bis} eingeben.").replace("0.3", "0,3"));
            }
        }
        let Some(t) = self.tropfkante else { return Ok(()) };
        for (rand, was) in [(self.innen, "innen"), (self.aussen, "außen")] {
            let passt = rand.is_none_or(|u| match self.art {
                // Die Abkantung hängt vor der Wand.
                Abdeckungsart::Blech => u > self.dicke.unwrap_or(0.),
                Abdeckungsart::Platte => t < u,
            });
            if !passt {
                return Err(format!("Attikaabdeckung · Für die Tropfkante reicht der Überstand {was} nicht."));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Dach {
    pub id: String,
    pub name: String,
    /// Dauerhafte Geschosskennung des Bezugsgeschosses.
    pub level: String,
    /// Oberkante Dachhaut in der Außenwandflucht über dem Bezugsgeschoss.
    pub traufe: f64,
    pub ueberstand: f64,
    /// Schlüssel des Dachtyps (Schichtaufbau).
    pub typ: String,
    pub form: Form,
    /// Gebäudeumriss in der Außenwandflucht, aus dem die Teile entstehen.
    pub umriss: Vec<Pt>,
    pub teile: Vec<Teil>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gauben: Vec<Gaube>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ablaeufe: Vec<Ablauf>,
    /// Kennungen der erzeugten Dachkörper, in der Reihenfolge der Flächen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flaechen: Vec<String>,
    /// Das Dach führt die Außenwände bis an seine Unterseite. Ältere
    /// Projekte ohne diese Angabe bleiben unverändert.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waende: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attika: Option<Attika>,
    /// Fußpfette und Traufbrett an allen sichtbaren Traufen.
    #[serde(default, skip_serializing_if = "Traufholz::leer")]
    pub traufholz: Traufholz,
}

/// Dachtyp mit Schichten von außen nach innen in Millimetern.
pub(crate) struct Dachtyp {
    pub key: &'static str,
    pub name: &'static str,
    pub schichten: &'static [(&'static str, f64)],
    /// Für flache Dächer gedacht.
    pub flach: bool,
}
impl Dachtyp {
    pub fn dicke(&self) -> f64 {
        self.schichten.iter().map(|s| s.1).sum::<f64>() / 1000.
    }
    pub fn finden(key: &str) -> Option<&'static Self> {
        TYPEN.iter().find(|t| t.key == key)
    }
}
pub(crate) const TYPEN: &[Dachtyp] = &[
    Dachtyp {
        key: "ziegel-sparren-200",
        name: "Ziegeldach · Sparren 200",
        schichten: &[
            ("Dachziegel", 40.),
            ("Lattung und Konterlattung", 70.),
            ("Holzfaserunterdeckplatte", 60.),
            ("Sparren mit Mineralwolle", 200.),
            ("Lattung", 30.),
            ("Gipskarton", 15.),
        ],
        flach: false,
    },
    Dachtyp {
        key: "blech-sparren-240",
        name: "Blechdach · Sparren 240",
        schichten: &[
            ("Stehfalzblech mit Trennlage", 10.),
            ("Holzschalung", 24.),
            ("Hinterlüftung", 40.),
            ("Holzfaserdämmung", 60.),
            ("Sparren mit Holzfaser", 240.),
            ("Gipskarton", 15.),
        ],
        flach: false,
    },
    Dachtyp {
        key: "flach-beton-warm",
        name: "Flachdach · Beton, Warmdach",
        schichten: &[
            ("Kies", 50.),
            ("Abdichtung", 10.),
            ("Gefälledämmung", 200.),
            ("Dampfsperre", 5.),
            ("Stahlbeton", 220.),
        ],
        flach: true,
    },
    Dachtyp {
        key: "gruendach-extensiv",
        name: "Gründach extensiv · Holz",
        schichten: &[
            ("Substrat", 80.),
            ("Dränmatte", 25.),
            ("Abdichtung wurzelfest", 10.),
            ("Holzfaserdämmung", 200.),
            ("Brettsperrholz", 160.),
        ],
        flach: true,
    },
    // Für Häuser mit Dachplatte. Der Beton gehört dort schon zum Gebäude.
    Dachtyp {
        key: AUF_PLATTE,
        name: "Flachdach · Warmdach auf Dachplatte",
        schichten: &[
            ("Kies", 50.),
            ("Abdichtung", 10.),
            ("Gefälledämmung", 200.),
            ("Dampfsperre", 5.),
        ],
        flach: true,
    },
    // BIM-23: Aufbauten für ein Gründach. Substrat, Dränschicht und Kies
    // gehören zur Begrünung und stehen deshalb nicht im Dachtyp.
    Dachtyp {
        key: "gruendach-platte",
        name: "Gründach · auf Dachplatte",
        schichten: &[
            ("Abdichtung wurzelfest", 10.),
            ("Gefälledämmung", 200.),
            ("Dampfsperre", 5.),
        ],
        flach: true,
    },
    Dachtyp {
        key: "gruendach-beton",
        name: "Gründach · Beton",
        schichten: &[
            ("Abdichtung wurzelfest", 10.),
            ("Gefälledämmung", 200.),
            ("Dampfsperre", 5.),
            ("Stahlbeton", 220.),
        ],
        flach: true,
    },
    Dachtyp {
        key: "gruendach-holz",
        name: "Gründach · Brettsperrholz",
        schichten: &[
            ("Abdichtung wurzelfest", 10.),
            ("Holzfaserdämmung", 200.),
            ("Brettsperrholz", 160.),
        ],
        flach: true,
    },
];
/// Flachdachaufbau ohne eigene Tragschicht.
pub(crate) const AUF_PLATTE: &str = "flach-warm-platte";

impl Teil {
    pub fn form(&self) -> Form {
        let traufen = self.kanten.iter().filter(|k| **k == Kante::Traufe).count();
        let aussen = self.kanten.iter().filter(|k| **k != Kante::Anschluss).count();
        if self.neigung <= FLACH_BIS {
            Form::Flach
        } else if traufen == 1 {
            Form::Pult
        } else if traufen == aussen {
            Form::Walm
        } else {
            Form::Sattel
        }
    }
}

impl Dach {
    pub fn dachtyp(&self) -> &'static Dachtyp {
        Dachtyp::finden(&self.typ).unwrap_or(&TYPEN[0])
    }
    /// Kennung des n-ten erzeugten Dachkörpers.
    pub fn flaechen_id(&self, n: usize) -> String {
        format!("{}-f{n}", self.id)
    }
    /// Überstand der Dachfläche über die Außenwandflucht. Hinter einer Attika
    /// endet das Dach an der Innenseite der Wand.
    pub fn randmass(&self) -> f64 {
        self.attika.map_or(self.ueberstand, |a| -a.breite)
    }
    pub fn neigung(&self) -> f64 {
        self.teile.iter().map(|t| t.neigung).fold(0., f64::max)
    }
    pub fn pruefen(&self) -> R<()> {
        if !valid_id(&self.id) || self.id.len() > 60 {
            return Err("Das Dach braucht eine gültige Kennung.".into());
        }
        if self.name.trim().is_empty()
            || self.name.chars().count() > 56
            || self.name.chars().any(char::is_control)
        {
            return Err("Einen Dachnamen mit maximal 56 Zeichen eingeben.".into());
        }
        if !(-50.0..=500.).contains(&self.traufe) {
            return Err("Die Traufhöhe muss zwischen −50 m und 500 m liegen.".into());
        }
        if !(0.0..=3.).contains(&self.ueberstand) {
            return Err("Der Dachüberstand muss zwischen 0 und 3 m liegen.".into());
        }
        if let Some(a) = self.attika {
            if self.neigung() > FLACH_BIS {
                return Err("Eine Attika gibt es nur am Flachdach bis 5° Neigung. Die Attika zuerst entfernen.".into());
            }
            if !(0.05..=3.).contains(&a.hoehe) || !(0.05..=1.5).contains(&a.breite) {
                return Err("Die Attika braucht eine Höhe von 5 cm bis 3 m und eine Breite von 5 cm bis 1,5 m.".into());
            }
            if let Some(x) = a.abdeckung {
                x.pruefen()?;
            }
        }
        rand::traufe::pruefen(self)?;
        if Dachtyp::finden(&self.typ).is_none() {
            return Err(format!("Unbekannter Dachtyp „{}“.", self.typ));
        }
        if self.level.is_empty() || self.level.len() > 48 {
            return Err("Der Geschossbezug des Dachs fehlt.".into());
        }
        if !(1..=8).contains(&self.teile.len()) {
            return Err("Ein Dach hat 1 bis 8 Dachteile.".into());
        }
        if self.umriss.len() > 64 || self.umriss.len() < 3 {
            return Err("Der Dachumriss braucht 3 bis 64 Ecken.".into());
        }
        for (i, t) in self.teile.iter().enumerate() {
            let n = t.ring.len();
            if !(3..=64).contains(&n) || t.kanten.len() != n {
                return Err(format!("Dachteil {} · Umriss und Kantenrollen passen nicht.", i + 1));
            }
            if !t.ring.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.x.abs() < 1e5 && p.y.abs() < 1e5) {
                return Err(format!("Dachteil {} · Ungültige Koordinaten.", i + 1));
            }
            if !(1.0..=75.).contains(&t.neigung) {
                return Err(format!("Dachteil {} · Neigung zwischen 1° und 75° wählen.", i + 1));
            }
            if !t.kanten.contains(&Kante::Traufe) {
                return Err(format!("Dachteil {} braucht mindestens eine Traufe.", i + 1));
            }
            if (self.teile.len() > 1 || t.kanten.iter().filter(|k| **k == Kante::Traufe).count() > 1)
                && !flaechen::konvex(&t.ring)
            {
                return Err(format!(
                    "Dachteil {} ist nicht konvex. Konkave Umrisse gehen als Flach- oder Pultdach.",
                    i + 1
                ));
            }
        }
        self.form_pruefen()?; // BIM-36
        if self.gauben.len() > 12 || self.ablaeufe.len() > 24 {
            return Err("Bis zu 12 Gauben und 24 Abläufe je Dach.".into());
        }
        for g in &self.gauben {
            if !valid_id(&g.id) {
                return Err("Gaube ohne gültige Kennung.".into());
            }
            g.masse_pruefen()?;
        }
        for a in &self.ablaeufe {
            if !valid_id(&a.id) || a.name.trim().is_empty() || a.name.chars().count() > 40 {
                return Err("Ablauf ohne gültige Kennung oder Namen.".into());
            }
            if a.durchmesser.is_some_and(|d| !(20.0..=1000.).contains(&d)) {
                return Err(format!("{} · Einen Durchmesser von 20 bis 1000 mm eingeben.", a.name));
            }
        }
        Ok(())
    }
}

/// Alle Dächer des Projekts.
pub(crate) fn daecher(b: &Book) -> &[Dach] {
    b.volumes.fit.as_ref().map_or(&[][..], |f| f.daecher.as_slice())
}
/// LAND-14: Umriss der Außenwände eines Geschosses in der Außenwandflucht.
pub(crate) fn aussenflucht(doc: &crate::kern::Doc) -> R<Vec<Pt>> {
    umriss::aus_waenden(doc)
}
/// Abzug eines Körpers in m² mit Rücksicht auf Gauben: Das Hauptdach hinter
/// den Kehlen einer Satteldachgaube zählt mit. Damit gleicht die Fläche des
/// Dachkörpers der aus [`Dach::mengen`].
pub(crate) fn abzug(b: &Book, v: &Body) -> f64 {
    let rest = || {
        let d = daecher(b).iter().find(|d| !d.gauben.is_empty() && d.flaechen.contains(&v.id))?;
        let f = d.flaechen().ok()?;
        let ix = d.flaechen.iter().position(|id| *id == v.id)?;
        let hier = d.gauben.iter().filter(|g| g.flaeche(d, &f) == Ok(ix));
        Some(hier.filter_map(|g| g.rest(d).ok()).sum::<f64>() * v.area_factor())
    };
    if let Some((_, offen)) = tonne::masse(b, v) {
        return offen; // BIM-36
    }
    v.deduction() - rest().unwrap_or(0.)
}
/// BIM-36: Dachfläche eines Körpers ohne Abzug. Am Tonnendach zählt der Bogen
/// über seinem Streifen.
pub(crate) fn brutto(b: &Book, v: &Body) -> f64 {
    tonne::masse(b, v).map_or_else(|| v.gross(), |m| m.0)
}
pub(crate) fn neue_id() -> String {
    // Kurz halten, damit die Flächenkennungen unter 72 Zeichen bleiben.
    let mut id = uid();
    if id.len() > 48 {
        id = id[id.len() - 48..].trim_start_matches('-').to_string();
    }
    id
}
