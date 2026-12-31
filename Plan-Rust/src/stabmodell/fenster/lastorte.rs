//! Einzelkräfte des aktiven Lastfalls an den Stabkoordinaten der Rechnung.
//! Für Streckenlasten gibt es keinen einzelnen Angriffspunkt.
use super::*;

pub(super) struct Ort<'a> {
    pub punkt: [f64; 3],
    pub x: f64,
    pub kraft: [f64; 3],
    pub q: bool,
    pub quelle: &'a str,
}

pub(super) fn an<'a>(m: &'a Modell, teil: &str, fall: usize) -> Vec<Ort<'a>> {
    let mut orte = Vec::new();
    let faktoren = ::tragwerk::stabmodell::FAKTOREN[fall];
    let staebe: BTreeMap<_, _> = m
        .staebe
        .iter()
        .filter(|s| s.bauteil == teil)
        .map(|s| (&s.id, s))
        .collect();
    for l in &m.lasten {
        let k = faktoren[usize::from(l.veraenderlich)];
        let (Some(punkt), Some(s)) = (l.punkt, staebe.get(&l.stab)) else {
            continue;
        };
        if k == 0. {
            continue;
        }
        let x = s.ab
            + (0..3)
                .map(|i| (punkt[i] - s.von[i]).powi(2))
                .sum::<f64>()
                .sqrt();
        orte.push(Ort {
            punkt,
            x,
            kraft: l.wert.map(|v| k * v),
            q: l.veraenderlich,
            quelle: &l.quelle,
        });
    }
    orte
}

pub(super) fn quelle(s: &str, geschoss: &str) -> String {
    if s.starts_with("Decke · ") && s.ends_with(", Überschlag") {
        format!("Decke über {geschoss} · Überschlag")
    } else {
        s.to_owned()
    }
}

pub(super) fn achsen(p: &Painter, r: Rect, lang: f64, y: f64, unten: bool, lasten: &[Ort<'_>]) {
    let ort = |x: f64| r.left() + r.width() * (x / lang) as f32;
    let schrift = FontId::proportional(11.);
    let skala = Stroke::new(0.7f32, Color32::from_gray(202));
    let beschriftung = |v: f64| {
        if v.abs() >= 10000. || (v.abs() > 0. && v.abs() < 0.01) {
            format!("{v:.1e}").replace('.', ",")
        } else {
            zahl(v, if v.abs() >= 100. { 1 } else { 2 })
        }
    };
    for stufe in [-1, 0, 1] {
        if y.abs() < 1e-9 && stufe != 0 {
            continue;
        }
        let h = r.center().y + r.height() * 0.5 * stufe as f32;
        let v = y.abs() * f64::from(stufe) * if unten { 1. } else { -1. };
        p.hline(r.x_range(), h, skala);
        p.text(
            pos2(r.left() - 6., h),
            Align2::RIGHT_CENTER,
            beschriftung(v),
            schrift.clone(),
            SUB,
        );
    }
    // Die Einheitenzeile unter der Ordinate bleibt auch für eine lange
    // negative Zahl frei. Am Ursprung beginnt die Null im Plot.
    let grund = r.bottom() + 10.;
    let titel = p.text(
        pos2(r.left() - 14., grund),
        Align2::RIGHT_TOP,
        "x [m]",
        schrift.clone(),
        SUB,
    );
    let ziel = lang / f64::from((r.width() / 100.).floor().clamp(2., 10.));
    let mass = 10f64.powf(ziel.log10().floor());
    let schritt = [1., 2., 2.5, 5., 10.]
        .into_iter()
        .map(|s| s * mass)
        .find(|s| *s >= ziel)
        .unwrap_or(lang);
    let stellen = if schritt < 0.01 {
        4
    } else if schritt < 0.1 {
        3
    } else {
        2
    };
    let mut vorige = titel.right();
    for x in (0..=((lang / schritt).floor() as usize))
        .map(|j| j as f64 * schritt)
        .take_while(|&x| x == 0. || ort(x) < r.right() - 64.)
        .chain([lang])
    {
        let u = ort(x);
        let text = p.layout_no_wrap(zahl(x, stellen), schrift.clone(), SUB);
        let links = (u - text.size().x * 0.5)
            .clamp(r.left(), (r.right() + 20. - text.size().x).max(r.left()));
        if links < vorige + 5. {
            continue;
        }
        p.vline(u, r.y_range(), skala);
        vorige = links + text.size().x;
        p.galley(pos2(links, grund), text, SUB);
    }
    for last in lasten {
        let x = ort(last.x);
        let farbe = if last.q { ORANGE } else { TEAL };
        // Getrennte Marken für G und Q am selben Angriffspunkt.
        let y = if last.q { r.top() + 1. } else { r.top() - 6. };
        p.vline(x, y..=y + 5., Stroke::new(1.6f32, farbe));
    }
}

pub(super) fn pfeile(
    ui: &Ui,
    r: Rect,
    klick: &Response,
    lasten: &[Ort<'_>],
    bild: impl Fn([f64; 3]) -> Pos2,
    richtung: [f64; 2],
    laenge: f64,
    geschoss: &str,
) -> Option<f64> {
    let p = ui.painter_at(r);
    let farben = [AQUA, Color32::from_rgb(255, 191, 102)];
    let mut wahl = None;
    let mut hinweise = Vec::new();
    let groesste = lasten
        .iter()
        .map(|l| l.kraft[2].abs())
        .fold(0., f64::max)
        .max(0.001);
    for l in lasten {
        let q = bild(l.punkt);
        let [fx, fy, fz] = l.kraft;
        let dir = vec2(
            ((fx * richtung[0] + fy * richtung[1]) / laenge) as f32,
            -fz as f32,
        );
        if dir.length_sq() < 1e-10 {
            continue;
        }
        let spitze = q - dir.normalized() * 5. + vec2(if l.q { 2.5 } else { -2.5 }, 0.);
        let v = dir.normalized() * (13. + (fz.abs() / groesste) as f32 * 11.);
        p.arrow(spitze - v, v, Stroke::new(1.5f32, farben[usize::from(l.q)]));
        if klick
            .hover_pos()
            .is_some_and(|pos| pos.distance(spitze - v * 0.55) < 13.)
        {
            hinweise.push(format!(
                "{} · x {} m · F ({} / {} / {}) kN",
                quelle(l.quelle, geschoss),
                zahl(l.x, 3),
                zahl(fx, 2),
                zahl(fy, 2),
                zahl(fz, 2)
            ));
            if klick.clicked() {
                wahl = Some(l.x);
            }
        }
    }
    if !hinweise.is_empty() {
        klick.clone().on_hover_text(hinweise.join("\n"));
    }
    if !lasten.is_empty() {
        for (j, text) in ["G", "Q"].iter().enumerate() {
            if lasten.iter().any(|l| usize::from(l.q) == j) {
                p.text(
                    r.right_top() + vec2(-36. + j as f32 * 21., 12.),
                    Align2::RIGHT_TOP,
                    *text,
                    sem(12.),
                    farben[j],
                );
            }
        }
    }
    wahl
}
