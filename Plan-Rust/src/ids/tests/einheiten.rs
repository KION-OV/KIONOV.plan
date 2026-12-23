//! Umrechnung nach SI, Rundungstoleranz und exakte Grenzwerte.
use super::*;
use crate::ids::wert::gleich;

const LAENGE: &str = r#"dataType="IFCLENGTHMEASURE""#;

fn laenge(einheiten: &[&str], wert_ifc: &str, soll: &str) -> Stand {
    let d = mit_wert(
        einheiten,
        &format!("IFCPROPERTYSINGLEVALUE('Wert',$,IFCLENGTHMEASURE({wert_ifc}),$)"),
    );
    stand(&d, &eigenschaft(LAENGE, "Probe", "Wert", soll))
}

#[test]
fn laengen_in_m_mm_und_fuss() {
    // 2800 mm sind 2,8 m.
    assert_eq!(laenge(&[M], "2.8", &wert("2.8")), Stand::Erfuellt);
    assert_eq!(laenge(&[MM], "2800.", &wert("2.8")), Stand::Erfuellt);
    assert_eq!(laenge(&[MM], "2800.", &wert("2800")), Stand::Verletzt);
    assert_eq!(laenge(&[MM], "2.8", &wert("2.8")), Stand::Verletzt);
    // 10 ft sind 3,048 m.
    let mut d = Datei::neu(&["IFCCONVERSIONBASEDUNIT(#4,.LENGTHUNIT.,'FOOT',#5)"]);
    d.zeile("IFCDIMENSIONALEXPONENTS(1,0,0,0,0,0,0)".into());
    d.zeile("IFCMEASUREWITHUNIT(IFCLENGTHMEASURE(0.3048),#6)".into());
    d.zeile(M.into());
    let w = d.wand("Wand A");
    d.satz(
        w,
        "Probe",
        &["IFCPROPERTYSINGLEVALUE('Wert',$,IFCLENGTHMEASURE(10.),$)"],
    );
    let regel = |soll| eigenschaft(LAENGE, "Probe", "Wert", &wert(soll));
    assert_eq!(stand(&d, &regel("3.048")), Stand::Erfuellt);
    assert_eq!(stand(&d, &regel("10")), Stand::Verletzt);
}
#[test]
fn grenzwerte_gelten_ohne_toleranz_auch_nach_der_umrechnung() {
    let grenze = |art: &str| grenzen(&format!(r#"<xs:{art} value="2.8"/>"#));
    // 2800 · 0,001 ergibt als Gleitkommazahl mehr als 2,8. Geteilt wird genau.
    assert_eq!(
        laenge(&[MM], "2800.", &grenze("maxInclusive")),
        Stand::Erfuellt
    );
    assert_eq!(
        laenge(&[MM], "2800.", &grenze("minInclusive")),
        Stand::Erfuellt
    );
    assert_eq!(
        laenge(&[MM], "2800.", &grenze("maxExclusive")),
        Stand::Verletzt
    );
    assert_eq!(
        laenge(&[MM], "2800.", &grenze("minExclusive")),
        Stand::Verletzt
    );
    assert_eq!(
        laenge(&[MM], "2800.0001", &grenze("maxInclusive")),
        Stand::Verletzt
    );
}
#[test]
fn toleranz_nur_fuer_gleichheit() {
    // Zulässig sind 1000 · 1e-6 + 1e-6 = 0,001001 Abstand, der Rand zählt nicht.
    assert!(gleich(1000.001, 1000.));
    assert!(!gleich(1000.0011, 1000.));
    assert!(gleich(0.0000009, 0.));
    assert!(!gleich(0.0000011, 0.));
    assert!(gleich(-1000.001, -1000.));
}
#[test]
fn einheit_an_der_eigenschaft_geht_der_projekteinheit_vor() {
    let mut d = Datei::neu(&[MM]);
    let cm = d.zeile("IFCSIUNIT(*,.LENGTHUNIT.,.CENTI.,.METRE.)".into());
    let kg = d.zeile("IFCSIUNIT(*,.MASSUNIT.,.KILO.,.GRAM.)".into());
    let w = d.wand("Wand A");
    d.satz(
        w,
        "Probe",
        &[
            &format!("IFCPROPERTYSINGLEVALUE('Wert',$,IFCLENGTHMEASURE(280.),#{cm})"),
            &format!("IFCPROPERTYSINGLEVALUE('Falsch',$,IFCLENGTHMEASURE(280.),#{kg})"),
        ],
    );
    let regel = |name| eigenschaft(LAENGE, "Probe", name, &wert("2.8"));
    assert_eq!(stand(&d, &regel("Wert")), Stand::Erfuellt);
    // Kilogramm an einer Länge ist ein Widerspruch in der Datei.
    assert_eq!(stand(&d, &regel("Falsch")), Stand::Ungeklaert);
}
#[test]
fn flaeche_temperatur_kraft_und_waermedurchgang() {
    let fall = |einheiten: &[&str], typ: &str, ist: &str, soll: &str| {
        let d = mit_wert(
            einheiten,
            &format!("IFCPROPERTYSINGLEVALUE('Wert',$,{typ}({ist}),$)"),
        );
        let regel = eigenschaft(
            &format!(r#"dataType="{typ}""#),
            "Probe",
            "Wert",
            &wert(soll),
        );
        stand(&d, &regel)
    };
    // 1 000 000 mm² sind 1 m². Der Vorsatz gilt im Quadrat.
    let mm2 = "IFCSIUNIT(*,.AREAUNIT.,.MILLI.,.SQUARE_METRE.)";
    assert_eq!(
        fall(&[M, mm2], "IFCAREAMEASURE", "1000000.", "1"),
        Stand::Erfuellt
    );
    // 20 °C sind 293,15 K.
    let grad = "IFCSIUNIT(*,.THERMODYNAMICTEMPERATUREUNIT.,$,.DEGREE_CELSIUS.)";
    let temperatur = "IFCTHERMODYNAMICTEMPERATUREMEASURE";
    assert_eq!(
        fall(&[M, grad], temperatur, "20.", "293.15"),
        Stand::Erfuellt
    );
    assert_eq!(fall(&[M, grad], temperatur, "20.", "20"), Stand::Verletzt);
    // 1,5 kN sind 1500 N.
    let kn = "IFCSIUNIT(*,.FORCEUNIT.,.KILO.,.NEWTON.)";
    assert_eq!(
        fall(&[M, kn], "IFCFORCEMEASURE", "1.5", "1500"),
        Stand::Erfuellt
    );
    // Ein Verhältnis hat keine Einheit und braucht keine Angabe im Projekt.
    assert_eq!(
        fall(&[M], "IFCRATIOMEASURE", "0.25", "0.25"),
        Stand::Erfuellt
    );

    // W/(m²·K) aus drei Teilen. 0,2 bleibt 0,2.
    let mut d = Datei::neu(&[M, "IFCDERIVEDUNIT((#5,#6,#7),.THERMALTRANSMITTANCEUNIT.,$)"]);
    d.zeile("IFCDERIVEDUNITELEMENT(#8,1)".into());
    d.zeile("IFCDERIVEDUNITELEMENT(#9,-1)".into());
    d.zeile("IFCDERIVEDUNITELEMENT(#10,-1)".into());
    d.zeile("IFCSIUNIT(*,.POWERUNIT.,$,.WATT.)".into());
    d.zeile("IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.)".into());
    d.zeile("IFCSIUNIT(*,.THERMODYNAMICTEMPERATUREUNIT.,$,.KELVIN.)".into());
    let w = d.wand("Wand A");
    let typ = "IFCTHERMALTRANSMITTANCEMEASURE";
    d.satz(
        w,
        "Probe",
        &[&format!("IFCPROPERTYSINGLEVALUE('U',$,{typ}(0.2),$)")],
    );
    let regel = |soll: &str| {
        let soll = grenzen(&format!(r#"<xs:maxInclusive value="{soll}"/>"#));
        eigenschaft(&format!(r#"dataType="{typ}""#), "Probe", "U", &soll)
    };
    assert_eq!(stand(&d, &regel("0.2")), Stand::Erfuellt);
    assert_eq!(stand(&d, &regel("0.19")), Stand::Verletzt);
}
#[test]
fn fehlende_oder_doppelte_einheit_bleibt_ungeklaert() {
    let kraft = "IFCPROPERTYSINGLEVALUE('Wert',$,IFCFORCEMEASURE(1500.),$)";
    let typ = r#"dataType="IFCFORCEMEASURE""#;
    let mit_soll = eigenschaft(typ, "Probe", "Wert", &wert("1500"));
    let n = "IFCSIUNIT(*,.FORCEUNIT.,$,.NEWTON.)";
    let kn = "IFCSIUNIT(*,.FORCEUNIT.,.KILO.,.NEWTON.)";
    let (ist, text) = eine(&mit_wert(&[M], kraft), &mit_soll);
    assert_eq!(ist, Stand::Ungeklaert);
    assert!(text.contains("FORCEUNIT"), "{text}");
    assert_eq!(stand(&mit_wert(&[M, n], kraft), &mit_soll), Stand::Erfuellt);
    assert_eq!(
        stand(&mit_wert(&[M, n, kn], kraft), &mit_soll),
        Stand::Ungeklaert
    );
    // Ist nur der Wert gefordert, spielt die offene Einheit keine Rolle.
    let ohne_soll = eigenschaft(typ, "Probe", "Wert", "");
    assert_eq!(stand(&mit_wert(&[M], kraft), &ohne_soll), Stand::Erfuellt);
}
#[test]
fn verschachtelte_einheit_ohne_ende_wird_abgewiesen() {
    // Die Umrechnung verweist auf sich selbst.
    let mut d = Datei::neu(&[M, "IFCCONVERSIONBASEDUNIT(#5,.FORCEUNIT.,'KREIS',#6)"]);
    d.zeile("IFCDIMENSIONALEXPONENTS(1,1,-2,0,0,0,0)".into());
    d.zeile("IFCMEASUREWITHUNIT(IFCFORCEMEASURE(2.),#4)".into());
    let w = d.wand("Wand A");
    d.satz(
        w,
        "Probe",
        &["IFCPROPERTYSINGLEVALUE('Wert',$,IFCFORCEMEASURE(1.),$)"],
    );
    let regel = eigenschaft(r#"dataType="IFCFORCEMEASURE""#, "Probe", "Wert", &wert("1"));
    assert_eq!(stand(&d, &regel), Stand::Ungeklaert);
}
#[test]
fn mengen_tragen_ihren_datentyp_in_der_klasse() {
    let mut d = Datei::neu(&[
        MM,
        "IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.)",
        "IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.)",
    ]);
    let w = d.wand("Wand A");
    d.mengen(
        w,
        "Qto_WallBaseQuantities",
        &[
            "IFCQUANTITYLENGTH('Length',$,$,6000.,$)",
            "IFCQUANTITYAREA('NetSideArea',$,$,14.72,$)",
            "IFCQUANTITYCOUNT('Oeffnungen',$,$,2.,$)",
        ],
    );
    let regel = |typ: &str, name: &str, soll: &str| {
        eigenschaft(
            &format!(r#"dataType="{typ}""#),
            "Qto_WallBaseQuantities",
            name,
            &wert(soll),
        )
    };
    // 6000 mm sind 6 m.
    assert_eq!(
        stand(&d, &regel("IFCLENGTHMEASURE", "Length", "6")),
        Stand::Erfuellt
    );
    // 6 m · 2,8 m abzüglich 1,6 m · 1,3 m sind 14,72 m².
    assert_eq!(
        stand(&d, &regel("IFCAREAMEASURE", "NetSideArea", "14.72")),
        Stand::Erfuellt
    );
    assert_eq!(
        stand(&d, &regel("IFCCOUNTMEASURE", "Oeffnungen", "2")),
        Stand::Erfuellt
    );
    // Eine Menge der falschen Art zählt nicht.
    let (ist, text) = eine(&d, &regel("IFCVOLUMEMEASURE", "NetSideArea", "14.72"));
    assert_eq!(ist, Stand::Verletzt);
    assert!(text.contains("IFCAREAMEASURE"), "{text}");
}
