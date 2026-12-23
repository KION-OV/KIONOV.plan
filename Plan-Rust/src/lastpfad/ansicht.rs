//! Lastpfade im Grundriss: Tragachsen, tragende Bauteile nach Zustand, die
//! Stellen der Befunde und der Weg eines gewählten Bauteils. Der Zustand
//! steht immer auch in Strichart und Kennung, nicht nur in der Farbe.
use super::auflager::{Lastbild, Zustand};
use super::bauteile::{Art, Form};
use super::rechenstand::Auswertung;
use crate::app::{Plan, RED, SUB, TEAL, WARNUNG, WHITE};
use crate::kern::Pt;
use eframe::egui::{vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};

/// Darstellung eines Bauteils im Grundriss.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Strich {
    /// Pfad bis zur Gründung: durchgezogen.
    Angeschlossen,
    /// Eigenes Auflager vorhanden, weiter unten endet der Pfad: lang gestrichelt.
    Folge,
    /// Hängt an einer ungeklärten Wand oder ist selbst eine: kurz gestrichelt.
    Ungeklaert,
    /// Auflager fehlt: kurz gestrichelt in Rot.
    Unterbrochen,
}
impl Strich {
    pub fn farbe(self) -> Color32 {
        match self {
            Self::Angeschlossen => TEAL,
            Self::Folge | Self::Ungeklaert => WARNUNG,
            Self::Unterbrochen => RED,
        }
    }
    pub fn titel(self) -> &'static str {
        match self {
            Self::Angeschlossen => "bis zur Gründung verfolgt",
            Self::Folge => "Pfad endet weiter unten",
            Self::Ungeklaert => "ungeklärt",
            Self::Unterbrochen => "Auflager fehlt",
        }
    }
}

pub(crate) fn strich(bild: &Lastbild, teil: usize) -> Strich {
    let s = &bild.staende[teil];
    match s.zustand {
        Zustand::Unterbrochen => Strich::Unterbrochen,
        Zustand::Ungeklaert => Strich::Ungeklaert,
        Zustand::Getragen if s.gegruendet => Strich::Angeschlossen,
        Zustand::Getragen => Strich::Folge,
    }
}

/// Ein Schritt des Lastpfads im Plan.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wegpunkt {
    pub von: Pt,
    pub bis: Pt,
    /// Tragendes Bauteil und sein Geschoss.
    pub teil: usize,
}

/// Weg eines Bauteils nach unten als Folge von Auflagerstellen.
pub(crate) fn weg(bild: &Lastbild, teil: usize) -> Vec<Wegpunkt> {
    let mut out = Vec::new();
    let mut ankunft = vec![(teil, None::<Pt>)];
    let mut n = 0;
    while n < ankunft.len() {
        let (i, hier) = ankunft[n];
        n += 1;
        let von = hier.unwrap_or_else(|| bild.modell.teile[i].mitte());
        for a in &bild.staende[i].auflager {
            if !bild.modell.teile[a.teil].geklaert || ankunft.iter().any(|(j, _)| *j == a.teil) {
                continue;
            }
            ankunft.push((a.teil, Some(a.ort)));
            out.push(Wegpunkt {
                von,
                bis: a.ort,
                teil: a.teil,
            });
        }
    }
    out
}

fn gestrichelt(p: &Painter, a: Pos2, b: Pos2, s: Stroke, lang: f32, luecke: f32) {
    // Außerhalb des Bildes keine Tausenden Striche erzeugen.
    if p.clip_rect()
        .expand(20.)
        .intersects(Rect::from_two_pos(a, b))
        && a.distance(b) < 20_000.
    {
        p.extend(Shape::dashed_line(&[a, b], s, lang, luecke));
    }
}

fn marke(p: &Painter, at: Pos2, text: &str, farbe: Color32) {
    let g = p.layout_no_wrap(text.into(), FontId::proportional(10.5), WHITE);
    let r = Rect::from_center_size(at, g.size() + vec2(8., 4.));
    p.rect_filled(r, 4_f32, farbe);
    p.galley(r.min + vec2(4., 2.), g, WHITE);
}

fn achsen(p: &Painter, a: &Auswertung, map: &dyn Fn(Pt) -> Pos2) {
    for x in &a.achsen {
        let (von, bis) = (map(x.von), map(x.bis));
        let l = (bis - von).length().max(1.);
        let u = (bis - von) / l;
        // Der Achskopf sitzt vor dem Gebäude.
        let kopf = von - u * 34.;
        let strich = Stroke::new(0.9_f32, SUB);
        gestrichelt(p, kopf + u * 10., bis + u * 16., strich, 12., 4.);
        p.circle(kopf, 10., WHITE, strich);
        p.text(
            kopf,
            Align2::CENTER_CENTER,
            &x.name,
            FontId::proportional(11.),
            SUB,
        );
    }
}

fn bauteil(p: &Painter, bild: &Lastbild, i: usize, map: &dyn Fn(Pt) -> Pos2) {
    let t = &bild.modell.teile[i];
    let s = strich(bild, i);
    match t.form {
        // Dachkanten und Balken dünn, damit Wände und Träger lesbar bleiben.
        Form::Linie { a, b, .. } => {
            let breite = match t.art {
                Art::Balken | Art::Wechsel => 1.2_f32,
                Art::Dachkante => 1.8,
                _ => 3.,
            };
            let (a, b) = (map(a), map(b));
            let stift = Stroke::new(breite, s.farbe());
            match s {
                Strich::Angeschlossen => {
                    p.line_segment([a, b], stift);
                }
                Strich::Folge => gestrichelt(p, a, b, stift, 12., 4.),
                Strich::Ungeklaert | Strich::Unterbrochen => gestrichelt(p, a, b, stift, 5., 4.),
            }
        }
        Form::Punkt(q) => {
            let r = 6.5;
            p.circle_stroke(map(q), r, Stroke::new(2_f32, s.farbe()));
            if s != Strich::Angeschlossen {
                let d = vec2(r * 0.7, r * 0.7);
                p.line_segment([map(q) - d, map(q) + d], Stroke::new(1.6_f32, s.farbe()));
            }
        }
        // Decken zeigt der Grundriss schon. Befunde stehen als Marke darin.
        Form::Flaeche { .. } => {}
    }
}

/// Grundriss eines Geschosses. `gewaehlt` hebt den Weg eines Bauteils hervor.
pub(crate) fn grundriss(
    p: &Painter,
    a: &Auswertung,
    ebene: usize,
    gewaehlt: Option<usize>,
    map: &dyn Fn(Pt) -> Pos2,
) {
    let bild = &a.bild;
    achsen(p, a, map);
    for (i, t) in bild.modell.teile.iter().enumerate() {
        if t.ebene == ebene {
            bauteil(p, bild, i, map);
        }
    }
    if let Some(i) = gewaehlt.filter(|i| *i < bild.modell.teile.len()) {
        for w in weg(bild, i) {
            let (von, bis) = (map(w.von), map(w.bis));
            let stift = Stroke::new(2_f32, strich(bild, w.teil).farbe());
            if von.distance(bis) > 12. {
                p.arrow(von, bis - von, stift);
            }
            p.circle_filled(bis, 4., stift.color);
            let t = &bild.modell.teile[w.teil];
            p.text(
                bis + vec2(7., 7.),
                Align2::LEFT_TOP,
                format!("↓ {}", t.titel),
                FontId::proportional(10.5),
                stift.color,
            );
        }
        let t = &bild.modell.teile[i];
        p.circle_stroke(map(t.mitte()), 9., Stroke::new(2_f32, TEAL));
    }
    for b in bild.befunde.iter().filter(|b| b.ebene == ebene) {
        let farbe = if b.art.unterbrechung() { RED } else { WARNUNG };
        let ort = map(b.ort);
        p.circle_filled(ort, 3.5, farbe);
        marke(p, ort + vec2(0., -13.), &b.kennung(), farbe);
    }
}

impl Plan {
    /// Über den Bauteilen, unter Auswahl und Griffen.
    pub(crate) fn lastpfad_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        if !(self.lastpfad.fenster || self.book.lastpfade.sichtbar) {
            return;
        }
        if let Ok(a) = self.lastpfad_stand() {
            let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
            grundriss(p, &a, self.book.index(), self.lastpfad_teil(&a), &map);
        }
    }
}
