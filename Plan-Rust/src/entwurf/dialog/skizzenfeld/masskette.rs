//! Maßketten werden zuerst an einer Kopie berechnet. Beim Verlassen
//! übernimmt die Skizzenhistorie die Änderung in einem Schritt.
use super::*;
use crate::entwurf::skizze::masskette::{dezimal, Kette};

struct Ergebnis {
    skizze: Sketch,
    teile: [Vec<f64>; 2],
    raeume: usize,
    flaeche: f64,
    weg: f64,
}
pub(super) struct Vorschau {
    basis: Sketch,
    kette: Kette,
    text: [String; 2],
    einheit: String,
    annahme: bool,
    bearbeitet: bool,
    ergebnis: R<Ergebnis>,
}

fn meter(e: &str) -> f64 {
    match e {
        "mm" => 1000.,
        "cm" => 100.,
        _ => 1.,
    }
}
fn aufreihen(teile: &[f64], e: &str) -> String {
    teile
        .iter()
        .map(|t| dezimal(t * meter(e)))
        .collect::<Vec<_>>()
        .join(" + ")
}
impl Vorschau {
    fn neu(s: &Sketch) -> R<Self> {
        let kette = s.masskette()?;
        let (einheit, text) = if kette.skaliert {
            let m = s.scale()?;
            (
                "m".to_owned(),
                [0, 1].map(|i| aufreihen(&kette.strecken(i, m), "m")),
            )
        } else {
            (String::new(), Default::default())
        };
        Ok(Self {
            basis: s.clone(),
            kette,
            text,
            einheit,
            annahme: s.assumed,
            bearbeitet: false,
            ergebnis: Err(String::new()),
        })
    }
    fn entwurf(&self, blatt: XY) -> R<Ergebnis> {
        let neu = self
            .basis
            .bemassen([&self.text[0], &self.text[1]], &self.einheit)?;
        if neu
            .lines
            .ring
            .iter()
            .chain(neu.lines.inside.iter().flatten())
            .any(|p| (0..2).any(|i| !p[i].is_finite() || p[i] < -0.01 || p[i] > blatt[i] + 0.01))
        {
            return Err("Die neue Kontur reicht über das Blatt. Maße oder Bezug prüfen.".into());
        }
        let v = neu.placement()?;
        let weg = self
            .basis
            .lines
            .ring
            .iter()
            .zip(&neu.lines.ring)
            .map(|(&p, &q)| v.world(p).dist(v.world(q)))
            .fold(0., f64::max);
        let (raeume, flaeche) = neu.masskettenflaeche()?;
        let teile = [
            self.kette.lesen(0, &self.text[0], &self.einheit)?,
            self.kette.lesen(1, &self.text[1], &self.einheit)?,
        ];
        Ok(Ergebnis {
            skizze: neu,
            teile,
            raeume,
            flaeche,
            weg,
        })
    }
    fn berechnen(&mut self, blatt: XY) {
        self.ergebnis = self.entwurf(blatt);
    }
    fn felder(&mut self, ui: &mut Ui, blatt: XY) {
        ui.label(bold("Maßketten", 16.));
        ui.strong(if self.basis.innen {
            "Lichte Raummaße"
        } else {
            "Maße auf den Wandachsen"
        });
        ui.small("Die Reihenfolge folgt dem Blatt. Die erste Ecke und die Drehung im Projekt bleiben fest.");
        ui.separator();
        let vorher = self.einheit.clone();
        ui.horizontal_wrapped(|ui| {
            ui.label("Einheit");
            for e in ["mm", "cm", "m"] {
                ui.selectable_value(&mut self.einheit, e.to_owned(), e);
            }
        });
        let mut anders = vorher != self.einheit;
        if anders && !self.bearbeitet && self.kette.skaliert {
            if let Ok(m) = self.basis.scale() {
                self.text = [0, 1].map(|i| aufreihen(&self.kette.strecken(i, m), &self.einheit));
            }
        }
        if self.bearbeitet || !self.kette.skaliert {
            ui.small("Die gewählte Einheit gilt für alle eingegebenen Zahlen.");
        } else {
            ui.small("Die vorgeschlagenen Längen stammen aus der Zeichnung.");
        }
        for (i, titel) in ["X · Breite von links", "Y · Tiefe von oben"]
            .iter()
            .enumerate()
        {
            let n = self.kette.anzahl(i);
            ui.label(format!(
                "{titel} · {}",
                if n == 1 {
                    "1 Maß".to_owned()
                } else {
                    format!("{n} Teilmaße")
                }
            ));
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.text[i])
                    .id_salt(("Skizze-Masskette", i))
                    .hint_text(if n == 1 {
                        "Länge"
                    } else {
                        "Teilmaße mit + trennen"
                    })
                    .desired_width(f32::INFINITY)
                    .char_limit(320),
            );
            if r.changed() {
                self.bearbeitet = true;
                anders = true;
            }
        }
        if self.kette.anzahl(0) > 1 || self.kette.anzahl(1) > 1 {
            ui.small("Das Gesamtmaß kann hinter = stehen. Ein ? ergänzt ein fehlendes Teilmaß, etwa 140 + ? = 320.");
        }
        ui.checkbox(&mut self.annahme, "Maße als Annahme kennzeichnen");
        if anders {
            self.berechnen(blatt);
        }
        ui.separator();
        match &self.ergebnis {
            Ok(e) => {
                let u = &self.einheit;
                for (i, teil) in e.teile.iter().enumerate() {
                    let name = if i == 0 { "X" } else { "Y" };
                    let sum = if teil.len() > 1 {
                        format!(" = {}", dezimal(teil.iter().sum::<f64>() * meter(u)))
                    } else {
                        String::new()
                    };
                    ui.label(format!("{name} · {}{sum} {u}", aufreihen(teil, u)));
                }
                let anz = if e.raeume == 1 {
                    "1 Raum".to_owned()
                } else {
                    format!("{} Räume", e.raeume)
                };
                ui.strong(format!("{anz} · {:.2} m²", e.flaeche).replace('.', ","));
                ui.label(
                    format!("Größte Eckverschiebung · {:.1} cm", 100. * e.weg).replace('.', ","),
                );
                ui.small("Grün zeigt die neue Kontur. Die bisherige Zeichnung bleibt zum Vergleich sichtbar.");
                if !self.kette.skaliert {
                    ui.small(
                        "Gesamtbreite und Gesamttiefe bestimmen den Maßstab in beiden Richtungen.",
                    );
                }
                if !e.skizze.lines.inside.is_empty() {
                    ui.small("Die Innenanschlüsse folgen dem Umriss. Lage der Trennwände prüfen.");
                }
                if !e.skizze.lines.cuts.is_empty() {
                    ui.small("Die Öffnungen folgen ihrer Wand. Breiten und Brüstungen im Entwurf prüfen.");
                }
            }
            Err(fehler) => {
                if self.einheit.is_empty() || self.text.iter().any(|t| t.trim().is_empty()) {
                    ui.label(if self.einheit.is_empty() {
                        "Bitte die Einheit auf dem Blatt wählen."
                    } else {
                        "Beide Maßketten eingeben."
                    });
                } else {
                    ui.colored_label(RED, fehler);
                }
            }
        }
    }
}

impl Pad {
    pub(super) fn masskette_anbieten(&mut self, ui: &mut Ui) -> R<bool> {
        let s = &self.state.0;
        if s.locked || !(4..=32).contains(&s.lines.ring.len()) || !s.lines.luecken.is_empty() {
            return Ok(false);
        }
        if !ui.button("Maßketten eingeben …")
            .on_hover_text("Teilmaße vom Blatt für rechtwinklige Umrisse und Rücksprünge eingeben. Das funktioniert auch ohne Bezugsmaß.")
            .clicked(){return Ok(false);}
        self.masskette_start()?;
        Ok(true)
    }
    pub(super) fn masskette_start(&mut self) -> R<()> {
        let mut v = Vorschau::neu(&self.state.0)?;
        v.berechnen(self.size());
        self.reset_tool(Tool::Move);
        self.masseingabe = Some(v);
        Ok(())
    }
    pub(super) fn masskette_einsetzen(&mut self, v: Vorschau) -> R<()> {
        if self.state.0 != v.basis {
            return Err("Die Skizze wurde inzwischen geändert.".into());
        }
        let mut e = v.ergebnis?;
        e.skizze.assumed = v.annahme;
        self.state.0 = e.skizze;
        self.selected = None;
        self.reset_tool(Tool::Move);
        Ok(())
    }
    pub(super) fn masskette_beispiel(&mut self, breite: &str, tiefe: &str) -> R<()> {
        let blatt = self.size();
        let v = self.masseingabe.as_mut().ok_or("Maßeingabe fehlt.")?;
        v.einheit = "cm".into();
        v.annahme = true;
        v.bearbeitet = true;
        v.text = [breite.into(), tiefe.into()];
        v.berechnen(blatt);
        v.ergebnis.as_ref().map(|_| ()).map_err(|e| e.clone())
    }
    pub(super) fn masskette_zeigen(&mut self, ui: &mut Ui, fuss: &mut Ui) -> bool {
        let Some(mut v) = self.masseingabe.take() else {
            return false;
        };
        if v.basis != self.state.0 {
            return false;
        }
        v.felder(ui, self.size());
        fuss.separator();
        let abbrechen = fuss.button("Skizze behalten").clicked();
        let anwenden = fuss
            .add_enabled_ui(v.ergebnis.is_ok(), |ui| primary(ui, "Maßketten verwenden"))
            .inner;
        if anwenden {
            if let Err(grund) = self.masskette_einsetzen(v) {
                ui.colored_label(RED, grund);
            }
        } else if abbrechen {
            self.reset_tool(Tool::Move);
        } else {
            self.masseingabe = Some(v);
        }
        true
    }
    /// In der Maßansicht haben die beiden Eingabefolgen Vorrang vor den
    /// Wandnummern. Die alte Kontur bleibt auch ohne Bild sichtbar.
    pub(super) fn masskette_zeichnen(
        &self,
        p: &egui::Painter,
        pos: impl Fn(XY) -> Pos2 + Copy,
    ) -> bool {
        let Some(v) = self.masseingabe.as_ref() else {
            return false;
        };
        let alt = &v.basis;
        for [a, b] in alt.lines.edges() {
            p.line_segment(
                [pos(a), pos(b)],
                Stroke::new(1.7_f32, Color32::from_rgb(74, 148, 191)),
            );
        }
        let neu = v.ergebnis.as_ref().ok();
        if let Some(e) = neu {
            self.kontur_zeichnen(&e.skizze, p, pos);
        }
        let s = neu.map_or(alt, |e| &e.skizze);
        let ring = &s.lines.ring;
        let mut links = f32::MAX;
        let mut oben = f32::MAX;
        for &q in ring {
            links = links.min(pos(q).x);
            oben = oben.min(pos(q).y);
        }
        let rand = p.clip_rect().shrink(4.);
        if rand.width() < 110. || rand.height() < 70. {
            return true;
        }
        let farbe = Color32::from_rgb(25, 65, 98);
        let linie = |a, b| {
            p.line_segment([a, b], Stroke::new(3_f32, WHITE));
            p.line_segment([a, b], Stroke::new(1.15_f32, farbe));
        };
        let mut felder = Vec::<Rect>::new();
        for k in 0..2 {
            let marken = v.kette.marken(ring, k);
            let xy = |x: f64| {
                if k == 0 {
                    pos([x, 0.]).x
                } else {
                    pos([0., x]).y
                }
            };
            let ort = if k == 0 {
                (oben - 34.).clamp(rand.top() + 13., rand.bottom() - 13.)
            } else {
                (links - 64.).clamp(rand.left() + 47., rand.right() - 47.)
            };
            let punkt = |x: f32, y: f32| {
                if k == 0 {
                    Pos2::new(x, ort + y)
                } else {
                    Pos2::new(ort + y, x)
                }
            };
            let laenge = |x: f32, y: f32| (punkt(x, 0.), punkt(y, 0.));
            if let (Some(a), Some(b)) = (marken.first(), marken.last()) {
                let (l, r) = laenge(xy(*a), xy(*b));
                linie(l, r);
            }
            for &m in &marken {
                linie(punkt(xy(m), -7.), punkt(xy(m), 7.));
            }
            for (i, paar) in marken.windows(2).enumerate() {
                let a = xy(paar[0]);
                let b = xy(paar[1]);
                let name = format!("{}{}", if k == 0 { "X" } else { "Y" }, i + 1);
                let mut formen = Vec::new();
                if let Some(e) = neu {
                    let u = &v.einheit;
                    formen.push(format!(
                        "{name} · {} {u}",
                        dezimal(e.teile[k][i] * meter(u))
                    ));
                }
                formen.push(name);
                let mut da = false;
                for txt in formen {
                    let glyph = p.layout_no_wrap(txt, FontId::proportional(14.), WHITE);
                    let size = glyph.size() + vec2(12., 6.);
                    if size.x > rand.width() || (k == 0 && size.x + 6. > (b - a).abs()) {
                        continue;
                    }
                    for delta in if k == 0 {
                        [0., -27., 27.]
                    } else {
                        [0., -79., 79.]
                    } {
                        let mitte = punkt((a + b) * 0.5, delta);
                        let feld = Rect::from_center_size(mitte, size);
                        if !rand.contains_rect(feld)
                            || felder.iter().any(|r| r.intersects(feld.expand(2.)))
                        {
                            continue;
                        }
                        if delta != 0. {
                            linie(punkt((a + b) * 0.5, 0.), mitte);
                        }
                        p.rect_filled(feld, 3., farbe);
                        p.galley(feld.min + vec2(6., 3.), glyph.clone(), WHITE);
                        felder.push(feld);
                        da = true;
                        break;
                    }
                    if da {
                        break;
                    }
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn massketten_mit_ruecksprung_und_offener_einheit() {
        let mut s = Sketch {
            room: true,
            innen: true,
            angle: 17.,
            shift: [4.1, 2.7],
            ..Default::default()
        };
        s.lines.ring = vec![
            [90., 100.],
            [328., 105.],
            [326., 203.],
            [532., 199.],
            [530., 320.],
            [94., 317.],
        ];
        let original = s.clone();
        let k = s.masskette().unwrap();
        assert_eq!([k.anzahl(0), k.anzahl(1)], [2, 2]);
        for (x, e) in [
            ("120 + 100", ""),
            ("? + ? = 220", "cm"),
            ("120 + 100 = 230", "cm"),
            ("120 + ?", "cm"),
            ("120 + ? = 110", "cm"),
        ] {
            assert!(s.bemassen([x, "50+60"], e).is_err());
        }
        let neu = s
            .bemassen(["120 + ? = 220", "50 + 60 = 110"], "cm")
            .unwrap();
        assert_eq!(original, s);
        assert_eq!(neu.lines.ring[0], s.lines.ring[0]);
        assert!((neu.masskettenflaeche().unwrap().1 - 1.92).abs() < 1e-8);
        let nochmals = neu.bemassen(["1,2 + 1", "0,5 + 0,6"], "m").unwrap();
        assert_eq!(neu.placement().unwrap(), nochmals.placement().unwrap());
        for (&q, &p) in neu.lines.ring.iter().zip(&nochmals.lines.ring) {
            assert!(dist(q, p) < 1e-7);
        }
        s.lines.ring.reverse();
        assert!(
            (s.bemassen(["?+1000=2200", "500+600"], "mm")
                .unwrap()
                .masskettenflaeche()
                .unwrap()
                .1
                - 1.92)
                .abs()
                < 1e-8
        );
        s.locked = true;
        assert!(s.masskette().is_err());
    }
    #[test]
    fn stiftstrich_mit_unterbrechung_laesst_die_entscheidung_offen() {
        let mut bild = image::GrayImage::from_pixel(800, 720, image::Luma([255]));
        for x in 100..=675 {
            for y in [120, 610] {
                if y == 120 && (379..391).contains(&x) {
                    continue;
                }
                bild.put_pixel(x, y, image::Luma([0]));
            }
        }
        for y in 120..=610 {
            for x in [100, 675] {
                bild.put_pixel(x, y, image::Luma([0]));
            }
        }
        for l in [
            linien::detect(&bild, true).unwrap(),
            linien::waehlen(&bild, [350., 280.], true).unwrap(),
        ] {
            assert_eq!(l.luecken.len(), 1);
            assert!(l.cuts.is_empty());
            assert!(Sketch {
                lines: l,
                ..Default::default()
            }
            .masskette()
            .is_err());
        }
    }
}
