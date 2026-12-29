//! LAND-12 · Reiter „Lageplan und Absteckung“: Vorschau der Pläne, übergebene
//! Planstände, Ausgabe mit beschriebenem Umfang und Rückmessung.
//!
//! Änderungen gehen über [`Vorgang`] sofort ins Projekt, je als ein Schritt im
//! Verlauf. Der Entwurf der anderen Reiter bleibt davon unberührt.
use super::*;
use crate::grundstueck::lageplan::{
    absteckung::{self, Liste},
    blatt, lagebild,
    stand::{self, Abgleich},
    Ausgabe, Lagebild, Vorgang,
};
use crate::planblatt::{paint_page, Drawing, Page};
use crate::wegsuche::grenzwert::{feldzeile, meter};
use std::rc::Rc;

/// Zeilen je Liste, der Rest steht als Anzahl darunter.
const ZEILEN: usize = 12;

struct Rechnung {
    l: Rc<Lagebild>,
    ansicht: blatt::Ansicht,
    blatt: R<(f32, f32, Drawing)>,
    /// Vergleich je festgehaltenem Stand, in ihrer Reihenfolge.
    staende: Vec<(String, String, R<Abgleich>)>,
}
#[derive(Default)]
pub(super) struct Eingabe {
    /// Ein Schritt steht schon im Projekt.
    pub gespeichert: bool,
    ansicht: blatt::Ansicht,
    format: Ausgabe,
    name: String,
    schnitt: [String; 5],
    punkt: [String; 4],
    messung: Option<(String, Liste)>,
    toleranz: String,
    vorgang: Option<Vorgang>,
    schreiben: Option<Ausgabe>,
    rechnung: Option<R<Rechnung>>,
    zoom: f32,
    versatz: Vec2,
}

fn rest(ui: &mut Ui, n: usize) {
    if n > ZEILEN {
        ui.label(txt(format!("… {} weitere", n - ZEILEN)).color(SUB));
    }
}
fn wert(v: Option<f64>, stellen: usize, einheit: &str) -> String {
    v.map_or("offen".into(), |v| format!("{} {einheit}", de(v, stellen)))
}
fn plus(v: Option<f64>, stellen: usize, einheit: &str) -> String {
    let zeichen = if v.is_some_and(|v| v > 0.) { "+" } else { "" };
    format!("{zeichen}{}", wert(v, stellen, einheit))
}

impl Ansicht {
    /// Zustände für die Fensterprobe.
    pub(super) fn lageplan_probe(&mut self, ix: usize) {
        self.reiter = Reiter::Lageplan;
        self.plan.ansicht = match ix {
            1 => blatt::Ansicht::Abstecken,
            2 => blatt::Ansicht::Schnitt("B-B".into()),
            _ => blatt::Ansicht::Aussen,
        };
        self.plan.format = if ix == 1 { Ausgabe::Punktliste } else { Ausgabe::LandXml };
    }
    /// Rechnet nur neu, wenn sich Projekt oder Ansicht geändert haben.
    fn lageplan_rechnen(&mut self, p: &Plan) {
        let e = &mut self.plan;
        let l = match lagebild(&p.doc, &p.book) {
            Ok(l) => l,
            Err(t) => {
                e.rechnung = Some(Err(t));
                return;
            }
        };
        if let Some(Ok(r)) = &e.rechnung {
            if Rc::ptr_eq(&r.l, &l) && r.ansicht == e.ansicht {
                return;
            }
        }
        if !blatt::Ansicht::alle(&l).contains(&e.ansicht) {
            e.ansicht = blatt::Ansicht::Aussen;
        }
        let blatt = e.ansicht.seite(&p.book.meta, &l).map(|s| (s.w, s.h, s.d));
        let staende = p.book.site.lageplan.staende.iter();
        let staende = staende.map(|s| (s.name.clone(), s.datum.clone(), stand::vergleichen(s, &l))).collect();
        e.rechnung = Some(Ok(Rechnung { l, ansicht: e.ansicht.clone(), blatt, staende }));
    }
    pub(super) fn lageplan_leiste(&mut self, ui: &mut Ui, p: &Plan) {
        self.lageplan_rechnen(p);
        let e = &mut self.plan;
        let Some(Ok(r)) = &e.rechnung else { return };
        ui.horizontal_wrapped(|ui| {
            for a in blatt::Ansicht::alle(&r.l) {
                let titel = a.titel(&p.book.meta);
                if ui.selectable_label(e.ansicht == a, titel).clicked() {
                    e.ansicht = a;
                    (e.zoom, e.versatz) = (1., Vec2::ZERO);
                }
            }
        });
    }
    pub(super) fn lageplan_zeichnen(&mut self, ui: &mut Ui, h: f32) {
        let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
        let painter = ui.painter_at(r);
        painter.rect_filled(r, 6, PAPER);
        painter.rect_stroke(r, 6, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
        let e = &mut self.plan;
        let meldung = match &e.rechnung {
            Some(Ok(Rechnung { blatt: Ok((w, hoch, d)), .. })) => {
                e.zoom = e.zoom.max(1.);
                if res.hovered() {
                    let s = ui.input(|i| i.smooth_scroll_delta.y);
                    if s != 0. {
                        e.zoom = (e.zoom * (1. + s * 0.002)).clamp(1., 20.);
                    }
                }
                if res.dragged() {
                    e.versatz += res.drag_delta();
                }
                if res.double_clicked() {
                    (e.zoom, e.versatz) = (1., Vec2::ZERO);
                }
                let k = ((r.width() - 16.) / w).min((r.height() - 16.) / hoch) * e.zoom;
                let papier = Rect::from_center_size(r.center() + e.versatz, vec2(*w, *hoch) * k);
                paint_page(&painter, papier, Page { w: *w, h: *hoch, d: d.clone() }).err()
            }
            Some(Ok(Rechnung { blatt: Err(t), .. })) | Some(Err(t)) => Some(t.clone()),
            None => None,
        };
        if let Some(t) = meldung {
            let g = painter.layout(t, sem(13.), SUB, r.width() - 60.);
            painter.galley(r.center() - g.size() / 2., g, SUB);
        }
    }
    pub(super) fn lageplan_seite(&mut self, ui: &mut Ui, p: &Plan) {
        let e = &mut self.plan;
        let Some(Ok(r)) = &e.rechnung else { return };
        let l = r.l.clone();
        ui.label(bold(format!("Lagebezug · {}", l.rahmen.lage), 13.));
        ui.label(txt(format!("Höhenbezug · {}", l.rahmen.hoehenname())));
        if let Some(t) = &l.rahmen.sperre {
            ui.label(txt(t).color(RED));
        }
        for t in &l.offen {
            ui.label(txt(t).color(WARNUNG));
        }
        ui.separator();

        ui.label(bold("Übergebene Planstände", 14.));
        if r.staende.is_empty() {
            ui.label(txt("Vor der Weitergabe festhalten. PLAN zeigt danach, ob der übergebene Plan noch gilt."));
        }
        for (name, datum, a) in &r.staende {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(name, 13.));
                ui.label(txt(datum).color(SUB));
                if ui.small_button("Entfernen").clicked() {
                    e.vorgang = Some(Vorgang::StandEntfernen { name: name.clone() });
                }
            });
            match a {
                Ok(a) => abgleich(ui, name, a),
                Err(t) => {
                    ui.label(txt(t).color(RED));
                }
            }
        }
        feldzeile(ui, "Name", &mut e.name, "etwa Ausführung A");
        let bereit = !e.name.trim().is_empty() && l.rahmen.sperre.is_none();
        if ui.add_enabled(bereit, Button::new("Stand festhalten")).clicked() {
            e.vorgang = Some(Vorgang::StandFesthalten { name: e.name.clone() });
        }
        ui.separator();

        ui.label(bold("Weitergeben", 14.));
        ui.horizontal(|ui| {
            for a in Ausgabe::ALLE {
                ui.selectable_value(&mut e.format, a, a.name());
            }
        });
        let u = e.format.umfang(&l);
        ui.label(txt(format!("Enthalten: {}", u.enthalten)));
        ui.label(txt(format!("Nicht enthalten: {}.", u.fehlt.join(", "))).color(WARNUNG));
        for t in &u.hinweise {
            ui.label(txt(t));
        }
        if ui.add_enabled(l.rahmen.sperre.is_none(), Button::new("Datei schreiben …")).clicked() {
            e.schreiben = Some(e.format);
        }
        ui.separator();

        ui.label(bold("Rückmessung", 14.));
        ui.label(txt("Punktliste vom Vermessungsgerät mit Punkt, Ost, Nord und Höhe."));
        if ui.button("Messung einlesen …").clicked() {
            if let Some(pfad) = rfd::FileDialog::new().add_filter("Punktliste", &["csv", "txt"]).pick_file() {
                match messung_lesen(&pfad) {
                    Ok(m) => {
                        e.messung = Some(m);
                        self.fehler.clear();
                    }
                    Err(t) => self.fehler = t,
                }
            }
        }
        if let Some((datei, m)) = &e.messung {
            ui.label(bold(datei, 13.));
            feldzeile(ui, "Toleranz", &mut e.toleranz, "mm aus dem Vertrag");
            let t = if e.toleranz.trim().is_empty() { Ok(None) } else { meter(&e.toleranz).map(Some) };
            match t.and_then(|t| absteckung::vergleichen(&l, m, t)) {
                Ok(v) => messung(ui, &v),
                Err(t) => {
                    ui.label(txt(t).color(RED));
                }
            }
        }
        ui.separator();

        ui.label(bold("Eigene Schnitte", 14.));
        for s in &p.book.site.lageplan.schnitte {
            ui.horizontal(|ui| {
                let lang = (s.bis[0] - s.von[0]).hypot(s.bis[1] - s.von[1]);
                ui.label(txt(format!("{} · {} m", s.name, de(lang, 2))));
                if ui.small_button("Entfernen").clicked() {
                    e.vorgang = Some(Vorgang::SchnittEntfernen { name: s.name.clone() });
                }
            });
        }
        let felder = [("Name", "etwa C-C"), ("Von X", "m"), ("Von Y", "m, nach unten"), ("Bis X", "m"), ("Bis Y", "m, nach unten")];
        for (feld, (t, h)) in e.schnitt.iter_mut().zip(felder) {
            feldzeile(ui, t, feld, h);
        }
        if ui.add_enabled(e.schnitt.iter().all(|t| !t.trim().is_empty()), Button::new("Schnitt anlegen")).clicked() {
            match schnitt_lesen(&e.schnitt) {
                Ok(v) => e.vorgang = Some(v),
                Err(t) => self.fehler = t,
            }
        }
        ui.separator();

        ui.label(bold("Eigene Absteckpunkte", 14.));
        for s in &p.book.site.lageplan.punkte {
            ui.horizontal(|ui| {
                ui.label(txt(format!("{} · {} / {} · Höhe {}", s.name, de(s.ort[0], 3), de(s.ort[1], 3), wert(s.hoehe, 3, "m"))));
                if ui.small_button("Entfernen").clicked() {
                    e.vorgang = Some(Vorgang::PunktEntfernen { name: s.name.clone() });
                }
            });
        }
        let felder = [("Nummer", "etwa F1"), ("X", "m"), ("Y", "m, nach unten"), ("Höhe", "m absolut, sonst leer")];
        for (feld, (t, h)) in e.punkt.iter_mut().zip(felder) {
            feldzeile(ui, t, feld, h);
        }
        if ui.add_enabled(e.punkt[..3].iter().all(|t| !t.trim().is_empty()), Button::new("Punkt anlegen")).clicked() {
            match punkt_lesen(&e.punkt) {
                Ok(v) => e.vorgang = Some(v),
                Err(t) => self.fehler = t,
            }
        }
        ui.separator();

        ui.label(bold("Mengen", 14.));
        ui.label(txt("Aus demselben Stand wie die Pläne, ohne Preise."));
        for m in &l.mengen {
            let farbe = if m.menge.is_some() { INK } else { WARNUNG };
            let t = ui.label(txt(format!("{}: {}", m.name, wert(m.menge, 2, &m.einheit))).color(farbe));
            if !m.hinweis.is_empty() {
                t.on_hover_text(&m.hinweis);
            }
        }
    }
    /// Führt nach dem Zeichnen aus, was angeklickt wurde.
    pub(super) fn lageplan_ausfuehren(&mut self, p: &mut Plan) {
        if let Some(v) = self.plan.vorgang.take() {
            match p.lageplan_anwenden(&v) {
                Ok(t) => {
                    match v {
                        Vorgang::StandFesthalten { .. } => self.plan.name.clear(),
                        Vorgang::SchnittSetzen { .. } => self.plan.schnitt = Default::default(),
                        Vorgang::PunktSetzen { .. } => self.plan.punkt = Default::default(),
                        _ => {}
                    }
                    self.plan.gespeichert = true;
                    self.protokoll.push(t);
                    self.fehler.clear();
                }
                Err(t) => self.fehler = t,
            }
        }
        if let Some(a) = self.plan.schreiben.take() {
            let endung = a.endung();
            let daten = match a.schreiben(&p.doc, &p.book) {
                Ok(d) => d,
                Err(t) => {
                    self.fehler = t;
                    return;
                }
            };
            let Some(mut pfad) = rfd::FileDialog::new().add_filter(a.name(), &[endung]).set_file_name(format!("Lageplan.{endung}")).save_file() else { return };
            if pfad.extension().is_none() {
                pfad.set_extension(endung);
            }
            match std::fs::write(&pfad, daten) {
                Ok(()) => {
                    self.fehler.clear();
                    self.protokoll.push(format!("Lageplan als {} geschrieben.", a.name()));
                }
                Err(e) => self.fehler = format!("Datei nicht geschrieben: {e}"),
            }
        }
    }
}

fn messung_lesen(pfad: &Path) -> R<(String, Liste)> {
    // Ältere Geräte schreiben Umlaute nicht als UTF-8.
    let text = String::from_utf8(lesen_lokal(pfad)?).unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect());
    Ok((name(pfad)?, absteckung::lesen(&text)?))
}
fn schnitt_lesen(f: &[String; 5]) -> R<Vorgang> {
    Ok(Vorgang::SchnittSetzen { name: f[0].clone(), von: [meter(&f[1])?, meter(&f[2])?], bis: [meter(&f[3])?, meter(&f[4])?] })
}
fn punkt_lesen(f: &[String; 4]) -> R<Vorgang> {
    let hoehe = if f[3].trim().is_empty() { None } else { Some(meter(&f[3])?) };
    Ok(Vorgang::PunktSetzen { name: f[0].clone(), ort: [meter(&f[1])?, meter(&f[2])?], hoehe })
}
fn abgleich(ui: &mut Ui, name: &str, a: &Abgleich) {
    ui.label(bold(a.text(), 12.).color(if a.gilt() { GUT } else { WARNUNG }));
    for t in &a.hinweise {
        ui.label(txt(t).color(WARNUNG));
    }
    if a.gilt() {
        return;
    }
    if let Some(g) = &a.gelaende {
        ui.label(txt(format!("Gelände alt gegen neu: Abtrag {} m³, Auftrag {} m³", de(g.abtrag, 2), de(g.auftrag, 2))));
    }
    let titel = format!("Unterschiede · {} Punkte, {} Mengen", a.punkte.len(), a.mengen.len());
    CollapsingHeader::new(titel).id_salt(("lageplan.stand", name)).show(ui, |ui| {
        for (n, was) in a.punkte.iter().take(ZEILEN) {
            ui.label(txt(format!("{n} · {}", was.text())));
        }
        rest(ui, a.punkte.len());
        for m in a.mengen.iter().take(ZEILEN) {
            let differenz = plus(m.differenz(), 2, &m.einheit);
            ui.label(txt(format!("{} · {} zu {} · {differenz}", m.name, wert(m.alt, 2, &m.einheit), wert(m.neu, 2, &m.einheit))));
        }
        rest(ui, a.mengen.len());
    });
}
fn messung(ui: &mut Ui, v: &absteckung::Vergleich) {
    for t in &v.hinweise {
        ui.label(txt(t).color(WARNUNG));
    }
    for z in v.zeilen.iter().take(ZEILEN) {
        let (t, farbe) = match z.eingehalten {
            Some(true) => (" · eingehalten", GUT),
            Some(false) => (" · nicht eingehalten", RED),
            None => ("", INK),
        };
        ui.label(txt(format!("{} · Lage {} mm · Höhe {}{t}", z.nummer, de(z.lage, 1), plus(z.hoehe, 1, "mm"))).color(farbe));
    }
    rest(ui, v.zeilen.len());
    let nicht = v.zeilen.iter().filter(|z| z.eingehalten == Some(false)).count();
    if nicht > 0 {
        ui.label(txt(format!("Außerhalb der Toleranz: {nicht}")).color(RED));
    }
    if !v.unbekannt.is_empty() {
        ui.label(txt(format!("Gemessen, aber nicht im Plan: {}", v.unbekannt.len())).color(WARNUNG));
    }
    if !v.fehlt.is_empty() {
        ui.label(txt(format!("Im Plan, aber nicht gemessen: {}", v.fehlt.len())));
    }
}
