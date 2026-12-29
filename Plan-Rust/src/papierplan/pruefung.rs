//! ENT-04 · Gegenproben am Vorschlag: gelesene Maßzahlen gegen gemessene
//! Strecken, Einzelmaße gegen das Gesamtmaß, unabhängige Kontrollmaße, Räume
//! ohne Zugang und offene Lesarten. Zwei Fassungen desselben Plans lassen sich
//! Bauteil für Bauteil vergleichen.
use super::*;
use masse::{deuten, meter, zulaessig};

/// Eine geprüfte Strecke.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Probe {
    /// Teile, aus denen die Strecke besteht. Leer bei Kontrollmaßen.
    pub teile: Vec<u32>,
    pub name: String,
    pub soll: f64,
    pub gemessen: f64,
    pub grenze: f64,
}
impl Probe {
    /// Beschriftung minus Vergleichswert.
    pub fn abweichung(&self) -> f64 {
        self.soll - self.gemessen
    }
    pub fn stimmt(&self) -> bool {
        self.abweichung().abs() <= self.grenze + 1e-9
    }
    pub fn text(&self) -> String {
        let vorzeichen = if self.abweichung() > 0. { "+" } else { "" };
        let gegen = if self.teile.len() > 1 { "Gesamtmaß" } else { "gemessen" };
        format!(
            "{}: Angabe {} m, {gegen} {} m, Abweichung {vorzeichen}{} m bei zulässigen {} m",
            self.name,
            meter(self.soll),
            meter(self.gemessen),
            meter(self.abweichung()),
            meter(self.grenze)
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Hinweis {
    pub teil: Option<u32>,
    /// Ort auf dem Blatt.
    pub punkt: Option<Pt>,
    pub text: String,
    /// Ohne Klärung ist das Ergebnis falsch oder die Übernahme gesperrt.
    pub schwer: bool,
}

/// Gelesene Maßzahlen gegen die gemessenen Strecken.
pub(super) fn masszahlen(b: &Blatt) -> Vec<Probe> {
    b.teile
        .iter()
        .filter(|t| t.gilt())
        .filter_map(|t| {
            let Was::Mass { a, b: e, text } = &t.was else { return None };
            let gemessen = a.dist(*e);
            let soll = deuten(text, gemessen).ok()?;
            Some(Probe {
                teile: vec![t.nr],
                name: format!("{} „{text}“", t.name()),
                soll,
                gemessen,
                grenze: zulaessig(gemessen, b.punkt()),
            })
        })
        .collect()
}

struct Glied {
    nr: u32,
    quer: bool,
    lage: f64,
    von: f64,
    bis: f64,
    wert: Option<f64>,
}

/// Summe der Einzelmaße gegen ein Gesamtmaß über dieselbe Strecke. Hier zählen
/// nur die Beschriftungen, der Maßstab des Blatts spielt keine Rolle.
pub(super) fn kettensummen(b: &Blatt) -> Vec<Probe> {
    let glieder: Vec<Glied> = b
        .teile
        .iter()
        .filter(|t| t.gilt())
        .filter_map(|t| {
            let Was::Mass { a, b: e, text } = &t.was else { return None };
            let quer = (a.x - e.x).abs() < (a.y - e.y).abs();
            let (lage, u, v) = if quer { ((a.x + e.x) / 2., a.y, e.y) } else { ((a.y + e.y) / 2., a.x, e.x) };
            let wert = deuten(text, a.dist(*e)).ok();
            Some(Glied { nr: t.nr, quer, lage, von: u.min(v), bis: u.max(v), wert })
        })
        .collect();
    let nah = 3. * b.punkt() + 0.01;
    let mut aus = Vec::new();
    for g in &glieder {
        let Some(gesamt) = g.wert else { continue };
        // Andere Kette gleicher Richtung, die genau diese Strecke teilt.
        let mut lagen: Vec<f64> = glieder
            .iter()
            .filter(|k| {
                let beginnt = (k.von - g.von).abs() <= nah && k.bis < g.bis - nah;
                k.quer == g.quer && (k.lage - g.lage).abs() > nah && beginnt
            })
            .map(|k| k.lage)
            .collect();
        lagen.sort_by(f64::total_cmp);
        lagen.dedup_by(|a, b| (*a - *b).abs() <= nah);
        for lage in lagen {
            let mut kette: Vec<&Glied> = glieder
                .iter()
                .filter(|k| k.quer == g.quer && (k.lage - lage).abs() <= nah && k.von >= g.von - nah && k.bis <= g.bis + nah)
                .collect();
            kette.sort_by(|a, b| a.von.total_cmp(&b.von));
            let dicht = kette.windows(2).all(|w| (w[0].bis - w[1].von).abs() <= nah);
            let ganz = kette.last().is_some_and(|k| (k.bis - g.bis).abs() <= nah);
            let summe: Option<f64> = kette.iter().map(|k| k.wert).sum();
            let (true, true, Some(summe)) = (dicht, ganz, summe) else { continue };
            aus.push(Probe {
                teile: kette.iter().map(|k| k.nr).chain([g.nr]).collect(),
                name: format!("Summe aus {} Maßen gegen M{}", kette.len(), g.nr),
                soll: summe,
                gemessen: gesamt,
                // Jede Zahl ist auf 5 mm gerundet.
                grenze: 0.005 * (kette.len() + 1) as f64,
            });
        }
    }
    aus
}

/// Unabhängige Kontrollmaße.
pub(super) fn kontrollen(b: &Blatt) -> Vec<Probe> {
    b.kontrollen
        .iter()
        .map(|k| {
            let gemessen = k.a.dist(k.b);
            Probe { teile: Vec::new(), name: k.name.clone(), soll: k.soll, gemessen, grenze: zulaessig(gemessen, b.punkt()) }
        })
        .collect()
}

/// Mitten der Räume, zu denen kein Zugang gezeichnet ist. Eine Öffnung mit
/// offener Art zählt als möglicher Zugang.
pub(super) fn raeume_ohne_zugang(b: &Blatt) -> Vec<Pt> {
    let d = grundriss(b.teile.iter().filter(|t| t.gilt()).map(|t| (t.nr, &t.was)));
    let mut zugaenge: Vec<(Pt, f64)> = Vec::new();
    for t in b.teile.iter().filter(|t| t.gilt()) {
        if let Was::Oeffnung { wand, mitte, typ, .. } = &t.was {
            let dicke = match b.teil(*wand).map(|w| &w.was) {
                Ok(Was::Wand { dicke, .. }) => *dicke,
                _ => 0.,
            };
            if *typ != Typ::Fenster {
                zugaenge.push((*mitte, dicke));
            }
        }
    }
    let abstand = |p: Pt, a: Pt, b: Pt| {
        let t = (skalar(p - a, b - a) / skalar(b - a, b - a).max(1e-12)).clamp(0., 1.);
        p.dist(a + (b - a) * t)
    };
    raeume::erkennen(&d)
        .into_iter()
        .filter(|r| {
            !zugaenge.iter().any(|(p, dicke)| {
                (0..r.punkte.len()).any(|i| {
                    let (a, b) = (r.punkte[i], r.punkte[(i + 1) % r.punkte.len()]);
                    abstand(*p, a, b) <= dicke / 2. + 0.05
                })
            })
        })
        .map(|r| r.mitte)
        .collect()
}

/// Ab dieser Größe eines Bildpunkts gehen dünne Linien verloren.
const GROB: f64 = 0.015;

/// Alles, was vor der Übernahme zu klären ist oder danach offen bleibt.
pub(super) fn hinweise(b: &Blatt) -> Vec<Hinweis> {
    let mut aus = Vec::new();
    let ort = |nr: u32| b.teil(nr).ok().map(|t| t.was.ort());
    let proben = kontrollen(b).into_iter().chain(masszahlen(b)).chain(kettensummen(b));
    for p in proben.filter(|p| !p.stimmt()) {
        let teil = p.teile.last().copied();
        aus.push(Hinweis { teil, punkt: teil.and_then(ort), text: p.text(), schwer: true });
    }
    for t in b.teile.iter().filter(|t| matches!(t.stand, Stand::Vorschlag | Stand::Angenommen)) {
        let Some(g) = &t.unsicher else { continue };
        let (text, schwer) = match &t.was {
            Was::Oeffnung { breite, .. } => {
                (format!("{}, {} m breit: {g}", t.name(), meter(*breite)), offener_grund(&t.was).is_some())
            }
            Was::Wand { .. } | Was::Treppe { .. } => (format!("{}: {g}", t.name()), false),
            Was::Raum { .. } | Was::Mass { .. } => continue,
        };
        aus.push(Hinweis { teil: Some(t.nr), punkt: ort(t.nr), text, schwer });
    }
    for p in raeume_ohne_zugang(b) {
        let text = "Raum ohne Tür. Vielleicht ist eine Öffnung verdeckt oder nicht gezeichnet.".into();
        aus.push(Hinweis { teil: None, punkt: Some(p), text, schwer: false });
    }
    for s in &b.stellen {
        aus.push(Hinweis { teil: None, punkt: Some(s.punkt), text: s.text.clone(), schwer: false });
    }
    let mut allgemein = |text: String| aus.push(Hinweis { teil: None, punkt: None, text, schwer: false });
    let zahl = |f: fn(&Was) -> bool| b.teile.iter().filter(|t| t.gilt() && !t.stand.uebernommen() && f(&t.was)).count();
    let masse = zahl(|w| matches!(w, Was::Mass { text, .. } if text.is_empty()));
    if masse > 0 {
        allgemein(format!("{} ohne gelesene Maßzahl", anzahl(masse, "Maß", "Maße")));
    }
    let namenlos = zahl(|w| matches!(w, Was::Raum { name, .. } if name.is_empty()));
    if namenlos > 0 {
        allgemein(format!("{} ohne gelesenen Namen", anzahl(namenlos, "Raum", "Räume")));
    }
    if b.punkt() > GROB {
        allgemein(format!(
            "Ein Bildpunkt steht für {} mm. Dünne Linien wie Maßketten, Glas und Stufen können fehlen.",
            (b.punkt() * 1000.).round()
        ));
    }
    if b.kontrollen.is_empty() {
        allgemein("Noch kein unabhängiges Kontrollmaß. Am besten eines quer zum Maß, das den Maßstab setzt.".into());
    }
    aus
}

/// Unterschiede zweier Blätter, gemessen im Modell.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Vergleich {
    /// Teil im ersten und im zweiten Blatt mit dem Abstand in Metern.
    pub waende: Vec<(u32, u32, f64)>,
    pub oeffnungen: Vec<(u32, u32, f64)>,
    pub nur_erstes: Vec<u32>,
    pub nur_zweites: Vec<u32>,
    /// Öffnungen, die auf beiden Blättern verschieden gelesen sind.
    pub andere_art: Vec<(u32, u32)>,
}
impl Vergleich {
    pub fn groesster(&self) -> f64 {
        self.waende.iter().chain(&self.oeffnungen).map(|p| p.2).fold(0., f64::max)
    }
}
/// Größter Abstand, bis zu dem zwei Lesarten dasselbe Bauteil meinen.
const GLEICH: f64 = 0.15;

pub(super) fn vergleichen(x: &Blatt, y: &Blatt) -> Vergleich {
    let mut v = Vergleich::default();
    let teile = |b: &Blatt| -> Vec<(u32, Was)> {
        b.teile
            .iter()
            .filter(|t| t.gilt() && matches!(t.was, Was::Wand { .. } | Was::Oeffnung { .. }))
            .map(|t| (t.nr, ins_modell(&t.was, &b.lage)))
            .collect()
    };
    let mut rechts = teile(y);
    for (nr, was) in teile(x) {
        let abstand = |o: &Was| match (&was, o) {
            (Was::Wand { a, b, .. }, Was::Wand { a: c, b: d, .. }) => wandabstand((*a, *b), (*c, *d)),
            (Was::Oeffnung { mitte: p, .. }, Was::Oeffnung { mitte: q, .. }) => Some(p.dist(*q)),
            _ => None,
        };
        let bestes = rechts
            .iter()
            .enumerate()
            .filter_map(|(i, o)| abstand(&o.1).filter(|d| *d <= GLEICH).map(|d| (i, d)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, d)) = bestes else {
            v.nur_erstes.push(nr);
            continue;
        };
        let (nr2, anderes) = rechts.remove(i);
        if let (Was::Oeffnung { typ, .. }, Was::Oeffnung { typ: typ2, .. }) = (&was, &anderes) {
            if typ != typ2 {
                v.andere_art.push((nr, nr2));
            }
            v.oeffnungen.push((nr, nr2, d));
        } else {
            v.waende.push((nr, nr2, d));
        }
    }
    v.nur_zweites = rechts.iter().map(|t| t.0).collect();
    v
}

/// Größter Achsabstand paralleler Wände, wenn sie sich mindestens zur Hälfte
/// nebeneinander erstrecken.
pub(super) fn wandabstand((a, b): (Pt, Pt), (c, d): (Pt, Pt)) -> Option<f64> {
    let (u, v) = (richtung(a, b), richtung(c, d));
    if (u.x * v.y - u.y * v.x).abs() > 0.05 {
        return None;
    }
    let laufend = |p: Pt| skalar(p - a, u);
    let daneben = |p: Pt| ((p.x - a.x) * u.y - (p.y - a.y) * u.x).abs();
    let (s, t) = (laufend(c).min(laufend(d)), laufend(c).max(laufend(d)));
    let gemeinsam = t.min(a.dist(b)) - s.max(0.);
    (gemeinsam > 0.5 * a.dist(b).min(c.dist(d))).then(|| daneben(c).max(daneben(d)))
}

/// Dasselbe Teil in Modellkoordinaten.
pub(super) fn ins_modell(was: &Was, lage: &Lage) -> Was {
    let mut w = was.clone();
    match &mut w {
        Was::Wand { a, b, .. } | Was::Mass { a, b, .. } => (*a, *b) = (lage.punkt(*a), lage.punkt(*b)),
        Was::Treppe { start, ende, .. } => (*start, *ende) = (lage.punkt(*start), lage.punkt(*ende)),
        Was::Oeffnung { mitte, .. } => *mitte = lage.punkt(*mitte),
        Was::Raum { punkt, .. } => *punkt = lage.punkt(*punkt),
    }
    w
}
