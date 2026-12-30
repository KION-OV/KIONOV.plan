//! Wirkung hergestellter Öffnungen auf Wandschichten, Platten, Träger, Mengen
//! und Kollisionsprüfung. Alles folgt aus den gespeicherten Lagen. Eine
//! verfallene Zustimmung schließt keine Öffnung, sie meldet nur neue Prüfung.
use super::geometrie::{dot, ecken, gemeinsam, reste, richtung, Feld};
use super::*;
use crate::kern::Item;
use crate::platte::decke::{geometrie as decke, Decken, Oeffnung};
use crate::schichten::Stueck;
use crate::stuetze::{ansicht::teile, Hoehen, Querschnitt, Traeger};

/// Lagen aller hergestellten Öffnungen in diesem Bauteil.
fn lagen<'a>(b: &'a Book, teil: &'a Bauteil) -> impl Iterator<Item = &'a Lage> {
    b.durchbrueche.0.values().filter(move |x| x.bauteil == *teil).map(|x| &x.lage)
}

/// Öffnungen in der Ansicht der Wand, auf die Wandfläche beschränkt. Die Höhe
/// zählt ab dem Fertigfußboden.
fn in_der_wand(b: &Book, w: &Item) -> Vec<Feld> {
    if b.durchbrueche.leer() || b.glaswaende.zu(w.id).is_some() {
        return Vec::new();
    }
    let (u, lang) = (richtung(w.a, w.b), w.a.dist(w.b));
    let feld = |l: &Lage| {
        let x = dot(l.p - w.a, u);
        let (b, h) = (l.breite * 0.5, l.hoehe * 0.5);
        [(x - b).max(0.), (x + b).min(lang), (l.z - h).max(0.), (l.z + h).min(w.height)]
    };
    let mut out: Vec<Feld> = lagen(b, &Bauteil::Wand(w.id)).map(feld).collect();
    out.retain(|f| f[1] - f[0] > T && f[3] - f[2] > T);
    out
}

/// Schneidet die Öffnungen aus allen Schichten der Wand.
pub(crate) fn stanzen(stuecke: &mut Vec<Stueck>, b: &Book, w: &Item) {
    let (a, u) = (w.a, richtung(w.a, w.b));
    for loch in in_der_wand(b, w) {
        *stuecke = std::mem::take(stuecke).into_iter().flat_map(|s| teilen(s, &loch, a, u)).collect();
    }
}
/// Höhe, in der der Grundriss schneidet.
const SCHNITTHOEHE: f64 = 1.;

/// Ein Schichtstück ohne das Loch. Kante 0 → 1 und Kante 3 → 2 laufen entlang
/// der Wandachse, an Stößen mit verschiedener Länge.
fn teilen(s: Stueck, loch: &Feld, a: Pt, u: Pt) -> Vec<Stueck> {
    let x = s.polygon.map(|p| dot(p - a, u));
    let rahmen = [x.iter().copied().fold(f64::MAX, f64::min), x.iter().copied().fold(f64::MIN, f64::max), s.unten, s.oben];
    if gemeinsam(&rahmen, loch) <= T * T {
        return vec![s];
    }
    // Der Grundriss zeigt die Schicht in Schnitthöhe, bei einem Stück ganz
    // darüber oder darunter in seiner Mitte.
    let schnitt = if (s.unten..s.oben).contains(&SCHNITTHOEHE) { SCHNITTHOEHE } else { (s.unten + s.oben) * 0.5 };
    let bis = |i: usize, j: usize, v: f64| {
        let (p, q) = (s.polygon[i], s.polygon[j]);
        let weg = x[j] - x[i];
        if weg.abs() < 1e-9 {
            return p;
        }
        p + (q - p) * ((v - x[i]) / weg).clamp(0., 1.)
    };
    let stueck = |f: Feld| Stueck {
        polygon: [bis(0, 1, f[0]), bis(0, 1, f[1]), bis(3, 2, f[1]), bis(3, 2, f[0])],
        unten: f[2],
        oben: f[3],
        im_plan: s.im_plan && (f[2]..f[3]).contains(&schnitt),
        ..s
    };
    reste(&rahmen, loch).into_iter().map(stueck).filter(|t| t.volumen() > 1e-9).collect()
}

/// Zusätzliche Öffnungsfläche der Wand in m², ohne Türen und Fenster.
pub(crate) fn wandflaeche(b: &Book, w: &Item, oeffnungen: &[&Item]) -> f64 {
    let u = richtung(w.a, w.b);
    let mut felder = in_der_wand(b, w);
    for o in oeffnungen {
        let (x, y) = (dot(o.a - w.a, u), dot(o.b - w.a, u));
        let feld = [x.min(y), x.max(y), o.sill, o.sill + o.height];
        felder = felder.iter().flat_map(|f| reste(f, &feld)).collect();
    }
    felder.iter().map(|f| (f[1] - f[0]) * (f[3] - f[2])).sum()
}

/// Umrisse der Öffnungen in der Geschossplatte `ebene` mit ihrer Nummer.
fn je_decke(b: &Book, ebene: usize) -> Vec<(u32, Vec<Pt>)> {
    if b.durchbrueche.leer() {
        return Vec::new();
    }
    let teil = Bauteil::Decke(b.identity.key(&format!("slab/{ebene}")));
    let hier = b.durchbrueche.0.iter().filter(|(_, x)| x.bauteil == teil);
    hier.map(|(id, x)| {
        let (l, m) = (&x.lage, [x.lage.breite * 0.5, x.lage.hoehe * 0.5]);
        (*id, ecken(&[l.p.x - m[0], l.p.x + m[0], l.p.y - m[1], l.p.y + m[1]]).to_vec())
    })
    .collect()
}
pub(crate) fn deckenloecher(b: &Book, ebene: usize) -> Vec<Vec<Pt>> {
    je_decke(b, ebene).into_iter().map(|x| x.1).collect()
}
/// Name der Öffnung in einer mehrschichtigen Decke.
const NAME: &str = "Durchbruch DB-";
/// Trägt die Öffnungen in mehrschichtige Decken ein und entfernt geschlossene.
/// Eine Decke, die den Ausschnitt nicht aufnimmt, bleibt unverändert.
pub(crate) fn decken_oeffnen(b: &Book, decken: &mut Decken) {
    for d in decken.liste.values_mut() {
        let mut soll: Vec<(String, Vec<Pt>)> =
            je_decke(b, d.ebene).into_iter().map(|(id, k)| (format!("{NAME}{id:02}"), k)).collect();
        soll.retain(|(_, k)| decke::treffer(d, k) > 1e-6);
        let mut neu = d.clone();
        neu.oeffnungen.retain(|o| !o.name.starts_with(NAME) || soll.iter().any(|s| s.0 == o.name));
        for (name, kontur) in soll {
            match neu.oeffnungen.iter_mut().find(|o| o.name == name) {
                Some(o) => (o.kontur, o.schichten) = (kontur, None),
                None => {
                    let id = neu.oeffnungen.iter().map(|o| o.id).max().unwrap_or(0) + 1;
                    neu.oeffnungen.push(Oeffnung { id, name, kontur, schichten: None });
                }
            }
        }
        if neu != *d && neu.pruefe().is_ok() {
            *d = neu;
        }
    }
}

/// Öffnungen in der Ansicht des Trägers. Die Höhe zählt ab der Profilmitte.
fn im_traeger(b: &Book, t: &Traeger, h: &Hoehen) -> Vec<Feld> {
    if b.durchbrueche.leer() {
        return Vec::new();
    }
    let (u, lang) = (richtung(t.a, t.b), t.laenge());
    let (unten, oben) = t.z(h);
    let (mitte, halb) = ((unten + oben) * 0.5, (oben - unten) * 0.5);
    let feld = |l: &Lage| {
        let (x, z) = (dot(l.p - t.a, u), h.z(t.ebene) + l.z - mitte);
        let (b, h) = (l.breite * 0.5, l.hoehe * 0.5);
        [(x - b).max(0.), (x + b).min(lang), (z - h).max(-halb), (z + h).min(halb)]
    };
    let mut out: Vec<Feld> = lagen(b, &Bauteil::Traeger(t.id)).map(feld).collect();
    out.retain(|f| f[1] - f[0] > T && f[3] - f[2] > T);
    out
}
/// Konvexes Vieleck zwischen zwei Höhen.
fn band(p: &[Pt], unten: f64, oben: f64) -> Vec<Pt> {
    let halb = |p: Vec<Pt>, grenze: f64, seite: f64| {
        let innen = |q: Pt| (q.y - grenze) * seite >= 0.;
        let mut out = Vec::with_capacity(p.len() + 2);
        for (&q, &r) in p.iter().zip(p.iter().cycle().skip(1)) {
            if innen(q) {
                out.push(q);
            }
            if innen(q) != innen(r) {
                out.push(q + (r - q) * ((grenze - q.y) / (r.y - q.y)));
            }
        }
        out
    };
    halb(halb(p.to_vec(), unten, 1.), oben, -1.)
}
/// Fläche des Querschnitts zwischen zwei Höhen ab der Profilmitte.
pub(super) fn profilflaeche(q: &Querschnitt, unten: f64, oben: f64) -> f64 {
    let flaeche = |p: Vec<Pt>| if p.len() < 3 { 0. } else { crate::platte::flaeche(&p) };
    teile(q).iter().map(|p| flaeche(band(p, unten, oben))).sum()
}
/// Volumen, das die Öffnungen dem Träger nehmen, in m³.
pub(crate) fn traegerabzug(b: &Book, t: &Traeger, h: &Hoehen) -> f64 {
    im_traeger(b, t, h).iter().map(|f| (f[1] - f[0]) * profilflaeche(&t.querschnitt, f[2], f[3])).sum()
}
/// Träger mit Öffnungen als gerade Stücke: Anfang und Ende entlang der Achse
/// und ein konvexes Profil. `None`, wenn der Träger keine Öffnung hat.
pub(crate) fn traegerstuecke(b: &Book, t: &Traeger, h: &Hoehen) -> Option<Vec<([f64; 2], Vec<Pt>)>> {
    let loecher = im_traeger(b, t, h);
    if loecher.is_empty() {
        return None;
    }
    let halb = t.querschnitt.tiefe() * 0.5;
    let mut felder = vec![[0., t.laenge(), -halb, halb]];
    for l in &loecher {
        felder = felder.iter().flat_map(|f| reste(f, l)).collect();
    }
    let profil = teile(&t.querschnitt);
    let stuecke = felder.iter().flat_map(|f| profil.iter().map(|p| ([f[0], f[1]], band(p, f[2], f[3]))));
    Some(stuecke.filter(|(_, p)| p.len() > 2 && crate::platte::flaeche(p) > 1e-9).collect())
}
/// Vom Gebäudeschnitt a → b getroffener Teil des Trägers zwischen `s` ohne
/// seine Öffnungen, als Rechtecke aus Abstand ab A und absoluter Höhe.
pub(crate) fn schnittstuecke(b: &Book, t: &Traeger, h: &Hoehen, [p, q]: [Pt; 2], s: [f64; 2]) -> Vec<Feld> {
    let (unten, oben) = t.z(h);
    let mitte = (unten + oben) * 0.5;
    let mut felder = vec![[s[0], s[1], unten, oben]];
    let (u, w) = (richtung(t.a, t.b), richtung(p, q));
    // Stelle auf der Trägerachse beim Abstand v ab A: x0 + v · je.
    let (x0, je) = (dot(p - t.a, u), dot(w, u));
    for l in im_traeger(b, t, h) {
        let bereich = if je.abs() < 1e-9 {
            if x0 <= l[0] || x0 >= l[1] {
                continue;
            }
            s
        } else {
            let (v, w) = ((l[0] - x0) / je, (l[1] - x0) / je);
            [v.min(w), v.max(w)]
        };
        let loch = [bereich[0], bereich[1], mitte + l[2], mitte + l[3]];
        felder = felder.iter().flat_map(|f| reste(f, &loch)).collect();
    }
    felder
}

/// Restmaß am Rand der hergestellten Öffnung. Die Zustimmung gehört
/// genau dieser Strecke. Ein Wartungsraum oder ein anderer Strang kann sie
/// nicht übernehmen, selbst bei gleichem Querschnitt.
pub(crate) fn frei(objekt: &str, link: Option<u32>, r: &Rohr, d: &Doc, b: &Book) -> Option<f64> {
    let link = link?;
    b.durchbrueche.0.iter().find_map(|(id, x)| {
        let a = b.durchbruchsanfragen.liste.get(id)?;
        if a.leitung != link || x.bauteil.objekt(b) != objekt {
            return None;
        }
        let (ist, teil) = a.stelle(d, b).ok()?;
        let gleich = ist == *r || (ist.a == r.b && ist.b == r.a && ist.z == [r.z[1], r.z[0]] && ist.halb == r.halb);
        if !gleich || stand(*id, d, b) != Some(Stand::Hergestellt) {
            return None;
        }
        teil.restmass(&x.lage, r)
    })
}
