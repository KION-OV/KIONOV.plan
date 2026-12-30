//! Gemeinsames Gerüst für Fundamentplan, Schalplan und Aussparungsplan:
//! Abbildung, Maßketten am Rand, Schilder, Tabellen und Legende.
use super::aussparung::{Aussparung, Traeger};
use super::rohwand::{dot, quer, Rohwand, Tragend};
use crate::{
    ausbau::geometrie::Flaeche,
    ausfuehrung::{
        hoehe::{self, Angabe},
        mass::{self, KETTENABSTAND},
        rohbau::sammeln,
        schraffur::{self, Baustoff},
        stift::{self, Stift, Strichart, ANGABE, GRAU, TINTE},
        Stil,
    },
    kern::Pt,
    planblatt::{width, Drawing},
    planbuch::{
        blattangaben::{Grundriss, Gruppe, Kette, Legende, Mass, Messstelle, Station, MUSTERFELD},
        blattarten::{Vorlage, Zeichnung},
    },
    text::schild::Abbildung,
};
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};

/// Abstand der ersten Maßkette vom Bauteil.
const ERSTE_KETTE: f32 = 12.;
const ZEILE: f32 = 3.6;
/// Bis zu diesem Abstand steht eine Wand noch „am Rand“ der Decke, in Metern.
pub(super) const KNAPP: f64 = 0.0105;
/// Zeilen je Tabellenblock. Längere Tabellen laufen daneben weiter.
const BLOCK: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Seite {
    Oben,
    Unten,
    Links,
    Rechts,
}
impl Seite {
    pub const ALLE: [Self; 4] = [Self::Oben, Self::Unten, Self::Links, Self::Rechts];
    fn titel(self) -> &'static str {
        match self {
            Self::Oben => "Oben",
            Self::Unten => "Unten",
            Self::Links => "Links",
            Self::Rechts => "Rechts",
        }
    }
    /// Messrichtung und Richtung vom Bauteil weg.
    pub fn achsen(self, u: Pt) -> [Pt; 2] {
        let v = quer(u);
        match self {
            Self::Oben => [u, v * -1.],
            Self::Unten => [u, v],
            Self::Links => [v, u * -1.],
            Self::Rechts => [v, u],
        }
    }
}

/// Bauteil, dessen Kanten in einer Maßkette stehen.
#[derive(Clone, Debug)]
pub(super) struct Kanten {
    pub ring: Vec<Pt>,
    pub teil: u32,
}
/// Eine Reihe von Bauteilen in derselben Kette. `rand` liefert Anfang und Ende.
pub(super) struct Reihe {
    pub name: String,
    pub teile: Vec<Kanten>,
    pub rand: Vec<Pt>,
}

pub(super) struct Spalte {
    pub kopf: &'static str,
    /// Zahlen stehen rechtsbündig.
    pub zahl: bool,
}
pub(super) const fn wort(kopf: &'static str) -> Spalte {
    Spalte { kopf, zahl: false }
}
pub(super) const fn wert(kopf: &'static str) -> Spalte {
    Spalte { kopf, zahl: true }
}

/// Kleinster und größter Wert in Richtung `r`.
pub(super) fn spanne(ring: &[Pt], r: Pt) -> [f64; 2] {
    ring.iter().map(|p| dot(*p, r)).fold([f64::MAX, f64::MIN], |[a, b], x| [a.min(x), b.max(x)])
}
/// Richtung der längsten Kante, nach rechts gelesen. Danach richten sich die
/// Maßketten, auch bei einem gedrehten Haus.
pub(super) fn hauptrichtung(ring: &[Pt]) -> Pt {
    let kanten = (0..ring.len()).map(|i| ring[(i + 1) % ring.len()] - ring[i]);
    let k = kanten.max_by(|a, b| dot(*a, *a).total_cmp(&dot(*b, *b))).unwrap_or(Pt::new(1., 0.));
    let k = if k.x.abs() < k.y.abs() { quer(k) } else { k };
    let k = if k.x < 0. { k * -1. } else { k };
    let l = dot(k, k).sqrt();
    if l > 1e-9 { k * l.recip() } else { Pt::new(1., 0.) }
}
pub(super) fn mitte(ring: &[Pt]) -> Pt {
    let (x, y) = (spanne(ring, Pt::new(1., 0.)), spanne(ring, Pt::new(0., 1.)));
    Pt::new((x[0] + x[1]) * 0.5, (y[0] + y[1]) * 0.5)
}

pub(super) struct Blatt<'a> {
    pub v: &'a Vorlage<'a>,
    pub stil: Stil,
    pub z: Zeichnung,
    kuerzel: Vec<Angabe>,
    stoffe: Vec<Baustoff>,
}
impl<'a> Blatt<'a> {
    pub fn neu(v: &'a Vorlage<'a>, ebene: usize) -> Self {
        let mut z = Zeichnung::default();
        let je_m = Vec2::splat(v.mm(1.));
        z.angaben.grundriss = Some(Grundriss { ebene, abbildung: Abbildung { null: Pos2::ZERO, je_m }, raeume: false });
        Self { v, stil: Stil::aus(v), z, kuerzel: Vec::new(), stoffe: Vec::new() }
    }
    pub fn p(&self, p: Pt) -> Pos2 {
        pos2(self.v.mm(p.x), self.v.mm(p.y))
    }
    pub fn ring(&self, r: &[Pt]) -> Vec<Pos2> {
        r.iter().map(|p| self.p(*p)).collect()
    }
    fn mm(&self, s: Stift) -> f32 {
        s.mm(self.stil.massstab)
    }

    pub fn umriss(&mut self, r: &[Pt], art: Strichart, s: Stift) {
        let (r, w) = (self.ring(r), self.mm(s));
        stift::umriss(&mut self.z.bild, &r, art, w, TINTE);
    }
    pub fn strecke(&mut self, a: Pt, b: Pt, art: Strichart, s: Stift) {
        let (a, b, w) = (self.p(a), self.p(b), self.mm(s));
        stift::strecke(&mut self.z.bild, a, b, art, w, TINTE);
    }
    fn ringe(&self, f: &Flaeche) -> Vec<Vec<Vec<Pos2>>> {
        let ring = |r: &Vec<[f64; 2]>| r.iter().map(|p| self.p(Pt::new(p[0], p[1]))).collect();
        f.iter().map(|t| t.iter().map(ring).collect()).collect()
    }
    /// Alle Ränder einer Fläche mit ihren Löchern.
    pub fn raender(&mut self, f: &Flaeche, art: Strichart, s: Stift) {
        let w = self.mm(s);
        for r in self.ringe(f).iter().flatten() {
            stift::umriss(&mut self.z.bild, r, art, w, TINTE);
        }
    }
    /// Geschnittene Fläche mit Schraffur und kräftigem Rand.
    pub fn schnitt(&mut self, f: &Flaeche, stoff: Option<Baustoff>, laengs: Pt) {
        let u = vec2(laengs.x as f32, laengs.y as f32);
        for t in self.ringe(f) {
            schraffur::fuellen(&mut self.z.bild, &self.stil, &t, stoff, u);
        }
        if let Some(s) = stoff.filter(|s| !self.stoffe.contains(s)) {
            self.stoffe.push(s);
        }
        self.raender(f, Strichart::Voll, Stift::Tragend);
    }
    /// Zeichen für eine offene Fläche: beide Diagonalen eines Vierecks.
    pub fn diagonalen(&mut self, r: &[Pt]) {
        if let [a, b, c, d] = *r {
            self.strecke(a, c, Strichart::Voll, Stift::Fein);
            self.strecke(b, d, Strichart::Voll, Stift::Fein);
        }
    }

    /// Kürzel einer Höhe. Es steht danach auch in der Legende.
    pub fn kuerzel(&mut self, a: Angabe) -> &'static str {
        if !self.kuerzel.contains(&a) {
            self.kuerzel.push(a);
        }
        a.kuerzel(self.stil.sprachraum)
    }
    /// Etwa `UKD +2,600`.
    pub fn hoehe(&mut self, a: Angabe, z: f64) -> String {
        format!("{} {}", self.kuerzel(a), hoehe::text(z, &self.stil))
    }
    /// Maß in der Schreibweise des Projekts, einzeilig.
    pub fn mass(&self, meter: f64) -> String {
        mass::klartext(mass::mm(meter), &self.stil)
    }
    /// Wie [`Self::mass`] ohne Einheit, für Größen wie `30/20`.
    pub fn kurz(&self, meter: f64) -> String {
        let t = self.mass(meter);
        t.split_once(' ').map_or(t.as_str(), |(zahl, _)| zahl).to_owned()
    }
    pub fn zahl(&self, wert: f64, stellen: usize) -> String {
        self.v.zahl(wert, stellen)
    }

    /// Mehrzeilige Beschriftung. Sie wandert als Ganzes, wenn der Platz belegt
    /// ist, und behält ihren Bezug zu `anker`.
    pub fn schild(&mut self, mitte: Pos2, zeilen: &[String], winkel: f32, schluessel: &str, anker: Pos2) {
        let d = &mut self.z.bild;
        let unten = Vec2::angled(winkel + std::f32::consts::FRAC_PI_2);
        let von = d.marks.len();
        for (i, t) in zeilen.iter().enumerate() {
            let y = (i as f32 - (zeilen.len() as f32 - 1.) * 0.5) * ZEILE;
            stift::schrift(d, mitte + unten * y, t.clone(), ANGABE, i == 0, winkel);
        }
        mass::benannt(d, von, schluessel, anker);
    }

    pub fn legende(&mut self, gruppe: Gruppe, schluessel: &str, text: &str, muster: impl FnOnce(&mut Drawing, &Stil)) {
        let l = &mut self.z.angaben.legende;
        if l.iter().any(|x| x.schluessel == schluessel) {
            return;
        }
        let mut d = Drawing::default();
        muster(&mut d, &self.stil);
        l.push(Legende::muster(gruppe, schluessel, text, d));
    }
    pub fn linie(&mut self, schluessel: &str, text: &str, art: Strichart, s: Stift) {
        self.legende(Gruppe::Linie, schluessel, text, |d, stil| {
            let y = MUSTERFELD[1] * 0.5;
            stift::strecke(d, pos2(0., y), pos2(MUSTERFELD[0], y), art, s.mm(stil.massstab), TINTE);
        });
    }
    pub fn abkuerzung(&mut self, kuerzel: &str, text: &str) {
        let l = &mut self.z.angaben.legende;
        if !l.iter().any(|x| x.schluessel == kuerzel) {
            l.push(Legende::kuerzel(kuerzel, text));
        }
    }

    /// Rohbauwände, tragende mit Schraffur. Eine offene Tragfunktion erhält
    /// einen gestrichelten Rand und steht in der Legende.
    pub fn waende(&mut self, waende: &[Rohwand], flaeche: impl Fn(&Rohwand) -> &Flaeche) {
        // Gleiche Wände stehen ohne Trennstrich zusammen. Eine Schraffur mit
        // Richtung folgt jeder Wand einzeln.
        let mut gruppen: Vec<(Tragend, Option<Baustoff>, Pt, Vec<&Flaeche>)> = Vec::new();
        for w in waende.iter().filter(|w| !flaeche(w).is_empty()) {
            let gerichtet = matches!(
                w.stoff,
                Some(Baustoff::HolzQuer | Baustoff::HolzLaengs | Baustoff::Staenderwerk | Baustoff::Verbund)
            );
            let einzeln = w.tragend == Tragend::Ja && gerichtet;
            match gruppen.iter_mut().find(|g| !einzeln && g.0 == w.tragend && g.1 == w.stoff) {
                Some(g) => g.3.push(flaeche(w)),
                None => gruppen.push((w.tragend, w.stoff, w.u, vec![flaeche(w)])),
            }
        }
        for (tragend, stoff, u, teile) in gruppen {
            let f = sammeln(teile.into_iter());
            match tragend {
                Tragend::Ja => {
                    self.schnitt(&f, stoff, u);
                    if stoff.is_none() {
                        self.linie("wand-tragend", "Tragende Wand, Baustoff offen", Strichart::Voll, Stift::Tragend);
                    }
                }
                Tragend::Nein => {
                    self.raender(&f, Strichart::Voll, Stift::Mass);
                    self.linie("wand-leicht", "Nicht tragende Wand", Strichart::Voll, Stift::Mass);
                }
                Tragend::Offen => {
                    self.raender(&f, Strichart::Verdeckt, Stift::Schnitt);
                    self.linie("wand-offen", "Wand, Tragfunktion ungeklärt", Strichart::Verdeckt, Stift::Schnitt);
                }
            }
        }
    }
    /// Name und Rohbaudicke neben jeder Wand.
    pub fn wandnamen(&mut self, waende: &[Rohwand], flaeche: impl Fn(&Rohwand) -> &Flaeche) {
        for w in waende.iter().filter(|w| !flaeche(w).is_empty()) {
            let anker = self.p(w.ort(w.laenge() * 0.35, (w.quer[0] + w.quer[1]) * 0.5));
            let u = stift::lesbar(vec2(w.u.x as f32, w.u.y as f32));
            let ort = anker + stift::oben(u) * (self.v.mm(w.kerndicke() * 0.5) + 2.2);
            let text = format!("{}  d {}", w.name(), self.kurz(w.kerndicke()));
            let breit = width(&text, ANGABE, true);
            self.schild(ort, &[text], u.angle(), &format!("wand:{}", w.id), anker);
            // Vom Drittel der Wand aus bis zum näheren Ende.
            self.z.bild.gleiten(u, self.v.mm(w.laenge() * 0.7), breit);
        }
    }

    /// Aussparung mit Nummer, Größe, Unterkante und Stand. Alle Blätter rufen
    /// nur diese Funktion auf.
    pub fn aussparung(&mut self, a: &Aussparung) {
        let fest = a.stand.fest();
        let art = if fest { Strichart::Voll } else { Strichart::Verdeckt };
        match a.rund {
            Some(durchmesser) if matches!(a.bauteil, Traeger::Platte(_)) => {
                // Als Vieleck, damit der Kreis gestrichelt sein kann.
                let ecke = |i: usize| {
                    let w = i as f64 / 36. * std::f64::consts::TAU;
                    a.mitte + Pt::new(w.cos(), w.sin()) * (durchmesser * 0.5)
                };
                let kreis: Vec<Pt> = (0..36).map(ecke).collect();
                self.umriss(&kreis, art, Stift::Schnitt);
            }
            _ => {
                self.umriss(&a.umriss, art, Stift::Schnitt);
                self.diagonalen(&a.umriss);
            }
        }
        if fest {
            self.linie("aussparung", "Aussparung, zugestimmt und im Modell", Strichart::Voll, Stift::Schnitt);
        } else {
            self.linie("aussparung-offen", "Aussparung ohne Abschluss, nicht herstellen", Strichart::Verdeckt, Stift::Schnitt);
        }
        let groesse = match a.rund {
            Some(d) => format!("Ø {}", self.kurz(d)),
            None => format!("{}/{}", self.kurz(a.breite), self.kurz(a.hoehe)),
        };
        let mut zeilen = vec![format!("{}  {groesse}", a.nr)];
        if let Some(z) = a.ueber_rohdecke {
            let roh = self.kuerzel(Angabe::Rohdecke);
            zeilen.push(format!("UK {} ü. {roh}", self.mass(z)));
            self.abkuerzung("UK", "Unterkante");
        }
        if !fest {
            zeilen.push(a.stand.titel());
        }
        self.abkuerzung(if a.rund.is_some() { "DD" } else { "DB" }, if a.rund.is_some() {
            "Rohrdurchführung mit Durchmesser des Rohrs"
        } else {
            "Durchbruch, Breite/Höhe, in Decken Breite/Länge"
        });
        let anker = self.p(a.mitte);
        self.schild(anker + vec2(12., -8.), &zeilen, 0., &format!("aussparung:{}", a.nr), anker);
    }

    /// Maßketten einer Seite, von innen nach außen, zuletzt das Gesamtmaß.
    /// `aussen` ist alles, wovor die Ketten stehen müssen.
    pub fn ketten(&mut self, seite: Seite, u: Pt, aussen: &[Pt], reihen: &[Reihe]) {
        let [r, n] = seite.achsen(u);
        let rand = spanne(aussen, n)[1];
        let weg = vec2(n.x as f32, n.y as f32);
        let richtung = vec2(r.x as f32, r.y as f32);
        let ganz = spanne(aussen, r);
        let reihen = reihen.iter().filter(|x| !x.teile.is_empty());
        let mut zeilen: Vec<(String, Vec<(f64, f64, Option<u32>)>)> = Vec::new();
        for x in reihen {
            // Station, Tiefe des Bauteils in Richtung `n`, Nummer.
            let mut s: Vec<(f64, f64, Option<u32>)> = spanne(&x.rand, r).map(|b| (b, rand, None)).to_vec();
            for t in &x.teile {
                for b in spanne(&t.ring, r) {
                    let nah = t.ring.iter().filter(|p| (dot(**p, r) - b).abs() < 0.001).map(|p| dot(*p, n));
                    s.push((b, nah.fold(f64::MIN, f64::max), Some(t.teil)));
                }
            }
            zeilen.push((x.name.clone(), s));
        }
        zeilen.push(("Gesamtmaß".into(), ganz.map(|b| (b, rand, None)).to_vec()));
        let mut geschrieben = Vec::new();
        for (i, (name, s)) in zeilen.into_iter().enumerate() {
            // Eine Wand knapp hinter dem Deckenrand beginnt ihre Kette selbst. Der
            // Überstand steht als Angabe auf dem Blatt, nicht als eigener Abschnitt.
            let mut s = s;
            let kanten: Vec<f64> = s.iter().filter(|x| x.2.is_some()).map(|x| x.0).collect();
            let knapp = |b: f64| kanten.iter().any(|k| (0.0006..KNAPP).contains(&(k - b).abs()));
            s.retain(|x| x.2.is_some() || !knapp(x.0));
            let stationen = mass::ordnen(s.iter().map(|x| x.0).collect());
            if stationen.len() < 2 {
                continue;
            }
            let abstand = ERSTE_KETTE + KETTENABSTAND * i as f32;
            let auf_rand = |b: f64| r * b + n * rand;
            let hier = |b: f64| s.iter().filter(move |x| (x.0 - b).abs() < 0.0006);
            // Die Hilfslinie reicht bis zum Bauteil, damit die Kante klar ist.
            let hilfe = |b: &f64| {
                let tief = hier(*b).map(|x| x.1).fold(f64::MAX, f64::min);
                -weg * (abstand + self.v.mm(rand - tief))
            };
            let hilfslinien: Vec<Vec2> = stationen.iter().map(hilfe).collect();
            let start = stationen[0];
            let null = self.p(auf_rand(start)) + weg * abstand;
            let ab: Vec<f64> = stationen.iter().map(|b| b - start).collect();
            let name = format!("{}, {name}", seite.titel());
            let kette = mass::Kette::neu(null, richtung, &ab, format!("rohbau:{name}")).hilfslinien(hilfslinien);
            let Some(g) = kette.zeichnen(&mut self.z.bild, &self.stil) else { continue };
            let masse = g.zahlen.iter().enumerate().map(|(k, z)| {
                let ort = null + richtung * self.v.mm((ab[k] + ab[k + 1]) * 0.5);
                mass::lesen(z, self.stil.schreibweise).map(|mm| Mass { wert: mm as f64 / 1000., ort })
            });
            geschrieben.push(Kette {
                name,
                richtung: r,
                masse: masse.collect(),
                stationen: stationen
                    .iter()
                    .map(|b| Station { bei: *b, teile: hier(*b).filter_map(|x| x.2).filter(|n| *n > 0).collect() })
                    .collect(),
                gesamt: None,
            });
        }
        // Das Gesamtmaß gilt für alle Ketten über dieselbe Strecke.
        let gesamt = geschrieben.last().and_then(|k| k.masse.first().cloned().flatten());
        let anzahl = geschrieben.len().saturating_sub(1);
        for k in geschrieben.iter_mut().take(anzahl) {
            let enden = [k.stationen.first(), k.stationen.last()].map(|s| s.map_or(f64::NAN, |s| s.bei));
            if (enden[0] - ganz[0]).abs() < 0.0005 && (enden[1] - ganz[1]).abs() < 0.0005 {
                k.gesamt.clone_from(&gesamt);
            }
        }
        self.z.angaben.ketten.extend(geschrieben);
    }

    /// Beide Kanten von `ring` in Richtung `r` müssen in einer Kette stehen.
    /// Die Prüfung vor der Ausgabe meldet, was fehlt.
    pub fn messen(&mut self, was: &str, ring: &[Pt], teil: u32, r: Pt) {
        let ort = self.p(mitte(ring));
        for (bei, kante) in spanne(ring, r).into_iter().zip(["Anfang", "Ende"]) {
            let was = format!("{was}, {kante}");
            self.z.angaben.zu_messen.push(Messstelle { was, richtung: r, bei, teil, ort, ziel: None });
        }
    }

    /// Maßkette entlang einer Wand oder eines Unterzugs, `abstand` in
    /// Papiermillimetern neben der Achse. Zu jeder Station gehört die Nummer
    /// der Aussparung, 0 steht für die Rohbaukante.
    pub fn wandkette(&mut self, name: &str, null: Pt, r: Pt, seite: Pt, abstand: f32, stationen: &[(f64, u32)]) {
        let richtung = vec2(r.x as f32, r.y as f32);
        let weg = vec2(seite.x as f32, seite.y as f32);
        let ab = mass::ordnen(stationen.iter().map(|s| s.0).collect());
        let teile = |s: f64| stationen.iter().filter(move |x| x.1 > 0 && (x.0 - s).abs() < 0.0006).map(|x| x.1).collect();
        let ort = self.p(null) + weg * abstand;
        let kette = mass::Kette::neu(ort, richtung, &ab, format!("rohbau:{name}")).hilfslinien(vec![-weg * abstand]);
        let Some(g) = kette.zeichnen(&mut self.z.bild, &self.stil) else { return };
        let masse = g.zahlen.iter().enumerate().map(|(k, z)| {
            let ort = ort + richtung * self.v.mm((ab[k] + ab[k + 1]) * 0.5);
            mass::lesen(z, self.stil.schreibweise).map(|mm| Mass { wert: mm as f64 / 1000., ort })
        });
        let start = dot(null, r);
        let kette = Kette {
            name: name.into(),
            richtung: r,
            masse: masse.collect(),
            stationen: ab.iter().map(|s| Station { bei: start + s, teile: teile(*s) }).collect(),
            gesamt: None,
        };
        self.z.angaben.ketten.push(kette);
    }

    /// Unterkante der bisherigen Zeichnung.
    pub fn unten(&self) -> Pos2 {
        let r = self.z.bild.bounds();
        pos2(r.left(), r.bottom())
    }
    /// Tabelle mit Überschrift. Die Spalten sind so breit wie ihr Inhalt, kein
    /// Text wird gekürzt. Liefert die belegte Fläche.
    pub fn tabelle(&mut self, ort: Pos2, titel: &str, spalten: &[Spalte], zeilen: &[Vec<String>]) -> Rect {
        const HOEHE: f32 = 5.;
        // Die eingebettete Schrift läuft etwas breiter als ihre Rechnung.
        let platz = |t: &str, fett: bool| width(t, ANGABE, fett) * 1.08 + 3.;
        let breiten: Vec<f32> = spalten
            .iter()
            .enumerate()
            .map(|(i, s)| zeilen.iter().filter_map(|z| z.get(i)).map(|t| platz(t, false)).fold(platz(s.kopf, true), f32::max))
            .collect();
        let breite: f32 = breiten.iter().sum();
        let (fein, rand) = (self.mm(Stift::Fein), self.mm(Stift::Ansicht));
        let d = &mut self.z.bild;
        let von = d.marks.len();
        d.text(ort.x, ort.y + 2.5, titel, 3.5, TINTE, true, -1);
        let mut belegt = Rect::from_min_size(ort, vec2(width(titel, 3.5, true), 6.5));
        for (b, block) in zeilen.chunks(BLOCK).enumerate() {
            let o = ort + vec2((breite + 8.) * b as f32, 6.5);
            let r = Rect::from_min_size(o, vec2(breite, HOEHE * (block.len() + 1) as f32));
            let mut x = o.x;
            for (i, s) in spalten.iter().enumerate() {
                let (tx, seite) = if s.zahl { (x + breiten[i] - 1.5, 1) } else { (x + 1.5, -1) };
                d.text(tx, o.y + HOEHE * 0.5, s.kopf, ANGABE, TINTE, true, seite);
                for (k, z) in block.iter().enumerate() {
                    let t = z.get(i).map_or("", String::as_str);
                    if !t.is_empty() {
                        d.text(tx, o.y + HOEHE * (k as f32 + 1.5), t, ANGABE, TINTE, false, seite);
                    }
                }
                if i > 0 {
                    d.line(pos2(x, r.top()), pos2(x, r.bottom()), fein, GRAU);
                }
                x += breiten[i];
            }
            for k in 1..=block.len() {
                let y = o.y + HOEHE * k as f32;
                d.line(pos2(r.left(), y), pos2(r.right(), y), if k == 1 { rand } else { fein }, GRAU);
            }
            d.border(r, TINTE, rand);
            belegt = belegt.union(r);
        }
        d.feststellen(von);
        d.freihalten(belegt);
        belegt
    }

    /// Ergänzt die Legende um Baustoffe und Kürzel und schließt das Blatt ab.
    pub fn fertig(mut self) -> Zeichnung {
        self.stoffe.sort();
        for s in std::mem::take(&mut self.stoffe) {
            self.legende(Gruppe::Schraffur, &format!("stoff-{s:?}"), s.titel(), |d, stil| {
                let [b, h] = MUSTERFELD;
                let ring = vec![pos2(0., 0.), pos2(b, 0.), pos2(b, h), pos2(0., h)];
                schraffur::fuellen(d, stil, std::slice::from_ref(&ring), Some(s), vec2(1., 0.));
                stift::umriss(d, &ring, Strichart::Voll, Stift::Tragend.mm(stil.massstab), TINTE);
            });
        }
        self.kuerzel.sort();
        for a in std::mem::take(&mut self.kuerzel) {
            let (kurz, lang) = (a.kuerzel(self.stil.sprachraum), a.erklaerung(self.stil.sprachraum));
            self.abkuerzung(kurz, &lang);
        }
        self.z
    }
}
