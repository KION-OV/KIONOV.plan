//! Texte zur Grundstücksentwässerung: Schrittnamen und Bericht für das
//! Ausgabepaket.
use super::*;
use crate::trinkwasser::nachweis;

/// Lesbarer Name eines Rechenschritts. `None` für Schritte des Dachs, sie
/// stehen auf der Seite „Dachflächen“.
pub(in crate::regenwasser) fn titel(w: &Wege, key: &str) -> Option<String> {
    let (art, rest) = key.split_once('/')?;
    let (name, was) = match art {
        "quelle" | "menge" => {
            let q = w.quellen.iter().find(|q| q.key == rest)?;
            (q.name.clone(), if art == "quelle" { "Fläche" } else { "Menge" })
        }
        "strecke" | "fluss" => {
            let was = if art == "strecke" { "Fläche" } else { "Menge" };
            (streckenname(rest), was)
        }
        "ziel" | "zielmenge" => {
            let g = w.gruppen.iter().find(|g| g.key == rest)?;
            (g.titel(), if art == "ziel" { "Fläche" } else { "Menge" })
        }
        _ => return None,
    };
    Some(format!("{name} · {was}"))
}
/// „AL-03-2“ wird zu „AL-03, Strecke 2“.
pub(in crate::regenwasser) fn streckenname(key: &str) -> String {
    match key.rsplit_once('-') {
        Some((l, n)) => format!("{l}, Strecke {n}"),
        None => key.to_owned(),
    }
}

pub(in crate::regenwasser) fn werte(z: &Zahlen) -> String {
    let t = |v: Option<f64>, n: usize, e: &str| v.map_or(format!("{e} ungeklärt"), |v| format!("{} {e}", zahl(v, n)));
    [t(z.flaeche.or(z.wirksam), 2, "m²"), t(z.abfluss, 2, "l/s"), t(z.volumen, 3, "m³")].join(" · ")
}
/// Weg einer Quelle in Worten.
pub(in crate::regenwasser) fn wegtext(w: &Wege, q: &Quelle) -> String {
    let mut teile: Vec<String> = Vec::new();
    for &i in &q.weg {
        let k = Teil::Leitung(w.strecken[i].leitung).kennung();
        if teile.last() != Some(&k) {
            teile.push(k);
        }
        if let Knoten::Schacht(s) = &w.strecken[i].nach {
            teile.push(Teil::Schacht(*s).kennung());
        }
    }
    teile.push(match &q.schluss {
        Schluss::Ziel { ziel, .. } => ziel.titel(),
        Schluss::Ende(_) => "endet ohne Ziel".into(),
        Schluss::Offen => "ohne Weg".into(),
        Schluss::Zweig(k) => format!("Verzweigung an {k} offen"),
        Schluss::Kreis(_) => "läuft im Kreis".into(),
        Schluss::Gegenlauf => "Leitung läuft auf die Quelle zu".into(),
    });
    teile.join(" → ")
}
/// Senke mit Füllung und Überlauf in Worten.
pub(in crate::regenwasser) fn senkentext(s: &gelaende::Senkenweg) -> Vec<String> {
    let m = |v: Option<f64>| v.map_or("offen".to_string(), |v| format!("{} m", zahl(v, 2)));
    let mut out = vec![format!(
        "Tiefpunkt {} m · Spiegel {} · Tiefe {} · fasst {} m³ auf {} m² · Einzugsgebiet {} m²",
        zahl(s.ort[2], 2),
        m(s.spiegel),
        m(s.tiefe),
        zahl(s.volumen, 3),
        zahl(s.flaeche, 2),
        zahl(s.einzug, 2)
    )];
    if let Some(u) = &s.ueber {
        let wort = if u.kontrolliert() { "kontrolliert" } else { "nicht gefasst" };
        out.push(format!(
            "Überlauf bei ({} | {}) auf {} m, läuft {} · {wort}",
            zahl(u.stelle[0], 2),
            zahl(u.stelle[1], 2),
            zahl(u.stelle[2], 2),
            u.wohin
        ));
    }
    out.push(match s.menge {
        Some(m) => format!(
            "Zulauf {} m³ · bleibt {} m³ · Überlauf {} m³",
            zahl(m.zulauf, 3),
            zahl(m.bleibt, 3),
            zahl(m.ueber, 3)
        ),
        None => "Füllung ungeklärt. Regenspende oder Abflussbeiwerte fehlen.".into(),
    });
    out
}

/// Teil von „Regenwasser.txt“. Leer, solange es nichts zu verfolgen gibt.
pub(in crate::regenwasser) fn bericht(d: &Doc, b: &Book) -> String {
    if !gefragt(b) {
        return String::new();
    }
    let mut t = String::from("Grundstücksentwässerung\n");
    if let Some(r) = &b.regenwasser.regen {
        t += &format!(
            "Regenspende {} l/(s·ha) über {} min · {} · {}\n",
            zahl(r.spende, 1),
            zahl(r.dauer, 0),
            r.beleg.quelle,
            r.beleg.stand
        );
    }
    let x = match auswerten(d, b) {
        Ok(x) => x,
        Err(e) => return t + &format!("Noch kein Ergebnis. {e}\n\n"),
    };
    let w = &x.wege;
    if let Some(o) = &x.gelaende {
        for s in &o.senken {
            t += &format!("Senke {}\n", s.nummer);
            for z in senkentext(s) {
                t += &format!("  {z}\n");
            }
        }
    }
    for q in &w.quellen {
        t += &format!("{} · {}\n  {}\n", q.name, werte(&x.quelle(q)), wegtext(w, q));
    }
    for s in w.strecken.iter().filter(|s| !s.quellen.is_empty()) {
        let namen: Vec<&str> = s.quellen.iter().map(|&i| w.quellen[i].name.as_str()).collect();
        t += &format!(
            "{} · {}\n  aus {}\n",
            streckenname(&s.key),
            werte(&x.strecke(s)),
            namen.join(", ")
        );
    }
    for g in &w.gruppen {
        t += &format!("Ziel {} · {}\n", g.titel(), werte(&x.ziel(g)));
    }
    let v = &b.regenwasser.verbund;
    for (key, z) in &v.ziele {
        t += &format!("Angabe {key} · {} · {} · {}\n", z.ziel.titel(), z.beleg.quelle, z.beleg.stand);
    }
    for (key, w) in &v.beiwerte {
        t += &format!(
            "Angabe {key} · Abflussbeiwert {} · {} · {}\n",
            zahl(w.wert, 2),
            w.beleg.quelle,
            w.beleg.stand
        );
    }
    t + &nachweis::text(Some(&x.stand), &x.meldungen) + "\n"
}
