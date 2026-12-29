//! Biegeliste eines Bauteils und Stahlmenge des Projekts.
//!
//! Die Form entsteht aus der Stabachse im Tragwerk. Angegeben sind die äußeren
//! Maße des gebogenen Stabs. Ein räumlich gebogener Stab hat keine ebene Form,
//! dort steht das als offen.
use super::befunde;
use super::fachstand::lesen;
use super::stahl::{bauteilname, durchmesser, je_durchmesser, kg, lagentitel, nummer, zeilen, Zeile, OFFEN};
use super::tabelle::{tabelle, umbruch, vermerk, zahl};
use crate::{
    ausfuehrung::{
        mass::{klartext, mm},
        stift::{ANGABE, GRAU, RAUMNAME, TINTE},
        Stil,
    },
    ausgabe::Meta,
    detail::Book,
    kern::Doc,
    planblatt::Drawing,
    planbuch::blattarten::{Angebot, Blattart, Vorlage, Zeichnung},
};
use ::tragwerk::bewehrung::{
    schnittstelle::{Position, Stab},
    Bereich,
};
use eframe::egui::{pos2, vec2, Pos2, Rect};
use std::collections::BTreeSet;

pub(crate) static BLATTART: Blattart = Blattart {
    name: "biegeliste",
    kuerzel: "BL",
    massstaebe: &[1],
    titel,
    angebot,
    zeichnen,
    ausfuehrung: true,
};
/// Objekt der Stahlmenge über alle Bauteile.
const PROJEKT: &str = "";
/// Positionen je Blatt. Eine Zeile mit Form ist 14 mm hoch.
const JE_BLATT: usize = 16;

fn gegenstand(objekt: &str) -> (&str, usize) {
    match objekt.rsplit_once('#') {
        Some((k, n)) => n.parse().map_or((objekt, 0), |n| (k, n)),
        None => (objekt, 0),
    }
}
fn titel(m: &Meta, b: &Book, objekt: &str) -> String {
    if objekt == PROJEKT {
        return m.t("Stahlmenge des Projekts", "Quantità di acciaio", "Steel quantity", "Quantité d’acier").into();
    }
    let (key, teil) = gegenstand(objekt);
    let art = m.t("Biegeliste", "Distinta dei ferri", "Bar bending schedule", "Liste de façonnage");
    let teil = if teil > 0 { format!(" ({})", teil + 1) } else { String::new() };
    format!("{art} · {}{teil}", bauteilname(b, key))
}
fn angebot(doc: &Doc, b: &Book) -> Vec<Angebot> {
    let l = lesen(doc, b);
    let Some(b) = l.auszug.as_ref().and_then(|a| a.bewehrung.as_ref()).filter(|b| !b.staebe.is_empty()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut da = BTreeSet::new();
    for s in &b.staebe {
        if da.insert(&s.bauteil) {
            let teile = b.stahlliste(Some(&s.bauteil)).len().div_ceil(JE_BLATT);
            out.extend((0..teile).map(|i| Angebot { objekt: format!("{}#{i}", s.bauteil), massstab: 1, im_satz: true }));
        }
    }
    out.push(Angebot { objekt: PROJEKT.into(), massstab: 1, im_satz: true });
    out
}

/// Ebene Form eines Stabs in Millimetern, die längste Seite waagrecht.
#[derive(Debug, PartialEq)]
pub(super) enum Form {
    Gerade,
    /// Linienzug und äußere Maße in Breite und Höhe.
    Eben(Vec<Vec<[f64; 2]>>, [f64; 2]),
    Raum,
    Unbekannt,
}
pub(super) fn form(s: &Stab) -> Form {
    type P = [f64; 3];
    let weg = |a: P, b: P| -> P { std::array::from_fn(|i| (b[i] - a[i]) * 1000.) };
    let mal = |a: P, b: P| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
    let lang = |a: P| mal(a, a).sqrt();
    let stuecke = || s.achsen_m.iter().flat_map(|z| z.windows(2)).map(|w| (w[0], w[1]));
    let Some((a, b)) = stuecke().max_by(|x, y| lang(weg(x.0, x.1)).total_cmp(&lang(weg(y.0, y.1)))) else {
        return Form::Unbekannt;
    };
    let u = weg(a, b);
    if lang(u) < 1e-6 {
        return Form::Unbekannt;
    }
    let u = u.map(|x| x / lang(weg(a, b)));
    let quer = |p: P| {
        let v = weg(a, p);
        let t = mal(v, u);
        std::array::from_fn::<f64, 3, _>(|i| v[i] - t * u[i])
    };
    let punkte = || s.achsen_m.iter().flatten().copied();
    let v = punkte().map(quer).max_by(|x, y| lang(*x).total_cmp(&lang(*y))).unwrap_or_default();
    // Unter einem Millimeter ist es Rechenrest.
    if lang(v) < 1. {
        return Form::Gerade;
    }
    let l = lang(v);
    let v = v.map(|x| x / l);
    let flach = |p: P| [mal(weg(a, p), u), mal(weg(a, p), v)];
    let neben = |p: P| {
        let q = quer(p);
        let t = mal(q, v);
        lang(std::array::from_fn(|i| q[i] - t * v[i]))
    };
    // Bügelenden liegen um einen Stab versetzt nebeneinander.
    if punkte().any(|p| neben(p) > 1.5 * s.d_mm + 1.) {
        return Form::Raum;
    }
    let zuege: Vec<Vec<[f64; 2]>> = s.achsen_m.iter().map(|z| z.iter().map(|p| flach(*p)).collect()).collect();
    let mass = [0, 1].map(|i| {
        let w = || zuege.iter().flatten().map(|p| p[i]);
        w().fold(f64::NEG_INFINITY, f64::max) - w().fold(f64::INFINITY, f64::min) + s.d_mm
    });
    Form::Eben(zuege, mass)
}

fn skizze(d: &mut Drawing, r: Rect, s: Option<&&Stab>, laenge: Option<f64>, stil: &Stil) {
    let c = r.center();
    let m = |w: f64| klartext(mm(w / 1000.), stil);
    let satz = |d: &mut Drawing, t: &str| {
        for (i, t) in umbruch(t, r.width() - 2., false).into_iter().enumerate() {
            d.text(r.left() + 1., r.top() + 3. + 3.6 * i as f32, t, ANGABE, TINTE, false, -1);
        }
    };
    match s.map_or(Form::Unbekannt, |s| form(s)) {
        Form::Gerade => {
            d.line(pos2(r.left() + 4., c.y + 1.5), pos2(r.right() - 4., c.y + 1.5), 0.5, TINTE);
            d.text(c.x, c.y - 1.6, laenge.map_or_else(|| OFFEN.into(), m), ANGABE, TINTE, false, 0);
        }
        Form::Eben(zuege, [breite, hoehe]) => {
            let p = || zuege.iter().flatten();
            let min = [0, 1].map(|i| p().map(|p| p[i]).fold(f64::INFINITY, f64::min));
            let platz = vec2(r.width() - 26., r.height() - 6.5);
            let f = (platz.x / breite as f32).min(platz.y / hoehe as f32);
            let g = vec2(breite as f32, hoehe as f32) * f;
            let ecke = pos2(r.left() + 3. + (platz.x - g.x) * 0.5, r.bottom() - 1.4);
            for z in &zuege {
                let bild: Vec<Pos2> = z
                    .iter()
                    .map(|p| ecke + vec2((p[0] - min[0]) as f32 * f, -((p[1] - min[1]) as f32) * f))
                    .collect();
                d.path(bild, TINTE, 0.5);
            }
            d.text(ecke.x + g.x * 0.5, r.top() + 2.4, m(breite), ANGABE, TINTE, false, 0);
            d.text(r.right() - 1., c.y + 1.5, m(hoehe), ANGABE, TINTE, false, 1);
        }
        Form::Raum => satz(d, "Räumlich gebogen, Form aus dem Tragwerk übernehmen"),
        Form::Unbekannt => satz(d, "Form offen"),
    }
}

fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let stil = Stil::aus(v);
    let l = lesen(v.doc, v.book);
    let (key, teil) = gegenstand(v.objekt);
    let sperre = l.ohne_bewehrung(key);
    let bewehrung = l.auszug.as_ref().and_then(|a| a.bewehrung.as_ref()).filter(|b| !b.staebe.is_empty());
    let Some(b) = bewehrung else {
        return Err(sperre.into_iter().next().unwrap_or_else(|| "Es liegt keine Bewehrung vor.".into()));
    };
    let mut z = Zeichnung::default();
    z.angaben.ohne_masse = true;
    if b.staebe.iter().any(|s| !s.bestaetigt && (v.objekt == PROJEKT || s.bauteil == key)) {
        befunde(&mut z.angaben, &["Die Eingaben zur Bewehrung sind im Tragwerk nicht bestätigt.".to_owned()], Pos2::ZERO);
    }
    if v.objekt == PROJEKT {
        projekt(&mut z.bild, &stil, v.book, b);
        return Ok(z);
    }
    let alle = zeilen(b, key);
    let teile = alle.len().div_ceil(JE_BLATT);
    if teil >= teile {
        return Err("Die Biegeliste ist kürzer geworden. Dieses Blatt entfällt.".into());
    }
    let d = &mut z.bild;
    let mut y = 0.;
    if alle.iter().any(|z| !z.position.bestaetigt) {
        let satz = ["Die Eingaben zu dieser Bewehrung sind im Tragwerk nicht bestätigt.".to_owned()];
        y = vermerk(d, Pos2::ZERO, 182., "Vorabzug, nicht für die Baustelle", &satz).bottom() + 6.;
    }
    let ort = pos2(0., y);
    let wand = l.auszug.iter().flat_map(|a| &a.angaben).any(|a| a.bauteil == key && a.wand);
    let unten = liste(d, &stil, ort, &alle, teil, teile, wand);
    if teil + 1 == teile {
        mengentabelle(d, &stil, pos2(0., unten + 8.), &mengentitel("Stahlmenge des Bauteils", alle.iter().map(|z| &z.position)), &alle);
    }
    let raum = alle.iter().skip(teil * JE_BLATT).take(JE_BLATT).filter_map(|z| {
        let s = z.staebe.first()?;
        matches!(form(s), Form::Raum | Form::Unbekannt).then(|| nummer(&z.position, &alle))
    });
    let raum: Vec<String> = raum.collect();
    if !raum.is_empty() {
        z.offen.push(format!("Ebene Biegeform fehlt bei Position {}", raum.join(", ")));
    }
    if alle.iter().any(|z| z.staebe.first().is_some_and(|s| matches!(form(s), Form::Eben(..)))) {
        z.offen.push("Biegerollendurchmesser aus dem Fachteil des Tragwerks übernehmen".into());
    }
    Ok(z)
}

const SPALTEN: [(&str, f32); 8] = [
    ("Pos.", 16.),
    ("Stück", 14.),
    ("Ø mm", 12.),
    ("Länge", 20.),
    ("Lage", 28.),
    ("Biegeform, Außenmaße", 58.),
    ("Gesamt m", 18.),
    ("Masse kg", 16.),
];
const REIHE: f32 = 14.;

fn liste(d: &mut Drawing, stil: &Stil, ort: Pos2, alle: &[Zeile<'_>], teil: usize, teile: usize, wand: bool) -> f32 {
    let von = d.marks.len();
    let breite: f32 = SPALTEN.iter().map(|s| s.1).sum();
    let mut y = ort.y;
    if teile > 1 {
        d.text(ort.x, y + 2., format!("Teil {} von {teile}", teil + 1), RAUMNAME, TINTE, true, -1);
        y += 5.;
    }
    let oben = y;
    let linie = |d: &mut Drawing, y: f32, w: f32, c| d.line(pos2(ort.x, y), pos2(ort.x + breite, y), w, c);
    linie(d, y, 0.35, TINTE);
    let mut x = ort.x;
    for (t, b) in SPALTEN {
        d.text(x + 1., y + 2.8, t, ANGABE, TINTE, true, -1);
        x += b;
    }
    y += 5.6;
    linie(d, y, 0.25, TINTE);
    for z in alle.iter().skip(teil * JE_BLATT).take(JE_BLATT) {
        let p = &z.position;
        let gesamt = p.laenge_mm.map(|l| l * p.anzahl as f64 / 1000.);
        let lage = z.lage().map_or("", |l| lagentitel(l, wand));
        let form = if p.form.trim().is_empty() { lage.to_owned() } else { format!("{lage} · {}", p.form.trim()) };
        let zellen = [
            nummer(p, alle),
            p.anzahl.to_string(),
            durchmesser(p.d_mm, stil.zahlen).trim_start_matches("Ø ").to_owned(),
            p.laenge_mm.map_or_else(|| OFFEN.into(), |l| klartext(mm(l / 1000.), stil)),
            form,
            String::new(),
            gesamt.map_or_else(|| OFFEN.into(), |g| crate::planbuch::blattarten::zahl(g, 2, stil.zahlen)),
            kg(p.masse_kg, stil.zahlen),
        ];
        let mut x = ort.x;
        for (i, (t, (_, b))) in zellen.into_iter().zip(SPALTEN).enumerate() {
            if i == 5 {
                let r = Rect::from_min_size(pos2(x, y), vec2(b, REIHE));
                skizze(d, r, z.staebe.first(), p.laenge_mm, stil);
            } else {
                let texte = umbruch(&t, b - 2., false);
                let start = y + REIHE * 0.5 - 1.8 * (texte.len() as f32 - 1.);
                for (i, t) in texte.into_iter().enumerate() {
                    d.text(x + 1., start + 3.6 * i as f32, t, ANGABE, TINTE, false, -1);
                }
            }
            x += b;
        }
        y += REIHE;
        linie(d, y, 0.13, GRAU);
    }
    linie(d, y, 0.35, TINTE);
    let mut x = ort.x;
    for (_, b) in &SPALTEN[..SPALTEN.len() - 1] {
        x += b;
        d.line(pos2(x, oben), pos2(x, y), 0.13, GRAU);
    }
    d.feststellen(von);
    y
}

/// Spannglieder zählen in keiner Menge mit. Der Titel sagt das dazu.
fn mengentitel<'a>(titel: &str, liste: impl IntoIterator<Item = &'a Position>) -> String {
    let spannglied = liste.into_iter().any(|p| p.bereich == Bereich::Spannstahl);
    if spannglied { format!("{titel}, ohne Spannglieder") } else { titel.to_owned() }
}
fn mengentabelle(d: &mut Drawing, stil: &Stil, ort: Pos2, titel: &str, alle: &[Zeile<'_>]) {
    let mengen = je_durchmesser(alle.iter().map(|z| &z.position));
    let spalten = [zahl("Ø mm", 24.), zahl("Stück", 22.), zahl("Länge", 30.), zahl("Masse kg", 26.)];
    let mut zeilen: Vec<(Vec<String>, bool)> = mengen
        .iter()
        .map(|m| {
            let laenge = m.laenge_m.map_or_else(|| OFFEN.into(), |l| klartext(mm(l), stil));
            let d = durchmesser(m.d_mm, stil.zahlen).trim_start_matches("Ø ").to_owned();
            (vec![d, m.stueck.to_string(), laenge, kg(m.masse_kg, stil.zahlen)], false)
        })
        .collect();
    let stueck: usize = mengen.iter().map(|m| m.stueck).sum();
    let summe: Option<f64> = mengen.iter().map(|m| m.masse_kg).sum();
    zeilen.push((vec!["Summe".into(), stueck.to_string(), String::new(), kg(summe, stil.zahlen)], true));
    tabelle(d, ort, titel, &spalten, &zeilen);
}

/// Stahlmenge aller Bauteile, eine Spalte je Durchmesser.
fn projekt(d: &mut Drawing, stil: &Stil, book: &Book, b: &::tragwerk::bewehrung::Bewehrung) {
    let gesamt = b.stahlliste(None);
    let mengen = je_durchmesser(&gesamt);
    let bauteile: BTreeSet<&str> = gesamt.iter().map(|p| p.bauteil.as_str()).collect();
    let mut y = 0.;
    if gesamt.iter().any(|p| !p.bestaetigt) {
        let satz = ["Nicht alle Eingaben zur Bewehrung sind im Tragwerk bestätigt.".to_owned()];
        y = vermerk(d, Pos2::ZERO, 150., "Vorabzug, nicht für die Baustelle", &satz).bottom() + 6.;
    }
    let spalten = [
        super::tabelle::text("Bauteil", 60.),
        zahl("Ø mm", 20.),
        zahl("Stück", 20.),
        zahl("Länge", 26.),
        zahl("Masse kg", 24.),
    ];
    let zeile = |name: &str, m: &super::stahl::Menge| {
        let laenge = m.laenge_m.map_or_else(|| OFFEN.into(), |l| klartext(mm(l), stil));
        let d = durchmesser(m.d_mm, stil.zahlen).trim_start_matches("Ø ").to_owned();
        vec![name.to_owned(), d, m.stueck.to_string(), laenge, kg(m.masse_kg, stil.zahlen)]
    };
    let mut zeilen = Vec::new();
    for key in bauteile {
        let hier = je_durchmesser(gesamt.iter().filter(|p| p.bauteil == key));
        let name = bauteilname(book, key);
        zeilen.extend(hier.iter().enumerate().map(|(i, m)| (zeile(if i == 0 { &name } else { "" }, m), false)));
    }
    zeilen.extend(mengen.iter().enumerate().map(|(i, m)| (zeile(if i == 0 { "Alle Bauteile" } else { "" }, m), true)));
    let summe: Option<f64> = mengen.iter().map(|m| m.masse_kg).sum();
    let ende = ["Summe", "", "", ""].map(str::to_owned).into_iter().chain([kg(summe, stil.zahlen)]);
    zeilen.push((ende.collect(), true));
    let titel = mengentitel("Stahlmenge je Bauteil und Durchmesser", &gesamt);
    tabelle(d, pos2(0., y), &titel, &spalten, &zeilen);
}
