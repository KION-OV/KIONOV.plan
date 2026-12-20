//! UX-04 · Bauteiltyp beim Zeichnen.
//!
//! Vor und während des Zeichnens wählt man den Typ für Wand, Tür und Fenster
//! aus den Bauteiltypen des Projekts. Für Wände kommen Referenzlinie und
//! Oberkante hinzu. Die Wahl gilt je Werkzeug und wird mit dem nächsten
//! gezeichneten Bauteil im Projekt gespeichert. Ein gezeichnetes Bauteil
//! wechselt seinen Typ über dieselbe Liste und dieselbe Typvorschau wie im
//! Dialog „Bauteiltypen“.
//!
//! Öffentliche Einstiege
//! * [`leiste`] zeigt Typ, Schnittvorschau und Bezug für ein Werkzeug.
//! * [`tasten`] einmal je Bild vor den Kurzbefehlen: Leertaste oder T
//!   öffnet die Typliste und die Typmaße gehen an das Werkzeug.
//! * [`fenster`] zeichnet die geöffnete Typliste.
//! * [`ausfuehren`] ersetzt beim Platzieren `Plan::execute`.
use crate::{
    app::{Plan, Tool},
    kern::Kind,
};
use eframe::egui::Pos2;
use serde::{Deserialize, Serialize};

// BIM-13 · Dachtypen für das Dachwerkzeug.
mod dach;
mod liste;
#[cfg(test)]
mod tests;
// UX-05 · Typliste für Stützen und Träger.
mod tragwerk;
mod zeichnen;

pub(crate) use dach::dachtyp;
pub(crate) use liste::{fenster, leiste, tasten};
pub(crate) use zeichnen::ausfuehren;

/// Lage der gezeichneten Linie zur Wand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bezug {
    /// Die Linie ist die Wandachse.
    #[default]
    Achse,
    /// Die Linie ist die Außenkante. Die Wand liegt rechts der
    /// Zeichenrichtung, also innen bei einem Zug im Uhrzeigersinn.
    Aussen,
    /// Die Linie ist die Innenkante. Die Wand liegt links der Zeichenrichtung.
    Innen,
}
impl Bezug {
    pub const ALLE: [Self; 3] = [Self::Achse, Self::Aussen, Self::Innen];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Achse => "Achse",
            Self::Aussen => "Außenkante",
            Self::Innen => "Innenkante",
        }
    }
    fn ist_achse(&self) -> bool {
        *self == Self::Achse
    }
}

/// Oberkante einer neuen Wand. Die Unterkante liegt auf dem aktiven Geschoss.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Hoehe {
    /// Wie bisher die Höhe aus dem Werkzeug, anfangs die lichte Geschosshöhe.
    #[default]
    Geschoss,
    /// Höhe des Bauteiltyps.
    Typ,
    /// Feste Höhe in Millimetern.
    Fest { mm: f64 },
    /// Oberkante über dem Bezugsgeschoss mit Versatz in Millimetern.
    Bis { geschoss: usize, versatz_mm: f64 },
}
impl Hoehe {
    fn ist_geschoss(&self) -> bool {
        *self == Self::Geschoss
    }
    pub fn titel(&self) -> &'static str {
        match self {
            Self::Geschoss => "Geschosshöhe",
            Self::Typ => "Typhöhe",
            Self::Fest { .. } => "Feste Höhe",
            Self::Bis { .. } => "Bis Bezugsgeschoss",
        }
    }
}

/// Zeichenvorgabe eines Werkzeugs. Wird im Projekt gespeichert.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vorgabe {
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typ: Option<u32>,
    #[serde(default, skip_serializing_if = "Bezug::ist_achse")]
    pub bezug: Bezug,
    #[serde(default, skip_serializing_if = "Hoehe::ist_geschoss")]
    pub hoehe: Hoehe,
}
impl Vorgabe {
    pub fn neu(kind: Kind) -> Self {
        Self {
            kind,
            typ: None,
            bezug: Bezug::Achse,
            hoehe: Hoehe::Geschoss,
        }
    }
    /// Zeichnet genau wie ohne Typwahl.
    pub fn neutral(&self) -> bool {
        self.typ.is_none() && self.bezug == Bezug::Achse && self.hoehe == Hoehe::Geschoss
    }
    pub fn pruefen(&self) -> Result<(), String> {
        let ok = match self.hoehe {
            Hoehe::Fest { mm } => (10.0..=1_000_000.).contains(&mm),
            Hoehe::Bis { versatz_mm, .. } => versatz_mm.abs() <= 1_000_000.,
            _ => true,
        };
        if !ok || self.kind != Kind::Wall && (!self.bezug.ist_achse() || !self.hoehe.ist_geschoss())
        {
            return Err("Die Zeichenvorgabe für Höhe oder Bezug ist ungültig.".into());
        }
        Ok(())
    }
}

/// Werkzeuge mit Typwahl. Der Wandzug über zwei Ecken zeichnet Wände.
pub fn werkzeug_kind(t: Tool) -> Option<Kind> {
    match t {
        Tool::Draw(Kind::Wall) | Tool::Box => Some(Kind::Wall),
        Tool::Draw(k @ (Kind::Door | Kind::Window)) => Some(k),
        _ => None,
    }
}

/// Was die geöffnete Typliste ändert.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ziel {
    Werkzeug(Kind),
    Bauteil(u32),
}
pub(crate) struct Liste {
    pub(crate) ziel: Ziel,
    suche: String,
    pos: Option<Pos2>,
    neu: bool,
    markiert: usize,
}

/// Letzte Wand eines Zugs für den Eckanschluss bei Außen- oder Innenkante.
#[derive(Clone, Copy, Debug)]
struct Kette {
    id: u32,
    roh_b: crate::kern::Pt,
    b: crate::kern::Pt,
    /// Erste Wand des Zugs zum Schließen.
    start: (u32, crate::kern::Pt, crate::kern::Pt),
    bezug: Bezug,
}

/// Sitzungszustand der Typwahl. Die Vorgaben gelten bis zum Projektwechsel.
#[derive(Default)]
pub(crate) struct Zustand {
    projekt: Option<String>,
    vorgaben: Vec<Vorgabe>,
    pub(crate) liste: Option<Liste>,
    kette: Option<Kette>,
    /// UX-05 · Geöffnete Typliste des Stützenwerkzeugs.
    pub(crate) tragwerk: Option<tragwerk::Liste>,
}
impl Zustand {
    pub(crate) fn vorgabe(&self, kind: Kind) -> Vorgabe {
        self.vorgaben
            .iter()
            .find(|v| v.kind == kind)
            .cloned()
            .unwrap_or_else(|| Vorgabe::neu(kind))
    }
    pub(crate) fn offen(&self) -> bool {
        self.liste.is_some() || self.tragwerk.is_some()
    }
}

impl Plan {
    /// Liest die gespeicherten Vorgaben, sobald ein anderes Projekt offen ist.
    pub(crate) fn typwahl_abgleichen(&mut self) {
        let uid = &self.book.meta.uid;
        if self.types.wahl.projekt.as_ref() == Some(uid) {
            return;
        }
        self.types.wahl = Zustand {
            projekt: Some(uid.clone()),
            vorgaben: self.book.types.vorgaben().to_vec(),
            ..Default::default()
        };
    }
    pub(crate) fn zeichenvorgabe(&mut self, kind: Kind) -> Vorgabe {
        self.typwahl_abgleichen();
        self.types.wahl.vorgabe(kind)
    }
    /// Ändert die Vorgabe eines Werkzeugs. Typmaße gehen sofort an das
    /// Werkzeug, damit Vorschau und Maßeingabe passen.
    pub(crate) fn vorgabe_aendern(&mut self, v: Vorgabe) {
        self.typwahl_abgleichen();
        let alt = self.types.wahl.vorgabe(v.kind);
        let w = &mut self.types.wahl;
        w.vorgaben.retain(|o| o.kind != v.kind);
        w.vorgaben.push(v.clone());
        if alt.hoehe != v.hoehe && v.hoehe == Hoehe::Geschoss {
            self.height = self.current_height();
        }
        self.typmasse_uebernehmen(v.kind);
    }
    /// Wählt den Typ eines Werkzeugs. `None` zeichnet ohne Typ.
    pub(crate) fn typ_waehlen(&mut self, kind: Kind, typ: Option<u32>) {
        let mut v = self.zeichenvorgabe(kind);
        v.typ = typ;
        self.vorgabe_aendern(v);
    }
    /// Überträgt Dicke, Breite und Höhe des gewählten Typs auf das Werkzeug.
    pub(crate) fn typmasse_uebernehmen(&mut self, kind: Kind) {
        let v = self.types.wahl.vorgabe(kind);
        let e = v.typ.and_then(|t| self.book.types.eintrag(t));
        if let Some(e) = e.filter(|e| e.kind == kind) {
            let m = e.mm[0] / 1000.;
            match kind {
                Kind::Wall => self.thick = m,
                Kind::Door => self.door = m,
                _ => self.window = m,
            }
        }
        if kind == Kind::Wall && !v.hoehe.ist_geschoss() {
            if let Ok(h) = zeichnen::wandhoehe(self, &v) {
                self.height = h;
            }
        }
    }
    pub(crate) fn typliste_oeffnen(&mut self, ziel: Ziel, pos: Option<Pos2>) {
        self.typwahl_abgleichen();
        let typ = match ziel {
            Ziel::Werkzeug(k) => self.types.wahl.vorgabe(k).typ,
            Ziel::Bauteil(id) => self.book.types.quelle(id),
        };
        let kind = match ziel {
            Ziel::Werkzeug(k) => Some(k),
            Ziel::Bauteil(id) => crate::app::find(&self.doc, id).map(|i| i.kind),
        };
        let markiert = kind
            .map(|k| self.book.types.eintraege(k))
            .and_then(|l| l.iter().position(|e| Some(e.id) == typ))
            .map_or(0, |n| n + 1);
        self.types.wahl.liste = Some(Liste {
            ziel,
            suche: String::new(),
            pos,
            neu: true,
            markiert,
        });
    }
}
