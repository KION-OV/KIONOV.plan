//! HEI-02 · Heizflächen eines Raums im Rechenmodell und ihr Vergleich mit der
//! Heizlast.
use super::*;
use crate::analyse::raumhuelle::Art as Teilart;
use crate::heizlast::heizflaeche::{kurzname, Flaechenart, DECKUNG, FUSSBODEN, HEIZKOERPER};

const REGEL_FLAECHE: (&str, &str) = (
    "KIONOV.plan Leistung von Heizflächen aus Herstellerangaben, Aufbau nach EN 442 und EN 1264, Vorbemessung",
    "HEI-02 v1",
);

/// Heizfläche mit den Angaben, die in die Rechnung gehen.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::heizlast) struct Flaechenaufbau {
    pub nr: u32,
    /// Schritt im Rechenstand.
    pub schritt: String,
    pub name: String,
    pub art: Flaechenart,
    pub kreis: Option<String>,
    pub offen: Vec<String>,
}

pub(super) fn heizflaechen(
    z: &Zone,
    h: &Heizung,
    werte: &Raumwerte,
    modell: &mut Rechenmodell,
    r: &mut Raumaufbau,
) {
    if werte.heizflaechen.is_empty() {
        return;
    }
    let belegt: f64 = (werte.heizflaechen.values())
        .filter_map(|f| f.werte.get(&Groesse::Heizflaeche))
        .map(|k| k.wert)
        .sum();
    // Mehr Heizfläche als Boden kann nicht stimmen und geht nicht in die
    // Rechnung.
    let zu_gross = belegt > z.flaeche + 1e-6;
    for (nr, f) in &werte.heizflaechen {
        let name = format!("{}h{nr}", r.kurz);
        let objekt = begrenzt(&format!("{} · {}", f.name, z.name), "Heizfläche");
        let mut offen = vec![];
        let lage_offen = f.front.as_ref().is_some_and(|x| !x.passt(z));
        if lage_offen {
            offen.push("Heizkörperfront nach Raumänderung neu zuordnen".into());
        }
        let mut s = Schrittbau {
            modell: &mut *modell,
            keys: vec![],
        };
        temperatur(&mut s, z, werte, &r.kurz, &mut offen);
        let kreis = f.kreis.and_then(|k| Some((k, h.kreise.get(&k)?)));
        match kreis {
            Some((k, kreis)) => {
                for (key, g, wert) in [
                    ("vorlauf", Groesse::Vorlauftemperatur, &kreis.vorlauf),
                    ("ruecklauf", Groesse::Ruecklauftemperatur, &kreis.ruecklauf),
                ] {
                    let objekt = format!("Heizkreis {}", kreis.name);
                    s.dazu(
                        format!("kreis{k}/{key}"),
                        eingabe(g, Art::Randbedingung, wert, &objekt),
                    );
                }
            }
            None => offen.push("Heizkreis mit Vorlauf und Rücklauf fehlt".into()),
        }
        for g in f.art.groessen() {
            match f.werte.get(&g) {
                // Keine Leistung im bisherigen Raum anrechnen. Das Datenblatt bleibt am Objekt.
                Some(_) if lage_offen && g == Groesse::Normleistung => {}
                Some(_) if zu_gross && g == Groesse::Heizflaeche => offen.push(format!(
                    "Die Fußbodenheizung belegt {} m², der Raum hat nur {} m²",
                    zahl(belegt, 2),
                    zahl(z.flaeche, 2)
                )),
                Some(k) => s.dazu(
                    format!("{name}/{}", kurzname(g)),
                    eingabe(g, Art::Kennwert, k, &objekt),
                ),
                // HEI-03: Eine zulässige Bodentemperatur begrenzt ebenso.
                None if g == Groesse::Grenzwaermestrom && f.werte.contains_key(&Groesse::Bodentemperatur) => {}
                None if f.art.noetig().contains(&g) => offen.push(format!("{} fehlt", g.name())),
                None => {}
            }
        }
        let keys = s.keys;
        let schritt = format!("heizflaeche_{name}");
        let methode = match f.art {
            Flaechenart::Heizkoerper => HEIZKOERPER,
            Flaechenart::Fussbodenheizung => FUSSBODEN,
        };
        modell.schritt(&schritt, methode, REGEL_FLAECHE, keys, &[("leistung", "W")]);
        r.flaechen.push(Flaechenaufbau {
            nr: *nr,
            schritt,
            name: f.name.clone(),
            art: f.art,
            kreis: kreis.map(|(_, k)| k.titel()),
            offen,
        });
    }
    let fussboden = |f: &Flaechenaufbau| f.art == Flaechenart::Fussbodenheizung;
    if r.flaechen.iter().any(fussboden) && z.teile.iter().any(|t| t.art == Teilart::Boden) {
        r.hinweise.push(
            "Die Heizlast rechnet den Boden mit der Raumtemperatur. Eine Fußbodenheizung gibt auch Wärme nach unten ab. Dieser Anteil ist nicht enthalten."
                .into(),
        );
    }
    // Ohne Luftangabe gibt es keine Heizlast zum Vergleichen.
    if werte.luft.is_some() {
        let mut keys = ["summe", "ohne_gewinne"]
            .map(|n| format!("raum_{}.{n}", r.kurz))
            .to_vec();
        keys.extend(r.flaechen.iter().map(|f| format!("{}.leistung", f.schritt)));
        modell.schritt(
            &format!("deckung_{}", r.kurz),
            DECKUNG,
            REGEL_FLAECHE,
            keys,
            &[("leistung", "W"), ("rest", "W")],
        );
    }
}
