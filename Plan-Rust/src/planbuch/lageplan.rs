//! PLN-05 · Lageplan mit Dachaufsicht, Flurstücken und Umgebung. Er zeigt den
//! Stand des Modells und verweist auf Schnitt und Ansichten. Absteckung,
//! Außenanlagen und Höhenplan kommen als eigene Blattarten dazu.
use super::blattarten::{Angebot, Blattart, Verweis, Vorlage, Zeichnung};
use super::hoehen::dachhoehen;
use super::Source;
use crate::{
    ausgabe::Meta,
    baukoerper::Kind,
    detail::Book,
    grundstueck::umgebung::{Ebenenart, Form},
    kern::{Doc, Pt},
    planblatt::Drawing,
};
use eframe::egui::{pos2, vec2, Pos2, Rect};

const INK: u32 = 0x172b3b;
const SUB: u32 = 0x536b79;
const FEIN: u32 = 0x9fb1b9;
const GRENZE: u32 = 0xa35033;
const DACH: u32 = 0xdfe7ea;

pub(crate) static BLATTART: Blattart = Blattart {
    name: "lageplan",
    kuerzel: "L",
    massstaebe: &[100, 200, 500, 1000],
    titel,
    angebot,
    zeichnen,
};

fn titel(m: &Meta, _: &Book, _: &str) -> String {
    m.t("Lageplan", "Planimetria", "Site plan", "Plan de situation").into()
}
fn angebot(_: &Doc, b: &Book) -> Vec<Angebot> {
    if umrisse(b).is_empty() {
        return Vec::new();
    }
    vec![Angebot { objekt: String::new(), massstab: 200, im_satz: true }]
}

/// Umrisse in der Aufsicht, von unten nach oben: Geschosse ab Bezugsebene,
/// darüber Dachplatte und Dachflächen. `true` kennzeichnet Dachflächen.
fn umrisse(b: &Book) -> Vec<(Vec<Pt>, bool)> {
    let mut out = Vec::new();
    if let Some(h) = &b.house {
        for f in h.levels.iter().skip(h.datum.ground) {
            out.push((f.plate.outline.clone(), false));
        }
        out.push((h.roof.outline.clone(), false));
    }
    let mut daecher: Vec<_> = b.volumes.bodies.iter().filter(|k| k.kind == Kind::Roof).collect();
    daecher.sort_by(|x, y| (x.z(b) + x.summit()).total_cmp(&(y.z(b) + y.summit())));
    out.extend(daecher.into_iter().map(|k| (k.ring.clone(), true)));
    out.retain(|(r, _)| r.len() > 2);
    out
}
fn kasten(punkte: impl Iterator<Item = Pt>) -> [Pt; 2] {
    punkte.fold([Pt::new(f64::INFINITY, f64::INFINITY), Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY)], |[lo, hi], p| {
        [Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y))]
    })
}
fn im_kasten(p: Pt, [lo, hi]: [Pt; 2]) -> bool {
    p.x >= lo.x && p.x <= hi.x && p.y >= lo.y && p.y <= hi.y
}
/// Teil einer Strecke im Ausschnitt.
fn im_ausschnitt(a: Pt, b: Pt, [lo, hi]: [Pt; 2]) -> Option<(Pt, Pt)> {
    let d = b - a;
    let (mut t0, mut t1) = (0f64, 1f64);
    for (p, v, von, bis) in [(a.x, d.x, lo.x, hi.x), (a.y, d.y, lo.y, hi.y)] {
        if v.abs() < 1e-12 {
            if p < von || p > bis {
                return None;
            }
            continue;
        }
        let (s, t) = ((von - p) / v, (bis - p) / v);
        t0 = t0.max(s.min(t));
        t1 = t1.min(s.max(t));
    }
    (t1 > t0).then(|| (a + d * t0, a + d * t1))
}
fn zug(d: &mut Drawing, punkte: &[Pt], zu: bool, blick: [Pt; 2], at: &impl Fn(Pt) -> Pos2, w: f32, c: u32) {
    let n = punkte.len();
    let bis = if zu { n } else { n.saturating_sub(1) };
    for i in 0..bis {
        if let Some((a, b)) = im_ausschnitt(punkte[i], punkte[(i + 1) % n], blick) {
            d.line(at(a), at(b), w, c);
        }
    }
}
/// `nord` zählt ab Planoben rechtsherum in Grad.
fn nordpfeil(d: &mut Drawing, m: Pos2, nord: f64) {
    let (s, c) = (nord as f32).to_radians().sin_cos();
    let q = |x: f32, y: f32| m + vec2(c * x - s * y, s * x + c * y);
    d.circle(m, 6., SUB, 0.18);
    d.path([q(0., -6.), q(2.2, 3.), q(0., 1.4)], INK, 0.);
    d.path([q(0., -6.), q(-2.2, 3.), q(0., 1.4), q(0., -6.)], INK, 0.18);
    let n = q(0., -8.4);
    d.text(n.x, n.y, "N", 3., INK, true, 0);
}

/// Grenzen und Umgebung, beschnitten auf die Nachbarschaft des Hauses.
/// Liefert die Bezeichnungen, die über dem Dach stehen sollen.
fn umfeld(v: &Vorlage<'_>, haus: [Pt; 2], at: &impl Fn(Pt) -> Pos2, z: &mut Zeichnung) -> Result<Vec<(Pos2, String, bool)>, String> {
    let mut namen = Vec::new();
    let Some((g, lage)) = v.book.site.grundstueck.as_deref().and_then(|g| g.lage.map(|l| (g, l))) else {
        z.offen.push("Grundstücksgrenzen fehlen. Kataster einlesen und Lage festlegen.".into());
        return Ok(namen);
    };
    let mut parzellen = Vec::new();
    for p in g.parzellen()? {
        let ringe: Vec<Vec<Pt>> = std::iter::once(&p.flurstueck.aussen)
            .chain(&p.flurstueck.innen)
            .map(|r| r.iter().map(|&q| lage.lokal(q)).collect())
            .collect();
        let eigen = g.auswahl.contains(&p.flurstueck.kennung);
        parzellen.push((p.flurstueck.kennung, ringe, eigen));
    }
    let eigene = parzellen.iter().filter(|p| p.2).flat_map(|p| p.1.iter().flatten().copied());
    let [lo, hi] = kasten(eigene.chain(haus));
    let blick = [lo - Pt::new(8., 8.), hi + Pt::new(8., 8.)];
    let d = &mut z.bild;
    for e in g.ebenen.iter().filter(|e| e.sichtbar && e.art != Ebenenart::Luftbild) {
        for o in &e.objekte {
            let q: Vec<Pt> = o.punkte.iter().map(|&p| lage.lokal(p)).collect();
            if o.form == Form::Punkt {
                for &p in q.iter().filter(|p| im_kasten(**p, blick)) {
                    d.circle(at(p), 0.8, FEIN, 0.15);
                }
            } else {
                zug(d, &q, o.form == Form::Flaeche, blick, at, 0.15, FEIN);
            }
        }
    }
    for (kennung, ringe, eigen) in parzellen {
        for r in &ringe {
            let (w, c) = if eigen { (0.5, GRENZE) } else { (0.2, SUB) };
            zug(d, r, true, blick, at, w, c);
        }
        let [lo, hi] = kasten(ringe[0].iter().copied());
        let m = Pt::new((lo.x + hi.x) * 0.5, lo.y + (hi.y - lo.y) * 0.15);
        if im_kasten(m, blick) {
            namen.push((at(m), kennung, eigen));
        }
    }
    if g.auswahl.is_empty() {
        z.offen.push("Das Baugrundstück ist nicht ausgewählt.".into());
    }
    Ok(namen)
}

fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let b = v.book;
    let umrisse = umrisse(b);
    if umrisse.is_empty() {
        return Err("Für den Lageplan fehlt ein Gebäude mit Geschossen oder Dach.".into());
    }
    let haus = kasten(umrisse.iter().flat_map(|(r, _)| r.iter().copied()));
    let mitte = (haus[0] + haus[1]) * 0.5;
    let at = |p: Pt| pos2(v.mm(p.x - mitte.x), v.mm(p.y - mitte.y));
    let mut z = Zeichnung::default();
    let namen = umfeld(v, haus, &at, &mut z)?;

    for (r, dach) in &umrisse {
        let mut q: Vec<Pos2> = r.iter().map(|&p| at(p)).collect();
        // Der PDF-Druck füllt jeden einfachen Umriss, auch einen einspringenden.
        z.bild.path(q.clone(), DACH, 0.);
        q.push(q[0]);
        z.bild.path(q, INK, if *dach { 0.3 } else { 0.2 });
    }
    for (p, t, eigen) in namen {
        z.bild.text(p.x, p.y, t, 2.6, if eigen { GRENZE } else { SUB }, eigen, 0);
    }

    // Verweise auf Ansichten und Schnitt stehen rund um das Haus.
    let r = Rect::from_min_max(at(haus[0]), at(haus[1])).expand(9.);
    let orte = [r.center_bottom(), r.left_center(), r.center_top(), r.right_center()];
    let marken = [["S", "S", "S", "S"], ["W", "O", "W", "O"], ["N", "N", "N", "N"], ["O", "E", "E", "E"]];
    for (dir, (ort, marke)) in orte.into_iter().zip(marken).enumerate() {
        z.verweise.push(Verweis { ort, ziel: Source::Elevation(dir as u8), marke: Some(marke[v.meta.lang.min(3)].into()) });
    }

    // Höhen und Nordpfeil neben der Zeichnung bleiben immer lesbar.
    let rahmen = z.bild.bounds().union(r.expand(4.));
    let x = rahmen.right() + 8.;
    let mut y = rahmen.top() + 12.;
    if let Some(nord) = b.analysis.nordwinkel() {
        nordpfeil(&mut z.bild, pos2(x + 8., y), nord);
        y += 13.;
    } else {
        z.offen.push("Die Nordrichtung ist nicht festgelegt.".into());
    }
    let null = b.site.projektnull();
    let bezug = if null.abs() > 1e-9 {
        format!("{} = {} m", v.kote(0.), v.zahl(null, 2))
    } else {
        z.offen.push(format!("Die absolute Höhe von {} ist nicht festgelegt.", v.kote(0.)));
        v.kote(0.)
    };
    z.bild.text(x, y, bezug, 2.8, INK, true, -1);
    let t = |de, it, en, fr| v.meta.t(de, it, en, fr);
    for h in dachhoehen(b) {
        y += 6.;
        z.bild.text(x, y, h.name, 2.6, SUB, true, -1);
        let was = if h.flach {
            [t("Dachrand", "Bordo tetto", "Roof edge", "Rive"), t("Hochpunkt", "Punto alto", "High point", "Point haut")]
        } else {
            [t("Traufe", "Gronda", "Eaves", "Égout"), t("First", "Colmo", "Ridge", "Faîtage")]
        };
        for (was, hoehe) in was.into_iter().zip([h.traufe, h.first]) {
            y += 4.2;
            z.bild.text(x, y, was, 2.6, SUB, false, -1);
            z.bild.text(x + 36., y, v.kote(hoehe), 2.6, INK, false, 1);
        }
    }
    Ok(z)
}
