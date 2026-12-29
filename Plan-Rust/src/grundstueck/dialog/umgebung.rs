//! LAND-03 · Reiter „Umgebung“: Ebenen mit Quelle und Stand, ihre Objekte und
//! die Zuordnung eingelesener Kontextdateien.
use super::*;
use crate::grundstueck::umgebung::{Ebene, Ebenenart, Form, Hoehen, Objekt, Vorgang};
use crate::wegsuche::grenzwert::{feldzeile, meter};

pub(super) struct Eingabe {
    art: Ebenenart,
    name: String,
    quelle: String,
    stand: String,
    hoehensystem: String,
    /// Ebene, in die Objekte kommen.
    ziel: String,
    objekt: String,
    form: Form,
    hoehen: [String; 3],
}
impl Default for Eingabe {
    fn default() -> Self {
        Self {
            art: Ebenenart::Nachbar,
            name: String::new(),
            quelle: String::new(),
            stand: String::new(),
            hoehensystem: String::new(),
            ziel: String::new(),
            objekt: String::new(),
            form: Form::Flaeche,
            hoehen: Default::default(),
        }
    }
}
pub(super) fn farbe(a: Ebenenart) -> Color32 {
    match a {
        Ebenenart::Strasse => Color32::from_rgb(120, 126, 136),
        Ebenenart::Nachbar => Color32::from_rgb(126, 84, 60),
        Ebenenart::Baum => Color32::from_rgb(52, 120, 62),
        Ebenenart::Gewaesser => Color32::from_rgb(38, 104, 176),
        Ebenenart::Luftbild => Color32::from_rgb(130, 90, 160),
        Ebenenart::Vermessung => INK,
    }
}

impl Ansicht {
    fn umfeld(&mut self, v: Vorgang) -> bool {
        self.schritt(Schritt::Umgebung(v));
        self.fehler.is_empty()
    }
    pub(super) fn umgebung_seite(&mut self, ui: &mut Ui) {
        let Some(g) = self.entwurf.clone() else {
            ui.label(txt("Zuerst ein Kataster oder einen OSM-Auszug einlesen."));
            return;
        };
        ui.label(bold("Ebenen", 14.));
        ui.label(txt("Nicht amtlicher Kontext, jede Ebene mit eigener Quelle und eigenem Stand."));
        for e in &g.ebenen {
            ui.horizontal_wrapped(|ui| {
                let mut an = e.sichtbar;
                if ui.checkbox(&mut an, RichText::new(&e.name).color(farbe(e.art))).changed() {
                    self.umfeld(Vorgang::Sichtbar { ebene: e.name.clone(), an });
                }
                if ui.small_button("Entfernen").clicked() {
                    self.umfeld(Vorgang::Entfernen { ebene: e.name.clone() });
                }
            });
            let stand = if e.stand.is_empty() { "Stand unbekannt" } else { &e.stand };
            ui.label(txt(format!("{} · {stand} · {} Objekte", e.quelle, e.objekte.len())));
            self.luftbild_zeile(ui, &g, e); // LAND-13
        }
        ui.separator();

        if !g.kontext.is_empty() {
            ui.label(bold("Aus eingelesener Datei", 14.));
            feldzeile(ui, "Stand", &mut self.umfeld.stand, "JJJJ-MM-TT, sonst leer");
            for (i, c) in g.kontext.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(txt(&c.quelle.datei));
                    if ui.small_button("Auf Ebenen verteilen").clicked() {
                        let stand = self.umfeld.stand.trim().to_owned();
                        self.umfeld(Vorgang::AusKontext { kontext: i, stand });
                    }
                });
            }
            ui.separator();
        }
        self.neue_ebene(ui);
        self.neues_objekt(ui, &g);
    }

    fn neue_ebene(&mut self, ui: &mut Ui) {
        ui.label(bold("Neue Ebene", 14.));
        let u = &mut self.umfeld;
        ComboBox::from_id_salt("umgebung.art").selected_text(u.art.titel()).show_ui(ui, |ui| {
            // Ein Luftbild kommt über „Kartenausschnitt …“.
            for a in Ebenenart::ALLE.into_iter().filter(|a| *a != Ebenenart::Luftbild) {
                ui.selectable_value(&mut u.art, a, a.titel());
            }
        });
        feldzeile(ui, "Name", &mut u.name, u.art.titel());
        feldzeile(ui, "Quelle", &mut u.quelle, "Herausgeber und Lizenz");
        feldzeile(ui, "Stand", &mut u.stand, "JJJJ-MM-TT, sonst leer");
        feldzeile(ui, "Höhensystem", &mut u.hoehensystem, "Nötig für Höhen");
        if ui.button("Ebene anlegen").clicked() {
            let name = if u.name.trim().is_empty() { u.art.titel().to_owned() } else { u.name.trim().to_owned() };
            let e = Ebene {
                name: name.clone(),
                art: u.art,
                quelle: u.quelle.trim().into(),
                stand: u.stand.trim().into(),
                hoehensystem: u.hoehensystem.trim().into(),
                datei: None,
                objekte: vec![],
                bild: None,
                sichtbar: true,
            };
            if self.umfeld(Vorgang::Ebene(e)) {
                self.umfeld.name.clear();
                self.umfeld.ziel = name;
            }
        }
        ui.separator();
    }

    fn neues_objekt(&mut self, ui: &mut Ui, g: &Grundstueck) {
        let Some(ebene) = g.ebenen.iter().find(|e| e.name == self.umfeld.ziel).or(g.ebenen.first()) else { return };
        self.umfeld.ziel = ebene.name.clone();
        ui.label(bold("Objekte", 14.));
        ComboBox::from_id_salt("umgebung.ziel").width(300.).selected_text(&ebene.name).show_ui(ui, |ui| {
            for e in &g.ebenen {
                ui.selectable_value(&mut self.umfeld.ziel, e.name.clone(), &e.name);
            }
        });
        for (i, o) in ebene.objekte.iter().enumerate().take(60) {
            ui.horizontal_wrapped(|ui| {
                let h: Vec<String> = [("Gelände", o.hoehen.gelaende), ("Traufe", o.hoehen.traufe), ("oben", o.hoehen.oben)]
                    .into_iter()
                    .filter_map(|(t, h)| h.map(|h| format!("{t} {} m", de(h, 2))))
                    .collect();
                ui.label(txt(format!("{}{}{}", o.name, if h.is_empty() { "" } else { " · " }, h.join(", "))));
                if ui.small_button("Entfernen").clicked() {
                    self.umfeld(Vorgang::ObjektEntfernen { ebene: ebene.name.clone(), nummer: i + 1 });
                }
            });
        }
        if ebene.objekte.len() > 60 {
            ui.label(txt(format!("… {} weitere Objekte", ebene.objekte.len() - 60)));
        }
        let u = &mut self.umfeld;
        ui.horizontal(|ui| {
            for (f, t) in [(Form::Punkt, "Punkt"), (Form::Linie, "Linie"), (Form::Flaeche, "Fläche")] {
                ui.selectable_value(&mut u.form, f, t);
            }
        });
        feldzeile(ui, "Name", &mut u.objekt, "Etwa Nachbarhaus 12");
        for (t, h) in ["Gelände", "Traufe", "Oben"].into_iter().zip(&mut u.hoehen) {
            feldzeile(ui, t, h, "Absolute Höhe in m, sonst leer");
        }
        self.zeichnen_zeile(ui, "Lage");
        if ui.add_enabled(!self.punkte.is_empty(), Button::new("Objekt eintragen")).on_disabled_hover_text("Zuerst die Lage in der Karte zeichnen.").clicked() {
            let hoehe = |t: &String| if t.trim().is_empty() { Ok(None) } else { meter(t).map(Some) };
            let u = &self.umfeld;
            match (hoehe(&u.hoehen[0]), hoehe(&u.hoehen[1]), hoehe(&u.hoehen[2])) {
                (Ok(gelaende), Ok(traufe), Ok(oben)) => {
                    let objekt = Objekt { name: u.objekt.trim().into(), form: u.form, punkte: self.punkte.clone(), hoehen: Hoehen { gelaende, traufe, oben } };
                    if self.umfeld(Vorgang::Objekt { ebene: ebene.name.clone(), objekt }) {
                        self.umfeld.objekt.clear();
                        self.umfeld.hoehen = Default::default();
                        self.zeichnen_beenden();
                    }
                }
                _ => self.fehler = "Höhen als Zahl in Metern eingeben.".into(),
            }
        }
    }
}

pub(super) fn ebenen_zeichnen(painter: &Painter, g: &Grundstueck, bild: &impl Fn(XY) -> Pos2) {
    for e in g.ebenen.iter().filter(|e| e.sichtbar) {
        let farbe = farbe(e.art);
        // LAND-13 · Name und Quelle eines Luftbilds stehen an seinem Rand.
        let namen = e.objekte.len() <= 40 && e.bild.is_none();
        let hoch = matches!(e.art, Ebenenart::Nachbar | Ebenenart::Baum);
        for o in &e.objekte {
            let mut pts: Vec<Pos2> = o.punkte.iter().map(|&p| bild(p)).collect();
            match o.form {
                Form::Punkt => {
                    let r = if e.art == Ebenenart::Baum { 8. } else { 4. };
                    painter.circle(pts[0], r, farbe.gamma_multiply(0.25), Stroke::new(1.5_f32, farbe));
                }
                Form::Linie => {
                    let breite = if e.art == Ebenenart::Strasse { 5_f32 } else { 2.5 };
                    painter.add(Shape::line(pts.clone(), Stroke::new(breite, farbe.gamma_multiply(0.7))));
                }
                Form::Flaeche => {
                    pts.push(pts[0]);
                    painter.extend(Shape::dashed_line(&pts, Stroke::new(1.6_f32, farbe), 6., 3.));
                    pts.pop();
                }
            }
            // Bei vielen Objekten bleibt die Karte ohne Namen lesbar.
            if namen {
                let m = pts.iter().fold(Vec2::ZERO, |s, p| s + p.to_vec2()) / pts.len() as f32;
                let h = o.hoehen.oben.map_or(if hoch { "\nHöhe offen".into() } else { String::new() }, |h| format!("\n{} m", de(h, 2)));
                painter.text(m.to_pos2() + vec2(0., if o.form == Form::Punkt { 16. } else { 0. }), Align2::CENTER_CENTER, format!("{}{h}", o.name), sem(10.), farbe);
            }
        }
    }
}
