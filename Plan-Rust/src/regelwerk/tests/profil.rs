//! Einzelnes Regelprofil: Gültigkeit, Gebiet, Dateiform und Prüfsummen.
use super::*;

/// Grenzfall: Erster und letzter Gültigkeitstag gelten mit, der Tag davor
/// und danach nicht.
#[test]
fn gueltigkeit_schliesst_beide_grenztage_ein() {
    let mut p = belegt("2026");
    p.gueltig_ab = "2026-03-01".into();
    p.gueltig_bis = "2026-08-31".into();
    let p = geprueft(p);
    for (tag, gilt) in [
        ("2026-02-28", false),
        ("2026-03-01", true),
        ("2026-08-31", true),
        ("2026-09-01", false),
    ] {
        let mut b = beispiele::bezug();
        b.stichtag = tag.into();
        let offen = p.sperren(&b);
        assert_eq!(offen.is_empty(), gilt, "{tag}: {offen:?}");
        assert!(offen.iter().all(|s| s.grund == Grund::Gueltigkeit));
    }
    let mut b = beispiele::bezug();
    b.stichtag.clear();
    assert_eq!(p.sperren(&b)[0].grund, Grund::Gueltigkeit);
    let mut verkehrt = p.clone();
    verkehrt.gueltig_bis = "2026-02-01".into();
    assert!(verkehrt.pruefe().is_err());
    verkehrt.gueltig_bis = "2026-09-31".into();
    assert!(verkehrt.pruefe().is_err());
}

#[test]
fn gebiet_gilt_nur_fuer_sich_und_darunter() {
    let g = |land: &str, region: &str, gemeinde: &str, grund: &str| Gebiet {
        land: land.into(),
        region: region.into(),
        gemeinde: gemeinde.into(),
        grundstueck: grund.into(),
    };
    let projekt = g("XA", "Nord", "Musterdorf", "12/3");
    for (regel, gilt) in [
        (g("XA", "", "", ""), true),
        (g("xa", " nord ", "", ""), true),
        (g("XA", "Nord", "Musterdorf", "12/3"), true),
        (g("XA", "Nord", "Musterdorf", "12/4"), false),
        (g("XA", "Süd", "", ""), false),
        (g("XB", "", "", ""), false),
        (g("", "", "", ""), false),
    ] {
        assert_eq!(regel.umfasst(&projekt), gilt, "{}", regel.text());
    }
    // Eine Regionalregel gilt nicht, solange die Region des Projekts offen ist.
    assert!(!g("XA", "Nord", "", "").umfasst(&g("XA", "", "", "")));
    let luecke = Vorgang::Bezug {
        bezug: Projektbezug {
            gebiet: g("XA", "", "Musterdorf", ""),
            stichtag: String::new(),
        },
    };
    assert!(luecke.anwenden(&Regelwerk::default()).is_err());
}

#[test]
fn profildatei_nimmt_nur_verweise_auf() {
    let p = belegt("2026");
    assert_eq!(RuleProfile::lesen(&p.schreiben().unwrap()).unwrap(), p);
    let mut lang = p.clone();
    lang.quelle.fundstelle = "x".repeat(220);
    lang.pruefe().unwrap();
    lang.quelle.fundstelle.push('x');
    assert!(lang.pruefe().is_err());
    let mut umbruch = p.clone();
    umbruch.quelle.fundstelle = "Zeile 1\nZeile 2".into();
    assert!(umbruch.pruefe().is_err());
    let mut wert = serde_json::to_value(&p).unwrap();
    wert["tabellenwerte"] = serde_json::json!([1, 2, 3]);
    assert!(RuleProfile::lesen(wert.to_string().as_bytes()).is_err());
    assert!(RuleProfile::lesen(&vec![b' '; crate::regelwerk::profil::DATEI + 1]).is_err());
}

/// Nachvollziehbarer Referenzfall: Die JSON-Form steht hier ausgeschrieben,
/// die Prüfsummen wurden außerhalb des Programms mit SHA-256 gebildet.
/// Ändert sich eine davon, passen gespeicherte Regelstände nicht mehr.
#[test]
fn pruefsummen_bleiben_ueber_programmversionen_gleich() {
    let p = RuleProfile {
        kennung: "probe".into(),
        fassung: "1".into(),
        titel: "Probe".into(),
        ..Default::default()
    };
    let json = concat!(
        r#"{"kennung":"probe","fassung":"1","titel":"Probe","thema":"","#,
        r#""quelle":{"bezeichnung":"","stelle":"","fundstelle":""},"#,
        r#""lizenz":{"status":"ungeklaert","nachweis":""},"#,
        r#""gebiet":{"land":"","region":"","gemeinde":"","grundstueck":""},"#,
        r#""gueltig_ab":"","gueltig_bis":"","ausnahmen":[],"#,
        r#""verantwortlich":{"name":"","rolle":""},"beispiel":false}"#
    );
    assert_eq!(serde_json::to_string(&p).unwrap(), json);
    assert_eq!(
        p.inhalt(),
        "07f0de5743bc8ccbeef24c644b3e8e80f2b91a95202a309f4891c592a009d6a9"
    );
    let s = Regelstand::neu(
        None,
        "",
        "2026-12-01",
        &Akteur::Person { name: "A".into() },
        &Projektbezug::default(),
        vec![p],
    );
    assert_eq!(
        s.kennung,
        "a9ed4ce53501dfc81e6304098672a667b1770ac7b76aba10e56ecef95b8fc2fb"
    );
}

#[test]
fn beispiele_sind_gueltig_erfunden_und_nie_freigabefaehig() {
    let bezug = beispiele::bezug();
    let liste = beispiele::profile();
    for p in &liste {
        p.pruefe().unwrap();
        assert!(p.beispiel);
        assert_eq!(p.gebiet.land, "XA");
        assert!(p.sperren(&bezug).iter().any(|s| s.grund == Grund::Beispiel));
    }
    for (kennung, grund) in [
        ("muster-ohne-quelle", Grund::Quelle),
        ("muster-lizenz-offen", Grund::Lizenz),
        ("muster-ohne-pruefung", Grund::Pruefung),
    ] {
        let p = liste.iter().find(|p| p.kennung == kennung).unwrap();
        let g: Vec<Grund> = p.sperren(&bezug).iter().map(|s| s.grund).collect();
        assert_eq!(g, [grund, Grund::Beispiel], "{kennung}");
    }
}
