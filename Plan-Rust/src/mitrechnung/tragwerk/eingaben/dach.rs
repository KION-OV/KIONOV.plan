//! LIVE-05 · Sparrenlagen der geneigten Dächer für den Überschlag.
//!
//! Die Achsen kommen aus der Sparrenlage in PLAN. Ohne Eingabe gilt ein
//! angenommener Achsabstand, der nie ins Projekt gelangt.
use super::{DAEMMUNG, HOLZ};
use crate::{
    baukoerper::dach::{
        auswechslung::{staebe_mit, Stabart},
        daecher,
        sparren::{lage, moeglich},
        wand::ebene_von,
        Dach,
    },
    detail::Book,
    mitrechnung::tragwerk::meldungen::zahl,
};
use tragwerk::ueberschlag::{Dachlage, Sparren, Sparrenart};

/// Schneelast auf flachem Dach in kN/m², solange im Projekt keine steht:
/// Bodenwert 0,85 kN/m² für Zone 2 bis 285 m Höhe, Formbeiwert 0,8.
/// DIN EN 1991-1-3/NA:2019-04.
pub(super) const SCHNEE: f64 = 0.8 * 0.85;
/// Angenommener Achsabstand der Sparren in m.
const ABSTAND: f64 = 0.80;
/// Angenommene Breite der Sparren in m. Die Höhe steht im Dachtyp.
const BREITE: f64 = 0.08;
const GIPSKARTON: f64 = 9.;
const HOLZFASERPLATTE: f64 = 2.;

/// Gewicht einer Schicht in kN/m² Dachfläche, ohne die Sparren selbst. Dicke
/// in m.
fn gewicht(name: &str, dicke: f64, abstand: f64) -> f64 {
    match name {
        // DIN EN 1991-1-1/NA Anhang NA.A, Eindeckung mit Dachziegeln.
        "Dachziegel" => 0.55,
        "Lattung und Konterlattung" | "Lattung" => 0.05,
        "Stehfalzblech mit Trennlage" => 0.10,
        "Hinterlüftung" => 0.05,
        "Holzschalung" => HOLZ * dicke,
        "Holzfaserunterdeckplatte" | "Holzfaserdämmung" => HOLZFASERPLATTE * dicke,
        "Gipskarton" => GIPSKARTON * dicke,
        // Dämmung zwischen den Sparren.
        _ if name.contains("Sparren") => DAEMMUNG * dicke * (1. - BREITE / abstand),
        _ => DAEMMUNG * dicke,
    }
}

fn dachlage(b: &Book, d: &Dach) -> Option<(Dachlage, bool)> {
    let eingabe = lage(b, &d.id).map(|l| l.abstand);
    let abstand = eingabe.unwrap_or(ABSTAND);
    moeglich(d, abstand).ok()?;
    let typ = d.dachtyp();
    let hoehe = typ.schichten.iter().find(|s| s.0.contains("Sparren"))?.1 / 1000.;
    let sparren: Vec<Sparren> = staebe_mit(b, d, abstand)
        .into_iter()
        .map(|s| Sparren {
            art: match s.art {
                Stabart::Sparren | Stabart::Schifter => Sparrenart::Sparren,
                Stabart::Gratsparren | Stabart::Kehlsparren => Sparrenart::Schraeg,
                Stabart::Wechsel => Sparrenart::Wechsel,
            },
            von: s.von,
            bis: s.bis,
            einzug: s.einzug,
        })
        .collect();
    (!sparren.is_empty()).then(|| {
        let lage = Dachlage {
            token: format!("dach/{}", d.id),
            name: d.name.clone(),
            ebene: ebene_von(b, d).unwrap_or(0),
            flaechen: d.flaechen.clone(),
            breite: BREITE,
            hoehe,
            abstand,
            aufbau: typ.dicke(),
            gewicht: typ.schichten.iter().map(|s| gewicht(s.0, s.1 / 1000., abstand)).sum(),
            sparren,
        };
        (lage, eingabe.is_none())
    })
}

/// Alle Dächer mit Sparren und die zugehörigen Annahmen.
pub(super) fn lagen(b: &Book, ohne_schnee: bool, offen: &mut Vec<String>) -> (Vec<Dachlage>, Vec<String>) {
    let (mut out, mut texte) = (vec![], vec![]);
    for d in daecher(b) {
        let Some((l, angenommen)) = dachlage(b, d) else {
            // Flache Dächer liegen auf der Dachdecke und rechnen dort mit.
            if !d.dachtyp().flach {
                offen.push(format!("{}: Dieses Dach hat keine Sparren und ist nicht gerechnet.", d.name));
            }
            continue;
        };
        texte.push(format!(
            "{}: Sparren {}/{} cm, Abstand {} cm {}, Dachaufbau {} kN/m² aus seinen Schichten · Startannahme",
            l.name,
            zahl(l.breite * 100., 0),
            zahl(l.hoehe * 100., 0),
            zahl(l.abstand * 100., 0),
            if angenommen { "angenommen" } else { "aus der Sparrenlage" },
            zahl(l.gewicht, 2)
        ));
        out.push(l);
    }
    if !out.is_empty() {
        texte.push("Unter dem First gilt eine Pfette als vorhanden, die ihre Last selbst ableitet · Startannahme".into());
        if ohne_schnee {
            texte.push(
                "Schnee auf geneigten Dächern: 0,85 kN/m² am Boden wie in Zone 2 bis 285 m Höhe · Startannahme, DIN EN 1991-1-3/NA:2019-04"
                    .into(),
            );
            offen.push("Die Schneelast des Standorts fehlt im Projekt. Für geneigte Dächer gilt vorläufig ein angenommener Wert.".into());
        }
    }
    (out, texte)
}
