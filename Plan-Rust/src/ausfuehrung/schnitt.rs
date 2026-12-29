//! PLN-14 · Ausführungsschnitt 1:50. Die Werte stehen in [`super::schnittdaten`],
//! geschnittene Flächen liefert der Gebäudeschnitt. Gezeichnet wird mit den
//! gemeinsamen Funktionen aus PLN-13.
use super::feder::{enthaelt, hoehenbezug, vereint, vieleck, Feder};
use super::hoehe::{an_linie, Angabe, Stand};
use super::kennung::Aufbau;
use super::mass::{self, KETTENABSTAND};
use super::oeffnung;
use super::rohbau::schichtstoff;
use super::schnittdaten::{hoehe_an, Schnittdaten, Treppenschnitt};
use super::schraffur::Baustoff;
use super::stift::{Stift, Strichart, ANGABE, RAUMNAME};
use super::Stil;
use crate::ausbau::geometrie::{abziehen, Flaeche};
use crate::detail::Book;
use crate::kern::{Doc, Kind};
use crate::planbuch::blattarten::{Angebot, Blattart, Vorlage, Zeichnung};
use crate::querschnitt::Axis;
use crate::schnitt::berechne;
use crate::schnittbild::ausfuehrung::{schichten, treppen_dahinter, Art, Schicht};
use crate::treppe::form::Bauart;
use eframe::egui::{pos2, vec2, Vec2};
use std::collections::BTreeMap;

pub(crate) const NAME: &str = "ausfuehrungsschnitt";
/// Schnittlinie A–A des Projekts.
const HAUPT: &str = "haupt";
const LINIE: &str = "linie:";

pub(crate) static BLATTART: Blattart = Blattart {
    name: NAME,
    kuerzel: "AS",
    massstaebe: &[50, 100],
    titel: |m, _, objekt| {
        let name = objekt.strip_prefix(LINIE).unwrap_or("A–A");
        format!("{}  ·  {name}", m.t("Ausführungsschnitt", "Sezione esecutiva", "Construction section", "Coupe d’exécution"))
    },
    angebot,
    zeichnen,
};

fn angebot(_: &Doc, b: &Book) -> Vec<Angebot> {
    if b.house.is_none() {
        return Vec::new();
    }
    let haupt = b.section.filter(|a| a.valid()).map(|_| HAUPT.to_owned());
    let weitere = b.section_lines.iter().filter(|l| l.1.valid()).map(|l| format!("{LINIE}{}", l.0));
    haupt.into_iter().chain(weitere).map(|objekt| Angebot { objekt, massstab: 50, im_satz: false }).collect()
}
fn linie(b: &Book, objekt: &str) -> Option<Axis> {
    match objekt.strip_prefix(LINIE) {
        Some(name) => b.section_lines.get(name).copied(),
        None => b.section.filter(|_| objekt == HAUPT),
    }
}
fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let linie = linie(v.book, v.objekt).ok_or("Diese Schnittlinie gibt es im Modell nicht mehr.")?;
    let (f, daten) = blatt(v.doc, v.book, linie, Stil::aus(v))?;
    Ok(Zeichnung { bild: f.d, verweise: f.verweise, offen: daten.offen, ..Default::default() })
}

/// Zeichnung mit ihren Werten.
pub(super) fn blatt(doc: &Doc, book: &Book, linie: Axis, stil: Stil) -> Result<(Feder, Schnittdaten), String> {
    let mut s = Schnittdaten::lesen(doc, book, linie)?;
    let mut f = Feder::neu(stil);
    f.enden = vec![0., s.laenge];
    let p = berechne(doc, linie.a, linie.b);
    let zellen = schichten(doc, book, &p);
    dahinter(&mut f, doc, book, &s);
    let koerper = bauteile(&mut f, book, &mut s, &zellen);
    fenster(&mut f, doc, book, &s);
    gelaende(&mut f, &s, &koerper);
    let r = f.d.bounds();
    if !r.is_finite() {
        return Err("Die Schnittlinie trifft kein Bauteil.".into());
    }
    // Achsen laufen über die ganze Höhe und stehen über dem Haus.
    let u = (linie.b - linie.a) * s.laenge.recip();
    let entlang = |q: crate::kern::Pt| {
        let q = q - linie.a;
        (q.x * u.x + q.y * u.y, q.x * u.y - q.y * u.x)
    };
    let (mm, englisch) = (|x: f64| stil.mm(x), stil.zahlen == 2);
    crate::achsen::ansicht::ansicht_zeichnen(&mut f.d, book, entlang, mm, englisch);
    let r = eframe::egui::Rect::from_min_max(pos2(r.left().min(0.), r.top()), pos2(r.right().max(stil.mm(s.laenge)), r.bottom()));
    raeume(&mut f, &s);
    oeffnungen(&mut f, &s);
    treppen(&mut f, &s);
    daecher(&mut f, &s);
    gruendung(&mut f, &s);
    tragteile(&mut f, &s);
    hoehenketten(&mut f, &s, r);
    laengsketten(&mut f, &s, r);
    details(&mut f, doc, book, &s);
    let aufbauten: Vec<Aufbau> = verwendet(&s).into_iter().cloned().collect();
    let hinweise = hinweise(book, &stil, &mut s);
    f.beiblatt(&aufbauten.iter().collect::<Vec<_>>(), &hinweise);
    Ok((f, s))
}

/// Kanten hinter der Schnittebene.
fn dahinter(f: &mut Feder, doc: &Doc, book: &Book, s: &Schnittdaten) {
    for [a, b] in &s.hintergrund {
        f.strecke(*a, *b, Strichart::Voll, Stift::Ansicht);
    }
    let Some(h) = &book.house else { return };
    for t in treppen_dahinter(h, doc, book, &super::schnittdaten::berechne_leer(s.linie)) {
        f.decken(&vieleck(&t.ecken));
        for [a, b] in t.kanten {
            f.strecke(a, b, Strichart::Voll, Stift::Ansicht);
        }
    }
}

/// Baustoff einer geschnittenen Schicht. Der zweite Wert steht für einen
/// Hohlraum, der ohne Schraffur bleibt und nicht als offen gilt.
fn stoff(z: &Schicht, book: &Book) -> (Option<Baustoff>, bool) {
    if let Some(name) = z.name {
        return (Baustoff::aus_name(name), name.contains("lüftung"));
    }
    let wand = match z.wand {
        Some(id) => match book.walls.get(&id) {
            Some(w) => Some(w),
            None => return (None, false),
        },
        None => None,
    };
    let s = match z.art {
        Art::Beton => Baustoff::Stahlbeton,
        Art::Kern(0) => Baustoff::Mauerwerk,
        Art::Kern(2) => Baustoff::HolzQuer,
        Art::Kern(3) => Baustoff::Staenderwerk,
        Art::Kern(4) => Baustoff::Verbund,
        Art::Kern(_) => return (None, false),
        Art::Daemmung | Art::Holzfaser => {
            return (wand.and_then(|w| schichtstoff(w, 1)).or(Some(Baustoff::DaemmungWeich)), false);
        }
        Art::Trittschall => Baustoff::DaemmungWeich,
        Art::Putz => Baustoff::Putz,
        Art::Belag(_) | Art::Deckung => Baustoff::Belag,
        Art::Estrich => Baustoff::Estrich,
        Art::Platte => Baustoff::Platte,
        Art::Schuettung | Art::Kies | Art::Substrat => Baustoff::Schuettung,
        Art::Holz => Baustoff::HolzQuer,
        Art::Holzwerkstoff => Baustoff::HolzLaengs,
        Art::Abdichtung => Baustoff::Bahn,
        Art::Luft => return (None, true),
    };
    (Some(s), false)
}

/// Füllt und umrandet alles Geschnittene. Liefert die Fläche des Gebäudes.
fn bauteile(f: &mut Feder, book: &Book, s: &mut Schnittdaten, zellen: &[Schicht]) -> Flaeche {
    // Gleicher Baustoff in gleicher Richtung läuft ohne Fuge durch. Geneigte
    // Schichten behalten ihre eigene Richtung.
    let mut gruppen: BTreeMap<(Option<Baustoff>, bool, bool), Vec<Flaeche>> = BTreeMap::new();
    let mut schraeg: Vec<(Flaeche, Option<Baustoff>, Vec2)> = Vec::new();
    let mut alles: Vec<Flaeche> = Vec::new();
    let mut unbekannt = false;
    for z in zellen {
        let ecken = [[z.x[0], z.unten[0]], [z.x[1], z.unten[1]], [z.x[1], z.oben[1]], [z.x[0], z.oben[0]]];
        let flaeche = vieleck(&ecken);
        let (stoff, hohl) = stoff(z, book);
        unbekannt |= stoff.is_none() && !hohl;
        alles.push(flaeche.clone());
        let steigt = z.oben[1] - z.oben[0];
        if z.name.is_some() || steigt.abs() > 1e-3 && z.wand.is_none() {
            schraeg.push((flaeche, stoff, vec2((z.x[1] - z.x[0]) as f32, -steigt as f32)));
        } else {
            let steht = z.wand.is_some() || z.oben[0] - z.unten[0] > z.x[1] - z.x[0];
            gruppen.entry((stoff, hohl, steht)).or_default().push(flaeche);
        }
    }
    if unbekannt {
        s.offen.push("Bauteile ohne Schraffur: Der Baustoff ist nicht festgelegt.".into());
    }
    let traegt = |s: &Option<Baustoff>| s.is_some_and(Baustoff::tragend);
    let mut flaechen: Vec<(Flaeche, Option<Baustoff>, Vec2)> = gruppen
        .into_iter()
        .map(|((stoff, _, steht), t)| (vereint(&t), stoff, if steht { vec2(0., -1.) } else { vec2(1., 0.) }))
        .chain(schraeg)
        .collect();
    // Baukörper, Fundamente und Bauteile der Fachmodule.
    let mut eigene: Vec<(Flaeche, Option<Baustoff>)> = Vec::new();
    for k in &s.koerper {
        let ecken = [[k.x0, k.underside(k.z0)], [k.x1, k.underside(k.z1)], [k.x1, k.z1], [k.x0, k.z0]];
        eigene.push((vieleck(&ecken), None));
    }
    for t in &s.fundamente {
        eigene.push((vieleck(&[[t.x[0], t.uk], [t.x[1], t.uk], [t.x[1], t.ok], [t.x[0], t.ok]]), None));
    }
    for t in &s.tragteile {
        eigene.push((vieleck(&[[t.x[0], t.uk], [t.x[1], t.uk], [t.x[1], t.ok], [t.x[0], t.ok]]), t.stoff));
    }
    eigene.extend(s.umrisse.iter().filter(|u| u.ecken.len() > 2).map(|u| (vieleck(&u.ecken), u.stoff)));
    for t in &s.treppen {
        let stoff = match t.bauart {
            Bauart::Massiv => Baustoff::Stahlbeton,
            Bauart::Holz => Baustoff::HolzLaengs,
            Bauart::Stahl => Baustoff::Stahl,
        };
        let stufen: Vec<_> = t
            .stufen
            .iter()
            .map(|q| vieleck(&[[q.x[0], q.unten[0]], [q.x[1], q.unten[1]], [q.x[1], q.oben], [q.x[0], q.oben]]))
            .collect();
        eigene.push((vereint(&stufen), Some(stoff)));
    }
    alles.extend(eigene.iter().map(|e| e.0.clone()));
    let alles = vereint(&alles);
    f.decken(&alles);
    flaechen.sort_by_key(|t| traegt(&t.1));
    for (flaeche, stoff, laengs) in &flaechen {
        f.fuellen(flaeche, *stoff, *laengs);
    }
    for (flaeche, stoff) in &eigene {
        f.decken(flaeche);
        f.fuellen(flaeche, *stoff, vec2(1., 0.));
    }
    // Zuerst die Schichtgrenzen, dann der Umriss gegen Luft, zuletzt der
    // tragende Rohbau mit der kräftigsten Kante.
    for (flaeche, ..) in flaechen.iter().filter(|t| !traegt(&t.1)) {
        f.rand(flaeche, Stift::Fein);
    }
    f.rand(&alles, Stift::Schnitt);
    for (flaeche, stoff) in &eigene {
        f.rand(flaeche, if traegt(stoff) { Stift::Tragend } else { Stift::Schnitt });
    }
    for (flaeche, ..) in flaechen.iter().filter(|t| traegt(&t.1)) {
        f.rand(flaeche, Stift::Tragend);
    }
    alles
}

/// Laibung, Rahmen und Glas in den geschnittenen Öffnungen.
fn fenster(f: &mut Feder, doc: &Doc, book: &Book, s: &Schnittdaten) {
    let Some(h) = &book.house else { return };
    for o in &s.oeffnungen {
        let Some(w) = s.waende.iter().find(|w| w.geschoss == o.geschoss && w.wand == o.o.wand) else { continue };
        if w.laengs {
            continue;
        }
        for x in o.x {
            f.strecke([x, o.unten], [x, o.oben], Strichart::Voll, Stift::Ansicht);
        }
        let plan = h.doc(doc, o.geschoss);
        let teil = |id: u32| plan.items.iter().find(|i| i.id == id);
        let (Some(item), Some(wand)) = (teil(o.o.id), teil(o.o.wand)) else { continue };
        let Some(r) = crate::schichten::rahmen_an(wand, book, item) else { continue };
        // Die Rahmenmitte zählt ab der Wandachse nach innen. Ein schräger
        // Schnitt verlängert alle Maße quer zur Wand gleich.
        let (m, k) = ((o.x[0] + o.x[1]) * 0.5, (o.x[1] - o.x[0]) / wand.thick.max(1e-6));
        let innen = if o.aussen_links { 1. } else { -1. };
        let lage = |q: f64| m + innen * k * q;
        let (a, b) = (lage(r.mitte - r.halb), lage(r.mitte + r.halb));
        let (unten, oben) = (o.unten + r.unten, o.oben - r.oben);
        let profil = 0.08_f64.min((oben - unten) * 0.2);
        for (u, o) in [(unten, unten + profil), (oben - profil, oben)] {
            let ring = [[a, u], [b, u], [b, o], [a, o], [a, u]];
            f.decken(&vieleck(&ring[..4]));
            f.zug(&ring, Strichart::Voll, Stift::Schnitt);
        }
        for q in [r.mitte - 0.012, r.mitte + 0.012] {
            f.strecke([lage(q), unten + profil], [lage(q), oben - profil], Strichart::Voll, Stift::Mass);
        }
    }
}

/// Gelände mit Erdreich außerhalb des Gebäudes.
fn gelaende(f: &mut Feder, s: &Schnittdaten, haus: &Flaeche) {
    let Some(g) = &s.gelaende else { return };
    // Räume unter Gelände sind kein Erdreich.
    let mut frei = vec![haus.clone()];
    for q in s.geschosse.iter().filter(|g| g.getroffen) {
        let w: Vec<_> = s.waende.iter().filter(|w| w.geschoss == q.ix).collect();
        let x0 = w.iter().map(|w| w.x[0]).fold(f64::INFINITY, f64::min);
        let x1 = w.iter().map(|w| w.x[1]).fold(f64::NEG_INFINITY, f64::max);
        if x1 > x0 {
            frei.push(vieleck(&[[x0, q.uk_platte], [x1, q.uk_platte], [x1, q.okrd_darueber()], [x0, q.okrd_darueber()]]));
        }
    }
    let frei = vereint(&frei);
    let am_haus = |x: f64, z: f64| enthaelt(&frei, [x, z]);
    for z in g.massgebend() {
        let mut ring: Vec<[f64; 2]> = z.clone();
        ring.extend(z.iter().rev().map(|p| [p[0], p[1] - 0.35]));
        if ring.len() > 3 {
            let erde = abziehen(&vieleck(&ring), &frei);
            f.fuellen(&erde, Some(Baustoff::Erdreich), vec2(1., 0.));
        }
    }
    let mut linie = |zuege: &crate::gelaende::erdarbeit::hanghaus::formen::koordination::Zuege, art| {
        for w in zuege.iter().flat_map(|z| z.windows(2)) {
            // In kurzen Stücken, damit die Linie am Haus endet.
            let n = ((w[1][0] - w[0][0]).abs() / 0.05).ceil().max(1.) as usize;
            let an = |i: usize| {
                let t = i as f64 / n as f64;
                [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t]
            };
            let mut zug: Vec<[f64; 2]> = Vec::new();
            for i in 0..=n {
                let p = an(i);
                if am_haus(p[0], p[1]) {
                    f.zug(&zug, art, Stift::Schnitt);
                    zug.clear();
                } else {
                    zug.push(p);
                }
            }
            f.zug(&zug, art, Stift::Schnitt);
        }
    };
    linie(&g.bestand, Strichart::Verdeckt);
    if let Some(p) = &g.planung {
        linie(p, Strichart::Voll);
    }
    let name = |z, t: &str, key: &str, f: &mut Feder| {
        if let Some(h) = hoehe_an(z, 0.35) {
            let p = f.at([0.35, h]);
            f.text(p + vec2(12., -2.2), t, ANGABE, false, 0., key, p);
        }
    };
    name(&g.bestand, "Gelände Bestand", "gelaende:bestand", f);
    if let Some(p) = &g.planung {
        name(p, "Gelände Planung", "gelaende:planung", f);
    }
    // Anschlusshöhe an beiden Außenflächen im untersten Geschoss über Gelände.
    let alle = || s.waende.iter().filter(|w| w.aussen);
    let l = alle().map(|w| w.x[0]).fold(f64::INFINITY, f64::min);
    let r = alle().map(|w| w.x[1]).fold(f64::NEG_INFINITY, f64::max);
    for (x, seite, key) in [(l, -1_f32, "gelaende:links"), (r, 1., "gelaende:rechts")] {
        if let Some(h) = hoehe_an(g.massgebend(), x) {
            let p = f.at([x, h]) + vec2(seite * 4., 0.);
            f.kote(p, h, Stand::Fertig, Some(Angabe::Gelaende), "", true, seite > 0., key);
        }
    }
}
/// Raumname, lichte Höhen und Kürzel der Aufbauten.
fn raeume(f: &mut Feder, s: &Schnittdaten) {
    for (i, r) in s.raeume.iter().enumerate() {
        let g = &s.geschosse[r.geschoss];
        let breit = f.stil.mm(r.x[1] - r.x[0]);
        let m = r.decke.map_or((r.x[0] + r.x[1]) * 0.5, |d| (d[0] + d[1]) * 0.5);
        let p = f.at([m, r.okff + (r.ukfd - r.okff) * 0.55]);
        let key = |t: &str| format!("raum:{}:{i}:{t}", r.geschoss);
        let mut y = -4.;
        if breit > 12. {
            let name = if r.name.is_empty() { &r.nummer } else { &r.name };
            f.text(p + vec2(0., y), name, RAUMNAME, true, 0., &key("name"), p);
            y += 4.6;
            if !r.name.is_empty() && !r.nummer.is_empty() {
                f.text(p + vec2(0., y), &r.nummer, ANGABE, false, 0., &key("nummer"), p);
                y += 3.9;
            }
        }
        if r.decke.is_some() && breit > 8. {
            f.kuerzel.insert(Angabe::LichteHoehe);
            let lh = Angabe::LichteHoehe.kuerzel(f.stil.sprachraum);
            let stil = f.stil;
            mass::angabe(&mut f.d, &stil, p + vec2(0., y), lh, mass::mm(r.licht()), 0., &key("licht"), p);
            y += 3.9;
            mass::angabe(&mut f.d, &stil, p + vec2(0., y), &format!("{lh} roh"), mass::mm(g.licht_roh()), 0., &key("roh"), p);
        }
        // Aufbauten stehen an ihrem Bauteil.
        if breit > 10. {
            if let Some(k) = &r.boden {
                let p = f.at([m, r.okff]);
                f.text(p + vec2(0., -2.6), k, ANGABE, false, 0., &key("boden"), p);
            }
            let oben: Vec<&str> = [&r.bekleidung, &r.rohdecke].into_iter().flatten().map(String::as_str).collect();
            if r.decke.is_some() && !oben.is_empty() {
                let p = f.at([m, r.ukfd]);
                f.text(p + vec2(0., 2.8), &oben.join(" · "), ANGABE, false, 0., &key("decke"), p);
            }
        }
        // Abhängung und eigener Fußboden bekommen eine Kette im Raum.
        if r.decke.is_some() && breit > 16. && (r.abhaengung > 0.0005 || r.versatz.abs() > 0.0005) {
            let x = f.at([r.decke.map_or(r.x[0], |d| d[0]), 0.]).x + 7.;
            f.hoehenkette(x, &[g.okrd, r.okff, r.ukfd, g.ukd], 0., &key("kette"));
            if r.abhaengung > 0.0005 {
                let p = f.at([r.decke.map_or(m, |d| d[1]), r.ukfd]) + vec2(-22., 0.);
                f.kote(p, r.ukfd, Stand::Fertig, Some(Angabe::FertigdeckeUnten), "", false, true, &key("ukfd"));
            }
        }
    }
    for w in s.waende.iter().filter(|w| !w.laengs) {
        let Some(k) = &w.kuerzel else { continue };
        let g = &s.geschosse[w.geschoss];
        let p = f.at([w.x[1], g.okff + 0.42]) + vec2(2.4, 0.);
        f.text(p, k, ANGABE, false, -std::f32::consts::FRAC_PI_2, &format!("wand:{}:{}", w.geschoss, w.wand), p);
    }
}

/// Nummer, Brüstung und Sturz an jeder geschnittenen Öffnung.
fn oeffnungen(f: &mut Feder, s: &Schnittdaten) {
    for o in &s.oeffnungen {
        let g = &s.geschosse[o.geschoss];
        // Beschriftet wird auf der Raumseite.
        let rechts = !o.aussen || o.aussen_links;
        let seite = if rechts { 1_f32 } else { -1. };
        let kante = if rechts { o.x[1] } else { o.x[0] };
        let key = |t: &str| format!("oeffnung:{}:{t}", o.o.id);
        let m = f.at([kante, (o.unten + o.oben) * 0.5]);
        f.text(m + vec2(seite * 13., 0.), &o.o.nummer, ANGABE, true, 0., &key("nummer"), m);
        if o.aussen {
            let p = f.at([kante, o.oben]) + vec2(seite * 5., 0.);
            f.kote(p, o.oben, Stand::Roh, Some(Angabe::SturzUnten), "", false, rechts, &key("sturz"));
            if !o.o.bodentief() {
                let p = f.at([kante, o.unten]) + vec2(seite * 5., 0.);
                f.kote(p, o.unten, Stand::Roh, None, "", true, rechts, &key("bank"));
                f.kuerzel.insert(Angabe::Bruestung);
                let stil = f.stil;
                oeffnung::bruestung(&mut f.d, &stil, &o.o, false, p + vec2(seite * 7., 3.4), 0., p);
            }
        } else {
            let x = m.x + seite * 6.;
            f.hoehenkette(x, &[g.okff, o.unten, o.oben, g.ukd], 0., &key("kette"));
        }
    }
}

fn treppen(f: &mut Feder, s: &Schnittdaten) {
    for (i, t) in s.treppen.iter().enumerate() {
        let key = |k: &str| format!("treppe:{i}:{k}");
        if let Some((a, b)) = lauf(t) {
            let (a, b) = (f.at(a), f.at(b));
            let text = format!(
                "{} · {} Stg {} / {}",
                t.name,
                t.steigungen,
                mass::klartext(mass::mm(t.steigung), &f.stil),
                mass::klartext(mass::mm(t.auftritt), &f.stil)
            );
            let von = f.d.marks.len();
            an_linie(&mut f.d, a, b, text, 6.5);
            let mitte = a + (b - a) * 0.5;
            mass::benannt(&mut f.d, von, key("text"), mitte);
            let von = f.d.marks.len();
            let platte = mass::klartext(mass::mm(t.bauart.laufplatte()), &f.stil);
            an_linie(&mut f.d, a, b, format!("Laufplatte {platte}"), -9.5);
            mass::benannt(&mut f.d, von, key("platte"), mitte);
        }
        for (n, p) in t.podeste().enumerate() {
            let m = f.at([(p.x[0] + p.x[1]) * 0.5, p.oben]);
            f.kote(m, p.oben, Stand::Fertig, None, "Podest", true, true, &key(&format!("podest:{n}")));
        }
        if let Some(d) = t.durchgang {
            let p = f.at([d.x, (d.von + d.bis) * 0.5]);
            f.hoehenkette(p.x, &[d.von, d.bis], 0., &key("durchgang"));
            f.text(p + vec2(2.4, 0.), "Durchgang", ANGABE, false, -std::f32::consts::FRAC_PI_2, &key("durchgang:text"), p);
        }
    }
}
/// Längster Lauf ohne Podest von Vorderkante zu Vorderkante.
fn lauf(t: &Treppenschnitt) -> Option<([f64; 2], [f64; 2])> {
    let l = t.stufen.split(|s| s.podest).filter(|l| l.len() > 2).max_by_key(|l| l.len())?;
    let (a, b) = (l.first()?, l.last()?);
    ((a.x[0] - b.x[0]).abs() > 0.3).then_some(([a.x[0], a.oben], [b.x[0], b.oben]))
}

fn daecher(f: &mut Feder, s: &Schnittdaten) {
    for (i, d) in s.daecher.iter().enumerate() {
        let Some(l) = d.flaechen.iter().max_by(|p, q| (p[1] - p[0]).total_cmp(&(q[1] - q[0]))) else { continue };
        let neigung = crate::planbuch::blattarten::zahl(d.neigung, usize::from((d.neigung - d.neigung.round()).abs() > 0.04), f.stil.zahlen);
        let mut text = format!("Dachneigung {neigung}°");
        if let Some(k) = &d.kuerzel {
            text = format!("{k} · {text}");
        }
        let (a, b) = (f.at([l[0], l[2]]), f.at([l[1], l[3]]));
        let von = f.d.marks.len();
        an_linie(&mut f.d, a, b, text, 3.);
        mass::benannt(&mut f.d, von, format!("dach:{i}:neigung"), a + (b - a) * 0.5);
        let hoch = d.flaechen.iter().flat_map(|l| [[l[0], l[2]], [l[1], l[3]]]).max_by(|p, q| p[1].total_cmp(&q[1]));
        if let Some(p) = hoch.filter(|p| !d.flach && (p[1] - d.first).abs() < 0.002) {
            let p = f.at(p);
            f.kote(p + vec2(0., -0.8), d.first, Stand::Fertig, None, "OK First", true, true, &format!("dach:{i}:first"));
        }
        // Ein Kniestock hat sein Maß an der Traufe.
        if let Some([u, o]) = d.kniestock.filter(|k| k[1] - k[0] > 0.0005) {
            let x = f.at([l[0], 0.]).x + 14.;
            f.hoehenkette(x, &[u, o], 0., &format!("dach:{i}:kniestock"));
            let p = pos2(x + 3., f.at([0., (u + o) * 0.5]).y);
            f.text(p, "Kniestock", ANGABE, false, -std::f32::consts::FRAC_PI_2, &format!("dach:{i}:kniestock:text"), p);
        }
    }
}

fn gruendung(f: &mut Feder, s: &Schnittdaten) {
    let mut gezeigt: Vec<f64> = Vec::new();
    for (i, t) in s.fundamente.iter().enumerate() {
        let (l, r) = (f.at([t.x[0], t.uk]), f.at([t.x[1], t.uk]));
        if t.x[1] - t.x[0] < 2.5 {
            f.laengskette(l.y + 5., &t.x, 4., &format!("fundament:{i}:breite"));
        }
        f.hoehenkette(r.x + 5., &[t.uk, t.ok], -4., &format!("fundament:{i}:tiefe"));
        if gezeigt.iter().all(|z| (z - t.uk).abs() > 0.0005) {
            gezeigt.push(t.uk);
            let p = pos2(r.x + 11., r.y);
            f.kote(p, t.uk, Stand::Roh, Some(Angabe::FundamentUnten), "", false, true, &format!("fundament:{i}:sohle"));
        }
    }
}

fn tragteile(f: &mut Feder, s: &Schnittdaten) {
    for t in &s.tragteile {
        let m = f.at([(t.x[0] + t.x[1]) * 0.5, t.uk]);
        let key = |k: &str| format!("tragwerk:{}:{k}", t.kennung);
        f.text(m + vec2(0., 7.), &format!("{} {}", t.kennung, t.querschnitt), ANGABE, false, 0., &key("name"), m);
        if t.traeger {
            f.kote(m, t.uk, Stand::Roh, Some(Angabe::UnterzugUnten), "", false, true, &key("uk"));
            let g = &s.geschosse[t.geschoss.min(s.geschosse.len() - 1)];
            let x = f.at([t.x[0], 0.]).x - 5.;
            f.hoehenkette(x, &[g.okff, t.uk, g.ukd], 0., &key("kette"));
        }
    }
}

/// Äußere Öffnung eines Geschosses auf einer Seite der Zeichnung.
fn aussen(s: &Schnittdaten, ix: usize, links: bool) -> Option<&super::schnittdaten::Oeffnungsschnitt> {
    let w = s.waende.iter().filter(|w| w.geschoss == ix && w.aussen);
    let w = if links {
        w.min_by(|p, q| p.x[0].total_cmp(&q.x[0]))
    } else {
        w.max_by(|p, q| p.x[1].total_cmp(&q.x[1]))
    }?;
    s.oeffnungen.iter().find(|o| o.geschoss == ix && o.o.wand == w.wand && !w.laengs)
}

fn hoehenketten(f: &mut Feder, s: &Schnittdaten, r: eframe::egui::Rect) {
    let geschosse: Vec<_> = s.geschosse.iter().filter(|g| g.getroffen).collect();
    let (Some(unten), Some(oben)) = (geschosse.first(), geschosse.last()) else { return };
    // Jede Seite nennt zuerst die Öffnungen ihrer Außenwand.
    for links in [true, false] {
        let mut z = Vec::new();
        for g in &geschosse {
            z.extend([g.okrd, g.ukd, g.okrd_darueber()]);
            if let Some(o) = aussen(s, g.ix, links) {
                z.extend([o.unten, o.oben]);
            }
        }
        let (x, bis, key) = if links { (r.left() - 9., 8., "hoehen:links") } else { (r.right() + 9., -8., "hoehen:rechts") };
        f.hoehenkette(x, &z, bis, key);
    }
    // Links der Rohbau mit Gründung und das ganze Haus.
    let mut roh: Vec<f64> = s.fundamente.iter().filter(|t| (t.ok - unten.uk_platte).abs() < 0.0005).map(|t| t.uk).collect();
    roh.push(unten.uk_platte);
    roh.extend(geschosse.iter().flat_map(|g| [g.okrd, g.ukd, g.okrd_darueber()]));
    let x = r.left() - 9. - KETTENABSTAND;
    f.hoehenkette(x, &roh, 5., "hoehen:rohbau");
    let first = s.daecher.iter().map(|d| d.first).fold(oben.okrd_darueber(), f64::max);
    let tief = roh.iter().copied().fold(f64::INFINITY, f64::min);
    let x = x - KETTENABSTAND;
    f.hoehenkette(x, &[tief, unten.uk_platte, oben.okrd_darueber(), first], 5., "hoehen:gesamt");
    // Rechts fertige Höhen und Geschosshöhen.
    let mut fertig = Vec::new();
    for g in &geschosse {
        fertig.extend([g.okrd, g.okff, g.ukd, g.okrd_darueber()]);
        let rechts = s.raeume.iter().filter(|q| q.geschoss == g.ix && q.decke.is_some()).max_by(|p, q| p.x[1].total_cmp(&q.x[1]));
        if let Some(q) = rechts {
            fertig.extend([q.okff, q.ukfd]);
        }
    }
    let xr = r.right() + 9. + KETTENABSTAND;
    f.hoehenkette(xr, &fertig, -5., "hoehen:fertig");
    let mut ganz: Vec<f64> = geschosse.iter().map(|g| g.okff).collect();
    ganz.push(oben.okff + oben.hoehe);
    f.hoehenkette(xr + KETTENABSTAND, &ganz, -5., "hoehen:geschoss");

    // Koten links außen: fertig über der Linie, roh darunter.
    let ort = x - 16.;
    let kote = |f: &mut Feder, z: f64, stand, angabe, name: &str, von_oben: bool, key: String| {
        let p = pos2(ort, f.at([0., z]).y);
        let w = f.breite(Stift::Mass);
        f.d.line(p + vec2(-3., 0.), pos2(x - 2., p.y), w, super::stift::GRAU);
        f.kote(p, z, stand, angabe, name, von_oben, false, &key);
    };
    for g in &geschosse {
        kote(f, g.okff, Stand::Fertig, Some(Angabe::Fertigboden), &g.name, true, format!("kote:{}:okff", g.ix));
        kote(f, g.okrd, Stand::Roh, Some(Angabe::Rohdecke), "", false, format!("kote:{}:okrd", g.ix));
        kote(f, g.ukd, Stand::Roh, Some(Angabe::RohdeckeUnten), "", false, format!("kote:{}:ukd", g.ix));
    }
    kote(f, unten.uk_platte, Stand::Roh, None, "UK Bodenplatte", false, "kote:platte".into());
    if s.dachplatte.is_some() && oben.ix + 1 == s.geschosse.len() {
        kote(f, oben.okrd_darueber(), Stand::Roh, Some(Angabe::Rohdecke), "Dachplatte", true, "kote:dachplatte".into());
    }
    let mut traufen: Vec<f64> = Vec::new();
    for (i, d) in s.daecher.iter().enumerate() {
        if traufen.iter().all(|z| (z - d.traufe).abs() > 0.0005) {
            traufen.push(d.traufe);
            let mut name = if d.flach { "OK Dachhaut" } else { "Traufe" }.to_owned();
            if s.daecher.len() > 1 && !d.name.is_empty() {
                name = format!("{name} {}", d.name);
            }
            kote(f, d.traufe, Stand::Fertig, None, &name, true, format!("kote:traufe:{i}"));
            if let Some(z) = d.attika {
                kote(f, z, Stand::Fertig, Some(Angabe::Dachrand), "", true, format!("kote:attika:{i}"));
            }
        }
    }
}

fn laengsketten(f: &mut Feder, s: &Schnittdaten, r: eframe::egui::Rect) {
    let mut y = f.d.bounds().bottom().max(r.bottom()) + 10.;
    let mut schon: Vec<Vec<f64>> = Vec::new();
    let mut zeile = |f: &mut Feder, y: &mut f32, x: Vec<f64>, name: String, key: String| {
        let x = mass::ordnen(x);
        let gleich = |a: &Vec<f64>| a.len() == x.len() && a.iter().zip(&x).all(|(a, b)| (a - b).abs() < 0.0005);
        if x.len() < 2 || schon.iter().any(gleich) {
            return;
        }
        f.laengskette(*y, &x, 5., &key);
        let links = f.at([x[0], 0.]).x - 3.;
        f.d.text(links, *y, name, ANGABE, super::stift::TINTE, false, 1);
        schon.push(x);
        *y += KETTENABSTAND;
    };
    for g in s.geschosse.iter().filter(|g| g.getroffen) {
        let waende: Vec<_> = s.waende.iter().filter(|w| w.geschoss == g.ix && !w.laengs).collect();
        let roh = waende.iter().filter_map(|w| w.kern).flatten().collect();
        zeile(f, &mut y, roh, format!("Rohbau {}", g.name), format!("laengs:{}:roh", g.ix));
    }
    for g in s.geschosse.iter().filter(|g| g.getroffen) {
        let fertig = s.waende.iter().filter(|w| w.geschoss == g.ix && !w.laengs).flat_map(|w| w.x).collect();
        zeile(f, &mut y, fertig, format!("mit Putz und Dämmung {}", g.name), format!("laengs:{}:fertig", g.ix));
    }
}

/// Verweise auf die Anschlussdetails: Sturz, Sohlbank, Sockel, Deckenrand.
fn details(f: &mut Feder, doc: &Doc, book: &Book, s: &Schnittdaten) {
    let Some(h) = &book.house else { return };
    for o in s.oeffnungen.iter().filter(|o| o.o.fenster && o.aussen) {
        let m = (o.x[0] + o.x[1]) * 0.5;
        f.detail([m, o.oben], o.o.id, 2);
        f.detail([m, o.unten], o.o.id, 0);
    }
    for w in s.waende.iter().filter(|w| w.aussen && !w.laengs) {
        let plan = h.doc(doc, w.geschoss);
        if plan.items.iter().any(|i| i.id == w.wand && i.kind == Kind::Wall && i.thick >= 0.165) {
            let z = s.geschosse[w.geschoss].okff;
            f.detail([(w.x[0] + w.x[1]) * 0.5, z], w.wand, if w.geschoss == 0 { 3 } else { 4 });
        }
    }
}

/// Aufbauten, deren Kürzel im Schnitt steht, in der Reihenfolge des Projekts.
fn verwendet(s: &Schnittdaten) -> Vec<&Aufbau> {
    let raeume = s.raeume.iter().flat_map(|r| [&r.boden, &r.rohdecke, &r.bekleidung]).flatten();
    let kuerzel: Vec<&String> = raeume
        .chain(s.waende.iter().filter_map(|w| w.kuerzel.as_ref()))
        .chain(s.daecher.iter().filter_map(|d| d.kuerzel.as_ref()))
        .collect();
    s.aufbauten.aufbauten.iter().filter(|a| kuerzel.contains(&&a.kuerzel)).collect()
}
fn hinweise(book: &Book, stil: &Stil, s: &mut Schnittdaten) -> Vec<String> {
    let mut out = hoehenbezug(book, stil, &mut s.offen);
    if s.daecher.iter().any(|d| d.kniestockhoehe().is_some_and(|k| k.abs() <= 0.0005)) {
        out.push("Kein Kniestock: Der Dachaufbau liegt auf der Dachplatte.".into());
    }
    out
}
