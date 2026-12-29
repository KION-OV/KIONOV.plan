//! Regelprofil als Verweis auf ein Regelwerk. Warum ein Profil die fachliche
//! Freigabe sperrt, steht in [`sperren`].
use super::*;
use crate::ausgabe::date_ok;
use crate::rechnung::{pruefsumme, Methode, Regelversion};

mod sperren;
pub(crate) use sperren::{Grund, Sperre};

/// Fundstelle des Regelwerks. Nur der Verweis, kein Auszug.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Quelle {
    pub bezeichnung: String,
    /// Herausgebende Stelle.
    pub stelle: String,
    /// Abschnitt, Aktenzeichen oder Adresse zum Nachschlagen.
    pub fundstelle: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Lizenzstatus {
    #[default]
    Ungeklaert,
    /// Frei nutzbar, etwa eine amtliche Veröffentlichung.
    Frei,
    /// Nutzungsrecht liegt vor.
    Lizenziert,
    /// Nur der Verweis wird verwendet, kein Inhalt übernommen.
    NurVerweis,
    Untersagt,
}
impl Lizenzstatus {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Ungeklaert => "Ungeklärt",
            Self::Frei => "Frei nutzbar",
            Self::Lizenziert => "Nutzungsrecht vorhanden",
            Self::NurVerweis => "Nur Verweis",
            Self::Untersagt => "Nutzung untersagt",
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Lizenz {
    pub status: Lizenzstatus,
    /// Womit der Status belegt ist, etwa Lizenznummer oder Nutzungshinweis.
    pub nachweis: String,
}

/// Räumlicher Geltungsbereich vom Land bis zum Grundstück. Leere untere
/// Ebenen bedeuten „im ganzen darüberliegenden Gebiet“.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Gebiet {
    pub land: String,
    pub region: String,
    pub gemeinde: String,
    pub grundstueck: String,
}
impl Gebiet {
    fn ebenen(&self) -> [&str; 4] {
        [
            self.land.trim(),
            self.region.trim(),
            self.gemeinde.trim(),
            self.grundstueck.trim(),
        ]
    }
    pub fn text(&self) -> String {
        self.ebenen()
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
    /// Gilt eine Regel dieses Gebiets im Projektgebiet? Jede genannte Ebene
    /// muss übereinstimmen. Eine Region gilt so nie für ihre Nachbarregion.
    pub fn umfasst(&self, projekt: &Gebiet) -> bool {
        !leer(&self.land)
            && self
                .ebenen()
                .into_iter()
                .zip(projekt.ebenen())
                .all(|(a, b)| a.is_empty() || a.to_lowercase() == b.to_lowercase())
    }
    fn pruefe(&self) -> R<()> {
        if self.ebenen().into_iter().any(|t| !kurz(t, 96)) {
            return Err("Gebietsangaben auf 96 Zeichen ohne Zeilenumbruch begrenzen.".into());
        }
        let mut luecke = false;
        for t in self.ebenen() {
            if t.is_empty() {
                luecke = true;
            } else if luecke {
                return Err("Beim Gebiet fehlt die übergeordnete Ebene.".into());
            }
        }
        Ok(())
    }
}

/// Wofür das Projekt seine Regeln braucht: Ort und Stichtag, etwa das Datum
/// der Einreichung.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Projektbezug {
    pub gebiet: Gebiet,
    pub stichtag: String,
}
impl Projektbezug {
    pub fn pruefe(&self) -> R<()> {
        self.gebiet.pruefe()?;
        datum_oder_leer(&self.stichtag, "Stichtag")
    }
    pub fn text(&self) -> String {
        let gebiet = self.gebiet.text();
        format!(
            "{}  ·  Stichtag {}",
            if gebiet.is_empty() {
                "Gebiet offen"
            } else {
                gebiet.as_str()
            },
            if self.stichtag.is_empty() {
                "offen"
            } else {
                self.stichtag.as_str()
            }
        )
    }
}

/// Abweichung von der Regel. Ohne Beleg sperrt sie die Freigabe.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Ausnahme {
    pub gegenstand: String,
    pub begruendung: String,
    pub beleg: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Verantwortlich {
    pub name: String,
    pub rolle: String,
}

/// Fachliche Prüfung des Profils. `inhalt` ist die Prüfsumme des geprüften
/// Profils. Nach einer Änderung passt der Vermerk nicht mehr und sperrt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pruefvermerk {
    pub person: String,
    pub datum: String,
    /// Verweis auf die geprüften Fälle.
    pub faelle: String,
    pub inhalt: String,
}

/// Regelprofil in genau einer Fassung.
///
/// Prüfsummen eingefrorener Stände hängen an der JSON-Form dieser Struktur.
/// Neue Felder brauchen deshalb einen Standardwert und
/// `skip_serializing_if`, sonst passen alte Stände nicht mehr.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct RuleProfile {
    pub kennung: String,
    pub fassung: String,
    pub titel: String,
    /// Fachthema, etwa Wärmeschutz oder Brandschutz.
    pub thema: String,
    pub quelle: Quelle,
    pub lizenz: Lizenz,
    pub gebiet: Gebiet,
    /// Erster und letzter Tag der Gültigkeit. Ein leeres Ende heißt offen.
    pub gueltig_ab: String,
    pub gueltig_bis: String,
    /// Verfahren und Version wie im Rechenstand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pruefmethode: Option<Methode>,
    pub ausnahmen: Vec<Ausnahme>,
    pub verantwortlich: Verantwortlich,
    /// Synthetisches Beispiel ohne fachliche Geltung. Nie freigabefähig.
    pub beispiel: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pruefung: Option<Pruefvermerk>,
    /// EUR-08: Welche Grundlage für Gemeinde oder Grundstück das Profil ist.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub art: Option<grundlage::Grundlagenart>,
}

pub(super) fn datum_oder_leer(t: &str, was: &str) -> R<()> {
    if t.is_empty() || date_ok(t) {
        Ok(())
    } else {
        Err(format!("{was} als JJJJ-MM-TT eingeben."))
    }
}

/// Größte Profildatei. Ein Verweis braucht nicht mehr.
pub(super) const DATEI: usize = 64 * 1024;

impl RuleProfile {
    pub fn lesen(bytes: &[u8]) -> R<Self> {
        if bytes.len() > DATEI {
            return Err(
                "Das Regelprofil ist größer als 64 KiB. Profile enthalten nur Verweise.".into(),
            );
        }
        let p: Self =
            serde_json::from_slice(bytes).map_err(|e| format!("Kein Regelprofil. {e}"))?;
        p.pruefe()?;
        Ok(p)
    }
    pub fn schreiben(&self) -> R<Vec<u8>> {
        self.pruefe()?;
        serde_json::to_vec_pretty(self).map_err(|e| e.to_string())
    }
    pub fn schluessel(&self) -> String {
        format!("{} · {}", self.kennung, self.fassung)
    }
    /// Prüfsumme über alles außer dem Prüfvermerk.
    pub fn inhalt(&self) -> String {
        let mut p = self.clone();
        p.pruefung = None;
        pruefsumme(&p)
    }
    /// Regelversion für einen Rechenschritt. Der Stand trägt die Fassung und
    /// den Anfang der Inhaltsprüfsumme, damit gleichnamige Fassungen mit
    /// anderem Inhalt auffallen.
    pub fn regelversion(&self) -> Regelversion {
        let summe = self.inhalt();
        Regelversion {
            regelwerk: format!("{} · {}", self.kennung, self.titel),
            stand: format!("{} · {}", self.fassung, &summe[..16]),
        }
    }
    /// Form und Grenzen. Fachliche Lücken meldet [`Self::sperren`].
    pub fn pruefe(&self) -> R<()> {
        let kennung_ok = !self.kennung.is_empty()
            && self.kennung.chars().count() <= 64
            && self
                .kennung
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if !kennung_ok {
            return Err(
                "Profilkennung mit höchstens 64 Buchstaben, Ziffern, Punkt oder Strich angeben."
                    .into(),
            );
        }
        // Die Fassung geht mit 19 weiteren Zeichen in die Regelversion ein,
        // die im Rechenstand höchstens 64 Zeichen lang ist.
        if leer(&self.fassung) || !kurz(&self.fassung, 40) {
            return Err(format!(
                "{} · Fassung mit höchstens 40 Zeichen angeben.",
                self.kennung
            ));
        }
        let wo = |t: &str| format!("{} · {t}", self.schluessel());
        if leer(&self.titel) || !kurz(&self.titel, 120) || !kurz(&self.thema, 64) {
            return Err(wo(
                "Titel mit höchstens 120 und Thema mit höchstens 64 Zeichen angeben.",
            ));
        }
        let mut texte = vec![
            &self.quelle.bezeichnung,
            &self.quelle.stelle,
            &self.quelle.fundstelle,
            &self.lizenz.nachweis,
            &self.verantwortlich.name,
            &self.verantwortlich.rolle,
        ];
        for a in &self.ausnahmen {
            texte.extend([&a.gegenstand, &a.begruendung, &a.beleg]);
        }
        if let Some(v) = &self.pruefung {
            texte.extend([&v.person, &v.faelle, &v.inhalt]);
        }
        if let Some(m) = &self.pruefmethode {
            texte.push(&m.name);
        }
        if self.ausnahmen.len() > 40 || texte.into_iter().any(|t| !kurz(t, 220)) {
            return Err(wo(
                "Angaben kürzen. Profile enthalten Verweise bis 220 Zeichen, keine Normtexte.",
            ));
        }
        self.gebiet
            .pruefe()
            .and_then(|_| datum_oder_leer(&self.gueltig_ab, "Gültig ab"))
            .and_then(|_| datum_oder_leer(&self.gueltig_bis, "Gültig bis"))
            .map_err(|e| wo(&e))?;
        if !self.gueltig_ab.is_empty()
            && !self.gueltig_bis.is_empty()
            && self.gueltig_bis < self.gueltig_ab
        {
            return Err(wo("Das Ende der Gültigkeit liegt vor dem Beginn."));
        }
        if self.pruefung.as_ref().is_some_and(|v| !date_ok(&v.datum)) {
            return Err(wo("Prüfdatum als JJJJ-MM-TT eingeben."));
        }
        Ok(())
    }
}
