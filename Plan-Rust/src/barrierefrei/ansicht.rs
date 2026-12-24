//! Bewegungsflächen im Grundriss: Umriss mit Kennung und Maß, überschnittene
//! Bereiche und Berührungen an ihrer Stelle. Der Zustand steht immer auch als
//! Text, nicht nur als Farbe.
use super::bedienung::GRIFF;
use super::geometrie::{Auswertung, Koerper, Kontakt};
use super::{komma, Angaben};
use crate::app::{Plan, RED, SUB, TEAL, WARNUNG, WHITE};
use crate::ausbau::geometrie::{dreiecke, raender};
use crate::kern::Pt;
use eframe::egui::*;

/// Kurzer Zustand für Beschriftung und Liste.
pub(super) fn kurzzustand(e: &Result<Auswertung, String>, belegt: bool) -> String {
    let t = match e {
        Err(e) => return e.clone(),
        Ok(a) if a.betroffen() > 0 => format!("{} m² überschnitten", komma(a.gesamt, 2)),
        Ok(a) if a.treffer.iter().any(|t| t.kontakt == Kontakt::Beruehrung) => {
            "berührt, keine Überschneidung".into()
        }
        Ok(_) => "keine Überschneidung".into(),
    };
    if belegt {
        t
    } else {
        format!("{t} · Maß ohne Quelle")
    }
}

/// Was von einer Fläche gezeichnet wird.
struct Bild<'a> {
    titel: String,
    angaben: &'a Angaben,
    koerper: Koerper,
    auswertung: Option<&'a Auswertung>,
    zustand: String,
    gewaehlt: bool,
    /// Entwurf oder fehlender Bezug: gestrichelt.
    vorlaeufig: bool,
}

fn zeichnen(p: &Painter, map: &impl Fn(Pt) -> Pos2, b: &Bild) {
    let ring: Vec<Pos2> = b.koerper.kontur().into_iter().map(map).collect();
    let rahmen = Rect::from_points(&ring);
    if !p.clip_rect().intersects(rahmen.expand(40.)) {
        return;
    }
    let ueber = b.auswertung.is_some_and(|a| a.betroffen() > 0);
    let geklaert = b.angaben.quelle.belegt() && b.auswertung.is_some();
    let farbe = if ueber {
        RED
    } else if geklaert {
        TEAL
    } else {
        WARNUNG
    };
    p.add(Shape::convex_polygon(
        ring.clone(),
        farbe.gamma_multiply(0.07),
        Stroke::NONE,
    ));
    let strich = Stroke::new(if b.gewaehlt { 2.2_f32 } else { 1.3 }, farbe);
    if b.vorlaeufig {
        let mut linie = ring;
        linie.push(linie[0]);
        p.extend(Shape::dashed_line(&linie, strich, 6., 4.));
    } else {
        p.add(Shape::closed_line(ring, strich));
    }
    for t in b.auswertung.iter().flat_map(|a| &a.treffer) {
        match t.kontakt {
            Kontakt::Ueberschneidung => {
                let mut netz = Mesh::default();
                for d in dreiecke(&t.gebiet) {
                    let i = netz.vertices.len() as u32;
                    for q in d {
                        netz.colored_vertex(map(q), RED.gamma_multiply(0.28));
                    }
                    netz.add_triangle(i, i + 1, i + 2);
                }
                p.add(Shape::mesh(netz));
                for (a, c) in raender(&t.gebiet) {
                    p.line_segment([map(a), map(c)], Stroke::new(1.1_f32, RED));
                }
            }
            Kontakt::Beruehrung => {
                p.circle_stroke(map(t.ort), 4., Stroke::new(1.4_f32, SUB));
            }
            Kontakt::Getrennt => {}
        }
    }
    let mitte = map(b.koerper.mitte);
    if b.gewaehlt {
        p.circle(mitte, GRIFF - 3., WHITE, Stroke::new(1.8_f32, farbe));
    } else {
        p.circle_filled(mitte, 2.6, farbe);
    }
    // Beschriftung unter der Mitte, erst ab lesbarer Größe.
    if !b.gewaehlt && rahmen.width().min(rahmen.height()) < 44. {
        return;
    }
    let mut y = mitte.y + GRIFF + 2.;
    for (text, farbe) in [
        (format!("{} · {}", b.titel, b.angaben.form.text()), farbe),
        (b.zustand.clone(), if ueber { RED } else { SUB }),
    ] {
        let g = p.layout_no_wrap(text, FontId::proportional(11.), farbe);
        let ecke = pos2(mitte.x - g.size().x / 2., y);
        p.rect_filled(
            Rect::from_min_size(ecke, g.size()).expand2(vec2(3., 0.5)),
            2,
            WHITE.gamma_multiply(0.85),
        );
        y += g.size().y + 1.;
        p.galley(ecke, g, farbe);
    }
}

impl Plan {
    /// Nach den Bauteilen und Texten im Grundriss.
    pub(crate) fn bewegung_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        let w = &self.barrierefrei;
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        if w.fenster {
            self.barrierewege_zeichnen(p, &map); // BAA-02
        }
        if self.book.barrierefrei.liste.is_empty() && w.entwurf.is_none() {
            return;
        }
        let im_entwurf = w.entwurf.as_ref().and_then(|e| e.flaeche);
        for (id, koerper) in self.bewegung_lagen() {
            if im_entwurf == Some(id) {
                continue;
            }
            let Some(f) = self.book.barrierefrei.liste.get(&id) else {
                continue;
            };
            let belegt = f.angaben.quelle.belegt();
            let mut b = Bild {
                titel: f.kennung(),
                angaben: &f.angaben,
                koerper,
                auswertung: None,
                zustand: String::new(),
                gewaehlt: w.gewaehlt == Some(id),
                vorlaeufig: false,
            };
            if let Some(z) = w.zug.as_ref().filter(|z| z.id == id) {
                b.koerper = z.koerper;
                b.auswertung = Some(&z.auswertung);
                b.zustand = kurzzustand(&Ok(z.auswertung.clone()), belegt);
            } else if let Some(befund) = w.befunde.get(&id) {
                b.auswertung = befund.ergebnis.as_ref().ok();
                b.zustand = kurzzustand(&befund.ergebnis, belegt);
            } else {
                b.zustand = "Bezug fehlt, nicht gerechnet".into();
                b.vorlaeufig = true;
            }
            zeichnen(p, &map, &b);
        }
        let Some(e) = w.entwurf.as_ref().filter(|e| e.ebene == self.book.index()) else {
            return;
        };
        if let Some((angaben, _, Ok((koerper, a)))) = &e.vorschau {
            let titel = e
                .flaeche
                .and_then(|id| self.book.barrierefrei.liste.get(&id))
                .map_or("Entwurf".to_string(), |f| format!("{} Entwurf", f.kennung()));
            let b = Bild {
                titel,
                angaben,
                koerper: *koerper,
                auswertung: Some(a),
                zustand: kurzzustand(&Ok(a.clone()), angaben.quelle.belegt()),
                gewaehlt: true,
                vorlaeufig: true,
            };
            zeichnen(p, &map, &b);
        }
    }
}
