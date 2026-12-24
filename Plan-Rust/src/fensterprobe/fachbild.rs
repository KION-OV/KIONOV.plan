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
use serde_json::json;

pub(super) const NAMEN: [&str; 9] = [
    "Luftkanaele",
    "Trinkwassernetz",
    "Dachentwaesserung",
    "Elektroleitungen",
    "Bestandsluecken",
    "Tragangaben",
    "Tragwerkslauf",
    "Tragwerksbereich",
    "Detailstufen",
];
const QUELLE: &str = "Synthetischer Prüfwert";
const STAND: &str = "Fensterprobe";

/// Schließt die Fenster der vorigen Bilder und lädt das Wohnhaus neu.
fn wohnhaus(p: &mut Plan) {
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
        }],
        gauben: vec![],
        ablaeufe: vec![ablauf("a-sued", "Ablauf Süd", -0.5), ablauf("a-nord", "Ablauf Nord", y + 0.5)],
        flaechen: vec![],
    }
}
fn kanaele(p: &mut Plan) {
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
fn trinkwassernetz(p: &mut Plan) {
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
fn stromkreise(p: &mut Plan) {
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

pub(super) fn screen(p: &mut Plan, ix: usize) {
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
        _ => {
            let fenster = p.doc.items.iter().find(|i| i.kind == Kind::Window);
            let id = fenster.expect("Fenster").id;
            p.run_entry_action(Action::Sheets);
            p.detailreihe_zeigen(id, 2, 2).expect("Detailreihe");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;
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
                screen(&mut p, ix);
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
            for (i, da) in offen.into_iter().enumerate() {
                if da != (i == ix) {
                    fehler.push(format!("{}: {} offen {da}", NAMEN[ix], NAMEN[i]));
                }
            }
        }
        assert!(fehler.is_empty(), "{fehler:#?}");
    }
}
