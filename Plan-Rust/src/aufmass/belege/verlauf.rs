//! Fortschreibbare Belege im Projekt, einzeln an eine Eigenschaft gebunden.
//! Jeder Beleg enthält den Zahlenstand bei seiner Aufnahme. Kein historischer
//! Messwert wird aus einer späteren Wandgeometrie zurückgerechnet.
use super::*;
use crate::aufnahme::depot::digest;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Gauge {
    Laser,
    Tape,
}
impl Gauge {
    pub fn label(self) -> &'static str {
        match self {
            Self::Laser => "Laserdistanz",
            Self::Tape => "Bandmaß",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Suggestion {
    pub origin: Subject,
    pub before: Value,
    pub suggested: Value,
    pub history: u64,
    pub request: String,
    pub reason: String,
    pub check: String,
    /// Die bauliche Umsetzung wurde separat im Detail oder Wandtyp geprüft.
    pub shared: bool,
    pub user_changed: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Evidence {
    Distance {
        how: Gauge,
        um: i64,
        sigma: i64,
    },
    Confirm,
    Reject,
    Unknown,
    Agent(Box<Suggestion>),
    // Beim Ändern der Geometrie die konkrete Messung und den Vorherwert behalten.
    Adopt {
        how: Gauge,
        um: i64,
        sigma: i64,
        before: Box<Basis>,
    },
}
impl Evidence {
    pub fn validate(&self, b: &Basis) -> R<()> {
        match self {
            Self::Distance { um, sigma, .. } | Self::Adopt { um, sigma, .. } => {
                if !b.field.allows_distance()
                    || !(10..=1_000_000_000_000).contains(um)
                    || !(1..=100_000_000).contains(sigma)
                {
                    return Err("Für das Hand- oder Lasermaß sind ein positiver Wert und eine Messunsicherheit nötig.".into());
                }
                if let Self::Adopt { before, .. } = self {
                    before.validate()?;
                    if !b.same(before)
                        || !matches!(b.value,Value::Size(n)if(n-*um).abs()<=1)
                        || before.value == b.value
                        || !matches!(
                            b.field,
                            Property::Length | Property::Height | Property::Sill
                        )
                    {
                        return Err(
                            "Das übernommene Maß passt nicht zur geänderten Geometrie.".into()
                        );
                    }
                }
            }
            Self::Agent(a) => {
                if !a.origin.valid()
                    || a.history == 0
                    || !a.before.valid(b.field)
                    || !a.suggested.valid(b.field)
                    || a.before == a.suggested
                    || a.user_changed != (a.suggested != b.value)
                    || !matches!(a.origin.kind, Kind::Wall | Kind::Window)
                    || !matches!(
                        b.field,
                        Property::Thickness
                            | Property::Core
                            | Property::Fibre
                            | Property::CoreSize
                            | Property::FibreSize
                            | Property::Recess
                            | Property::Gap
                    )
                    || !valid_label(&a.request, 1600)
                    || !valid_label(&a.reason, 1200)
                    || !valid_label(&a.check, 1200)
                {
                    return Err(BAD.into());
                }
            }
            _ => (),
        }
        Ok(())
    }
    pub fn description(&self, b: &Basis) -> String {
        match self{
            Self::Confirm=>format!("Planwert {} anhand des Belegs bestätigt.",b.value.show()),
            Self::Unknown=>"Ungeklärte Eigenschaft. Die Annahme wird nicht als Messung übernommen.".into(),
            Self::Reject=>"Bisherige Aussage zurückgewiesen. Beleg und gesicherter Wert bleiben im Verlauf erhalten.".into(),
            Self::Agent(s)=>format!("Auftrag · {}\nAusgangsbauteil #{} · Detailstand {}{}\nBisher {} · vorgeschlagen {} · übernommen {}\n{}\nPrüfung · {}",s.request,s.origin.id,s.history,if s.shared{" · gemeinsamer Typ"}else{""},s.before.show(),s.suggested.show(),b.value.show(),s.reason,s.check),
            Self::Distance{how,um,sigma}|Self::Adopt{how,um,sigma,..}=>{
                let mut a=format!("{} · {} ± {} mm",how.label(),decimal(*um as f64/1000.,3),decimal(*sigma as f64/1000.,3));
                if let Self::Adopt{before,..}=self{a+=&format!("\nGeometrie   {} → {}",before.value.show(),b.value.show());}
                a
            }
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Confirm => "Bestätigung",
            Self::Reject => "Zurückgewiesen",
            Self::Unknown => "Annahme",
            Self::Agent(_) => "Aus der Detailprüfung",
            Self::Distance { .. } => "Messung",
            Self::Adopt { .. } => "Messung und Modelländerung",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub seq: u32,
    pub prior: Option<u32>,
    pub basis: Basis,
    pub action: Evidence,
    pub note: String,
    pub digest: String,
}
impl Entry {
    fn checksum(&self, parent: &str) -> R<String> {
        // Die Projektdatei normalisiert JSON-Objektreihenfolgen. Für die
        // Prüfsumme ebenso kanonisieren, unabhängig von der Feldreihenfolge.
        let payload = serde_json::to_value((
            1u8,
            self.seq,
            self.prior,
            &self.basis,
            &self.action,
            &self.note,
            parent,
        ))
        .map_err(|e| e.to_string())?;
        Ok(digest(
            &serde_json::to_vec(&payload).map_err(|e| e.to_string())?,
        ))
    }
    fn check(&self) -> R<()> {
        self.basis.validate()?;
        self.action.validate(&self.basis)?;
        if !valid_label(&self.note, 400) {
            return Err(
                "Einen nachvollziehbaren Beleg oder Grund mit bis zu 400 Zeichen angeben.".into(),
            );
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(transparent)]
pub(crate) struct Ledger(pub(super) Vec<Entry>);
impl Ledger {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn validate(&self) -> R<()> {
        if self.0.len() > LIMIT {
            return Err(BAD.into());
        }
        let mut latest = BTreeMap::new();
        let mut tail = "";
        for (i, x) in self.0.iter().enumerate() {
            x.check()?;
            if x.seq as usize != i + 1
                || x.prior != latest.insert((&x.basis.subject.key, x.basis.field), x.seq)
                || x.checksum(tail)? != x.digest
            {
                return Err(BAD.into());
            }
            tail = &x.digest;
        }
        Ok(())
    }
    pub(super) fn latest(&self, b: &Basis) -> Option<&Entry> {
        self.0.iter().rev().find(|e| e.basis.same(b))
    }
    pub(super) fn lineage<'a>(&'a self, b: &Basis) -> Vec<&'a Entry> {
        let mut next = self.latest(b);
        let mut list = vec![];
        while let Some(e) = next {
            list.push(e);
            next = e
                .prior
                .filter(|n| *n > 0 && *n < e.seq)
                .and_then(|n| self.0.get(n as usize - 1));
        }
        list
    }
    fn write(
        &mut self,
        basis: Basis,
        action: Evidence,
        note: String,
        prior: Option<u32>,
    ) -> R<u32> {
        if self.0.len() >= LIMIT {
            return Err("Das Quellenverzeichnis hat 100.000 Einträge erreicht.".into());
        }
        let seq = self.0.len() as u32 + 1;
        let mut entry = Entry {
            seq,
            prior,
            basis,
            action,
            note,
            digest: String::new(),
        };
        entry.check()?;
        entry.digest = entry.checksum(self.0.last().map_or("", |x| x.digest.as_str()))?;
        self.0.push(entry);
        Ok(seq)
    }
    pub(super) fn append(&mut self, b: Basis, action: Evidence, note: String) -> R<u32> {
        let prior = self.latest(&b).map(|p| p.seq);
        self.write(b, action, note, prior)
    }
    pub(super) fn batch(&mut self, rows: Vec<(Basis, Evidence, String)>) -> R<()> {
        if rows.is_empty() {
            return Ok(());
        }
        let mut index: BTreeMap<_, _> = self
            .0
            .iter()
            .map(|e| ((e.basis.subject.key.clone(), e.basis.field), e.seq))
            .collect();
        let start = self.0.len();
        for (b, action, note) in rows {
            let k = (b.subject.key.clone(), b.field);
            match self.write(b, action, note, index.get(&k).copied()) {
                Ok(n) => {
                    index.insert(k, n);
                }
                Err(e) => {
                    self.0.truncate(start);
                    return Err(e);
                }
            }
        }
        Ok(())
    }
}
