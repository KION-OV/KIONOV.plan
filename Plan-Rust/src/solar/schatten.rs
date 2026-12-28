//! Besonnung der Module, rein geometrisch.
//!
//! An drei Tagen, Wintersonnenwende, Tagundnachtgleiche und Sommersonnenwende,
//! läuft die Sonne in Schritten von 15 Minuten wahrer Ortszeit über das Dach.
//! Gezählt wird, wie lange mindestens einer von fünf Punkten eines Moduls im
//! Schatten liegt, obwohl die Sonne vor dem Modul steht. Schatten werfen
//! Attika, Gauben, andere Dachflächen und Dächer mit dem Geschoss darunter,
//! aufgeständerte Modulreihen und die Umgebung aus dem Standortmodell.
//!
//! Sonnenstände unter 5° zählen nicht, dort überwiegt das ferne Gelände. Das
//! Ergebnis ist ein Hinweis für die Belegung. Wetter, Wärme und Ertrag kommen
//! nicht vor. Ohne belegten Breitengrad und Nordwinkel bleibt es offen.
use super::belegung::{Auswertung, Feldstand, Platz};
use super::flaeche::{blick, ebene};
use super::*;
use crate::baukoerper::dach::{daecher, linien, wand, Dach, Linienart};
use crate::detail::Book;
use crate::kern::Pt;

/// Deklination der Sonne an den drei Tagen in Grad.
pub(super) const TAGE: [(&str, f64); 3] = [("21. Dezember", -23.44), ("Tagundnachtgleiche", 0.), ("21. Juni", 23.44)];
/// Schrittweite in Stunden.
const SCHRITT: f64 = 0.25;
/// Kleinste gezählte Sonnenhöhe in Grad.
pub(super) const TIEF: f64 = 5.;
/// Mehr Flächen der Umgebung gehen nicht in die Prüfung ein.
const UMGEBUNG_MAX: usize = 20_000;

type V = [f64; 3];
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Schattenwerfende Fläche aus Dreiecken.
struct Hindernis {
    name: String,
    dreiecke: Vec<[V; 3]>,
    /// Feld und Reihe, damit eine Reihe sich nicht selbst prüft.
    reihe: Option<(usize, u32)>,
    oben: f64,
    /// Umschließendes Rechteck im Grundriss.
    kasten: [f64; 4],
}
impl Hindernis {
    fn neu(name: impl Into<String>, dreiecke: Vec<[V; 3]>, reihe: Option<(usize, u32)>) -> Option<Self> {
        let p = || dreiecke.iter().flatten();
        let um = |i: usize| p().fold((f64::MAX, f64::MIN), |(u, o), q| (u.min(q[i]), o.max(q[i])));
        let ((x0, x1), (y0, y1), (_, oben)) = (um(0), um(1), um(2));
        (!dreiecke.is_empty()).then(|| Self { name: name.into(), oben, kasten: [x0, y0, x1, y1], reihe, dreiecke })
    }
    /// Kann diese Fläche bei mindestens [`TIEF`] Grad einen Punkt treffen, der
    /// auf Höhe `z` im Rechteck `k` liegt?
    fn reicht(&self, k: [f64; 4], z: f64) -> bool {
        let h = self.oben - z;
        let dx = (self.kasten[0] - k[2]).max(k[0] - self.kasten[2]).max(0.);
        let dy = (self.kasten[1] - k[3]).max(k[1] - self.kasten[3]).max(0.);
        h > 1e-3 && h > dx.hypot(dy) * TIEF.to_radians().tan()
    }
    fn trifft(&self, o: V, d: V) -> bool {
        self.dreiecke.iter().any(|[a, b, c]| {
            let (e, f) = (sub(*b, *a), sub(*c, *a));
            let h = cross(d, f);
            let det = dot(e, h);
            if det.abs() < 1e-12 {
                return false;
            }
            let v = sub(o, *a);
            let u = dot(v, h) / det;
            let q = cross(v, e);
            let w = dot(d, q) / det;
            u >= -1e-9 && w >= -1e-9 && u + w <= 1. + 1e-9 && dot(f, q) / det > 1e-4
        })
    }
}

/// Sonnenrichtung im Planblatt mit Höhe, als Einheitsvektor. `stunde` zählt ab
/// Mittag wahrer Ortszeit, `nord` ab Planoben im Uhrzeigersinn.
pub(super) fn sonne(breite: f64, nord: f64, deklination: f64, stunde: f64) -> V {
    let (sb, cb) = breite.to_radians().sin_cos();
    let (sd, cd) = deklination.to_radians().sin_cos();
    let (sw, cw) = (stunde * 15.).to_radians().sin_cos();
    let ost = -cd * sw;
    let norden = cb * sd - sb * cd * cw;
    let (n, o) = (blick(nord), blick(nord + 90.));
    [n.x * norden + o.x * ost, n.y * norden + o.y * ost, sb * sd + cb * cd * cw]
}

/// Zeiten eines Moduls an einem der drei Tage in Stunden.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Tag {
    /// Die Sonne steht hoch genug und vor dem Modul.
    pub moeglich: f64,
    /// Davon liegt mindestens ein Punkt im Schatten.
    pub schatten: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Feldschatten {
    /// Je Modul in der Reihenfolge der Plätze. Ungültige bleiben leer.
    pub module: Vec<[Tag; 3]>,
    /// Was im Lauf der drei Tage Schatten wirft.
    pub ursachen: BTreeSet<String>,
}
impl Feldschatten {
    /// Module mit Schatten und längste Schattenzeit an diesem Tag.
    pub fn tag(&self, i: usize) -> (usize, f64) {
        let t = self.module.iter().map(|m| m[i].schatten);
        (t.clone().filter(|s| *s > 0.).count(), t.fold(0., f64::max))
    }
    /// Zeilen für die Spalte.
    pub fn zeilen(&self, gueltig: usize) -> Vec<String> {
        let mut out: Vec<_> = (0..3)
            .map(|i| match self.tag(i) {
                (0, _) => format!("{}: kein Schatten", TAGE[i].0),
                (n, h) => format!("{}: {n} von {gueltig} Modulen, bis {} h", TAGE[i].0, zahl(h, 2)),
            })
            .collect();
        if !self.ursachen.is_empty() {
            out.push(format!("Schatten von {}", self.ursachen.iter().cloned().collect::<Vec<_>>().join(", ")));
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Schatten {
    /// In der Reihenfolge der Auswertung.
    pub felder: Vec<Feldschatten>,
    /// Das Standortmodell ist für die Prüfung zu fein und fehlt darin.
    pub ohne_umgebung: bool,
}

/// Schatten auf allen Feldern. `Err` nennt, was dafür fehlt.
pub(super) fn schatten(b: &Book, a: &Auswertung) -> R<Schatten> {
    let (breite, nord) =
        b.analysis.sonnenort().ok_or("Breitengrad und Nordrichtung mit Quelle in der Sonnenanalyse ergänzen.")?;
    let tief = TIEF.to_radians().sin();
    let n = (12. / SCHRITT) as i32;
    let bahnen: Vec<Vec<V>> = TAGE
        .iter()
        .map(|t| (-n..=n).map(|i| sonne(breite, nord, t.1, i as f64 * SCHRITT)).filter(|s| s[2] >= tief).collect())
        .collect();
    let hoehe = |d: &Dach| wand::ebene_von(b, d).map(|ix| wand::hoehe_von(b, ix));
    let mut reihen = Vec::new();
    for (i, f) in a.felder.iter().enumerate().filter(|(_, f)| f.reihen.is_some()) {
        let z = f.ebene.map_or(0., |ix| wand::hoehe_von(b, ix));
        reihen.extend(modulreihen(i, f, z));
    }
    let umgebung = umgebung(b);
    let ohne_umgebung = umgebung.is_none();
    let umgebung = umgebung.unwrap_or_default();
    let mut out = Vec::with_capacity(a.felder.len());
    for (i, f) in a.felder.iter().enumerate() {
        let mut x = Feldschatten { module: vec![Default::default(); f.plaetze.len()], ..Default::default() };
        let d = daecher(b).iter().find(|d| d.id == f.dach);
        if let (Some(d), Some(z), None) = (d, d.and_then(hoehe), &f.fehler) {
            let eigen = b.solar.feld(&f.id).map_or((0, 0), |x| (x.angabe.teil, x.angabe.kante));
            let mut fest = dachkoerper(d, z, Some(eigen));
            for o in daecher(b).iter().filter(|o| o.id != d.id) {
                if let Some(zo) = hoehe(o) {
                    fest.extend(dachkoerper(o, zo, None));
                }
            }
            for (p, ziel) in f.plaetze.iter().zip(&mut x.module) {
                if p.grund.is_none() {
                    let alle = fest.iter().chain(&umgebung).chain(&reihen);
                    *ziel = modul(p, z, (i, p.platz[1]), alle, &bahnen, &mut x.ursachen);
                }
            }
        }
        out.push(x);
    }
    Ok(Schatten { felder: out, ohne_umgebung })
}

fn modul<'a>(
    p: &Platz,
    z: f64,
    reihe: (usize, u32),
    alle: impl Iterator<Item = &'a Hindernis>,
    bahnen: &[Vec<V>],
    ursachen: &mut BTreeSet<String>,
) -> [Tag; 3] {
    let e: [V; 4] = std::array::from_fn(|i| [p.ecken[i].x, p.ecken[i].y, z + p.hoehen[i]]);
    let mitte: V = std::array::from_fn(|k| (e[0][k] + e[1][k] + e[2][k] + e[3][k]) / 4.);
    // Vier Punkte nahe den Ecken und die Mitte.
    let mut punkte = e.map(|q| std::array::from_fn(|k| mitte[k] + (q[k] - mitte[k]) * 0.95)).to_vec();
    punkte.push(mitte);
    let mut normale = cross(sub(e[1], e[0]), sub(e[3], e[0]));
    if normale[2] < 0. {
        normale = normale.map(|v| -v);
    }
    let um = |k: usize| e.iter().fold((f64::MAX, f64::MIN), |(u, o), q| (u.min(q[k]), o.max(q[k])));
    let ((x0, x1), (y0, y1), (unten, _)) = (um(0), um(1), um(2));
    let nah: Vec<_> = alle.filter(|h| h.reihe != Some(reihe) && h.reicht([x0, y0, x1, y1], unten)).collect();
    std::array::from_fn(|i| {
        let mut tag = Tag::default();
        for s in bahnen[i].iter().filter(|s| dot(**s, normale) > 1e-9) {
            tag.moeglich += SCHRITT;
            let mut im_schatten = false;
            for h in &nah {
                if punkte.iter().any(|q| h.trifft(*q, *s)) {
                    im_schatten = true;
                    if !ursachen.contains(&h.name) {
                        ursachen.insert(h.name.clone());
                    }
                }
            }
            if im_schatten {
                tag.schatten += SCHRITT;
            }
        }
        tag
    })
}

/// Zusammenhängende Module einer aufgeständerten Reihe als eine Fläche.
fn modulreihen(feld: usize, f: &Feldstand, z: f64) -> Vec<Hindernis> {
    zeilen(f)
        .into_iter()
        .filter_map(|(von, bis)| {
            let e = |p: &Platz, i: usize| [p.ecken[i].x, p.ecken[i].y, z + p.hoehen[i]];
            let (a, b, c, d) = (e(von, 0), e(bis, 1), e(bis, 2), e(von, 3));
            Hindernis::neu(format!("Modulreihen in {}", f.name), vec![[a, b, c], [a, c, d]], Some((feld, von.platz[1])))
        })
        .collect()
}
/// Erstes und letztes Modul jeder lückenlosen Folge gültiger Module.
pub(super) fn zeilen(f: &Feldstand) -> Vec<(&Platz, &Platz)> {
    let mut p: Vec<&Platz> = f.plaetze.iter().filter(|p| p.grund.is_none()).collect();
    p.sort_by_key(|p| (p.platz[1], p.platz[0]));
    let mut out: Vec<(&Platz, &Platz)> = Vec::new();
    for x in p {
        match out.last_mut() {
            Some((_, b)) if b.platz[1] == x.platz[1] && b.platz[0] + 1 == x.platz[0] => *b = x,
            _ => out.push((x, x)),
        }
    }
    out
}

fn viereck(a: Pt, b: Pt, unten: [f64; 2], oben: [f64; 2]) -> Vec<[V; 3]> {
    let (p, q) = ([a.x, a.y, unten[0]], [b.x, b.y, unten[1]]);
    let (r, s) = ([b.x, b.y, oben[1]], [a.x, a.y, oben[0]]);
    vec![[p, q, r], [p, r, s]]
}

/// Dachflächen, Gauben und Attika. Die eigene Ebene des Felds zählt nicht. Bei
/// einem anderen Dach gehört das Geschoss darunter dazu.
fn dachkoerper(d: &Dach, z: f64, eigen: Option<(usize, usize)>) -> Vec<Hindernis> {
    let Ok(f) = d.flaechen() else { return Vec::new() };
    let gruppe: Vec<_> = eigen.map_or(Vec::new(), |(t, k)| ebene(&f, t, k).iter().map(|x| (x.teil, x.kante)).collect());
    let name = match eigen {
        Some(_) => "Dachflächen".to_owned(),
        None => d.name.clone(),
    };
    let mut tri = Vec::new();
    for x in f.iter().filter(|x| !gruppe.contains(&(x.teil, x.kante))) {
        tri.extend(crate::platte::dreiecke(&x.ring).into_iter().map(|t| t.map(|p| [p.x, p.y, z + x.ebene.at(p)])));
    }
    if eigen.is_none() {
        for i in 0..d.umriss.len() {
            let (a, b) = (d.umriss[i], d.umriss[(i + 1) % d.umriss.len()]);
            tri.extend(viereck(a, b, [z; 2], [z + d.traufe; 2]));
        }
    }
    let mut out: Vec<_> = Hindernis::neu(name, tri, None).into_iter().collect();
    for g in &d.gauben {
        let tri = g.flaechen(d, z).iter().map(|t| t.points.map(|(p, h)| [p.x, p.y, h])).collect();
        out.extend(Hindernis::neu(g.art.titel(), tri, None));
    }
    if let Some(oben) = d.attika_oben() {
        // Die Innenseite genügt. Ein Strahl über ihre Oberkante steigt weiter.
        let innen = linien(&f);
        let innen = innen.iter().filter(|l| !matches!(l.art, Linienart::Grat | Linienart::Kehle | Linienart::Versatz | Linienart::Knick));
        out.extend(innen.filter_map(|l| {
            Hindernis::neu("Attika", viereck(l.a, l.b, [z + l.za, z + l.zb], [z + oben; 2]), None)
        }));
    }
    out
}

/// Flächen aus dem Standortmodell, `None` bei mehr als [`UMGEBUNG_MAX`].
fn umgebung(b: &Book) -> Option<Vec<Hindernis>> {
    let f = b.site.mesh();
    let tri = |f: &crate::baukoerper::Face| f.points.map(|(p, z)| [p.x, p.y, z]);
    (f.len() <= UMGEBUNG_MAX)
        .then(|| f.iter().filter_map(|f| Hindernis::neu("Umgebung", vec![tri(f)], None)).collect())
}
