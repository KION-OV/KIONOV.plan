//! ELT-07 · Größter und kleinster Kurzschlussstrom am Anfang und am Ende der
//! Leitung, dazu die thermische Beanspruchung.
//!
//! Größter Strom    I = c_max · U₀ / |Z_Netz + f · Z_Leitung(20 °C)|
//! Kleinster Strom  I = c_min · U₀ / |Z_Schleife + Z_Außenleiter(ϑ) + Z_PE(ϑ)|
//! Erwärmung        I² · t ≤ k² · S²
//!
//! f ist 1 beim dreipoligen Fehler im Drehstromkreis und 2 beim Fehler
//! zwischen Außen- und Neutralleiter. Netz- und Schleifenimpedanz gelten am
//! Verteiler des Stromkreises. Beide sind Eingaben mit Quelle und werden nicht
//! von einem vorgelagerten Verteiler übernommen, weil die Zuleitung fehlt.
use super::kennwert::{Kennwert, KURZSCHLUSS};
use super::nachweis::*;
use super::spannungsfall::{laenge, querschnitt};
use super::*;
use crate::rechnung::{Art, Ausgabe, Eingabe, Rechenmodell, Rechenstand, Verfahren, Werte};

const REGEL: (&str, &str) = (
    "KIONOV.plan Vorbemessung mit Ersatzspannungsquelle und adiabater Erwärmung",
    "Kurzschluss 1",
);
const METHODE: (&str, u32) = ("Kurzschlussströme der Leitung", 1);
pub(super) const VERFAHREN: &[Verfahren] = &[Verfahren {
    name: METHODE.0,
    version: METHODE.1,
    rechne: kurzschluss,
}];
/// Unterhalb dieser Dauer in s zählt die Durchlassenergie des Schutzorgans,
/// weil Gleichanteil und Strombegrenzung überwiegen (HD 60364-4-43, 434.5.2).
const KURZE_DAUER: f64 = 0.1;

const MOHM: &str = "mΩ";
const A2S: &str = "A²s";
const STROEME: (&str, &str) = ("pruef_stroeme", "Kurzschlussströme");
const THERMISCH: (&str, &str) = ("pruef_thermisch", "Thermische Beanspruchung");

pub(super) const GROESSEN: &[Groesse] = &[
    groesse("ikmax_anfang", "Größter Strom am Leitungsanfang", A),
    groesse("ikmax_ende", "Größter Strom am Leitungsende", A),
    groesse("ikmin_anfang", "Kleinster Strom am Leitungsanfang", A),
    groesse("ikmin_ende", "Kleinster Strom am Leitungsende", A),
    groesse("energie", "Stromwärme am Leitungsanfang", A2S),
    groesse("zulaessig", "Zulässige Stromwärme", A2S),
    groesse("mindestquerschnitt", "Thermischer Mindestquerschnitt", MM2),
    groesse("dauer_ende", "Zulässige Dauer am Leitungsende", "s"),
    groesse(STROEME.0, STROEME.1, "1"),
    groesse(THERMISCH.0, THERMISCH.1, "1"),
];

pub(super) fn schritt(nr: u16) -> String {
    format!("kurzschluss_{nr:03}")
}
pub(super) fn lies(s: &Rechenstand, nr: u16) -> Option<Nachweis<'_>> {
    Nachweis::lies(s, &schritt(nr), GROESSEN)
}

fn modell(e: &Elektro, m: &Modellstand, wege: &Rechenstand) -> R<Rechenmodell> {
    e.pruefe()?;
    let mut r = rechenmodell(e, m);
    for (&nr, k) in &e.kreise {
        let mut s = Sammler::neu(&mut r, format!("kurzschluss/{nr:03}"));
        match k.phase {
            None => s.fehlt("leiter", "Phase des Stromkreises"),
            Some(p) => s.setze(
                "leiter",
                Eingabe::neu(
                    Art::Randbedingung,
                    if p == Phase::Drehstrom { 1. } else { 2. },
                    "1",
                    "Leiterlängen im Fehlerkreis des größten Stroms",
                    p.titel(),
                ),
            ),
        }
        laenge(&mut s, nr, wege);
        querschnitt(&mut s, nr, k);
        for &kw in LEITER.iter().chain(KURZSCHLUSS) {
            s.kennwert(kw, e.kennwert_am_kreis(nr, kw));
        }
        s.schritt(&schritt(nr), METHODE, REGEL, kurzschluss, GROESSEN);
    }
    Ok(r)
}
/// Kennwerte aus ELT-06, die hier weitergelten.
const LEITER: &[Kennwert] = &[
    Kennwert::Leiterspannung,
    Kennwert::SpezifischerWiderstand,
    Kennwert::Temperaturbeiwert,
    Kennwert::Reaktanzbelag,
];

/// Eingaben übernehmen und nur die betroffenen Schritte neu rechnen.
pub(super) fn aktualisiere(
    s: &mut Rechenstand,
    e: &Elektro,
    m: &Modellstand,
    wege: &Rechenstand,
) -> R<Vec<String>> {
    s.uebernehme(modell(e, m, wege)?)?;
    s.rechne(VERFAHREN)
}

/// Strom in A aus der Leiterspannung in V und der Impedanz in mΩ. Ohne
/// Impedanz gibt es keinen Wert.
pub(super) fn strom(c: f64, leiterspannung: f64, r: f64, x: f64) -> Option<f64> {
    let z = r.hypot(x);
    (z > 0.).then(|| 1000. * c * leiterspannung / 3_f64.sqrt() / z)
}

fn kurzschluss(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    let kw = |k: Kennwert| {
        let m = k.merkmal();
        zahl(w, m.name, m.einheit)
    };
    let u = kw(Kennwert::Leiterspannung)?;
    let c_max = kw(Kennwert::SpannungsfaktorMax)?;
    let c_min = kw(Kennwert::SpannungsfaktorMin)?;
    let netz = kw(Kennwert::NetzwiderstandMin)?.zip(kw(Kennwert::NetzreaktanzMin)?);
    let schleife = kw(Kennwert::SchleifenwiderstandMax)?.zip(kw(Kennwert::SchleifenreaktanzMax)?);
    let flaeche = zahl(w, "querschnitt", MM2)?;
    let laenge = zahl(w, "laenge", "m")?;
    let rho = kw(Kennwert::SpezifischerWiderstand)?;

    // Leitung in mΩ. Kalt ein Leiter, warm Außen- und Schutzleiter zusammen.
    let reaktanz = kw(Kennwert::Reaktanzbelag)?.zip(laenge).map(|(x, l)| x * l);
    let kalt = match (rho, laenge, flaeche) {
        (Some(rho), Some(l), Some(s)) => Some(1000. * rho * l / s),
        _ => None,
    };
    let warm = match (
        kalt,
        flaeche,
        kw(Kennwert::Schutzleiter)?,
        kw(Kennwert::Temperaturbeiwert)?,
        kw(Kennwert::Kurzschlusstemperatur)?,
    ) {
        (Some(kalt), Some(s), Some(pe), Some(alpha), Some(theta)) => {
            let faktor = 1. + alpha * (theta - 20.);
            if faktor <= 0. {
                return Err("Der warme Leiterwiderstand ist nicht positiv.".into());
            }
            Some(kalt * faktor * (1. + s / pe))
        }
        _ => None,
    };
    for (name, v) in [
        ("leiterwiderstand_kalt", kalt),
        ("leiterreaktanz", reaktanz),
        ("widerstand_aussenleiter_und_schutzleiter_warm", warm),
    ] {
        if let Some(v) = v {
            out.zwischenwert(name, v, MOHM);
        }
    }

    // Stromwerte. Mit `leitung` am Ende, ohne am Anfang.
    let groesster = |leitung: (f64, f64)| -> Option<f64> {
        let (r, x) = netz?;
        strom(c_max?, u?, r + leitung.0, x + leitung.1)
    };
    let kleinster = |leitung: (f64, f64)| -> Option<f64> {
        let (r, x) = schleife?;
        strom(c_min?, u?, r + leitung.0, x + leitung.1)
    };
    let leiter = zahl(w, "leiter", "1")?;
    let max_anfang = groesster((0., 0.));
    let max_ende = match (leiter, kalt, reaktanz) {
        (Some(f), Some(r), Some(x)) => groesster((f * r, f * x)),
        _ => None,
    };
    let min_anfang = kleinster((0., 0.));
    let min_ende = match (warm, reaktanz) {
        (Some(r), Some(x)) => kleinster((r, 2. * x)),
        _ => None,
    };
    for (name, v) in [
        ("ikmax_anfang", max_anfang),
        ("ikmax_ende", max_ende),
        ("ikmin_anfang", min_anfang),
        ("ikmin_ende", min_ende),
    ] {
        if let Some(v) = v {
            out.wert(name, v);
        }
    }
    let mut fehlt = fehlend(
        w,
        &[
            "leiterspannung",
            "spannungsfaktor_max",
            "spannungsfaktor_min",
            "netzwiderstand_min",
            "netzreaktanz_min",
            "schleifenwiderstand_max",
            "schleifenreaktanz_max",
            "leiter",
            "laenge",
            "querschnitt",
            "schutzleiter",
            "spezifischer_widerstand",
            "temperaturbeiwert",
            "kurzschlusstemperatur",
            "reaktanzbelag",
        ],
    );
    let null = |z: Option<(f64, f64)>| z.is_some_and(|(r, x)| r == 0. && x == 0.);
    if null(netz) || null(schleife) {
        fehlt.push("Impedanz am Verteiler größer als null".into());
    }
    let paare = [max_anfang.zip(min_anfang), max_ende.zip(min_ende)];
    let stimmig = paare
        .iter()
        .flatten()
        .all(|(groesster, kleinster)| hoechstens(*kleinster, *groesster));
    let ok = if stimmig {
        paare.iter().all(Option::is_some).then_some(true)
    } else {
        Some(false)
    };
    bewerte(&mut out, STROEME, fehlt, ok, || {
        "Der kleinste Strom ist größer als der größte. Impedanzen und Spannungsfaktoren prüfen."
            .into()
    });

    // Erwärmung am Leitungsanfang, dort fließt der größte Strom.
    let mut fehlt = fehlend(w, &["querschnitt", "materialbeiwert"]);
    let dauer = kw(Kennwert::Kurzschlussdauer)?;
    let energie = match (kw(Kennwert::Durchlassenergie)?, dauer) {
        (Some(e), _) => Some(e),
        (None, Some(t)) if t >= KURZE_DAUER => {
            fehlt.extend(fehlend(
                w,
                &[
                    "leiterspannung",
                    "spannungsfaktor_max",
                    "netzwiderstand_min",
                    "netzreaktanz_min",
                ],
            ));
            max_anfang.map(|i| i * i * t)
        }
        (None, Some(_)) => {
            fehlt.push("Durchlassenergie bei einer Dauer unter 0,1 s".into());
            None
        }
        (None, None) => {
            fehlt.push("Kurzschlussdauer oder Durchlassenergie".into());
            None
        }
    };
    let k = kw(Kennwert::Materialbeiwert)?;
    let zulaessig = k.zip(flaeche).map(|(k, s)| (k * s).powi(2));
    if let Some(e) = energie {
        out.wert("energie", e);
        if let Some(k) = k {
            out.wert("mindestquerschnitt", e.sqrt() / k);
        }
    }
    if let Some(z) = zulaessig {
        out.wert("zulaessig", z);
        if let Some(i) = min_ende {
            out.wert("dauer_ende", z / (i * i));
        }
    }
    bewerte(
        &mut out,
        THERMISCH,
        fehlt,
        energie.zip(zulaessig).map(|(e, z)| hoechstens(e, z)),
        || {
            format!(
                "Stromwärme {} A²s, zulässig sind {} A²s.",
                komma(energie.unwrap_or_default(), 0),
                komma(zulaessig.unwrap_or_default(), 0)
            )
        },
    );
    Ok(out)
}
