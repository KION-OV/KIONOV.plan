//! Kurzer Hinweis am unteren Rand. Er steht im Vordergrund und darf deshalb
//! keine Bedienung verdecken, die gerade offen ist.
use eframe::egui::{Context, Order, Rect};

/// So viele Zeichen einer Erfolgsmeldung stehen höchstens im Hinweis.
const LANG: usize = 240;

/// Ob ein offener Bereich, ein Dialog oder ein Fenster unter dem Hinweis
/// liegt. Dann wird er nur gemalt und nimmt keine Klicks an.
pub(crate) fn verdeckt(c: &Context, hinweis: Rect) -> bool {
    crate::bereich::offen(c)
        || c.memory(|m| {
            m.top_modal_layer().is_some()
                || m.areas()
                    .visible_layer_ids()
                    .iter()
                    .filter(|l| l.order == Order::Middle)
                    .filter_map(|l| m.area_rect(l.id))
                    .any(|r| r.intersects(hinweis))
        })
}

/// Viele Änderungen in einem Schritt ergäben einen Hinweis über das halbe
/// Bild. Gekürzt wird die Aufzählung, der letzte Satz bleibt. Fehler stehen
/// immer vollständig da.
pub(crate) fn kurz(text: &str, fehler: bool) -> String {
    if fehler || text.chars().count() <= LANG {
        return text.to_string();
    }
    let (liste, schluss) = match text.rsplit_once(". ") {
        Some((l, s)) if s.chars().count() <= LANG / 2 => (l, format!(". {s}")),
        _ => (text, String::new()),
    };
    let platz = LANG - schluss.chars().count();
    if liste.chars().count() <= platz {
        return text.to_string();
    }
    let anfang: String = liste.chars().take(platz).collect();
    format!("{} …{schluss}", anfang.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2, Area, Id, RawInput, Window};

    #[test]
    fn lange_erfolgsmeldung_behaelt_den_letzten_satz() {
        let liste = vec!["Teilstrecke 7 geändert"; 40].join(" · ");
        let text = format!("{liste}. Strg+Z nimmt es zurück.");
        let k = kurz(&text, false);
        assert!(k.chars().count() <= LANG + 2, "{k}");
        assert!(k.starts_with("Teilstrecke 7 geändert"));
        assert!(k.ends_with(" …. Strg+Z nimmt es zurück."), "{k}");
        assert_eq!(kurz(&text, true), text, "Fehler bleiben vollständig");
        assert_eq!(kurz("Wand geändert.", false), "Wand geändert.");
        let ohne_satz = "ä".repeat(900);
        assert_eq!(kurz(&ohne_satz, false).chars().count(), LANG + 2);
    }

    #[test]
    fn nur_ein_fenster_unter_dem_hinweis_zaehlt() {
        let c = Context::default();
        let unten = Rect::from_min_size(pos2(20., 700.), vec2(400., 60.));
        let oben = Rect::from_min_size(pos2(20., 0.), vec2(400., 40.));
        let mut lage = [true; 4];
        for _ in 0..3 {
            let _ = c.run(RawInput::default(), |c| {
                lage[0] = verdeckt(c, unten);
                Area::new(Id::new("Hinweis")).order(Order::Foreground).fixed_pos(unten.min).show(c, |ui| {
                    ui.label("Der Hinweis selbst zählt nicht.");
                });
            });
        }
        for _ in 0..3 {
            let _ = c.run(RawInput::default(), |c| {
                Window::new("Fenster").fixed_pos(pos2(100., 500.)).show(c, |ui| {
                    ui.allocate_space(vec2(300., 300.));
                });
                lage[1] = verdeckt(c, unten);
                lage[2] = verdeckt(c, oben);
            });
        }
        for _ in 0..3 {
            let _ = c.run(RawInput::default(), |c| lage[3] = verdeckt(c, unten));
        }
        assert_eq!(lage, [false, true, false, false]);
    }
}
