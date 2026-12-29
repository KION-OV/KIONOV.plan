//! EUR-08 · Grundlagen für Gemeinde und Grundstück.
//!
//! Bauordnung, Bebauungsplan, Grundstücksgrenzen, Auflagen und Bescheid sind
//! Regelprofile mit einer [`Grundlagenart`]. Fundstelle, Ausgabe, Gültigkeit
//! und Gebiet stehen damit nur einmal im Projekt. Fachangaben verweisen mit
//! einer [`Bindung`] darauf und sind veraltet, sobald eine andere Ausgabe
//! gewählt oder der Inhalt geändert ist.
use super::*;
use crate::rechnung::Methode;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Grundlagenart {
    #[default]
    Bauordnung,
    Bebauungsplan,
    Grenzen,
    Auflage,
    Bescheid,
}
impl Grundlagenart {
    pub(crate) const ALLE: [Self; 5] = [
        Self::Bauordnung,
        Self::Bebauungsplan,
        Self::Grenzen,
        Self::Auflage,
        Self::Bescheid,
    ];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Bauordnung => "Bauordnung",
            Self::Bebauungsplan => "Bebauungsplan",
            Self::Grenzen => "Grundstücksgrenzen",
            Self::Auflage => "Auflage",
            Self::Bescheid => "Bescheid",
        }
    }
    pub(crate) fn kennung(self) -> &'static str {
        match self {
            Self::Bauordnung => "bauordnung",
            Self::Bebauungsplan => "bebauungsplan",
            Self::Grenzen => "grenzen",
            Self::Auflage => "auflage",
            Self::Bescheid => "bescheid",
        }
    }
    /// Wozu die Grundlage dient, ohne Fachwissen verständlich.
    pub(crate) fn erklaerung(self) -> &'static str {
        match self {
            Self::Bauordnung => "Allgemeine Regeln für das Bauen, zum Beispiel Abstände zur Grenze.",
            Self::Bebauungsplan => "Was die Gemeinde an dieser Stelle zulässt, zum Beispiel Höhe und bebaute Fläche.",
            Self::Grenzen => "Woher der Verlauf der Grundstücksgrenzen stammt.",
            Self::Auflage => "Besondere Pflichten für ein Grundstück, zum Beispiel ein Wegerecht oder ein Schutzstreifen.",
            Self::Bescheid => "Entscheidung der Behörde, zum Beispiel über eine Ausnahme.",
        }
    }
    /// Nächster Schritt, wenn sie fehlt.
    pub(crate) fn fehlt(self) -> &'static str {
        match self {
            Self::Bauordnung => "Bei der Gemeinde oder im Planungsbüro nach der geltenden Ausgabe fragen.",
            Self::Bebauungsplan => "Bei der Gemeinde fragen, welcher Plan hier gilt.",
            Self::Grenzen => "Quelle und Datum des Katasterauszugs eintragen.",
            Self::Auflage => "Nachfragen, ob Rechte, Leitungen oder Schutzgebiete das Grundstück betreffen.",
            Self::Bescheid => "Eintragen, sobald eine Entscheidung vorliegt.",
        }
    }
    /// Ohne diese Grundlage lässt sich kein Grundstück beurteilen.
    pub(crate) fn noetig(self) -> bool {
        matches!(self, Self::Bauordnung | Self::Bebauungsplan | Self::Grenzen)
    }
    /// Üblicher Geltungsbereich als Vorschlag für die Eingabe.
    pub(crate) fn geltung(self) -> Geltung {
        match self {
            Self::Bauordnung => Geltung::Region,
            Self::Bebauungsplan | Self::Grenzen => Geltung::Gemeinde,
            Self::Auflage | Self::Bescheid => Geltung::Flurstueck,
        }
    }
}

/// Wie weit eine Grundlage reicht. Die Namen stehen im Projektbezug.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Geltung {
    Land,
    Region,
    #[default]
    Gemeinde,
    Flurstueck,
}
impl Geltung {
    pub(crate) const ALLE: [Self; 4] = [
        Self::Land,
        Self::Region,
        Self::Gemeinde,
        Self::Flurstueck,
    ];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Land => "Im ganzen Land",
            Self::Region => "In der Region",
            Self::Gemeinde => "In der Gemeinde",
            Self::Flurstueck => "Nur für ein Flurstück",
        }
    }
}

/// Eingabe einer Grundlage, gleich für Oberfläche und Agent. Lücken sind
/// erlaubt, damit bleibt die Prüfung offen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Grundlage {
    pub art: Grundlagenart,
    /// Kennung einer vorhandenen Grundlage für eine neue Ausgabe. Leer legt
    /// eine neue Grundlage an.
    pub kennung: String,
    pub titel: String,
    pub stelle: String,
    pub fundstelle: String,
    pub ausgabe: String,
    pub gueltig_ab: String,
    pub gueltig_bis: String,
    pub geltung: Geltung,
    pub flurstueck: String,
    pub verantwortlich: Verantwortlich,
}

fn kurzname(t: &str) -> String {
    let mut out = String::new();
    for c in t.trim().to_lowercase().chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let kurz: String = out.chars().take(24).collect();
    kurz.trim_end_matches('-').to_owned()
}

impl Grundlage {
    /// Eingabe zu einer vorhandenen Grundlage, etwa für eine neue Ausgabe.
    pub(crate) fn aus(p: &RuleProfile) -> Self {
        let g = &p.gebiet;
        Self {
            art: p.art.unwrap_or_default(),
            kennung: p.kennung.clone(),
            titel: p.titel.clone(),
            stelle: p.quelle.stelle.clone(),
            fundstelle: p.quelle.fundstelle.clone(),
            ausgabe: p.fassung.clone(),
            gueltig_ab: p.gueltig_ab.clone(),
            gueltig_bis: p.gueltig_bis.clone(),
            geltung: if !leer(&g.grundstueck) {
                Geltung::Flurstueck
            } else if !leer(&g.gemeinde) {
                Geltung::Gemeinde
            } else if !leer(&g.region) {
                Geltung::Region
            } else {
                Geltung::Land
            },
            flurstueck: g.grundstueck.clone(),
            verantwortlich: p.verantwortlich.clone(),
        }
    }

    fn gebiet(&self, ort: &Gebiet) -> R<Gebiet> {
        if leer(&ort.land) {
            return Err("Zuerst eintragen, in welcher Gemeinde das Grundstück liegt.".into());
        }
        let mut g = Gebiet {
            land: ort.land.clone(),
            ..Default::default()
        };
        if self.geltung != Geltung::Land {
            g.region = ort.region.clone();
        }
        if matches!(self.geltung, Geltung::Gemeinde | Geltung::Flurstueck) {
            g.gemeinde = ort.gemeinde.clone();
        }
        if self.geltung == Geltung::Flurstueck {
            g.grundstueck = self.flurstueck.trim().into();
        }
        let fehlt = match self.geltung {
            Geltung::Region if leer(&g.region) => "die Region",
            Geltung::Gemeinde | Geltung::Flurstueck if leer(&g.gemeinde) => "die Gemeinde",
            Geltung::Flurstueck if leer(&g.grundstueck) => "das Flurstück",
            _ => return Ok(g),
        };
        Err(format!("Für den Geltungsbereich fehlt {fehlt}."))
    }

    /// Kennung der neuen oder vorhandenen Grundlage.
    fn zielkennung(&self, r: &Regelwerk, gebiet: &Gebiet) -> R<String> {
        let vorhanden = |k: &str| r.profile.iter().rev().find(|p| p.kennung == k);
        if self.kennung.is_empty() {
            let mut k = format!("{}-{}", self.art.kennung(), kurzname(&self.titel));
            if !leer(&gebiet.grundstueck) {
                k = format!("{k}-{}", kurzname(&gebiet.grundstueck));
            }
            if vorhanden(&k).is_some() {
                return Err(format!(
                    "{} „{}“ gibt es schon. Dort eine neue Ausgabe eintragen oder einen anderen Namen wählen.",
                    self.art.titel(),
                    self.titel.trim()
                ));
            }
            return Ok(k);
        }
        let alt = vorhanden(&self.kennung)
            .ok_or_else(|| format!("Grundlage {} ist nicht vorhanden.", self.kennung))?;
        if alt.art != Some(self.art) {
            return Err(format!(
                "„{}“ ist als {} eingetragen.",
                alt.titel,
                alt.art.map_or("Regelprofil", Grundlagenart::titel)
            ));
        }
        // Ein Bescheid darf nicht unbemerkt auf ein anderes Flurstück
        // übergehen.
        if alt.gebiet.grundstueck != gebiet.grundstueck {
            return Err("Für ein anderes Flurstück eine eigene Grundlage anlegen.".into());
        }
        Ok(alt.kennung.clone())
    }

    /// Regelprofil zu dieser Eingabe. PLAN trägt nur ein, was feststeht: Es
    /// wird auf die Quelle verwiesen und kein Text übernommen.
    pub(crate) fn profil(&self, r: &Regelwerk) -> R<RuleProfile> {
        if leer(&self.titel) || leer(&self.ausgabe) {
            return Err("Name und Ausgabe der Grundlage angeben.".into());
        }
        let gebiet = self.gebiet(&r.bezug.gebiet)?;
        let text = |t: &str| t.trim().to_owned();
        let p = RuleProfile {
            kennung: self.zielkennung(r, &gebiet)?,
            fassung: text(&self.ausgabe),
            titel: text(&self.titel),
            thema: self.art.titel().into(),
            quelle: Quelle {
                bezeichnung: text(&self.titel),
                stelle: text(&self.stelle),
                fundstelle: text(&self.fundstelle),
            },
            lizenz: Lizenz {
                status: Lizenzstatus::NurVerweis,
                nachweis: "Nur Fundstelle und Ausgabe eingetragen, kein Text übernommen".into(),
            },
            gebiet,
            gueltig_ab: text(&self.gueltig_ab),
            gueltig_bis: text(&self.gueltig_bis),
            pruefmethode: Some(Methode {
                name: "Vergleich der Hauslage mit den eingetragenen Werten".into(),
                version: 1,
            }),
            verantwortlich: Verantwortlich {
                name: text(&self.verantwortlich.name),
                rolle: text(&self.verantwortlich.rolle),
            },
            art: Some(self.art),
            ..Default::default()
        };
        p.pruefe()?;
        Ok(p)
    }

    /// Eintragen und für das Projekt wählen. Zusammen ein Rücknahmeschritt.
    pub(crate) fn vorgaenge(&self, r: &Regelwerk) -> R<Vec<Vorgang>> {
        let p = self.profil(r)?;
        let (kennung, fassung) = (p.kennung.clone(), p.fassung.clone());
        let mut out = Vec::new();
        // Unverändert Eingetragenes muss nur noch gewählt werden.
        if r.profil(&kennung, &fassung)
            .is_none_or(|alt| alt.inhalt() != p.inhalt())
        {
            out.push(Vorgang::Aufnehmen {
                profil: Box::new(p),
            });
        }
        if r.auswahl.get(&kennung) != Some(&fassung) {
            out.push(Vorgang::Waehlen { kennung, fassung });
        }
        if out.is_empty() {
            return Err("Diese Grundlage ist bereits genau so eingetragen.".into());
        }
        Ok(out)
    }
}

/// Verweis auf genau eine Ausgabe einer Grundlage.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bindung {
    pub profil: String,
    pub fassung: String,
    /// Anfang der Inhaltsprüfsumme beim Eintragen.
    pub inhalt: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Bindungsstand {
    Aktuell,
    /// Andere Ausgabe gewählt oder Inhalt geändert.
    Veraltet(String),
    Fehlt(String),
}
impl Bindung {
    /// Verweist auf die gewählte Ausgabe.
    pub(crate) fn an(r: &Regelwerk, kennung: &str) -> R<Self> {
        let p = r
            .auswahl
            .get(kennung)
            .and_then(|f| r.profil(kennung, f))
            .ok_or_else(|| format!("Grundlage „{kennung}“ ist im Projekt nicht gewählt."))?;
        Ok(Self {
            profil: p.kennung.clone(),
            fassung: p.fassung.clone(),
            inhalt: p.inhalt()[..16].into(),
        })
    }
    pub(crate) fn pruefe(&self) -> R<()> {
        if leer(&self.profil) || leer(&self.fassung) || self.inhalt.len() != 16 {
            return Err("Der Verweis auf die Grundlage ist unvollständig.".into());
        }
        Ok(())
    }
    pub(crate) fn profil_in<'a>(&self, r: &'a Regelwerk) -> Option<&'a RuleProfile> {
        r.profil(&self.profil, &self.fassung)
    }
    /// Name für Meldungen, möglichst der Titel statt der Kennung.
    pub(crate) fn name(&self, r: &Regelwerk) -> String {
        r.profile
            .iter()
            .find(|p| p.kennung == self.profil)
            .map_or_else(|| self.profil.clone(), |p| p.titel.clone())
    }
    pub(crate) fn stand(&self, r: &Regelwerk) -> Bindungsstand {
        let name = self.name(r);
        match r.auswahl.get(&self.profil) {
            None => Bindungsstand::Fehlt(format!("„{name}“ ist im Projekt nicht gewählt")),
            Some(f) if *f != self.fassung => Bindungsstand::Veraltet(format!(
                "Eingetragen nach „{name}“, Ausgabe {}. Gewählt ist jetzt Ausgabe {f}",
                self.fassung
            )),
            Some(_) => match self.profil_in(r) {
                Some(p) if p.inhalt().starts_with(&self.inhalt) => Bindungsstand::Aktuell,
                Some(_) => Bindungsstand::Veraltet(format!(
                    "Die Angaben zu „{name}“, Ausgabe {}, wurden seit dem Eintragen geändert",
                    self.fassung
                )),
                None => Bindungsstand::Fehlt(format!("„{name}“ fehlt im Projekt")),
            },
        }
    }
}

impl RuleProfile {
    /// Warum dieses Profil für die Flurstücke keine belegte Grundlage ist:
    /// unvollständige Quelle, anderes Gebiet oder am Stichtag nicht gültig.
    /// Lizenz und fachliche Prüfung zählen erst bei der Freigabe.
    pub(crate) fn luecken(&self, bezug: &Projektbezug, flurstuecke: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let andere: Vec<&str> = flurstuecke
            .iter()
            .filter(|f| !self.fuer_flurstueck(f))
            .map(String::as_str)
            .collect();
        if !andere.is_empty() {
            out.push(format!(
                "„{}“ gilt nur für {}, nicht für {}",
                self.titel,
                self.gebiet.grundstueck.trim(),
                andere.join(", ")
            ));
        }
        // Das Flurstück ist oben geprüft. Hier zählt der Rest des Gebiets.
        let mut b = bezug.clone();
        b.gebiet.grundstueck = self.gebiet.grundstueck.clone();
        for s in self.sperren(&b) {
            if matches!(s.grund, Grund::Quelle | Grund::Gebiet | Grund::Gueltigkeit) {
                out.push(format!("„{}“: {}", self.titel, s.text.trim_end_matches('.')));
            }
        }
        out
    }
    /// Gilt das Profil auf diesem Flurstück? Ohne eigene Angabe überall im
    /// übrigen Gebiet.
    pub(crate) fn fuer_flurstueck(&self, kennung: &str) -> bool {
        let g = self.gebiet.grundstueck.trim();
        g.is_empty() || g.to_lowercase() == kennung.trim().to_lowercase()
    }
}

impl crate::app::Plan {
    /// Trägt eine Grundlage ein und wählt sie. Oberfläche und Agent nutzen
    /// denselben Weg.
    pub(crate) fn grundlage_eintragen(&mut self, g: &Grundlage) -> R<String> {
        self.grundlage_pruefen(g)?;
        let v = g.vorgaenge(&self.book.regelwerk)?;
        self.regelwerk_ausfuehren(&v)
    }
    /// Ein genanntes Flurstück muss es im aktuellen Stand geben.
    pub(crate) fn grundlage_pruefen(&self, g: &Grundlage) -> R<()> {
        if g.geltung != Geltung::Flurstueck || leer(&g.flurstueck) {
            return Ok(());
        }
        let stand = match self.book.site.grundstueck.as_deref() {
            Some(l) => l.parzellen()?,
            None => vec![],
        };
        let name = g.flurstueck.trim();
        if stand.iter().any(|p| p.flurstueck.kennung == name) {
            Ok(())
        } else {
            Err(format!(
                "Flurstück {name} ist im Kataster des Projekts nicht vorhanden."
            ))
        }
    }
}
