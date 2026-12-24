//! Fremdes XML, Textmuster und Regeln außerhalb des Umfangs.
use super::*;
use crate::ids::{
    anforderung::Forderung,
    leser::{MAX_BYTES, MAX_TIEFE},
    muster::Muster,
};

fn fehler(raw: &str) -> String {
    Ids::lesen(raw.as_bytes()).unwrap_err()
}
/// Grund, aus dem die einzige Regel nicht unterstützt ist.
fn grund(regel: &str) -> String {
    let ids = lesen_ids(&spezifikation("", &klasse("IFCWALL"), regel));
    match &ids.specs[0].regeln[0].forderung {
        Forderung::NichtUnterstuetzt { grund, .. } => grund.clone(),
        f => panic!("Unerwartet unterstützt: {f:?}"),
    }
}

#[test]
fn groesse_tiefe_und_elementzahl_sind_begrenzt() {
    let gross = huelle(&" ".repeat(MAX_BYTES));
    assert!(fehler(&gross).contains("2 MiB"));
    let tief = format!(
        "{}{}",
        "<a>".repeat(MAX_TIEFE + 1),
        "</a>".repeat(MAX_TIEFE + 1)
    );
    assert!(fehler(&tief).contains("32 Ebenen"));
    // Genau an der Grenze liest der Zerleger noch. Es fehlt nur die IDS.
    let grenze = format!("{}{}", "<a>".repeat(MAX_TIEFE), "</a>".repeat(MAX_TIEFE));
    assert!(fehler(&grenze).contains("keine IDS"));
    assert!(fehler(&format!("<a>{}</a>", "<b/>".repeat(30_000))).contains("30.000"));
    assert!(fehler(&format!("<a>{}</a>", "x".repeat(9000))).contains("8 KiB"));
    let viele = spezifikation("", &klasse("IFCWALL"), "").repeat(257);
    assert!(fehler(&huelle(&viele)).contains("256"));
}
#[test]
fn entitaeten_und_dokumenttypen_werden_abgewiesen() {
    let bombe = r#"<!DOCTYPE ids [<!ENTITY a "aaaa"><!ENTITY b "&a;&a;">]><ids>&b;</ids>"#;
    assert!(fehler(bombe).contains("Entitäten"));
    let extern_ = r#"<!DOCTYPE ids SYSTEM "file:///geheim.txt"><ids/>"#;
    assert!(fehler(extern_).contains("Entitäten"));
    assert!(fehler("<ids>&unbekannt;</ids>").contains("kein gültiges XML"));
    // Die fünf vordefinierten Zeichen gehören zu XML und bleiben erlaubt.
    let regel = attribut("", &wert("Name"), &wert("A &amp; B"));
    let ids = lesen_ids(&spezifikation("", &klasse("IFCWALL"), &regel));
    assert_eq!(
        ids.specs[0].regeln[0].forderung.text(),
        "Attribut Name = A & B"
    );
}
#[test]
fn beschaedigte_oder_fremde_datei_nennt_den_grund() {
    assert!(fehler("").contains("XML") || fehler("").contains("leer"));
    assert!(fehler("<a>\n<b></a>").contains("Zeile 2"));
    assert!(fehler(r#"<ids><specifications/></ids>"#).contains("keine IDS"));
    assert!(fehler(&huelle("")).contains("keine Spezifikation"));
    assert!(Ids::lesen(&[0xff, 0xfe, 0x3c])
        .unwrap_err()
        .contains("UTF-8"));
}
#[test]
fn unzulaessige_angaben_werden_begruendet() {
    let bool_typ = r#"dataType="IFCBOOLEAN""#;
    let zahl_typ = r#"dataType="IFCLENGTHMEASURE""#;
    for (regel, teil) in [
        (
            r#"<ids:material cardinality="optional"/>"#.to_string(),
            "nichts Prüfbares",
        ),
        (
            r#"<ids:material dataType="IFCLABEL"/>"#.to_string(),
            "dataType",
        ),
        (
            "<ids:material><ids:value/></ids:material>".to_string(),
            "keinen eindeutigen Wert",
        ),
        ("<ids:classification/>".to_string(), "system fehlt"),
        (
            format!(
                r#"<ids:classification cardinality="optional"><ids:system>{}</ids:system></ids:classification>"#,
                wert("A")
            ),
            "nichts Prüfbares",
        ),
        ("<ids:partOf/>".to_string(), "entity fehlt"),
        (
            format!(
                r#"<ids:partOf cardinality="optional">{}</ids:partOf>"#,
                klasse("IFCSPACE")
            ),
            "keine optionale Vorgabe",
        ),
        (
            format!(
                r#"<ids:partOf relation="IFCRELVOIDSELEMENT">{}</ids:partOf>"#,
                klasse("IFCWALL")
            ),
            "nicht vorgesehen",
        ),
        ("<ids:neu/>".to_string(), "gehört nicht"),
        (eigenschaft("", "P", "W", &wert("1")), "Datentyp"),
        (
            eigenschaft(bool_typ, "P", "W", &wert("ja")),
            "Wahrheitswert",
        ),
        (
            eigenschaft(zahl_typ, "P", "W", &wert("2,8")),
            "gültige Zahl",
        ),
        (
            eigenschaft(zahl_typ, "P", "W", &grenzen(r#"<xs:pattern value="2.*"/>"#)),
            "Textmuster",
        ),
        (
            eigenschaft(
                r#"dataType="IFCLABEL""#,
                "P",
                "W",
                &grenzen(r#"<xs:minInclusive value="2"/>"#),
            ),
            "Grenzwerte",
        ),
        (
            eigenschaft(
                zahl_typ,
                "P",
                "W",
                &grenzen(r#"<xs:totalDigits value="2"/>"#),
            ),
            "totalDigits",
        ),
        (
            eigenschaft(
                r#"cardinality="prohibited" dataType="IFCLABEL""#,
                "P",
                "W",
                "",
            ),
            "nur im Ganzen",
        ),
        (
            eigenschaft(r#"cardinality="optional""#, "P", "W", ""),
            "nichts Prüfbares",
        ),
        (
            eigenschaft(r#"cardinality="vielleicht""#, "P", "W", ""),
            "vielleicht",
        ),
        (eigenschaft(r#"minOccurs="1""#, "P", "W", ""), "Vorfassung"),
        (klasse("IfcWall"), "Großbuchstaben"),
    ] {
        let g = grund(&regel);
        assert!(g.contains(teil), "{teil} fehlt in: {g}");
    }
}
#[test]
fn muster_gelten_fuer_den_ganzen_text() {
    let passt = |m: &str, t: &str| Muster::neu(m).unwrap().passt(t);
    assert!(passt("DT[0-9]{2}", "DT01"));
    assert!(!passt("DT[0-9]{2}", "DT1"));
    assert!(!passt("DT[0-9]{2}", "XDT01"));
    assert!(!passt("DT[0-9]{2}", "DT012"));
    assert!(passt("(R|REI)(30|60|90)", "REI60"));
    assert!(!passt("(R|REI)(30|60|90)", "REI"));
    assert!(passt("A.C", "AÄC"));
    assert!(!passt("A.C", "AC"));
    assert!(passt("a*", ""));
    assert!(passt("a{2,3}", "aaa"));
    assert!(!passt("a{2,3}", "aaaa"));
    assert!(passt("a{2,}", "aaaaa"));
    assert!(passt("[^0-9]+", "Wand"));
    assert!(!passt("[^0-9]+", "Wand1"));
    assert!(passt(r"\d+\.\d", "12.5"));
    assert!(passt("[A-Z-]+", "A-B"));
    assert!(passt("(a|)b", "b"));
}
#[test]
fn muster_mit_vielen_wegen_bleiben_schnell() {
    // Rückverfolgung bräuchte hier Milliarden Schritte.
    let m = Muster::neu("(a*)*b").unwrap();
    assert!(!m.passt(&"a".repeat(5000)));
    assert!(Muster::neu("((a{1000}){1000}){1000}").is_err());
    assert!(Muster::neu("((((){1000}){1000}){1000}){1000}").is_err());
    assert!(Muster::neu(&"(".repeat(200)).is_err());
}
#[test]
fn unbekannte_mustersprache_wird_nicht_geraten() {
    for m in [
        r"\p{L}+",
        r"\w+",
        "^A",
        "A$",
        "[a-z-[aeiou]]",
        "a**",
        "(?:a)",
        "[",
        "a)",
        "(a",
        "{2}",
        "a{3,2}",
        "[z-a]",
        r"a\",
    ] {
        assert!(Muster::neu(m).is_err(), "{m}");
    }
}
#[test]
fn laenge_zaehlt_zeichen_statt_bytes() {
    let d = mit_wert(
        &[M],
        "IFCPROPERTYSINGLEVALUE('Wert',$,IFCLABEL('\\X2\\00C4\\X0\\B'),$)",
    );
    let regel = |n: u32| {
        let soll = grenzen(&format!(r#"<xs:length value="{n}"/>"#));
        eigenschaft(r#"dataType="IFCLABEL""#, "Probe", "Wert", &soll)
    };
    assert_eq!(stand(&d, &regel(2)), Stand::Erfuellt);
    assert_eq!(stand(&d, &regel(3)), Stand::Verletzt);
}
