//! BIM-36 · Glasflächen des Sheddachs als Fenster der Räume darunter.
//!
//! Jede Glasfläche gehört zu den Räumen, über denen sie steht. Zwischen zwei
//! Räumen liegt die Grenze in der Achse der Innenwand, der Streifen über der
//! Außenwand zählt zum Raum dahinter. Die Anteile ergeben zusammen die
//! Glasfläche. Was über keinem Raum liegt, nennt ein Hinweis.
//!
//! Bestimmt werden nur Flächen und Richtung. U-Wert, g-Wert und Aufbau sind
//! Eingaben am Dach und bleiben ohne Eingabe offen.
use super::super::huelle::Model;
use super::*;
use crate::baukoerper::dach::{daecher, shedglas, wand::ebene_von};
use crate::platte::strecken;

/// So weit reicht ein Raum über seine Wandachse hinaus, höchstens bis zur
/// Mitte zum nächsten Raum.
const REICH: f64 = 0.6;

/// Lage und Kennwerte einer Glasfläche.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Glas {
    pub name: String,
    /// Neigung gegen die Waagerechte in Grad.
    pub neigung: f64,
    /// Richtung der Außenseite in Grad, ab Planoben rechtsherum.
    pub planwinkel: f64,
    /// Dieselbe Richtung ab Nord. Ohne belegte Nordrichtung offen.
    pub azimut: Option<f64>,
    pub angaben: Option<shedglas::Angaben>,
}

/// Was ein Raum durch die Sheds über ihm bekommt.
#[derive(Clone, Default)]
pub(super) struct Raumglas {
    teile: Vec<Teil>,
    hinweise: Vec<String>,
}

pub(super) fn eintragen(z: &mut Zone, neu: Option<Raumglas>) {
    let neu = neu.unwrap_or_default();
    z.teile.extend(neu.teile);
    z.hinweise.extend(neu.hinweise);
}

/// Teilt die Länge einer Glasfläche auf die Räume auf. `spannen` nennt Beginn,
/// Ende und Raum, der kleinere Raum geht vor. Liefert (von, bis, Raum).
fn anteile(spannen: &[(f64, f64, usize)], laenge: f64, groesse: impl Fn(usize) -> f64) -> Vec<(f64, f64, usize)> {
    let mut schnitte = vec![0., laenge];
    schnitte.extend(spannen.iter().flat_map(|s| [s.0, s.1]).map(|x| x.clamp(0., laenge)));
    schnitte.sort_by(f64::total_cmp);
    schnitte.dedup_by(|a, b| (*a - *b).abs() < KLEIN);
    // Der letzte Schnitt liegt genau am Ende, damit nichts verloren geht.
    if let Some(l) = schnitte.last_mut() {
        *l = laenge;
    }
    let stuecke: Vec<(f64, f64, Option<usize>)> = schnitte
        .windows(2)
        .map(|w| {
            let mitte = (w[0] + w[1]) / 2.;
            let raum = spannen
                .iter()
                .filter(|s| s.0 < mitte && mitte < s.1)
                .map(|s| s.2)
                .min_by(|a, b| groesse(*a).total_cmp(&groesse(*b)));
            (w[0], w[1], raum)
        })
        .collect();
    let mut out = Vec::new();
    for (i, &(von, bis, raum)) in stuecke.iter().enumerate() {
        if let Some(r) = raum {
            out.push((von, bis, r));
            continue;
        }
        let davor = i.checked_sub(1).and_then(|i| stuecke[i].2);
        let danach = stuecke.get(i + 1).and_then(|s| s.2);
        let reich = match (davor, danach) {
            (Some(_), Some(_)) => REICH.min((bis - von) / 2.),
            _ => REICH.min(bis - von),
        };
        out.extend(davor.map(|r| (von, von + reich, r)));
        out.extend(danach.map(|r| (bis - reich, bis, r)));
    }
    out
}

fn komma(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}

/// Glasflächen aller Sheddächer, je Raum in der Reihenfolge der Zonen.
pub(super) fn lesen(m: &Model, book: &Book) -> Vec<Raumglas> {
    let mut out = vec![Raumglas::default(); m.zones.len()];
    let nord = book.analysis.nordwinkel();
    for d in daecher(book) {
        let glas = d.glasbaender();
        let Some(ebene) = ebene_von(book, d).filter(|_| !glas.is_empty()) else { continue };
        let raeume: Vec<usize> = (0..m.zones.len()).filter(|i| m.zones[*i].floor == ebene).collect();
        let angaben = shedglas::angaben(book, &d.id);
        // Fläche und Zahl der Glasflächen je Raum für den Hinweis.
        let mut summe: BTreeMap<usize, (f64, usize)> = BTreeMap::new();
        let mut frei = 0.;
        let mut richtung = String::new();
        for g in &glas {
            let (a, b) = g.innenseite();
            let planwinkel = g.blick.x.atan2(-g.blick.y).to_degrees().rem_euclid(360.);
            let azimut = nord.map(|n| (planwinkel - n).rem_euclid(360.));
            richtung = match azimut {
                Some(w) => format!("Richtung {}° ab Nord", komma(w, 0)),
                None => format!("Richtung {}° ab Planoben, Nordrichtung offen", komma(planwinkel, 0)),
            };
            let spannen: Vec<_> = raeume
                .iter()
                .flat_map(|&i| strecken(&m.zones[i].axes, a, b).into_iter().map(move |(von, bis)| (von, bis, i)))
                .collect();
            let mut je_raum: BTreeMap<usize, Vec<(f64, f64)>> = BTreeMap::new();
            for (von, bis, i) in anteile(&spannen, g.laenge, |i| m.zones[i].area) {
                je_raum.entry(i).or_default().push((von, bis));
            }
            let mut rest = g.flaeche;
            for (i, stuecke) in je_raum {
                let flaeche = stuecke.iter().map(|s| s.1 - s.0).sum::<f64>() / g.laenge * g.flaeche;
                if flaeche <= KLEIN {
                    continue;
                }
                rest -= flaeche;
                let s = summe.entry(i).or_default();
                *s = (s.0 + flaeche, s.1 + 1);
                out[i].teile.push(Teil {
                    key: format!("R-{}", g.id),
                    art: Art::Fenster,
                    nach: Nach::Aussen,
                    objekt: g.id.clone(),
                    flaeche,
                    geometrie: kurzhash(&(g.start, g.entlang, g.hoehe, &stuecke)),
                    aufbau: angaben.and_then(waermeschutz),
                    glas: Some(Glas {
                        name: g.name.clone(),
                        neigung: 90.,
                        planwinkel,
                        azimut,
                        angaben: angaben.cloned(),
                    }),
                });
            }
            frei += rest;
        }
        let g_wert = angaben
            .and_then(|a| a.g_wert)
            .map_or("g-Wert offen".into(), |g| format!("g-Wert {}", crate::dacheinbau::komma(g)));
        for (&i, &(flaeche, zahl)) in &summe {
            let h = &mut out[i].hinweise;
            let zahl = if zahl == 1 { "einer Fläche".into() } else { format!("{zahl} Flächen") };
            h.push(format!("{} · {} m² Shedverglasung in {zahl}, lotrecht, {richtung}, {g_wert}.", d.name, komma(flaeche, 2)));
            h.push(format!(
                "{} · Das Glas zählt zum Raum, obwohl die Raumhülle darunter eine waagerechte Decke zum Dachraum ansetzt. Dachflächen, Stirnwände und Luftraum der Sheds sind nicht enthalten.",
                d.name
            ));
        }
        // Halbe letzte angezeigte Stelle.
        if frei >= 0.005 {
            let text = format!("{} · {} m² Shedverglasung liegen über keinem Raum und fehlen in der Hülle.", d.name, komma(frei, 2));
            for i in raeume {
                out[i].hinweise.push(text.clone());
            }
        }
    }
    out
}

/// U-Wert aus den belegten Angaben am Dach.
fn waermeschutz(a: &shedglas::Angaben) -> Option<Aufbau> {
    Some(Aufbau::U {
        wert: a.u_wert?,
        kennung: kuerzen(a.aufbau.as_deref().unwrap_or("Shedverglasung")),
        version: kurzhash(a),
        quelle: kuerzen(&a.beleg.text()),
    })
}

#[cfg(test)]
mod tests;
