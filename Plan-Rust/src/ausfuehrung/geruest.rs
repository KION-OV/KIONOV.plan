//! PLN-17 · Gemeinsames Gerüst für Bodenplan, Deckenplan, Dachaufsicht und
//! Aufbautenblatt: Wände als Hintergrund, Flächen, feste Stempel, Maße zum
//! Rohbau, Tabellen und Legende. Gezeichnet wird mit den gemeinsamen Funktionen
//! aus PLN-13.
//!
//! Legende und Aufbauten stehen rechts neben der Zeichnung. Muster der Legende
//! liegen im Feld 10 × 5 mm wie im Blattaufbau aus PLN-18. Sobald beide Zweige
//! zusammengeführt sind, gibt [`Blatt::fertig`] sie dorthin weiter.
use super::kennung::{Aufbau, Verzeichnis};
use super::mass::{klartext, mm, Kette};
use super::rohbau::{sammeln, Rohbau};
use super::stift::{self, schrift, Stift, Strichart, ANGABE, GRAU, RAUMNAME, TINTE};
use super::Stil;
use crate::ausbau::geometrie::{dreiecke, raender, vereinigen, Flaeche};
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::planblatt::{platz, width, Drawing};
use crate::planbuch::blattarten::{Vorlage, Zeichnung};
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use std::collections::BTreeSet;

/// Wände treten hinter Boden, Decke und Dach zurück.
pub(super) const WAND: u32 = 0xd3d9dc;
const ZEILE: f32 = 3.5;

pub(super) fn punkt(p: [f64; 2]) -> Pt {
    Pt::new(p[0], p[1])
}
pub(super) fn vek(p: Pt) -> Vec2 {
    vec2(p.x as f32, p.y as f32)
}
pub(super) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
/// Einheitsvektor von `a` nach `b`.
pub(super) fn richtung(a: Pt, b: Pt) -> Pt {
    (b - a) * a.dist(b).max(1e-12).recip()
}
/// Weg von `p` in Richtung `u` bis zum nächsten Rand der Fläche.
pub(super) fn strahl(kanten: &[(Pt, Pt)], p: Pt, u: Pt) -> Option<f64> {
    let kreuz = |a: Pt, b: Pt| a.x * b.y - a.y * b.x;
    let mut out: Option<f64> = None;
    for &(a, b) in kanten {
        let e = b - a;
        let det = kreuz(u, e);
        if det.abs() < 1e-12 {
            continue;
        }
        let (t, s) = (kreuz(a - p, e) / det, kreuz(a - p, u) / det);
        if t > 1e-4 && (-1e-9..=1. + 1e-9).contains(&s) && out.is_none_or(|o| t < o) {
            out = Some(t);
        }
    }
    out
}
/// Richtung der längsten Kante, nach rechts oder unten.
pub(super) fn laengsrichtung(f: &Flaeche) -> Pt {
    let mut lang = (0., Pt::new(1., 0.));
    for (a, b) in raender(f) {
        if a.dist(b) > lang.0 + 1e-6 {
            lang = (a.dist(b), richtung(a, b));
        }
    }
    let u = lang.1;
    if u.x < -1e-9 || (u.x.abs() <= 1e-9 && u.y < 0.) { u * -1. } else { u }
}
pub(super) fn kasten(p: impl Iterator<Item = Pt>) -> Option<[Pt; 2]> {
    p.fold(None, |k, p| {
        let [lo, hi] = k.unwrap_or([p, p]);
        Some([Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y))])
    })
}
/// Geschoss zur dauerhaften Kennung einer Blattart.
pub(super) fn geschoss(book: &Book, objekt: &str) -> Option<usize> {
    let n = book.house.as_ref().map_or(1, |h| h.levels.len());
    (0..n).find(|&ix| book.identity.part("storey", ix) == objekt)
}
/// Geschosse mit Wänden, in dauerhaften Kennungen.
pub(super) fn geschosse(doc: &Doc, book: &Book) -> Vec<String> {
    let n = book.house.as_ref().map_or(1, |h| h.levels.len());
    let waende = |ix: usize| {
        let d = book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
        d.items.iter().filter(|i| i.kind == crate::kern::Kind::Wall).count() > 2
    };
    (0..n).filter(|&ix| waende(ix)).map(|ix| book.identity.part("storey", ix)).collect()
}
pub(super) fn geschosstitel(art: &str, book: &Book, objekt: &str) -> String {
    match geschoss(book, objekt) {
        Some(ix) => format!("{art}  ·  {}", book.level_name(ix)),
        None => art.to_owned(),
    }
}
pub(super) fn umbrechen(text: &str, groesse: f32, fett: bool, breite: f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for wort in text.split_whitespace() {
        match out.last_mut() {
            Some(z) if width(&format!("{z} {wort}"), groesse, fett) <= breite => {
                z.push(' ');
                z.push_str(wort);
            }
            _ => out.push(wort.to_owned()),
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Zeile eines Stempels.
pub(super) struct Zeile {
    pub text: String,
    pub groesse: f32,
    pub fett: bool,
}
pub(super) fn gross(text: impl Into<String>) -> Zeile {
    Zeile { text: text.into(), groesse: RAUMNAME, fett: true }
}
pub(super) fn fett(text: impl Into<String>) -> Zeile {
    Zeile { text: text.into(), groesse: ANGABE, fett: true }
}
pub(super) fn klein(text: impl Into<String>) -> Zeile {
    Zeile { text: text.into(), groesse: ANGABE, fett: false }
}

pub(super) struct Spalte {
    pub titel: &'static str,
    pub breite: f32,
    pub rechts: bool,
}
pub(super) const fn links(titel: &'static str, breite: f32) -> Spalte {
    Spalte { titel, breite, rechts: false }
}
pub(super) const fn rechts(titel: &'static str, breite: f32) -> Spalte {
    Spalte { titel, breite, rechts: true }
}

/// Tabelle mit Überschrift ab dem Nullpunkt. Lange Texte brechen um.
pub(super) fn tabelle(titel: &str, spalten: &[Spalte], zeilen: &[Vec<String>], stil: &Stil) -> Drawing {
    let mut d = Drawing::default();
    let breite: f32 = spalten.iter().map(|s| s.breite).sum();
    let mut y = 0.;
    for z in umbrechen(titel, RAUMNAME, true, breite) {
        d.text(0., y + RAUMNAME * 0.6, z, RAUMNAME, TINTE, true, -1);
        y += RAUMNAME * 1.35;
    }
    let mut reihe = |d: &mut Drawing, y: &mut f32, texte: Vec<&str>, fett: bool| {
        let felder: Vec<Vec<String>> =
            spalten.iter().zip(&texte).map(|(s, t)| umbrechen(t, ANGABE, fett, s.breite - 1.6)).collect();
        let hoch = felder.iter().map(Vec::len).max().unwrap_or(1) as f32 * ZEILE + 1.;
        let mut x = 0.;
        for (s, f) in spalten.iter().zip(&felder) {
            for (i, t) in f.iter().enumerate() {
                let yt = *y + 0.5 + ZEILE * (i as f32 + 0.5);
                let (xt, an) = if s.rechts { (x + s.breite - 0.8, 1) } else { (x + 0.8, -1) };
                d.text(xt, yt, t.as_str(), ANGABE, TINTE, fett, an);
            }
            x += s.breite;
        }
        *y += hoch;
        let stift = if fett { Stift::Ansicht } else { Stift::Fein };
        d.line(pos2(0., *y), pos2(breite, *y), stift.mm(stil.massstab), if fett { TINTE } else { GRAU });
    };
    reihe(&mut d, &mut y, spalten.iter().map(|s| s.titel).collect(), true);
    for z in zeilen {
        reihe(&mut d, &mut y, z.iter().map(String::as_str).collect(), false);
    }
    d
}

/// Schichten eines Aufbaus mit Gesamtdicke.
pub(super) fn schichtliste(a: &Aufbau, stil: &Stil) -> Drawing {
    let mut z: Vec<Vec<String>> = a
        .schichten
        .iter()
        .enumerate()
        .map(|(i, s)| vec![(i + 1).to_string(), s.name.clone(), dicke(s.mm, stil)])
        .collect();
    z.push(vec![String::new(), "Gesamtdicke".into(), dicke(a.dicke(), stil)]);
    let mut d = tabelle(&format!("{} {}", a.kuerzel, a.titel), &[links("", 6.), links("", 62.), rechts("mm", 14.)], &z, stil);
    let y = d.bounds().bottom() + 2.2;
    d.text(0.8, y, a.art.richtung(), ANGABE, GRAU, false, -1);
    d
}
/// Schichtdicke in Millimetern, höchstens eine Nachkommastelle.
pub(super) fn dicke(mm: f64, stil: &Stil) -> String {
    let stellen = usize::from((mm - mm.round()).abs() > 0.04);
    crate::planbuch::blattarten::zahl(mm, stellen, stil.zahlen)
}

pub(super) struct Legende {
    pub schluessel: String,
    pub text: String,
    /// Muster im Feld 10 × 5 mm. Kürzel brauchen keines.
    pub muster: Option<Drawing>,
}

/// Ein Blatt im Aufbau.
pub(super) struct Blatt<'a> {
    pub v: &'a Vorlage<'a>,
    pub stil: Stil,
    pub kennung: Verzeichnis,
    pub bild: Drawing,
    pub offen: Vec<String>,
    pub legende: Vec<Legende>,
    /// Aufbauten, deren Kürzel auf dem Blatt steht.
    pub genannt: BTreeSet<String>,
    pub tabellen: Vec<Drawing>,
    /// Belegte Stellen der Zeichnung.
    pub belegt: Vec<Rect>,
    null: Pt,
}
impl<'a> Blatt<'a> {
    pub fn neu(v: &'a Vorlage<'a>, null: Pt) -> Self {
        Self {
            v,
            stil: Stil::aus(v),
            kennung: Verzeichnis::lesen(v.doc, v.book),
            bild: Drawing::default(),
            offen: Vec::new(),
            legende: Vec::new(),
            genannt: BTreeSet::new(),
            tabellen: Vec::new(),
            belegt: Vec::new(),
            null,
        }
    }
    pub fn at(&self, p: Pt) -> Pos2 {
        pos2(self.stil.mm(p.x - self.null.x), self.stil.mm(p.y - self.null.y))
    }
    pub fn breite(&self, s: Stift) -> f32 {
        s.mm(self.stil.massstab)
    }
    pub fn offen(&mut self, t: impl Into<String>) {
        let t = t.into();
        if !self.offen.contains(&t) {
            self.offen.push(t);
        }
    }
    /// Eintrag der Legende. Gleiche Schlüssel stehen einmal auf dem Blatt.
    pub fn erklaeren(&mut self, schluessel: &str, text: impl Into<String>, muster: impl FnOnce(&mut Drawing, &Stil)) {
        if self.legende.iter().all(|l| l.schluessel != schluessel) {
            let mut d = Drawing::default();
            muster(&mut d, &self.stil);
            self.legende.push(Legende { schluessel: schluessel.into(), text: text.into(), muster: Some(d) });
        }
    }
    pub fn kuerzel(&mut self, k: &str, text: impl Into<String>) {
        if self.legende.iter().all(|l| l.schluessel != k) {
            self.legende.push(Legende { schluessel: k.into(), text: text.into(), muster: None });
        }
    }
    pub fn fuellen(&mut self, f: &Flaeche, farbe: u32) {
        for teil in f {
            if let [ring] = teil.as_slice() {
                let p: Vec<Pos2> = ring.iter().map(|p| self.at(punkt(*p))).collect();
                self.bild.path(p, farbe, 0.);
            } else {
                for t in dreiecke(&vec![teil.clone()]) {
                    let p = t.map(|p| self.at(p));
                    self.bild.path(p, farbe, 0.);
                }
            }
        }
    }
    pub fn rand(&mut self, f: &Flaeche, art: Strichart, s: Stift, farbe: u32) {
        for r in f.iter().flatten() {
            let p: Vec<Pos2> = r.iter().map(|p| self.at(punkt(*p))).collect();
            let b = self.breite(s);
            stift::umriss(&mut self.bild, &p, art, b, farbe);
        }
    }
    pub fn linie(&mut self, a: Pt, b: Pt, art: Strichart, s: Stift, farbe: u32) {
        let (a, b, w) = (self.at(a), self.at(b), self.breite(s));
        stift::strecke(&mut self.bild, a, b, art, w, farbe);
    }
    /// Wände des Geschosses im Hintergrund, mit Öffnungen. Liefert den Rohbau.
    pub fn waende(&mut self, d: &Doc) -> Rohbau {
        let r = Rohbau::lesen(d, self.v.book);
        let kern = r.umriss(false);
        self.fuellen(&kern, WAND);
        self.rand(&kern, Strichart::Voll, Stift::Ansicht, GRAU);
        let schichten = sammeln(r.waende.iter().flat_map(|w| w.schichten.iter().map(|s| &s.flaeche)));
        self.rand(&schichten, Strichart::Voll, Stift::Fein, GRAU);
        let glas = sammeln(r.waende.iter().filter(|w| w.glas).map(|w| &w.kern));
        self.rand(&glas, Strichart::Voll, Stift::Ansicht, GRAU);
        r
    }
    /// Text, der stehen bleibt. Andere Beschriftungen weichen ihm aus.
    pub fn fest(&mut self, mitte: Pos2, zeilen: &[Zeile]) -> Rect {
        let von = self.bild.marks.len();
        let hoch: f32 = zeilen.iter().map(|z| z.groesse * 1.4).sum();
        let mut y = mitte.y - hoch * 0.5;
        let mut breit = 0f32;
        for z in zeilen {
            y += z.groesse * 0.7;
            schrift(&mut self.bild, pos2(mitte.x, y), z.text.clone(), z.groesse, z.fett, 0.);
            y += z.groesse * 0.7;
            breit = breit.max(width(&z.text, z.groesse, z.fett));
        }
        self.bild.feststellen(von);
        let r = Rect::from_center_size(mitte, vec2(breit, hoch));
        self.belegt.push(r);
        r
    }
    /// Freie Stelle für ein Feld in der Fläche. Reicht der Platz nicht, steht
    /// es möglichst in der Mitte.
    pub fn stelle(&self, f: &Flaeche, mitte: Pt, groesse: Vec2) -> Pos2 {
        let ringe: Vec<Vec<Pos2>> =
            f.iter().filter_map(|t| t.first()).map(|r| r.iter().map(|p| self.at(punkt(*p))).collect()).collect();
        // Löcher im Boden oder in der Decke zählen als belegt.
        let mut frei = self.belegt.clone();
        frei.extend(f.iter().flat_map(|t| t.iter().skip(1)).map(|r| {
            r.iter().fold(Rect::NOTHING, |mut k, p| {
                k.extend_with(self.at(punkt(*p)));
                k
            })
        }));
        let mitte = self.at(mitte);
        let mut gross: Vec<&Vec<Pos2>> = ringe.iter().collect();
        gross.sort_by(|a, b| flaeche(b).total_cmp(&flaeche(a)));
        gross
            .iter()
            .find_map(|r| platz(r, mitte, groesse, &frei))
            .or_else(|| gross.iter().find_map(|r| platz(r, mitte, groesse * 0.7, &frei)))
            .or_else(|| gross.first().map(|r| schwerpunkt(r)))
            .unwrap_or(mitte)
    }
    /// Lichtes Maß von `p` bis zur nächsten Kante in Richtung `u` oder zurück.
    /// Die kürzere Seite gewinnt. `false` ohne Kante auf beiden Seiten.
    pub fn abstand(&mut self, kanten: &[(Pt, Pt)], p: Pt, u: Pt, schluessel: &str) -> bool {
        let seiten = [u, u * -1.].map(|r| strahl(kanten, p, r).map(|t| (t, r)));
        let Some((t, r)) = seiten.into_iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0)) else { return false };
        if mm(t) == 0 {
            return true;
        }
        let von = self.at(p + r * t);
        Kette::neu(von, -vek(r), &[0., t], schluessel).zeichnen(&mut self.bild, &self.stil);
        let feld = Rect::from_two_pos(von, self.at(p)).expand(1.);
        self.belegt.push(feld);
        true
    }
    /// Maß als Text, etwa `36,5 cm`.
    pub fn mass(&self, meter: f64) -> String {
        klartext(mm(meter), &self.stil)
    }
    pub fn m2(&self, wert: f64) -> String {
        format!("{} m²", self.v.zahl(wert, 2))
    }
    pub fn aufbau(&mut self, a: Option<Aufbau>) -> String {
        let Some(a) = a else { return "offen".into() };
        self.genannt.insert(a.kuerzel.clone());
        a.kuerzel
    }
    /// Höhe von ±0,00 über dem amtlichen Bezug, einmal je Blatt.
    pub fn hoehenbezug(&mut self) -> String {
        let null = self.v.book.site.projektnull();
        if null.abs() > 1e-9 {
            format!("{} = {} m", self.v.kote(0.), self.v.zahl(null, 2))
        } else {
            self.offen(format!("Die absolute Höhe von {} ist nicht festgelegt.", self.v.kote(0.)));
            format!("Höhen ab {}", self.v.kote(0.))
        }
    }
    /// Setzt Tabellen, Aufbauten und Legende rechts neben die Zeichnung.
    pub fn fertig(mut self, hinweise: &[&str]) -> Zeichnung {
        let mut bloecke = Vec::new();
        for k in &self.genannt {
            if let Some(a) = self.kennung.finden(k) {
                bloecke.push(schichtliste(a, &self.stil));
            }
        }
        bloecke.append(&mut self.tabellen);
        if !self.legende.is_empty() || !hinweise.is_empty() {
            bloecke.push(legende(&self.legende, hinweise));
        }
        let bild = self.bild.bounds();
        let (oben, hoch) = (bild.top(), bild.height().max(190.));
        let (mut x, mut y, mut breit) = (bild.right() + 12., oben, 0f32);
        let von = self.bild.marks.len();
        for mut b in bloecke {
            let r = b.bounds();
            if y > oben && y + r.height() > oben + hoch {
                (x, y, breit) = (x + breit + 8., oben, 0.);
            }
            b.translate(pos2(x, y) - r.left_top());
            self.bild.marks.append(&mut b.marks);
            y += r.height() + 7.;
            breit = breit.max(r.width());
        }
        self.bild.feststellen(von);
        Zeichnung { bild: self.bild, verweise: Vec::new(), offen: self.offen }
    }
}

fn flaeche(r: &[Pos2]) -> f32 {
    let n = r.len();
    (0..n).map(|i| r[i].x * r[(i + 1) % n].y - r[i].y * r[(i + 1) % n].x).sum::<f32>().abs() * 0.5
}
fn schwerpunkt(r: &[Pos2]) -> Pos2 {
    let s = r.iter().fold(Vec2::ZERO, |s, p| s + p.to_vec2());
    (s / r.len().max(1) as f32).to_pos2()
}

fn legende(eintraege: &[Legende], hinweise: &[&str]) -> Drawing {
    const TEXT: f32 = 68.;
    let mut d = Drawing::default();
    d.text(0., RAUMNAME * 0.6, "Legende", RAUMNAME, TINTE, true, -1);
    let mut y = RAUMNAME * 1.5;
    for l in eintraege {
        if let Some(m) = &l.muster {
            let mut m = m.clone();
            m.translate(vec2(0., y));
            d.marks.append(&mut m.marks);
        } else {
            d.text(0., y + 2.5, l.schluessel.as_str(), ANGABE, TINTE, true, -1);
        }
        let zeilen = umbrechen(&l.text, ANGABE, false, TEXT);
        for (i, t) in zeilen.iter().enumerate() {
            d.text(14., y + 2.5 + ZEILE * i as f32, t.as_str(), ANGABE, TINTE, false, -1);
        }
        y += (ZEILE * zeilen.len() as f32 + 2.4).max(6.);
    }
    for h in hinweise {
        for t in umbrechen(h, ANGABE, false, TEXT + 14.) {
            d.text(0., y + 2., t, ANGABE, TINTE, false, -1);
            y += ZEILE;
        }
        y += 1.;
    }
    d
}

/// Muster einer Linie für die Legende.
pub(super) fn linienmuster(art: Strichart, s: Stift, farbe: u32) -> impl FnOnce(&mut Drawing, &Stil) {
    move |d, stil| stift::strecke(d, pos2(0., 2.5), pos2(10., 2.5), art, s.mm(stil.massstab), farbe)
}

/// Vereinigt alle Teile zu einer Fläche ohne innere Kanten.
pub(super) fn zusammen<'a>(f: impl Iterator<Item = &'a Flaeche>) -> Flaeche {
    let alle: Flaeche = f.flatten().cloned().collect();
    vereinigen(&alle, &Vec::new())
}
