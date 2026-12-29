//! BIM-46 · Wandschichten in ihrer wirklichen Gestalt.
//!
//! Das Wandmodell (`schichten`) legt jede Schicht als Prisma an der geraden,
//! lotrechten Wand ab. Dieses Modul bildet die Prismen auf die Wandform ab.
//! 3D, Schnitt, Ansicht, Grundriss und IFC lesen dieselben Körper.
//!
//! - Längs zählt die Bogenlänge. Die Kanten jeder Öffnung liegen genau auf den
//!   Laibungsstationen der Wandform, dazwischen wird gleichmäßig gestreckt.
//! - Quer behalten Putz und Dämmung ihre Dicke. Eine veränderliche Wanddicke
//!   nimmt die Tragschicht auf.
//! - Oben enden die Teile an der Oberkante der Wandform, jede Höhe wandert mit
//!   der Neigung zur Seite.
//!
//! Zusammen füllen die Schichten genau den Körper, den `quantify` misst. Putz und
//! Dämmung der Laibung liegen wie an der geraden Wand zusätzlich in der Öffnung.
use super::*;
use crate::schichten::{Lage, Rahmen, Stueck};

/// Stich der Sehnen für das 3D-Bild und den Grundriss in Metern.
pub(crate) const BILD: f64 = 0.001;

impl Profile {
    /// Weicht der Grundkörper von der geraden, lotrechten Wand gleicher Dicke ab?
    pub fn verformt(&self, dicke: f64) -> bool {
        !self.straight()
            || self.lean != 0.
            || self.end_depth.is_some_and(|d| (d - dicke).abs() > EPS)
            || self.openings.values().any(|s| s.start != 0. || s.end != 0.)
    }
    /// Wie `verformt`, dazu eine Oberkante, die nicht der Wandhöhe folgt.
    pub fn geformt(&self, dicke: f64) -> bool {
        self.verformt(dicke) || self.end_height.is_some() || self.head.is_some()
    }
}

/// Wandkörper einer Wand mit eigener Gestalt. `None` bei einer geraden Wand
/// oder wenn sich die Form nicht bilden lässt, etwa ohne ihre Dachfläche.
pub(crate) fn geformt(book: &Book, w: &Item, holes: &[&Item]) -> Option<Wall> {
    let p = book.volumes.forms.0.get(&w.id).filter(|p| p.geformt(w.thick))?;
    p.am_dach(book, w, holes).ok()
}
/// Wie `geformt`, aber nur für Bogen, Neigung, Enddicke und schräge Laibung.
pub(crate) fn verformt(book: &Book, w: &Item, holes: &[&Item]) -> Option<Wall> {
    geformt(book, w, holes).filter(|f| f.profile.verformt(w.thick))
}

/// Sechsflächner. Die Ecken laufen wie im Wandmodell: außen Anfang, außen
/// Ende, innen Ende, innen Anfang.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Quader {
    pub unten: [Point; 4],
    pub oben: [Point; 4],
}
impl Quader {
    pub fn dreiecke(&self) -> Vec<[Point; 3]> {
        huelle(std::slice::from_ref(self))
    }
}
/// Geschlossene Hülle aneinandergereihter Quader, Normalen nach außen.
fn huelle(teile: &[Quader]) -> Vec<[Point; 3]> {
    let mut out = Vec::with_capacity(teile.len() * 8 + 4);
    let mut viereck = |[a, b, c, d]: [Point; 4]| out.extend([[a, b, c], [a, c, d]]);
    for (i, q) in teile.iter().enumerate() {
        let ([a, b, c, d], [e, f, g, h]) = (q.unten, q.oben);
        viereck([a, d, c, b]);
        viereck([e, f, g, h]);
        viereck([a, b, f, e]);
        viereck([c, d, h, g]);
        if i == 0 {
            viereck([d, a, e, h]);
        }
        if i + 1 == teile.len() {
            viereck([b, c, g, f]);
        }
    }
    out
}
/// Volumen einer geschlossenen Hülle.
pub(crate) fn volumen(dreiecke: &[[Point; 3]]) -> f64 {
    let bezug = dreiecke.first().map_or(Pt::default(), |t| t[0].0);
    dreiecke
        .iter()
        .map(|t| {
            let [(a, z), (b, h), (c, k)] = t.map(|(p, z)| (p - bezug, z));
            z * (b.x * c.y - b.y * c.x) + h * (c.x * a.y - c.y * a.x) + k * (a.x * b.y - a.y * b.x)
        })
        .sum::<f64>()
        / 6.
}

/// Eine Schicht der Wand als Reihe von Quadern entlang der Achse.
#[derive(Clone, Debug)]
pub(crate) struct Schichtkoerper {
    /// Nummer des Teils im Wandmodell.
    pub teil: usize,
    pub lage: Lage,
    pub quader: Vec<Quader>,
}
impl Schichtkoerper {
    pub fn dreiecke(&self) -> Vec<[Point; 3]> {
        huelle(&self.quader)
    }
    pub fn volumen(&self) -> f64 {
        volumen(&self.dreiecke())
    }
}

/// Randkörper vor der Geschossplatte folgen der Platte, nicht der Wandform.
pub(crate) fn am_rand(l: Lage) -> bool {
    matches!(l, Lage::Randbeton | Lage::Randfuss | Lage::Randholz | Lage::Randputz | Lage::Randdaemmung)
}

/// BIM-48: Lotrechte, gerade Wand neben einer geneigten. Ihre Stirn folgt der
/// Neigung der Nachbarwand.
pub(crate) fn gestossen(w: &Item, holes: &[&Item]) -> Option<Wall> {
    Wall::build(w, holes, &Profile::default(), None).ok()
}
/// Stößt die gerade, lotrechte Wand im Winkel an eine geneigte?
pub(crate) fn an_geneigter(book: &Book, waende: &[Item], w: &Item) -> bool {
    if book.volumes.forms.0.get(&w.id).is_some_and(|p| p.verformt(w.thick)) {
        return false;
    }
    let geneigt = book.volumes.forms.0.iter().filter(|(_, p)| p.lean != 0.).map(|(id, _)| *id);
    geneigt.filter(|id| *id != w.id).filter_map(|id| waende.iter().find(|n| n.id == id && n.kind == Kind::Wall)).any(|n| {
        let (u, d) = (w.b - w.a, n.b - n.a);
        let len = d.x.hypot(d.y).max(EPS);
        let winkel = (u.x * d.y - u.y * d.x).abs() > 1e-5 * len * u.x.hypot(u.y);
        winkel
            && [w.a, w.b].iter().any(|&p| {
                let t = dot(p - n.a, d) / len;
                (-1e-6..=len + 1e-6).contains(&t) && dot(p - n.a, flip(d)).abs() / len < 1e-6
            })
    })
}

/// Abbildung von der geraden Wand auf die Wandform.
pub(crate) struct Schichtung<'a> {
    form: &'a Wall,
    a: Pt,
    u: Pt,
    v: Pt,
    len: f64,
    dicke: f64,
    hoehe: f64,
    /// Tiefe der Tragschicht ab Außenfläche.
    kern: [f64; 2],
    /// Öffnungskanten längs der geraden Achse.
    kanten: Vec<[f64; 2]>,
    /// Wandenden an den Stößen als (Tiefe, Lage längs der geraden Achse).
    enden: [Vec<(f64, f64)>; 2],
    /// BIM-48: Verschiebung der Stirn je Meter Höhe an einer geneigten Wand.
    gang: [f64; 2],
}
/// Rand eines Teils an beiden Wandseiten: Station am Wandfuß und ihr Gang je
/// Meter Höhe.
type Rand = [[f64; 2]; 2];
impl<'a> Schichtung<'a> {
    pub fn neu(form: &'a Wall, w: &Item, teile: &[Stueck], gang: [f64; 2]) -> Self {
        let len = w.a.dist(w.b).max(EPS);
        let u = (w.b - w.a) * len.recip();
        let l = form.length();
        let mut s = Self {
            form,
            a: w.a,
            u,
            v: flip(u),
            len,
            dicke: w.thick,
            hoehe: w.height,
            kern: [0., w.thick],
            kanten: form
                .holes
                .iter()
                .map(|h| {
                    let halb = 0.5 * (h.right[1] - h.left[1]);
                    let mitte = (h.left[1] + halb) / l * len;
                    [mitte - halb, mitte + halb]
                })
                .collect(),
            enden: Default::default(),
            gang,
        };
        if let Some(t) = teile.iter().find(|t| t.lage == Lage::Kern && !t.laibung) {
            s.kern = [s.tief(t.polygon[0]), s.tief(t.polygon[3])];
        }
        for t in teile.iter().filter(|t| !t.laibung && !am_rand(t.lage)) {
            for (i, seite) in [(0, 0), (3, 0), (1, 1), (2, 1)] {
                let (d, x) = (s.tief(t.polygon[i]), s.lauf(t.polygon[i]));
                match s.enden[seite].iter_mut().find(|e| (e.0 - d).abs() < 1e-6) {
                    Some(e) if seite == 0 => e.1 = e.1.min(x),
                    Some(e) => e.1 = e.1.max(x),
                    None => s.enden[seite].push((d, x)),
                }
            }
        }
        for e in &mut s.enden {
            e.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        s
    }
    fn lauf(&self, p: Pt) -> f64 {
        dot(p - self.a, self.u)
    }
    fn tief(&self, p: Pt) -> f64 {
        dot(p - self.a, self.v) + 0.5 * self.dicke
    }
    /// Station auf dem Bogen zur Lage `x` an der geraden Wand.
    fn station(&self, x: f64, q: f64) -> f64 {
        let l = self.form.length();
        if x <= 0. {
            return x;
        }
        if x >= self.len {
            return l + x - self.len;
        }
        let (mut x0, mut s0) = (0., 0.);
        let knoten = self
            .kanten
            .iter()
            .zip(&self.form.holes)
            .flat_map(|(k, h)| {
                let [a, b] = h.interval(q);
                [(k[0], a), (k[1], b)]
            })
            .chain([(self.len, l)]);
        for (x1, s1) in knoten {
            if x <= x1 {
                return if x1 - x0 < EPS { s1 } else { mix(s0, s1, (x - x0) / (x1 - x0)) };
            }
            (x0, s0) = (x1, s1);
        }
        l
    }
    /// Wandtiefe q zur Tiefe `d` ab Außenfläche der geraden Wand.
    fn tiefe(&self, s: f64, d: f64) -> f64 {
        let t = self.form.thickness(s.clamp(0., self.form.length()));
        let mehr = t - self.dicke;
        let [a, b] = self.kern;
        let kern = b - a + mehr;
        if b - a < EPS || kern < 0.01 {
            return d / self.dicke;
        }
        let neu = if d <= a + EPS {
            d
        } else if d >= b - EPS {
            d + mehr
        } else {
            a + (d - a) * kern / (b - a)
        };
        neu / t
    }
    /// Station eines Teilerands in der Tiefe `d` und sein Gang je Meter Höhe. An
    /// einem Stoß misst das Wandmodell schon ab dem Ende des Bogens.
    fn ecke(&self, x: f64, d: f64) -> [f64; 2] {
        let mut q = d / self.dicke;
        let mut s = self.station(x, q);
        for _ in 0..2 {
            q = self.tiefe(s, d);
            s = self.station(x, q);
        }
        for seite in 0..2 {
            if self.enden[seite].iter().any(|e| (e.0 - d).abs() < 1e-6 && (e.1 - x).abs() < 1e-6) {
                let ende = if seite == 0 { 0. } else { self.form.length() - self.len };
                return [ende + x, self.gang[seite]];
            }
        }
        [s, 0.]
    }
    /// Punkt der Wandform. Vor und hinter der Achse geht es tangential weiter.
    fn ort(&self, s: f64, q: f64, z: f64) -> Point {
        let c = s.clamp(0., self.form.length());
        let (p, z) = self.form.at(c, q, z);
        if c == s {
            return (p, z);
        }
        let v = self.form.axis.station(c).1;
        (p + Pt::new(v.y, -v.x) * (s - c), z)
    }
    /// Körper eines Teils aus dem Wandmodell. Randkörper der Platte bleiben außen vor.
    pub fn koerper(&self, teil: usize, t: &Stueck, tol: f64) -> Option<Schichtkoerper> {
        if am_rand(t.lage) {
            return None;
        }
        let (raender, d) = self.raender(t);
        // Je Station vier Punkte: außen unten, innen unten, innen oben, außen oben.
        let ring = |r: Rand| {
            let punkt = |i: usize, z: f64| {
                let s = r[i][0] + r[i][1] * z;
                self.ort(s, self.tiefe(s, d[i]), z)
            };
            let oben = |i: usize| self.oberkante(t, r[i], d[i]);
            [punkt(0, t.unten), punkt(1, t.unten), punkt(1, oben(1)), punkt(0, oben(0))]
        };
        let mut quader = Vec::new();
        let mut alt = ring(raender[0]);
        for w in raender.windows(2) {
            let spanne = (w[1][0][0] - w[0][0][0]).max(w[1][1][0] - w[0][1][0]);
            if spanne <= EPS {
                continue;
            }
            let n = self.form.count(spanne, tol);
            for i in 1..=n {
                let f = i as f64 / n as f64;
                let neu = ring([0, 1].map(|j| [0, 1].map(|k| mix(w[0][j][k], w[1][j][k], f))));
                quader.push(Quader { unten: [alt[0], neu[0], neu[1], alt[1]], oben: [alt[3], neu[3], neu[2], alt[2]] });
                alt = neu;
            }
        }
        let flach = quader.iter().all(|q| q.unten.iter().zip(&q.oben).all(|(u, o)| o.1 - u.1 < 1e-6));
        (!flach).then_some(Schichtkoerper { teil, lage: t.lage, quader })
    }
    /// Ränder eines Teils längs der Wand, an jeder Öffnungskante geteilt, und
    /// seine Tiefe ab Außenfläche.
    fn raender(&self, t: &Stueck) -> (Vec<Rand>, [f64; 2]) {
        let [a, b, c, e] = t.polygon;
        let d = [self.tief(a), self.tief(e)];
        let (von, bis) = ([self.lauf(a), self.lauf(e)], [self.lauf(b), self.lauf(c)]);
        let mut raender = vec![von];
        for x in self.kanten.iter().flatten().copied() {
            if x > von[0].max(von[1]) + 1e-6 && x < bis[0].min(bis[1]) - 1e-6 {
                raender.push([x; 2]);
            }
        }
        raender.push(bis);
        (raender.iter().map(|x| [self.ecke(x[0], d[0]), self.ecke(x[1], d[1])]).collect(), d)
    }
    /// Oberkante eines Teils am Rand `r` in der Tiefe `d`.
    fn oberkante(&self, t: &Stueck, r: [f64; 2], d: f64) -> f64 {
        let voll = (t.oben - self.hoehe).abs() < 1e-6;
        let kopf = |z: f64| {
            let s = r[0] + r[1] * z;
            self.form.top(s, self.tiefe(s, d))
        };
        let mut k = kopf(t.oben);
        if r[1] != 0. {
            k = kopf(k);
        }
        (if voll { k } else { t.oben.min(k) }).max(t.unten)
    }
    /// BIM-48 · Umriss einer Wandseite zwischen den Stößen: Fuß von A nach B, dann
    /// die Oberkante zurück.
    pub fn umriss(&self, q: f64, tol: f64) -> Vec<Point> {
        let l = self.form.length();
        let n = self.form.count(l, tol);
        let ende = |seite: usize| {
            let e = if q < 0.5 { self.enden[seite].first() } else { self.enden[seite].last() };
            let x = e.map_or(if seite == 0 { 0. } else { self.len }, |e| e.1);
            if seite == 0 { x } else { l + x - self.len }
        };
        let (a, b) = (ende(0), ende(1));
        let punkt = |i: usize, oben: bool| {
            let f = i as f64 / n as f64;
            let s = |z: f64| mix(a + self.gang[0] * z, b + self.gang[1] * z, f);
            let z = if oben { self.form.top(s(self.hoehe), q) } else { 0. };
            self.ort(s(z), q, z)
        };
        let mut out: Vec<Point> = (0..=n).map(|i| punkt(i, false)).collect();
        out.extend((0..=n).rev().map(|i| punkt(i, true)));
        out
    }
    /// BIM-48 · Volumen und Fläche eines Teils nach der Wandform. Die Fläche
    /// gilt in der Mitte der Schicht und folgt Bogen und Neigung. Gerechnet wird
    /// wie in `quantify` über Station, Tiefe und Höhe, nicht über Sehnen.
    pub fn masse(&self, t: &Stueck) -> [f64; 2] {
        let (raender, d) = self.raender(t);
        let f = self.form;
        let (l, k) = (f.length(), f.axis.curvature);
        let innen = |s: f64| s >= 0. && s <= l;
        // Summe über Länge und Höhe. `e` läuft von der äußeren zur inneren Seite
        // des Teils. `wert` erhält Station, Dehnung durch Bogen und durch Gang.
        let summe = |e: f64, wert: &dyn Fn(f64, f64, f64) -> f64| -> f64 {
            let tiefe = mix(d[0], d[1], e);
            let mut gesamt = 0.;
            for w in raender.windows(2) {
                let [a, b] = [w[0], w[1]].map(|r| [0, 1].map(|i| mix(r[0][i], r[1][i], e)));
                let spanne = b[0] - a[0];
                if spanne <= EPS {
                    continue;
                }
                let fest = a[1] == 0. && b[1] == 0. && f.taper() == 0.;
                let saeule = |x: f64| {
                    let r = [x, mix(a[1], b[1], (x - a[0]) / spanne)];
                    let an = |z: f64| {
                        let s = r[0] + r[1] * z;
                        let bogen = if innen(s) { f.jac(s, self.tiefe(s, tiefe), z) } else { 1. };
                        wert(s, bogen, 1. + (b[1] - a[1]) * z / spanne)
                    };
                    let oben = self.oberkante(t, r, tiefe);
                    if fest {
                        // Ohne Enddicke und Gang ist der Wert linear in der Höhe.
                        (oben - t.unten) * an(0.5 * (oben + t.unten))
                    } else {
                        aufmass::integral(t.unten, oben, an)
                    }
                };
                let mut stellen = vec![a[0]];
                stellen.extend([0., l].into_iter().filter(|x| *x > a[0] + EPS && *x < b[0] - EPS));
                stellen.push(b[0]);
                gesamt += stellen.windows(2).map(|w| aufmass::sections(w[0], w[1], k, saeule)).sum::<f64>();
            }
            gesamt
        };
        let volumen = aufmass::integral(0., 1., |e| {
            summe(e, &|s, bogen, gang| {
                bogen * gang * f.thickness(s.clamp(0., l)) * (self.tiefe(s, d[1]) - self.tiefe(s, d[0]))
            })
        });
        let steil = 1f64.hypot(f.profile.lean);
        // Abstand der Schichtmitte zur Achse. Er wächst linear mit der Station.
        let mitte = 0.5 * (d[0] + d[1]);
        let ab = |s: f64| (self.tiefe(s, mitte) - 0.5) * f.thickness(s);
        let quer = (ab(l) - ab(0.)) / l;
        let flaeche = summe(0.5, &|s, bogen, gang| {
            (steil * bogen).hypot(if innen(s) { quer } else { 0. }) * gang
        });
        [volumen, flaeche]
    }
    pub fn alle(&self, teile: &[Stueck], tol: f64) -> Vec<Schichtkoerper> {
        teile.iter().enumerate().filter_map(|(i, t)| self.koerper(i, t, tol)).collect()
    }
}

/// Wandschichten im Grundriss auf Höhe des Wandfußes. Jeder Streifen behält
/// die Angaben seines Teils. `None` bei einer Wand mit geradem Grundriss.
pub(crate) fn grundriss(book: &Book, w: &Item, holes: &[&Item], teile: &[Stueck]) -> Option<Vec<Stueck>> {
    let p = book.volumes.forms.0.get(&w.id)?;
    let p = Profile { lean: 0., head: None, end_height: None, ..p.clone() };
    if !p.verformt(w.thick) {
        return None;
    }
    let form = p.am_dach(book, w, holes).ok()?;
    let s = Schichtung::neu(&form, w, teile, [0.; 2]);
    let mut out = Vec::with_capacity(teile.len());
    for (i, t) in teile.iter().enumerate() {
        match s.koerper(i, t, BILD) {
            Some(k) => out.extend(k.quader.iter().map(|q| Stueck { polygon: q.unten.map(|p| p.0), ..*t })),
            None if am_rand(t.lage) => out.push(*t),
            None => {}
        }
    }
    Some(out)
}

/// Wie `grundriss` für eine Wand aus dem Geschossplan.
pub(crate) fn plan(book: &Book, doc: &Doc, id: u32, teile: &[Stueck]) -> Option<Vec<Stueck>> {
    if !book.volumes.forms.0.contains_key(&id) {
        return None;
    }
    let w = doc.items.iter().find(|w| w.id == id && w.kind == Kind::Wall)?;
    let holes: Vec<_> = doc.items.iter().filter(|o| o.host == id && o.kind.is_opening()).collect();
    grundriss(book, w, &holes, teile)
}

/// Wandumrisse und Öffnungen im Grundriss, soweit sie von der Zeichenachse
/// abweichen.
#[derive(Default)]
pub(crate) struct Planlage {
    waende: BTreeMap<u32, Vec<[Pt; 4]>>,
    oeffnungen: BTreeMap<u32, [Pt; 2]>,
    /// Größte Abweichung eines Bogens von seiner Zeichenachse.
    pub stich: f64,
}
impl Planlage {
    pub fn neu(book: &Book, doc: &Doc) -> Self {
        let mut r = Self::default();
        if book.volumes.forms.is_empty() {
            return r;
        }
        for w in doc.items.iter().filter(|w| w.kind == Kind::Wall) {
            let Some(p) = book.volumes.forms.0.get(&w.id) else { continue };
            let p = Profile { lean: 0., head: None, end_height: None, ..p.clone() };
            if !p.verformt(w.thick) {
                continue;
            }
            let holes: Vec<_> = doc.items.iter().filter(|o| o.host == w.id && o.kind.is_opening()).collect();
            let Ok(form) = p.am_dach(book, w, &holes) else { continue };
            r.stich = r.stich.max(p.bow.abs());
            let l = form.length();
            let n = form.count(l, BILD);
            let ort = |i: usize, q: f64| form.at(l * i as f64 / n as f64, q, 0.).0;
            r.waende.insert(w.id, (0..n).map(|i| [ort(i, 0.), ort(i + 1, 0.), ort(i + 1, 1.), ort(i, 1.)]).collect());
            if p.straight() {
                continue;
            }
            for o in holes {
                let e = Einbaubezug::neu(&form, w, o);
                let halb = 0.5 * o.a.dist(o.b) * dot(o.b - o.a, w.b - w.a).signum();
                r.oeffnungen.insert(o.id, [e.mitte - e.laengs * halb, e.mitte + e.laengs * halb]);
            }
        }
        r
    }
    pub fn wand(&self, id: u32) -> Option<&[[Pt; 4]]> {
        self.waende.get(&id).map(Vec::as_slice)
    }
    /// Fenster oder Tür am Ort auf dem Bogen. `None`, wenn sie auf der Achse liegt.
    pub fn oeffnung(&self, o: &Item) -> Option<Item> {
        let [a, b] = *self.oeffnungen.get(&o.id)?;
        Some(Item { a, b, ..o.clone() })
    }
}
/// Führt einen Punkt auf einer Bogenwand an die Stelle der geraden Zeichenachse,
/// an der Auswahl und Bearbeitung messen. Jeder andere Punkt bleibt.
pub(crate) fn auf_achse(book: &Book, doc: &Doc, p: Pt) -> Pt {
    for (id, f) in book.volumes.forms.0.iter().filter(|(_, f)| f.bow != 0.) {
        let Some(w) = doc.items.iter().find(|w| w.id == *id && w.kind == Kind::Wall) else { continue };
        let f = Profile { bow: f.bow, end_depth: f.end_depth, ..Default::default() };
        let Ok(form) = Wall::build(w, &[], &f, None) else { continue };
        let s = form.station_bei(p);
        let (o, v) = form.axis.station(s);
        let quer = dot(p - o, v);
        let laengs = dot(p - o, Pt::new(v.y, -v.x));
        if quer.abs() <= 0.5 * form.thickness(s) && laengs.abs() < 1e-6 {
            return w.a + form.axis.direction * (s / form.length() * form.axis.chord) + flip(form.axis.direction) * quer;
        }
    }
    p
}

/// Sichtbare Fläche einer Wand in der Ansicht, Höhen ab Wandfuß.
#[derive(Clone, Debug)]
pub(crate) struct Ansichtsflaeche {
    /// Fenster oder Tür, `None` bei der Wand selbst.
    pub oeffnung: Option<Kind>,
    /// Ebene Streifen, der vorderste zuletzt.
    pub streifen: Vec<[Point; 4]>,
    /// Geschlossener Umriss.
    pub rand: Vec<Point>,
    pub fuss: Vec<Point>,
}
impl Wall {
    /// Wandseiten, Stirnflächen und Öffnungen für die Ansicht, von hinten nach
    /// vorn. `naehe` wächst zum Betrachter hin.
    pub fn ansicht(&self, naehe: impl Fn(Pt) -> f64) -> Vec<Ansichtsflaeche> {
        let l = self.length();
        let bauen = |oeffnung, s: [f64; 2], q: [f64; 2], unten: f64, oben: Option<f64>| {
            // Ohne Lauf längs der Achse ist es eine Stirnfläche quer durch die Wand.
            let n = if s[1] > s[0] { self.count(s[1] - s[0], BILD) } else { 1 };
            let ort = |i: usize| {
                let f = i as f64 / n as f64;
                let (s, q) = (mix(s[0], s[1], f), mix(q[0], q[1], f));
                [self.at(s, q, unten), self.at(s, q, oben.unwrap_or_else(|| self.top(s, q)))]
            };
            let reihe: Vec<[Point; 2]> = (0..=n).map(ort).collect();
            let mut streifen: Vec<[Point; 4]> =
                reihe.windows(2).map(|w| [w[0][0], w[1][0], w[1][1], w[0][1]]).collect();
            let vorn = |t: &[Point; 4]| t.iter().map(|p| naehe(p.0)).sum::<f64>();
            streifen.sort_by(|a, b| vorn(a).total_cmp(&vorn(b)));
            let fuss: Vec<Point> = reihe.iter().map(|r| r[0]).collect();
            let mut rand = fuss.clone();
            rand.extend(reihe.iter().rev().map(|r| r[1]));
            rand.push(fuss[0]);
            Ansichtsflaeche { oeffnung, streifen, rand, fuss }
        };
        let mut seiten: Vec<(f64, Vec<Ansichtsflaeche>)> = Vec::new();
        for q in [0., 1.] {
            let mut teile = vec![bauen(None, [0., l], [q; 2], 0., None)];
            for h in &self.holes {
                let art = if h.door { Kind::Door } else { Kind::Window };
                teile.push(bauen(Some(art), h.interval(q), [q; 2], h.sill, Some(h.top)));
            }
            seiten.push((naehe(self.at(0.5 * l, q, 0.).0), teile));
        }
        for s in [0., l] {
            seiten.push((naehe(self.at(s, 0.5, 0.).0), vec![bauen(None, [s; 2], [0., 1.], 0., None)]));
        }
        seiten.sort_by(|a, b| a.0.total_cmp(&b.0));
        seiten.into_iter().flat_map(|s| s.1).collect()
    }
    /// Körper einer Öffnung, je Wandseite um `ueber` Meter länger als die Wand.
    pub fn oeffnungskoerper(&self, h: &Opening, ueber: f64, tol: f64) -> Vec<[Point; 3]> {
        let rand = ueber / self.depths[0].min(self.depths[1]);
        let q = [-rand, 1. + rand];
        // `mix` rechnet auch über die Wandseiten hinaus geradlinig weiter.
        let kante = q.map(|q| h.interval(q));
        let spanne = (kante[0][1] - kante[0][0]).max(kante[1][1] - kante[1][0]);
        let n = self.count(spanne, tol);
        let boden = |i: usize, z: f64| {
            let ort = |i: usize, j: usize| {
                let [a, b] = kante[j];
                self.at(mix(a, b, i as f64 / n as f64), q[j], z)
            };
            [ort(i, 0), ort(i + 1, 0), ort(i + 1, 1), ort(i, 1)]
        };
        let teile: Vec<Quader> =
            (0..n).map(|i| Quader { unten: boden(i, h.sill), oben: boden(i, h.top) }).collect();
        huelle(&teile)
    }
}

/// Bezug eines ebenen Einbauteils: Mitte der Öffnung auf dem Bogen, quer zur
/// Wand, geneigt wie die Wand. Gemessen wird wie an der geraden Wand.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Einbaubezug {
    mitte: Pt,
    pub laengs: Pt,
    pub quer: Pt,
    versatz: f64,
    pub neigung: f64,
}
impl Einbaubezug {
    pub fn neu(form: &Wall, w: &Item, o: &Item) -> Self {
        let l = form.length();
        let s = (form.axis.fraction((o.a + o.b) * 0.5) * l).clamp(0., l);
        let (mitte, quer) = form.axis.station(s);
        Self {
            mitte,
            laengs: Pt::new(quer.y, -quer.x),
            quer,
            // Der Rahmen behält seinen Abstand zur Außenfläche.
            versatz: 0.5 * (w.thick - form.thickness(s)),
            neigung: form.profile.lean,
        }
    }
    /// Innere Wandseite quer ab gerader Wandmitte.
    pub fn innenseite(&self, w: &Item) -> f64 {
        0.5 * w.thick - 2. * self.versatz
    }
    /// `x` längs ab Öffnungsmitte, `y` quer ab gerader Wandmitte, `z` ab Wandfuß.
    pub fn ort(&self, x: f64, y: f64, z: f64) -> Point {
        (self.mitte + self.laengs * x + self.quer * (y + self.versatz + z * self.neigung), z)
    }
    pub fn quader(&self, x: [f64; 2], y: [f64; 2], z: [f64; 2]) -> Quader {
        let boden = |h: f64| [self.ort(x[0], y[0], h), self.ort(x[1], y[0], h), self.ort(x[1], y[1], h), self.ort(x[0], y[1], h)];
        Quader { unten: boden(z[0]), oben: boden(z[1]) }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fuellung {
    Rahmen,
    Glas,
    Blatt,
}
/// Rahmen, Glas und Türblatt einer Öffnung für Schnitt und IFC. Fugen, Lage und
/// Teilung stammen aus dem Wandmodell.
pub(crate) fn fuellung(form: &Wall, w: &Item, o: &Item, rahmen: Option<&Rahmen>) -> Vec<(Fuellung, Quader)> {
    let e = Einbaubezug::neu(form, w, o);
    let (fuge, oben, unten) = rahmen.map_or((0., 0., 0.), |r| (r.fuge, r.oben, r.unten));
    let (mitte, halb) = rahmen.map_or((0., (0.5 * w.thick).min(0.055)), |r| (r.mitte, r.halb));
    let b = 0.5 * o.a.dist(o.b) - fuge;
    let (z0, z1) = (o.sill + unten, o.sill + o.height - oben);
    let teilung = rahmen.and_then(|r| r.division);
    let f = teilung.map_or(0.065_f64.min(0.4 * b).min(0.19 * (z1 - z0)), |d| d.rim);
    if b <= f || z1 - z0 <= 2. * f {
        return Vec::new();
    }
    let y = [mitte - halb, mitte + halb];
    let fenster = o.kind == Kind::Window;
    let c = if fenster { z0 + f } else { z0 };
    let d = z1 - f;
    let mut out = vec![
        (Fuellung::Rahmen, e.quader([-b, f - b], y, [z0, z1])),
        (Fuellung::Rahmen, e.quader([b - f, b], y, [z0, z1])),
        (Fuellung::Rahmen, e.quader([f - b, b - f], y, [d, z1])),
    ];
    if !fenster {
        out.push((Fuellung::Blatt, e.quader([f - b, b - f], [mitte - 0.0225, mitte + 0.0225], [c, d])));
        return out;
    }
    out.push((Fuellung::Rahmen, e.quader([f - b, b - f], y, [z0, c])));
    let glas = [mitte - 0.012, mitte + 0.012];
    match teilung {
        Some(t) => {
            let (x, p) = (t.from_frame - b, 0.5 * t.post);
            out.push((Fuellung::Rahmen, e.quader([x - p, x + p], y, [c, d])));
            out.push((Fuellung::Glas, e.quader([f - b, x - p], glas, [c, d])));
            out.push((Fuellung::Glas, e.quader([x + p, b - f], glas, [c, d])));
        }
        None => out.push((Fuellung::Glas, e.quader([f - b, b - f], glas, [c, d]))),
    }
    out
}

/// Strecke im Schnitt, Punkte als (Weg ab A der Schnittlinie, Höhe).
pub(crate) type Strecke = [[f64; 2]; 2];
/// Schneidet eine geschlossene Hülle mit der lotrechten Ebene durch `a` und `b`.
/// Ein Punkt genau in der Ebene zählt zur linken Seite, damit bleibt der Umriss
/// auch dann geschlossen, wenn die Schnittlinie eine Kante trifft.
pub(crate) fn schneiden(dreiecke: &[[Point; 3]], a: Pt, b: Pt) -> Vec<Strecke> {
    let len = a.dist(b);
    if !(len > EPS && len.is_finite()) {
        return Vec::new();
    }
    let dir = (b - a) * len.recip();
    let n = flip(dir);
    let mut out = Vec::new();
    for t in dreiecke {
        let d = t.map(|p| dot(p.0 - a, n));
        let links = d.map(|x| x >= 0.);
        if links[0] == links[1] && links[1] == links[2] {
            continue;
        }
        let mut punkte = Vec::with_capacity(2);
        for i in 0..3 {
            let j = (i + 1) % 3;
            if links[i] != links[j] {
                let f = d[i] / (d[i] - d[j]);
                let p = t[i].0 + (t[j].0 - t[i].0) * f;
                punkte.push([dot(p - a, dir), t[i].1 + (t[j].1 - t[i].1) * f]);
            }
        }
        if let [p, q] = punkte[..] {
            if (p[0] - q[0]).hypot(p[1] - q[1]) > 1e-9 {
                out.push([p, q]);
            }
        }
    }
    out
}
/// Trapez mit zwei gleichgerichteten Seiten bei `t`, dazwischen `von` bis `bis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Trapez {
    pub t: [f64; 2],
    pub von: [f64; 2],
    pub bis: [f64; 2],
}
impl Trapez {
    pub fn flaeche(&self) -> f64 {
        0.5 * (self.t[1] - self.t[0]) * (self.bis[0] - self.von[0] + self.bis[1] - self.von[1])
    }
}
/// Zerlegt einen Schnittumriss in Trapeze. `achse` 0 teilt an senkrechten,
/// `achse` 1 an waagrechten Linien. Fluchtende Nachbarn werden vereint.
pub(crate) fn trapeze(strecken: &[Strecke], achse: usize) -> Vec<Trapez> {
    let quer = 1 - achse;
    let mut lagen: Vec<f64> = strecken.iter().flatten().map(|p| p[achse]).collect();
    lagen.sort_by(f64::total_cmp);
    lagen.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    let mut out: Vec<Trapez> = Vec::new();
    for w in lagen.windows(2) {
        let m = 0.5 * (w[0] + w[1]);
        let mut kanten: Vec<[f64; 2]> = strecken
            .iter()
            .filter(|s| (s[0][achse] < m) != (s[1][achse] < m))
            .map(|s| w_an(s, achse, quer, [w[0], w[1]]))
            .collect();
        kanten.sort_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
        for k in kanten.chunks_exact(2) {
            if k[1][0] + k[1][1] - k[0][0] - k[0][1] < 1e-7 {
                continue;
            }
            let neu = Trapez { t: [w[0], w[1]], von: k[0], bis: k[1] };
            match out.iter_mut().find(|t| fluchtet(t, &neu)) {
                Some(t) => (t.t[1], t.von[1], t.bis[1]) = (neu.t[1], neu.von[1], neu.bis[1]),
                None => out.push(neu),
            }
        }
    }
    out
}
fn w_an(s: &Strecke, achse: usize, quer: usize, w: [f64; 2]) -> [f64; 2] {
    let d = s[1][achse] - s[0][achse];
    w.map(|x| mix(s[0][quer], s[1][quer], ((x - s[0][achse]) / d).clamp(0., 1.)))
}
fn fluchtet(a: &Trapez, b: &Trapez) -> bool {
    let gerade = |p: [f64; 2], q: [f64; 2]| {
        let steigung = (p[1] - p[0]) / (a.t[1] - a.t[0]).max(1e-9);
        (p[1] - q[0]).abs() < 1e-6 && (p[1] + steigung * (b.t[1] - b.t[0]) - q[1]).abs() < 1e-6
    };
    (a.t[1] - b.t[0]).abs() < 1e-9 && gerade(a.von, b.von) && gerade(a.bis, b.bis)
}

/// Abschnitt der Wand auf der Schnittlinie, gemessen am Wandfuß.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fussteil {
    pub opening: Option<u32>,
    pub x: [f64; 2],
    /// Außenseite auf der Seite des kleineren Wegs.
    pub aussen_links: bool,
}
impl Wall {
    pub fn fussteile(&self, a: Pt, b: Pt) -> Vec<Fussteil> {
        let mut alle: Vec<Fussteil> = Vec::new();
        let dir = b - a;
        for g in self.segments() {
            let spanne = (g.end[0] - g.start[0]).max(g.end[1] - g.start[1]);
            let n = self.count(spanne, TOL);
            for i in 0..n {
                let (t0, t1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
                let p = |t: f64, q: f64| self.at(g.station(t, q), q, 0.).0;
                let v = self.axis.station(g.station(0.5 * (t0 + t1), 0.5)).1;
                let quer = dot(dir, v);
                let aussen_links = if quer.abs() < 1e-12 { dot(dir, Pt::new(v.y, -v.x)) > 0. } else { quer > 0. };
                for (x0, x1) in crate::platte::strecken(&[p(t0, 0.), p(t1, 0.), p(t1, 1.), p(t0, 1.)], a, b) {
                    alle.push(Fussteil { opening: g.opening.map(|o| o.id), x: [x0, x1], aussen_links });
                }
            }
        }
        alle.sort_by(|a, b| a.x[0].total_cmp(&b.x[0]));
        let mut out: Vec<Fussteil> = Vec::new();
        for t in alle {
            match out.last_mut() {
                Some(l) if l.opening == t.opening && t.x[0] <= l.x[1] + 1e-6 => l.x[1] = l.x[1].max(t.x[1]),
                _ => out.push(t),
            }
        }
        out
    }
    /// Station der Achse, die einem Punkt am nächsten liegt.
    pub fn station_bei(&self, p: Pt) -> f64 {
        let l = self.length();
        let k = self.axis.curvature;
        if k == 0. {
            return dot(p - self.axis.a, self.axis.direction).clamp(0., l);
        }
        let (scheitel, v) = self.axis.station(0.5 * l);
        let t = Pt::new(v.y, -v.x);
        let r = (p - (scheitel - v * k.recip())) * k.signum();
        (dot(r, t).atan2(dot(r, v)) / k + 0.5 * l).clamp(0., l)
    }
    /// Öffnung an einem Punkt der Wandoberfläche, Höhe ab Wandfuß.
    pub fn oeffnung_bei(&self, p: Pt, z: f64) -> Option<u32> {
        let s = self.station_bei(p);
        let v = self.axis.station(s).1;
        let u = dot(p - self.axis.station(s).0, v) - z * self.profile.lean;
        let q = (u / self.thickness(s) + 0.5).clamp(0., 1.);
        self.holes
            .iter()
            .find(|h| {
                let [a, b] = h.interval(q);
                s >= a && s <= b && z >= h.sill && z <= h.top
            })
            .map(|h| h.id)
    }
    /// Umriss einer Wandseite als Punkte (Station, Höhe): Fuß von A nach B, dann
    /// die Oberkante zurück.
    pub fn seite(&self, q: f64, tol: f64) -> Vec<Point> {
        let l = self.length();
        // Unter einem Dach ist die Oberkante einer Bogenwand gekrümmt.
        let n = self.count(l, tol);
        let s = |i: usize| l * i as f64 / n as f64;
        let mut out: Vec<Point> = (0..=n).map(|i| self.at(s(i), q, 0.)).collect();
        out.extend((0..=n).rev().map(|i| self.at(s(i), q, self.top(s(i), q))));
        out
    }
}
