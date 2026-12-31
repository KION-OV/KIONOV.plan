//! ELT-09 · Netzform, Zähler, Überspannungsschutz und Zuleitung eines
//! Verteilers. Alle Angaben sind Eingaben mit Quelle. Das Programm schlägt
//! keine Netzform und kein Gerät vor.
//!
//! Aus der Netzform folgt nur, welche Leiter die Zuleitung führt und wo N und
//! PE herkommen. Hinter einem aufgeteilten PEN sind N und PE getrennt, ein
//! nachgeordneter Verteiler übernimmt das ohne eigene Angabe.
use super::stromlauf::ortskennzeichen;
use super::*;

/// Netzform an der Einspeisung eines Verteilers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Netzform {
    /// Der Verteiler hat eine PEN-Schiene.
    TnC,
    /// Der PEN kommt an und wird in diesem Verteiler aufgeteilt.
    TnCS,
    /// N und PE kommen schon getrennt an.
    TnS,
    Tt,
    It,
}
impl Netzform {
    pub const ALLE: [Self; 5] = [Self::TnC, Self::TnCS, Self::TnS, Self::Tt, Self::It];
    pub fn titel(self) -> &'static str {
        match self {
            Self::TnC => "TN-C",
            Self::TnCS => "TN-C-S",
            Self::TnS => "TN-S",
            Self::Tt => "TT",
            Self::It => "IT",
        }
    }
    /// Zulässig hinter einem Verteiler mit `vor`. Nach dem Aufteilen dürfen N
    /// und PE nicht wieder zu einem PEN werden.
    pub(super) fn passt_hinter(self, vor: Self) -> bool {
        match vor {
            Self::TnC => matches!(self, Self::TnC | Self::TnCS),
            Self::TnCS | Self::TnS => self == Self::TnS,
            Self::Tt | Self::It => self == vor,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Netzangabe {
    pub form: Netzform,
    pub quelle: String,
    pub stand: String,
}

/// Schaltung der Ableiter, benannt nach ihrer Zahl vor und nach dem Plus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Schaltung {
    /// Drei Außenleiter gegen PEN.
    DreiNull,
    /// Außenleiter und N gegen PE.
    VierNull,
    /// Außenleiter gegen N, dazu N gegen PE.
    DreiEins,
}
impl Schaltung {
    pub const ALLE: [Self; 3] = [Self::DreiNull, Self::VierNull, Self::DreiEins];
    pub fn titel(self) -> &'static str {
        match self {
            Self::DreiNull => "3+0",
            Self::VierNull => "4+0",
            Self::DreiEins => "3+1",
        }
    }
    /// `Some(false)`, wenn die Schaltung nicht zu den Leitern der Netzform
    /// passt. Für das IT-System trifft das Programm keine Aussage.
    pub(super) fn passt_zu(self, n: Netzform) -> Option<bool> {
        match n {
            Netzform::TnC => Some(self == Self::DreiNull),
            // Vor der Aufteilung gegen PEN, danach mit N.
            Netzform::TnCS => Some(true),
            Netzform::TnS => Some(self != Self::DreiNull),
            Netzform::Tt => Some(self == Self::DreiEins),
            Netzform::It => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Ueberspannungsschutz {
    Geraet {
        angabe: Angabe,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        schaltung: Option<Schaltung>,
    },
    /// Belegte Begründung für einen Verteiler ohne eigenes Gerät.
    Ohne { angabe: Angabe },
}
impl Ueberspannungsschutz {
    pub(super) fn angabe(&self) -> &Angabe {
        match self {
            Self::Geraet { angabe, .. } | Self::Ohne { angabe } => angabe,
        }
    }
}

/// Ende der Zuleitung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Ende {
    /// Im vorgelagerten Verteiler.
    Abgang,
    /// Im gespeisten Verteiler.
    Eingang,
}
impl Ende {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Abgang => "Abgang",
            Self::Eingang => "Eingang",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Anschluss {
    /// Ohne Reihenklemmen unmittelbar am Gerät oder an der Schiene.
    Geraet,
    Klemmen(Klemmen),
}

/// Angaben zur Einspeisung eines Verteilers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Netz {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub netzform: Option<Netzangabe>,
    /// Zähler in der Zuleitung, hinter deren Schutzorgan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zaehler: Option<Angabe>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ueberspannung: Option<Ueberspannungsschutz>,
    #[serde(skip_serializing_if = "Leitung::is_empty")]
    pub zuleitung: Leitung,
    /// Am Netzanschluss immer leer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub abgang: Option<Anschluss>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eingang: Option<Anschluss>,
}
impl Netz {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub(super) fn ende(&self, ende: Ende) -> Option<&Anschluss> {
        match ende {
            Ende::Abgang => self.abgang.as_ref(),
            Ende::Eingang => self.eingang.as_ref(),
        }
    }
    fn ende_mut(&mut self, ende: Ende) -> &mut Option<Anschluss> {
        match ende {
            Ende::Abgang => &mut self.abgang,
            Ende::Eingang => &mut self.eingang,
        }
    }
    pub(super) fn klemmen(&self, ende: Ende) -> Option<&Klemmen> {
        match self.ende(ende)? {
            Anschluss::Klemmen(k) => Some(k),
            Anschluss::Geraet => None,
        }
    }
    pub(super) fn pruefe(&self, name: &str, am_netz: bool) -> R<()> {
        if let Some(n) = &self.netzform {
            quelle_pruefen(&n.quelle, &n.stand, &format!("{name} · Netzform"))?;
        }
        if let Some(a) = &self.zaehler {
            a.pruefe(&format!("{name} · Zähler"))?;
        }
        if let Some(s) = &self.ueberspannung {
            s.angabe()
                .pruefe(&format!("{name} · Überspannungsschutz"))?;
        }
        self.zuleitung.pruefe(&format!("{name} · Zuleitung"))?;
        if am_netz && self.abgang.is_some() {
            return Err(format!("{name} · {AM_NETZ}"));
        }
        for ende in [Ende::Abgang, Ende::Eingang] {
            if let Some(k) = self.klemmen(ende) {
                let was = format!("{name} · {} der Zuleitung", ende.titel());
                if k.is_empty() {
                    return Err(format!("{was} · Mindestens eine Klemme angeben."));
                }
                k.pruefe(&was)?;
            }
        }
        Ok(())
    }
}
const AM_NETZ: &str = "Die Klemmen am Netzanschluss gehören nicht zum Modell.";

const AUSSEN: [Leiter; 3] = [Leiter::L1, Leiter::L2, Leiter::L3];

impl Elektro {
    /// Netzform mit Quelle. Ohne eigene Angabe folgt sie aus dem
    /// vorgelagerten Verteiler, soweit das eindeutig ist.
    pub(super) fn netzform(&self, id: u32) -> Option<(Netzform, String)> {
        let v = self.verteiler.get(&id)?;
        if let Some(n) = &v.netz.netzform {
            let quelle = format!("{} · {}", n.quelle.trim(), n.stand.trim());
            return Some((n.form, quelle));
        }
        let vor = v.einspeisung?;
        let form = match self.netzform(vor)?.0 {
            // Ob der PEN hier aufgeteilt wird, muss jemand festlegen.
            Netzform::TnC => return None,
            Netzform::TnCS | Netzform::TnS => Netzform::TnS,
            n => n,
        };
        Some((form, format!("folgt aus {}", ortskennzeichen(vor))))
    }
    /// Leiter der Zuleitung. Am Netzanschluss eines TT- oder IT-Systems kommt
    /// der PE vom Anlagenerder. Im IT-System ist N nicht vorausgesetzt.
    pub(super) fn zuleiter(&self, id: u32) -> Option<Vec<Leiter>> {
        let form = self.netzform(id)?.0;
        let am_netz = self.verteiler[&id].einspeisung.is_none();
        let mut out = AUSSEN.to_vec();
        match form {
            Netzform::TnC | Netzform::TnCS => out.push(Leiter::Pen),
            Netzform::TnS => out.extend([Leiter::N, Leiter::Pe]),
            Netzform::Tt => out.push(Leiter::N),
            Netzform::It => {}
        }
        if matches!(form, Netzform::Tt | Netzform::It) && !am_netz {
            out.push(Leiter::Pe);
        }
        Some(out)
    }
    /// Alle Klemmen in einem Verteiler: Stromkreise, eigene Zuleitung und
    /// Abgänge zu nachgeordneten Verteilern.
    fn klemmen_in(&self, id: u32) -> impl Iterator<Item = &Klemmen> {
        let kreise = self.kreise.values().filter(move |k| k.verteiler == id);
        let eingang = self.verteiler.get(&id);
        let eingang = eingang.and_then(|v| v.netz.klemmen(Ende::Eingang));
        let abgaenge = self.verteiler.values();
        let abgaenge = abgaenge.filter(move |v| v.einspeisung == Some(id));
        kreise
            .map(|k| &k.klemmen)
            .chain(eingang)
            .chain(abgaenge.filter_map(|v| v.netz.klemmen(Ende::Abgang)))
    }
    pub(super) fn hoechste_klemme(&self, id: u32, leiste: u16) -> u16 {
        self.klemmen_in(id)
            .filter(|k| k.leiste == leiste)
            .flat_map(|k| k.nummern.values().copied())
            .max()
            .unwrap_or(0)
    }
    /// Angaben zur Einspeisung zum Ändern, mit Bezeichnung für die Meldung.
    pub(super) fn netz_mut(&mut self, id: u32) -> R<(&mut Netz, String)> {
        self.verteiler
            .get_mut(&id)
            .map(|v| (&mut v.netz, v.name.clone()))
            .ok_or_else(|| format!("Verteiler {id} gibt es nicht."))
    }
    /// Verteiler, in dem ein Ende der Zuleitung liegt.
    fn ort_des_endes(&self, id: u32, ende: Ende) -> R<u32> {
        let v = self.verteiler.get(&id);
        let v = v.ok_or_else(|| format!("Verteiler {id} gibt es nicht."))?;
        match ende {
            Ende::Eingang => Ok(id),
            Ende::Abgang => v
                .einspeisung
                .ok_or_else(|| format!("{} · {AM_NETZ}", v.name)),
        }
    }
    /// Alle Leiter der Zuleitung an einem Ende auf die nächsten freien Klemmen
    /// legen. Vorhandene Nummern bleiben, soweit die Netzform den Leiter führt.
    pub(super) fn zuleitung_klemmen(&mut self, id: u32, ende: Ende, leiste: u16) -> R<String> {
        let ort = self.ort_des_endes(id, ende)?;
        let name = self.verteiler[&id].name.clone();
        let leiter = self
            .zuleiter(id)
            .ok_or_else(|| format!("Zuerst die Netzform von „{name}“ festlegen."))?;
        let bisher = self.verteiler[&id].netz.klemmen(ende).cloned();
        let mut klemmen = bisher.unwrap_or_default();
        if !klemmen.is_empty() && klemmen.leiste != leiste {
            return Err(format!(
                "Die Zuleitung liegt auf XD{}. Zuerst diese Klemmen zurücknehmen.",
                klemmen.leiste
            ));
        }
        klemmen.leiste = leiste;
        klemmen.nummern.retain(|l, _| leiter.contains(l));
        let mut hoechste = self.hoechste_klemme(ort, leiste);
        for l in leiter {
            klemmen.nummern.entry(l).or_insert_with(|| {
                hoechste += 1;
                hoechste
            });
        }
        let text = format!(
            "{name} · {} der Zuleitung an {}-{}",
            ende.titel(),
            ortskennzeichen(ort),
            klemmen.text()
        );
        *self.netz_mut(id)?.0.ende_mut(ende) = Some(Anschluss::Klemmen(klemmen));
        Ok(text)
    }
    /// Anschluss von Hand. Ohne Angabe ist das Ende wieder offen.
    pub(super) fn zuleitung_anschliessen(
        &mut self,
        id: u32,
        ende: Ende,
        anschluss: &Option<Anschluss>,
    ) -> R<String> {
        self.ort_des_endes(id, ende)?;
        let (netz, name) = self.netz_mut(id)?;
        *netz.ende_mut(ende) = anschluss.clone();
        let text = match anschluss {
            None => "offen".into(),
            Some(Anschluss::Geraet) => "unmittelbar am Gerät".into(),
            Some(Anschluss::Klemmen(k)) => format!("an {}", k.text()),
        };
        Ok(format!("{name} · {} der Zuleitung {text}", ende.titel()))
    }
    /// Klemmen des Abgangs nach einem Wechsel der Einspeisung nachführen. Der
    /// Text nennt, was entfallen oder neu vergeben ist.
    pub(super) fn einspeisung_nachfuehren(&mut self, id: u32, bisher: Option<u32>) -> R<String> {
        let v = &self.verteiler[&id];
        let neu = v.einspeisung;
        if neu == bisher {
            return Ok(String::new());
        }
        let Some(alt) = self.netz_mut(id)?.0.abgang.take() else {
            return Ok(String::new());
        };
        let Some(ort) = neu else {
            return Ok(". Der Abgang im bisherigen Verteiler entfällt".into());
        };
        let Anschluss::Klemmen(k) = alt else {
            self.netz_mut(id)?.0.abgang = Some(alt);
            return Ok(String::new());
        };
        let erste = self.hoechste_klemme(ort, k.leiste) + 1;
        let klemmen = Klemmen {
            leiste: k.leiste,
            nummern: k.nummern.keys().copied().zip(erste..).collect(),
        };
        let text = format!(
            ". Klemmen im vorgelagerten Verteiler neu vergeben, {} statt {}",
            klemmen.text(),
            k.text()
        );
        self.netz_mut(id)?.0.abgang = Some(Anschluss::Klemmen(klemmen));
        Ok(text)
    }
}
