//! ELT-08 · Schutzkonzept je Stromkreis und je Zuleitung eines Verteilers.
//!
//! Überlast        I_B ≤ I_n ≤ I_z und I_2 ≤ f · I_z
//! Schaltvermögen  größter Strom am Einbauort ≤ Schaltvermögen
//! Abschaltung     kleinster Strom am Ende ≥ I_a und t_a ≤ zulässige Zeit
//! Leitung         t_a ≤ zulässige Dauer am Leitungsende aus ELT-07
//! Fehlerstrom     I_Δn ≤ zulässiger Wert oder belegte Ausnahme
//! Selektivität    größter Strom ≤ Selektivitätsgrenze des Gerätepaars
//!
//! Alle Gerätedaten, Zeiten und der Faktor f sind Eingaben mit Quelle. Fehlt
//! eine, bleibt die Prüfung offen und die Fachfreigabe gesperrt.
use super::kennwert::Kennwert;
use super::kurzschluss::strom;
use super::nachweis::*;
use super::organ::Stelle;
use super::*;
use crate::rechnung::{Art, Ausgabe, Eingabe, Rechenmodell, Rechenstand, Verfahren, Werte};

const REGEL: (&str, &str) = (
    "KIONOV.plan Vorbemessung, Vergleich mit belegten Gerätedaten",
    "Schutzkonzept 1",
);
const METHODE_KREIS: (&str, u32) = ("Schutz eines Stromkreises", 1);
const METHODE_VERTEILER: (&str, u32) = ("Schutz der Zuleitung eines Verteilers", 1);
pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: METHODE_KREIS.0,
        version: METHODE_KREIS.1,
        rechne: kreis,
    },
    Verfahren {
        name: METHODE_VERTEILER.0,
        version: METHODE_VERTEILER.1,
        rechne: zuleitung,
    },
];

const MA: &str = "mA";
const S: &str = "s";
const UEBERLAST: (&str, &str) = ("pruef_ueberlast", "Überlastschutz");
const SCHALTEN: (&str, &str) = ("pruef_schaltvermoegen", "Schaltvermögen");
const ABSCHALTUNG: (&str, &str) = ("pruef_abschaltung", "Abschaltung am Leitungsende");
const LEITUNG: (&str, &str) = ("pruef_leitungsschutz", "Leitungsschutz am Ende");
const FEHLERSTROM: (&str, &str) = ("pruef_fehlerstrom", "Fehlerstromschutz");
const SELEKTIV: (&str, &str) = ("pruef_selektivitaet", "Selektivität");

pub(super) const GROESSEN: &[Groesse] = &[
    groesse("nennstrom", "Nennstrom des Schutzorgans", A),
    groesse("pruefstrom_grenze", "Zulässiger Prüfstrom", A),
    groesse(
        "abschaltreserve",
        "Kleinster Strom durch Abschaltstrom",
        "1",
    ),
    groesse(UEBERLAST.0, UEBERLAST.1, "1"),
    groesse(SCHALTEN.0, SCHALTEN.1, "1"),
    groesse(ABSCHALTUNG.0, ABSCHALTUNG.1, "1"),
    groesse(LEITUNG.0, LEITUNG.1, "1"),
    groesse(FEHLERSTROM.0, FEHLERSTROM.1, "1"),
    groesse(SELEKTIV.0, SELEKTIV.1, "1"),
];
pub(super) const GROESSEN_VERTEILER: &[Groesse] = &[
    groesse("ikmax_einbauort", "Größter Strom am Einbauort", A),
    groesse(SCHALTEN.0, SCHALTEN.1, "1"),
    groesse(SELEKTIV.0, SELEKTIV.1, "1"),
];

pub(super) fn schritt(nr: u16) -> String {
    format!("schutz_{nr:03}")
}
pub(super) fn verteiler_schritt(id: u32) -> String {
    format!("schutz_zuleitung_{id:05}")
}
pub(super) fn lies(s: &Rechenstand, nr: u16) -> Option<Nachweis<'_>> {
    Nachweis::lies(s, &schritt(nr), GROESSEN)
}
pub(super) fn lies_verteiler(s: &Rechenstand, id: u32) -> Option<Nachweis<'_>> {
    Nachweis::lies(s, &verteiler_schritt(id), GROESSEN_VERTEILER)
}

/// Text mit Quelle als Eingabe. Er zählt nur als vorhanden oder fehlend.
fn angabe(s: &mut Sammler, name: &str, titel: &str, a: Option<&Angabe>) {
    match a {
        Some(a) => s.setze(
            name,
            Eingabe::neu(
                Art::Randbedingung,
                1.,
                "1",
                &format!("{titel} · {}", a.text.trim()),
                &a.herkunft(),
            ),
        ),
        None => s.fehlt(name, titel),
    }
}
/// Ergebnis eines Nachweises aus ELT-06 oder ELT-07 übernehmen.
fn ergebnis(s: &mut Sammler, n: Option<Nachweis>, (name, titel, einheit): (&str, &str, &str)) {
    match n.and_then(|n| n.wert(name).map(|v| (n, v))) {
        Some((n, v)) => s.vorstufe(name, titel, einheit, v, n.lauf),
        None => s.fehlt(name, titel),
    }
}
/// Ungeklärte Eingänge eines Nachweises an ein Ergebnis weitergeben.
fn luecke(s: &mut Sammler, n: Option<Nachweis>, eingang: &str, name: &str, titel: &str) {
    let ende = format!("/ungeklaert/{eingang}");
    if let Some(n) = n.filter(|n| n.lauf.eingaben.keys().any(|k| k.ends_with(&ende))) {
        s.ungeklaert(name, titel, 1, n.lauf);
    }
}
/// Eigenes und vorgelagertes Organ mit der Grenze für dieses Paar.
fn organe(s: &mut Sammler, e: &Elektro, stelle: Stelle) {
    let eigen = e.bemessung(stelle);
    angabe(
        s,
        "organ",
        "Schutzorgan",
        eigen.and_then(|b| b.organ.as_ref()),
    );
    let vor = e
        .vorgelagert(stelle)
        .and_then(|id| e.verteiler.get(&id))
        .map(|v| (&v.bemessung, v.name.as_str()));
    angabe(
        s,
        "organ_vor",
        "Schutzorgan der Zuleitung",
        vor.and_then(|(b, _)| b.organ.as_ref()),
    );
    s.beleg(
        "nennstrom_vor",
        "Nennstrom des Zuleitungsorgans",
        A,
        vor.and_then(|(b, _)| b.kennwerte.get(&Kennwert::Nennstrom)),
        vor.map_or("", |v| v.1),
    );
    s.beleg(
        "selektivitaet",
        "Selektivitätsgrenze für dieses Gerätepaar",
        A,
        e.selektivitaet(stelle),
        "Herstellerangabe",
    );
}

/// Kennwerte am Stromkreis, die in die Prüfungen eingehen.
const AM_KREIS: &[Kennwert] = &[
    Kennwert::Nennstrom,
    Kennwert::Pruefstrom,
    Kennwert::Pruefstromfaktor,
    Kennwert::Schaltvermoegen,
    Kennwert::Abschaltstrom,
    Kennwert::Abschaltzeit,
    Kennwert::AbschaltzeitGrenze,
    Kennwert::FehlerstromGrenze,
];

fn modell(
    e: &Elektro,
    m: &Modellstand,
    bemessung: &Rechenstand,
    kurzschluss: &Rechenstand,
) -> R<Rechenmodell> {
    e.pruefe()?;
    let mut r = rechenmodell(e, m);
    for (&nr, k) in &e.kreise {
        let last = super::spannungsfall::lies(bemessung, nr);
        let kurz = super::kurzschluss::lies(kurzschluss, nr);
        let mut s = Sammler::neu(&mut r, format!("schutz/kreis/{nr:03}"));
        organe(&mut s, e, Stelle::Kreis(nr));
        for &kw in AM_KREIS {
            s.kennwert(kw, e.kennwert_am_kreis(nr, kw));
        }
        match (
            e.kennwert_am_kreis(nr, Kennwert::Fehlerstrom),
            &k.bemessung.ohne_fehlerstrom,
        ) {
            (Some(b), _) => s.kennwert(Kennwert::Fehlerstrom, Some(b)),
            (None, a) => angabe(
                &mut s,
                "ohne_fehlerstrom",
                "Bemessungsfehlerstrom oder belegte Ausnahme",
                a.as_ref(),
            ),
        }
        ergebnis(&mut s, last, ("betriebsstrom", "Betriebsstrom", A));
        ergebnis(
            &mut s,
            last,
            (
                "belastbarkeit",
                "Belastbarkeit des gewählten Querschnitts",
                A,
            ),
        );
        for (name, titel, einheit) in [
            ("ikmax_anfang", "Größter Strom am Leitungsanfang", A),
            ("ikmin_ende", "Kleinster Strom am Leitungsende", A),
            ("dauer_ende", "Zulässige Dauer am Leitungsende", S),
        ] {
            ergebnis(&mut s, kurz, (name, titel, einheit));
        }
        luecke(
            &mut s,
            last,
            "leistung",
            "betriebsstrom",
            "Belege zur Leistungssumme",
        );
        for name in ["ikmin_ende", "dauer_ende"] {
            luecke(&mut s, kurz, "laenge", name, "Verlegeweg aller Verbraucher");
        }
        s.schritt(&schritt(nr), METHODE_KREIS, REGEL, kreis, GROESSEN);
    }
    // Zuleitungen zwischen Verteilern. Das Organ des obersten Verteilers gehört
    // zum Netzanschluss, seine Vorstufe ist nicht im Modell.
    for (&id, v) in &e.verteiler {
        let Some(vor) = v.einspeisung else { continue };
        let mut s = Sammler::neu(&mut r, format!("schutz/zuleitung/{id:05}"));
        organe(&mut s, e, Stelle::Verteiler(id));
        for kw in [Kennwert::Nennstrom, Kennwert::Schaltvermoegen] {
            s.kennwert(kw, e.kennwert_am_verteiler(id, kw));
        }
        // Das Organ sitzt im vorgelagerten Verteiler. Dort gilt die Impedanz.
        for kw in NETZ {
            s.kennwert(kw, e.kennwert_am_verteiler(vor, kw));
        }
        s.schritt(
            &verteiler_schritt(id),
            METHODE_VERTEILER,
            REGEL,
            zuleitung,
            GROESSEN_VERTEILER,
        );
    }
    Ok(r)
}
const NETZ: [Kennwert; 4] = [
    Kennwert::Leiterspannung,
    Kennwert::SpannungsfaktorMax,
    Kennwert::NetzwiderstandMin,
    Kennwert::NetzreaktanzMin,
];

/// Nach Bemessung und Kurzschluss aufrufen.
pub(super) fn aktualisiere(
    s: &mut Rechenstand,
    e: &Elektro,
    m: &Modellstand,
    bemessung: &Rechenstand,
    kurzschluss: &Rechenstand,
) -> R<Vec<String>> {
    s.uebernehme(modell(e, m, bemessung, kurzschluss)?)?;
    s.rechne(VERFAHREN)
}

/// Bedingung mit dem Grund, falls sie verletzt ist.
type Bedingung = (Option<bool>, String);

/// Mehrere Bedingungen als eine Prüfung. Eine verletzte genügt für „nicht
/// erfüllt“, erfüllt ist sie erst mit allen.
fn pruefe(out: &mut Ausgabe, was: (&str, &str), fehlt: Vec<String>, alle: Vec<Bedingung>) {
    let ok = if alle.iter().any(|b| b.0 == Some(false)) {
        Some(false)
    } else {
        alle.iter().all(|b| b.0 == Some(true)).then_some(true)
    };
    bewerte(out, was, fehlt, ok, || {
        alle.iter()
            .filter(|b| b.0 == Some(false))
            .map(|b| b.1.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    });
}
/// „ist ≤ grenze“ mit einem Grund, der beide Werte nennt.
fn grenze(
    ist: (Option<f64>, &str),
    hoechstwert: (Option<f64>, &str),
    einheit: &str,
    stellen: usize,
) -> Bedingung {
    let Some((a, b)) = ist.0.zip(hoechstwert.0) else {
        return (None, String::new());
    };
    (
        Some(hoechstens(a, b)),
        format!(
            "{} {} {einheit} liegt über {} {} {einheit}.",
            ist.1,
            komma(a, stellen),
            hoechstwert.1,
            komma(b, stellen)
        ),
    )
}

/// Selektivität zum vorgelagerten Organ beim größten Strom am Einbauort.
fn selektivitaet(out: &mut Ausgabe, w: &Werte, ikmax: Option<f64>, strom_fehlt: &[&str]) -> R<()> {
    let eigen = zahl(w, "nennstrom", A)?;
    let vor = zahl(w, "nennstrom_vor", A)?;
    let mut noetig = vec![
        "organ",
        "organ_vor",
        "nennstrom",
        "nennstrom_vor",
        "selektivitaet",
    ];
    noetig.extend(strom_fehlt);
    pruefe(
        out,
        SELEKTIV,
        fehlend(w, &noetig),
        vec![
            (
                eigen.zip(vor).map(|(eigen, vor)| eigen < vor),
                "Das Organ der Zuleitung hat keinen größeren Nennstrom.".into(),
            ),
            grenze(
                (ikmax, "Größter Strom"),
                (zahl(w, "selektivitaet", A)?, "der Selektivitätsgrenze"),
                A,
                0,
            ),
        ],
    );
    Ok(())
}
fn schaltvermoegen(
    out: &mut Ausgabe,
    w: &Werte,
    ikmax: Option<f64>,
    strom_fehlt: &[&str],
) -> R<()> {
    let mut noetig = vec!["organ", "schaltvermoegen"];
    noetig.extend(strom_fehlt);
    pruefe(
        out,
        SCHALTEN,
        fehlend(w, &noetig),
        vec![grenze(
            (ikmax, "Größter Strom"),
            (zahl(w, "schaltvermoegen", A)?, "dem Schaltvermögen"),
            A,
            0,
        )],
    );
    Ok(())
}

fn kreis(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    let nenn = zahl(w, "nennstrom", A)?;
    let iz = zahl(w, "belastbarkeit", A)?;
    let i2_max = zahl(w, "pruefstromfaktor", "1")?
        .zip(iz)
        .map(|(f, i)| f * i);
    let ikmax = zahl(w, "ikmax_anfang", A)?;
    let ikmin = zahl(w, "ikmin_ende", A)?;
    let ia = zahl(w, "abschaltstrom", A)?;
    let ta = zahl(w, "abschaltzeit", S)?;
    for (name, v) in [
        ("nennstrom", nenn),
        ("pruefstrom_grenze", i2_max),
        ("abschaltreserve", ikmin.zip(ia).map(|(i, a)| i / a)),
    ] {
        if let Some(v) = v {
            out.wert(name, v);
        }
    }

    pruefe(
        &mut out,
        UEBERLAST,
        fehlend(
            w,
            &[
                "organ",
                "betriebsstrom",
                "nennstrom",
                "belastbarkeit",
                "pruefstrom",
                "pruefstromfaktor",
            ],
        ),
        vec![
            grenze(
                (zahl(w, "betriebsstrom", A)?, "Betriebsstrom"),
                (nenn, "dem Nennstrom"),
                A,
                2,
            ),
            grenze((nenn, "Nennstrom"), (iz, "der Belastbarkeit"), A, 2),
            grenze(
                (zahl(w, "pruefstrom", A)?, "Prüfstrom"),
                (i2_max, "dem zulässigen Wert"),
                A,
                2,
            ),
        ],
    );
    schaltvermoegen(&mut out, w, ikmax, &["ikmax_anfang"])?;

    let loest_aus = grenze(
        (ia, "Abschaltstrom"),
        (ikmin, "dem kleinsten Strom am Ende"),
        A,
        2,
    );
    pruefe(
        &mut out,
        ABSCHALTUNG,
        fehlend(
            w,
            &[
                "organ",
                "ikmin_ende",
                "abschaltstrom",
                "abschaltzeit",
                "abschaltzeit_grenze",
            ],
        ),
        vec![
            loest_aus.clone(),
            grenze(
                (ta, "Abschaltzeit"),
                (zahl(w, "abschaltzeit_grenze", S)?, "der zulässigen Zeit"),
                S,
                3,
            ),
        ],
    );
    pruefe(
        &mut out,
        LEITUNG,
        fehlend(
            w,
            &[
                "organ",
                "ikmin_ende",
                "dauer_ende",
                "abschaltstrom",
                "abschaltzeit",
            ],
        ),
        vec![
            loest_aus,
            grenze(
                (ta, "Abschaltzeit"),
                (
                    zahl(w, "dauer_ende", S)?,
                    "der zulässigen Dauer am Leitungsende",
                ),
                S,
                3,
            ),
        ],
    );

    // Eine belegte Ausnahme ersetzt den Vergleich.
    if zahl(w, "ohne_fehlerstrom", "1")?.is_some() {
        pruefe(
            &mut out,
            FEHLERSTROM,
            Vec::new(),
            vec![(Some(true), String::new())],
        );
    } else {
        pruefe(
            &mut out,
            FEHLERSTROM,
            fehlend(w, &["ohne_fehlerstrom", "fehlerstrom_grenze"]),
            vec![grenze(
                (zahl(w, "fehlerstrom", MA)?, "Bemessungsfehlerstrom"),
                (zahl(w, "fehlerstrom_grenze", MA)?, "dem zulässigen Wert"),
                MA,
                1,
            )],
        );
    }
    selektivitaet(&mut out, w, ikmax, &["ikmax_anfang"])?;
    Ok(out)
}

fn zuleitung(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    let kw = |k: Kennwert| {
        let m = k.merkmal();
        zahl(w, m.name, m.einheit)
    };
    let ikmax = match (kw(NETZ[0])?, kw(NETZ[1])?, kw(NETZ[2])?, kw(NETZ[3])?) {
        (Some(u), Some(c), Some(r), Some(x)) => strom(c, u, r, x),
        _ => None,
    };
    if let Some(i) = ikmax {
        out.wert("ikmax_einbauort", i);
    }
    let netz = NETZ.map(|k| k.merkmal().name);
    schaltvermoegen(&mut out, w, ikmax, &netz)?;
    selektivitaet(&mut out, w, ikmax, &netz)?;
    Ok(out)
}
