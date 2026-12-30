//! Montagepläne für Holz und Stahl mit Stückliste und Montagefolge.
//!
//! Ein Blatt zeigt ein Geschoss oder das Dach im Grundriss. Jedes Bauteil trägt
//! seine Positionsnummer. Die Folge ergibt sich aus den Auflagern und ist ein
//! Vorschlag. Eine lange Stückliste steht auf eigenen Blättern.
use super::fachstand::{lesen, Lesung};
use super::stahl::{kg, OFFEN};
use super::stueck::{balkenlage, folge, positionen, stuecke, Art, Bereich, Lage, Position, Werkstoff};
use super::tabelle::{tabelle, text, vermerk, zahl};
use super::{befunde, kette, strichlegende, werkplan, ZEILEN};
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
    planbuch::{
        blattangaben::{Blattangaben, Grundriss, Gruppe, Legende},
        blattarten::{Angebot, Blattart, Vorlage, Zeichnung},
    },
    text::schild::Abbildung,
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
    ausfuehrung: true,
};
pub(crate) static STAHL: Blattart = Blattart {
    name: STAHLPLAN,
    kuerzel: "MS",
    massstaebe: &[20, 50, 100, 200],
    titel: |m, b, o| titel(m, b, o, Werkstoff::Stahl),
    angebot: |d, b| angebot(d, b, Werkstoff::Stahl),
    zeichnen: |v| zeichnen(v, Werkstoff::Stahl),
    ausfuehrung: true,
};
/// Stückliste mit mehr Positionen, als neben dem Plan Platz haben.
pub(crate) static LISTE: Blattart = Blattart {
    name: "montageliste",
    kuerzel: "ML",
    massstaebe: &[1],
    titel: listentitel,
    angebot: listenangebot,
    zeichnen: listenblatt,
    ausfuehrung: true,
};
/// Objekt des Blatts mit den Teilen der Holzwerkplanung.
pub(super) const WERK: &str = "werk";
/// Positionen je Listenblatt.
const JE_BLATT: usize = 36;

fn bereich(objekt: &str) -> Option<Bereich> {
    match objekt {
        "boden" => Some(Bereich::Boden),
        "dach" => Some(Bereich::Dach),
        _ => objekt.strip_prefix('e')?.parse().ok().map(Bereich::Geschoss),
    }
}
fn ort(m: &Meta, b: &Book, bereich: Option<Bereich>) -> String {
    match bereich {
        Some(Bereich::Geschoss(ix)) => b.level_label(ix, m.lang, false),
        Some(Bereich::Boden) => m.t("Unterste Platte", "Solaio inferiore", "Lowest slab", "Dalle inférieure").into(),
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
    let geschosse = (0..ebenen).map(|i| (format!("e{i}"), Bereich::Geschoss(i)));
    let alle = std::iter::once(("boden".to_owned(), Bereich::Boden))
        .chain(geschosse)
        .chain([("dach".to_owned(), Bereich::Dach)]);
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
    let (d, a) = (&mut z.bild, &mut z.angaben);
    let stelle = Papier { null: p[0].erstes().achse[0], stil };
    a.legende = legende(&stil, &p, w);
    waende(d, v, bereich, &stelle);
    bauteile(d, &stelle, &p, w);
    // Die Maßketten liegen außerhalb der Wände.
    let kasten = d.bounds();
    achsmasse(d, a, &stelle, &p, kasten);
    if w == Werkstoff::Holz {
        balkenmasse(d, a, &stelle, v.book, bereich);
    }
    let ebene = ebene(v.book, bereich);
    let null = stelle.null;
    let abbildung = Abbildung { null: pos2(-stil.mm(null.x), stil.mm(null.y)), je_m: vec2(stil.mm(1.), -stil.mm(1.)) };
    a.grundriss = Some(Grundriss { ebene, abbildung, raeume: false });

    let mut ort = pos2(d.bounds().right() + 14., d.bounds().top());
    if let Some(grund) = tragwerk_veraltet(&l) {
        let grund = [grund];
        befunde(a, &grund, kasten.center());
        ort.y = vermerk(d, ort, BREITE, "Anschlüsse und Werkplanung fehlen", &grund).bottom() + 8.;
    }
    if p.len() <= ZEILEN {
        ort.y = stueckliste(d, &stil, ort, &p, 0..p.len(), w).bottom() + 8.;
    } else {
        let satz = format!("Die Stückliste hat {} Positionen und steht auf den Blättern der Montageliste.", p.len());
        ort.y = vermerk(d, ort, BREITE, "Stückliste", &[satz]).bottom() + 8.;
    }
    let mut schritte: Vec<(Vec<String>, bool)> = folge(&p)
        .into_iter()
        .enumerate()
        .map(|(i, (art, nr))| (vec![(i + 1).to_string(), art.titel().to_owned(), nr.join(", ")], false))
        .collect();
    let mut hinweis = |t: &str| schritte.push((vec![String::new(), "Hinweis".into(), t.into()], false));
    hinweis("Folge und Sicherung während der Montage legt die Bauleitung mit der Tragwerksplanung fest.");
    if w == Werkstoff::Stahl {
        hinweis("Massen ohne Ausrundung der Walzprofile, Kopfplatten, Schrauben und Schweißnähte.");
    }
    let spalten = [zahl("Schritt", 16.), text("Bauteile", 52.), text("Positionen", BREITE - 68.)];
    tabelle(d, ort, "Montagefolge, Vorschlag nach Auflagern", &spalten, &schritte);
    z.offen = offene(&p);
    Ok(z)
}
fn legende(stil: &Stil, p: &[Position], w: Werkstoff) -> Vec<Legende> {
    let strich = |k: &str, t: &str, s: Stift, farbe| strichlegende(k, t, s.mm(stil.massstab), farbe, Strichart::Voll);
    let mut out = vec![strich("wand", "Wand als Bezug", Stift::Fein, GRAU)];
    let hat = |f: &dyn Fn(Art) -> bool| p.iter().any(|p| f(p.erstes().art));
    let dach = |a: Art| matches!(a, Art::Gratsparren | Art::Kehlsparren | Art::Sparren | Art::Dachwechsel | Art::Schifter);
    if hat(&dach) {
        out.push(strich("stabachse", "Achse, Querschnitt offen", Stift::Schnitt, TINTE));
    }
    if hat(&|a| a != Art::Stuetze && !dach(a)) {
        out.push(strich("aufsicht", "Umriss in der Aufsicht", Stift::Ansicht, TINTE));
    }
    if hat(&|a| a == Art::Traeger) {
        out.push(strichlegende("achse", "Trägerachse", Stift::Mass.mm(stil.massstab), TINTE, Strichart::Achse));
    }
    if hat(&|a| a == Art::Stuetze) {
        let mut d = Drawing::default();
        let feld = [pos2(0., 0.), pos2(10., 0.), pos2(10., 5.), pos2(0., 5.)];
        fuellen(&mut d, stil, &[feld.to_vec()], Some(stuetzenstoff(w)), vec2(1., 0.));
        umriss(&mut d, &feld, Strichart::Voll, Stift::Schnitt.mm(stil.massstab), TINTE);
        out.push(Legende::muster(Gruppe::Schraffur, "stuetze", "Stütze, geschnitten", d));
    }
    out
}
fn stuetzenstoff(w: Werkstoff) -> Baustoff {
    if w == Werkstoff::Stahl { Baustoff::Stahl } else { Baustoff::HolzQuer }
}
fn tragwerk_veraltet(l: &Lesung) -> Option<String> {
    let grund = l.auszug.as_ref().and_then(|a| a.veraltet.clone());
    grund.or_else(|| l.fehler.as_ref().map(|e| format!("Der Tragwerksstand ließ sich nicht lesen. {e}")))
}

/// Geschoss, dessen Wände den Bezug geben, beim Dach das oberste.
fn ebene(b: &Book, bereich: Bereich) -> usize {
    let oben = b.house.as_ref().map_or(0, |h| h.levels.len().saturating_sub(1));
    match bereich {
        Bereich::Boden => 0,
        Bereich::Geschoss(ix) => ix.min(oben),
        Bereich::Dach => oben,
    }
}
fn waende(d: &mut Drawing, v: &Vorlage<'_>, bereich: Bereich, stelle: &Papier) {
    let plan = v.book.house.as_ref().map(|h| h.doc(v.doc, ebene(v.book, bereich)));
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

fn bauteile(d: &mut Drawing, stelle: &Papier, p: &[Position], w: Werkstoff) {
    let m = stelle.stil.massstab;
    for pos in p {
        for (i, s) in pos.stuecke.iter().enumerate() {
            let ring: Vec<Pos2> = s.kontur.iter().map(|q| stelle.at(*q)).collect();
            let [a, b] = s.achse.map(|q| stelle.at(q));
            let schluessel = format!("{}:{i}", pos.nr);
            if s.art == Art::Stuetze {
                fuellen(d, &stelle.stil, &[ring.clone()], Some(stuetzenstoff(w)), vec2(1., 0.));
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
            // Die Nummer gleitet am Stab entlang und bleibt damit zugeordnet.
            let rest = 2. * a.distance(mitte).min(b.distance(mitte));
            d.gleiten(u, rest, width(&pos.nr, ANGABE, true));
        }
    }
}
fn nummer(d: &mut Drawing, ort: Pos2, nr: &str, winkel: f32, schluessel: String, anker: Pos2) {
    let von = d.marks.len();
    schrift(d, ort, nr, ANGABE, true, winkel);
    benannt(d, von, schluessel, anker);
}

/// Unten und links die Achsen der Stützen, Trägerenden und Sparren. Schräg im
/// Grundriss liegende Sparren haben dort kein Maß.
fn achsmasse(d: &mut Drawing, a: &mut Blattangaben, stelle: &Papier, p: &[Position], r: Rect) {
    let mut orte = [Vec::new(), Vec::new()];
    for s in p.iter().flat_map(|p| &p.stuecke) {
        let [von, bis] = s.achse;
        let (dx, dy) = ((bis.x - von.x).abs(), (bis.y - von.y).abs());
        match s.art {
            Art::Stuetze | Art::Traeger => {
                orte[0].extend([von.x, bis.x]);
                orte[1].extend([von.y, bis.y]);
            }
            Art::Sparren | Art::Schifter if dx < 0.001 => orte[0].push(von.x),
            Art::Sparren | Art::Schifter if dy < 0.001 => orte[1].push(von.y),
            _ => (),
        }
    }
    for (achse, orte) in orte.into_iter().enumerate() {
        let reihe = ordnen(orte);
        let (Some(&lo), Some(&hi)) = (reihe.first(), reihe.last()) else { continue };
        let mut zeilen = vec![reihe.clone()];
        if reihe.len() > 2 {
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
            let k = Kette::neu(null, u, &k, format!("achse:{achse}:{i}")).hilfslinien(vec![hilfe]);
            let richtung = if achse == 0 { Pt::new(1., 0.) } else { Pt::new(0., 1.) };
            kette(d, a, &stelle.stil, k, &format!("Achsen {}", ["waagrecht", "senkrecht"][achse]), richtung, lo);
        }
    }
}
/// Balkenachsen ab dem Plattenrand, quer zu den Balken.
fn balkenmasse(d: &mut Drawing, a: &mut Blattangaben, stelle: &Papier, book: &Book, bereich: Bereich) {
    if let Some(Lage { key, balken: b, rand, .. }) = balkenlage(book, bereich) {
        let (u, n) = b.achsen();
        let in_n = |p: Pt| p.x * n.x + p.y * n.y;
        let in_u = |p: Pt| p.x * u.x + p.y * u.y;
        let (lo, hi) = rand.iter().map(|p| in_n(*p)).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, z), x| (a.min(x), z.max(x)));
        let ende = rand.iter().map(|p| in_u(*p)).fold(f64::NEG_INFINITY, f64::max);
        let mut orte = vec![lo, hi];
        orte.extend(b.reihen(&rand));
        let reihe: Vec<f64> = ordnen(orte).into_iter().map(|x| x - lo).collect();
        // Die Kette liegt hinter dem Balkenende, weit genug vor den Tabellen.
        let fuss = stelle.at(u * ende + n * lo);
        let raus = vec2(u.x as f32, -u.y as f32);
        let lang = vec2(n.x as f32, -n.y as f32);
        let k = Kette::neu(fuss + raus * KETTENABSTAND, lang, &reihe, format!("balken:{key}"))
            .hilfslinien(vec![-raus * KETTENABSTAND]);
        kette(d, a, &stelle.stil, k, "Balkenachsen", n, lo);
    }
}

const BREITE: f32 = 214.;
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
        zahl("Unterkante", 18.),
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
                unterkante(p, stil),
                m3(p.volumen()),
                kg(p.masse(), stil.zahlen),
                (schritt.iter().position(|a| *a == s.art).unwrap_or(0) + 1).to_string(),
                verbindung(p),
            ];
            (zellen, false)
        })
        .collect();
    // Stehen alle Teile in der Werkplanung, gibt es hier nichts zu summieren.
    if ganz && p.iter().any(|p| !p.erstes().werkteil) {
        // Teile mit Werkplanung zählen dort, sonst stünde ihr Holz zweimal.
        let eigene = || p.iter().filter(|p| !p.erstes().werkteil);
        let stueck: usize = eigene().map(|p| p.stuecke.len()).sum();
        let mut ende = vec![String::new(); 11];
        ende[0] = "Summe".into();
        ende[1] = stueck.to_string();
        ende[7] = m3(eigene().map(Position::volumen).sum());
        ende[8] = kg(eigene().map(Position::masse).sum(), stil.zahlen);
        if p.iter().any(|p| p.erstes().werkteil) {
            ende[2] = "ohne Teile der Werkplanung".into();
        }
        out.push((ende, true));
    }
    let titel = if w == Werkstoff::Holz { "Stückliste Holz" } else { "Stückliste Stahl" };
    tabelle(d, ort, titel, &spalten, &out)
}
/// Unterkante über ±0,00, bei verschiedenen Höhen die tiefste und die höchste.
fn unterkante(p: &Position, stil: &Stil) -> String {
    let uk: Option<Vec<f64>> = p.stuecke.iter().map(|s| s.z.map(|z| z[0])).collect();
    let Some(uk) = uk.map(ordnen).filter(|u| !u.is_empty()) else { return OFFEN.into() };
    let k = |z: f64| crate::planbuch::blattarten::kote(z, stil.zahlen);
    if uk.len() == 1 { k(uk[0]) } else { format!("{} bis {}", k(uk[0]), k(uk[uk.len() - 1])) }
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

fn offene(p: &[Position]) -> Vec<String> {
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
    satz("Höhenlage", fehlt(&|p| p.stuecke.iter().any(|s| s.z.is_none())));
    satz("Festigkeitsklasse und Rohdichte", fehlt(&|p| p.erstes().stoff.is_none()));
    satz("Verbindungen", fehlt(&|p| p.stuecke.iter().any(|s| s.anschluss.iter().any(Option::is_none))));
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
    z.angaben.ohne_masse = true;
    let bis = (von + JE_BLATT).min(p.len());
    stueckliste(&mut z.bild, &Stil::aus(v), Pos2::ZERO, &p, von..bis, w);
    if bis == p.len() {
        z.offen = offene(&p);
    }
    Ok(z)
}
