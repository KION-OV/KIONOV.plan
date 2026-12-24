//! LUE-06 · Ansicht „Gerät“: Anforderung, weitere Verluste, Gerätekennlinie
//! und Betriebspunkt als Zahlen und als Diagramm.
use super::auftrag::Kanalauftrag;
use super::auswertung::{Auswertung, Geraetewerte};
use super::eingabe::{feld, laeufe, oder_leer, pflicht, Felder};
use super::fenster::{befunde, zelle, Kanalbild, Kanalfenster, Tat};
use super::geraet::bei;
use super::*;
use crate::app::{bold, sem, txt, EDGE, GUT, INK, RED, SUB, TEAL, WARNUNG, WHITE};
use eframe::egui::*;

impl Felder {
    /// Gespeicherte Kennlinie in die Felder legen.
    pub(super) fn geraet_laden(&mut self, a: Option<&Anlage>) {
        self.zusatz = Default::default();
        self.toleranz = oder_leer(a.and_then(|a| a.toleranz.as_ref()).map(|t| t.wert));
        let l = a.and_then(|a| a.kennlinie.as_ref());
        self.geraet = l.map(|l| l.geraet.clone()).unwrap_or_default();
        self.bezugsdichte = oder_leer(l.map(|l| l.dichte));
        self.punkte = l.map(|l| punkte_text(&l.punkte)).unwrap_or_default();
    }
    pub(super) fn zusatzverlust(&self, strang: &str) -> R<Kanalauftrag> {
        Ok(Kanalauftrag::Zusatzverlust {
            strang: strang.into(),
            nummer: None,
            name: self.zusatz[0].trim().into(),
            druck: pflicht(&self.zusatz[1], "Druckverlust")?,
            menge: pflicht(&self.zusatz[2], "Luftmenge zum Druckverlust")?,
            quelle: self.quelle()?,
        })
    }
    pub(super) fn kennlinie(&self, strang: &str) -> R<Kanalauftrag> {
        Ok(Kanalauftrag::Kennlinie {
            strang: strang.into(),
            geraet: self.geraet.trim().into(),
            dichte: pflicht(&self.bezugsdichte, "Bezugsdichte")?,
            punkte: punkte_lesen(&self.punkte)?,
            quelle: self.quelle()?,
        })
    }
}

/// Eine Zeile je Punkt: Luftmenge; Druck; Leistung.
fn punkte_text(punkte: &[Kennpunkt]) -> String {
    let mut out = String::new();
    for p in punkte {
        out += &format!("{}; {}", glatt(p.menge), glatt(p.druck));
        if let Some(w) = p.leistung {
            out += &format!("; {}", glatt(w));
        }
        out.push('\n');
    }
    out
}
pub(super) fn punkte_lesen(text: &str) -> R<Vec<Kennpunkt>> {
    let zeilen = text.lines().map(str::trim).filter(|z| !z.is_empty());
    zeilen
        .enumerate()
        .map(|(i, z)| {
            let ort = |e: String| format!("Zeile {} · {e}", i + 1);
            let teile: Vec<&str> = z.split(';').collect();
            if !(2..=3).contains(&teile.len()) {
                return Err(ort(
                    "Luftmenge; Druck; Leistung eingeben. Die Leistung darf fehlen.".into(),
                ));
            }
            Ok(Kennpunkt {
                menge: pflicht(teile[0], "Luftmenge").map_err(ort)?,
                druck: pflicht(teile[1], "Druck").map_err(ort)?,
                leistung: match teile.get(2) {
                    Some(t) => Some(pflicht(t, "Leistung").map_err(ort)?),
                    None => None,
                },
            })
        })
        .collect()
}

pub(super) fn ansicht(
    ui: &mut Ui,
    f: &mut Kanalfenster,
    b: &Kanalbild,
    w: &Auswertung,
    taten: &mut Vec<Tat>,
) {
    let g = &w.geraet;
    let alt = b.bisher.as_ref().map(|b| &b.geraet);
    let strang = w.strang.clone();
    let anlage = b.luft.kanaele.anlagen.get(&strang);
    ui.label(bold("Anforderung und Betriebspunkt", 13.5));
    werte(ui, w, alt);
    if let Some(ok) = g.erfuellt {
        let (text, farbe) = if ok {
            ("Das Gerät erreicht die geforderte Luftmenge.", GUT)
        } else {
            ("Das Gerät erreicht die geforderte Luftmenge nicht.", RED)
        };
        ui.label(bold(text, 12.5).color(farbe));
    }
    if let Some(l) = anlage.and_then(|a| a.kennlinie.as_ref()) {
        diagramm(ui, l, g);
    }
    befunde(
        ui,
        &g.befunde,
        "Anforderung und Betriebspunkt sind aus belegten Angaben gerechnet.",
        taten,
    );
    let f = &mut f.felder;
    ui.add_space(6.);
    ui.label(bold("Verluste außerhalb des Leitungsnetzes", 13.5));
    ui.label(txt(
        "Außen- und Fortluftseite, Filter und andere Bauteile, die nicht im Leitungsnetz stehen. Gibt es keine, 0 Pa mit Quelle eintragen. Quelle und Stand stehen oben.",
    ));
    for (nr, z) in anlage.into_iter().flat_map(|a| &a.zusatz) {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} · {} Pa bei {} m³/h",
                z.name,
                glatt(z.druck),
                glatt(z.menge)
            ));
            ui.label(txt(z.beleg.stand()));
            if ui.button("Verlust entfernen").clicked() {
                let a = Kanalauftrag::ZusatzverlustEntfernen {
                    strang: strang.clone(),
                    nummer: *nr,
                };
                f.senden(Ok(a), taten);
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        feld(ui, &mut f.zusatz[0], "Bezeichnung", 160.);
        feld(ui, &mut f.zusatz[1], "Druckverlust Pa", 110.);
        ui.label("bei");
        feld(ui, &mut f.zusatz[2], "Luft m³/h", 90.);
        if ui.button("Verlust vormerken").clicked() {
            let a = f.zusatzverlust(&strang);
            f.senden(a, taten);
        }
    });
    ui.add_space(6.);
    ui.label(bold("Gerätekennlinie", 13.5));
    ui.label(txt(
        "Eine Zeile je Punkt aus dem Datenblatt: Luftmenge m³/h; Druck Pa; Leistungsaufnahme W. Die Leistung darf fehlen, dann bleibt die spezifische Ventilatorleistung offen.",
    ));
    ui.horizontal_wrapped(|ui| {
        feld(ui, &mut f.geraet, "Gerät und Einstellung", 220.);
        feld(ui, &mut f.bezugsdichte, "Bezugsdichte kg/m³", 140.);
    });
    ui.add(
        TextEdit::multiline(&mut f.punkte)
            .id_salt("geraet-punkte")
            .hint_text("Luftmenge; Druck; Leistung")
            .desired_rows(5)
            .desired_width(300.),
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button("Kennlinie vormerken").clicked() {
            let a = f.kennlinie(&strang);
            f.senden(a, taten);
        }
        let da = anlage.and_then(|a| a.kennlinie.as_ref());
        if ui
            .add_enabled(da.is_some(), Button::new("Kennlinie entfernen"))
            .clicked()
        {
            let a = Kanalauftrag::KennlinieEntfernen {
                strang: strang.clone(),
            };
            f.senden(Ok(a), taten);
        }
        ui.label(txt(
            da.map_or_else(|| "keine Angabe".into(), |l| l.beleg.stand())
        ));
    });
    if let Some(e) = &f.fehler {
        ui.label(txt(e).color(RED));
    }
    let schritte = ["unguenstig", "anforderung", "betriebspunkt", "ventilator"];
    laeufe(
        ui,
        b,
        "Zwischenwerte zum Gerät",
        &schritte.map(String::from),
    );
}

fn werte(ui: &mut Ui, w: &Auswertung, alt: Option<&Geraetewerte>) {
    let g = &w.geraet;
    Grid::new("geraet-werte")
        .striped(true)
        .num_columns(4)
        .spacing([14., 5.])
        .show(ui, |ui| {
            for t in ["", "Luft m³/h", "Druck Pa", ""] {
                ui.label(txt(t).strong());
            }
            ui.end_row();
            ui.label("Leitungsnetz, ungünstigster Weg");
            zelle(ui, w.netz.menge, None, 1);
            zelle(ui, w.netz.druck, None, 2);
            ui.end_row();
            ui.label("Anforderung mit weiteren Verlusten");
            zelle(ui, g.menge, alt.map(|a| a.menge), 1);
            zelle(ui, g.druck, alt.map(|a| a.druck), 2);
            ui.label(txt(g.nutz.map_or_else(String::new, |v| {
                format!("Nutzleistung {} W", fest(v, 1))
            })));
            ui.end_row();
            ui.label("Gerät bei geforderter Luftmenge");
            zelle(ui, g.druck_bei_soll.and(g.menge), None, 1);
            zelle(ui, g.druck_bei_soll, alt.map(|a| a.druck_bei_soll), 2);
            ui.label(txt(g.reserve.map_or_else(String::new, |v| {
                if v < 0. {
                    format!("es fehlen {} Pa", fest(-v, 2))
                } else {
                    format!("Reserve {} Pa", fest(v, 2))
                }
            })));
            ui.end_row();
            ui.label("Betriebspunkt ungeregelt");
            let teil = |g: &Geraetewerte, i: usize| g.betrieb.map(|b| b[i]);
            zelle(ui, teil(g, 0), alt.map(|a| teil(a, 0)), 1);
            zelle(ui, teil(g, 1), alt.map(|a| teil(a, 1)), 2);
            ui.end_row();
        });
    ui.horizontal_wrapped(|ui| {
        ui.label("Spezifische Ventilatorleistung am Betriebspunkt");
        zelle(ui, g.sfp, alt.map(|a| a.sfp), 0);
        ui.label("W/(m³/s)");
        if let (Some(p), Some(e)) = (g.leistung, g.wirkungsgrad) {
            ui.label(txt(format!(
                "aus {} W Leistungsaufnahme, Wirkungsgrad {} %",
                fest(p, 1),
                fest(e, 1)
            )));
        }
    });
}

/// Runde Teilung mit höchstens sechs Abständen.
pub(super) fn teilung(bis: f64) -> f64 {
    let grob = (bis / 6.).max(1e-9);
    let zehner = 10_f64.powf(grob.log10().floor());
    [1., 2., 5., 10.]
        .iter()
        .map(|f| f * zehner)
        .find(|s| *s >= grob * 0.999_999)
        .unwrap_or(10. * zehner)
}

/// Druck über Luftmenge: Gerät durchgezogen, Anlage gestrichelt. Beide Linien
/// sind am Ende benannt. Die Zahlen stehen auch in der Tabelle darüber.
fn diagramm(ui: &mut Ui, l: &Kennlinie, g: &Geraetewerte) {
    let breite = ui.available_width().clamp(260., 560.);
    let (antwort, p) = ui.allocate_painter(vec2(breite, 230.), Sense::hover());
    let feld = Rect::from_min_max(
        antwort.rect.min + vec2(46., 20.),
        antwort.rect.max - vec2(92., 34.),
    );
    let letzte = l.punkte.last().map_or(0., |p| p.menge);
    let x_bis = [Some(letzte), g.menge, g.betrieb.map(|b| b[0])]
        .into_iter()
        .flatten()
        .fold(1., f64::max)
        * 1.05;
    let y_bis = l
        .punkte
        .iter()
        .map(|p| p.druck)
        .chain(g.druck)
        .fold(1., f64::max)
        * 1.1;
    let ort = |q: f64, dp: f64| {
        pos2(
            feld.left() + (q / x_bis) as f32 * feld.width(),
            feld.bottom() - (dp / y_bis) as f32 * feld.height(),
        )
    };
    let schrift = || sem(11.);
    p.text(
        antwort.rect.min,
        Align2::LEFT_TOP,
        "Druck Pa",
        schrift(),
        SUB,
    );
    p.text(
        pos2(feld.right(), antwort.rect.bottom()),
        Align2::RIGHT_BOTTOM,
        "Luftmenge m³/h",
        schrift(),
        SUB,
    );
    let (dx, dy) = (teilung(x_bis), teilung(y_bis));
    for i in 0..=(y_bis / dy) as usize {
        let v = i as f64 * dy;
        let y = ort(0., v).y;
        p.hline(feld.x_range(), y, Stroke::new(1_f32, EDGE));
        let text = zahl_kurz(v);
        p.text(
            pos2(feld.left() - 6., y),
            Align2::RIGHT_CENTER,
            text,
            schrift(),
            SUB,
        );
    }
    for i in 0..=(x_bis / dx) as usize {
        let v = i as f64 * dx;
        let x = ort(v, 0.).x;
        let text = zahl_kurz(v);
        p.text(
            pos2(x, feld.bottom() + 4.),
            Align2::CENTER_TOP,
            text,
            schrift(),
            SUB,
        );
    }
    let innen = p.with_clip_rect(p.clip_rect().intersect(feld.expand(6.)));
    // Anlagenkennlinie, sobald die Anforderung feststeht.
    if let (Some(q0), Some(p0)) = (g.menge, g.druck) {
        let anlage = |q: f64| p0 * (q / q0).powi(2);
        let ende = x_bis.min(q0 * (y_bis / p0).sqrt());
        let punkte: Vec<Pos2> = (0..=48)
            .map(|i| ende * f64::from(i) / 48.)
            .map(|q| ort(q, anlage(q)))
            .collect();
        innen.extend(Shape::dashed_line(&punkte, Stroke::new(2_f32, SUB), 6., 4.));
        p.text(
            ort(ende, anlage(ende)) + vec2(6., 0.),
            Align2::LEFT_CENTER,
            "Anlage",
            schrift(),
            SUB,
        );
    }
    let punkte: Vec<Pos2> = l.punkte.iter().map(|p| ort(p.menge, p.druck)).collect();
    if let Some(ende) = punkte.last() {
        p.text(
            *ende + vec2(6., 0.),
            Align2::LEFT_BOTTOM,
            "Gerät",
            schrift(),
            INK,
        );
    }
    innen.add(Shape::line(punkte, Stroke::new(2_f32, TEAL)));
    let marke = |q: f64, dp: f64, text: &str, farbe: Color32, voll: bool| {
        let o = ort(q, dp);
        innen.circle_filled(o, 6., WHITE);
        if voll {
            innen.circle_filled(o, 4.5, farbe);
        } else {
            innen.circle_stroke(o, 4., Stroke::new(2_f32, farbe));
        }
        p.text(
            o + vec2(0., -8.),
            Align2::CENTER_BOTTOM,
            text,
            sem(11.),
            INK,
        );
    };
    // Fallen beide Punkte zusammen, genügt eine Beschriftung.
    let nah = g
        .betrieb
        .zip(g.menge)
        .is_some_and(|(b, q)| (b[0] - q).abs() < x_bis * 0.08);
    if let (Some(q), Some(dp)) = (g.menge, g.druck) {
        marke(q, dp, if nah { "" } else { "gefordert" }, INK, false);
    }
    if let Some([q, dp]) = g.betrieb {
        let farbe = if g.erfuellt == Some(false) {
            WARNUNG
        } else {
            TEAL
        };
        marke(q, dp, "Betriebspunkt", farbe, true);
    }
    // Ablesen mit dem Mauszeiger.
    if let Some(o) = antwort.hover_pos().filter(|o| feld.contains(*o)) {
        let q = f64::from((o.x - feld.left()) / feld.width()) * x_bis;
        p.vline(o.x, feld.y_range(), Stroke::new(1_f32, SUB));
        let mut text = format!("{} m³/h", fest(q, 0));
        if let Some(v) = bei(&l.punkte, q, |p| Some(p.druck)) {
            text += &format!("\nGerät {} Pa", fest(v, 1));
        }
        if let (Some(q0), Some(p0)) = (g.menge, g.druck) {
            text += &format!("\nAnlage {} Pa", fest(p0 * (q / q0).powi(2), 1));
        }
        antwort.on_hover_text(text);
    }
    ui.label(txt(format!(
        "Kennlinie {} · {} · gerade Verbindung zwischen {} belegten Punkten",
        l.geraet,
        l.beleg.stand(),
        l.punkte.len()
    )));
}
fn zahl_kurz(v: f64) -> String {
    glatt((v * 1000.).round() / 1000.)
}
