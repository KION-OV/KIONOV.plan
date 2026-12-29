//! Liest den Stand eines Vorkommens in den Koordinaten des Typs, vergleicht
//! ihn und mischt Typ und bewusste Abweichungen.
use super::*;
use crate::ausbau::Revision;

/// Projektstand, aus dem gelesen wird.
#[derive(Clone, Copy)]
pub(super) struct Blick<'a> {
    pub d: &'a Doc,
    pub b: &'a Book,
}

/// Teilung einer Öffnung nach einer Spiegelung.
pub(super) fn teilung_spiegeln(a: &mut Ausstattung, tuer: bool) {
    // Eine einflügelige Tür trägt ihren Anschlag im Bauteil der Zeichnung.
    if !tuer || a.fluegel.len() > 1 {
        a.spiegeln();
    }
}
/// Spiegeln einer Wand vertauscht Anfang und Ende. Die Außenseite bleibt so
/// links der Achse. Der Bandpunkt der Tür bleibt, ihre Öffnungsseite wechselt.
pub(super) fn abbilden(i: &Item, gespiegelt: bool, punkt: impl Fn(Pt) -> Pt) -> Item {
    let mut n = Item { a: punkt(i.a), b: punkt(i.b), ..i.clone() };
    if gespiegelt {
        match i.kind {
            Kind::Wall => std::mem::swap(&mut n.a, &mut n.b),
            Kind::Door => n.back_swing = !n.back_swing,
            _ => {}
        }
    }
    n
}
/// Legt eine Öffnung genau auf die Wandachse. Breite und Drehsinn bleiben.
pub(super) fn auf_achse(o: &mut Item, wand: &Item) {
    let (m, w) = (o.opening_center(wand), o.a.dist(o.b));
    o.set_opening_span(wand, m, w);
}
/// Läuft die Wand im Projekt gegen die Richtung aus dem Typ?
pub(super) fn gegenlaeufig(lage: &Lage, wand_typ: &Item, wand: &Item) -> bool {
    let soll = abbilden(wand_typ, lage.gespiegelt, |p| lage.punkt(p));
    skalar(richtung(&soll), richtung(wand)) < 0.
}
/// Felder des Bodenaufbaus in [`Spec`]. Sie gehören zum Geschoss.
pub(super) const BODEN: std::ops::RangeInclusive<usize> = 11..=14;
/// Aufbau ohne Angaben, die zum Geschoss oder zu anderen Öffnungen gehören.
fn reiner_aufbau(s: &Spec) -> Spec {
    let mut s = s.clone();
    s.lintels = None;
    let leer = Spec::default();
    for k in BODEN {
        *s.value(k) = leer.get(k);
    }
    s
}

impl Blick<'_> {
    /// Bauteil `id` aus Geschoss `ix` in den Koordinaten des Typs. `teil` ist
    /// das entsprechende Teil des Typs, solange es schon eines gibt.
    pub fn bauteil(self, ix: usize, typ: &Typ, lage: &Lage, id: u32, teil: Option<&Bauteil>) -> Option<Bauteil> {
        let doc = plan(self.d, self.b, ix);
        let i = finde(doc, id)?;
        let mut n = abbilden(i, lage.gespiegelt, |p| lage.zurueck(p));
        (n.id, n.host) = teil.map_or((0, 0), |t| (t.item.id, t.item.host));
        if let (Kind::Wall, Some(hier), Some(dort)) = (i.kind, lichte(self.b, ix), typ.lichte) {
            let bis_decke = teil.is_none_or(|t| (t.item.height - dort).abs() <= TOL);
            if bis_decke && (i.height - hier).abs() <= TOL {
                n.height = dort;
            }
        }
        let mut ausstattung = self.b.oeffnungen.zu(id).cloned();
        let mut sturz = None;
        if i.kind.is_opening() {
            let wirt = teil.and_then(|t| typ.wirt(t));
            if let Some(w) = wirt {
                auf_achse(&mut n, w);
            }
            if let Some(a) = &mut ausstattung {
                if lage.gespiegelt {
                    teilung_spiegeln(a, i.kind == Kind::Door);
                }
                if wirt.zip(finde(doc, i.host)).is_some_and(|(t, w)| gegenlaeufig(lage, t, w)) {
                    a.aussen = a.aussen.andere();
                }
            }
            let vorgabe = self.b.walls.get(&i.host).and_then(|s| s.lintels.as_ref()?.get(&id).copied());
            sturz = vorgabe.map(|mm| Sturz { mm });
        }
        let glaswand = self.b.glaswaende.zu(id).filter(|_| i.kind == Kind::Wall);
        let aufbau = if i.kind == Kind::Wall { self.b.walls.get(&id) } else { self.b.windows.get(&id) };
        Some(Bauteil {
            item: n,
            aufbau: aufbau.map(reiner_aufbau),
            ausstattung,
            freiraum: self.b.freiraeume.zu(id).cloned(),
            wandfuss: self.b.feet.get(&id).copied(),
            bauteiltyp: self.b.types.zuordnung(id).map(|(nummer, lokal)| Typbezug { nummer, lokal }),
            sturz,
            wirt: teil.and_then(|t| t.wirt),
            kreis: self.b.tech.kreis(id, |p| lage.zurueck(p), lage.quer()),
            glaswand: glaswand.map(|g| if lage.gespiegelt { g.gespiegelt() } else { g.clone() }),
        })
    }
    pub fn moebel(self, lage: &Lage, id: &str) -> Option<Piece> {
        let m = self.b.volumes.furniture.iter().find(|m| m.id == id)?;
        let winkel = lage.moebelwinkel_zurueck(m.winkel());
        let m = m.an_stelle(String::new(), String::new(), lage.zurueck(m.mitte()), winkel);
        Some(if lage.gespiegelt { m.gespiegelt() } else { m })
    }
    /// `nummer` ordnet eine Wand des Projekts ihrem Teil im Typ zu.
    pub fn ausbau(self, lage: &Lage, id: u32, nummer: impl Fn(u32) -> Option<u32>) -> Option<Ausbauteil> {
        let a = self.b.ausbau.get(id)?;
        let ort = match &a.ort {
            Ort::Raum { punkt } => Ort::Raum { punkt: lage.zurueck(*punkt) },
            Ort::Bereich { kontur } => Ort::Bereich { kontur: kontur.iter().map(|p| lage.zurueck(*p)).collect() },
        };
        let mut waende: Vec<u32> = a.waende.iter().filter_map(|w| nummer(*w)).collect();
        waende.sort_unstable();
        let revision = a.revision.iter().map(|r| Revision { punkt: lage.zurueck(r.punkt), mass: r.mass }).collect();
        let verlegung = a.verlegung.as_ref().map(|v| v.bewegt(|p| lage.zurueck(p), |w| lage.grad_zurueck(w)));
        Some(Ausbauteil { typ: a.typ.clone(), ort, waende, hoehe: a.hoehe, feld: a.feld, revision, verlegung })
    }
    /// Aktueller Stand eines Teils. `None`, wenn es im Projekt fehlt.
    pub fn teil(self, rt: &Raumtypen, typ: &Typ, v: &Vorkommen, ix: usize, nr: u32) -> Option<Teil> {
        let soll = typ.teile.get(&nr)?;
        match (&v.teile.get(&nr)?.ziel, soll) {
            (Ziel::Bauteil(id), Teil::Bauteil(t)) => {
                let b = self.bauteil(ix, typ, &v.lage, *id, Some(t))?;
                (b.item.kind == t.item.kind).then(|| Teil::Bauteil(Box::new(b)))
            }
            (Ziel::Moebel(id), Teil::Moebel(_)) => self.moebel(&v.lage, id).map(|m| Teil::Moebel(Box::new(m))),
            (Ziel::Ausbau(id), Teil::Ausbau(_)) => {
                self.ausbau(&v.lage, *id, |w| v.nummer(&Ziel::Bauteil(w))).map(|a| Teil::Ausbau(Box::new(a)))
            }
            (Ziel::Raum(id), Teil::Raum(_)) => {
                let raum = rt.vorkommen.get(id)?;
                self.raumteil(rt, &v.lage, raum).map(|r| Teil::Raum(Box::new(r)))
            }
            (ziel, _) => {
                let teil = self.weiteres(ix, &v.lage, ziel, |z| v.nummer(z))?;
                (std::mem::discriminant(&teil) == std::mem::discriminant(soll)).then_some(teil)
            }
        }
    }
    /// Ein Raumvorkommen als Teil eines Geschosstyps, mit seinen Abweichungen.
    pub fn raumteil(self, rt: &Raumtypen, aussen: &Lage, raum: &Vorkommen) -> Option<Raumteil> {
        let typ = rt.typen.get(&raum.typ)?;
        let ix = ebene(self.b, &raum.geschoss)?;
        let mut eigen = BTreeMap::new();
        for (nr, b) in raum.teile.iter().filter(|(_, b)| !b.eigen.is_empty()) {
            let teil = if b.eigen.contains(&Feld::Entfernt) { None } else { self.teil(rt, typ, raum, ix, *nr) };
            eigen.insert(*nr, Eigen { felder: b.eigen.clone(), teil });
        }
        Some(Raumteil { typ: raum.typ, name: raum.name.clone(), lage: aussen.innen(&raum.lage), eigen })
    }
}

fn weit(a: f64, b: f64) -> bool {
    (a - b).abs() > TOL
}
fn winkel_gleich(a: f64, b: f64) -> bool {
    let d = (a - b).rem_euclid(std::f64::consts::TAU);
    d.min(std::f64::consts::TAU - d) <= 1e-6
}
fn ort_gleich(a: &Ort, b: &Ort) -> bool {
    match (a, b) {
        (Ort::Raum { punkt: p }, Ort::Raum { punkt: q }) => p.dist(*q) <= TOL,
        (Ort::Bereich { kontur: p }, Ort::Bereich { kontur: q }) => {
            p.len() == q.len() && p.iter().zip(q).all(|(p, q)| p.dist(*q) <= TOL)
        }
        _ => false,
    }
}

/// Felder von Stützen, Trägern, Treppen, Schächten und Leitungen.
const WEITERE: [Feld; 3] = [Feld::Lage, Feld::Hoehe, Feld::Ausfuehrung];

/// Felder, in denen sich zwei Stände desselben Teils unterscheiden.
pub(super) fn unterschiede(soll: &Teil, ist: &Teil) -> Felder {
    let mut f = Felder::new();
    let mut merke = |ja: bool, feld: Feld| {
        if ja {
            f.insert(feld);
        }
    };
    match (soll, ist) {
        (Teil::Bauteil(s), Teil::Bauteil(i)) => {
            let (a, b) = (&s.item, &i.item);
            if a.kind.is_opening() {
                merke(mitte(a).dist(mitte(b)) > TOL, Feld::Lage);
                merke(weit(a.a.dist(a.b), b.a.dist(b.b)), Feld::Breite);
                merke(weit(a.sill, b.sill), Feld::Bruestung);
                let gedreht = skalar(richtung(a), richtung(b)) < 0.;
                merke(a.kind == Kind::Door && (gedreht || a.back_swing != b.back_swing), Feld::Anschlag);
                merke(s.ausstattung != i.ausstattung, Feld::Ausstattung);
                merke(s.freiraum != i.freiraum, Feld::Freiraum);
                merke(s.sturz != i.sturz, Feld::Sturz);
            } else {
                merke(a.a.dist(b.a) > TOL || a.b.dist(b.b) > TOL, Feld::Lage);
                merke(weit(a.thick, b.thick), Feld::Dicke);
                merke(s.wandfuss != i.wandfuss, Feld::Wandfuss);
                let gleich = match (&s.kreis, &i.kreis) {
                    (Some(a), Some(b)) => a.gleich(b),
                    (a, b) => a.is_none() && b.is_none(),
                };
                merke(!gleich, Feld::Ausfuehrung);
                let gleich = match (&s.glaswand, &i.glaswand) {
                    (Some(a), Some(b)) => a.gleich(b),
                    (a, b) => a.is_none() && b.is_none(),
                };
                merke(!gleich, Feld::Glasraster);
            }
            merke(weit(a.height, b.height), Feld::Hoehe);
            merke(s.aufbau != i.aufbau, Feld::Aufbau);
            let nummer = |b: &Bauteil| b.bauteiltyp.map(|t| t.nummer);
            merke(nummer(s) != nummer(i), Feld::Bauteiltyp);
        }
        (Teil::Moebel(a), Teil::Moebel(b)) => {
            merke(a.mitte().dist(b.mitte()) > TOL || !winkel_gleich(a.winkel(), b.winkel()), Feld::Lage);
            merke(!a.gleiche_ausfuehrung(b), Feld::Ausfuehrung);
        }
        (Teil::Ausbau(a), Teil::Ausbau(b)) => {
            merke(!ort_gleich(&a.ort, &b.ort) || a.waende != b.waende, Feld::Lage);
            let luke = |(p, q): (&Revision, &Revision)| p.punkt.dist(q.punkt) <= TOL && p.mass == q.mass;
            let gleich = a.revision.len() == b.revision.len() && a.revision.iter().zip(&b.revision).all(luke);
            let verlegt = match (&a.verlegung, &b.verlegung) {
                (Some(p), Some(q)) => p.gleich(q),
                (p, q) => p.is_none() && q.is_none(),
            };
            merke(a.typ != b.typ || a.hoehe != b.hoehe || a.feld != b.feld || !gleich || !verlegt, Feld::Ausfuehrung);
        }
        // Abweichungen in einem enthaltenen Raum stehen an diesem Raum.
        (Teil::Raum(a), Teil::Raum(b)) => merke(!a.lage.gleich(&b.lage), Feld::Lage),
        _ => {
            for (ja, feld) in super::weitere::anders(soll, ist).into_iter().zip(WEITERE) {
                merke(ja, feld);
            }
        }
    }
    f
}

/// Teil des Typs, in dem die Felder aus `eigen` den Wert des Vorkommens haben.
pub(super) fn mischen(typ: &Teil, ist: Option<&Teil>, eigen: &Felder) -> Teil {
    let mut n = typ.clone();
    let Some(ist) = ist else { return n };
    let hat = |f: Feld| eigen.contains(&f);
    match (&mut n, ist) {
        (Teil::Bauteil(n), Teil::Bauteil(i)) => {
            if n.item.kind.is_opening() {
                let von = |f: Feld| if hat(f) { i.item.clone() } else { n.item.clone() };
                let (m, b, r) = (mitte(&von(Feld::Lage)), von(Feld::Breite), von(Feld::Anschlag));
                let halb = richtung(&r) * (b.a.dist(b.b) * 0.5);
                (n.item.a, n.item.b) = (m - halb, m + halb);
                n.item.back_swing = r.back_swing;
            } else if hat(Feld::Lage) {
                (n.item.a, n.item.b) = (i.item.a, i.item.b);
            }
            if hat(Feld::Hoehe) {
                n.item.height = i.item.height;
            }
            if hat(Feld::Bruestung) {
                n.item.sill = i.item.sill;
            }
            if hat(Feld::Dicke) {
                n.item.thick = i.item.thick;
            }
            if hat(Feld::Aufbau) {
                n.aufbau.clone_from(&i.aufbau);
            }
            if hat(Feld::Ausstattung) {
                n.ausstattung.clone_from(&i.ausstattung);
            }
            if hat(Feld::Freiraum) {
                n.freiraum.clone_from(&i.freiraum);
            }
            if hat(Feld::Sturz) {
                n.sturz = i.sturz;
            }
            if hat(Feld::Wandfuss) {
                n.wandfuss = i.wandfuss;
            }
            if hat(Feld::Ausfuehrung) {
                n.kreis.clone_from(&i.kreis);
            }
            if hat(Feld::Bauteiltyp) {
                n.bauteiltyp = i.bauteiltyp;
            } else if let (Some(t), Some(j)) = (&mut n.bauteiltyp, i.bauteiltyp) {
                // Ein bewusst gehaltenes Maß bleibt es auch gegenüber dem Bauteiltyp.
                if t.nummer == j.nummer {
                    t.lokal |= j.lokal & lokale_masse(typ, eigen);
                }
            }
            if hat(Feld::Glasraster) {
                n.glaswand.clone_from(&i.glaswand);
            }
            // Eine Wand trägt entweder ein Glasraster oder Schichten. Was im
            // Vorkommen abweicht, geht vor.
            if n.glaswand.is_some() && (n.aufbau.is_some() || n.bauteiltyp.is_some()) {
                if hat(Feld::Glasraster) {
                    (n.aufbau, n.bauteiltyp) = (None, None);
                } else {
                    n.glaswand = None;
                }
            }
        }
        (Teil::Moebel(n), Teil::Moebel(i)) => {
            let ort = if hat(Feld::Lage) { i.as_ref() } else { n.as_ref() };
            let art = if hat(Feld::Ausfuehrung) { i.as_ref() } else { n.as_ref() };
            let neu = art.an_stelle(String::new(), String::new(), ort.mitte(), ort.winkel());
            **n = neu;
        }
        (Teil::Ausbau(n), Teil::Ausbau(i)) => {
            if hat(Feld::Lage) {
                n.ort.clone_from(&i.ort);
                n.waende.clone_from(&i.waende);
            }
            if hat(Feld::Ausfuehrung) {
                n.typ.clone_from(&i.typ);
                (n.hoehe, n.feld) = (i.hoehe, i.feld);
                n.revision.clone_from(&i.revision);
                n.verlegung.clone_from(&i.verlegung);
            }
        }
        (Teil::Raum(n), Teil::Raum(i)) => {
            if hat(Feld::Lage) {
                n.lage = i.lage;
            }
        }
        (n, i) => super::weitere::mischen(n, i, WEITERE.map(hat)),
    }
    n
}
/// Bits der Bauteiltypen: 1 Breite oder Dicke mit Aufbau, 2 Höhe, 4 Brüstung.
pub(super) fn lokale_masse(teil: &Teil, felder: &Felder) -> u8 {
    let mut bits = 0;
    for f in felder {
        bits |= match f {
            Feld::Breite | Feld::Dicke => 1,
            Feld::Aufbau if teil.wand() => 1,
            Feld::Hoehe => 2,
            Feld::Bruestung => 4,
            _ => 0,
        };
    }
    bits
}
