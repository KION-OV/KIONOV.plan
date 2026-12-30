//! PLN-17 · Alle Boden-, Wand-, Decken- und Dachaufbauten als Schichtzeichnung
//! 1:10 mit Dicken und Baustoffen. Reicht ein Blatt nicht, folgen weitere Teile.
use super::geruest::*;
use super::kennung::{Art, Aufbau, Bauteil, Schicht, Verzeichnis};
use super::mass::Kette;
use super::schraffur::fuellen;
use super::stift::{Stift, ANGABE, GRAU, RAUMNAME, TINTE};
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::planblatt::Drawing;
use crate::planbuch::blattangaben::Gruppe;
use crate::planbuch::blattarten::{Angebot, Blattart, Vorlage, Zeichnung};
use crate::planbuch::hoehen::spreizen;
use eframe::egui::{pos2, vec2, Pos2, Rect};

pub(crate) static BLATTART: Blattart = Blattart {
    name: "aufbauten",
    kuerzel: "AU",
    massstaebe: &[10],
    titel: |m, _, o| {
        let t = m.t("Aufbauten", "Stratigrafie", "Build-ups", "Compositions");
        if o.is_empty() { t.into() } else { format!("{t}  ·  {} {o}", m.t("Teil", "parte", "part", "partie")) }
    },
    angebot,
    zeichnen,
    ausfuehrung: true,
};

/// Ausschnitt des Bauteils, Breite der Schichtliste und Höhe der Spalten.
const SCHNITT: f32 = 40.;
const LISTE: f32 = 92.;
const FELD: f32 = 164.;
const HOCH: f32 = 240.;
const SPALTEN: usize = 2;
const REIHE: f32 = 4.2;
/// Dünnere Schichten sind auf dem Papier nur ein Strich.
const STRICH: f32 = 0.7;

fn liegend(a: Art) -> bool {
    matches!(a, Art::Decke | Art::Boden | Art::Deckenbekleidung | Art::Dach)
}
/// Zeilen, die der Name einer Schicht braucht. Die Schätzung kommt ohne
/// Schriftmaß aus, damit Angebot und Blatt gleich teilen.
fn zeilen(s: &Schicht) -> usize {
    s.name.chars().count().div_ceil(22).max(1)
}
/// Höhe des Felds eines Aufbaus auf dem Papier.
pub(super) fn feldhoehe(a: &Aufbau) -> f32 {
    let reihen = a.schichten.iter().map(zeilen).sum::<usize>() + 2;
    let bild = if liegend(a.art) { a.dicke() as f32 / 10. + 6. } else { SCHNITT + 8. };
    10. + bild.max(reihen as f32 * REIHE + 2.) + 8.
}
/// Verteilt die Aufbauten in Reihenfolge ihrer Kürzel auf Teile und Spalten.
pub(super) fn teile(v: &Verzeichnis) -> Vec<Vec<Vec<&Aufbau>>> {
    let mut out: Vec<Vec<Vec<&Aufbau>>> = Vec::new();
    let mut y = f32::INFINITY;
    let mut alle: Vec<&Aufbau> = v.aufbauten.iter().collect();
    alle.sort_by(|a, b| a.art.cmp(&b.art).then_with(|| a.kuerzel.cmp(&b.kuerzel)));
    for a in alle {
        let h = feldhoehe(a);
        if y + h > HOCH {
            match out.last_mut() {
                Some(teil) if teil.len() < SPALTEN => teil.push(Vec::new()),
                _ => out.push(vec![Vec::new()]),
            }
            y = 0.;
        }
        if let Some(spalte) = out.last_mut().and_then(|t| t.last_mut()) {
            spalte.push(a);
        }
        y += h;
    }
    out
}
fn angebot(doc: &Doc, b: &Book) -> Vec<Angebot> {
    let v = Verzeichnis::lesen(doc, b);
    (0..teile(&v).len())
        .map(|i| Angebot { objekt: if i == 0 { String::new() } else { (i + 1).to_string() }, massstab: 10, im_satz: true })
        .collect()
}

fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let mut b = Blatt::neu(v, Pt::default());
    let ix = if v.objekt.is_empty() { 0 } else { v.objekt.parse::<usize>().unwrap_or(0).wrapping_sub(1) };
    let verzeichnis = std::mem::take(&mut b.kennung);
    let teile = teile(&verzeichnis);
    if teile.is_empty() {
        return Err("Im Modell gibt es keinen Aufbau.".into());
    }
    let teil = teile.get(ix).ok_or("Diesen Teil der Aufbauten gibt es nicht mehr.")?;
    for (s, spalte) in teil.iter().enumerate() {
        let mut y = 0.;
        for a in spalte {
            feld(&mut b, a, pos2(s as f32 * FELD, y));
            y += feldhoehe(a);
        }
    }
    if ix == 0 {
        fehlende(&mut b, &verzeichnis);
    }
    b.bild.feststellen(0);
    let hinweise = [
        "Schichtdicken in Millimetern, gezeichnet im Maßstab des Blatts.",
        "Bahnen und dünne Lagen sind zur Lesbarkeit als Strich gezeichnet.",
        "Bei Holzbalken und Sparren zeigt die Schicht die Höhe des Tragwerks.",
    ];
    Ok(b.fertig(&hinweise))
}

fn feld(b: &mut Blatt, a: &Aufbau, o: Pos2) {
    let stil = b.stil;
    b.bild.text(o.x, o.y + RAUMNAME * 0.6, format!("{}  {}", a.kuerzel, a.titel), RAUMNAME, TINTE, true, -1);
    let n = a.bauteile.len();
    let orte = if n == 1 { "1 Bauteil".to_owned() } else { format!("{n} Bauteile") };
    b.bild.text(o.x, o.y + 5.8, format!("{}, {orte}, Schichten {}", a.art.titel(), a.art.richtung()), ANGABE, TINTE, false, -1);
    let liegt = liegend(a.art);
    let ganz = a.dicke() as f32 / 10.;
    let ecke = pos2(o.x + 12., o.y + 12.6);
    // Lage quer zur Schicht auf dem Papier.
    let mut t = 0f32;
    let mut mitten = Vec::new();
    for s in &a.schichten {
        let d = s.mm as f32 / 10.;
        let r = if liegt {
            Rect::from_min_size(ecke + vec2(0., t), vec2(SCHNITT, d))
        } else {
            Rect::from_min_size(ecke + vec2(t, 0.), vec2(d, SCHNITT))
        };
        mitten.push(t + d * 0.5);
        schicht(b, s, r, liegt);
        t += d;
    }
    for (kante, stift) in kanten(a) {
        let w = stift.mm(stil.massstab);
        let (p, q) = if liegt {
            (ecke + vec2(0., kante), ecke + vec2(SCHNITT, kante))
        } else {
            (ecke + vec2(kante, 0.), ecke + vec2(kante, SCHNITT))
        };
        b.bild.line(p, q, w, TINTE);
    }
    gesamtmass(b, a, ecke, liegt);
    seiten(&mut b.bild, a.art, ecke, ganz);
    // Bei breiten Wänden rückt die Liste nach rechts, mit Platz für die Seite.
    let x = ecke.x + if liegt { SCHNITT + 8. } else { ganz + 11. };
    let reihen = liste(b, a, pos2(x.max(o.x + 60.), ecke.y));
    bezug(b, ecke, &mitten, &reihen, liegt, x.max(o.x + 60.));
}

fn schicht(b: &mut Blatt, s: &Schicht, r: Rect, liegt: bool) {
    let stil = b.stil;
    let quer = if liegt { r.height() } else { r.width() };
    let ring = |r: Rect| vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    let laengs = if liegt { vec2(1., 0.) } else { vec2(0., 1.) };
    if quer < STRICH && s.stoff.is_some() {
        // Der Strich bleibt mittig in der Schicht.
        let (p, q) = if liegt { (r.left_center(), r.right_center()) } else { (r.center_top(), r.center_bottom()) };
        b.bild.line(p, q, Stift::Tragend.mm(stil.massstab), TINTE);
    } else {
        fuellen(&mut b.bild, &stil, &[ring(r)], s.stoff, laengs);
    }
    if let Some(stoff) = s.stoff {
        b.erklaeren(Gruppe::Schraffur, &format!("{stoff:?}").to_lowercase(), stoff.titel(), |d, stil| {
            let r = Rect::from_min_size(Pos2::ZERO, vec2(10., 5.));
            fuellen(d, stil, &[ring(r)], Some(stoff), vec2(1., 0.));
            let kante = if stoff.tragend() { Stift::Tragend } else { Stift::Schnitt };
            d.border(r, TINTE, kante.mm(stil.massstab));
        });
    }
}
/// Grenzen der Schichten. Am tragenden Bauteil steht der kräftige Stift.
fn kanten(a: &Aufbau) -> Vec<(f32, Stift)> {
    let traegt = |i: usize| a.schichten.get(i).and_then(|s| s.stoff).is_some_and(|s| s.tragend());
    let n = a.schichten.len();
    let mut t = 0f32;
    let mut out = Vec::new();
    for i in 0..=n {
        let stift = if traegt(i) || i > 0 && traegt(i - 1) {
            Stift::Tragend
        } else if i == 0 || i == n {
            Stift::Schnitt
        } else {
            Stift::Ansicht
        };
        out.push((t, stift));
        t += a.schichten.get(i).map_or(0., |s| s.mm as f32 / 10.);
    }
    out
}
fn gesamtmass(b: &mut Blatt, a: &Aufbau, ecke: Pos2, liegt: bool) {
    let stationen = [0., a.dicke() / 1000.];
    let key = format!("aufbau:{}", a.kuerzel);
    let (ort, r) = if liegt { (ecke - vec2(4., 0.), Pt::new(0., 1.)) } else { (ecke + vec2(0., SCHNITT + 5.), Pt::new(1., 0.)) };
    b.kette(&Kette::neu(ort, vek(r), &stationen, key), r, format!("{} Gesamtdicke", a.kuerzel), &[]);
}
/// Wo liegt welche Seite? Das entscheidet beim Einbau über die Reihenfolge.
fn seiten(d: &mut Drawing, art: Art, ecke: Pos2, ganz: f32) {
    let [a, e] = match art {
        Art::Aussenwand => ["außen", "innen"],
        Art::Dach => ["außen", "innen"],
        Art::Wandbekleidung | Art::Sockel => ["Wand", "Raum"],
        Art::Innenwand | Art::Glaswand => return,
        Art::Decke | Art::Boden | Art::Deckenbekleidung => ["oben", "unten"],
    };
    if liegend(art) {
        d.text(ecke.x + SCHNITT * 0.5, ecke.y - 1.8, a, ANGABE, TINTE, false, 0);
        d.text(ecke.x + SCHNITT * 0.5, ecke.y + ganz + 2.2, e, ANGABE, TINTE, false, 0);
    } else {
        d.text(ecke.x - 1., ecke.y + 3., a, ANGABE, TINTE, false, 1);
        d.text(ecke.x + ganz + 1., ecke.y + 3., e, ANGABE, TINTE, false, -1);
    }
}

/// Nummer, Schicht, Baustoff und Dicke. Liefert die Höhe jeder Reihe.
fn liste(b: &mut Blatt, a: &Aufbau, o: Pos2) -> Vec<f32> {
    let stil = b.stil;
    let fein = Stift::Fein.mm(stil.massstab);
    let mut y = o.y;
    let mut reihen = Vec::new();
    // Der Hohlraum einer Decke folgt aus der Unterkante im Deckenplan.
    let decke = a.art == Art::Deckenbekleidung;
    for (i, s) in a.schichten.iter().enumerate() {
        reihen.push(y + REIHE * 0.5);
        let name: Vec<char> = s.name.chars().collect();
        let texte = if name.len() > 22 { umbrechen(&s.name, ANGABE, false, 39.) } else { vec![s.name.clone()] };
        let stoff = match s.stoff {
            Some(x) => x.titel().to_owned(),
            None if s.hohl && decke => "Hohlraum nach Deckenplan".into(),
            None if s.hohl => "Hohlraum".into(),
            None => {
                b.offen(format!("{}: Der Baustoff der Schicht „{}“ ist nicht bekannt.", a.kuerzel, s.name));
                "offen".into()
            }
        };
        let mitte = y + REIHE * 0.5;
        b.bild.text(o.x, mitte, (i + 1).to_string(), ANGABE, TINTE, true, -1);
        for (k, t) in texte.iter().enumerate() {
            b.bild.text(o.x + 5., mitte + REIHE * 0.85 * k as f32, t.as_str(), ANGABE, TINTE, false, -1);
        }
        b.bild.text(o.x + 46., mitte, stoff, ANGABE, TINTE, false, -1);
        let mm = if s.hohl && decke { format!("ab {}", dicke(s.mm, &stil)) } else { dicke(s.mm, &stil) };
        b.bild.text(o.x + LISTE, mitte, mm, ANGABE, TINTE, false, 1);
        y += REIHE * texte.len().max(zeilen(s)) as f32;
        b.bild.line(pos2(o.x, y), pos2(o.x + LISTE, y), fein, GRAU);
    }
    let hohl = decke && a.schichten.iter().any(|s| s.hohl);
    let t = if hohl { "Gesamtdicke mindestens" } else { "Gesamtdicke" };
    b.bild.text(o.x + 5., y + REIHE * 0.5, t, ANGABE, TINTE, true, -1);
    b.bild.text(o.x + LISTE, y + REIHE * 0.5, format!("{} mm", dicke(a.dicke(), &stil)), ANGABE, TINTE, true, 1);
    reihen
}
/// Nummern an den Schichten. Liegende Bauteile führen eine Linie zur Reihe der
/// Liste, bei Wänden stehen die Nummern unter dem Schnitt.
fn bezug(b: &mut Blatt, ecke: Pos2, mitten: &[f32], reihen: &[f32], liegt: bool, liste: f32) {
    let fein = Stift::Mass.mm(b.stil.massstab);
    if liegt {
        for (t, y) in mitten.iter().zip(reihen) {
            let p = ecke + vec2(SCHNITT - 2., *t);
            b.bild.circle(p, 0.35, TINTE, 0.);
            b.bild.line(p, pos2(ecke.x + SCHNITT + 1., p.y), fein, TINTE);
            b.bild.line(pos2(ecke.x + SCHNITT + 1., p.y), pos2(liste - 1.2, *y), fein, TINTE);
        }
        return;
    }
    let orte = spreizen(mitten, 3.6);
    for (i, (t, x)) in mitten.iter().zip(orte).enumerate() {
        let p = ecke + vec2(*t, 2.);
        b.bild.circle(p, 0.35, TINTE, 0.);
        b.bild.line(p, pos2(p.x, ecke.y - 0.6), fein, TINTE);
        b.bild.line(pos2(p.x, ecke.y - 0.6), pos2(ecke.x + x, ecke.y - 1.6), fein, TINTE);
        b.bild.text(ecke.x + x, ecke.y - 3., (i + 1).to_string(), ANGABE, TINTE, true, 0);
    }
}

/// Bauteile ohne festgelegten Aufbau. Sie stehen auf dem ersten Teil.
fn fehlende(b: &mut Blatt, v: &Verzeichnis) {
    let book = b.v.book;
    let n = book.house.as_ref().map_or(1, |h| h.levels.len());
    let mut waende = 0;
    for ix in 0..n {
        let plan = book.house.as_ref().map_or(b.v.doc, |h| h.doc(b.v.doc, ix));
        waende += plan.items.iter().filter(|w| w.kind == crate::kern::Kind::Wall && v.zu(&Bauteil::Wand(w.id)).is_none()).count();
    }
    if waende > 0 {
        b.offen(format!("{waende} {} ohne Aufbau.", if waende == 1 { "Wand" } else { "Wände" }));
    }
    for d in crate::baukoerper::dach::daecher(book) {
        if v.zu(&Bauteil::Dach(d.id.clone())).is_none() {
            b.offen(format!("Dachaufbau offen: {}.", d.name));
        }
    }
}
