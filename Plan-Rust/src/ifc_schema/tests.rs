//! IFC-09 · Abdeckungstabelle gegen Schemaregister, Export und Bericht.
use super::{
    austausch::Austausch,
    bericht,
    pruefmodell::modell,
    tabelle::{zeile, Umfang, ABDECKUNG},
    Schema,
};
use ifc_lite_core::{entity_info_for_schema, is_subtype_of_for_schema};
use std::collections::BTreeSet;

fn datei(schema: &str, zeilen: &str) -> String {
    format!(
        "ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('Fremddatei'),'2;1');
FILE_NAME('Fremd.ifc','2026-01-01T12:00:00',('Test'),('Test'),'Test','Test','');
FILE_SCHEMA(('{schema}'));
ENDSEC;
DATA;
#1=IFCPROJECT('0000000000000000000001',$,'Fremd',$,$,$,$,$,$);
{zeilen}
ENDSEC;
END-ISO-10303-21;"
    )
}
fn hat(zeilen: &[String], text: &str) -> bool {
    zeilen.iter().any(|l| l.contains(text))
}

#[test]
fn tabelle_passt_zum_schemaregister() {
    let mut namen = BTreeSet::new();
    for z in ABDECKUNG {
        assert!(namen.insert(z.klasse), "{} steht doppelt", z.klasse);
        assert!(
            !z.hinweis.is_empty() && !z.hinweis.contains('|'),
            "{}",
            z.klasse
        );
        for s in Schema::ALLE {
            let bekannt = entity_info_for_schema(s.kennung(), z.klasse).is_some();
            for stand in [z.schreiben[s.spalte()], z.lesen[s.spalte()]] {
                assert_eq!(
                    stand != Umfang::Fehlt,
                    bekannt,
                    "{} {}",
                    s.titel(),
                    z.klasse
                );
            }
        }
    }
}

#[test]
fn export_schreibt_nur_eingestufte_klassen() {
    let (doc, book, meta) = modell();
    // Zusätzlich ein Haus mit Treppe, Türen, Dach und freien Formen.
    let (gross, buch) = crate::wohnhaus::project().unwrap();
    // Nur das Prüfmodell hat Wandaufbauten, die Wände im Haus sind ungeschichtet.
    for (d, b, m, schichten) in [
        (&doc, &book, &meta, true),
        (&gross, &buch, &buch.meta, false),
    ] {
        assert_eq!(!b.walls.is_empty(), schichten);
        for s in Schema::ALLE {
            let (text, _) = crate::ifc_check::checked_schema(d, b, m, s).unwrap();
            let a = Austausch::lesen(text.as_bytes());
            assert_eq!(a.kennung, s.kennung());
            for klasse in a.klassen.keys() {
                let z = zeile(klasse).unwrap_or_else(|| panic!("{klasse} ohne Einstufung"));
                let stand = z.schreiben[s.spalte()];
                assert!(
                    matches!(stand, Umfang::Voll | Umfang::Teil),
                    "{} {klasse} ist als „{}“ geführt",
                    s.titel(),
                    stand.text()
                );
            }
            let abdeckung = a.abschnitte()[4].1;
            assert!(abdeckung[0].ends_with("· 0 unbekannt"), "{}", abdeckung[0]);
            assert!(!hat(abdeckung, "ohne eigene Einstufung"));
            // Schichten werden geschrieben, beim Lesen aber nur teilweise übernommen.
            assert_eq!(
                hat(abdeckung, "IFCMATERIALLAYERSET ·"),
                schichten,
                "{}: {abdeckung:?}",
                s.titel()
            );
        }
    }
}

#[test]
fn kennungen_der_schemata() {
    for s in Schema::ALLE {
        assert_eq!(Schema::aus_kennung(s.kennung()), Some(s));
        assert!(is_subtype_of_for_schema(
            s.kennung(),
            "IFCWALL",
            "IfcProduct"
        ));
    }
    assert_eq!(Schema::aus_kennung("ifc4_add2_tc1"), Some(Schema::Ifc4));
    assert_eq!(Schema::aus_kennung("IFC2X3"), None);
    assert_eq!(Schema::aus_kennung("IFC4X1"), None);
}

#[test]
fn fremddatei_nennt_jede_nicht_ausgewertete_angabe() {
    let a = Austausch::lesen(
        datei(
            "IFC4X3_ADD2",
            "#2=IFCSITE('0000000000000000000002',$,'Feld',$,$,$,$,$,.ELEMENT.,(46,30,0,0),(11,21,0,0),262.5,$,$);
#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,$,$);
#4=IFCPROJECTEDCRS('EPSG:25832',$,'ETRS89','DHHN2016','UTM','32N',$);
#5=IFCRIGIDOPERATION(#3,#4,IFCLENGTHMEASURE(500.),IFCLENGTHMEASURE(700.),12.);
#6=IFCDOORTYPE('0000000000000000000006',$,'T90',$,$,$,$,$,$,.DOOR.,.NOTDEFINED.,$,$);
#7=IFCDISTRIBUTIONPORT('0000000000000000000007',$,'Port',$,$,$,$,.SOURCE.,.PIPE.,.WATERSUPPLY.);
#8=IFCPHANTASIE(1);
#9=IFCDOOR('0000000000000000000007',$,'Doppelt',$,$,$,$,$,2.1,0.9,.DOOR.,.NOTDEFINED.,$);
#10=IFCDOOR('kurz',$,'Ungueltig',$,$,$,$,$,2.1,0.9,.DOOR.,.NOTDEFINED.,$);
#11=IFCMATERIAL('Beton',$,$);
#12=IFCTENDON('0000000000000000000012',$,'Spannglied',$,$,$,$,$,$,$,$,$,$,$,$,$,$);",
        )
        .as_bytes(),
    );
    let [geo, typen, _, kennungen, abdeckung] = a.abschnitte().map(|(_, l)| l);
    assert!(
        hat(geo, "Breite 46,5° · Länge 11,35° · Höhe 262,5"),
        "{geo:?}"
    );
    assert!(hat(
        geo,
        "IFCRIGIDOPERATION · EPSG:25832 · DHHN2016 · Ursprung 500 / 700 / 12"
    ));
    assert!(hat(geo, "Datum ETRS89 · Abbildung UTM · Zone 32N"));
    assert_eq!(a.bezuege[0].abbilden([1., 2., 3.]), [501., 702., 15.]);
    assert!(hat(
        typen,
        "IFCDOORTYPE T90 (0000000000000000000006) · 0 Bauteile"
    ));
    assert!(hat(
        kennungen,
        "#9 IFCDOOR · GlobalId 0000000000000000000007 kommt mehrfach vor"
    ));
    assert!(hat(kennungen, "#10 IFCDOOR · GlobalId „kurz“ ist ungültig"));
    assert!(hat(
        abdeckung,
        "IFCPHANTASIE · 1 · in IFC4X3_ADD2 unbekannt"
    ));
    assert!(hat(
        abdeckung,
        "IFCDISTRIBUTIONPORT · 1 · nicht ausgewertet"
    ));
    assert!(hat(abdeckung, "IFCMATERIAL · 1 · teilweise")); // IFC-10
    // IfcTendon hat keine Zeile, ist aber ein Bauteil und wird genannt.
    assert!(hat(abdeckung, "IFCTENDON · 1 · ohne eigene Einstufung"));
}

#[test]
fn widerspruechlicher_kartenbezug_wird_nicht_uebernommen() {
    for (wert, grund) in [
        ("500.,700.,12.,1.,0.,0.", "Achse oder Faktor ungültig"),
        ("500.,700.,12.,0.,0.,1.", "Achse oder Faktor ungültig"),
        ("$,700.,12.,1.,0.,1.", "Verschiebung unvollständig"),
    ] {
        let a = Austausch::lesen(
            datei(
                "IFC4",
                &format!(
                    "#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,$,$);
#4=IFCPROJECTEDCRS('EPSG:25832',$,$,$,$,$,$);
#5=IFCMAPCONVERSION(#3,#4,{wert});"
                ),
            )
            .as_bytes(),
        );
        assert!(a.bezuege.is_empty());
        assert!(hat(a.abschnitte()[0].1, grund), "{:?}", a.abschnitte()[0]);
    }
}

#[test]
fn andere_schemata_bleiben_ohne_einstufung() {
    let a = Austausch::lesen(datei("IFC2X3", "").as_bytes());
    let abdeckung = a.abschnitte()[4].1;
    assert!(abdeckung[0].starts_with("Für IFC2X3 gibt es keine eigene Abdeckungstabelle"));
}

/// Der Bericht enthält die Tabellen wortgleich. Bei einer Abweichung den
/// Abschnitt aus `bericht` neu übernehmen.
#[test]
fn bericht_stimmt_mit_den_tabellen_ueberein() {
    let datei = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/Test/IFC-09/Schemata.md"
    ))
    .replace("\r\n", "\n");
    for teil in [bericht::summen(), bericht::inhalte(), bericht::klassen()] {
        assert!(datei.contains(teil.trim()), "Bericht weicht ab:\n{teil}");
    }
}

#[test]
fn begleitbericht_nennt_beide_schemata() {
    let (doc, mut book, meta) = modell();
    let ohne = bericht::export(&doc, &book, &meta);
    assert_eq!(ohne.matches("Keine bekannte Auslassung.").count(), 2);
    book.coordinates = Some(super::pruefmodell::bezug(0.9996));
    let mit = bericht::export(&doc, &book, &meta);
    assert_eq!(mit.matches("- Horizontaler Kartenfaktor").count(), 1);
    assert_eq!(mit.matches("Keine bekannte Auslassung.").count(), 1);
}
