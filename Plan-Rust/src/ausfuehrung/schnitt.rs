//! PLN-14 · Ausführungsschnitt 1:50. Die Werte stehen in [`super::schnittdaten`],
//! geschnittene Flächen liefert der Gebäudeschnitt. Gezeichnet wird mit den
//! gemeinsamen Funktionen aus PLN-13.
use super::feder::{enthaelt, vereint, vieleck, Feder, Linie};
use super::hoehe::{self, an_linie, Angabe, Stand};
use super::mass::{self, KETTENABSTAND};
use super::oeffnung;
use super::rohbau::schichtstoff;
use super::schnittdaten::{hoehe_an, Schnittdaten, Treppenschnitt};
use super::schraffur::Baustoff;
use super::stift::{Stift, Strichart, ANGABE, RAUMNAME, TINTE};
use super::Stil;
use crate::ausbau::geometrie::{abziehen, Flaeche};
use crate::detail::Book;
use crate::kern::{Doc, Kind};
use crate::planblatt::width;
use crate::planbuch::blattangaben::{Bereich, Ziel};
use crate::planbuch::blattarten::{Angebot, Blattart, Vorlage, Zeichnung};
use crate::querschnitt::Axis;
use crate::schnitt::berechne;
use crate::schnittbild::ausfuehrung::{schichten, treppen_dahinter, Art, Schicht};
use crate::text::anordnung::Spielraum;
use crate::treppe::form::Bauart;
use eframe::egui::{pos2, vec2, Rect, Vec2};
use std::collections::BTreeMap;

pub(crate) const NAME: &str = "ausfuehrungsschnitt";
/// Schnittlinie A–A des Projekts.
const HAUPT: &str = "haupt";
const LINIE: &str = "linie:";
/// Gegenstand der Blattart zu einer benannten Linie, ohne Namen zu A–A.
pub(crate) fn gegenstand(linie: Option<&str>) -> String {
    linie.map_or_else(|| HAUPT.into(), |l| format!("{LINIE}{l}"))
}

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
    ausfuehrung: true,
};

fn angebot(_: &Doc, b: &Book) -> Vec<Angebot> {
    if b.house.is_none() {
        return Vec::new();
    }
    let haupt = b.section.filter(|a| a.valid()).map(|_| HAUPT.to_owned());
    let weitere = b.section_lines.iter().filter(|l| l.1.valid()).map(|l| format!("{LINIE}{}", l.0));
    haupt.into_iter().chain(weitere).map(|objekt| Angebot { objekt, massstab: 50, im_satz: true }).collect()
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
    let angaben = f.angaben(&daten.aufbauten, Bereich::Schnitt(linie.a, linie.b));
    Ok(Zeichnung { bild: f.d, verweise: f.verweise, offen: daten.offen, angaben })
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
    f.achsen(book, entlang);
    let r = Rect::from_min_max(pos2(r.left().min(0.), r.top()), pos2(r.right().max(stil.mm(s.laenge)), r.bottom()));
    raeume(&mut f, &s);
    oeffnungen(&mut f, &s);
    treppen(&mut f, &s);
    daecher(&mut f, &s);
    gruendung(&mut f, &s);
    tragteile(&mut f, &s);
    hoehenketten(&mut f, &s, r);
    laengsketten(&mut f, &s, r);
    details(&mut f, doc, book, &s);
    pruefstellen(&mut f, &s);
    f.fusszeilen(&hinweise(&s));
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
    let mut linie = |zuege: &crate::gelaende::erdarbeit::hanghaus::formen::koordination::Zuege, art: Linie| {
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
                    f.linienzug(&zug, art, Stift::Schnitt);
                    zug.clear();
                } else {
                    zug.push(p);
                }
            }
            f.linienzug(&zug, art, Stift::Schnitt);
        }
    };
    linie(&g.bestand, Linie::Bestand);
    if let Some(p) = &g.planung {
        linie(p, Linie::Planung);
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
/// Zeile im Raumstempel eines Schnitts.
#[derive(Clone)]
struct Stempelzeile {
    text: String,
    groesse: f32,
    fett: bool,
    /// Maß hinter dem Text, in Millimetern.
    mass: Option<i64>,
}
impl Stempelzeile {
    fn breite(&self, stil: &Stil) -> f32 {
        let zahl = self.mass.map_or(0., |n| 0.8 + mass::breite(&mass::schreiben(n, stil), ANGABE));
        width(&self.text, self.groesse, self.fett) + zahl
    }
}
/// Raumname, Nummer und lichte Höhen in der Raummitte. Sie bilden einen
/// Stempel, damit sich keine fremde Angabe dazwischenschiebt. Er bleibt im
/// Raum. Im schmalen Raum steht er kleiner oder lotrecht, zuletzt ohne die
/// lichten Höhen.
fn raumname(f: &mut Feder, s: &Schnittdaten, i: usize) {
    let r = &s.raeume[i];
    let g = &s.geschosse[r.geschoss];
    let stil = f.stil;
    let raum = Rect::from_two_pos(f.at([r.x[0], r.okff]), f.at([r.x[1], r.ukfd]));
    let mitte = r.decke.map_or((r.x[0] + r.x[1]) * 0.5, |d| (d[0] + d[1]) * 0.5);
    let p = f.at([mitte, r.okff + (r.ukfd - r.okff) * 0.55]);
    let namen: Vec<Stempelzeile> = [&r.name, &r.nummer]
        .into_iter()
        .filter(|t| !t.is_empty())
        .enumerate()
        .map(|(i, t)| Stempelzeile { text: t.clone(), groesse: if i == 0 { RAUMNAME } else { ANGABE }, fett: i == 0, mass: None })
        .collect();
    let mut hoehen = Vec::new();
    if r.decke.is_some() {
        let lh = Angabe::LichteHoehe.kuerzel(stil.sprachraum);
        for (text, z) in [(lh.to_owned(), r.licht()), (format!("{lh} roh"), g.licht_roh())] {
            hoehen.push(Stempelzeile { text, groesse: ANGABE, fett: false, mass: Some(mass::mm(z)) });
        }
    }
    let klein = |z: &[Stempelzeile]| z.iter().map(|z| Stempelzeile { groesse: ANGABE, ..z.clone() }).collect::<Vec<_>>();
    let alles = [&namen[..], &hoehen[..]].concat();
    let kurz = [&namen[..namen.len().min(1)], &hoehen[..]].concat();
    let wahl = [
        (alles.clone(), false),
        (klein(&alles), false),
        (alles.clone(), true),
        (klein(&alles), true),
        (klein(&kurz), true),
        (klein(&namen), false),
        (klein(&namen), true),
        (klein(&namen[..namen.len().min(1)]), true),
    ];
    let schritt = |a: &Stempelzeile| if a.groesse > ANGABE { 4.6 } else { 3.9 };
    let hoch = |z: &[Stempelzeile]| z.iter().take(z.len().saturating_sub(1)).map(schritt).sum::<f32>();
    let passt = |(z, dreht): &(Vec<Stempelzeile>, bool)| {
        let lang = z.iter().map(|z| z.breite(&stil)).fold(0., f32::max);
        let feld = if *dreht { vec2(hoch(z) + 3.5, lang) } else { vec2(lang, hoch(z) + 3.5) };
        !z.is_empty() && feld.x + 1.6 <= raum.width() && feld.y + 1.6 <= raum.height()
    };
    let Some((zeilen, dreht)) = wahl.into_iter().find(passt) else { return };
    if zeilen.iter().any(|z| z.mass.is_some()) {
        f.kuerzel.insert(Angabe::LichteHoehe);
    }
    let (winkel, unten) = if dreht { (-std::f32::consts::FRAC_PI_2, vec2(1., 0.)) } else { (0., vec2(0., 1.)) };
    let (von, benannt) = (f.d.marks.len(), f.d.namen.len());
    let start = if dreht { -hoch(&zeilen) * 0.5 } else { -4. };
    let mut ort = p + unten * start;
    for z in &zeilen {
        match z.mass {
            Some(n) => {
                mass::angabe(&mut f.d, &stil, ort, &z.text, n, winkel, "", p);
            }
            None => super::stift::schrift(&mut f.d, ort, z.text.as_str(), z.groesse, z.fett, winkel),
        }
        ort += unten * schritt(z);
    }
    f.d.namen.truncate(benannt);
    mass::benannt(&mut f.d, von, format!("raum:{}:{i}", r.geschoss), p);
    f.d.spielraum(Spielraum::Raum(raum.shrink(0.8)));
}
/// Beschriftung der Räume und Kürzel der Aufbauten.
fn raeume(f: &mut Feder, s: &Schnittdaten) {
    for (i, r) in s.raeume.iter().enumerate() {
        raumname(f, s, i);
        let g = &s.geschosse[r.geschoss];
        let breit = f.stil.mm(r.x[1] - r.x[0]);
        let m = r.decke.map_or((r.x[0] + r.x[1]) * 0.5, |d| (d[0] + d[1]) * 0.5);
        let key = |t: &str| format!("raum:{}:{i}:{t}", r.geschoss);
        // Aufbauten stehen an ihrem Bauteil.
        if breit > 10. {
            if let Some(k) = &r.boden {
                let [von, bis] = r.fussboden.unwrap_or(r.x);
                // Bei gleicher Länge stehen Boden und Decke untereinander.
                let mitte = if (von..=bis).contains(&m) { m } else { (von + bis) * 0.5 };
                let p = f.at([mitte, r.okff]);
                f.text(p + vec2(0., -2.6), k, ANGABE, false, 0., &key("boden"), p);
                let lang = f.stil.mm((mitte - von).min(bis - mitte) * 2.);
                f.d.gleiten(vec2(1., 0.), lang, width(k, ANGABE, false));
            }
            let oben: Vec<&str> = [&r.bekleidung, &r.rohdecke].into_iter().flatten().map(String::as_str).collect();
            if r.decke.is_some() && !oben.is_empty() {
                let p = f.at([m, r.ukfd]);
                let text = oben.join(" · ");
                f.text(p + vec2(0., 2.8), &text, ANGABE, false, 0., &key("decke"), p);
                f.d.gleiten(vec2(1., 0.), breit, width(&text, ANGABE, false));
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
    let mut schon: Vec<(usize, &str, f32)> = Vec::new();
    for w in s.waende.iter().filter(|w| !w.laengs) {
        let Some(k) = &w.kuerzel else { continue };
        let g = &s.geschosse[w.geschoss];
        let p = f.at([w.x[1], g.okff + 0.42]) + vec2(2.4, 0.);
        // Zwei Wandstücke übereinander tragen ein Kürzel.
        if schon.iter().any(|(ix, t, x)| *ix == w.geschoss && t == k && (x - p.x).abs() < 6.) {
            continue;
        }
        schon.push((w.geschoss, k, p.x));
        f.text(p, k, ANGABE, false, -std::f32::consts::FRAC_PI_2, &format!("wand:{}:{}", w.geschoss, w.wand), p);
        // Das Kürzel bleibt an seiner Wand und rückt höchstens an ihr entlang.
        let an_der_wand = Rect::from_two_pos(f.at([w.x[1], g.okff]) + vec2(0.7, -0.8), f.at([w.x[1], g.ukd]) + vec2(4.1, 0.8));
        f.d.spielraum(Spielraum::Raum(an_der_wand));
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
        let am_rand = [true, false].iter().any(|&l| aussen(s, o.geschoss, l).is_some_and(|q| q.o.id == o.o.id));
        // Neben der eigenen Kette rückt die Nummer weiter ab.
        let ab = if o.aussen || !am_rand { 13. } else { 7. };
        f.text(m + vec2(seite * ab, 0.), &o.o.nummer, ANGABE, true, 0., &key("nummer"), m);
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
        }
        // Die Ketten am Rand nennen nur die äußersten Wände. Alle übrigen
        // Öffnungen haben ihre eigene Kette im Raum.
        if !am_rand {
            let x = m.x + seite * if o.aussen { 28. } else { 6. };
            f.hoehenkette(x, &[g.okff, o.unten, o.oben, g.ukd], 0., &key("kette"));
            f.misst(&key("kette"), [(o.unten, o.o.id), (o.oben, o.o.id)]);
        }
    }
}

fn treppen(f: &mut Feder, s: &Schnittdaten) {
    for (i, t) in s.treppen.iter().enumerate() {
        let key = |k: &str| format!("treppe:{i}:{k}");
        if let Some((a, b)) = lauf(t) {
            let (a, b) = (f.at(a), f.at(b));
            let text = format!(
                "{} Stg {} / {}",
                t.steigungen,
                mass::klartext(mass::mm(t.steigung), &f.stil),
                mass::klartext(mass::mm(t.auftritt), &f.stil)
            );
            let von = f.d.marks.len();
            an_linie(&mut f.d, a, b, t.name.as_str(), 10.1);
            an_linie(&mut f.d, a, b, text, 6.5);
            let mitte = a + (b - a) * 0.5;
            mass::benannt(&mut f.d, von, key("text"), mitte);
            let von = f.d.marks.len();
            let platte = mass::klartext(mass::mm(t.bauart.laufplatte()), &f.stil);
            an_linie(&mut f.d, a, b, format!("Laufplatte {platte}"), -9.5);
            mass::benannt(&mut f.d, von, key("platte"), mitte);
        }
        for (n, p) in t.podeste().enumerate() {
            // Auf dem Podest beginnt die Kote links, damit sie nicht in die Wand
            // läuft.
            let text = format!("{} Podest", hoehe::text(p.oben, &f.stil));
            let passt = f.stil.mm(p.x[1] - p.x[0]) > width(&text, ANGABE, false) + 7.;
            let mitte = f.at([(p.x[0] + p.x[1]) * 0.5, p.oben]);
            let m = if passt { f.at([p.x[0], p.oben]) + vec2(2.5, 0.) } else { mitte };
            f.kote(m, p.oben, Stand::Fertig, None, "Podest", true, true, &key(&format!("podest:{n}")));
        }
        if let Some(d) = t.durchgang {
            let p = f.at([d.x, (d.von + d.bis) * 0.5]);
            f.hoehenkette(p.x, &[d.von, d.bis], 0., &key("durchgang"));
            f.text(p + vec2(2.4, 0.), "Durchgang", ANGABE, false, -std::f32::consts::FRAC_PI_2, &key("durchgang:text"), p);
            f.d.gleiten(vec2(0., 1.), f.stil.mm(d.bis - d.von), width("Durchgang", ANGABE, false));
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
        // Auf einem kurzen Dachstück liefe der Text in die Wand daneben. Dann
        // steht er waagrecht darüber und beginnt an der freien Seite.
        if width(&text, ANGABE, false) + 2. > (b - a).length() {
            let (l, r) = if a.x < b.x { (a, b) } else { (b, a) };
            let rechts = (l.x + r.x) * 0.5 > f.at([s.laenge * 0.5, 0.]).x;
            let (x, seite) = if rechts { (l.x, -1) } else { (r.x, 1) };
            let mut y = l.y.min(r.y) - 11.;
            for zeile in text.split(" · ").collect::<Vec<_>>().into_iter().rev() {
                f.d.text(x, y, zeile, ANGABE, TINTE, false, seite);
                y -= 3.6;
            }
        } else {
            an_linie(&mut f.d, a, b, text, 3.);
        }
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
        if quer_geschnitten(t) {
            f.laengskette(l.y + 5., &t.x, 4., &format!("fundament:{i}:breite"));
            f.misst(&format!("fundament:{i}:breite"), t.x.map(|x| (x, fundamentteil(i))));
        }
        f.hoehenkette(r.x + 5., &[t.uk, t.ok], -4., &format!("fundament:{i}:tiefe"));
        f.misst(&format!("fundament:{i}:tiefe"), [t.uk, t.ok].map(|z| (z, fundamentteil(i))));
        if gezeigt.iter().all(|z| (z - t.uk).abs() > 0.0005) {
            gezeigt.push(t.uk);
            let p = pos2(r.x + 11., r.y);
            f.kote(p, t.uk, Stand::Roh, Some(Angabe::FundamentUnten), "", false, true, &format!("fundament:{i}:sohle"));
        }
    }
}

fn tragteile(f: &mut Feder, s: &Schnittdaten) {
    for (i, t) in s.tragteile.iter().enumerate() {
        let m = f.at([(t.x[0] + t.x[1]) * 0.5, t.uk]);
        let key = |k: &str| format!("tragwerk:{}:{k}", t.kennung);
        f.text(m + vec2(0., 7.), &format!("{} {}", t.kennung, t.querschnitt), ANGABE, false, 0., &key("name"), m);
        if t.traeger {
            f.kote(m, t.uk, Stand::Roh, Some(Angabe::UnterzugUnten), "", false, true, &key("uk"));
            let g = &s.geschosse[t.geschoss.min(s.geschosse.len() - 1)];
            let x = f.at([t.x[0], 0.]).x - 5.;
            f.hoehenkette(x, &[g.okff, t.uk, g.ukd], 0., &key("kette"));
            f.misst(&key("kette"), [(t.uk, tragwerksteil(i))]);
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

fn hoehenketten(f: &mut Feder, s: &Schnittdaten, r: Rect) {
    let geschosse: Vec<_> = s.geschosse.iter().filter(|g| g.getroffen).collect();
    let (Some(unten), Some(oben)) = (geschosse.first(), geschosse.last()) else { return };
    // Jede Seite nennt zuerst die Öffnungen ihrer Außenwand.
    for links in [true, false] {
        let (x, bis, key) = if links { (r.left() - 9., 8., "hoehen:links") } else { (r.right() + 9., -8., "hoehen:rechts") };
        let mut z = Vec::new();
        for g in &geschosse {
            z.extend([g.okrd, g.ukd, g.okrd_darueber()]);
            if let Some(o) = aussen(s, g.ix, links) {
                z.extend([o.unten, o.oben]);
                f.misst(key, [(o.unten, o.o.id), (o.oben, o.o.id)]);
            }
        }
        f.hoehenkette(x, &z, bis, key);
    }
    // Links der Rohbau mit Gründung und das ganze Haus.
    let mut roh: Vec<f64> = s.fundamente.iter().filter(|t| (t.ok - unten.uk_platte).abs() < 0.0005).map(|t| t.uk).collect();
    roh.push(unten.uk_platte);
    roh.extend(geschosse.iter().flat_map(|g| [g.okrd, g.ukd, g.okrd_darueber()]));
    let x = r.left() - 9. - KETTENABSTAND;
    f.hoehenkette(x, &roh, 5., "hoehen:rohbau");
    f.misst("hoehen:rohbau", geschosse.iter().flat_map(|g| [g.okrd, g.ukd].map(|z| (z, geschossteil(g.ix)))));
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
    f.misst("hoehen:fertig", geschosse.iter().map(|g| (g.okff, geschossteil(g.ix))));
    let mut ganz: Vec<f64> = geschosse.iter().map(|g| g.okff).collect();
    ganz.push(oben.okff + oben.hoehe);
    f.hoehenkette(xr + KETTENABSTAND, &ganz, -5., "hoehen:geschoss");

    // Koten links außen: fertig über der Linie, roh darunter.
    let mut spalten = super::feder::Kotenspalten::default();
    let mut kote = |f: &mut Feder, z: f64, stand, angabe, name: &str, von_oben: bool, key: String| {
        let y = f.at([0., z]).y;
        let versatz = spalten.versatz(y, von_oben);
        let p = pos2(x - 16. - versatz, y);
        let w = f.breite(Stift::Mass);
        // In der zweiten Spalte liefe die Linie durch den Text der ersten.
        let bis = if versatz > 0. { p.x + 3. } else { x - 2. };
        f.d.line(p + vec2(-3., 0.), pos2(bis, p.y), w, super::stift::GRAU);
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

/// Waagerechte Kette mit allen Geschossen, für die sie gilt.
struct Laengszeile {
    x: Vec<f64>,
    /// Art der Kette und Geschoss.
    gilt: Vec<(&'static str, String)>,
    schluessel: String,
    teile: Vec<(f64, u32)>,
}
impl Laengszeile {
    /// Etwa `Rohbau EG, OG`.
    fn name(&self) -> String {
        let mut out = String::new();
        for (i, (art, geschoss)) in self.gilt.iter().enumerate() {
            match i.checked_sub(1).map(|v| self.gilt[v].0) {
                Some(vor) if vor == *art => out.push_str(&format!(", {geschoss}")),
                Some(_) => out.push_str(&format!(" · {art} {geschoss}")),
                None => out.push_str(&format!("{art} {geschoss}")),
            }
        }
        out
    }
}

fn laengsketten(f: &mut Feder, s: &Schnittdaten, r: Rect) {
    let mut zeilen: Vec<Laengszeile> = Vec::new();
    for roh in [true, false] {
        for g in s.geschosse.iter().filter(|g| g.getroffen) {
            let mut teile: Vec<(f64, u32)> = Vec::new();
            for w in s.waende.iter().filter(|w| w.geschoss == g.ix && !w.laengs) {
                let kanten = if roh { w.kern } else { Some(w.x) };
                teile.extend(kanten.into_iter().flatten().map(|x| (x, w.wand)));
            }
            let x = mass::ordnen(teile.iter().map(|t| t.0).collect());
            if x.len() < 2 {
                continue;
            }
            let gilt = (if roh { "Rohbau" } else { "mit Putz und Dämmung" }, g.name.clone());
            // Gleiche Ketten stehen einmal da und nennen jedes Geschoss.
            let gleich = |z: &Laengszeile| z.x.len() == x.len() && z.x.iter().zip(&x).all(|(a, b)| (a - b).abs() < 0.0005);
            if let Some(i) = zeilen.iter().position(gleich) {
                zeilen[i].gilt.push(gilt);
                zeilen[i].teile.extend(teile);
            } else {
                let schluessel = format!("laengs:{}:{}", g.ix, if roh { "roh" } else { "fertig" });
                zeilen.push(Laengszeile { x, gilt: vec![gilt], schluessel, teile });
            }
        }
    }
    let mut y = f.d.bounds().bottom().max(r.bottom()) + 10.;
    for z in zeilen {
        f.laengskette(y, &z.x, 5., &z.schluessel);
        let links = f.at([z.x[0], 0.]).x - 3.;
        f.d.text(links, y, z.name(), ANGABE, super::stift::TINTE, false, 1);
        f.misst(&z.schluessel, z.teile);
        y += KETTENABSTAND;
    }
}

// Decken, Fundamente und Unterzüge haben keine Nummer aus der Zeichnung. Ihre
// Kennungen liegen am oberen Ende des Zahlenbereichs und verlassen das Blatt
// nicht.
pub(super) fn geschossteil(ix: usize) -> u32 {
    u32::MAX - ix as u32
}
fn fundamentteil(i: usize) -> u32 {
    u32::MAX - 1000 - i as u32
}
fn tragwerksteil(i: usize) -> u32 {
    u32::MAX - 100_000 - i as u32
}
/// Ein längs geschnittener Streifen hat seine Länge im Fundamentplan.
fn quer_geschnitten(t: &super::schnittdaten::Fundament) -> bool {
    t.x[1] - t.x[0] < 2.5
}

/// Kanten, die auf dem Blatt ein Maß brauchen. Sie kommen aus den Schnittdaten
/// und nicht aus den gezeichneten Ketten.
fn pruefstellen(f: &mut Feder, s: &Schnittdaten) {
    for g in s.geschosse.iter().filter(|g| g.getroffen) {
        for (was, z) in [("OK Rohdecke", g.okrd), ("OK Fertigfußboden", g.okff), ("UK Rohdecke darüber", g.ukd)] {
            f.soll(format!("{}: {was}", g.name), true, [0., z], geschossteil(g.ix), None);
        }
    }
    for w in s.waende.iter().filter(|w| !w.laengs) {
        let g = &s.geschosse[w.geschoss];
        for x in w.kern.into_iter().flatten() {
            let name = w.kuerzel.as_deref().unwrap_or("ohne Aufbau");
            let ziel = Some(Ziel::Bauteil { ebene: w.geschoss, id: w.wand });
            f.soll(format!("{}: Rohbaukante der Wand {name}", g.name), false, [x, g.okff], w.wand, ziel);
        }
        for o in s.oeffnungen.iter().filter(|o| o.geschoss == w.geschoss && o.o.wand == w.wand) {
            for (was, z) in [("Unterkante", o.unten), ("Oberkante", o.oben)] {
                let ziel = Some(Ziel::Bauteil { ebene: o.geschoss, id: o.o.id });
                f.soll(format!("{}: {was} der Öffnung", o.o.nummer), true, [o.x[0], z], o.o.id, ziel);
            }
        }
    }
    for (i, t) in s.fundamente.iter().enumerate() {
        for (was, z) in [("Sohle", t.uk), ("Oberkante", t.ok)] {
            f.soll(format!("{}: {was}", t.name), true, [t.x[0], z], fundamentteil(i), None);
        }
        if quer_geschnitten(t) {
            for x in t.x {
                f.soll(format!("{}: seitliche Kante", t.name), false, [x, t.uk], fundamentteil(i), None);
            }
        }
    }
    for (i, t) in s.tragteile.iter().enumerate().filter(|t| t.1.traeger) {
        f.soll(format!("{}: Unterkante", t.kennung), true, [t.x[0], t.uk], tragwerksteil(i), None);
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

fn hinweise(s: &Schnittdaten) -> Vec<String> {
    let liegt_auf = s.daecher.iter().any(|d| d.kniestockhoehe().is_some_and(|k| k.abs() <= 0.0005));
    liegt_auf.then(|| "Kein Kniestock: Der Dachaufbau liegt auf der Dachplatte.".to_owned()).into_iter().collect()
}
