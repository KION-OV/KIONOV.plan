//! Hüllflächen und Wärmebrücken im gemeinsamen Rechenstand (RECH-01).
//!
//! | Schritt | Inhalt |
//! |---|---|
//! | `flaeche_<bereich>` | Hüllfläche der beheizten Räume je Bereich in m² |
//! | `flaeche_huelle` | Summe der Bereiche |
//! | `leitwert_<bereich>` | Summe U · A, so weit U bekannt ist, in W/K |
//! | `laenge_<typ>` | Länge eines Anschlusstyps in m |
//! | `belegt` | Summe ψ · L aller nutzbaren Kennwerte in W/K |
//! | `pauschal` | Zuschlag mal Hüllfläche in W/K |
//!
//! Jede Fläche und jede Länge ist genau eine Eingabe. Der Rechenstand weist
//! eine doppelte Eingabe in einem Schritt zurück.
use super::anschluesse::{Anschluss, Typ};
use super::bilanz::{Kennwert, Zuschlag};
use super::flaechen::Flaeche;
use super::{Waermebruecken, R};
use crate::rechnung::{pruefsumme, Art, Ausgabe, Eingabe, Herkunft, Rechenmodell, Rechenstand, Verfahren, Werte};
use crate::zonen::stand::Grenzart;
use std::collections::BTreeMap;

const REGEL: (&str, &str) = ("KIONOV.plan Hüllflächen und Anschlusslängen ohne Nachweis", "ENE-02, ENE-03 v1");
const FLAECHE: (&str, u32) = ("Summe der Hüllflächen", 1);
const LAENGE: (&str, u32) = ("Summe der Anschlusslängen", 1);
const LEITWERT: (&str, u32) = ("Leitwert aus U-Wert und Fläche", 1);
const PSI: (&str, u32) = ("Leitwert aus ψ und Länge", 1);
const PAUSCHAL: (&str, u32) = ("Pauschaler Zuschlag auf die Hüllfläche", 1);

const VERFAHREN: &[Verfahren] = &[
    Verfahren { name: FLAECHE.0, version: FLAECHE.1, rechne: |w| summe(w, "m²") },
    Verfahren { name: LAENGE.0, version: LAENGE.1, rechne: |w| summe(w, "m") },
    Verfahren { name: LEITWERT.0, version: LEITWERT.1, rechne: leitwert },
    Verfahren { name: PSI.0, version: PSI.1, rechne: psi },
    Verfahren { name: PAUSCHAL.0, version: PAUSCHAL.1, rechne: pauschal },
];

fn schluessel(w: &Werte) -> Vec<String> {
    w.schluessel().map(str::to_owned).collect()
}
fn summe(w: &Werte, einheit: &str) -> R<Ausgabe> {
    let keys = schluessel(w);
    let mut s = 0.;
    for k in &keys {
        s += w.get(k, einheit)?;
    }
    let mut a = Ausgabe::default();
    a.wert("summe", s).zwischenwert("anzahl", keys.len() as f64, "1");
    Ok(a)
}
fn leitwert(w: &Werte) -> R<Ausgabe> {
    let (mut s, mut flaeche) = (0., 0.);
    for k in schluessel(w).iter().filter_map(|k| k.strip_prefix("u/")) {
        let a = w.get(&format!("flaeche/{k}"), "m²")?;
        s += w.get(&format!("u/{k}"), "W/(m²K)")? * a;
        flaeche += a;
    }
    let mut a = Ausgabe::default();
    a.wert("summe", s).zwischenwert("flaeche", flaeche, "m²");
    Ok(a)
}
fn psi(w: &Werte) -> R<Ausgabe> {
    let (mut s, mut laenge) = (0., 0.);
    for k in schluessel(w).iter().filter_map(|k| k.strip_prefix("psi/")) {
        let l = w.get(&format!("laenge_{k}.summe"), "m")?;
        s += w.get(&format!("psi/{k}"), "W/(m·K)")? * l;
        laenge += l;
    }
    let mut a = Ausgabe::default();
    a.wert("summe", s).zwischenwert("laenge", laenge, "m");
    Ok(a)
}
fn pauschal(w: &Werte) -> R<Ausgabe> {
    let mut a = Ausgabe::default();
    a.wert("summe", w.get("zuschlag", "W/(m²K)")? * w.get("flaeche_huelle.summe", "m²")?);
    Ok(a)
}

pub(super) fn bereich(a: Grenzart) -> &'static str {
    match a {
        Grenzart::Aussenluft => "aussenluft",
        Grenzart::Erdreich => "erdreich",
        Grenzart::Unbeheizt => "unbeheizt",
        Grenzart::Nachbarzone => "nachbarzone",
        Grenzart::Offen => "offen",
    }
}
fn begrenzt(t: &str, max: usize, ersatz: &str) -> String {
    if t.trim().is_empty() {
        ersatz.into()
    } else {
        t.chars().take(max).collect()
    }
}
fn eingabe(art: Art, wert: f64, einheit: &str, objekt: &str, stand: &str) -> Eingabe {
    Eingabe::neu(art, wert, einheit, &begrenzt(objekt, 192, "ohne Kennung"), &begrenzt(stand, 192, "ohne Stand"))
}

pub(super) fn rechnen(
    (projekt, index): (&str, &str),
    flaechen: &[Flaeche],
    anschluesse: &[Anschluss],
    typen: &[Typ],
    w: &Waermebruecken,
) -> R<Rechenstand> {
    let mut m = Rechenmodell {
        fachmodell: Some(Herkunft {
            objekt: begrenzt(projekt, 192, "Plan ohne Kennung"),
            stand: begrenzt(index, 192, "ohne Planindex"),
        }),
        ..Default::default()
    };
    let mut je: BTreeMap<&str, (Vec<String>, Vec<String>)> = BTreeMap::new();
    for f in flaechen.iter().filter(|f| f.huelle) {
        let (key, k) = (format!("flaeche/{}", f.kennung), je.entry(bereich(f.bereich)).or_default());
        m.eingabe(&key, eingabe(Art::Geometrie, f.flaeche, "m²", &f.objekt, &format!("Geometrie {}", f.geometrie)));
        if let Ok(u) = &f.u {
            let mut e = eingabe(Art::Kennwert, u.wert, "W/(m²K)", &f.objekt, &u.quelle);
            if let Some((kennung, version)) = &u.aufbau {
                e = e.mit_material(&begrenzt(kennung, 96, "ohne Kennung"), &begrenzt(version, 96, "ohne Version"));
            }
            let u = format!("u/{}", f.kennung);
            m.eingabe(&u, e);
            k.1.extend([key.clone(), u]);
        }
        k.0.push(key);
    }
    let mut bereiche = Vec::new();
    for (name, (flaeche, u)) in je {
        m.schritt(&format!("flaeche_{name}"), FLAECHE, REGEL, flaeche, &[("summe", "m²")]);
        bereiche.push(format!("flaeche_{name}.summe"));
        if !u.is_empty() {
            m.schritt(&format!("leitwert_{name}"), LEITWERT, REGEL, u, &[("summe", "W/K")]);
        }
    }
    if !bereiche.is_empty() {
        m.schritt("flaeche_huelle", FLAECHE, REGEL, bereiche, &[("summe", "m²")]);
        let z = Zuschlag::von(w);
        let art = if z.annahme { Art::Annahme } else { Art::Kennwert };
        m.eingabe("zuschlag", eingabe(art, z.wert, "W/(m²K)", "Wärmebrücken, pauschal", &z.quelle));
        let quellen = vec!["zuschlag".to_owned(), "flaeche_huelle.summe".to_owned()];
        m.schritt("pauschal", PAUSCHAL, REGEL, quellen, &[("summe", "W/K")]);
    }
    let mut belegt = Vec::new();
    for t in typen {
        let mut keys = Vec::new();
        for i in &t.stellen {
            let a = &anschluesse[*i];
            let key = format!("laenge/{i:06}");
            let geometrie = format!("Geometrie {}", &pruefsumme(&(a.a, a.b))[..16]);
            m.eingabe(&key, eingabe(Art::Geometrie, a.laenge, "m", &a.bauteile.join(" / "), &geometrie));
            keys.push(key);
        }
        m.schritt(&format!("laenge_{}", t.kennung), LAENGE, REGEL, keys, &[("summe", "m")]);
        if let Kennwert::Nutzbar(k) = Kennwert::von(t, w) {
            let key = format!("psi/{}", t.kennung);
            m.eingabe(&key, eingabe(Art::Kennwert, k.wert, "W/(m·K)", &t.titel(), &k.stand()));
            belegt.extend([key, format!("laenge_{}.summe", t.kennung)]);
        }
    }
    if !belegt.is_empty() {
        m.schritt("belegt", PSI, REGEL, belegt, &[("summe", "W/K")]);
    }
    let mut stand = Rechenstand::default();
    stand.uebernehme(m)?;
    stand.rechne(VERFAHREN)?;
    // Das Archiv dient Freigaben. Hier würde es nur Speicher belegen.
    stand.archiv.clear();
    match stand.ergebnisse.iter().find(|(_, e)| e.gueltig().is_none()) {
        Some((k, _)) => Err(format!("Der Rechenschritt {k} der Gebäudehülle lieferte kein Ergebnis.")),
        None => Ok(stand),
    }
}
