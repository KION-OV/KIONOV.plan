//! BIM-23 · Gründach.
//!
//! Ein [`Gruendach`] ergänzt ein Dach aus BIM-13 um begrünte Flächen,
//! vegetationsfreie Streifen und Durchdringungen. Umriss, Neigung, Attika und
//! Abläufe bleiben beim Dach. Die Flächen entstehen bei jeder Auswertung neu
//! aus dem Dachmodell, deshalb laufen Streifen, Mengen und Regenwasser nach
//! jeder Dachänderung mit.
//!
//! Lasten, Beiwerte, Streifenbreiten und Mindestmaße sind Eingaben mit Quelle.
//! Das Programm kennt dafür keine eigenen Werte. Was fehlt, ist offen.
//! Tragfähigkeit, Feuchte und Wärme rechnen andere Fachteile.
use crate::baukoerper::dach::{daecher, Dach, Dachtyp};
use crate::detail::Book;
use crate::kern::Pt;
use crate::trinkwasser::block::{feld, Block, Form};
use serde::{Deserialize, Serialize};

mod ansicht;
mod blatt;
mod ergebnis;
mod fachauftrag; // KI-10
mod fenster;
mod flaechen;
#[cfg(test)]
pub(crate) mod tests; // auch für Planbuch und Probelauf
mod uebergabe;
mod vorgang;

pub(crate) use ansicht::{fachteile, flaechennetz, tabelle, hoechster_punkt, mengenzeilen, schnitt, zeichnen, Schnittlage};
pub(crate) use ergebnis::{auswerten, dateien, Ergebnis};
pub(crate) use uebergabe::{dachlast, durchdringungen, eigenlasten, hoehe_unter};
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
pub(crate) use flaechen::{aufteilen, Aufteilung, Bereich, Fremd};
pub(crate) use vorgang::Vorgang;

type R<T> = Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Art {
    Extensiv,
    Intensiv,
    /// Dach mit Retentionslage. Nur hier zählt die Rückhaltung als Speicher.
    Retention,
}
impl Art {
    pub const ALLE: [Self; 3] = [Self::Extensiv, Self::Intensiv, Self::Retention];
    pub fn name(self) -> &'static str {
        match self {
            Self::Extensiv => "Extensiv",
            Self::Intensiv => "Intensiv",
            Self::Retention => "Retentionsdach",
        }
    }
}

fn null(v: &f64) -> bool {
    *v == 0.
}
/// Geplante Schichtdicken in Millimetern, von oben nach unten. Null heißt, die
/// Schicht ist nicht geplant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Schichten {
    pub substrat: f64,
    #[serde(skip_serializing_if = "null")]
    pub draen: f64,
    #[serde(skip_serializing_if = "null")]
    pub retention: f64,
    #[serde(skip_serializing_if = "null")]
    pub schutz: f64,
    #[serde(skip_serializing_if = "null")]
    pub wurzelschutz: f64,
}
/// Schlüssel und Name der Schichten von oben nach unten.
pub(crate) const LAGEN: [(&str, &str); 5] = [
    ("substrat", "Substrat"),
    ("draen", "Dränschicht"),
    ("retention", "Retentionslage"),
    ("schutz", "Schutzlage"),
    ("wurzelschutz", "Wurzelschutzbahn"),
];
impl Schichten {
    pub fn werte(&self) -> [f64; 5] {
        [self.substrat, self.draen, self.retention, self.schutz, self.wurzelschutz]
    }
    pub fn aus(w: [f64; 5]) -> Self {
        let [substrat, draen, retention, schutz, wurzelschutz] = w;
        Self { substrat, draen, retention, schutz, wurzelschutz }
    }
    /// Geplante Schichten mit Namen und Dicke in Millimetern.
    pub fn geplant(&self) -> Vec<(&'static str, f64)> {
        let namen = LAGEN.iter().map(|l| l.1);
        namen.zip(self.werte()).filter(|l| l.1 > 0.).collect()
    }
    /// Gesamtdicke in Metern.
    pub fn dicke(&self) -> f64 {
        self.werte().iter().sum::<f64>() / 1000.
    }
}

/// Schubschwellen quer zum Gefälle. Sie liegen auf der Abdichtung und halten
/// den Aufbau am geneigten Dach.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schwellen {
    /// Abstand in der Dachneigung in Metern, ab der Traufe gemessen.
    pub abstand: f64,
    /// Querschnitt in Millimetern.
    pub hoehe: f64,
    pub breite: f64,
}

/// Randprofil, etwa eine Kiesfangleiste, an Dachkanten ohne Attika. Es steht
/// außen bündig an der Dachkante. Maße in Millimetern.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Randprofil {
    pub hoehe: f64,
    pub breite: f64,
}

/// Begrünte Fläche mit einem Aufbau.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Feld {
    pub id: String,
    pub name: String,
    pub art: Art,
    /// Eigener Umriss im Grundriss. Leer für das übrige Dach.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub umriss: Vec<Pt>,
    pub schichten: Schichten,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schwellen: Option<Schwellen>,
    #[serde(default, skip_serializing_if = "Block::is_empty")]
    pub angaben: Block,
}

/// Lichtkuppel, Lüfter oder anderes Bauteil in der Dachfläche.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Durchdringung {
    pub id: String,
    pub name: String,
    /// Mitte im Grundriss.
    pub ort: Pt,
    /// Maße in X und Y in Metern.
    pub breite: f64,
    pub tiefe: f64,
}
impl Durchdringung {
    /// Rechteck, um `rand` vergrößert.
    pub fn ring(&self, rand: f64) -> Vec<Pt> {
        rechteck(self.ort, self.breite * 0.5 + rand, self.tiefe * 0.5 + rand)
    }
}
fn rechteck(m: Pt, x: f64, y: f64) -> Vec<Pt> {
    vec![
        Pt::new(m.x - x, m.y - y),
        Pt::new(m.x + x, m.y - y),
        Pt::new(m.x + x, m.y + y),
        Pt::new(m.x - x, m.y + y),
    ]
}

/// Begrünung eines Dachs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Gruendach {
    /// Kennung des Dachs.
    pub dach: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub felder: Vec<Feld>,
    /// Dicke der Kiesschüttung im vegetationsfreien Streifen in Millimetern.
    #[serde(default, skip_serializing_if = "null")]
    pub kies: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub durchdringungen: Vec<Durchdringung>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rand: Option<Randprofil>,
    /// Streifenbreiten, Mindestüberstand der Attika und Werte zum Kies.
    #[serde(default, skip_serializing_if = "Block::is_empty")]
    pub angaben: Block,
}

/// Zählt der Abflussbeiwert eines Retentionsdachs die Rückhaltung schon mit?
/// Nur ohne sie ist die Rückhaltung ein eigener Speicher.
pub(crate) const SPEICHERWAHL: (&str, &str) = ("speicher", "Rückhaltung im Abflussbeiwert");
pub(crate) const SPEICHER: [(&str, &str); 2] = [("getrennt", "nicht enthalten"), ("enthalten", "schon enthalten")];
/// Lesbare Namen der Auswahl für Bericht und Agent.
pub(crate) fn feldnamen() -> crate::trinkwasser::block::auftrag::Namen {
    use crate::trinkwasser::block::auftrag::{auswahl, Namen};
    Namen { wahl: vec![auswahl(SPEICHERWAHL.0, &SPEICHER)], ..Default::default() }
}

/// Belegte Angaben einer begrünten Fläche. Die Grenzen fangen nur Tippfehler ab.
pub(crate) const FELD: Form = Form {
    titel: "Belegte Angaben zur Fläche",
    felder: &[
        feld("trocken", "Eigenlast trocken", "kN/m²", 0.01, 50.),
        feld("nass", "Eigenlast wassergesättigt", "kN/m²", 0.01, 50.),
        feld("beiwert", "Abflussbeiwert", "1", 0., 1.),
        feld("rueckhaltung", "Rückhaltung", "l/m²", 0., 1000.),
        feld("neigung", "Größte Dachneigung", "°", 0., 75.),
        feld("substrat", "Mindestdicke des Substrats", "mm", 1., 2000.),
        feld("schub", "Schubsicherung ab Dachneigung", "°", 0., 75.),
    ],
    liste: "",
    spalten: &[],
    wahl: &[SPEICHERWAHL],
    bezug: "",
};
/// Belegte Angaben für das ganze Dach.
pub(crate) const DACH: Form = Form {
    titel: "Belegte Angaben zu Streifen, Attika und Kies",
    felder: &[
        feld("rand", "Streifen am Dachrand", "m", 0., 5.),
        feld("ablauf", "Streifen um Abläufe", "m", 0., 5.),
        feld("durchdringung", "Streifen um Durchdringungen und Gauben", "m", 0., 5.),
        feld("attika", "Mindestüberstand der Attika", "m", 0., 3.),
        feld("kies_trocken", "Eigenlast Kies trocken", "kN/m²", 0.01, 50.),
        feld("kies_nass", "Eigenlast Kies wassergesättigt", "kN/m²", 0.01, 50.),
        feld("kies_beiwert", "Abflussbeiwert Kiesstreifen", "1", 0., 1.),
    ],
    liste: "",
    spalten: &[],
    wahl: &[],
    bezug: "",
};

/// Begrünung liegt auf der Abdichtung. Ein Dachtyp mit eigener Deckung,
/// eigenem Kies oder eigenem Substrat würde diese Schichten doppelt führen.
pub(crate) fn geeignet(t: &Dachtyp) -> bool {
    t.schichten.first().is_some_and(|s| s.0.starts_with("Abdichtung"))
}
fn wurzelfest(t: &Dachtyp) -> bool {
    t.schichten.first().is_some_and(|s| s.0.contains("wurzelfest"))
}
/// Dachtyp mit derselben Tragschicht, aber ohne eigene Deckung.
pub(crate) fn passender_typ(typ: &str) -> &'static Dachtyp {
    use crate::baukoerper::dach::AUF_PLATTE;
    let key = match typ {
        AUF_PLATTE => "gruendach-platte",
        "flach-beton-warm" => "gruendach-beton",
        _ => "gruendach-holz",
    };
    Dachtyp::finden(key).expect("Dachtyp im Katalog")
}

/// Alle Gründächer des Projekts.
pub(crate) fn alle(b: &Book) -> &[Gruendach] {
    b.volumes.fit.as_ref().map_or(&[][..], |f| f.gruendaecher.as_slice())
}
pub(crate) fn finden<'a>(b: &'a Book, dach: &str) -> Option<&'a Gruendach> {
    alle(b).iter().find(|g| g.dach == dach)
}
fn dach<'a>(b: &'a Book, id: &str) -> R<&'a Dach> {
    daecher(b).iter().find(|d| d.id == id).ok_or_else(|| "Das Dach fehlt.".into())
}

fn kennung_ok(id: &str) -> bool {
    (3..=72).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}
fn name_ok(t: &str) -> bool {
    !t.trim().is_empty() && t.chars().count() <= 40 && !t.chars().any(char::is_control)
}
fn ort_ok(p: Pt) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.x.abs() < 1e5 && p.y.abs() < 1e5
}
/// Trocken darf nicht schwerer sein als wassergesättigt.
fn lasten_ok(b: &Block, trocken: &str, nass: &str, was: &str) -> R<()> {
    match (b.wert(trocken), b.wert(nass)) {
        (Some(t), Some(n)) if t > n => {
            Err(format!("{was} · Die trockene Eigenlast ist größer als die wassergesättigte. Werte prüfen."))
        }
        _ => Ok(()),
    }
}

impl Feld {
    pub fn pruefen(&self) -> R<()> {
        if !kennung_ok(&self.id) {
            return Err("Die begrünte Fläche braucht eine gültige Kennung.".into());
        }
        if !name_ok(&self.name) {
            return Err("Einen Namen der Fläche mit höchstens 40 Zeichen eingeben.".into());
        }
        let n = &self.name;
        for ((_, lage), mm) in LAGEN.iter().zip(self.schichten.werte()) {
            if !(0.0..=2000.).contains(&mm) {
                return Err(format!("{n} · {lage}: Eine Dicke von 0 bis 2000 mm eingeben."));
            }
        }
        if self.schichten.substrat <= 0. {
            return Err(format!("{n} · Die Dicke des Substrats fehlt."));
        }
        if !self.umriss.is_empty() {
            if !(3..=64).contains(&self.umriss.len()) || !self.umriss.iter().all(|p| ort_ok(*p)) {
                return Err(format!("{n} · Der Umriss braucht 3 bis 64 Ecken."));
            }
            crate::platte::pruefe(&self.umriss).map_err(|e| format!("{n} · Umriss: {e}"))?;
        }
        if let Some(s) = self.schwellen {
            if !(0.2..=20.).contains(&s.abstand) || !(10.0..=500.).contains(&s.hoehe) || !(10.0..=500.).contains(&s.breite) {
                return Err(format!("{n} · Schubschwellen: Abstand 0,2 bis 20 m, Höhe und Breite 10 bis 500 mm eingeben."));
            }
        }
        self.angaben.pruefe(&FELD, n)?;
        if self.angaben.text(SPEICHERWAHL.0).is_some_and(|t| !SPEICHER.iter().any(|s| s.0 == t)) {
            return Err(format!("{n} · {}: „nicht enthalten“ oder „schon enthalten“ wählen.", SPEICHERWAHL.1));
        }
        lasten_ok(&self.angaben, "trocken", "nass", n)
    }
}
impl Durchdringung {
    pub fn pruefen(&self) -> R<()> {
        if !kennung_ok(&self.id) || !name_ok(&self.name) {
            return Err("Die Durchdringung braucht Kennung und Namen mit höchstens 40 Zeichen.".into());
        }
        let mass = 0.02..=30.;
        if !ort_ok(self.ort) || !mass.contains(&self.breite) || !mass.contains(&self.tiefe) {
            return Err(format!("{} · Breite und Tiefe zwischen 2 cm und 30 m eingeben.", self.name));
        }
        Ok(())
    }
}
impl Gruendach {
    pub fn neu(dach: &str) -> Self {
        Self {
            dach: dach.into(),
            felder: Vec::new(),
            kies: 0.,
            durchdringungen: Vec::new(),
            rand: None,
            angaben: Block::default(),
        }
    }
    pub fn ist_leer(&self) -> bool {
        *self == Self::neu(&self.dach)
    }
    fn pruefen(&self) -> R<()> {
        if self.felder.len() > 24 || self.durchdringungen.len() > 64 {
            return Err("Bis zu 24 begrünte Flächen und 64 Durchdringungen je Dach.".into());
        }
        if !(0.0..=500.).contains(&self.kies) {
            return Err("Kiesschüttung: Eine Dicke von 0 bis 500 mm eingeben.".into());
        }
        if self.rand.is_some_and(|r| !(10.0..=1000.).contains(&r.hoehe) || !(0.5..=300.).contains(&r.breite)) {
            return Err("Randprofil: Höhe 10 bis 1000 mm und Breite 0,5 bis 300 mm eingeben.".into());
        }
        for (i, f) in self.felder.iter().enumerate() {
            f.pruefen()?;
            if self.felder[..i].iter().any(|x| x.id == f.id) {
                return Err("Zwei begrünte Flächen haben dieselbe Kennung.".into());
            }
        }
        if self.felder.iter().filter(|f| f.umriss.is_empty()).count() > 1 {
            return Err("Nur eine Fläche kann das übrige Dach belegen. Weitere Flächen brauchen einen Umriss.".into());
        }
        for (i, x) in self.durchdringungen.iter().enumerate() {
            x.pruefen()?;
            if self.durchdringungen[..i].iter().any(|y| y.id == x.id) {
                return Err("Zwei Durchdringungen haben dieselbe Kennung.".into());
            }
        }
        self.angaben.pruefe(&DACH, "Gründach")?;
        lasten_ok(&self.angaben, "kies_trocken", "kies_nass", "Kies")
    }
}
/// Prüfung beim Laden und vor jeder Übernahme.
pub(crate) fn pruefen(gruendaecher: &[Gruendach], dachliste: &[Dach]) -> R<()> {
    for (i, g) in gruendaecher.iter().enumerate() {
        let d = dachliste.iter().find(|d| d.id == g.dach);
        let d = d.ok_or("Zu einer Begrünung fehlt das Dach.")?;
        if gruendaecher[..i].iter().any(|x| x.dach == g.dach) {
            return Err(format!("{} hat zwei Begrünungen.", d.name));
        }
        g.pruefen().map_err(|e| format!("{} · {e}", d.name))?;
    }
    Ok(())
}
