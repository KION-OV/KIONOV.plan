//! KOD-02 · Zuordnung von Fachbereichen und Projektdaten zu Fachmodellen.
//!
//! Dieses Modul kennt keine Fachmodule. Ein Paket mit eigenen Fachdaten trägt
//! nur den Namen seines Felds in `Book` in [`FELDER`] ein. Alles, was dort
//! fehlt, gehört zur Architektur. Damit bleibt auch ein vergessener Eintrag
//! unter genau einem Schreibrecht.

/// Ein Modell mit eigenem Revisionskopf und eigenem Schreibrecht.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Fachmodell {
    Architektur,
    Tragwerk,
    Elektro,
    Gebaeudetechnik,
}
impl Fachmodell {
    pub const ALLE: [Self; 4] = [
        Self::Architektur,
        Self::Tragwerk,
        Self::Elektro,
        Self::Gebaeudetechnik,
    ];
    /// Name in der Oberfläche.
    pub const fn titel(self) -> &'static str {
        match self {
            Self::Architektur => "Architektur",
            Self::Tragwerk => "Tragwerk",
            Self::Elektro => "Elektro",
            Self::Gebaeudetechnik => "Gebäudetechnik",
        }
    }
    /// Dauerhafte Kennung in der Projektdatei. Nicht ändern.
    pub const fn kennung(self) -> &'static str {
        match self {
            Self::Architektur => "architektur",
            Self::Tragwerk => "tragwerk",
            Self::Elektro => "elektro",
            Self::Gebaeudetechnik => "gebaeudetechnik",
        }
    }
    pub fn aus_kennung(text: &str) -> Option<Self> {
        Self::ALLE.into_iter().find(|f| f.kennung() == text)
    }
}

/// Fachbereiche der Anwendung. Mehrere Bereiche können ein Modell teilen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[allow(dead_code)] // Wird von den Fachpaketen nach und nach verwendet.
pub enum Fachbereich {
    Architektur,
    Fassade,
    Innenausbau,
    Barrierefreiheit,
    Brandschutz,
    Tragwerk,
    Elektro,
    Lueftung,
    Heizung,
    Sanitaer,
    Regenwasser,
    Leitungsnetz,
}
impl Fachbereich {
    /// Das Fachmodell, dessen Schreibrecht für diesen Bereich nötig ist.
    pub const fn fachmodell(self) -> Fachmodell {
        match self {
            Self::Architektur
            | Self::Fassade
            | Self::Innenausbau
            | Self::Barrierefreiheit
            | Self::Brandschutz => Fachmodell::Architektur,
            Self::Tragwerk => Fachmodell::Tragwerk,
            Self::Elektro => Fachmodell::Elektro,
            Self::Lueftung
            | Self::Heizung
            | Self::Sanitaer
            | Self::Regenwasser
            | Self::Leitungsnetz => Fachmodell::Gebaeudetechnik,
        }
    }
}

/// Feldname in `Book` → Fachbereich. Ein neues Fachpaket ergänzt eine Zeile.
/// Ein Eintrag ohne passendes Feld in `Book` hat keine Wirkung.
const FELDER: &[(&str, Fachbereich)] = &[
    ("tragwerk", Fachbereich::Tragwerk),
    ("network", Fachbereich::Leitungsnetz),
    ("aussenleitungen", Fachbereich::Leitungsnetz), // LAND-10
    ("kollisionen", Fachbereich::Leitungsnetz), // KOD-05
    ("elektro", Fachbereich::Elektro),
    ("lueftung", Fachbereich::Lueftung),
    ("heizung", Fachbereich::Heizung),
    ("sanitaer", Fachbereich::Sanitaer),
    ("trinkwasser", Fachbereich::Sanitaer),
    ("abwasser", Fachbereich::Sanitaer), // SAN-04
    ("strangschema", Fachbereich::Sanitaer), // SAN-06
    ("regenwasser", Fachbereich::Regenwasser),
    ("tragangaben", Fachbereich::Tragwerk), // STR-01
    ("tragannahmen", Fachbereich::Tragwerk), // STR-03/06
    ("tragwerksstand", Fachbereich::Tragwerk), // STR-13
];

/// Protokolle, die jede Bearbeitung mitführt. Sie brauchen kein eigenes
/// Schreibrecht und halten keine fremde Veröffentlichung auf.
// KOD-06: An einer Durchbruchsanfrage schreiben Technik, Tragwerk und
// Architektur mit. Die Öffnung selbst gehört zur Architektur.
// PLN-12: Ein Übergabepaket hält fest, was die Fächer schon veröffentlicht haben.
const BEGLEITEND: [&str; 4] = ["agent", "detailauftraege", "durchbruchsanfragen", "uebergaben"];

pub fn fuer_feld(feld: &str) -> Fachmodell {
    FELDER
        .iter()
        .find(|(name, _)| *name == feld)
        .map_or(Fachmodell::Architektur, |(_, bereich)| bereich.fachmodell())
}
pub fn begleitend(feld: &str) -> bool {
    BEGLEITEND.contains(&feld)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unbekanntes_und_altbestand_gehoeren_zur_architektur() {
        for feld in ["house", "walls", "types", "tech", "noch_nicht_vergeben", ""] {
            assert_eq!(fuer_feld(feld), Fachmodell::Architektur, "{feld}");
        }
        assert_eq!(fuer_feld("tragwerk"), Fachmodell::Tragwerk);
        assert_eq!(fuer_feld("network"), Fachmodell::Gebaeudetechnik);
        assert!(begleitend("agent") && !begleitend("tragwerk"));
    }
    #[test]
    fn kennungen_sind_eindeutig_und_umkehrbar() {
        for f in Fachmodell::ALLE {
            assert_eq!(Fachmodell::aus_kennung(f.kennung()), Some(f));
        }
        assert_eq!(Fachmodell::aus_kennung("Architektur"), None);
        for (i, (name, _)) in FELDER.iter().enumerate() {
            assert!(FELDER[i + 1..].iter().all(|(n, _)| n != name), "{name}");
            assert!(!begleitend(name));
        }
    }
    #[test]
    fn jeder_fachbereich_hat_genau_ein_modell() {
        assert_eq!(Fachbereich::Elektro.fachmodell(), Fachmodell::Elektro);
        for b in [
            Fachbereich::Lueftung,
            Fachbereich::Heizung,
            Fachbereich::Sanitaer,
            Fachbereich::Regenwasser,
            Fachbereich::Leitungsnetz,
        ] {
            assert_eq!(b.fachmodell(), Fachmodell::Gebaeudetechnik);
        }
        assert_eq!(
            Fachbereich::Brandschutz.fachmodell(),
            Fachmodell::Architektur
        );
    }
}
