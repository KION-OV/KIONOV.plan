//! Rechenregeln als austauschbares Profil. Jede Regel nennt ihren Beleg und
//! ihre Fundstelle. Nur Werte aus einem gelesenen amtlichen Text heißen
//! amtlich. Alles andere ist an der Zahl erkennbar.
use super::{Freiart, Wohnart, R};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

auswahl! {
    /// Wofür ein Profil gilt.
    Profilart {
        Grundflaeche => "Grundflächen und Rauminhalt",
        Wohnflaeche => "Wohnfläche",
    }
}
auswahl! {
    /// Herkunft einer Regel, vom stärksten zum schwächsten Beleg.
    Beleg {
        /// Im amtlichen Text gelesen.
        Amtlich => "amtlicher Text",
        /// Vom Büro eingetragen.
        Eigen => "eigene Angabe",
        /// Aus Auszügen und Fachseiten, Volltext nicht geprüft.
        Auszug => "Auszug, Volltext prüfen",
        /// Ohne Beleg. Das Programm rechnet mit einer genannten Annahme.
        Annahme => "offen, gerechnet mit Annahme",
        /// Ohne Beleg und ohne Wert.
        Offen => "offen, kein Wert",
    }
}
impl Beleg {
    /// Ist der Wert noch zu prüfen?
    pub fn zu_pruefen(self) -> bool {
        self >= Self::Auszug
    }
}
auswahl! {
    /// Einzelne Rechenregel eines Profils.
    Posten {
        Treppenoeffnung => "Treppenöffnung im oberen Geschoss",
        Luftraum => "Luftraum",
        Zuschlag => "Faktor auf die Wohnräume",
        HoeheVoll => "Volle Anrechnung ab lichter Höhe",
        HoeheTeil => "Teilweise Anrechnung ab lichter Höhe",
        AnteilTeil => "Anteil bei teilweiser Höhe",
        AnteilNiedrig => "Anteil darunter",
        Treppe => "Treppe mit mehr als drei Steigungen",
        Pfeiler => "Stütze oder Schornstein abziehen ab Querschnitt",
        Balkon => "Balkon",
        Loggia => "Loggia",
        Terrasse => "Terrasse",
        Dachgarten => "Dachgarten",
        Stellplatz => "Stellplatz im Freien",
        Arkade => "Arkade im Erdgeschoss",
        Wintergarten => "Wintergarten, unbeheizt",
        Schwimmbad => "Schwimmbad",
        Zubehoer => "Zubehörraum",
        Keller => "Keller",
        Dachboden => "Dachboden",
        DachbodenHoehe => "Dachboden zählt ab lichter Höhe",
        Garage => "Garage",
    }
}
impl Posten {
    pub fn fuer(self, art: Profilart) -> bool {
        matches!(self, Self::Treppenoeffnung | Self::Luftraum) == (art == Profilart::Grundflaeche)
    }
    pub fn einheit(self) -> &'static str {
        match self {
            Self::HoeheVoll | Self::HoeheTeil | Self::DachbodenHoehe => "m",
            Self::Pfeiler => "m²",
            _ => "",
        }
    }
    pub fn grenze(self) -> f64 {
        match self {
            Self::Zuschlag => 5.,
            Self::HoeheVoll | Self::HoeheTeil | Self::DachbodenHoehe | Self::Pfeiler => 10.,
            _ => 1.,
        }
    }
}
impl From<Freiart> for Posten {
    fn from(a: Freiart) -> Self {
        match a {
            Freiart::Balkon => Self::Balkon,
            Freiart::Loggia => Self::Loggia,
            Freiart::Terrasse => Self::Terrasse,
            Freiart::Dachgarten => Self::Dachgarten,
            Freiart::Stellplatz => Self::Stellplatz,
            Freiart::Arkade => Self::Arkade,
        }
    }
}
/// Regel für den Anteil einer Raumart. Wohnräume zählen allein nach Höhe.
pub(super) fn posten_von(a: Wohnart) -> Option<Posten> {
    Some(match a {
        Wohnart::Wohnraum => return None,
        Wohnart::Wintergarten => Posten::Wintergarten,
        Wohnart::Schwimmbad => Posten::Schwimmbad,
        Wohnart::Zubehoer => Posten::Zubehoer,
        Wohnart::Keller => Posten::Keller,
        Wohnart::Dachboden => Posten::Dachboden,
        Wohnart::Garage => Posten::Garage,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Regel {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wert: Option<f64>,
    /// Höchster zulässiger Anteil, wenn die Regel einen Spielraum lässt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoechstens: Option<f64>,
    pub beleg: Beleg,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fundstelle: String,
}
impl Regel {
    pub fn anzeige(&self, p: Posten) -> String {
        let Some(w) = self.wert else { return "offen".into() };
        match p.einheit() {
            "" if p == Posten::Zuschlag => format!("× {}", super::zahl(w, 2)),
            "" => format!("{} %", super::zahl(w * 100., 0)),
            e => format!("{} {e}", super::zahl(w, 2)),
        }
    }
}
/// Regel ohne Zahl, etwa was zu einer Fläche gehört.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grundsatz {
    pub text: String,
    pub beleg: Beleg,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fundstelle: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profil {
    pub schluessel: String,
    pub name: String,
    pub art: Profilart,
    /// Wie das Ergebnis heißt, etwa „Wohnfläche“.
    pub ergebnis: String,
    pub quelle: String,
    pub stand: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub regeln: BTreeMap<Posten, Regel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grundsaetze: Vec<Grundsatz>,
}
impl Profil {
    /// Sagt das Profil zu einem Posten nichts, ist er offen.
    pub fn regel(&self, p: Posten) -> &Regel {
        static LEER: Regel = Regel { wert: None, hoechstens: None, beleg: Beleg::Offen, fundstelle: String::new() };
        self.regeln.get(&p).unwrap_or(&LEER)
    }
    pub(super) fn pruefe(&self) -> R<()> {
        let gueltig = |s: &str| {
            (1..=40).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        };
        if !gueltig(&self.schluessel) {
            return Err("Der Profilschlüssel besteht aus Kleinbuchstaben, Ziffern und Bindestrichen.".into());
        }
        for (t, max, was) in [
            (&self.name, 60, "Name"),
            (&self.ergebnis, 40, "Bezeichnung des Ergebnisses"),
            (&self.quelle, 160, "Quelle"),
            (&self.stand, 60, "Stand"),
        ] {
            if t.trim().is_empty() || t.chars().count() > max || t.chars().any(char::is_control) {
                return Err(format!("Flächenprofil · {was} mit höchstens {max} Zeichen angeben."));
            }
        }
        if self.grundsaetze.len() > 40 || self.grundsaetze.iter().any(|g| g.text.chars().count() > 400) {
            return Err(format!("Flächenprofil {} · Zu viele oder zu lange Grundsätze.", self.name));
        }
        for (p, r) in &self.regeln {
            let wo = format!("Flächenprofil {} · {}", self.name, p.titel());
            if !p.fuer(self.art) {
                return Err(format!("{wo} gehört nicht zu diesem Profil."));
            }
            let bereich = |v: f64| (0. ..=p.grenze()).contains(&v);
            if r.wert.is_some_and(|v| !bereich(v)) || r.hoechstens.is_some_and(|v| !bereich(v)) {
                return Err(format!("{wo} liegt zwischen 0 und {}.", super::zahl(p.grenze(), 0)));
            }
            if r.hoechstens.is_some_and(|h| r.wert.is_none_or(|w| w > h)) {
                return Err(format!("{wo}: Der Wert liegt über dem Höchstwert."));
            }
            if r.wert.is_none() != (r.beleg == Beleg::Offen) {
                return Err(format!("{wo}: Ohne Wert ist die Regel offen, mit Wert braucht sie einen Beleg."));
            }
            if r.fundstelle.chars().count() > 240 || r.fundstelle.chars().any(char::is_control) {
                return Err(format!("{wo}: Die Fundstelle hat höchstens 240 Zeichen."));
            }
        }
        if self.art == Profilart::Grundflaeche {
            for p in [Posten::Treppenoeffnung, Posten::Luftraum] {
                if self.regel(p).wert.is_none() {
                    return Err(format!("Flächenprofil {} · {} braucht einen Wert.", self.name, p.titel()));
                }
            }
        }
        if let (Some(t), Some(v)) = (self.regel(Posten::HoeheTeil).wert, self.regel(Posten::HoeheVoll).wert) {
            if t > v {
                return Err(format!("Flächenprofil {} · Die Höhen stehen in falscher Reihenfolge.", self.name));
            }
        }
        Ok(())
    }
}

fn regel(wert: impl Into<Option<f64>>, beleg: Beleg, fundstelle: &str) -> Regel {
    Regel { wert: wert.into(), hoechstens: None, beleg, fundstelle: fundstelle.into() }
}
fn satz(text: &str, beleg: Beleg, fundstelle: &str) -> Grundsatz {
    Grundsatz { text: text.into(), beleg, fundstelle: fundstelle.into() }
}

pub(crate) const DIN277: &str = "din277-2021";
pub(crate) const WOFLV: &str = "woflv-2004";
pub(crate) const SUEDTIROL: &str = "suedtirol-konventional";

pub(crate) fn vorgabe(art: Profilart) -> &'static Profil {
    let key = match art {
        Profilart::Grundflaeche => DIN277,
        Profilart::Wohnflaeche => WOFLV,
    };
    eingebaut().iter().find(|p| p.schluessel == key).expect("Vorgabeprofil")
}

/// Mitgelieferte Profile. Der Stand gehört zum Profil, damit eine spätere
/// Fassung einen eigenen Schlüssel bekommt und alte Projekte gleich bleiben.
pub(crate) fn eingebaut() -> &'static [Profil] {
    static ALLE: OnceLock<Vec<Profil>> = OnceLock::new();
    ALLE.get_or_init(|| vec![din277(), woflv(), suedtirol()])
}

fn din277() -> Profil {
    use Beleg::{Annahme, Auszug};
    const FACH: &str = "Fachseiten zur Ausgabe 2021-08, Normtext nicht geprüft";
    Profil {
        schluessel: DIN277.into(),
        name: "DIN 277".into(),
        art: Profilart::Grundflaeche,
        ergebnis: "Grundflächen".into(),
        quelle: "DIN 277, nach Darstellungen auf Fachseiten".into(),
        stand: "Ausgabe 2021-08".into(),
        regeln: BTreeMap::from([
            (
                Posten::Treppenoeffnung,
                regel(1., Annahme, "Zählt mit dem Raum, in dem die Öffnung liegt. Im Normtext prüfen."),
            ),
            (Posten::Luftraum, regel(0., Annahme, "Ohne Boden keine Grundfläche. Im Normtext prüfen.")),
        ]),
        grundsaetze: vec![
            satz("Brutto-Grundfläche = Konstruktions-Grundfläche + Netto-Raumfläche", Auszug, FACH),
            satz("Netto-Raumfläche = Nutzungsfläche + Technikfläche + Verkehrsfläche", Auszug, FACH),
            satz("Die Brutto-Grundfläche reicht bis zur Außenseite der Außenwand mit Bekleidung.", Auszug, FACH),
            satz("Schächte zählen zur Brutto-Grundfläche.", Auszug, FACH),
            satz("Schachtflächen stehen in der Konstruktions-Grundfläche.", Annahme, "Zuordnung im Normtext prüfen"),
            satz("Balkone, Loggien und Dachterrassen stehen getrennt von den umschlossenen Flächen.", Auszug, FACH),
            satz("Räume ohne festgelegte Nutzung zählen zur Nutzungsfläche.", Auszug, FACH),
            satz("Flure in einer Wohnung zählen wie andere Flure zur Verkehrsfläche.", Annahme, "Je Raum änderbar"),
            satz("Treppenläufe zählen zur Flächenart des Raums, in dem sie liegen.", Annahme, "Je Raum änderbar"),
            satz(
                "Der Brutto-Rauminhalt reicht von der Unterseite der untersten Geschossplatte bis zur Oberseite von Dach oder Dachplatte. Dachüberstände, Gründung und Balkone zählen nicht.",
                Annahme,
                "Grenzen im Normtext prüfen",
            ),
        ],
    }
}

fn woflv() -> Profil {
    use Beleg::{Amtlich, Annahme, Offen};
    let mut regeln = BTreeMap::from([
        (Posten::Zuschlag, regel(1., Amtlich, "Kein Zuschlag vorgesehen")),
        (Posten::HoeheVoll, regel(2., Amtlich, "§ 4 Nr. 1")),
        (Posten::HoeheTeil, regel(1., Amtlich, "§ 4 Nr. 2")),
        (Posten::AnteilTeil, regel(0.5, Amtlich, "§ 4 Nr. 2")),
        (Posten::AnteilNiedrig, regel(0., Amtlich, "§ 4 nennt unter 1 m keine Anrechnung")),
        (Posten::Treppe, regel(0., Amtlich, "§ 3 Abs. 3 Nr. 2")),
        (Posten::Pfeiler, regel(0.1, Amtlich, "§ 3 Abs. 3 Nr. 1, bei mehr als 1,50 m Höhe")),
        (Posten::Wintergarten, regel(0.5, Amtlich, "§ 4 Nr. 3")),
        (Posten::Schwimmbad, regel(0.5, Amtlich, "§ 4 Nr. 3")),
        (Posten::Stellplatz, regel(None, Offen, "In der Verordnung nicht genannt")),
        (Posten::Arkade, regel(None, Offen, "In der Verordnung nicht genannt")),
        (Posten::DachbodenHoehe, regel(None, Offen, "Nicht genannt, Dachböden zählen nach § 2 Abs. 3 Nr. 1 nicht")),
    ]);
    for p in [Posten::Balkon, Posten::Loggia, Posten::Terrasse, Posten::Dachgarten] {
        let r = regel(0.25, Amtlich, "§ 4 Nr. 4: in der Regel ein Viertel, höchstens die Hälfte");
        regeln.insert(p, Regel { hoechstens: Some(0.5), ..r });
    }
    for p in [Posten::Zubehoer, Posten::Keller, Posten::Dachboden, Posten::Garage] {
        regeln.insert(p, regel(0., Amtlich, "§ 2 Abs. 3 Nr. 1, gehört nicht zur Wohnfläche"));
    }
    Profil {
        schluessel: WOFLV.into(),
        name: "Wohnflächenverordnung".into(),
        art: Profilart::Wohnflaeche,
        ergebnis: "Wohnfläche".into(),
        quelle: "Wohnflächenverordnung vom 25. November 2003, BGBl. I S. 2346".into(),
        stand: "in Kraft seit 1. Januar 2004".into(),
        regeln,
        grundsaetze: vec![
            satz("Gemessen wird im Lichten ab der Vorderkante der Wandbekleidung.", Amtlich, "§ 3 Abs. 1 und 2"),
            satz("Die Wanddicke im Modell enthält Putz und Bekleidung.", Annahme, "Im Projekt prüfen"),
            satz(
                "Türnischen zählen nicht. Fensternischen bis zum Boden und Flächen unter Treppen erfasst das Programm nicht.",
                Annahme,
                "§ 3 Abs. 3 Nr. 3 und 4, im Projekt prüfen",
            ),
            satz(
                "Bei Wintergärten und Schwimmbädern zählen zusätzlich die lichten Höhen.",
                Annahme,
                "Zusammenspiel von § 4 Nr. 1 bis 3 prüfen",
            ),
        ],
    }
}

fn suedtirol() -> Profil {
    use Beleg::{Annahme, Auszug, Offen};
    const ART2: &str = "Art. 2, nach Auszügen";
    let auszug = |v: f64, zusatz: &str| {
        regel(v, Auszug, &if zusatz.is_empty() { ART2.to_owned() } else { format!("{ART2}: {zusatz}") })
    };
    let mut regeln = BTreeMap::from([
        (Posten::Zuschlag, auszug(1.25, "Wohnfläche, um 25 % erhöht")),
        (Posten::Treppe, auszug(0., "Treppenaufgänge zählen nicht")),
        (Posten::Balkon, auszug(0.25, "")),
        (Posten::Loggia, auszug(0.5, "nicht beheizbare Loggien und Veranden")),
        (Posten::Wintergarten, auszug(0.5, "wie eine nicht beheizbare Veranda")),
        (Posten::Terrasse, auszug(0.15, "nur bei ausschließlicher Nutzung")),
        (Posten::Stellplatz, auszug(0.3, "")),
        (Posten::Arkade, auszug(0.25, "offene Arkaden im Erdgeschoss")),
        (Posten::Keller, auszug(0.3, "")),
        (Posten::Garage, auszug(0.6, "")),
        (Posten::Dachboden, auszug(0.3, "")),
        (Posten::DachbodenHoehe, auszug(1.5, "Teil mit mehr als 1,50 m lichter Höhe")),
    ]);
    for p in [
        Posten::HoeheVoll,
        Posten::HoeheTeil,
        Posten::AnteilTeil,
        Posten::AnteilNiedrig,
        Posten::Pfeiler,
        Posten::Dachgarten,
        Posten::Schwimmbad,
        Posten::Zubehoer,
    ] {
        regeln.insert(p, regel(None, Offen, "In den vorliegenden Auszügen nicht genannt"));
    }
    Profil {
        schluessel: SUEDTIROL.into(),
        name: "Südtirol, Konventionalfläche".into(),
        art: Profilart::Wohnflaeche,
        ergebnis: "Konventionalfläche".into(),
        quelle: "Dekret des Landeshauptmanns vom 15. Juli 1999, Nr. 42, Art. 2, nach Auszügen".into(),
        stand: "Fassung 17. Januar 2017, heutige Geltung offen".into(),
        regeln,
        grundsaetze: vec![
            satz(
                "Die Wohnfläche zählt ohne Wände, Türschwellen, Fensternischen und Treppenaufgänge.",
                Auszug,
                ART2,
            ),
            satz(
                "Unter Schrägen rechnet das Programm nur den Teil mit voller Geschosshöhe. Der Rest steht als offen daneben.",
                Annahme,
                "Regel im Volltext suchen",
            ),
        ],
    }
}
