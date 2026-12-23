//! Verbindlichkeit, Vererbung vom Typ, Mehrfachwerte und Geltungsbereich.
use super::*;

const LABEL: &str = r#"dataType="IFCLABEL""#;
const LAENGE: &str = r#"dataType="IFCLENGTHMEASURE""#;

#[test]
fn optionale_angaben() {
    let regel = eigenschaft(
        r#"cardinality="optional" dataType="IFCLABEL""#,
        "Probe",
        "Wert",
        &wert("A"),
    );
    let mut ohne = Datei::neu(&[M]);
    ohne.wand("Wand A");
    assert_eq!(stand(&ohne, &regel), Stand::Erfuellt);
    for (ist, soll) in [
        ("IFCLABEL('A')", Stand::Erfuellt),
        ("IFCLABEL('B')", Stand::Verletzt),
        // Ohne Wert gilt die Angabe als nicht gemacht, ein leerer Text schon.
        ("$", Stand::Erfuellt),
        ("IFCLABEL('')", Stand::Verletzt),
    ] {
        let d = mit_wert(&[M], &format!("IFCPROPERTYSINGLEVALUE('Wert',$,{ist},$)"));
        assert_eq!(stand(&d, &regel), soll, "{ist}");
    }
}
#[test]
fn verbotene_angaben() {
    let regel = eigenschaft(r#"cardinality="prohibited""#, "Probe", "Wert", "");
    let mut ohne = Datei::neu(&[M]);
    ohne.wand("Wand A");
    assert_eq!(stand(&ohne, &regel), Stand::Erfuellt);
    // Auch ohne Wert ist die Eigenschaft angelegt.
    for ist in ["IFCLABEL('A')", "IFCLABEL('')", "$"] {
        let d = mit_wert(&[M], &format!("IFCPROPERTYSINGLEVALUE('Wert',$,{ist},$)"));
        assert_eq!(stand(&d, &regel), Stand::Verletzt, "{ist}");
    }
    let name = |soll: &str| attribut(r#"cardinality="prohibited""#, &wert("Name"), soll);
    assert_eq!(stand(&ohne, &name("")), Stand::Verletzt);
    assert_eq!(stand(&ohne, &name(&wert("Wand A"))), Stand::Verletzt);
    assert_eq!(stand(&ohne, &name(&wert("Wand B"))), Stand::Erfuellt);
    let tag = attribut(r#"cardinality="prohibited""#, &wert("Tag"), "");
    assert_eq!(stand(&ohne, &tag), Stand::Erfuellt);
}
#[test]
fn pflicht_unterscheidet_fehlt_leer_und_falschen_datentyp() {
    let regel = eigenschaft(LABEL, "Probe", "Wert", "");
    for (ist, soll) in [
        ("IFCLABEL('A')", Stand::Erfuellt),
        ("$", Stand::Fehlt),
        ("IFCLABEL('')", Stand::Fehlt),
        ("IFCTEXT('A')", Stand::Verletzt),
    ] {
        let d = mit_wert(&[M], &format!("IFCPROPERTYSINGLEVALUE('Wert',$,{ist},$)"));
        assert_eq!(stand(&d, &regel), soll, "{ist}");
    }
    let logisch = eigenschaft(r#"dataType="IFCLOGICAL""#, "Probe", "Wert", "");
    let d = mit_wert(&[M], "IFCPROPERTYSINGLEVALUE('Wert',$,IFCLOGICAL(.U.),$)");
    assert_eq!(stand(&d, &logisch), Stand::Fehlt);
    let ja = eigenschaft(r#"dataType="IFCBOOLEAN""#, "Probe", "Wert", &wert("true"));
    let d = mit_wert(&[M], "IFCPROPERTYSINGLEVALUE('Wert',$,IFCBOOLEAN(.T.),$)");
    assert_eq!(stand(&d, &ja), Stand::Erfuellt);
    let d = mit_wert(&[M], "IFCPROPERTYSINGLEVALUE('Wert',$,IFCBOOLEAN(.F.),$)");
    assert_eq!(stand(&d, &ja), Stand::Verletzt);
}
#[test]
fn zusammengesetzte_eigenschaft_bleibt_ungeklaert() {
    let mut d = Datei::neu(&[M]);
    let innen = d.zeile("IFCPROPERTYSINGLEVALUE('Innen',$,IFCLABEL('A'),$)".into());
    let w = d.wand("Wand A");
    d.satz(
        w,
        "Probe",
        &[&format!("IFCCOMPLEXPROPERTY('Wert',$,'Probe',(#{innen}))")],
    );
    let regel = eigenschaft(LABEL, "Probe", "Wert", "");
    assert_eq!(stand(&d, &regel), Stand::Ungeklaert);
}
#[test]
fn jeder_zutreffende_satz_muss_die_angabe_enthalten() {
    let mut d = Datei::neu(&[M]);
    let w = d.wand("Wand A");
    let a = "IFCPROPERTYSINGLEVALUE('Wert',$,IFCLABEL('A'),$)";
    d.satz(w, "Probe_1", &[a]);
    d.satz(
        w,
        "Probe_2",
        &["IFCPROPERTYSINGLEVALUE('Anderes',$,IFCLABEL('A'),$)"],
    );
    let regel = |muster: &str| {
        format!(
            "<ids:property {LABEL}><ids:propertySet>{}</ids:propertySet><ids:baseName>{}</ids:baseName></ids:property>",
            grenzen(&format!(r#"<xs:pattern value="{muster}"/>"#)),
            wert("Wert")
        )
    };
    let (ist, text) = eine(&d, &regel("Probe_.*"));
    assert_eq!(ist, Stand::Fehlt);
    assert!(text.contains("Probe_2"), "{text}");
    assert_eq!(stand(&d, &regel("Probe_1")), Stand::Erfuellt);
}
#[test]
fn bauteil_geht_dem_typ_vor() {
    let mut d = Datei::neu(&[M]);
    let r = d.zeile("IFCPROPERTYSINGLEVALUE('Wert',$,IFCLABEL('Typ'),$)".into());
    let nur = d.zeile("IFCPROPERTYSINGLEVALUE('NurTyp',$,IFCLABEL('Typ'),$)".into());
    let satz = d.naechste();
    d.zeile(format!(
        "IFCPROPERTYSET('{}',$,'Probe',$,(#{r},#{nur}))",
        guid(satz)
    ));
    let typ = d.naechste();
    d.zeile(format!(
        "IFCWALLTYPE('{}',$,'AW',$,$,(#{satz}),$,$,$,.SOLIDWALL.)",
        guid(typ)
    ));
    let w = d.wand("Wand A");
    d.typ(w, typ);
    let regel = |name: &str, soll: &str| eigenschaft(LABEL, "Probe", name, &wert(soll));
    assert_eq!(stand(&d, &regel("Wert", "Typ")), Stand::Erfuellt);
    d.satz(
        w,
        "Probe",
        &["IFCPROPERTYSINGLEVALUE('Wert',$,IFCLABEL('Bauteil'),$)"],
    );
    assert_eq!(stand(&d, &regel("Wert", "Typ")), Stand::Verletzt);
    assert_eq!(stand(&d, &regel("Wert", "Bauteil")), Stand::Erfuellt);
    assert_eq!(stand(&d, &regel("NurTyp", "Typ")), Stand::Erfuellt);
    // Der Typ selbst behält seinen eigenen Wert.
    let e = pruefe(
        &d,
        &spezifikation("", &klasse("IFCWALLTYPE"), &regel("Wert", "Typ")),
    );
    assert_eq!(e.specs[0].gesamt, Gesamt::Erfuellt);
    assert_eq!(e.zeilen[0].guid, guid(typ));

    // NOTDEFINED am Bauteil lässt den Typ gelten.
    let art = |s: &str| {
        format!(
            "<ids:entity><ids:name>{}</ids:name><ids:predefinedType>{}</ids:predefinedType></ids:entity>",
            wert("IFCWALL"),
            wert(s)
        )
    };
    assert_eq!(stand(&d, &art("SOLIDWALL")), Stand::Erfuellt);
    assert_eq!(stand(&d, &art("PARAPET")), Stand::Verletzt);
}
#[test]
fn eigener_typname_wird_mit_grossschreibung_verglichen() {
    let mut d = Datei::neu(&[M]);
    let id = d.naechste();
    d.zeile(format!(
        "IFCWALL('{}',$,'Wand A',$,'Lehmwand',$,$,$,.USERDEFINED.)",
        guid(id)
    ));
    let art = |s: &str| {
        format!(
            "<ids:entity><ids:name>{}</ids:name><ids:predefinedType>{}</ids:predefinedType></ids:entity>",
            wert("IFCWALL"),
            wert(s)
        )
    };
    assert_eq!(stand(&d, &art("Lehmwand")), Stand::Erfuellt);
    assert_eq!(stand(&d, &art("USERDEFINED")), Stand::Erfuellt);
    assert_eq!(stand(&d, &art("LEHMWAND")), Stand::Verletzt);
}
#[test]
fn listen_auswahl_und_tabelle() {
    let bis = |n: &str| grenzen(&format!(r#"<xs:maxInclusive value="{n}"/>"#));
    let liste =
        "IFCPROPERTYLISTVALUE('Wert',$,(IFCLENGTHMEASURE(1000.),IFCLENGTHMEASURE(2000.)),$)";
    let tabelle = "IFCPROPERTYTABLEVALUE('Wert',$,(IFCLABEL('A'),IFCLABEL('B')),(IFCLENGTHMEASURE(1000.),IFCLENGTHMEASURE(2000.)),$,$,$,$)";
    for zeile in [liste, tabelle] {
        let d = mit_wert(&[MM], zeile);
        let regel = |soll: &str| eigenschaft(LAENGE, "Probe", "Wert", soll);
        // Ein Einzelwert muss vorkommen, eine Grenze für alle gelten.
        assert_eq!(stand(&d, &regel(&wert("2"))), Stand::Erfuellt);
        assert_eq!(stand(&d, &regel(&wert("3"))), Stand::Verletzt);
        assert_eq!(stand(&d, &regel(&bis("2"))), Stand::Erfuellt);
        assert_eq!(stand(&d, &regel(&bis("1.5"))), Stand::Verletzt);
    }
    let auswahl = "IFCPROPERTYENUMERATEDVALUE('Wert',$,(IFCLABEL('NEU'),IFCLABEL('BESTAND')),$)";
    let d = mit_wert(&[M], auswahl);
    let regel = |soll: &str| eigenschaft(LABEL, "Probe", "Wert", &wert(soll));
    assert_eq!(stand(&d, &regel("BESTAND")), Stand::Erfuellt);
    assert_eq!(stand(&d, &regel("ABBRUCH")), Stand::Verletzt);
}
/// Fälle nach der IDS-Anleitung zu IfcPropertyBoundedValue.
#[test]
fn wertebereiche() {
    let bereich = r#"<xs:minExclusive value="2"/><xs:maxInclusive value="5"/>"#;
    let zahl = |s: &str| {
        if s.is_empty() {
            "$".to_string()
        } else {
            format!("IFCLENGTHMEASURE({s}.)")
        }
    };
    for (soll, unten, oben, ergebnis) in [
        (grenzen(bereich), "3", "4", Stand::Erfuellt),
        (grenzen(bereich), "", "4", Stand::Verletzt),
        (grenzen(bereich), "3", "", Stand::Verletzt),
        (grenzen(bereich), "2", "3", Stand::Verletzt),
        (grenzen(bereich), "3", "5", Stand::Erfuellt),
        (wert("3"), "2", "4", Stand::Erfuellt),
        (wert("2"), "2", "4", Stand::Erfuellt),
        (wert("2"), "2", "", Stand::Erfuellt),
        (wert("2"), "", "2", Stand::Erfuellt),
        (wert("5"), "2", "4", Stand::Verletzt),
        (wert("5"), "", "4", Stand::Verletzt),
        (wert("3"), "", "", Stand::Fehlt),
    ] {
        let d = mit_wert(
            &[M],
            &format!(
                "IFCPROPERTYBOUNDEDVALUE('Wert',$,{},{},$,$)",
                zahl(oben),
                zahl(unten)
            ),
        );
        let regel = eigenschaft(LAENGE, "Probe", "Wert", &soll);
        assert_eq!(stand(&d, &regel), ergebnis, "{unten} bis {oben}");
    }
}
#[test]
fn attribute_mit_einheit_und_namensvorgabe() {
    let mut d = Datei::neu(&[MM]);
    let id = d.naechste();
    d.zeile(format!(
        "IFCWINDOW('{}',$,'Fenster 1',$,$,$,$,'F1',1300.,1600.,.WINDOW.,.SINGLE_PANEL.,$)",
        guid(id)
    ));
    let eins = |regel: &str| {
        let e = pruefe(&d, &spezifikation("", &klasse("IFCWINDOW"), regel));
        assert_eq!(e.zeilen.len(), 1);
        e.zeilen[0].stand
    };
    // 1300 mm sind 1,3 m.
    let hoehe = |soll: &str| attribut("", &wert("OverallHeight"), &wert(soll));
    assert_eq!(eins(&hoehe("1.3")), Stand::Erfuellt);
    assert_eq!(eins(&hoehe("1300")), Stand::Verletzt);
    assert_eq!(eins(&attribut("", &wert("Description"), "")), Stand::Fehlt);
    assert_eq!(
        eins(&attribut("", &wert("Hoehe"), "")),
        Stand::NichtUnterstuetzt
    );
    // Bei mehreren passenden Namen genügt ein Attribut mit Wert.
    let namen = grenzen(r#"<xs:enumeration value="Description"/><xs:enumeration value="Tag"/>"#);
    assert_eq!(eins(&attribut("", &namen, "")), Stand::Erfuellt);
    assert_eq!(eins(&attribut("", &namen, &wert("F1"))), Stand::Erfuellt);
    assert_eq!(eins(&attribut("", &namen, &wert("F2"))), Stand::Verletzt);
}
#[test]
fn geltungsbereich_und_anzahl_der_bauteile() {
    let mut d = Datei::neu(&[M]);
    d.wand("Wand A");
    let regel = attribut("", &wert("Name"), "");
    let lauf = |anzahl: &str, klasse: &str| {
        let e = pruefe(&d, &spezifikation(anzahl, klasse, &regel));
        (e.specs[0].gesamt, e.zeilen.first().map(|z| z.stand))
    };
    let (wand, fenster) = (klasse("IFCWALL"), klasse("IFCWINDOW"));
    let optional = r#"minOccurs="0" maxOccurs="unbounded""#;
    let verboten = r#"minOccurs="0" maxOccurs="0""#;
    assert_eq!(lauf("", &wand), (Gesamt::Erfuellt, Some(Stand::Erfuellt)));
    assert_eq!(
        lauf("", &fenster),
        (Gesamt::NichtErfuellt, Some(Stand::Fehlt))
    );
    assert_eq!(lauf(optional, &fenster), (Gesamt::KeinBauteil, None));
    assert_eq!(lauf(verboten, &fenster), (Gesamt::Erfuellt, None));
    assert_eq!(
        lauf(verboten, &wand),
        (Gesamt::NichtErfuellt, Some(Stand::Verletzt))
    );
    assert_eq!(
        lauf(r#"minOccurs="2" maxOccurs="unbounded""#, &wand).0,
        Gesamt::Unvollstaendig
    );
    // Eigenschaften grenzen zusätzlich ein. Fehlen sie, gilt die Regel nicht.
    let aussen = eigenschaft(
        r#"dataType="IFCBOOLEAN""#,
        "Pset_WallCommon",
        "IsExternal",
        &wert("true"),
    );
    assert_eq!(
        lauf(optional, &format!("{wand}{aussen}")).0,
        Gesamt::KeinBauteil
    );
}
#[test]
fn unklarer_geltungsbereich_wird_am_bauteil_gezeigt() {
    let d = mit_wert(
        &[M],
        "IFCPROPERTYSINGLEVALUE('Wert',$,IFCPOWERMEASURE(100.),$)",
    );
    let geltung = format!(
        "{}{}",
        klasse("IFCWALL"),
        eigenschaft(
            r#"dataType="IFCPOWERMEASURE""#,
            "Probe",
            "Wert",
            &wert("100")
        )
    );
    let e = pruefe(
        &d,
        &spezifikation("", &geltung, &attribut("", &wert("Name"), "")),
    );
    assert_eq!(e.zeilen.len(), 1);
    assert_eq!(e.zeilen[0].stand, Stand::Ungeklaert);
    assert!(!e.zeilen[0].guid.is_empty());
    assert_eq!(e.specs[0].betroffen, 0);
    assert_eq!(e.specs[0].gesamt, Gesamt::Unvollstaendig);
}
#[test]
fn ungeeignete_klassen_werden_ausgewiesen() {
    let mut d = Datei::neu(&[M]);
    d.wand("Wand A");
    let regel = attribut("", &wert("Name"), "");
    for (name, teil) in [
        ("IFCGIBTESNICHT", "gibt es im Schema IFC4 nicht"),
        ("IFCBUILDINGELEMENT", "Oberbegriff"),
        ("IFCSIUNIT", "weder Bauteil"),
    ] {
        let e = pruefe(&d, &spezifikation("", &klasse(name), &regel));
        assert_eq!(e.specs[0].gesamt, Gesamt::Unvollstaendig, "{name}");
        assert_eq!(e.zeilen[0].stand, Stand::NichtUnterstuetzt);
        assert!(e.zeilen[0].text.contains(teil), "{}", e.zeilen[0].text);
    }
}
#[test]
fn abweichende_ifc_version_ist_ein_hinweis() {
    let mut d = Datei::neu(&[M]);
    d.wand("Wand A");
    let spec = spezifikation("", &klasse("IFCWALL"), &attribut("", &wert("Name"), ""));
    let e = pruefe(&d, &spec.replace("\"IFC4\"", "\"IFC4X3_ADD2\""));
    assert_eq!(e.specs[0].gesamt, Gesamt::Erfuellt);
    assert!(e.specs[0].hinweise[0].contains("IFC4X3_ADD2"));
    assert!(pruefe(&d, &spec).specs[0].hinweise.is_empty());
}
