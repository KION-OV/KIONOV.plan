//! LAND-01 · Reiter „Aufnahmen“: Vermessungsdateien einlesen, zuordnen,
//! vergleichen und als Gelände übernehmen.
//!
//! Änderungen gehen über [`Vorgang`] sofort ins Projekt, je als ein Schritt im
//! Verlauf. Der Entwurf der anderen Reiter bleibt davon unberührt.
use super::*;
use crate::gelaende::aufnahmen::{
    abgleich::{self, Pruefung, Stufe as Rang, Weg},
    lesen, Art, Aufnahme, Einheit, Hoehensystem, Vorgang, Zuordnung,
};
use crate::wegsuche::grenzwert::{feldzeile, meter};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// Beschriftete Punkte in der Karte, darüber wird sie unleserlich.
const BESCHRIFTET: usize = 40;

struct Rechnung {
    /// Geprüfter Stand der Aufnahmen und des Geländes.
    stand: (String, String, Vec<(String, Zuordnung)>),
    pruefung: R<Pruefung>,
    eigene: Vec<XY>,
    andere: Vec<XY>,
}
#[derive(Default)]
pub(super) struct Eingabe {
    /// Ein Schritt steht schon im Projekt.
    pub gespeichert: bool,
    gewaehlt: String,
    /// Noch nicht gespeicherte Zuordnung der gewählten Aufnahme.
    entwurf: Option<(Zuordnung, Zuordnung)>,
    grund: String,
    null: String,
    ohne_grenze: bool,
    vorgang: Option<Vorgang>,
    laeuft: Option<(String, Receiver<R<Aufnahme>>)>,
    rechnung: Option<Rechnung>,
}

fn farbe(r: Rang) -> Color32 {
    match r {
        Rang::Gut => GUT,
        Rang::Hinweis => INK,
        Rang::Klaeren => WARNUNG,
        Rang::Sperre => RED,
    }
}
fn stufenname(r: Rang) -> &'static str {
    match r {
        Rang::Gut => "In Ordnung",
        Rang::Hinweis => "Hinweis",
        Rang::Klaeren => "Vor der Übernahme klären",
        Rang::Sperre => "Übernahme gesperrt",
    }
}
/// Auswahlliste mit Bezeichnung davor.
fn wahl<T: PartialEq + Copy>(ui: &mut Ui, titel: &str, wert: &mut T, alle: &[T], name: impl Fn(T) -> String) {
    ui.horizontal(|ui| {
        ui.add_sized([84., 20.], Label::new(txt(titel).color(SUB)));
        ComboBox::from_id_salt(("aufnahmen", titel)).width(220.).selected_text(name(*wert)).show_ui(ui, |ui| {
            for a in alle {
                ui.selectable_value(wert, *a, name(*a));
            }
        });
    });
}

impl Ansicht {
    /// Zustand für die Fensterprobe.
    pub(super) fn aufnahmen_probe(&mut self) {
        self.reiter = Reiter::Aufnahmen;
        self.aufn.gewaehlt = "GNSS".into();
    }
    fn aufnahmen_rechnen(&mut self, p: &Plan) {
        let liste = &p.book.site.aufnahmen.liste;
        let e = &mut self.aufn;
        if !liste.iter().any(|a| a.name == e.gewaehlt) {
            e.gewaehlt = liste.last().map(|a| a.name.clone()).unwrap_or_default();
            e.entwurf = None;
        }
        let Some(a) = liste.iter().find(|a| a.name == e.gewaehlt) else {
            e.rechnung = None;
            return;
        };
        // Ein zurückgenommener Schritt ändert auch die Eingabefelder.
        if e.entwurf.as_ref().is_none_or(|(alt, _)| *alt != a.zuordnung) {
            e.entwurf = Some((a.zuordnung.clone(), a.zuordnung.clone()));
        }
        let gelaende = p.book.site.gelaendegrenze().len();
        let stand = (
            a.name.clone(),
            format!("{gelaende}·{}", p.revision.current()),
            liste.iter().map(|a| (a.name.clone(), a.zuordnung.clone())).collect::<Vec<_>>(),
        );
        if e.rechnung.as_ref().is_some_and(|r| r.stand == stand) {
            return;
        }
        let ziel = a.zuordnung.bezug;
        let andere = liste.iter().filter(|b| b.name != a.name).flat_map(|b| abgleich::orte(b, ziel)).collect();
        e.rechnung = Some(Rechnung { stand, pruefung: p.book.site.aufnahme_pruefen(&a.name), eigene: abgleich::orte(a, ziel), andere });
    }
    pub(super) fn aufnahmen_leiste(&mut self, ui: &mut Ui, p: &Plan) {
        self.aufnahmen_rechnen(p);
        let e = &mut self.aufn;
        ui.horizontal_wrapped(|ui| {
            let frei = e.laeuft.is_none();
            if ui
                .add_enabled(frei, Button::new("Aufnahme einlesen …"))
                .on_hover_text("Punktliste als CSV oder TXT, Leica GSI, LandXML, DXF, XYZ, ASC-Raster oder Punktwolke als E57, LAS, LAZ und PLY")
                .clicked()
            {
                if let Some(pfad) = rfd::FileDialog::new().add_filter("Vermessung", &lesen::ENDUNGEN).pick_file() {
                    let name = pfad.file_name().and_then(|n| n.to_str()).unwrap_or("Datei").to_owned();
                    let fenster = p.book.site.lesefenster();
                    let (tx, rx) = channel();
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        // Ist der Bereich schon geschlossen, wartet niemand mehr.
                        let _ = tx.send(lesen::datei(&pfad, fenster));
                        ctx.request_repaint();
                    });
                    e.laeuft = Some((name, rx));
                }
            }
            if let Some((name, _)) = &e.laeuft {
                ui.spinner();
                ui.label(txt(format!("{name} wird gelesen")));
            }
            for a in &p.book.site.aufnahmen.liste {
                if ui.selectable_label(e.gewaehlt == a.name, &a.name).clicked() {
                    e.gewaehlt = a.name.clone();
                    e.entwurf = None;
                    e.grund.clear();
                }
            }
        });
    }
    pub(super) fn aufnahmen_zeichnen(&mut self, ui: &mut Ui, h: f32) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let painter = ui.painter_at(r);
        painter.rect_filled(r, 6, PAPER);
        painter.rect_stroke(r, 6, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
        let Some(k) = &self.aufn.rechnung else {
            painter.text(r.center(), Align2::CENTER_CENTER, "Zwei unabhängige Aufnahmen einlesen und vergleichen.", sem(13.), SUB);
            return;
        };
        let mass = k.pruefung.as_ref().ok().and_then(|p| p.vergleiche.iter().find_map(|v| Some((v, v.mass.as_ref()?))));
        // Verglichene Punkte liegen am berichtigten Ort.
        let eigene: Vec<XY> = mass.map_or_else(|| k.eigene.clone(), |(_, m)| m.punkte.iter().map(|q| q.0).collect());
        let alle = eigene.iter().chain(&k.andere);
        let [lo, hi] = alle.fold([[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]], |[a, b], q| {
            [[a[0].min(q[0]), a[1].min(q[1])], [b[0].max(q[0]), b[1].max(q[1])]]
        });
        let gross = [(hi[0] - lo[0]).max(1.), (hi[1] - lo[1]).max(1.)];
        let s = ((r.width() - 110.) as f64 / gross[0]).min((r.height() - 90.) as f64 / gross[1]);
        let mitte = [(lo[0] + hi[0]) / 2., (lo[1] + hi[1]) / 2.];
        let ort = |q: &XY| r.center() + vec2(((q[0] - mitte[0]) * s) as f32, (-(q[1] - mitte[1]) * s) as f32);
        for q in &k.andere {
            painter.circle_stroke(ort(q), 3.5, Stroke::new(1.2_f32, SUB));
        }
        match mass {
            Some((v, m)) => {
                for (i, (q, nummer, d)) in m.punkte.iter().enumerate() {
                    let f = if d.abs() > v.grenze { RED } else { GUT };
                    painter.circle_filled(ort(q), 4., f);
                    if i < BESCHRIFTET {
                        let zeichen = if *d > 0.0005 { "+" } else { "" };
                        let t = format!("{nummer} {zeichen}{} mm", de(d * 1000., 0));
                        painter.text(ort(q) + vec2(7., 0.), Align2::LEFT_CENTER, t.trim(), sem(11.), f);
                    }
                }
                let t = format!("Gefüllt: {}, Höhe gegen {}. Kreise: andere Aufnahmen.", self.aufn.gewaehlt, v.mit);
                painter.text(r.left_bottom() + vec2(12., -10.), Align2::LEFT_BOTTOM, t, sem(11.), SUB);
            }
            None => {
                for q in &eigene {
                    painter.circle_filled(ort(q), 3.5, NAVY);
                }
            }
        }
        painter.text(r.right_top() + vec2(-12., 10.), Align2::RIGHT_TOP, "Norden ist oben", sem(12.), SUB);
    }
    pub(super) fn aufnahmen_seite(&mut self, ui: &mut Ui, p: &Plan) {
        let site = &p.book.site;
        let e = &mut self.aufn;
        let Some(a) = site.aufnahmen.liste.iter().find(|a| a.name == e.gewaehlt) else {
            ui.label(bold("Vermessungsaufnahmen", 16.));
            ui.label(txt("PLAN liest fertige Koordinaten und vergleicht sie, bevor daraus Gelände wird. Für einen Vergleich mindestens zwei unabhängige Messungen einlesen, etwa Tachymeter und GNSS oder Festpunkte."));
            ui.label(txt("Rohmessungen auswerten und Punktwolken bereinigen gehört nach SURVEY."));
            return;
        };
        if let Some(Rechnung { pruefung, .. }) = &e.rechnung {
            match pruefung {
                Err(t) => {
                    ui.label(txt(t).color(RED));
                }
                Ok(k) => {
                    ui.label(bold(stufenname(k.stufe()), 15.).color(farbe(k.stufe())));
                    for b in &k.befunde {
                        ui.label(bold(&b.text, 12.).color(farbe(b.stufe)));
                        if !b.hilfe.is_empty() {
                            ui.label(txt(&b.hilfe).color(SUB));
                        }
                        if let Some(v) = &b.vorschlag {
                            if ui.button(&v.text).clicked() {
                                e.vorgang = Some(Vorgang::zuordnen(&v.name, &v.zuordnung));
                            }
                        }
                    }
                    for v in &k.vergleiche {
                        if let Some(m) = &v.mass {
                            let weg = if m.weg == Weg::Nummern { "gleiche Nummern" } else { "über der Fläche" };
                            ui.label(txt(format!("Gegen {} · {} von {} Punkten, {weg}", v.mit, m.anzahl, m.von)));
                            ui.label(txt(format!("Versatz {} mm · Streuung {} mm · Grenze {} mm", de(m.versatz * 1000., 0), de(m.streuung * 1000., 0), de(v.grenze * 1000., 0))));
                        }
                    }
                }
            }
        }
        ui.separator();

        let q = &a.quelle;
        ui.label(bold("Quelle", 14.));
        ui.label(txt(format!("{} · {} · {} Punkte", q.datei, q.format, q.anzahl())));
        let datum = if q.messdatum.is_empty() { "ohne Messdatum" } else { &q.messdatum };
        ui.label(txt(format!("{datum} · SHA-256 {}", q.pruefsumme.get(..12).unwrap_or("fehlt"))).color(SUB)).on_hover_text(&q.pruefsumme);
        for t in &q.meldungen {
            ui.label(txt(t));
        }
        ui.separator();

        ui.label(bold("Zuordnung im Projekt", 14.));
        ui.label(txt("Die eingelesene Datei bleibt unverändert.").color(SUB));
        if let Some((alt, z)) = &mut e.entwurf {
            wahl(ui, "Art", &mut z.art, &Art::ALLE, |a| a.name().into());
            ui.checkbox(&mut z.tauschen, "Ost und Nord tauschen");
            wahl(ui, "Einheit", &mut z.einheit, &Einheit::ALLE, |a| a.name().into());
            let bezuege: Vec<Option<Bezug>> = std::iter::once(None).chain(bezug::ALLE.into_iter().filter(|b| b.metrisch()).map(Some)).collect();
            wahl(ui, "Lagebezug", &mut z.bezug, &bezuege, |b| b.map_or("örtlich".into(), |b| b.text()));
            wahl(ui, "Höhensystem", &mut z.hoehensystem, &Hoehensystem::ALLE, |a| a.name().into());
            ui.horizontal(|ui| {
                ui.add_sized([84., 20.], Label::new(txt("Versatz").color(SUB)));
                zahl(ui, &mut z.versatz, -1000., 1000., 0.001, " m").on_hover_text("Zuschlag auf jede Höhe");
            });
            feldzeile(ui, "Beleg", &mut z.beleg, "etwa Festpunkt 203");
            for (t, s) in [("Lage ±", &mut z.s_lage), ("Höhe ±", &mut z.s_hoehe)] {
                ui.horizontal(|ui| {
                    ui.add_sized([84., 20.], Label::new(txt(t).color(SUB)));
                    let mut v = s.unwrap_or(0.);
                    if zahl(ui, &mut v, 0., 10_000., 0.5, " mm").on_hover_text("Standardabweichung. 0 übernimmt die Angabe der Datei oder eine Annahme.").changed() {
                        *s = (v > 0.).then_some(v);
                    }
                });
            }
            let ([lage, hoehe], angenommen) = a.genauigkeit();
            let woher = if angenommen { "angenommen" } else { "belegt" };
            ui.label(txt(format!("Es gelten Lage {} mm und Höhe {} mm, {woher}.", de(lage, 0), de(hoehe, 0))).color(SUB));
            ui.horizontal(|ui| {
                let anders = z != alt;
                if ui.add_enabled(anders, Button::new("Zuordnung speichern")).clicked() {
                    e.vorgang = Some(Vorgang::zuordnen(&a.name, z));
                }
                if ui.add_enabled(anders, Button::new("Zurücksetzen")).clicked() {
                    *z = alt.clone();
                }
            });
        }
        ui.separator();

        ui.label(bold("Als Gelände übernehmen", 14.));
        if let Some(u) = &site.aufnahmen.uebernommen {
            let danach = if u.gelaende == site.gelaendesumme() { "" } else { ", danach geändert" };
            ui.label(txt(format!("Heutiges Gelände aus „{}“ vom {}{danach}.", u.name, u.datum)));
            if !u.begruendung.is_empty() {
                ui.label(txt(format!("Begründung: {}", u.begruendung)));
            }
        }
        let stufe = e.rechnung.as_ref().and_then(|r| r.pruefung.as_ref().ok()).map_or(Rang::Sperre, |k| k.stufe());
        if a.zuordnung.art == Art::Festpunkte {
            ui.label(txt("Festpunkte dienen dem Vergleich und ergeben kein Gelände."));
        } else {
            if site.hat_gelaende() {
                let mut behalten = !e.ohne_grenze;
                ui.checkbox(&mut behalten, "Grundstücksgrenze behalten");
                e.ohne_grenze = !behalten;
                ui.label(txt("Das bisherige Gelände wird ersetzt. Massenbilanz, Geländeformen und Bohrprofile entfallen.").color(WARNUNG));
            }
            feldzeile(ui, "±0,00 auf", &mut e.null, &format!("{} m, leer lässt es so", de(site.projektnull(), 3)));
            if stufe == Rang::Klaeren {
                feldzeile(ui, "Begründung", &mut e.grund, "warum die Aufnahme trotzdem gilt");
            }
            let bereit = stufe < Rang::Klaeren || (stufe == Rang::Klaeren && !e.grund.trim().is_empty());
            let geaendert = e.entwurf.as_ref().is_some_and(|(alt, z)| alt != z);
            let knopf = ui.add_enabled(bereit && !geaendert, Button::new("Als Gelände übernehmen"));
            let warum = if geaendert { "Zuerst die Zuordnung speichern oder zurücksetzen." } else { "Zuerst die offenen Befunde oben klären." };
            if knopf.on_disabled_hover_text(warum).clicked() {
                let null = if e.null.trim().is_empty() { Ok(None) } else { meter(&e.null).map(Some) };
                match null {
                    Ok(projektnull) => {
                        let begruendung = if stufe == Rang::Klaeren { e.grund.clone() } else { String::new() };
                        e.vorgang = Some(Vorgang::Uebernehmen { name: a.name.clone(), grenze_behalten: !e.ohne_grenze, begruendung, projektnull });
                    }
                    Err(t) => self.fehler = t,
                }
            }
        }
        ui.separator();
        if ui.button("Aufnahme entfernen").on_hover_text("Ein übernommenes Gelände bleibt bestehen.").clicked() {
            self.aufn.vorgang = Some(Vorgang::Entfernen { name: a.name.clone() });
        }
    }
    /// Führt nach dem Zeichnen aus, was angeklickt oder fertig gelesen wurde.
    pub(super) fn aufnahmen_ausfuehren(&mut self, p: &mut Plan) {
        let fertig = self.aufn.laeuft.as_ref().and_then(|(_, rx)| match rx.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("Die Datei ließ sich nicht lesen.".into())),
        });
        if let Some(r) = fertig {
            self.aufn.laeuft = None;
            match r {
                Ok(a) => self.aufn.vorgang = Some(Vorgang::Einlesen { aufnahme: Box::new(a) }),
                Err(t) => self.fehler = t,
            }
        }
        let Some(v) = self.aufn.vorgang.take() else { return };
        match p.aufnahme_anwenden(&v) {
            Ok(t) => {
                match v {
                    // Die neue Aufnahme steht am Ende der Liste.
                    Vorgang::Einlesen { .. } => self.aufn.gewaehlt.clear(),
                    Vorgang::Uebernehmen { .. } => {
                        self.aufn.grund.clear();
                        self.aufn.null.clear();
                    }
                    _ => {}
                }
                self.aufn.entwurf = None;
                self.aufn.gespeichert = true;
                self.protokoll.push(t);
                self.fehler.clear();
            }
            Err(t) => self.fehler = t,
        }
    }
}
