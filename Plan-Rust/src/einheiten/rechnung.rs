//! Flächen und Rauminhalt aus dem Modell. Reine Funktion ohne Seiteneffekt.
//!
//! Umrisse, Räume, Treppen, Lufträume und Dachflächen kommen aus ihren
//! Fachmodulen. Hier werden sie nur geschnitten und nach dem Profil gezählt.
use super::dachraum::{ab, Daecher, Stueck};
use super::profil::{posten_von, Beleg, Posten, Profil, Profilart};
use super::{zahl, Einheit, Flaechenart, Freiart, Freiflaeche, Nutzung, Wohnart};
use crate::baukoerper::{dach::an_waenden, Kind as Koerperart};
use crate::brandschutz::formen::{self, Formen};
use crate::detail::Book;
use crate::kern::{Doc, Kind, Pt};
use crate::raeume::Raum;
use crate::teilgeschoss::Art;
use std::collections::BTreeSet;

/// Ab dieser Fläche in m² wird ein nicht erkannter Raum gemeldet.
const UNERKANNT: f64 = 0.25;

/// Angerechnete Fläche. Was ohne Regel bleibt, steht getrennt.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Betrag {
    /// Wohnräume, nach Höhe angerechnet und ohne Faktor.
    pub wohnen: f64,
    /// Nebenräume und Freiflächen mit ihrem Anteil.
    pub neben: f64,
    /// Grundfläche ohne belegte Regel.
    pub offen: f64,
    /// Schwächster Beleg der angewandten Regeln.
    pub beleg: Option<Beleg>,
    /// Was offen ist, in Worten.
    pub gruende: BTreeSet<String>,
}
impl Betrag {
    fn merke(&mut self, b: Beleg) {
        self.beleg = Some(self.beleg.map_or(b, |a| a.max(b)));
    }
    /// Fläche mal Regelwert. Ohne Wert zählt die Fläche als offen.
    fn anteil(&mut self, p: &Profil, posten: Posten, flaeche: f64) -> f64 {
        if flaeche <= 1e-9 {
            return 0.;
        }
        let r = p.regel(posten);
        match r.wert {
            Some(w) => {
                self.merke(r.beleg);
                flaeche * w
            }
            None => {
                self.offen += flaeche;
                self.gruende.insert(posten.titel().to_owned());
                0.
            }
        }
    }
    fn plus(&mut self, o: &Self) {
        self.wohnen += o.wohnen;
        self.neben += o.neben;
        self.offen += o.offen;
        if let Some(b) = o.beleg {
            self.merke(b);
        }
        self.gruende.extend(o.gruende.iter().cloned());
    }
    /// Wohnräume mit Faktor und Nebenflächen.
    pub fn summe(&self, p: &Profil) -> f64 {
        self.wohnen * p.regel(Posten::Zuschlag).wert.unwrap_or(1.) + self.neben
    }
}

/// Grundfläche eines Raums nach lichter Höhe.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Zonen {
    pub voll: f64,
    pub teil: f64,
    pub niedrig: f64,
    /// Unter einer Schräge, für die das Profil keine Höhe nennt.
    pub ohne_regel: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raumwert {
    pub ebene: usize,
    /// Schlüssel aus dem Raumbuch.
    pub key: String,
    pub nummer: String,
    pub label: String,
    pub einheit: Option<u32>,
    pub art: Flaechenart,
    /// Einstufung von Hand, sonst Vorschlag aus dem Raumnamen.
    pub art_gesetzt: bool,
    pub wohnart: Wohnart,
    pub wohnart_gesetzt: bool,
    pub punkte: Vec<Pt>,
    pub mitte: Pt,
    /// Netto-Raumfläche.
    pub flaeche: f64,
    pub zonen: Zonen,
    pub wohn: Betrag,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Freiwert {
    pub ebene: usize,
    /// `platte/…` für eine freie Platte, `ruecksprung/…` für einen Rücksprung.
    pub key: String,
    pub label: String,
    pub einheit: Option<u32>,
    pub art: Option<Freiart>,
    pub form: Formen,
    pub mitte: Pt,
    pub flaeche: f64,
    pub wohn: Betrag,
}
impl Freiwert {
    /// Gewählte Art. Über einem Rücksprung liegt meist eine Terrasse.
    pub fn art_oder_vorschlag(&self) -> Freiart {
        let vorschlag = if self.key.starts_with("ruecksprung/") { Freiart::Terrasse } else { Freiart::Balkon };
        self.art.unwrap_or(vorschlag)
    }
}

/// Werte eines Geschosses. Ohne geschlossene Außenwand fehlen BGF, KGF und BRI.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Geschosswert {
    pub ebene: usize,
    pub name: String,
    pub bgf: Option<f64>,
    pub nrf: f64,
    pub nuf: f64,
    pub tf: f64,
    pub vf: f64,
    /// Balkone, Loggien und andere zugeordnete Freiflächen.
    pub frei: f64,
    pub bri: Option<f64>,
}
impl Geschosswert {
    pub fn kgf(&self) -> Option<f64> {
        self.bgf.map(|b| b - self.nrf)
    }
    fn zaehle(&mut self, art: Flaechenart, flaeche: f64) {
        match art {
            Flaechenart::Nutzung => self.nuf += flaeche,
            Flaechenart::Technik => self.tf += flaeche,
            Flaechenart::Verkehr => self.vf += flaeche,
            Flaechenart::Aussen => return,
        }
        self.nrf += flaeche;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Einheitwert {
    pub id: u32,
    pub titel: String,
    pub nutzung: Nutzung,
    pub lage: String,
    pub ebenen: BTreeSet<usize>,
    pub raeume: usize,
    pub nrf: f64,
    pub nuf: f64,
    pub tf: f64,
    pub vf: f64,
    pub frei: f64,
    pub wohn: Betrag,
    /// Ergebnis nach dem Profil. Nur bei Wohnnutzung.
    pub ergebnis: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ergebnis {
    pub raeume: Vec<Raumwert>,
    pub freie: Vec<Freiwert>,
    pub einheiten: Vec<Einheitwert>,
    pub geschosse: Vec<Geschosswert>,
    pub hinweise: Vec<String>,
    /// Name des Ergebnisses, etwa „Wohnfläche“.
    pub mass: String,
    /// Schlüssel des Wohnflächenprofils. Nur gleiche Regeln sind vergleichbar.
    pub regelwerk: String,
    pub wohnquelle: String,
    pub grundquelle: String,
}
impl Ergebnis {
    /// Summe über alle Geschosse. Fehlt ein Teil, fehlt auch die Summe.
    pub fn gebaeude(&self) -> Geschosswert {
        let summe = |f: fn(&Geschosswert) -> f64| self.geschosse.iter().map(f).sum::<f64>();
        Geschosswert {
            ebene: 0,
            name: "Gebäude".into(),
            bgf: self.geschosse.iter().map(|g| g.bgf).sum(),
            nrf: summe(|g| g.nrf),
            nuf: summe(|g| g.nuf),
            tf: summe(|g| g.tf),
            vf: summe(|g| g.vf),
            frei: summe(|g| g.frei),
            bri: self.geschosse.iter().map(|g| g.bri).sum(),
        }
    }
    pub fn einheit(&self, id: u32) -> Option<&Einheitwert> {
        self.einheiten.iter().find(|e| e.id == id)
    }
    /// Unterschiede je Einheit gegenüber einem früheren Stand.
    pub fn differenz(&self, vorher: &Self) -> Vec<Differenz> {
        let gleiche_regel = self.regelwerk == vorher.regelwerk;
        let mut out: Vec<Differenz> = self
            .einheiten
            .iter()
            .map(|e| {
                let alt = vorher.einheit(e.id);
                Differenz {
                    id: e.id,
                    titel: e.titel.clone(),
                    nrf: e.nrf - alt.map_or(0., |a| a.nrf),
                    ergebnis: match (alt.and_then(|a| a.ergebnis), e.ergebnis) {
                        (None, None) => None,
                        _ if !gleiche_regel => None,
                        (a, b) => Some(b.unwrap_or(0.) - a.unwrap_or(0.)),
                    },
                }
            })
            .collect();
        for a in vorher.einheiten.iter().filter(|a| self.einheit(a.id).is_none()) {
            out.push(Differenz {
                id: a.id,
                titel: a.titel.clone(),
                nrf: -a.nrf,
                ergebnis: a.ergebnis.filter(|_| gleiche_regel).map(|v| -v),
            });
        }
        out.retain(Differenz::merklich);
        out
    }
}
/// Änderung einer Einheit in m².
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Differenz {
    pub id: u32,
    pub titel: String,
    pub nrf: f64,
    pub ergebnis: Option<f64>,
}
impl Differenz {
    fn merklich(&self) -> bool {
        self.nrf.abs() >= 5e-3 || self.ergebnis.is_some_and(|v| v.abs() >= 5e-3)
    }
}

// ---- Vorschläge aus dem Raumnamen ----

fn enthaelt(text: &str, worte: &[&str]) -> bool {
    worte.iter().any(|w| text.contains(w))
}
/// Vorschlag aus Name und Nutzung in Kleinbuchstaben. Ohne passenden Begriff
/// Nutzungsfläche.
fn vorschlag_flaeche(text: &str) -> Flaechenart {
    const TECHNIK: [&str; 7] =
        ["technik", "heizraum", "heizungsraum", "hausanschluss", "elektroraum", "lüftungszentrale", "maschinenraum"];
    const VERKEHR: [&str; 9] =
        ["flur", "diele", "treppe", "aufzug", "eingang", "windfang", "korridor", "schleuse", "laubengang"];
    if enthaelt(text, &TECHNIK) {
        Flaechenart::Technik
    } else if enthaelt(text, &VERKEHR) {
        Flaechenart::Verkehr
    } else {
        Flaechenart::Nutzung
    }
}
fn vorschlag_wohnen(text: &str) -> Wohnart {
    const ZUBEHOER: [&str; 6] =
        ["waschküche", "trockenraum", "heizraum", "heizungsraum", "hausanschluss", "technikraum"];
    if enthaelt(text, &ZUBEHOER) {
        Wohnart::Zubehoer
    } else if enthaelt(text, &["garage"]) {
        Wohnart::Garage
    } else if enthaelt(text, &["dachboden", "spitzboden"]) {
        Wohnart::Dachboden
    } else if enthaelt(text, &["keller"]) {
        Wohnart::Keller
    } else if enthaelt(text, &["schwimmbad", "schwimmhalle"]) {
        Wohnart::Schwimmbad
    } else {
        Wohnart::Wohnraum
    }
}

// ---- Geometrie eines Geschosses ----

fn vereinigung(konturen: impl IntoIterator<Item = Formen>) -> Formen {
    konturen.into_iter().fold(Vec::new(), |a, b| formen::vereint(&a, &b))
}

struct Ebene<'a> {
    ix: usize,
    name: String,
    raeume: Vec<Raum>,
    z: f64,
    licht: f64,
    waende: bool,
    /// Außenkante der Außenwände ohne Rücksprünge. `None` ohne Hülle.
    huelle: Option<Formen>,
    /// Hülle auf den Wandachsen. Platten reichen bis hierher.
    achsen: Formen,
    /// Decke über dem Geschoss.
    decke: Option<Formen>,
    luftraum: Formen,
    ruecksprung: Formen,
    schacht: Formen,
    loecher: Formen,
    laeufe: Formen,
    stuetzen: Vec<Formen>,
    /// BIM-47: Schornsteine, die im Geschoss stehen.
    zuege: Vec<Formen>,
    book: &'a Book,
}

/// Hüllen des Geschosses. Mehrere getrennte Baukörper ergeben mehrere Hüllen.
fn huellen(doc: &Doc, raeume: &[Raum]) -> Vec<Vec<Pt>> {
    if let Ok(eine) = crate::platte::umriss(doc) {
        return vec![eine];
    }
    let achsen = vereinigung(raeume.iter().map(|r| formen::aus(&r.achsen)));
    achsen.iter().filter_map(|f| f.first()).map(formen::punkte).collect()
}

impl<'a> Ebene<'a> {
    fn neu(doc: &Doc, book: &'a Book, ix: usize) -> Self {
        let raeume = crate::raeume::im_modell(doc, book);
        let haus = book.house.as_ref();
        let achsen = huellen(doc, &raeume);
        let bereich = |arten: &[Art]| {
            let hier = book.teilebenen.bereiche.values().filter(|b| b.offen_auf(ix) && arten.contains(&b.art));
            vereinigung(hier.map(|b| formen::aus(&b.kontur)))
        };
        let ruecksprung = bereich(&[Art::Ruecksprung]);
        // Lässt sich eine Hülle nicht versetzen, fehlt der ganze Wert.
        let flucht = |a: &Vec<Pt>| {
            // BIM-48: An einer Wandform folgt die Hülle der wirklichen Außenseite.
            crate::raeume::aussenflucht(doc, book, a).unwrap_or_else(|| an_waenden(doc, a.clone()).ok())
        };
        let aussen: Option<Vec<Formen>> = achsen.iter().map(|a| flucht(a).map(|k| formen::aus(&k))).collect();
        let achsen: Vec<Vec<Pt>> =
            achsen.into_iter().map(|a| crate::baukoerper::wandform::rand::gebogen(doc, book, a)).collect();
        let huelle =
            aussen.map(|a| vereinigung(a)).filter(|h| !h.is_empty()).map(|h| formen::ohne(&h, &ruecksprung));
        let laeufe = haus.map_or_else(Vec::new, |h| {
            vereinigung(h.laeufe(ix).filter(|s| s.rises > 3).map(|s| {
                if s.gerade() {
                    formen::rechteck(s.bounds())
                } else {
                    vereinigung(s.stufen().iter().map(|t| formen::aus(&t.ecken)))
                }
            }))
        });
        let waende = || doc.items.iter().filter(|i| i.kind == Kind::Wall);
        Self {
            ix,
            name: book.level_name(ix),
            z: haus.map_or(0., |h| h.z(ix)),
            licht: haus.map_or_else(|| waende().map(|i| i.height).fold(0., f64::max), |h| h.levels[ix].clear),
            waende: waende().next().is_some(),
            achsen: vereinigung(achsen.iter().map(|a| formen::aus(a))),
            huelle,
            decke: haus.map(|h| formen::aus(&h.levels.get(ix + 1).map_or(&h.roof, |l| &l.plate).outline)),
            luftraum: bereich(&[Art::Luftraum, Art::Rampe]),
            schacht: bereich(&[Art::Schacht]),
            loecher: haus.map_or_else(Vec::new, |h| vereinigung(h.loecher(ix).into_iter().map(formen::rechteck))),
            laeufe,
            stuetzen: book
                .tragwerk
                .stuetzen
                .values()
                .filter(|s| s.ebene == ix)
                .map(|s| formen::aus(&s.kontur()))
                .collect(),
            zuege: crate::schornstein::oeffnung::im_geschoss(book, ix).iter().map(|k| formen::aus(k)).collect(),
            ruecksprung,
            raeume,
            book,
        }
    }
    /// Fläche, von der Lufträume und Treppenöffnungen nur mit ihrem Anteil zählen.
    fn mit_anteilen(&self, f: &Formen, grund: &Profil) -> f64 {
        let ohne = |p: Posten| 1. - grund.regel(p).wert.unwrap_or(0.);
        let luft = formen::schnitt(f, &self.luftraum);
        let loch = formen::ohne(&formen::schnitt(f, &self.loecher), &self.luftraum);
        let ab = formen::flaeche(&luft) * ohne(Posten::Luftraum) + formen::flaeche(&loch) * ohne(Posten::Treppenoeffnung);
        (formen::flaeche(f) - ab).max(0.)
    }
    /// Raumfläche ohne Schächte, Rücksprünge, Stützen und Schornsteine.
    fn raumflaeche(&self, punkte: &[Pt]) -> Formen {
        let mut f = formen::ohne(&formen::aus(punkte), &self.schacht);
        f = formen::ohne(&f, &self.ruecksprung);
        for s in self.stuetzen.iter().chain(&self.zuege) {
            f = formen::ohne(&f, s);
        }
        f
    }
    /// Fläche nach oberer Begrenzung, je Bodenhöhe mit ihrer lichten Höhe.
    /// Teilgeschosse haben ihren eigenen Fußboden.
    fn hoehenstuecke(&self, f: &Formen, daecher: &Daecher) -> Vec<(Vec<Stueck>, f64)> {
        let mut rest = f.clone();
        let mut out = Vec::new();
        for t in self.book.teilebenen.teile_auf(self.ix) {
            let kontur = formen::aus(&t.kontur);
            let hier = formen::schnitt(&rest, &kontur);
            if !hier.is_empty() {
                rest = formen::ohne(&rest, &kontur);
                let licht = self.licht - t.versatz;
                out.push((daecher.raum(&hier, self.z + t.versatz, licht, self.decke.as_ref()), licht));
            }
        }
        out.push((daecher.raum(&rest, self.z, self.licht, self.decke.as_ref()), self.licht));
        out
    }
}

/// PLN-08: Dachflächen des Projekts für die Frage, ob ein Raum überall
/// dieselbe lichte Höhe hat.
pub(crate) struct Raumhoehen<'a> {
    daecher: Daecher,
    book: &'a Book,
}
impl<'a> Raumhoehen<'a> {
    pub fn neu(book: &'a Book) -> Self {
        let z: Vec<f64> = book.house.as_ref().map_or(vec![0.], |h| (0..h.levels.len()).map(|i| h.z(i)).collect());
        Self { daecher: Daecher::aus(book, &z), book }
    }
    /// Lichte Höhe zwischen `boden` und `oben`, beide über Projektnull.
    /// `decke` ist die Unterkante der Rohdecke. Der Fehler nennt den Grund,
    /// warum es keine einheitliche Höhe gibt.
    pub fn licht(&self, ix: usize, f: &Formen, boden: f64, oben: f64, decke: f64) -> Result<f64, String> {
        if let Some(e) = self.daecher.fehler.first() {
            return Err(e.clone());
        }
        let platte = self.book.house.as_ref().map(|h| {
            formen::aus(&h.levels.get(ix + 1).map_or(&h.roof, |l| &l.plate).outline)
        });
        let stuecke = self.daecher.raum(f, boden, decke - boden, platte.as_ref());
        if super::dachraum::einheitlich(&stuecke, formen::flaeche(f), oben - boden) {
            Ok(oben - boden)
        } else {
            Err("Der Raum reicht bis unter das Dach und hat keine einheitliche Höhe.".into())
        }
    }
}

fn zonen(stuecke: &[(Vec<Stueck>, f64)], gesamt: f64, p: &Profil) -> Zonen {
    let ab_alle = |h: f64| stuecke.iter().map(|(s, _)| ab(s, h)).sum::<f64>().min(gesamt);
    match p.regel(Posten::HoeheVoll).wert {
        Some(voll) => {
            let v = ab_alle(voll);
            let t = p.regel(Posten::HoeheTeil).wert.map_or(v, ab_alle).max(v);
            Zonen { voll: v, teil: t - v, niedrig: gesamt - t, ohne_regel: 0. }
        }
        // Ohne Höhenregel gilt nur die volle Geschosshöhe als unstrittig.
        None => {
            let v = stuecke.iter().map(|(s, licht)| ab(s, *licht)).sum::<f64>().min(gesamt);
            Zonen { voll: v, ohne_regel: gesamt - v, ..Default::default() }
        }
    }
}

/// Raum nach dem Wohnflächenprofil.
fn wohnbetrag(e: &Ebene, daecher: &Daecher, punkte: &[Pt], art: Wohnart, p: &Profil) -> (Zonen, Betrag) {
    let mut b = Betrag::default();
    // Lufträume und Treppenöffnungen haben keinen Boden.
    let mut f = formen::ohne(&formen::aus(punkte), &e.schacht);
    for weg in [&e.ruecksprung, &e.luftraum, &e.loecher] {
        f = formen::ohne(&f, weg);
    }
    let treppe = formen::flaeche(&formen::schnitt(&f, &e.laeufe));
    f = formen::ohne(&f, &e.laeufe);
    // Schornsteine stehen in derselben Regel wie Pfeiler und Säulen (BIM-47).
    let stuetzen = e.stuetzen.iter().map(|s| (s, "Fläche von Stützen"));
    for (s, grund) in stuetzen.chain(e.zuege.iter().map(|s| (s, "Fläche von Schornsteinen"))) {
        let hier = formen::flaeche(&formen::schnitt(&f, s));
        if hier <= 0. {
            continue;
        }
        match p.regel(Posten::Pfeiler).wert {
            Some(ab) if formen::flaeche(s) <= ab => {}
            Some(_) => f = formen::ohne(&f, s),
            None => {
                f = formen::ohne(&f, s);
                b.offen += hier;
                b.gruende.insert(grund.into());
            }
        }
    }
    let gesamt = formen::flaeche(&f);
    let stuecke = e.hoehenstuecke(&f, daecher);
    let z = zonen(&stuecke, gesamt, p);
    let nach_hoehe = |b: &mut Betrag| {
        if z.voll > 1e-9 && p.regel(Posten::HoeheVoll).wert.is_some() {
            b.merke(p.regel(Posten::HoeheVoll).beleg);
        }
        if z.ohne_regel > 1e-9 {
            b.offen += z.ohne_regel;
            b.gruende.insert("Fläche unter der Schräge".into());
        }
        z.voll
            + b.anteil(p, Posten::AnteilTeil, z.teil)
            + b.anteil(p, Posten::AnteilNiedrig, z.niedrig)
            + b.anteil(p, Posten::Treppe, treppe)
    };
    match (art, posten_von(art)) {
        (Wohnart::Wintergarten | Wohnart::Schwimmbad, Some(posten)) => {
            let v = nach_hoehe(&mut b);
            b.neben = b.anteil(p, posten, v);
        }
        (_, Some(posten)) => {
            let mut v = gesamt;
            if let (Wohnart::Dachboden, Some(h)) = (art, p.regel(Posten::DachbodenHoehe).wert) {
                v = stuecke.iter().map(|(s, _)| ab(s, h)).sum::<f64>().min(gesamt);
            }
            b.neben = b.anteil(p, posten, v);
        }
        (_, None) => {
            b.wohnen = nach_hoehe(&mut b);
            if b.wohnen > 1e-9 {
                b.merke(p.regel(Posten::Zuschlag).beleg);
            }
        }
    }
    (z, b)
}

fn freibetrag(flaeche: f64, f: &Freiflaeche, p: &Profil) -> Betrag {
    let mut b = Betrag::default();
    match f.anteil {
        Some(a) => {
            b.neben = flaeche * a;
            b.merke(Beleg::Eigen);
        }
        None => b.neben = b.anteil(p, Posten::from(f.art), flaeche),
    }
    b
}

/// Freie Platten und Rücksprünge, die als Balkon oder Terrasse dienen können.
fn freiflaechen(book: &Book, ebenen: &[Ebene], p: &Profil) -> Vec<Freiwert> {
    let platten = book.volumes.bodies.iter().filter(|b| b.kind == Koerperart::Slab).filter_map(|b| {
        let oeffnungen = vereinigung(b.cuts.iter().map(|c| {
            if c.form.is_empty() {
                formen::rechteck((c.lo, c.hi))
            } else {
                formen::aus(&c.form)
            }
        }));
        let form = formen::ohne(&formen::aus(&b.ring), &oeffnungen);
        Some((b.ix(book)?, format!("platte/{}", b.id), b.label.clone(), form))
    });
    let bereiche = book.teilebenen.bereiche.values().filter(|b| b.art == Art::Ruecksprung);
    // Die Terrasse liegt auf dem Geschoss unter dem Rücksprung und zählt im
    // zurückgesetzten Geschoss. Was über das Haus hinausragt, ist keine Fläche.
    let bereiche = bereiche.map(|b| {
        let darunter = ebenen.get(b.ebene).and_then(|e| e.huelle.as_ref());
        let kontur = formen::aus(&b.kontur);
        let form = darunter.map_or_else(Vec::new, |h| formen::schnitt(&kontur, h));
        (b.ebene + 1, format!("ruecksprung/{}", b.id), b.oeffnung(), form)
    });
    platten
        .chain(bereiche)
        .filter_map(|(ebene, key, label, form)| {
            // Der Teil im Gebäude zählt schon als Raum oder Wand.
            let form = match &ebenen.get(ebene)?.huelle {
                Some(h) => formen::ohne(&form, h),
                None => form,
            };
            let flaeche = formen::flaeche(&form);
            let einheit = book.einheiten.einheit_der_freiflaeche(&key);
            if flaeche < 0.01 && einheit.is_none() {
                return None;
            }
            let angabe = einheit.and_then(|id| book.einheiten.liste.get(&id)?.freiflaechen.get(&key));
            Some(Freiwert {
                ebene,
                label,
                einheit,
                art: angabe.map(|a| a.art),
                mitte: form.first().map_or(Pt::new(0., 0.), |f| formen::innenpunkt(f)),
                flaeche,
                wohn: angabe.map_or_else(Betrag::default, |a| freibetrag(flaeche, a, p)),
                form,
                key,
            })
        })
        .collect()
}

/// Rauminhalt eines Geschosses von der Unterseite seiner Platte bis zur
/// Unterseite der nächsten oder bis zur Dachhaut. `hoefe` zählt nicht mit.
fn rauminhalt(
    ebenen: &[Ebene],
    i: usize,
    hoefe: &Formen,
    daecher: &Daecher,
    hinweise: &mut Vec<String>,
) -> Option<f64> {
    let e = &ebenen[i];
    let h = e.book.house.as_ref()?;
    let grund = formen::ohne(e.huelle.as_ref()?, hoefe);
    let darueber = ebenen.get(i + 1).and_then(|o| o.huelle.clone()).unwrap_or_default();
    let unter = formen::flaeche(&formen::schnitt(&grund, &darueber));
    let frei = formen::ohne(&grund, &darueber);
    let decke = h.levels.get(i + 1).map_or(&h.roof, |l| &l.plate);
    let umriss = formen::aus(&decke.outline);
    // Die Platte endet auf der Wandachse. Der Rand darüber hinaus gehört zur Wand.
    let ohne_decke = |f: &Formen| formen::ohne(&formen::schnitt(f, &e.achsen), &umriss);
    // Neben einem zurückgesetzten Obergeschoss endet der Inhalt auf dessen
    // Platte, im obersten Geschoss zuerst am Dach.
    let (terrasse, fuer_dach) = if i + 1 < h.levels.len() {
        let offen = ohne_decke(&frei);
        (formen::flaeche(&frei) - formen::flaeche(&offen), offen)
    } else {
        (0., frei)
    };
    let (bis_dach, ohne_dach) = daecher.bis_dachhaut(&fuer_dach, e.z);
    let luecke = formen::flaeche(&ohne_decke(&ohne_dach));
    let gedeckt = terrasse + formen::flaeche(&ohne_dach) - luecke;
    if luecke > UNERKANNT {
        hinweise.push(format!(
            "{}: Über {} m² liegt weder eine Decke noch ein Dach. Der Rauminhalt endet dort an der lichten Höhe. Dach oder Decke ergänzen.",
            e.name,
            zahl(luecke, 2)
        ));
    }
    Some(
        formen::flaeche(&grund) * h.levels[i].plate.depth()
            + (unter + gedeckt + luecke) * e.licht
            + gedeckt * decke.depth()
            + bis_dach,
    )
}

/// Rechnet alle Räume, Einheiten und Geschosse.
pub(crate) fn rechnen(doc: &Doc, book: &Book) -> Ergebnis {
    let angaben = &book.einheiten;
    let wohn = angaben.profil(Profilart::Wohnflaeche);
    let grund = angaben.profil(Profilart::Grundflaeche);
    let haus = book.house.as_ref();
    let anzahl = haus.map_or(1, |h| h.levels.len());
    let ebenen: Vec<Ebene> = (0..anzahl).map(|i| Ebene::neu(haus.map_or(doc, |h| h.doc(doc, i)), book, i)).collect();
    let daecher = Daecher::aus(book, &ebenen.iter().map(|e| e.z).collect::<Vec<_>>());
    let herkunft = |p: &Profil| format!("{} · {}", p.quelle, p.stand);
    let mut out = Ergebnis {
        mass: wohn.ergebnis.clone(),
        regelwerk: wohn.schluessel.clone(),
        wohnquelle: herkunft(wohn),
        grundquelle: herkunft(grund),
        hinweise: daecher.fehler.clone(),
        freie: freiflaechen(book, &ebenen, wohn),
        ..Default::default()
    };
    for (i, e) in ebenen.iter().enumerate() {
        let mut g = Geschosswert { ebene: i, name: e.name.clone(), ..Default::default() };
        let mut hoefe: Formen = Vec::new();
        for (r, s) in e.raeume.iter().zip(crate::raumdaten::stamps(book, i, &e.raeume)) {
            let text = format!("{} {}", s.info.name, s.info.usage).to_lowercase();
            let gesetzt = angaben.raumarten.get(&s.key).copied().unwrap_or_default();
            let art = gesetzt.flaeche.unwrap_or_else(|| vorschlag_flaeche(&text));
            let wohnart = gesetzt.wohnen.unwrap_or_else(|| vorschlag_wohnen(&text));
            let label = s.info.label();
            if !r.innen {
                out.hinweise.push(format!(
                    "{}, {label}: Die Innenkanten der Wände sind nicht eindeutig. Gerechnet wird bis zur Wandachse. Wandanschlüsse prüfen.",
                    e.name
                ));
            }
            let flaeche = if art == Flaechenart::Aussen {
                hoefe = formen::vereint(&hoefe, &formen::aus(&r.punkte));
                0.
            } else {
                e.mit_anteilen(&e.raumflaeche(&r.punkte), grund)
            };
            g.zaehle(art, flaeche);
            let einheit = angaben.einheit_von(&s.key);
            let wohnt = einheit.and_then(|id| angaben.liste.get(&id)).is_some_and(|x| x.nutzung == Nutzung::Wohnen);
            let (zonen, betrag) = if wohnt && art != Flaechenart::Aussen {
                wohnbetrag(e, &daecher, &r.punkte, wohnart, wohn)
            } else {
                Default::default()
            };
            out.raeume.push(Raumwert {
                ebene: i,
                key: s.key,
                nummer: s.info.number,
                label,
                einheit,
                art,
                art_gesetzt: gesetzt.flaeche.is_some(),
                wohnart,
                wohnart_gesetzt: gesetzt.wohnen.is_some(),
                punkte: r.punkte.clone(),
                mitte: r.mitte,
                flaeche,
                zonen,
                wohn: betrag,
            });
        }
        g.bgf = e.huelle.as_ref().map(|h| e.mit_anteilen(&formen::ohne(h, &hoefe), grund));
        if g.bgf.is_none() && e.waende {
            out.hinweise.push(format!(
                "{}: Die Außenwand ist nicht geschlossen. Brutto-Grundfläche, Konstruktionsfläche und Rauminhalt fehlen. Wandenden verbinden.",
                e.name
            ));
        }
        let unerkannt = formen::flaeche(&e.achsen) - e.raeume.iter().map(|r| crate::platte::flaeche(r.achszug())).sum::<f64>();
        if g.bgf.is_some() && unerkannt > UNERKANNT {
            out.hinweise.push(format!(
                "{}: {} m² liegen in der Hülle, aber in keinem erkannten Raum. Sie stehen in der Konstruktionsfläche. Oft umschließt ein Raum einen freien Kern, eine Verbindungswand hilft.",
                e.name,
                zahl(unerkannt, 2)
            ));
        }
        g.bri = rauminhalt(&ebenen, i, &hoefe, &daecher, &mut out.hinweise);
        g.frei = out.freie.iter().filter(|f| f.ebene == i && f.einheit.is_some()).map(|f| f.flaeche).sum();
        out.geschosse.push(g);
    }
    if haus.is_none() && out.geschosse.iter().any(|g| g.bgf.is_some()) {
        out.hinweise
            .push("Ohne Gebäude fehlen Decken und Dach. Der Rauminhalt folgt, sobald das Gebäude angelegt ist.".into());
    }
    for x in angaben.liste.values() {
        for (key, name) in &x.raeume {
            if !out.raeume.iter().any(|r| r.key == *key) {
                out.hinweise.push(format!(
                    "{}: Der Raum {name} fehlt im Modell. Er wurde geteilt, geöffnet oder gelöscht. Neuen Raum zuordnen oder den Eintrag lösen.",
                    x.titel()
                ));
            }
        }
        for (key, f) in &x.freiflaechen {
            let hoechstens = wohn.regel(Posten::from(f.art)).hoechstens;
            if let (Some(a), Some(h)) = (f.anteil, hoechstens) {
                if a > h {
                    out.hinweise.push(format!(
                        "{}: Der eigene Anteil für {} liegt mit {} % über dem Höchstwert von {} % im gewählten Profil. Anteil anpassen.",
                        x.titel(),
                        f.art.titel(),
                        zahl(a * 100., 0),
                        zahl(h * 100., 0)
                    ));
                }
            }
            if !out.freie.iter().any(|f| f.key == *key) {
                out.hinweise.push(format!(
                    "{}: Eine zugeordnete Freifläche fehlt im Modell. Neue Platte zuordnen oder den Eintrag lösen.",
                    x.titel()
                ));
            }
        }
        let wert = einheitwert(x, &ebenen, &out.raeume, &out.freie, wohn);
        out.einheiten.push(wert);
    }
    out
}

fn einheitwert(x: &Einheit, ebenen: &[Ebene], raeume: &[Raumwert], freie: &[Freiwert], p: &Profil) -> Einheitwert {
    let mut g = Geschosswert::default();
    let mut wohn = Betrag::default();
    let mut wo = BTreeSet::new();
    let mut n = 0;
    for r in raeume.iter().filter(|r| r.einheit == Some(x.id)) {
        g.zaehle(r.art, r.flaeche);
        wohn.plus(&r.wohn);
        wo.insert(r.ebene);
        n += 1;
    }
    let mut frei = 0.;
    for f in freie.iter().filter(|f| f.einheit == Some(x.id)) {
        frei += f.flaeche;
        wohn.plus(&f.wohn);
    }
    let lage = if x.lage.is_empty() {
        wo.iter().map(|i| ebenen[*i].name.as_str()).collect::<Vec<_>>().join(", ")
    } else {
        x.lage.clone()
    };
    let wohnt = x.nutzung == Nutzung::Wohnen;
    Einheitwert {
        id: x.id,
        titel: x.titel(),
        nutzung: x.nutzung,
        lage,
        ebenen: wo,
        raeume: n,
        nrf: g.nrf,
        nuf: g.nuf,
        tf: g.tf,
        vf: g.vf,
        frei,
        ergebnis: wohnt.then(|| wohn.summe(p)),
        wohn: if wohnt { wohn } else { Betrag::default() },
    }
}
