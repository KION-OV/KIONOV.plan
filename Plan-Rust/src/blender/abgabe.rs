//! Was sich abgeben lässt, und die Abgabe selbst. Profilkörper kommen mit
//! derselben Bogenauflösung wie in der 3D-Ansicht. Verschnittene Körper
//! gehen als Nettoform hinaus, Werkzeuge nicht einzeln.
use super::*;
use sha2::{Digest, Sha256};

/// Größte Abweichung der Dreiecke von gekrümmten Flächen, wie in der Ansicht.
const BOGEN: f64 = 0.002;

pub(super) struct Angebot {
    pub quelle: Quelle,
    pub name: String,
    pub ebene: Option<String>,
    pub hoehe: f64,
    pub ort: String,
    pub netz: R<Netz>,
}

fn fertig(mut n: Netz) -> R<Netz> {
    n.pruefe()?;
    n.ohne_lose();
    Ok(n)
}

pub(super) fn angebote(b: &Book) -> Vec<Angebot> {
    let mut out = Vec::new();
    for (k, v) in &b.solids.0 {
        if b.cuts.contains(k) {
            continue;
        }
        let mut a = Angebot {
            quelle: Quelle::Koerper(k.clone()),
            name: v.name.clone(),
            ebene: None,
            hoehe: 0.,
            ort: String::new(),
            netz: Err("Form nicht berechenbar.".into()),
        };
        match v.plan(b) {
            Ok((ix, z, form)) => {
                a.ebene = Some(b.identity.part("storey", ix));
                a.hoehe = z;
                a.ort = b.level_name(ix);
                a.netz = form
                    .skin(BOGEN, MAX_TEIL)
                    .map_err(crate::profilbau::explain)
                    .and_then(|haut| {
                        fertig(Netz {
                            punkte: haut.points.iter().map(|&[x, y, d]| [x, y, z + d]).collect(),
                            flaechen: haut.faces.iter().map(|f| f.nodes).collect(),
                        })
                    });
            }
            Err(e) => a.netz = Err(e),
        }
        out.push(a);
    }
    for v in b.cuts.0.values() {
        let Ok(ergebnis) = v.calculate(b) else {
            continue;
        };
        for t in ergebnis.targets {
            let netz = if t.result.empty() {
                Err("Nach der Verschneidung bleibt kein Material.".into())
            } else {
                fertig(Netz {
                    punkte: t.result.points.clone(),
                    flaechen: t.result.faces.iter().map(|f| f.nodes).collect(),
                })
            };
            out.push(Angebot {
                quelle: Quelle::Verschneidung(t.id),
                name: t.name,
                ebene: Some(b.identity.part("storey", t.level)),
                hoehe: geschosshoehe(b, t.level),
                ort: format!("{} · {}", t.floor, v.name),
                netz,
            });
        }
    }
    if let Some((name, punkte, flaechen)) = b.site.freiform() {
        out.push(Angebot {
            quelle: Quelle::Freiform,
            name,
            ebene: None,
            hoehe: 0.,
            ort: "Standort".into(),
            netz: fertig(Netz {
                punkte,
                flaechen: flaechen.into_iter().map(|f| f.map(|i| i as u32)).collect(),
            }),
        });
    }
    out
}

fn neue_id(b: &Book) -> String {
    loop {
        let h = Sha256::digest(crate::baukoerper::uid().as_bytes());
        let id = format!("{:02x}{:02x}{:02x}{:02x}", h[0], h[1], h[2], h[3]);
        if b.blender.abgabe(&id).is_none() {
            return id;
        }
    }
}

/// Stellt die gewählten Teile zusammen. Das Projekt bleibt unverändert.
pub(super) fn vorbereiten(
    b: &Book,
    gewaehlt: &BTreeSet<Quelle>,
    datum: &str,
    stand: u64,
) -> R<Abgabe> {
    if gewaehlt.is_empty() {
        return Err("Mindestens ein Teil auswählen.".into());
    }
    let mut teile: Vec<Teil> = Vec::new();
    for a in angebote(b) {
        if !gewaehlt.contains(&a.quelle) {
            continue;
        }
        if teile.len() >= 999 {
            return Err("Höchstens 999 Teile je Abgabe.".into());
        }
        teile.push(Teil {
            nr: teile.len() as u32 + 1,
            netz: a.netz.map_err(|e| format!("{} · {e}", a.name))?,
            quelle: a.quelle,
            name: a.name,
            ebene: a.ebene,
            hoehe: a.hoehe,
        });
    }
    if teile.len() != gewaehlt.len() {
        return Err("Ein ausgewähltes Teil gibt es nicht mehr. Auswahl prüfen.".into());
    }
    if teile.iter().map(|t| t.netz.flaechen.len()).sum::<usize>() > MAX_ABGABE {
        return Err(format!(
            "Die Auswahl hat mehr als {MAX_ABGABE} Dreiecke. In mehreren Abgaben übergeben."
        ));
    }
    let [lo, hi] = netz::grenzen(teile.iter().flat_map(|t| &t.netz.punkte));
    if (0..3).any(|i| hi[i] - lo[i] > 1000.) {
        return Err("Die ausgewählten Teile liegen mehr als 1.000 m auseinander. Blender rechnet dort zu ungenau.".into());
    }
    Ok(Abgabe {
        id: neue_id(b),
        datum: datum.to_owned(),
        stand,
        ursprung: [
            ((lo[0] + hi[0]) * 0.5).round(),
            ((lo[1] + hi[1]) * 0.5).round(),
            lo[2].floor(),
        ],
        teile,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Herkunft {
    Gleich,
    Geaendert,
    Entfernt,
}
/// Vergleicht das heutige Original mit dem abgegebenen Stand. Eine reine
/// Änderung der Geschosshöhe zählt nicht, ihr folgt auch die Variante.
pub(super) fn herkunft(heute: &[Angebot], t: &Teil) -> Herkunft {
    let Some(a) = heute.iter().find(|a| a.quelle == t.quelle) else {
        return Herkunft::Entfernt;
    };
    let Ok(n) = &a.netz else {
        return Herkunft::Geaendert;
    };
    let dz = a.hoehe - t.hoehe;
    let gleich = a.ebene == t.ebene
        && n.flaechen == t.netz.flaechen
        && n.punkte.len() == t.netz.punkte.len()
        && n.punkte.iter().zip(&t.netz.punkte).all(|(p, q)| {
            (p[0] - q[0]).abs() < 1e-6
                && (p[1] - q[1]).abs() < 1e-6
                && (p[2] - q[2] - dz).abs() < 1e-6
        });
    if gleich {
        Herkunft::Gleich
    } else {
        Herkunft::Geaendert
    }
}
