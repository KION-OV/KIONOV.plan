//! Abschnitt „Tragfunktion“ in der schmalen Eigenschaftenspalte.
use super::*;

/// Zeichnet den Abschnitt „Tragfunktion“ allein in einer schmalen Spalte.
struct Spalte {
    c: egui::Context,
    book: Book,
    auftrag: Option<Auftrag>,
}
impl Spalte {
    fn bild(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        let feld = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(260., 400.));
        let (book, auftrag) = (&self.book, &mut self.auftrag);
        self.c.run(
            egui::RawInput {
                screen_rect: Some(feld),
                events,
                focused: true,
                ..Default::default()
            },
            |c| {
                egui::CentralPanel::default().show(c, |ui| {
                    if let Some(a) = eigenschaften(ui, book, "item/1") {
                        *auftrag = Some(a);
                    }
                });
            },
        )
    }
    fn ort(&mut self, text: &str) -> Option<egui::Pos2> {
        for _ in 0..3 {
            self.bild(vec![]);
        }
        let feld = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(260., 400.));
        self.bild(vec![]).shapes.iter().find_map(|s| {
            let egui::Shape::Text(t) = &s.shape else {
                return None;
            };
            let r = egui::Rect::from_min_size(t.pos, t.galley.size());
            (t.galley.text() == text && feld.contains_rect(r)).then_some(r.center())
        })
    }
    fn klick(&mut self, text: &str) {
        let pos = self
            .ort(text)
            .unwrap_or_else(|| panic!("Nicht sichtbar · {text}"));
        self.bild(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.bild(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        self.bild(vec![]);
    }
}

/// Erst Quelle und Stand machen das Übernehmen möglich.
#[test]
fn eigenschaften_verlangen_quelle_und_stand() {
    let c = egui::Context::default();
    // Lädt die Schriften der Anwendung in denselben Kontext.
    let _p = Plan::new(&c);
    let mut s = Spalte {
        c,
        book: Book::default(),
        auftrag: None,
    };
    assert!(s.ort("ungeklärt · keine belegte Angabe").is_some());
    assert!(s.ort("Tragangabe übernehmen").is_none());
    s.klick("tragend");
    assert!(s.ort("Quelle angeben.").is_some());
    s.klick("Tragangabe übernehmen");
    assert_eq!(s.auftrag, None, "Ohne Quelle bleibt die Taste gesperrt");
    for (feld, wert) in [
        ("Quelle, z. B. Tragwerksplan", "Statik"),
        ("Stand, z. B. Index B oder Datum", "Index B"),
    ] {
        s.klick(feld);
        s.bild(vec![egui::Event::Text(wert.into())]);
    }
    assert!(s.ort("Bisher ungeklärt · neu tragend").is_some());
    s.klick("Tragangabe übernehmen");
    let soll = angeben(&["item/1".into()], true, "Statik", "Index B");
    assert_eq!(s.auftrag, Some(soll));
}
