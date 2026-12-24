//! Weglängen im gemeinsamen Rechenstand. Die Suche liefert den Linienzug,
//! der Rechenschritt bildet daraus Länge und Reserve zum Grenzwert. So ist
//! jede Länge aus ihren Eckpunkten nachrechenbar.
use super::fluchtwege::{Groesse, Wegbefund};
use super::{kurz, R};
use crate::detail::Book;
use crate::rechnung::{
    pruefsumme, Art, Ausgabe, Eingabe, Herkunft, Rechenmodell, Rechenstand, Verfahren, Werte,
};
use crate::wegsuche::{Netz, Weg};

const NAME: (&str, u32) = ("Länge eines Fluchtwegs", 1);
const REGEL: (&str, &str) = (
    "KIONOV.plan Wegsuche ohne Aussage zur Zulässigkeit",
    "BRA-03/1",
);
pub(super) const VERFAHREN: &[Verfahren] = &[Verfahren {
    name: NAME.0,
    version: NAME.1,
    rechne,
}];

/// Schrittname eines Raums.
pub(crate) fn schritt(raum: &str, zweiter: bool) -> String {
    let art = if zweiter { "zweitweg" } else { "fluchtweg" };
    format!("{art}_{}", kurz(raum))
}

pub(super) fn rechnen(netz: &Netz, befunde: &[Wegbefund], book: &Book) -> R<Rechenstand> {
    let mut m = Rechenmodell::default();
    for b in befunde {
        for (zweiter, weg, groesse) in [
            (false, b.erster.as_ref(), Groesse::Weglaenge),
            (true, b.zweiter.as_ref().map(|z| &z.weg), Groesse::Zweitweg),
        ] {
            if let Some(w) = weg {
                eintragen(&mut m, netz, book, &schritt(&b.key, zweiter), w, groesse);
            }
        }
    }
    let index = book.meta.revision.trim();
    m.fachmodell = Some(Herkunft {
        objekt: format!("Fluchtwege {}", &pruefsumme(&m.eingaben)[..16]),
        stand: if index.is_empty() {
            "ohne Planindex".into()
        } else {
            index.chars().take(192).collect()
        },
    });
    let mut s = Rechenstand::default();
    s.uebernehme(m)?;
    s.rechne(VERFAHREN)?;
    Ok(s)
}

fn eintragen(m: &mut Rechenmodell, netz: &Netz, book: &Book, name: &str, w: &Weg, g: Groesse) {
    let stand = pruefsumme(
        &w.punkte
            .iter()
            .map(|p| (p.ebene, p.ort))
            .collect::<Vec<_>>(),
    );
    let mut e = Vec::new();
    let mut dazu = |key: String, eingabe: Eingabe| {
        m.eingabe(key.clone(), eingabe);
        e.push(key);
    };
    for (i, a, b) in w.abschnitte() {
        let vor = format!("{name}/strecke/{i:04}");
        let objekt = b
            .verbindung
            .map_or("Wegsuche", |v| netz.verbindungen[v].titel.as_str());
        let geo = |v: f64| Eingabe::neu(Art::Geometrie, v, "m", objekt, &stand[..16]);
        if let Some(v) = b.verbindung {
            dazu(format!("{vor}/laenge"), geo(netz.verbindungen[v].laenge));
            continue;
        }
        for (n, v) in [
            ("x1", a.ort.x),
            ("y1", a.ort.y),
            ("x2", b.ort.x),
            ("y2", b.ort.y),
        ] {
            dazu(format!("{vor}/{n}"), geo(v));
        }
    }
    let mut ergebnisse = vec![("laenge", "m")];
    let grenze = book
        .brandschutz
        .fluchtwege
        .grenzwerte
        .get(&g)
        .filter(|x| x.gilt(&book.regelwerk).is_ok());
    if let Some(x) = grenze {
        let objekt = format!("{} · {}", x.profilname(), x.fundstelle);
        dazu(
            format!("{name}/grenzwert"),
            Eingabe::neu(
                Art::Randbedingung,
                x.wert,
                "m",
                &objekt.chars().take(192).collect::<String>(),
                &x.stand,
            ),
        );
        ergebnisse.push(("reserve", "m"));
    }
    m.schritt(name, NAME, REGEL, e, &ergebnisse);
}

fn rechne(w: &Werte) -> R<Ausgabe> {
    let mut laenge = 0.;
    let mut a = Ausgabe::default();
    for k in w.schluessel() {
        if k.ends_with("/laenge") {
            laenge += w.get(k, "m")?;
        } else if let Some(vor) = k.strip_suffix("/x1") {
            let v = |n: &str| w.get(&format!("{vor}/{n}"), "m");
            laenge += (v("x2")? - v("x1")?).hypot(v("y2")? - v("y1")?);
        }
    }
    a.wert("laenge", laenge);
    for k in w.schluessel().filter(|k| k.ends_with("/grenzwert")) {
        a.wert("reserve", w.get(k, "m")? - laenge);
    }
    Ok(a)
}
