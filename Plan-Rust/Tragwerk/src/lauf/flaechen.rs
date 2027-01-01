//! Freie PLAN-Flächen im gemeinsamen Modell. Die Bilanz entsteht aus den
//! tatsächlich angesetzten Lastzeilen und den Knoten des gelösten Netzes.
use crate::{
    anschluss::{Anschluss, Stelle},
    bilanz::Rolle,
    fem::{norm, Netz, Punkt},
    gebaeude::{netto, Ansatz, Art},
    plan::{Bauteil, Plan},
    system::{kreuz, minus, plus, Körper, Last, System, R},
    Bettung,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Funktion {
    #[default]
    Offen,
    Schale,
    Last,
    Ausschluss,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    pub funktion: Funktion,
    pub quelle: String,
    pub material: String,
    pub e_gpa: f64,
    pub nu: f64,
    pub wichte: f64,
    pub g: f64,
    pub q: f64,
    /// G und Q als Betrag je realem Quadratmeter. Eigengewicht stets lotrecht.
    pub richtung: Punkt,
    pub versatz_z: f64,
    pub bettung: f64,
    /// Erwarteter Nahtpartner oder Empfänger der Ersatzlast.
    pub ziel: String,
    /// Lotrechte starre Arme statt einer direkten Naht.
    pub arme: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verbund: Vec<[[f64; 2]; 2]>,
    /// Die eingezeichneten Linien erzwingen eine identische Netzteilung.
    /// Bei Punktanschlüssen bleiben ihre Zwischenknoten frei.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nur_enden: bool,
    /// Koordinaten in der globalen Mittelfläche, Freiheitsgrade X Y Z φx φy φz.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lager: Vec<(Punkt, [bool; 6])>,
    /// Angriffspunkt der statisch äquivalenten Ersatzlast am Empfänger.
    pub einleitung: [f64; 2],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bilanz {
    pub objekt: String,
    pub titel: String,
    pub funktion: Funktion,
    pub quelle: String,
    pub flaeche: f64,
    pub dicke: f64,
    pub ziel: String,
    pub knoten: Vec<Punkt>,
    pub lasten: BTreeMap<String, [f64; 6]>,
}

impl Eingabe {
    pub fn ansatz(&self, t: &Bauteil, beleg: Option<bool>) -> R<Ansatz> {
        let mut a = Ansatz {
            beleg: self.quelle.trim().into(),
            art: Art::Ohne,
            ..Default::default()
        };
        if self.funktion == Funktion::Offen {
            return Err("Tragfunktion wählen.".into());
        }
        if beleg.is_some_and(|b| b != (self.funktion == Funktion::Schale)) {
            return Err("Die belegte Tragangabe widerspricht der gewählten Rolle.".into());
        }
        if !(8..=2048).contains(&a.beleg.len()) {
            return Err("Quelle oder Ausschlussgrund ergänzen.".into());
        }
        if self.funktion == Funktion::Ausschluss {
            return Ok(a);
        }
        if !t.fach.annahmen.is_empty() {
            return Err(t.fach.annahmen.join(" · "));
        }
        if self.ziel.is_empty() || self.ziel == t.token {
            return Err("Anschluss oder Lastempfänger wählen.".into());
        }
        if self.material.trim().is_empty()
            || !(0.01..=200.).contains(&self.wichte)
            || ![self.g, self.q].iter().all(|v| (0.0..=1e5).contains(v))
            || !self.richtung.iter().all(|x| x.is_finite())
            || !(norm(self.richtung) > 1e-9 && norm(self.richtung).is_finite())
        {
            return Err("Material, Wichte, Lasten und Wirkungsrichtung prüfen.".into());
        }
        if self.funktion == Funktion::Schale {
            if !(0.0..=1e6).contains(&self.bettung)
                || self.versatz_z.abs() > t.dicke
                || !self.versatz_z.is_finite()
                || !(self.e_gpa > 0. && self.e_gpa.is_finite())
                || !(-0.99..0.5).contains(&self.nu)
            {
                return Err("Steifigkeit, Bettung oder Höhenversatz prüfen. Versatz höchstens eine Bauteildicke.".into());
            }
            if t.hoehe > 0.
                && (self.versatz_z != 0. || self.bettung != 0. || self.g != 0. || self.q != 0.)
            {
                return Err(
                    "Kellerwand nur mit Eigengewicht und direktem Anschluss ansetzen.".into(),
                );
            }
            if self
                .lager
                .iter()
                .any(|(q, fix)| q.iter().any(|v| !v.is_finite()) || !fix.contains(&true))
            {
                return Err("Punktlager mit Ort und gesperrten Freiheitsgraden angeben.".into());
            }
            a.art = Art::Schale;
            a.material = self.material.trim().into();
            a.e_gpa = self.e_gpa;
            a.nu = self.nu;
            a.wichte = self.wichte;
            a.g = self.g;
            a.q = self.q;
        } else if t.hoehe > 0. {
            return Err("Für Kellerwände ist die Ersatzlast nicht definiert.".into());
        }
        a.pruefen(t)?;
        Ok(a)
    }
    fn einheit(&self) -> Punkt {
        self.richtung.map(|x| x / norm(self.richtung))
    }
}

/// Lot auf die unbeschränkte Bauteilebene. Die Lage im eigentlichen
/// Polygon und die Kantenkette sind zusätzlich im Netz zu prüfen.
pub fn projektion(ring: &[Punkt], [x, y]: [f64; 2]) -> Option<Punkt> {
    let a = *ring.first()?;
    for w in ring[1..].windows(2) {
        let n = kreuz(minus(w[0], a), minus(w[1], a));
        if n[2].abs() > 1e-10 {
            let z = a[2] - ((x - a[0]) * n[0] + (y - a[1]) * n[1]) / n[2];
            if [x, y, z].iter().all(|v| v.is_finite() && v.abs() <= 1e5) {
                return Some([x, y, z]);
            }
        }
    }
    None
}
pub(super) fn lot(k: &Körper, xy: [f64; 2]) -> R<Punkt> {
    projektion(&crate::polygon::ringe(k)?[0], xy)
        .ok_or_else(|| format!("{} · Lot auf die Anschlussfläche nicht bestimmbar.", k.id))
}

/// Bei einer lotrechten Wand ist der obere Abschluss die Anschlusskante.
/// Die Netzprüfung verlangt einen tatsächlichen Knoten auf dem Bauteil.
fn auflager(k: &Körper, xy: [f64; 2]) -> R<Punkt> {
    let ring = crate::polygon::ringe(k)?.remove(0);
    if let Some(q) = projektion(&ring, xy) {
        return Ok(q);
    }
    let z = ring.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
    let ort = [xy[0], xy[1], z];
    if ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .any(|(&a, &b)| {
            norm(minus(a, ort)) < 1e-8 || crate::polygon::parameter(a, b, ort).is_some()
        })
    {
        Ok(ort)
    } else {
        Err(format!("{} · Kein Wandkopf bei {ort:.4?} m.", k.id))
    }
}

// Schwerpunkt ebener, auch konkaver Schalen. Löcher unabhängig vom Umlaufsinn abziehen.
fn schwerpunkt(k: &Körper) -> R<Punkt> {
    let mut sum = [0.; 3];
    for (i, r) in crate::polygon::ringe(k)?.iter().enumerate() {
        let mut teil = [0.; 3];
        let mut fl = 0.;
        for w in r[1..].windows(2) {
            let v = kreuz(minus(w[0], r[0]), minus(w[1], r[0]));
            let a = norm(v) * v[2].signum() / 2.;
            teil = plus(teil, plus(plus(r[0], w[0]), w[1]).map(|x| x * a / 3.));
            fl += a;
        }
        if fl.abs() < 1e-10 {
            return Err("Keine projizierbare Lastfläche.".into());
        }
        sum = plus(
            sum,
            teil.map(|x| x * fl.signum() * if i == 0 { 1. } else { -1. }),
        );
    }
    let a = netto(k)?;
    Ok(sum.map(|x| x / a))
}

pub fn koppeln(s: &mut System, p: &Plan, daten: &BTreeMap<String, Eingabe>) -> R<()> {
    for t in p.teile.iter().filter(|t| t.frei()) {
        let d = daten
            .get(&t.token)
            .ok_or_else(|| format!("{} · Ansatz fehlt.", t.token))?;
        let k = s
            .teile
            .iter_mut()
            .find(|k| k.id == t.token)
            .ok_or("Fläche fehlt.")?;
        if d.funktion != Funktion::Schale {
            continue;
        }
        k.versatz = Some([0., 0., d.versatz_z]);
        for &(ort, fix) in &d.lager {
            if s.lager.iter().any(|v| norm(minus(v.ort, ort)) < 1e-7) {
                return Err(format!("{} · Doppeltes Lager bei {ort:.4?} m.", t.token));
            }
            s.lager.push(crate::Lager {
                ort,
                fix,
                ..Default::default()
            });
        }
        if d.bettung > 0. {
            k.bettung = Some(Bettung {
                ks: d.bettung,
                nur_druck: false,
                quelle: d.quelle.clone(),
                grenze_kpa: None,
                setzung_mm: None,
            });
        }
        for l in s
            .lasten
            .iter_mut()
            .filter(|l| l.quelle == t.token && !l.eigengewicht)
        {
            l.v = d.einheit().map(|x| -l.v[2] * x);
        }
    }
    for t in p.teile.iter().filter(|t| t.frei()) {
        let d = &daten[&t.token];
        if d.funktion == Funktion::Ausschluss {
            continue;
        }
        let k = s
            .teile
            .iter()
            .find(|k| k.id == t.token)
            .ok_or("Fläche fehlt.")?;
        let ziel = s
            .teile
            .iter()
            .find(|k| k.id == d.ziel && k.flaeche && k.rolle == Rolle::Tragend)
            .ok_or_else(|| {
                format!(
                    "{} · Anschlussfläche {} fehlt oder trägt nicht.",
                    t.token, d.ziel
                )
            })?;
        if d.funktion == Funktion::Schale {
            for &[a, b] in &d.verbund {
                s.verbund.push(crate::anschluss::linie::Linie {
                    nur_enden: d.nur_enden,
                    id: t.token.clone(),
                    ziel: d.ziel.clone(),
                    oben: [lot(k, a)?, lot(k, b)?],
                    unten: [auflager(ziel, a)?, auflager(ziel, b)?],
                });
            }
            for &xy in &d.arme {
                s.arme.push(Anschluss {
                    id: t.token.clone(),
                    ziel: d.ziel.clone(),
                    stelle: Stelle::Global(lot(k, xy)?),
                    bezug: Stelle::Global(auflager(ziel, xy)?),
                });
            }
        } else {
            let ort = lot(ziel, d.einleitung)?;
            let hebel = minus(schwerpunkt(k)?, ort);
            let area = netto(k)?;
            for (fall, betrag) in [("G", d.g), ("Q", d.q)] {
                let mut v = d.einheit().map(|x| x * betrag * area);
                if fall == "G" {
                    v[2] -= area * t.dicke * d.wichte;
                }
                if norm(v) == 0. {
                    continue;
                }
                s.lasten.push(Last {
                    fall: fall.into(),
                    id: d.ziel.clone(),
                    quelle: t.token.clone(),
                    punkt: Some(ort),
                    v,
                    moment: Some(kreuz(hebel, v)),
                    ..Default::default()
                });
            }
        }
    }
    Ok(())
}

pub fn bilanz(
    s: &System,
    p: &Plan,
    m: &Netz,
    daten: &BTreeMap<String, Eingabe>,
) -> R<BTreeMap<String, Bilanz>> {
    let mut aus = BTreeMap::new();
    let knoten = |id: &str| {
        m.schalen
            .iter()
            .filter(|(_, _, teil)| teil == id)
            .flat_map(|(q, ..)| q.iter().copied())
            .collect::<BTreeSet<_>>()
    };
    for t in p.teile.iter().filter(|t| t.frei()) {
        let id = &t.token;
        let d = &daten[id];
        let k = s
            .teile
            .iter()
            .find(|k| &k.id == id)
            .ok_or("Fläche fehlt.")?;
        let mut b = Bilanz {
            objekt: t.kennung().into(),
            titel: t.titel(),
            funktion: d.funktion,
            quelle: d.quelle.clone(),
            dicke: t.dicke,
            flaeche: netto(k)?,
            ziel: d.ziel.clone(),
            knoten: vec![],
            lasten: BTreeMap::new(),
        };
        let hier = knoten(id);
        if d.funktion == Funktion::Schale {
            for &(ort, _) in &d.lager {
                if !hier
                    .iter()
                    .any(|i| m.lager.contains(i) && norm(minus(m.punkte[*i], ort)) < 1e-7)
                {
                    return Err(format!(
                        "{id} · Lager bei {ort:.4?} m liegt nicht auf der Schale."
                    ));
                }
            }
            b.knoten = hier
                .intersection(&knoten(&d.ziel))
                .map(|&i| m.punkte[i])
                .collect();
            b.knoten.extend(
                m.arme
                    .iter()
                    .filter(|a| &a.id == id && a.ziel == d.ziel)
                    .map(|a| m.punkte[a.ende]),
            );
            if b.knoten.len() < 2 {
                return Err(format!(
                    "{id} · Keine durchgehende Verbindung zu {}. Höhenlage und Anschlüsse prüfen.",
                    d.ziel
                ));
            }
        } else if !hier.is_empty() {
            return Err(format!("{id} · Unzulässiger Steifigkeitsansatz."));
        }
        for (i, l) in s.lasten.iter().enumerate().filter(|(_, l)| &l.quelle == id) {
            if let Some(o) = l.punkt {
                if !b.knoten.contains(&o) {
                    b.knoten.push(o)
                }
            }
            let v = b.lasten.entry(l.fall.clone()).or_insert([0.; 6]);
            for (x, y) in v.iter_mut().zip(m.eingabezeilen[i]) {
                *x += y;
            }
        }
        if (d.funktion == Funktion::Ausschluss) != b.lasten.is_empty() {
            return Err(format!("{id} · Lastbilanz widerspricht der Rolle."));
        }
        aus.insert(id.clone(), b);
    }
    Ok(aus)
}

/// Dieselbe Winkler-Bettung mit konsistenter Matrix statt auf die
/// Diagonale summierten Knotenfedern. Die vorhandene Integration für
/// Auflagerflächen führt K, Reaktionen und Druckbilanz gemeinsam.
pub fn netto_bettung(s: &mut System) -> R<()> {
    s.streifen_integral = !s.streifen.is_empty();
    use crate::polster::{Auflager, Wirkung};
    let mut neu = vec![];
    for t in &s.teile {
        let Some(b) = &t.bettung else { continue };
        if b.nur_druck
            || b.grenze_kpa.is_some()
            || b.setzung_mm.is_some()
            || !(0.001..=1e7).contains(&b.ks)
        {
            return Err(format!(
                "{} · Für die konsistente Bettung linearen Kontakt und Flächenmodul prüfen.",
                t.id
            ));
        }
        let mitte = schwerpunkt(t)?;
        let ring = crate::polygon::ringe(t)?.remove(0);
        let mass = |j: usize| {
            2. * ring
                .iter()
                .map(|q| (q[j] - mitte[j]).abs())
                .fold(0., f64::max)
        };
        neu.push(Auflager {
            id: t.id.clone(),
            name: format!("Bettung {}", t.id),
            mitte,
            laenge_m: mass(0),
            breite_m: mass(1),
            winkel_grad: 0.,
            ks_mn_m3: b.ks,
            beleg: b.quelle.clone(),
            wirkung: Some(Wirkung::Nettoplatte),
        });
    }
    for t in &mut s.teile {
        t.bettung = None;
    }
    s.auflagerflaechen.extend(neu);
    Ok(())
}
