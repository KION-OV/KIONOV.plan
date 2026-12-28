//! Begonnene Änderung im Formular. Zahlen bleiben Text, bis sie lesbar sind.
use super::*;

/// Eine Änderung vor der Prüfung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Entwurf {
    Wasser(Vorgang),
    /// Neuer Ablauf oder Ersatz des Ablaufs mit derselben Kennung.
    Ablauf {
        dach: String,
        ablauf: Ablauf,
    },
    AblaufEntfernen {
        dach: String,
        id: String,
    },
}

/// Zahl mit Komma. Ein Punkt wird abgelehnt, weil „1.200“ sonst als 1,2
/// gelesen würde.
fn zahl_lesen(t: &str, name: &str) -> R<f64> {
    let t = t.trim();
    if t.is_empty() {
        return Err(format!("{name} eingeben."));
    }
    let v = if t.contains('.') {
        None
    } else {
        t.replace(',', ".").parse::<f64>().ok()
    };
    v.filter(|v| v.is_finite())
        .ok_or_else(|| format!("{name} als Zahl mit Komma eingeben, ohne Tausenderpunkt."))
}
/// Ungerundet, damit erneutes Lesen denselben Wert ergibt.
fn zahl_text(v: f64) -> String {
    v.to_string().replace('.', ",")
}
/// Punkt aus dem Grundriss, auf Zentimeter gerundet.
pub(super) fn ort_text(p: Pt) -> [String; 2] {
    [p.x, p.y].map(|v| zahl(v, 2))
}

impl Entwurf {
    /// Benennung der Zahlenfelder in ihrer Reihenfolge.
    fn zahlnamen(&self) -> &'static [&'static str] {
        match self {
            Self::Wasser(Vorgang::Regen { .. }) => &["Regenspende", "Regendauer"],
            Self::Wasser(Vorgang::Beiwert { .. }) => &["Abflussbeiwert"],
            Self::Wasser(Vorgang::Fallrohr { fallrohr })
                if matches!(fallrohr.ziel, Some(Ziel::Dach { .. })) =>
            {
                &["Auslauf X", "Auslauf Y"]
            }
            Self::Ablauf { .. } => &["Lage X", "Lage Y"],
            _ => &[],
        }
    }
    fn zahlen(&self) -> [String; 2] {
        match self {
            Self::Wasser(Vorgang::Regen { regen }) => {
                [zahl_text(regen.spende), zahl_text(regen.dauer)]
            }
            Self::Wasser(Vorgang::Beiwert { wert, .. }) => [zahl_text(*wert), String::new()],
            Self::Wasser(Vorgang::Fallrohr { fallrohr }) => match &fallrohr.ziel {
                Some(Ziel::Dach { ort, .. }) => [zahl_text(ort.x), zahl_text(ort.y)],
                _ => Default::default(),
            },
            Self::Ablauf { ablauf, .. } => [zahl_text(ablauf.ort.x), zahl_text(ablauf.ort.y)],
            _ => Default::default(),
        }
    }
    fn setzen(&mut self, z: [f64; 2]) {
        match self {
            Self::Wasser(Vorgang::Regen { regen }) => {
                regen.spende = z[0];
                regen.dauer = z[1];
            }
            Self::Wasser(Vorgang::Beiwert { wert, .. }) => *wert = z[0],
            Self::Wasser(Vorgang::Fallrohr { fallrohr }) => {
                if let Some(Ziel::Dach { ort, .. }) = &mut fallrohr.ziel {
                    *ort = Pt::new(z[0], z[1]);
                }
            }
            Self::Ablauf { ablauf, .. } => ablauf.ort = Pt::new(z[0], z[1]),
            _ => {}
        }
    }
    /// Änderung am Dachmodell. Nur Abläufe gehören dorthin.
    pub(super) fn aenderung(&self, b: &Book) -> R<Aenderung> {
        match self {
            Self::Wasser(_) => Err("Diese Angabe gehört nicht zum Dachmodell.".into()),
            Self::Ablauf { dach, ablauf } => {
                let gleich = daecher(b)
                    .iter()
                    .any(|d| d.id == *dach && d.ablaeufe.contains(ablauf));
                if gleich {
                    return Err("Der Ablauf ist unverändert.".into());
                }
                Ok(Aenderung::Ablauf {
                    dach: dach.clone(),
                    ablauf: ablauf.clone(),
                })
            }
            Self::AblaufEntfernen { dach, id } => Ok(Aenderung::AblaufEntfernen {
                dach: dach.clone(),
                id: id.clone(),
            }),
        }
    }
    /// Auswahl nach der Übernahme. `None` lässt sie stehen.
    pub(super) fn auswahl(&self) -> Option<Auswahl> {
        match self {
            Self::Wasser(Vorgang::Rinne { rinne }) => Some(Auswahl::Rinne(rinne.id.clone())),
            Self::Wasser(Vorgang::Fallrohr { fallrohr }) => {
                Some(Auswahl::Fallrohr(fallrohr.id.clone()))
            }
            Self::Ablauf { ablauf, .. } => Some(Auswahl::Ablauf(ablauf.id.clone())),
            Self::Wasser(Vorgang::RinneEntfernen { .. } | Vorgang::FallrohrEntfernen { .. })
            | Self::AblaufEntfernen { .. } => Some(Auswahl::Nichts),
            _ => None,
        }
    }
}

pub(crate) struct Formular {
    pub entwurf: Entwurf,
    /// Getippte Zahlen in der Reihenfolge der Felder.
    pub zahlen: [String; 2],
    /// BIM-23: Durchmesser eines Ablaufs in mm. Leer heißt offen.
    pub durchmesser: String,
    start: (Entwurf, [String; 2], String),
}
impl Formular {
    /// Vorhandene Angabe ändern oder entfernen.
    pub fn aendern(entwurf: Entwurf) -> Self {
        let zahlen = entwurf.zahlen();
        let durchmesser = match &entwurf {
            Entwurf::Ablauf { ablauf, .. } => ablauf.durchmesser.map(zahl_text).unwrap_or_default(),
            _ => String::new(),
        };
        Self {
            start: (entwurf.clone(), zahlen.clone(), durchmesser.clone()),
            entwurf,
            zahlen,
            durchmesser,
        }
    }
    /// Neue Angabe. Die Zahlenfelder beginnen leer, ohne Vorgabewert.
    pub fn neu(entwurf: Entwurf) -> Self {
        Self {
            start: (entwurf.clone(), Default::default(), String::new()),
            entwurf,
            zahlen: Default::default(),
            durchmesser: String::new(),
        }
    }
    pub fn geaendert(&self) -> bool {
        self.entwurf != self.start.0 || self.zahlen != self.start.1 || self.durchmesser != self.start.2
    }
    /// Entwurf mit den getippten Zahlen.
    pub(super) fn gelesen(&self) -> R<Entwurf> {
        let mut z = [0f64; 2];
        for (i, name) in self.entwurf.zahlnamen().iter().enumerate() {
            z[i] = zahl_lesen(&self.zahlen[i], name)?;
        }
        let mut e = self.entwurf.clone();
        e.setzen(z);
        if let Entwurf::Ablauf { ablauf, .. } = &mut e {
            let leer = self.durchmesser.trim().is_empty();
            ablauf.durchmesser = if leer { None } else { Some(zahl_lesen(&self.durchmesser, "Durchmesser")?) };
        }
        Ok(e)
    }
}
