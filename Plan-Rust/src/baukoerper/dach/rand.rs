//! BIM-13 · Dachrand: Rinne und Fallrohr an der Traufe, Abdeckung der Attika.
//!
//! Rinnen und Fallrohre stehen in der Dachentwässerung (REG-01), die Abläufe
//! im Dach. Hier entsteht daraus nur die Geometrie. Aufsicht, 3D, Schnitt und
//! Mengen lesen dieselben Körper. Fehlende Maße bleiben offen: Ohne
//! Querschnitt gibt es keinen Körper, ohne Höhenlage keine Rohrlänge.
//!
//! Festlegungen der Darstellung, keine Fachwerte:
//! * Die Rinne liegt mit ihrer Rückseite an der Dachkante.
//! * Rinnen erhalten 4 mm Wandung, damit sie als offene Rinne lesbar sind.
//! * Steht das Fallrohr neben dem Ablauf, läuft der Versatz unter 45°.
use super::flaechen::{clip, linien, Art, Ebene, Flaeche};
use super::umriss::versatz;
use super::werkzeug::abstand;
use super::*;
use crate::app::{sem, INK, SUB, WHITE};
use crate::kern::Doc;
use crate::regenwasser::{Bauform, Fallrohr, Rinne};
use eframe::egui::{vec2, Align2, Color32, Painter, Pos2, Shape, Stroke, Vec2};

pub(crate) mod traufe;

const WANDUNG: f64 = 0.004;
const BOGEN: usize = 10;
const ROHR: usize = 12;
const ZINK: [u8; 3] = [150, 160, 166];
const STEIN: [u8; 3] = [198, 196, 188];

/// Punkt im Grundriss mit Höhe.
type P3 = (Pt, f64);

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn m(mm: Option<f64>) -> f64 {
    mm.unwrap_or(0.) / 1000.
}

/// Was an einem Bauteil noch offen ist oder nicht dargestellt werden kann.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Offen {
    Bauform,
    Zuschnitt,
    Breite,
    Tiefe,
    Gefaelle,
    Richtung,
    Hoehenlage,
    HinterAttika,
    Traufe,
    Durchmesser,
    Unten,
    Anschluss,
    Versatz,
    WeitereAblaeufe,
    Abdeckung,
    Dicke,
    Aussen,
    Innen,
    Tropfkante,
    Umriss,
    Hoehe,
    Kerve,
    Abstand,
    Auskragung,
    Sparren,
}
impl Offen {
    /// Deutsch, Italienisch, Englisch, Französisch.
    fn texte(self) -> [&'static str; 4] {
        match self {
            Self::Bauform => ["Bauform", "forma", "shape", "forme"],
            Self::Zuschnitt => ["Zuschnitt", "sviluppo", "girth", "développé"],
            Self::Breite => ["Breite", "larghezza", "width", "largeur"],
            Self::Tiefe => ["Tiefe", "profondità", "depth", "profondeur"],
            Self::Gefaelle => ["Gefälle", "pendenza", "fall", "pente"],
            Self::Richtung => {
                ["Gefällerichtung ohne Ablauf", "direzione di pendenza senza scarico", "fall direction without outlet", "sens de pente sans naissance"]
            }
            Self::Hoehenlage => ["Höhenlage", "quota", "level", "altitude"],
            Self::HinterAttika => {
                ["hinter der Attika nicht dargestellt", "dietro l'attico, non rappresentata", "behind parapet, not shown", "derrière l'acrotère, non représentée"]
            }
            Self::Traufe => ["Traufe fehlt", "gronda mancante", "eaves missing", "égout manquant"],
            Self::Durchmesser => ["Durchmesser", "diametro", "diameter", "diamètre"],
            Self::Unten => ["unteres Ende", "estremità inferiore", "lower end", "extrémité basse"],
            Self::Anschluss => ["Anschluss an eine Rinne", "raccordo alla grondaia", "gutter connection", "raccord à la gouttière"],
            Self::Versatz => ["Höhe für den Versatz reicht nicht", "altezza insufficiente per lo spostamento", "not enough height for offset", "hauteur insuffisante pour le dévoiement"],
            Self::WeitereAblaeufe => ["Leitung zu weiteren Abläufen", "collegamento ad altri scarichi", "pipe to further outlets", "raccord aux autres naissances"],
            Self::Abdeckung => ["Abdeckung", "copertina", "coping", "couvertine"],
            Self::Dicke => ["Dicke", "spessore", "thickness", "épaisseur"],
            Self::Aussen => ["Überstand außen", "sporto esterno", "outer overhang", "débord extérieur"],
            Self::Innen => ["Überstand innen", "sporto interno", "inner overhang", "débord intérieur"],
            Self::Tropfkante => ["Tropfkante", "gocciolatoio", "drip edge", "larmier"],
            Self::Umriss => ["Umriss für den Überstand zu eng", "contorno troppo stretto", "outline too tight", "contour trop étroit"],
            Self::Hoehe => ["Höhe", "altezza", "height", "hauteur"],
            Self::Kerve => ["Kerventiefe", "profondità dell'intaglio", "birdsmouth depth", "profondeur d'entaille"],
            Self::Abstand => {
                ["Abstand von der Außenwandflucht", "distanza dal filo esterno", "distance from outer wall face", "distance au nu extérieur"]
            }
            Self::Auskragung => ["Überstand am Giebel", "sporto sul timpano", "overhang at gable", "débord au pignon"],
            Self::Sparren => {
                ["Dachtyp ohne Sparren, nicht dargestellt", "copertura senza puntoni, non rappresentata", "roof type without rafters, not shown", "toiture sans chevrons, non représentée"]
            }
        }
    }
    pub fn text(self) -> &'static str {
        self.texte()[0]
    }
}

/// Körper aus konvexen Stücken. Die Dreiecke zeigen nach außen.
#[derive(Clone, Debug, Default)]
pub(crate) struct Koerper {
    pub farbe: [u8; 3],
    pub dreiecke: Vec<[P3; 3]>,
    /// Ecken der konvexen Stücke für den Schnitt.
    pub teile: Vec<Vec<P3>>,
}
impl Koerper {
    fn neu(farbe: [u8; 3]) -> Self {
        Self { farbe, ..Default::default() }
    }
    /// Strang zwischen zwei gleich langen Querschnitten. `seiten[j]` zeichnet
    /// die Seite von Ecke j zu j + 1, `enden` die Stirnflächen.
    fn strang(&mut self, von: &[P3], bis: &[P3], seiten: impl Fn(usize) -> bool, enden: [bool; 2]) {
        let n = von.len();
        for j in (0..n).filter(|j| seiten(*j)) {
            let k = (j + 1) % n;
            self.dreiecke.push([von[j], bis[j], bis[k]]);
            self.dreiecke.push([von[j], bis[k], von[k]]);
        }
        for j in 2..n {
            if enden[0] {
                self.dreiecke.push([von[0], von[j - 1], von[j]]);
            }
            if enden[1] {
                self.dreiecke.push([bis[0], bis[j], bis[j - 1]]);
            }
        }
        self.teile.push(von.iter().chain(bis).copied().collect());
    }
    /// Lotrechter Körper über einem konvexen Grundriss gegen den Uhrzeigersinn.
    fn saeule(&mut self, ring: &[Pt], oben: &[f64], unten: &[f64], seiten: impl Fn(usize) -> bool) {
        let auf = |z: &[f64]| -> Vec<P3> { ring.iter().copied().zip(z.iter().copied()).collect() };
        self.strang(&auf(oben), &auf(unten), seiten, [true, true]);
    }
}

/// Schnittflächen des Körpers mit der lotrechten Ebene durch a → b, als
/// konvexe Vielecke (Lage ab a, Höhe über Projekt-Null).
pub(crate) fn schnitt(k: &Koerper, a: Pt, b: Pt) -> Vec<Vec<(f64, f64)>> {
    let len = a.dist(b);
    if len < 1e-9 {
        return Vec::new();
    }
    let u = (b - a) * (1. / len);
    let mut out = Vec::new();
    for teil in &k.teile {
        let s: Vec<(f64, f64, f64)> = teil.iter().map(|&(p, z)| (cross(u, p - a), dot(u, p - a), z)).collect();
        let mut punkte: Vec<Pt> = s.iter().filter(|q| q.0.abs() < 1e-9).map(|q| Pt::new(q.1, q.2)).collect();
        for (i, p) in s.iter().enumerate() {
            for q in &s[..i] {
                if p.0 * q.0 < 0. && p.0.abs() >= 1e-9 && q.0.abs() >= 1e-9 {
                    let t = p.0 / (p.0 - q.0);
                    punkte.push(Pt::new(p.1 + (q.1 - p.1) * t, p.2 + (q.2 - p.2) * t));
                }
            }
        }
        let huelle = huelle(punkte);
        if huelle.len() < 3 {
            continue;
        }
        let links = clip(&huelle, Ebene { gx: -1., gy: 0., c: 0. });
        if links.is_empty() {
            continue;
        }
        let beide = clip(&links, Ebene { gx: 1., gy: 0., c: -len });
        if !beide.is_empty() {
            out.push(beide.iter().map(|p| (p.x, p.y)).collect());
        }
    }
    out
}
/// Konvexe Hülle gegen den Uhrzeigersinn.
fn huelle(mut p: Vec<Pt>) -> Vec<Pt> {
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup_by(|a, b| a.dist(*b) < 1e-9);
    if p.len() < 3 {
        return p;
    }
    let halb = |it: &mut dyn Iterator<Item = Pt>| {
        let mut h: Vec<Pt> = Vec::new();
        for q in it {
            while h.len() > 1 && cross(h[h.len() - 1] - h[h.len() - 2], q - h[h.len() - 1]) <= 1e-13 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    };
    let mut out = halb(&mut p.iter().copied());
    out.extend(halb(&mut p.iter().rev().copied()));
    out
}

/// Sichtbares, gerades Stück einer Traufe. Das Dach liegt links von a → b.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Abschnitt {
    pub teil: usize,
    pub kante: usize,
    pub a: Pt,
    pub b: Pt,
    /// OK Dachhaut über dem Bezugsgeschoss.
    pub z: f64,
}
impl Abschnitt {
    pub fn laenge(&self) -> f64 {
        self.a.dist(self.b)
    }
    pub fn richtung(&self) -> Pt {
        (self.b - self.a) * (1. / self.laenge())
    }
    /// Nach außen.
    pub fn normale(&self) -> Pt {
        let u = self.richtung();
        Pt::new(u.y, -u.x)
    }
    /// Lage des nächsten Punkts ab `a`.
    pub fn lage(&self, p: Pt) -> f64 {
        dot(p - self.a, self.richtung()).clamp(0., self.laenge())
    }
    pub fn punkt(&self, t: f64) -> Pt {
        self.a + self.richtung() * t
    }
}

/// Alle sichtbaren Traufen, je Dachteil und Kante zusammengefasst.
pub(crate) fn abschnitte(f: &[Flaeche]) -> Vec<Abschnitt> {
    let traufen: Vec<Linie> = linien(f).into_iter().filter(|l| l.art == Art::Traufe).collect();
    let mut out: Vec<Abschnitt> = Vec::new();
    for x in f {
        let n = x.ring.len();
        for i in 0..n {
            let (a, b) = (x.ring[i], x.ring[(i + 1) % n]);
            let len = a.dist(b);
            if len < 1e-6 || (x.ebene.at(a) - x.ebene.at(b)).abs() > 1e-6 {
                continue;
            }
            let u = (b - a) * (1. / len);
            for l in &traufen {
                if [l.a, l.b].iter().any(|p| cross(u, *p - a).abs() > 1e-6) || (l.za - x.ebene.at(a)).abs() > 1e-6 {
                    continue;
                }
                let (s, t) = (dot(l.a - a, u), dot(l.b - a, u));
                let (lo, hi) = (s.min(t).max(0.), s.max(t).min(len));
                if hi - lo > 1e-6 {
                    out.push(Abschnitt { teil: x.teil, kante: x.kante, a: a + u * lo, b: a + u * hi, z: x.ebene.at(a) });
                }
            }
        }
    }
    'neu: loop {
        for i in 0..out.len() {
            for j in 0..out.len() {
                let (p, q) = (out[i], out[j]);
                if i != j
                    && (p.teil, p.kante) == (q.teil, q.kante)
                    && p.b.dist(q.a) < 1e-6
                    && cross(p.richtung(), q.richtung()).abs() < 1e-9
                {
                    out[i].b = q.b;
                    out.remove(j);
                    continue 'neu;
                }
            }
        }
        return out;
    }
}

/// Was am Anfang oder Ende eines Rinnenstücks liegt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ecke {
    /// Freies Ende mit Endstück.
    Ende,
    /// Die nächste Rinne läuft in derselben Flucht weiter.
    Gerade,
    Aussen,
    Innen,
}

/// Rinne vor einem Traufabschnitt.
#[derive(Clone, Debug)]
pub(crate) struct Rinnenstueck {
    pub ab: Abschnitt,
    /// Am Anfang und am Ende.
    pub ecken: [Ecke; 2],
    /// Längsversatz der Gehrung je Meter Abstand von der Traufe.
    gehrung: [f64; 2],
    /// Knickpunkte: Lage ab dem Anfang, Weg zum Ablauf, Tiefe unter dem
    /// Hochpunkt.
    pub verlauf: Vec<(f64, f64, f64)>,
}
impl Rinnenstueck {
    /// Punkt mit Abstand `s` vor der Traufe, an Ecken auf der Gehrung.
    fn ort(&self, i: usize, s: f64) -> Pt {
        let k = if i == 0 {
            self.gehrung[0]
        } else if i + 1 == self.verlauf.len() {
            self.gehrung[1]
        } else {
            0.
        };
        self.ab.a + self.ab.richtung() * (self.verlauf[i].0 + s * k) + self.ab.normale() * s
    }
    /// Tiefe der Oberkante unter dem Hochpunkt an der Stelle `t`.
    fn tiefe(&self, t: f64) -> f64 {
        let v = &self.verlauf;
        let i = v.iter().position(|x| x.0 >= t - 1e-9).unwrap_or(v.len() - 1).max(1);
        let (p, q) = (v[i - 1], v[i]);
        let l = (q.0 - p.0).max(1e-12);
        p.2 + (q.2 - p.2) * ((t - p.0) / l).clamp(0., 1.)
    }
}
/// Stelle, an der ein Ablauf in der Rinne sitzt.
#[derive(Clone, Debug)]
pub(crate) struct Auslauf {
    pub ablauf: String,
    pub stueck: usize,
    pub t: f64,
}
/// Eine Rinne aus der Dachentwässerung mit ihrer Lage am Dach.
#[derive(Clone, Debug)]
pub(crate) struct Lauf<'a> {
    pub rinne: &'a Rinne,
    pub ix: usize,
    /// Bezugsgeschoss über Projekt-Null.
    null: f64,
    pub stuecke: Vec<Rinnenstueck>,
    pub auslaeufe: Vec<Auslauf>,
    pub offen: Vec<Offen>,
}
impl Lauf<'_> {
    /// Länge an der Dachkante.
    pub fn laenge(&self) -> f64 {
        self.stuecke.iter().map(|s| s.ab.laenge()).sum()
    }
    /// (Außenecken, Innenecken, freie Enden).
    pub fn formstuecke(&self) -> (usize, usize, usize) {
        // Jede Ecke gehört zu zwei Stücken. Gezählt wird sie an dem Stück,
        // das dort anfängt, auch wenn eine andere Rinne anschließt.
        let anfang = |e: Ecke| self.stuecke.iter().filter(|s| s.ecken[0] == e).count();
        let enden = self.stuecke.iter().flat_map(|s| s.ecken).filter(|e| *e == Ecke::Ende).count();
        (anfang(Ecke::Aussen), anfang(Ecke::Innen), enden)
    }
    /// Oberkante über Projekt-Null.
    pub fn oben(&self, s: &Rinnenstueck, t: f64) -> f64 {
        self.null + s.ab.z - m(self.rinne.masse.absenkung) - s.tiefe(t)
    }
    /// Körper, sobald der Querschnitt feststeht.
    pub fn koerper(&self) -> Option<Koerper> {
        let (form, b, t) = self.rinne.masse.querschnitt()?;
        let mut k = Koerper::neu(ZINK);
        let (aussen, innen) = profil(form, b, t);
        for s in &self.stuecke {
            let n = s.verlauf.len();
            let setze = |q: &[(f64, f64)], i: usize| -> Vec<P3> {
                let z = self.oben(s, s.verlauf[i].0);
                q.iter().map(|&(x, tief)| (s.ort(i, x), z - tief)).collect()
            };
            let felder = aussen.len() - 1;
            for i in 1..n {
                for j in 0..felder {
                    let q = [aussen[j], aussen[j + 1], innen[j + 1], innen[j]];
                    // Stöße zwischen den Feldern und den Knickpunkten entfallen.
                    k.strang(&setze(&q, i - 1), &setze(&q, i), |e| match e {
                        1 => j + 1 == felder,
                        3 => j == 0,
                        _ => true,
                    }, [i == 1, i + 1 == n]);
                }
            }
            for (ende, i) in [(0, 0), (1, n - 1)] {
                if s.ecken[ende] != Ecke::Ende {
                    continue;
                }
                let boden = setze(&innen, i);
                let schub = s.ab.richtung() * if ende == 0 { WANDUNG } else { -WANDUNG };
                let nach: Vec<P3> = boden.iter().map(|&(p, z)| (p + schub, z)).collect();
                let (von, bis) = if ende == 0 { (&boden, &nach) } else { (&nach, &boden) };
                k.strang(von, bis, |_| true, [true, true]);
            }
        }
        Some(k)
    }
}
/// Äußerer und innerer Linienzug des Querschnitts als (Abstand von der
/// Traufe, Tiefe), von der Rückseite zur Wulst.
fn profil(form: Bauform, b: f64, t: f64) -> (Vec<(f64, f64)>, Vec<(f64, f64)>) {
    let w = WANDUNG.min(b * 0.2);
    match form {
        Bauform::Halbrund => {
            let r = b * 0.5;
            let bogen = |r1: f64| {
                (0..=BOGEN)
                    .map(|j| {
                        let (s, c) = (std::f64::consts::PI * j as f64 / BOGEN as f64).sin_cos();
                        (r - r1 * c, r1 * s)
                    })
                    .collect()
            };
            (bogen(r), bogen(r - w))
        }
        Bauform::Kasten => (vec![(0., 0.), (0., t), (b, t), (b, 0.)], vec![(w, 0.), (w, t - w), (b - w, t - w), (b - w, 0.)]),
    }
}

fn hat_traufe(r: &Rinne, a: &Abschnitt) -> bool {
    r.traufen.iter().any(|t| (t.teil, t.kante) == (a.teil, a.kante))
}

/// Ecke am Anfang (0) oder Ende (1) eines Abschnitts zwischen den Traufen
/// `alle`, dazu der Längsversatz der Gehrung je Meter Abstand vor der Traufe.
fn ecke(alle: &[Abschnitt], a: &Abschnitt, ende: usize) -> (Ecke, f64) {
    let nachbar = alle.iter().find(|q| {
        (q.z - a.z).abs() < 1e-4 && if ende == 0 { q.b.dist(a.a) < 1e-6 } else { q.a.dist(a.b) < 1e-6 }
    });
    let Some(q) = nachbar else { return (Ecke::Ende, 0.) };
    let (n1, n2) = (a.normale(), q.normale());
    let c = 1. + dot(n1, n2);
    if c < 0.05 {
        return (Ecke::Ende, 0.);
    }
    let k = dot((n1 + n2) * (1. / c), a.richtung());
    let dreht = if ende == 0 { cross(q.richtung(), a.richtung()) } else { cross(a.richtung(), q.richtung()) };
    let art = match dreht {
        x if x > 1e-6 => Ecke::Aussen,
        x if x < -1e-6 => Ecke::Innen,
        _ => Ecke::Gerade,
    };
    (art, k)
}

/// Alle Rinnen eines Dachs mit Lage, Ecken und Gefälle.
pub(crate) fn laeufe<'a>(book: &'a Book, d: &Dach) -> Vec<Lauf<'a>> {
    let rinnen: Vec<&Rinne> = book.regenwasser.rinnen.iter().filter(|r| r.dach == d.id).collect();
    let (Some(ix), false) = (wand::ebene_von(book, d), rinnen.is_empty()) else { return Vec::new() };
    let null = wand::hoehe_von(book, ix);
    let alle = d.flaechen().map(|f| abschnitte(&f)).unwrap_or_default();
    // Traufen mit Rinne. An gemeinsamen Ecken laufen sie auf Gehrung.
    let belegt: Vec<Abschnitt> = alle.iter().copied().filter(|a| rinnen.iter().any(|r| hat_traufe(r, a))).collect();
    rinnen
        .into_iter()
        .map(|rinne| {
            let mut offen = Vec::new();
            let eigene: Vec<Abschnitt> = alle.iter().copied().filter(|a| hat_traufe(rinne, a)).collect();
            if d.attika.is_some() {
                return Lauf { rinne, ix, null, stuecke: Vec::new(), auslaeufe: Vec::new(), offen: vec![Offen::HinterAttika] };
            }
            if eigene.is_empty() {
                offen.push(Offen::Traufe);
            }
            let mut auslaeufe = Vec::new();
            for a in d.ablaeufe.iter().filter(|a| rinne.ablaeufe.contains(&a.id)) {
                let nah = (0..eigene.len()).min_by(|i, j| {
                    let w = |i: usize| abstand(a.ort, eigene[i].a, eigene[i].b);
                    w(*i).total_cmp(&w(*j))
                });
                if let Some(stueck) = nah {
                    auslaeufe.push(Auslauf { ablauf: a.id.clone(), stueck, t: eigene[stueck].lage(a.ort) });
                }
            }
            let mass = &rinne.masse;
            for (fehlt, was) in [
                (mass.bauform.is_none(), Offen::Bauform),
                (mass.zuschnitt.is_none(), Offen::Zuschnitt),
                (mass.breite.is_none(), Offen::Breite),
                (mass.bauform == Some(Bauform::Kasten) && mass.tiefe.is_none(), Offen::Tiefe),
                (mass.gefaelle.is_none(), Offen::Gefaelle),
                (mass.absenkung.is_none(), Offen::Hoehenlage),
            ] {
                if fehlt {
                    offen.push(was);
                }
            }
            let mut stuecke: Vec<Rinnenstueck> = eigene
                .iter()
                .map(|a| {
                    let (e0, e1) = (ecke(&belegt, a, 0), ecke(&belegt, a, 1));
                    Rinnenstueck { ab: *a, ecken: [e0.0, e1.0], gehrung: [e0.1, e1.1], verlauf: vec![(0., 0., 0.), (a.laenge(), 0., 0.)] }
                })
                .collect();
            for (kette, zu) in ketten(&eigene) {
                if !gefaelle(&mut stuecke, &kette, zu, &auslaeufe, m(mass.gefaelle)) && !offen.contains(&Offen::Richtung) {
                    offen.push(Offen::Richtung);
                }
            }
            Lauf { rinne, ix, null, stuecke, auslaeufe, offen }
        })
        .collect()
}

/// Zusammenhängende Abschnitte in Laufrichtung. `true` für einen Ring.
fn ketten(a: &[Abschnitt]) -> Vec<(Vec<usize>, bool)> {
    let passt = |i: usize, j: usize| i != j && a[i].b.dist(a[j].a) < 1e-6 && (a[i].z - a[j].z).abs() < 1e-4;
    let mut frei: Vec<usize> = (0..a.len()).collect();
    let mut out = Vec::new();
    while !frei.is_empty() {
        // Anfang ohne Vorgänger, sonst ist es ein Ring.
        let start = frei.iter().copied().find(|&j| !frei.iter().any(|&i| passt(i, j))).unwrap_or(frei[0]);
        let mut kette = vec![start];
        frei.retain(|x| *x != start);
        while let Some(j) = frei.iter().copied().find(|&j| passt(kette[kette.len() - 1], j)) {
            kette.push(j);
            frei.retain(|x| *x != j);
        }
        let zu = kette.len() > 2 && passt(kette[kette.len() - 1], start);
        out.push((kette, zu));
    }
    out
}

/// Verlauf entlang der Kette: jede Stelle fällt zum nächsten Ablauf. Die
/// Hochpunkte liegen gleich hoch wie der höchste Punkt der Rinne oder tiefer.
/// `false`, wenn die Kette keinen Ablauf hat.
fn gefaelle(s: &mut [Rinnenstueck], kette: &[usize], zu: bool, aus: &[Auslauf], g: f64) -> bool {
    let mut anfang = vec![0.; kette.len()];
    for i in 1..kette.len() {
        anfang[i] = anfang[i - 1] + s[kette[i - 1]].ab.laenge();
    }
    let letzte = kette.len() - 1;
    let gesamt = anfang[letzte] + s[kette[letzte]].ab.laenge();
    let mut q: Vec<f64> =
        aus.iter().filter_map(|a| kette.iter().position(|k| *k == a.stueck).map(|i| anfang[i] + a.t)).collect();
    if q.is_empty() {
        return false;
    }
    q.sort_by(f64::total_cmp);
    let weg = |x: f64| {
        q.iter()
            .map(|a| {
                let d = (x - a).abs();
                if zu { d.min(gesamt - d) } else { d }
            })
            .fold(f64::INFINITY, f64::min)
    };
    let mut knicke = q.clone();
    knicke.extend(q.windows(2).map(|w| (w[0] + w[1]) * 0.5));
    if zu {
        let x = (q[q.len() - 1] + q[0] + gesamt) * 0.5;
        knicke.push(if x > gesamt { x - gesamt } else { x });
    }
    knicke.extend([0., gesamt]);
    let weit = knicke.iter().map(|x| weg(*x)).fold(0., f64::max);
    for (i, &k) in kette.iter().enumerate() {
        let len = s[k].ab.laenge();
        let mut t: Vec<f64> = knicke.iter().map(|x| x - anfang[i]).filter(|t| *t > 1e-6 && *t < len - 1e-6).collect();
        t.extend([0., len]);
        t.sort_by(f64::total_cmp);
        t.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        s[k].verlauf = t
            .into_iter()
            .map(|t| {
                let w = weg(anfang[i] + t);
                (t, w, g * (weit - w))
            })
            .collect();
    }
    true
}

/// Ein Fallrohr der Dachentwässerung mit seiner Lage.
#[derive(Clone, Debug)]
pub(crate) struct Rohr<'a> {
    pub rohr: &'a Fallrohr,
    pub ix: usize,
    /// Ablauf im Dach, an dem das Rohr hängt.
    pub ablauf: String,
    /// Stelle unter der Rinne, sonst der Ablauf.
    pub auslauf: Pt,
    /// Achse des Rohrs.
    pub ort: Pt,
    /// Ohne vollständige Höhen bleibt die Länge offen.
    pub laenge: Option<f64>,
    /// Knickpunkte der Achse von oben nach unten.
    weg: Vec<P3>,
    pub offen: Vec<Offen>,
}
impl Rohr<'_> {
    /// Waagerechter Versatz zwischen Rinne und Rohrachse.
    pub fn versatz(&self) -> f64 {
        self.auslauf.dist(self.ort)
    }
    pub fn koerper(&self) -> Option<Koerper> {
        let r = self.rohr.masse.durchmesser? / 2000.;
        if self.weg.len() < 2 {
            return None;
        }
        let mut k = Koerper::neu(ZINK);
        let ring = |(p, z): P3| -> Vec<P3> {
            (0..ROHR)
                .map(|i| {
                    let (s, c) = (std::f64::consts::TAU * i as f64 / ROHR as f64).sin_cos();
                    (p + Pt::new(c * r, s * r), z)
                })
                .collect()
        };
        let n = self.weg.len();
        for i in 1..n {
            k.strang(&ring(self.weg[i - 1]), &ring(self.weg[i]), |_| true, [i == 1, i + 1 == n]);
        }
        Some(k)
    }
}

/// Fallrohre, deren Ablauf zu diesem Dach gehört.
pub(crate) fn rohre<'a>(book: &'a Book, d: &Dach, laeufe: &[Lauf]) -> Vec<Rohr<'a>> {
    let Some(ix) = wand::ebene_von(book, d) else { return Vec::new() };
    let mut out = Vec::new();
    for rohr in &book.regenwasser.fallrohre {
        let mut stellen = Vec::new();
        for a in d.ablaeufe.iter().filter(|a| rohr.ablaeufe.contains(&a.id)) {
            let halt = laeufe.iter().find_map(|l| l.auslaeufe.iter().find(|x| x.ablauf == a.id).map(|x| (l, x)));
            let ort = halt.map_or(a.ort, |(l, x)| {
                let s = &l.stuecke[x.stueck].ab;
                s.punkt(x.t) + s.normale() * (m(l.rinne.masse.breite) * 0.5)
            });
            stellen.push((a, halt, ort));
        }
        let ziel = rohr.masse.ort;
        let Some((a, halt, auslauf)) =
            stellen.iter().min_by(|p, q| ziel.map_or(0., |z| p.2.dist(z)).total_cmp(&ziel.map_or(0., |z| q.2.dist(z)))).cloned()
        else {
            continue;
        };
        let ort = ziel.unwrap_or(auslauf);
        let mut offen = Vec::new();
        if rohr.masse.durchmesser.is_none() {
            offen.push(Offen::Durchmesser);
        }
        if rohr.masse.unten.is_none() {
            offen.push(Offen::Unten);
        }
        if stellen.len() > 1 {
            offen.push(Offen::WeitereAblaeufe);
        }
        let (mut weg, mut laenge) = (Vec::new(), None);
        match halt {
            None => offen.push(Offen::Anschluss),
            Some((l, x)) => {
                let mass = &l.rinne.masse;
                if let (Some((_, _, tief)), Some(unten)) = (mass.querschnitt(), rohr.masse.unten) {
                    let oben = l.oben(&l.stuecke[x.stueck], x.t) - tief;
                    let quer = auslauf.dist(ort);
                    if oben - quer - unten < 0.01 {
                        offen.push(Offen::Versatz);
                    } else {
                        weg.push((auslauf, oben));
                        if quer > 0.005 {
                            weg.push((ort, oben - quer));
                        }
                        weg.push((ort, unten));
                        if mass.absenkung.is_some() && mass.gefaelle.is_some() {
                            laenge = Some(quer * std::f64::consts::SQRT_2 + oben - quer - unten);
                        }
                    }
                }
                if laenge.is_none() && !offen.contains(&Offen::Versatz) && (mass.absenkung.is_none() || mass.gefaelle.is_none() || mass.querschnitt().is_none()) {
                    offen.push(Offen::Hoehenlage);
                }
            }
        }
        out.push(Rohr { rohr, ix, ablauf: a.id.clone(), auslauf, ort, laenge, weg, offen });
    }
    out
}

/// Abdeckung über der Attikakrone.
#[derive(Clone, Debug)]
pub(crate) struct Krone {
    pub ix: usize,
    pub art: Option<Abdeckungsart>,
    /// Länge in der Mitte der Attika.
    pub laenge: f64,
    pub stuecke: usize,
    /// Oberfläche, beim Blech mit beiden Abkantungen.
    pub flaeche: Option<f64>,
    pub koerper: Option<Koerper>,
    /// Außen- und Innenrand je gedeckter Umrisskante.
    pub raender: Vec<[Pt; 4]>,
    pub offen: Vec<Offen>,
}

/// Unter diesen Umrisskanten steht eine Wand, die das Dach zur Attika führt.
fn gedeckt(doc: &Doc, book: &Book, d: &Dach, ix: usize, mitte: &[Pt]) -> Vec<bool> {
    let plan = book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
    let waende: Vec<_> = wand::aussenwaende(plan, book, d).into_iter().map(|w| w.0).filter(|w| wand::fuehrbar(book, w)).collect();
    let n = mitte.len();
    (0..n)
        .map(|i| {
            let (a, b) = (mitte[i], mitte[(i + 1) % n]);
            [0.25, 0.5, 0.75].iter().any(|t| {
                let p = a + (b - a) * *t;
                waende.iter().any(|w| abstand(p, w.a, w.b) < w.thick * 0.5 + 1e-3)
            })
        })
        .collect()
}

pub(crate) fn krone(doc: &Doc, book: &Book, d: &Dach) -> Option<Krone> {
    let attika = d.attika.filter(|_| d.waende)?;
    let ix = wand::ebene_von(book, d)?;
    let z = wand::hoehe_von(book, ix) + d.attika_oben()?;
    let n = d.umriss.len();
    let ring = |weite: f64| versatz(&d.umriss, &vec![weite; n]).ok();
    let mitte = ring(-attika.breite * 0.5)?;
    let deckt = gedeckt(doc, book, d, ix, &mitte);
    let kanten: Vec<usize> = (0..n).filter(|i| deckt[*i]).collect();
    let laenge = kanten.iter().map(|&i| mitte[i].dist(mitte[(i + 1) % n])).sum();
    let mut out = Krone {
        ix,
        art: None,
        laenge,
        stuecke: kanten.len(),
        flaeche: None,
        koerper: None,
        raender: Vec::new(),
        offen: Vec::new(),
    };
    let Some(x) = attika.abdeckung else {
        out.offen.push(Offen::Abdeckung);
        return Some(out);
    };
    out.art = Some(x.art);
    for (wert, was) in [
        (x.dicke, Offen::Dicke),
        (x.aussen, Offen::Aussen),
        (x.innen, Offen::Innen),
        (x.tropfkante, Offen::Tropfkante),
        (x.gefaelle, Offen::Gefaelle),
    ] {
        if wert.is_none() {
            out.offen.push(was);
        }
    }
    let (aussen, innen) = (m(x.aussen), attika.breite + m(x.innen));
    let (Some(ra), Some(ri)) = (ring(aussen), ring(-innen)) else {
        out.offen.push(Offen::Umriss);
        return Some(out);
    };
    let viereck = |a: &[Pt], b: &[Pt], i: usize| {
        let j = (i + 1) % n;
        [a[i], a[j], b[j], b[i]]
    };
    out.raender = kanten.iter().map(|&i| viereck(&ra, &ri, i)).collect();
    let g = x.gefaelle.unwrap_or(0.) / 100.;
    let schraeg = (1. + g * g).sqrt();
    let blech = x.art == Abdeckungsart::Blech;
    if let (Some(_), Some(_), Some(_), true) = (x.aussen, x.innen, x.gefaelle, !blech || x.tropfkante.is_some()) {
        let kant = if blech { m(x.tropfkante) } else { 0. };
        let summe = out.raender.iter().map(|q| super::signed(q) * schraeg + kant * (q[0].dist(q[1]) + q[2].dist(q[3])));
        out.flaeche = Some(summe.sum());
    }
    let Some(dicke) = x.dicke.map(|v| v / 1000.) else { return Some(out) };
    // Unterseite: an der inneren Kronenkante aufliegend, nach außen steigend.
    let unter = |weite: f64| z + g * (weite + attika.breite);
    let mut k = Koerper::neu(if blech { ZINK } else { STEIN });
    let mut band = |weit: f64, eng: f64, oben: [f64; 2], unten: [f64; 2]| {
        let (Some(a), Some(b)) = (ring(weit), ring(eng)) else { return false };
        for &i in &kanten {
            // Auf der Gehrung stößt das nächste Stück an, dort entfällt die Stirn.
            let (vor, nach) = (deckt[(i + n - 1) % n], deckt[(i + 1) % n]);
            k.saeule(&viereck(&a, &b, i), &[oben[0], oben[0], oben[1], oben[1]], &[unten[0], unten[0], unten[1], unten[1]], |e| match e {
                1 => !nach,
                3 => !vor,
                _ => true,
            });
        }
        true
    };
    let (ua, ui) = (unter(aussen), unter(-innen));
    let lot = dicke * schraeg;
    let mut gut = band(aussen, -innen, [ua + lot, ui + lot], [ua, ui]);
    if blech {
        if let Some(t) = x.tropfkante.map(|v| v / 1000.) {
            if aussen > dicke {
                gut &= band(aussen, aussen - dicke, [ua, unter(aussen - dicke)], [ua - t; 2]);
            }
            if m(x.innen) > dicke {
                gut &= band(dicke - innen, -innen, [unter(dicke - innen), ui], [ui - t; 2]);
            }
        }
    }
    if gut {
        out.koerper = Some(k);
    } else {
        out.offen.push(Offen::Umriss);
    }
    Some(out)
}

/// Alle Körper am Dachrand mit dem Index ihres Bezugsgeschosses.
pub(crate) fn koerper(doc: &Doc, book: &Book) -> Vec<(usize, Koerper)> {
    let mut out = Vec::new();
    for d in daecher(book) {
        let l = laeufe(book, d);
        out.extend(l.iter().filter_map(|x| Some((x.ix, x.koerper()?))));
        out.extend(rohre(book, d, &l).iter().filter_map(|x| Some((x.ix, x.koerper()?))));
        out.extend(krone(doc, book, d).and_then(|x| Some((x.ix, x.koerper?))));
        out.extend(traufe::hoelzer(book, d).iter().flat_map(|h| h.koerper().into_iter().map(|k| (h.ix, k))));
    }
    out
}
/// Dreiecke für 3D. Der Dachrand rückt mit seinem Dach nach oben.
pub(crate) fn flaechen3d(doc: &Doc, book: &Book, gap: f64, mut f: impl FnMut([P3; 3], [u8; 3])) {
    for (ix, k) in koerper(doc, book) {
        let dz = gap * (ix + 1) as f64;
        for t in &k.dreiecke {
            f(t.map(|(p, z)| (p, z + dz)), k.farbe);
        }
    }
}

/// Eine Mengenzeile. `flaeche` ist nur bei der Abdeckung belegt.
#[derive(Clone, Debug)]
pub(crate) struct Zeile {
    pub ix: usize,
    /// KOS-02 · Bauteilart für die Mengenliste.
    pub art: &'static str,
    /// Kennung von Rinne oder Fallrohr, leer bei der Abdeckung.
    pub id: String,
    pub dach: String,
    pub bauteil: String,
    pub ausfuehrung: String,
    /// KOS-02 · Bauform der Rinne, dazu Zuschnitt oder Durchmesser in mm.
    pub form: Option<&'static str>,
    pub mass: Option<f64>,
    pub stueck: usize,
    pub laenge: Option<f64>,
    pub flaeche: Option<Option<f64>>,
    pub offen: Vec<Offen>,
}

fn mm(v: f64) -> String {
    let t = format!("{v:.1}");
    t.strip_suffix(".0").map_or(t.clone(), str::to_string)
}

/// Mengen aller Rinnen, Fallrohre und Attikaabdeckungen eines Dachs in der
/// gewählten Sprache (0 Deutsch, 1 Italienisch, 2 Englisch, 3 Französisch).
pub(crate) fn zeilen(doc: &Doc, book: &Book, d: &Dach, sprache: usize) -> Vec<Zeile> {
    let s = |t: [&'static str; 4]| t[sprache.min(3)];
    let mut out = Vec::new();
    let l = laeufe(book, d);
    for x in &l {
        let mut text = Vec::new();
        let mass = &x.rinne.masse;
        if let Some(f) = mass.bauform {
            text.push(
                match f {
                    Bauform::Halbrund => s(["Halbrundrinne", "canale semicircolare", "half-round gutter", "gouttière demi-ronde"]),
                    Bauform::Kasten => s(["Kastenrinne", "canale quadro", "box gutter", "gouttière carrée"]),
                }
                .to_string(),
            );
        }
        if let Some(v) = mass.zuschnitt {
            text.push(format!("{} {} mm", s(["Zuschnitt", "sviluppo", "girth", "développé"]), mm(v)));
        }
        if let Some(v) = mass.gefaelle {
            text.push(format!("{} {} mm/m", s(["Gefälle", "pendenza", "fall", "pente"]), mm(v)));
        }
        let (a, i, e) = x.formstuecke();
        for (n, was) in [
            (a, s(["Außenecken", "angoli esterni", "external corners", "angles sortants"])),
            (i, s(["Innenecken", "angoli interni", "internal corners", "angles rentrants"])),
            (e, s(["Endstücke", "testate", "stop ends", "fonds"])),
        ] {
            if n > 0 {
                text.push(format!("{was} {n}"));
            }
        }
        out.push(Zeile {
            ix: x.ix,
            art: "dach/rinne",
            id: x.rinne.id.clone(),
            dach: d.name.clone(),
            bauteil: x.rinne.name.clone(),
            form: mass.bauform.map(|f| match f {
                Bauform::Halbrund => "Halbrund",
                Bauform::Kasten => "Kasten",
            }),
            mass: mass.zuschnitt,
            ausfuehrung: text.join(" · "),
            stueck: 1,
            laenge: (!x.stuecke.is_empty()).then(|| x.laenge()),
            flaeche: None,
            offen: x.offen.clone(),
        });
    }
    for x in rohre(book, d, &l) {
        let mut text = vec![s(["Fallrohr", "pluviale", "downpipe", "descente"]).to_string()];
        if let Some(v) = x.rohr.masse.durchmesser {
            text.push(format!("Ø {} mm", mm(v)));
        }
        if x.versatz() > 0.005 && x.laenge.is_some() {
            text.push(format!("{} {:.2} m · 45°", s(["Versatz", "spostamento", "offset", "dévoiement"]), x.versatz()));
        }
        out.push(Zeile {
            ix: x.ix,
            art: "dach/fallrohr",
            id: x.rohr.id.clone(),
            dach: d.name.clone(),
            bauteil: x.rohr.name.clone(),
            form: None,
            mass: x.rohr.masse.durchmesser,
            ausfuehrung: text.join(" · "),
            stueck: 1,
            laenge: x.laenge,
            flaeche: None,
            offen: x.offen.clone(),
        });
    }
    if let Some(x) = krone(doc, book, d) {
        let mut text = Vec::new();
        if let Some(a) = x.art {
            text.push(
                match a {
                    Abdeckungsart::Blech => s(["Blech", "lamiera", "sheet metal", "tôle"]),
                    Abdeckungsart::Platte => s(["Platte", "lastra", "slab", "dalle"]),
                }
                .to_string(),
            );
        }
        if let Some(a) = d.attika.and_then(|a| a.abdeckung) {
            if let Some(v) = a.dicke {
                text.push(format!("{} mm", mm(v)));
            }
            if let Some(v) = a.gefaelle {
                text.push(format!("{} {} %", s(["Gefälle", "pendenza", "fall", "pente"]), mm(v)));
            }
        }
        out.push(Zeile {
            ix: x.ix,
            art: "dach/abdeckung",
            id: String::new(),
            dach: d.name.clone(),
            bauteil: s(["Attikaabdeckung", "Copertina dell'attico", "Parapet coping", "Couvertine d'acrotère"]).into(),
            form: None,
            mass: None,
            ausfuehrung: text.join(" · "),
            stueck: x.stuecke,
            laenge: Some(x.laenge),
            flaeche: Some(x.flaeche),
            offen: x.offen,
        });
    }
    if sprache != 2 {
        for z in &mut out {
            z.ausfuehrung = z.ausfuehrung.replace('.', ",");
        }
    }
    out
}

/// Tabelle der Mengenliste. Ohne Rinne, Fallrohr und Attika entfällt sie.
pub(crate) fn tabelle(doc: &Doc, book: &Book, meta: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    let sprache = meta.lang as usize;
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| meta.t(a, b, c, d).to_owned();
    let offen = s("offen", "da definire", "open", "à définir");
    let wert = |v: Option<f64>| match v {
        None => offen.clone(),
        Some(v) if sprache == 2 => format!("{v:.2}"),
        Some(v) => format!("{v:.2}").replace('.', ","),
    };
    let rows: Vec<Vec<String>> = daecher(book)
        .iter()
        .flat_map(|d| zeilen(doc, book, d, sprache))
        .map(|z| {
            vec![
                book.level_label(z.ix, meta.lang, false),
                z.dach,
                z.bauteil,
                if z.ausfuehrung.is_empty() { offen.clone() } else { z.ausfuehrung },
                z.stueck.to_string(),
                wert(z.laenge),
                z.flaeche.map_or_else(|| "–".to_string(), wert),
                if z.offen.is_empty() {
                    "–".to_string()
                } else {
                    z.offen.iter().map(|o| o.texte()[sprache.min(3)]).collect::<Vec<_>>().join(", ")
                },
            ]
        })
        .collect();
    if rows.is_empty() {
        return None;
    }
    Some(crate::mengen::Table {
        title: s("Rinnen, Fallrohre und Attikaabdeckung", "Grondaie, pluviali e copertine", "Gutters, downpipes and copings", "Gouttières, descentes et couvertines"),
        columns: vec![
            s("Ebene", "Piano", "Storey", "Niveau"),
            s("Dach", "Copertura", "Roof", "Toiture"),
            s("Bauteil", "Elemento", "Element", "Élément"),
            s("Ausführung", "Esecuzione", "Type", "Exécution"),
            s("Stück", "Pezzi", "Pieces", "Pièces"),
            s("Länge m", "Lunghezza m", "Length m", "Longueur m"),
            s("Fläche m²", "Superficie m²", "Area m²", "Surface m²"),
            s("Offen", "Da definire", "Open", "À définir"),
        ],
        rows,
        info: s(
            "Rinnenlänge an der Dachkante. Fallrohr von der Rinnenunterseite bis zum unteren Ende. Abdeckung: Stück je gerader Kante, Länge in der Mitte der Attika, Fläche beim Blech mit beiden Abkantungen. Entwurf ohne Bemessung.",
            "Lunghezza della grondaia lungo il bordo del tetto. Pluviale dal fondo del canale all'estremità inferiore. Copertina: un pezzo per lato, lunghezza in asse, superficie della lamiera con entrambe le pieghe. Progetto senza dimensionamento.",
            "Gutter length along the roof edge. Downpipe from gutter bottom to lower end. Coping: one piece per straight edge, length on the parapet centre line, sheet metal area with both folds. Design without sizing.",
            "Longueur de gouttière au bord du toit. Descente du fond de la gouttière à son extrémité basse. Couvertine : une pièce par côté, longueur à l'axe, surface de tôle avec les deux plis. Projet sans dimensionnement.",
        ),
    })
}

/// Kurze Zeilen für die Mengenanzeige am Dach.
pub(crate) fn bericht(doc: &Doc, book: &Book, d: &Dach) -> String {
    let wert = |v: Option<f64>, einheit: &str| {
        v.map_or("offen".to_string(), |v| format!("{v:.2} {einheit}").replace('.', ","))
    };
    let mut s = String::new();
    for z in zeilen(doc, book, d, 0) {
        s += &format!("{} · Länge {}", z.bauteil, wert(z.laenge, "m"));
        if let Some(f) = z.flaeche {
            s += &format!(" · Fläche {}", wert(f, "m²"));
        }
        if !z.offen.is_empty() {
            s += &format!(" · offen: {}", z.offen.iter().map(|o| o.text()).collect::<Vec<_>>().join(", "));
        }
        s.push('\n');
    }
    s + &traufe::bericht(book, d)
}

/// Rinnen mit Gefällerichtung, Fallrohre und Abdeckung in der Dachaufsicht.
pub(crate) fn zeichnen(p: &Painter, doc: &Doc, book: &Book, d: &Dach, map: impl Fn(Pt) -> Pos2) {
    let zink = Color32::from_rgb(96, 108, 116);
    let hell = Color32::from_rgb(214, 220, 223);
    let strich = |w: f32| Stroke::new(w, zink);
    let richtung = |n: Pt| vec2(n.x as f32, n.y as f32);
    let schild = |at: Pos2, n: Vec2, text: String| {
        // Der Text steht außen neben dem Bauteil und läuft nicht hinein.
        let g = p.layout_no_wrap(text, sem(10.5), SUB);
        let mitte = at + n * (10. + 0.5 * (g.size().x * n.x.abs() + g.size().y * n.y.abs()));
        let r = Align2::CENTER_CENTER.anchor_size(mitte, g.size());
        p.rect_filled(r.expand(2.), 3, WHITE.gamma_multiply(0.85));
        p.galley(r.min, g, SUB);
    };
    if let Some(k) = krone(doc, book, d) {
        for q in &k.raender {
            let q = q.map(&map);
            p.add(Shape::convex_polygon(q.to_vec(), hell, Stroke::NONE));
            for (a, b) in [(q[0], q[1]), (q[2], q[3]), (q[0], q[3]), (q[1], q[2])] {
                p.line_segment([a, b], strich(1.));
            }
        }
    }
    traufe::zeichnen(p, book, d, &map);
    let l = laeufe(book, d);
    for x in &l {
        let breite = x.rinne.masse.breite.map(|v| v / 1000.);
        let mut beschriftet = false;
        for s in &x.stuecke {
            let n = richtung(s.ab.normale());
            let ende = s.verlauf.len() - 1;
            // Ohne Breite steht nur eine gestrichelte Linie vor der Traufe.
            let vorn = |i: usize| match breite {
                Some(b) => map(s.ort(i, b)),
                None => map(s.ort(i, 0.)) + n * 6.,
            };
            let achse = |i: usize| match breite {
                Some(b) => map(s.ort(i, b * 0.5)),
                None => vorn(i),
            };
            if breite.is_some() {
                let q = vec![map(s.ab.a), map(s.ab.b), vorn(ende), vorn(0)];
                p.add(Shape::convex_polygon(q.clone(), hell, strich(1.)));
            } else {
                p.add(Shape::dashed_line(&[vorn(0), vorn(ende)], strich(1.4), 6., 4.));
            }
            for i in 1..=ende {
                let (a, b) = (s.verlauf[i - 1].1, s.verlauf[i].1);
                if (a - b).abs() < 1e-6 {
                    continue;
                }
                let (von, bis) = if a > b { (achse(i - 1), achse(i)) } else { (achse(i), achse(i - 1)) };
                if von.distance(bis) < 28. {
                    continue;
                }
                let u = (bis - von).normalized();
                let (mitte, q) = (von + (bis - von) * 0.5, u.rot90());
                let spitze = vec![mitte + u * 7., mitte - u * 5. + q * 4., mitte - u * 5. - q * 4.];
                p.add(Shape::convex_polygon(spitze, INK, Stroke::NONE));
            }
            let (a, b) = (vorn(0), vorn(ende));
            if !beschriftet && a.distance(b) > 150. {
                beschriftet = true;
                let mass = &x.rinne.masse;
                let text = match (mass.zuschnitt, mass.breite) {
                    (Some(z), _) => format!("Rinne {}", mm(z)),
                    (None, Some(b)) => format!("Rinne {} breit", mm(b)),
                    _ => "Rinne · Maß offen".into(),
                };
                // Ein Viertel vom Anfang, damit der Pfeil frei bleibt.
                schild(a + (b - a) * 0.3, n, text.replace('.', ","));
            }
        }
    }
    for x in rohre(book, d, &l) {
        let (a, o) = (map(x.auslauf), map(x.ort));
        let je_meter = map(Pt::new(1., 0.)).distance(map(Pt::default()));
        if x.versatz() > 0.005 {
            p.add(Shape::dashed_line(&[a, o], strich(1.4), 4., 3.));
        }
        let r = (x.rohr.masse.durchmesser.unwrap_or(0.) as f32 / 2000. * je_meter).max(4.5);
        p.circle(o, r, WHITE, Stroke::new(1.6_f32, INK));
        let k = r * 0.7;
        p.line_segment([o - vec2(k, k), o + vec2(k, k)], Stroke::new(1_f32, INK));
        p.line_segment([o - vec2(k, -k), o + vec2(k, -k)], Stroke::new(1_f32, INK));
        if let Some(v) = x.rohr.masse.durchmesser {
            p.text(o + vec2(r + 4., r + 1.), Align2::LEFT_TOP, format!("Ø {}", mm(v)), sem(10.5), SUB);
        }
    }
}
