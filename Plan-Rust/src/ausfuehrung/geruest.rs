//! PLN-17 · Gemeinsames Gerüst für Bodenplan, Deckenplan, Dachaufsicht und
//! Aufbautenblatt: Wände als Hintergrund, Flächen, feste Stempel, Maße zum
//! Rohbau und Tabellen. Gezeichnet wird mit den gemeinsamen Funktionen
//! aus PLN-13.
//!
//! Legende, Aufbauten, Nordpfeil und Höhenbezug setzt der Blattaufbau aus
//! PLN-18 in die rechte Spalte. Er bekommt sie über [`Blattangaben`], ebenso
//! jede geschriebene Maßkette für die Prüfung vor der Ausgabe. Neben der
//! Zeichnung bleiben nur Summentabellen und Hinweise.
use super::kennung::{Art, Aufbau, Schicht, Verzeichnis};
use super::mass::{klartext, lesen, mm, Kette, Zahl};
use super::rohbau::{sammeln, Rohbau};
use super::stift::{self, schrift, Stift, Strichart, ANGABE, GRAU, RAUMNAME, TINTE};
use super::Stil;
use crate::ausbau::geometrie::{dreiecke, raender, vereinigen, Flaeche};
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::planblatt::{platz, width, Drawing};
use crate::planbuch::blattangaben::{self, Blattangaben, Grundriss, Gruppe, Legende, Mass, Messstelle, Station, Ziel};
use crate::planbuch::blattarten::{Vorlage, Zeichnung};
use crate::text::schild::Abbildung;
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use std::collections::BTreeSet;

/// Wände treten hinter Boden, Decke und Dach zurück.
pub(super) const WAND: u32 = 0xd3d9dc;
const ZEILE: f32 = 3.5;
/// Ab hier zählen Messstellen, zu denen es im Grundriss kein Bauteil gibt.
const OHNE_BAUTEIL: u32 = 1 << 31;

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
pub(crate) fn geschoss(book: &Book, objekt: &str) -> Option<usize> {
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
    // Eine Einheit bleibt bei ihrer Zahl.
    let mut worte: Vec<String> = Vec::new();
    for wort in text.split_whitespace() {
        match worte.last_mut() {
            Some(z) if ["m", "cm", "mm", "m²", "%"].contains(&wort) && z.ends_with(|c: char| c.is_ascii_digit()) => {
                z.push(' ');
                z.push_str(wort);
            }
            _ => worte.push(wort.to_owned()),
        }
    }
    let mut out: Vec<String> = Vec::new();
    for wort in &worte {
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
#[derive(Clone)]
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
    let reihe = |d: &mut Drawing, y: &mut f32, texte: Vec<&str>, fett: bool| {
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

/// Aufbau für die Liste in der rechten Spalte. Der Hohlraum einer Decke richtet
/// sich nach der Unterkante im Plan, im Typ steht nur sein kleinstes Maß.
fn aufbauliste(a: &Aufbau) -> blattangaben::Aufbau {
    let schicht = |s: &Schicht| {
        let name = match s.hohl && a.art == Art::Deckenbekleidung {
            true if s.name.to_lowercase().contains("hohlraum") => format!("{}, mindestens", s.name),
            true => format!("Hohlraum, {}, mindestens", s.name),
            false => s.name.clone(),
        };
        blattangaben::Schicht { name, dicke: Some(s.mm / 1000.) }
    };
    blattangaben::Aufbau { kuerzel: a.kuerzel.clone(), name: a.titel.clone(), schichten: a.schichten.iter().map(schicht).collect() }
}
/// Schichtdicke in Millimetern, höchstens eine Nachkommastelle.
pub(super) fn dicke(mm: f64, stil: &Stil) -> String {
    let stellen = usize::from((mm - mm.round()).abs() > 0.04);
    crate::planbuch::blattarten::zahl(mm, stellen, stil.zahlen)
}

/// Ein Blatt im Aufbau.
pub(super) struct Blatt<'a> {
    pub v: &'a Vorlage<'a>,
    pub stil: Stil,
    pub kennung: Verzeichnis,
    pub bild: Drawing,
    pub offen: Vec<String>,
    pub angaben: Blattangaben,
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
            angaben: Blattangaben::default(),
            genannt: BTreeSet::new(),
            tabellen: Vec::new(),
            belegt: Vec::new(),
            null,
        }
    }
    pub fn at(&self, p: Pt) -> Pos2 {
        pos2(self.stil.mm(p.x - self.null.x), self.stil.mm(p.y - self.null.y))
    }
    fn modell(&self, p: Pos2) -> Pt {
        let m = f64::from(self.stil.mm(1.));
        Pt::new(f64::from(p.x) / m, f64::from(p.y) / m) + self.null
    }
    /// Meldet das Geschoss. Damit setzt der Blattaufbau Nordpfeil und
    /// Übersicht. Wände und Öffnungen bemaßt der Ausführungsgrundriss, hier
    /// gilt für die Prüfung allein `zu_messen`.
    pub fn grundriss(&mut self, ebene: usize) {
        let abbildung = Abbildung { null: self.at(Pt::default()), je_m: Vec2::splat(self.stil.mm(1.)) };
        self.angaben.grundriss = Some(Grundriss { ebene, abbildung, raeume: false });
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
    pub fn erklaeren(&mut self, gruppe: Gruppe, schluessel: &str, text: impl Into<String>, muster: impl FnOnce(&mut Drawing, &Stil)) {
        if self.angaben.legende.iter().all(|l| l.schluessel != schluessel) {
            let mut d = Drawing::default();
            muster(&mut d, &self.stil);
            self.angaben.legende.push(Legende::muster(gruppe, schluessel, text, d));
        }
    }
    pub fn kuerzel(&mut self, k: &str, text: impl Into<String>) {
        if self.angaben.legende.iter().all(|l| l.schluessel != k) {
            self.angaben.legende.push(Legende::kuerzel(k, text));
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
    /// Stempel in der Fläche: Zeilen, Mitte und Breite. Lange Zeilen brechen um,
    /// bis der Text in einen schmalen Raum passt, danach wird der Name kleiner.
    /// `mindest` ist die kleinste Breite, `unten` die Höhe der Zeichen darunter.
    pub fn einpassen(&self, f: &Flaeche, mitte: Pt, z: Vec<Zeile>, mindest: f32, unten: f32) -> (Vec<Zeile>, Pos2, f32) {
        let breite = |z: &[Zeile]| z.iter().map(|z| width(&z.text, z.groesse, z.fett)).fold(mindest, f32::max);
        let hoch = |z: &[Zeile]| z.iter().map(|z| z.groesse * 1.4).sum::<f32>() + unten;
        let natur = breite(&z);
        let raum = self.ringe(f).iter().map(|r| Rect::from_points(r).width() - 2.2).fold(0., f32::max);
        let umgebrochen = |weit: f32, klein: bool| -> Vec<Zeile> {
            let mut neu = Vec::new();
            for z in &z {
                let groesse = if klein { ANGABE } else { z.groesse };
                if width(&z.text, groesse, z.fett) <= weit {
                    neu.push(Zeile { text: z.text.clone(), groesse, fett: z.fett });
                } else {
                    let texte = umbrechen(&z.text, groesse, z.fett, weit);
                    neu.extend(texte.into_iter().map(|text| Zeile { text, groesse, fett: z.fett }));
                }
            }
            neu
        };
        for klein in [false, true] {
            for weit in [natur, raum, raum * 0.75, raum * 0.5] {
                let neu = umgebrochen(weit.max(1.), klein);
                let b = breite(&neu);
                if let Some(ort) = self.frei(f, mitte, vec2(b, hoch(&neu))) {
                    return (neu, ort, b);
                }
            }
        }
        // Kein Platz: umgebrochen in der Mitte, die Linien treten zurück.
        let neu = umgebrochen(raum.max(1.), true);
        let b = breite(&neu);
        let ort = self.stelle(f, mitte, vec2(b, hoch(&neu)));
        (neu, ort, b)
    }
    fn ringe(&self, f: &Flaeche) -> Vec<Vec<Pos2>> {
        f.iter().filter_map(|t| t.first()).map(|r| r.iter().map(|p| self.at(punkt(*p))).collect()).collect()
    }
    /// Freie Stelle für ein Feld in der Fläche. Reicht der Platz nicht, steht
    /// es möglichst in der Mitte.
    pub fn stelle(&self, f: &Flaeche, mitte: Pt, groesse: Vec2) -> Pos2 {
        self.frei(f, mitte, groesse).or_else(|| self.frei(f, mitte, groesse * 0.7)).unwrap_or_else(|| {
            let ringe = self.ringe(f);
            ringe.iter().max_by(|a, b| flaeche(a).total_cmp(&flaeche(b))).map_or(self.at(mitte), |r| schwerpunkt(r))
        })
    }
    fn frei(&self, f: &Flaeche, mitte: Pt, groesse: Vec2) -> Option<Pos2> {
        let ringe = self.ringe(f);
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
        gross.iter().find_map(|r| platz(r, mitte, groesse, &frei))
    }
    fn geschrieben(&self, k: &Kette, z: &Zahl, i: usize) -> Option<Mass> {
        let s = k.stationen();
        let wert = lesen(z, self.stil.schreibweise)? as f64 / 1000.;
        Some(Mass { wert, ort: k.ort(&self.stil, (s[i] + s[i + 1]) * 0.5) })
    }
    /// Zeichnet eine Maßkette entlang `r` und meldet sie der Prüfung. `teile`
    /// nennt Kanten mit ihrer Lage `p.x * r.x + p.y * r.y` in Metern.
    pub fn kette(&mut self, k: &Kette, r: Pt, name: impl Into<String>, teile: &[(f64, u32)]) {
        let Some(g) = k.zeichnen(&mut self.bild, &self.stil) else { return };
        let null = dot(self.modell(k.ort(&self.stil, 0.)), r);
        let station = |s: &f64| {
            let bei = null + s;
            Station { bei, teile: teile.iter().filter(|t| (t.0 - bei).abs() < 0.001).map(|t| t.1).collect() }
        };
        let stationen = k.stationen().iter().map(station).collect();
        let masse = g.zahlen.iter().enumerate().map(|(i, z)| self.geschrieben(k, z, i)).collect();
        self.angaben.ketten.push(blattangaben::Kette { name: name.into(), richtung: r, stationen, masse, gesamt: None });
    }
    /// Gesamtmaß zur zuletzt gezeichneten Kette.
    pub fn gesamt(&mut self, k: &Kette) {
        let Some(g) = k.zeichnen(&mut self.bild, &self.stil) else { return };
        let mass = g.zahlen.first().and_then(|z| self.geschrieben(k, z, 0));
        if let Some(letzte) = self.angaben.ketten.last_mut() {
            letzte.gesamt = mass;
        }
    }
    /// Meldet `p` als Stelle, die in Richtung `u` ein Maß braucht. Ohne Bauteil
    /// aus dem Grundriss bekommt sie eine eigene Nummer.
    pub fn messen(&mut self, p: Pt, u: Pt, was: &str, bauteil: Option<u32>) -> u32 {
        let teil = bauteil.unwrap_or(OHNE_BAUTEIL + self.angaben.zu_messen.len() as u32);
        let ziel = bauteil.zip(self.angaben.grundriss).map(|(id, g)| Ziel::Bauteil { ebene: g.ebene, id });
        let ort = self.at(p);
        self.angaben.zu_messen.push(Messstelle { was: was.into(), richtung: u, bei: dot(p, u), teil, ort, ziel });
        teil
    }
    /// Lichtes Maß von `p` bis zur nächsten Kante in Richtung `u` oder zurück.
    /// Die kürzere Seite gewinnt. `false` ohne Kante auf beiden Seiten. `was`
    /// benennt die Stelle in der Prüfung, etwa `Ablauf 1`.
    pub fn abstand(&mut self, kanten: &[(Pt, Pt)], p: Pt, u: Pt, schluessel: &str, was: &str, bauteil: Option<u32>) -> bool {
        let seiten = [u, u * -1.].map(|r| strahl(kanten, p, r).map(|t| (t, r)));
        let fund = seiten.into_iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0));
        if fund.is_some_and(|f| mm(f.0) == 0) {
            return true;
        }
        let teil = self.messen(p, u, was, bauteil);
        let Some((t, r)) = fund else { return false };
        let von = self.at(p + r * t);
        let zurueck = r * -1.;
        let k = Kette::neu(von, vek(zurueck), &[0., t], schluessel);
        self.kette(&k, zurueck, format!("{was}, Abstand"), &[(dot(p, zurueck), teil)]);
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
    /// Setzt Tabellen und Hinweise rechts neben die Zeichnung und gibt die
    /// genannten Aufbauten an den Blattaufbau weiter.
    pub fn fertig(mut self, hinweise: &[&str]) -> Zeichnung {
        for a in self.genannt.iter().filter_map(|k| self.kennung.finden(k)) {
            self.angaben.aufbauten.push(aufbauliste(a));
        }
        let mut bloecke = std::mem::take(&mut self.tabellen);
        if !hinweise.is_empty() {
            bloecke.push(hinweisblock(hinweise));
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
        Zeichnung { bild: self.bild, verweise: Vec::new(), offen: self.offen, angaben: self.angaben }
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

fn hinweisblock(hinweise: &[&str]) -> Drawing {
    let mut d = Drawing::default();
    d.text(0., RAUMNAME * 0.6, "Zu dieser Zeichnung", RAUMNAME, TINTE, true, -1);
    let mut y = RAUMNAME * 1.5;
    for h in hinweise {
        for t in umbrechen(h, ANGABE, false, 82.) {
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
