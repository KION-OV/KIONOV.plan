//! Synthetische IFC- und IDS-Texte. Alle Sollwerte sind von Hand nachvollziehbar.
use super::{
    anforderung::Ids,
    modell::Modell,
    pruefung::{pruefen, Ergebnis, Gesamt, Stand},
};
use std::sync::atomic::AtomicBool;

mod bezuege;
mod einheiten;
mod lesen;
mod regeln;
mod sprung;

const M: &str = "IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)";
const MM: &str = "IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.)";

/// Kleine IFC-Datei ohne Geometrie. Zeile #1 ist das Projekt, #2 die Zuordnung
/// der Einheiten.
struct Datei {
    schema: &'static str,
    zeilen: Vec<String>,
}
fn guid(id: u32) -> String {
    format!("{id:022}")
}
impl Datei {
    fn neu(einheiten: &[&str]) -> Self {
        let verweise = (0..einheiten.len())
            .map(|i| format!("#{}", i + 3))
            .collect::<Vec<_>>()
            .join(",");
        let mut d = Self {
            schema: "IFC4",
            zeilen: Vec::new(),
        };
        d.zeile(format!("IFCPROJECT('{}',$,'Probe',$,$,$,$,$,#2)", guid(1)));
        d.zeile(format!("IFCUNITASSIGNMENT(({verweise}))"));
        for e in einheiten {
            d.zeile((*e).to_string());
        }
        d
    }
    fn naechste(&self) -> u32 {
        self.zeilen.len() as u32 + 1
    }
    fn zeile(&mut self, s: String) -> u32 {
        self.zeilen.push(s);
        self.zeilen.len() as u32
    }
    fn wand(&mut self, name: &str) -> u32 {
        let id = self.naechste();
        self.zeile(format!(
            "IFCWALL('{}',$,'{name}',$,$,$,$,$,.NOTDEFINED.)",
            guid(id)
        ))
    }
    fn liste(&mut self, zeilen: &[&str]) -> String {
        zeilen
            .iter()
            .map(|z| format!("#{}", self.zeile((*z).to_string())))
            .collect::<Vec<_>>()
            .join(",")
    }
    /// Eigenschaftssatz an einem Bauteil. Die Eigenschaften sind ganze Zeilen.
    fn satz(&mut self, objekt: u32, name: &str, eigenschaften: &[&str]) {
        let teile = self.liste(eigenschaften);
        let id = self.naechste();
        self.zeile(format!(
            "IFCPROPERTYSET('{}',$,'{name}',$,({teile}))",
            guid(id)
        ));
        self.zuordnen(objekt, id);
    }
    fn mengen(&mut self, objekt: u32, name: &str, mengen: &[&str]) {
        let teile = self.liste(mengen);
        let id = self.naechste();
        self.zeile(format!(
            "IFCELEMENTQUANTITY('{}',$,'{name}',$,$,({teile}))",
            guid(id)
        ));
        self.zuordnen(objekt, id);
    }
    fn zuordnen(&mut self, objekt: u32, satz: u32) {
        let id = self.naechste();
        self.zeile(format!(
            "IFCRELDEFINESBYPROPERTIES('{}',$,$,$,(#{objekt}),#{satz})",
            guid(id)
        ));
    }
    fn typ(&mut self, objekt: u32, typ: u32) {
        let id = self.naechste();
        self.zeile(format!(
            "IFCRELDEFINESBYTYPE('{}',$,$,$,(#{objekt}),#{typ})",
            guid(id)
        ));
    }
    fn text(&self) -> String {
        let mut s = format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('Synthetic IDS check'),'2;1');\n\
             FILE_NAME('Probe.ifc','2026-01-01T00:00:00',('Test'),('Test'),'Fixture','Offline','');\n\
             FILE_SCHEMA(('{}'));\nENDSEC;\nDATA;\n",
            self.schema
        );
        for (i, z) in self.zeilen.iter().enumerate() {
            s.push_str(&format!("#{}={z};\n", i + 1));
        }
        s.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
        s
    }
    fn modell(&self) -> Modell {
        let text = self.text();
        crate::ifc_check::read(text.as_bytes()).expect("Die Probedatei ist lesbar.");
        Modell::lesen(text.as_bytes(), &AtomicBool::new(false)).unwrap()
    }
}
/// Eine Wand mit einer Eigenschaft `Probe.Wert`.
fn mit_wert(einheiten: &[&str], eigenschaft: &str) -> Datei {
    let mut d = Datei::neu(einheiten);
    let w = d.wand("Wand A");
    d.satz(w, "Probe", &[eigenschaft]);
    d
}

fn wert(s: &str) -> String {
    format!("<ids:simpleValue>{s}</ids:simpleValue>")
}
fn grenzen(s: &str) -> String {
    format!(r#"<xs:restriction base="xs:string">{s}</xs:restriction>"#)
}
fn klasse(name: &str) -> String {
    format!(
        "<ids:entity><ids:name>{}</ids:name></ids:entity>",
        wert(name)
    )
}
/// `angaben` sind die Attribute, `soll` ist der fertige Wert oder leer.
fn eigenschaft(angaben: &str, satz: &str, name: &str, soll: &str) -> String {
    let soll = if soll.is_empty() {
        String::new()
    } else {
        format!("<ids:value>{soll}</ids:value>")
    };
    format!(
        "<ids:property {angaben}><ids:propertySet>{}</ids:propertySet><ids:baseName>{}</ids:baseName>{soll}</ids:property>",
        wert(satz),
        wert(name)
    )
}
fn attribut(angaben: &str, name: &str, soll: &str) -> String {
    let soll = if soll.is_empty() {
        String::new()
    } else {
        format!("<ids:value>{soll}</ids:value>")
    };
    format!("<ids:attribute {angaben}><ids:name>{name}</ids:name>{soll}</ids:attribute>")
}
fn spezifikation(anzahl: &str, geltung: &str, regeln: &str) -> String {
    format!(
        r#"<ids:specification name="Probe" ifcVersion="IFC4"><ids:applicability {anzahl}>{geltung}</ids:applicability><ids:requirements>{regeln}</ids:requirements></ids:specification>"#
    )
}
fn huelle(specs: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><ids:ids xmlns:ids="http://standards.buildingsmart.org/IDS" xmlns:xs="http://www.w3.org/2001/XMLSchema"><ids:info><ids:title>Probe</ids:title></ids:info><ids:specifications>{specs}</ids:specifications></ids:ids>"#
    )
}
fn lesen_ids(specs: &str) -> Ids {
    Ids::lesen(huelle(specs).as_bytes()).unwrap()
}
fn pruefe(d: &Datei, specs: &str) -> Ergebnis {
    pruefen(&lesen_ids(specs), &d.modell(), &AtomicBool::new(false)).unwrap()
}
/// Alle Wände, eine Regel, genau eine Ergebniszeile.
fn eine(d: &Datei, regel: &str) -> (Stand, String) {
    let e = pruefe(d, &spezifikation("", &klasse("IFCWALL"), regel));
    assert_eq!(e.zeilen.len(), 1, "{:?}", e.zeilen);
    (e.zeilen[0].stand, e.zeilen[0].text.clone())
}
fn stand(d: &Datei, regel: &str) -> Stand {
    eine(d, regel).0
}

#[test]
fn fuenf_zustaende_bleiben_unterscheidbar() {
    let mut d = Datei::neu(&[M]);
    let w = d.wand("Wand A");
    d.satz(
        w,
        "Probe",
        &[
            "IFCPROPERTYSINGLEVALUE('FireRating',$,IFCLABEL('R60'),$)",
            "IFCPROPERTYSINGLEVALUE('Leistung',$,IFCPOWERMEASURE(100.),$)",
        ],
    );
    let label = r#"dataType="IFCLABEL""#;
    let regeln = [
        eigenschaft(label, "Probe", "FireRating", &wert("R60")),
        eigenschaft(label, "Probe", "FireRating", &wert("R90")),
        eigenschaft(label, "Probe", "Hersteller", ""),
        r#"<ids:material cardinality="optional"/>"#.into(),
        eigenschaft(
            r#"dataType="IFCPOWERMEASURE""#,
            "Probe",
            "Leistung",
            &wert("100"),
        ),
    ]
    .concat();
    let e = pruefe(&d, &spezifikation("", &klasse("IFCWALL"), &regeln));
    for (regel, soll) in [
        Stand::Erfuellt,
        Stand::Verletzt,
        Stand::Fehlt,
        Stand::NichtUnterstuetzt,
        Stand::Ungeklaert,
    ]
    .into_iter()
    .enumerate()
    {
        let treffer = e
            .zeilen
            .iter()
            .filter(|z| z.regel == Some(regel))
            .collect::<Vec<_>>();
        assert_eq!(treffer.len(), 1);
        assert_eq!(treffer[0].stand, soll, "{}", treffer[0].text);
        assert_eq!(e.anzahl(soll), 1);
        // Nur die nicht unterstützte Regel hängt an keinem einzelnen Bauteil.
        let ort = if soll == Stand::NichtUnterstuetzt {
            String::new()
        } else {
            guid(w)
        };
        assert_eq!(treffer[0].guid, ort);
    }
    assert_eq!(e.specs[0].gesamt, Gesamt::NichtErfuellt);
    assert_eq!(e.specs[0].betroffen, 1);
}
#[test]
fn nicht_unterstuetzt_und_ungeklaert_zaehlen_nie_als_erfuellt() {
    let d = mit_wert(&[M], "IFCPROPERTYSINGLEVALUE('Wert',$,IFCLABEL('A'),$)");
    let gut = eigenschaft(r#"dataType="IFCLABEL""#, "Probe", "Wert", &wert("A"));
    let spec =
        |regeln: &str| pruefe(&d, &spezifikation("", &klasse("IFCWALL"), regeln)).specs[0].gesamt;
    assert_eq!(spec(&gut), Gesamt::Erfuellt);
    for teil in [
        r#"material cardinality="optional""#,
        "classification",
        "partOf",
        "unbekannt",
    ] {
        assert_eq!(
            spec(&format!("{gut}<ids:{teil}/>")),
            Gesamt::Unvollstaendig,
            "{teil}"
        );
    }
}
