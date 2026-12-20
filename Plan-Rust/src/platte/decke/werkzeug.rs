//! Deckenwerkzeug im Grundriss (Taste N). Die Kontur entsteht als Rechteck,
//! als Polygon oder per Klick in einen Raum. Dasselbe Werkzeug zeichnet
//! Öffnungen in eine gewählte Decke. Jeder Abschluss geht als
//! [`Auftrag`](super::Auftrag) über die gemeinsame Fachoperation.
use super::{Auftrag, Decke, Oeffnung, R};
use crate::kern::Pt;

#[cfg(test)]
mod tests;

/// Wie die Kontur entsteht.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Modus {
    /// Zwei gegenüberliegende Ecken.
    #[default]
    Rechteck,
    /// Eckpunkte nacheinander. Doppelklick, Enter oder Klick auf den
    /// Startpunkt schließt.
    Polygon,
    /// Ein Klick in einen Raum übernimmt dessen Fläche bis zur Wandinnenseite.
    Raum,
    /// Ein Klick in einen Raum übernimmt die Fläche bis zu den Wandachsen der
    /// umschließenden Wände.
    Waende,
}
impl Modus {
    pub(crate) const ALLE: [Self; 4] = [Self::Rechteck, Self::Polygon, Self::Raum, Self::Waende];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Rechteck => "Rechteck",
            Self::Polygon => "Polygon",
            Self::Raum => "Raum",
            Self::Waende => "Wandachsen",
        }
    }
    pub(crate) fn hinweis(self) -> &'static str {
        match self {
            Self::Rechteck => "Zwei Ecken setzen. Nach der ersten Ecke Breite;Tiefe eintippen.",
            Self::Polygon => "Ecken setzen. Länge oder Länge<Winkel eintippen. Enter oder Doppelklick schließt.",
            Self::Raum => "In einen Raum klicken. Die Decke folgt der Wandinnenseite.",
            Self::Waende => "In einen Raum klicken. Die Decke reicht bis zu den Wandachsen.",
        }
    }
}

/// Was das Werkzeug gerade zeichnet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Ziel {
    #[default]
    Decke,
    /// Öffnung in die Decke mit dieser Nummer.
    Oeffnung(u32),
}

/// Sitzungszustand des Deckenwerkzeugs. Nicht im Projekt gespeichert.
#[derive(Clone, Debug, Default)]
pub(crate) struct Werkzeug {
    /// Werkzeug in der Palette gewählt.
    pub(crate) aktiv: bool,
    pub(crate) modus: Modus,
    pub(crate) ziel: Ziel,
    /// Deckentyp für die nächste Decke.
    pub(crate) typ: Option<String>,
    /// Gesetzte Punkte der laufenden Kontur.
    pub(crate) punkte: Vec<Pt>,
    /// Getipptes Maß am Zeiger.
    pub(crate) eingabe: String,
    /// Für eine neue Öffnung gewählte Schichten. `None` heißt alle.
    pub(crate) schichten: Option<Vec<usize>>,
    /// Gewählte Decke für Eigenschaften, Kontextmenü und Öffnungen.
    pub(crate) gewaehlt: Option<u32>,
    /// Eigenschaftenfenster der gewählten Decke offen.
    pub(crate) fenster: bool,
}

pub(crate) const STANDARDTYP: &str = "GD01@1";

impl Werkzeug {
    pub(crate) fn typ(&self) -> &str {
        self.typ.as_deref().unwrap_or(STANDARDTYP)
    }
    /// Bricht die laufende Kontur ab. Liefert, ob etwas abgebrochen wurde.
    pub(crate) fn abbrechen(&mut self) -> bool {
        let lief = !self.punkte.is_empty() || !self.eingabe.is_empty();
        self.punkte.clear();
        self.eingabe.clear();
        lief
    }
    pub(crate) fn beenden(&mut self) {
        self.abbrechen();
        self.aktiv = false;
        self.ziel = Ziel::Decke;
    }
    /// Nimmt getippte Zeichen an. Gibt `true` zurück, wenn sie verbraucht sind.
    pub(crate) fn tippen(&mut self, s: &str) -> bool {
        if s.is_empty()
            || (self.eingabe.is_empty() && !s.chars().any(|c| c.is_ascii_digit() || "=+-.,;".contains(c)))
            || !s.chars().all(|c| "0123456789.,-;+<=° cCmM".contains(c))
            || self.eingabe.len() + s.len() > 64
        {
            return false;
        }
        self.eingabe.push_str(s);
        true
    }
    /// Punkt aus der Eingabe oder dem Zeiger.
    pub(crate) fn punkt(&self, zeiger: Pt) -> R<Pt> {
        if self.eingabe.trim().is_empty() {
            return Ok(zeiger);
        }
        let letzter = self.punkte.last().copied();
        if self.modus == Modus::Rechteck && letzter.is_some() && !self.eingabe.contains(['<', '=']) {
            // Breite;Tiefe in Richtung des Zeigers.
            let a = letzter.unwrap();
            if let Some((x, y)) = self.eingabe.split_once(';') {
                let n = crate::einstieg::length;
                let (bx, by) = (n(x)?, n(y)?);
                let sx = if zeiger.x < a.x { -1. } else { 1. };
                let sy = if zeiger.y < a.y { -1. } else { 1. };
                return Ok(a + Pt::new(bx.abs() * sx, by.abs() * sy));
            }
        }
        crate::flaeche::measure(&self.eingabe, letzter, zeiger)
    }
    /// Setzt einen Punkt. Liefert die fertige Kontur, wenn sie geschlossen ist.
    pub(crate) fn setzen(&mut self, q: Pt, toleranz: f64) -> Option<Vec<Pt>> {
        self.eingabe.clear();
        match self.modus {
            Modus::Rechteck => {
                if let Some(a) = self.punkte.first().copied() {
                    self.punkte.clear();
                    let k = rechteck(a, q);
                    return (crate::platte::flaeche(&k) > 1e-6).then_some(k);
                }
                self.punkte.push(q);
                None
            }
            Modus::Polygon => {
                if self.punkte.len() >= 3 && self.punkte[0].dist(q) <= toleranz {
                    return self.schliessen();
                }
                if self.punkte.last().is_some_and(|l| l.dist(q) <= 1e-6) {
                    return None;
                }
                self.punkte.push(q);
                None
            }
            Modus::Raum | Modus::Waende => None,
        }
    }
    /// Schließt ein Polygon. Gegen den Uhrzeigersinn ausgerichtet.
    pub(crate) fn schliessen(&mut self) -> Option<Vec<Pt>> {
        if self.modus != Modus::Polygon || self.punkte.len() < 3 {
            return None;
        }
        let k = ausrichten(std::mem::take(&mut self.punkte));
        (crate::platte::flaeche(&k) > 1e-6).then_some(k)
    }
    /// Vorschau der laufenden Kontur bis zum Zeiger.
    pub(crate) fn vorschau(&self, zeiger: Pt) -> Vec<Pt> {
        match self.modus {
            Modus::Rechteck => self.punkte.first().map_or(vec![], |&a| rechteck(a, zeiger)),
            Modus::Polygon => {
                let mut v = self.punkte.clone();
                if !v.is_empty() {
                    v.push(zeiger);
                }
                v
            }
            _ => vec![],
        }
    }
    /// Der Auftrag für eine fertige Kontur.
    pub(crate) fn auftrag(&self, kontur: Vec<Pt>, ebene: usize, unterkante: f64) -> Auftrag {
        match self.ziel {
            Ziel::Decke => Auftrag::Anlegen {
                ebene,
                typ: self.typ().into(),
                kontur,
                unterkante,
            },
            Ziel::Oeffnung(decke) => Auftrag::Oeffnung {
                decke,
                oeffnung: Oeffnung {
                    id: 0,
                    name: String::new(),
                    kontur,
                    schichten: self.schichten.clone(),
                },
            },
        }
    }
}

/// Achsparalleles Rechteck gegen den Uhrzeigersinn.
pub(crate) fn rechteck(a: Pt, b: Pt) -> Vec<Pt> {
    let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
    let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
    vec![Pt::new(x0, y0), Pt::new(x1, y0), Pt::new(x1, y1), Pt::new(x0, y1)]
}

/// Richtet einen Ring gegen den Uhrzeigersinn aus.
pub(crate) fn ausrichten(mut k: Vec<Pt>) -> Vec<Pt> {
    if crate::platte::signed(&k) < 0. {
        k.reverse();
    }
    k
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

/// Kontur des kleinsten Raums unter dem Punkt: Wandinnenseite oder Wandachsen.
pub(crate) fn raum_kontur(doc: &crate::kern::Doc, p: Pt, achsen: bool) -> Option<Vec<Pt>> {
    crate::raeume::erkennen(doc)
        .into_iter()
        .filter(|r| innen(&r.punkte, p))
        .min_by(|a, b| a.flaeche.total_cmp(&b.flaeche))
        .map(|r| if achsen && r.achsen.len() >= 3 { r.achsen } else { r.punkte })
        .map(ausrichten)
        .filter(|k| k.len() >= 3 && crate::platte::flaeche(k) > 1e-6)
}

/// Die oberste Decke der Ebene, deren Kontur den Punkt enthält.
pub(crate) fn decke_bei(decken: &super::Decken, ebene: usize, p: Pt) -> Option<u32> {
    decken
        .auf_ebene(ebene)
        .filter(|d| innen(&d.kontur, p))
        .max_by(|a, b| a.z_oben_max().total_cmp(&b.z_oben_max()))
        .map(|d| d.id)
}

impl Decke {
    /// Höchste Oberkante, für die Reihenfolge übereinanderliegender Decken.
    pub(crate) fn z_oben_max(&self) -> f64 {
        self.unterkante + self.typ.dicke()
    }
}
