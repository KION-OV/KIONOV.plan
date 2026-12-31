//! UX-03 · CAD-Arbeitsoberfläche. Links eine feste Werkzeugpalette mit
//! Projektbrowser, über der Zeichenfläche Ansichtsreiter und eine schmale
//! Infoleiste für das aktive Werkzeug. Die Werkzeuge rufen ausschließlich die
//! vorhandenen Fachoperationen auf. Rücknahme, Maßeingabe am Zeiger und
//! Rechtsklickmenüs bleiben unverändert zuständig.
use crate::app::*;
use crate::kern::Pt;
use eframe::egui::*;

pub(crate) mod agent;
mod browser;
pub(crate) mod arbeitsraum;
pub(crate) mod monitor;
mod cae;
pub(crate) mod preisbasis;
pub(crate) use cae::zeilensprung;
mod anschluss;
mod infoleiste;
mod palette;
mod symbole;

pub(crate) use palette::Werkzeug;

/// Breite der linken CAD-Spalte im großen Fenster. Schmaler als der Gewinn
/// beim Einklappen der Navigation (224 → 72 px), damit Einklappen die
/// Zeichenfläche immer vergrößert, auch wenn dabei der Projektbrowser erscheint.
/// Innenränder kommen hinzu (`RAND`).
pub(crate) const BREIT: f32 = 184.;
/// Waagerechter Innenrand der Spalte je Seite, breit und schmal.
const RAND: [i8; 2] = [8, 5];
/// Nur Symbole und Kurzbefehle, ohne Projektbrowser.
pub(crate) const SCHMAL: f32 = 54.;
/// Mindestbreite neben der Navigation, ab der die Spalte erscheint.
const AB_SPALTE: f32 = 860.;
/// Inspektorbreite, die neben der breiten Spalte frei bleiben muss.
const INSPEKTOR: f32 = 340.;
/// Unterhalb dieser Spaltenhöhe stehen die Werkzeuge als Kacheln.
const AB_LISTE: f32 = 820.;

/// Geometriemethode der Linienwerkzeuge (Archicad-Prinzip).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Methode {
    /// Jedes Segment endet nach dem zweiten Punkt.
    Einzeln,
    /// Kettenzeichnen: der Endpunkt beginnt das nächste Segment.
    #[default]
    Zug,
}

/// Referenzlinie, Typ und Oberkante führt die Typwahl (`crate::typwahl`).
#[derive(Default)]
pub(crate) struct Rahmen {
    pub(crate) cae: cae::Arbeitsplatz,
    pub(crate) methode: Methode,
    /// Zugeklappte Gruppen im Projektbrowser.
    pub(crate) zu: std::collections::BTreeSet<&'static str>,
    /// BIM-13 · Zustand des Dachwerkzeugs.
    pub(crate) dach: crate::baukoerper::dach::werkzeug::Werkzeug,
    /// UX-06 · Agentenpanel in der rechten Spalte.
    pub(crate) agent: agent::Panel,
}

/// Breite der Spalte für Fensterbreite und Breite der Bereichsnavigation.
/// Die breite Spalte mit Projektbrowser erscheint nur, wenn neben ihr und dem
/// Inspektor mindestens die halbe Fensterbreite für die Zeichnung bleibt.
/// Sonst bleibt die Symbolleiste. Die Navigation bleibt nach Standard im
/// großen Fenster aufgeklappt; wer sie einklappt, erhält den Projektbrowser.
/// `None` blendet die Spalte aus.
pub(crate) fn spaltenbreite(fenster: f32, navigation: f32, sichtbar: bool) -> Option<f32> {
    let frei = fenster - navigation - BREIT - INSPEKTOR;
    // Im kleinen Fenster gehört die Breite der Zeichnung und der Ansichtsleiste.
    // Werkzeuge bleiben über Kurzbefehle, Infoleiste und Befehlssuche erreichbar.
    (sichtbar && fenster - navigation >= AB_SPALTE)
        .then_some(if frei < fenster * 0.5 { SCHMAL } else { BREIT })
}

/// Bei `Methode::Einzeln` endet ein Wand- oder Linienzug nach jedem Segment.
/// Ein gesetzter Anfangspunkt ohne Segment (Anker gleich Anfang) bleibt.
pub(crate) fn zug_beenden(methode: Methode, tool: Tool, anker: Option<Pt>, anfang: Option<Pt>) -> bool {
    methode == Methode::Einzeln
        && matches!(tool, Tool::Draw(crate::kern::Kind::Wall | crate::kern::Kind::Line))
        && matches!((anker, anfang), (Some(a), Some(b)) if a.dist(b) > 1e-9)
}

impl Plan {
    /// Der Projektbaum bleibt beim Wechsel vom Grundriss zum Gebäudemodell stehen.
    pub(crate) fn cad_rahmen(&self, c: &Context) -> bool {
        self.active_zone() == "entwurf"
            && (!self.perspective || self.house_mode())
            && !self.tech.open
            && !self.out.open
            && !self.st.open
            && !self.ng.open
            && !self.section.open
            && !self.entry.open
            // Der Möbeleditor legt seine Zeichnung über die volle Fläche.
            && !self.furnishing.open
            && !crate::bereich::offen(c)
    }
    fn cad_spaltenbreite(&self, c: &Context) -> Option<f32> {
        let breite = c.screen_rect().width();
        let nav = self.menu_mode(c).width();
        if self.fachraum() && self.book.house.is_some() {
            return (self.rahmen.cae.baum != Some(false) && breite - nav >= 990.).then_some(BREIT);
        }
        if self.perspective && (self.rahmen.cae.baum == Some(false) || breite-nav < 1200.) {
            return None;
        }
        match self.rahmen.cae.baum {
            Some(true) if self.cad_rahmen(c) && breite - nav >= 1000. => Some(BREIT),
            Some(false) => spaltenbreite(breite, nav, self.cad_rahmen(c)).map(|_| SCHMAL),
            _ => spaltenbreite(breite, nav, self.cad_rahmen(c)),
        }
    }
    pub(crate) fn cad_breite(&self, c: &Context) -> f32 {
        self.cad_spaltenbreite(c).unwrap_or(0.)
    }
    /// Linke Spalte mit Werkzeugpalette und Projektbrowser.
    pub(crate) fn cad_spalte(&mut self, c: &Context) {
        let Some(breite) = self.cad_spaltenbreite(c) else {
            return;
        };
        if breite >= BREIT && self.book.house.is_some() {
            SidePanel::left("Projektbaum")
                .resizable(true)
                .default_width(if c.screen_rect().width() > 2000. { 254. } else { 212. })
                .width_range(184. ..= (c.screen_rect().width()*0.22).min(410.))
                .frame(Frame::new().fill(NAVY).inner_margin(8))
                .show(c,|ui|{
                    ui.spacing_mut().item_spacing=vec2(4.,3.);
                    self.projektbaum_fach(ui);
                });
            return;
        }
        SidePanel::left("cad-werkzeuge")
            .resizable(false)
            .exact_width(breite)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .stroke(Stroke::new(1f32, EDGE))
                    .inner_margin(Margin::symmetric(RAND[usize::from(breite < BREIT)], 8)),
            )
            .show(c, |ui| {
                ui.spacing_mut().item_spacing = vec2(2., 2.);
                if breite < BREIT {
                    ScrollArea::vertical()
                        .id_salt("palette-schmal")
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.palette(ui, palette::Form::Schmal));
                    return;
                }
                let form = if ui.available_height() < AB_LISTE {
                    palette::Form::Kacheln
                } else {
                    palette::Form::Liste
                };
                self.palette(ui, form);
                ui.add_space(6.);
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
                ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1f32, EDGE));
                ui.add_space(4.);
                ScrollArea::vertical()
                    .id_salt("projektbrowser")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.projektbrowser(ui));
            });
    }
    /// Beendet einen Zug nach dem ersten Segment, wenn die Infoleiste
    /// Einzelsegmente verlangt. Die Zeichnung selbst bleibt unverändert.
    pub(crate) fn kette_nachfuehren(&mut self) {
        if zug_beenden(self.rahmen.methode, self.tool, self.anchor, self.first)
            && !self.eingabe_aktiv()
        {
            self.anchor = None;
            self.first = None;
        }
    }
}

/// Kleine Gruppenüberschrift wie in der Bereichsnavigation.
fn gruppe(ui: &mut Ui, titel: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.), Sense::hover());
    ui.painter()
        .text(r.left_center() + vec2(4., 1.), Align2::LEFT_CENTER, titel, sem(10.5), SUB);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kern::Kind;

    #[test]
    fn spalte_wird_im_schmalen_fenster_zur_symbolleiste() {
        // Navigation aufgeklappt (224 px) oder als Symbole (72 px).
        assert_eq!(spaltenbreite(1920., 224., true), Some(BREIT));
        assert_eq!(spaltenbreite(1440., 224., true), Some(SCHMAL));
        assert_eq!(spaltenbreite(1440., 72., true), Some(BREIT));
        assert_eq!(spaltenbreite(1280., 72., true), Some(BREIT));
        assert_eq!(spaltenbreite(1024., 72., true), Some(SCHMAL));
        assert_eq!(spaltenbreite(1440., 224., false), None);
        // Kleines Fenster: keine Spalte, Ansichtsleiste behält ihre Breite.
        assert_eq!(spaltenbreite(720., 0., true), None);
        // Einklappen der Navigation vergrößert die Zeichnung trotz breiter Spalte.
        let aussen = |b: f32, r: i8| b + 2. * f32::from(r);
        assert!(aussen(BREIT, RAND[0]) - aussen(SCHMAL, RAND[1]) + 8. < 224. - 72.);
        // Neben breiter Spalte und Inspektor bleibt die halbe Fensterbreite.
        for (f, n) in [(1920., 224.), (1440., 72.), (1280., 72.), (1280., 0.)] {
            if spaltenbreite(f, n, true) == Some(BREIT) {
                assert!(f - n - BREIT - INSPEKTOR >= f * 0.5, "{f} {n}");
            }
        }
    }

    /// Im kleinen Fenster ohne CAD-Spalte bleibt das Gebäude eingepasst. Die
    /// Infoleiste darf beim Wechsel ins Wandwerkzeug nicht wachsen, sonst passt
    /// der Grundriss auf eine winzige Fläche ein (Fensterprobe 720 px).
    #[test]
    fn gebaeude_bleibt_im_kleinen_fenster_eingepasst() {
        for size in [vec2(720., 640.), vec2(1024., 620.), vec2(1440., 900.)] {
            let c = Context::default();
            let mut p = Plan::new(&c);
            let frame = |p: &mut Plan| {
                let _ = c.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ctx| p.ui(ctx),
                );
            };
            p.replace(crate::beispiel::haus(), "Haus am Hof");
            for _ in 0..4 {
                frame(&mut p);
            }
            p.tool(Tool::Draw(Kind::Wall));
            p.anchor = Some(Pt::new(5., 3.));
            p.first = p.anchor;
            for _ in 0..4 {
                frame(&mut p);
            }
            p.tool(Tool::Select);
            p.select(Some(1));
            for _ in 0..4 {
                frame(&mut p);
            }
            let (mut lo, mut hi) = (pos2(f32::MAX, f32::MAX), pos2(f32::MIN, f32::MIN));
            for i in p.doc.items.iter().filter(|i| i.kind == Kind::Wall) {
                for q in [i.a, i.b] {
                    let a = q - p.center;
                    let s = p.area.center() + vec2(a.x as f32, a.y as f32) * p.scale;
                    lo = lo.min(s);
                    hi = hi.max(s);
                }
            }
            let haus = Rect::from_min_max(lo, hi);
            // Kopf 60, Ansichten 46 und Infoleiste höchstens 46 px.
            assert!(p.area.top() <= 152., "{size:?} · Fläche {:?}", p.area);
            assert!(
                p.area.expand(2.).contains_rect(haus) && haus.width() > p.area.width() * 0.4,
                "{size:?} · Fläche {:?} · Haus {haus:?} · Maßstab {}",
                p.area,
                p.scale
            );
        }
    }

    #[test]
    fn einzelsegmente_beenden_nur_begonnene_zuege() {
        let a = Pt::new(0., 0.);
        let b = Pt::new(4., 0.);
        let wand = Tool::Draw(Kind::Wall);
        // Erster Klick: Anker gleich Anfang, der Zug läuft weiter.
        assert!(!zug_beenden(Methode::Einzeln, wand, Some(a), Some(a)));
        // Nach dem ersten Segment endet der Zug.
        assert!(zug_beenden(Methode::Einzeln, wand, Some(b), Some(a)));
        assert!(zug_beenden(Methode::Einzeln, Tool::Draw(Kind::Line), Some(b), Some(a)));
        // Kettenzeichnen und andere Werkzeuge bleiben unberührt.
        assert!(!zug_beenden(Methode::Zug, wand, Some(b), Some(a)));
        assert!(!zug_beenden(Methode::Einzeln, Tool::Box, Some(b), Some(a)));
        assert!(!zug_beenden(Methode::Einzeln, Tool::Draw(Kind::Dim), Some(b), Some(a)));
        assert!(!zug_beenden(Methode::Einzeln, wand, None, None));
    }
}
