//! Deckenöffnung und Kopfhöhe. Die Geschossplatte erhält die Öffnung wie
//! bisher aus [`Stair::hole`]. Mehrschichtige Decken aus BIM-12 bekommen eine
//! gleichnamige Öffnung ausschließlich über deren öffentlichen Auftrag.
use super::{Kennung, Stair};
use crate::{
    detail::Book,
    gebaeude::House,
    kern::Pt,
    platte::decke::{Auftrag as DeckenAuftrag, Decke, Decken, Oeffnung},
};

/// Mindestmaß für die Kopfhöhe über der Stufenvorderkante.
pub const KOPFHOEHE: f64 = 2.10;

/// Name einer Treppe und ihrer Öffnung in einer Decke. BIM-27: Weitere
/// Treppen desselben Geschosspaars tragen ihre laufende Nummer.
pub fn name(h: &House, k: impl Into<Kennung>) -> String {
    let k = k.into();
    let paar = format!("{} → {}", h.name(k.lower), h.name(k.lower + 1));
    match k.nr {
        0 => format!("Treppe {paar}"),
        n => format!("Treppe {} {paar}", n + 1),
    }
}

fn innen(poly: &[Pt], q: Pt) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + n - 1) % n]);
        if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
            c = !c
        }
    }
    c
}
fn rechteck((lo, hi): (Pt, Pt)) -> Vec<Pt> {
    vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)]
}
fn ueberlappt((lo, hi): (Pt, Pt), kontur: &[Pt]) -> bool {
    let (a, b) = super::form::rahmen(kontur);
    lo.x < b.x && lo.y < b.y && hi.x > a.x && hi.y > a.y
}

/// Decken der oberen Ebene, die über dem Lauf liegen.
pub fn decken_ueber<'a>(decken: &'a Decken, s: &Stair) -> impl Iterator<Item = &'a Decke> {
    let b = s.bounds();
    decken
        .auf_ebene(s.lower + 1)
        .filter(move |d| ueberlappt(b, &d.kontur))
}

/// Kopfhöhe unter einer Mehrschichtdecke. Stufen in einer ihrer Öffnungen
/// zählen nicht. `None`, wenn die Decke den Lauf nicht überdeckt.
pub fn unter_decke(s: &Stair, h: &House, d: &Decke) -> Option<f64> {
    unter_decke_mit(s, h, d, None)
}
/// Wie [`unter_decke`], die Treppenöffnung der Decke ersetzt durch `loch`.
fn unter_decke_mit(s: &Stair, h: &House, d: &Decke, loch: Option<(Pt, Pt)>) -> Option<f64> {
    let titel = name(h, s);
    let ersatz = loch.map(rechteck);
    let rise = s.rise(h);
    let ffb = h.z(s.lower);
    let mut best: Option<f64> = None;
    for (j, st) in s.stufen().iter().enumerate() {
        let (lo, hi) = st.rahmen();
        let mitte = (lo + hi) * 0.5;
        // Stichproben leicht nach innen versetzt, damit gemeinsame Kanten
        // mit der Öffnung nicht als überdeckt gelten.
        let proben = [mitte, lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)]
            .map(|q| q + (mitte - q) * 0.05);
        let gedeckt = proben.iter().any(|&q| {
            innen(&d.kontur, q)
                && !d.oeffnungen.iter().any(|o| {
                    (ersatz.is_none() || o.name != titel) && innen(&o.kontur, q)
                })
                && !ersatz.as_ref().is_some_and(|e| innen(e, q))
        });
        if gedeckt {
            let frei = d.unterkante - ffb - (j + 1) as f64 * rise;
            best = Some(best.map_or(frei, |b: f64| b.min(frei)));
        }
    }
    best
}

/// Kleinste Kopfhöhe aus Geschossplatte und Mehrschichtdecken.
pub fn kopfhoehe(s: &Stair, h: &House, decken: &Decken) -> f64 {
    decken_ueber(decken, s)
        .filter_map(|d| unter_decke(s, h, d))
        .fold(s.air(h), f64::min)
}

/// Größte Überdeckung, bei der Platte und Mehrschichtdecken das freie Maß
/// `ziel` einhalten. Die Treppenöffnung der Decken folgt danach der Platte.
pub fn einpassen(s: &mut Stair, h: &House, decken: &Decken, ziel: f64) -> Result<(), String> {
    s.optimize(h, ziel)?;
    let ueber: Vec<&Decke> = decken_ueber(decken, s).collect();
    if ueber.is_empty() {
        return Ok(());
    }
    for c in (0..=s.covered).rev() {
        let mut t = s.clone();
        t.covered = c;
        let k = ueber
            .iter()
            .filter_map(|d| unter_decke_mit(&t, h, d, Some(t.hole())))
            .fold(t.air(h), f64::min);
        if k >= ziel - 1e-9 || c == 0 {
            s.covered = c;
            return Ok(());
        }
    }
    Ok(())
}

/// Prüfergebnis je Treppe für Meldungen nach einer Deckenänderung.
#[derive(Clone, Debug, PartialEq)]
pub struct Befund {
    pub lower: usize,
    pub nr: u32,
    pub kopfhoehe_mm: i64,
    /// Decken über dem Lauf ohne passende Treppenöffnung.
    pub ohne_oeffnung: Vec<u32>,
    /// Innenauftritt in mm, wenn er den Mindestauftritt unterschreitet.
    pub innenauftritt_mm: Option<i64>,
    /// Endet die Treppe auf einem Teilgeschoss, das sich geändert hat oder
    /// fehlt, der Grund.
    pub ziel: Option<String>,
}
impl Befund {
    pub fn kennung(&self) -> Kennung {
        Kennung { lower: self.lower, nr: self.nr }
    }
    /// Mindestauftritt gewendelter Stufen nach DIN 18065 eingehalten.
    pub fn ziel_ok(&self) -> bool {
        self.ziel.is_none()
    }
    pub fn auftritt_ok(&self) -> bool {
        self.innenauftritt_mm.is_none()
    }
    pub fn ok(&self) -> bool {
        self.kopfhoehe_mm as f64 >= KOPFHOEHE * 1000. - 0.5 && self.ohne_oeffnung.is_empty()
    }
}
/// Prüft das Ziel auf einem Teilgeschoss gegen die aktuelle Halbebene.
fn ziel_befund(book: &Book, s: &Stair) -> Option<String> {
    let alt = s.art.ziel.as_ref()?;
    match super::auftrag::ziel(book, s, alt.teil) {
        Err(e) => Some(e),
        Ok(z) if (z.hoehe - alt.hoehe).abs() > 0.0005 => Some(format!(
            "TG-{:02} liegt jetzt {} m über dem Antritt statt {} m",
            alt.teil,
            format!("{:.2}", z.hoehe).replace('.', ","),
            format!("{:.2}", alt.hoehe).replace('.', ",")
        )),
        Ok(_) => None,
    }
}
pub fn befunde(book: &Book) -> Vec<Befund> {
    let Some(h) = &book.house else {
        return vec![];
    };
    h.stairs
        .iter()
        .filter(|s| s.lower + 1 < h.levels.len())
        .map(|s| {
            let soll = rechteck(s.hole());
            Befund {
                lower: s.lower,
                nr: s.nr,
                kopfhoehe_mm: (kopfhoehe(s, h, &book.decken) * 1000.).round() as i64,
                ohne_oeffnung: decken_ueber(&book.decken, s)
                    .filter(|d| {
                        !d.oeffnungen
                            .iter()
                            .any(|o| o.name == name(h, *s) && o.kontur == soll)
                    })
                    .map(|d| d.id)
                    .collect(),
                innenauftritt_mm: s.auftritt_unterschritten().map(|(i, _)| (i * 1000.).round() as i64),
                ziel: ziel_befund(book, s),
            }
        })
        .collect()
}

/// Führt die Treppenöffnungen aller Mehrschichtdecken der oberen Ebene nach.
/// `neu = None` schließt sie. Jede Änderung läuft über den Deckenauftrag.
pub fn nachfuehren(
    decken: &Decken,
    h: &House,
    k: Kennung,
    neu: Option<&Stair>,
) -> Result<Decken, String> {
    let titel = name(h, k);
    let mut out = decken.clone();
    let ids: Vec<u32> = out.auf_ebene(k.lower + 1).map(|d| d.id).collect();
    for id in ids {
        let d = out.get(id).ok_or("Decke fehlt.")?;
        let alt = d.oeffnungen.iter().find(|o| o.name == titel).map(|o| o.id);
        let auftrag = match neu.filter(|s| ueberlappt(s.bounds(), &d.kontur)) {
            Some(s) => {
                let kontur = rechteck(s.hole());
                if d.oeffnungen.iter().any(|o| o.name == titel && o.kontur == kontur) {
                    continue;
                }
                DeckenAuftrag::Oeffnung {
                    decke: id,
                    oeffnung: Oeffnung {
                        id: alt.unwrap_or(0),
                        name: titel.clone(),
                        kontur,
                        schichten: None,
                    },
                }
            }
            None => match alt {
                Some(o) => DeckenAuftrag::OeffnungEntfernen { decke: id, id: o },
                None => continue,
            },
        };
        out = auftrag.anwenden(&out)?.0;
    }
    Ok(out)
}
