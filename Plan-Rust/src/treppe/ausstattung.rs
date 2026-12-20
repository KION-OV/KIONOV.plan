//! Geländer an freien Seiten und Mengen einer Treppe.
use super::form::{Linie, Seiten};
use super::Stair;
use crate::{
    gebaeude::House,
    kern::{Doc, Kind, Pt},
};

/// Wunsch aus Werkzeug und Rechtsklickmenü. Wird beim Setzen mit den Wänden
/// des unteren Geschosses zu konkreten Seiten aufgelöst.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wahl {
    Keine,
    Einseitig,
    Beidseitig,
}
impl Wahl {
    pub const ALLE: [Wahl; 3] = [Wahl::Keine, Wahl::Einseitig, Wahl::Beidseitig];
    pub fn label(self) -> &'static str {
        match self {
            Self::Keine => "Kein Geländer",
            Self::Einseitig => "Einseitig",
            Self::Beidseitig => "Beidseitig",
        }
    }
    pub fn von(s: Seiten) -> Self {
        match s {
            Seiten::Keine => Self::Keine,
            Seiten::Links | Seiten::Rechts => Self::Einseitig,
            Seiten::Beide => Self::Beidseitig,
        }
    }
}

fn einheit(d: Pt) -> Pt {
    d * (1. / d.dist(Pt::default()).max(1e-12))
}
fn skalar(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}

/// Mengen für Liste, Kosten und Bericht.
#[derive(Clone, Debug, PartialEq)]
pub struct Mengen {
    pub steigungen: usize,
    pub auftritte: usize,
    pub podeste: usize,
    pub lauflinie: f64,
    pub trittflaeche: f64,
    pub podestflaeche: f64,
    pub gelaender: f64,
    /// Laufplatte und Stufenkeile bei Massivtreppen, sonst Wangen und Stufen.
    pub volumen: f64,
}

impl Stair {
    /// Seitenlinie links (`true`) oder rechts in Laufrichtung.
    pub fn seite(&self, links: bool) -> Vec<Pt> {
        self.linie().seite(if links { 1. } else { -1. })
    }
    /// Außenseite der Wendung. Bei geraden Läufen rechts.
    pub fn aussen_links(&self) -> bool {
        !self.art.knicke.is_empty() && !self.linie().linksdrehung(1)
    }
    /// Anteil der Seite, der an einer Wandfläche entlangläuft.
    pub fn an_wand(&self, links: bool, doc: &Doc) -> f64 {
        let seite = self.seite(links);
        let gesamt: f64 = seite.windows(2).map(|w| w[0].dist(w[1])).sum();
        let mut belegt = 0.;
        for w in seite.windows(2) {
            let (p, q) = (w[0], w[1]);
            let l = p.dist(q);
            if l < 1e-6 {
                continue;
            }
            let u = einheit(q - p);
            let mut best: f64 = 0.;
            for i in doc.items.iter().filter(|i| i.kind == Kind::Wall) {
                let d = i.b - i.a;
                let lw = d.dist(Pt::default());
                if lw < 1e-6 {
                    continue;
                }
                let v = einheit(d);
                if (u.x * v.y - u.y * v.x).abs() > 0.02 {
                    continue;
                }
                let n = Pt::new(-v.y, v.x);
                let mitte = (p + q) * 0.5;
                if (skalar(mitte - i.a, n).abs() - i.thick * 0.5).abs() > 0.06 {
                    continue;
                }
                let (a, b) = (skalar(p - i.a, v), skalar(q - i.a, v));
                let (a, b) = (a.min(b), a.max(b));
                best = best.max((b.min(lw) - a.max(0.)).max(0.));
            }
            belegt += best.min(l);
        }
        if gesamt > 0. {
            belegt / gesamt
        } else {
            0.
        }
    }
    /// Konkrete Seiten für einen Wunsch: nur freie Seiten, bei „einseitig“
    /// bevorzugt die Außenseite der Wendung.
    pub fn seiten_fuer(&self, wahl: Wahl, doc: &Doc) -> Seiten {
        let frei = |links: bool| self.an_wand(links, doc) < 0.5;
        let aussen = self.aussen_links();
        match wahl {
            Wahl::Keine => Seiten::Keine,
            Wahl::Einseitig => {
                let links = if frei(aussen) { aussen } else if frei(!aussen) { !aussen } else { aussen };
                if links {
                    Seiten::Links
                } else {
                    Seiten::Rechts
                }
            }
            Wahl::Beidseitig => match (frei(true), frei(false)) {
                (true, false) => Seiten::Links,
                (false, true) => Seiten::Rechts,
                _ => Seiten::Beide,
            },
        }
    }
    /// Handlauflinien im Grundriss, 5 cm innerhalb der Laufkante.
    pub fn gelaender_linien(&self) -> Vec<Vec<Pt>> {
        let s = self.art.gelaender.seiten;
        let innen = Linie::new(self.start, &self.art.knicke, self.end, (self.width - 0.10).max(0.1));
        let mut out = vec![];
        if s.links() {
            out.push(innen.seite(1.))
        }
        if s.rechts() {
            out.push(innen.seite(-1.))
        }
        out
    }
    pub fn mengen(&self, h: &House) -> Mengen {
        let stufen = self.stufen();
        let (mut tritt, mut podest, mut podeste) = (0., 0., 0);
        for s in &stufen {
            if s.podest {
                podest += s.flaeche();
                podeste += 1;
            } else {
                tritt += s.flaeche();
            }
        }
        let rise = self.rise(h);
        let lauflinie = self.len();
        let gelaender: f64 = self
            .gelaender_linien()
            .iter()
            .map(|l| {
                let plan: f64 = l.windows(2).map(|w| w[0].dist(w[1])).sum();
                (plan * plan + self.height(h).powi(2)).sqrt()
            })
            .sum();
        let schraeg = (lauflinie.powi(2) + self.height(h).powi(2)).sqrt();
        let d = self.art.bauart.laufplatte();
        let volumen = match self.art.bauart {
            super::form::Bauart::Massiv => {
                // Laufplatte unter der Lauflinie plus halbe Stufenkeile.
                schraeg * self.width * d + tritt * rise * 0.5 + podest * d
            }
            _ => tritt * d + podest * d + 2. * schraeg * 0.30 * d,
        };
        Mengen {
            steigungen: self.rises,
            auftritte: stufen.len() - podeste,
            podeste,
            lauflinie,
            trittflaeche: tritt,
            podestflaeche: podest,
            gelaender,
            volumen,
        }
    }
}

/// Mengentabelle „Treppen“, eine Zeile je Treppe. Ohne Treppen keine Tabelle,
/// damit Projekte ohne Treppe dieselben Listen behalten.
pub(crate) fn tabelle(book: &crate::detail::Book, m: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    let h = book.house.as_ref()?;
    if h.stairs.is_empty() {
        return None;
    }
    let zahl = |v: f64, n: usize| {
        let s = format!("{v:.n$}");
        if m.lang == 2 { s } else { s.replace('.', ",") }
    };
    let rows = h
        .stairs
        .iter()
        .enumerate()
        .filter(|(_, s)| s.lower + 1 < h.levels.len())
        .map(|(i, s)| {
            let q = s.mengen(h);
            vec![
                book.level_label(s.lower, m.lang, false),
                format!("T-{:02} {} · {}", i + 1, s.art.form.label(), s.art.bauart.label()),
                format!(
                    "{} × {} / {}",
                    q.steigungen,
                    zahl(s.rise(h) * 1000., 0),
                    zahl(s.going() * 1000., 0)
                ),
                format!("{} / {}", q.auftritte, q.podeste),
                zahl(q.lauflinie, 3),
                zahl(q.trittflaeche + q.podestflaeche, 4),
                zahl(q.gelaender, 3),
                zahl(q.volumen, 4),
            ]
        })
        .collect();
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(crate::mengen::Table {
        title: s("Treppen", "Scale", "Stairs", "Escaliers"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Treppe", "Scala", "Stair", "Escalier"),
            s("Steigungen × h / a mm", "Alzate × h / p mm", "Risers × h / g mm", "Marches × h / g mm"),
            s("Auftritte / Podeste", "Pedate / Pianerottoli", "Treads / Landings", "Marches / Paliers"),
            s("Lauflinie m", "Linea di passo m", "Walking line m", "Ligne de foulée m"),
            s("Tritt- und Podestfläche m²", "Pedate e pianerottoli m²", "Tread and landing area m²", "Surface marches et paliers m²"),
            s("Geländer m", "Parapetto m", "Railing m", "Garde-corps m"),
            s("Volumen m³", "Volume m³", "Volume m³", "Volume m³"),
        ],
        rows,
        info: s(
            "Ebene des Antritts. Geländerlänge geneigt. Volumen bei Massivtreppen mit Laufplatte und Stufenkeilen, sonst Trittstufen, Podest und Wangen.",
            "Piano di partenza. Lunghezza del parapetto inclinata. Volume per scale in c.a. con soletta e gradini, altrimenti pedate, pianerottolo e cosciali.",
            "Level of the first step. Railing length along the slope. Solid stairs include waist slab and step wedges, others treads, landing and stringers.",
            "Niveau de départ. Garde-corps en longueur inclinée. Escaliers massifs avec paillasse et marches, sinon marches, palier et limons.",
        ),
    })
}
