//! BIM-36 · Auswechslungen in der Sparrenlage und Stäbe für die Tragangaben.
//!
//! Grundriss, Mengen, Fachauftrag und Tragangaben lesen dieselbe Lage aus
//! [`verlegen`]. Die Öffnungen kommen aus den Dachkörpern. Gauben, Dachfenster
//! und alle anderen Dachöffnungen stehen dort mit ihrer Kennung.
//!
//! * Kreuzt eine Sparrenachse eine Öffnung, endet der Sparren davor und
//!   dahinter an einem Wechsel. Eine Öffnung zwischen zwei Achsen ändert nichts.
//! * Ein Wechsel reicht bis zu den nächsten durchlaufenden Sparren. Endet die
//!   Dachfläche vorher an Grat oder Kehle, reicht er bis dorthin.
//! * Liegt zwischen zwei Öffnungen kein durchlaufender Sparren und überdecken
//!   sie sich in der Höhe, teilen sie sich die Wechsel.
//!
//! Die Einzugsbreite ist reine Geometrie im Grundriss: Jeder Stab nimmt die
//! Hälfte bis zum nächsten Auflager des angrenzenden Stabs. Pfetten,
//! Querschnitt und Nachweis gehören ins Tragwerk.
use super::flaechen::{clip, linien, Art, Flaeche, Linie};
use super::formen::dot;
use super::sparren::{lage, legen, Sparren, KLEIN};
use super::*;

/// Näher liegende Punkte gelten als gleich, in Metern.
const NAHE: f64 = 1e-4;

/// Wechsel unter oder über einer Öffnung, waagerecht in der Dachfläche.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wechsel {
    /// Kennungen der Öffnungen, die er einfasst.
    oeffnungen: Vec<String>,
    /// Über der Öffnung, sonst darunter.
    oben: bool,
    flaeche: usize,
    pub a: Pt,
    pub b: Pt,
    pub laenge: f64,
    pub einzug: f64,
}

/// Sparrenlage eines Dachs mit allen Auswechslungen.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Lage {
    pub sparren: Vec<Sparren>,
    pub wechsel: Vec<Wechsel>,
}

/// Öffnung oder mehrere zusammengefasste Öffnungen in einer Dachebene.
/// `s` läuft entlang der Traufe, `t` waagerecht ins Dach.
#[derive(Clone, Debug)]
struct Feld {
    ids: Vec<String>,
    /// Dachteil und Nummer der Dachebene.
    ebene: (usize, usize),
    s: (f64, f64),
    t: (f64, f64),
    /// Erste Achse und Achsabstand über dieser Traufe.
    raster: (f64, f64),
}
impl Feld {
    /// Nummern der Achsen links und rechts der Öffnung.
    fn nachbarn(&self) -> (i64, i64) {
        let (s0, feld) = self.raster;
        let links = ((self.s.0 - s0 + NAHE) / feld).floor() as i64;
        let rechts = ((self.s.1 - s0 - NAHE) / feld).ceil() as i64;
        (links, rechts)
    }
    /// Kreuzt die Achse diese Öffnung?
    fn trifft(&self, r: &Sparren) -> bool {
        let (links, rechts) = self.nachbarn();
        let achse = r.achse as i64;
        self.ebene == (r.teil, r.kante) && links < achse && achse < rechts
    }
    fn kreuzt(&self) -> bool {
        let (links, rechts) = self.nachbarn();
        rechts - links > 1
    }
    /// Ein Wechsel der einen Öffnung liefe durch die andere oder fände dort
    /// keinen durchlaufenden Sparren.
    fn stoert(&self, o: &Self) -> bool {
        let ((l, r), (ol, or)) = (self.nachbarn(), o.nachbarn());
        self.ebene == o.ebene
            && (self.kreuzt() || o.kreuzt())
            && l < or
            && ol < r
            && self.t.0 < o.t.1 + KLEIN
            && o.t.0 < self.t.1 + KLEIN
    }
    fn vereinen(&mut self, o: Self) {
        self.ids.extend(o.ids);
        self.ids.sort();
        self.s = (self.s.0.min(o.s.0), self.s.1.max(o.s.1));
        self.t = (self.t.0.min(o.t.0), self.t.1.max(o.t.1));
    }
    /// Strecke entlang der Traufe, die ein Wechsel im Abstand `t` überbrückt.
    fn auflager(&self, d: &Dach, f: &[Flaeche], t: f64) -> (f64, f64) {
        let (s0, feld) = self.raster;
        let (links, rechts) = self.nachbarn();
        let (links, rechts) = (s0 + feld * links as f64, s0 + feld * rechts as f64);
        let (a, u, m) = d.teile[self.ebene.0].umrisskante(self.ebene.1);
        let von = links - 1.;
        let (p, q) = (a + u * von + m * t, a + u * (rechts + 1.) + m * t);
        let mut strecken: Vec<(f64, f64)> = Vec::new();
        for x in f.iter().filter(|x| (x.teil, x.kante) == self.ebene) {
            strecken.extend(crate::platte::strecken(&x.ring, p, q).into_iter().map(|(x, y)| (von + x, von + y)));
        }
        strecken.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut lauf: Vec<(f64, f64)> = Vec::new();
        for x in strecken {
            match lauf.last_mut() {
                Some(l) if x.0 <= l.1 + 1e-6 => l.1 = l.1.max(x.1),
                _ => lauf.push(x),
            }
        }
        let mitte = (self.s.0 + self.s.1) * 0.5;
        let rand = lauf.into_iter().find(|x| x.0 <= mitte && mitte <= x.1);
        rand.map_or((links, rechts), |x| (x.0.max(links), x.1.min(rechts)))
    }
}

/// Öffnungen aller Dachkörper dieses Dachs im Raster ihrer Traufe.
fn oeffnungen(b: &Book, d: &Dach, f: &[Flaeche], roh: &[Sparren]) -> Vec<Feld> {
    let mut out = Vec::new();
    for (id, x) in d.flaechen.iter().zip(f) {
        let Some(v) = b.volumes.bodies.iter().find(|v| v.id == *id) else { continue };
        let basis = d.teile[x.teil].basis(x.kante);
        let Some(r) = roh.iter().find(|r| r.teil == x.teil && d.teile[r.teil].basis(r.kante) == basis) else {
            continue;
        };
        let (a, u, m) = d.teile[x.teil].umrisskante(x.kante);
        for c in &v.cuts {
            let rand = c.rand();
            let spanne = |r: Pt| {
                rand.iter().map(|p| dot(*p - a, r)).fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
            };
            out.push(Feld {
                ids: vec![c.id.clone()],
                ebene: (x.teil, x.kante),
                s: spanne(u),
                t: spanne(m),
                raster: r.raster,
            });
        }
    }
    out
}

/// Sparrenlage im Projekt, an allen Dachöffnungen ausgewechselt. Ohne
/// eingegebenen Achsabstand gibt es keine.
pub(crate) fn verlegen(b: &Book, d: &Dach, f: &[Flaeche]) -> Option<Lage> {
    Some(verlegen_mit(b, d, f, lage(b, &d.id)?.abstand))
}
/// Dieselbe Lage mit einem anderen Achsabstand, ohne sie zu speichern.
fn verlegen_mit(b: &Book, d: &Dach, f: &[Flaeche], abstand: f64) -> Lage {
    let roh = legen(d, f, abstand);
    let mut felder = oeffnungen(b, d, f, &roh);
    'neu: loop {
        for i in 0..felder.len() {
            for j in i + 1..felder.len() {
                if felder[i].stoert(&felder[j]) {
                    let o = felder.remove(j);
                    felder[i].vereinen(o);
                    continue 'neu;
                }
            }
        }
        break;
    }
    felder.retain(Feld::kreuzt);
    let mut out = Lage::default();
    for r in roh {
        let mut frei = vec![r.t];
        let mut getroffen = false;
        for x in felder.iter().filter(|x| x.trifft(&r)) {
            getroffen = true;
            frei = frei
                .into_iter()
                .flat_map(|(u, o)| [(u, o.min(x.t.0)), (u.max(x.t.1), o)])
                .filter(|(u, o)| o > u)
                .collect();
        }
        if getroffen {
            out.sparren.extend(frei.into_iter().map(|t| r.abschnitt(d, t)).filter(|s| s.laenge > KLEIN));
        } else {
            out.sparren.push(r);
        }
    }
    for x in &felder {
        let (a, u, m) = d.teile[x.ebene.0].umrisskante(x.ebene.1);
        for (oben, t) in [(false, x.t.0), (true, x.t.1)] {
            // Waagerechte Längen der Sparren, die an diesem Wechsel enden.
            let stoss: Vec<(f64, usize)> = out
                .sparren
                .iter()
                .filter(|r| x.trifft(r) && ((if oben { r.t.0 } else { r.t.1 }) - t).abs() < NAHE)
                .map(|r| (r.t.1 - r.t.0, r.flaeche))
                .collect();
            let Some(&(_, flaeche)) = stoss.first() else { continue };
            let (s0, s1) = x.auflager(d, f, t);
            out.wechsel.push(Wechsel {
                oeffnungen: x.ids.clone(),
                oben,
                flaeche,
                a: a + u * s0 + m * t,
                b: a + u * s1 + m * t,
                laenge: s1 - s0,
                einzug: 0.5 * stoss.iter().map(|s| s.0).sum::<f64>() / stoss.len() as f64,
            });
        }
    }
    out
}

/// Grat- oder Kehlsparren. Eine waagerechte Kehle ist eine Rinne im Dach.
pub(super) fn schraeg(l: &Linie, art: Art) -> bool {
    l.art == art && (l.za - l.zb).abs() > NAHE
}
/// Mittlere Einzugsbreite eines Grat- oder Kehlsparrens: die halbe Grundfläche
/// der Schifter, die an ihm enden, geteilt durch seine Länge im Grundriss.
fn einzug_grat(d: &Dach, f: &[Flaeche], l: &Linie) -> f64 {
    let lang = l.a.dist(l.b);
    let v = (l.b - l.a) * (1. / lang);
    let (quer, mitte) = (Pt::new(-v.y, v.x), (l.a + l.b) * 0.5);
    let mut ebenen: Vec<(usize, usize)> = Vec::new();
    for seite in [1e-3, -1e-3] {
        let probe = mitte + quer * seite;
        let hier = f.iter().find(|x| innen(&x.ring, probe)).map(|x| (x.teil, x.kante));
        ebenen.extend(hier.filter(|e| !ebenen.contains(e)));
    }
    let mut flaeche = 0.;
    for e in ebenen {
        let (_, u, _) = d.teile[e.0].umrisskante(e.1);
        let (p, q) = (dot(l.a, u), dot(l.b, u));
        let bis = Ebene { gx: u.x, gy: u.y, c: -p.max(q) };
        let ab = Ebene { gx: -u.x, gy: -u.y, c: p.min(q) };
        for x in f.iter().filter(|x| (x.teil, x.kante) == e) {
            flaeche += signed(&clip(&clip(&x.ring, bis), ab)).abs();
        }
    }
    0.5 * flaeche / lang
}
/// Liegt der Punkt auf der Linie, aber nicht an ihrem Ende?
fn auf(l: &Linie, p: Pt) -> bool {
    let lang = l.a.dist(l.b);
    let v = (l.b - l.a) * (1. / lang);
    let t = dot(p - l.a, v);
    t > NAHE && t < lang - NAHE && (l.a + v * t).dist(p) < NAHE
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stabart {
    Sparren,
    /// Sparren, der an einem Grat- oder Kehlsparren endet.
    Schifter,
    Gratsparren,
    Kehlsparren,
    Wechsel,
}
impl Stabart {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Sparren => "Sparren",
            Self::Schifter => "Schifter",
            Self::Gratsparren => "Gratsparren",
            Self::Kehlsparren => "Kehlsparren",
            Self::Wechsel => "Wechsel",
        }
    }
}

/// Ein Stab der Sparrenlage für die Tragangaben. Querschnitt und Nachweis sind
/// offen und stehen deshalb nicht hier.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Stab {
    /// Dauerhafte Kennung. Sparren heißen nach Dachteil, Traufe und Fußpunkt,
    /// Grat- und Kehlsparren nach beiden Enden, Wechsel nach ihrer Öffnung.
    /// Verschobene Sparren erben so keine fremde Angabe.
    #[serde(skip)]
    pub key: String,
    #[serde(skip)]
    pub name: String,
    pub art: Stabart,
    /// Enden an der Dachhaut, unten zuerst. Höhe über dem Bezugsgeschoss.
    pub von: [f64; 3],
    pub bis: [f64; 3],
    /// Wahre Länge in Metern.
    pub laenge: f64,
    /// Neigung in Grad.
    pub neigung: f64,
    /// Im Grundriss gemessen, an Grat und Kehle als Mittelwert.
    pub einzug: f64,
}
impl Stab {
    /// Maße in einer Zeile.
    pub fn text(&self) -> String {
        let mittel = match self.art {
            Stabart::Gratsparren | Stabart::Kehlsparren => "Mittlere Einzugsbreite",
            _ => "Einzugsbreite",
        };
        format!(
            "Länge {:.2} m · Neigung {:.1}° · {mittel} {:.2} m",
            self.laenge, self.neigung, self.einzug
        )
        .replace('.', ",")
    }
}

/// Ganze Millimeter für die Kennung. Der kleine Zuschlag hält Maße auf halben
/// Millimetern trotz Rechenrauschen auf derselben Seite.
fn mm(v: f64) -> i64 {
    (v * 1000. + 0.013).round() as i64
}
/// Name der Öffnung, wie ihn die Dachbauteile führen.
fn oeffnungsname(b: &Book, d: &Dach, id: &str) -> String {
    let zuege = crate::schornstein::durchfuehrungen(b); // BIM-37
    let einbau = b.dacheinbauten.liste.iter().chain(&zuege).find(|e| e.oeffnung_id() == id).map(|e| e.name.trim().to_owned());
    let gaube = || d.gauben.iter().find(|g| format!("{}-o", g.id) == id).map(|g| g.art.titel().to_owned());
    einbau.or_else(gaube).unwrap_or_else(|| "Dachöffnung".into())
}

/// Alle Stäbe der Sparrenlage eines Dachs. Leer ohne Sparrenlage.
pub(crate) fn staebe(b: &Book, d: &Dach) -> Vec<Stab> {
    lage(b, &d.id).map_or_else(Vec::new, |l| staebe_mit(b, d, l.abstand))
}
/// LIVE-05: Stäbe mit angenommenem Achsabstand für den Überschlag.
pub(crate) fn staebe_mit(b: &Book, d: &Dach, abstand: f64) -> Vec<Stab> {
    let Ok(f) = d.flaechen() else { return Vec::new() };
    let l = verlegen_mit(b, d, &f, abstand);
    let schraege: Vec<Linie> =
        linien(&f).into_iter().filter(|l| schraeg(l, Art::Grat) || schraeg(l, Art::Kehle)).collect();
    let punkt = |p: Pt, i: usize| [p.x, p.y, f[i].ebene.at(p)];
    let mut out = Vec::new();
    for r in &l.sparren {
        let schifter = schraege.iter().any(|x| auf(x, r.a) || auf(x, r.b));
        let art = if schifter { Stabart::Schifter } else { Stabart::Sparren };
        let stueck = l.sparren.iter().filter(|x| {
            (x.teil, x.kante, x.achse) == (r.teil, r.kante, r.achse) && x.t.0 < r.t.0
        });
        let zusatz = match stueck.count() {
            0 => String::new(),
            n => format!(" · Stück {}", n + 1),
        };
        out.push(Stab {
            key: format!(
                "dach/{}/sparren/{}_{}_{}_{}",
                d.id,
                r.teil + 1,
                d.teile[r.teil].basis(r.kante) + 1,
                mm(r.s),
                mm(r.t.0)
            ),
            name: format!(
                "{} · {} {} · Achse {}{zusatz}",
                d.name,
                art.titel(),
                d.teilname((r.teil, r.kante)),
                r.achse + 1
            ),
            art,
            von: punkt(r.a, r.flaeche),
            bis: punkt(r.b, r.flaeche),
            laenge: r.laenge,
            neigung: f[r.flaeche].neigung,
            einzug: r.einzug,
        });
    }
    let null = d.umriss.first().copied().unwrap_or_default();
    for (art, wort, titel) in [
        (Art::Grat, "gratsparren", Stabart::Gratsparren),
        (Art::Kehle, "kehlsparren", Stabart::Kehlsparren),
    ] {
        for (n, x) in schraege.iter().filter(|x| x.art == art).enumerate() {
            let (fuss, kopf) = if x.za <= x.zb { ((x.a, x.za), (x.b, x.zb)) } else { ((x.b, x.zb), (x.a, x.za)) };
            let (p, q) = (fuss.0 - null, kopf.0 - null);
            out.push(Stab {
                key: format!("dach/{}/{wort}/{}_{}_{}_{}", d.id, mm(p.x), mm(p.y), mm(q.x), mm(q.y)),
                name: format!("{} · {} {}", d.name, titel.titel(), n + 1),
                art: titel,
                von: [fuss.0.x, fuss.0.y, fuss.1],
                bis: [kopf.0.x, kopf.0.y, kopf.1],
                laenge: x.laenge(),
                neigung: ((kopf.1 - fuss.1) / x.a.dist(x.b)).atan().to_degrees(),
                einzug: einzug_grat(d, &f, x),
            });
        }
    }
    for w in &l.wechsel {
        let namen: Vec<String> = w.oeffnungen.iter().map(|id| oeffnungsname(b, d, id)).collect();
        let (wort, seite) = if w.oben { ("über", "oben") } else { ("unter", "unten") };
        out.push(Stab {
            key: format!("dach/{}/wechsel/{}/{seite}", d.id, w.oeffnungen[0]),
            name: format!("{} · Wechsel {wort} {}", d.name, namen.join(" und ")),
            art: Stabart::Wechsel,
            von: punkt(w.a, w.flaeche),
            bis: punkt(w.b, w.flaeche),
            laenge: w.laenge,
            neigung: 0.,
            einzug: w.einzug,
        });
    }
    out
}
