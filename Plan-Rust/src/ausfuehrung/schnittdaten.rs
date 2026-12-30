//! PLN-14 · Angaben eines Ausführungsschnitts. Hier stehen Werte, gezeichnet
//! wird in [`super::schnitt`]. Lagen zählen in Metern ab dem Anfang der
//! Schnittlinie, Höhen über ±0,00.
//!
//! Jede Höhe kommt aus dem Modell, keine aus der Zeichnung. Fehlt eine Angabe,
//! steht sie in [`Schnittdaten::offen`].
use super::kennung::{Art, Bauteil, Verzeichnis};
use super::oeffnung::{self, Oeffnung};
use super::rohbau::Rohbau;
use super::schraffur::Baustoff;
use crate::ausbau::geometrie as raumbau;
use crate::baukoerper::dach::{daecher, rand, wand, Dach};
use crate::baukoerper::Span;
use crate::detail::Book;
use crate::gelaende::erdarbeit::hanghaus::formen::koordination::{Oberflaeche, Zuege};
use crate::kern::{Doc, Kind, Pt};
use crate::platte;
use crate::querschnitt::Axis;
use crate::schnitt::{berechne, Profil};
use crate::schnittbild::ausfuehrung as geschnitten;
use crate::stuetze::{self, Schraffur};

/// Höhen eines Geschosses.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Geschoss {
    pub ix: usize,
    pub name: String,
    pub okff: f64,
    pub okrd: f64,
    /// Unterkante der eigenen Platte.
    pub uk_platte: f64,
    /// Unterkante der Rohdecke darüber.
    pub ukd: f64,
    /// Rohdecke und Fußbodenaufbau über dem Geschoss.
    pub rohdecke: f64,
    pub aufbau: f64,
    /// Lichte Höhe von Fertigfußboden bis Unterkante Rohdecke.
    pub licht: f64,
    /// Bis zum nächsten Fertigfußboden, im obersten Geschoss bis OK Dachplatte.
    pub hoehe: f64,
    /// Die Schnittlinie trifft das Geschoss.
    pub getroffen: bool,
}
impl Geschoss {
    pub fn licht_roh(&self) -> f64 {
        self.ukd - self.okrd
    }
    /// Oberkante der Rohdecke darüber.
    pub fn okrd_darueber(&self) -> f64 {
        self.ukd + self.rohdecke
    }
}

/// Ein Raum in der Schnittlinie.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raumfeld {
    pub geschoss: usize,
    pub x: [f64; 2],
    pub nummer: String,
    pub name: String,
    pub okff: f64,
    pub ukfd: f64,
    /// Abhängung mit Bekleidung unter der Rohdecke.
    pub abhaengung: f64,
    /// Fußbodenaufbau des Raums gegenüber der Zone der Geschossplatte.
    pub versatz: f64,
    /// Breitester Bereich mit Decke darüber. Ohne ihn gibt es keine lichte Höhe.
    pub decke: Option<[f64; 2]>,
    /// Längster Abschnitt mit Fußboden. Über einem Treppenloch ist keiner.
    pub fussboden: Option<[f64; 2]>,
    /// Kürzel der Aufbauten.
    pub boden: Option<String>,
    pub rohdecke: Option<String>,
    pub bekleidung: Option<String>,
}
impl Raumfeld {
    pub fn licht(&self) -> f64 {
        self.ukfd - self.okff
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wandschnitt {
    pub geschoss: usize,
    pub wand: u32,
    /// Ganze Dicke im Schnitt.
    pub x: [f64; 2],
    /// Rohbaukanten. `None` bei einer Glaswand oder einer gebogenen Wand.
    pub kern: Option<[f64; 2]>,
    pub aussen: bool,
    /// Die Linie läuft in der Wand entlang.
    pub laengs: bool,
    pub kuerzel: Option<String>,
}

/// Geschnittene Öffnung mit absoluten Höhen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Oeffnungsschnitt {
    pub geschoss: usize,
    pub o: Oeffnung,
    pub x: [f64; 2],
    pub aussen: bool,
    pub aussen_links: bool,
    pub unten: f64,
    pub oben: f64,
    /// Sturz bis Unterkante Rohdecke.
    pub sturz: f64,
}

/// Kleinster lotrechter Abstand über einem Auftritt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Durchgang {
    pub x: f64,
    pub von: f64,
    pub bis: f64,
}
impl Durchgang {
    pub fn hoehe(&self) -> f64 {
        self.bis - self.von
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Treppenschnitt {
    pub name: String,
    pub bauart: crate::treppe::form::Bauart,
    pub steigungen: usize,
    pub steigung: f64,
    pub auftritt: f64,
    pub stufen: Vec<geschnitten::Stufe>,
    pub durchgang: Option<Durchgang>,
}
impl Treppenschnitt {
    pub fn podeste(&self) -> impl Iterator<Item = &geschnitten::Stufe> {
        self.stufen.iter().filter(|s| s.podest)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Dachdaten {
    pub name: String,
    pub traufe: f64,
    pub first: f64,
    pub neigung: f64,
    pub flach: bool,
    /// Oberkante der Attika.
    pub attika: Option<f64>,
    pub kuerzel: Option<String>,
    /// OK Dachplatte und Unterkante Dachaufbau in der Außenwandflucht. `None`
    /// ohne Dachplatte unter dem Dach.
    pub kniestock: Option<[f64; 2]>,
    /// Geschnittene Flächen als x0, x1, z0, z1.
    pub flaechen: Vec<[f64; 4]>,
}
impl Dachdaten {
    pub fn kniestockhoehe(&self) -> Option<f64> {
        self.kniestock.map(|k| k[1] - k[0])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fundament {
    pub name: String,
    pub x: [f64; 2],
    pub ok: f64,
    pub uk: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tragteil {
    pub geschoss: usize,
    pub kennung: String,
    pub querschnitt: String,
    pub traeger: bool,
    pub x: [f64; 2],
    pub ok: f64,
    pub uk: f64,
    pub stoff: Option<Baustoff>,
}

/// Gelände entlang der Linie, Höhen über ±0,00.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Gelaende {
    pub bestand: Zuege,
    /// Nur wenn das Projekt eine eigene Planung hat.
    pub planung: Option<Zuege>,
}
impl Gelaende {
    /// Das Gelände, an dem gebaut wird.
    pub fn massgebend(&self) -> &Zuege {
        self.planung.as_ref().unwrap_or(&self.bestand)
    }
}
pub(crate) fn hoehe_an(z: &Zuege, x: f64) -> Option<f64> {
    z.iter().flat_map(|z| z.windows(2)).find(|w| w[0][0] - 1e-9 <= x && x <= w[1][0] + 1e-9).map(|w| {
        let d = w[1][0] - w[0][0];
        if d < 1e-9 { w[0][1] } else { w[0][1] + (w[1][1] - w[0][1]) * (x - w[0][0]) / d }
    })
}

/// Bauteil, von dem das Modell nur Umriss und Farbe kennt.
#[derive(Clone, Debug)]
pub(crate) struct Umriss {
    pub ecken: Vec<[f64; 2]>,
    pub stoff: Option<Baustoff>,
}

/// Kante hinter der Schnittebene.
pub(crate) type Kante = [[f64; 2]; 2];

pub(crate) struct Schnittdaten {
    pub linie: Axis,
    pub laenge: f64,
    pub profile: Vec<Profil>,
    pub geschosse: Vec<Geschoss>,
    pub raeume: Vec<Raumfeld>,
    pub waende: Vec<Wandschnitt>,
    pub oeffnungen: Vec<Oeffnungsschnitt>,
    pub treppen: Vec<Treppenschnitt>,
    pub daecher: Vec<Dachdaten>,
    pub fundamente: Vec<Fundament>,
    pub tragteile: Vec<Tragteil>,
    pub gelaende: Option<Gelaende>,
    /// Bodenplatten und andere Körper ohne Dächer und Fundamente.
    pub koerper: Vec<Span>,
    pub umrisse: Vec<Umriss>,
    pub hintergrund: Vec<Kante>,
    pub aufbauten: Verzeichnis,
    /// OK Dachplatte, wenn es eine gibt.
    pub dachplatte: Option<f64>,
    pub offen: Vec<String>,
}

fn ueberlappt(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[1].min(b[1]) - a[0].max(b[0])
}
fn dazu(offen: &mut Vec<String>, text: impl Into<String>) {
    let text = text.into();
    if !offen.contains(&text) {
        offen.push(text);
    }
}

/// Höhen aller Geschosse von unten nach oben.
pub(super) fn geschosse(book: &Book) -> Vec<Geschoss> {
    let Some(h) = &book.house else { return Vec::new() };
    let mut out = Vec::new();
    for (ix, f) in h.levels.iter().enumerate() {
        let z = h.z(ix);
        let platte = h.levels.get(ix + 1).map(|f| &f.plate).or((!h.roof.outline.is_empty()).then_some(&h.roof));
        let (rohdecke, aufbau) = platte.map_or((0., 0.), |p| (p.slab, p.finish));
        let bis = if ix + 1 < h.levels.len() { h.z(ix + 1) } else { z + f.clear + rohdecke + aufbau };
        out.push(Geschoss {
            ix,
            name: h.name(ix),
            okff: z,
            okrd: z - f.plate.finish,
            uk_platte: z - f.plate.depth(),
            ukd: z + f.clear,
            rohdecke,
            aufbau,
            licht: f.clear,
            hoehe: bis - z,
            getroffen: true,
        });
    }
    out
}

impl Schnittdaten {
    /// `doc` ist die Zeichnung des aktiven Geschosses.
    pub fn lesen(doc: &Doc, book: &Book, linie: Axis) -> Result<Self, String> {
        let house = book.house.as_ref().ok_or("Der Ausführungsschnitt braucht ein Gebäude mit Geschossen.")?;
        if !linie.valid() {
            return Err("Schnittlinie fehlt.".into());
        }
        let (a, b) = (linie.a, linie.b);
        let n = house.levels.len();
        let mut s = Self {
            linie,
            laenge: a.dist(b),
            profile: (0..n).map(|i| berechne(house.doc(doc, i), a, b)).collect(),
            geschosse: Vec::new(),
            raeume: Vec::new(),
            waende: Vec::new(),
            oeffnungen: Vec::new(),
            treppen: Vec::new(),
            daecher: Vec::new(),
            fundamente: Vec::new(),
            tragteile: Vec::new(),
            gelaende: None,
            koerper: Vec::new(),
            umrisse: Vec::new(),
            hintergrund: Vec::new(),
            aufbauten: Verzeichnis::lesen(doc, book),
            dachplatte: (!house.roof.outline.is_empty()).then(|| house.top()),
            offen: Vec::new(),
        };
        if s.profile.iter().all(|p| p.parts.is_empty() && !p.rooms.iter().any(|r| r.innen)) {
            return Err("Die Schnittlinie trifft kein Geschoss.".into());
        }
        s.geschosse_lesen(book);
        for i in 0..n {
            s.waende_lesen(doc, book, i);
            s.raeume_lesen(doc, book, i);
        }
        s.gruendung_lesen(book);
        s.tragwerk_lesen(book);
        s.treppen_lesen(book);
        s.daecher_lesen(book);
        s.gelaende_lesen(book);
        s.weitere_lesen(doc, book);
        s.hintergrund = hintergrund(doc, book, linie);
        for t in s.kontrolle() {
            dazu(&mut s.offen, t);
        }
        Ok(s)
    }

    fn geschosse_lesen(&mut self, book: &Book) {
        self.geschosse = geschosse(book);
        for (g, p) in self.geschosse.iter_mut().zip(&self.profile) {
            g.getroffen = !p.parts.is_empty() || p.rooms.iter().any(|r| r.innen);
        }
    }

    fn waende_lesen(&mut self, doc: &Doc, book: &Book, ix: usize) {
        let Some(h) = &book.house else { return };
        let plan = h.doc(doc, ix);
        let (rohbau, oeffnungen) = (Rohbau::lesen(plan, book), oeffnung::alle(plan, book, ix));
        let (a, b, z, ukd) = (self.linie.a, self.linie.b, h.z(ix), self.geschosse[ix].ukd);
        for t in &self.profile[ix].parts {
            let teil = self.waende.iter_mut().find(|w| w.geschoss == ix && w.wand == t.wall && ueberlappt(w.x, [t.x0, t.x1]) > -1e-6);
            if let Some(w) = teil {
                w.x = [w.x[0].min(t.x0), w.x[1].max(t.x1)];
            } else {
                self.waende.push(Wandschnitt {
                    geschoss: ix,
                    wand: t.wall,
                    x: [t.x0, t.x1],
                    kern: None,
                    aussen: false,
                    laengs: false,
                    kuerzel: None,
                });
            }
        }
        for w in self.waende.iter_mut().filter(|w| w.geschoss == ix) {
            let aufbau = self.aufbauten.wand(w.wand);
            w.kuerzel = aufbau.map(|a| a.kuerzel.clone());
            w.aussen = aufbau.is_some_and(|a| a.art == Art::Aussenwand);
            let Some(r) = rohbau.wand(w.wand) else { continue };
            w.laengs = w.x[1] - w.x[0] > r.dicke * 3.;
            if r.glas {
                continue;
            }
            if !r.gerade() {
                dazu(&mut self.offen, "Eine gebogene Wand hat in der Rohbaukette keine Maße. Sie stehen im Grundriss.");
                continue;
            }
            let kern = raumbau::strecken(&r.voll, a, b).into_iter().filter(|s| ueberlappt(w.x, [s.0, s.1]) > 1e-4);
            w.kern = kern.fold(None, |k: Option<[f64; 2]>, s| Some(k.map_or([s.0, s.1], |k| [k[0].min(s.0), k[1].max(s.1)])));
            if !r.belegt {
                dazu(&mut self.offen, format!("{}: Der Aufbau einer Wand ist nicht festgelegt.", h.name(ix)));
            }
        }
        for t in &self.profile[ix].parts {
            let Some(o) = t.opening.and_then(|id| oeffnungen.iter().find(|o| o.id == id)) else { continue };
            let schon = self.oeffnungen.iter_mut().find(|q| q.o.id == o.id && q.geschoss == ix);
            if let Some(q) = schon {
                q.x = [q.x[0].min(t.x0), q.x[1].max(t.x1)];
                continue;
            }
            let aussen = self.waende.iter().any(|w| w.geschoss == ix && w.wand == t.wall && w.aussen);
            self.oeffnungen.push(Oeffnungsschnitt {
                geschoss: ix,
                x: [t.x0, t.x1],
                aussen,
                aussen_links: t.outside_left,
                unten: z + o.bruestung,
                oben: z + o.sturz(),
                sturz: ukd - z - o.sturz(),
                o: o.clone(),
            });
        }
    }

    fn raeume_lesen(&mut self, doc: &Doc, book: &Book, ix: usize) {
        let Some(h) = &book.house else { return };
        let (a, b) = (self.linie.a, self.linie.b);
        let raeume = crate::teilgeschoss::raeume(h.doc(doc, ix), book, ix);
        let stempel = crate::raumdaten::stamps(book, ix, &raeume);
        let lagen = raumbau::ebene(doc, book, ix);
        let hoehen = raumbau::hoehen(doc, book, ix);
        let platte = h.levels.get(ix + 1).map(|f| &f.plate).unwrap_or(&h.roof);
        let decken = if ix + 1 < h.levels.len() {
            let ganz = platte::schnitt_mit_loechern(&platte.outline, &h.loecher(ix + 1), a, b);
            crate::teilgeschoss::platte::strecken(book, ix + 1, ganz, a, b)
        } else {
            platte::strecken(&platte.outline, a, b)
        };
        let boeden = match ix {
            0 => Vec::new(),
            _ => {
                let ganz = platte::schnitt_mit_loechern(&h.levels[ix].plate.outline, &h.loecher(ix), a, b);
                crate::teilgeschoss::platte::strecken(book, ix, ganz, a, b)
            }
        };
        let rohdecke = if ix + 1 < h.levels.len() { Bauteil::Decke(ix + 1) } else { Bauteil::Dachdecke };
        for z in self.profile[ix].rooms.iter().filter(|r| r.innen && r.x1 - r.x0 > 0.05) {
            let x = [z.x0, z.x1];
            let laengster = |strecken: &[(f64, f64)]| {
                strecken
                    .iter()
                    .map(|d| [d.0.max(x[0]), d.1.min(x[1])])
                    .filter(|d| d[1] - d[0] > 0.05)
                    .max_by(|p, q| (p[1] - p[0]).total_cmp(&(q[1] - q[0])))
            };
            let decke = laengster(&decken);
            let m = decke.map_or((x[0] + x[1]) * 0.5, |d| (d[0] + d[1]) * 0.5);
            let r = raumbau::raumhoehe(&lagen, hoehen, a + (b - a) * (m / self.laenge));
            let an = |art: crate::ausbau::Art| {
                lagen.iter().filter_map(|(_, l)| l.as_ref().ok()).find(|l| {
                    l.art == art && raumbau::strecken(&l.umriss, a, b).iter().any(|s| s.0 <= m && m <= s.1)
                })
            };
            let kuerzel = |t: Option<&super::kennung::Aufbau>| t.map(|t| t.kuerzel.clone());
            let boden = an(crate::ausbau::Art::Boden)
                .map_or_else(|| self.aufbauten.boden(ix), |l| self.aufbauten.ausbau(l.id));
            let info = stempel.get(z.nr.saturating_sub(1)).map(|s| &s.info);
            self.raeume.push(Raumfeld {
                geschoss: ix,
                x,
                nummer: info.map(|i| i.number.clone()).unwrap_or_default(),
                name: info.map(|i| i.name.clone()).unwrap_or_default(),
                okff: r.okff,
                ukfd: r.ukfd,
                abhaengung: hoehen.decke - r.ukfd,
                versatz: r.versatz,
                decke,
                fussboden: laengster(&boeden),
                boden: kuerzel(boden),
                rohdecke: kuerzel(self.aufbauten.zu(&rohdecke)),
                bekleidung: kuerzel(an(crate::ausbau::Art::Decke).and_then(|l| self.aufbauten.ausbau(l.id))),
            });
        }
    }

    fn gruendung_lesen(&mut self, book: &Book) {
        let (a, b) = (self.linie.a, self.linie.b);
        let mut fundamente = Vec::new();
        for f in &book.volumes.footings.items {
            let Ok(ok) = f.top(book) else {
                dazu(&mut self.offen, format!("{}: Die Höhe des Fundaments ist nicht festgelegt.", f.label));
                continue;
            };
            for s in f.spans(ok, a, b) {
                self.fundamente.push(Fundament { name: f.label.clone(), x: [s.x0, s.x1], ok, uk: s.underside(s.z0) });
                fundamente.push(s);
            }
        }
        if book.volumes.footings.items.is_empty() {
            dazu(&mut self.offen, "Gründung: Es sind keine Fundamente angelegt.");
        } else if !self.fundamente.is_empty() {
            dazu(&mut self.offen, "Fundamente: Der Baustoff ist im Modell nicht festgelegt.");
        }
        let gleich = |s: &Span, f: &Span| {
            [s.x0 - f.x0, s.x1 - f.x1, s.z0 - f.z0, s.underside(s.z0) - f.underside(f.z0)].iter().all(|d| d.abs() < 1e-6)
        };
        let p = berechne_leer(self.linie);
        self.koerper = geschnitten::koerper(book, &p).into_iter().filter(|s| !fundamente.iter().any(|f| gleich(s, f))).collect();
        if !self.koerper.is_empty() {
            dazu(&mut self.offen, "Bodenplatten und Baukörper außerhalb der Geschossplatten: Der Baustoff ist nicht festgelegt.");
        }
    }

    fn tragwerk_lesen(&mut self, book: &Book) {
        let (a, b) = (self.linie.a, self.linie.b);
        let h = stuetze::Hoehen::aus(book);
        let stoff = |k: &str| {
            let s = stuetze::stoff(k)?;
            match s.schraffur {
                Schraffur::Beton => Some(Baustoff::Stahlbeton),
                Schraffur::Holz => Some(Baustoff::HolzQuer),
                Schraffur::Stahl => Some(Baustoff::Stahl),
                Schraffur::Diagonal => Baustoff::aus_name(&s.name),
            }
        };
        for t in book.tragwerk.traeger.values() {
            let Some((x0, x1)) = stuetze::ansicht::durchgang(&t.kontur(), a, b) else { continue };
            let (uk, ok) = t.z(&h);
            self.tragteile.push(Tragteil {
                geschoss: t.ebene,
                kennung: t.kennung(),
                querschnitt: t.querschnitt.text(),
                traeger: true,
                x: [x0, x1],
                ok,
                uk,
                stoff: stoff(&t.stoff),
            });
        }
        for t in book.tragwerk.stuetzen.values() {
            let Some((x0, x1)) = stuetze::ansicht::durchgang(&t.kontur(), a, b) else { continue };
            let (uk, ok) = t.z(&h);
            self.tragteile.push(Tragteil {
                geschoss: t.ebene,
                kennung: t.kennung(),
                querschnitt: t.querschnitt.text(),
                traeger: false,
                x: [x0, x1],
                ok,
                uk,
                stoff: stoff(&t.stoff),
            });
        }
        for t in &self.tragteile {
            if t.stoff.is_none() {
                dazu(&mut self.offen, format!("{}: Der Baustoff ist nicht festgelegt.", t.kennung));
            }
        }
    }

    fn treppen_lesen(&mut self, book: &Book) {
        let Some(h) = &book.house else { return };
        let (a, b) = (self.linie.a, self.linie.b);
        let p = berechne_leer(self.linie);
        let laeufe = geschnitten::laeufe(h, &p);
        // Alles, woran man sich über einer Stufe stoßen kann, als Unterseite.
        let mut darueber: Vec<([f64; 2], [f64; 2])> = Vec::new();
        for i in 1..h.levels.len() {
            let ganz = platte::schnitt_mit_loechern(&h.levels[i].plate.outline, &h.loecher(i), a, b);
            let uk = h.z(i) - h.levels[i].plate.depth();
            darueber.extend(crate::teilgeschoss::platte::strecken(book, i, ganz, a, b).into_iter().map(|s| ([s.0, s.1], [uk; 2])));
        }
        if !h.roof.outline.is_empty() {
            let uk = h.top() - h.roof.depth();
            darueber.extend(platte::strecken(&h.roof.outline, a, b).into_iter().map(|s| ([s.0, s.1], [uk; 2])));
        }
        for d in book.decken.liste.values() {
            for t in platte::decke::geometrie::schnitt(d, a, b).unwrap_or_default() {
                darueber.push(([t.von, t.bis], t.unten));
            }
        }
        for t in self.tragteile.iter().filter(|t| t.traeger) {
            darueber.push((t.x, [t.uk; 2]));
        }
        for t in laeufe.iter().flat_map(|l| &l.stufen) {
            let [mut x, mut u] = [t.x, t.unten];
            if x[0] > x[1] {
                x.swap(0, 1);
                u.swap(0, 1);
            }
            darueber.push((x, u));
        }
        for d in daecher(book) {
            for [x0, x1, ..] in dachflaechen(book, d, a, b) {
                if let (Some(l), Some(r)) =
                    (geschnitten::dachunterseite(book, &p, x0 + 1e-6), geschnitten::dachunterseite(book, &p, x1 - 1e-6))
                {
                    darueber.push(([x0, x1], [l, r]));
                }
            }
        }
        for l in laeufe {
            let mut durchgang: Option<Durchgang> = None;
            for s in &l.stufen {
                let tritt = [s.x[0].min(s.x[1]), s.x[0].max(s.x[1])];
                for (x, u) in &darueber {
                    let teil = [tritt[0].max(x[0]), tritt[1].min(x[1])];
                    if teil[1] - teil[0] < 1e-4 {
                        continue;
                    }
                    for q in teil {
                        let bis = u[0] + (u[1] - u[0]) * (q - x[0]) / (x[1] - x[0]).max(1e-9);
                        // Die eigene Laufplatte liegt unter dem Auftritt.
                        if bis > s.oben + 0.3 && durchgang.is_none_or(|d| bis - s.oben < d.hoehe() - 1e-6) {
                            durchgang = Some(Durchgang { x: q, von: s.oben, bis });
                        }
                    }
                }
            }
            let name = crate::treppe::oeffnung::name(h, l.treppe.kennung());
            dazu(&mut self.offen, format!("{name}: Der Stufenbelag ist nicht festgelegt. Die Stufen stehen in Fertighöhe."));
            self.treppen.push(Treppenschnitt {
                name,
                bauart: l.treppe.art.bauart,
                steigungen: l.treppe.rises,
                steigung: l.steigung,
                auftritt: l.treppe.going(),
                stufen: l.stufen,
                durchgang,
            });
        }
    }

    fn daecher_lesen(&mut self, book: &Book) {
        let Some(h) = &book.house else { return };
        let (a, b) = (self.linie.a, self.linie.b);
        for d in daecher(book) {
            let Some(ix) = wand::ebene_von(book, d) else { continue };
            let flaechen = dachflaechen(book, d, a, b);
            if flaechen.is_empty() {
                continue;
            }
            let z = h.z(ix);
            let oben = d.flaechen().map_or(d.traufe, |f| {
                f.iter().flat_map(|f| f.ring.iter().map(|&p| f.ebene.at(p))).fold(d.traufe, f64::max)
            });
            let spanne = flaechen.iter().fold([f64::MAX, f64::MIN], |s, f| [s[0].min(f[0]), s[1].max(f[1])]);
            let platte = if ix + 1 < h.levels.len() { &h.levels[ix + 1].plate } else { &h.roof };
            let aufliegend = platte::strecken(&platte.outline, a, b).iter().any(|s| ueberlappt(spanne, [s.0, s.1]) > 0.5);
            let ok_platte = self.geschosse[ix].okrd_darueber();
            let typ = d.dachtyp();
            let traufe = z + d.traufe;
            self.daecher.push(Dachdaten {
                name: d.name.clone(),
                traufe,
                first: z + oben,
                neigung: d.neigung(),
                flach: d.neigung() <= 5.,
                attika: d.attika_oben().map(|h| z + h),
                kuerzel: self.aufbauten.zu(&Bauteil::Dach(d.id.clone())).map(|a| a.kuerzel.clone()),
                kniestock: aufliegend.then(|| [ok_platte, traufe - Dach::aufbauhoehe(typ, d.neigung())]),
                flaechen,
            });
        }
    }

    fn gelaende_lesen(&mut self, book: &Book) {
        // LAND-01 · Dieselbe Aussage wie in den Ansichten.
        if let Some(t) = book.site.gelaende_offen() {
            dazu(&mut self.offen, format!("Gelände: {t}"));
            return;
        }
        let k = match book.site.koordination() {
            Ok(k) => k,
            Err(e) => {
                dazu(&mut self.offen, format!("Gelände: {e}"));
                return;
            }
        };
        let null = book.site.projektnull();
        let zug = |o| -> Zuege {
            let z = k.profil(o, self.linie.a, self.linie.b);
            z.into_iter().map(|z| z.into_iter().map(|[x, h]| [x, h - null]).collect()).collect()
        };
        let planung = (book.site.gelaende_geplant() == Some(true)).then(|| zug(Oberflaeche::Planung));
        let bestand = zug(Oberflaeche::Bestand);
        if planung.is_none() {
            dazu(&mut self.offen, "Gelände: Eine Planung ist nicht festgelegt. Gezeichnet ist der Bestand.");
        }
        if bestand.is_empty() {
            dazu(&mut self.offen, "Gelände: Die Schnittlinie liegt außerhalb der Geländeaufnahme.");
        }
        self.gelaende = Some(Gelaende { bestand, planung });
    }

    /// Bauteile der Fachmodule, die nur Umriss und Farbe liefern.
    fn weitere_lesen(&mut self, doc: &Doc, book: &Book) {
        let (a, b) = (self.linie.a, self.linie.b);
        let mut neu = |name: &str, stoff: Option<Baustoff>, teile: Vec<Vec<[f64; 2]>>, offen: &mut Vec<String>| {
            if teile.is_empty() {
                return;
            }
            if stoff.is_none() {
                dazu(offen, format!("{name}: Der Baustoff ist nicht festgelegt."));
            }
            self.umrisse.extend(teile.into_iter().map(|ecken| Umriss { ecken, stoff }));
        };
        let vier = |t: Vec<([[f64; 2]; 4], u32)>| t.into_iter().map(|t| t.0.to_vec()).collect::<Vec<_>>();
        let viele = |t: Vec<(Vec<[f64; 2]>, u32)>| t.into_iter().map(|t| t.0).collect::<Vec<_>>();
        let mut offen = std::mem::take(&mut self.offen);
        neu("Nachbarhäuser", None, viele(crate::hausgruppe::ansicht::schnitt(doc, book, a, b)), &mut offen);
        neu("Dacheinbauten", None, viele(crate::dacheinbau::schnitt(book, a, b)), &mut offen);
        neu("Vorbauten", None, viele(crate::vorbau::schnitt(doc, book, a, b)), &mut offen);
        neu("Hallenbauteile", None, vier(crate::halle::schnitt(book, a, b)), &mut offen);
        neu("Schächte und Rampen", None, vier(crate::erschliessung::schnitt(book, a, b)), &mut offen);
        neu("Balkone", None, vier(crate::balkon::schnitt(doc, book, a, b)), &mut offen);
        neu("Kellerteile", None, viele(crate::keller::schnitt(doc, book, a, b)), &mut offen);
        neu("Schornsteine", None, viele(crate::schornstein::schnitt(doc, book, a, b)), &mut offen);
        neu("Verschattung", None, vier(crate::oeffnung::ansicht::schnitt(doc, book, a, b)), &mut offen);
        neu("Fassadenbekleidung", None, vier(crate::fassade::ansicht::schnitt(doc, book, a, b)), &mut offen);
        neu("Glaswände", Some(Baustoff::Glas), vier(crate::glaswand::ansicht::schnitt(doc, book, a, b)), &mut offen);
        let rand = rand::koerper(doc, book).iter().flat_map(|(_, k)| rand::schnitt(k, a, b)).collect::<Vec<_>>();
        let rand = rand.into_iter().map(|r| r.into_iter().map(|(x, z)| [x, z]).collect()).collect();
        neu("Rinnen und Dachrandteile", None, rand, &mut offen);
        self.offen = offen;
        for d in book.decken.liste.values() {
            for t in platte::decke::geometrie::schnitt(d, a, b).unwrap_or_default() {
                let stoff = d.typ.schichten.get(t.schicht).and_then(|s| platte::decke::baustoff(&s.stoff));
                let stoff = stoff.and_then(|m| Baustoff::aus_name(&m.name));
                if stoff.is_none() {
                    dazu(&mut self.offen, format!("{}: Der Baustoff einer Schicht ist nicht festgelegt.", d.typ.name));
                }
                let ecken = vec![[t.von, t.unten[0]], [t.bis, t.unten[1]], [t.bis, t.oben[1]], [t.von, t.oben[0]]];
                self.umrisse.push(Umriss { ecken, stoff });
            }
        }
    }

    /// Geschosshöhe = Rohdecke + Aufbau + lichte Höhe + Abhängung. Liefert
    /// einen Satz je Abweichung ab einem halben Millimeter.
    pub fn kontrolle(&self) -> Vec<String> {
        let mut out = Vec::new();
        for r in self.raeume.iter().filter(|r| r.decke.is_some()) {
            let g = &self.geschosse[r.geschoss];
            let summe = g.rohdecke + g.aufbau + r.licht() + r.abhaengung + r.versatz;
            if (summe - g.hoehe).abs() > 0.0005 {
                let diff = ((summe - g.hoehe) * 1000.).round();
                out.push(format!("{} {}: Die Höhenkette weicht um {diff} mm von der Geschosshöhe ab.", g.name, r.nummer));
            }
        }
        out
    }
}

/// Profil ohne Wände und Räume, nur mit der Linie.
pub(super) fn berechne_leer(l: Axis) -> Profil {
    Profil { a: l.a, b: l.b, len: l.a.dist(l.b), ..Default::default() }
}

fn dachflaechen(book: &Book, d: &Dach, a: Pt, b: Pt) -> Vec<[f64; 4]> {
    let koerper = book.volumes.bodies.iter().filter(|v| d.flaechen.contains(&v.id));
    let mut out: Vec<[f64; 4]> = koerper
        .flat_map(|v| v.sections(v.z(book), a, b))
        .filter(|s| s.kind == crate::baukoerper::Kind::Roof && s.x1 - s.x0 > 1e-3)
        .map(|s| [s.x0, s.x1, s.z0, s.z1])
        .collect();
    out.sort_by(|p, q| p[0].total_cmp(&q[0]));
    out
}

/// Wandkanten und Öffnungen, die von der Schnittlinie aus zu sehen sind. Der
/// Blick geht wie im übrigen Schnitt nach rechts der Laufrichtung.
fn hintergrund(doc: &Doc, book: &Book, l: Axis) -> Vec<Kante> {
    let Some(h) = &book.house else { return Vec::new() };
    let len = l.a.dist(l.b);
    let u = (l.b - l.a) * len.recip();
    let tief = Pt::new(u.y, -u.x);
    let lage = |p: Pt| {
        let q = p - l.a;
        (q.x * u.x + q.y * u.y, q.x * tief.x + q.y * tief.y)
    };
    let mut out = Vec::new();
    for i in 0..h.levels.len() {
        let z = h.z(i);
        let plan = h.doc(doc, i);
        let waende: Vec<_> = plan
            .items
            .iter()
            .filter(|w| w.kind == Kind::Wall && w.a.dist(w.b) > 0.001)
            .map(|w| {
                let e = (w.b - w.a) * w.a.dist(w.b).recip();
                let n = Pt::new(-e.y, e.x) * (w.thick * 0.5);
                (w, [w.a + n, w.b + n, w.b - n, w.a - n])
            })
            .collect();
        let weit = waende.iter().flat_map(|w| w.1).map(|p| lage(p).1).fold(0., f64::max) + 1.;
        let mut stellen: Vec<f64> = waende.iter().flat_map(|w| w.1).map(|p| lage(p).0).collect();
        stellen.extend(plan.items.iter().filter(|o| o.kind.is_opening()).flat_map(|o| [lage(o.a).0, lage(o.b).0]));
        stellen.extend([0., len]);
        stellen.retain(|s| (0.0..=len).contains(s));
        stellen.sort_by(f64::total_cmp);
        stellen.dedup_by(|p, q| (*p - *q).abs() < 1e-6);
        // Vorderste Wand an einer Stelle mit ihrem Abstand.
        let vorn = |x: f64| {
            let von = l.a + u * x;
            waende
                .iter()
                .filter_map(|(w, ring)| {
                    let s = platte::strecken(ring, von, von + tief * weit);
                    Some((*w, s.first()?.0))
                })
                .min_by(|p, q| p.1.total_cmp(&q.1))
        };
        let felder: Vec<_> = stellen.windows(2).map(|s| ([s[0], s[1]], vorn((s[0] + s[1]) * 0.5))).collect();
        for w in felder.windows(2) {
            let x = w[0].0[1];
            let tiefe = |f: &Option<(&crate::kern::Item, f64)>| f.map(|f| (f.0.id, f.1));
            let (p, q) = (tiefe(&w[0].1), tiefe(&w[1].1));
            // Geschnittene Wände zeichnet der Schnitt selbst.
            if [p, q].iter().flatten().any(|t| t.1 < 1e-3) || (p.is_none() && q.is_none()) {
                continue;
            }
            let naht = p.zip(q).is_some_and(|(p, q)| p.0 == q.0 || (p.1 - q.1).abs() < 1e-3);
            if !naht {
                let oben = [w[0].1, w[1].1].iter().flatten().map(|f| f.0.height).fold(0., f64::max);
                out.push([[x, z], [x, z + oben]]);
            }
        }
        for (x, f) in &felder {
            let Some((w, _)) = f.filter(|f| f.1 >= 1e-3) else { continue };
            let m = (x[0] + x[1]) * 0.5;
            for o in plan.items.iter().filter(|o| o.kind.is_opening() && o.host == w.id) {
                let (p, q) = (lage(o.a).0, lage(o.b).0);
                let (p, q) = (p.min(q), p.max(q));
                if q - p < 0.02 || m < p || m > q {
                    continue;
                }
                let (unten, oben) = (z + o.sill, z + o.sill + o.height);
                out.push([[x[0], oben], [x[1], oben]]);
                if o.sill > 1e-3 {
                    out.push([[x[0], unten], [x[1], unten]]);
                }
                for (rand, seite) in [(p, x[0]), (q, x[1])] {
                    if (rand - seite).abs() < 1e-6 {
                        out.push([[seite, unten], [seite, oben]]);
                    }
                }
            }
        }
    }
    out
}
