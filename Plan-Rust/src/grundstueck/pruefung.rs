//! Prüfungen am Grundstück: Bezugssystem, Innenringe, Auswahl,
//! Grenzübertritt und Kontrollstrecken. Die Flächenoperationen rechnen
//! um einen lokalen Bezugspunkt, damit große Gitterwerte nicht an
//! Genauigkeit verlieren.
use super::*;
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};

pub(super) type Ring = Vec<[f64; 2]>;
pub(super) type Shape = Vec<Ring>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stufe {
    Ok,
    Hinweis,
    Fehler,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Thema {
    Bezug,
    Innenring,
    Auswahl,
    Grenze,
    Kontrolle,
    Kontext,
    /// LAND-03
    Entwurf,
    Flaeche,
    Umgebung,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Meldung {
    pub stufe: Stufe,
    pub thema: Thema,
    pub text: String,
}
pub(super) fn m(stufe: Stufe, thema: Thema, text: impl Into<String>) -> Meldung {
    Meldung { stufe, thema, text: text.into() }
}

pub(crate) fn mitte<'a>(p: impl Iterator<Item = &'a XY>) -> XY {
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for q in p {
        for i in 0..2 {
            min[i] = min[i].min(q[i]);
            max[i] = max[i].max(q[i]);
        }
    }
    if !min[0].is_finite() {
        return [0.; 2];
    }
    [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5]
}
pub(super) fn rahmen<'a>(p: impl Iterator<Item = &'a XY>) -> Option<[XY; 2]> {
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for q in p {
        for i in 0..2 {
            min[i] = min[i].min(q[i]);
            max[i] = max[i].max(q[i]);
        }
    }
    min[0].is_finite().then_some([min, max])
}
pub(super) fn abstand(a: [XY; 2], b: [XY; 2]) -> f64 {
    let dx = (b[0][0] - a[1][0]).max(a[0][0] - b[1][0]).max(0.);
    let dy = (b[0][1] - a[1][1]).max(a[0][1] - b[1][1]).max(0.);
    dx.hypot(dy)
}

fn verschoben(r: &[XY], o: XY) -> Ring {
    r.iter().map(|p| [p[0] - o[0], p[1] - o[1]]).collect()
}
pub(super) fn form(f: &Flurstueck, o: XY) -> Shape {
    std::iter::once(&f.aussen).chain(f.innen.iter()).map(|r| verschoben(r, o)).collect()
}
pub(super) fn op(a: &Vec<Shape>, b: &Vec<Ring>, rule: OverlayRule) -> Vec<Shape> {
    a.overlay_as::<i64>(b, rule, FillRule::EvenOdd)
}
pub(super) fn inhalt(s: &[Shape]) -> f64 {
    s.iter()
        .map(|sh| {
            let mut it = sh.iter().map(|r| einlesen::flaeche_signiert(r).abs());
            it.next().unwrap_or(0.) - it.sum::<f64>()
        })
        .sum()
}
pub(super) fn zurueck(s: Vec<Shape>, o: XY) -> Vec<Vec<Vec<XY>>> {
    s.into_iter()
        .map(|sh| sh.into_iter().map(|r| r.into_iter().map(|p| [p[0] + o[0], p[1] + o[1]]).collect()).collect())
        .collect()
}
pub(super) fn bezugspunkt(f: &[&Flurstueck]) -> XY {
    f.first().map_or([0.; 2], |f| [f.aussen[0][0].floor(), f.aussen[0][1].floor()])
}
fn vereinigt(f: &[&Flurstueck], o: XY) -> Vec<Shape> {
    let mut acc: Vec<Shape> = Vec::new();
    for x in f {
        let s = form(x, o);
        acc = if acc.is_empty() { op(&vec![s], &vec![], OverlayRule::Union) } else { op(&acc, &s, OverlayRule::Union) };
    }
    acc
}
/// Vereinigung der gewählten Flurstücke in Gitterkoordinaten.
pub(crate) fn vereinigung(f: &[&Flurstueck]) -> Vec<Vec<Vec<XY>>> {
    let o = bezugspunkt(f);
    zurueck(vereinigt(f, o), o)
}
pub(super) fn schnitt(a: &Flurstueck, b: &Flurstueck, o: XY) -> f64 {
    inhalt(&op(&vec![form(a, o)], &form(b, o), OverlayRule::Intersect))
}

impl Grundstueck {
    /// Prüft das Grundstück gegen Gebäudeumrisse in lokalen Metern und die
    /// Projektvermessung. Fehler zuerst.
    pub(crate) fn pruefen(&self, gebaeude: &[(String, Vec<Pt>)], projekt: Option<&System>) -> Vec<Meldung> {
        let mut out = Vec::new();
        self.bezug_pruefen(projekt, &mut out);
        let eigene = self.gewaehlt();
        let gewaehlt: Vec<&Flurstueck> = eigene.iter().collect();
        self.flurstuecke_pruefen(&mut out);
        self.umgebung_pruefen(&mut out);
        // Innenringe
        if let Some(k) = &self.kataster {
            for f in &k.flurstuecke {
                if f.innen.is_empty() {
                    continue;
                }
                let loch: f64 = f.innen.iter().map(|r| einlesen::flaeche_signiert(r).abs()).sum();
                let s = if self.auswahl.contains(&f.kennung) { Stufe::Hinweis } else { Stufe::Ok };
                out.push(m(s, Thema::Innenring, format!(
                    "Flurstück {} hat {} Innenring{} mit {:.2} m². Nutzbare Fläche {:.2} m².",
                    f.kennung,
                    f.innen.len(),
                    if f.innen.len() == 1 { "" } else { "e" },
                    loch,
                    f.flaeche()
                )));
            }
        }
        // Auswahl
        let o = bezugspunkt(&gewaehlt);
        let union = vereinigt(&gewaehlt, o);
        if gewaehlt.is_empty() {
            out.push(m(Stufe::Hinweis, Thema::Auswahl, "Noch kein Flurstück gewählt."));
        } else {
            let summe: f64 = gewaehlt.iter().map(|f| f.flaeche()).sum();
            out.push(m(Stufe::Ok, Thema::Auswahl, format!(
                "{} Flurstück{} gewählt · {:.2} m²{}.",
                gewaehlt.len(),
                if gewaehlt.len() == 1 { "" } else { "e" },
                inhalt(&union),
                if (summe - inhalt(&union)).abs() > 0.01 { format!(" (Summe der Einzelflächen {summe:.2} m²)") } else { String::new() }
            )));
            if union.len() > 1 {
                out.push(m(Stufe::Hinweis, Thema::Auswahl, format!("Die Auswahl besteht aus {} getrennten Teilen.", union.len())));
            }
            for (i, a) in gewaehlt.iter().enumerate() {
                for b in &gewaehlt[i + 1..] {
                    let x = schnitt(a, b, o);
                    if x > 0.01 {
                        out.push(m(Stufe::Fehler, Thema::Grenze, format!("Flurstücke {} und {} überlappen um {x:.2} m². Amtliche Daten prüfen.", a.kennung, b.kennung)));
                    }
                }
            }
        }
        // Grenzübertritt
        match (self.lage, gewaehlt.is_empty()) {
            (Some(lage), false) => {
                let rings: Vec<Ring> = union.iter().flatten().cloned().collect();
                for (name, ring) in gebaeude {
                    if ring.len() < 3 {
                        continue;
                    }
                    let g: Ring = ring.iter().map(|&p| {
                        let q = lage.gitter(p);
                        [q[0] - o[0], q[1] - o[1]]
                    }).collect();
                    let aus = inhalt(&op(&vec![vec![g.clone()]], &rings, OverlayRule::Difference));
                    if aus > 0.01 {
                        let weit = ring
                            .iter()
                            .map(|&p| lage.gitter(p))
                            .filter(|&p| !innerhalb(&gewaehlt, p))
                            .count();
                        out.push(m(Stufe::Fehler, Thema::Grenze, format!(
                            "Grenzübertritt: „{name}“ liegt mit {aus:.2} m² außerhalb der gewählten Flurstücke oder in einem Innenring ({weit} Ecken außerhalb)."
                        )));
                    } else {
                        out.push(m(Stufe::Ok, Thema::Grenze, format!("„{name}“ liegt innerhalb der gewählten Flurstücke.")));
                    }
                }
            }
            _ if !gebaeude.is_empty() => out.push(m(Stufe::Hinweis, Thema::Grenze, "Grenzen erst nach Auswahl der Flurstücke prüfbar.")),
            _ => {}
        }
        // Kontrollstrecken
        for c in &self.kontrollen {
            out.push(self.kontrolle(c));
        }
        if self.kontrollen.is_empty() && self.kataster.is_some() {
            out.push(m(Stufe::Hinweis, Thema::Kontrolle, "Noch keine Kontrollstrecke. Eine gemessene Strecke zwischen zwei Grenzpunkten eintragen."));
        }
        out.sort_by(|a, b| b.stufe.cmp(&a.stufe));
        out
    }

    fn bezug_pruefen(&self, projekt: Option<&System>, out: &mut Vec<Meldung>) {
        out.push(m(Stufe::Ok, Thema::Bezug, format!("Grundstück in {}.", self.bezug.text())));
        if let Some(k) = &self.kataster {
            for h in &k.quelle.meldungen {
                out.push(m(Stufe::Hinweis, Thema::Bezug, format!("{}: {h}", k.quelle.datei)));
            }
        }
        if let Some(s) = projekt {
            match Bezug::erkennen(&s.crs) {
                Ok(e) if e.bezug != self.bezug => out.push(m(Stufe::Fehler, Thema::Bezug, format!(
                    "Falsches Bezugssystem: Die Projektvermessung nutzt {}, das Grundstück {}.",
                    e.bezug.text(),
                    self.bezug.text()
                ))),
                Ok(_) => {
                    if let (Some(l), Ok(v)) = (self.lage, Lage::aus_vermessung(s, self.bezug)) {
                        let d = (l.ursprung[0] - v.ursprung[0]).hypot(l.ursprung[1] - v.ursprung[1]);
                        if d > 0.01 || (l.drehung - v.drehung).abs() > 1e-4 {
                            out.push(m(Stufe::Hinweis, Thema::Bezug, format!("Lage weicht um {d:.3} m und {:.4}° von der Projektvermessung ab.", l.drehung - v.drehung)));
                        }
                    }
                }
                Err(_) => out.push(m(Stufe::Hinweis, Thema::Bezug, format!("Projektvermessung „{}“ ist kein erkanntes EPSG-System. Lage manuell prüfen.", s.crs))),
            }
        }
        let kat = self.kataster.as_ref().and_then(|k| rahmen(k.flurstuecke.iter().flat_map(|f| f.aussen.iter())));
        for c in &self.kontext {
            for h in &c.quelle.meldungen {
                out.push(m(Stufe::Hinweis, Thema::Kontext, format!("{}: {h}", c.quelle.datei)));
            }
            let nord = match c.art {
                KontextArt::Karte => format!("Bild oben {:+.2}° zu Gitternord, Maßstab 1:{}", c.nord, c.massstab.unwrap_or(0)),
                _ => format!("Geografisch Nord {:+.3}° zu Gitternord, Abbildungsfaktor {:.5}", c.nord, c.faktor),
            };
            out.push(m(Stufe::Ok, Thema::Kontext, format!("{} · {} · {} · nicht amtlich · {}", c.quelle.datei, c.quelle.hinweis, c.quelle.bezug.text(), nord)));
            if let (Some(a), Some(b)) = (kat, rahmen(c.linien.iter().flat_map(|l| l.punkte.iter()))) {
                let d = abstand(a, b);
                if d > 1000. {
                    out.push(m(Stufe::Fehler, Thema::Bezug, format!(
                        "Falsches Bezugssystem? Kontext {} liegt {:.1} km neben dem Kataster.",
                        c.quelle.datei,
                        d / 1000.
                    )));
                }
            }
        }
    }

    fn kontrolle(&self, c: &Kontrollstrecke) -> Meldung {
        let (Some(a), Some(b)) = (self.grenzpunkt(c.von), self.grenzpunkt(c.bis)) else {
            return m(Stufe::Fehler, Thema::Kontrolle, format!("{}: Kein amtlicher Grenzpunkt innerhalb von {FANG} m.", c.name));
        };
        let gitter = (b[0] - a[0]).hypot(b[1] - a[1]);
        // Gemessen wird in der Örtlichkeit, gespeichert im Gitter. Der
        // Abbildungsfaktor der UTM-Projektion wird herausgerechnet.
        let k = bezug::abbildung_bei(self.bezug, [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]).map_or(1., |x| x.faktor);
        let boden = gitter / k;
        let d = boden - c.gemessen;
        let text = format!(
            "{}: gemessen {:.3} m, Kataster {:.3} m (Gitter {:.3} m, Faktor {:.5}), Abweichung {:+.1} cm, zulässig {:.1} cm.",
            c.name, c.gemessen, boden, gitter, k, d * 100., c.toleranz * 100.
        );
        m(if d.abs() <= c.toleranz { Stufe::Ok } else { Stufe::Fehler }, Thema::Kontrolle, text)
    }
}

fn innerhalb(f: &[&Flurstueck], p: XY) -> bool {
    f.iter().any(|f| innen_punkt(p, &f.aussen) && !f.innen.iter().any(|h| innen_punkt(p, h)))
}
