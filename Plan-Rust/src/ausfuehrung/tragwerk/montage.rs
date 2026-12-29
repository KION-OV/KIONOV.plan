//! Montagepläne für Holz und Stahl mit Stückliste und Montagefolge.
//!
//! Ein Blatt zeigt ein Geschoss oder das Dach im Grundriss. Jedes Bauteil trägt
//! seine Positionsnummer. Die Folge ergibt sich aus den Auflagern und ist ein
//! Vorschlag. Eine lange Stückliste steht auf eigenen Blättern.
use super::fachstand::{lesen, Lesung};
use super::stahl::{kg, OFFEN};
use super::stueck::{balkenlagen, folge, positionen, stuecke, Art, Bereich, Position, Werkstoff};
use super::tabelle::{tabelle, text, vermerk, zahl};
use super::{werkplan, ZEILEN};
use crate::{
    ausfuehrung::{
        mass::{benannt, klartext, mm, ordnen, Kette, KETTENABSTAND},
        schraffur::{fuellen, Baustoff},
        stift::{schrift, strecke, umriss, Strichart, Stift, ANGABE, GRAU, TINTE},
        Stil,
    },
    ausgabe::Meta,
    detail::Book,
    kern::{Doc, Kind, Pt},
    planblatt::{width, Drawing},
    planbuch::blattarten::{Angebot, Blattart, Vorlage, Zeichnung},
};
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use std::collections::BTreeSet;

pub(crate) const HOLZPLAN: &str = "montageplan_holz";
pub(crate) const STAHLPLAN: &str = "montageplan_stahl";
pub(crate) static HOLZ: Blattart = Blattart {
    name: HOLZPLAN,
    kuerzel: "MH",
    massstaebe: &[20, 50, 100, 200],
    titel: |m, b, o| titel(m, b, o, Werkstoff::Holz),
    angebot: |d, b| angebot(d, b, Werkstoff::Holz),
    zeichnen: |v| zeichnen(v, Werkstoff::Holz),
};
pub(crate) static STAHL: Blattart = Blattart {
    name: STAHLPLAN,
    kuerzel: "MS",
    massstaebe: &[20, 50, 100, 200],
    titel: |m, b, o| titel(m, b, o, Werkstoff::Stahl),
    angebot: |d, b| angebot(d, b, Werkstoff::Stahl),
    zeichnen: |v| zeichnen(v, Werkstoff::Stahl),
};
/// Stückliste mit mehr Positionen, als neben dem Plan Platz haben.
pub(crate) static LISTE: Blattart = Blattart {
    name: "montageliste",
    kuerzel: "ML",
    massstaebe: &[1],
    titel: listentitel,
    angebot: listenangebot,
    zeichnen: listenblatt,
};
/// Objekt des Blatts mit den Teilen der Holzwerkplanung.
pub(super) const WERK: &str = "werk";
/// Positionen je Listenblatt.
const JE_BLATT: usize = 36;

fn bereich(objekt: &str) -> Option<Bereich> {
    if objekt == "dach" {
        return Some(Bereich::Dach);
    }
    objekt.strip_prefix('e')?.parse().ok().map(Bereich::Geschoss)
}
fn ort(m: &Meta, b: &Book, bereich: Option<Bereich>) -> String {
    match bereich {
        Some(Bereich::Geschoss(ix)) => b.level_label(ix, m.lang, false),
        Some(Bereich::Dach) => m.t("Dach", "Tetto", "Roof", "Toiture").into(),
        None => m.t("Werkplanung", "Progetto di officina", "Shop design", "Plans d’atelier").into(),
    }
}
fn titel(m: &Meta, b: &Book, objekt: &str, w: Werkstoff) -> String {
    let art = match w {
        Werkstoff::Holz => m.t("Montageplan Holzbau", "Piano di montaggio legno", "Timber assembly plan", "Plan de montage bois"),
        Werkstoff::Stahl => m.t("Montageplan Stahlbau", "Piano di montaggio acciaio", "Steel assembly plan", "Plan de montage acier"),
    };
    format!("{art} · {}", ort(m, b, bereich(objekt)))
}
/// Bereiche mit Bauteilen aus diesem Werkstoff.
fn bereiche(b: &Book, l: &Lesung, w: Werkstoff) -> Vec<(String, Bereich, Vec<Position>)> {
    let ebenen = b.house.as_ref().map_or(1, |h| h.levels.len());
    let alle = (0..ebenen).map(|i| (format!("e{i}"), Bereich::Geschoss(i))).chain([("dach".to_owned(), Bereich::Dach)]);
    alle.map(|(o, x)| (o, x, positionen(stuecke(b, l, w, x), w, x))).filter(|(.., p)| !p.is_empty()).collect()
}
fn angebot(doc: &Doc, b: &Book, w: Werkstoff) -> Vec<Angebot> {
    let l = lesen(doc, b);
    let mut out: Vec<Angebot> = bereiche(b, &l, w)
        .into_iter()
        .map(|(objekt, _, p)| {
            let orte = || p.iter().flat_map(|p| &p.stuecke).flat_map(|s| s.achse);
            let weite = |f: &dyn Fn(Pt) -> f64| {
                let (lo, hi) = orte().map(f).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
                hi - lo
            };
            let massstab = if weite(&|p| p.x).max(weite(&|p| p.y)) > 20. { 100 } else { 50 };
            Angebot { objekt, massstab, im_satz: true }
        })
        .collect();
    if w == Werkstoff::Holz && l.auszug.as_ref().is_some_and(werkplan::vorhanden) {
        out.push(Angebot { objekt: WERK.into(), massstab: 50, im_satz: true });
    }
    out
}

struct Papier {
    null: Pt,
    stil: Stil,
}
impl Papier {
    fn at(&self, p: Pt) -> Pos2 {
        pos2(self.stil.mm(p.x - self.null.x), -self.stil.mm(p.y - self.null.y))
    }
}

fn zeichnen(v: &Vorlage<'_>, w: Werkstoff) -> Result<Zeichnung, String> {
    let l = lesen(v.doc, v.book);
    if v.objekt == WERK {
        return werkplan::zeichnen(v, &l);
    }
    let bereich = bereich(v.objekt).ok_or("Dieser Montageplan ist nicht bekannt.")?;
    let p = positionen(stuecke(v.book, &l, w, bereich), w, bereich);
    if p.is_empty() {
        return Err("Hier gibt es keine Bauteile aus diesem Werkstoff mehr.".into());
    }
    let stil = Stil::aus(v);
    let mut z = Zeichnung::default();
    let d = &mut z.bild;
    let stelle = Papier { null: p[0].erstes().achse[0], stil };
    waende(d, v, bereich, &stelle);
    bauteile(d, &stelle, &p);
    let kasten = {
        let mut r = Rect::NOTHING;
        for s in p.iter().flat_map(|p| &p.stuecke) {
            s.achse.iter().chain(&s.kontur).for_each(|q| r.extend_with(stelle.at(*q)));
        }
        r
    };
    achsmasse(d, &stelle, &p, kasten);
    if let Bereich::Geschoss(ix) = bereich {
        balkenmasse(d, &stelle, v.book, ix, kasten);
    }

    let mut ort = pos2(d.bounds().right() + 14., d.bounds().top());
    if let Some(grund) = tragwerk_veraltet(&l) {
        ort.y = vermerk(d, ort, BREITE, "Anschlüsse und Werkplanung fehlen", &[grund]).bottom() + 8.;
    }
    if p.len() <= ZEILEN {
        ort.y = stueckliste(d, &stil, ort, &p, 0..p.len(), w).bottom() + 8.;
    } else {
        let satz = format!("Die Stückliste hat {} Positionen und steht auf den Blättern der Montageliste.", p.len());
        ort.y = vermerk(d, ort, BREITE, "Stückliste", &[satz]).bottom() + 8.;
    }
    let schritte: Vec<(Vec<String>, bool)> = folge(&p)
        .into_iter()
        .enumerate()
        .map(|(i, (art, nr))| (vec![(i + 1).to_string(), art.titel().to_owned(), nr.join(", ")], false))
        .collect();
    let spalten = [zahl("Schritt", 16.), text("Bauteile", 52.), text("Positionen", BREITE - 68.)];
    tabelle(d, ort, "Montagefolge, Vorschlag nach Auflagern", &spalten, &schritte);
    z.offen = offene(&p, w);
    Ok(z)
}
fn tragwerk_veraltet(l: &Lesung) -> Option<String> {
    let grund = l.auszug.as_ref().and_then(|a| a.veraltet.clone());
    grund.or_else(|| l.fehler.as_ref().map(|e| format!("Der Tragwerksstand ließ sich nicht lesen. {e}")))
}

/// Wände des Geschosses als Bezug, beim Dach die des obersten Geschosses.
fn waende(d: &mut Drawing, v: &Vorlage<'_>, bereich: Bereich, stelle: &Papier) {
    let ebenen = v.book.house.as_ref().map_or(1, |h| h.levels.len());
    let ix = match bereich {
        Bereich::Geschoss(ix) => ix.min(ebenen.saturating_sub(1)),
        Bereich::Dach => ebenen.saturating_sub(1),
    };
    let plan = v.book.house.as_ref().map(|h| h.doc(v.doc, ix));
    let plan = plan.as_ref().map_or(v.doc, |p| p);
    let fein = Stift::Fein.mm(stelle.stil.massstab);
    for w in plan.items.iter().filter(|w| w.kind == Kind::Wall) {
        let l = w.a.dist(w.b);
        if l < 1e-6 {
            continue;
        }
        let u = (w.b - w.a) * (1. / l);
        let q = Pt::new(-u.y, u.x) * (w.thick * 0.5);
        let ring = [w.a - q, w.b - q, w.b + q, w.a + q].map(|p| stelle.at(p));
        umriss(d, &ring, Strichart::Voll, fein, GRAU);
    }
}

fn bauteile(d: &mut Drawing, stelle: &Papier, p: &[Position]) {
    let m = stelle.stil.massstab;
    for pos in p {
        for (i, s) in pos.stuecke.iter().enumerate() {
            let ring: Vec<Pos2> = s.kontur.iter().map(|q| stelle.at(*q)).collect();
            let [a, b] = s.achse.map(|q| stelle.at(q));
            let schluessel = format!("{}:{i}", pos.nr);
            if s.art == Art::Stuetze {
                let stoff = if pos.nr.starts_with('S') { Baustoff::Stahl } else { Baustoff::HolzQuer };
                fuellen(d, &stelle.stil, &[ring.clone()], Some(stoff), vec2(1., 0.));
                umriss(d, &ring, Strichart::Voll, Stift::Tragend.mm(m), TINTE);
                let mut r = Rect::from_center_size(a, Vec2::ZERO);
                ring.iter().for_each(|q| r.extend_with(*q));
                let halb = width(&pos.nr, ANGABE, true) * 0.5;
                nummer(d, r.right_top() + vec2(halb + 1., -1.8), &pos.nr, 0., schluessel, a);
                continue;
            }
            if ring.is_empty() {
                strecke(d, a, b, Strichart::Voll, Stift::Schnitt.mm(m), TINTE);
            } else {
                umriss(d, &ring, Strichart::Voll, Stift::Ansicht.mm(m), TINTE);
                if s.art == Art::Traeger {
                    strecke(d, a, b, Strichart::Achse, Stift::Mass.mm(m), TINTE);
                }
            }
            let u = crate::ausfuehrung::stift::lesbar((b - a).normalized());
            // Die Nummern gleicher Balken wandern, damit sie nicht in einer
            // Reihe an der Öffnung oder Maßkette liegen.
            let mitte = a + (b - a) * [0.5, 0.42, 0.58][i % 3];
            let quer = ring.first().map_or(0., |q| (*q - a).length());
            let ort = mitte + crate::ausfuehrung::stift::oben(u) * (quer + 1.9);
            nummer(d, ort, &pos.nr, u.angle(), schluessel, mitte);
        }
    }
}
fn nummer(d: &mut Drawing, ort: Pos2, nr: &str, winkel: f32, schluessel: String, anker: Pos2) {
    let von = d.marks.len();
    schrift(d, ort, nr, ANGABE, true, winkel);
    benannt(d, von, schluessel, anker);
}

/// Achsen der Stützen und Trägerenden unten und links.
fn achsmasse(d: &mut Drawing, stelle: &Papier, p: &[Position], r: Rect) {
    let stab = |a: Art| matches!(a, Art::Stuetze | Art::Traeger);
    let orte: Vec<Pt> =
        p.iter().flat_map(|p| &p.stuecke).filter(|s| stab(s.art)).flat_map(|s| s.achse).collect();
    for achse in 0..2 {
        let kette = ordnen(orte.iter().map(|q| if achse == 0 { q.x } else { q.y }).collect());
        let (Some(&lo), Some(&hi)) = (kette.first(), kette.last()) else { continue };
        let mut zeilen = vec![kette.clone()];
        if kette.len() > 2 {
            zeilen.push(vec![lo, hi]);
        }
        for (i, k) in zeilen.into_iter().enumerate() {
            let ab = KETTENABSTAND * (i + 1) as f32;
            let (null, u, hilfe) = if achse == 0 {
                (pos2(stelle.at(Pt::new(lo, 0.)).x, r.bottom() + ab), vec2(1., 0.), vec2(0., -ab))
            } else {
                (pos2(r.left() - ab, stelle.at(Pt::new(0., lo)).y), vec2(0., -1.), vec2(ab, 0.))
            };
            let k: Vec<f64> = k.into_iter().map(|x| x - lo).collect();
            Kette::neu(null, u, &k, format!("achse:{achse}:{i}")).hilfslinien(vec![hilfe]).zeichnen(d, &stelle.stil);
        }
    }
}
/// Balkenachsen ab dem Plattenrand, quer zu den Balken.
fn balkenmasse(d: &mut Drawing, stelle: &Papier, book: &Book, ix: usize, r: Rect) {
    for (key, b, rand, ..) in balkenlagen(book, ix) {
        let (u, n) = b.achsen();
        let in_n = |p: Pt| p.x * n.x + p.y * n.y;
        let in_u = |p: Pt| p.x * u.x + p.y * u.y;
        let (lo, hi) = rand.iter().map(|p| in_n(*p)).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, z), x| (a.min(x), z.max(x)));
        let ende = rand.iter().map(|p| in_u(*p)).fold(f64::NEG_INFINITY, f64::max);
        let mut orte = vec![lo, hi];
        orte.extend(b.reihen(&rand));
        let kette: Vec<f64> = ordnen(orte).into_iter().map(|x| x - lo).collect();
        // Die Kette liegt hinter dem Balkenende, weit genug vor den Tabellen.
        let fuss = stelle.at(u * ende + n * lo);
        let raus = vec2(u.x as f32, -u.y as f32);
        let lang = vec2(n.x as f32, -n.y as f32);
        if !r.is_finite() || kette.len() < 2 {
            continue;
        }
        Kette::neu(fuss + raus * KETTENABSTAND, lang, &kette, format!("balken:{key}"))
            .hilfslinien(vec![-raus * KETTENABSTAND])
            .zeichnen(d, &stelle.stil);
    }
}

const BREITE: f32 = 196.;
fn stueckliste(
    d: &mut Drawing,
    stil: &Stil,
    ort: Pos2,
    p: &[Position],
    zeilen: std::ops::Range<usize>,
    w: Werkstoff,
) -> Rect {
    let schritt: Vec<Art> = folge(p).into_iter().map(|(a, _)| a).collect();
    let spalten = [
        text("Pos.", 15.),
        zahl("Stück", 12.),
        text("Bauteil", 30.),
        text("Querschnitt", 24.),
        text("Baustoff", 27.),
        zahl("Länge", 17.),
        zahl("Volumen m³", 14.),
        zahl("Masse kg", 15.),
        zahl("Schritt", 12.),
        text("Verbindung", 30.),
    ];
    let oder = |t: Option<String>| t.unwrap_or_else(|| OFFEN.into());
    let m3 = |v: Option<f64>| oder(v.map(|v| crate::planbuch::blattarten::zahl(v, 3, stil.zahlen)));
    let ganz = zeilen.end == p.len();
    let mut out: Vec<(Vec<String>, bool)> = p[zeilen]
        .iter()
        .map(|p| {
            let s = p.erstes();
            let namen: Vec<&str> = p.stuecke.iter().map(|s| s.name.as_str()).collect();
            let name = match s.art {
                Art::Stuetze | Art::Traeger => namen.join(", "),
                a => a.titel().to_owned(),
            };
            let zellen = vec![
                p.nr.clone(),
                p.stuecke.len().to_string(),
                if s.werkteil { format!("{name}, Zuschnitt nach Werkplanung") } else { name },
                oder(s.querschnitt.clone()),
                oder(s.stoff.clone()),
                klartext(mm(s.laenge), stil),
                m3(p.volumen()),
                kg(p.masse(), stil.zahlen),
                (schritt.iter().position(|a| *a == s.art).unwrap_or(0) + 1).to_string(),
                verbindung(p),
            ];
            (zellen, false)
        })
        .collect();
    if ganz {
        // Teile mit Werkplanung zählen dort, sonst stünde ihr Holz zweimal.
        let eigene = || p.iter().filter(|p| !p.erstes().werkteil);
        let stueck: usize = eigene().map(|p| p.stuecke.len()).sum();
        let mut ende = vec![String::new(); 10];
        ende[0] = "Summe".into();
        ende[1] = stueck.to_string();
        ende[6] = m3(eigene().map(Position::volumen).sum());
        ende[7] = kg(eigene().map(Position::masse).sum(), stil.zahlen);
        if p.iter().any(|p| p.erstes().werkteil) {
            ende[2] = "ohne Teile der Werkplanung".into();
        }
        out.push((ende, true));
    }
    let titel = if w == Werkstoff::Holz { "Stückliste Holz" } else { "Stückliste Stahl" };
    tabelle(d, ort, titel, &spalten, &out)
}
fn verbindung(p: &Position) -> String {
    let enden: BTreeSet<&str> = p.stuecke.iter().flat_map(|s| &s.anschluss).flatten().map(String::as_str).collect();
    let fehlt = p.stuecke.iter().any(|s| s.anschluss.iter().any(Option::is_none));
    let mut t: Vec<&str> = enden.into_iter().collect();
    if fehlt {
        t.push(if t.is_empty() { OFFEN } else { "weitere offen" });
    }
    t.join("; ")
}

fn offene(p: &[Position], w: Werkstoff) -> Vec<String> {
    let mut out = Vec::new();
    let fehlt = |f: &dyn Fn(&Position) -> bool| -> String {
        p.iter().filter(|p| f(p)).map(|p| p.nr.as_str()).collect::<Vec<_>>().join(", ")
    };
    let mut satz = |was: &str, wo: String| {
        if !wo.is_empty() {
            out.push(format!("{was} bei {wo}"));
        }
    };
    satz("Querschnitt", fehlt(&|p| p.erstes().querschnitt.is_none()));
    satz("Festigkeitsklasse und Rohdichte", fehlt(&|p| p.erstes().stoff.is_none()));
    satz("Verbindungen", fehlt(&|p| p.stuecke.iter().any(|s| s.anschluss.iter().any(Option::is_none))));
    if w == Werkstoff::Stahl {
        out.push("Massen ohne Ausrundung der Walzprofile, Kopfplatten, Schrauben und Schweißnähte".into());
    }
    out.push("Montagefolge und Montagesicherung legt die Bauleitung mit der Tragwerksplanung fest".into());
    out
}

// Stückliste auf eigenen Blättern.
fn listenobjekt(objekt: &str) -> Option<(Werkstoff, Bereich, usize)> {
    let (rest, teil) = objekt.rsplit_once('#')?;
    let (w, o) = rest.split_once(':')?;
    let w = if w == "holz" { Werkstoff::Holz } else { Werkstoff::Stahl };
    Some((w, bereich(o)?, teil.parse().ok()?))
}
fn listentitel(m: &Meta, b: &Book, objekt: &str) -> String {
    let art = m.t("Montageliste", "Distinta di montaggio", "Assembly list", "Liste de montage");
    let Some((w, x, teil)) = listenobjekt(objekt) else { return art.into() };
    let w = match w {
        Werkstoff::Holz => m.t("Holz", "legno", "timber", "bois"),
        Werkstoff::Stahl => m.t("Stahl", "acciaio", "steel", "acier"),
    };
    format!("{art} {w} · {} ({})", ort(m, b, Some(x)), teil + 1)
}
fn listenangebot(doc: &Doc, b: &Book) -> Vec<Angebot> {
    let l = lesen(doc, b);
    let mut out = Vec::new();
    for (name, w) in [("holz", Werkstoff::Holz), ("stahl", Werkstoff::Stahl)] {
        for (o, _, p) in bereiche(b, &l, w).into_iter().filter(|(.., p)| p.len() > ZEILEN) {
            let teile = p.len().div_ceil(JE_BLATT);
            out.extend((0..teile).map(|i| Angebot { objekt: format!("{name}:{o}#{i}"), massstab: 1, im_satz: true }));
        }
    }
    out
}
fn listenblatt(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let (w, x, teil) = listenobjekt(v.objekt).ok_or("Diese Montageliste ist nicht bekannt.")?;
    let l = lesen(v.doc, v.book);
    let p = positionen(stuecke(v.book, &l, w, x), w, x);
    let von = teil * JE_BLATT;
    if von >= p.len() {
        return Err("Die Montageliste ist kürzer geworden. Dieses Blatt entfällt.".into());
    }
    let mut z = Zeichnung::default();
    let bis = (von + JE_BLATT).min(p.len());
    stueckliste(&mut z.bild, &Stil::aus(v), Pos2::ZERO, &p, von..bis, w);
    if bis == p.len() {
        z.offen = offene(&p, w);
    }
    Ok(z)
}
