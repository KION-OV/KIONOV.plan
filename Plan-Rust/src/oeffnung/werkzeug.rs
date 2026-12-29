//! Sitzungszustand für das Setzen von Türen und Fenstern mit Ausstattung
//! (Werkzeuge T und F). Nichts davon wird im Projekt gespeichert.
use super::{Bezug, Verschattungsart};
use crate::kern::{Item, Kind, Pt};

#[derive(Clone, Debug, Default)]
pub(crate) struct Werkzeug {
    /// Bauart für neue Fenster. Leer setzt ein Fenster ohne Ausstattung.
    pub(crate) bauart_fenster: String,
    /// Bauart für neue Türen. Leer setzt eine Tür ohne Ausstattung.
    pub(crate) bauart_tuer: String,
    /// Leertaste: Bandseite wechseln beziehungsweise Teilung spiegeln.
    pub(crate) gespiegelt: bool,
    /// Umschalt+Leertaste: zur anderen Wandseite öffnen.
    pub(crate) gewendet: bool,
    pub(crate) verschattung: Option<Verschattungsart>,
    /// Feste Höhe für neue Türen und Fenster. `None` übernimmt Typ oder Vorgabe.
    pub(crate) hoehe_tuer: Option<f64>,
    pub(crate) hoehe_fenster: Option<f64>,
    pub(crate) bruestung: Option<f64>,
    /// Laufende Höheneingabe am Zeiger nach „x“.
    pub(crate) hoehe_text: Option<String>,
    /// Zuletzt gesehener Bauteiltyp je Werkzeug, um einen Typwechsel zu erkennen.
    pub(crate) typ: [Option<u32>; 2],
    /// Bezug der Maßeingabe in den Eigenschaften.
    pub(crate) bezug: Bezug,
    /// BIM-27 · Achsabstand und Anzahl für „Reihe“. Leer gilt ein Vorschlag.
    pub(crate) reihe_abstand: Option<f64>,
    pub(crate) reihe_anzahl: Option<usize>,
}

impl Werkzeug {
    pub(crate) fn bauart(&self, kind: Kind) -> &str {
        if kind == Kind::Door {
            &self.bauart_tuer
        } else {
            &self.bauart_fenster
        }
    }
    pub(crate) fn bauart_mut(&mut self, kind: Kind) -> &mut String {
        if kind == Kind::Door {
            &mut self.bauart_tuer
        } else {
            &mut self.bauart_fenster
        }
    }
    pub(crate) fn hoehe_mut(&mut self, kind: Kind) -> &mut Option<f64> {
        if kind == Kind::Door {
            &mut self.hoehe_tuer
        } else {
            &mut self.hoehe_fenster
        }
    }
    /// Getippte Höhe am Zeiger, sonst die feste Höhe des Werkzeugs.
    pub(crate) fn hoehe(&self, kind: Kind) -> Option<f64> {
        let getippt = self
            .hoehe_text
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .and_then(|t| crate::einstieg::opening_width(t).ok());
        getippt.or(if kind == Kind::Door { self.hoehe_tuer } else { self.hoehe_fenster })
    }
    /// Die laufende Höheneingabe ist unvollständig oder ungültig.
    pub(crate) fn hoehe_fehler(&self) -> bool {
        self.hoehe_text
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty() && crate::einstieg::opening_width(t).is_err())
    }
    /// Überträgt Höhe, Brüstung und Anschlag auf die Öffnung in der Vorschau
    /// und beim Setzen.
    pub(crate) fn vorgabe(&self, item: &mut Item) {
        if let Some(h) = self.hoehe(item.kind) {
            item.height = h;
        }
        if item.kind == Kind::Window {
            if let Some(s) = self.bruestung {
                item.sill = s;
            }
        } else {
            if self.gespiegelt {
                item.reverse_hinge();
            }
            if self.gewendet {
                item.back_swing = !item.back_swing;
            }
        }
    }
    /// Nach dem Setzen bleibt eine getippte Höhe für die nächste Öffnung.
    pub(crate) fn hoehe_merken(&mut self, kind: Kind) {
        if let Some(h) = self.hoehe(kind) {
            *self.hoehe_mut(kind) = Some(h);
        }
        self.hoehe_text = None;
    }
}

/// Punkt im Polygon (gerade-ungerade Regel).
pub(crate) fn innen(k: &[Pt], p: Pt) -> bool {
    let mut drin = false;
    let n = k.len();
    for i in 0..n {
        let (a, b) = (k[i], k[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            drin = !drin;
        }
    }
    drin
}
