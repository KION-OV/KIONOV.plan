//! LAND-14 · Ansätze einer Auflage: wie weit Dach, Giebel, Gebäudeecken,
//! Dachüberstand und Untergeschosse zählen.
//!
//! Jeder Ansatz trägt wie der Wert der Auflage Fundstelle, Stand und
//! Regelprofil. Anders als dort ist 0 eine gültige Angabe: Die Regel sagt dann
//! ausdrücklich, dass etwas nicht zählt. Fehlt der Ansatz, bleibt es offen.
use super::Art;
use crate::regelwerk::Regelwerk;
use crate::wegsuche::grenzwert::{Angabe, Grenzwert};
use serde::{Deserialize, Serialize};

type R<T> = Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Posten {
    Traufe,
    Giebel,
    Neigung,
    Ecken,
    Ueberstand,
    Unten,
}
impl Posten {
    pub(crate) const ALLE: [Self; 6] = [Self::Traufe, Self::Giebel, Self::Neigung, Self::Ecken, Self::Ueberstand, Self::Unten];
    /// Ansätze, die eine Auflage haben kann.
    pub(crate) fn fuer(art: Art) -> &'static [Self] {
        match art {
            Art::Abstandsflaeche => &[Self::Traufe, Self::Giebel, Self::Neigung, Self::Ecken],
            Art::Baugrenze | Art::Grenzabstand | Art::Wegerecht | Art::Schutzstreifen | Art::Grundflaechenzahl => &[Self::Ueberstand, Self::Unten],
            Art::Geschossflaechenzahl => &[Self::Unten],
            Art::Baulinie | Art::Hoehe => &[],
        }
    }
    /// Kennwort im Fachauftrag und im gespeicherten Projekt.
    pub(crate) fn kennung(self) -> &'static str {
        match self {
            Self::Traufe => "traufe",
            Self::Giebel => "giebel",
            Self::Neigung => "neigung",
            Self::Ecken => "ecken",
            Self::Ueberstand => "ueberstand",
            Self::Unten => "unten",
        }
    }
    pub(crate) fn kurz(self) -> &'static str {
        match self {
            Self::Traufe => "Traufseite",
            Self::Giebel => "Giebelseite",
            Self::Neigung => "Neigung",
            Self::Ecken => "Eckbogen",
            Self::Ueberstand => "Überstand",
            Self::Unten => "Keller",
        }
    }
    pub(crate) fn titel(self, art: Art) -> &'static str {
        match self {
            Self::Traufe => "Anteil der Dachhöhe an der Traufseite",
            Self::Giebel => "Anteil der Giebelhöhe an der Giebelseite",
            Self::Neigung => "Dachanteile gelten bis zur Neigung in °",
            Self::Ecken => "Radius der Eckbögen als Anteil der Tiefe",
            Self::Ueberstand => "Dachüberstand außer Betracht bis in m",
            Self::Unten => match art {
                Art::Grenzabstand => "Untergeschosse, Mindestabstand in m",
                Art::Wegerecht => "Untergeschosse, ganze Breite in m",
                Art::Schutzstreifen => "Untergeschosse, Breite je Seite in m",
                Art::Grundflaechenzahl => "Untergeschosse, Anteil der Fläche neben dem Haus",
                _ => "Untergeschosse, Anteil der Fläche",
            },
        }
    }
    /// Größte sinnvolle Angabe. Sie fängt Tippfehler ab und ist keine
    /// Anforderung.
    fn max(self, art: Art) -> f64 {
        match self {
            Self::Traufe | Self::Giebel | Self::Ecken => 1.,
            Self::Neigung => 90.,
            Self::Ueberstand => 10.,
            Self::Unten => match art {
                Art::Grenzabstand | Art::Wegerecht | Art::Schutzstreifen => 1000.,
                _ => 1.,
            },
        }
    }
}

/// Zahl mit Quelle, auch 0.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Ansatz(Grenzwert);
impl Ansatz {
    pub(crate) fn binden(a: &Angabe, r: &Regelwerk) -> R<Self> {
        // Grenzwerte sind immer größer als 0. Hier zählt nur ihre Quelle.
        let mut g = Angabe { wert: 1., ..a.clone() }.binden(r)?;
        g.wert = a.wert;
        Ok(Self(g))
    }
    pub(crate) fn wert(&self) -> f64 {
        self.0.wert
    }
    pub(crate) fn quelle(&self) -> &Grenzwert {
        &self.0
    }
    /// EUR-08: Verweis auf eine andere Ausgabe derselben Grundlage.
    pub(super) fn quelle_mut(&mut self) -> &mut Grenzwert {
        &mut self.0
    }
    pub(super) fn pruefen(&self, posten: Posten, art: Art) -> R<()> {
        if !Posten::fuer(art).contains(&posten) {
            return Err(format!("{} hat keinen Ansatz „{}“.", art.titel(), posten.kurz()));
        }
        Grenzwert { wert: 1., ..self.0.clone() }.pruefe()?;
        let max = posten.max(art);
        if !(0.0..=max).contains(&self.0.wert) {
            return Err(format!("{}: Eine Zahl von 0 bis {max} angeben.", posten.titel(art)));
        }
        Ok(())
    }
    /// Gültiger Ansatz oder der Grund, warum er nicht mehr gilt.
    pub(super) fn gueltig(&self, r: &Regelwerk, was: &str) -> R<f64> {
        self.0.gilt(r).map_err(|e| format!("{was}: {e}"))?;
        Ok(self.0.wert)
    }
}

/// Form der Abstandsfläche vor einem Giebel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Giebelform {
    /// Die Tiefe folgt der Giebellinie.
    Verlauf,
    /// Die Höhe am First gilt über die ganze Breite.
    Voll,
}
impl Giebelform {
    pub(crate) const ALLE: [Self; 2] = [Self::Verlauf, Self::Voll];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Verlauf => "Tiefe folgt der Giebellinie",
            Self::Voll => "Firsthöhe gilt über die ganze Breite",
        }
    }
}
