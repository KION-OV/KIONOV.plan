//! Eingaben des Überschlags. Projektangaben gehen vor, jede Startannahme
//! steht mit ihrer Herkunft in der Liste.
use super::{projektlasten, standort, Modellstand};
use crate::{
    detail::{material::System, Spec},
    kern::{Item, Kind, Pt},
    platte::{
        balken::{im_geschoss, Balkenlage},
        boden::Foot,
    },
    tragangaben,
};
use std::collections::BTreeMap;
use tragwerk::{
    ueberschlag::{self, Vorgaben},
    Angabe,
};

mod dach;

/// Ab dieser Dicke der Tragschicht in m gilt eine Wand ohne Angabe als tragend.
/// Ohne Putz. Eine 17,5 cm dick gezeichnete Wand hat im Standardaufbau 14,5 cm Kern.
const AB_MAUERWERK: f64 = 0.14;
const AB_BETON: f64 = 0.12;
const AB_HOLZ: f64 = 0.08;
/// Wichten in kN/m³ für den Überschlag.
const PUTZ: f64 = 20.;
const DAEMMUNG: f64 = 1.;
const ESTRICH: f64 = 22.;
const BELAG: f64 = 22.;
const HOLZ: f64 = 5.;
/// Gilt, solange im Raumbuch keine zuordenbare Nutzung steht.
const ERSATZ: &str = "A2";

#[derive(Clone, Debug, Default)]
pub(super) struct Eingaben {
    pub vorgaben: Vorgaben,
    pub annahmen: Vec<String>,
    pub offen: Vec<String>,
    /// Kennung der Wand zu Geschoss und Objektnummer.
    pub orte: BTreeMap<String, (usize, u32)>,
    /// Wände, deren Tragfunktion nur aus der Dicke folgt.
    pub vermutet: usize,
    /// LIVE-06 · Schnee und Wind mit ihrer Herkunft.
    pub klima: standort::Klima,
}

fn wichte(s: System) -> f64 {
    match s {
        System::Masonry => 18.,
        System::Reinforced | System::TimberComposite => ueberschlag::WICHTE_BETON,
        System::Clt => HOLZ,
        // Doppelt beplankte Ständerwand, auf die Tragschicht bezogen.
        System::SteelFrame => 5.,
    }
}
/// Vermutung ohne Angabe im Projekt. `kern` in m.
fn vermutlich_tragend(s: System, kern: f64) -> bool {
    let ab = match s {
        System::Masonry => AB_MAUERWERK,
        System::Reinforced | System::TimberComposite => AB_BETON,
        System::Clt => AB_HOLZ,
        System::SteelFrame => return false,
    };
    kern >= ab - 1e-9
}
fn wandgewicht(s: &Spec, dicke: f64) -> f64 {
    let m = |x: f32| f64::from(x) / 1000.;
    let g = wichte(s.material()) * m(s.core) + PUTZ * m(s.inside + s.outside) + DAEMMUNG * m(s.insulation);
    // Ohne eigenen Aufbau kann die gezeichnete Wand dünner sein.
    g * (dicke / m(s.total()).max(1e-3)).min(1.)
}
fn balkenlage(b: &Balkenlage, rand: &[Pt], loecher: &[Vec<Pt>]) -> ueberschlag::Balkenlage {
    let g = HOLZ * (b.breite * b.hoehe / b.abstand + b.beplankung)
        + DAEMMUNG * b.fuellung * (1. - b.breite / b.abstand)
        + HOLZ * b.untersicht;
    let v = b.verlegen(rand, loecher);
    let achsen = |s: Vec<(Pt, Pt)>| s.iter().map(|(a, b)| [[a.x, a.y], [b.x, b.y]]).collect();
    ueberschlag::Balkenlage {
        richtung: b.richtung.to_radians(),
        gewicht: g,
        breite: b.breite,
        hoehe: b.hoehe,
        abstand: b.abstand,
        balken: achsen(v.balken),
        wechsel: achsen(v.wechsel),
    }
}

pub(super) fn sammeln(m: &Modellstand) -> Eingaben {
    let (doc, book) = (&m.doc, &m.book);
    let mut e = Eingaben::default();
    let v = &mut e.vorgaben;
    v.ersatz = ERSATZ.into();
    let projekt: Vec<_> = crate::agent::tragwerk::vorgaben(doc, book)
        .into_iter()
        .filter(|v| v.gilt)
        .collect();
    let zu = |key: &str| {
        projekt
            .iter()
            .filter(|v| v.bauteil == key)
            .map(|v| &v.angabe)
            .collect::<Vec<_>>()
    };

    // Wände
    let mut wand = |ix: usize, w: &Item| {
        let key = tragangaben::wand(book, w.id);
        let eigen = book.walls.get(&w.id);
        let muster;
        let spec = match eigen {
            Some(s) => s,
            None => {
                muster = Spec::for_wall(w.thick as f32 * 1000.);
                &muster
            }
        };
        let angabe = book.tragangaben.zu(&key).map(|a| a.tragend).or_else(|| {
            zu(&key).into_iter().find_map(|a| match a {
                Angabe::Tragfunktion(t) => Some(*t),
                _ => None,
            })
        });
        let geplant = book.feet.get(&w.id) == Some(&Foot::Tragabsicht);
        let tragend = angabe.unwrap_or_else(|| {
            geplant || {
                e.vermutet += 1;
                let kern = eigen.map_or(w.thick, |s| f64::from(s.core) / 1000.);
                vermutlich_tragend(spec.material(), kern)
            }
        });
        if tragend {
            v.tragend.insert(key.clone());
        }
        v.wandgewicht.insert(key.clone(), wandgewicht(spec, w.thick));
        e.orte.insert(key, (ix, w.id));
    };
    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len());
    for ix in 0..ebenen {
        let d = book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
        for w in d.items.iter().filter(|w| w.kind == Kind::Wall) {
            wand(ix, w);
        }
    }

    // Decken
    let mut aufbau_angenommen = false;
    if let Some(h) = &book.house {
        let platten = h
            .levels
            .iter()
            .enumerate()
            .skip(1)
            .map(|(i, l)| (Some(i), book.identity.key(&format!("slab/{i}")), &l.plate))
            .chain(std::iter::once((None, book.identity.key("roof-slab"), &h.roof)));
        for (ix, key, p) in platten {
            let schichten = BELAG * p.top + ESTRICH * p.screed + DAEMMUNG * (p.finish - p.top - p.screed).max(0.);
            v.aufbau.insert(key.clone(), schichten);
            let mut aus_projekt = false;
            for a in zu(&key) {
                match a {
                    Angabe::Auflast(g) => {
                        v.aufbau.insert(key.clone(), *g);
                        aus_projekt = true;
                    }
                    Angabe::Nutzungskategorie(k) if ueberschlag::kategorielast(k.trim()).is_some() => {
                        v.kategorie.insert(key.clone(), k.trim().into());
                    }
                    Angabe::Nutzungskategorie(k) => e.offen.push(format!(
                        "Nutzungskategorie „{k}“ steht nicht im Lastkatalog. Es gilt die Nutzung der Räume."
                    )),
                    Angabe::Material(b) if p.holz.is_none() && !b.starts_with("C25/30") => e.offen.push(format!(
                        "Der Überschlag rechnet mit C25/30. Im Projekt steht {b}."
                    )),
                    _ => {}
                }
            }
            aufbau_angenommen |= !aus_projekt && schichten > 0.;
            if let Some(b) = &p.holz {
                let loecher = ix.map_or_else(Vec::new, |i| im_geschoss(h, book, i));
                v.balken.insert(key, balkenlage(b, &p.outline, &loecher));
            }
        }
    }
    match projektlasten(book) {
        Ok(l) => v.lasten = l,
        Err(_) => e
            .offen
            .push("Der gespeicherte Tragwerksstand ist nicht lesbar. Schnee und eigene Nutzlasten fehlen deshalb.".into()),
    }

    // LIVE-06 · Tragwerksstand, Wahl im Projekt oder Startannahme.
    let klima = standort::aufloesen(doc, book, &v.lasten);
    (v.dachschnee, v.hoch, v.wind) = (klima.dach, klima.hoch, klima.wind.clone());
    v.lasten.schnee = klima.flachdach.clone();
    let dachtexte;
    (v.daecher, dachtexte) = dach::lagen(book, &mut e.offen);
    if !v.daecher.is_empty() {
        e.offen.extend(klima.offen_dach.iter().cloned());
    }
    e.offen.extend(klima.offen.iter().cloned());
    let holz = !v.balken.is_empty() || !v.daecher.is_empty();
    let staebe = !book.tragwerk.stuetzen.is_empty() || !book.tragwerk.traeger.is_empty();

    let a = &mut e.annahmen;
    if e.vermutet > 0 {
        a.push(format!(
            "{} ohne Angabe im Projekt: Mauerwerk gilt ab 15 cm Tragschicht als tragend, Stahlbeton ab 12 cm, Brettsperrholz ab 8 cm, Ständerwände nie · Startannahme",
            if e.vermutet == 1 { "1 Wand".into() } else { format!("{} Wände", e.vermutet) }
        ));
    }
    a.push(format!("{} · {}", ueberschlag::BETON, ueberschlag::BETONNORM));
    a.push("Eigengewicht: Stahlbeton 25 kN/m³ · DIN EN 1991-1-1 Anhang A".into());
    a.push(
        "Eigengewicht der Wände aus ihren Schichten: Mauerwerk 18, Brettsperrholz 5, Putz 20, Dämmung 1 kN/m³, Öffnungen nicht abgezogen · Annahme ohne Beleg"
            .into(),
    );
    if aufbau_angenommen {
        a.push("Bodenaufbau aus seinen Schichten: Belag und Estrich 22, Dämmung 1 kN/m³ · Annahme ohne Beleg".into());
    }
    for (name, (code, q)) in &v.lasten.nutzung {
        a.push(format!("Nutzlast für „{name}“: {code}, {} kN/m² · aus dem Projekt", super::meldungen::zahl(*q, 1)));
    }
    a.push(format!(
        "Nutzlast aus der Raumnutzung, ohne passende Angabe {ERSATZ} für Wohnen mit {} kN/m² · DIN EN 1991-1-1/NA:2010-12 Tab. 6.1DE",
        super::meldungen::zahl(ueberschlag::kategorielast(ERSATZ).unwrap_or_default(), 1)
    ));
    if v.lasten.schnee.is_some() || !v.daecher.is_empty() {
        a.push(klima.schneetext.clone());
    }
    if !v.daecher.is_empty() {
        a.extend(klima.windtext.clone());
        if klima.wind.is_some() {
            a.push("Wind auf Sattel- und Pultdächer: Druck zusammen mit Schnee, Sog gegen 90 % des Dachgewichts. Das Gelände liegt auf Höhe von Projekt-Null · Startannahme, DIN EN 1991-1-4".into());
        }
    }
    a.push("Decken liegen frei drehbar auf Wänden und Trägern. Träger gelten als starr. Die Nutzlast steht überall gleichzeitig. · Startannahme".into());
    if holz {
        a.push(format!(
            "Holzbalken und Sparren aus Nadelholz C24 in trockenen Räumen. Jeder Balken liegt von Auflager zu Auflager. Durchbiegung höchstens l/300, am Ende l/200 · Startannahme, {}",
            ueberschlag::HOLZNORM
        ));
    }
    a.extend(dachtexte);
    if staebe {
        a.push("Stützen und Träger: Beton C25/30 mit Stahl B500, Holz GL24h, Stahl S235. Stützen stehen gerade und tragen mittig, das Gebäude ist ausgesteift · Startannahme".into());
        a.push("Bewehrung der Stützen etwa 1 % ihrer Fläche, mindestens vier Stäbe Ø 16. Träger unten eine volle Lage Ø 20, Bügel Ø 10 alle 10 cm · Startannahme".into());
    }
    a.push("Durchstanzen: obere Bewehrung Ø 10 alle 10 cm in beiden Richtungen, benachbarte Spannweiten ähnlich lang · Startannahme, DIN EN 1992-1-1/NA:2013-04, 6.4".into());
    e.klima = klima;
    e
}
