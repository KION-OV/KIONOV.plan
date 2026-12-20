//! Der nächste Zeichenschritt und die Maße des aktuellen Entwurfs.
use super::*;

fn messwerte(tool: Tool, a: Pt, b: Pt, hoehe: f64) -> [(&'static str, String); 2] {
    let d = b - a;
    let m = |v| format!("{} m", number(v));
    let flaeche = |v| format!("{} m²", number(v));
    let l = a.dist(b);
    match tool {
        Tool::Box => [
            ("Achsfläche", flaeche((d.x * d.y).abs())),
            ("Umfang", m(2. * (d.x.abs() + d.y.abs()))),
        ],
        Tool::Draw(Kind::Wall) => [("Achslänge", m(l)), ("Fläche brutto", flaeche(l * hoehe))],
        Tool::Draw(Kind::Circle) => [("Radius", m(l)), ("Durchmesser", m(2. * l))],
        _ => [
            ("Länge", m(l)),
            (
                "Winkel",
                format!("{}°", number(d.y.atan2(d.x).to_degrees())),
            ),
        ],
    }
}

impl Plan {
    pub(super) fn tool_panel(&mut self, ui: &mut Ui) {
        header(ui, self.tool.title(), "Werkzeug");
        let begonnen = self.anchor.is_some();
        // Typ, Referenzlinie, Oberkante, Stärke und Breite stellt die
        // Infoleiste über der Zeichenfläche ein (UX-03 mit dem Widget aus
        // UX-04). Hier stehen der nächste Schritt und die Live-Maße.
        let schritt = match self.tool {
            Tool::Box | Tool::Draw(Kind::Wall) => match (self.tool, begonnen) {
                (Tool::Box, true) => "Gegenüberliegende Ecke setzen",
                (Tool::Box, false) => "Erste Ecke setzen",
                (_, true) => "Nächsten Wandpunkt setzen",
                _ => "Wandanfang setzen",
            },
            Tool::Draw(Kind::Door | Kind::Window) => "Mitte auf der Wand setzen",
            Tool::Draw(Kind::Line | Kind::Dim) if begonnen => "Endpunkt setzen",
            Tool::Draw(Kind::Line | Kind::Dim) => "Startpunkt setzen",
            Tool::Draw(Kind::Circle) if begonnen => "Radius festlegen",
            Tool::Draw(Kind::Circle) => "Mittelpunkt setzen",
            Tool::Draw(Kind::Air | Kind::Light) => "Position im Plan setzen",
            Tool::Select => "Bauteil wählen oder Rahmen ziehen",
            Tool::Pan => "Zeichenfläche ziehen",
        };
        ui.label(RichText::new(schritt).size(13.).color(SUB));
        if let Some(a) = self.anchor.filter(|_| self.tool.needs_end()) {
            let b = if self.eingabe_aktiv() {
                self.eingabe_punkt(self.cursor).ok()
            } else {
                Some(self.cursor)
            };
            if let Some(b) = b.filter(|b| a.dist(*b) > 1e-6) {
                ui.columns(2, |cols| {
                    for (col, (label, wert)) in
                        cols.iter_mut().zip(messwerte(self.tool, a, b, self.height))
                    {
                        col.label(txt(label));
                        col.label(bold(wert, 15.).color(TEAL));
                    }
                });
            }
            if let (Tool::Draw(kind @ (Kind::Wall | Kind::Line)), Some(start)) =
                (self.tool, self.first)
            {
                ui.horizontal_wrapped(|ui| {
                    let frei = !self.eingabe_aktiv();
                    if ui.add_enabled(frei, Button::new("Zug beenden")).clicked() {
                        self.stop();
                        return;
                    }
                    // Erst nach zwei Segmenten kann eine geschlossene Kontur entstehen.
                    let schliessbar = self.doc.items.last().is_some_and(|i| {
                        i.kind == kind && i.b.dist(a) < 1e-6 && i.a.dist(start) > 1e-6
                    }) && a.dist(start) > 1e-6
                        && frei;
                    let r = ui.add_enabled(schliessbar, Button::new("Zug schließen"));
                    #[cfg(test)]
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(Id::new("Zug schließen"), r.rect));
                    if r.clicked() {
                        // Nur beim Klick prüfen, auch bei sehr großen Plänen.
                        let kante = Item {
                            kind,
                            a,
                            b: start,
                            thick: self.thick,
                            ..Item::default()
                        };
                        if let Some(i) = self
                            .doc
                            .items
                            .iter()
                            .find(|i| crate::verbinden::overlap(&kante, i))
                        {
                            self.note(
                                format!(
                                    "Die Schlusskante würde {} {} überdecken.",
                                    name(kind),
                                    i.id
                                ),
                                true,
                            );
                        } else {
                            self.place(start);
                        }
                    }
                });
            }
        }
        ui.push_id(self.tool.title(), |ui| {
            ui.collapsing("Eingabehilfe", |ui| {
                let hilfe = match self.tool {
                    Tool::Select => "Umschalt + Klick erweitert die Auswahl. Ein Rahmen nach rechts wählt ganze Objekte, nach links auch angeschnittene.",
                    Tool::Box => "Tab wechselt zwischen Breite und Tiefe. Die Maus bestimmt die Richtung. Enter setzt die vier Wände.",
                    Tool::Draw(Kind::Door | Kind::Window) => "Auf die Wand zeigen, Breite tippen und mit Tab zum Abstand der Mitte vom Wandanfang wechseln. Enter setzt die Öffnung.",
                    Tool::Draw(Kind::Wall | Kind::Line | Kind::Dim) => "Richtung zeigen und Länge tippen. Tab wechselt zum Winkel. Enter setzt den Punkt. Auch 6;4 für X und Y oder 5<30 für Länge und Winkel sind möglich.",
                    Tool::Draw(Kind::Circle) => "Nach dem Mittelpunkt den Radius tippen und mit Enter bestätigen.",
                    _ => "Mit Esc beenden.",
                };
                ui.label(txt(hilfe));
                if self.tool.needs_end() {
                    ui.label(txt("Maße in Metern, z. B. 3,25. Auch 90 cm oder 900 mm sind möglich."));
                }
            });
        });
    }
}

#[test]
fn messwerte_folgen_dem_achsmass_auch_in_gegenrichtung() {
    let a = Pt::new(8., 6.);
    let b = Pt::new(5., 2.);
    assert_eq!(messwerte(Tool::Box, a, b, 3.)[0].1, "12,00 m²");
    assert_eq!(
        messwerte(Tool::Draw(Kind::Wall), a, b, 2.7)[1].1,
        "13,50 m²"
    );
    assert_eq!(
        messwerte(Tool::Draw(Kind::Circle), a, b, 3.)[1].1,
        "10,00 m"
    );
}
