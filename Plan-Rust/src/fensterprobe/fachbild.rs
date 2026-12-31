//! Fachfenster aus dem zweiten Parallellauf im echten Fenster, mit
//! synthetischen Angaben. Jeder Schritt schließt das vorige Fenster und stellt
//! seine Voraussetzungen selbst her.
use crate::{
    app::{Plan, Tool},
    baukoerper::dach::{Ablauf, Aenderung, Dach, Form, Kante, Teil, TYPEN},
    einstieg::Action,
    elektro,
    kern::{Kind, Pt},
    regenwasser,
    trinkwasser::{self, Punktart},
};
use ::tragwerk::{sicherung, Arbeitsplatz};
use eframe::egui::Context;
use serde_json::{json, Value};
use std::time::Duration;

pub(super) const NAMEN: [&str; 12] = [
    "Luftkanaele",
    "Trinkwassernetz",
    "Dachentwaesserung",
    "Elektroleitungen",
    "Bestandsluecken",
    "Tragangaben",
    "Tragwerkslauf",
    "Tragwerksbereich",
    "Detailstufen",
    "Tragwerksauftrag",
    "Bemessungslauf",
    "Fundamentanschluss",
];
const QUELLE: &str = "Synthetischer Prüfwert";
const STAND: &str = "Fensterprobe";

/// Schließt die Fenster der vorigen Bilder und lädt das Wohnhaus neu.
pub(super) fn wohnhaus(p: &mut Plan) {
    p.proposal = None;
    p.job = None;
    p.prompt.clear();
    p.rahmen.agent.offen = false;
    p.cancel_detail();
    p.ng.auto = false;
    p.ng.clear_queue();
    p.ng.open = false;
    p.ng.agenda = false;
    p.luft = Default::default();
    p.trinkwasser = Default::default();
    p.tragwerkslauf = Default::default();
    p.tragwerk = Default::default(); // STR-12
    p.entwaesserung = Default::default();
    p.solar = Default::default(); // BIM-22
    p.dacheinbau = Default::default(); // BIM-24
    p.vorbau = Default::default(); // BIM-38
    p.dachsicherheit = Default::default(); // BIM-26
    p.einheiten = Default::default(); // BIM-34
    p.zonen = Default::default(); // ENE-01, KUE-01
    p.gebaeudehuelle = Default::default(); // ENE-02, ENE-03
    p.hausgruppe = Default::default(); // BIM-40
    p.flachdach = Default::default(); // BIM-25
    p.erschliessung = Default::default(); // BIM-16
    p.achsen = Default::default(); // BIM-33
    p.halle = Default::default(); // BIM-42
    p.balkone = Default::default(); // BIM-32
    p.aussenleitungen = Default::default(); // LAND-10
    p.staende = Default::default(); // KOD-04
    p.kollision = Default::default(); // KOD-05
    p.keller = Default::default(); // BIM-37
    p.schornstein = Default::default(); // BIM-37
    p.wandformen = Default::default(); // BIM-46
    p.elektro = Default::default();
    p.bestandsluecken = Default::default();
    p.field = Default::default();
    p.sheets = Default::default();
    let (d, b) = crate::wohnhaus::project().expect("Wohnhaus");
    p.show_residence(d, b);
    p.tool(Tool::Select);
    p.select(None);
    p.fit = true;
}
/// Satteldach über einem Rechteck mit einem Ablauf je Traufe.
fn dach(p: &Plan) -> Dach {
    let (x, y) = (10., 8.);
    let ring = vec![Pt::new(0., 0.), Pt::new(x, 0.), Pt::new(x, y), Pt::new(0., y)];
    let ablauf = |id: &str, name: &str, y: f64| Ablauf {
        id: id.into(),
        name: name.into(),
        ort: Pt::new(-0.4, y),
        durchmesser: None,
    };
    Dach {
        id: "dach-probe".into(),
        name: "Satteldach".into(),
        level: p.book.identity.part("storey", p.book.index()),
        traufe: 3.,
        ueberstand: 0.5,
        typ: TYPEN[0].key.into(),
        form: Form::Kombiniert,
        umriss: ring.clone(),
        teile: vec![Teil {
            ring,
            kanten: vec![Kante::Traufe, Kante::Giebel, Kante::Traufe, Kante::Giebel],
            neigung: 35.,
            profil: None,
        }],
        gauben: vec![],
        ablaeufe: vec![ablauf("a-sued", "Ablauf Süd", -0.5), ablauf("a-nord", "Ablauf Nord", y + 0.5)],
        flaechen: vec![],
        waende: false,
        attika: None,
        traufholz: Default::default(),
    }
}
pub(super) fn kanaele(p: &mut Plan) {
    p.run_entry_action(Action::Luftkanaele);
    let netze = crate::netze::luftkanal::kanalnetze(&p.doc, &p.book);
    let Some(n) = netze.first() else {
        return;
    };
    let q = json!({"titel": QUELLE, "stand": STAND});
    let strecke = *n.strecken.keys().next().expect("Strecke");
    for a in [
        json!({"auftrag": "dichte", "strang": n.kennung, "wert": 1.2, "quelle": q}),
        json!({"auftrag": "querschnitt", "strecke": strecke,
            "form": {"rechteck": {"b": 200., "h": 100.}}, "quelle": q}),
    ] {
        p.kanal_json(&a.to_string()).expect("Angaben zum Kanal");
    }
}
/// Alle Kennwerte belegt, damit Weg und Druckverlust erscheinen.
pub(super) fn trinkwassernetz(p: &mut Plan) {
    use trinkwasser::Vorgang;
    let q = trinkwasser::Quelle {
        titel: QUELLE.into(),
        stand: STAND.into(),
        fundstelle: "frei gewählt".into(),
    };
    let angabe = |wert| trinkwasser::Angabe {
        wert,
        quelle: q.clone(),
    };
    let kennlinie = [(0., 0.), (500., 400.), (1000., 1400.), (8000., 60000.)]
        .map(|(menge, gefaelle)| trinkwasser::Stuetzpunkt { menge, gefaelle });
    let mut liste = vec![Vorgang::Rohr {
        kennung: "P16".into(),
        rohr: trinkwasser::Rohr {
            bezeichnung: "Prüfrohr".into(),
            innen: 16.,
            kennlinie: kennlinie.to_vec(),
            quelle: q.clone(),
        },
    }];
    for (strang, n) in crate::netze::trinkwasser::straenge(&p.doc, &p.book) {
        liste.push(Vorgang::Versorgung {
            strang,
            druck: angabe(400_000.),
            dichte: angabe(1000.),
        });
        liste.extend(n.strecken.keys().map(|&strecke| Vorgang::Strecke {
            strang,
            strecke,
            angabe: trinkwasser::Streckenangabe {
                rohr: Some("P16".into()),
                ..Default::default()
            },
        }));
        let entnahmen = n.punkte.iter().filter(|(_, x)| x.art == Punktart::Entnahme);
        liste.extend(entnahmen.map(|(&entnahme, _)| Vorgang::Durchfluss {
            strang,
            entnahme,
            menge: 360.,
            gleichzeitigkeit: 0.5,
            quelle: q.clone(),
        }));
    }
    p.run_entry_action(Action::Trinkwassernetz);
    p.trinkwasser_vormerken(liste).expect("Trinkwasser im Wohnhaus");
}
fn dachentwaesserung(p: &mut Plan) {
    use regenwasser::Vorgang;
    p.replace(crate::beispiel::haus(), "Haus am Hof");
    let d = dach(p);
    let id = d.id.clone();
    p.dach_setzen(Aenderung::Neu(d)).expect("Dach");
    let beleg = regenwasser::Beleg {
        quelle: QUELLE.into(),
        stand: STAND.into(),
    };
    p.regenwasser_setzen(&[
        Vorgang::Vorschlag { dach: id.clone() },
        Vorgang::Regen {
            regen: regenwasser::Regen {
                spende: 300.,
                dauer: 5.,
                beleg: beleg.clone(),
            },
        },
        Vorgang::Beiwert {
            dach: id,
            wert: 0.9,
            beleg,
        },
    ])
    .expect("Dachentwässerung");
    p.run_entry_action(Action::Entwaesserung);
}
/// Ein Lichtkreis je Geschoss.
pub(super) fn stromkreise(p: &mut Plan) {
    use elektro::Vorgang;
    let m = elektro::Modellstand::lies(&p.doc, &p.book);
    let mut liste = vec![Vorgang::VerteilerSetzen {
        verteiler: 1,
        name: "Unterverteilung".into(),
        netzpunkt: m.zentralen.keys().next().copied(),
        einspeisung: None,
    }];
    for (ix, name) in ["Licht UG", "Licht EG", "Licht OG"].into_iter().enumerate() {
        let kreis = ix as u16 + 1;
        liste.push(Vorgang::KreisSetzen {
            kreis,
            name: name.into(),
            verteiler: 1,
            phase: Some(elektro::Phase::ALLE[ix]),
        });
        let leuchten = m
            .verbraucher
            .iter()
            .filter(|(_, v)| v.ebene == ix && matches!(v.ziel, elektro::Ziel::Bauteil(..)));
        liste.push(Vorgang::Zuordnen {
            verbraucher: leuchten.map(|(k, _)| k.clone()).collect(),
            kreis,
            phase: None,
        });
        liste.push(Vorgang::LeitungstypSetzen {
            kreis,
            angabe: Some(elektro::Angabe {
                text: "Prüfleitung dreiadrig".into(),
                quelle: QUELLE.into(),
                stand: STAND.into(),
            }),
        });
    }
    let json = serde_json::to_string(&liste).expect("Vorgänge");
    p.elektro_vorschlag(&json).expect("Stromkreise");
    p.elektro.leitungen_zeigen(1);
}
/// ELT-09: Haupt- und Unterverteiler. E-01 und E-02 teilen sich FB1, E-03 hat
/// kein Schutzorgan, E-02 und E-04 belegen dieselbe Klemme.
pub(super) fn stromlaufplan(p: &mut Plan) {
    use elektro::{
        Angabe, Beleg, Ende, Kennwert, Leiter, Leitung, Netzangabe, Netzform, Phase, Schaltung,
        Stelle, Ueberspannungsschutz, Vorgang,
    };
    stromkreise(p);
    let angabe = |text: &str| {
        Some(Angabe {
            text: text.into(),
            quelle: QUELLE.into(),
            stand: STAND.into(),
        })
    };
    let beleg = |wert: f64| {
        Some(Beleg {
            wert,
            quelle: QUELLE.into(),
            stand: STAND.into(),
        })
    };
    let mut liste = vec![
        Vorgang::VerteilerSetzen {
            verteiler: 2,
            name: "Nebengebäude".into(),
            netzpunkt: None,
            einspeisung: Some(1),
        },
        Vorgang::KreisSetzen {
            kreis: 4,
            name: "Werkstatt".into(),
            verteiler: 1,
            phase: Some(Phase::Drehstrom),
        },
        Vorgang::FehlerstromschutzSetzen {
            verteiler: 1,
            geraet: 1,
            angabe: angabe("Prüfgerät FI vierpolig"),
        },
        Vorgang::FehlerstromschutzZuordnen {
            kreise: vec![1, 2],
            geraet: Some(1),
        },
        Vorgang::KlemmenVergeben {
            kreise: vec![1, 2, 3, 4],
            leiste: 1,
            neutralleiter: true,
            schutzleiter: true,
        },
        Vorgang::KlemmenSetzen {
            kreis: 4,
            leiste: 1,
            nummern: [(Leiter::L1, 4), (Leiter::L2, 11), (Leiter::L3, 12)].into(),
        },
    ];
    for kreis in [1, 2, 4] {
        liste.push(Vorgang::OrganSetzen {
            stelle: Stelle::Kreis(kreis),
            angabe: angabe("Prüfgerät LS"),
        });
        for (kennwert, wert) in [(Kennwert::Nennstrom, 10.), (Kennwert::Fehlerstrom, 30.)] {
            // Der Kreis ohne Fehlerstrom-Schutzgerät nennt auch keinen Wert.
            if kennwert == Kennwert::Nennstrom || kreis < 4 {
                liste.push(Vorgang::KreisKennwert {
                    kreis,
                    kennwert,
                    beleg: beleg(wert),
                });
            }
        }
        liste.push(Vorgang::QuerschnittSetzen {
            kreis,
            beleg: beleg(1.5),
        });
    }
    // Einspeisung. Der Querschnitt zum Nebengebäude bleibt offen.
    liste.push(Vorgang::NetzformSetzen {
        verteiler: 1,
        netzform: Some(Netzangabe {
            form: Netzform::TnCS,
            quelle: QUELLE.into(),
            stand: STAND.into(),
        }),
    });
    liste.push(Vorgang::ZaehlerSetzen {
        verteiler: 1,
        angabe: angabe("Prüfzähler"),
    });
    liste.push(Vorgang::UeberspannungsschutzSetzen {
        verteiler: 1,
        schutz: angabe("Prüfableiter").map(|angabe| Ueberspannungsschutz::Geraet {
            angabe,
            schaltung: Some(Schaltung::DreiEins),
        }),
    });
    for (verteiler, typ, querschnitt) in [
        (1, "Prüfleitung vieradrig", beleg(16.)),
        (2, "Prüfleitung fünfadrig", None),
    ] {
        liste.push(Vorgang::ZuleitungSetzen {
            verteiler,
            leitung: Leitung {
                typ: angabe(typ),
                querschnitt,
                verlegeart: None,
            },
        });
    }
    for (verteiler, ende) in [(1, Ende::Eingang), (2, Ende::Abgang)] {
        liste.push(Vorgang::ZuleitungKlemmen {
            verteiler,
            ende,
            leiste: 2,
        });
    }
    let json = serde_json::to_string(&liste).expect("Vorgänge");
    p.elektro_vorschlag(&json).expect("Stromlaufplan");
}
/// Eine belegte Wand, alle übrigen Bauteile ungeklärt.
fn tragangaben(p: &mut Plan) {
    let wand = p.doc.items.iter().find(|i| i.kind == Kind::Wall);
    crate::tragangaben::Auftrag::Angeben {
        teile: vec![crate::tragangaben::wand(&p.book, wand.expect("Wand").id)],
        tragend: true,
        quelle: QUELLE.into(),
        stand: STAND.into(),
    }
    .ausfuehren(p)
    .expect("Tragangabe");
    p.run_entry_action(Action::Field);
    p.field.fachmodul_zeigen("struct");
}

/// Das Wohnhaus gerechnet, Werte im Grundriss und in der Liste.
fn tragwerkslauf(p: &mut Plan) {
    p.run_entry_action(Action::Tragwerkslauf);
    p.tragwerkslauf_starten(crate::tragwerkslauf::Annahmen::pruefwerte(), None)
        .expect("Probelauf");
    p.tragwerkslauf_abwarten().expect("Ergebnis des Probelaufs");
}

/// STR-12: Dieselbe Wand im Arbeitsbereich „Tragwerk“.
fn tragwerksbereich(p: &mut Plan) {
    let wand = p.doc.items.iter().find(|i| i.kind == Kind::Wall);
    p.select(wand.map(|w| w.id));
    p.run_entry_action(Action::TragwerkZeigen);
    p.tragwerk_einlesen(None);
    p.tragwerk_abwarten().expect("Modell im Tragwerk");
}

/// STR-18: Synthetische Vorgaben zu Stahlträger, Lastansatz und Fundament.
fn vorgabe(name: &str) -> Value {
    let mut v: Value = serde_json::from_str(include_str!("tragwerk.json")).expect("Vorgaben");
    v[name].take()
}
/// Öffnet das Tragwerk und legt einen vorbereiteten Entwurf im Projekt ab.
/// Danach liest der Bereich ihn wie jeden gespeicherten Stand wieder ein.
fn entwurf<'a>(
    p: &'a mut Plan,
    c: &Context,
    aendern: impl FnOnce(&mut Value),
) -> &'a mut Arbeitsplatz {
    assert!(p.tragwerk_oeffnen(), "Tragwerk öffnen");
    let platz = p.tragwerk_bereitstellen(c).expect("Modell im Tragwerk");
    let daten = platz.stand().expect("Tragwerksstand");
    let mut v = serde_json::from_slice(&daten).expect("Tragwerksstand");
    aendern(&mut v);
    p.tragwerksstand_sichern(bytes(&v))
        .expect("Entwurf im Projekt");
    p.tragwerk_bereitstellen(c).expect("Entwurf im Tragwerk")
}
fn bytes(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).expect("Entwurf")
}
/// Offener Auftrag mit der Dicke einer Kellerwand und einem Fundament.
fn tragwerksauftrag(p: &mut Plan, c: &Context) {
    let wand = crate::tragangaben::wand(&p.book, 84);
    entwurf(p, c, |v| {
        v["entwurf"]["bemessung"] = json!({"auftrag": {
            "schema": "kionov.tragwerk-aenderung/1", "projekt": "", "revision": "",
            "digest": "", "lauf": "", "person": STAND, "kennung": QUELLE, "freigabe": false,
            "aenderungen": [{
                "bauteil": wand, "angabe": "Wanddicke", "vorher": "120", "nachher": "150",
                "einheit": "mm", "nachweis": QUELLE
            }],
            "fundamente": [{
                "bauteil": wand, "kennung": format!("{wand} · Fundament"),
                "art": "Einzelfundament", "masse_m": [1.2, 1.2, 0.5],
                "sohlenmitte_m": [4., 5.5, -3.71], "winkel_grad": 0.,
                "nachweis": QUELLE, "offen": []
            }]
        }});
    });
    p.tragwerk_auftrag_zeigen();
}
/// Drei Stahlträger, zwei zu groß gewählt, einer ohne Angaben zum Nachweis.
/// Die Bauteile des Wohnhauses tragen hier nicht, das Gebäude rechnet schnell.
fn bemessungslauf(p: &mut Plan, c: &Context) {
    let platz = entwurf(p, c, |v| {
        let ebene = v["grundlage"]["ebenen"][0].clone();
        let mut teile = v["entwurf"]["system"]["teile"].take();
        let liste = teile.as_array_mut().expect("Bauteile");
        for t in liste.iter_mut() {
            t["rolle"] = json!("Nichttragend");
            t["ersatz"] = json!("");
            t["offen"] = json!("");
        }
        let (mut lager, mut lasten) = (vec![], vec![]);
        // Nennmaße IPE 400, IPE 360 und IPE 300 in Metern und Millimetern.
        for (id, y, [b, h, steg, gurt, radius]) in [
            ("ST-01", 0., [0.18, 0.4, 8.6, 13.5, 21.]),
            ("ST-02", 2., [0.17, 0.36, 8., 12.7, 18.]),
            ("ST-03", 4., [0.15, 0.3, 7.1, 10.7, 15.]),
        ] {
            liste.push(json!({
                "id": id, "geschoss": ebene, "rolle": "Tragend",
                "punkte": [[0., y, 0.], [6., y, 0.]], "versatz": [0., 0., 0.],
                "b": b, "h": h, "material": "S355JR", "e_gpa": 210., "nu": 0.3,
                "stahlprofil": {
                    "form": "Walz", "steg_mm": steg, "gurt_mm": gurt,
                    "radius_mm": radius, "innenradius_mm": 0.
                },
                "gelenke": [false, false]
            }));
            for (x, laengs) in [(0., true), (6., false)] {
                let fix = [laengs, true, true, true, false, false];
                lager.push(json!({"ort": [x, y, 0.], "fix": fix}));
            }
            lasten.push(json!({
                "fall": "G", "id": id, "v": [0., 0., -10.], "manuelles_gewicht": true
            }));
        }
        let stahl = vorgabe("stahl");
        v["entwurf"]["stahlbau"] = json!({"ST-01": stahl, "ST-02": stahl});
        v["entwurf"]["system"] = json!({
            "name": "Synthetische Stahlträger", "revision": STAND, "teile": teile,
            "lager": lager, "lasten": lasten, "norm": vorgabe("norm"), "teilung": 1,
            "annahmen": "Gleichlast 10 kN/m einschließlich Eigengewicht.",
            "pruefer": STAND
        });
        // Bestätigt wie im Arbeitsplatz, mit dem Prüfwert genau dieses Stands.
        let lauf = sicherung::auskunft(&bytes(v)).expect("Prüfwert").lauf;
        v["entwurf"]["system"]["bestaetigt"] = json!(lauf);
    });
    platz
        .bemessungslauf_zeigen(Duration::from_secs(60))
        .expect("Bemessungslauf");
}
/// Stütze mit 40 kN Horizontalkraft auf rauer Fuge.
fn fundamentanschluss(p: &mut Plan, c: &Context) {
    let platz = entwurf(p, c, |v| {
        let quelle = v["quelle"].clone();
        let modell = v["grundlage"]["modell"].clone();
        v["entwurf"]["bewehrung"] = json!({"quelle": quelle, "daten": {
            "fundament": {
                "plan": quelle, "modell": modell, "fundamente": [vorgabe("fundament")]
            },
            "fach": {"feld": null}, "notiz": "", "markierung": null, "vorschlag": null
        }});
    });
    platz
        .fundamentanschluss_zeigen()
        .expect("Horizontalkraft am Fundament");
}

pub(super) fn screen(p: &mut Plan, c: &Context, ix: usize) {
    wohnhaus(p);
    match ix {
        0 => kanaele(p),
        1 => trinkwassernetz(p),
        2 => dachentwaesserung(p),
        3 => stromkreise(p),
        4 => p.run_entry_action(Action::Bestandsluecken),
        5 => tragangaben(p),
        6 => tragwerkslauf(p),
        7 => tragwerksbereich(p),
        // Sturz in 1:20, drittes von sechs Blättern der Reihe.
        8 => {
            let fenster = p.doc.items.iter().find(|i| i.kind == Kind::Window);
            let id = fenster.expect("Fenster").id;
            p.run_entry_action(Action::Sheets);
            p.detailreihe_zeigen(id, 2, 2).expect("Detailreihe");
        }
        9 => tragwerksauftrag(p, c),
        10 => bemessungslauf(p, c),
        _ => fundamentanschluss(p, c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Pos2, RawInput, Rect, Shape};
    /// Texte, die nach dem Einschwingen ganz im Fenster stehen.
    fn sichtbar(p: &mut Plan, c: &Context) -> Vec<String> {
        let start = c.input(|i| i.time);
        let mut texte = vec![];
        for n in 1..=12 {
            let eingabe = RawInput {
                screen_rect: Some(Rect::from_min_max(Pos2::ZERO, Pos2::new(1440., 900.))),
                time: Some(start + 0.1 * f64::from(n)),
                ..Default::default()
            };
            let formen = c.run(eingabe, |c| p.ui(c)).shapes;
            texte = formen
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) => {
                        let r = Rect::from_min_size(t.pos, t.galley.size());
                        let ganz = s.clip_rect.expand(1.).contains_rect(r);
                        ganz.then(|| t.galley.text().to_owned())
                    }
                    _ => None,
                })
                .collect();
        }
        texte
    }
    /// Die Voraussetzungen jedes Bildes stimmen auch ohne echtes Fenster und
    /// in beliebiger Reihenfolge.
    #[test]
    fn jedes_fachbild_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        let mut fehler = vec![];
        for ix in (0..NAMEN.len()).chain((0..NAMEN.len()).rev()) {
            // Jedes Bild einzeln, damit ein Lauf alle Fehler nennt.
            let bild = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                screen(&mut p, &c, ix);
                let _ = c.run(Default::default(), |c| p.ui(c));
            }));
            if bild.is_err() {
                fehler.push(format!("{} bricht ab", NAMEN[ix]));
                continue;
            }
            let offen = [
                p.luft.pending(),
                p.trinkwasser.pending(),
                p.entwaesserung.open,
                p.elektro.open,
                p.bestandsluecken.open,
                p.field.open,
                p.tragwerkslauf.offen,
                p.tragwerk.open,
                p.sheets.open,
            ];
            // STR-18: Die letzten drei Bilder liegen im Bereich „Tragwerk“.
            let soll = if ix > 8 { 7 } else { ix };
            for (i, da) in offen.into_iter().enumerate() {
                if da != (i == soll) {
                    fehler.push(format!("{}: {} offen {da}", NAMEN[ix], NAMEN[i]));
                }
            }
            let inhalt: &[&str] = match ix {
                9 => &[
                    "1 Maß und 1 Fundament im Modell offen",
                    "Das ist keine Freigabe",
                    "Höhenbezug wählen",
                ],
                10 => &["ändert sich kein Maß mehr", "Vorschlag (2)", "Offen (1)"],
                11 => &["Horizontalkraft am Fuß", "Schubfuge · VEd 40 / VRdi 420"],
                _ => continue,
            };
            let texte = sichtbar(&mut p, &c);
            for t in inhalt {
                if !texte.iter().any(|x| x.contains(t)) {
                    fehler.push(format!("{}: „{t}“ ist nicht zu sehen", NAMEN[ix]));
                }
            }
        }
        assert!(fehler.is_empty(), "{fehler:#?}");
    }
}
