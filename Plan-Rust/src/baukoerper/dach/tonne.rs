//! BIM-36 · Das Tonnendach als Kreisbogen.
//!
//! Die ebenen Streifen aus `formen.rs` bleiben die Dachkörper im Projekt. An
//! ihnen hängen Kennungen, Öffnungen und Wandanschlüsse. Alles, was gemessen
//! oder gezeichnet wird, kommt aus dem Bogen in dieser Datei:
//!
//! * Flächen, Rauminhalt und Ortgang aus geschlossenen Formeln,
//! * Schnitt, 3D, Wandköpfe und Ansicht aus [`FEIN`] Sehnen je Streifen,
//! * IFC aus dem Bogen selbst, siehe `ifc/tonnendach.rs`.
//!
//! Vor der Außenwand läuft das Dach geradeaus weiter, mit der Neigung an der
//! Traufe. Der unterste Streifen ist dort etwas flacher. Er bleibt trotzdem der
//! Körper dieses Stücks, damit alle Kennungen gleich bleiben.
//!
//! Die Dachdicke steht wie bei allen Dächern senkrecht zur Dachhaut und die
//! Unterseite liegt um Dicke / cos der Neigung lotrecht darunter. Damit ist das
//! Volumen genau Dachfläche mal Dicke.
use super::flaechen::{ccw, clip, innen, laengen, signed, Ebene, Flaeche, Linie};
use super::formen::dot;
use super::*;
use crate::baukoerper::{Face, Span};

/// Sehnen je Streifen für alles, was gezeichnet wird. Mit 8 Streifen je Seite
/// sind es 64 über dem ganzen Bogen.
pub(super) const FEIN: usize = 4;
const EPS: f64 = 1e-9;

/// Kreisbogen über einer Traufe. Wege zählen waagerecht ab der Traufflucht ins
/// Dach, davor sind sie negativ.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bogen {
    /// Punkt der Traufflucht und Richtung ins Dach.
    pub a: Pt,
    pub m: Pt,
    /// Halbe Breite zwischen den Traufen.
    pub halb: f64,
    pub radius: f64,
    /// Neigung an der Traufe, im Bogenmaß.
    winkel: f64,
    /// Höhe der Traufe über dem Bezugsgeschoss.
    traufe: f64,
    /// Dachdicke senkrecht zur Dachhaut.
    dicke: f64,
}

impl Bogen {
    pub fn weg(&self, p: Pt) -> f64 {
        dot(p - self.a, self.m)
    }
    /// Abstand vom Scheitel, im Dach immer negativ oder null.
    fn x(&self, weg: f64) -> f64 {
        (weg - self.halb).clamp(-self.halb, 0.)
    }
    /// Steigung der Dachhaut je Meter.
    fn steigung(&self, weg: f64) -> f64 {
        let x = self.x(weg);
        if weg <= 0. { self.winkel.tan() } else { -x / (self.radius.powi(2) - x * x).sqrt() }
    }
    /// Dachhaut über dem Bezugsgeschoss.
    pub fn oben(&self, weg: f64) -> f64 {
        if weg <= 0. {
            return self.traufe + weg * self.winkel.tan();
        }
        self.traufe + (self.radius.powi(2) - self.x(weg).powi(2)).sqrt() - self.radius * self.winkel.cos()
    }
    /// Unterseite des Dachs über dem Bezugsgeschoss.
    pub fn unten(&self, weg: f64) -> f64 {
        self.oben(weg) - self.dicke * (1. + self.steigung(weg).powi(2)).sqrt()
    }
    pub fn stich(&self) -> f64 {
        self.radius * (1. - self.winkel.cos())
    }
    /// Ebene durch zwei Höhen an den Wegen `von` und `bis`.
    fn ebene(&self, von: (f64, f64), bis: (f64, f64)) -> Ebene {
        self.gerade(von, (bis.1 - von.1) / (bis.0 - von.0))
    }
    fn gerade(&self, (weg, z): (f64, f64), s: f64) -> Ebene {
        Ebene { gx: s * self.m.x, gy: s * self.m.y, c: z - s * (weg + dot(self.a, self.m)) }
    }
    /// Ebene, die den Bogen über `p` berührt. Darin liegt ein Dachfenster. Am
    /// Scheitel bleibt ein Hauch Gefälle, damit bergauf eine Richtung hat.
    pub fn tangente(&self, p: Pt) -> Ebene {
        let w = self.weg(p);
        self.gerade((w, self.oben(w)), self.steigung(w).max(1e-6))
    }
    /// Weg auf der Dachhaut ab dem Scheitel, bergauf positiv. Abgewickelt sind
    /// Abstände auf dem Bogen genau, auch über den Scheitel hinweg.
    pub fn abwicklung(&self, p: Pt) -> f64 {
        let x = self.weg(p) - self.halb;
        let rand = (x.abs() - self.halb).max(0.) / self.winkel.cos();
        x.signum() * (self.radius * (x.abs().min(self.halb) / self.radius).asin() + rand)
    }
    /// Wege der Sehnenecken von der Traufe bis zum Scheitel.
    pub fn ecken(&self, zahl: usize) -> Vec<f64> {
        let weg = |i: usize| match i {
            0 => 0.,
            _ => self.halb - self.radius * (self.winkel * (1. - i as f64 / zahl as f64)).sin(),
        };
        (0..=zahl).map(weg).collect()
    }
    /// Halbebene vor dem Weg `w`, dort ist die Funktion ≤ 0.
    fn vor(&self, w: f64) -> Ebene {
        Ebene { gx: self.m.x, gy: self.m.y, c: -dot(self.a, self.m) - w }
    }
    fn nach(&self, w: f64) -> Ebene {
        let e = self.vor(w);
        Ebene { gx: -e.gx, gy: -e.gy, c: -e.c }
    }
    /// Integral einer Funktion, die nur vom Abstand zum Scheitel abhängt, über
    /// einem Vieleck. `g` ist ihre erste und `gg` ihre zweite Stammfunktion.
    fn integral(&self, ring: &[Pt], g: impl Fn(f64) -> f64, gg: impl Fn(f64) -> f64) -> f64 {
        let quer = Pt::new(-self.m.y, self.m.x);
        let lage = |p: Pt| (self.x(self.weg(p)), dot(p - self.a, quer));
        let n = ring.len();
        let summe: f64 = (0..n)
            .map(|i| {
                let ((x0, s0), (x1, s1)) = (lage(ring[i]), lage(ring[(i + 1) % n]));
                let mittel = if (x1 - x0).abs() < 1e-6 { g((x0 + x1) * 0.5) } else { (gg(x1) - gg(x0)) / (x1 - x0) };
                (s1 - s0) * mittel
            })
            .sum();
        summe.abs()
    }
    /// Wahre Dachfläche über einem Vieleck auf dieser Seite des Scheitels.
    pub fn flaeche(&self, ring: &[Pt]) -> f64 {
        let r = self.radius;
        let g = |x: f64| r * (x / r).asin();
        let gg = |x: f64| r * (x * (x / r).asin() + (r * r - x * x).sqrt());
        signed(&clip(ring, self.vor(0.))).abs() / self.winkel.cos() + self.integral(&clip(ring, self.nach(0.)), g, gg)
    }
    /// Rauminhalt zwischen Traufhöhe und Dachhaut. Vor der Außenwand zählt
    /// nichts.
    pub fn inhalt(&self, ring: &[Pt]) -> f64 {
        let (r, h) = (self.radius, self.radius * self.winkel.cos());
        let w = |x: f64| (r * r - x * x).sqrt();
        let g = |x: f64| 0.5 * (x * w(x) + r * r * (x / r).asin()) - h * x;
        let gg = |x: f64| -w(x).powi(3) / 6. + 0.5 * r * r * (x * (x / r).asin() + w(x)) - h * x * x * 0.5;
        self.integral(&clip(ring, self.nach(0.)), g, gg)
    }
    /// Wahre Länge der Dachhaut über der Strecke a → b.
    fn laenge(&self, l: &Linie) -> f64 {
        let (u, v) = (self.weg(l.a), self.weg(l.b));
        let (u, v) = (u.min(v), u.max(v));
        if v - u < EPS {
            return l.laenge();
        }
        // Seitlicher Versatz je Meter Weg, null quer zur Traufe.
        let quer = (l.a.dist(l.b).powi(2) - (v - u).powi(2)).max(0.) / (v - u).powi(2);
        let gerade = (v.min(0.) - u.min(0.)) * (1. + quer + self.winkel.tan().powi(2)).sqrt();
        // Quer zur Traufe ist der Bogen genau Radius mal Winkel. An einem
        // schrägen Giebel gilt die Simpsonregel über dem kurzen Streifen.
        let r = self.radius;
        let (p, q) = ((self.x(u) / r).asin(), (self.x(v) / r).asin());
        let f = |w: f64| r * (1. + quer * w.cos().powi(2)).sqrt();
        gerade + (q - p) / 6. * (f(p) + 4. * f((p + q) * 0.5) + f(q))
    }
}

/// Dachteil eines Tonnendachs. Es besteht immer aus genau einem Teil.
fn teil(d: &Dach) -> Option<&Teil> {
    match &d.teile[..] {
        [t] if t.gebogen() => Some(t),
        _ => None,
    }
}
fn ueber(d: &Dach, t: &Teil, kante: usize) -> Bogen {
    let (a, _, m) = t.umrisskante(kante);
    let (halb, winkel) = (t.breite(kante) * 0.5, t.neigung.to_radians());
    Bogen { a, m, halb, radius: halb / winkel.sin(), winkel, traufe: d.traufe, dicke: d.dachtyp().dicke() }
}
/// Bogen über der Traufe, zu der die Dachebene `kante` gehört.
pub(crate) fn bogen(d: &Dach, kante: usize) -> Option<Bogen> {
    teil(d).map(|t| ueber(d, t, t.basis(kante)))
}
/// Bogen auf der Seite, auf der `p` liegt.
pub(crate) fn bogen_an(d: &Dach, p: Pt) -> Option<Bogen> {
    seiten(d, teil(d)?).map(|x| x.1).min_by(|x, y| x.weg(p).total_cmp(&y.weg(p)))
}
/// Beide Seiten des Dachs mit ihrer Umrisskante.
fn seiten<'a>(d: &'a Dach, t: &'a Teil) -> impl Iterator<Item = (usize, Bogen)> + 'a {
    (0..t.ring.len()).filter(move |k| t.kanten[*k] == Kante::Traufe).map(move |k| (k, ueber(d, t, k)))
}
/// Wahre Fläche der Dachhaut über einem Vieleck, das über den Scheitel reichen
/// darf.
pub(crate) fn hautflaeche(d: &Dach, ring: &[Pt]) -> Option<f64> {
    Some(seiten(d, teil(d)?).map(|(_, b)| b.flaeche(&clip(ring, b.vor(b.halb)))).sum())
}
/// So tief liegt der Bogen unter der Ebene, die ihn über `ort` berührt, höchstens
/// über dem Umriss `ring`. Dachhaut und Unterseite zählen.
pub(crate) fn woelbung(d: &Dach, ort: Pt, ring: &[Pt]) -> f64 {
    let Some(b) = bogen_an(d, ort) else { return 0. };
    let e = b.tangente(ort);
    let dicke = b.oben(b.weg(ort)) - b.unten(b.weg(ort));
    let tief = |p: &Pt| {
        let Some(b) = bogen_an(d, *p) else { return 0. };
        let w = b.weg(*p);
        (e.at(*p) - b.oben(w)).max(e.at(*p) - dicke - b.unten(w))
    };
    ring.iter().map(tief).fold(0., f64::max)
}
fn mitte(ring: &[Pt]) -> Pt {
    ring.iter().fold(Pt::default(), |s, p| s + *p) * (1. / ring.len().max(1) as f64)
}

/// Ebenes Stück der gezeichneten Dachhaut mit seiner Unterseite.
#[derive(Clone, Debug)]
pub(crate) struct Stueck {
    /// Nummer der Dachfläche, zu der das Stück gehört.
    pub flaeche: usize,
    pub ring: Vec<Pt>,
    pub oben: Ebene,
    pub unten: Ebene,
    /// 0 an der einen Traufe, 1 an der anderen. Bestimmt die Farbe in 3D.
    ton: f64,
}
/// Dachhaut des Tonnendachs in feinen Sehnen. `None` bei jeder anderen Form.
pub(crate) fn stuecke(d: &Dach, f: &[Flaeche]) -> Option<Vec<Stueck>> {
    let t = teil(d)?;
    let streifen = t.streifen()?;
    let mut out = Vec::new();
    for (i, x) in f.iter().enumerate() {
        let b = ueber(d, t, t.basis(x.kante));
        // Dieselben zwei Farben wie an den ebenen Dachflächen, dazwischen läuft
        // der Ton über den Bogen.
        let seite = if b.m.x > 1e-12 || (b.m.x.abs() <= 1e-12 && b.m.y > 0.) { -1. } else { 1. };
        let ton = |w: f64| 0.5 - seite * 0.5 * b.x(w) / b.halb;
        let stufe = t.stufe(x.kante);
        if stufe == 0 {
            // Überstand vor der Außenwand.
            let ring = clip(&x.ring, b.vor(0.));
            if ring.len() > 2 {
                let s = b.steigung(0.);
                let (oben, unten) = (b.gerade((0., b.oben(0.)), s), b.gerade((0., b.unten(0.)), s));
                out.push(Stueck { flaeche: i, ring, oben, unten, ton: ton(0.) });
            }
        }
        let ecken = b.ecken(streifen * FEIN);
        for j in 0..FEIN {
            let (u, v) = (ecken[stufe * FEIN + j], ecken[stufe * FEIN + j + 1]);
            let mut ring = x.ring.clone();
            // Am oberen Ende des Streifens gilt seine eigene Kante.
            if j > 0 || stufe == 0 {
                ring = clip(&ring, b.nach(u));
            }
            if j + 1 < FEIN {
                ring = clip(&ring, b.vor(v));
            }
            if ring.len() > 2 {
                let ebene = |z: fn(&Bogen, f64) -> f64| b.ebene((u, z(&b, u)), (v, z(&b, v)));
                out.push(Stueck { flaeche: i, ring, oben: ebene(Bogen::oben), unten: ebene(Bogen::unten), ton: ton((u + v) * 0.5) });
            }
        }
    }
    Some(out)
}

impl Dach {
    /// Wahre Fläche einer Dachfläche. Am Tonnendach zählt der Bogen darüber.
    pub(crate) fn dachflaeche(&self, x: &Flaeche) -> f64 {
        bogen(self, x.kante).map_or_else(|| x.dachflaeche(), |b| b.flaeche(&x.ring))
    }
    /// Dachflächen für Höhen im Dachraum, am Tonnendach in feinen Sehnen.
    pub(crate) fn feinflaechen(&self) -> R<Vec<Flaeche>> {
        let f = self.flaechen()?;
        let Some(s) = stuecke(self, &f) else { return Ok(f) };
        let fein = |s: Stueck| {
            let neigung = s.oben.steigung().dist(Pt::default()).atan().to_degrees();
            Flaeche { teil: f[s.flaeche].teil, kante: f[s.flaeche].kante, ebene: s.oben, neigung, ring: s.ring }
        };
        Ok(s.into_iter().map(fein).collect())
    }
    /// Dachflächen für Listen: Teil und Kante, Neigung und Umrisse. Am
    /// Tonnendach eine je Traufe mit der Neigung dort, sonst eine je Ebene.
    pub(crate) fn flaechenliste(&self, f: &[Flaeche]) -> Vec<((usize, usize), f64, Vec<Vec<Pt>>)> {
        let Some(t) = teil(self) else {
            let eintrag = |(k, ix): ((usize, usize), Vec<usize>)| {
                (k, f[ix[0]].neigung, ix.iter().map(|i| f[*i].ring.clone()).collect())
            };
            return Self::teilflaechen(f).into_iter().map(eintrag).collect();
        };
        let aussen = t.aussen(self.randmass()).unwrap_or_default();
        seiten(self, t).map(|(k, b)| ((0, k), t.neigung, vec![clip(&aussen, b.vor(b.halb))])).collect()
    }
    /// Dachlinien mit ihren wahren Längen. Der Ortgang folgt dem Bogen.
    pub(super) fn wahre_laengen(&self, linien: &[Linie]) -> Vec<(Linienart, f64)> {
        let mut summen = laengen(linien);
        for (art, summe) in summen.iter_mut().filter(|(art, _)| teil(self).is_some() && *art == Linienart::Ortgang) {
            let hier = linien.iter().filter(|l| l.art == *art);
            *summe = hier.filter_map(|l| Some(bogen_an(self, (l.a + l.b) * 0.5)?.laenge(l))).sum();
        }
        summen
    }
}

/// Dach, zu dem ein Dachkörper gehört, wenn es ein Tonnendach ist.
fn dach_von<'a>(b: &'a Book, v: &Body) -> Option<&'a Dach> {
    if v.kind != BodyKind::Roof {
        return None;
    }
    daecher(b).iter().find(|d| d.form == Form::Tonne && d.flaechen.contains(&v.id) && teil(d).is_some())
}
/// Tonnendach, das dieser Dachkörper als erster vertritt. Es erscheint in 3D,
/// Schnitt und IFC einmal als Ganzes. `Some(None)` gilt für die übrigen
/// Streifen, `None` für jeden anderen Körper.
pub(crate) fn ganzes<'a>(b: &'a Book, v: &Body) -> Option<Option<&'a Dach>> {
    let d = dach_von(b, v)?;
    Some((d.flaechen.first() == Some(&v.id)).then_some(d))
}
/// Dachfläche und Öffnungen eines Streifens nach dem Bogen.
pub(super) fn masse(b: &Book, v: &Body) -> Option<(f64, f64)> {
    let bogen = bogen_an(dach_von(b, v)?, mitte(&v.ring))?;
    Some((bogen.flaeche(&v.ring), v.cuts.iter().map(|c| bogen.flaeche(&c.rand())).sum()))
}

/// Eine Dachfläche des Tonnendachs: alles über einer Traufe.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bogenflaeche {
    /// Kennung des untersten Streifens. Sie bleibt bei jeder Änderung gleich.
    pub id: String,
    pub name: String,
    pub neigung: f64,
    pub radius: f64,
    /// Unterkante der Dachhaut über dem Bezugsgeschoss.
    pub unten: f64,
    pub brutto: f64,
    pub abzug: f64,
}
/// Dachflächen eines Tonnendachs, eine je Traufe. Sonst leer.
pub(crate) fn dachflaechen(b: &Book, d: &Dach) -> Vec<Bogenflaeche> {
    let Some(t) = teil(d) else { return Vec::new() };
    let koerper: Vec<&Body> = d.flaechen.iter().filter_map(|id| b.volumes.bodies.iter().find(|v| v.id == *id)).collect();
    seiten(d, t)
        .filter_map(|(k, bogen)| {
            let hier: Vec<&&Body> = koerper.iter().filter(|v| bogen.weg(mitte(&v.ring)) < bogen.halb).collect();
            let unten = hier.iter().flat_map(|v| &v.ring).map(|p| bogen.oben(bogen.weg(*p))).fold(f64::MAX, f64::min);
            let (brutto, abzug) = hier.iter().filter_map(|v| masse(b, v)).fold((0., 0.), |s, m| (s.0 + m.0, s.1 + m.1));
            Some(Bogenflaeche {
                id: hier.first()?.id.clone(),
                name: format!("{} · {}", d.name, d.teilname((0, k))),
                neigung: t.neigung,
                radius: bogen.radius,
                unten,
                brutto,
                abzug,
            })
        })
        .collect()
}
/// Zeile der Mengenliste für einen Dachkörper. `Some(None)` gilt für Streifen,
/// die schon in der Zeile ihrer Dachfläche stecken.
pub(crate) fn mengenzeile(b: &Book, v: &Body) -> Option<Option<Bogenflaeche>> {
    let d = dach_von(b, v)?;
    Some(dachflaechen(b, d).into_iter().find(|f| f.id == v.id))
}

/// Öffnungen im Tonnendach als ganze Umrisse, nicht je Streifen.
fn loecher(b: &Book, d: &Dach) -> Vec<Vec<Pt>> {
    let alle = crate::dacheinbau::umrisse(b, &d.id);
    alle.into_iter().filter(|u| u.gueltig).map(|u| ccw(u.ring)).collect()
}

/// Geschnittenes Stück der Dachhaut entlang der Schnittlinie.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Schnittstueck {
    pub x: [f64; 2],
    pub oben: [f64; 2],
    pub unten: [f64; 2],
}
/// Schnitt durch das ganze Tonnendach, beim ersten seiner Dachkörper. Die
/// Höhen gelten über OK FFB Erdgeschoss.
pub(crate) fn schnitt(b: &Book, v: &Body, a: Pt, e: Pt) -> Option<Vec<Schnittstueck>> {
    let Some(d) = ganzes(b, v)? else { return Some(Vec::new()) };
    let len = a.dist(e);
    let s = d.flaechen().ok().and_then(|f| stuecke(d, &f)).filter(|_| len > EPS);
    let Some(s) = s else { return Some(Vec::new()) };
    let z = wand::hoehe_von(b, wand::ebene_von(b, d).unwrap_or(0));
    let r = (e - a) * (1. / len);
    // Was die Öffnungen von der Schnittlinie wegnehmen.
    let offen: Vec<(f64, f64)> = loecher(b, d).iter().flat_map(|l| crate::platte::strecken(l, a, e)).collect();
    let mut out = Vec::new();
    for s in &s {
        let mut frei = crate::platte::strecken(&s.ring, a, e);
        for &(u, v) in &offen {
            frei = frei.into_iter().flat_map(|(x, y)| [(x, y.min(u)), (x.max(v), y)]).filter(|(x, y)| y - x > 1e-7).collect();
        }
        for (x, y) in frei {
            let hoehe = |e: Ebene| [x, y].map(|x| z + e.at(a + r * x));
            out.push(Schnittstueck { x: [x, y], oben: hoehe(s.oben), unten: hoehe(s.unten) });
        }
    }
    out.sort_by(|p, q| p.x[0].total_cmp(&q.x[0]));
    Some(out)
}
/// Derselbe Schnitt als allgemeine Körperschnitte mit mittlerer Dicke.
pub(crate) fn spannen(b: &Book, v: &Body, a: Pt, e: Pt) -> Option<Vec<Span>> {
    let span = |s: Schnittstueck| Span {
        x0: s.x[0],
        x1: s.x[1],
        z0: s.oben[0],
        z1: s.oben[1],
        depth: (s.oben[0] - s.unten[0] + s.oben[1] - s.unten[1]) * 0.5,
        base: None,
        kind: BodyKind::Roof,
        wall: false,
    };
    Some(schnitt(b, v, a, e)?.into_iter().map(span).collect())
}

/// Geschlossenes Netz des ganzen Tonnendachs in Höhen über dem Bezugsgeschoss,
/// um `z` gehoben. `loecher` sind konvexe Öffnungen.
pub(crate) fn netz(d: &Dach, loecher: &[Vec<Pt>], z: f64) -> Vec<Face> {
    let Some(s) = d.flaechen().ok().and_then(|f| stuecke(d, &f)) else { return Vec::new() };
    let mut out = Vec::new();
    let mut face = |p: [(Pt, f64); 3], color: [u8; 3]| out.push(Face { points: p.map(|(p, h)| (p, h + z)), color });
    let (hell, dunkel) = ([139., 174., 184.], [112., 147., 162.]);
    for x in &s {
        let farbe = [0, 1, 2].map(|i| (hell[i] + (dunkel[i] - hell[i]) * x.ton).round() as u8);
        let mut teile = vec![x.ring.clone()];
        for l in loecher {
            teile = teile.into_iter().flat_map(|p| wand::ohne(p, l)).collect();
        }
        for p in teile {
            for i in 2..p.len() {
                let [a, b, c] = [p[0], p[i - 1], p[i]];
                face([a, b, c].map(|q| (q, x.oben.at(q))), farbe);
                face([c, b, a].map(|q| (q, x.unten.at(q))), [106, 122, 135]);
            }
        }
    }
    // Ränder außen und an den Öffnungen, geteilt an jeder Sehne.
    let aussen = d.teile[0].aussen(d.randmass()).unwrap_or_default();
    for (ring, loch) in std::iter::once((&aussen, false)).chain(loecher.iter().map(|l| (l, true))) {
        for i in 0..ring.len() {
            let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
            let len = p.dist(q);
            if len < 1e-7 {
                continue;
            }
            let u = (q - p) * (1. / len);
            let mut ts = vec![0., len];
            ts.extend(s.iter().flat_map(|x| crate::platte::strecken(&x.ring, p, q)).flat_map(|(a, b)| [a, b]));
            ts.sort_by(f64::total_cmp);
            ts.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
            // Beide Ringe laufen gegen den Uhrzeigersinn. Das Dach liegt am Rand
            // links davon, an einer Öffnung rechts.
            let ins_dach = Pt::new(-u.y, u.x) * if loch { -1e-5 } else { 1e-5 };
            for w in ts.windows(2) {
                let (a, b) = (p + u * w[0], p + u * w[1]);
                let Some(x) = s.iter().find(|x| innen(&x.ring, (a + b) * 0.5 + ins_dach)) else { continue };
                let (a, b) = if loch { (b, a) } else { (a, b) };
                let [ao, au, bu, bo] = [(a, x.oben.at(a)), (a, x.unten.at(a)), (b, x.unten.at(b)), (b, x.oben.at(b))];
                face([ao, au, bu], [54, 91, 111]);
                face([bu, bo, ao], [54, 91, 111]);
            }
        }
    }
    out
}
/// Netz für 3D, beim ersten Dachkörper des Tonnendachs. `z` hebt das Dach in
/// der auseinandergezogenen Ansicht.
pub(crate) fn netz_im(b: &Book, v: &Body, z: f64) -> Option<Vec<Face>> {
    let Some(d) = ganzes(b, v)? else { return Some(Vec::new()) };
    let hoehe = wand::hoehe_von(b, wand::ebene_von(b, d).unwrap_or(0));
    Some(netz(d, &loecher(b, d), hoehe + z))
}

/// Querschnitt über rechteckigem Dachrand, aus dem IFC einen Körper zieht.
pub(crate) struct Querschnitt {
    /// Dachecke am Beginn der ersten Traufe, in deren Flucht.
    pub ecke: Pt,
    /// Richtung quer über das Dach.
    pub quer: Pt,
    pub laenge: f64,
    /// Dachhaut von Traufe zu Traufe als (Weg, Höhe): Rand, Bogenbeginn,
    /// Bogenmitte, Scheitel, Bogenmitte, Bogenende, Rand.
    pub haut: [(f64, f64); 7],
    /// Unterseite in feinen Sehnen, ebenfalls von Traufe zu Traufe.
    pub unten: Vec<(f64, f64)>,
}
/// `None`, wenn der Dachrand kein Rechteck ist.
pub(crate) fn querschnitt(d: &Dach) -> Option<Querschnitt> {
    let t = teil(d)?;
    let k = t.kanten.iter().position(|k| *k == Kante::Traufe)?;
    let b = ueber(d, t, k);
    let ring = t.aussen(d.randmass()).ok()?;
    let laengs = Pt::new(-b.m.y, b.m.x);
    let spanne = |r: Pt| {
        let v = ring.iter().map(|p| dot(*p - b.a, r));
        v.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
    };
    let ((w0, w1), (s0, s1)) = (spanne(b.m), spanne(laengs));
    if (signed(&ring).abs() - (w1 - w0) * (s1 - s0)).abs() > 1e-6 {
        return None;
    }
    let breite = 2. * b.halb;
    // Die zweite Hälfte spiegelt die erste am Scheitel.
    let hoehe = |w: f64, z: fn(&Bogen, f64) -> f64| (w, z(&b, w.min(breite - w)));
    let viertel = b.halb - b.radius * (b.winkel * 0.5).sin();
    let haut = [w0, 0., viertel, b.halb, breite - viertel, breite, w1].map(|w| hoehe(w, Bogen::oben));
    let links = b.ecken(t.streifen()? * FEIN);
    let rechts = links.iter().rev().skip(1).map(|w| breite - w);
    let mut wege: Vec<f64> = std::iter::once(w0).chain(links.iter().copied()).chain(rechts).chain([w1]).collect();
    wege.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    let unten = wege.into_iter().map(|w| hoehe(w, Bogen::unten)).collect();
    Some(Querschnitt { ecke: b.a + laengs * s0, quer: b.m, laenge: s1 - s0, haut, unten })
}
