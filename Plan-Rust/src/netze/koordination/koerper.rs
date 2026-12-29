//! KOD-06 · Eigene Körper von Schornstein, Aufzugsschacht und Rampe.
//!
//! Alle drei füllen ihre Öffnung in der Platte selbst aus. Früher blieb die
//! Platte dort ein Hindernis, damit eine Leitung nicht mitten durch den
//! Schornstein lief. Jetzt meldet die Prüfung das Bauteil, das wirklich im Weg
//! steht. Ein Aufzugsschacht zählt mit seinem lichten Raum: Fremde Leitungen
//! haben darin keinen Platz. Der Installationsschacht bleibt frei.
use super::*;
use crate::erschliessung::Koerper;
use crate::stuetze::Hoehen;

/// Umriss im Grundriss mit Unter- und Oberkante. Beide steigen geradlinig
/// entlang `achse`.
struct Klotz {
    ring: Vec<Pt>,
    achse: [Pt; 2],
    unten: [f64; 2],
    oben: [f64; 2],
}
impl Klotz {
    fn gerade(ring: Vec<Pt>, unten: f64, oben: f64) -> Self {
        Self { ring, achse: [Pt::default(), Pt::new(1., 0.)], unten: [unten; 2], oben: [oben; 2] }
    }
    fn aus(k: &Koerper, null: f64) -> Self {
        let [a, b, c, d] = k.ecken;
        let mut ring = k.ecken.to_vec();
        ring.dedup_by(|p, q| p.dist(*q) < EPS);
        Self {
            ring,
            achse: [(a + b) * 0.5, (c + d) * 0.5],
            unten: [null + k.unten[0], null + k.unten[2]],
            oben: [null + k.oben[0], null + k.oben[2]],
        }
    }
    fn grenzen(&self) -> (Pt, Pt) {
        let weit = (Pt::new(f64::MAX, f64::MAX), Pt::new(f64::MIN, f64::MIN));
        self.ring.iter().fold(weit, |(lo, hi), p| {
            (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y)))
        })
    }
    fn hoehe(&self, v: [f64; 2], p: Pt) -> f64 {
        let u = self.achse[1] - self.achse[0];
        let t = dot(p - self.achse[0], u) / dot(u, u).max(1e-24);
        v[0] + (v[1] - v[0]) * t.clamp(0., 1.)
    }
    /// Stelle der Leitung `e` mit halber Breite `r` und halber Höhe `h`, an
    /// der sie diesen Körper trifft oder näher als `clear` kommt.
    fn treffer(&self, e: Edge, r: f64, h: f64, clear: f64) -> Option<f64> {
        let length = e.a.dist(e.b);
        let (r, h) = (r + clear, h + clear);
        if length < EPS {
            let (lo, hi) = (e.a - Pt::new(r, h), e.a + Pt::new(r, h));
            let ecken = [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)];
            if crate::teilgeschoss::schnittflaeche(&ecken, &self.ring) <= EPS {
                return None;
            }
            let unten = ecken.iter().map(|p| self.hoehe(self.unten, *p)).fold(f64::MAX, f64::min);
            let oben = ecken.iter().map(|p| self.hoehe(self.oben, *p)).fold(f64::MIN, f64::max);
            let mut t = [0., 1.];
            return clip(&mut t, e.z0, e.z1, unten - clear, oben + clear).then_some((t[0] + t[1]) * 0.5);
        }
        // Der Zuschlag gilt auch vor und hinter der Leitung.
        let u = direction(e.a, e.b);
        let weit = |s: f64| (s - clear) / length;
        let lang = Edge { a: e.a - u * clear, b: e.b + u * clear, z0: 0., z1: 0. };
        for side in offsets(lang, r, &self.ring, std::iter::empty()) {
            let delta = normal(u) * side;
            let (a, end) = (lang.a + delta, lang.b + delta);
            for (s, t) in crate::platte::strecken(&self.ring, a, end) {
                let abstand = |v: [f64; 2], q: f64| e.elevation(weit(q)) - self.hoehe(v, a + u * q);
                let mut range = [0., 1.];
                if clip(&mut range, abstand(self.oben, s), abstand(self.oben, t), -1e9, h)
                    && clip(&mut range, abstand(self.unten, s), abstand(self.unten, t), -h, 1e9)
                {
                    return Some(weit(s + (t - s) * (range[0] + range[1]) * 0.5).clamp(0., 1.));
                }
            }
        }
        None
    }
}

pub(super) struct Bauteil {
    pub key: String,
    pub titel: String,
    pub tiefe: f64,
    teile: Vec<Klotz>,
}
impl Bauteil {
    pub fn treffer(&self, e: Edge, r: f64, h: f64, clear: f64) -> Option<f64> {
        self.teile.iter().find_map(|k| k.treffer(e, r, h, clear))
    }
}

/// Oberkante des Schachts über dem obersten Halt.
fn schachtkopf(a: &crate::erschliessung::Schachtangabe, h: &Hoehen) -> f64 {
    let kopf = a.aufzug.as_ref().map_or(0., |x| x.kopf);
    h.decke_unten(a.bis).max(h.z(a.bis) + kopf)
}
/// Fuß und Mündung eines Schornsteins über Projekt-Null.
fn zughoehe(b: &Book, z: &crate::schornstein::Zug) -> Option<[f64; 2]> {
    let h = b.house.as_ref()?;
    let dach = crate::schornstein::oeffnung::dachstellen(b, z).first().map_or(h.top(), |s| s.z);
    Some([h.z(z.von) + z.fuss, dach + z.ueber_dach])
}

/// Alle Körper, deren Umgebung `nah` zulässt.
pub(super) fn eigene(b: &Book, nah: &dyn Fn(Pt, Pt) -> bool) -> Vec<Bauteil> {
    let mut out = Vec::new();
    let in_der_naehe = |k: &Klotz| {
        let (lo, hi) = k.grenzen();
        nah(lo, hi)
    };
    for (id, z) in &b.schornsteine.zuege {
        let mut k = Klotz::gerade(z.umriss(z.wandung()), 0., 0.);
        // Die Höhe über Dach kostet Rechenzeit, deshalb erst danach.
        let Some([unten, oben]) = in_der_naehe(&k).then(|| zughoehe(b, z)).flatten() else { continue };
        (k.unten, k.oben) = ([unten; 2], [oben; 2]);
        let titel = format!("Schornstein {}", z.titel(*id));
        out.push(Bauteil { key: format!("schornstein/{id}"), titel, tiefe: oben - unten, teile: vec![k] });
    }
    if b.erschliessung.is_empty() {
        return out;
    }
    let h = Hoehen::aus(b);
    for (id, s) in &b.erschliessung.schaechte {
        let a = &s.angabe;
        let (Some(aufzug), Ok(aussen)) = (&a.aufzug, a.aussen()) else { continue };
        let null = h.z(a.von);
        let mut teile = vec![Klotz::gerade(aussen, null, schachtkopf(a, &h))];
        if aufzug.grube > EPS {
            teile.push(Klotz::gerade(a.kontur.clone(), null - aufzug.grube, null));
        }
        if let Some(g) = a.grube(b, &h) {
            teile.extend(g.koerper().map(|k| Klotz::aus(k, 0.)));
        }
        teile.retain(in_der_naehe);
        out.push(Bauteil { key: format!("schacht/{id}"), titel: format!("Aufzug {}", s.titel()), tiefe: a.wand, teile });
    }
    for (id, r) in &b.erschliessung.rampen {
        let Ok(v) = r.angabe.verlauf(&h) else { continue };
        let null = h.z(r.angabe.von);
        let mut teile: Vec<Klotz> = v.koerper(r.angabe.dicke).iter().map(|k| Klotz::aus(k, null)).collect();
        teile.retain(in_der_naehe);
        out.push(Bauteil { key: format!("rampe/{id}"), titel: format!("Rampe {}", r.titel()), tiefe: r.angabe.dicke, teile });
    }
    out
}

/// Angaben und Höhen für den Fingerabdruck.
pub(super) fn stand(art: &str, id: u32, b: &Book) -> Option<serde_json::Value> {
    use serde_json::json;
    let h = Hoehen::aus(b);
    Some(match art {
        "schornstein" => {
            let z = b.schornsteine.zuege.get(&id)?;
            json!([z, zughoehe(b, z)?])
        }
        "schacht" => {
            let a = &b.erschliessung.schaechte.get(&id)?.angabe;
            json!([a, h.z(a.von), schachtkopf(a, &h)])
        }
        "rampe" => {
            let a = &b.erschliessung.rampen.get(&id)?.angabe;
            json!([a, h.z(a.von), a.steighoehe(&h)])
        }
        _ => return None,
    })
}
