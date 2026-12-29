//! Schall im Raum über alle Stränge: Summe der Auslässe, A-bewerteter Pegel,
//! Grenzwert und Pegeldifferenz zwischen zwei Räumen.
//!
//! Die Rechnung hat einen eigenen Rechenstand, weil Zu- und Abluft getrennte
//! Rechenmodelle haben. Ihre Ergebnisse gehen mit Strang und Lauf als Eingaben
//! ein. Fehlt ein Strang, bleibt der Raum offen.
use super::aufbau::auslaesse_in;
use super::auswertung::{lies, luecke};
use super::rechnen::{BEWERTUNG, PAAR, RAUM};
use super::*;
use crate::lueftung::kanaele::aufbau::pname;
use crate::lueftung::kanaele::auswertung::{Auswertung, VERLAUF};
use crate::lueftung::kanaele::netz::Lage;
use crate::rechnung::{Art, Eingabe, Rechenmodell, Rechenstand};

const REGEL: (&str, &str) = (
    "KIONOV.plan Schall im Luftnetz, Summe aller Auslässe, Vorbemessung ohne Nachweis",
    "LUE-08 v1",
);

#[derive(Clone, Debug, PartialEq)]
pub(in crate::lueftung::kanaele) struct Raumpegel {
    pub key: String,
    pub name: String,
    pub pegel: Oktaven,
    /// dB(A)
    pub bewertet: Option<f64>,
    pub grenze: Option<f64>,
    /// Grenzwert minus Pegel in dB.
    pub reserve: Option<f64>,
    pub offen: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub(in crate::lueftung::kanaele) struct Paarpegel {
    pub nr: u32,
    pub titel: String,
    pub differenz: Oktaven,
    pub mindest: Option<Oktaven>,
    /// Kleinster Abstand zur geforderten Pegeldifferenz in dB.
    pub reserve: Option<f64>,
    pub offen: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::lueftung::kanaele) struct Raumschall {
    pub raeume: Vec<Raumpegel>,
    pub paare: Vec<Paarpegel>,
    /// Räume, deren Angaben im Modell keinen Raum mehr haben.
    pub verwaist: Vec<(String, String)>,
}
/// Zahlenrauschen unter der letzten angezeigten Stelle zählt nicht.
pub(in crate::lueftung::kanaele) fn eingehalten(reserve: f64) -> bool {
    reserve >= -1e-9
}
impl Raumschall {
    pub fn raum(&self, key: &str) -> Option<&Raumpegel> {
        self.raeume.iter().find(|r| r.key == key)
    }
}

/// Ein Beitrag je Auslass oder Weg.
struct Beitrag<'a> {
    name: String,
    werte: &'a Oktaven,
    objekt: String,
    lauf: &'a str,
}
/// Summenschritt über alle Beiträge. Liefert die Bänder, die jeder hat.
fn summe(
    m: &mut Rechenmodell,
    schritt: &str,
    methode: (&str, u32),
    beitraege: &[Beitrag],
    mindest: Option<&Spektrum>,
) -> Vorhanden {
    let mut hat = [!beitraege.is_empty(); 8];
    for b in beitraege {
        hat = beide(hat, vorhanden(b.werte));
    }
    if !hat.contains(&true) {
        return hat;
    }
    let mut keys = Vec::new();
    for b in beitraege {
        for (i, v) in b.werte.iter().enumerate() {
            let Some(v) = v else { continue };
            // Der Schrittname hält die Beiträge verschiedener Räume auseinander.
            let key = format!("schall/quelle/{schritt}/{}/{}", b.name, band(i));
            m.eingabe(
                &key,
                Eingabe::neu(
                    Art::Randbedingung,
                    *v,
                    "dB",
                    &b.objekt,
                    &format!("Lauf {}", b.lauf),
                ),
            );
            keys.push(key);
        }
    }
    let mut namen: Vec<String> = (0..8).filter(|i| hat[*i]).map(band).collect();
    if let Some(s) = mindest {
        for (i, v) in s.werte.iter().enumerate() {
            let Some(v) = v else { continue };
            let key = format!("schall/mindest/{schritt}/{}", band(i));
            m.eingabe(
                &key,
                Eingabe::neu(Art::Randbedingung, *v, "dB", schritt, &s.beleg.stand()),
            );
            keys.push(key);
        }
        namen.push("reserve".into());
    }
    let ergebnisse: Vec<(&str, &str)> = namen.iter().map(|n| (n.as_str(), "dB")).collect();
    m.schritt(schritt, methode, REGEL, keys, &ergebnisse);
    hat
}

/// Trägt den Schritt des Raumpaars ein. Die Werte folgen nach dem Rechnen.
fn paar(
    m: &mut Rechenmodell,
    lage: &Lage,
    nr: u32,
    p: &Schallpaar,
    alle: &[Auswertung],
) -> Paarpegel {
    let mut offen = Vec::new();
    let mut beitraege = Vec::new();
    for (key, name) in [(&p.von, &p.namen[0]), (&p.nach, &p.namen[1])] {
        if !lage.modell.raeume.iter().any(|r| r.key == *key) {
            offen.push(format!("{name} fehlt im Modell"));
        }
    }
    let (mut verbunden, mut stumm) = (false, false);
    for netz in &lage.netze {
        let [a, c] = [&p.von, &p.nach].map(|r| auslaesse_in(lage, netz, r));
        if a.is_empty() || c.is_empty() {
            continue;
        }
        verbunden = true;
        let w = alle.iter().find(|w| w.strang == netz.kennung);
        let Some(s) = w.and_then(|w| w.schall.as_ref()) else {
            offen.push(format!(
                "{} verbindet die Räume, hat aber keine Schallangaben",
                netz.name
            ));
            stumm = true;
            continue;
        };
        if !s.wege.iter().any(|w| w.nr == nr) {
            offen.push(format!("{}: {VERLAUF}", netz.name));
            stumm = true;
        }
        for w in s.wege.iter().filter(|w| w.nr == nr) {
            if let Some(t) = luecke(&w.differenz) {
                offen.push(format!(
                    "{} von Auslass {} zu Auslass {}: {t}",
                    netz.name, w.enden[0], w.enden[1]
                ));
            }
            beitraege.push(Beitrag {
                name: format!("{}_{}", pname(w.enden[0]), pname(w.enden[1])),
                werte: &w.differenz,
                objekt: format!("{} · Auslässe {} und {}", netz.name, w.enden[0], w.enden[1]),
                lauf: &w.lauf,
            });
        }
    }
    if !verbunden && offen.is_empty() {
        offen.push("Kein Strang verbindet diese Räume".into());
    }
    // Fehlt ein ganzer Weg, wäre die Differenz zu groß.
    if stumm {
        beitraege.clear();
    }
    let mut hat = [!beitraege.is_empty(); 8];
    for b in &beitraege {
        hat = beide(hat, vorhanden(b.werte));
    }
    let mindest = p.mindest.as_ref().filter(|m| {
        if m.beleg.quelle.is_none() {
            offen.push("Quelle zur geforderten Pegeldifferenz fehlt".into());
            return false;
        }
        let da = (m.werte.iter().zip(hat)).all(|(v, hat)| v.is_none() || hat);
        if !da && offen.is_empty() {
            offen.push("Pegeldifferenz fehlt in einem geforderten Oktavband".into());
        }
        da
    });
    summe(m, &format!("schallpaar_{nr}"), PAAR, &beitraege, mindest);
    Paarpegel {
        nr,
        titel: p.titel(),
        differenz: [None; 8],
        mindest: p.mindest.as_ref().map(|m| m.werte),
        reserve: None,
        offen,
    }
}

/// `alle` enthält jeden Zu- und Abluftstrang des Projekts.
pub(in crate::lueftung::kanaele) fn raumschall(
    lage: &Lage,
    s: &Schall,
    alle: &[Auswertung],
    stand: &mut Rechenstand,
) -> R<Raumschall> {
    let mut out = Raumschall::default();
    if s.is_empty() {
        return Ok(out);
    }
    let mut m = Rechenmodell::default();
    let mut raeume = Vec::new();
    for r in &lage.modell.raeume {
        let angaben = s.raeume.get(&r.key);
        let mut offen = Vec::new();
        let mut beitraege = Vec::new();
        let (mut mit_schall, mut stumm) = (angaben.is_some(), false);
        for netz in &lage.netze {
            let ids = auslaesse_in(lage, netz, &r.key);
            if ids.is_empty() {
                continue;
            }
            let w = alle.iter().find(|w| w.strang == netz.kennung);
            let Some(werte) = w.and_then(|w| w.schall.as_ref()) else {
                offen.push(format!("{} hat keine Schallangaben", netz.name));
                stumm = true;
                continue;
            };
            mit_schall = true;
            for id in &ids {
                let Some(p) = werte.auslass(*id) else {
                    offen.push(format!("Auslass {id}: {VERLAUF}"));
                    stumm = true;
                    continue;
                };
                if let Some(t) = &p.offen {
                    offen.push(format!("{}: {t}", p.name));
                }
                beitraege.push(Beitrag {
                    name: pname(p.id),
                    werte: &p.pegel,
                    objekt: format!("{} · Auslass {}", netz.name, p.id),
                    lauf: &p.lauf,
                });
            }
        }
        if !mit_schall {
            continue;
        }
        if beitraege.is_empty() && offen.is_empty() {
            offen.push("Kein Auslass in diesem Raum".into());
        }
        // Ohne einen ganzen Strang wäre die Summe zu klein.
        if stumm {
            beitraege.clear();
        }
        let schritt = format!("schallraum_{}", r.kurz);
        let hat = summe(&mut m, &schritt, RAUM, &beitraege, None);
        let grenze = angaben.and_then(|a| a.grenze.as_ref());
        if grenze.is_some_and(|g| g.beleg.quelle.is_none()) {
            offen.push("Quelle zum Grenzwert fehlt".into());
        }
        if !hat.contains(&false) {
            let mut keys: Vec<String> = (0..8).map(|i| format!("{schritt}.{}", band(i))).collect();
            let mut ergebnisse = vec![("pegel", "dB(A)")];
            if let Some(g) = grenze.filter(|g| g.beleg.quelle.is_some()) {
                let key = format!("schall/{}/grenze", r.kurz);
                let e = Eingabe::neu(
                    Art::Randbedingung,
                    g.wert,
                    "dB(A)",
                    &format!("Raum {}", r.kurz),
                    &g.beleg.stand(),
                );
                m.eingabe(&key, e);
                keys.push(key);
                ergebnisse.push(("reserve", "dB"));
            }
            let name = format!("schallbewertung_{}", r.kurz);
            m.schritt(&name, BEWERTUNG, REGEL, keys, &ergebnisse);
        }
        raeume.push((r, grenze.map(|g| g.wert), offen));
    }
    out.paare = (s.paare.iter())
        .map(|(nr, p)| paar(&mut m, lage, *nr, p, alle))
        .collect();
    stand.uebernehme(m)?;
    stand.rechne(&rechnen::VERFAHREN)?;
    for (r, grenze, offen) in raeume {
        let wert = |n: &str| stand.wert(&format!("schallbewertung_{}.{n}", r.kurz));
        out.raeume.push(Raumpegel {
            key: r.key.clone(),
            name: r.name.clone(),
            pegel: lies(stand, &format!("schallraum_{}", r.kurz)),
            bewertet: wert("pegel"),
            grenze,
            reserve: wert("reserve"),
            offen,
        });
    }
    for p in &mut out.paare {
        let schritt = format!("schallpaar_{}", p.nr);
        p.differenz = lies(stand, &schritt);
        p.reserve = stand.wert(&format!("{schritt}.reserve"));
    }
    out.verwaist = (s.raeume.iter())
        .filter(|(k, _)| !lage.modell.raeume.iter().any(|r| r.key == **k))
        .map(|(k, r)| (k.clone(), r.name.clone()))
        .collect();
    Ok(out)
}
