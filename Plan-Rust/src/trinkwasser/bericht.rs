//! Lesbarer Bericht und Tabelle. Beide zeigen dieselben Läufe des
//! Rechenstands und nennen offene Angaben zuerst.
use super::{objekte, Auswertung};
use crate::{ausgabe::Files, detail::Book, kern::Doc};
use std::fmt::Write as _;

pub(super) fn zahl(v: f64, stellen: usize) -> String {
    // Kein „-0,0“ bei gerundeten Kleinstwerten.
    let t = format!("{v:.stellen$}");
    let null = t.chars().all(|c| matches!(c, '-' | '0' | '.'));
    let t = if null {
        t.trim_start_matches('-')
    } else {
        t.as_str()
    };
    t.replace('.', ",")
}
fn feld(t: &str) -> String {
    t.replace(';', ",").replace(['\r', '\n'], " ")
}
pub(super) fn kette(v: &[u32]) -> String {
    v.iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(" > ")
}

pub(super) fn text(a: &Auswertung) -> String {
    let mut t = format!("{}\n", a.netz.name);
    let mut zeile = |s: String| {
        let _ = writeln!(t, "{s}");
    };
    if a.offen.is_empty() {
        zeile("Alle Eingaben belegt.".into());
    } else {
        zeile("Ergebnis ungeklärt. Offen:".into());
        for o in &a.offen {
            zeile(format!("- {o}"));
        }
    }
    if let Some(z) = a.unguenstigste() {
        let p = &a.netz.punkte[&z.punkt];
        zeile(format!(
            "Ungünstigste Entnahmestelle: {} · {} · {}",
            z.punkt, p.name, p.ebene
        ));
        zeile(format!(
            "  Fließdruck {} kPa · Reserve {} kPa · Höhenanteil {} kPa · Druckverlust {} kPa",
            zahl(z.fliessdruck / 1000., 2),
            zahl(z.reserve / 1000., 2),
            zahl(z.hoehendruck / 1000., 2),
            zahl(z.verlust / 1000., 2)
        ));
        zeile(format!(
            "  Weg über Punkte {} · {} m",
            kette(&a.ordnung.wegpunkte(&a.netz, z.punkt)),
            zahl(z.weglaenge, 2)
        ));
        for s in &z.weg {
            let Some(l) = a.lauf(&format!("strecke_{s}")) else {
                continue;
            };
            let v = |n: &str| zahl(l.wert(n).unwrap_or_default() / 1000., 3);
            let q = a
                .lauf(&format!("durchfluss_{s}"))
                .and_then(|l| l.wert("durchfluss"))
                .unwrap_or_default();
            zeile(format!(
                "  Strecke {s} · {} m · {} l/h · Reibung {} · Einzelwiderstände {} · Geräte {} · Summe {} kPa",
                zahl(a.netz.strecken[s].laenge, 2),
                zahl(q * 1000., 1),
                v("reibung"),
                v("einzel"),
                v("geraete"),
                v("verlust")
            ));
        }
    }
    let zeilen = a.zeilen();
    if !zeilen.is_empty() {
        zeile("Vergleich der Entnahmestellen, kleinste Reserve zuerst:".into());
        for z in zeilen {
            zeile(format!(
                "  {} · {} · {} l/h · Weg {} m · Verlust {} kPa · Höhe {} kPa · Reserve {} kPa",
                z.punkt,
                a.netz.punkte[&z.punkt].name,
                zahl(z.durchfluss, 1),
                zahl(z.weglaenge, 2),
                zahl(z.verlust / 1000., 2),
                zahl(z.hoehendruck / 1000., 2),
                zahl(z.reserve / 1000., 2)
            ));
        }
    }
    for h in &a.hinweise {
        zeile(format!("Hinweis: {h}"));
    }
    t
}

/// Jede Eingabe und jeder Wert mit Einheit, Herkunft und Lauf.
pub(super) fn tabelle(liste: &[Auswertung]) -> String {
    let mut t =
        String::from("\u{feff}Strang;Schritt;Art;Name;Wert;Einheit;Herkunft;Stand;Lauf\r\n");
    for a in liste {
        let Some(stand) = &a.stand else {
            continue;
        };
        for (k, e) in &stand.ergebnisse {
            let Some(l) = e.gueltig() else {
                let _ = write!(
                    t,
                    "{};{k};Ergebnis;nicht gerechnet;;;;;\r\n",
                    feld(&a.netz.name)
                );
                continue;
            };
            let id = &l.id[..12];
            for (n, i) in &l.eingaben {
                let _ = write!(
                    t,
                    "{};{k};{:?};{};{};{};{};{};{id}\r\n",
                    feld(&a.netz.name),
                    i.art,
                    feld(n),
                    i.wert.to_string().replace('.', ","),
                    i.einheit,
                    feld(&i.herkunft.objekt),
                    feld(&i.herkunft.stand)
                );
            }
            for (art, werte) in [("Zwischenwert", &l.zwischenwerte), ("Ergebnis", &l.werte)] {
                for (n, (v, u)) in werte {
                    let _ = write!(
                        t,
                        "{};{k};{art};{n};{};{u};{} v{};{};{id}\r\n",
                        feld(&a.netz.name),
                        v.to_string().replace('.', ","),
                        feld(&l.methode.name),
                        l.methode.version,
                        feld(&l.regel.stand)
                    );
                }
            }
        }
    }
    t
}

/// Dateien für das Ausgabepaket. Leer, solange keine Kennwerte eingetragen sind.
pub(crate) fn dateien(d: &Doc, b: &Book) -> Files {
    if b.trinkwasser.is_empty() {
        return vec![];
    }
    let liste = super::auswerten(d, b);
    let mut t = format!(
        "Trinkwasser · {} · Planindex {} · Eingaben r{}\n\n",
        b.meta.project, b.meta.revision, b.trinkwasser.revision
    );
    for a in &liste {
        t.push_str(&text(a));
        t.push('\n');
        t.push_str(&super::warmansicht::bericht(a, b));
        t.push_str(&super::kreisansicht::bericht(a, b));
    }
    let netze = crate::netze::trinkwasser::straenge(d, b);
    for m in objekte::meldungen(b, &netze) {
        let _ = writeln!(t, "Sanitärobjekte: {m}");
    }
    t.push_str(
        "\nVerzweigtes Netz mit fest vorgegebenen Durchflüssen. Keine Bemessung, keine fachliche Freigabe und keine Aussage zur Hygiene.\n",
    );
    vec![
        ("Trinkwasser.txt".into(), t.into_bytes()),
        ("Trinkwasser.csv".into(), tabelle(&liste).into_bytes()),
    ]
}
