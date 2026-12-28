//! Feste, gruppierte Werkzeugpalette links neben der Zeichenfläche.
//! Jedes Werkzeug ruft eine vorhandene Fachoperation auf.
use super::*;
use crate::einstieg::Action;
use crate::kern::Kind;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Werkzeug {
    Auswahl,
    Wand,
    Tuer,
    Fenster,
    Decke,
    Dach,
    Treppe,
    Stuetze,
    /// BIM-33: Gebäudeachsen.
    Achsen,
    /// BIM-11: Luftraum, Rücksprung und Teilgeschoss.
    Luftraum,
    Raum,
    Bemassung,
    Text,
    Schnitt,
    Linie,
    Kreis,
}

pub(crate) struct Eintrag {
    pub(crate) werkzeug: Werkzeug,
    pub(crate) name: &'static str,
    /// Kurzbefehl ohne Zusatztaste. Fehlt bei noch nicht umgesetzten Werkzeugen.
    pub(crate) taste: Option<Key>,
    pub(crate) symbol: &'static str,
    pub(crate) hinweis: &'static str,
}
const fn e(
    werkzeug: Werkzeug,
    name: &'static str,
    taste: Option<Key>,
    symbol: &'static str,
    hinweis: &'static str,
) -> Eintrag {
    Eintrag { werkzeug, name, taste, symbol, hinweis }
}

/// Reihenfolge wie in Archicad und Revit: Auswahl, Bauteile, Dokumentation,
/// 2D-Zeichnen. Seltene Befehle stehen in der Befehlssuche (Strg+K).
pub(crate) const GRUPPEN: &[(&str, &[Eintrag])] = &[
    (
        "AUSWAHL",
        &[e(Werkzeug::Auswahl, "Auswahl", Some(Key::V), "select", "Bauteil wählen, Rahmen ziehen oder Griffe verschieben")],
    ),
    (
        "BAUTEILE",
        &[
            e(Werkzeug::Wand, "Wand", Some(Key::W), "wall", "Wand oder Wandzug zeichnen"),
            e(Werkzeug::Tuer, "Tür", Some(Key::T), "door", "Tür in eine Wand setzen"),
            e(Werkzeug::Fenster, "Fenster", Some(Key::F), "window", "Fenster in eine Wand setzen"),
            e(Werkzeug::Decke, "Decke", Some(Key::N), "slab", "Platten und Geschossdecken mit Kontur und Aussparungen"),
            e(Werkzeug::Dach, "Dach", Some(Key::U), "roof", "Flach-, Pult-, Sattel- und Walmdach mit Gauben und Abläufen"),
            e(Werkzeug::Treppe, "Treppe", Some(Key::G), "stair", "Treppe zeichnen: gerade, L, U oder gewendelt, mit Deckenöffnung"),
            e(Werkzeug::Stuetze, "Stütze", Some(Key::C), "column", "Stütze, Stützenraster oder Träger setzen"),
            e(Werkzeug::Achsen, "Achsen", Some(Key::I), "axes", "Achsraster 1, 2, 3 und A, B, C zeichnen, Bauteile daran binden"),
            e(Werkzeug::Luftraum, "Luftraum", Some(Key::Q), "void", "Luftraum, Rücksprung oder Teilgeschoss (Split-Level) zeichnen"),
            e(Werkzeug::Raum, "Raum", Some(Key::R), "rect", "Raum aus vier Wänden über zwei Ecken"),
        ],
    ),
    (
        "DOKUMENTATION",
        &[
            e(Werkzeug::Bemassung, "Bemaßung", Some(Key::M), "dim", "Abstand zwischen zwei Punkten bemaßen"),
            e(Werkzeug::Text, "Text", Some(Key::X), "text", "Text, Hinweis oder Bauteilbeschriftung setzen"),
            e(Werkzeug::Schnitt, "Schnitt", Some(Key::S), "section", "Gebäudeschnitt neben dem Grundriss zeigen"),
        ],
    ),
    (
        "ZEICHNEN",
        &[
            e(Werkzeug::Linie, "Linie", Some(Key::L), "line", "Linie oder Linienzug"),
            e(Werkzeug::Kreis, "Kreis", Some(Key::K), "circle", "Mittelpunkt und Radius"),
        ],
    ),
];

impl Werkzeug {
    /// Werkzeuge, die direkt im Grundriss zeichnen.
    pub(crate) fn tool(self) -> Option<Tool> {
        Some(match self {
            Self::Auswahl => Tool::Select,
            Self::Wand => Tool::Draw(Kind::Wall),
            Self::Tuer => Tool::Draw(Kind::Door),
            Self::Fenster => Tool::Draw(Kind::Window),
            Self::Raum => Tool::Box,
            Self::Bemassung => Tool::Draw(Kind::Dim),
            Self::Linie => Tool::Draw(Kind::Line),
            Self::Kreis => Tool::Draw(Kind::Circle),
            _ => return None,
        })
    }
    pub(crate) fn verfuegbar(self) -> bool {
        // Seit CAD-13 sind alle Werkzeuge der Palette umgesetzt.
        let _ = self;
        true
    }
    pub(crate) fn eintrag(self) -> &'static Eintrag {
        GRUPPEN
            .iter()
            .flat_map(|(_, liste)| liste.iter())
            .find(|e| e.werkzeug == self)
            .expect("Jedes Werkzeug steht in der Palette")
    }
    /// Das Palettenwerkzeug zum aktiven Zeichenwerkzeug.
    pub(crate) fn von(tool: Tool) -> Option<Self> {
        GRUPPEN
            .iter()
            .flat_map(|(_, liste)| liste.iter())
            .map(|e| e.werkzeug)
            .find(|w| w.tool() == Some(tool))
    }
}

pub(crate) fn taste(k: Key) -> &'static str {
    k.name()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    /// Symbol, Name und Kurzbefehl in einer Zeile.
    Liste,
    /// Vier Kacheln je Zeile mit Symbol und Kurzbefehl.
    Kacheln,
    /// Eine Spalte mit Symbol und Kurzbefehl.
    Schmal,
}

impl Plan {
    /// Aktiviert ein Palettenwerkzeug über die vorhandenen Fachoperationen.
    pub(crate) fn werkzeug(&mut self, w: Werkzeug) {
        if !w.verfuegbar() {
            self.note(format!("{} ist noch nicht umgesetzt.", w.eintrag().name), false);
            return;
        }
        if let Some(t) = w.tool() {
            self.tool(t);
            return;
        }
        match w {
            // BIM-12: eigenes Deckenwerkzeug im Grundriss.
            Werkzeug::Decke => self.decke_starten(),
            // BIM-13: eigenes Dachwerkzeug im Grundriss.
            Werkzeug::Dach => self.dach_starten(),
            Werkzeug::Treppe => self.run_entry_action(Action::Stairs),
            // CAD-14: Text im Grundriss.
            Werkzeug::Text => self.text_starten(),
            // CAD-13: Stützen, Stützenraster und Träger im Grundriss.
            Werkzeug::Stuetze => self.stuetze_starten(),
            Werkzeug::Achsen => self.achsen_starten(), // BIM-33
            // BIM-11: Luftraum, Rücksprung und Teilgeschoss im Grundriss.
            Werkzeug::Luftraum => self.teilgeschoss_palette(),
            Werkzeug::Schnitt => {
                if !self.section.panes.section_visible() {
                    self.split_section()
                }
            }
            _ => {}
        }
    }
    pub(crate) fn werkzeug_aktiv(&self, w: Werkzeug) -> bool {
        match w {
            Werkzeug::Decke => self.decke_aktiv(),
            Werkzeug::Dach => self.dach_aktiv(),
            Werkzeug::Treppe => self.st.open || self.treppe_aktiv(),
            Werkzeug::Text => self.text_aktiv(),
            Werkzeug::Stuetze => self.stuetze_aktiv(),
            Werkzeug::Achsen => self.achsen_aktiv(), // BIM-33
            Werkzeug::Luftraum => self.teilgeschoss_aktiv(),
            Werkzeug::Schnitt => self.section.panes.section_visible(),
            _ => w.tool() == Some(self.tool) && !self.perspective,
        }
    }
    /// UX-06 · Die Palette als Menü für Fenster ohne Werkzeugspalte.
    pub(super) fn werkzeugmenue(&mut self, ui: &mut Ui) {
        ui.set_min_width(214.);
        let frei = self.proposal.is_none();
        for (titel, liste) in GRUPPEN {
            gruppe(ui, titel);
            for eintrag in *liste {
                let an = (frei || eintrag.werkzeug == Werkzeug::Auswahl) && eintrag.werkzeug.verfuegbar();
                let knopf = Button::new(eintrag.name)
                    .shortcut_text(eintrag.taste.map_or("", taste))
                    .selected(self.werkzeug_aktiv(eintrag.werkzeug));
                if ui.add_enabled(an, knopf).on_hover_text(eintrag.hinweis).clicked() {
                    ui.close_menu();
                    self.werkzeug(eintrag.werkzeug);
                }
            }
        }
    }
    pub(super) fn palette(&mut self, ui: &mut Ui, form: Form) {
        let frei = self.proposal.is_none();
        for (n, (titel, liste)) in GRUPPEN.iter().enumerate() {
            match form {
                Form::Liste => gruppe(ui, titel),
                _ if n > 0 => {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 7.), Sense::hover());
                    ui.painter()
                        .hline(r.shrink2(vec2(4., 0.)).x_range(), r.center().y, Stroke::new(1f32, EDGE));
                }
                _ => {}
            }
            let mut zeile = |ui: &mut Ui, eintrag: &Eintrag| {
                let aktiv = self.werkzeug_aktiv(eintrag.werkzeug);
                let an = (frei || eintrag.werkzeug == Werkzeug::Auswahl) && eintrag.werkzeug.verfuegbar();
                let a = ui
                    .add_enabled_ui(an, |ui| knopf(ui, eintrag, aktiv, form))
                    .inner;
                if a.clicked() {
                    self.werkzeug(eintrag.werkzeug)
                }
            };
            if form == Form::Kacheln {
                for reihe in liste.chunks(4) {
                    ui.horizontal(|ui| {
                        for eintrag in reihe {
                            zeile(ui, eintrag)
                        }
                    });
                }
            } else {
                for eintrag in *liste {
                    zeile(ui, eintrag)
                }
            }
        }
    }
}

fn knopf(ui: &mut Ui, e: &Eintrag, aktiv: bool, form: Form) -> Response {
    let groesse = match form {
        Form::Liste => vec2(ui.available_width(), 29.),
        Form::Kacheln => vec2((ui.available_width() - 6.) / 4., 40.).max(vec2(40., 40.)),
        Form::Schmal => vec2(ui.available_width(), 40.),
    };
    let (r, a) = ui.allocate_exact_size(groesse, Sense::click());
    let p = ui.painter();
    let an = ui.is_enabled();
    let farbe = if !an {
        EDGE
    } else if aktiv {
        TEAL
    } else {
        INK
    };
    if aktiv || (a.hovered() && an) {
        p.rect_filled(r, 7, if aktiv { SOFT } else { PAPER });
    }
    if aktiv {
        p.rect_filled(
            Rect::from_center_size(r.left_center() + vec2(1.5, 0.), vec2(3., r.height() - 10.)),
            2,
            TEAL,
        );
    }
    let taste = e.taste.map(taste).unwrap_or("");
    match form {
        Form::Liste => {
            symbole::zeichnen(p, r.left_center() + vec2(17., 0.), e.symbol, farbe);
            p.text(
                r.left_center() + vec2(34., 0.),
                Align2::LEFT_CENTER,
                e.name,
                if aktiv { sem(13.) } else { FontId::proportional(13.) },
                if an { INK } else { SUB },
            );
            p.text(r.right_center() - vec2(8., 0.), Align2::RIGHT_CENTER, taste, sem(11.), SUB);
        }
        _ => {
            symbole::zeichnen(p, r.center() - vec2(0., 5.), e.symbol, farbe);
            p.text(r.center_bottom() - vec2(0., 7.), Align2::CENTER_CENTER, taste, sem(10.), SUB);
        }
    }
    let titel = if taste.is_empty() {
        format!("{} · {}", e.name, e.hinweis)
    } else {
        format!("{}   {taste}\n{}", e.name, e.hinweis)
    };
    a.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, an, aktiv, e.name));
    a.on_hover_text(titel).on_disabled_hover_text(if e.werkzeug.verfuegbar() {
        "Zuerst den Vorschlag prüfen."
    } else {
        "Noch nicht umgesetzt."
    })
    .on_hover_cursor(CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_enthaelt_alle_cad_werkzeuge_mit_eindeutigen_tasten() {
        let namen: Vec<_> = GRUPPEN.iter().flat_map(|(_, l)| l.iter().map(|e| e.name)).collect();
        for soll in [
            "Auswahl", "Wand", "Tür", "Fenster", "Decke", "Raum", "Treppe", "Dach", "Stütze",
            "Bemaßung", "Text", "Schnitt",
        ] {
            assert!(namen.contains(&soll), "{soll} fehlt");
        }
        let tasten: Vec<_> = GRUPPEN
            .iter()
            .flat_map(|(_, l)| l.iter().filter_map(|e| e.taste))
            .collect();
        let mut einmalig = tasten.clone();
        einmalig.sort_by_key(|k| k.name());
        einmalig.dedup();
        assert_eq!(einmalig.len(), tasten.len(), "Kurzbefehle doppelt vergeben");
        // Nur umgesetzte Werkzeuge haben einen Kurzbefehl.
        for (_, l) in GRUPPEN {
            for e in *l {
                assert_eq!(e.taste.is_some(), e.werkzeug.verfuegbar(), "{}", e.name);
            }
        }
    }

    #[test]
    fn zeichenwerkzeuge_entsprechen_den_bisherigen_tasten() {
        // Die bisherigen Tastenkürzel aus der Werkzeugleiste bleiben gültig.
        for (w, k) in [
            (Werkzeug::Auswahl, Key::V),
            (Werkzeug::Wand, Key::W),
            (Werkzeug::Raum, Key::R),
            (Werkzeug::Tuer, Key::T),
            (Werkzeug::Fenster, Key::F),
            (Werkzeug::Linie, Key::L),
            (Werkzeug::Kreis, Key::K),
            (Werkzeug::Bemassung, Key::M),
            (Werkzeug::Treppe, Key::G),
            (Werkzeug::Schnitt, Key::S),
        ] {
            assert_eq!(w.eintrag().taste, Some(k), "{w:?}");
        }
        assert_eq!(Werkzeug::von(Tool::Box), Some(Werkzeug::Raum));
        assert_eq!(Werkzeug::von(Tool::Draw(Kind::Wall)), Some(Werkzeug::Wand));
        assert_eq!(Werkzeug::von(Tool::Pan), None);
    }
}
