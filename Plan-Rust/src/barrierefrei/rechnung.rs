//! Bewegungsflächen im Rechenstand aus RECH-01.
//!
//! Jede Bewegungsfläche ist ein Rechenschritt. Eingaben sind ihr Maß mit
//! Quelle, ihre Lage mit Eingaberevision und die Geometrie der Hindernisse in
//! ihrer Nähe. Das Verfahren rechnet nur mit diesen Eingaben. Ein Lauf lässt
//! sich deshalb ohne den Plan wiederholen.
use super::geometrie::{auswerten, Art, Hindernis, Koerper, Teil};
use super::{Form, R};
use crate::kern::Pt;
use crate::rechnung::{self, Ausgabe, Eingabe, Herkunft, Rechenmodell, Verfahren, Werte};
use std::collections::BTreeMap;

const METHODE: (&str, u32) = ("Bewegungsfläche und Hindernisse", 1);
const REGEL: (&str, &str) = ("KIONOV.plan geometrische Prüfung ohne Normaussage", "1");
const M2: &str = "m²";
pub(super) const OHNE_QUELLE: &str =
    "Das geforderte Maß hat keine Quelle mit Stand. Das Ergebnis ist ungeklärt.";

pub(super) const VERFAHREN: &[Verfahren] = &[Verfahren {
    name: METHODE.0,
    version: METHODE.1,
    rechne,
}];

/// Schrittname einer Bewegungsfläche im Rechenstand.
pub(super) fn schritt(id: u32) -> String {
    format!("bf_{id}")
}

/// Herkunft als Objekt und Stand.
pub(super) type Beleg = (String, String);

/// Eine Bewegungsfläche mit allem, was ihre Rechnung braucht. Unter den
/// Hindernissen wählt [`modell`] die nahen Teile aus.
#[derive(Clone, Debug)]
pub(super) struct Fall {
    pub id: u32,
    pub koerper: Koerper,
    pub belegt: bool,
    pub mass: Beleg,
    pub lage: Beleg,
    pub hindernisse: Vec<(Hindernis, Beleg)>,
}

/// Rechenmodell aller Bewegungsflächen. Ein Hindernis, das mehrere Flächen
/// betrifft, steht nur einmal in den Eingaben.
pub(super) fn modell(faelle: &[Fall], plan: Beleg) -> Rechenmodell {
    let mut m = Rechenmodell {
        fachmodell: Some(Herkunft {
            objekt: plan.0,
            stand: plan.1,
        }),
        ..Default::default()
    };
    for f in faelle {
        let mut namen = Vec::new();
        let mut nimm = |key: String, art: rechnung::Art, wert: f64, einheit: &str, b: &Beleg| {
            m.eingabe(key.clone(), Eingabe::neu(art, wert, einheit, &b.0, &b.1));
            namen.push(key);
        };
        let mass = match f.koerper.form {
            Form::Rechteck { breite, tiefe } => vec![("breite", breite), ("tiefe", tiefe)],
            Form::Kreis { durchmesser } => vec![("durchmesser", durchmesser)],
        };
        let kopf = format!("bf/{}", f.id);
        let rand = rechnung::Art::Randbedingung;
        let geo = rechnung::Art::Geometrie;
        for (name, wert) in mass {
            nimm(format!("{kopf}/{name}"), rand, wert, "m", &f.mass);
        }
        let belegt = if f.belegt { 1. } else { 0. };
        nimm(format!("{kopf}/quelle_belegt"), rand, belegt, "1", &f.mass);
        nimm(format!("{kopf}/mitte_x"), geo, f.koerper.mitte.x, "m", &f.lage);
        nimm(format!("{kopf}/mitte_y"), geo, f.koerper.mitte.y, "m", &f.lage);
        nimm(format!("{kopf}/winkel"), geo, f.koerper.winkel, "°", &f.lage);
        for (h, beleg) in &f.hindernisse {
            let kopf = format!("{}/{}", h.art.schluessel(), h.id);
            for (i, teil) in h.teile.iter().enumerate() {
                // Die Teilnummer bleibt fest, auch wenn Teile zu weit weg sind.
                // So nutzen mehrere Bewegungsflächen dieselbe Eingabe.
                if !teil.nahe(&f.koerper) {
                    continue;
                }
                let (art, punkte) = match teil {
                    Teil::Polygon(p) => (
                        'p',
                        p.iter()
                            .enumerate()
                            .map(|(k, p)| (format!("{k:03}"), *p))
                            .collect::<Vec<_>>(),
                    ),
                    Teil::Sektor { band, zu, auf } => (
                        'f',
                        vec![
                            ("band_".to_string(), *band),
                            ("zu_".to_string(), *zu),
                            ("auf_".to_string(), *auf),
                        ],
                    ),
                };
                for (name, p) in punkte {
                    nimm(format!("{kopf}/{art}{i:03}/{name}x"), geo, p.x, "m", beleg);
                    nimm(format!("{kopf}/{art}{i:03}/{name}y"), geo, p.y, "m", beleg);
                }
            }
        }
        m.schritt(
            &schritt(f.id),
            METHODE,
            REGEL,
            namen,
            &[
                ("flaeche", M2),
                ("ueberschneidung", M2),
                ("frei", M2),
                ("wand", M2),
                ("tuer", M2),
                ("moebel", M2),
                ("sanitaer", M2),
                ("stuetze", M2),
                ("betroffen", "1"),
            ],
        );
    }
    m
}

/// Bewegungsfläche und Hindernisse aus den Eingaben eines Laufs lesen.
pub(super) fn aus_werten(w: &Werte) -> R<(Koerper, Vec<Hindernis>, bool)> {
    let mut kopf = None;
    // Hindernis → Teil → Schlüssel, alles in fester Reihenfolge.
    let mut gruppen: BTreeMap<(Art, &str), BTreeMap<&str, Vec<&str>>> = BTreeMap::new();
    for key in w.schluessel() {
        let teile: Vec<&str> = key.split('/').collect();
        match teile[..] {
            ["bf", id, _] => kopf = Some(format!("bf/{id}")),
            [art, id, teil, _] => {
                let art = Art::aus_schluessel(art)
                    .ok_or_else(|| format!("{key} · Hindernisart unbekannt."))?;
                gruppen
                    .entry((art, id))
                    .or_default()
                    .entry(teil)
                    .or_default()
                    .push(key);
            }
            _ => return Err(format!("{key} · Eingabe unbekannt.")),
        }
    }
    let kopf = kopf.ok_or("Die Angaben zur Bewegungsfläche fehlen.")?;
    let m = |name: &str| w.get(&format!("{kopf}/{name}"), "m");
    let form = match w.optional(&format!("{kopf}/durchmesser"), "m")? {
        Some(durchmesser) => Form::Kreis { durchmesser },
        None => Form::Rechteck {
            breite: m("breite")?,
            tiefe: m("tiefe")?,
        },
    };
    form.pruefe()?;
    let koerper = Koerper {
        mitte: Pt::new(m("mitte_x")?, m("mitte_y")?),
        winkel: w.get(&format!("{kopf}/winkel"), "°")?,
        form,
    };
    let belegt = w.get(&format!("{kopf}/quelle_belegt"), "1")? == 1.;
    let mut hindernisse = Vec::new();
    for ((art, id), teile) in gruppen {
        let mut liste = Vec::new();
        for (teil, keys) in teile {
            let stamm = format!("{}/{id}/{teil}", art.schluessel());
            let punkt = |name: &str| -> R<Pt> {
                Ok(Pt::new(
                    w.get(&format!("{stamm}/{name}x"), "m")?,
                    w.get(&format!("{stamm}/{name}y"), "m")?,
                ))
            };
            liste.push(if teil.starts_with('f') {
                Teil::Sektor {
                    band: punkt("band_")?,
                    zu: punkt("zu_")?,
                    auf: punkt("auf_")?,
                }
            } else {
                Teil::Polygon(
                    (0..keys.len() / 2)
                        .map(|k| punkt(&format!("{k:03}")))
                        .collect::<R<Vec<_>>>()?,
                )
            });
        }
        hindernisse.push(Hindernis {
            art,
            id: id.to_string(),
            teile: liste,
        });
    }
    Ok((koerper, hindernisse, belegt))
}

fn rechne(w: &Werte) -> R<Ausgabe> {
    let (koerper, hindernisse, belegt) = aus_werten(w)?;
    let a = auswerten(&koerper, &hindernisse);
    let mut out = Ausgabe::default();
    out.wert("flaeche", a.inhalt);
    out.wert("ueberschneidung", a.gesamt);
    out.wert("frei", (a.inhalt - a.gesamt).max(0.));
    out.wert("betroffen", a.betroffen() as f64);
    for (art, v) in &a.je_art {
        out.wert(art.schluessel(), *v);
    }
    out.zwischenwert("bogenfehler", a.bogenfehler, M2);
    for t in &a.treffer {
        let kopf = format!("{}/{}", t.art.schluessel(), t.id);
        out.zwischenwert(&format!("{kopf}/flaeche"), t.flaeche, M2);
        out.zwischenwert(&format!("{kopf}/abstand"), t.abstand, "m");
        out.zwischenwert(&format!("{kopf}/ort_x"), t.ort.x, "m");
        out.zwischenwert(&format!("{kopf}/ort_y"), t.ort.y, "m");
    }
    if !belegt {
        out.warnung(OHNE_QUELLE);
    }
    Ok(out)
}
