//! Rechenmodell aus Raumbuch, Türen und Luftmengen. Jede Eingabe trägt Art,
//! Einheit und Herkunft. Hier wird nichts gerechnet, siehe `rechnen`.
use super::grundlage::{kurz, Modell};
use super::rechnen::{FELD, GESCHOSS, LUFT, RAUM, RING, WEGE, ZEIT};
use super::*;
use crate::rechnung::{pruefsumme, Art, Eingabe, Herkunft, Rechenmodell};
use std::collections::BTreeSet;

const REGEL: (&str, &str) = (
    "KIONOV.plan Luftbilanz aus belegten Eingaben ohne Nachweis",
    "LUE-03 v1",
);

/// Raum, wie ihn die Rechnung sieht. Räume mit Eingaben bleiben auch dann
/// enthalten, wenn sie im Modell fehlen. Ihre Bilanz ist dann offen.
#[derive(Clone, Debug)]
pub(super) struct Knoten {
    pub kurz: String,
    pub name: String,
    pub ix: Option<usize>,
    pub da: bool,
    /// Hat Luftmengen oder einen Überströmweg.
    pub erfasst: bool,
}
/// Räume (Schlüssel) und Wege, die zusammenhängen.
#[derive(Clone, Debug)]
pub(super) struct Gruppe {
    /// Schritt, der die Gruppe rechnet.
    pub schritt: String,
    /// Bei Wegen mit offener Menge die vorgelagerte Feldbilanz.
    pub bilanz: Option<String>,
    pub raeume: Vec<String>,
    pub wege: Vec<u32>,
}
pub(super) struct Aufbau {
    pub modell: Rechenmodell,
    pub knoten: BTreeMap<String, Knoten>,
    /// Verbünde über Wege mit offener Menge.
    pub felder: Vec<Gruppe>,
    /// Verbünde mit geschlossenem Weg.
    pub ringe: Vec<Gruppe>,
}

pub(super) fn wegname(id: u32) -> String {
    format!("w{id:05}")
}
pub(super) fn raumschritt(kurz: &str) -> String {
    format!("raum_{kurz}")
}
pub(super) fn geschossschritt(ix: usize) -> String {
    format!("geschoss_{ix}")
}

fn gruppen<'a>(wege: impl Iterator<Item = &'a Weg>) -> Vec<(BTreeSet<&'a str>, Vec<u32>)> {
    let mut out: Vec<(BTreeSet<&str>, Vec<u32>)> = Vec::new();
    for w in wege {
        let mut raeume = BTreeSet::from([w.von.as_str(), w.nach.as_str()]);
        let mut ids = vec![w.id];
        // Alle bisherigen Gruppen, die der neue Weg berührt, verschmelzen.
        let mut rest = Vec::with_capacity(out.len() + 1);
        for (r, i) in out {
            if r.is_disjoint(&raeume) {
                rest.push((r, i));
            } else {
                raeume.extend(r);
                ids.extend(i);
            }
        }
        ids.sort_unstable();
        rest.push((raeume, ids));
        out = rest;
    }
    out
}

fn objekt(key: &str) -> String {
    if key.chars().count() <= 192 {
        key.to_owned()
    } else {
        format!("raum/{}", kurz(key))
    }
}

pub(super) fn aufbau(m: &Modell, l: &Lueftung) -> Aufbau {
    let mut knoten = BTreeMap::new();
    for r in &m.raeume {
        knoten.insert(
            r.key.clone(),
            Knoten {
                kurz: r.kurz.clone(),
                name: r.name.clone(),
                ix: Some(r.ix),
                da: true,
                erfasst: false,
            },
        );
    }
    let enden = l.wege.values().flat_map(|w| [&w.von, &w.nach]);
    for key in l.raeume.keys().chain(enden) {
        knoten
            .entry(key.clone())
            .or_insert_with(|| Knoten {
                kurz: kurz(key),
                name: l
                    .raeume
                    .get(key)
                    .map_or_else(|| "Fehlender Raum".into(), |r| r.name.clone()),
                ix: m.geschoss(key),
                da: false,
                erfasst: true,
            })
            .erfasst = true;
    }
    // Ein Geschoss ohne jede Eingabe gehört nicht zur Rechnung.
    let belegt: BTreeSet<usize> = knoten
        .values()
        .filter(|k| k.erfasst)
        .filter_map(|k| k.ix)
        .collect();

    let mut r = Rechenmodell {
        fachmodell: (!m.kennung.is_empty()).then(|| Herkunft {
            objekt: m.kennung.chars().take(192).collect(),
            stand: if m.index.trim().is_empty() {
                "ohne Planindex".into()
            } else {
                m.index.chars().take(192).collect()
            },
        }),
        ..Default::default()
    };
    r.eingabe(
        ZEIT,
        Eingabe::neu(
            Art::Randbedingung,
            1.,
            "h",
            "Bezugszeit der Luftmengen",
            "m³/h als m³ je Stunde",
        ),
    );
    for (key, k) in &knoten {
        if !k.erfasst && k.ix.is_none_or(|ix| !belegt.contains(&ix)) {
            continue;
        }
        let (n, obj) = (&k.kurz, objekt(key));
        r.eingabe(
            format!("raum/{n}/da"),
            Eingabe::neu(
                Art::Geometrie,
                if k.da { 1. } else { 0. },
                "1",
                &obj,
                if k.da { "im Modell" } else { "fehlt im Modell" },
            ),
        );
        let Some(e) = l.raeume.get(key) else {
            continue;
        };
        for (art, s) in [("zu", &e.zuluft), ("ab", &e.abluft)] {
            let Some(s) = s else { continue };
            r.eingabe(
                format!("raum/{n}/{art}"),
                Eingabe::neu(Art::Randbedingung, s.wert, LUFT, &obj, &s.stand()),
            );
            if let Some(f) = s.flaeche {
                r.eingabe(
                    format!("raum/{n}/flaeche_{art}"),
                    Eingabe::neu(
                        Art::Randbedingung,
                        f,
                        "m²",
                        &obj,
                        &format!("Eingabe {}", s.eingabe),
                    ),
                );
            }
        }
        if let Some(o) = m.raum(key) {
            r.eingabe(
                format!("raum/{n}/flaeche"),
                Eingabe::neu(
                    Art::Geometrie,
                    o.flaeche,
                    "m²",
                    &obj,
                    &pruefsumme(&o.kontur)[..16],
                ),
            );
        }
    }
    for w in l.wege.values() {
        let n = wegname(w.id);
        let obj = w
            .tuer
            .as_ref()
            .map_or_else(|| w.titel(), |t| t.kennung.clone());
        let (von, nach) = (&knoten[&w.von].kurz, &knoten[&w.nach].kurz);
        let richtung = format!("{von} nach {nach}");
        r.eingabe(
            format!("weg/{n}/passt"),
            Eingabe::neu(
                Art::Geometrie,
                if m.passt(w).is_ok() { 1. } else { 0. },
                "1",
                &obj,
                &richtung,
            ),
        );
        for (ende, raum) in [("von", von), ("nach", nach)] {
            r.eingabe(
                format!("weg/{n}/{ende}/{raum}"),
                Eingabe::neu(Art::Geometrie, 1., "1", &obj, &richtung),
            );
        }
        if let Some(s) = &w.menge {
            r.eingabe(
                format!("weg/{n}/menge"),
                Eingabe::neu(Art::Randbedingung, s.wert, LUFT, &obj, &s.stand()),
            );
        }
    }

    // Eingabeschlüssel eines Raums und eines Wegs.
    let raumwerte = |r: &Rechenmodell, key: &str| -> Vec<String> {
        let n = &knoten[key].kurz;
        ["da", "zu", "ab"]
            .iter()
            .map(|t| format!("raum/{n}/{t}"))
            .filter(|k| r.eingaben.contains_key(k))
            .collect()
    };
    let verlauf = |w: &Weg| -> Vec<String> {
        let n = wegname(w.id);
        vec![
            format!("weg/{n}/passt"),
            format!("weg/{n}/von/{}", knoten[&w.von].kurz),
            format!("weg/{n}/nach/{}", knoten[&w.nach].kurz),
        ]
    };
    let mut feld_von: BTreeMap<u32, String> = BTreeMap::new();
    let mut felder = Vec::new();
    for (raeume, ids) in gruppen(l.wege.values().filter(|w| w.menge.is_none())) {
        let erster = raeume.first().map(|k| knoten[*k].kurz.clone());
        let erster = erster.unwrap_or_default();
        let schritt = format!("wege_{erster}");
        let mut eingaben = vec![ZEIT.to_string()];
        for key in &raeume {
            eingaben.extend(raumwerte(&r, key));
        }
        for w in l.wege.values() {
            let rand = raeume.contains(w.von.as_str()) || raeume.contains(w.nach.as_str());
            if w.menge.is_some() && rand {
                eingaben.extend(verlauf(w));
                eingaben.push(format!("weg/{}/menge", wegname(w.id)));
            } else if ids.contains(&w.id) {
                eingaben.extend(verlauf(w));
            }
        }
        // Ein belegter Weg am Rand nennt auch Räume außerhalb des Felds. Zur
        // Bilanz zählen nur Räume mit eigenen Werten in dieser Eingabeliste.
        let bilanz = format!("feld_{erster}");
        r.schritt(
            &bilanz,
            FELD,
            REGEL,
            eingaben.clone(),
            &[
                ("zu", LUFT),
                ("ab", LUFT),
                ("rand", LUFT),
                ("unwucht", LUFT),
            ],
        );
        eingaben.push(format!("{bilanz}.unwucht"));
        let namen: Vec<String> = ids.iter().map(|i| wegname(*i)).collect();
        let ergebnisse: Vec<(&str, &str)> = namen.iter().map(|n| (n.as_str(), LUFT)).collect();
        r.schritt(&schritt, WEGE, REGEL, eingaben, &ergebnisse);
        for id in &ids {
            feld_von.insert(*id, schritt.clone());
        }
        felder.push(Gruppe {
            schritt,
            bilanz: Some(bilanz),
            raeume: raeume.iter().map(|k| k.to_string()).collect(),
            wege: ids,
        });
    }
    let mit_menge = |w: &Weg| -> Vec<String> {
        let n = wegname(w.id);
        let mut v = verlauf(w);
        v.push(match feld_von.get(&w.id) {
            Some(s) => format!("{s}.{n}"),
            None => format!("weg/{n}/menge"),
        });
        v
    };
    let mut ringe = Vec::new();
    for (raeume, ids) in gruppen(l.wege.values()) {
        if ids.len() < raeume.len() {
            continue;
        }
        let erster = raeume.first().map(|k| knoten[*k].kurz.clone());
        let schritt = format!("ring_{}", erster.unwrap_or_default());
        let mut eingaben = vec![ZEIT.to_string()];
        for id in &ids {
            eingaben.extend(mit_menge(&l.wege[id]));
        }
        r.schritt(&schritt, RING, REGEL, eingaben, &[("umlauf", LUFT)]);
        ringe.push(Gruppe {
            schritt,
            bilanz: None,
            raeume: raeume.iter().map(|k| k.to_string()).collect(),
            wege: ids,
        });
    }
    const BILANZ: [(&str, &str); 5] = [
        ("zu", LUFT),
        ("ab", LUFT),
        ("ein", LUFT),
        ("aus", LUFT),
        ("saldo", LUFT),
    ];
    for (key, k) in knoten.iter().filter(|(_, k)| k.erfasst) {
        let mut eingaben = vec![ZEIT.to_string()];
        eingaben.extend(raumwerte(&r, key));
        eingaben.extend(
            ["flaeche", "flaeche_zu", "flaeche_ab"]
                .iter()
                .map(|t| format!("raum/{}/{t}", k.kurz))
                .filter(|k| r.eingaben.contains_key(k)),
        );
        for w in l.wege.values().filter(|w| w.von == *key || w.nach == *key) {
            eingaben.extend(mit_menge(w));
        }
        r.schritt(&raumschritt(&k.kurz), RAUM, REGEL, eingaben, &BILANZ);
    }
    for ix in belegt {
        let mut eingaben = vec![ZEIT.to_string()];
        for (key, _) in knoten.iter().filter(|(_, k)| k.ix == Some(ix)) {
            eingaben.extend(raumwerte(&r, key));
        }
        // Überströmung innerhalb des Geschosses hebt sich auf.
        for w in l.wege.values() {
            let (a, b) = (knoten[&w.von].ix, knoten[&w.nach].ix);
            if a != b && (a == Some(ix) || b == Some(ix)) {
                eingaben.extend(mit_menge(w));
            }
        }
        r.schritt(&geschossschritt(ix), GESCHOSS, REGEL, eingaben, &BILANZ);
    }
    Aufbau {
        modell: r,
        knoten,
        felder,
        ringe,
    }
}
