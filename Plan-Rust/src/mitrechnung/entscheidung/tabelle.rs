//! Vergleichstabelle ohne Oberfläche: je Kennzahl eine Zeile, je Variante eine
//! Spalte. Unvollständige Werte tragen immer ihren Hinweis bei sich.
use super::{
    vergleich::{Fachvergleich, Gesamtstand, Grund, Lage, Urteil, Vergleich, FAECHER},
    zahl, R,
};
use crate::mitrechnung::{Fach, Guete, Stand, Stufe};

#[derive(Clone, Copy)]
pub(crate) struct Spalte<'a> {
    pub name: &'a str,
    /// `None`, solange die Rechnung läuft.
    pub stand: Option<&'a R<Gesamtstand>>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Zelle {
    pub wert: String,
    /// Unterschied zur Bezugsspalte.
    pub differenz: Option<(String, Urteil)>,
    /// Fehlende Angaben oder Grund für einen fehlenden Wert.
    pub hinweis: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub fach: Option<Fach>,
    pub name: String,
    pub zellen: Vec<Zelle>,
}

fn stand<'a>(s: &Spalte<'a>, f: Fach) -> Option<&'a Stand> {
    match s.stand?.as_ref().ok()?.lage(f) {
        Lage::Da(s) | Lage::Offen(s) => Some(s),
        _ => None,
    }
}
fn kurz(offen: &[String]) -> String {
    match offen {
        [] => "Angaben fehlen".into(),
        [a] => format!("Unvollständig: {a}"),
        [a, rest @ ..] => format!("Unvollständig: {a} und {} weitere", rest.len()),
    }
}
fn differenz(f: &Fachvergleich, name: &str, einheit: &str) -> Option<(String, Urteil)> {
    let w = f.werte.iter().find(|w| w.name == name && w.einheit == einheit)?;
    Some((zahl::differenz(w.delta?, einheit), w.urteil(f.fach)))
}
fn zelle(s: &Spalte, bezug: Option<&Fachvergleich>, f: Fach, name: &str, einheit: &str) -> Zelle {
    let ohne = |wert: &str, hinweis: Option<String>| Zelle { wert: wert.into(), differenz: None, hinweis };
    let g = match s.stand {
        None => return ohne("rechnet …", None),
        Some(Err(e)) => return ohne("–", Some(e.clone())),
        Some(Ok(g)) => g,
    };
    let s = match g.lage(f) {
        Lage::Ausstehend => return ohne("rechnet …", None),
        Lage::Veraltet(_) => return ohne("–", Some("Alter Stand".into())),
        Lage::Fehler(e) => return ohne("–", Some(e.to_owned())),
        Lage::Offen(s) => return ohne("offen", Some(kurz(&s.offen))),
        Lage::Da(s) => s,
    };
    let Some(k) = s.werte.iter().find(|k| k.name == name && k.einheit == einheit) else {
        return ohne("–", None);
    };
    let betrag = zahl::betrag(k.wert, einheit);
    let mut hinweis = (!s.offen.is_empty()).then(|| kurz(&s.offen));
    if let Some(b)=bezug.filter(|b|matches!(b.grund,Some(Grund::Preisbasis))){
        hinweis=b.grundtext(["Vorher","Nachher"]);
    } else if hinweis.is_none() && bezug.is_some_and(|b| matches!(b.grund, Some(Grund::Luecke(_)))) {
        hinweis = Some("Kein Vergleich: Im Bezug fehlen Angaben".into());
    }
    Zelle {
        // Eine Teilsumme darf nicht wie ein Gesamtpreis aussehen.
        wert: if f == Fach::Kosten && !s.offen.is_empty() { format!("bisher {betrag}") } else { betrag },
        differenz: bezug.and_then(|b| differenz(b, name, einheit)),
        hinweis,
    }
}

/// `bezug` ist die Spalte, gegen die verglichen wird. Die einfache Darstellung
/// zeigt je Fach nur den Hauptwert.
pub(crate) fn zeilen(spalten: &[Spalte], bezug: usize, fachlich: bool) -> Vec<Zeile> {
    let basis = spalten.get(bezug).and_then(|s| s.stand).and_then(|s| s.as_ref().ok());
    let vergleiche: Vec<Option<Vergleich>> = spalten
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let g = s.stand.and_then(|s| s.as_ref().ok()).filter(|_| i != bezug)?;
            Some(Vergleich::neu(basis?, g))
        })
        .collect();
    let mut out = Vec::new();
    for f in FAECHER {
        let mut namen: Vec<(String, String)> = Vec::new();
        for s in spalten.iter().filter_map(|s| stand(s, f)) {
            for k in &s.werte {
                let n = (k.name.clone(), k.einheit.clone());
                if !namen.contains(&n) {
                    namen.push(n);
                }
            }
        }
        if namen.is_empty() {
            namen.push((super::vergleich::fachname(f).into(), String::new()));
        }
        namen.truncate(if fachlich { usize::MAX } else { 1 });
        for (name, einheit) in namen {
            let zellen = spalten
                .iter()
                .zip(&vergleiche)
                .map(|(s, v)| zelle(s, v.as_ref().map(|v| v.fach(f)), f, &name, &einheit))
                .collect();
            out.push(Zeile { fach: Some(f), name, zellen });
        }
    }
    out.push(hinweise(spalten));
    if fachlich {
        out.push(grundlage(spalten));
    }
    out
}
fn aus(spalten: &[Spalte], name: &str, text: impl Fn(&Gesamtstand) -> String) -> Zeile {
    let zellen = spalten
        .iter()
        .map(|s| Zelle {
            wert: match s.stand {
                Some(Ok(g)) => text(g),
                Some(Err(_)) => "–".into(),
                None => "rechnet …".into(),
            },
            ..Default::default()
        })
        .collect();
    Zeile { fach: None, name: name.into(), zellen }
}
fn hinweise(spalten: &[Spalte]) -> Zeile {
    aus(spalten, "Hinweise", |g| {
        let zahl = |s: Stufe| g.meldungen().filter(|(_, m)| m.stufe == s).count();
        let teile: Vec<String> = [
            (zahl(Stufe::Problem), "Problem", "Probleme"),
            (zahl(Stufe::Warnung), "Warnung", "Warnungen"),
            (zahl(Stufe::Info), "Hinweis", "Hinweise"),
        ]
        .into_iter()
        .filter(|t| t.0 > 0)
        .map(|(n, eins, viele)| format!("{n} {}", if n == 1 { eins } else { viele }))
        .collect();
        if !teile.is_empty() {
            teile.join(", ")
        } else if FAECHER.iter().all(|f| matches!(g.lage(*f), Lage::Da(_))) {
            "keine".into()
        } else {
            // Ohne Ergebnis lässt sich nicht sagen, dass alles in Ordnung ist.
            "noch nicht alles geprüft".into()
        }
    })
}
fn grundlage(spalten: &[Spalte]) -> Zeile {
    aus(spalten, "Grundlage", |g| {
        let zahl = |q: Guete| {
            FAECHER.iter().filter(|f| matches!(g.lage(**f), Lage::Da(s) | Lage::Offen(s) if s.guete == q)).count()
        };
        [(zahl(Guete::Gerechnet), "gerechnet"), (zahl(Guete::Ueberschlag), "überschlagen"), (zahl(Guete::Offen), "offen")]
            .into_iter()
            .filter(|t| t.0 > 0)
            .map(|(n, t)| format!("{n} {t}"))
            .collect::<Vec<_>>()
            .join(", ")
    })
}
