//! Der gezeichnete Umriss und alle Fassadenöffnungen sind fest. Verglichen
//! werden Reihen und winklig aneinander anschließende Raumgruppen. Für jeden
//! Versuch zählen die im CAD entstandenen Innenflächen und Durchgänge.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
mod diele;
mod tueren;

fn anteile(werte: &[f64], gesamt: f64) -> Vec<f64> {
    let mut grenze = gewichten(werte, gesamt);
    grenze.push(1.);
    let mut alt = 0.;
    grenze
        .into_iter()
        .map(|x| {
            let v = x - alt;
            alt = x;
            v
        })
        .collect()
}

// In freien Vorschlägen sind Nebenräume wie WC und Bad Endpunkte.
// Die manuell eingegebene Reihenfolge bleibt davon unabhängig.
const ENDPUNKT: f64 = 3.;

fn prio(name: &str) -> f64 {
    match name
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "flur" | "diele" | "gang" => 0.,
        "wohnen" | "wohnzimmer" | "wohnküche" | "essen" => 0.003,
        "küche" => 0.04,
        "bad" | "wc" | "duschbad" | "technik" | "abstellraum" | "speisekammer" => ENDPUNKT,
        "kind" | "schlafen" | "gäste" => 0.8,
        _ => 0.12,
    }
}

/// Die Wunschflächen werden zuerst als solche geprüft. Unter ähnlich guten
/// Aufteilungen zählen Erschließung, vorhandene Fenster und Proportionen.
/// Diese Reihung ist eine Entwurfshilfe und keine Belichtungsberechnung.
struct Variante {
    skizze: Sketch,
    flaechenfehler: f64,
    ordnung: f64,
    trifft: bool,
    ziel: Vec<f64>,
}
impl Variante {
    fn besser(&self, alt: &Self) -> bool {
        if self.trifft != alt.trifft {
            return self.trifft;
        }
        if self.trifft {
            self.ordnung < alt.ordnung
        } else {
            self.flaechenfehler < alt.flaechenfehler - 1e-10
        }
    }

    fn verschieden(&self, alt: &Self, v: &Vorlage) -> bool {
        // Spiegelungen und eine andere Nutzungsverteilung sind echte
        // Alternativen. Geringe Rundungsunterschiede sind es nicht.
        self.skizze
            .labels
            .iter()
            .zip(&alt.skizze.labels)
            .any(|(a, b)| a.1 != b.1 || v.world(a.0).dist(v.world(b.0)) > 0.15)
    }
}

fn lichtbedarf(name: &str) -> f64 {
    let name = name.split_whitespace().next().unwrap_or("").to_lowercase();
    match name.as_str() {
        "wohnen" | "wohnzimmer" | "wohnküche" => 0.45,
        "schlafen" | "kind" | "zimmer" | "gäste" => 0.28,
        "büro" | "arbeiten" | "atelier" => 0.17,
        "küche" | "essen" => 0.065,
        _ => 0.,
    }
}

fn formwert(r: &crate::raeume::Raum, name: &str, d: &Doc) -> f64 {
    let name = name.split_whitespace().next().unwrap_or("").to_lowercase();
    let fenster = Sketch::fenstertiefen(d, r);
    let nischen = fenster
        .iter()
        .filter(|(_, t)| t.is_some_and(|x| x < Sketch::NISCHE))
        .count();
    let licht = if !fenster.is_empty() {
        0.
    } else {
        lichtbedarf(&name)
    };
    let umfang = r
        .punkte
        .iter()
        .zip(r.punkte.iter().cycle().skip(1))
        .map(|(&a, &b)| a.dist(b))
        .sum::<f64>();
    let form = (umfang.powi(2) / (16. * r.flaeche) - 1.).clamp(0., 6.);
    let gewicht = if matches!(name.as_str(), "flur" | "diele" | "gang") {
        0.001
    } else {
        0.018
    };
    licht + gewicht * form + 0.50 * nischen as f64
}

struct Suche<'a> {
    basis: &'a Sketch,
    v: &'a Vorlage,
    aussen: &'a Doc,
    wuensche: &'a [(String, Option<f64>)],
    tuer: Option<f64>,
    abstand: [f64; 2],
}
/// Nummern der Eingabe bleiben stabil, auch wenn ein Raum im Bild seine
/// Position wechselt. Reihenfolge der Geschosse oder der Hülle ändert sich nie.
#[derive(Clone)]
struct Muster {
    k: usize,
    grenze: usize,
    mitte: bool,
    folge: Vec<usize>,
}
impl Suche<'_> {
    fn schnitte(&self, m: &Muster, ziel: &[f64]) -> R<(Vec<[XY; 2]>, Vec<f64>)> {
        use crate::textentwurf::skizze::{aufteilen, bereiche};
        let k = m.k;
        let ring = &self.basis.lines.ring;
        let anteile = |ids: &[usize]| {
            let sum = ids.iter().map(|&i| ziel[i]).sum::<f64>();
            let mut jetzt = 0.;
            ids.iter()
                .take(ids.len() - 1)
                .map(|&i| {
                    jetzt += ziel[i];
                    jetzt / sum
                })
                .collect::<Vec<_>>()
        };
        let frei = |paar| self.basis.wand_frei(self.v, self.aussen, paar, None);
        if m.grenze == 0 {
            let w = aufteilen(ring, &anteile(&m.folge), k, self.abstand[k], frei)?;
            return Ok((w, Vec::new()));
        }
        let (a, rest) = m.folge.split_at(m.grenze);
        // Bei zwei Zimmergruppen gegenüber bleibt dazwischen ein
        // durchgehender Raum für die Erschließung, z. B. eine Diele.
        let (mitte, b) = rest.split_at(usize::from(m.mitte));
        let summe = ziel.iter().sum::<f64>();
        let erste = a.iter().map(|&i| ziel[i]).sum::<f64>() / summe;
        let mut grenzen = vec![erste];
        if let [nr] = mitte {
            grenzen.push(erste + ziel[*nr] / summe)
        }
        let mut waende = aufteilen(ring, &grenzen, k, self.abstand[k], frei)?;
        let x = waende.iter().map(|w| w[0][k]).collect::<Vec<_>>();
        let [links, rest] = bereiche(ring, k, x[0])?;
        let rechts = if m.mitte {
            let [_, rechts] = bereiche(&rest, k, x[1])?;
            rechts
        } else {
            rest
        };
        for (teil, ids) in [(&links, a), (&rechts, b)] {
            if ids.len() > 1 {
                let neu = aufteilen(teil, &anteile(ids), 1 - k, self.abstand[1 - k], frei)?;
                waende.extend(neu);
            }
        }
        Ok((waende, x))
    }

    fn bewerten(&self, m: &Muster, ziel: &[f64]) -> R<Variante> {
        let (waende, grenze) = self.schnitte(m, ziel)?;
        let mut s = self.basis.clone();
        let k = m.k;
        s.lines.inside = waende;
        let (d, mut raeume) = s.grundriss(self.v)?;
        if raeume.len() != m.folge.len() {
            return Err("Die Teilung schließt nicht alle Räume.".into());
        }
        let ort = |r: &crate::raeume::Raum| self.v.bildpunkt(r.mitte);
        let quer = if m.grenze == 0 { k } else { 1 - k };
        let band = |p: XY| grenze.iter().filter(|&&w| p[k] > w).count();
        raeume.sort_by(|a, b| {
            let (a, b) = (ort(a), ort(b));
            band(a).cmp(&band(b)).then(a[quer].total_cmp(&b[quer]))
        });
        if grenze
            .iter()
            .enumerate()
            .any(|(i, &x)| raeume.iter().filter(|r| ort(r)[k] < x).count() != m.grenze + i)
        {
            return Err("Raumaufteilung am Versprung prüfen.".into());
        }
        let n = raeume.len();
        let mut ist = vec![0.; n];
        let mut durchgang = vec![];
        let mut nutzung = 0.;
        let mut punkte = vec![[0., 0.]; n];
        for (r, &nr) in raeume.iter().zip(&m.folge) {
            nutzung += formwert(r, &self.wuensche[nr].0, &d);
            punkte[nr] = ort(r);
            ist[nr] = r.flaeche;
            durchgang.push(prio(&self.wuensche[nr].0));
        }
        s.labels = self
            .wuensche
            .iter()
            .zip(punkte)
            .map(|((name, _), p)| (p, name.clone()))
            .collect();
        let summe = ist.iter().sum::<f64>();
        let soll = anteile(&s.soll, summe);
        let mut fehler = 0.;
        let mut trifft = true;
        let mut naechste = Vec::new();
        for (i, &wert) in ist.iter().enumerate() {
            let wunsch = if s.soll[i] > 0. {
                s.soll[i]
            } else {
                soll[i] * summe
            };
            if s.soll[i] > 0. && (wert - wunsch).abs() > 0.005 {
                trifft = false;
            }
            fehler +=
                ((wert - wunsch) / wunsch.max(1.)).powi(2) * if s.soll[i] > 0. { 1. } else { 0.25 };
            naechste.push((ziel[i] + soll[i] - wert / summe).max(0.001));
        }
        let sum = naechste.iter().sum::<f64>();
        for z in &mut naechste {
            *z /= sum;
        }
        if let Some(b) = self.tuer {
            nutzung += tueren::verbinden(&mut s, self.v, &d, &raeume, &durchgang, b)?;
        }
        Ok(Variante {
            skizze: s,
            flaechenfehler: fehler,
            ordnung: fehler + nutzung,
            trifft,
            ziel: naechste,
        })
    }
}
impl Sketch {
    pub(in crate::entwurf) fn kompakt(
        &self,
        wuensche: &[(String, Option<f64>)],
        tuer: Option<f64>,
        ersetzen: bool,
        stop: &AtomicBool,
    ) -> R<Self> {
        self.raumvorschlaege(wuensche, tuer, ersetzen, stop)?
            .into_iter()
            .next()
            .ok_or_else(|| "Keine Raumaufteilung gefunden.".to_owned())
    }

    pub(in crate::entwurf) fn raumvorschlaege(
        &self,
        wuensche: &[(String, Option<f64>)],
        tuer: Option<f64>,
        ersetzen: bool,
        stop: &AtomicBool,
    ) -> R<Vec<Self>> {
        if stop.load(Ordering::Acquire) {
            return Err("Raumaufteilung abgebrochen.".into());
        }
        let (basis, v, aussen, flaeche) = self.teilungsbasis(wuensche, tuer, ersetzen)?;
        let suche = Suche {
            basis: &basis,
            v: &v,
            aussen: &aussen,
            wuensche,
            tuer,
            abstand: [basis.abstand(&v, 0), basis.abstand(&v, 1)],
        };
        let mut varianten = diele::vorschlaege(&suche, stop)?;
        if varianten.iter().filter(|v| v.trifft).count() >= 3 {
            let direkt = auswahl(varianten.iter().filter(|v| v.trifft).collect(), &v);
            if direkt.len() == 3 {
                return Ok(direkt);
            }
        }
        let n = wuensche.len();
        let ziel = anteile(&basis.soll, flaeche);
        // Bei drei Räumen auch den spiegelbildlichen Anschluss betrachten.
        // Für größere Aufträge die Zahl der Versuche überschaubar halten.
        let mut folgen = std::collections::BTreeSet::new();
        let ids = (0..n).collect::<Vec<_>>();
        let mut gemein = ids.clone();
        gemein.sort_by(|&a, &b| prio(&wuensche[a].0).total_cmp(&prio(&wuensche[b].0)));
        // Der Verteiler kann in der Mitte des Grundrisses liegen.
        // Die Eingabereihenfolge soll ihn nicht auf einen Rand festlegen.
        let mut groesse = ids.clone();
        groesse.sort_by(|&a, &b| ziel[b].total_cmp(&ziel[a]));
        let zugang = gemein[0];
        for mut f in [ids, gemein, groesse] {
            for _ in 0..2 {
                folgen.insert(f.clone());
                let index = f.iter().position(|&i| i == zugang).unwrap();
                for i in 0..n {
                    let mut probe = f.clone();
                    probe.swap(i, index);
                    folgen.insert(probe);
                }
                if n <= 5 {
                    for _ in 1..n {
                        f.rotate_left(1);
                        folgen.insert(f.clone());
                    }
                    f.rotate_left(1);
                }
                f.reverse();
            }
        }
        let mut vorn = vec![];
        for folge in folgen {
            for k in 0..2 {
                for grenze in 0..if n == 2 { 1 } else { n } {
                    if stop.load(Ordering::Acquire) {
                        return Err("Raumaufteilung abgebrochen.".into());
                    }
                    let mittig = n >= 4 && grenze > 0 && grenze + 1 < n && folge[grenze] == zugang;
                    for mitte in [false, true] {
                        if mitte && !mittig {
                            continue;
                        }
                        let m = Muster {
                            k,
                            grenze,
                            mitte,
                            folge: folge.clone(),
                        };
                        if let Ok(vorschlag) = suche.bewerten(&m, &ziel) {
                            vorn.push((m, vorschlag));
                        }
                    }
                }
            }
        }
        // Fläche und Wege können sich bei einem T-Anschluss sprunghaft
        // ändern. Pro Schnittmuster nur den besten berechneten Stand behalten.
        vorn.sort_by(|a, b| a.1.ordnung.total_cmp(&b.1.ordnung));
        // Zuerst die sinnvollen Wege und Fensterzuordnungen optimieren.
        // Einige zusätzliche Plätze bleiben für besonders flächentreue Lösungen.
        let mut pruefen = std::collections::BTreeSet::<usize>::from_iter(0..vorn.len().min(15));
        let mut genau = (0..vorn.len()).collect::<Vec<_>>();
        genau.sort_by(|&a, &b| {
            vorn[a]
                .1
                .flaechenfehler
                .total_cmp(&vorn[b].1.flaechenfehler)
        });
        pruefen.extend(genau.into_iter().take(8));
        for nr in pruefen {
            let (m, best) = &mut vorn[nr];
            for _ in 0..6 {
                if stop.load(Ordering::Acquire) {
                    return Err("Raumaufteilung abgebrochen.".into());
                }
                if best.flaechenfehler < 1e-10 {
                    break;
                }
                let Ok(neu) = suche.bewerten(m, &best.ziel) else {
                    break;
                };
                if !neu.besser(best) {
                    break;
                }
                *best = neu;
            }
        }
        varianten.extend(vorn.into_iter().map(|(_, q)| q));
        let ergebnis = auswahl(varianten.iter().collect(), &v);
        if ergebnis.is_empty() {
            return Err("Keine passende Raumfolge gefunden. Türbreite, Eingang und Raumzahl prüfen. Bei Bedarf einen Flur vorsehen oder die Wände selbst setzen.".into());
        }
        Ok(ergebnis)
    }
}

fn auswahl(mut varianten: Vec<&Variante>, v: &Vorlage) -> Vec<Sketch> {
    varianten.sort_by(|a, b| {
        b.trifft
            .cmp(&a.trifft)
            .then(a.ordnung.total_cmp(&b.ordnung))
    });
    let mut auswahl = Vec::<&Variante>::new();
    for q in varianten {
        if auswahl.iter().all(|alt| q.verschieden(alt, v)) {
            auswahl.push(q);
            if auswahl.len() == 3 {
                break;
            }
        }
    }
    auswahl.into_iter().map(|v| v.skizze.clone()).collect()
}
