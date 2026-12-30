//! KI-08 · Maße der beiden Gebäudearten. Hier entstehen nur Zahlen: Achsen,
//! Öffnungen und Raumpunkte je Geschoss. Gebaut wird in [`super::bauen`].
//!
//! Koordinaten in Metern, X nach Osten, Y nach Süden, Null in der Nordwestecke
//! der Außenwandachsen. Beide Arten nutzen denselben Treppenraum. Der Hang fällt
//! nach Süden, der Eingang liegt im Norden.
use super::{Bauweise, Dachform, Gelaende, Verstaendnis, Werte, R};
use crate::{kern::Pt, referenzgebaeude::Achse};
use serde::{Deserialize, Serialize};

/// Halbe Dicke der Außenwände und der Kern- und Trennwände.
pub(super) const AUSSEN: f64 = 0.20;
pub(super) const KERN: f64 = 0.12;
/// Halbe Dicke leichter Wände.
const LEICHT: f64 = 0.06;
/// Tiefe des Treppenraums.
const TREPPE: f64 = 6.;
/// Entwurfsregel: Fensterfläche mindestens ein Achtel der Bodenfläche. Eine
/// Vorgabe dieses Entwurfs, kein Nachweis.
pub(crate) const LICHTANTEIL: f64 = 0.125;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Typ {
    Spaenner,
    Riegel,
}
impl Typ {
    pub const ALLE: [Self; 2] = [Self::Spaenner, Self::Riegel];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Spaenner => "Kompaktes Haus mit Treppenraum",
            Self::Riegel => "Südriegel mit Flur",
        }
    }
    pub fn beschreibung(self) -> &'static str {
        match self {
            Self::Spaenner => "Je Treppenraum zwei Wohnungen im Geschoss. Jede Wohnung hat Fenster nach Norden und Süden.",
            Self::Riegel => "Alle Wohnungen liegen nebeneinander an einem Flur im Norden. Jeder Wohnraum hat Südfenster.",
        }
    }
    fn dach(self) -> Dachform {
        match self {
            Self::Spaenner => Dachform::Sattel,
            Self::Riegel => Dachform::Flach,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Wandart {
    Aussen,
    /// Treppenraum und Aufzugsschacht.
    Kern,
    /// Zwischen Wohnungen.
    Trenn,
    Tragend,
    Leicht,
}

/// Öffnung mit der Mitte beim Punkt `ort` auf der Wandachse.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Loch {
    pub achse: Achse,
    pub ort: Pt,
    pub bauart: &'static str,
    /// Breite und Höhe, wenn sie von der Bauart abweichen.
    pub mass: Option<(f64, f64)>,
    /// Innentür, die mit dem Ausbau entfällt.
    pub ausbau: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Raum {
    pub punkt: Pt,
    pub nummer: String,
    pub name: String,
    pub nutzung: &'static str,
    /// Stelle in [`Entwurf::wohnungen`].
    pub wohnung: Option<usize>,
    /// Entsteht erst durch leichte Wände.
    pub ausbau: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Geschoss {
    pub waende: Vec<(Achse, Wandart)>,
    pub loecher: Vec<Loch>,
    pub raeume: Vec<Raum>,
    /// Liegt mit der Nordseite im Hang oder ganz im Boden.
    pub unten: bool,
}

/// Balkon oder Terrasse vor der Südfassade.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Freiflaeche {
    pub geschoss: usize,
    pub wohnung: usize,
    pub x0: f64,
    pub x1: f64,
    pub terrasse: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wohnung {
    pub nummer: String,
    pub geschoss: usize,
    pub zimmer: usize,
    pub barrierefrei: bool,
    /// Name und Mitte der Bewegungsflächen.
    pub(super) bewegung: Vec<(&'static str, Pt)>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Aufzug {
    /// Schacht zwischen den Wandflächen: x0, y0, x1, y1.
    pub licht: [f64; 4],
    /// Kante der Schachtkontur mit der Tür.
    pub tuerseite: usize,
}

/// Streifenfundament unter einer Wand, Enden wie in der Gründungsserie:
/// positiv heißt zurückgesetzt.
pub(super) type Streifen = (Achse, f64, f64);

/// Vollständiger Entwurf einer Variante, noch ohne Modell.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entwurf {
    pub typ: Typ,
    pub name: String,
    pub werte: Werte,
    pub dach: Dachform,
    /// Außenwandachsen.
    pub breite: f64,
    pub tiefe: f64,
    pub(super) geschosse: Vec<Geschoss>,
    /// Stelle des Eingangsgeschosses, zugleich die Zahl der Geschosse darunter.
    pub eingang: usize,
    pub wohnungen: Vec<Wohnung>,
    pub(super) frei: Vec<Freiflaeche>,
    /// Westliche Achse je Treppenraum.
    pub(super) treppen: Vec<f64>,
    pub(super) aufzuege: Vec<Aufzug>,
    pub(super) streifen: Vec<Streifen>,
    pub hinweise: Vec<String>,
}
impl Entwurf {
    pub fn aussenwaende(&self) -> [Achse; 4] {
        let (b, t) = (self.breite, self.tiefe);
        [w(0., 0., b, 0.), w(b, 0., b, t), w(b, t, 0., t), w(0., t, 0., 0.)]
    }
    pub fn anzahl_geschosse(&self) -> usize {
        self.geschosse.len()
    }
    /// „Untergeschoss“, „EG“, „1. OG“.
    pub fn geschossname(&self, ix: usize) -> String {
        match ix.checked_sub(self.eingang) {
            None => "Untergeschoss".into(),
            Some(n) => crate::gebaeude::name(n),
        }
    }
    /// „Kompaktes Haus … · 3 Wohngeschosse, 18,50 × 11,00 m“.
    pub fn kurz(&self) -> String {
        let wohnen = (0..self.geschosse.len()).filter(|&g| self.wohnungen.iter().any(|w| w.geschoss == g)).count();
        format!(
            "{}, {}, {} × {} m in den Achsen, {}",
            crate::text::anzahl(self.wohnungen.len(), "Wohnung", "Wohnungen"),
            crate::text::anzahl(wohnen, "Wohngeschoss", "Wohngeschosse"),
            super::zahl(self.breite, 2),
            super::zahl(self.tiefe, 2),
            self.dach.titel()
        )
    }
}

pub(super) const fn w(ax: f64, ay: f64, bx: f64, by: f64) -> Achse {
    (Pt { x: ax, y: ay }, Pt { x: bx, y: by })
}

pub(super) const AUFENTHALT: &str = "Aufenthaltsraum";
const NEBENRAUM: &str = "Nebenraum";
const VERKEHR: &str = "Verkehrsfläche";
const SANITAER: &str = "Sanitärraum";
const LAGER: &str = "Abstellraum";

type Mass = Option<(f64, f64)>;
const BREIT: Mass = Some((1.01, 2.135));
const AUFZUGSTUER: Mass = Some((0.90, 2.10));

/// Abbildung eines Wohnungsgrundrisses in das Gebäude, auf Wunsch gespiegelt.
#[derive(Clone, Copy)]
struct Lage {
    x0: f64,
    breite: f64,
    gespiegelt: bool,
}
impl Lage {
    fn x(&self, x: f64) -> f64 {
        self.x0 + if self.gespiegelt { self.breite - x } else { x }
    }
    fn p(&self, x: f64, y: f64) -> Pt {
        Pt::new(self.x(x), y)
    }
    fn w(&self, ax: f64, ay: f64, bx: f64, by: f64) -> Achse {
        (self.p(ax, ay), self.p(bx, by))
    }
}

/// Fenster eines Raums: Bauart und Abstand von der Mitte der Fassade.
fn fenster(flaeche: f64, breite: f64, zur_freiflaeche: bool) -> Vec<(&'static str, f64)> {
    const ARTEN: [(&str, f64, f64); 3] =
        [("fenster_dk", 1.01, 1.01 * 1.385), ("fenster_2", 1.51, 1.51 * 1.385), ("fenster_3", 2.51, 2.51 * 1.385)];
    let noetig = flaeche * LICHTANTEIL;
    if zur_freiflaeche {
        let (tuer, b, f) = if breite >= 3.3 {
            ("hebeschiebe", 2.51, 2.51 * 2.26)
        } else {
            ("fenstertuer", 1.01, 1.01 * 2.26)
        };
        if f >= noetig {
            return vec![(tuer, 0.)];
        }
        // Tür und Fenster nebeneinander, dazwischen und außen je 40 cm Wand.
        let passend = ARTEN.iter().filter(|a| b + a.1 + 1.2 <= breite);
        let Some(zweites) = passend.clone().find(|a| f + a.2 >= noetig).or(passend.last()) else {
            return vec![(tuer, 0.)];
        };
        let rest = (breite - b - zweites.1) / 3.;
        return vec![(tuer, -breite / 2. + rest + b / 2.), (zweites.0, breite / 2. - rest - zweites.1 / 2.)];
    }
    if let Some(a) = ARTEN.iter().find(|a| a.2 >= noetig && a.1 + 0.8 <= breite) {
        return vec![(a.0, 0.)];
    }
    if let Some(a) = ARTEN.iter().find(|a| 2. * a.2 >= noetig && 2. * a.1 + 1.2 <= breite) {
        return vec![(a.0, -breite / 4.), (a.0, breite / 4.)];
    }
    ARTEN.iter().rfind(|a| a.1 + 0.4 <= breite).map_or_else(Vec::new, |a| vec![(a.0, 0.)])
}

/// Wände, Öffnungen und Räume eines Geschosses.
struct Blatt {
    g: Geschoss,
    kurz: String,
    aussen: [Achse; 4],
    n: usize,
}
impl Blatt {
    fn neu(aussen: [Achse; 4], ix: usize, eingang: usize) -> Self {
        let mut g = Geschoss { unten: ix < eingang, ..Default::default() };
        g.waende.extend(aussen.map(|a| (a, Wandart::Aussen)));
        Self { g, kurz: if ix < eingang { "U".into() } else { (ix - eingang).to_string() }, aussen, n: 0 }
    }
    fn wand(&mut self, a: Achse, art: Wandart) {
        self.g.waende.push((a, art));
    }
    fn loch(&mut self, achse: Achse, ort: Pt, bauart: &'static str, mass: Mass) {
        self.g.loecher.push(Loch { achse, ort, bauart, mass, ausbau: false });
    }
    /// Innentür in einer leichten Wand oder in einen Raum des Ausbaus.
    fn tuer(&mut self, achse: Achse, ort: Pt, breit: bool) {
        let mass = if breit { BREIT } else { None };
        self.g.loecher.push(Loch { achse, ort, bauart: "tuer_innen", mass, ausbau: true });
    }
    fn nord(&mut self, x: f64, bauart: &'static str) {
        self.loch(self.aussen[0], Pt::new(x, 0.), bauart, None);
    }
    fn sued(&mut self, x: f64, bauart: &'static str) {
        let a = self.aussen[2];
        self.loch(a, Pt::new(x, a.0.y), bauart, None);
    }
    /// Raum des Hauses, etwa Technik oder Flur.
    fn haus(&mut self, punkt: Pt, name: &str, nutzung: &'static str) {
        self.n += 1;
        let nummer = format!("{}.H{}", self.kurz, self.n);
        self.g.raeume.push(Raum { punkt, nummer, name: name.into(), nutzung, wohnung: None, ausbau: false });
    }

    /// Treppenraum an der Nordfassade. `sued` stellt den Schacht nach Süden.
    fn kern(&mut self, x: f64, aufzug: Option<&Aufzug>, eingang: bool) {
        if eingang {
            self.nord(x + 4.1, "tuer_haus");
        } else if !self.g.unten {
            self.nord(x + 4.1, "fenster_2");
        }
        self.haus(Pt::new(x + 4., 3.), "Treppenraum", VERKEHR);
        let Some(a) = aufzug else { return };
        let [x0, y0, x1, y1] = a.licht;
        let (west, ost) = (x0 - KERN, x1 + KERN);
        let mitte = (x0 + x1) / 2.;
        let quer = if a.tuerseite == 0 { y0 - KERN } else { y1 + KERN };
        let laengs = if a.tuerseite == 0 { w(west, quer, west, TREPPE) } else { w(west, 0., west, quer) };
        let vorn = w(west, quer, ost, quer);
        self.wand(laengs, Wandart::Kern);
        self.wand(vorn, Wandart::Kern);
        self.loch(vorn, Pt::new(mitte, quer), "tuer_schiebe", AUFZUGSTUER);
        self.haus(Pt::new(mitte, (y0 + y1) / 2.), "Aufzugsschacht", "Schacht");
    }
}

/// Eine Wohnung im Geschoss: Räume der Reihe nach nummeriert.
struct Zelle<'a> {
    b: &'a mut Blatt,
    wohnung: usize,
    nummer: String,
    n: usize,
}
impl Zelle<'_> {
    fn raum(&mut self, punkt: Pt, name: &str, nutzung: &'static str) {
        self.n += 1;
        self.b.g.raeume.push(Raum {
            punkt,
            nummer: format!("{}.{:02}", self.nummer, self.n),
            name: name.into(),
            nutzung,
            wohnung: Some(self.wohnung),
            ausbau: true,
        });
    }
}

/// „Kind“, bei mehreren „Kind 1“, „Kind 2“.
fn kind(nr: usize, alle: usize) -> String {
    if alle < 2 { "Kind".into() } else { format!("Kind {nr}") }
}

/// Platz für eine Wohnung oder einen Gemeinschaftsraum im Geschoss.
struct Platz {
    geschoss: usize,
    /// Stelle im Geschoss von Westen, ab 0.
    stelle: usize,
    wohnung: Option<usize>,
}
/// Verteilt die Wohnungen auf die Plätze. Barrierefrei geplante Wohnungen
/// liegen zuerst im Eingangsgeschoss. Ein freier Platz liegt dort ebenfalls,
/// solange er keine davon verdrängt, sonst ganz oben.
fn verteilen(v: &Verstaendnis, je: usize, ebenen: &[usize], eingang: usize) -> (Vec<Platz>, Vec<Wohnung>) {
    let k = &v.werte;
    let leer = je * ebenen.len() - k.wohnungen;
    let unten = leer < je && k.barrierefrei.min(je) <= je - leer;
    let frei_in = if unten && ebenen.contains(&eingang) { eingang } else { *ebenen.last().unwrap_or(&eingang) };
    let (mut plaetze, mut wohnungen) = (Vec::new(), Vec::new());
    for &g in ebenen {
        for stelle in 0..je {
            if g == frei_in && stelle >= je - leer.min(je) {
                plaetze.push(Platz { geschoss: g, stelle, wohnung: None });
                continue;
            }
            let kurz = g.checked_sub(eingang).map_or("U".to_owned(), |n| n.to_string());
            plaetze.push(Platz { geschoss: g, stelle, wohnung: Some(wohnungen.len()) });
            wohnungen.push(Wohnung {
                nummer: format!("{kurz}.{}", stelle + 1),
                geschoss: g,
                zimmer: k.zimmer,
                barrierefrei: false,
                bewegung: Vec::new(),
            });
        }
    }
    let mut reihe: Vec<usize> = (0..wohnungen.len()).collect();
    reihe.sort_by_key(|&i| (wohnungen[i].geschoss.abs_diff(eingang), i));
    for i in reihe.into_iter().take(k.barrierefrei) {
        wohnungen[i].barrierefrei = true;
    }
    (plaetze, wohnungen)
}

/// Halbe Dicke tragender Innenwände je Bauweise.
pub(super) fn tragend(k: &Werte) -> f64 {
    super::bauen::tragende_wand(k.bauweise).total() as f64 / 2000.
}

/// Entwirft eine Gebäudeart. Reine Rechnung ohne Modell.
pub(crate) fn entwerfen(typ: Typ, v: &Verstaendnis) -> R<Entwurf> {
    let mut e = match typ {
        Typ::Spaenner => spaenner(v)?,
        Typ::Riegel => riegel(v)?,
    };
    let hoch = e.wohnungen.iter().filter(|w| w.barrierefrei && w.geschoss != e.eingang).count();
    if hoch > 0 && !v.werte.aufzug {
        e.hinweise.push(format!(
            "{} {} nicht im Eingangsgeschoss. Ohne Aufzug sind sie nur über die Treppe erreichbar.",
            crate::text::anzahl(hoch, "barrierefrei geplante Wohnung", "barrierefrei geplante Wohnungen"),
            if hoch == 1 { "liegt" } else { "liegen" }
        ));
    }
    if v.werte.bauweise == Bauweise::Holz && e.geschosse.len() > 1 {
        e.hinweise.push(
            "Angenommen sind Wände aus Brettsperrholz und Decken aus Stahlbeton. Holzbalkendecken lassen sich danach je Geschoss wählen.".into(),
        );
    }
    if e.dach != Dachform::Flach {
        let weit = if e.dach == Dachform::Pult { e.tiefe } else { e.tiefe / 2. };
        e.hinweise.push(format!(
            "Die Sparren überbrücken im Grundriss rund {} m. Eine Pfette dazwischen ist noch nicht geplant, deshalb meldet die Statik die Sparren als zu schwach.",
            super::zahl(weit, 1)
        ));
    }
    if v.werte.gelaende == Gelaende::Hang && e.eingang == 0 {
        e.hinweise.push("Ohne Untergeschoss steht die Südseite über dem Gelände. Wie das Haus dort gegründet wird, ist offen.".into());
    }
    if e.breite > 45. {
        e.hinweise.push(format!("Das Haus ist {} m lang. Mehr Geschosse machen es kürzer.", super::zahl(e.breite, 1)));
    }
    Ok(e)
}

fn grund(typ: Typ, v: &Verstaendnis, breite: f64, tiefe: f64, eingang: usize) -> Entwurf {
    let dach = v.werte.dach.unwrap_or(typ.dach());
    Entwurf {
        typ,
        name: format!("{} · {}", typ.titel(), dach.titel()),
        werte: v.werte.clone(),
        dach,
        breite,
        tiefe,
        geschosse: Vec::new(),
        eingang,
        wohnungen: Vec::new(),
        frei: Vec::new(),
        treppen: Vec::new(),
        aufzuege: Vec::new(),
        streifen: Vec::new(),
        hinweise: Vec::new(),
    }
}

/// Breite des Treppenraums mit oder ohne Aufzug.
fn kernbreite(k: &Werte) -> f64 {
    if k.aufzug { 7.5 } else { 5.5 }
}

/// Liegt das Geschoss an der Südseite auf Geländehöhe?
fn ebenerdig(ix: usize, eingang: usize, k: &Werte) -> bool {
    ix == 0 || ix == eingang && k.gelaende == Gelaende::Eben
}

/// Halbe Breite der Streifenfundamente.
const HALB: f64 = 0.325;
fn aussenstreifen(e: &Entwurf) -> Vec<Streifen> {
    let seiten = e.aussenwaende().into_iter().enumerate();
    seiten.map(|(i, a)| if i % 2 == 0 { (a, -HALB, -HALB) } else { (a, HALB, HALB) }).collect()
}

// ---- Kompaktes Haus mit Treppenraum ----

/// Zone der Schlafräume im Norden und Flur, Achsmaße.
const NORDZONE: f64 = 4.2;
const FLURSUED: f64 = TREPPE;
const BAD: f64 = 2.2;
const ABSTELL: f64 = 1.5;
/// Breite eines Kinderzimmers an der Südseite.
const KIND_SUED: f64 = 3.;

/// Zimmer im Norden außer dem Schlafzimmer und Kinderzimmer im Süden.
fn verteilung(zimmer: usize) -> (usize, usize) {
    match zimmer {
        0..=2 => (0, 0),
        3 => (0, 1),
        4 => (1, 1),
        _ => (1, 2),
    }
}
/// Raumfläche einer Wohnung aus den Achsmaßen, mit den Wanddicken.
pub(super) fn flaeche_spaenner(u: f64, t: f64, kern: f64, zimmer: usize, trag: f64) -> f64 {
    let (nord, sued) = verteilung(zimmer);
    let l = 2. * LEICHT;
    let laenge = u - AUSSEN - KERN;
    let a = (laenge - (nord + 1) as f64 * l) * (NORDZONE - AUSSEN - trag);
    let b = (laenge - l) * (FLURSUED - NORDZONE - 2. * trag);
    let c = (u + kern / 2. - AUSSEN - KERN - sued as f64 * l) * (t - FLURSUED - AUSSEN - trag);
    // Unter dem Treppenraum ist die Wand dicker als am Flur.
    a + b + c - (KERN - trag) * kern / 2.
}

fn spaenner(v: &Verstaendnis) -> R<Entwurf> {
    let k = &v.werte;
    let kb = kernbreite(k);
    let haeuser = match k.geschosse {
        Some(g) => k.wohnungen.div_ceil(2 * g),
        None => k.wohnungen.div_ceil(8),
    };
    if haeuser > 4 {
        return Err(format!(
            "{} Wohnungen in {} Geschossen brauchen mehr als vier Treppenräume. Mehr Geschosse zulassen.",
            k.wohnungen,
            k.geschosse.unwrap_or(0)
        ));
    }
    let je = 2 * haeuser;
    let wohnebenen = k.wohnungen.div_ceil(je);
    if k.geschosse.is_some_and(|g| g != wohnebenen) {
        return Err(format!(
            "Je Treppenraum liegen zwei Wohnungen im Geschoss. {} Wohnungen ergeben {wohnebenen} statt {} Geschosse.",
            k.wohnungen,
            k.geschosse.unwrap_or(0)
        ));
    }
    let trag = tragend(k);
    let (nord, sued) = verteilung(k.zimmer);
    let schlafen_min = 3.2;
    let kind_min = 2.7;
    let u_min = schlafen_min + nord as f64 * kind_min + BAD;
    // Kleinste Abweichung von der Fläche, danach eine Tiefe um elf Meter.
    let (mut u, mut t, mut best) = (u_min, 11., f64::MAX);
    for i in 0..=30 {
        for j in 0..=11 {
            let (ui, tj) = (u_min + i as f64 * 0.1, 9.8 + j as f64 * 0.2);
            let guete = (flaeche_spaenner(ui, tj, kb, k.zimmer, trag) - k.wohnflaeche).abs() + 1.5 * (tj - 11.).abs();
            if guete < best - 1e-9 {
                (u, t, best) = (ui, tj, guete);
            }
        }
    }
    let ist = flaeche_spaenner(u, t, kb, k.zimmer, trag);
    let haus = 2. * u + kb;
    let eingang = usize::from(k.keller);
    let mut e = grund(Typ::Spaenner, v, haeuser as f64 * haus, t, eingang);
    if (ist - k.wohnflaeche).abs() > 0.05 * k.wohnflaeche {
        e.hinweise.push(format!(
            "Mit {} Zimmern wird jede Wohnung rund {} m² groß, verlangt sind {} m².",
            k.zimmer,
            super::zahl(ist, 0),
            super::zahl(k.wohnflaeche, 0)
        ));
    }
    let ebenen: Vec<usize> = (eingang..eingang + wohnebenen).collect();
    let (plaetze, wohnungen) = verteilen(v, je, &ebenen, eingang);
    e.wohnungen = wohnungen;
    let aussen = e.aussenwaende();
    e.streifen = aussenstreifen(&e);
    for h in 0..haeuser {
        let x0 = h as f64 * haus;
        let kx = x0 + u;
        e.treppen.push(kx);
        if k.aufzug {
            e.aufzuege.push(Aufzug { licht: [kx + 5.62, AUSSEN, kx + kb - KERN, 2.18], tuerseite: 2 });
        }
        if h > 0 {
            e.streifen.push((w(x0, 0., x0, t), HALB, HALB));
        }
        e.streifen.extend([
            (w(kx, 0., kx, TREPPE), HALB, -HALB),
            (w(kx + kb, 0., kx + kb, TREPPE), HALB, -HALB),
            (w(kx, TREPPE, kx + kb, TREPPE), HALB, HALB),
            (w(kx + kb / 2., TREPPE, kx + kb / 2., t), HALB, HALB),
        ]);
    }
    let sued_x = u + kb / 2.;
    for ix in 0..eingang + wohnebenen {
        let mut b = Blatt::neu(aussen, ix, eingang);
        for h in 0..haeuser {
            let x0 = h as f64 * haus;
            let kx = x0 + u;
            if h > 0 {
                b.wand(w(x0, 0., x0, t), Wandart::Trenn);
            }
            b.wand(w(kx, 0., kx, TREPPE), Wandart::Kern);
            b.wand(w(kx + kb, 0., kx + kb, TREPPE), Wandart::Kern);
            b.wand(w(kx, TREPPE, kx + kb, TREPPE), Wandart::Kern);
            b.wand(w(kx + kb / 2., TREPPE, kx + kb / 2., t), Wandart::Trenn);
            b.kern(kx, e.aufzuege.get(h), ix == eingang);
            for seite in 0..2 {
                let l = Lage { x0, breite: haus, gespiegelt: seite == 1 };
                let tuer = l.w(u, 0., u, TREPPE);
                b.loch(tuer, l.p(u, 5.1), "tuer_innen", BREIT);
                let nordwand = l.w(0., NORDZONE, u, NORDZONE);
                let flurwand = l.w(0., FLURSUED, u, FLURSUED);
                b.wand(nordwand, Wandart::Tragend);
                b.wand(flurwand, Wandart::Tragend);
                let platz = plaetze.iter().find(|p| p.geschoss == ix && p.stelle == 2 * h + seite);
                let Some(nr) = platz.and_then(|p| p.wohnung) else {
                    // Untergeschoss oder freier Platz: große Räume für alle.
                    let namen = match (ix < eingang, seite) {
                        (true, 0) => ["Technik", "Abstellräume der Wohnungen"],
                        (true, _) => ["Fahrräder", "Waschen und Trocknen"],
                        _ => ["Fahrräder und Kinderwagen", "Gemeinschaftsraum"],
                    };
                    let mitte = (u - BAD) / 2.;
                    b.loch(nordwand, l.p(mitte, NORDZONE), "tuer_innen", BREIT);
                    b.loch(flurwand, l.p(mitte, FLURSUED), "tuer_innen", BREIT);
                    b.haus(l.p(mitte, 5.1), "Flur", VERKEHR);
                    b.haus(l.p(mitte, 2.), namen[0], if namen[0] == "Technik" { "Technikraum" } else { NEBENRAUM });
                    b.haus(l.p(mitte, FLURSUED + 1.5), namen[1], NEBENRAUM);
                    if ix >= eingang {
                        b.nord(l.x(mitte), "fenster_2");
                    }
                    if ix >= eingang || k.gelaende == Gelaende::Hang {
                        b.sued(l.x(sued_x / 3.), "fenster_2");
                        b.sued(l.x(sued_x * 2. / 3.), "fenster_2");
                    }
                    continue;
                };
                let breit = e.wohnungen[nr].barrierefrei;
                let nummer = e.wohnungen[nr].nummer.clone();
                // Norden: Schlafen, ein Kinderzimmer, Bad.
                let rest = u - BAD;
                let schlafen = if nord == 0 { rest } else { (rest * 0.54).max(schlafen_min) };
                let mut grenzen = vec![schlafen];
                if nord > 0 {
                    grenzen.push(rest);
                }
                for &x in &grenzen {
                    b.wand(l.w(x, 0., x, NORDZONE), Wandart::Leicht);
                }
                let abstell = l.w(ABSTELL, NORDZONE, ABSTELL, FLURSUED);
                b.wand(abstell, Wandart::Leicht);
                for i in 1..=sued {
                    let x = i as f64 * KIND_SUED;
                    b.wand(l.w(x, FLURSUED, x, t), Wandart::Leicht);
                }
                let wohnen = sued as f64 * KIND_SUED;
                b.tuer(nordwand, l.p((ABSTELL + schlafen) / 2., NORDZONE), breit);
                if nord > 0 {
                    b.tuer(nordwand, l.p((schlafen + rest) / 2., NORDZONE), breit);
                }
                b.tuer(nordwand, l.p(u - 1.1, NORDZONE), breit);
                b.tuer(abstell, l.p(ABSTELL, 5.1), breit);
                for i in 0..sued {
                    let ab = (i as f64 * KIND_SUED).max(ABSTELL);
                    b.tuer(flurwand, l.p((ab + (i + 1) as f64 * KIND_SUED) / 2., FLURSUED), breit);
                }
                b.tuer(flurwand, l.p((wohnen.max(ABSTELL) + u) / 2., FLURSUED), breit);
                // Fenster: zuerst Norden, dann Süden.
                let nordtiefe = NORDZONE - AUSSEN - trag;
                let suedtiefe = t - FLURSUED - AUSSEN - trag;
                let nordraum = |b: &mut Blatt, von: f64, bis: f64| {
                    for (art, dx) in fenster((bis - von) * nordtiefe, bis - von, false) {
                        b.nord(l.x((von + bis) / 2. + dx), art);
                    }
                };
                nordraum(&mut b, AUSSEN, schlafen - LEICHT);
                if nord > 0 {
                    nordraum(&mut b, schlafen + LEICHT, rest - LEICHT);
                }
                b.nord(l.x(u - 1.13), "fenster_dk");
                for i in 0..sued {
                    let von = if i == 0 { AUSSEN } else { i as f64 * KIND_SUED + LEICHT };
                    let bis = (i + 1) as f64 * KIND_SUED - LEICHT;
                    for (art, dx) in fenster((bis - von) * suedtiefe, bis - von, false) {
                        b.sued(l.x((von + bis) / 2. + dx), art);
                    }
                }
                let (von, bis) = (if sued == 0 { AUSSEN } else { wohnen + LEICHT }, sued_x - KERN);
                let gewaehlt = fenster((bis - von) * suedtiefe, bis - von, k.balkone);
                if k.balkone {
                    let halb = ((bis - von) / 2. - 0.15).min(2.);
                    let mitte = ((von + bis) / 2. + gewaehlt[0].1).clamp(von + halb, bis - halb);
                    let (p, q) = (l.x(mitte - halb), l.x(mitte + halb));
                    e.frei.push(Freiflaeche {
                        geschoss: ix,
                        wohnung: nr,
                        x0: p.min(q),
                        x1: p.max(q),
                        terrasse: ebenerdig(ix, eingang, k),
                    });
                }
                for (art, dx) in gewaehlt {
                    b.sued(l.x((von + bis) / 2. + dx), art);
                }
                let mut z = Zelle { b: &mut b, wohnung: nr, nummer, n: 0 };
                z.raum(l.p(u - 1.3, 5.1), "Flur", VERKEHR);
                z.raum(l.p((von + bis) / 2., FLURSUED + 1.5), "Wohnen, Essen, Kochen", AUFENTHALT);
                z.raum(l.p(schlafen / 2., 2.), "Schlafen", AUFENTHALT);
                for i in 0..nord {
                    z.raum(l.p((schlafen + rest) / 2., 2.), &kind(i + 1, nord + sued), AUFENTHALT);
                }
                for i in 0..sued {
                    let x = (i as f64 + 0.5) * KIND_SUED;
                    z.raum(l.p(x, FLURSUED + 1.5), &kind(nord + i + 1, nord + sued), AUFENTHALT);
                }
                z.raum(l.p(u - 1.1, 2.), "Bad", SANITAER);
                z.raum(l.p(ABSTELL / 2., 5.1), "Abstellraum", LAGER);
                if breit {
                    e.wohnungen[nr].bewegung = vec![
                        ("Flur", l.p(u - 1.1, 5.1)),
                        ("Bad", l.p(u - 1.13, 2.2)),
                        ("Schlafen", l.p((AUSSEN + schlafen) / 2., 2.2)),
                    ];
                }
            }
        }
        e.geschosse.push(b.g);
    }
    Ok(e)
}

// ---- Südriegel mit Flur ----

/// Südliche Achse des Flurs im Norden und der Raumzone dahinter.
const GANG: f64 = 2.;
const ZONE: f64 = 4.4;
const BAD_RIEGEL: f64 = 2.6;
const ABSTELL_RIEGEL: f64 = 1.7;
const WOHNEN_MIN: f64 = 4.2;
const KIND_MIN: f64 = 2.7;
const SCHLAFEN_MIN: f64 = 3.3;

/// Raumfläche einer Wohnung aus den Achsmaßen, mit den Wanddicken.
pub(super) fn flaeche_riegel(b: f64, t: f64, zimmer: usize, trag: f64) -> f64 {
    let l = 2. * LEICHT;
    let laenge = b - 2. * KERN;
    (laenge - 2. * l) * (ZONE - GANG - KERN - trag) + (laenge - (zimmer - 1) as f64 * l) * (t - ZONE - AUSSEN - trag)
}

fn riegel(v: &Verstaendnis) -> R<Entwurf> {
    let k = &v.werte;
    let kb = kernbreite(k);
    let wohnebenen = k.geschosse.unwrap_or_else(|| {
        let g = (k.wohnungen as f64 / 1.5).sqrt().round() as usize;
        g.max(k.wohnungen.div_ceil(4)).max(1)
    });
    let je = k.wohnungen.div_ceil(wohnebenen);
    if je > 8 {
        return Err(format!("Der Riegel hätte {je} Wohnungen nebeneinander. Mehr Geschosse zulassen."));
    }
    // Ein leeres Geschoss gibt es nicht.
    if je * (wohnebenen - 1) >= k.wohnungen {
        return Err(format!(
            "{} Wohnungen lassen sich nicht auf {wohnebenen} Geschosse mit je {je} Wohnungen verteilen.",
            k.wohnungen
        ));
    }
    let trag = tragend(k);
    let kinder = k.zimmer - 2;
    let b_min = WOHNEN_MIN + kinder as f64 * KIND_MIN + SCHLAFEN_MIN;
    let (mut bw, mut t, mut best) = (b_min, 9.4, f64::MAX);
    for i in 0..=30 {
        for j in 0..=6 {
            let (bi, tj) = (b_min + i as f64 * 0.1, 8.8 + j as f64 * 0.2);
            let guete = (flaeche_riegel(bi, tj, k.zimmer, trag) - k.wohnflaeche).abs() + 1.5 * (tj - 9.4).abs();
            if guete < best - 1e-9 {
                (bw, t, best) = (bi, tj, guete);
            }
        }
    }
    let ist = flaeche_riegel(bw, t, k.zimmer, trag);
    // Am Hang liegen die unteren Wohnungen nach Süden frei. Ein Keller, den
    // die Beschreibung ausdrücklich nennt, bleibt ein Keller.
    let hangwohnen = k.gelaende == Gelaende::Hang && wohnebenen > 1 && !v.keller_verlangt();
    let eingang = usize::from(hangwohnen || k.keller);
    let ebenen: Vec<usize> =
        if hangwohnen { (0..wohnebenen).collect() } else { (eingang..eingang + wohnebenen).collect() };
    let breite = kb + je as f64 * bw;
    let mut e = grund(Typ::Riegel, v, breite, t, eingang);
    if hangwohnen {
        e.hinweise.push("Das Untergeschoss enthält Wohnungen. Ihre Räume öffnen sich nach Süden zum Tal.".into());
    }
    if (ist - k.wohnflaeche).abs() > 0.05 * k.wohnflaeche {
        e.hinweise.push(format!(
            "Mit {} Zimmern wird jede Wohnung rund {} m² groß, verlangt sind {} m².",
            k.zimmer,
            super::zahl(ist, 0),
            super::zahl(k.wohnflaeche, 0)
        ));
    }
    let (plaetze, wohnungen) = verteilen(v, je, &ebenen, eingang);
    e.wohnungen = wohnungen;
    e.treppen = vec![0.];
    if k.aufzug {
        e.aufzuege = vec![Aufzug { licht: [5.62, 3.82, kb - KERN, TREPPE - KERN], tuerseite: 0 }];
    }
    e.streifen = aussenstreifen(&e);
    e.streifen.extend([
        (w(kb, 0., kb, t), HALB, HALB),
        (w(0., TREPPE, kb, TREPPE), HALB, HALB),
        (w(kb, GANG, breite, GANG), HALB, HALB),
    ]);
    // Die übrigen Raummaße wachsen mit der Wohnung.
    let zu = bw / b_min;
    let (wohnen, kindb) = (WOHNEN_MIN * zu, KIND_MIN * zu);
    let schlafen = bw - wohnen - kinder as f64 * kindb;
    let aussen = e.aussenwaende();
    for ix in 0..*ebenen.last().unwrap_or(&0) + 1 {
        let mut b = Blatt::neu(aussen, ix, eingang);
        let frei_nord = ix >= eingang;
        let quer = w(0., TREPPE, kb, TREPPE);
        let kernwand = w(kb, 0., kb, t);
        let gangwand = w(kb, GANG, breite, GANG);
        b.wand(kernwand, Wandart::Kern);
        b.wand(quer, Wandart::Kern);
        b.wand(gangwand, Wandart::Trenn);
        b.kern(0., e.aufzuege.first(), ix == eingang);
        b.loch(kernwand, Pt::new(kb, 1.), "tuer_innen", BREIT);
        b.loch(quer, Pt::new(2.75, TREPPE), "tuer_innen", BREIT);
        b.haus(
            Pt::new(2.75, TREPPE + 1.2),
            if ix == eingang { "Fahrräder und Kinderwagen" } else { "Abstellräume der Wohnungen" },
            NEBENRAUM,
        );
        let sued_frei = frei_nord || k.gelaende == Gelaende::Hang;
        if sued_frei {
            b.sued(kb / 2., "fenster_2");
        }
        b.haus(Pt::new((kb + breite) / 2., 1.), "Flur", VERKEHR);
        if frei_nord {
            b.loch(aussen[1], Pt::new(breite, 1.), "fenster_dk", None);
        }
        for s in 0..je {
            let x0 = kb + s as f64 * bw;
            let l = Lage { x0, breite: bw, gespiegelt: false };
            if s > 0 {
                b.wand(l.w(0., GANG, 0., t), Wandart::Trenn);
            }
            let zone = l.w(0., ZONE, bw, ZONE);
            b.wand(zone, Wandart::Tragend);
            b.loch(gangwand, l.p(3.6, GANG), "tuer_innen", BREIT);
            if frei_nord {
                b.nord(l.x(bw / 2.), "fenster_2");
            }
            let platz = plaetze.iter().find(|p| p.geschoss == ix && p.stelle == s);
            let Some(nr) = platz.and_then(|p| p.wohnung) else {
                let (name, nutzung) = match (ix < eingang, s % 3) {
                    (true, 0) => ("Technik", "Technikraum"),
                    (true, 1) => ("Waschen und Trocknen", NEBENRAUM),
                    (true, _) => ("Hobbyraum", NEBENRAUM),
                    _ => ("Gemeinschaftsraum", NEBENRAUM),
                };
                b.loch(zone, l.p(bw / 2., ZONE), "tuer_innen", BREIT);
                b.haus(l.p(bw / 2., 3.2), "Vorraum", NEBENRAUM);
                b.haus(l.p(bw / 2., ZONE + 1.5), name, nutzung);
                if sued_frei {
                    b.sued(l.x(bw / 3.), "fenster_2");
                    b.sued(l.x(bw * 2. / 3.), "fenster_2");
                }
                continue;
            };
            let breit = e.wohnungen[nr].barrierefrei;
            let nummer = e.wohnungen[nr].nummer.clone();
            let bad = l.w(BAD_RIEGEL, GANG, BAD_RIEGEL, ZONE);
            let abstell = l.w(bw - ABSTELL_RIEGEL, GANG, bw - ABSTELL_RIEGEL, ZONE);
            b.wand(bad, Wandart::Leicht);
            b.wand(abstell, Wandart::Leicht);
            b.tuer(bad, l.p(BAD_RIEGEL, 3.2), breit);
            b.tuer(abstell, l.p(bw - ABSTELL_RIEGEL, 3.2), breit);
            for i in 0..=kinder {
                let x = wohnen + i as f64 * kindb;
                b.wand(l.w(x, ZONE, x, t), Wandart::Leicht);
            }
            b.tuer(zone, l.p((BAD_RIEGEL + wohnen) / 2., ZONE), breit);
            for i in 0..kinder {
                b.tuer(zone, l.p(wohnen + (i as f64 + 0.5) * kindb, ZONE), breit);
            }
            b.tuer(zone, l.p((bw - schlafen + bw - ABSTELL_RIEGEL) / 2., ZONE), breit);
            let tief = t - ZONE - AUSSEN - trag;
            let (von, bis) = (KERN, wohnen - LEICHT);
            let gewaehlt = fenster((bis - von) * tief, bis - von, k.balkone);
            if k.balkone {
                let halb = ((bis - von) / 2. - 0.15).min(2.);
                let mitte = (von + bis) / 2.;
                e.frei.push(Freiflaeche {
                    geschoss: ix,
                    wohnung: nr,
                    x0: l.x(mitte - halb),
                    x1: l.x(mitte + halb),
                    terrasse: ebenerdig(ix, eingang, k),
                });
            }
            for (art, dx) in gewaehlt {
                b.sued(l.x((von + bis) / 2. + dx), art);
            }
            for i in 0..=kinder {
                let von = wohnen + i as f64 * kindb + LEICHT;
                let bis = if i == kinder { bw - KERN } else { wohnen + (i + 1) as f64 * kindb - LEICHT };
                for (art, dx) in fenster((bis - von) * tief, bis - von, false) {
                    b.sued(l.x((von + bis) / 2. + dx), art);
                }
            }
            let mut z = Zelle { b: &mut b, wohnung: nr, nummer, n: 0 };
            z.raum(l.p(3.6, 3.2), "Flur", VERKEHR);
            z.raum(l.p(wohnen / 2., ZONE + 1.5), "Wohnen, Essen, Kochen", AUFENTHALT);
            for i in 0..kinder {
                z.raum(l.p(wohnen + (i as f64 + 0.5) * kindb, ZONE + 1.5), &kind(i + 1, kinder), AUFENTHALT);
            }
            z.raum(l.p(bw - schlafen / 2., ZONE + 1.5), "Schlafen", AUFENTHALT);
            z.raum(l.p(BAD_RIEGEL / 2., 3.2), "Bad", SANITAER);
            z.raum(l.p(bw - ABSTELL_RIEGEL / 2., 3.2), "Abstellraum", LAGER);
            if breit {
                e.wohnungen[nr].bewegung = vec![
                    ("Flur", l.p(3.8, 3.2)),
                    ("Bad", l.p(1.33, 3.2)),
                    ("Schlafen", l.p(bw - schlafen / 2., ZONE + 2.)),
                ];
            }
        }
        e.geschosse.push(b.g);
    }
    Ok(e)
}
