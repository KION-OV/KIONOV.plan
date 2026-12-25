//! STR-07: Auflagerpressung quer zur Plattenebene an Linienlagern.
//! σ = R / (Einflusslänge · Auflagertiefe) je FEM-Knoten gegen
//! kc,90 · fc,90,k · kmod / γM. Auflagertiefe, fc,90,k und kc,90 kommen mit
//! Quelle aus der Eingabe, hier ist kein Wert hinterlegt. Die Pressung gilt
//! als gleichmäßig über die Tiefe, eine Lastausbreitung wird nicht angesetzt.
use super::*;
use crate::linienlager;
use netz::Feld;

/// Beginn jeder Warnung zu einer nicht nachgewiesenen Auflagerpressung.
pub(super) const OFFEN: &str = "Auflagerpressung nicht ausgewertet";
pub(super) const ZUG: &str = "Abhebende Kraft am Linienlager";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pressung {
    /// Name des Linienlagers im Gesamtmodell.
    pub linie: String,
    /// Aufliegendes Maß rechtwinklig zur Lagerlinie.
    pub tiefe_mm: f64,
    /// Das Lager drückt in Richtung −z statt +z der Platte.
    pub gegen_z: bool,
    pub fc90k: f64,
    pub kc90: f64,
    pub beleg: String,
}
pub(super) fn pruefen(liste: &[Pressung], id: &str, s: &System) -> R<()> {
    let mut namen = BTreeSet::new();
    for a in liste {
        if !namen.insert(a.linie.as_str())
            || !s
                .linienlager
                .iter()
                .any(|l| l.name == a.linie && l.id == id)
        {
            return Err(format!(
                "Auflagerpressung {} · Linienlager dieser Platte fehlt oder ist doppelt zugeordnet.",
                a.linie
            ));
        }
        if !ok(a.tiefe_mm, 1., 5000.)
            || !ok(a.fc90k, 0.1, 50.)
            || !ok(a.kc90, 0.1, 5.)
            || !beleg(&a.beleg)
        {
            return Err(format!(
                "Auflagerpressung {} · Auflagertiefe, fc,90,k, kc,90 und Quelle ergänzen.",
                a.linie
            ));
        }
    }
    Ok(())
}

/// Lagerkraft eines Knotens, soweit sie zu dieser Linie gehört.
struct Stelle {
    knoten: usize,
    einfluss_m: f64,
    /// Position in den Reaktionen des Laufs.
    reaktion: usize,
    /// Anteil der Plattennormale je globaler Richtung.
    anteil: Punkt,
    /// Die Ecke ist von mehreren Linien fest gehalten. Der Lauf teilt ihre
    /// Kraft nicht auf, deshalb wird sie hier ganz angesetzt.
    gemeinsam: bool,
}
struct Linie<'a> {
    p: &'a Pressung,
    stellen: Vec<Stelle>,
}
#[derive(Serialize)]
pub(super) struct Ergebnis {
    pub linie: String,
    /// Druck über die ganze Linie, gemeinsam gehaltene Ecken voll enthalten.
    pub druck_kn: f64,
    pub zug_kn: f64,
    pub knoten: usize,
    pub kraft_kn: f64,
    pub einfluss_m: f64,
    pub ecke_gemeinsam: bool,
    pub sigma_mpa: f64,
    pub grenze_mpa: f64,
    pub eta: f64,
}
/// Knoten, Richtung, beteiligte Linien und Anteil an der Reaktion.
type Anteile = [(usize, usize, Vec<usize>, f64)];
fn stellen(
    index: usize,
    knoten: &[usize],
    n: Punkt,
    m: &Netz,
    anteile: &Anteile,
) -> R<Vec<Stelle>> {
    let laengen = knoten
        .windows(2)
        .map(|k| norm(minus(m.punkte[k[1]], m.punkte[k[0]])))
        .collect::<Vec<_>>();
    let mut aus = Vec::with_capacity(knoten.len());
    for (i, &k) in knoten.iter().enumerate() {
        let vorher = i.checked_sub(1).map_or(0., |j| laengen[j]);
        let nachher = laengen.get(i).copied().unwrap_or(0.);
        aus.push(Stelle {
            knoten: k,
            einfluss_m: 0.5 * (vorher + nachher),
            reaktion: m
                .lager
                .iter()
                .position(|j| *j == k)
                .ok_or("Knoten des Linienlagers fehlt in den Reaktionen.")?,
            anteil: [0.; 3],
            gemeinsam: false,
        });
    }
    for &(k, grad, ref linien, anteil) in anteile {
        if grad < 3 && linien.contains(&index) {
            if let Some(z) = aus.iter_mut().find(|z| z.knoten == k) {
                z.anteil[grad] = anteil * n[grad];
                z.gemeinsam |= linien.len() > 1 && n[grad].abs() > EPS;
            }
        }
    }
    Ok(aus)
}

pub(super) struct Auflager<'a> {
    linien: Vec<Linie<'a>>,
}
impl<'a> Auflager<'a> {
    /// Ordnet die eingetragenen Pressflächen den Linien des Laufs zu. Was sich
    /// nicht zuordnen lässt, steht als Warnung in `offen`.
    pub fn neu(
        id: &str,
        p: &'a Platte,
        b: &Feld,
        s: &System,
        (m, l): (&Netz, &Lauf),
        offen: &mut BTreeSet<String>,
    ) -> R<Self> {
        let mut linien = Vec::new();
        if p.auflager.is_empty() {
            offen.insert(format!("{OFFEN}. Auflagertiefe, fc,90,k und kc,90 mit Quelle eintragen oder die Pressung gesondert beurteilen."));
            return Ok(Self { linien });
        }
        let n = b.achsen_holz[2];
        let anteile = linienlager::reaktionsanteile(s, m)?;
        let auf_linie = anteile.iter().map(|a| (a.0, a.1)).collect::<BTreeSet<_>>();
        // Lager in Normalenrichtung, die zu keiner Linie gehören. Ein rein
        // seitliches Punktlager an einer Ecke zählt nicht dazu.
        let punktlager = b.knoten_m.keys().any(|&i| {
            m.lager.contains(&i)
                && (0..3).any(|j| {
                    n[j].abs() > EPS
                        && !auf_linie.contains(&(i, j))
                        && (m.fix.get(&i).is_some_and(|x| x[j])
                            || m.federn.get(&i).is_some_and(|x| x[j] != 0.))
                })
        });
        // Knoten weiterer Bauteile.
        let mut fremd = BTreeSet::new();
        for a in &m.staebe {
            fremd.extend([a.0, a.1]);
        }
        for a in m.schalen.iter().filter(|a| a.2 != id) {
            fremd.extend(a.0.iter().copied());
        }
        for a in &m.arme {
            fremd.extend([a.bezug, a.ende]);
        }
        if punktlager || b.knoten_m.keys().any(|k| fremd.contains(k)) {
            offen.insert(format!("{OFFEN} · Einzellager, Stützen, Unterzüge und angeschlossene Schalen. Der Lauf weist dafür keine eindeutige Kontaktkraft aus."));
        }
        let erster = l.faelle.first().ok_or("FEM-Ergebnis fehlt.")?;
        let (bild, _) = linienlager::bild(s, m, erster)?;
        for (index, (linie, r)) in s.linienlager.iter().zip(&bild).enumerate() {
            if linie.id != id {
                continue;
            }
            let Some(a) = p.auflager.iter().find(|a| a.linie == linie.name) else {
                offen.insert(format!("{OFFEN} · {} ohne Eingabe.", linie.name));
                continue;
            };
            if !linie.drehung.frei() {
                offen.insert(format!("{OFFEN} · {} mit Randmoment. Die Pressung ist nicht gleichmäßig über die Auflagertiefe.", linie.name));
                continue;
            }
            if r.knoten.iter().any(|k| fremd.contains(k)) {
                offen.insert(format!("{OFFEN} · {} mit weiteren Bauteilen am Lager. Die Kraft lässt sich der Platte nicht eindeutig zuordnen.", linie.name));
                continue;
            }
            linien.push(Linie {
                p: a,
                stellen: stellen(index, &r.knoten, n, m, &anteile)?,
            });
        }
        Ok(Self { linien })
    }
    /// `k` ist kmod / γM der Kombination.
    pub fn nachweisen(
        &self,
        f: &crate::fem::Fall,
        k: f64,
        offen: &mut BTreeSet<String>,
    ) -> R<Vec<Ergebnis>> {
        let mut aus = Vec::with_capacity(self.linien.len());
        for a in &self.linien {
            let p = a.p;
            let grenze = p.kc90 * p.fc90k * k;
            let mut r = Ergebnis {
                linie: p.linie.clone(),
                druck_kn: 0.,
                zug_kn: 0.,
                knoten: 0,
                kraft_kn: 0.,
                einfluss_m: 0.,
                ecke_gemeinsam: false,
                sigma_mpa: 0.,
                grenze_mpa: grenze,
                eta: 0.,
            };
            for z in &a.stellen {
                let w = f.lager.get(z.reaktion).ok_or("Lagerreaktion fehlt.")?;
                let kraft = dot([w[0], w[1], w[2]], z.anteil) * if p.gegen_z { -1. } else { 1. };
                // kN je m und mm entspricht N/mm².
                let sigma = kraft.max(0.) / (z.einfluss_m * p.tiefe_mm);
                let eta = sigma / grenze;
                if !eta.is_finite() {
                    return Err(format!("{} · Auflagerpressung nicht auswertbar.", p.linie));
                }
                r.druck_kn += kraft.max(0.);
                r.zug_kn += (-kraft).max(0.);
                if r.einfluss_m == 0. || eta > r.eta {
                    r.knoten = z.knoten;
                    r.kraft_kn = kraft;
                    r.einfluss_m = z.einfluss_m;
                    r.ecke_gemeinsam = z.gemeinsam;
                    r.sigma_mpa = sigma;
                    r.eta = eta;
                }
            }
            if r.zug_kn > 1e-6 * (1. + r.druck_kn) {
                offen.insert(format!(
                    "{ZUG} · {}. Lagerseite prüfen, abhebende Ecken verankern oder gesondert beurteilen.",
                    p.linie
                ));
            }
            aus.push(r);
        }
        Ok(aus)
    }
}

/// Linienlager der Platte, zu denen noch keine Eingabe besteht. Übernommen
/// werden Name und Lagerseite. Tiefe, Festigkeit, Beiwert und Quelle bleiben leer.
pub(super) fn vorschlagen(
    id: &str,
    p: &Platte,
    b: &Feld,
    s: &System,
    m: &Netz,
    l: &Lauf,
) -> R<Vec<Pressung>> {
    let n = b.achsen_holz[2];
    let mut seite = vec![0_f64; s.linienlager.len()];
    for (name, f) in m.faelle.iter().zip(&l.faelle) {
        if !m
            .design
            .iter()
            .any(|d| d.kind == "ULS_STR" && d.case == *name)
        {
            continue;
        }
        let (bild, _) = linienlager::bild(s, m, f)?;
        for (alt, r) in seite.iter_mut().zip(&bild) {
            let kraft = dot(r.r, n);
            if kraft.abs() > alt.abs() {
                *alt = kraft;
            }
        }
    }
    Ok(s.linienlager
        .iter()
        .zip(seite)
        .filter(|(a, kraft)| {
            a.id == id
                && kraft.abs() > EPS
                && a.drehung.frei()
                && !p.auflager.iter().any(|x| x.linie == a.name)
        })
        .map(|(a, kraft)| Pressung {
            linie: a.name.clone(),
            gegen_z: kraft < 0.,
            ..Default::default()
        })
        .collect())
}

#[cfg(test)]
mod proben {
    use super::super::pruefung::{basis, beispiel};
    use super::*;
    use crate::{entwurf::Stand, fem, plan::Plan};

    const ID: &str = "CLT-01";
    const QUELLE: &str = "Synthetische Prüfannahme ohne Projektgeltung";

    /// Streifen über 2,8 m auf zwei gegenüberliegenden Linien.
    fn streifen(plan: &Plan, tiefe_mm: f64) -> Stand {
        let mut stand = beispiel(plan, false);
        let s = &mut stand.system;
        s.linienlager = vec![s.linienlager[1].clone(), s.linienlager[3].clone()];
        s.bestaetigt = s.stand(plan);
        let namen = s.linienlager.iter().map(|l| l.name.clone());
        let auflager = namen
            .map(|linie| Pressung {
                linie,
                tiefe_mm,
                gegen_z: false,
                fc90k: 2.5,
                kc90: 1.,
                beleg: QUELLE.into(),
            })
            .collect();
        let v = stand.brettsperrholz.as_mut().unwrap();
        v.platten.get_mut(ID).unwrap().auflager = auflager;
        assert!(!v.zeichnen(ID, &stand.system.bestaetigt));
        stand
    }
    fn rechnen(stand: &Stand, plan: &Plan) -> Value {
        let s = &stand.system;
        let m = s.netz(plan).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let v = stand.brettsperrholz.as_ref().unwrap();
        v.platten[ID]
            .berechnen(ID, v, s, &s.bestaetigt, Some((&m, &l)))
            .unwrap()
    }
    /// Seite, an der die Lager drücken. Die Plattennormale kann nach unten zeigen.
    fn ausrichten(stand: &mut Stand, plan: &Plan) {
        let s = &stand.system;
        let m = s.netz(plan).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let v = stand.brettsperrholz.as_mut().unwrap();
        let mut p = v.platten[ID].clone();
        let (q, _, _) = p.aufbau.abgleich(teil(s, ID).unwrap()).unwrap();
        let b = Feld::neu(teil(s, ID).unwrap(), &p.aufbau, &q, &m).unwrap();
        let alt = std::mem::take(&mut p.auflager);
        let neu = vorschlagen(ID, &p, &b, s, &m, &l).unwrap();
        assert_eq!(neu.len(), alt.len());
        for (mut a, n) in alt.into_iter().zip(neu) {
            assert_eq!(a.linie, n.linie);
            // Diese Angaben trägt der Mensch ein.
            assert_eq!((n.tiefe_mm, n.fc90k, n.kc90), (0., 0., 0.));
            assert!(n.beleg.is_empty());
            assert_eq!(n.gegen_z, b.achsen_holz[2][2] < 0.);
            a.gegen_z = n.gegen_z;
            p.auflager.push(a);
        }
        // Vollständig zugeordnet bleibt nichts mehr vorzuschlagen.
        assert!(vorschlagen(ID, &p, &b, s, &m, &l).unwrap().is_empty());
        v.platten.insert(ID.into(), p);
        v.zeichnen(ID, &s.bestaetigt);
    }

    #[test]
    fn pressung_am_einfeldstreifen() {
        let (_, plan) = basis();
        let mut stand = streifen(&plan, 100.);
        ausrichten(&mut stand, &plan);
        let r = rechnen(&stand, &plan);
        assert!(!r["open"].to_string().contains(OFFEN), "{}", r["open"]);
        // Gleichgewicht: 1,35·0,14·5 + 1,5·2 = 3,945 kN/m², halbe Platte je
        // Linie. Diese Kraft folgt allein aus der Statik.
        let halb = 3.945 * 2.8 * 2.4 / 2.;
        let mittel = halb / (2.4 * 100.);
        let grenze = 2.5 * 0.8 / 1.3;
        let mut hoechst = 0_f64;
        for z in r["cases"].as_array().unwrap() {
            // Nur die Kombination mit beiden vollen Lasten, kmod = 0,8.
            let last = &z["combination"]["factors"];
            if last["G"] != 1.35 || last["Q"] != 1.5 {
                continue;
            }
            for a in z["auflager"].as_array().into_iter().flatten() {
                let druck = a["druck_kn"].as_f64().unwrap() - a["zug_kn"].as_f64().unwrap();
                if druck <= hoechst {
                    continue;
                }
                hoechst = druck;
                let sigma = a["sigma_mpa"].as_f64().unwrap();
                // Der größte Knotenwert liegt am groben Netz über dem Mittel.
                assert!(sigma >= mittel * (1. - 1e-6) && sigma < 2. * mittel);
                assert!((a["grenze_mpa"].as_f64().unwrap() - grenze).abs() < 1e-9);
                assert!((a["eta"].as_f64().unwrap() - sigma / grenze).abs() < 1e-9);
            }
        }
        assert!((hoechst - halb).abs() < 1e-5, "{hoechst} statt {halb}");
        // 3 mm Tiefe genügen nicht. Die Platte gilt dann als nicht erfüllt.
        let mut stand = streifen(&plan, 3.);
        ausrichten(&mut stand, &plan);
        let r = rechnen(&stand, &plan);
        assert!(r["etaULS"].as_f64().unwrap() >= halb / (2.4 * 3.) / grenze * (1. - 1e-6));
        assert!(r["eta"].as_f64().unwrap() > 1.);
        assert_eq!(r["numericalCriteriaMet"], false);
        assert!(r["governing"]
            .as_str()
            .unwrap()
            .contains("Auflagerpressung"));
    }

    #[test]
    fn ohne_eingabe_nur_warnung() {
        let (_, plan) = basis();
        let stand = beispiel(&plan, false);
        let r = rechnen(&stand, &plan);
        assert_eq!(r["numericalCriteriaMet"], true);
        assert!(r["open"].to_string().contains(OFFEN));
        // Leere Eingaben ändern den gespeicherten Stand nicht.
        let v = stand.brettsperrholz.as_ref().unwrap();
        assert!(json!(v.platten[ID]).get("auflager").is_none());
        // Eine begonnene Eingabe braucht alle Werte und eine Quelle.
        let mut p = v.platten[ID].clone();
        p.auflager.push(Pressung {
            linie: "Rand 1".into(),
            tiefe_mm: 100.,
            fc90k: 2.5,
            ..Default::default()
        });
        let s = &stand.system;
        let fehler = p.basis(ID, v, s, &s.bestaetigt).err().unwrap();
        assert!(fehler.contains("kc,90"), "{fehler}");
        p.auflager[0].linie = "Unbekannt".into();
        let fehler = p.basis(ID, v, s, &s.bestaetigt).err().unwrap();
        assert!(fehler.contains("Linienlager"), "{fehler}");
    }

    /// Nur eine von zwei Linien ist belegt. Die andere wird benannt.
    #[test]
    fn fehlende_linie_wird_genannt() {
        let (_, plan) = basis();
        let mut stand = streifen(&plan, 100.);
        ausrichten(&mut stand, &plan);
        let v = stand.brettsperrholz.as_mut().unwrap();
        let weg = v.platten.get_mut(ID).unwrap().auflager.pop().unwrap();
        v.zeichnen(ID, &stand.system.bestaetigt);
        let r = rechnen(&stand, &plan);
        let offen = r["open"].to_string();
        assert!(offen.contains(&format!("{OFFEN} · {} ohne Eingabe", weg.linie)));
    }
}
