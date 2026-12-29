//! PLN-14 · Volle Schnitte für die Baustelle. Ein Ausführungssatz braucht das
//! Gebäude in Längs- und Querrichtung, dazu jede Treppe entlang eines Laufs.
//! Was die vorhandenen Schnittlinien nicht zeigen, kommt als eigene Linie dazu.
//! Sie lässt sich danach verschieben wie jede andere.
use crate::detail::Book;
use crate::kern::{Doc, Item, Kind, Pt};
use crate::platte;
use crate::querschnitt::Axis;
use crate::treppe::Stair;

/// So weit steht eine Linie über das Gebäude hinaus.
const UEBERSTAND: f64 = 1.5;
/// Zulässige Abweichung von der Richtung als Sinus, rund 5°.
const RICHTUNG: f64 = 0.09;
/// Abstand der geprüften Lagen.
const RASTER: f64 = 0.1;
/// So viel darf eine volle Linie an den Enden fehlen.
const RAND: f64 = 0.5;
/// Mehr Linien durch Treppen legt der Ausführungssatz nicht von selbst an.
const HOECHSTENS: usize = 8;

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn einheit(a: Pt, b: Pt) -> Pt {
    (b - a) * (1. / a.dist(b).max(1e-9))
}
fn quer_zu(u: Pt) -> Pt {
    Pt::new(-u.y, u.x)
}
fn parallel(u: Pt, v: Pt) -> bool {
    dot(quer_zu(u), v).abs() <= RICHTUNG
}

struct Haus<'a> {
    /// Richtungen der Schnitte, zuerst die längere Seite.
    richtungen: [Pt; 2],
    /// Wände und Öffnungen aller Geschosse.
    waende: Vec<&'a Item>,
    oeffnungen: Vec<&'a Item>,
    platten: Vec<&'a [Pt]>,
    treppen: Vec<&'a Stair>,
}
impl<'a> Haus<'a> {
    fn lesen(doc: &'a Doc, book: &'a Book) -> Option<Self> {
        let h = book.house.as_ref()?;
        let teile: Vec<&Item> = (0..h.levels.len()).flat_map(|i| &h.doc(doc, i).items).collect();
        let waende: Vec<&Item> = teile.iter().copied().filter(|i| i.kind == Kind::Wall && i.a.dist(i.b) > 0.05).collect();
        if waende.is_empty() {
            return None;
        }
        // Wände im rechten Winkel zählen für dieselbe Richtung.
        let (mut x, mut y) = (0., 0.);
        for w in &waende {
            let (d, l) = (w.b - w.a, w.a.dist(w.b));
            let vierfach = 4. * d.y.atan2(d.x);
            x += l * vierfach.cos();
            y += l * vierfach.sin();
        }
        let w = y.atan2(x) / 4.;
        let u = Pt::new(w.cos(), w.sin());
        let platten = h.levels.iter().map(|f| f.plate.outline.as_slice()).chain([h.roof.outline.as_slice()]);
        let mut haus = Self {
            richtungen: [u, quer_zu(u)],
            waende,
            oeffnungen: teile.into_iter().filter(|i| i.kind.is_opening()).collect(),
            platten: platten.filter(|p| p.len() > 2).collect(),
            treppen: h.stairs.iter().collect(),
        };
        let mass = |n: Pt| {
            let [von, bis] = haus.spanne(n);
            bis - von
        };
        if mass(quer_zu(u)) > mass(u) + 1e-6 {
            haus.richtungen = [quer_zu(u), u];
        }
        Some(haus)
    }
    /// Ausdehnung des Gebäudes in Richtung `n`.
    fn spanne(&self, n: Pt) -> [f64; 2] {
        let waende = self.waende.iter().flat_map(|w| [(w.a, w.thick * 0.5), (w.b, w.thick * 0.5)]);
        let platten = self.platten.iter().flat_map(|p| p.iter().map(|p| (*p, 0.)));
        waende.chain(platten).fold([f64::INFINITY, f64::NEG_INFINITY], |[von, bis], (p, d)| {
            let s = dot(p, n);
            [von.min(s - d), bis.max(s + d)]
        })
    }
    /// Linie in Richtung `u` im Abstand `t` über das ganze Gebäude.
    fn linie(&self, u: Pt, t: f64) -> Axis {
        // Vom kleineren zum größeren x oder y, wie A–A.
        let zurueck = u.x < -RICHTUNG || (u.x.abs() <= RICHTUNG && u.y < 0.);
        let (u, t) = if zurueck { (u * -1., -t) } else { (u, t) };
        let [von, bis] = self.spanne(u);
        let fuss = quer_zu(u) * t;
        let rund = |p: Pt| Pt::new((p.x * 1000.).round() / 1000., (p.y * 1000.).round() / 1000.);
        Axis { a: rund(fuss + u * (von - UEBERSTAND)), b: rund(fuss + u * (bis + UEBERSTAND)) }
    }
    /// Länge, auf der die Linie in einer Wand oder dicht daneben läuft.
    fn in_waenden(&self, l: Axis) -> f64 {
        let u = einheit(l.a, l.b);
        let n = quer_zu(u);
        let (t, laenge) = (dot(l.a, n), l.a.dist(l.b));
        let auf = |p: Pt| dot(p - l.a, u).clamp(0., laenge);
        let laengs = self.waende.iter().filter(|w| parallel(u, einheit(w.a, w.b)));
        laengs
            .filter(|w| (dot((w.a + w.b) * 0.5, n) - t).abs() < w.thick * 0.5 + 0.15)
            .map(|w| (auf(w.a) - auf(w.b)).abs())
            .sum()
    }
    /// Länge zwischen den äußersten Wänden, die die Linie quer schneidet.
    fn geschnitten(&self, l: Axis) -> f64 {
        let u = einheit(l.a, l.b);
        let n = quer_zu(u);
        let treffer = self.waende.iter().filter_map(|w| {
            let (p, q) = (dot(w.a - l.a, n), dot(w.b - l.a, n));
            if p * q > 0. || (p - q).abs() < 1e-6 {
                return None;
            }
            let s = dot(w.a + (w.b - w.a) * (p / (p - q)) - l.a, u);
            (0. ..=l.a.dist(l.b)).contains(&s).then_some(s)
        });
        let [von, bis] = treffer.fold([f64::INFINITY, f64::NEG_INFINITY], |r, s| [r[0].min(s), r[1].max(s)]);
        (bis - von).max(0.)
    }
    /// Lagen in einer Richtung, die das Gebäude samt Anbauten fast so lang
    /// schneiden, wie es überhaupt geht.
    fn lange_lagen(&self, u: Pt) -> (f64, Vec<f64>) {
        let [unten, oben] = self.spanne(quer_zu(u));
        let schritte = ((oben - unten - 2. * RAND) / RASTER).floor().max(0.) as usize;
        let alle: Vec<(f64, f64)> = (0..=schritte)
            .map(|i| unten + RAND + i as f64 * RASTER)
            .map(|t| (t, self.geschnitten(self.linie(u, t))))
            .collect();
        let grenze = alle.iter().fold(0_f64, |m, l| m.max(l.1)) * 0.9;
        (grenze, alle.into_iter().filter(|l| l.1 >= grenze).map(|l| l.0).collect())
    }
    /// Zeigt die Linie das Gebäude in dieser Richtung von einem Ende zum
    /// anderen?
    fn voll(&self, l: Axis, u: Pt) -> bool {
        if !l.valid() || !parallel(u, einheit(l.a, l.b)) {
            return false;
        }
        let (s, t) = ([dot(l.a, u), dot(l.b, u)], dot((l.a + l.b) * 0.5, quer_zu(u)));
        let ([von, bis], [unten, oben]) = (self.spanne(u), self.spanne(quer_zu(u)));
        s[0].min(s[1]) <= von + RAND
            && s[0].max(s[1]) >= bis - RAND
            && (unten..=oben).contains(&t)
            && self.in_waenden(l) < (bis - von) * 0.25
            && self.geschnitten(l) >= self.lange_lagen(u).0 - 0.05
    }
    /// Beste Lage in einer Richtung: durch viele Räume, Fenster und Türen und
    /// nicht der Länge nach durch eine Wand.
    fn beste(&self, u: Pt) -> Option<Axis> {
        let n = quer_zu(u);
        let [unten, oben] = self.spanne(n);
        let (mitte, halb) = ((unten + oben) * 0.5, ((oben - unten) * 0.5).max(0.1));
        let wert = |t: f64| {
            let l = self.linie(u, t);
            let im_haus: f64 = self.platten.iter().flat_map(|p| platte::strecken(p, l.a, l.b)).map(|s| s.1 - s.0).sum();
            let durch = self.oeffnungen.iter().filter(|o| {
                let (p, q) = (dot(o.a, n), dot(o.b, n));
                p.min(q) + 0.15 < t && t < p.max(q) - 0.15
            });
            im_haus * 0.5 + durch.count() as f64 - self.in_waenden(l) * 3. - (t - mitte).abs() / halb
        };
        let lagen = self.lange_lagen(u).1.into_iter();
        let beste = lagen.map(|t| (t, wert(t))).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.total_cmp(&a.0)));
        beste.map(|(t, _)| self.linie(u, t))
    }
}

/// Gerade Läufe einer Treppe als Anfang und Ende. Das Stück zwischen zwei
/// gegenläufigen Läufen ist Podest oder Wendelung und zählt nicht.
fn laeufe(s: &Stair) -> Vec<(Pt, Pt)> {
    let zug: Vec<Pt> = [s.start].into_iter().chain(s.art.knicke.iter().copied()).chain([s.end]).collect();
    let stuecke: Vec<(Pt, Pt)> = zug.windows(2).map(|w| (w[0], w[1])).collect();
    let mitte = (stuecke.len() == 3).then_some(1);
    stuecke.into_iter().enumerate().filter(|(i, (a, b))| Some(*i) != mitte && a.dist(*b) >= 1.).map(|(_, l)| l).collect()
}
/// Zeigt die Linie die Stufen der Treppe? Bei einem geraden Lauf muss sie
/// längs durch ihn gehen, bei einer runden Treppe durch die Mitte.
fn zeigt(l: Axis, s: &Stair) -> bool {
    let (u, laenge) = (einheit(l.a, l.b), l.a.dist(l.b));
    let nah = |p: Pt, grenze: f64| {
        let d = p - l.a;
        dot(d, quer_zu(u)).abs() <= grenze && (0. ..=laenge).contains(&dot(d, u))
    };
    let laeufe = laeufe(s);
    if laeufe.is_empty() {
        let (a, b) = s.hole();
        return nah((a + b) * 0.5, s.width * 0.25);
    }
    let halb = s.width * 0.5 - 0.1;
    laeufe.iter().any(|(a, b)| parallel(u, einheit(*a, *b)) && nah(*a, halb) && nah(*b, halb))
}
/// Linien über das ganze Gebäude, die diese Treppe zeigen.
fn durch_treppe(h: &Haus<'_>, s: &Stair) -> Vec<Axis> {
    let laeufe = laeufe(s);
    if laeufe.is_empty() {
        let (a, b) = s.hole();
        return h.richtungen.iter().map(|u| h.linie(*u, dot((a + b) * 0.5, quer_zu(*u)))).collect();
    }
    let entlang = laeufe.iter().map(|(a, b)| {
        let u = einheit(*a, *b);
        let u = h.richtungen.into_iter().find(|r| parallel(*r, u)).unwrap_or(u);
        h.linie(u, dot((*a + *b) * 0.5, quer_zu(u)))
    });
    entlang.collect()
}

/// Kurzzeichen einer Linie, die wie `B–B` heißt.
pub(crate) fn zeichen(name: &str) -> Option<&str> {
    let (a, b) = name.split_once('–')?;
    (a == b && !a.is_empty() && a.chars().count() <= 2).then_some(a)
}
fn freie_namen(book: &Book) -> impl Iterator<Item = String> + '_ {
    let belegt = |c: char| {
        let gleich = |t: &str| t.to_uppercase() == c.to_string();
        book.section_lines.keys().any(|n| gleich(n) || zeichen(n).is_some_and(gleich))
    };
    ('B'..='Z').filter(move |c| !belegt(*c)).map(|c| format!("{c}–{c}"))
}

/// Linien, die dem Ausführungssatz für volle Schnitte noch fehlen.
fn fehlende(doc: &Doc, book: &Book) -> Vec<(String, Axis)> {
    let Some(h) = Haus::lesen(doc, book) else { return Vec::new() };
    let mut da: Vec<Axis> = book.section.into_iter().chain(book.section_lines.values().copied()).filter(|l| l.valid()).collect();
    let vorher = da.len();
    // Übereinanderliegende Treppen zeigt möglichst eine gemeinsame Linie.
    while da.len() - vorher < HOECHSTENS {
        let offen: Vec<&Stair> = h.treppen.iter().copied().filter(|s| !da.iter().any(|l| zeigt(*l, s))).collect();
        let mut beste: Option<(usize, Axis)> = None;
        for l in offen.iter().flat_map(|s| durch_treppe(&h, s)) {
            let n = offen.iter().filter(|s| zeigt(l, s)).count();
            if n > beste.map_or(0, |b| b.0) {
                beste = Some((n, l));
            }
        }
        let Some((_, l)) = beste else { break };
        da.push(l);
    }
    for u in h.richtungen {
        if !da.iter().any(|l| h.voll(*l, u)) {
            da.extend(h.beste(u).filter(|l| h.voll(*l, u)));
        }
    }
    freie_namen(book).zip(da.split_off(vorher)).collect()
}
/// Das Projekt mit den fehlenden Schnittlinien und deren Namen.
pub(crate) fn ergaenzen(doc: &Doc, book: &Book) -> (Book, Vec<String>) {
    let mut neu = book.clone();
    let linien = fehlende(doc, book);
    let namen = linien.iter().map(|l| l.0.clone()).collect();
    neu.section_lines.extend(linien);
    (neu, namen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::referenzgebaeude::{bauen, LISTE};

    /// Jede Treppe längs, beide Richtungen von einem Ende zum anderen.
    #[test]
    fn jedes_referenzgebaeude_bekommt_volle_schnitte() {
        for g in LISTE.iter() {
            let p = bauen(g).unwrap();
            let (b, namen) = ergaenzen(&p.doc, &p.book);
            let alle: Vec<Axis> = b.section.into_iter().chain(b.section_lines.values().copied()).collect();
            println!("{}: A–A {:?} · dazu {:?}", g.name, b.section, namen.iter().map(|n| (n, b.section_lines[n])).collect::<Vec<_>>());
            let h = Haus::lesen(&p.doc, &b).unwrap();
            for u in h.richtungen {
                assert!(alle.iter().any(|l| h.voll(*l, u)), "{}: Richtung {u:?}", g.name);
            }
            for s in &h.treppen {
                assert!(alle.iter().any(|l| zeigt(*l, s)), "{}: Treppe {:?}", g.name, s.kennung());
            }
            assert!(fehlende(&p.doc, &b).is_empty(), "{}: Ein zweiter Lauf ändert nichts", g.name);
            for n in &namen {
                let stil = super::super::Stil::neu(&b, 50, 0);
                if let Err(e) = super::super::schnitt::blatt(&p.doc, &b, b.section_lines[n], stil) {
                    panic!("{} {n}: {e}", g.name);
                }
            }
        }
    }

    #[test]
    fn namen_folgen_dem_alphabet() {
        let mut p = bauen(&LISTE[0]).unwrap();
        p.book.section_lines.clear();
        p.book.section_lines.insert("B–B".into(), Axis { a: Pt::new(0., 0.), b: Pt::new(0.2, 0.) });
        p.book.section_lines.insert("Dachraum".into(), Axis { a: Pt::new(0., 1.), b: Pt::new(0.2, 1.) });
        assert_eq!(freie_namen(&p.book).take(2).collect::<Vec<_>>(), ["C–C", "D–D"]);
        assert_eq!((zeichen("B–B"), zeichen("Treppenhaus"), zeichen("A–B")), (Some("B"), None, None));
    }
}
