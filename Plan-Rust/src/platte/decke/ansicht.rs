//! Darstellung der Decken außerhalb des Grundrisses: Dreiecke für die
//! 3D-Ansicht, Schichtflächen für den Gebäudeschnitt und Zeilen für den
//! Mengenauszug. Alle Werte stammen aus [`super::geometrie`].
use super::{geometrie, Decke, Rolle};
use crate::detail::Book;
use crate::kern::Pt;

/// Farbe je Rolle als RGB.
pub(crate) fn rgb(rolle: Rolle) -> [u8; 3] {
    let c = super::dialog::farbe(rolle);
    [c.r(), c.g(), c.b()]
}

/// Nur in der 3D-Ansicht: Abstand zur gleich hohen Geschossplatte.
pub(crate) const ANZEIGE_VERSATZ: f64 = 0.002;

fn sichtbar(d: &Decke, single: Option<usize>) -> bool {
    single.is_none_or(|e| e == d.ebene)
}

/// Dreiecke aller Schichtkörper mit absoluter Höhe. Bei der Explosionsansicht
/// rückt jede Ebene um `gap` nach oben. `single` zeigt nur eine Ebene.
pub(crate) fn flaechen(book: &Book, gap: f64, single: Option<usize>, mut f: impl FnMut([(Pt, f64); 3], [u8; 3])) {
    for d in book.decken.liste.values().filter(|d| sichtbar(d, single)) {
        let Ok(koerper) = geometrie::koerper(d) else {
            continue;
        };
        // 2 mm über der Geschossplatte, deren Oberkante auf demselben
        // Fertigfußboden liegt. Sonst flackern die deckungsgleichen Flächen.
        let dz = gap * d.ebene as f64 + ANZEIGE_VERSATZ;
        let p = |q: [f64; 3]| (Pt::new(q[0], q[1]), q[2] + dz);
        for k in &koerper {
            let farbe = rgb(k.rolle);
            for t in k.oben.iter().chain(&k.unten) {
                f(t.map(p), farbe);
            }
            // Seiten etwas dunkler, damit die Schichtfugen sichtbar bleiben.
            let seite = farbe.map(|c| (c as f32 * 0.82) as u8);
            for [a, b, c, e] in &k.seiten {
                f([p(*a), p(*b), p(*c)], seite);
                f([p(*a), p(*c), p(*e)], seite);
            }
        }
    }
}

/// Schichtstücke im Gebäudeschnitt als Vierecke (Abstand ab A, Höhe) mit
/// Füllfarbe im Format des Schnittbilds (0xRRGGBB).
pub(crate) fn schnitt(book: &Book, a: Pt, b: Pt) -> Vec<([[f64; 2]; 4], u32)> {
    let mut out = Vec::new();
    for d in book.decken.liste.values() {
        let Ok(teile) = geometrie::schnitt(d, a, b) else {
            continue;
        };
        for t in teile {
            let [r, g, bl] = rgb(t.rolle);
            let farbe = (r as u32) << 16 | (g as u32) << 8 | bl as u32;
            out.push((
                [
                    [t.von, t.unten[0]],
                    [t.bis, t.unten[1]],
                    [t.bis, t.oben[1]],
                    [t.von, t.oben[0]],
                ],
                farbe,
            ));
        }
    }
    out
}

/// Eine Zeile im Mengenauszug.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub(crate) ebene: usize,
    pub(crate) name: String,
    pub(crate) geometrie: String,
    /// Mittlere Dicke, damit Nettofläche × Dicke das Volumen ergibt.
    pub(crate) dicke: f64,
    pub(crate) brutto: f64,
    pub(crate) abzug: f64,
}

/// Je Decke und Schicht eine Zeile, Belag zuerst.
pub(crate) fn mengenzeilen(book: &Book) -> Vec<Zeile> {
    let mut out = Vec::new();
    for d in book.decken.liste.values() {
        let Ok(mengen) = geometrie::mengen(d) else {
            continue;
        };
        for m in mengen.iter().rev() {
            let brutto = geometrie::umriss(d, m.schicht)
                .map(|u| crate::platte::flaeche(&u.punkte))
                .unwrap_or(m.flaeche);
            let dicke = if m.flaeche > 1e-9 { m.volumen / m.flaeche } else { 0. };
            let mut geometrie = format!("{} · Schicht {}/{}", d.typ.id, m.schicht + 1, d.schichten());
            if m.dicke_max - m.dicke_min > 5e-4 {
                geometrie.push_str(&format!(
                    " · Gefälle {:.0}–{:.0} mm",
                    m.dicke_min * 1000.,
                    m.dicke_max * 1000.
                ));
            }
            if m.randstreifen > 0. {
                geometrie.push_str(&format!(" · Randstreifen {:.2} m", m.randstreifen).replace('.', ","));
            }
            out.push(Zeile {
                ebene: d.ebene,
                name: format!("D-{:02} {} · {}", d.id, m.rolle.label(), m.baustoff),
                geometrie,
                dicke,
                brutto,
                abzug: (brutto - m.flaeche).max(0.),
            });
        }
    }
    out
}
