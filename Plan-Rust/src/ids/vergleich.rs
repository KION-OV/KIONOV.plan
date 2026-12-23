//! Eine einzelne Anforderung an einem Bauteil.
use super::{
    anforderung::{Anzahl, Forderung, Regel},
    kurz,
    modell::{Angabe, Eigenschaft, Feld, Inhalt, Modell, Objekt, Roh},
    pruefung::{Befund, Stand},
    wert::{ganzzahlig, gleich, numerisch, zahl, Ist, Vorgabe},
};

mod bezuege;

/// Attribute der geprüften Klassen, die im Schema IfcLengthMeasure sind. Andere
/// Zahlen in Attributen tragen ihren Datentyp nicht in der Datei.
const LAENGEN: [&str; 6] = [
    "OverallHeight",
    "OverallWidth",
    "Elevation",
    "RefElevation",
    "ElevationOfRefHeight",
    "ElevationOfTerrain",
];

pub(super) fn regel(modell: &Modell, o: &Objekt, r: &Regel) -> Befund {
    forderung(modell, o, &r.forderung, r.anzahl)
}
pub(super) fn forderung(modell: &Modell, o: &Objekt, f: &Forderung, anzahl: Anzahl) -> Befund {
    match f {
        Forderung::Klasse { name, typ } => klasse(modell, o, name, typ.as_ref()),
        Forderung::Eigenschaft {
            satz,
            name,
            datentyp,
            wert,
        } => eigenschaft(
            modell,
            o,
            (satz, name),
            datentyp.as_deref(),
            wert.as_ref(),
            anzahl,
        ),
        Forderung::Attribut { name, wert } => attribut(modell, o, name, wert.as_ref(), anzahl),
        Forderung::Einordnung { system, wert } => {
            bezuege::einordnung(modell, o, system, wert.as_ref(), anzahl)
        }
        Forderung::Material { wert } => bezuege::material(modell, o, wert.as_ref(), anzahl),
        Forderung::TeilVon {
            klasse: name,
            typ,
            weg,
        } => bezuege::teil_von(modell, o, (name, typ.as_ref()), *weg, anzahl),
        Forderung::NichtUnterstuetzt { grund, .. } => (Stand::NichtUnterstuetzt, grund.clone()),
    }
}

fn klasse(modell: &Modell, o: &Objekt, name: &Vorgabe, typ: Option<&Vorgabe>) -> Befund {
    if !name.trifft(&o.klasse) {
        let text = format!("Klasse {} statt {}.", o.klasse, name.anzeige());
        return (Stand::Verletzt, text);
    }
    let Some(typ) = typ else {
        return (Stand::Erfuellt, format!("Klasse {}.", o.klasse));
    };
    let arten = modell.vordefiniert(o);
    let Some(letzte) = arten.last() else {
        return (Stand::Fehlt, "Der vordefinierte Typ fehlt.".into());
    };
    if arten.iter().any(|a| typ.trifft(a)) {
        (Stand::Erfuellt, format!("Typ {}.", kurz(letzte)))
    } else {
        let text = format!("Typ {} statt {}.", kurz(letzte), typ.anzeige());
        (Stand::Verletzt, text)
    }
}

/// Zahl für Meldungen, höchstens sechs Nachkommastellen, deutsches Komma.
fn zahltext(v: f64) -> String {
    if v != 0. && v.abs() < 1e-3 || v.abs() >= 1e12 {
        return format!("{v:.4e}").replace('.', ",");
    }
    let s = format!("{v:.6}");
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
/// Istwert in SI mit lesbarer Fassung. `Err` heißt: Der Wert ist mehrdeutig.
fn istwert<'a>(modell: &Modell, a: &'a Angabe) -> Result<(Ist<'a>, String), String> {
    let ohne_einheit = || match a.einheit {
        None => Ok(()),
        Some(_) => Err(format!(
            "Zum Datentyp {} gehört keine Einheit.",
            kurz(&a.typ)
        )),
    };
    let mass = |v: f64| {
        let (v, einheit) = modell.einheiten.si(&a.typ, v, a.einheit)?;
        let text = format!("{} {einheit}", zahltext(v));
        Ok::<_, String>((Ist::Zahl(v), text.trim_end().to_owned()))
    };
    let widerspruch = || {
        Err(format!(
            "Wert und Datentyp {} passen in der IFC-Datei nicht zusammen.",
            kurz(&a.typ)
        ))
    };
    match &a.wert {
        Roh::Text(s) if !numerisch(&a.typ) && !ganzzahlig(&a.typ) => {
            Ok((Ist::Text(s), format!("„{}“", kurz(s))))
        }
        Roh::Wahr(b) if matches!(a.typ.as_str(), "" | "IFCBOOLEAN" | "IFCLOGICAL") => {
            let ist = if a.typ == "IFCLOGICAL" {
                Ist::Logisch(*b)
            } else {
                Ist::Wahr(*b)
            };
            Ok((ist, if *b { "wahr" } else { "falsch" }.into()))
        }
        Roh::Ganz(n) if a.typ.is_empty() || ganzzahlig(&a.typ) => {
            ohne_einheit()?;
            Ok((Ist::Ganz(*n), n.to_string()))
        }
        Roh::Ganz(n) if numerisch(&a.typ) => mass(*n as f64),
        Roh::Zahl(v) if numerisch(&a.typ) || ganzzahlig(&a.typ) => mass(*v),
        Roh::Zahl(_) if a.typ.is_empty() => {
            Err("Zu dieser Zahl nennt die IFC-Datei keinen Datentyp. Die Einheit ist offen.".into())
        }
        _ => widerspruch(),
    }
}
fn leer(a: &Angabe) -> bool {
    matches!(&a.wert, Roh::Text(s) if s.is_empty())
}
fn einzelwert(modell: &Modell, a: &Angabe, soll: &Vorgabe) -> Befund {
    let (ist, text) = match istwert(modell, a) {
        Ok(x) => x,
        Err(grund) => return (Stand::Ungeklaert, grund),
    };
    match soll.passt(&ist) {
        Ok(true) => (Stand::Erfuellt, format!("Ist {text}.")),
        Ok(false) => (
            Stand::Verletzt,
            format!("Ist {text}, gefordert {}.", soll.anzeige()),
        ),
        Err(grund) => (Stand::NichtUnterstuetzt, grund),
    }
}

fn eigenschaft(
    modell: &Modell,
    o: &Objekt,
    (satz, name): (&Vorgabe, &Vorgabe),
    datentyp: Option<&str>,
    wert: Option<&Vorgabe>,
    anzahl: Anzahl,
) -> Befund {
    let funde = modell.saetze(o, satz);
    let optional = anzahl == Anzahl::Optional;
    let mut befunde = Vec::<Befund>::new();
    for f in &funde {
        let ort = kurz(f.satz);
        let mut gefunden = false;
        for e in f.eigenschaften.iter().filter(|e| name.trifft(&e.name)) {
            gefunden = true;
            let (stand, text) = if anzahl == Anzahl::Verboten {
                (Stand::Verletzt, "Die Eigenschaft ist verboten.".into())
            } else {
                angaben(modell, e, datentyp, wert, optional)
            };
            befunde.push((stand, format!("{ort}.{}: {text}", kurz(&e.name))));
        }
        if !gefunden && !f.lesbar {
            let text = format!("Der Eigenschaftssatz {ort} ist nicht vollständig lesbar.");
            befunde.push((Stand::Ungeklaert, text));
        } else if !gefunden && anzahl == Anzahl::Pflicht {
            let text = format!("Im Eigenschaftssatz {ort} fehlt {}.", name.anzeige());
            befunde.push((Stand::Fehlt, text));
        }
    }
    // Jeder zutreffende Satz muss die Anforderung erfüllen. Das schwerste
    // Ergebnis steht deshalb für das Bauteil.
    let schwer = [
        Stand::Verletzt,
        Stand::Fehlt,
        Stand::Ungeklaert,
        Stand::NichtUnterstuetzt,
        Stand::Erfuellt,
    ];
    schwer
        .iter()
        .find_map(|s| befunde.iter().find(|(b, _)| b == s))
        .cloned()
        .unwrap_or_else(|| match anzahl {
            Anzahl::Pflicht => {
                let text = format!("Der Eigenschaftssatz {} fehlt.", satz.anzeige());
                (Stand::Fehlt, text)
            }
            Anzahl::Optional => (
                Stand::Erfuellt,
                "Nicht angegeben. Die Angabe ist optional.".into(),
            ),
            Anzahl::Verboten => (Stand::Erfuellt, "Wie gefordert nicht vorhanden.".into()),
        })
}
fn angaben(
    modell: &Modell,
    e: &Eigenschaft,
    datentyp: Option<&str>,
    wert: Option<&Vorgabe>,
    optional: bool,
) -> Befund {
    let falscher_typ = |a: &Angabe| {
        let soll = datentyp.unwrap_or_default();
        let text = format!("Datentyp {} statt {}.", kurz(&a.typ), kurz(soll));
        (Stand::Verletzt, text)
    };
    let passt = |a: &Angabe| datentyp.is_none_or(|t| t == a.typ);
    // Ein leerer Text ist eine Angabe ohne Inhalt. Bei optionalen Angaben ist
    // er nach IDS ein Verstoß, weil die Eigenschaft ja angelegt ist.
    let ohne_inhalt = || -> Befund {
        let stand = if optional {
            Stand::Verletzt
        } else {
            Stand::Fehlt
        };
        (stand, "Der Text ist leer.".into())
    };
    match &e.inhalt {
        Inhalt::Leer if optional => (
            Stand::Erfuellt,
            "Ohne Wert. Die Angabe ist optional.".into(),
        ),
        Inhalt::Leer => (Stand::Fehlt, "Der Wert fehlt.".into()),
        Inhalt::NichtLesbar(grund) => (Stand::Ungeklaert, (*grund).into()),
        Inhalt::Einzeln(a) if leer(a) => ohne_inhalt(),
        Inhalt::Einzeln(a) if !passt(a) => falscher_typ(a),
        Inhalt::Einzeln(a) => match wert {
            Some(soll) => einzelwert(modell, a, soll),
            None => match istwert(modell, a) {
                Ok((_, text)) => (Stand::Erfuellt, format!("Ist {text}.")),
                // Gefordert ist nur, dass ein Wert da ist. Die offene Einheit
                // spielt dafür keine Rolle.
                Err(_) => (Stand::Erfuellt, "Der Wert ist angegeben.".into()),
            },
        },
        Inhalt::Mehrere(werte) if werte.iter().all(leer) => ohne_inhalt(),
        Inhalt::Mehrere(werte) => {
            let mut passende = werte.iter().filter(|a| passt(a)).peekable();
            if passende.peek().is_none() {
                return falscher_typ(&werte[0]);
            }
            let Some(soll) = wert else {
                let text = format!("{} Werte sind angegeben.", werte.len());
                return (Stand::Erfuellt, text);
            };
            let befunde = passende
                .map(|a| einzelwert(modell, a, soll))
                .collect::<Vec<_>>();
            // Ein Grenzwert muss für alle Werte gelten. Bei einem Einzelwert
            // genügt ein Treffer in der Liste.
            let reihe = if soll.grenzen().is_some() {
                [
                    Stand::Verletzt,
                    Stand::Ungeklaert,
                    Stand::NichtUnterstuetzt,
                    Stand::Erfuellt,
                ]
            } else {
                [
                    Stand::Erfuellt,
                    Stand::Ungeklaert,
                    Stand::NichtUnterstuetzt,
                    Stand::Verletzt,
                ]
            };
            erster(&befunde, &reihe)
        }
        Inhalt::Grenzen { unten, oben } => {
            if let Some(a) = [unten, oben].into_iter().flatten().find(|a| !passt(a)) {
                return falscher_typ(a);
            }
            match wert {
                Some(soll) => bereich(modell, unten.as_ref(), oben.as_ref(), soll),
                None => (Stand::Erfuellt, "Ein Wertebereich ist angegeben.".into()),
            }
        }
    }
}
fn erster(befunde: &[Befund], reihe: &[Stand]) -> Befund {
    reihe
        .iter()
        .find_map(|s| befunde.iter().find(|(b, _)| b == s))
        .cloned()
        .unwrap_or_else(|| (Stand::Fehlt, "Der Wert fehlt.".into()))
}
/// Angegebener Bereich aus IfcPropertyBoundedValue gegen einen Sollwert.
fn bereich(
    modell: &Modell,
    unten: Option<&Angabe>,
    oben: Option<&Angabe>,
    soll: &Vorgabe,
) -> Befund {
    let lesen = |a: Option<&Angabe>| -> Result<Option<(f64, String)>, String> {
        let Some(a) = a else { return Ok(None) };
        match istwert(modell, a)? {
            (Ist::Zahl(v), text) => Ok(Some((v, text))),
            (Ist::Ganz(n), text) => Ok(Some((n as f64, text))),
            _ => Err("Der angegebene Bereich enthält keine Zahlen.".into()),
        }
    };
    let (lo, hi) = match (lesen(unten), lesen(oben)) {
        (Ok(lo), Ok(hi)) => (lo, hi),
        (Err(grund), _) | (_, Err(grund)) => return (Stand::Ungeklaert, grund),
    };
    let ende = |e: &Option<(f64, String)>| {
        e.as_ref()
            .map_or_else(|| "offen".to_string(), |(_, text)| text.clone())
    };
    let ist = format!("Ist {} bis {}", ende(&lo), ende(&hi));
    let ergebnis = if let Some((min, max)) = soll.grenzen() {
        // Ein offenes Ende reicht über die geforderte Grenze hinaus.
        let offen = min.is_some() && lo.is_none() || max.is_some() && hi.is_none();
        let mut ok = !offen;
        for (v, _) in [&lo, &hi].into_iter().flatten() {
            match soll.passt(&Ist::Zahl(*v)) {
                Ok(b) => ok &= b,
                Err(grund) => return (Stand::NichtUnterstuetzt, grund),
            }
        }
        ok
    } else if let Some(werte) = soll.einzelwerte() {
        let mut einer = false;
        for w in werte {
            let w = match zahl(w) {
                Ok(w) => w,
                Err(grund) => return (Stand::NichtUnterstuetzt, grund),
            };
            einer |= lo.as_ref().is_none_or(|(v, _)| *v <= w || gleich(*v, w))
                && hi.as_ref().is_none_or(|(v, _)| *v >= w || gleich(*v, w));
        }
        einer
    } else {
        let text = "Diese Bedingung lässt sich nicht auf einen Wertebereich anwenden.";
        return (Stand::NichtUnterstuetzt, text.into());
    };
    if ergebnis {
        (Stand::Erfuellt, format!("{ist}."))
    } else {
        (
            Stand::Verletzt,
            format!("{ist}, gefordert {}.", soll.anzeige()),
        )
    }
}

fn attribut(
    modell: &Modell,
    o: &Objekt,
    name: &Vorgabe,
    wert: Option<&Vorgabe>,
    anzahl: Anzahl,
) -> Befund {
    let mut bekannt = false;
    let mut befunde = Vec::new();
    for (n, f) in o.felder().filter(|(n, _)| name.trifft(n)) {
        bekannt = true;
        // Verboten ist auch ein leerer Text, nur kein fehlender Wert.
        let (stand, text) = match (anzahl, wert, f) {
            (Anzahl::Verboten | Anzahl::Optional, _, Feld::Leer) => continue,
            (Anzahl::Verboten, None, _) => {
                (Stand::Verletzt, "Das Attribut ist verboten.".to_string())
            }
            (Anzahl::Optional, _, Feld::Wert(a)) if leer(a) => {
                (Stand::Verletzt, "Der Text ist leer.".into())
            }
            _ => feldwert(modell, n, f, wert),
        };
        let stand = match (anzahl, stand) {
            (Anzahl::Verboten, Stand::Erfuellt) => Stand::Verletzt,
            (Anzahl::Verboten, Stand::Verletzt | Stand::Fehlt) if wert.is_some() => Stand::Erfuellt,
            (_, s) => s,
        };
        befunde.push((stand, format!("{n}: {text}")));
    }
    if !bekannt {
        let text = format!(
            "Die Klasse {} hat im Schema {} kein Attribut {}.",
            o.klasse,
            kurz(&modell.schema),
            name.anzeige()
        );
        return (Stand::NichtUnterstuetzt, text);
    }
    if befunde.is_empty() {
        let text = match anzahl {
            Anzahl::Optional => "Nicht angegeben. Die Angabe ist optional.",
            _ => "Wie gefordert nicht vorhanden.",
        };
        return (Stand::Erfuellt, text.into());
    }
    // Trifft eine Namensvorgabe mehrere Attribute, genügt eines davon.
    // Verboten bleibt dagegen jedes.
    let reihe = if anzahl == Anzahl::Verboten {
        [
            Stand::Verletzt,
            Stand::Ungeklaert,
            Stand::NichtUnterstuetzt,
            Stand::Erfuellt,
            Stand::Fehlt,
        ]
    } else {
        [
            Stand::Erfuellt,
            Stand::Ungeklaert,
            Stand::NichtUnterstuetzt,
            Stand::Verletzt,
            Stand::Fehlt,
        ]
    };
    erster(&befunde, &reihe)
}
fn feldwert(modell: &Modell, name: &str, f: &Feld, wert: Option<&Vorgabe>) -> Befund {
    match (f, wert) {
        (Feld::Leer | Feld::Liste { leer: true }, _) => (Stand::Fehlt, "Der Wert fehlt.".into()),
        (Feld::Abgeleitet | Feld::NichtLesbar, _) => (
            Stand::Ungeklaert,
            "Der Wert in der IFC-Datei ist nicht eindeutig lesbar.".into(),
        ),
        (Feld::Verweis | Feld::Liste { .. }, None) => (Stand::Erfuellt, "Ist angegeben.".into()),
        (Feld::Verweis | Feld::Liste { .. }, Some(_)) => (
            Stand::NichtUnterstuetzt,
            "Das Attribut enthält einen Verweis oder eine Liste. Sollwerte werden dafür nicht geprüft."
                .into(),
        ),
        (Feld::Wert(a), _) if leer(a) => (Stand::Fehlt, "Der Text ist leer.".into()),
        (Feld::Wert(_), None) => (Stand::Erfuellt, "Ist angegeben.".into()),
        (Feld::Wert(a), Some(soll)) => {
            let zahl = matches!(a.wert, Roh::Zahl(_) | Roh::Ganz(_));
            if zahl && a.typ.is_empty() && LAENGEN.contains(&name) {
                let a = Angabe {
                    typ: "IFCLENGTHMEASURE".into(),
                    ..a.clone()
                };
                return einzelwert(modell, &a, soll);
            }
            einzelwert(modell, a, soll)
        }
    }
}
