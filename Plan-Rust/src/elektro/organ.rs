//! ELT-08 · Schutzorgane von Stromkreisen und Verteilern. Das Organ eines
//! Verteilers sitzt in dessen Zuleitung und liegt damit vor allen Organen, die
//! dieser Verteiler speist.
//!
//! Gerätedaten gehören zu genau einem Organ. Wird es gewechselt, gelten sie
//! nicht mehr. Die Selektivitätsgrenze gehört zu einem Paar von Organen.
use super::*;

/// Einbauort eines Schutzorgans.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stelle {
    Kreis(u16),
    /// Zuleitung dieses Verteilers.
    Verteiler(u32),
}

/// Strom, bis zu dem nur das nachgeordnete Organ auslöst.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selektivitaet {
    pub grenze: Beleg,
    /// Organe, für die die Grenze belegt ist.
    pub vor: String,
    pub nach: String,
}
impl Selektivitaet {
    pub(super) fn pruefe(&self, was: &str) -> R<()> {
        let was = format!("{was} · Selektivitätsgrenze");
        self.grenze.pruefe(1e6, &was)?;
        if self.grenze.wert <= 0. {
            return Err(format!("{was} · Der Wert muss größer als null sein."));
        }
        if !text_ok(&self.vor, 96) || !text_ok(&self.nach, 96) {
            return Err(format!("{was} · Beide Schutzorgane angeben."));
        }
        Ok(())
    }
}

/// Kennwerte, die zum Schutzorgan selbst gehören.
const GERAETEDATEN: &[Kennwert] = &[
    Kennwert::Kurzschlussdauer,
    Kennwert::Durchlassenergie,
    Kennwert::Nennstrom,
    Kennwert::Pruefstrom,
    Kennwert::Schaltvermoegen,
    Kennwert::Abschaltstrom,
    Kennwert::Abschaltzeit,
    Kennwert::Fehlerstrom,
];

impl Bemessung {
    /// Organ setzen oder zurücknehmen. Beim Wechsel fallen alle Gerätedaten
    /// des bisherigen Organs weg. `true`, wenn dabei etwas verloren ging.
    pub(super) fn organ_setzen(&mut self, neu: Option<Angabe>) -> bool {
        let gewechselt = self
            .organ
            .as_ref()
            .is_some_and(|a| neu.as_ref().is_none_or(|n| n.text.trim() != a.text.trim()));
        self.organ = neu;
        if !gewechselt {
            return false;
        }
        let vorher = self.kennwerte.len();
        self.kennwerte.retain(|kw, _| !GERAETEDATEN.contains(kw));
        let grenze = self.selektivitaet.take();
        vorher != self.kennwerte.len() || grenze.is_some()
    }
}

impl Elektro {
    pub(super) fn bemessung(&self, stelle: Stelle) -> Option<&Bemessung> {
        match stelle {
            Stelle::Kreis(nr) => self.kreise.get(&nr).map(|k| &k.bemessung),
            Stelle::Verteiler(id) => self.verteiler.get(&id).map(|v| &v.bemessung),
        }
    }
    /// Angaben zum Ändern, mit Bezeichnung für die Meldung.
    pub(super) fn bemessung_mut(&mut self, stelle: Stelle) -> R<(&mut Bemessung, String)> {
        match stelle {
            Stelle::Kreis(nr) => self
                .kreise
                .get_mut(&nr)
                .map(|k| (&mut k.bemessung, kreisname(nr)))
                .ok_or_else(|| format!("{} gibt es nicht.", kreisname(nr))),
            Stelle::Verteiler(id) => self
                .verteiler
                .get_mut(&id)
                .map(|v| (&mut v.bemessung, v.name.clone()))
                .ok_or_else(|| format!("Verteiler {id} gibt es nicht.")),
        }
    }
    /// Verteiler, dessen Zuleitungsorgan vor dieser Stelle liegt.
    pub(super) fn vorgelagert(&self, stelle: Stelle) -> Option<u32> {
        match stelle {
            Stelle::Kreis(nr) => self.kreise.get(&nr).map(|k| k.verteiler),
            Stelle::Verteiler(id) => self.verteiler.get(&id)?.einspeisung,
        }
    }
    /// Bezeichnungen des vorgelagerten und des eigenen Organs.
    pub(super) fn organpaar(&self, stelle: Stelle) -> Option<(String, String)> {
        let text = |s: Stelle| {
            let organ = self.bemessung(s)?.organ.as_ref()?;
            Some(organ.text.trim().to_string())
        };
        let vor = text(Stelle::Verteiler(self.vorgelagert(stelle)?))?;
        Some((vor, text(stelle)?))
    }
    /// Selektivitätsgrenze, solange sie für das heutige Paar belegt ist.
    pub(super) fn selektivitaet(&self, stelle: Stelle) -> Option<&Beleg> {
        let s = self.bemessung(stelle)?.selektivitaet.as_ref()?;
        let (vor, nach) = self.organpaar(stelle)?;
        (s.vor == vor && s.nach == nach).then_some(&s.grenze)
    }
}
