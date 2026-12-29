//! Haustrennwand und Gebäudefuge aus der Geometrie beider Häuser.
//!
//! Jede Außenwand steht als Fläche in der Außenflucht: waagerecht über ihre
//! Länge samt den Stirnseiten der Querwände, senkrecht von der Unterkante
//! ihrer Platte bis zur Platte darüber. Baukörper über und unter dem Haus
//! (Dach, Keller, Fundamente) verlängern sie. Wo sich zwei Häuser parallel
//! gegenüberstehen, ist die Fuge der gemeinsame Teil beider Flächen.
use super::*;
use crate::baukoerper::Kind as Koerper;
use crate::kern::Kind;
use crate::platte;
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};

/// Lagetoleranz in Metern.
const TOL: f64 = 1e-3;
/// Bis zu diesem Abstand gilt ein Haus als angrenzend.
pub(crate) const NACHBAR: f64 = 0.35;

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn quer(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn ueberlappung(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[1].min(b[1]) - a[0].max(b[0])).max(0.)
}

#[derive(Clone, Debug)]
pub(crate) struct Aussenwand {
    pub id: u32,
    pub ebene: usize,
    pub a: Pt,
    pub b: Pt,
    pub dicke: f64,
    /// Einheitsvektor nach außen.
    pub aussen: Pt,
    /// Wie weit die Außenfläche am Anfang und am Ende über die Achse reicht.
    pub ecke: [f64; 2],
    /// Von der Unterkante der Platte bis zur Platte darüber, ganz oben
    /// einschließlich der Dachplatte.
    pub z: [f64; 2],
    /// Beheizbarer Bereich dahinter, unterhalb des Erdgeschosses `None`.
    pub warm: Option<[f64; 2]>,
}
impl Aussenwand {
    fn versetzt(&self, punkt: impl Fn(Pt) -> Pt, richtung: impl Fn(Pt) -> Pt, dz: f64) -> Self {
        let hoch = |z: [f64; 2]| [z[0] + dz, z[1] + dz];
        Self {
            a: punkt(self.a),
            b: punkt(self.b),
            aussen: richtung(self.aussen),
            z: hoch(self.z),
            warm: self.warm.map(hoch),
            ..self.clone()
        }
    }
    /// Ein Punkt der Außenflucht.
    fn flucht(&self) -> Pt {
        self.a + self.aussen * (self.dicke * 0.5)
    }
    /// Strecke der Außenfläche entlang `u` ab `o`.
    fn strecke(&self, o: Pt, u: Pt) -> [f64; 2] {
        let (a, b) = (dot(self.a - o, u), dot(self.b - o, u));
        if a < b {
            [a - self.ecke[0], b + self.ecke[1]]
        } else {
            [b - self.ecke[1], a + self.ecke[0]]
        }
    }
    fn gegenueber(&self, o: &Self) -> bool {
        dot(self.aussen, o.aussen) < -1. + 1e-9
    }
    /// Lichter Abstand zur Außenflucht von `o`, negativ bei Überschneidung.
    fn abstand(&self, o: &Self) -> f64 {
        dot(o.flucht() - self.flucht(), self.aussen)
    }
    /// Liegt in derselben Außenflucht.
    fn fluchtet(&self, o: &Self) -> bool {
        dot(self.aussen, o.aussen) > 1. - 1e-9 && self.abstand(o).abs() < TOL
    }
}

/// Alle Außenwände eines Hauses in seinen eigenen Koordinaten. Ein Geschoss
/// ohne geschlossene Hülle liefert keine.
pub(crate) fn aussenwaende(doc: &Doc, book: &Book) -> Vec<Aussenwand> {
    let haus = book.house.as_ref();
    let mut out = Vec::new();
    for i in 0..haus.map_or(1, |h| h.levels.len()) {
        let d = haus.map_or(doc, |h| h.doc(doc, i));
        let Ok(ring) = platte::umriss(d) else { continue };
        let kanten = || ring.iter().zip(ring.iter().cycle().skip(1)).map(|(a, b)| (*a, *b));
        let am_rand = |w: &Item| {
            kanten().any(|(p, q)| {
                let l = p.dist(q);
                let u = (q - p) * l.recip();
                [w.a, w.b].iter().all(|x| {
                    let v = *x - p;
                    quer(u, v).abs() < TOL && (-TOL..=l + TOL).contains(&dot(u, v))
                })
            })
        };
        let waende: Vec<&Item> =
            d.items.iter().filter(|w| w.kind == Kind::Wall && w.a.dist(w.b) > TOL && am_rand(w)).collect();
        let (z, warm) = if let Some(h) = haus {
            let (z, f) = (h.z(i), &h.levels[i]);
            let dach = if i + 1 == h.levels.len() { h.roof.depth() } else { 0. };
            let eg = h.datum.ground;
            let warm = (i >= eg).then(|| [if i > eg { z - f.plate.depth() } else { z }, z + f.clear]);
            ([z - f.plate.depth(), z + f.clear + dach], warm)
        } else {
            let hoch = waende.iter().map(|w| w.height).fold(0., f64::max);
            ([0., hoch], Some([0., hoch]))
        };
        for w in &waende {
            let u = (w.b - w.a) * w.a.dist(w.b).recip();
            let n = Pt::new(-u.y, u.x);
            let mitte = (w.a + w.b) * 0.5;
            let aussen = if crate::teilgeschoss::innen(&ring, mitte + n * 0.01) { n * -1. } else { n };
            // An einer Außenecke reicht die Fläche um die halbe Querwand
            // weiter, an einer einspringenden Ecke endet sie früher.
            let ecke = |p: Pt| {
                let querwand = waende.iter().filter(|o| o.id != w.id).find_map(|o| {
                    let weg = if o.a.dist(p) < TOL {
                        o.b - o.a
                    } else if o.b.dist(p) < TOL {
                        o.a - o.b
                    } else {
                        return None;
                    };
                    let weg = weg * o.a.dist(o.b).recip();
                    (quer(u, weg).abs() > 0.5).then_some((o.thick * 0.5, dot(weg, aussen)))
                });
                querwand.map_or(0., |(t, seite)| if seite < 0. { t } else { -t })
            };
            out.push(Aussenwand {
                id: w.id,
                ebene: i,
                a: w.a,
                b: w.b,
                dicke: w.thick,
                aussen,
                ecke: [ecke(w.a), ecke(w.b)],
                z,
                warm,
            });
        }
    }
    out
}

pub(crate) fn im_projekt(h: &Haus, waende: Vec<Aussenwand>) -> Vec<Aussenwand> {
    waende.iter().map(|w| w.versetzt(|p| h.projekt(p), |r| h.drehen(r), h.hoehe)).collect()
}
fn im_haus(h: &Haus, waende: &[Aussenwand]) -> Vec<Aussenwand> {
    waende.iter().map(|w| w.versetzt(|p| h.lokal(p), |r| h.zurueckdrehen(r), -h.hoehe)).collect()
}

/// Lage der linken und rechten Außenflucht über alle Geschosse.
pub(crate) fn breite(doc: &Doc, book: &Book) -> Option<(f64, f64)> {
    let mut r: Option<(f64, f64)> = None;
    for w in aussenwaende(doc, book) {
        for p in [w.a, w.b] {
            let x = p.x + w.aussen.x * w.dicke * 0.5;
            r = Some(r.map_or((x, x), |(lo, hi)| (lo.min(x), hi.max(x))));
        }
    }
    r
}

/// Wände aus `eigene`, die ganz in einer Wand aus `andere` liegen.
pub(crate) fn gemeinsame(andere: &[Aussenwand], eigene: &[Aussenwand]) -> Vec<u32> {
    let deckt = |a: &Aussenwand, w: &Aussenwand| {
        let u = (w.b - w.a) * w.a.dist(w.b).recip();
        let achse = |x: &Aussenwand| {
            let (p, q) = (dot(x.a - w.a, u), dot(x.b - w.a, u));
            [p.min(q), p.max(q)]
        };
        let (sa, sw) = (achse(a), achse(w));
        a.gegenueber(w)
            && dot(a.a - w.a, w.aussen).abs() < TOL
            && (a.dicke - w.dicke).abs() < TOL
            && sa[0] <= sw[0] + TOL
            && sa[1] >= sw[1] - TOL
            && a.z[0] <= w.z[0] + TOL
            && a.z[1] >= w.z[1] - TOL
    };
    eigene.iter().filter(|w| andere.iter().any(|a| deckt(a, w))).map(|w| w.id).collect()
}

/// Außenwände angrenzender beheizter Häuser, in den Koordinaten des Hauses in
/// der Zeichnung.
pub(crate) fn warme_nachbarn(doc: &Doc, book: &Book) -> Vec<Aussenwand> {
    let g = &book.hausgruppe;
    let Some(ich) = g.aktiv() else { return Vec::new() };
    let andere = g.haeuser.iter().filter(|h| h.kennung != ich.kennung && h.beheizt);
    andere
        .flat_map(|h| {
            let (d, b) = inhalt(doc, book, h);
            im_haus(ich, &im_projekt(h, aussenwaende(d, b)))
        })
        .collect()
}
/// Welcher Teil einer Wandfläche an beheizte Nachbarhäuser grenzt, in m².
/// `a` und `b` liegen auf der Wandachse, `z` sind Unter- und Oberkante.
pub(crate) fn an_nachbar(nachbarn: &[Aussenwand], a: Pt, b: Pt, aussen: Pt, dicke: f64, z: [f64; 2]) -> f64 {
    let l = a.dist(b);
    if l < TOL {
        return 0.;
    }
    let ich = Aussenwand { id: 0, ebene: 0, a, b, dicke, aussen, ecke: [0.; 2], z, warm: None };
    let u = (b - a) * l.recip();
    nachbarn
        .iter()
        .filter(|n| ich.gegenueber(n) && (-dicke.max(n.dicke) - TOL..=NACHBAR).contains(&ich.abstand(n)))
        .filter_map(|n| Some(ueberlappung([0., l], n.strecke(a, u)) * ueberlappung(z, n.warm?)))
        .sum::<f64>()
        .min(l * (z[1] - z[0]))
}

/// Eine Fläche aus Umriss und Löchern, waagerecht entlang der Fuge und
/// senkrecht über dem Projektnullpunkt.
pub(crate) type Teil = Vec<Vec<Pt>>;
pub(crate) fn flaeche(teile: &[Teil]) -> f64 {
    let ring = |t: &Teil| t.iter().skip(1).fold(t.first().map_or(0., |r| platte::flaeche(r)), |s, l| s - platte::flaeche(l));
    teile.iter().map(ring).sum()
}
pub(super) fn verschneiden(a: &[Vec<Pt>], b: &[Vec<Pt>], regel: OverlayRule) -> Vec<Teil> {
    if a.is_empty() {
        return Vec::new();
    }
    if b.is_empty() && matches!(regel, OverlayRule::Difference) {
        return a.iter().map(|r| vec![r.clone()]).collect();
    }
    let ringe = |r: &[Vec<Pt>]| r.iter().map(|r| r.iter().map(|p| [p.x, p.y]).collect()).collect::<Vec<Vec<[f64; 2]>>>();
    let rund = |v: f64| (v * 1e7).round() / 1e7;
    let formen = vec![ringe(a)].overlay_as::<i64>(&vec![ringe(b)], regel, FillRule::NonZero);
    let punkte = |r: Vec<[f64; 2]>| r.into_iter().map(|[x, y]| Pt::new(rund(x), rund(y))).collect();
    let teile = formen.into_iter().map(|t| t.into_iter().map(punkte).collect::<Teil>());
    teile.filter(|t| flaeche(std::slice::from_ref(t)) > 1e-6).collect()
}
fn rechteck(s: [f64; 2], z: [f64; 2]) -> Vec<Pt> {
    vec![Pt::new(s[0], z[0]), Pt::new(s[1], z[0]), Pt::new(s[1], z[1]), Pt::new(s[0], z[1])]
}

/// Ein gerader Abschnitt der Haustrennwand.
#[derive(Clone, Debug)]
pub(crate) struct Lauf {
    /// Punkt in der Außenflucht des ersten Hauses bei s = 0.
    pub ursprung: Pt,
    pub u: Pt,
    /// Vom ersten zum zweiten Haus.
    pub n: Pt,
    /// Gemessener lichter Abstand der Schalen, einschalig die Wanddicke.
    pub breite: f64,
    pub teile: Vec<Teil>,
    /// Flächen, vor denen nur das erste oder nur das zweite Haus steht.
    pub allein: [Vec<Teil>; 2],
    /// Wände der beiden Schalen.
    pub schalen: [Vec<Aussenwand>; 2],
}
impl Lauf {
    pub fn flaeche(&self) -> f64 {
        flaeche(&self.teile)
    }
    fn rahmen(&self) -> [f64; 4] {
        let p = self.teile.iter().flatten().flatten();
        p.fold([f64::MAX, f64::MIN, f64::MAX, f64::MIN], |r, p| {
            [r[0].min(p.x), r[1].max(p.x), r[2].min(p.y), r[3].max(p.y)]
        })
    }
    pub fn laenge(&self) -> f64 {
        let r = self.rahmen();
        (r[1] - r[0]).max(0.)
    }
    /// Unter- und Oberkante über dem Projektnullpunkt.
    pub fn hoehen(&self) -> [f64; 2] {
        let r = self.rahmen();
        [r[2], r[3]]
    }
    /// Umriss der Fuge im Grundriss.
    pub fn grundriss(&self) -> [Pt; 4] {
        let r = self.rahmen();
        let p = |s: f64, t: f64| self.ursprung + self.u * s + self.n * t;
        [p(r[0], 0.), p(r[1], 0.), p(r[1], self.breite), p(r[0], self.breite)]
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Messung {
    pub laeufe: Vec<Lauf>,
    /// Was nicht passt oder noch fehlt, in ganzen Sätzen. Jeder Satz nennt
    /// beide Häuser, sonst fallen gleiche Befunde an zwei Fugen zusammen.
    pub hinweise: Vec<String>,
}
impl Messung {
    pub fn flaeche(&self) -> f64 {
        self.laeufe.iter().map(Lauf::flaeche).sum()
    }
    /// Volumen der Fuge. Eine einschalige Wand hat keine.
    pub fn volumen(&self, art: Art) -> f64 {
        match art {
            Art::Zweischalig => self.laeufe.iter().map(|l| l.flaeche() * l.breite).sum(),
            Art::Einschalig => 0.,
        }
    }
}

/// Alles, was ein Haus in einer Außenflucht zeigt: Wandflächen und die
/// Baukörper darüber und darunter.
fn ansichtsflaeche(h: &Haus, book: &Book, waende: &[Aussenwand], flucht: &Aussenwand, o: Pt, u: Pt) -> Vec<Vec<Pt>> {
    let eigene: Vec<&Aussenwand> = waende.iter().filter(|w| flucht.fluchtet(w)).collect();
    let mut out: Vec<Vec<Pt>> = eigene.iter().map(|w| rechteck(w.strecke(o, u), w.z)).collect();
    let (mut s, mut z) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    for w in &eigene {
        let r = w.strecke(o, u);
        s = [s[0].min(r[0]), s[1].max(r[1])];
        z = [z[0].min(w.z[0]), z[1].max(w.z[1])];
    }
    if s[1] - s[0] < TOL {
        return out;
    }
    // Auf der Wandachse, dort stehen Dach und Gründung sicher über der Wand.
    let innen = flucht.aussen * -(dot(o - flucht.a, flucht.aussen));
    let punkt = |s: f64| h.lokal(o + u * s + innen);
    for k in book.volumes.sections(book, punkt(s[0]), punkt(s[1])) {
        let [x0, x1] = [s[0] + k.x0, s[0] + k.x1];
        if x1 - x0 < TOL {
            continue;
        }
        let [z0, z1] = [k.z0 + h.hoehe, k.z1 + h.hoehe];
        let unten = k.base.map_or(z0.min(z1) - k.depth, |b| b + h.hoehe);
        if z0.max(z1) > z[1] + TOL {
            let ring = vec![Pt::new(x0, z[1]), Pt::new(x1, z[1]), Pt::new(x1, z1.max(z[1])), Pt::new(x0, z0.max(z[1]))];
            if platte::flaeche(&ring) > 1e-6 {
                out.push(ring);
            }
        }
        if unten < z[0] - TOL {
            out.push(rechteck([x0, x1], [unten, z[0]]));
        }
    }
    out
}

/// Bauteile eines Hauses, die über seine Außenflucht in die Fuge reichen.
fn hindernisse(h: &Haus, nachbar: &str, book: &Book, l: &Lauf, t: f64) -> Vec<String> {
    let r = l.rahmen();
    if r[1] - r[0] < 0.1 {
        return Vec::new();
    }
    let punkt = |s: f64| h.lokal(l.ursprung + l.u * s + l.n * t);
    let (a, b) = (punkt(r[0] + 0.02), punkt(r[1] - 0.02));
    let trifft = |k: &[Pt]| platte::strecken(k, a, b).iter().any(|(x, y)| y - x > 0.02);
    let mut out: Vec<String> = Vec::new();
    let mut melden = |text: &str| {
        let t = format!("{} zu {nachbar}: {text}", h.name);
        if !out.contains(&t) {
            out.push(t);
        }
    };
    if let Some(g) = &book.house {
        for i in 0..g.levels.len() {
            if trifft(&g.levels[i].plate.outline) {
                melden(&format!("Die Platte {} läuft durch die Gebäudefuge. Den Plattenrand auf die Wandachse zurücknehmen.", g.name(i)));
            }
        }
        if trifft(&g.roof.outline) {
            melden("Die Dachplatte läuft durch die Gebäudefuge. Den Plattenrand auf die Wandachse zurücknehmen.");
        }
    }
    if book.decken.liste.values().any(|d| trifft(&d.kontur)) {
        melden("Eine mehrschichtige Decke läuft durch die Gebäudefuge. Ihren Rand zurücknehmen.");
    }
    for k in &book.volumes.bodies {
        if trifft(&k.ring) {
            melden(match k.kind {
                Koerper::Roof => "Das Dach ragt in die Gebäudefuge. Den Dachüberstand an dieser Seite auf 0 setzen.",
                Koerper::Basement => "Das Untergeschoss läuft durch die Gebäudefuge. Seinen Umriss zurücknehmen.",
                _ => "Eine Platte läuft durch die Gebäudefuge. Ihren Umriss zurücknehmen.",
            });
        }
    }
    if !book.volumes.footings.spans(book, a, b).is_empty() {
        melden("Ein Fundament liegt in der Gebäudefuge. Klären, ob die Fuge durch die Gründung gehen muss.");
    }
    out
}

/// Misst eine Fuge in Projektkoordinaten.
pub(crate) fn messen(doc: &Doc, book: &Book, f: &Fuge) -> Messung {
    let g = &book.hausgruppe;
    let mut m = Messung::default();
    let (Some(ha), Some(hb)) = (g.haus(&f.a), g.haus(&f.b)) else { return m };
    let ((da, ba), (db, bb)) = (inhalt(doc, book, ha), inhalt(doc, book, hb));
    let wa = im_projekt(ha, aussenwaende(da, ba));
    let wb = im_projekt(hb, aussenwaende(db, bb));
    let passt = |a: &Aussenwand, b: &Aussenwand| {
        if !a.gegenueber(b) {
            return false;
        }
        let u = Pt::new(-a.aussen.y, a.aussen.x);
        let abstand = a.abstand(b);
        let nah = match f.art {
            Art::Zweischalig => (-0.1..=NACHBAR).contains(&abstand),
            Art::Einschalig => dot(b.a - a.a, a.aussen).abs() < TOL,
        };
        nah && ueberlappung(a.strecke(a.a, u), b.strecke(a.a, u)) > 0.05 && ueberlappung(a.z, b.z) > 0.05
    };
    let mut fluchten: Vec<(Aussenwand, Aussenwand)> = Vec::new();
    for a in &wa {
        for b in &wb {
            if passt(a, b) && !fluchten.iter().any(|(x, y)| x.fluchtet(a) && y.fluchtet(b)) {
                fluchten.push((a.clone(), b.clone()));
            }
        }
    }
    for (a, b) in fluchten {
        let u = Pt::new(-a.aussen.y, a.aussen.x);
        let o = a.flucht();
        let ra = ansichtsflaeche(ha, ba, &wa, &a, o, u);
        let rb = ansichtsflaeche(hb, bb, &wb, &b, o, u);
        let teile = verschneiden(&ra, &rb, OverlayRule::Intersect);
        if teile.is_empty() {
            continue;
        }
        let abstand = a.abstand(&b);
        let schale = |alle: &[Aussenwand], eine: &Aussenwand, andere: &[Aussenwand], andere_eine: &Aussenwand| {
            let vor = |w: &Aussenwand| {
                andere.iter().filter(|x| andere_eine.fluchtet(x)).any(|x| {
                    ueberlappung(w.strecke(o, u), x.strecke(o, u)) > 0.05 && ueberlappung(w.z, x.z) > 0.05
                })
            };
            alle.iter().filter(|w| eine.fluchtet(w) && vor(w)).cloned().collect::<Vec<_>>()
        };
        m.laeufe.push(Lauf {
            ursprung: if f.art == Art::Einschalig { o - a.aussen * a.dicke } else { o },
            u,
            n: a.aussen,
            breite: if f.art == Art::Einschalig { a.dicke } else { abstand.max(0.) },
            allein: [
                verschneiden(&ra, &rb, OverlayRule::Difference),
                verschneiden(&rb, &ra, OverlayRule::Difference),
            ],
            schalen: [schale(&wa, &a, &wb, &b), schale(&wb, &b, &wa, &a)],
            teile,
        });
        let paar = format!("{} und {}", ha.name, hb.name);
        if f.art == Art::Zweischalig {
            if abstand < -TOL {
                m.hinweise.push(format!(
                    "{paar} überschneiden sich um {} mm. „Fuge schließen“ stellt den eingetragenen Abstand her.",
                    (abstand.abs() * 1000.).round()
                ));
            } else if (abstand - f.breite).abs() > TOL {
                m.hinweise.push(format!(
                    "Zwischen {paar} sind es {} statt {} mm. „Fuge schließen“ stellt den eingetragenen Abstand her.",
                    (abstand * 1000.).round(),
                    (f.breite * 1000.).round()
                ));
            }
        } else if (a.dicke - b.dicke).abs() > TOL {
            m.hinweise.push(format!(
                "Die gemeinsame Wand ist in {} {} mm und in {} {} mm dick. Beide auf dasselbe Maß bringen.",
                ha.name,
                (a.dicke * 1000.).round(),
                hb.name,
                (b.dicke * 1000.).round()
            ));
        }
    }
    let namen = [&ha.name, &hb.name];
    if m.laeufe.is_empty() {
        m.hinweise.push(format!(
            "{} und {} stehen sich nicht mit parallelen Außenwänden gegenüber. Lage und Drehung prüfen, danach „Fuge schließen“ wählen.",
            namen[0], namen[1]
        ));
        return m;
    }
    for i in 0..2 {
        let q: f64 = m.laeufe.iter().map(|l| flaeche(&l.allein[i])).sum();
        if q > 0.01 {
            m.hinweise.push(format!(
                "Auf {} m² steht nur {} und nicht {}. Dort ist die Wand eine Außenwand und braucht Dämmung und Abdichtung.",
                format!("{q:.2}").replace('.', ","),
                namen[i],
                namen[1 - i]
            ));
        }
    }
    for (i, (h, d, b)) in [(ha, da, ba), (hb, db, bb)].into_iter().enumerate() {
        let schale: Vec<&Aussenwand> = m.laeufe.iter().flat_map(|l| &l.schalen[i]).collect();
        let offen = |w: &&Aussenwand| {
            let plan = b.house.as_ref().map_or(d, |g| g.doc(d, w.ebene));
            plan.items.iter().filter(|o| o.kind.is_opening() && o.host == w.id).count()
        };
        let n: usize = schale.iter().map(offen).sum();
        if n > 0 {
            m.hinweise.push(format!(
                "{} zu {}: Fenster und Türen in der Haustrennwand: {n}. Eine Haustrennwand bleibt geschlossen.",
                h.name,
                namen[1 - i]
            ));
        }
        if f.art == Art::Zweischalig {
            for l in &m.laeufe {
                let t = l.breite * 0.5;
                m.hinweise.extend(hindernisse(h, namen[1 - i], b, l, t));
            }
        }
    }
    if f.art == Art::Einschalig {
        let ganz = gemeinsame(&wa, &wb).len();
        if ganz < m.laeufe.iter().map(|l| l.schalen[1].len()).sum() {
            m.hinweise.push(format!(
                "Die gemeinsame Wand von {} deckt die Wand von {} nicht ganz ab. Beide zählen deshalb in den Mengen. Geschosshöhen und Wandlängen angleichen oder zweischalig trennen.",
                namen[0], namen[1]
            ));
        }
    } else if f.stoff.is_empty() {
        m.hinweise.push(format!("Die Füllung der Fuge zwischen {} und {} ist noch offen.", namen[0], namen[1]));
    }
    m
}

/// Verschiebung für das Haus `beweglich`, damit die Fuge `breite` hat.
/// Maßgebend ist das Wandpaar mit der größten gemeinsamen Strecke.
pub(crate) fn schliessen(fest: &[Aussenwand], beweglich: &[Aussenwand], art: Art, breite: f64) -> Option<Pt> {
    let mut beste: Option<(f64, f64, Pt)> = None;
    for a in fest {
        for b in beweglich.iter().filter(|b| a.gegenueber(b)) {
            let u = Pt::new(-a.aussen.y, a.aussen.x);
            let s = ueberlappung(a.strecke(a.a, u), b.strecke(a.a, u));
            // Hinter der eigenen Rückwand des Nachbarn wird nicht gesucht.
            let mitte = dot((b.a + b.b) * 0.5 - a.flucht(), a.aussen);
            if s < 0.3 || mitte < -1.5 {
                continue;
            }
            let ziel = match art {
                Art::Zweischalig => breite,
                Art::Einschalig => -(a.dicke + b.dicke) * 0.5,
            };
            let weg = ziel - a.abstand(b);
            let besser = beste.is_none_or(|(t, w, _)| weg.abs() < w.abs() - TOL || ((weg.abs() - w.abs()).abs() < TOL && s > t));
            if besser {
                beste = Some((s, weg, a.aussen * weg));
            }
        }
    }
    beste.map(|b| b.2)
}

/// Häuser, deren Grundrisse sich überschneiden.
pub(crate) fn ueberschneidungen(doc: &Doc, book: &Book) -> Vec<String> {
    let g = &book.hausgruppe;
    let ringe: Vec<(&Haus, Vec<Pt>)> = g
        .haeuser
        .iter()
        .map(|h| {
            let (d, b) = inhalt(doc, book, h);
            let plan = b.house.as_ref().map_or(d, |x| x.doc(d, x.datum.ground));
            (h, platte::umriss(plan).unwrap_or_default().iter().map(|p| h.projekt(*p)).collect())
        })
        .collect();
    let mut out = Vec::new();
    for (i, (h, r)) in ringe.iter().enumerate() {
        for (o, q) in &ringe[i + 1..] {
            if crate::teilgeschoss::schnittflaeche(r, q) > 0.01 {
                out.push(format!("{} und {} überschneiden sich im Grundriss. Die Lage prüfen.", h.name, o.name));
            }
        }
    }
    out
}
