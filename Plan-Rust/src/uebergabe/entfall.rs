//! PLN-12 · Ein Fach, das im Projekt nicht vorkommt, entfällt mit Begründung.
//!
//! Das geht nur, solange das Projekt zu diesem Fach nichts enthält. Liegt ein
//! Tragwerksstand oder ein Baugrundstück vor, zählt dessen Freigabe. Eine offene
//! oder veraltete Freigabe lässt sich so nicht umgehen. Entscheiden kann nur eine
//! Person mit einem Klick, der KI-Agent hat dafür keinen Auftrag.
use super::*;
use crate::tragwerksstand::Bestaetigung;

/// Längste Begründung in Zeichen.
pub(super) const GRUND: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Fach {
    Hauslage,
    Tragwerk,
}
impl Fach {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Hauslage => "Hauslage",
            Self::Tragwerk => "Tragwerk",
        }
    }
    /// Verlangt das Paket dieses Zwecks das Fach überhaupt?
    pub fn gehoert_zu(self, zweck: Zweck) -> bool {
        (self == Self::Hauslage) == (zweck == Zweck::Genehmigung)
    }
    /// Was im Projekt zu diesem Fach vorliegt. Dann kann es nicht entfallen.
    pub fn vorhanden(self, book: &Book) -> Option<&'static str> {
        match self {
            Self::Hauslage => book.site.grundstueck.is_some().then_some("ein Baugrundstück"),
            Self::Tragwerk => {
                let stand = book.tragwerksstand.stand.as_ref();
                stand.is_some_and(|s| !s.faecher.is_empty()).then_some("ein Tragwerksstand")
            }
        }
    }
}

/// Begründung, Person und Tag.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entfall {
    pub grund: String,
    pub person: String,
    pub datum: String,
}
impl Entfall {
    pub fn gueltig(&self) -> bool {
        text_ok(&self.grund, GRUND) && text_ok(&self.person, 80) && crate::ausgabe::date_ok(&self.datum)
    }
}

/// Entfallenes Fach, wie es im Verzeichnis des Pakets steht.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Angabe {
    pub fach: Fach,
    pub grund: String,
    pub person: String,
    pub datum: String,
}
impl Angabe {
    pub fn text(&self) -> String {
        let tag = crate::kostenfortschreibung::angaben::tag(&self.datum);
        format!("{} · {} · {}, {tag}", self.fach.titel(), self.grund, self.person)
    }
}
pub(crate) fn angaben(z: &Zusammenstellung) -> Vec<Angabe> {
    let angabe = |(fach, e): (&Fach, &Entfall)| Angabe {
        fach: *fach,
        grund: e.grund.clone(),
        person: e.person.clone(),
        datum: e.datum.clone(),
    };
    z.entfallen.iter().map(angabe).collect()
}

fn sichern(p: &mut Plan, zweck: Zweck, text: &str, f: impl FnOnce(&mut Zusammenstellung) -> R<()>) -> R<()> {
    let mut book = p.book.clone();
    let z = book.uebergaben.pakete.get_mut(&zweck);
    f(z.ok_or_else(|| format!("Das Paket „{}“ ist noch nicht zusammengestellt.", zweck.titel()))?)?;
    book.uebergaben.pruefe()?;
    p.try_commit_all(p.doc.clone(), book, false)?;
    p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
    Ok(())
}

/// Trägt ein, dass ein Fach entfällt. Ein Schritt im Verlauf.
pub(crate) fn eintragen(p: &mut Plan, zweck: Zweck, fach: Fach, grund: &str, name: &str, _: Bestaetigung) -> R<()> {
    let titel = fach.titel();
    if !fach.gehoert_zu(zweck) {
        return Err(format!("Das Paket „{}“ verlangt das Fach {titel} nicht.", zweck.titel()));
    }
    if let Some(da) = fach.vorhanden(&p.book) {
        return Err(format!("Das Fach {titel} kann nicht entfallen. Im Projekt liegt {da}, dafür ist eine Freigabe nötig."));
    }
    let person = crate::planbuch::uebergabe::person(name)?;
    let grund = grund.split_whitespace().collect::<Vec<_>>().join(" ");
    if !grund.chars().any(char::is_alphabetic) {
        return Err(format!("Bitte begründen, warum das Fach {titel} in diesem Projekt entfällt."));
    }
    if grund.chars().count() > GRUND {
        return Err(format!("Die Begründung darf höchstens {GRUND} Zeichen haben."));
    }
    let e = Entfall { grund, person, datum: paket::heute(&p.book) };
    sichern(p, zweck, &format!("{titel} entfällt im Paket „{}“", zweck.titel()), |z| {
        z.entfallen.insert(fach, e);
        Ok(())
    })
}

/// Verlangt das Fach wieder. Ein Schritt im Verlauf.
pub(crate) fn zuruecknehmen(p: &mut Plan, zweck: Zweck, fach: Fach, _: Bestaetigung) -> R<()> {
    let titel = fach.titel();
    sichern(p, zweck, &format!("{titel} gehört wieder zum Paket „{}“", zweck.titel()), |z| {
        let weg = z.entfallen.remove(&fach);
        weg.map(|_| ()).ok_or_else(|| format!("Das Fach {titel} ist nicht als entfallen eingetragen."))
    })
}
