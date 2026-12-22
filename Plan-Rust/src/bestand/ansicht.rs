//! Darstellung im Grundriss und im Inspektor. Jede Eingabe wird ein
//! [`Vorgang`] und läuft über dieselbe Fachoperation wie beim Agenten.
use super::*;
use crate::app::{bold, txt, Plan, EDGE, GUT, INK, RED, SUB, TEAL, WARNUNG, WHITE};
use eframe::egui::*;

/// Zeichenfarbe für Bestandsangaben (gedecktes Braun).
const BESTAND: Color32 = Color32::from_rgb(120, 86, 48);
const NISCHE: Color32 = Color32::from_rgb(236, 226, 210);

pub(crate) fn komma(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}

/// Heutiges Datum in UTC als JJJJ-MM-TT.
pub(crate) fn heute() -> String {
    let tage = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400) as i64;
    // Umrechnung nach H. Hinnant, proleptischer gregorianischer Kalender.
    let z = tage + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn stand_farbe(s: Stand) -> Color32 {
    match s {
        Stand::Erfasst | Stand::Bewertet => RED,
        Stand::Beauftragt => WARNUNG,
        Stand::Behoben => GUT,
        Stand::Verworfen => SUB,
    }
}

/// Schadensmarke: Kreis mit Kategoriekürzel und Nummer daneben.
fn marke(p: &Painter, c: Pos2, s: &Schaden) {
    let farbe = stand_farbe(s.stand);
    p.circle(c, 7.5f32, WHITE, Stroke::new(1.6f32, farbe));
    p.text(c, Align2::CENTER_CENTER, s.kategorie.kurz(), FontId::proportional(9.5), farbe);
    p.text(
        c + vec2(10., -6.),
        Align2::LEFT_CENTER,
        format!("S{}", s.id),
        FontId::proportional(10.),
        farbe,
    );
}

/// Grundriss einer Ebene: Bestandsumriss am Wandkopf gestrichelt, Nischen
/// auf ihrer halben Höhe, Schäden als Marke.
pub(crate) fn grundriss(p: &Painter, bestand: &Bestand, ebene: usize, map: &dyn Fn(Pt) -> Pos2) {
    for b in bestand.waende.values().filter(|b| b.ebene == ebene) {
        let Ok(s) = b.schnitt() else { continue };
        if b.neigung.abs() > 1e-4 {
            let kopf: Vec<Pos2> = s.umriss(b.wand.height).into_iter().map(map).collect();
            let mut ring = kopf.clone();
            ring.push(kopf[0]);
            p.extend(Shape::dashed_line(&ring, Stroke::new(1.1f32, BESTAND), 5., 3.));
        }
        for n in &b.nischen {
            let z = n.bruestung + n.hoehe * 0.5;
            let r: Vec<Pos2> = s.nische_umriss(n, z).into_iter().map(map).collect();
            p.add(Shape::convex_polygon(r, NISCHE, Stroke::new(1.2f32, BESTAND)));
        }
    }
    for s in bestand.schaeden.values().filter(|s| s.ort.ebene == ebene) {
        marke(p, map(s.ort.punkt), s);
    }
}

impl Plan {
    /// Nach den Bauteilen im Grundriss.
    pub(crate) fn bestand_zeichnen(&self, p: &Painter, o: Pos2, scale: f32) {
        if self.book.bestand.is_empty() {
            return;
        }
        let map = |a: Pt| o + vec2(a.x as f32, a.y as f32) * scale;
        grundriss(p, &self.book.bestand, self.book.index(), &map);
    }

    fn bestand_vorgang(&mut self, v: Vec<Vorgang>) {
        if v.is_empty() {
            return;
        }
        if let Err(e) = self.bestand_ausfuehren(&v) {
            self.note(e, true);
        }
    }

    /// Abschnitt „Bestand und Schäden“ im Inspektor einer Wand.
    pub(crate) fn bestand_eigenschaften(&mut self, ui: &mut Ui, wand: u32) {
        let mut vorgaenge = Vec::new();
        ui.add_space(4.);
        ui.separator();
        ui.label(bold("Bestand und Schäden", 13.));
        let modell = self
            .book
            .volumes
            .forms
            .0
            .get(&wand)
            .map_or(0., |p| p.lean);
        match self.book.bestand.befund(wand).cloned() {
            Some(b) => {
                let sch: Vec<Schaden> = self.book.bestand.schaeden_an(wand).cloned().collect();
                befund(ui, wand, &b, modell, &sch, &mut vorgaenge)
            }
            None => {
                ui.label(txt("Noch kein Befund. Messpunkte und Nischen aus dem Aufmaß aufnehmen.").color(SUB));
                aufnehmen(ui, wand, &mut vorgaenge);
            }
        }
        schaeden(ui, wand, &self.book.bestand, &mut vorgaenge);
        self.bestand_vorgang(vorgaenge);
    }
}

fn befund(ui: &mut Ui, wand: u32, b: &Wandbefund, modell: f64, sch: &[Schaden], out: &mut Vec<Vorgang>) {
    let a = b.ausgleich();
    ui.label(txt(format!("Quelle {}", b.quelle.text())));
    ui.label(txt(format!(
        "Neigung {:+.1} mm/m · Versatz {:+.0} mm · {} Messpunkte · Rest {:.1} mm",
        b.neigung * 1000.,
        b.versatz * 1000.,
        b.messpunkte.len(),
        a.rest * 1000.
    )));
    if (modell - b.neigung).abs() > 1e-6 {
        ui.label(txt("Das Modell ist eine begradigte Neubauvariante. Der Befund bleibt unverändert.").color(WARNUNG));
        if ui.button("Bestand ins Modell").clicked() {
            out.push(Vorgang::InsModell { wand });
        }
    } else if b.neigung.abs() > 1e-6 && ui.button("Begradigte Neubauvariante").on_hover_text("Wandform lotrecht stellen. Messwerte, Nischen und Schäden bleiben erhalten.").clicked() {
        out.push(Vorgang::Begradigen { wand });
    }
    let Ok(s) = b.schnitt() else {
        ui.label(txt("Der Befund passt nicht mehr zu einer gültigen Wand.").color(RED));
        return;
    };
    let id = Id::new(("bestand-station", wand));
    let mut station = ui
        .data(|d| d.get_temp::<f64>(id))
        .unwrap_or_else(|| b.nischen.first().map_or(s.laenge() * 0.5, |n| n.mitte));
    ui.horizontal(|ui| {
        ui.label(txt("Schnitt bei"));
        ui.add(
            DragValue::new(&mut station)
                .range(0.0..=s.laenge())
                .speed(0.01)
                .suffix(" m"),
        );
    });
    ui.data_mut(|d| d.insert_temp(id, station));
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 190.), Sense::hover());
    ui.painter().rect(r, 6, WHITE, Stroke::new(1f32, EDGE), StrokeKind::Inside);
    schnittbild(&ui.painter_at(r), r, b, &s, station, sch);
    for (i, n) in b.nischen.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(txt(format!(
                "Nische {} · {} · {} × {} m · {} mm tief",
                i + 1,
                n.seite.titel(),
                komma(n.breite, 2),
                komma(n.hoehe, 2),
                (n.tiefe * 1000.).round()
            )));
            if ui.small_button("×").on_hover_text("Nische entfernen").clicked() {
                out.push(Vorgang::NischeEntfernen { wand, nummer: i });
            }
        });
    }
    CollapsingHeader::new("Messpunkt ergänzen")
        .id_salt(("bestand-mp", wand))
        .show(ui, |ui| {
            let id = Id::new(("bestand-mp-eingabe", wand));
            let mut e: [f64; 3] = ui.data(|d| d.get_temp(id)).unwrap_or([station, 1.0, 0.]);
            let mut seite = ui.data(|d| d.get_temp::<bool>(id.with("links"))).unwrap_or(true);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut seite, true, "links");
                ui.selectable_value(&mut seite, false, "rechts");
            });
            ui.add(DragValue::new(&mut e[0]).prefix("Station ").suffix(" m").speed(0.01));
            ui.add(DragValue::new(&mut e[1]).prefix("Höhe ").suffix(" m").speed(0.01));
            ui.add(DragValue::new(&mut e[2]).prefix("Lage ").suffix(" mm").speed(1.))
                .on_hover_text("Gemessene Lage der Wandfläche quer zur Achse, positiv nach links in Richtung A → B");
            if ui.button("Messpunkt übernehmen").clicked() {
                out.push(Vorgang::Messpunkt {
                    wand,
                    punkt: Messpunkt {
                        station: e[0],
                        hoehe: e[1],
                        seite: if seite { Seite::Links } else { Seite::Rechts },
                        lage: e[2] / 1000.,
                    },
                });
            }
            ui.data_mut(|d| {
                d.insert_temp(id, e);
                d.insert_temp(id.with("links"), seite);
            });
        });
    CollapsingHeader::new("Nische ergänzen")
        .id_salt(("bestand-ni", wand))
        .show(ui, |ui| {
            let id = Id::new(("bestand-ni-eingabe", wand));
            let mut e: [f64; 5] = ui
                .data(|d| d.get_temp(id))
                .unwrap_or([station, 0.6, 0.9, 1.0, 0.12]);
            let mut seite = ui.data(|d| d.get_temp::<bool>(id.with("links"))).unwrap_or(true);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut seite, true, "links");
                ui.selectable_value(&mut seite, false, "rechts");
            });
            for (v, t) in e.iter_mut().zip(["Mitte ", "Breite ", "Brüstung ", "Höhe ", "Tiefe "]) {
                ui.add(DragValue::new(v).prefix(t).suffix(" m").speed(0.01).range(0.0..=100.0));
            }
            if ui.button("Nische übernehmen").clicked() {
                out.push(Vorgang::Nische {
                    wand,
                    nische: Nische {
                        mitte: e[0],
                        breite: e[1],
                        bruestung: e[2],
                        hoehe: e[3],
                        tiefe: e[4],
                        seite: if seite { Seite::Links } else { Seite::Rechts },
                    },
                });
            }
            ui.data_mut(|d| {
                d.insert_temp(id, e);
                d.insert_temp(id.with("links"), seite);
            });
        });
}

/// Quelle mit Art, Beleg und Datum. Zustand bleibt im Ui-Speicher.
fn quelle_eingabe(ui: &mut Ui, id: Id) -> Quelle {
    let mut q: Quelle = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| Quelle {
        art: Herkunft::Aufmass,
        beleg: String::new(),
        datum: heute(),
    });
    ComboBox::from_id_salt(id.with("art"))
        .selected_text(q.art.titel())
        .show_ui(ui, |ui| {
            for h in Herkunft::ALLE {
                ui.selectable_value(&mut q.art, h, h.titel());
            }
        });
    ui.add(TextEdit::singleline(&mut q.beleg).hint_text("Beleg, Blatt oder Datei"));
    ui.add(TextEdit::singleline(&mut q.datum).hint_text("JJJJ-MM-TT"));
    ui.data_mut(|d| d.insert_temp(id, q.clone()));
    q
}

fn aufnehmen(ui: &mut Ui, wand: u32, out: &mut Vec<Vorgang>) {
    CollapsingHeader::new("Befund anlegen")
        .id_salt(("bestand-neu", wand))
        .show(ui, |ui| {
            let q = quelle_eingabe(ui, Id::new(("bestand-neu-quelle", wand)));
            ui.label(txt("Danach Messpunkte und Nischen ergänzen. Die Neigung folgt aus den Messpunkten.").color(SUB));
            if ui.button("Befund anlegen").clicked() {
                out.push(Vorgang::Aufnehmen {
                    wand,
                    messpunkte: vec![],
                    nischen: vec![],
                    quelle: q,
                });
            }
        });
}

fn schaeden(ui: &mut Ui, wand: u32, bestand: &Bestand, out: &mut Vec<Vorgang>) {
    let liste: Vec<&Schaden> = bestand.schaeden_an(wand).collect();
    let offen = liste.iter().filter(|s| s.stand.offen()).count();
    ui.label(txt(format!("Schäden · {} offen von {}", offen, liste.len())).color(INK));
    for s in liste {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(format!("S{}", s.id), 12.).color(stand_farbe(s.stand)));
            ui.label(txt(format!(
                "{} · {} · {}",
                s.kategorie.titel(),
                s.ort_text(),
                s.quelle.text()
            )));
        });
        if !s.notiz.is_empty() {
            ui.label(txt(&s.notiz).color(SUB));
        }
        let mut stand = s.stand;
        ComboBox::from_id_salt(("bestand-stand", s.id))
            .selected_text(format!("{} seit {}", stand.titel(), s.geaendert))
            .show_ui(ui, |ui| {
                for st in Stand::ALLE {
                    ui.selectable_value(&mut stand, st, st.titel());
                }
            });
        if stand != s.stand {
            out.push(Vorgang::SchadenStand {
                schaden: s.id,
                stand,
                datum: heute(),
            });
        }
    }
    CollapsingHeader::new("Schaden erfassen")
        .id_salt(("bestand-schaden", wand))
        .show(ui, |ui| {
            let id = Id::new(("bestand-schaden-eingabe", wand));
            let (mut e, mut kat, mut links, mut notiz): ([f64; 2], Kategorie, bool, String) = ui
                .data(|d| d.get_temp(id))
                .unwrap_or(([0.5, 1.0], Kategorie::Riss, true, String::new()));
            ComboBox::from_id_salt(id.with("kat"))
                .selected_text(kat.titel())
                .show_ui(ui, |ui| {
                    for k in Kategorie::ALLE {
                        ui.selectable_value(&mut kat, k, k.titel());
                    }
                });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut links, true, "links");
                ui.selectable_value(&mut links, false, "rechts");
            });
            ui.add(DragValue::new(&mut e[0]).prefix("Station ").suffix(" m").speed(0.01).range(0.0..=1000.0));
            ui.add(DragValue::new(&mut e[1]).prefix("Höhe ").suffix(" m").speed(0.01).range(0.0..=100.0));
            let q = quelle_eingabe(ui, id.with("quelle"));
            ui.add(TextEdit::multiline(&mut notiz).hint_text("Beschreibung").desired_rows(2));
            if ui.button(RichText::new("Schaden erfassen").color(TEAL)).clicked() {
                out.push(Vorgang::SchadenErfassen {
                    wand,
                    station: e[0],
                    hoehe: e[1],
                    seite: if links { Seite::Links } else { Seite::Rechts },
                    kategorie: kat,
                    quelle: q,
                    notiz: notiz.clone(),
                });
            }
            ui.data_mut(|d| d.insert_temp(id, (e, kat, links, notiz)));
        });
}

/// Bestandsschnitt quer zur Wand mit Messpunkten, Nischen und Schäden in
/// der Nähe der Station. Messpunkte als Kreuz, ihre Abweichung in mm.
pub(crate) fn schnittbild(
    p: &Painter,
    r: Rect,
    b: &Wandbefund,
    s: &Bestandsschnitt,
    station: f64,
    sch: &[Schaden],
) {
    let sec = s.schnitt(station);
    let (mut u0, mut u1, mut z1) = (f64::INFINITY, f64::NEG_INFINITY, 0f64);
    for q in sec.parts.iter().flatten() {
        u0 = u0.min(q[0]);
        u1 = u1.max(q[0]);
        z1 = z1.max(q[1]);
    }
    if !u0.is_finite() {
        return;
    }
    let rand = 18f32;
    let breite = (u1 - u0).max(0.3) + 0.3;
    let k = ((r.width() - 2. * rand) as f64 / breite).min((r.height() - 2. * rand) as f64 / z1.max(0.5));
    let mitte = (u0 + u1) * 0.5;
    // Blick in Richtung A → B: links im Bild ist die linke Wandseite.
    let map = |u: f64, z: f64| {
        pos2(
            r.center().x - ((u - mitte) * k) as f32,
            r.bottom() - rand - (z * k) as f32,
        )
    };
    for part in &sec.parts {
        let pts: Vec<Pos2> = part.iter().map(|q| map(q[0], q[1])).collect();
        let mut fl = Mesh::default();
        let base = fl.vertices.len() as u32;
        for q in &pts {
            fl.colored_vertex(*q, Color32::from_rgb(214, 205, 192));
        }
        for i in 1..pts.len().saturating_sub(1) as u32 {
            fl.add_triangle(base, base + i, base + i + 1);
        }
        p.add(fl);
        p.add(Shape::closed_line(pts, Stroke::new(1.5f32, INK)));
    }
    // Lotrechte Bezugslinie der Neubauvariante an beiden Fußpunkten.
    for seite in Seite::ALLE {
        let u = s.flaeche(station, seite, 0.);
        p.extend(Shape::dashed_line(
            &[map(u, 0.), map(u, z1)],
            Stroke::new(0.8f32, SUB),
            4.,
            3.,
        ));
    }
    for m in b.messpunkte.iter().filter(|m| (m.station - station).abs() <= 0.5) {
        let c = map(m.lage, m.hoehe);
        let f = Stroke::new(1.4f32, TEAL);
        p.line_segment([c - vec2(4., 4.), c + vec2(4., 4.)], f);
        p.line_segment([c - vec2(4., -4.), c + vec2(4., -4.)], f);
        let d = s.flaeche(m.station, m.seite, m.hoehe) - m.lage;
        p.text(
            c + vec2(if m.seite == Seite::Links { -6. } else { 6. }, 0.),
            if m.seite == Seite::Links { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
            format!("{:+.0}", d * 1000.),
            FontId::proportional(9.),
            TEAL,
        );
    }
    for d in sch.iter().filter(|d| (d.ort.station - station).abs() <= 0.5) {
        let u = s
            .rand(station, d.ort.seite, d.ort.hoehe)
            .unwrap_or_else(|| s.flaeche(station, d.ort.seite, d.ort.hoehe));
        marke(p, map(u, d.ort.hoehe), d);
    }
    p.text(
        r.left_top() + vec2(6., 4.),
        Align2::LEFT_TOP,
        format!(
            "Bestandsschnitt Wand #{} · Station {} m",
            b.wand.id,
            komma(station, 2)
        ),
        FontId::proportional(10.),
        SUB,
    );
}

/// Schäden im Bestandsschnitt der Station, für Tests und Druck.
pub(crate) fn schaeden_im_schnitt(bestand: &Bestand, wand: u32, station: f64) -> Vec<u32> {
    bestand
        .schaeden_an(wand)
        .filter(|s| (s.ort.station - station).abs() <= 0.5)
        .map(|s| s.id)
        .collect()
}
