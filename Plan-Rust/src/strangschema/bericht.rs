//! Bericht und Zeichnung für das Ausgabepaket.
use super::ableitung::Zuordnung;
use super::blatt::Blatt;
use super::*;
use crate::ausgabe::Files;
use crate::detail::Book;
use crate::gebaeude::elevation;
use crate::kern::Doc;
use std::fmt::Write as _;

/// Steht unter jeder Darstellung des Schemas.
pub(super) const HINWEIS: &str =
    "Aus dem Leitungsnetz abgeleitet, ohne Maßstab. Keine Bemessung und keine fachliche Freigabe.";

/// Dateien für das Ausgabepaket. Leer, solange nichts eingetragen oder
/// festgehalten ist.
pub(crate) fn dateien(d: &Doc, b: &Book) -> Files {
    if b.strangschema.is_empty() {
        return vec![];
    }
    let s = Schema::neu(d, b);
    if s.netze.is_empty() {
        return vec![];
    }
    let v = Vergleich::neu(b.strangschema.stand.as_ref(), &s.zeilen());
    let kopf = kopfzeile(b);
    let blatt = Blatt::neu(&s);
    vec![
        ("Strangschema.txt".into(), text(&s, &v, &kopf).into_bytes()),
        (
            "Strangschema.svg".into(),
            blatt
                .svg(&kopf, &v.text(), matches!(v, Vergleich::Veraltet(_)))
                .into_bytes(),
        ),
    ]
}
pub(super) fn kopfzeile(b: &Book) -> String {
    format!(
        "Strangschema · {} · Planindex {} · Eingaben r{}",
        b.meta.project, b.meta.revision, b.strangschema.revision
    )
}

pub(super) fn text(s: &Schema, v: &Vergleich, kopf: &str) -> String {
    let mut t = format!("{kopf}\n{}\n", v.text());
    let mut zeile = |z: String| {
        let _ = writeln!(t, "{z}");
    };
    if let Vergleich::Veraltet(liste) = v {
        for l in liste {
            zeile(format!("- {l}"));
        }
    }
    zeile("\nBefunde".into());
    if s.meldungen.is_empty() {
        zeile("Keine.".into());
    }
    for m in &s.meldungen {
        zeile(format!("{}: {}", m.stufe.name(), m.text));
    }
    zeile("\nGeschosse".into());
    for e in s.ebenen.iter().rev() {
        zeile(format!("{} · Fußboden {}", e.name, elevation(e.oben)));
    }
    let zeilen = s.zeilen();
    let eintrag = |k: String| format!("{k} · {}", zeilen.get(&k).map_or("offen", String::as_str));
    for (i, n) in s.netze.iter().enumerate() {
        zeile(format!("\n{}", eintrag(n.name.clone())));
        for (j, x) in s.straenge.iter().enumerate().filter(|x| x.1.netz == i) {
            let art = if x.fest {
                ""
            } else {
                " (vorläufiges Kennzeichen)"
            };
            zeile(format!(
                "{}{art}",
                eintrag(format!("Strang ab Strecke {}", x.anker()))
            ));
            let hier = |z: &Zuordnung| matches!(z, Zuordnung::Strang(k, _) if *k == j);
            for p in s.stellen.iter().filter(|p| hier(&p.zuordnung)) {
                zeile(format!("  {}", eintrag(format!("Entnahmestelle {}", p.id))));
            }
        }
        for p in s.stellen.iter().filter(|p| p.netz == i) {
            if !matches!(p.zuordnung, Zuordnung::Strang(..)) {
                zeile(eintrag(format!("Entnahmestelle {}", p.id)));
            }
        }
        for (id, _) in s.leitungen.iter().filter(|l| l.1.netz == i) {
            zeile(eintrag(format!("Strecke {id}")));
        }
    }
    zeile(format!("\n{HINWEIS}"));
    t
}
