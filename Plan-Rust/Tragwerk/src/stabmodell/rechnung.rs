//! Übergabe an den vorhandenen Löser und Auswertung seiner Ergebnisse.
use super::{beweglich, Einwirkung, Modell, Nachweis, Zustand, FAELLE, FAKTOREN, P2};
use crate::{
    bilanz::Rolle,
    fem::{self, biegelinie::Linie, norm, Lauf, Netz, Punkt},
    plan::Plan,
    stabschnitt,
    system::{hash, Kombination, Körper, Lager, Last, System},
};
use std::{collections::BTreeMap, sync::atomic::AtomicBool};

/// Ab dieser Verschiebung in mm ist ein System praktisch beweglich.
const ZU_WEICH: f64 = 1000.;

/// Schnittgrößen an einer Stelle. Zug ist positiv, beim Träger auch Zug unten.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Schnitt {
    /// Normalkraft in kN.
    pub n: f64,
    /// Querkraft in Richtung der Querschnittshöhe und der Breite in kN.
    pub v: P2,
    /// Moment um die starke und die schwache Achse in kNm.
    pub m: P2,
    /// Torsionsmoment in kNm.
    pub t: f64,
    /// Verschiebung in X, Y und Z in mm.
    pub u: Punkt,
    /// Träger: Durchbiegung gegen die Verbindungslinie der Auflager in mm,
    /// nach unten positiv. Stütze: waagrechte Verschiebung in mm.
    pub w: f64,
}
/// Werte aller Fälle in der Reihenfolge von [`FAELLE`]. An Knoten stehen zwei
/// Stationen mit gleichem Abstand, links und rechts davon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    /// Abstand vom Anfang des Trägers oder vom Fuß der Stütze in m.
    pub x: f64,
    pub werte: [Schnitt; 4],
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Verlauf {
    pub stationen: Vec<Station>,
}
impl Verlauf {
    pub fn laenge(&self) -> f64 {
        self.stationen.last().map_or(0., |s| s.x)
    }
    /// Stelle und Wert mit dem größten Betrag.
    pub fn groesster(&self, fall: usize, wert: impl Fn(&Schnitt) -> f64) -> P2 {
        self.stationen.iter().map(|s| [s.x, wert(&s.werte[fall])]).fold([0.; 2], |a, b| {
            if b[1].abs() > a[1].abs() {
                b
            } else {
                a
            }
        })
    }
    /// Station unmittelbar vor oder nach der Stelle `x`.
    pub(super) fn ufer(&self, x: f64, davor: bool) -> Option<&Station> {
        let mut hier = self.stationen.iter().filter(|s| (s.x - x).abs() < GLEICH);
        if davor {
            hier.next()
        } else {
            hier.next_back()
        }
    }
}
/// Stationen mit kleinerem Abstand in m gehören zu einem Knoten.
pub(super) const GLEICH: f64 = 1e-6;

#[derive(Clone, Debug)]
pub struct Werte {
    /// Je Auflager und Fall Kräfte in kN und Momente in kNm, wie sie vom
    /// Auflager auf das Tragwerk wirken.
    pub reaktionen: Vec<[[f64; 6]; 4]>,
    /// Summe der Lasten je Fall in kN, aus den Lasten des Modells gebildet.
    pub last: [Punkt; 4],
    /// Summe der einzelnen Auflagerkräfte je Fall in kN.
    pub reaktion: [Punkt; 4],
    pub verlaeufe: BTreeMap<String, Verlauf>,
    pub nachweise: Vec<Nachweis>,
}

pub(super) fn system(m: &Modell) -> System {
    let mut s = System {
        name: "Stabmodell".into(),
        revision: "PLAN".into(),
        teilung: 2,
        ..Default::default()
    };
    s.teile = m
        .staebe
        .iter()
        .map(|t| Körper {
            id: t.id.clone(),
            rolle: Rolle::Tragend,
            punkte: Some([t.von, t.bis]),
            versatz: Some([0.; 3]),
            gelenke: Some(t.gelenke),
            b: t.masse[0],
            h: t.masse[1],
            material: format!("{:?}", t.stoff),
            e_gpa: t.e_gpa,
            nu: Some(if t.stoff == crate::ueberschlag::Stoff::Beton { 0.2 } else { 0.3 }),
            g_gpa: t.g_gpa,
            stahlprofil: t.profil.clone(),
            profildrehung: t.drehung,
            raster: Some(stabschnitt::Raster { teilung: 20, stationen: vec![] }),
            ..Default::default()
        })
        .collect();
    s.lager = m
        .lager
        .iter()
        .map(|l| Lager { ort: l.ort, fix: l.fix, feder: l.feder, kontakt: None })
        .collect();
    s.lasten = m.lasten.iter().map(last).collect();
    let da: Vec<bool> = [false, true].map(|q| m.lasten.iter().any(|l| l.veraenderlich == q)).to_vec();
    for f in 2..4 {
        s.kombinationen.push(Kombination {
            name: FAELLE[f].into(),
            faktoren: (0..2).filter(|&i| da[i]).map(|i| (FAELLE[i].to_owned(), FAKTOREN[f][i])).collect(),
        });
    }
    s
}
fn last(l: &Einwirkung) -> Last {
    Last {
        fall: FAELLE[usize::from(l.veraenderlich)].into(),
        id: l.stab.clone(),
        v: l.wert,
        punkt: l.punkt,
        ..Default::default()
    }
}
/// Summe der Lasten unmittelbar aus dem Modell, ohne den Löser.
fn lastsumme(m: &Modell) -> [Punkt; 4] {
    let mut gq = [[0.; 3]; 2];
    for l in &m.lasten {
        let laenge = match l.punkt {
            Some(_) => 1.,
            None => m.staebe.iter().find(|s| s.id == l.stab).map_or(0., super::Stab::laenge),
        };
        (0..3).for_each(|i| gq[usize::from(l.veraenderlich)][i] += l.wert[i] * laenge);
    }
    FAKTOREN.map(|f| std::array::from_fn(|i| f[0] * gq[0][i] + f[1] * gq[1][i]))
}
pub(super) fn abstand(a: Punkt, b: Punkt) -> f64 {
    norm(std::array::from_fn(|i| a[i] - b[i]))
}

pub(super) fn rechnen(m: &mut Modell, stop: &AtomicBool) -> Zustand {
    if m.lasten.is_empty() {
        return Zustand::Offen("Auf diese Stäbe wirkt keine Last.".into());
    }
    let s = system(m);
    m.pruefwert = hash(&s);
    let netz = match s.netz(&Plan::neu()) {
        Ok(n) => n,
        Err(grund) => return Zustand::Offen(format!("Das Stabmodell ist nicht rechenbar: {grund}")),
    };
    let grund = match fem::mit_abbruch(&netz, false, stop) {
        Ok(l) if l.faelle.iter().all(|f| f.spitze().1 <= ZU_WEICH) => {
            return match auswerten(m, &s, &netz, &l) {
                Ok(w) => Zustand::Gerechnet(Box::new(w)),
                Err(grund) => Zustand::Offen(grund),
            };
        }
        Ok(_) => "Die Verschiebung ist größer als ein Meter.".to_owned(),
        Err(grund) => grund,
    };
    match beweglich::suchen(m, &s, stop) {
        Some(b) => Zustand::Beweglich(b),
        None => Zustand::Offen(format!("Das Stabmodell hat kein Gleichgewicht: {grund}")),
    }
}

fn auswerten(m: &Modell, s: &System, netz: &Netz, l: &Lauf) -> Result<Werte, String> {
    // Ohne veränderliche Last fehlt der Fall Q im Löser. Er ist dann null.
    let nr = FAELLE.map(|f| netz.faelle.iter().position(|n| n == f));
    let mut reaktionen = vec![[[0.; 6]; 4]; m.lager.len()];
    for (k, &knoten) in netz.lager.iter().enumerate() {
        let hier = m.lager.iter().position(|a| abstand(a.ort, netz.punkte[knoten]) < GLEICH);
        let ziel = hier.ok_or("Eine Auflagerkraft lässt sich nicht zuordnen.")?;
        for (f, nr) in nr.iter().enumerate() {
            if let Some(nr) = nr {
                reaktionen[ziel][f] = l.faelle[*nr].lager[k];
            }
        }
    }
    let last = lastsumme(m);
    let reaktion: [Punkt; 4] =
        std::array::from_fn(|f| std::array::from_fn(|i| reaktionen.iter().map(|r| r[f][i]).sum()));
    for f in 0..4 {
        let rest: Punkt = std::array::from_fn(|i| last[f][i] + reaktion[f][i]);
        if norm(rest) > 0.01_f64.max(0.001 * norm(last[f])) {
            return Err(format!("Auflagerkräfte und Lasten stehen im Fall {} nicht im Gleichgewicht.", FAELLE[f]));
        }
    }
    let mut verlaeufe: BTreeMap<String, Verlauf> = BTreeMap::new();
    for (t, k) in m.staebe.iter().zip(&s.teile) {
        let elemente: Vec<usize> =
            (0..netz.staebe.len()).filter(|&i| netz.staebe[i].4 == t.id).collect();
        let reihe = stabschnitt::auswerten(k, netz, l, &elemente)?;
        let ziel = verlaeufe.entry(t.bauteil.clone()).or_default();
        let mut anfang = BTreeMap::new();
        let mut x = 0.;
        for &e in &elemente {
            let laenge = abstand(netz.punkte[netz.staebe[e].0], netz.punkte[netz.staebe[e].1]);
            let mut linien = vec![];
            for nr in nr.iter().flatten() {
                let linie = Linie::neu(netz, &l.faelle[*nr], *nr, e);
                linien.push(linie.ok_or_else(|| format!("{} · Die Biegelinie lässt sich nicht auswerten.", t.titel))?);
            }
            anfang.insert(e, (x, laenge, linien));
            x += laenge;
        }
        for i in 0..reihe.cases[0].samples.len() {
            let ort = &reihe.cases[0].samples[i];
            let (ab, laenge, linien) = &anfang[&ort.element_index];
            let teil = ((ort.x_m - ab) / laenge).clamp(0., 1.);
            let mut werte = [Schnitt::default(); 4];
            for (j, (f, nr)) in nr.iter().enumerate().filter_map(|(f, n)| Some((f, (*n)?))).enumerate() {
                let [n, vy, vz, t, my, mz] = reihe.cases[nr].samples[i].values;
                let u = linien[j].u(teil);
                werte[f] = Schnitt { n, v: [-vz, -vy], m: [-my, mz], t, u, w: 0. };
            }
            ziel.stationen.push(Station { x: t.ab + ort.x_m, werte });
        }
    }
    for (bauteil, v) in &mut verlaeufe {
        wege(v, m.auflagerstellen.get(bauteil));
    }
    Ok(Werte { reaktionen, last, reaktion, verlaeufe, nachweise: vec![] })
}
/// Durchbiegung der Träger gegen die Auflager und Auslenkung der Stützen.
fn wege(v: &mut Verlauf, auflager: Option<&Vec<f64>>) {
    let Some(auflager) = auflager else {
        for s in &mut v.stationen {
            s.werte.iter_mut().for_each(|w| w.w = w.u[0].hypot(w.u[1]));
        }
        return;
    };
    let hoehen: Vec<(f64, [f64; 4])> = auflager
        .iter()
        .filter_map(|&x| Some((x, v.ufer(x, true)?.werte.map(|w| w.u[2]))))
        .collect();
    for s in &mut v.stationen {
        let rechts = hoehen.iter().position(|h| h.0 >= s.x - GLEICH).unwrap_or(hoehen.len());
        for (f, w) in s.werte.iter_mut().enumerate() {
            let linie = match (rechts.checked_sub(1).and_then(|i| hoehen.get(i)), hoehen.get(rechts)) {
                (Some(a), Some(b)) => a.1[f] + (b.1[f] - a.1[f]) * (s.x - a.0) / (b.0 - a.0),
                (Some(a), None) | (None, Some(a)) => a.1[f],
                (None, None) => 0.,
            };
            w.w = linie - w.u[2];
        }
    }
}
