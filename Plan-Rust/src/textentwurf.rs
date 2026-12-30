//! KI-08 · Gebäudeentwurf allein aus Text.
//!
//! Aus einer freien Beschreibung entstehen zwei verschiedene Mehrfamilienhäuser
//! mit Geschossen, Hülle, Räumen, Erschließung, Fenstern und Dach. Der Weg hat
//! drei Schritte:
//!
//! 1. [`lesen`] versteht den Text auf diesem Gerät. Was nicht darin steht, wird
//!    eine gekennzeichnete [`Herkunft::Annahme`], die sich ändern lässt.
//! 2. [`grundriss`] legt daraus reine Maße fest, [`bauen`] führt sie auf einem
//!    eigenen Blatt über dieselben Fachoperationen aus wie eine Zeichnung.
//! 3. [`uebernahme`] legt die Varianten für den Vergleich aus LIVE-04 ab oder
//!    übernimmt sie ganz oder in Teilen, jeweils als ein Schritt.
//!
//! Der KI-Agent liefert nur [`Angaben`] zum selben Text. Er zeichnet nicht. Ohne
//! ihn liest PLAN den Text selbst. Aussagen zu Normen trifft das Modul nicht.
use crate::{app::Plan, baukoerper::dach::Form};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) mod bauen;
pub(crate) mod skizze;
pub(crate) mod bilanz;
#[cfg(test)]
mod bild;
mod fachauftrag;
mod fenster;
pub(crate) mod grundriss;
mod lesen;
#[cfg(test)]
mod tests;
pub(crate) mod uebernahme;

pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
pub(crate) use uebernahme::Umfang;

pub(crate) type R<T> = Result<T, String>;

/// Grenzen des Entwurfs, zugleich Grenzen der Eingabe.
pub(crate) const WOHNUNGEN: std::ops::RangeInclusive<usize> = 2..=24;
pub(crate) const ZIMMER: std::ops::RangeInclusive<usize> = 2..=5;
pub(crate) const GESCHOSSE: std::ops::RangeInclusive<usize> = 1..=8;
pub(crate) const FLAECHE: std::ops::RangeInclusive<f64> = 40. ..=160.;
const TEXT_ZEICHEN: usize = 2000;

macro_rules! wahl {
    ($(#[$doc:meta])* $name:ident { $($v:ident => $titel:literal,)* }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub(crate) enum $name { $($v,)* }
        impl $name {
            pub const ALLE: &'static [Self] = &[$(Self::$v,)*];
            pub fn titel(self) -> &'static str {
                match self { $(Self::$v => $titel,)* }
            }
        }
    };
}
wahl! {
    /// Lage des Grundstücks. Der Hang fällt nach Süden.
    Gelaende {
        Eben => "eben",
        Hang => "Hang, fällt nach Süden",
    }
}
wahl! {
    Bauweise {
        Holz => "Holzbau",
        Mauerwerk => "Mauerwerk",
        Stahlbeton => "Stahlbeton",
    }
}
wahl! {
    Dachform {
        Sattel => "Satteldach",
        Walm => "Walmdach",
        Pult => "Pultdach",
        Flach => "Flachdach",
    }
}
wahl! {
    /// Eine Angabe der Beschreibung.
    Feld {
        Wohnungen => "Wohnungen",
        Barrierefrei => "Davon barrierefrei geplant",
        Zimmer => "Zimmer je Wohnung",
        Wohnflaeche => "Fläche je Wohnung",
        Geschosse => "Wohngeschosse",
        Gelaende => "Grundstück",
        Bauweise => "Bauweise",
        Dach => "Dach",
        Keller => "Untergeschoss",
        Aufzug => "Aufzug",
        Balkone => "Balkone und Terrassen",
    }
}
impl Dachform {
    pub fn form(self) -> Form {
        match self {
            Self::Sattel => Form::Sattel,
            Self::Walm => Form::Walm,
            Self::Pult => Form::Pult,
            Self::Flach => Form::Flach,
        }
    }
}

/// Woher ein Wert stammt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Herkunft {
    /// Wörtliche Stelle in der Beschreibung.
    Text(String),
    /// Vom KI-Agenten genannt, im Text aber nicht wiedergefunden.
    Agent,
    /// Von PLAN angenommen, mit Grund.
    Annahme(String),
    /// Von einer Person geändert.
    Geaendert,
}
impl Herkunft {
    pub fn angenommen(&self) -> bool {
        matches!(self, Self::Annahme(_) | Self::Agent)
    }
    pub fn text(&self) -> String {
        match self {
            Self::Text(t) => format!("Aus dem Text: „{t}“"),
            Self::Agent => "Vom KI-Agenten genannt, im Text nicht wiedergefunden. Bitte prüfen.".into(),
            Self::Annahme(g) => format!("Annahme: {g}"),
            Self::Geaendert => "Von dir geändert".into(),
        }
    }
}

/// Ausdrückliche Angaben. Was fehlt, liest PLAN aus dem Text oder nimmt es an.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Angaben {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wohnungen: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub barrierefrei: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zimmer: Option<usize>,
    /// Quadratmeter je Wohnung.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wohnflaeche: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geschosse: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gelaende: Option<Gelaende>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bauweise: Option<Bauweise>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dach: Option<Dachform>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keller: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aufzug: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balkone: Option<bool>,
}
impl Angaben {
    fn nennt(&self, f: Feld) -> bool {
        match f {
            Feld::Wohnungen => self.wohnungen.is_some(),
            Feld::Barrierefrei => self.barrierefrei.is_some(),
            Feld::Zimmer => self.zimmer.is_some(),
            Feld::Wohnflaeche => self.wohnflaeche.is_some(),
            Feld::Geschosse => self.geschosse.is_some(),
            Feld::Gelaende => self.gelaende.is_some(),
            Feld::Bauweise => self.bauweise.is_some(),
            Feld::Dach => self.dach.is_some(),
            Feld::Keller => self.keller.is_some(),
            Feld::Aufzug => self.aufzug.is_some(),
            Feld::Balkone => self.balkone.is_some(),
        }
    }
    fn gleich(&self, o: &Self, f: Feld) -> bool {
        match f {
            Feld::Wohnungen => self.wohnungen == o.wohnungen,
            Feld::Barrierefrei => self.barrierefrei == o.barrierefrei,
            Feld::Zimmer => self.zimmer == o.zimmer,
            Feld::Wohnflaeche => self.wohnflaeche == o.wohnflaeche,
            Feld::Geschosse => self.geschosse == o.geschosse,
            Feld::Gelaende => self.gelaende == o.gelaende,
            Feld::Bauweise => self.bauweise == o.bauweise,
            Feld::Dach => self.dach == o.dach,
            Feld::Keller => self.keller == o.keller,
            Feld::Aufzug => self.aufzug == o.aufzug,
            Feld::Balkone => self.balkone == o.balkone,
        }
    }
    /// Angaben aus `self`, sonst aus `o`.
    fn vor(&self, o: &Self) -> Self {
        Self {
            wohnungen: self.wohnungen.or(o.wohnungen),
            barrierefrei: self.barrierefrei.or(o.barrierefrei),
            zimmer: self.zimmer.or(o.zimmer),
            wohnflaeche: self.wohnflaeche.or(o.wohnflaeche),
            geschosse: self.geschosse.or(o.geschosse),
            gelaende: self.gelaende.or(o.gelaende),
            bauweise: self.bauweise.or(o.bauweise),
            dach: self.dach.or(o.dach),
            keller: self.keller.or(o.keller),
            aufzug: self.aufzug.or(o.aufzug),
            balkone: self.balkone.or(o.balkone),
        }
    }
}

/// Vollständige Vorgaben für den Entwurf. `None` bei Geschossen und Dach heißt:
/// Jede Variante wählt selbst.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Werte {
    pub wohnungen: usize,
    pub barrierefrei: usize,
    pub zimmer: usize,
    pub wohnflaeche: f64,
    pub geschosse: Option<usize>,
    pub gelaende: Gelaende,
    pub bauweise: Bauweise,
    pub dach: Option<Dachform>,
    pub keller: bool,
    pub aufzug: bool,
    pub balkone: bool,
}

/// Was PLAN verstanden hat und was es annimmt. Steht vor jedem Entwurf.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Verstaendnis {
    pub beschreibung: String,
    pub werte: Werte,
    pub herkunft: BTreeMap<Feld, Herkunft>,
    /// Genannt, aber im Entwurf nicht umgesetzt.
    pub offen: Vec<String>,
}

/// Übliche Größe einer Wohnung nach Zimmern. Eigene Entwurfsvorgabe.
fn uebliche_flaeche(zimmer: usize) -> f64 {
    match zimmer {
        0..=2 => 58.,
        3 => 75.,
        4 => 95.,
        _ => 115.,
    }
}

impl Verstaendnis {
    /// Liest die Beschreibung auf diesem Gerät. Angaben einer Person gehen
    /// allem vor, Angaben des KI-Agenten gehen dem eigenen Lesen vor.
    pub fn neu(beschreibung: &str, person: &Angaben, agent: &Angaben) -> R<Self> {
        let text = beschreibung.trim();
        if text.is_empty() {
            return Err("Das Gebäude in ein bis zwei Sätzen beschreiben, zum Beispiel „Mehrfamilienhaus mit sechs Wohnungen, Hanglage, Holzbau“.".into());
        }
        if text.chars().count() > TEXT_ZEICHEN {
            return Err(format!("Die Beschreibung auf {TEXT_ZEICHEN} Zeichen kürzen."));
        }
        let l = lesen::lesen(text)?;
        let g = person.vor(&agent.vor(&l.angaben));
        let mut herkunft: BTreeMap<Feld, Herkunft> = BTreeMap::new();
        for &f in Feld::ALLE {
            let im_text = l.angaben.nennt(f);
            // Stimmt eine Angabe mit dem Text überein, zählt der Wortlaut.
            if person.nennt(f) && !(im_text && person.gleich(&l.angaben, f)) {
                herkunft.insert(f, Herkunft::Geaendert);
            } else if !person.nennt(f) && agent.nennt(f) && !(im_text && agent.gleich(&l.angaben, f)) {
                herkunft.insert(f, Herkunft::Agent);
            } else if im_text {
                herkunft.insert(f, Herkunft::Text(l.stellen.get(&f).cloned().unwrap_or_default()));
            }
        }
        let mut annahme = |f: Feld, grund: &str| {
            herkunft.entry(f).or_insert_with(|| Herkunft::Annahme(grund.into()));
        };
        let wohnungen = g.wohnungen.unwrap_or(6);
        annahme(Feld::Wohnungen, "Die Beschreibung nennt keine Zahl.");
        let barrierefrei = g.barrierefrei.unwrap_or(0);
        annahme(Feld::Barrierefrei, "Nicht genannt.");
        let zimmer = g.zimmer.unwrap_or(3);
        annahme(Feld::Zimmer, "Nicht genannt, drei Zimmer angenommen.");
        let wohnflaeche = g.wohnflaeche.unwrap_or_else(|| uebliche_flaeche(zimmer));
        annahme(Feld::Wohnflaeche, &format!("Entwurfswert für {zimmer} Zimmer."));
        annahme(Feld::Geschosse, "Jede Variante wählt eine passende Zahl.");
        let gelaende = g.gelaende.unwrap_or(Gelaende::Eben);
        annahme(Feld::Gelaende, "Nicht genannt. Es gibt keine Vermessung.");
        let bauweise = g.bauweise.unwrap_or(Bauweise::Mauerwerk);
        annahme(Feld::Bauweise, "Nicht genannt, Mauerwerk angenommen.");
        annahme(Feld::Dach, "Jede Variante wählt eine andere Dachform.");
        let hang = gelaende == Gelaende::Hang;
        let keller = g.keller.unwrap_or(hang);
        annahme(
            Feld::Keller,
            if hang { "Am Hang liegt ein Geschoss halb im Gelände." } else { "Nicht genannt, ohne Keller." },
        );
        let aufzug = g.aufzug.unwrap_or(barrierefrei > 2 || g.geschosse.is_some_and(|g| g > 4));
        annahme(
            Feld::Aufzug,
            if aufzug {
                "Barrierefrei geplante Wohnungen oder mehr als vier Geschosse brauchen ihn."
            } else {
                "Nicht genannt. Barrierefrei geplante Wohnungen liegen am Eingang."
            },
        );
        let balkone = g.balkone.unwrap_or(true);
        annahme(Feld::Balkone, "Je Wohnung eine Freifläche angenommen.");
        let werte = Werte {
            wohnungen,
            barrierefrei,
            zimmer,
            wohnflaeche,
            geschosse: g.geschosse,
            gelaende,
            bauweise,
            dach: g.dach,
            keller,
            aufzug,
            balkone,
        };
        werte.pruefen()?;
        Ok(Self { beschreibung: text.into(), werte, herkunft, offen: l.offen })
    }
    /// Wert in Worten, wie ihn Fenster, Karte und Bericht zeigen.
    pub fn wert(&self, f: Feld) -> String {
        let w = &self.werte;
        let ja = |v: bool| if v { "ja" } else { "nein" }.to_owned();
        match f {
            Feld::Wohnungen => w.wohnungen.to_string(),
            Feld::Barrierefrei => w.barrierefrei.to_string(),
            Feld::Zimmer => w.zimmer.to_string(),
            Feld::Wohnflaeche => format!("{} m²", zahl(w.wohnflaeche, 0)),
            Feld::Geschosse => w.geschosse.map_or("je Variante".into(), |g| g.to_string()),
            Feld::Gelaende => w.gelaende.titel().into(),
            Feld::Bauweise => w.bauweise.titel().into(),
            Feld::Dach => w.dach.map_or("je Variante".into(), |d| d.titel().into()),
            Feld::Keller => ja(w.keller),
            Feld::Aufzug => ja(w.aufzug),
            Feld::Balkone => ja(w.balkone),
        }
    }
    /// Verlangt die Person ausdrücklich ein Untergeschoss?
    pub fn keller_verlangt(&self) -> bool {
        self.werte.keller && self.herkunft.get(&Feld::Keller).is_some_and(|h| !h.angenommen())
    }
    pub fn annahmen(&self) -> impl Iterator<Item = (Feld, &Herkunft)> {
        self.herkunft.iter().filter(|(_, h)| h.angenommen()).map(|(f, h)| (*f, h))
    }
}

impl Werte {
    fn pruefen(&self) -> R<()> {
        let bereich = |was: &str, wert: usize, r: &std::ops::RangeInclusive<usize>| {
            if r.contains(&wert) {
                Ok(())
            } else {
                Err(format!("{was}: {} bis {} sind möglich, verlangt sind {wert}.", r.start(), r.end()))
            }
        };
        if self.wohnungen == 1 {
            return Err(NUR_MFH.into());
        }
        bereich("Wohnungen", self.wohnungen, &WOHNUNGEN)?;
        bereich("Zimmer je Wohnung", self.zimmer, &ZIMMER)?;
        if let Some(g) = self.geschosse {
            bereich("Wohngeschosse", g, &GESCHOSSE)?;
            if g > self.wohnungen {
                return Err(format!("{} Wohnungen füllen keine {g} Geschosse. Zahl der Geschosse verringern.", self.wohnungen));
            }
        }
        if !self.wohnflaeche.is_finite() || !FLAECHE.contains(&self.wohnflaeche) {
            return Err(format!(
                "Fläche je Wohnung: {} bis {} m² sind möglich, verlangt sind {} m².",
                FLAECHE.start(),
                FLAECHE.end(),
                zahl(self.wohnflaeche, 0)
            ));
        }
        if self.barrierefrei > self.wohnungen {
            return Err(format!(
                "Von {} Wohnungen können nicht {} barrierefrei geplant sein.",
                self.wohnungen, self.barrierefrei
            ));
        }
        Ok(())
    }
}

const NUR_MFH: &str = "Aus Text entstehen Mehrfamilienhäuser mit 2 bis 24 Wohnungen. Für ein eingeschossiges Haus gibt es „Entwurf aus Skizze oder Raumprogramm“, alles andere lässt sich zeichnen.";

/// Zahl mit Dezimalkomma.
pub(crate) fn zahl(v: f64, stellen: usize) -> String {
    crate::einheiten::zahl(v, stellen)
}

/// Vorgang des KI-Agenten. Er endet in denselben Fachoperationen wie das Fenster.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Zwei Varianten bauen und für den Vergleich ablegen.
    Erzeugen {
        beschreibung: String,
        #[serde(default)]
        angaben: Angaben,
    },
    /// Eine Variante bauen und Teile davon in den Entwurf übernehmen.
    Teile {
        beschreibung: String,
        #[serde(default)]
        angaben: Angaben,
        gebaeude: grundriss::Typ,
        umfang: Umfang,
    },
}
impl Vorgang {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text)
            .map_err(|e| format!("Der Entwurf aus Text ist unlesbar: {e}. Am Projekt ist nichts geändert. Den Auftrag erneut senden oder die Beschreibung im Fenster „Entwurf aus Text“ eingeben."))
    }
    pub fn verstehen(&self) -> R<Verstaendnis> {
        let (Self::Erzeugen { beschreibung, angaben } | Self::Teile { beschreibung, angaben, .. }) = self;
        Verstaendnis::neu(beschreibung, &Angaben::default(), angaben)
    }
    /// Führt den Vorgang als einen Schritt im Verlauf aus.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let v = self.verstehen()?;
        let text = match self {
            Self::Erzeugen { angaben, .. } => {
                let fertig = bauen::varianten(&v)?;
                let abgelegt = p.textentwurf_ablegen(&fertig)?;
                p.textentwurf.zeigen(v, angaben.clone(), fertig, abgelegt);
                "Zwei Varianten entworfen und im Variantenvergleich abgelegt".to_owned()
            }
            Self::Teile { gebaeude, umfang, .. } => {
                let e = grundriss::entwerfen(*gebaeude, &v)?;
                p.textentwurf_teile(&e, umfang)?
            }
        };
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
