//! Zuströmende Luft im Rechenmodell: Luftwechsel mit Außenluft oder Zuluft und
//! Überströmung aus LUE-03.
use super::*;
use crate::heizlast::rechnen::{LUFTMENGEN, LUFTWECHSEL, LUFT_GENAU};

const LUFTERGEBNIS: [(&str, &str); 4] = [
    ("verlust", "W"),
    ("gewinn", "W"),
    ("summe", "W"),
    ("strom", "m³/h"),
];

/// Luftwechsel und Volumen, dazu die Außentemperatur.
fn aussenluft(
    s: &mut Schrittbau,
    z: &Zone,
    h: &Heizung,
    n: &Kennwert,
    r: &str,
    offen: &mut Vec<String>,
) -> Luftaufbau {
    geschlossen(s, z, r, offen);
    s.dazu(
        format!("{r}/volumen"),
        Eingabe::neu(
            Art::Geometrie,
            z.volumen,
            "m³",
            &raumobjekt(&z.key),
            &pruefsumme(&(&z.kontur, z.flaeche, z.hoehe))[..16],
        ),
    );
    s.dazu(
        format!("{r}/luftwechsel"),
        eingabe(
            Groesse::Luftwechsel,
            Art::Randbedingung,
            n,
            &raumobjekt(&z.key),
        ),
    );
    if !s.projekt(h, Groesse::Aussentemperatur) {
        offen.push(format!("{} fehlt", Groesse::Aussentemperatur.name()));
    }
    Luftaufbau {
        kurz: "aussenluft".into(),
        name: format!("Außenluft {}/h · {} m³", knapp(n.wert), zahl(z.volumen, 2)),
        herkunft: n.stand(),
    }
}
fn luftwaerme(s: &mut Schrittbau, h: &Heizung, offen: &mut Vec<String>) {
    if !s.projekt(h, Groesse::Luftwaerme) {
        offen.push(format!("{} fehlt", Groesse::Luftwaerme.name()));
    }
}

pub(super) fn luftwechsel(
    z: &Zone,
    h: &Heizung,
    werte: &Raumwerte,
    n: &Kennwert,
    modell: &mut Rechenmodell,
    r: &mut Raumaufbau,
) {
    let mut offen = vec![];
    let mut s = Schrittbau {
        modell: &mut *modell,
        keys: vec![],
    };
    temperatur(&mut s, z, werte, &r.kurz, &mut offen);
    r.luft
        .push(aussenluft(&mut s, z, h, n, &r.kurz, &mut offen));
    luftwaerme(&mut s, h, &mut offen);
    let keys = s.keys;
    r.offen_luft = offen;
    let schritt = format!("luft_{}", r.kurz);
    modell.schritt(&schritt, LUFTWECHSEL, REGEL, keys, &LUFTERGEBNIS);
}

/// Zuluft, Abluft und Überströmung aus LUE-03. Dort ermittelte, aber nicht
/// belegte Überströmmengen sind außerhalb des Moduls nicht zugänglich. Sie
/// bleiben offen, wenn sie das Ergebnis ändern könnten.
#[allow(clippy::too_many_arguments)]
pub(super) fn luftmengen(
    m: &Raumhuelle,
    z: &Zone,
    luft: &Lueftung,
    h: &Heizung,
    werte: &Raumwerte,
    (zuluft, undicht): (Option<&Kennwert>, Option<&Kennwert>),
    modell: &mut Rechenmodell,
    r: &mut Raumaufbau,
) {
    let k = r.kurz.clone();
    let mut offen = vec![];
    let mut s = Schrittbau {
        modell: &mut *modell,
        keys: vec![],
    };
    temperatur(&mut s, z, werte, &k, &mut offen);
    luftwaerme(&mut s, h, &mut offen);
    let menge = |wert: f64, stand: &str, objekt: &str| {
        Eingabe::neu(
            Art::Randbedingung,
            wert,
            "m³/h",
            objekt,
            &begrenzt(stand, "ohne Stand"),
        )
    };
    let herkunft = |v: &crate::lueftung::Sollwert| {
        format!("Luftmengen · {} · Eingabe {}", v.quelle.text(), v.eingabe)
    };
    let raumluft = luft.raeume.get(&z.key);
    let zu = raumluft.and_then(|l| l.zuluft.as_ref());
    let ab = raumluft.and_then(|l| l.abluft.as_ref());
    for (name, art, v) in [("Zuluft", "zu", zu), ("Abluft", "ab", ab)] {
        match v {
            Some(v) => s.dazu(
                format!("{k}/{art}"),
                menge(v.wert, &herkunft(v), &raumobjekt(&z.key)),
            ),
            None => offen.push(format!("{name} fehlt im Fenster „Luftmengen“")),
        }
    }
    if let Some(v) = zu.filter(|v| v.wert > 0.) {
        r.luft.push(Luftaufbau {
            kurz: "zuluft".into(),
            name: format!("Zuluft {} m³/h", zahl(v.wert, 1)),
            herkunft: herkunft(v),
        });
        if zuluft.is_none() {
            offen.push(format!("{} fehlt", Groesse::Zulufttemperatur.name()));
        }
    }
    if let Some(t) = zuluft {
        s.dazu(
            format!("{k}/zulufttemperatur"),
            eingabe(
                Groesse::Zulufttemperatur,
                Art::Randbedingung,
                t,
                &raumobjekt(&z.key),
            ),
        );
    }
    match undicht {
        Some(n) => {
            let a = aussenluft(&mut s, z, h, n, &k, &mut offen);
            r.luft.push(a);
        }
        None => r
            .hinweise
            .push("Undichtheiten der Hülle und Fensterlüftung sind nicht angesetzt.".into()),
    }
    let mut unbelegt = false;
    let (mut ein, mut aus) = (0., 0.);
    for w in luft.wege.values() {
        let anderer = match (w.von == z.key, w.nach == z.key) {
            (true, false) => &w.nach,
            (false, true) => &w.von,
            _ => continue,
        };
        let weg = wegname(w.id);
        let key = format!("{k}/weg/{weg}");
        let nachbar = m.zone(anderer);
        let gegen = nachbar.and_then(|n| h.raeume.get(&n.key)?.temperatur.as_ref());
        if let Some(t) = gegen {
            s.dazu(
                format!("{key}/gegen"),
                eingabe(
                    Groesse::Raumtemperatur,
                    Art::Randbedingung,
                    t,
                    &raumobjekt(anderer),
                ),
            );
        }
        let name = nachbar.map_or("einem Raum, der im Modell fehlt", |n| n.name.as_str());
        let objekt = begrenzt(&w.titel(), "Überströmweg");
        match &w.menge {
            Some(v) if w.von == z.key => {
                aus += v.wert;
                let e = menge(v.wert, &herkunft(v), &objekt);
                s.dazu(format!("{key}/aus"), e);
            }
            Some(v) => {
                ein += v.wert;
                let e = menge(v.wert, &herkunft(v), &objekt);
                s.dazu(format!("{key}/ein"), e);
                if v.wert > 0. {
                    if gegen.is_none() {
                        offen.push(format!("Raumtemperatur von {name} fehlt"));
                    }
                    r.luft.push(Luftaufbau {
                        kurz: weg,
                        name: format!("{} aus {name} {} m³/h", w.titel(), zahl(v.wert, 1)),
                        herkunft: herkunft(v),
                    });
                }
            }
            None => {
                unbelegt = true;
                let e = Eingabe::neu(Art::Randbedingung, 1., "1", &objekt, "Menge nicht belegt");
                s.dazu(format!("{key}/offen"), e);
                let gleich = r
                    .temperatur
                    .zip(gegen)
                    .is_some_and(|(i, t)| (i - t.wert).abs() < GLEICH);
                if !gleich {
                    offen.push(format!(
                        "{} · Menge nicht belegt und {name} ist nicht nachweislich gleich warm",
                        w.titel()
                    ));
                }
            }
        }
    }
    if let (Some(zu), Some(ab), false) = (zu, ab, unbelegt) {
        let aussen = undicht.map_or(0., |n| n.wert * z.volumen);
        let fehlt = ab.wert + aus - zu.wert - ein - aussen;
        if fehlt > LUFT_GENAU {
            offen.push(format!(
                "Es strömen {} m³/h mehr ab als zu. Luftmengen ausgleichen oder den Luftwechsel mit Außenluft belegen",
                zahl(fehlt, 1)
            ));
        }
    }
    let keys = s.keys;
    r.offen_luft = offen;
    modell.schritt(&format!("luft_{k}"), LUFTMENGEN, REGEL, keys, &LUFTERGEBNIS);
}
