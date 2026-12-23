//! KI-09 · Neutrale Auskunft über Maße und ihre Messbelege.
//!
//! Die Bestandsprüfung braucht zu einem Maß den Planwert und die gültigen
//! Messungen aus Feldbuch und Belegverlauf. Eine neue Kontrollmessung geht
//! denselben Weg wie „Messung ergänzen“ im Quellenfenster. Hier wird nichts
//! bewertet und kein Planwert geändert.
use super::eingabe::{Edit, Mode, Preview};
use super::verlauf::{Evidence, Gauge};
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Mass {
    /// Achslänge einer Wand oder Breite einer Öffnung.
    Laenge,
    Hoehe,
    Dicke,
    Unterkante,
}
impl Mass {
    const ALLE: [Self; 4] = [Self::Laenge, Self::Hoehe, Self::Dicke, Self::Unterkante];
    fn feld(self) -> Property {
        match self {
            Self::Laenge => Property::Length,
            Self::Hoehe => Property::Height,
            Self::Dicke => Property::Thickness,
            Self::Unterkante => Property::Sill,
        }
    }
    fn aus_feld(p: Property) -> Option<Self> {
        Self::ALLE.into_iter().find(|m| m.feld() == p)
    }
}

/// Eine Messung, die nicht verworfen und nicht durch eine Anpassung des
/// Plans abgelöst wurde.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Messung {
    pub mm: f64,
    pub sigma_mm: f64,
    pub quelle: String,
    /// Das Bauteil liegt noch dort, wo gemessen wurde.
    pub lage_gleich: bool,
    /// Der heutige Planwert stand schon vor der Messung fest und stammt damit
    /// nicht aus ihr.
    pub unabhaengig: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Auskunft {
    pub plan_mm: f64,
    /// Neueste Messung zuerst, das Feldbuch zuletzt.
    pub messungen: Vec<Messung>,
    /// Letzte Aussage ohne eigene Messung, zum Beispiel eine Bestätigung.
    pub aussage: Option<String>,
}

/// Aktueller Planwert und gültige Messungen eines Maßes. `None`, wenn das
/// Bauteil fehlt oder dieses Maß nicht hat.
pub(crate) fn auskunft(d: &Doc, b: &Book, id: u32, mass: Mass) -> Option<Auskunft> {
    let doc = b.plan(d, id);
    let basis = Instance::from_item(find(doc, id)?, doc, b).basis(mass.feld())?;
    let plan_mm = basis.value.numeric()?;
    let mut messungen = Vec::new();
    let mut aussage = None;
    // Feldbuchstand, den eine spätere Aussage verworfen oder verbraucht hat.
    let mut abgeloest: Option<Option<Box<SurveyObservation>>> = None;
    for e in b.sources.lineage(&basis) {
        let mut neu = |how: Gauge, um: i64, sigma: i64, unabhaengig: bool| {
            messungen.push(Messung {
                mm: um as f64 / 1000.,
                sigma_mm: sigma as f64 / 1000.,
                quelle: format!("Beleg {} · {} · {}", e.seq, how.label(), e.note),
                lage_gleich: e.basis.location == basis.location,
                unabhaengig,
            })
        };
        match &e.action {
            Evidence::Distance { how, um, sigma } => {
                neu(*how, *um, *sigma, e.basis.value == basis.value)
            }
            Evidence::Adopt {
                how,
                um,
                sigma,
                before,
            } => {
                neu(*how, *um, *sigma, false);
                abgeloest = Some(before.observation.clone());
                break;
            }
            Evidence::Confirm | Evidence::Agent(_) => {
                if aussage.is_none() {
                    aussage = Some(format!("Beleg {} · {}", e.seq, e.action.label()));
                }
            }
            Evidence::Reject | Evidence::Unknown => {
                if aussage.is_none() {
                    aussage = Some(format!("Beleg {} · {}", e.seq, e.action.label()));
                }
                abgeloest = Some(e.basis.observation.clone());
                break;
            }
        }
    }
    if let Some(o) = basis.observation.as_deref() {
        let verbraucht = abgeloest.as_ref().is_some_and(|v| v.as_deref() == Some(o));
        if let (false, Segment::Element { initial_mm, .. }) = (verbraucht, &o.segment) {
            messungen.push(Messung {
                mm: o.measured_mm,
                sigma_mm: o.sigma_mm,
                quelle: format!("Feldbuch {} · {} · {}", o.id, o.source.label(), o.evidence),
                lage_gleich: basis.pinned() && o.sight.is_none(),
                unabhaengig: o.role != Scale
                    && o.source != Source::Scan
                    && (initial_mm - plan_mm).abs() <= 0.001,
            });
        }
    }
    Some(Auskunft {
        plan_mm,
        messungen,
        aussage,
    })
}

/// Bauteile mit mindestens einer Messung. Vorschläge des Agenten und reine
/// Bestätigungen zählen nicht als Aufmaß.
pub(crate) fn gemessen(b: &Book) -> BTreeSet<(u32, Mass)> {
    let belege = b.sources.0.iter().filter_map(|e| {
        let s = &e.basis.subject;
        let mass = Mass::aus_feld(e.basis.field)?;
        let messung = matches!(e.action, Evidence::Distance { .. } | Evidence::Adopt { .. });
        (messung && s.key == key(b, s.id)).then_some((s.id, mass))
    });
    let feldbuch = b
        .survey
        .observations
        .iter()
        .filter_map(|o| match &o.segment {
            Segment::Element { id, key: k, .. } if *k == key(b, *id) => Some((*id, Mass::Laenge)),
            _ => None,
        });
    belege.chain(feldbuch).collect()
}

/// Das Feldbuch führt für dieses Bauteil ein Fertigungsmaß.
pub(crate) fn fertigungsmass(b: &Book, id: u32) -> bool {
    b.survey.observations.iter().any(|o| {
        o.role == Fabrication
            && matches!(&o.segment, Segment::Element { id: n, key: k, .. } if *n == id && *k == key(b, id))
    })
}

/// Angaben zu einer neuen Kontrollmessung, noch ungeprüft.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Messangabe {
    pub bauteil: u32,
    pub mass: Mass,
    pub bandmass: bool,
    pub mm: f64,
    pub sigma_mm: f64,
    pub beleg: String,
}

/// Geprüfte Kontrollmessung. Erst [`Messentwurf::uebernehmen`] schreibt sie
/// ins Projekt.
pub(crate) struct Messentwurf {
    edit: Edit,
    vorschau: Preview,
}
impl Messentwurf {
    pub(crate) fn neu(p: &Plan, a: &Messangabe) -> R<Self> {
        let item = find(&p.doc, a.bauteil).ok_or("Das Bauteil liegt nicht im aktiven Geschoss.")?;
        let basis = Instance::from_item(item, &p.doc, &p.book)
            .basis(a.mass.feld())
            .ok_or("Dieses Maß gibt es an dem Bauteil nicht.")?;
        let mut edit = Edit::new(&basis, &p.book, Mode::Observe);
        edit.instrument = if a.bandmass {
            Gauge::Tape
        } else {
            Gauge::Laser
        };
        edit.mm = a.mm;
        edit.uncertainty = a.sigma_mm;
        edit.note = a.beleg.clone();
        let vorschau = edit.preview(p)?;
        Ok(Self { edit, vorschau })
    }
    /// Projektstand, wie er nach der Übernahme aussieht.
    pub(crate) fn projekt(&self, p: &Plan) -> Book {
        let mut b = p.book.clone();
        b.sources.0.push(self.vorschau.entry.clone());
        b
    }
    pub(crate) fn pruefsumme(&self) -> &str {
        &self.vorschau.entry.digest
    }
    pub(crate) fn uebernehmen(&self, p: &mut Plan) -> R<()> {
        self.edit.commit(p, &self.vorschau)
    }
}

/// Für Prüfungen: den Planwert bestätigen oder die letzte Angabe verwerfen,
/// wie es das Quellenfenster macht.
#[cfg(test)]
pub(crate) fn aussage(p: &mut Plan, id: u32, mass: Mass, verwerfen: bool) -> R<()> {
    let item = find(&p.doc, id).ok_or(BAD)?;
    let basis = Instance::from_item(item, &p.doc, &p.book)
        .basis(mass.feld())
        .ok_or(BAD)?;
    let mode = if verwerfen {
        Mode::Reject
    } else {
        Mode::Confirm
    };
    let mut edit = Edit::new(&basis, &p.book, mode);
    edit.note = "Synthetische Aussage".into();
    let vorschau = edit.preview(p)?;
    edit.commit(p, &vorschau)
}
