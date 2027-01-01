//! KI-12/13 · Der Wegeditor sucht eine Variante, KOD-05 prüft sie unabhängig.
//! Weder Durchbruchsanfragen noch Ausnahmen entstehen bei dieser Suche.
use super::*;
use crate::{
    kollision::{self, Umfang},
    netze::{
        gesamt::{self, Rohr},
        Diversion,
    },
};
use eframe::egui::*;

#[derive(Clone)]
pub(crate) struct Trasse {
    link: u32,
    wand: u32,
    alt: Rohr,
    neu: Vec<Rohr>,
}
fn befunde(p: &Plan, h: &Halt) -> R<kollision::Ergebnis> {
    kollision::pruefen(&p.doc, &p.book, Umfang::Alles, h.abbruch().zeichen())
        .ok_or_else(|| "Die Kollisionsprüfung wurde beendet.".into())
}

fn umlegen(p: &mut Plan, link: u32, wand: u32, h: &Halt) -> R<(Trasse, f64, f64)> {
    h.atempause()?;
    let vorher = befunde(p, h)?;
    let strecken = gesamt::strecken(&p.book).0;
    let alt = strecken
        .iter()
        .find(|s| s.id == link)
        .ok_or("Die Leitung fehlt.")?
        .rohr();
    let weg = Diversion::find(link, p.doc.clone(), p.book.clone(), false)?;
    h.atempause()?;
    let schritt = weg.apply(p, wand)?;
    let danach = befunde(p, h)?;
    let neue = danach
        .befunde
        .iter()
        .find(|b| b.zustand.offen() && !vorher.befunde.contains(b));
    if let Some(b) = neue {
        return Err(format!(
            "Die Umleitung führt zu einem neuen Konflikt. {} · {}",
            b.titel, b.text
        ));
    }
    if danach.offen() >= vorher.offen() || danach.luecken.iter().any(|t| !vorher.luecken.contains(t)) {
        return Err("Es gibt keine überprüfbare Verbesserung. Bitte die Trasse von Hand prüfen.".into());
    }
    let neu: Vec<_> = gesamt::strecken(&p.book)
        .0
        .into_iter()
        .filter(|s| !strecken.iter().any(|a| a.id == s.id))
        .map(|s| s.rohr())
        .collect();
    if neu.is_empty() {
        return Err("Die neue Trasse enthält keine prüfbare Strecke.".into());
    }
    Ok((Trasse { link, wand, alt, neu }, schritt.before, schritt.after))
}
pub(super) fn vorbereiten(l: &Lage, a: &Aufgabe, h: &Halt, mut v: Vorschlag) -> R<Arbeit> {
    let key = a.schluessel.strip_prefix("kollision/").ok_or("Der Befund fehlt.")?;
    let Some(Umfang::Strecke(link)) = Umfang::aus(key) else {
        return Ok(Arbeit::Frage(
            "Wartungsfläche und Zugang mit den beteiligten Gewerken klären.".into(),
        ));
    };
    let mut p = Box::new(Plan::new(&Context::default()));
    (p.doc, p.book) = (l.stand.doc.clone(), l.stand.book.clone());
    let Some((_, _, wand)) = key.splitn(3, '/').nth(2).and_then(|k| gesamt::wand(&p.doc, &p.book, k)) else {
        return Ok(Arbeit::Frage(
            "Bitte am Befund den zu verlegenden Leitungsabschnitt und die zulässige Lage festlegen.".into(),
        ));
    };
    let id = wand.id;
    let (weg, vor, nach) = match umlegen(&mut p, link, id, h) {
        Ok(x) => x,
        Err(t) => return Ok(Arbeit::Frage(t)),
    };
    v.belege.push(Beleg::Wirkung(super::wirkung::Wirkung {
        fach: crate::mitrechnung::Fach::Kosten,
        ort: None,
        text: super::wirkung_kosten::folge(&l.stand.doc, &l.stand.book, &p, h)?,
    }));
    for w in super::wirkung::vergleichen(&l.stand.doc, &l.stand.book, &p, h)? {
        v.belege.push(Beleg::Wirkung(w));
    }
    v.grund = format!("Der neue Weg um Wand {id} beseitigt die Kollision. Die Anschlussstellen bleiben bestehen.");
    v.zeilen.push(Zeile {
        titel: format!("Leitung {link}"),
        vorher: Some(format!("{vor:.3} m")),
        nachher: Some(format!("{nach:.3} m")),
    });
    v.belege.push(Beleg::Quelle(
        "Wegeditor und Kollisionsprüfung des eigenen Modells".into(),
    ));
    v.fragen
        .push("Zugänglichkeit, Netzberechnung und Kosten des neuen Wegs prüfen.".into());
    v.aendern = Some(Arc::new(|p| {
        p.open_network();
        Ok(())
    }));
    v.schritte.push(Schritt::Trasse(weg));
    Ok(Arbeit::Vorschlag(v))
}
impl Trasse {
    pub(super) fn anwenden(&self, p: &mut Plan) -> R<()> {
        let (weg, _, _) = umlegen(p, self.link, self.wand, &Halt::default())?;
        if weg.alt != self.alt || weg.neu != self.neu {
            return Err("Der Leitungsweg hat sich geändert. Bitte neu prüfen.".into());
        }
        Ok(())
    }
    pub(super) fn zeigen(&self, ui: &mut Ui) {
        let mut ansicht = ui.data(|d| d.get_temp(ui.id().with(self.link)).unwrap_or(0usize));
        ui.horizontal_wrapped(|ui| {
            for (i, t) in ["Grundriss", "Schnitt", "3D"].iter().enumerate() {
                ui.selectable_value(&mut ansicht, i, *t);
            }
        });
        ui.data_mut(|d| d.insert_temp(ui.id().with(self.link), ansicht));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.), Sense::hover());
        let pen = ui.painter_at(r);
        pen.rect_filled(r, 8., crate::app::PAPER);
        let u = (self.alt.b - self.alt.a) * (1. / self.alt.b.dist(self.alt.a).max(1e-8));
        let proj = |p: crate::kern::Pt, z: f64| {
            let v = p - self.alt.a;
            let (x, y) = match ansicht {
                0 => (v.x, v.y),
                1 => (v.x * u.x + v.y * u.y, -z),
                _ => (v.x - v.y, (v.x + v.y) * 0.45 - z),
            };
            pos2(x as f32, y as f32)
        };
        let linien: Vec<_> = std::iter::once(&self.alt)
            .chain(&self.neu)
            .map(|s| [proj(s.a, s.z[0]), proj(s.b, s.z[1])])
            .collect();
        let mut b = Rect::NOTHING;
        for q in linien.iter().flatten() {
            b.extend_with(*q);
        }
        let k = ((r.width() - 30.) / b.width().max(0.01)).min(120. / b.height().max(0.01));
        for (i, l) in linien.into_iter().enumerate() {
            let farbe = if i == 0 { crate::app::SUB } else { crate::app::TEAL };
            pen.line_segment(
                l.map(|p| r.center() + (p - b.center()) * k),
                Stroke::new(if i == 0 { 6f32 } else { 3f32 }, farbe),
            );
        }
        ui.small("Grau · bisherige Leitung    Petrol · geprüfter Weg");
    }
}
