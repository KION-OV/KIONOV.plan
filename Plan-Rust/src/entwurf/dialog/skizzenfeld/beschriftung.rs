//! Lesbarer Entwurf bei wechselndem Ausschnitt. Bezugspunkte gehören zur
//! Skizze. Nur die Beschriftung weicht in Bildschirmpunkten aus.
use super::*;
use egui::{Painter, Vec2};

#[derive(Default, Clone, Copy, PartialEq)]
pub(super) enum Umfang {
    #[default]
    Alle,
    Raeume,
    Ohne,
}
impl Umfang {
    pub(super) fn wahl(&mut self, ui: &mut Ui) {
        egui::ComboBox::from_id_salt("skizze_texte")
            .selected_text(match *self {
                Self::Alle => "Alle Maße",
                Self::Raeume => "Nur Räume",
                Self::Ohne => "Ohne Texte",
            })
            .width(112.)
            .show_ui(ui, |ui| {
                ui.selectable_value(self, Self::Alle, "Alle Maße");
                ui.selectable_value(self, Self::Raeume, "Nur Räume");
                ui.selectable_value(self, Self::Ohne, "Ohne Texte");
            })
            .response
            .on_hover_text("Raumflächen stammen aus dem berechneten Entwurf. Auf engem Raum zum Lesen weiterer Maße vergrößern. Offene Stellen bleiben markiert.");
    }
}

/// Die Lage der vier Eckpunkte kommt aus dem Modell. Maßstab und eine
/// eventuelle zweite Bezugsrichtung werden für jeden Punkt zurückgerechnet.
pub(super) fn grundriss(p: &Painter, d: &Doc, bild: impl Fn(Pt) -> Pos2 + Copy, papier: bool) {
    let farbe = if papier {
        Color32::from_rgba_unmultiplied(25, 55, 80, 119)
    } else {
        Color32::from_rgb(50, 72, 94)
    };
    let verdeckt = if papier {
        Color32::from_white_alpha(210)
    } else {
        WHITE
    };
    for wand in [true, false] {
        for i in d.items.iter().filter(|i| {
            if wand {
                i.kind == Kind::Wall
            } else {
                i.kind.is_opening()
            }
        }) {
            let breite = i.a.dist(i.b);
            if breite < 1e-8 || i.thick <= 0. {
                continue;
            }
            let t = (i.b - i.a) * (0.5 * i.thick / breite);
            let n = Pt::new(-t.y, t.x);
            let (a, b) = if wand { (i.a - t, i.b + t) } else { (i.a, i.b) };
            let ecken = [a + n, b + n, b - n, a - n].map(bild);
            if !Rect::from_points(&ecken).intersects(p.clip_rect()) {
                continue;
            }
            p.add(egui::Shape::convex_polygon(
                ecken.to_vec(),
                if wand { farbe } else { verdeckt },
                Stroke::NONE,
            ));
            if !wand {
                for [x, y] in [[a + n, a - n], [b + n, b - n]] {
                    p.line_segment([bild(x), bild(y)], Stroke::new(1.45_f32, NAVY));
                }
                if i.kind == Kind::Window {
                    for dn in [n * 0.24, n * -0.24] {
                        p.line_segment([bild(a + dn), bild(b + dn)], Stroke::new(1.65_f32, TEAL));
                    }
                }
            }
        }
    }
    for o in d.items.iter().filter(|i| i.kind == Kind::Door) {
        oeffnung::tuer(p, o, bild, NAVY);
    }
}

struct Kante {
    a: Pos2,
    b: Pos2,
    rand: f32,
}
impl Kante {
    /// Trennachsen des Rechtecks und der Strecke. So blockiert eine
    /// Diagonale nicht ihr ganzes umschließendes Rechteck.
    fn beruehrt(&self, r: Rect) -> bool {
        let r = r.expand(self.rand);
        if !r.intersects(Rect::from_two_pos(self.a, self.b)) {
            return false;
        }
        let d = self.b - self.a;
        let n = vec2(-d.y, d.x);
        let halb = r.size() * 0.5;
        (r.center() - self.a).dot(n).abs() <= halb.x * n.x.abs() + halb.y * n.y.abs()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rang {
    Warnung,
    Auswahl,
    Raum,
    Bezug,
    Oeffnung,
    Wand,
}

struct Text {
    punkt: Pos2,
    rang: Rang,
    inhalt: String,
    kurz: String,
    farbe: Color32,
    richtung: Vec2,
    abstand: f32,
}
impl Text {
    fn platz(&self, feld: Rect, groesse: Vec2, belegt: &[Rect], kanten: &[Kante]) -> Option<Rect> {
        let t = self.richtung;
        let q = vec2(-t.y, t.x);
        let passt = |mitte| {
            let r = Rect::from_center_size(mitte, groesse);
            (feld.contains_rect(r)
                && !belegt.iter().any(|b| b.intersects(r))
                && !kanten.iter().any(|k| k.beruehrt(r)))
            .then_some(r)
        };
        if self.rang == Rang::Raum {
            if let Some(r) = passt(self.punkt) {
                return Some(r);
            }
        }
        let rand =
            |u: Vec2| self.abstand + 5. + 0.5 * (groesse.x * u.x.abs() + groesse.y * u.y.abs());
        let meter = self.rang == Rang::Wand;
        // Maßzahl und Öffnung am selben Punkt dürfen sich nicht verdecken.
        for zugabe in if meter {
            [22., 0., 46.]
        } else {
            [0., 22., 46.]
        } {
            for n in [t, -t, q, -q] {
                if zugabe != 0. && self.rang == Rang::Raum {
                    continue;
                }
                let mitte = self.punkt + n * (rand(n) + zugabe);
                for dx in [0., -0.32, 0.32] {
                    let quer = vec2(-n.y, n.x);
                    if let Some(r) = passt(mitte + quer * (dx * groesse.x)) {
                        return Some(r);
                    }
                }
            }
        }
        None
    }
}

pub(super) struct Schrift {
    feld: Rect,
    art: Umfang,
    texte: Vec<Text>,
    kanten: Vec<Kante>,
}
impl Schrift {
    pub(super) fn neu(feld: Rect, art: Umfang) -> Self {
        Self {
            feld: feld.shrink(3.),
            art,
            texte: Vec::new(),
            kanten: Vec::new(),
        }
    }

    pub(super) fn punkt(
        &mut self,
        p: &Painter,
        punkt: Pos2,
        inhalt: String,
        farbe: Color32,
        warnung: bool,
    ) {
        p.circle_filled(punkt, 3.8, farbe);
        if !warnung && self.art != Umfang::Alle {
            return;
        }
        self.texte.push(Text {
            punkt,
            farbe,
            kurz: String::new(),
            inhalt,
            richtung: vec2(0., -1.),
            abstand: 5.,
            rang: if warnung { Rang::Warnung } else { Rang::Bezug },
        });
    }

    pub(super) fn wand(
        &mut self,
        e: [Pos2; 2],
        rand: f32,
        nr: usize,
        laenge: String,
        farbe: Color32,
        aussen: f32,
    ) {
        let [a, b] = e;
        self.kanten.push(Kante {
            a,
            b,
            rand: rand.max(2.),
        });
        if self.art != Umfang::Alle || a.distance(b) < 19. {
            return;
        }
        let d = (b - a).normalized();
        let punkt = a.lerp(b, 0.5);
        let richtung = vec2(d.y, -d.x) * aussen;
        self.texte.push(Text {
            punkt,
            richtung,
            farbe,
            abstand: rand,
            rang: Rang::Wand,
            kurz: nr.to_string(),
            inhalt: format!("{nr}{laenge}"),
        });
    }

    pub(super) fn oeffnung(
        &mut self,
        j: usize,
        punkt: Pos2,
        halb: Vec2,
        fenster: bool,
        farbe: Color32,
        aktiv: bool,
        breite: Option<f64>,
    ) {
        if self.art != Umfang::Alle && (!aktiv || self.art == Umfang::Ohne) {
            return;
        }
        let art = if fenster { "Fenster" } else { "Tür" };
        let mass = breite
            .map(|b| format!(" · {b:.2} m").replace('.', ","))
            .unwrap_or_default();
        let d = halb.normalized();
        let richtung = if d.length_sq() < 0.1 {
            vec2(0., -1.)
        } else {
            vec2(-d.y, d.x)
        };
        self.texte.push(Text {
            punkt,
            farbe,
            richtung,
            abstand: 6.,
            rang: if aktiv { Rang::Auswahl } else { Rang::Oeffnung },
            inhalt: format!("{j} · {art}{mass}"),
            kurz: format!("{j} · {art}"),
        });
    }

    pub(super) fn raum(&mut self, punkt: Pos2, name: &str, flaeche: Option<f64>) {
        if self.art == Umfang::Ohne {
            return;
        }
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let zusatz = flaeche
            .map(|a| format!("\n{a:.2} m²").replace('.', ","))
            .unwrap_or_default();
        self.texte.push(Text {
            punkt,
            rang: Rang::Raum,
            farbe: INK,
            abstand: 3.,
            inhalt: format!("{name}{zusatz}"),
            kurz: name.to_string(),
            richtung: vec2(0., -1.),
        });
    }

    /// Die Auswahl und offene Stellen haben Vorrang. Bei knappem Platz
    /// entfallen zunächst Längen, dann Nummern. Ein Text bleibt bei
    /// seinem Bauteil. Keine Auslagerung an einen zufälligen Blattrand.
    pub(super) fn zeichnen(mut self, p: &Painter) {
        self.texte.sort_by_key(|t| t.rang);
        let mut belegt = Vec::new();
        for t in self.texte {
            if !self.feld.expand(4.).contains(t.punkt) {
                continue;
            }
            let aktiv = t.rang == Rang::Auswahl;
            let warnung = t.rang == Rang::Warnung;
            let raum = t.rang == Rang::Raum;
            let farbe = if aktiv || warnung { WHITE } else { t.farbe };
            let grund = if aktiv || warnung {
                t.farbe
            } else {
                Color32::from_white_alpha(232)
            };
            let schrift = FontId::proportional(if raum {
                16.
            } else if t.rang == Rang::Wand {
                13.
            } else {
                14.
            });
            for (i, s) in [t.inhalt.as_str(), t.kurz.as_str()].into_iter().enumerate() {
                if s.is_empty() || (i == 1 && t.kurz == t.inhalt) {
                    continue;
                }
                let galley = p.layout_no_wrap(s.to_owned(), schrift.clone(), farbe);
                let groesse = galley.size() + vec2(10., 4.);
                let Some(r) = t.platz(self.feld, groesse, &belegt, &self.kanten) else {
                    continue;
                };
                let ende = r.clamp(t.punkt);
                if ende.distance(t.punkt) > 11. && !raum {
                    p.line_segment(
                        [t.punkt, ende],
                        Stroke::new(0.9_f32, t.farbe.gamma_multiply(0.68)),
                    );
                }
                p.rect_filled(r, 2., grund);
                if raum && i == 0 && s.contains('\n') {
                    let mut zeilen = s.lines();
                    let name = zeilen.next().unwrap_or_default();
                    let wert = zeilen.next().unwrap_or_default();
                    p.text(
                        r.center() - vec2(0., 8.5),
                        Align2::CENTER_CENTER,
                        name,
                        schrift.clone(),
                        farbe,
                    );
                    p.text(
                        r.center() + vec2(0., 9.),
                        Align2::CENTER_CENTER,
                        wert,
                        FontId::proportional(14.),
                        TEAL,
                    );
                } else {
                    p.galley(r.min + vec2(5., 2.), galley, farbe);
                }
                belegt.push(r.expand(1.5));
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deutlich_lesbar_ueber_einer_oeffnung() {
        let feld = Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(660., 322.));
        let punkt = egui::pos2(330., 65.);
        let kanten = [Kante {
            a: egui::pos2(24., 65.),
            b: egui::pos2(630., 65.),
            rand: 9.,
        }];
        let t = Text {
            punkt,
            rang: Rang::Oeffnung,
            inhalt: "Fenster".into(),
            kurz: String::new(),
            farbe: TEAL,
            richtung: vec2(0., 1.),
            abstand: 6.,
        };
        let fenster = t.platz(feld, vec2(134., 21.), &[], &kanten).unwrap();
        let wand = Text {
            rang: Rang::Wand,
            richtung: vec2(0., -1.),
            ..t
        };
        let zahl = wand
            .platz(feld, vec2(78., 20.), &[fenster], &kanten)
            .unwrap();
        assert!(!fenster.intersects(zahl));
        assert!(!kanten[0].beruehrt(fenster) && !kanten[0].beruehrt(zahl));
        let diagonal = Kante {
            a: feld.left_top(),
            b: feld.right_bottom(),
            rand: 1.,
        };
        assert!(!diagonal.beruehrt(Rect::from_center_size(
            egui::pos2(100., 230.),
            vec2(21., 21.)
        )));
        assert!(diagonal.beruehrt(Rect::from_center_size(feld.center(), vec2(5., 8.))));
    }
}
