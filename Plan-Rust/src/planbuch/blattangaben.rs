//! PLN-18 · Was eine Zeichnung für Legende, Aufbautenliste und Prüfung vor
//! der Ausgabe mitliefert. Alles hier ist abgeleitet und wird nie gespeichert.
//!
//! Ein Ausführungsblatt füllt [`Blattangaben`] beim Zeichnen mit dem, was es
//! wirklich geschrieben hat. Die Prüfung in [`super::vorpruefung`] liest die
//! Sollwerte selbst aus dem Modell und vergleicht. Deshalb hier nie Werte
//! eintragen, die nicht auf dem Blatt stehen.
use crate::{kern::Pt, planblatt::Drawing, text::schild::Abbildung};
use eframe::egui::Pos2;

/// Größe eines Legendenfelds in mm. Muster reichen von 0/0 bis hierher.
pub(crate) const MUSTERFELD: [f32; 2] = [10., 5.];

#[derive(Clone, Default)]
pub(crate) struct Blattangaben {
    /// Gesetzt bei einem Grundriss oder Rohbauplan. Mit `raeume` oder mit
    /// Einträgen in `oeffnungen` sucht die Prüfung jede Wand und jede Öffnung
    /// des Geschosses in den Angaben unten. Sonst gilt allein `zu_messen`.
    pub grundriss: Option<Grundriss>,
    /// Zeichnung ohne eigene Maße, etwa ein Schema oder eine Liste.
    pub ohne_masse: bool,
    pub legende: Vec<Legende>,
    pub aufbauten: Vec<Aufbau>,
    pub ketten: Vec<Kette>,
    /// Kanten, die ein Maß brauchen. Für Schnitte, Fundamente, Anschlüsse
    /// und alles, was die Prüfung nicht selbst aus dem Grundriss liest.
    pub zu_messen: Vec<Messstelle>,
    pub oeffnungen: Vec<Oeffnungsangabe>,
    pub raeume: Vec<Raumangabe>,
    /// Gezeigter Teil des Gebäudes für die kleine Übersicht. Ohne Angabe
    /// gilt das ganze Geschoss aus `grundriss`.
    pub bereich: Option<Bereich>,
    /// Eigene Befunde des Zeichners, etwa ein unbekannter Baustoff.
    pub befunde: Vec<Befund>,
}
/// Bezug eines Grundrisses zum Modell.
#[derive(Clone, Copy)]
pub(crate) struct Grundriss {
    pub ebene: usize,
    /// Modellmeter in Papiermillimeter der Zeichnung.
    pub abbildung: Abbildung,
    /// Stehen Raumangaben mit Aufbauten auf dem Blatt? Ein Rohbauplan zeigt
    /// keine und meldet sie deshalb nicht als fehlend.
    pub raeume: bool,
}

/// Was die Übersicht hervorhebt, in Modellmetern.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Bereich {
    Flaeche { ebene: usize, ring: Vec<Pt> },
    Schnitt(Pt, Pt),
    /// 0 Süd, 1 West, 2 Nord, 3 Ost wie bei `Source::Elevation`.
    Ansicht(u8),
}

/// Abschnitt der Legende, in dieser Reihenfolge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Gruppe {
    Schraffur,
    Linie,
    Zeichen,
    Kuerzel,
}
/// Zeile der Legende. Gleiche Schlüssel stehen einmal auf dem Blatt.
#[derive(Clone)]
pub(crate) struct Legende {
    pub gruppe: Gruppe,
    /// Dauerhaft und eindeutig, etwa `beton` oder `BRH`. Bei einem Kürzel
    /// steht der Schlüssel selbst auf dem Blatt.
    pub schluessel: String,
    pub text: String,
    /// Muster im [`MUSTERFELD`]. Kürzel brauchen keines.
    pub muster: Option<Drawing>,
}
impl Legende {
    pub fn kuerzel(kuerzel: impl Into<String>, text: impl Into<String>) -> Self {
        Self { gruppe: Gruppe::Kuerzel, schluessel: kuerzel.into(), text: text.into(), muster: None }
    }
    pub fn muster(gruppe: Gruppe, schluessel: impl Into<String>, text: impl Into<String>, muster: Drawing) -> Self {
        Self { gruppe, schluessel: schluessel.into(), text: text.into(), muster: Some(muster) }
    }
}
/// Aufbau eines Bauteils, von außen nach innen oder von oben nach unten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Aufbau {
    /// Etwa `AW 01`.
    pub kuerzel: String,
    pub name: String,
    pub schichten: Vec<Schicht>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Schicht {
    pub name: String,
    /// Dicke in Metern. Ohne Angabe steht „offen“ auf dem Blatt.
    pub dicke: Option<f64>,
}

/// Eine gezeichnete Maßkette.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kette {
    /// Für Meldungen, etwa `Außen Süd, Öffnungen`.
    pub name: String,
    /// Messrichtung als Einheitsvektor. Höhenketten nutzen (0, 1).
    pub richtung: Pt,
    pub stationen: Vec<Station>,
    /// Geschriebenes Maß je Feld, eines weniger als Stationen. `None`, wenn
    /// dort keine Zahl steht.
    pub masse: Vec<Option<Mass>>,
    /// Geschriebenes Gesamtmaß über dieselbe Strecke, sofern vorhanden.
    pub gesamt: Option<Mass>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Station {
    /// Lage entlang der Richtung in Metern: `p.x * r.x + p.y * r.y`.
    pub bei: f64,
    /// Bauteile, deren Kante hier liegt.
    pub teile: Vec<u32>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mass {
    /// Der geschriebene Wert in Metern, nach dem Runden.
    pub wert: f64,
    pub ort: Pos2,
}
/// Eine Kante, die in einer Kette stehen muss.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Messstelle {
    /// Etwa `Fundament 12, linke Kante`.
    pub was: String,
    pub richtung: Pt,
    pub bei: f64,
    pub teil: u32,
    pub ort: Pos2,
    pub ziel: Option<Ziel>,
}
/// Was an einer Öffnung geschrieben steht, in Metern. `None` heißt: Die
/// Angabe fehlt auf dem Blatt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Oeffnungsangabe {
    pub id: u32,
    pub ort: Pos2,
    pub breite: Option<f64>,
    pub hoehe: Option<f64>,
    /// Wie geschrieben, ab Fertigfußboden oder ab Rohdecke. Bei Türen ohne
    /// Bedeutung.
    pub bruestung: Option<f64>,
}
/// Kürzel der Aufbauten am Raum. `None` heißt: Der Aufbau ist offen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raumangabe {
    /// Schlüssel aus dem Raumbuch.
    pub schluessel: String,
    pub name: String,
    pub ort: Pos2,
    pub boden: Option<String>,
    pub wand: Option<String>,
    pub decke: Option<String>,
}

/// Wohin ein Befund im Modell führt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ziel {
    Bauteil { ebene: usize, id: u32 },
    Raum { ebene: usize, schluessel: String },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Befundart {
    /// Eine Kante steht in keiner Maßkette.
    Mass,
    /// Eine Kette ergibt nicht ihr Gesamtmaß.
    Kette,
    /// Breite, Höhe oder Brüstung fehlt oder weicht vom Modell ab.
    Oeffnung,
    Baustoff,
    /// Raum oder Bauteil ohne Aufbau.
    Aufbau,
    Verweis,
    Schrift,
    /// Jede andere fehlende Angabe.
    Angabe,
}
/// Offener Punkt vor der Ausgabe.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub art: Befundart,
    pub text: String,
    /// Stelle in den Koordinaten der Zeichnung.
    pub ort: Option<Pos2>,
    pub ziel: Option<Ziel>,
}
impl Befund {
    pub fn neu(art: Befundart, text: impl Into<String>, ort: Option<Pos2>, ziel: Option<Ziel>) -> Self {
        Self { art, text: text.into(), ort, ziel }
    }
}
