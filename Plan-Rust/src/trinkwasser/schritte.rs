//! Rechenschritte des Trinkwassernetzes auf dem Rechenstand (RECH-01).
//!
//! | Schritt | Rechnung |
//! |---|---|
//! | `durchfluss_<Strecke>` | Summe aller Entnahmen hinter der Strecke |
//! | `strecke_<Strecke>` | Reibung aus der Kennlinie, Einzelwiderstände, Geräte |
//! | `entnahme_<Punkt>` | Druckverlust des Wegs, Höhe, Fließdruck, Reserve |
//! | `vergleich` | Entnahmestelle mit der kleinsten Reserve |
//!
//! Der Rechenstand kennt weder m³/h noch Pa/m oder m/s. Durchflüsse stehen
//! deshalb als Wassermenge je Stunde in m³, das Druckgefälle als Druckverlust
//! je Meter in Pa und die Geschwindigkeit als Weg je Sekunde in m. Der
//! Bezug steckt immer im Namen.
use super::{netz::Ordnung, Kennwerte, Netz, Punkt, Punktart, Quelle, R};
use crate::rechnung::{pruefsumme, Art, Eingabe, Herkunft, Rechenmodell, Verfahren};
use std::collections::BTreeSet;

mod verfahren;
use verfahren::{durchfluss, entnahme, strecke, vergleich};

/// Normfallbeschleunigung in m/s². Festgelegter Wert, keine Eingabe.
pub(super) const G: f64 = 9.80665;

const REGEL: (&str, &str) = (
    "KIONOV.plan Trinkwasser ohne Bemessung · feste Durchflüsse · g = 9,80665 m/s²",
    "kionov.trinkwasser.v1",
);
const DURCHFLUSS: (&str, u32) = ("Durchfluss je Strecke", 1);
const STRECKE: (&str, u32) = ("Druckverlust je Strecke", 1);
const ENTNAHME: (&str, u32) = ("Fließdruck an der Entnahmestelle", 1);
const VERGLEICH: (&str, u32) = ("Ungünstigste Entnahmestelle", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: DURCHFLUSS.0,
        version: DURCHFLUSS.1,
        rechne: durchfluss,
    },
    Verfahren {
        name: STRECKE.0,
        version: STRECKE.1,
        rechne: strecke,
    },
    Verfahren {
        name: ENTNAHME.0,
        version: ENTNAHME.1,
        rechne: entnahme,
    },
    Verfahren {
        name: VERGLEICH.0,
        version: VERGLEICH.1,
        rechne: vergleich,
    },
];

/// Eingabe aufnehmen, sofern vorhanden. Fehlende Werte meldet das Verfahren.
fn nimm(r: &mut Rechenmodell, liste: &mut Vec<String>, key: String, e: Eingabe) {
    r.eingabe(key.clone(), e);
    liste.push(key);
}
fn kennwert(wert: f64, einheit: &str, objekt: &str, q: &Quelle) -> Eingabe {
    Eingabe::neu(Art::Kennwert, wert, einheit, objekt, &q.kurz())
}
fn geometrie(wert: f64, objekt: &str) -> Eingabe {
    let stand = pruefsumme(&wert);
    Eingabe::neu(Art::Geometrie, wert, "m", objekt, &stand[..16])
}

/// Netz und Kennwerte als Rechenmodell. Setzt ein Netz ohne sperrende
/// Befunde voraus. Strecken ohne Entnahme dahinter werden nicht gerechnet.
pub(super) fn modell(
    netz: &Netz,
    o: &Ordnung,
    k: &Kennwerte,
    fachmodell: Herkunft,
) -> R<Rechenmodell> {
    let quelle = match o.uebergabe {
        Some(q) if !o.gesperrt() => q,
        _ => return Err("Zuerst die Befunde im Leitungsnetz klären.".into()),
    };
    if netz.entnahmen().next().is_none() {
        return Err("Keine Entnahmestelle im Strang.".into());
    }
    let leer = Default::default();
    let angabe = k.straenge.get(&netz.strang).unwrap_or(&leer);
    let mut r = Rechenmodell {
        fachmodell: Some(fachmodell),
        ..Default::default()
    };
    let versorgt: BTreeSet<u32> = netz
        .entnahmen()
        .flat_map(|(id, _)| o.weg(netz, id))
        .collect();
    for (&punkt, &id) in o.zulauf.iter().filter(|(_, s)| versorgt.contains(*s)) {
        let mut ein = Vec::new();
        let p = &netz.punkte[&punkt];
        if p.art == Punktart::Entnahme {
            durchfluss_eingaben(&mut r, &mut ein, punkt, p, angabe.entnahmen.get(&punkt));
        }
        for s in o.abgang.get(&punkt).into_iter().flatten() {
            if versorgt.contains(s) {
                ein.push(format!("durchfluss_{s}.menge_je_stunde"));
                ein.push(format!("durchfluss_{s}.ohne_gleichzeitigkeit"));
            }
        }
        r.schritt(
            &format!("durchfluss_{id}"),
            DURCHFLUSS,
            REGEL,
            ein,
            &[("menge_je_stunde", "m³"), ("ohne_gleichzeitigkeit", "m³")],
        );
        let ein = strecken_eingaben(&mut r, netz, k, angabe, id);
        r.schritt(
            &format!("strecke_{id}"),
            STRECKE,
            REGEL,
            ein,
            &[
                ("reibung", "Pa"),
                ("einzel", "Pa"),
                ("geraete", "Pa"),
                ("verlust", "Pa"),
            ],
        );
    }
    let mut reserven = Vec::new();
    for (id, p) in netz.entnahmen() {
        let mut ein = Vec::new();
        if let Some(a) = &angabe.druck {
            let e = Eingabe::neu(
                Art::Randbedingung,
                a.wert,
                "Pa",
                &format!("Übergabe {quelle}/Fließdruck"),
                &a.quelle.kurz(),
            );
            nimm(&mut r, &mut ein, "versorgung/druck".into(), e);
        }
        if let Some(a) = &angabe.dichte {
            let e = kennwert(a.wert, "kg/m³", "Wasser/Dichte", &a.quelle);
            nimm(&mut r, &mut ein, "wasser/dichte".into(), e);
        }
        let e = geometrie(
            netz.punkte[&quelle].hoehe,
            &format!("Netzpunkt {quelle}/Höhe"),
        );
        nimm(&mut r, &mut ein, "versorgung/hoehe".into(), e);
        let e = geometrie(p.hoehe, &format!("Netzpunkt {id}/Höhe"));
        nimm(&mut r, &mut ein, format!("entnahme/{id}/hoehe_entnahme"), e);
        if let Some(a) = angabe
            .entnahmen
            .get(&id)
            .and_then(|a| a.mindestdruck.as_ref())
        {
            let objekt = format!("Entnahmestelle {id}/Mindestfließdruck");
            let e = kennwert(a.wert, "Pa", &objekt, &a.quelle);
            nimm(&mut r, &mut ein, format!("entnahme/{id}/mindestdruck"), e);
        }
        ein.extend(
            o.weg(netz, id)
                .iter()
                .map(|s| format!("strecke_{s}.verlust")),
        );
        r.schritt(
            &format!("entnahme_{id}"),
            ENTNAHME,
            REGEL,
            ein,
            &[
                ("verlust", "Pa"),
                ("hoehendruck", "Pa"),
                ("fliessdruck", "Pa"),
                ("reserve", "Pa"),
            ],
        );
        reserven.push(format!("entnahme_{id}.reserve"));
    }
    r.schritt(
        "vergleich",
        VERGLEICH,
        REGEL,
        reserven,
        &[("reserve", "Pa"), ("entnahme", "1")],
    );
    Ok(r)
}

/// Durchfluss und Gleichzeitigkeit. Ohne passenden Beleg gelten beide als
/// Annahme aus dem Leitungsnetz.
fn durchfluss_eingaben(
    r: &mut Rechenmodell,
    ein: &mut Vec<String>,
    id: u32,
    p: &Punkt,
    angabe: Option<&super::Entnahmeangabe>,
) {
    let beleg = angabe
        .and_then(|a| a.durchfluss.as_ref())
        .filter(|b| b.passt(p));
    let (art, stand) = match beleg {
        Some(b) => (Art::Kennwert, b.quelle.kurz()),
        None => (Art::Annahme, "Leitungsnetz ohne Beleg".to_string()),
    };
    if let Some(m) = p.menge {
        let objekt = format!("Entnahmestelle {id}/Durchfluss");
        let e = Eingabe::neu(art, m * 0.001, "m³", &objekt, &stand);
        nimm(r, ein, format!("entnahme/{id}/menge_je_stunde"), e);
    }
    let objekt = format!("Entnahmestelle {id}/Gleichzeitigkeit");
    let e = Eingabe::neu(art, p.gleichzeitigkeit, "1", &objekt, &stand);
    nimm(r, ein, format!("entnahme/{id}/gleichzeitigkeit"), e);
}

fn strecken_eingaben(
    r: &mut Rechenmodell,
    netz: &Netz,
    k: &Kennwerte,
    strang: &super::Strangangabe,
    id: u32,
) -> Vec<String> {
    let mut ein = vec![format!("durchfluss_{id}.menge_je_stunde")];
    let b = format!("strecke/{id}");
    let e = geometrie(
        netz.strecken[&id].laenge,
        &format!("Netzstrecke {id}/Länge"),
    );
    nimm(r, &mut ein, format!("{b}/laenge"), e);
    let Some(a) = strang.strecken.get(&id) else {
        return ein;
    };
    if let Some((kennung, rohr)) = a.rohr.as_ref().and_then(|n| k.rohre.get_key_value(n)) {
        let mit = |wert: f64, einheit: &str, was: &str| {
            kennwert(
                wert,
                einheit,
                &format!("Rohr {kennung}/{was}"),
                &rohr.quelle,
            )
            .mit_material(kennung, &rohr.quelle.stand)
        };
        let e = mit(rohr.innen, "mm", "Innendurchmesser");
        nimm(r, &mut ein, format!("{b}/rohr/innen"), e);
        for (i, p) in rohr.kennlinie.iter().enumerate() {
            let e = mit(p.menge * 0.001, "m³", "Kennlinie Durchfluss");
            nimm(r, &mut ein, format!("{b}/rohr/p{i:02}/menge_je_stunde"), e);
            let e = mit(p.gefaelle, "Pa", "Kennlinie Druckverlust");
            nimm(
                r,
                &mut ein,
                format!("{b}/rohr/p{i:02}/druckverlust_je_meter"),
                e,
            );
        }
    }
    for (i, z) in a.widerstaende.iter().enumerate() {
        let e = kennwert(z.zeta, "1", &format!("{}/ζ", z.bezeichnung), &z.quelle);
        nimm(r, &mut ein, format!("{b}/z{i:02}/zeta"), e);
        let e = kennwert(
            f64::from(z.anzahl),
            "1",
            &format!("{}/Anzahl", z.bezeichnung),
            &z.quelle,
        );
        nimm(r, &mut ein, format!("{b}/z{i:02}/anzahl"), e);
    }
    if !a.widerstaende.is_empty() {
        if let Some(d) = &strang.dichte {
            let e = kennwert(d.wert, "kg/m³", "Wasser/Dichte", &d.quelle);
            nimm(r, &mut ein, "wasser/dichte".into(), e);
        }
    }
    for (i, g) in a.geraete.iter().enumerate() {
        let e = kennwert(
            g.menge * 0.001,
            "m³",
            &format!("{}/Bezugsdurchfluss", g.bezeichnung),
            &g.quelle,
        );
        nimm(r, &mut ein, format!("{b}/g{i:02}/menge_je_stunde"), e);
        let e = kennwert(
            g.druck,
            "Pa",
            &format!("{}/Druckverlust", g.bezeichnung),
            &g.quelle,
        );
        nimm(r, &mut ein, format!("{b}/g{i:02}/druckverlust"), e);
    }
    ein
}
