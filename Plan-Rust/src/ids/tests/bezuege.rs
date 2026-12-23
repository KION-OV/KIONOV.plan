//! Material, Klassifikation und Zugehörigkeit zu einem Ganzen (`partOf`).
use super::*;
use crate::{detail::Book, gebaeude::House, kern::Kind};

impl Datei {
    /// Beziehung mit fünfter und sechster Angabe, zum Beispiel `#4` und `(#5)`.
    fn beziehung(&mut self, klasse: &str, a: &str, b: &str) {
        let id = self.naechste();
        self.zeile(format!("{klasse}('{}',$,$,$,{a},{b})", guid(id)));
    }
    fn material(&mut self, objekt: u32, material: u32) {
        self.beziehung(
            "IFCRELASSOCIATESMATERIAL",
            &format!("(#{objekt})"),
            &format!("#{material}"),
        );
    }
    fn einordnen(&mut self, objekt: u32, klassifikation: u32) {
        self.beziehung(
            "IFCRELASSOCIATESCLASSIFICATION",
            &format!("(#{objekt})"),
            &format!("#{klassifikation}"),
        );
    }
    /// `ganzes` besteht aus `teil`.
    fn zusammensetzen(&mut self, ganzes: u32, teil: u32) {
        self.beziehung(
            "IFCRELAGGREGATES",
            &format!("#{ganzes}"),
            &format!("(#{teil})"),
        );
    }
    /// Objekt mit den Angaben nach dem Namen.
    fn objekt(&mut self, klasse: &str, name: &str, rest: &str) -> u32 {
        let id = self.naechste();
        self.zeile(format!("{klasse}('{}',$,'{name}',{rest})", guid(id)))
    }
    fn wandtyp(&mut self) -> u32 {
        self.objekt("IFCWALLTYPE", "Typ A", "$,$,$,$,$,$,.STANDARD.")
    }
    fn raum(&mut self, art: &str) -> u32 {
        self.objekt("IFCSPACE", "Raum", art)
    }
}
const RAUM: &str = "$,$,$,$,$,.ELEMENT.,.INTERNAL.,$";

fn material(angaben: &str, soll: &str) -> String {
    if soll.is_empty() {
        return format!("<ids:material {angaben}/>");
    }
    format!(
        "<ids:material {angaben}><ids:value>{}</ids:value></ids:material>",
        wert(soll)
    )
}
fn einordnung(angaben: &str, system: &str, code: &str) -> String {
    let code = if code.is_empty() {
        String::new()
    } else {
        format!("<ids:value>{}</ids:value>", wert(code))
    };
    format!(
        "<ids:classification {angaben}>{code}<ids:system>{}</ids:system></ids:classification>",
        wert(system)
    )
}
fn teil_von(angaben: &str, name: &str) -> String {
    format!("<ids:partOf {angaben}>{}</ids:partOf>", klasse(name))
}
const OPTIONAL: &str = r#"cardinality="optional""#;
const VERBOTEN: &str = r#"cardinality="prohibited""#;

/// Eine Wand (#4) mit einem Material. Die letzte Zeile ist das zugeordnete.
fn mit_material(zeilen: &[&str]) -> Datei {
    let mut d = Datei::neu(&[M]);
    let w = d.wand("Wand A");
    assert_eq!(w, 4);
    d.liste(zeilen);
    let letzte = d.naechste() - 1;
    d.material(w, letzte);
    d
}
#[test]
fn material_in_jedem_aufbau() {
    let faelle: [(&[&str], &[&str]); 5] = [
        (
            &["IFCMATERIAL('Beton',$,'concrete')"],
            &["Beton", "concrete"],
        ),
        (
            &["IFCMATERIAL('Beton',$,$)", "IFCMATERIALLIST((#5))"],
            &["Beton"],
        ),
        (
            &[
                "IFCMATERIAL('Beton',$,'concrete')",
                "IFCMATERIALLAYER(#5,0.2,$,'Kern',$,'tragend',$)",
                "IFCMATERIALLAYERSET((#6),'Aussenwand',$)",
                "IFCMATERIALLAYERSETUSAGE(#7,.AXIS2.,.POSITIVE.,0.,$)",
            ],
            &["Beton", "concrete", "Kern", "tragend", "Aussenwand"],
        ),
        (
            &[
                "IFCMATERIAL('S355',$,'steel')",
                "IFCRECTANGLEPROFILEDEF(.AREA.,$,$,0.1,0.2)",
                "IFCMATERIALPROFILE('Gurt',$,#5,#6,$,'Riegel')",
                "IFCMATERIALPROFILESET('Rahmen',$,(#7),$)",
                "IFCMATERIALPROFILESETUSAGE(#8,$,$)",
            ],
            &["S355", "steel", "Gurt", "Riegel", "Rahmen"],
        ),
        (
            &[
                "IFCMATERIAL('Holz',$,'wood')",
                "IFCMATERIALCONSTITUENT('Rahmen',$,#5,$,'Profil')",
                "IFCMATERIALCONSTITUENTSET('Fenster',$,(#6))",
            ],
            &["Holz", "wood", "Rahmen", "Profil", "Fenster"],
        ),
    ];
    for (zeilen, namen) in faelle {
        let d = mit_material(zeilen);
        assert_eq!(stand(&d, &material("", "")), Stand::Erfuellt);
        assert_eq!(stand(&d, &material(VERBOTEN, "")), Stand::Verletzt);
        for name in namen {
            assert_eq!(stand(&d, &material("", name)), Stand::Erfuellt, "{name}");
            assert_eq!(stand(&d, &material(OPTIONAL, name)), Stand::Erfuellt);
            assert_eq!(stand(&d, &material(VERBOTEN, name)), Stand::Verletzt);
        }
        // Groß- und Kleinschreibung zählt.
        for name in ["Glas", "beton", "Beto"] {
            assert_eq!(stand(&d, &material("", name)), Stand::Verletzt, "{name}");
            assert_eq!(stand(&d, &material(OPTIONAL, name)), Stand::Verletzt);
            assert_eq!(stand(&d, &material(VERBOTEN, name)), Stand::Erfuellt);
        }
    }
}
#[test]
fn material_fehlt_oder_ist_nicht_lesbar() {
    let mut ohne = Datei::neu(&[M]);
    ohne.wand("Wand A");
    assert_eq!(stand(&ohne, &material("", "")), Stand::Fehlt);
    assert_eq!(stand(&ohne, &material("", "Beton")), Stand::Fehlt);
    assert_eq!(stand(&ohne, &material(OPTIONAL, "Beton")), Stand::Erfuellt);
    assert_eq!(stand(&ohne, &material(VERBOTEN, "")), Stand::Erfuellt);
    // Bestandteile ohne Inhalt sind ein Material, erfüllen aber keinen Wert.
    let leer = mit_material(&["IFCMATERIALCONSTITUENTSET($,$,$)"]);
    assert_eq!(stand(&leer, &material("", "")), Stand::Erfuellt);
    assert_eq!(stand(&leer, &material("", "Beton")), Stand::Verletzt);
    // Die Einheit #3 ist kein Material. Nichts davon darf als erfüllt gelten.
    let mut fremd = Datei::neu(&[M]);
    let w = fremd.wand("Wand A");
    fremd.material(w, 3);
    for angaben in ["", VERBOTEN] {
        for soll in ["", "Beton"] {
            let regel = material(angaben, soll);
            assert_eq!(stand(&fremd, &regel), Stand::Ungeklaert, "{regel}");
        }
    }
    // Eine Liste, die sich selbst enthält, endet.
    let kreis = mit_material(&["IFCMATERIALLIST((#5))"]);
    assert_eq!(stand(&kreis, &material("", "Beton")), Stand::Verletzt);
}
#[test]
fn material_vom_typ_und_eigenes_material() {
    let mut d = Datei::neu(&[M]);
    let w = d.wand("Wand A");
    let t = d.wandtyp();
    d.typ(w, t);
    let holz = d.zeile("IFCMATERIAL('Holz',$,$)".into());
    d.material(t, holz);
    assert_eq!(stand(&d, &material("", "Holz")), Stand::Erfuellt);
    let beton = d.zeile("IFCMATERIAL('Beton',$,$)".into());
    d.material(w, beton);
    assert_eq!(stand(&d, &material("", "Beton")), Stand::Erfuellt);
    assert_eq!(stand(&d, &material("", "Holz")), Stand::Verletzt);
}

#[test]
fn klassifikation_mit_system_und_code() {
    let mut d = Datei::neu(&[M]);
    let w = d.wand("Wand A");
    let system = d.zeile("IFCCLASSIFICATION($,$,$,'Raumbuch',$,$,$)".into());
    let oben = d.zeile(format!(
        "IFCCLASSIFICATIONREFERENCE($,'20',$,#{system},$,$)"
    ));
    let unten = d.zeile(format!(
        "IFCCLASSIFICATIONREFERENCE($,'20.4','Trennwand',#{oben},$,$)"
    ));
    d.einordnen(w, unten);
    let pruefe =
        |angaben: &str, system: &str, code: &str| stand(&d, &einordnung(angaben, system, code));
    assert_eq!(pruefe("", "Raumbuch", ""), Stand::Erfuellt);
    // Der eigene Code und jede Obergruppe zählen, nicht aber der Name.
    assert_eq!(pruefe("", "Raumbuch", "20.4"), Stand::Erfuellt);
    assert_eq!(pruefe("", "Raumbuch", "20"), Stand::Erfuellt);
    assert_eq!(pruefe("", "Raumbuch", "Trennwand"), Stand::Verletzt);
    assert_eq!(pruefe("", "Raumbuch", "30"), Stand::Verletzt);
    assert_eq!(pruefe("", "raumbuch", ""), Stand::Fehlt);
    assert_eq!(pruefe("", "Anderes", "20"), Stand::Fehlt);
    assert_eq!(pruefe(OPTIONAL, "Raumbuch", "30"), Stand::Verletzt);
    assert_eq!(pruefe(OPTIONAL, "Anderes", "30"), Stand::Erfuellt);
    assert_eq!(pruefe(VERBOTEN, "Raumbuch", ""), Stand::Verletzt);
    assert_eq!(pruefe(VERBOTEN, "Raumbuch", "20"), Stand::Verletzt);
    assert_eq!(pruefe(VERBOTEN, "Raumbuch", "30"), Stand::Erfuellt);
    assert_eq!(pruefe(VERBOTEN, "Anderes", ""), Stand::Erfuellt);
    let muster = format!(
        "<ids:classification><ids:system>{}</ids:system></ids:classification>",
        grenzen(r#"<xs:pattern value="Raum.*"/>"#)
    );
    assert_eq!(stand(&d, &muster), Stand::Erfuellt);
}
#[test]
fn klassifikation_unmittelbar_ohne_system_oder_nicht_lesbar() {
    let mit = |zeile: &str| {
        let mut d = Datei::neu(&[M]);
        let w = d.wand("Wand A");
        let k = d.zeile(zeile.into());
        d.einordnen(w, k);
        d
    };
    // Zugeordnet ist das System selbst, also ohne Code.
    let direkt = mit("IFCCLASSIFICATION($,$,$,'Raumbuch',$,$,$)");
    let probe = |d: &Datei, a: &str, code: &str| stand(d, &einordnung(a, "Raumbuch", code));
    assert_eq!(probe(&direkt, "", ""), Stand::Erfuellt);
    assert_eq!(probe(&direkt, "", "20"), Stand::Fehlt);
    assert_eq!(probe(&direkt, OPTIONAL, "20"), Stand::Verletzt);
    assert_eq!(probe(&direkt, VERBOTEN, "20"), Stand::Erfuellt);
    // Ohne Systemnamen bleibt offen, ob das verbotene System gemeint ist.
    for zeile in [
        "IFCCLASSIFICATION($,$,$,'',$,$,$)",
        "IFCCLASSIFICATIONREFERENCE($,'20',$,$,$,$)",
    ] {
        let d = mit(zeile);
        assert_eq!(probe(&d, "", "20"), Stand::Fehlt, "{zeile}");
        assert_eq!(probe(&d, OPTIONAL, "20"), Stand::Verletzt, "{zeile}");
        assert_eq!(probe(&d, VERBOTEN, ""), Stand::Ungeklaert, "{zeile}");
    }
    // Obergruppen im Kreis und ein Ziel, das keine Klassifikation ist.
    for zeile in [
        "IFCCLASSIFICATIONREFERENCE($,'20',$,#5,$,$)",
        "IFCCLASSIFICATIONREFERENCE($,'20',$,#3,$,$)",
    ] {
        let d = mit(zeile);
        for angaben in ["", OPTIONAL, VERBOTEN] {
            assert_eq!(probe(&d, angaben, "20"), Stand::Ungeklaert, "{zeile}");
        }
    }
    let mut ohne = Datei::neu(&[M]);
    ohne.wand("Wand A");
    assert_eq!(probe(&ohne, "", ""), Stand::Fehlt);
    assert_eq!(probe(&ohne, OPTIONAL, "20"), Stand::Erfuellt);
    assert_eq!(probe(&ohne, VERBOTEN, ""), Stand::Erfuellt);
}
#[test]
fn klassifikation_vom_typ_gilt_je_system() {
    let mut d = Datei::neu(&[M]);
    let w = d.wand("Wand A");
    let t = d.wandtyp();
    d.typ(w, t);
    let mut code = |objekt: u32, system: u32, code: &str| {
        let k = d.zeile(format!(
            "IFCCLASSIFICATIONREFERENCE($,'{code}',$,#{system},$,$)"
        ));
        d.einordnen(objekt, k);
    };
    // Die beiden Systeme folgen nach den drei Zuordnungen.
    let (a, b) = (t + 2 + 6, t + 2 + 7);
    code(w, a, "11");
    code(t, a, "22");
    code(t, b, "X");
    assert_eq!(d.zeile("IFCCLASSIFICATION($,$,$,'A',$,$,$)".into()), a);
    assert_eq!(d.zeile("IFCCLASSIFICATION($,$,$,'B',$,$,$)".into()), b);
    for (system, code, soll) in [
        ("A", "11", Stand::Erfuellt),
        ("A", "22", Stand::Verletzt),
        ("B", "X", Stand::Erfuellt),
        // System und Code müssen zur selben Zuordnung gehören.
        ("B", "11", Stand::Verletzt),
        ("A", "X", Stand::Verletzt),
    ] {
        let ist = stand(&d, &einordnung("", system, code));
        assert_eq!(ist, soll, "{system} {code}");
    }
}
#[test]
fn klassifikation_in_ifc2x3() {
    let mut d = Datei::neu(&[M]);
    d.schema = "IFC2X3";
    let w = d.wand("Wand A");
    let system = d.zeile("IFCCLASSIFICATION('Quelle','1',$,'Raumbuch')".into());
    let k = d.zeile(format!("IFCCLASSIFICATIONREFERENCE($,'20.4',$,#{system})"));
    d.einordnen(w, k);
    let regel = einordnung("", "Raumbuch", "20.4");
    assert_eq!(stand(&d, &regel), Stand::Erfuellt);
    // Diese Form kennt nur IFC2X3. Ihr Inhalt wird nicht ausgewertet.
    let mut d = Datei::neu(&[M]);
    d.schema = "IFC2X3";
    let w = d.wand("Wand A");
    let facette = d.zeile("IFCCLASSIFICATIONNOTATIONFACET('20')".into());
    let k = d.zeile(format!("IFCCLASSIFICATIONNOTATION((#{facette}))"));
    d.einordnen(w, k);
    assert_eq!(stand(&d, &regel), Stand::Ungeklaert);
}

#[test]
fn teil_eines_ganzen_ueber_mehrere_stufen() {
    let mut d = Datei::neu(&[M]);
    let w = d.wand("Wand A");
    let gruppe = d.objekt("IFCELEMENTASSEMBLY", "Modul", "$,$,$,$,$,$,.USERDEFINED.");
    let raum = d.raum(RAUM);
    let haus = d.objekt("IFCBUILDING", "Haus", "$,$,$,$,$,$,$,$,$");
    d.zusammensetzen(gruppe, w);
    d.beziehung(
        "IFCRELCONTAINEDINSPATIALSTRUCTURE",
        &format!("(#{gruppe})"),
        &format!("#{raum}"),
    );
    d.zusammensetzen(haus, raum);
    let teile = r#"relation="IFCRELAGGREGATES""#;
    let ort = r#"relation="IFCRELCONTAINEDINSPATIALSTRUCTURE""#;
    for (angaben, name, soll) in [
        ("", "IFCELEMENTASSEMBLY", Stand::Erfuellt),
        ("", "IFCSPACE", Stand::Erfuellt),
        ("", "IFCBUILDING", Stand::Erfuellt),
        ("", "IFCSITE", Stand::Verletzt),
        (teile, "IFCELEMENTASSEMBLY", Stand::Erfuellt),
        // Die Kette muss durchgehend aus der genannten Beziehung bestehen.
        (teile, "IFCBUILDING", Stand::Verletzt),
        (ort, "IFCSPACE", Stand::Fehlt),
    ] {
        let regel = teil_von(angaben, name);
        assert_eq!(stand(&d, &regel), soll, "{regel}");
        let gegenteil = if soll == Stand::Erfuellt {
            Stand::Verletzt
        } else {
            Stand::Erfuellt
        };
        let regel = teil_von(&format!("{VERBOTEN} {angaben}"), name);
        assert_eq!(stand(&d, &regel), gegenteil, "{regel}");
    }
    // Das Ganze ist nicht Teil seiner Teile.
    let regel = teil_von("", "IFCWALL");
    let e = pruefe(
        &d,
        &spezifikation("", &klasse("IFCELEMENTASSEMBLY"), &regel),
    );
    assert_eq!(e.zeilen[0].stand, Stand::Verletzt);
    // Als Geltungsbereich grenzt die Beziehung die Bauteile ein.
    let geltung = |name: &str| format!("{}{}", klasse("IFCWALL"), teil_von("", name));
    for (name, betroffen) in [("IFCSPACE", 1), ("IFCSITE", 0)] {
        let spec = spezifikation(r#"minOccurs="0""#, &geltung(name), &material("", ""));
        assert_eq!(pruefe(&d, &spec).specs[0].betroffen, betroffen, "{name}");
    }
}
#[test]
fn jede_beziehung_zu_einem_ganzen() {
    let mut d = Datei::neu(&[M]);
    let w = d.wand("Wand A");
    let zone = d.objekt("IFCZONE", "Zone", "$,$,$");
    let traeger = d.objekt("IFCBEAM", "Riegel", "$,$,$,$,$,.BEAM.");
    let platte = d.objekt("IFCSLAB", "Platte", "$,$,$,$,$,.FLOOR.");
    let loch = d.objekt("IFCOPENINGELEMENT", "Loch", "$,$,$,$,$,.OPENING.");
    let id = d.naechste();
    d.zeile(format!(
        "IFCRELASSIGNSTOGROUP('{}',$,$,$,(#{w}),$,#{zone})",
        guid(id)
    ));
    d.beziehung("IFCRELNESTS", &format!("#{traeger}"), &format!("(#{w})"));
    d.beziehung(
        "IFCRELVOIDSELEMENT",
        &format!("#{platte}"),
        &format!("#{loch}"),
    );
    d.beziehung("IFCRELFILLSELEMENT", &format!("#{loch}"), &format!("#{w}"));
    let wege = [
        ("IFCRELASSIGNSTOGROUP", "IFCZONE"),
        ("IFCRELNESTS", "IFCBEAM"),
        ("IFCRELVOIDSELEMENT IFCRELFILLSELEMENT", "IFCSLAB"),
    ];
    for (weg, _) in wege {
        for (eigener, name) in wege {
            let regel = teil_von(&format!(r#"relation="{weg}""#), name);
            let soll = if weg == eigener {
                Stand::Erfuellt
            } else {
                Stand::Verletzt
            };
            assert_eq!(stand(&d, &regel), soll, "{regel}");
        }
    }
    for (_, name) in wege {
        assert_eq!(stand(&d, &teil_von("", name)), Stand::Erfuellt, "{name}");
    }
}
#[test]
fn typ_des_ganzen_kreise_und_unbrauchbare_klassen() {
    let mut d = Datei::neu(&[M]);
    let w = d.wand("Wand A");
    let raum = d.raum("$,'Bad',$,$,$,.ELEMENT.,.USERDEFINED.,$");
    d.beziehung(
        "IFCRELCONTAINEDINSPATIALSTRUCTURE",
        &format!("(#{w})"),
        &format!("#{raum}"),
    );
    let mit_typ = |typ: &str| {
        format!(
            "<ids:partOf><ids:entity><ids:name>{}</ids:name><ids:predefinedType>{}</ids:predefinedType></ids:entity></ids:partOf>",
            wert("IFCSPACE"),
            wert(typ)
        )
    };
    assert_eq!(stand(&d, &mit_typ("Bad")), Stand::Erfuellt);
    assert_eq!(stand(&d, &mit_typ("INTERNAL")), Stand::Verletzt);
    // Ein Oberbegriff oder eine unbekannte Klasse träfe nie zu. Ein Verbot
    // würde sonst immer als erfüllt erscheinen.
    for name in ["IFCSPATIALELEMENT", "IFCRAUM"] {
        for angaben in ["", VERBOTEN] {
            let e = pruefe(
                &d,
                &spezifikation("", &klasse("IFCWALL"), &teil_von(angaben, name)),
            );
            assert_eq!(e.zeilen.len(), 1);
            assert_eq!(e.zeilen[0].stand, Stand::NichtUnterstuetzt, "{name}");
            assert_eq!(e.specs[0].gesamt, Gesamt::Unvollstaendig, "{name}");
        }
        let geltung = format!("{}{}", klasse("IFCWALL"), teil_von("", name));
        let e = pruefe(&d, &spezifikation("", &geltung, &material("", "")));
        assert_eq!(e.specs[0].gesamt, Gesamt::Unvollstaendig, "{name}");
    }
    // Zwei Wände, die sich gegenseitig enthalten: Die Suche endet, und keine
    // Wand ist Teil ihrer selbst.
    let mut d = Datei::neu(&[M]);
    let a = d.wand("Wand A");
    let b = d.objekt("IFCSLAB", "Platte", "$,$,$,$,$,.FLOOR.");
    d.zusammensetzen(a, b);
    d.zusammensetzen(b, a);
    assert_eq!(stand(&d, &teil_von("", "IFCSLAB")), Stand::Erfuellt);
    assert_eq!(stand(&d, &teil_von("", "IFCWALL")), Stand::Verletzt);
    // Das Ziel ist kein Objekt. Damit bleibt offen, wozu die Wand gehört.
    let mut d = Datei::neu(&[M]);
    let w = d.wand("Wand A");
    d.zusammensetzen(3, w);
    for angaben in ["", VERBOTEN] {
        let regel = teil_von(angaben, "IFCSLAB");
        assert_eq!(stand(&d, &regel), Stand::Ungeklaert);
    }
}

/// Unabhängige Gegenprobe: Der Plan kennt die Wand jeder Öffnung ohne IFC.
#[test]
fn oeffnungen_im_eigenen_export_gehoeren_zu_einer_wand() {
    let d = crate::beispiel::haus();
    let mut b = Book::default();
    let mut h = House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    b.house = Some(h);
    let raw = crate::ifc::write(&d, &b, &b.meta).unwrap();
    let modell = Modell::lesen(raw.as_bytes(), &AtomicBool::new(false)).unwrap();
    let haus = b.house.as_ref().unwrap();
    let lauf = |klasse_: &str, regel: &str| {
        let ids = lesen_ids(&spezifikation("", &klasse(klasse_), regel));
        pruefen(&ids, &modell, &AtomicBool::new(false)).unwrap()
    };
    let weg = r#"relation="IFCRELVOIDSELEMENT IFCRELFILLSELEMENT""#;
    for (art, name) in [(Kind::Window, "IFCWINDOW"), (Kind::Door, "IFCDOOR")] {
        let soll = (0..haus.levels.len())
            .flat_map(|ix| haus.doc(&d, ix).items.iter())
            .filter(|i| i.kind == art)
            .count();
        assert!(soll > 0, "{name}");
        for regel in [
            teil_von(weg, "IFCWALL"),
            teil_von("", "IFCWALL"),
            teil_von("", "IFCBUILDING"),
        ] {
            let e = lauf(name, &regel);
            assert_eq!(e.specs[0].betroffen, soll, "{regel}");
            assert_eq!(e.specs[0].gesamt, Gesamt::Erfuellt, "{regel}");
        }
        let e = lauf(name, &teil_von(weg, "IFCSLAB"));
        assert_eq!(e.anzahl(Stand::Verletzt), soll);
    }
}

/// Prüffälle von buildingSMART. Sie liegen nicht im Repository. Der Lauf
/// startet nur, wenn `KIONOV_IDS_PRUEFFAELLE` auf deren Ordner `Tests` zeigt.
#[test]
fn prueffaelle_von_buildingsmart() {
    let Some(ordner) = std::env::var_os("KIONOV_IDS_PRUEFFAELLE") else {
        return;
    };
    let mut abweichung = Vec::new();
    let mut anzahl = 0;
    for bereich in ["material", "classification", "partof"] {
        for eintrag in std::fs::read_dir(std::path::Path::new(&ordner).join(bereich)).unwrap() {
            let datei = eintrag.unwrap().path();
            let name = datei.file_stem().unwrap().to_string_lossy().into_owned();
            let soll = match name.split('-').next() {
                // IFCMATERIAL im Geltungsbereich ist hier ausdrücklich offen.
                Some("pass") if name.contains("non_rooted") => Gesamt::Unvollstaendig,
                Some("pass") => Gesamt::Erfuellt,
                Some("fail") => Gesamt::NichtErfuellt,
                _ => continue,
            };
            if datei.extension().is_none_or(|e| e != "ids") {
                continue;
            }
            let ids = Ids::lesen(&std::fs::read(&datei).unwrap()).unwrap();
            let ifc = std::fs::read(datei.with_extension("ifc")).unwrap();
            let stop = AtomicBool::new(false);
            let modell = Modell::lesen(&ifc, &stop).unwrap();
            let e = pruefen(&ids, &modell, &stop).unwrap();
            anzahl += 1;
            if e.specs.iter().any(|s| s.gesamt != soll) {
                abweichung.push(format!("{bereich}/{name}: {:?}", e.zeilen));
            }
        }
    }
    assert!(anzahl > 0);
    assert!(abweichung.is_empty(), "{}", abweichung.join("\n"));
}
