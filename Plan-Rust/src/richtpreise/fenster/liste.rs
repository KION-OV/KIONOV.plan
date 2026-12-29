//! Trefferliste und amtlicher Text einer Position.
use super::{knopf, Fenster};
use crate::app::{bold, txt, EDGE, INK, SUB, TEAL, WARNUNG};
use crate::mitrechnung::mengenliste::Einheit;
use crate::richtpreise::{Bezug, KeinPreis, Katalog, Position, Preis, Sprache};
use eframe::egui::*;

const ZEILE: f32 = 44.;

pub(super) fn einheit(e: Einheit) -> &'static str {
    match e {
        Einheit::Stueck => "Stück",
        Einheit::Meter => "m",
        Einheit::Quadratmeter => "m²",
        Einheit::Kubikmeter => "m³",
        Einheit::Kilogramm => "kg",
    }
}
/// 1234567 Hundertstel als 12.345,67.
pub(in crate::richtpreise) fn zahl(hundertstel: i64) -> String {
    let ganz = (hundertstel.unsigned_abs() / 100).to_string();
    let mut aus = String::from(if hundertstel < 0 { "-" } else { "" });
    for (i, z) in ganz.chars().enumerate() {
        if i > 0 && (ganz.len() - i) % 3 == 0 {
            aus.push('.');
        }
        aus.push(z);
    }
    format!("{aus},{:02}", hundertstel.unsigned_abs() % 100)
}
/// Preis mit amtlicher Einheit. Fehlende Preise stehen nie als null da.
pub(in crate::richtpreise) fn preistext(k: &Katalog, p: &Position, s: Sprache) -> String {
    match &p.preis {
        Preis::Fehlt => format!("Kein Preis · {}", k.einheit(p, s)),
        Preis::Prozent(v) => format!("{} %", zahl(*v)),
        Preis::Betrag(b) => format!("{} € / {}", zahl(b.cent), k.einheit(p, s)),
    }
}

/// Liste und Text nebeneinander, im schmalen Fenster untereinander. Gibt die
/// übernommene Position zurück.
pub(super) fn zeigen(ui: &mut Ui, w: f32, h: f32, k: &Katalog, e: &mut Fenster) -> Option<Bezug> {
    let n = e.treffer.len();
    ui.label(txt(match n {
        0 => "Keine Treffer".into(),
        1 => "1 Position".into(),
        _ => format!("{} Positionen", tausender(n)),
    }));
    if n == 0 {
        ui.allocate_ui(vec2(w, h), |ui| {
            ui.label("Weniger oder andere Begriffe versuchen, auch auf Italienisch, oder einen Filter lösen.");
        });
        return None;
    }
    if w < 860. {
        let oben = (h * 0.45).max(110.);
        treffer(ui, w, oben, k, e);
        ui.separator();
        return text(ui, (h - oben - 12.).max(140.), k, e);
    }
    let links = (w * 0.48).min(720.);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(links, h), Layout::top_down(Align::Min), |ui| {
            ui.set_width(links);
            treffer(ui, links, h, k, e);
        });
        ui.add_space(16.);
        let rechts = w - links - 32.;
        ui.allocate_ui_with_layout(vec2(rechts, h), Layout::top_down(Align::Min), |ui| {
            ui.set_width(rechts);
            text(ui, h, k, e)
        })
        .inner
    })
    .inner
}
fn tausender(n: usize) -> String {
    let t = zahl(n as i64 * 100);
    t.trim_end_matches(",00").to_owned()
}

fn treffer(ui: &mut Ui, w: f32, h: f32, k: &Katalog, e: &mut Fenster) {
    let Fenster { treffer, wahl, sprache, .. } = e;
    ui.spacing_mut().item_spacing.y = 0.;
    ScrollArea::vertical()
        .id_salt("rpv-treffer")
        .max_height(h)
        .auto_shrink([false, false])
        .show_rows(ui, ZEILE, treffer.len(), |ui, sichtbar| {
            for i in sichtbar {
                let p = &k.positionen()[treffer[i] as usize];
                let an = wahl.as_deref() == Some(p.stamm());
                if zeile(ui, w - 14., k, p, *sprache, an) {
                    *wahl = Some(p.stamm().to_owned());
                }
            }
        });
}
fn zeile(ui: &mut Ui, w: f32, k: &Katalog, p: &Position, s: Sprache, an: bool) -> bool {
    let (r, antwort) = ui.allocate_exact_size(vec2(w, ZEILE), Sense::click());
    let name = k.kurztext(p, s);
    let preis = preistext(k, p, s);
    antwort.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, true, an, format!("{name} · {preis}"))
    });
    let maler = ui.painter_at(r);
    if an || antwort.hovered() || antwort.has_focus() {
        maler.rect_filled(r.shrink(1.), 6, TEAL.gamma_multiply(if an { 0.16 } else { 0.07 }));
    }
    if antwort.has_focus() {
        maler.rect_stroke(r.shrink(2.), 6, Stroke::new(2_f32, TEAL), StrokeKind::Inside);
    }
    maler.hline(r.x_range(), r.bottom(), Stroke::new(1_f32, EDGE));
    let farbe = if matches!(p.preis, Preis::Betrag(_)) { INK } else { WARNUNG };
    let rechts = maler.text(
        r.right_center() - vec2(8., 0.),
        Align2::RIGHT_CENTER,
        preis,
        FontId::proportional(14.),
        farbe,
    );
    let breite = (rechts.left() - r.left() - 24.).max(40.);
    for (text, y, groesse, farbe) in [(name.as_str(), 6., 14., INK), (&*p.kodex, 25., 12., SUB)] {
        let mut satz = text::LayoutJob::simple_singleline(
            text.replace('\n', " "),
            FontId::proportional(groesse),
            farbe,
        );
        satz.wrap = text::TextWrapping::truncate_at_width(breite);
        let bild = ui.fonts(|f| f.layout_job(satz));
        maler.galley(r.left_top() + vec2(8., y), bild, farbe);
    }
    antwort.clicked()
}

fn text(ui: &mut Ui, h: f32, k: &Katalog, e: &Fenster) -> Option<Bezug> {
    let p = e.wahl.as_deref().and_then(|s| k.nach_stamm(s))?;
    let s = e.sprache;
    let mut gewaehlt = None;
    let fuss = if e.auswahl.is_some() { 48. } else { 0. };
    ScrollArea::vertical()
        .id_salt(("rpv-text", p.stamm()))
        .max_height(h - fuss)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(txt(&*p.kodex));
            ui.add(Label::new(bold(k.kurztext(p, s), 18.)).wrap());
            ui.label(bold(preistext(k, p, s), 18.).color(TEAL));
            if p.umweltkriterien {
                ui.label(txt("Nach Mindestumweltkriterien (MUK, CAM)"));
            }
            preis(ui, k, p, e);
            let ebenen = k.ebenen(p, s);
            let mut vorher = "";
            for x in &ebenen[2..] {
                if x.lang != vorher {
                    ui.add_space(8.);
                    ui.label(txt(x.kodex));
                    ui.add(Label::new(x.lang).wrap());
                }
                vorher = x.lang;
            }
            ui.add_space(8.);
            CollapsingHeader::new("Vorbemerkungen zu Kapitel und Unterkapitel")
                .id_salt("rpv-vorbemerkungen")
                .show(ui, |ui| {
                    for x in &ebenen[..2] {
                        ui.label(bold(format!("{} · {}", x.kodex, x.kurz), 14.));
                        ui.add(Label::new(x.lang).wrap());
                    }
                });
        });
    if e.auswahl.is_some() {
        // Eine Position ohne Preis ist wählbar, der Betrag bleibt dann offen.
        if ui.add(knopf("Position übernehmen", true)).clicked() {
            gewaehlt = Some(k.bezug(p));
        }
    }
    gewaehlt
}

/// Zusammensetzung des Preises und Umrechnung für die gefragte Menge.
fn preis(ui: &mut Ui, k: &Katalog, p: &Position, e: &Fenster) {
    let hinweis = |ui: &mut Ui, g: KeinPreis| {
        let (was, rat) = g.text();
        ui.add(Label::new(bold(was, 14.).color(WARNUNG)).wrap());
        ui.add(Label::new(rat).wrap());
    };
    let b = match &p.preis {
        Preis::Fehlt => return hinweis(ui, KeinPreis::Fehlt),
        Preis::Prozent(_) => return hinweis(ui, KeinPreis::Prozentansatz),
        Preis::Betrag(b) => b,
    };
    if let Some((ziel, dicke)) = e.auswahl.as_ref().and_then(|a| a.frage.fuer) {
        match k.preis(p, ziel, dicke) {
            Ok(x) if x.faktor != 1. => {
                let cent = (x.euro * 100.).round() as i64;
                ui.label(format!("Für dieses Bauteil {} € je {}", zahl(cent), einheit(ziel)));
            }
            Ok(_) => {}
            Err(g) => hinweis(ui, g),
        }
    }
    let anteil = b.lohn_anteil.map(|a| format!(" ({} %)", zahl(a)));
    let zeilen = [
        ("Ohne Spesen und Gewinn", b.netto, None),
        ("Allgemeine Spesen", b.spesen, None),
        ("Gewinn", b.gewinn, None),
        ("Davon Lohn", b.lohn, anteil),
        ("Davon Sicherheit im Betrieb", b.sicherheit, None),
    ];
    Grid::new("rpv-anteile").spacing(vec2(24., 4.)).show(ui, |ui| {
        for (name, wert, zusatz) in zeilen {
            ui.label(txt(name));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(match wert {
                    Some(v) => format!("{} €{}", zahl(v), zusatz.unwrap_or_default()),
                    None => "nicht angegeben".into(),
                });
            });
            ui.end_row();
        }
    });
}
