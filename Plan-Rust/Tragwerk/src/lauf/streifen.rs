//! Horizontale Streifen als Rechteckstäbe auf linearer Winkler-Bettung.
//! Überdeckung auf der Achse starr mit der Platte verbunden. Überstände
//! bleiben Teil des elastischen Balkens. Keine Boden- oder Tragfähigkeitsnachweise.
use crate::{
    anschluss::linie::Linie,
    bilanz::Quelle,
    fem::{norm, Netz, Punkt},
    plan::{Bauteil, Plan, Pt},
    system::{minus, plus, System, R},
};
use std::collections::{BTreeMap, BTreeSet};

/// Identischer räumlicher Bezug beider Netze. Bei Anschlussresultierenden
/// beschreibt der Bereich den Träger der stückweise linearen Prüffunktion.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Messung {
    pub teil: String,
    pub fall: String,
    pub ort_m: Punkt,
    pub groesse: String,
    pub einheit: String,
    pub werte: [f64; 2],
    pub grenze: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bereich: Option<[Punkt; 2]>,
}
impl Messung {
    pub fn ueber(&self) -> bool {
        (self.werte[1] - self.werte[0]).abs() > self.grenze
    }
}

pub const ART: &str = "Streifenfundament";
impl Plan {
    pub fn streifen(
        &mut self,
        token: String,
        titel: String,
        geschoss: usize,
        ziel: String,
        linie: [Punkt; 2],
        breite: f64,
        hoehe: f64,
    ) -> R<()> {
        if self.index(&token).is_some()
            || !token.starts_with("fundament/")
            || self.index(&ziel).is_none()
            || geschoss >= self.geschosse.len()
            || ![breite, hoehe, norm(minus(linie[0], linie[1]))]
                .iter()
                .all(|x| x.is_finite() && *x > 1e-5)
            || linie.iter().flatten().any(|v| !v.is_finite())
            || (linie[0][2] - linie[1][2]).abs() > 1e-9
        {
            return Err(format!(
                "{token} · {titel} · Achse, Bezug oder Maße der Gründung prüfen."
            ));
        }
        let [a, b] = linie.map(|[x, y, _]| Pt { x, y });
        // Erst nach vollständiger Übernahme den Hinweis des allgemeinen
        // Imports durch das konkrete Fachmodell ersetzen.
        self.meldungen.retain(|m| {
            m.kennung != token || !m.grund.starts_with("Fundamente werden nicht übernommen.")
        });
        self.teile.push(Bauteil {
            token,
            art: ART.into(),
            geschoss,
            a,
            b,
            dicke: breite,
            hoehe,
            bezug: Some(ziel),
            fach: Quelle {
                linie: Some(linie),
                titel: Some(titel),
                ..Default::default()
            },
        });
        Ok(())
    }
}

/// Schnitt der realen Achse mit der Platte. Auch außerhalb liegende
/// Endpunkte sind zulässig, nicht aber ein still überbrücktes Loch.
pub fn kontakt(p: &Plan, t: &Bauteil) -> R<[f64; 2]> {
    let id = t.bezug.as_deref().ok_or("Plattenbezug fehlt.")?;
    let platte = &p.teile[p.index(id).ok_or("Platte fehlt.")?];
    let [a, b] = t.fach.linie.ok_or("Achse fehlt.")?;
    let d = minus(b, a);
    let kreuz = |a: Punkt, b: Punkt| a[0] * b[1] - a[1] * b[0];
    let mut schnitt = vec![0., 1.];
    let ring = &platte.fach.kontur;
    for (&x, &y) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        let v = minus(y, x);
        let r = minus(x, a);
        let det = kreuz(d, v);
        if det.abs() > 1e-10 {
            let u = kreuz(r, v) / det;
            let w = kreuz(r, d) / det;
            if (-1e-8..=1. + 1e-8).contains(&w) && u > 0. && u < 1. {
                schnitt.push(u);
            }
        }
    }
    schnitt.sort_by(f64::total_cmp);
    schnitt.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let innen = |u: f64| {
        let q = plus(a, d.map(|x| x * u));
        let mut drin = false;
        for (&x, &y) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            let v = minus(y, x);
            if kreuz(v, minus(q, x)).abs() < 1e-8
                && (0..2).all(|i| q[i] >= x[i].min(y[i]) - 1e-8 && q[i] <= x[i].max(y[i]) + 1e-8)
            {
                return true;
            }
            if (x[1] > q[1]) != (y[1] > q[1]) && q[0] < x[0] + (q[1] - x[1]) * v[0] / v[1] {
                drin = !drin;
            }
        }
        drin
    };
    let mut bereich: Option<[f64; 2]> = None;
    for v in schnitt.windows(2).filter(|v| innen((v[0] + v[1]) * 0.5)) {
        if let Some(b) = &mut bereich {
            if b[1] != v[0] {
                return Err(format!(
                    "{} · Getrennte Auflagebereiche. Gründung teilen.",
                    t.token
                ));
            }
            b[1] = v[1];
        } else {
            bereich = Some([v[0], v[1]]);
        }
    }
    bereich.ok_or_else(|| format!("{} · Keine Überdeckung mit {id}.", t.token))
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ansatz {
    pub ks: f64,
    pub kontakt: [f64; 2],
}
impl Ansatz {
    pub fn pruefen(&self) -> R<()> {
        let [a, b] = self.kontakt;
        if !(0.001..=1e6).contains(&self.ks) || !(0. <= a && a < b && b <= 1.) {
            return Err("Bettung in MN/m³ und Anfang und Ende des starren Verbunds auf der Achse von 0 bis 1 angeben.".into());
        }
        Ok(())
    }
    pub(super) fn koppeln(&self, s: &mut System, t: &Bauteil) -> R<()> {
        self.pruefen()?;
        let id = &t.token;
        let ziel = t.bezug.as_ref().ok_or("Plattenbezug fehlt.")?;
        let k = s
            .teile
            .iter()
            .find(|q| &q.id == ziel && q.rolle == crate::bilanz::Rolle::Tragend && q.flaeche)
            .ok_or_else(|| format!("{id} · {ziel} muss als tragende Platte modelliert sein."))?;
        if k.bettung.is_some() || s.auflagerflaechen.iter().any(|a| &a.id == ziel) {
            return Err(format!("{id} · Zusätzliche Flächenbettung auf {ziel} entfernen. Doppellagerung ausgeschlossen."));
        }
        let [a, b] = t.fach.linie.ok_or("Fundamentachse fehlt.")?;
        let oben = self.kontakt.map(|r| plus(a, minus(b, a).map(|x| r * x)));
        let lot = |q: Punkt| super::flaechen::lot(k, [q[0], q[1]]);
        let unten = [lot(oben[0])?, lot(oben[1])?];
        if unten.iter().zip(oben).any(|(q, r)| q[2] <= r[2]) {
            return Err(format!(
                "{id} · Lage der Platte über der Fundamentachse prüfen."
            ));
        }
        s.verbund.push(Linie {
            nur_enden: false,
            id: id.clone(),
            ziel: ziel.clone(),
            oben,
            unten,
        });
        s.streifen.insert(id.clone(), self.ks);
        Ok(())
    }
}

/// Die vertikale Verschiebung am lotrechten Arm ist exakt die seines
/// Bezugsknotens. Die Bodenfeder wirkt daher dort mit demselben Hebelarm
/// in X und Y. Sie darf nicht noch einmal am abhängigen Ende wirken.
pub(crate) fn einsetzen(s: &System, m: &mut Netz) -> R<()> {
    if s.streifen.is_empty() {
        return Ok(());
    }
    let bezug = m
        .arme
        .iter()
        .map(|a| (a.ende, a))
        .collect::<BTreeMap<_, _>>();
    let mut belegt = BTreeSet::new();
    for (id, &ks) in &s.streifen {
        let mut flaeche = BTreeMap::<usize, f64>::new();
        for &(i, j, b, _, _) in m.staebe.iter().filter(|v| &v.4 == id) {
            let a = b * norm(minus(m.punkte[i], m.punkte[j])) / 2.;
            for k in [i, j] {
                *flaeche.entry(k).or_default() += a;
            }
        }
        if flaeche.is_empty() || !(0.001..=1e6).contains(&ks) {
            return Err(format!(
                "{id} · Tragender Fundamentstab und Bettungsmodul fehlen."
            ));
        }
        let mut reduktion = BTreeMap::new();
        for (i, a) in flaeche {
            let j = if let Some(v) = bezug.get(&i) {
                if &v.id != id
                    || v.vektor[0].hypot(v.vektor[1]) > 1e-8
                    || bezug.contains_key(&v.bezug)
                {
                    return Err(format!(
                        "{id} · Nur direkte lotrechte Kopplung an die Platte zulässig."
                    ));
                }
                v.bezug
            } else {
                i
            };
            if !belegt.insert(j)
                || m.fix.get(&j).is_some_and(|x| x[2])
                || m.federn.get(&j).is_some_and(|x| x[2] != 0.)
                || m.polster.iter().any(|p| p.knoten.contains(&j))
            {
                return Err(format!(
                    "{id} · Weitere vertikale Lagerung bei {:.4?} m prüfen.",
                    m.punkte[j]
                ));
            }
            if m.lager.insert(j) {
                m.verteilt.insert(j);
            }
            m.fix.entry(j).or_default();
            m.federn.entry(j).or_default()[2] = 1000. * ks * a;
            m.sohlen.entry(id.clone()).or_default().push((i, j, a));
            reduktion.insert(i, j);
        }
        if s.streifen_integral {
            for &(a, b, breite, _, _) in m.staebe.iter().filter(|v| &v.4 == id) {
                let c = 1000. * ks * breite * norm(minus(m.punkte[a], m.punkte[b])) / 6.;
                m.sohlmatrix.push((reduktion[&a], reduktion[&b], c));
            }
        }
    }
    Ok(())
}

/// Das Gleichungssystem führt Federn am reduzierten Freiheitsgrad.
/// Für Schnitt, Ausgabe und geometrische Steifigkeit gehört Rz an den
/// Stab. Die lotrechte Verschiebung der Kraft erzeugt kein Zusatzmoment.
impl Netz {
    pub fn anschlusskraefte(&self, f: &crate::fem::Fall) -> Vec<([f64; 6], [f64; 6])> {
        let idx = self
            .lager
            .iter()
            .enumerate()
            .map(|(i, &n)| (n, i))
            .collect::<BTreeMap<_, _>>();
        let rueck = self
            .sohlen
            .values()
            .flatten()
            .filter(|(i, j, _)| i != j)
            .map(|&(i, j, _)| (i, f.lager[idx[&j]][2]))
            .collect::<BTreeMap<_, _>>();
        self.arme
            .iter()
            .zip(&f.armkraefte)
            .map(|(arm, v)| {
                let (mut e, mut b) = (v.am_ende, v.am_bezug);
                if let Some(&z) = rueck.get(&arm.ende) {
                    e[2] -= z;
                    b[2] += z;
                }
                (e, b)
            })
            .collect()
    }
}

pub(crate) fn druck(
    m: &Netz,
    f: &crate::fem::Fall,
    werte: &mut BTreeMap<String, super::Sohldruck>,
) {
    let idx = m
        .lager
        .iter()
        .enumerate()
        .map(|(i, &n)| (n, i))
        .collect::<BTreeMap<_, _>>();
    let mut zusatz = vec![0.; m.punkte.len()];
    for &(i, j, c) in &m.sohlmatrix {
        // Unabhängig vom Lösungsweg als Integral der linearen Pressung
        // gegen die Ansatzfunktion jeder Ecke zurückrechnen.
        let delta = c * (f.u[j][2] - f.u[i][2]) * 0.001;
        zusatz[i] += delta;
        zusatz[j] -= delta;
    }
    for (id, knoten) in &m.sohlen {
        let mut b = super::Sohldruck {
            streifen: Vec::new(),
            flaeche_m2: 0.,
            kraft_kn: 0.,
            druck_kpa: [f64::INFINITY, f64::NEG_INFINITY],
            orte_m: [[0.; 3]; 2],
            zug_kn: 0.,
            rest_kn: 0.,
        };
        let tiefe = m.staebe.iter().find(|v| &v.4 == id).unwrap().3 / 2.;
        for &(i, j, a) in knoten {
            let r = f.lager[idx[&j]][2];
            // Bei konsistenter Bettung ist R/A ein gewichtetes Mittel.
            // Die örtliche Pressung kommt aus der örtlichen Setzung.
            let p = -m.federn[&j][2] * f.u[i][2] * 0.001 / a;
            let ort = minus(m.punkte[i], [0., 0., tiefe]);
            for k in 0..2 {
                if if k == 0 {
                    p < b.druck_kpa[0]
                } else {
                    p > b.druck_kpa[1]
                } {
                    b.druck_kpa[k] = p;
                    b.orte_m[k] = ort;
                }
            }
            b.streifen.push((ort, a, r, p));
            b.flaeche_m2 += a;
            b.kraft_kn += r;
            if m.sohlmatrix.is_empty() {
                b.zug_kn += (-r).max(0.);
            }
            b.rest_kn = b.rest_kn.max((r - p * a + zusatz[j]).abs());
        }
        if !m.sohlmatrix.is_empty() {
            // Tatsächlichen Zuganteil der stückweise linearen Pressung
            // integrieren, auch bei Vorzeichenwechsel im Teilintervall.
            let druck = knoten
                .iter()
                .zip(&b.streifen)
                .map(|(&(i, _, _), v)| (i, v.3))
                .collect::<BTreeMap<_, _>>();
            for &(i, j, breite, _, _) in m.staebe.iter().filter(|v| &v.4 == id) {
                let (p, q) = (druck[&i], druck[&j]);
                let zug = if p.max(q) <= 0. {
                    -(p + q) / 2.
                } else if p.min(q) < 0. {
                    p.min(q).powi(2) / (2. * (p - q).abs())
                } else {
                    0.
                };
                b.zug_kn += zug * breite * norm(minus(m.punkte[i], m.punkte[j]));
            }
        }
        werte.insert(id.clone(), b);
    }
}
