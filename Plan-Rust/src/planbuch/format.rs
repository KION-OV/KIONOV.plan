//! PLN-18 · Papierformate der Ausführungspläne: Ränder, Faltung, Lage von
//! Plankopf und Zeichenfläche und die Wahl des kleinsten Blatts. Reine
//! Rechnung in Millimetern, Sollwerte in `Test/PLN-18/Handrechnung.md`.
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};

/// Querformate A3 bis A0.
pub(super) const FORMATE: [(&str, f32, f32); 4] =
    [("A3", 420., 297.), ("A2", 594., 420.), ("A1", 841., 594.), ("A0", 1189., 841.)];
/// Gefaltet passt jedes Blatt auf A4 hoch.
const A4: Vec2 = vec2(210., 297.);
pub(super) const HEFTRAND: f32 = 20.;
pub(super) const RAND: f32 = 10.;
/// Ganzes Faltfeld. Plankopf und rechter Rand füllen genau eines.
pub(super) const FELD: f32 = A4.x - HEFTRAND;
pub(super) const PLANKOPF: Vec2 = vec2(FELD - RAND, 105.);
/// Schmalere Restfelder lassen sich schlecht falten.
const SCHMAL: f32 = 80.;
/// Verlängerung in ganzen Faltfeldern.
pub(super) const STUFEN: u32 = 5;
/// Abstand der Zeichnung zum Rahmen und zur rechten Spalte.
const LUFT: f32 = 5.;
/// Abstand zwischen zwei Zeichnungen.
const ABSTAND: f32 = 6.;

/// Papier eines Ausführungsplans.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Papier {
    /// 0 bis 3 für A3 bis A0.
    pub format: usize,
    /// Zusätzliche Faltfelder von je 190 mm in der Breite.
    #[serde(default, skip_serializing_if = "ist_null")]
    pub laenger: u32,
}
fn ist_null(n: &u32) -> bool {
    *n == 0
}
impl Papier {
    pub fn gueltig(self) -> bool {
        // A3 wird nicht verlängert. Der Plankopf würde sonst gefaltet.
        self.format < FORMATE.len() && self.laenger <= if self.format == 0 { 0 } else { STUFEN }
    }
    pub fn groesse(self) -> Vec2 {
        let (_, w, h) = FORMATE[self.format.min(FORMATE.len() - 1)];
        vec2(w + FELD * self.laenger as f32, h)
    }
    /// `A1`, verlängert `A1 + 380`.
    pub fn name(self) -> String {
        let name = FORMATE[self.format.min(FORMATE.len() - 1)].0;
        if self.laenger == 0 { name.into() } else { format!("{name} + {:.0}", FELD * self.laenger as f32) }
    }
    /// Alle Größen, die kleinste zuerst. Ein verlängertes Blatt zählt mehr,
    /// damit die üblichen Formate Vorrang haben.
    fn nach_groesse() -> Vec<Self> {
        let mut alle: Vec<Self> = (0..FORMATE.len())
            .flat_map(|format| (0..=STUFEN).map(move |laenger| Self { format, laenger }))
            .filter(|p| p.gueltig())
            .collect();
        let gewicht = |p: &Self| {
            let g = p.groesse();
            g.x * g.y * if p.laenger > 0 { 1.3 } else { 1. }
        };
        alle.sort_by(|a, b| gewicht(a).total_cmp(&gewicht(b)));
        alle
    }

    pub fn rahmen(self) -> Rect {
        let g = self.groesse();
        Rect::from_min_max(pos2(HEFTRAND, RAND), pos2(g.x - RAND, g.y - RAND))
    }
    /// Unten rechts, liegt nach dem Falten oben.
    pub fn plankopf(self) -> Rect {
        let r = self.rahmen();
        Rect::from_min_max(r.max - PLANKOPF, r.max)
    }
    /// Rechte Spalte über dem Plankopf für Legende und Übersicht.
    pub fn spalte(self) -> Rect {
        let (r, k) = (self.rahmen(), self.plankopf());
        Rect::from_min_max(pos2(k.left(), r.top()), k.right_top())
    }
    pub fn zeichenflaeche(self) -> Rect {
        let r = self.rahmen();
        Rect::from_min_max(r.min, pos2(self.plankopf().left(), r.bottom())).shrink(LUFT)
    }

    /// Breiten der Faltfelder von links. Jedes zweite läuft zurück, zusammen
    /// ergeben sie 210 mm.
    pub fn felder(self) -> Vec<f32> {
        let b = self.groesse().x;
        // So breit sind alle Felder zusammen, die zurücklaufen.
        let zurueck = (b - A4.x) * 0.5;
        if zurueck <= FELD {
            return vec![b - zurueck - FELD, zurueck, FELD];
        }
        // A2: Zwei gleiche Felder, der Heftrand bleibt bis auf 2 mm frei.
        if zurueck <= FELD + 2. {
            return vec![A4.x, zurueck, zurueck];
        }
        let mut ganze = (zurueck / FELD).floor() as usize;
        let mut rest = zurueck - FELD * ganze as f32;
        let mut paare = usize::from(rest > 0.01);
        if paare == 1 && rest < SCHMAL {
            ganze -= 1;
            rest = (rest + FELD) * 0.5;
            paare = 2;
        }
        let mut out = vec![A4.x];
        out.extend(vec![rest; 2 * paare]);
        out.extend(vec![FELD; 2 * ganze]);
        out
    }
    /// Senkrechte Falten, x von links.
    pub fn falten_x(self) -> Vec<f32> {
        let felder = self.felder();
        let mut x = 0.;
        felder[..felder.len() - 1]
            .iter()
            .map(|f| {
                x += f;
                x
            })
            .collect()
    }
    /// Waagrechte Falten, y von oben. Gefaltet wird von unten alle 297 mm.
    pub fn falten_y(self) -> Vec<f32> {
        let mut y = self.groesse().y - A4.y;
        let mut out = Vec::new();
        while y > 0.5 {
            out.push(y);
            y -= A4.y;
        }
        out
    }
}

/// Ordnet Zeichnungen in Reihen und verteilt den freien Platz gleichmäßig.
/// `None`, wenn das Papier nicht reicht.
pub(super) fn verteilen(groessen: &[Vec2], flaeche: Rect) -> Option<Vec<Pos2>> {
    let mut reihen: Vec<(Vec2, Vec<usize>)> = Vec::new();
    for (i, g) in groessen.iter().enumerate() {
        match reihen.last_mut() {
            Some((r, wer)) if r.x + ABSTAND + g.x <= flaeche.width() + 1e-3 => {
                r.x += ABSTAND + g.x;
                r.y = r.y.max(g.y);
                wer.push(i);
            }
            _ => reihen.push((*g, vec![i])),
        }
    }
    let hoch = reihen.iter().map(|r| r.0.y).sum::<f32>() + ABSTAND * reihen.len().saturating_sub(1) as f32;
    let breit = reihen.iter().map(|r| r.0.x).fold(0., f32::max);
    if breit > flaeche.width() + 1e-3 || hoch > flaeche.height() + 1e-3 {
        return None;
    }
    let mut out = vec![Pos2::ZERO; groessen.len()];
    let mut y = flaeche.top() + (flaeche.height() - hoch) * 0.5;
    for (r, wer) in reihen {
        let mut x = flaeche.left() + (flaeche.width() - r.x) * 0.5;
        for i in wer {
            out[i] = pos2(x, y);
            x += groessen[i].x + ABSTAND;
        }
        y += r.y + ABSTAND;
    }
    Some(out)
}
/// Kleinstes Papier, auf dem alle Zeichnungen und die rechte Spalte Platz
/// haben, mit der Lage jeder Zeichnung.
pub(super) fn einpassen(groessen: &[Vec2], spalte: impl Fn(Papier) -> bool) -> Option<(Papier, Vec<Pos2>)> {
    let mut knapp = None;
    for p in Papier::nach_groesse() {
        let Some(orte) = verteilen(groessen, p.zeichenflaeche()) else { continue };
        if spalte(p) {
            return Some((p, orte));
        }
        // Reicht keine Spalte, gilt das kleinste Blatt für die Zeichnung.
        knapp.get_or_insert((p, orte));
    }
    knapp
}
