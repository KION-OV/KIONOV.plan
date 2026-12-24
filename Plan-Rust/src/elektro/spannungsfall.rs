//! ELT-06 · Betriebsstrom, Belastbarkeit, Spannungsfall und Querschnitt.
//!
//! Betriebsstrom   I(L) = P(L) / (U₀ · cos φ)      mit U₀ = U / √3
//! Leiter          r = ρ₂₀ · (1 + α · (ϑ − 20 °C)) / S
//! Spannungsfall   ΔU = L · Re[(I(L) + I(N)) · e^(−jφ) · (r + jx)]
//!
//! Der Neutralleiterstrom I(N) ist die Zeigersumme der Außenleiterströme.
//! Einphasig folgt daraus der bekannte Faktor 2, bei gleicher Belastung aller
//! drei Außenleiter der Faktor 1. Die gesamte Last sitzt rechnerisch am Ende
//! des längsten Wegs. Neutral- und Außenleiter haben denselben Querschnitt.
use super::kennwert::{Kennwert, BEMESSUNG};
use super::laengen::{leitung_schritt, Laenge};
use super::nachweis::*;
use super::rechnung::{kreis_schritt, Bilanz};
use super::*;
use crate::rechnung::{Art, Ausgabe, Eingabe, Rechenmodell, Rechenstand, Verfahren, Werte};

const REGEL: (&str, &str) = (
    "KIONOV.plan Vorbemessung nach dem ohmschen Gesetz in komplexer Rechnung",
    "Spannungsfall 1",
);
const METHODE: (&str, u32) = ("Querschnitt und Spannungsfall", 1);
pub(super) const VERFAHREN: &[Verfahren] = &[Verfahren {
    name: METHODE.0,
    version: METHODE.1,
    rechne: bemessung,
}];

const BELASTBARKEIT: (&str, &str) = ("pruef_belastbarkeit", "Belastbarkeit");
const SPANNUNGSFALL: (&str, &str) = ("pruef_spannungsfall", "Spannungsfall");
const VORSCHLAG: (&str, &str) = ("pruef_vorschlag", "Querschnittsvorschlag");

pub(super) const GROESSEN: &[Groesse] = &[
    groesse("betriebsstrom", "Betriebsstrom", A),
    groesse("belastbarkeit", "Belastbarkeit", A),
    groesse("spannungsfall_v", "Spannungsfall", V),
    groesse("spannungsfall", "Spannungsfall", "%"),
    groesse("grenze", "Grenze Spannungsfall", "%"),
    groesse("vorschlag", "Kleinster Querschnitt", MM2),
    groesse("massgebend", "Maßgebende Bedingung", "1"),
    groesse(BELASTBARKEIT.0, BELASTBARKEIT.1, "1"),
    groesse(SPANNUNGSFALL.0, SPANNUNGSFALL.1, "1"),
    groesse(VORSCHLAG.0, VORSCHLAG.1, "1"),
];

pub(super) fn schritt(nr: u16) -> String {
    format!("bemessung_{nr:03}")
}
pub(super) fn lies(s: &Rechenstand, nr: u16) -> Option<Nachweis<'_>> {
    Nachweis::lies(s, &schritt(nr), GROESSEN)
}
/// Warum die nächstkleinere eingetragene Stufe nicht reicht.
pub(super) fn massgebend(code: f64) -> &'static str {
    match code as u8 {
        1 => "Belastbarkeit",
        2 => "Spannungsfall",
        3 => "Belastbarkeit und Spannungsfall",
        _ => "kleinste eingetragene Stufe",
    }
}

/// Leistung je Außenleiter aus ELT-04 übernehmen.
fn leistung(s: &mut Sammler, nr: u16, stand: &Rechenstand) {
    let schritt = kreis_schritt(nr);
    let lauf = stand.ergebnisse.get(&schritt).and_then(|e| e.gueltig());
    let (Some(lauf), Some(b)) = (lauf, Bilanz::lies(stand, &schritt)) else {
        return s.fehlt("leistung", "gültige Leistungssumme");
    };
    if b.luecken[2] > 0 {
        return s.fehlt("leistung", "Phase des Stromkreises oder eines Verbrauchers");
    }
    if b.summe <= 0. {
        return s.fehlt("leistung", "wirksame Leistung");
    }
    for (i, name) in ["leistung_l1", "leistung_l2", "leistung_l3"]
        .into_iter()
        .enumerate()
    {
        let titel = format!("Leistung L{} mit Gleichzeitigkeit", i + 1);
        s.vorstufe(name, &titel, "W", b.nach[i], lauf);
    }
    s.ungeklaert(
        "leistung",
        "Belege zur Leistungssumme",
        b.luecken[0] + b.luecken[1],
        lauf,
    );
}
/// Längsten Weg aus ELT-05 übernehmen.
pub(super) fn laenge(s: &mut Sammler, nr: u16, wege: &Rechenstand) {
    let lauf = wege
        .ergebnisse
        .get(&leitung_schritt(nr))
        .and_then(|e| e.gueltig());
    let (Some(lauf), Some(l)) = (lauf, Laenge::lies(wege, nr)) else {
        return s.fehlt("laenge", "gültige Leitungslänge");
    };
    if l.verbraucher == 0 {
        return s.fehlt("laenge", "Verlegeweg zu einem Verbraucher");
    }
    s.vorstufe("laenge", "Längster Weg", "m", l.laengster_weg, lauf);
    s.ungeklaert("laenge", "Verlegeweg aller Verbraucher", l.ohne_weg, lauf);
}
pub(super) fn querschnitt(s: &mut Sammler, nr: u16, k: &Stromkreis) {
    s.beleg(
        "querschnitt",
        "Querschnitt",
        MM2,
        k.leitung.querschnitt.as_ref(),
        &kreisname(nr),
    );
}

fn modell(
    e: &Elektro,
    m: &Modellstand,
    leistungen: &Rechenstand,
    wege: &Rechenstand,
) -> R<Rechenmodell> {
    e.pruefe()?;
    let mut r = rechenmodell(e, m);
    for (&nr, k) in &e.kreise {
        let mut s = Sammler::neu(&mut r, format!("bemessung/{nr:03}"));
        leistung(&mut s, nr, leistungen);
        laenge(&mut s, nr, wege);
        for &kw in BEMESSUNG {
            s.kennwert(kw, e.kennwert_am_kreis(nr, kw));
        }
        querschnitt(&mut s, nr, k);
        let stufen = &k.bemessung.belastbarkeit;
        for (i, stufe) in stufen.iter().enumerate() {
            let titel = format!("Belastbarkeit Stufe {}", i + 1);
            let herkunft = stufe.strom.text();
            for (name, wert, einheit) in [
                ("mm2", stufe.querschnitt, MM2),
                ("strom", stufe.strom.wert, A),
            ] {
                s.setze(
                    &format!("stufe/{i:02}/{name}"),
                    Eingabe::neu(Art::Kennwert, wert, einheit, &titel, &herkunft),
                );
            }
        }
        if stufen.is_empty() {
            s.fehlt("stufen", "Belastbarkeit je Querschnitt");
        } else if let Some(q) = &k.leitung.querschnitt {
            if !stufen.iter().any(|x| x.querschnitt == q.wert) {
                s.fehlt("stufe_gewaehlt", "Belastbarkeit des gewählten Querschnitts");
            }
        }
        s.schritt(&schritt(nr), METHODE, REGEL, bemessung, GROESSEN);
    }
    Ok(r)
}

/// Eingaben übernehmen und nur die betroffenen Schritte neu rechnen.
pub(super) fn aktualisiere(
    s: &mut Rechenstand,
    e: &Elektro,
    m: &Modellstand,
    leistungen: &Rechenstand,
    wege: &Rechenstand,
) -> R<Vec<String>> {
    s.uebernehme(modell(e, m, leistungen, wege)?)?;
    s.rechne(VERFAHREN)
}

/// Größter Spannungsfall in Längsrichtung der drei Außenleiter in V.
/// `r` und `x` in Ω/m, `l` in m.
fn laengs(i: [f64; 3], cos: f64, r: f64, x: f64, l: f64) -> f64 {
    let sin = (1. - cos * cos).max(0.).sqrt();
    let (re, im) = (r * cos + x * sin, x * cos - r * sin);
    let halb = 3_f64.sqrt() / 2.;
    let mut groesster = 0_f64;
    for k in 0..3 {
        if i[k] <= 0. {
            continue;
        }
        // Zeigersumme aus Außen- und Neutralleiterstrom, bezogen auf die
        // Spannung von Leiter k.
        let gleich = i[k];
        let nacheilend = i[(k + 1) % 3];
        let voreilend = i[(k + 2) % 3];
        let a = 2. * gleich - (nacheilend + voreilend) / 2.;
        let b = (voreilend - nacheilend) * halb;
        groesster = groesster.max(l * (a * re - b * im));
    }
    groesster
}

fn bemessung(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    let kw = |k: Kennwert| {
        let m = k.merkmal();
        zahl(w, m.name, m.einheit)
    };
    let u0 = kw(Kennwert::Leiterspannung)?.map(|u| u / 3_f64.sqrt());
    if let Some(u) = u0 {
        out.zwischenwert("spannung_gegen_neutralleiter", u, V);
    }
    let cos = kw(Kennwert::Leistungsfaktor)?;
    let last = (
        zahl(w, "leistung_l1", "W")?,
        zahl(w, "leistung_l2", "W")?,
        zahl(w, "leistung_l3", "W")?,
    );
    let strom = match (last, u0, cos) {
        ((Some(a), Some(b), Some(c)), Some(u), Some(cos)) => Some([a, b, c].map(|p| p / (u * cos))),
        _ => None,
    };
    let ib = strom.map(|i| i[0].max(i[1]).max(i[2]));
    if let (Some(i), Some(ib)) = (strom, ib) {
        for (n, v) in ["strom_l1", "strom_l2", "strom_l3"].into_iter().zip(i) {
            out.zwischenwert(n, v, A);
        }
        out.wert("betriebsstrom", ib);
    }

    // Widerstand bei Betriebstemperatur und 1 mm², Reaktanz je Meter.
    let leiter = match (
        kw(Kennwert::SpezifischerWiderstand)?,
        kw(Kennwert::Temperaturbeiwert)?,
        kw(Kennwert::Betriebstemperatur)?,
        kw(Kennwert::Reaktanzbelag)?,
    ) {
        (Some(rho), Some(alpha), Some(theta), Some(x)) => {
            let warm = rho * (1. + alpha * (theta - 20.));
            if warm <= 0. {
                return Err("Der warme Leiterwiderstand ist nicht positiv.".into());
            }
            out.zwischenwert("spezifischer_widerstand_warm", warm, "Ω·mm²/m");
            Some((warm, x / 1000.))
        }
        _ => None,
    };
    let laenge = zahl(w, "laenge", "m")?;
    let grenze = kw(Kennwert::Spannungsfallgrenze)?;
    if let Some(g) = grenze {
        out.wert("grenze", g);
    }
    // Spannungsfall in V und % für einen Querschnitt.
    let fall = |s: f64| -> Option<(f64, f64)> {
        let (warm, x) = leiter?;
        let du = laengs(strom?, cos?, warm / s, x, laenge?);
        Some((du, 100. * du / u0?))
    };

    // Querschnitt und Belastbarkeit, aufsteigend nach der Nummer der Stufe.
    let mut stufen: Vec<(f64, f64)> = Vec::new();
    for k in w.schluessel().filter(|k| k.contains("/stufe/")) {
        if let Some(basis) = k.strip_suffix("/mm2") {
            stufen.push((w.get(k, MM2)?, w.get(&format!("{basis}/strom"), A)?));
        }
    }
    let gewaehlt = zahl(w, "querschnitt", MM2)?;
    let iz = gewaehlt.and_then(|q| stufen.iter().find(|s| s.0 == q).map(|s| s.1));
    if let Some(iz) = iz {
        out.wert("belastbarkeit", iz);
    }
    let strombasis = ["leistung", "leiterspannung", "leistungsfaktor"];
    let fallbasis = [
        "leistung",
        "leiterspannung",
        "leistungsfaktor",
        "laenge",
        "spezifischer_widerstand",
        "temperaturbeiwert",
        "betriebstemperatur",
        "reaktanzbelag",
        "spannungsfallgrenze",
    ];
    let mit = |basis: &[&str], mehr: &[&str]| -> Vec<String> {
        let mut out = fehlend(w, basis);
        out.extend(fehlend(w, mehr));
        out
    };
    bewerte(
        &mut out,
        BELASTBARKEIT,
        mit(&strombasis, &["querschnitt", "stufen", "stufe_gewaehlt"]),
        ib.zip(iz).map(|(ib, iz)| hoechstens(ib, iz)),
        || {
            format!(
                "Betriebsstrom {} A, zulässig sind {} A.",
                komma(ib.unwrap_or_default(), 2),
                komma(iz.unwrap_or_default(), 2)
            )
        },
    );
    let ist = gewaehlt.and_then(fall);
    if let Some((volt, prozent)) = ist {
        out.wert("spannungsfall_v", volt)
            .wert("spannungsfall", prozent);
    }
    bewerte(
        &mut out,
        SPANNUNGSFALL,
        mit(&fallbasis, &["querschnitt"]),
        ist.zip(grenze).map(|((_, p), g)| hoechstens(p, g)),
        || {
            format!(
                "{} % bei einer Grenze von {} %.",
                komma(ist.map_or(0., |i| i.1), 2),
                komma(grenze.unwrap_or_default(), 2)
            )
        },
    );

    let offen = mit(&fallbasis, &["stufen"]);
    let mut gefunden = None;
    if offen.is_empty() {
        let mut code = 0.;
        for &(s, iz) in &stufen {
            let (Some(ib), Some((_, prozent)), Some(g)) = (ib, fall(s), grenze) else {
                break;
            };
            out.zwischenwert(&format!("stufe/{s}/spannungsfall"), prozent, "%");
            let (strom_ok, fall_ok) = (hoechstens(ib, iz), hoechstens(prozent, g));
            if strom_ok && fall_ok {
                gefunden = Some((s, code));
                break;
            }
            code = f64::from(u8::from(!strom_ok) + 2 * u8::from(!fall_ok));
        }
        if let Some((s, code)) = gefunden {
            out.wert("vorschlag", s).wert("massgebend", code);
        }
    }
    let ok = offen.is_empty().then_some(gefunden.is_some());
    bewerte(&mut out, VORSCHLAG, offen, ok, || {
        "Keine eingetragene Stufe reicht. Größere Querschnitte mit Belastbarkeit ergänzen.".into()
    });
    if strom.is_some_and(ungleich) {
        out.warnung(
            "Die Außenleiter sind ungleich belastet. Verteilte Lasten im Verlauf der Leitung gesondert prüfen.",
        );
    }
    Ok(out)
}
/// Mehrere belastete Außenleiter mit verschiedenen Strömen.
fn ungleich(i: [f64; 3]) -> bool {
    let groesster = i[0].max(i[1]).max(i[2]);
    let kleinster = i[0].min(i[1]).min(i[2]);
    i.iter().filter(|v| **v > 0.).count() > 1 && groesster - kleinster > 1e-9 * groesster
}
