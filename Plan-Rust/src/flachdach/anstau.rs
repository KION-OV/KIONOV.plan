//! Notwege und Anstau.
//!
//! Annahme: Alle Abläufe sind verschlossen. Das Wasser steigt an jedem Ablauf,
//! bis es einen Notweg, den freien Dachrand oder über eine Hochlinie die
//! Nachbarfläche erreicht. Höhen sind hier Dämmdicken plus Wasser: Die Abdichtung
//! liegt überall gleich weit über der Dämmung und fällt aus der Rechnung heraus.
//! Die Wassermenge zählt den ganzen Raum über der Abdichtung. Kies wird nicht
//! abgezogen.
use super::keil::inhalt;
use super::*;
use crate::baukoerper::dach::{clip, Ebene};

/// Unterschiede darunter sind Rechenreste.
const EPS: f64 = 1e-9;

/// Lage eines Notwegs auf dem Dach.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Weg {
    /// Einzugsfläche, in der er liegt. `None`, wenn er dort nicht wirkt.
    pub gebiet: Option<usize>,
    /// Höhe des Einlaufs.
    pub spiegel: f64,
    /// Richtung nach außen, für den Überlauf durch die Attika.
    pub aussen: Pt,
    pub fehler: Option<String>,
}
/// Einzugsfläche eines Ablaufs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gebiet {
    pub grund: f64,
    /// Niedrigster eigener Notweg oder freier Rand.
    pub eigen: Option<f64>,
    /// So hoch steigt das Wasser.
    pub spiegel: Option<f64>,
    /// Nachbar, über den das Wasser abläuft.
    pub nachbar: Option<usize>,
}
/// Zusammenhängende Wasserfläche im Notfall.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Becken {
    /// Abläufe unter dem Wasserspiegel.
    pub gebiete: Vec<usize>,
    /// Maßgebender Notweg. `None` am freien Dachrand oder wenn das Wasser über
    /// eine Hochlinie zum Nachbarn läuft.
    pub notweg: Option<usize>,
    /// Grundfläche, deren Wasser hier das Dach verlässt. Null, wenn alles zum
    /// Nachbarn läuft.
    pub grund: f64,
    pub spiegel: f64,
    /// Wassertiefe über der Abdichtung am Ablauf in Metern.
    pub anstau: f64,
    /// Benetzte Fläche in m².
    pub wasserflaeche: f64,
    /// Wasser bis zum Überlaufen in m³.
    pub volumen: f64,
    /// Regenwasser in l/s.
    pub bedarf: Option<f64>,
    /// Summe der belegten Abflussleistungen in l/s.
    pub leistung: Option<f64>,
    /// Wassertiefe am Ablauf, bei der die Notwege den Bedarf ableiten.
    pub betrieb: Option<f64>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stau {
    pub wege: Vec<Weg>,
    pub gebiete: Vec<Gebiet>,
    pub becken: Vec<Becken>,
}

/// Wasser über einer Fläche: Ringe unter dem Spiegel mit der Wassertiefe.
pub(super) fn wasser(k: &Keil, b: &Becken) -> Vec<(Vec<Pt>, Ebene)> {
    let nass = k.flaechen.iter().filter(|f| b.gebiete.contains(&f.teil));
    let ring = nass.map(|f| {
        let e = f.ebene;
        let ring = clip(&f.ring, Ebene { c: e.c - b.spiegel, ..e });
        (ring, Ebene { gx: -e.gx, gy: -e.gy, c: b.spiegel - e.c })
    });
    ring.filter(|r| r.0.len() > 2).collect()
}

fn weg(d: &Dach, k: &Keil, w: &Notweg) -> Weg {
    let fort = |fehler: String| Weg { gebiet: None, spiegel: 0., aussen: Pt::default(), fehler: Some(fehler) };
    let (ort, aussen) = match w.art {
        Wegart::Ablauf => (w.ort, Pt::default()),
        Wegart::Ueberlauf => {
            if d.attika.is_none() {
                return fort(format!("{} braucht eine Attika. Am freien Dachrand läuft das Wasser ohne Öffnung ab.", w.name));
            }
            match k.am_dachrand(w.ort) {
                Some((q, aussen, weit)) if weit < 0.05 => (q, aussen),
                _ => return fort(format!("{} liegt nicht mehr am Dachrand. Den Notüberlauf neu setzen.", w.name)),
            }
        }
    };
    let (i, weit) = k.bei(ort);
    if weit > 0.05 {
        return fort(format!("{} liegt außerhalb der Dachfläche.", w.name));
    }
    let f = &k.flaechen[i];
    Weg { gebiet: Some(f.teil), spiegel: f.ebene.at(ort) + w.ueber / 1000., aussen, fehler: None }
}

pub(super) fn rechnen(d: &Dach, g: &Flachdach, k: &Keil) -> Stau {
    let n = d.ablaeufe.len();
    let wege: Vec<Weg> = g.notwege.iter().map(|w| weg(d, k, w)).collect();
    let mut gebiete: Vec<Gebiet> = (0..n)
        .map(|i| {
            let frei = k.rand.iter().filter(|r| d.attika.is_none() && k.flaechen[r.0].teil == i);
            let frei = frei.flat_map(|&(f, a, b)| [a, b].map(|p| k.flaechen[f].ebene.at(p)));
            let eigene = wege.iter().filter(|w| w.gebiet == Some(i)).map(|w| w.spiegel);
            let eigen = eigene.chain(frei).reduce(f64::min);
            Gebiet { grund: k.einzug(i), eigen, spiegel: eigen, nachbar: None }
        })
        .collect();

    // Der niedrigste Weg nach draußen. Über eine Hochlinie steigt das Wasser
    // mindestens bis zu deren tiefster Stelle.
    let mut saettel = Vec::new();
    for i in 0..n {
        for j in 0..i {
            if let Some(s) = k.sattel(i, j) {
                saettel.extend([(i, j, s), (j, i, s)]);
            }
        }
    }
    loop {
        let mut fertig = true;
        for &(i, j, s) in &saettel {
            let Some(w) = gebiete[j].spiegel.map(|w| w.max(s)) else { continue };
            if gebiete[i].spiegel.is_none_or(|alt| w < alt - EPS) {
                gebiete[i].spiegel = Some(w);
                gebiete[i].nachbar = Some(j);
                fertig = false;
            }
        }
        if fertig {
            break;
        }
    }
    // Hier verlässt das Wasser einer Einzugsfläche das Dach. Der Weg führt nie
    // im Kreis, weil jeder Schritt den Spiegel nur senken kann.
    let ziel = |mut i: usize| {
        for _ in 0..n {
            match gebiete[i].nachbar {
                Some(j) => i = j,
                None => break,
            }
        }
        i
    };

    // Einzugsflächen mit überstauter Hochlinie bilden ein Becken.
    let mut gruppe: Vec<usize> = (0..n).collect();
    for &(i, j, s) in &saettel {
        let ueber = |x: &Gebiet| x.spiegel.is_some_and(|w| w > s + EPS);
        if ueber(&gebiete[i]) && ueber(&gebiete[j]) && gruppe[i] != gruppe[j] {
            let (alt, neu) = (gruppe[i], gruppe[j]);
            gruppe.iter_mut().filter(|x| **x == alt).for_each(|x| *x = neu);
        }
    }
    let mut becken = Vec::new();
    for nr in 0..n {
        let teile: Vec<usize> = (0..n).filter(|i| gruppe[*i] == nr).collect();
        let Some(spiegel) = teile.first().and_then(|&i| gebiete[i].spiegel) else { continue };
        let grund: f64 = (0..n).filter(|&i| teile.contains(&ziel(i))).map(|i| gebiete[i].grund).sum();
        // Läuft alles zum Nachbarn, liegen eigene Notwege höher und wirken nicht.
        let eigene: Vec<usize> =
            (0..wege.len()).filter(|&i| grund > 0. && wege[i].gebiet.is_some_and(|x| teile.contains(&x))).collect();
        let notweg = eigene.iter().copied().find(|&i| (wege[i].spiegel - spiegel).abs() < 1e-6);
        let mut b = Becken {
            gebiete: teile,
            notweg,
            grund,
            spiegel,
            anstau: spiegel - k.kleinste,
            wasserflaeche: 0.,
            volumen: 0.,
            bedarf: g.angaben.wert("spende").filter(|_| grund > 0.).map(|r| r * grund / 10_000.),
            leistung: None,
            betrieb: None,
        };
        for (ring, tiefe) in wasser(k, &b) {
            let (a, v) = inhalt(&ring, tiefe);
            b.wasserflaeche += a;
            b.volumen += v;
        }
        // Ein Notweg zählt mit seiner ganzen Leistung ab seiner Druckhöhe.
        // Darunter wird nichts geschätzt.
        let werte = eigene.iter().map(|&i| {
            let a = &g.notwege[i].angaben;
            Some((wege[i].spiegel + a.wert("druckhoehe")? / 1000., a.wert("leistung")?))
        });
        if let Some(mut werte) = werte.collect::<Option<Vec<_>>>().filter(|w| !w.is_empty()) {
            werte.sort_by(|a, b| a.0.total_cmp(&b.0));
            b.leistung = Some(werte.iter().map(|w| w.1).sum());
            let mut summe = 0.;
            b.betrieb = b.bedarf.and_then(|q| {
                werte.iter().find_map(|w| {
                    summe += w.1;
                    (summe >= q - EPS).then_some(w.0 - k.kleinste)
                })
            });
        }
        becken.push(b);
    }
    Stau { wege, gebiete, becken }
}
