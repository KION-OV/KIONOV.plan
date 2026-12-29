//! LAND-11 · Abnahme am synthetischen Hang. Die Sollwerte stehen in den
//! Abschnitten 1 und 6 von `Test/LAND-11/Handrechnung.md`.
use super::{
    super::{
        hang::{
            vorgang::{Ecke, Vorgang},
            Art,
        },
        netztest::{nahe, standort, Tisch},
    },
    urteil::Meldung,
    vorgang::Wasservorgang,
    *,
};
use crate::agent::fachauftraege::probe;
use crate::regenwasser::speicher::{auswerten, Anlage as Speicher};
use crate::trinkwasser::{
    block::{Posten, Stufe},
    Quelle,
};
use eframe::egui::{vec2, Context};
use serde_json::json;
use verkehr::{vorgang::Wegvorgang, Borde, Grenzen, Knoten, Nutzung, Schwelle, Strecke};

const CSV: &str = include_str!("../../../../../../Test/LAND-05/Hanggrundstueck.csv");

struct Fall {
    base: Site,
    forms: Forms,
    s: Study,
}
impl Fall {
    fn neu(base: Site) -> Self {
        let mut forms = base.forms();
        forms.reference = None;
        let s = Study::prepare(&base, &forms).unwrap();
        Self { base, forms, s }
    }
    /// Kellereingang in der ganzen Nordwand und Zufahrt aus der Handrechnung.
    fn mit_keller() -> Self {
        let mut f = Self::neu(hanggrund());
        let keller = Vorgang::AnschlussSetzen {
            name: "Keller".into(),
            anschluss: Art::Keller,
            punkte: ["H1", "H2"]
                .iter()
                .map(|c| Ecke::Punkt((*c).into()))
                .collect(),
            bauteil: Some(-0.04),
            kopplung: None,
            gefaelle: None,
        };
        let (forms, s, _) = f.s.koppeln_alle(&f.base, &f.forms, &[keller]).unwrap();
        (f.forms, f.s) = (forms, s);
        f.weg(Wegvorgang::StreckeSetzen { strecke: zufahrt() });
        f
    }
    fn weg(&mut self, v: Wegvorgang) {
        let (forms, s, _) = self.s.wege_aendern(&self.base, &self.forms, &[v]).unwrap();
        (self.forms, self.s) = (forms, s);
    }
    fn tu(&mut self, v: &[Wasservorgang]) -> R<()> {
        let (forms, s, _) = self.s.wasser_aendern(&self.base, &self.forms, v)?;
        (self.forms, self.s) = (forms, s);
        Ok(())
    }
    #[track_caller]
    fn fehler(&mut self, v: Wasservorgang, soll: &str) {
        let vorher = self.forms.clone();
        let m = self.tu(&[v]).unwrap_err();
        assert!(m.contains(soll), "„{m}“ statt „{soll}“");
        assert_eq!(self.forms, vorher);
    }
    fn stand(&self) -> Stand {
        Stand::neu(&self.s.site, &haus()).unwrap()
    }
}
fn hanggrund() -> Site {
    standort(CSV, 100.64)
}
fn haus() -> Vec<Vec<Pt>> {
    let ecken = [(8., 8.), (16., 8.), (16., 16.), (8., 16.)];
    vec![ecken.map(|(x, y)| Pt::new(x, y)).to_vec()]
}
fn zufahrt() -> Strecke {
    Strecke {
        name: "Zufahrt".into(),
        nutzung: Nutzung::Fahrt,
        knoten: vec![Knoten::neu(12., 0., 4.), Knoten::neu(12., 6., 4.)],
        borde: Borde::default(),
        schwelle: None::<Schwelle>,
        oeffnung: None,
        grenzen: Grenzen::default(),
        stufenlos: false,
        gelaende: true,
    }
}
fn zufahrt_heben() -> Wegvorgang {
    Wegvorgang::KnotenAendern {
        strecke: "Zufahrt".into(),
        nummer: 2,
        ort: None,
        breite: None,
        radius: None,
        hoehe: Some(101.3),
        gleichmaessig: false,
        quer: None,
    }
}
fn beiwert(belag: Belag, wert: f64) -> Wasservorgang {
    Wasservorgang::BeiwertSetzen {
        belag,
        wert,
        quelle: "Rechenwert LAND-11".into(),
    }
}
fn beiwerte() -> [Wasservorgang; 2] {
    [beiwert(Belag::Zufahrt, 0.9), beiwert(Belag::Gruen, 0.3)]
}
fn mulde() -> Wasservorgang {
    Wasservorgang::AnlageSetzen {
        name: "Mulde Nord".into(),
        art: Bauform::Mulde,
        punkte: vec![[9., 6.], [15., 6.], [15., 7.], [9., 7.]],
        abgabe: Some(Abgabe::Versickerung {}),
    }
}
fn regen() -> Ereignis {
    Ereignis {
        name: "Rechenbeispiel".into(),
        spende: 300.,
        dauer: 10.,
        quelle: "Rechenwert LAND-11".into(),
    }
}
fn wert(m: &BTreeMap<Belag, f64>, b: Belag) -> f64 {
    m.get(&b).copied().unwrap_or(0.)
}
fn gesamt(m: &BTreeMap<Belag, f64>) -> f64 {
    m.values().sum()
}
fn ueber_seite(s: &Stand, seite: &str) -> BTreeMap<Belag, f64> {
    s.summe(|q| matches!(q.ziel, Ziel::Grenze(i) if s.seite(i) == seite))
}
fn menge(v: &[(String, f64)], name: &str) -> f64 {
    v.iter().find(|z| z.0 == name).map_or(0., |z| z.1)
}
fn hat(v: &[Meldung], urteil: Urteil, text: &str) -> bool {
    v.iter()
        .any(|m| m.urteil == urteil && m.text.contains(text))
}

/// Abnahme: Zufahrt ändern, Fließweg zum Keller und Wassermengen vergleichen.
#[test]
fn wasser_geaenderte_zufahrt_haelt_den_keller_frei() {
    let mut f = Fall::mit_keller();
    f.tu(&beiwerte()).unwrap();
    let keller = Ziel::Oeffnung(0);
    let vorher = f.stand();
    nahe(vorher.lauf.flaeche(), 512.);
    let zu = vorher.einzug(keller);
    nahe(wert(&zu, Belag::Zufahrt), 24.);
    nahe(wert(&zu, Belag::Gruen), 40.);
    nahe(gesamt(&ueber_seite(&vorher, "Süden")), 448.);
    assert_eq!(vorher.lauf.verlauf(Pt::new(12., 3.)).unwrap().1, keller);
    let m = vorher.meldungen(&[regen()]);
    assert!(
        hat(
            &m,
            Urteil::Abweichung,
            "Bei Starkregen läuft Wasser von der Zufahrt (24,00 m²) und der Grünfläche (40,00 m²) zum Kellereingang „Keller“."
        ),
        "{m:?}"
    );
    let v = vorher.volumen(&regen()).unwrap();
    nahe(menge(&v, "Kellereingang „Keller“"), 0.6048);
    nahe(menge(&v, "Grenze nach Süden"), 2.4192);
    nahe(v.iter().map(|z| z.1).sum(), 3.024);

    f.weg(zufahrt_heben());
    let nachher = f.stand();
    nahe(nachher.lauf.flaeche(), 512.);
    nahe(wert(&nachher.einzug(keller), Belag::Zufahrt), 0.);
    nahe(wert(&ueber_seite(&nachher, "Norden"), Belag::Zufahrt), 24.);
    let (_, ziel) = nachher.lauf.verlauf(Pt::new(12., 3.)).unwrap();
    assert!(matches!(ziel, Ziel::Grenze(i) if nachher.seite(i) == "Norden"));
    let b = nachher.mengen(&regen()).unwrap();
    nahe(b.gesamt, 3.024);
    nahe(b.rest(), 0.);
    let nord = ueber_seite(&nachher, "Norden");
    nahe(
        wert(&nord, Belag::Zufahrt) * 0.9 * regenhoehe(300., 10.),
        0.3888,
    );
}

#[test]
fn wasser_fehlende_angaben_bleiben_offen() {
    let f = Fall::mit_keller();
    let s = f.stand();
    let m = s.meldungen(&[]);
    assert!(hat(&m, Urteil::Offen, "Regenspende und Regendauer fehlen"));
    assert!(
        hat(
            &m,
            Urteil::Offen,
            "Abflussbeiwert fehlt für Zufahrt und Grünfläche"
        ),
        "{m:?}"
    );
    assert_eq!(
        s.volumen(&regen()).unwrap_err(),
        [Belag::Zufahrt, Belag::Gruen]
    );
    // Ohne Höhe des Bauteils gilt die Öffnung als bündig und das steht da.
    let mut ohne = Fall::mit_keller();
    ohne.forms.hang.as_mut().unwrap().anschluesse[0].bauteil = None;
    ohne.s = Study::prepare(&ohne.base, &ohne.forms).unwrap();
    let s = ohne.stand();
    nahe(gesamt(&s.einzug(Ziel::Oeffnung(0))), 64.);
    let m = s.meldungen(&[]);
    assert!(hat(&m, Urteil::Offen, "fehlt die Höhe"), "{m:?}");
    // Kein Haus und keine Anschlüsse.
    let leer = Fall::neu(hanggrund());
    let s = Stand::neu(&leer.s.site, &[]).unwrap();
    nahe(s.lauf.flaeche(), 576.);
    let m = s.meldungen(&[]);
    assert!(hat(&m, Urteil::Offen, "noch kein Haus"));
    assert!(hat(&m, Urteil::Offen, "noch keine Eingänge"));
}

#[test]
fn wasser_mulde_uebergibt_an_die_versickerung() {
    let mut f = Fall::mit_keller();
    f.tu(&[mulde()]).unwrap();
    let s = f.stand();
    let zu = s.einzug(Ziel::Anlage(0));
    nahe(wert(&zu, Belag::Zufahrt), 24.);
    nahe(wert(&zu, Belag::Gruen), 18.);
    nahe(gesamt(&s.einzug(Ziel::Oeffnung(0))), 22.);

    let mut b = Book::default();
    b.site = f.s.site.clone();
    b.regenwasser.versickerung.posten.push(Posten {
        name: "D 10".into(),
        werte: BTreeMap::from([("dauer".into(), 10.), ("spende".into(), 300.)]),
        quelle: Quelle {
            titel: "Rechenwert".into(),
            stand: "LAND-11".into(),
            fundstelle: String::new(),
        },
    });
    // Ohne Abflussbeiwert entsteht keine Fläche.
    let x = auswerten(&b, Speicher::Versickerung).unwrap();
    assert!(x.wert("sicker-flaeche.wirksam").is_none());
    let offen = |x: &crate::regenwasser::speicher::Bilanz| {
        x.meldungen
            .iter()
            .any(|m| m.stufe == Stufe::Offen && m.text.contains("Abflussbeiwert fehlt"))
    };
    assert!(offen(&x), "{:?}", x.meldungen);

    f.tu(&beiwerte()).unwrap();
    b.site = f.s.site.clone();
    let mut wirksam = |art: &str| {
        let wahl = &mut b.regenwasser.versickerung.wahl;
        wahl.insert("art".into(), art.into());
        let x = auswerten(&b, Speicher::Versickerung).unwrap();
        assert!(!offen(&x), "{:?}", x.meldungen);
        x.wert("sicker-flaeche.wirksam").unwrap()
    };
    // Den Regen auf die Mulde selbst rechnet die Versickerung dazu.
    nahe(wirksam("mulde"), 25.2);
    nahe(wirksam("rigole"), 27.);
    let u = &uebergabe(&b).unwrap()[0];
    assert_eq!((u.kennung.as_str(), u.art), ("OW-001", "Mulde"));
    nahe(u.eigene, 6.);
    nahe(u.flaechen["Zufahrt"], 24.);
    nahe(u.flaechen["Grünfläche"], 12.);
    let [ohne, mit] = u.wirksam.unwrap();
    nahe(ohne, 25.2);
    nahe(mit, 27.);
    // Die Rückhaltung bekommt nichts davon.
    assert!(zufluss(&b, false, &[]).unwrap().is_empty());
}

#[test]
fn wasser_grenzfaelle_der_vorgaenge() {
    let mut f = Fall::mit_keller();
    let setze = |name: &str, art, punkte: &[[f64; 2]]| Wasservorgang::AnlageSetzen {
        name: name.into(),
        art,
        punkte: punkte.to_vec(),
        abgabe: None,
    };
    f.fehler(setze("A", Bauform::Ablauf, &[[30., 2.]]), "außerhalb");
    f.fehler(setze("A", Bauform::Ablauf, &[[f64::NAN, 2.]]), "außerhalb");
    f.fehler(setze("R", Bauform::Rinne, &[[2., 2.]]), "genau 2 Punkte");
    f.fehler(
        setze("R", Bauform::Rinne, &[[2., 2.], [2.01, 2.]]),
        "Mindestlänge",
    );
    f.fehler(setze(" ", Bauform::Ablauf, &[[2., 2.]]), "Name der Anlage");
    f.fehler(beiwert(Belag::Weg, 1.2), "zwischen 0 und 1");
    let ohne_quelle = Wasservorgang::BeiwertSetzen {
        belag: Belag::Weg,
        wert: 0.5,
        quelle: " ".into(),
    };
    f.fehler(ohne_quelle, "Quelle");
    let weg = |name: &str| Wasservorgang::AnlageEntfernen { name: name.into() };
    f.fehler(weg("Mulde Nord"), "gibt es nicht");
    // Die Kennung bleibt beim Ändern und wird nie neu vergeben.
    f.tu(&[mulde()]).unwrap();
    f.fehler(mulde(), "ändert sich nichts");
    f.tu(&[setze("Mulde Nord", Bauform::Ablauf, &[[2., 2.]])])
        .unwrap();
    let kennung = |f: &Fall| f.forms.wasser.as_ref().unwrap().anlagen[0].kennung.clone();
    assert_eq!(kennung(&f), "OW-001");
    f.tu(&[weg("Mulde Nord"), mulde()]).unwrap();
    assert_eq!(kennung(&f), "OW-002");
    // Schlägt ein Schritt fehl, gilt keiner.
    let vorher = f.forms.clone();
    assert!(f.tu(&[beiwert(Belag::Weg, 0.5), weg("X")]).is_err());
    assert_eq!(f.forms, vorher);
}

#[test]
fn wasser_speichern_laden_und_ruecknahme() {
    let mut f = Fall::mit_keller();
    let mut p = Plan::new(&Context::default());
    p.book.site = f.s.site.clone();
    let vorher = p.book.site.clone();
    f.base = vorher.clone();
    f.tu(&[mulde()]).unwrap();
    f.tu(&beiwerte()).unwrap();
    let trial = panel::Trial {
        uid: p.book.meta.uid.clone(),
        epoch: p.revision.epoch(),
        site: f.s.site.clone(),
    };
    trial.apply(&mut p).unwrap();
    let path = std::env::temp_dir().join(format!(
        "kionov-oberflaechenwasser-{}.kplan",
        std::process::id()
    ));
    crate::modellkern::save(&path, &p.doc, &p.book, None).unwrap();
    let (_, geladen, _) = crate::modellkern::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(geladen.site, f.s.site);
    let w = geladen.site.forms().wasser.unwrap();
    assert_eq!((w.anlagen.len(), w.beiwerte.len()), (1, 2));
    assert!(p.apply_step(false).unwrap());
    assert_eq!(p.book.site, vorher);
    assert!(p.apply_step(true).unwrap());
    assert_eq!(p.book.site, f.s.site);
    // Alte Dateien kennen das Feld nicht und bekommen auch keines.
    let alt = Fall::mit_keller().forms;
    let text = serde_json::to_string(&alt).unwrap();
    assert!(!text.contains("wasser"));
    assert_eq!(serde_json::from_str::<Forms>(&text).unwrap(), alt);
}

#[test]
fn wasser_agent_und_hand_mit_gleicher_wirkung() {
    let gut = json!({"vorgaenge": [
        {"vorgang": "anlage_setzen", "name": "Mulde Nord", "art": "mulde",
            "punkte": [[9, 6], [15, 6], [15, 7], [9, 7]], "abgabe": {"an": "versickerung"}},
        {"vorgang": "beiwert_setzen", "belag": "zufahrt", "wert": 0.9, "quelle": "Rechenwert LAND-11"},
        {"vorgang": "beiwert_setzen", "belag": "gruen", "wert": 0.3, "quelle": "Rechenwert LAND-11"},
    ], "wege": [[12, 3]]});
    let unbekannt = json!({"vorgaenge": [{"vorgang": "anlage_entfernen", "name": "Mulde Süd"}]});
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.konto.ohne_ki();
    p.book.site = Fall::mit_keller().s.site;
    let fall = probe::Fall {
        fach: &fachauftrag::FACHAUFTRAG,
        gut,
        unbekannt,
        stand: |p: &Plan| p.book.site.clone(),
    };
    let v = probe::ablauf(&mut p, &fall);
    let weg = |v: &crate::agent::fachauftraege::Vorschau| {
        let z = v
            .aenderungen
            .iter()
            .find(|z| z.titel.starts_with("Fließweg"));
        z.and_then(|z| z.nachher.clone()).unwrap()
    };
    assert_eq!(weg(&v), "in „Mulde Nord“");
    (fachauftrag::FACHAUFTRAG.ausfuehren)(&mut p, &fall.gut.to_string()).unwrap();
    let mut hand = Fall::neu(Fall::mit_keller().s.site);
    let [a, b] = beiwerte();
    hand.tu(&[mulde(), a, b]).unwrap();
    assert_eq!(p.book.site, hand.s.site);
    // Die Prüfung allein gibt nur Auskunft.
    let frage = json!({"pruefen": true, "wege": [[12, 3]]}).to_string();
    let v = (fachauftrag::FACHAUFTRAG.vorschau)(&p, &frage).unwrap();
    assert!(v.auskunft);
    assert_eq!(weg(&v), "in „Mulde Nord“");
    assert!((fachauftrag::FACHAUFTRAG.ausfuehren)(&mut p, &frage).is_err());
    let f = &fachauftrag::FACHAUFTRAG;
    crate::agent::fachauftraege::Anfrage::neu(&p, f, "Läuft Wasser zum Keller?").unwrap();
}

#[test]
fn wasser_bedienung_am_einstieg() {
    let mut t = Tisch::neu(Fall::mit_keller().s.site, vec2(1440., 900.));
    let vorher = t.p.book.site.clone();
    t.waehle("Lageplan");
    t.waehle("Oberflächenwasser");
    let at = t.ort(12., 3.);
    t.klick(at);
    assert_eq!(t.e().wasser.tropfen.len(), 1);
    // Die Rechnung lief durch und zeigt den Weg im Bild.
    assert!(t.e().wasser.nachher.is_some());
    t.waehle("Rinne setzen");
    for (x, y) in [(9., 7.), (15., 7.)] {
        let at = t.ort(x, y);
        t.klick(at);
    }
    let w = t.e().params.wasser.clone().expect("Rinne");
    assert_eq!(
        (w.anlagen[0].name.as_str(), w.anlagen[0].art),
        ("Rinne", Bauform::Rinne)
    );
    assert_eq!(t.e().wasser.gewaehlt.as_deref(), Some("Rinne"));
    t.waehle("Änderungen prüfen");
    t.waehle("Gelände übernehmen");
    assert!(t.p.land_tools.is_none());
    assert_eq!(t.p.book.site.forms().wasser.unwrap().anlagen.len(), 1);
    assert!(t.p.apply_step(false).unwrap());
    assert_eq!(t.p.book.site, vorher);
}
