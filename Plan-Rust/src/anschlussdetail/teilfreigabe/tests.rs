//! DET-06 · Abnahmefälle zur Teilfreigabe. Alle Beispiele sind synthetisch, die
//! Sollmaße stehen in `Test/DET-06/Handrechnung.md`.
use super::*;
use crate::{
    agent::fachauftraege::probe::{ablauf, Fall},
    anschlussdetail::{
        tests::{gelesen, nah, plan, vollstaendig, Q},
        verlauf::{ableiten, Ebene, Stellenart},
    },
    detail::{decode, encode},
    detailauftrag::Anschluss,
};
use eframe::egui::Context;
use serde_json::{json, Value};

pub(super) const PERSON: &str = "Probe Person";

/// Vorschlag aus der Handrechnung für Fenster F-10.
pub(super) fn vorschlagen(p: &mut Plan, eingabe: Option<Abdichtung>) {
    let masse = BTreeMap::from([(EINRUECKUNG, 145.), (FUGE, 15.), (ANSCHLAG, 35.)]);
    p.serie_vorbereiten(&[Korrektur { teil: 10, masse, eingabe }], Durch::Hand).unwrap();
    p.campaign.chosen = BTreeSet::from([10]);
    p.campaign.review = true;
}
fn stand(p: &Plan) -> Vec<Gruppenlage> {
    let c = &p.campaign;
    lagen(&c.gruppen.entscheide, &c.gruppen.vorschlaege(&p.ng.drafts, &c.chosen))
}
fn lage(p: &Plan, g: Gruppe) -> Gruppenlage {
    stand(p).into_iter().find(|l| l.gruppe == g).unwrap_or_else(|| panic!("{} fehlt", g.titel()))
}
fn waehlen(p: &mut Plan, g: Gruppe, wahl: Wahl) {
    let l = lage(p, g);
    p.campaign.gruppen.entscheiden(&l, wahl);
    if wahl == Wahl::Uebernehmen {
        p.campaign.gruppen.entscheide.get_mut(&g).unwrap().quelle = Q.into();
    }
    p.campaign.gruppen.name = PERSON.into();
}
/// Rahmen von und bis, Fuge, Anschlag, Dämmung auf dem Rahmen, Rahmen in der
/// Dämmschicht, Stockbreite und außen sichtbare Stockbreite.
pub(super) fn masse(p: &Plan) -> [f64; 8] {
    let d = gelesen(p).0.daten;
    let e = &d.einbau;
    let (von, anschlag) = (e.einbautiefe.mm, e.anschlag_seitlich.mm);
    let (putz, daemmung) = (d.schichten[0].bis, d.schichten[1].bis);
    let breite = d.stock[0];
    [
        von,
        von + e.rahmentiefe.mm,
        e.fuge_seitlich.mm,
        anschlag,
        anschlag - putz,
        daemmung - von,
        breite,
        breite - 2. * anschlag,
    ]
}
pub(super) const BESTAND: [f64; 8] = [155., 237., 12., 28., 18., 15., 1176., 1120.];
pub(super) const NUR_LAGE: [f64; 8] = [145., 227., 15., 28., 18., 25., 1170., 1114.];
const ALLES: [f64; 8] = [145., 227., 15., 35., 25., 25., 1170., 1100.];
pub(super) fn gleich(ist: [f64; 8], soll: [f64; 8]) {
    for (i, (a, b)) in ist.into_iter().zip(soll).enumerate() {
        nah(a, b, &format!("Maß {i}"));
    }
}

/// Abnahme: Dämmanschluss zurückweisen, Lage übernehmen, alles mit einem
/// Schritt zurücksetzen.
#[test]
fn daemmanschluss_zurueckgewiesen_lage_uebernommen_und_in_einem_schritt_zurueck() {
    let mut p = plan();
    gleich(masse(&p), BESTAND);
    vorschlagen(&mut p, None);
    // Der Vorschlag allein ändert nichts.
    gleich(masse(&p), BESTAND);
    let gruppen: Vec<_> = stand(&p).iter().map(|l| l.gruppe).collect();
    assert_eq!(gruppen, [Gruppe::Lage, Gruppe::Daemmanschluss]);

    waehlen(&mut p, Gruppe::Daemmanschluss, Wahl::Zurueckweisen);
    p.campaign.gruppen.entscheide.get_mut(&Gruppe::Daemmanschluss).unwrap().grund = "Falzmaß unklar".into();
    waehlen(&mut p, Gruppe::Lage, Wahl::Uebernehmen);
    let (vorher, schritte) = (p.book.clone(), p.back.len());
    p.take_group().unwrap();
    assert_eq!(p.back.len(), schritte + 1, "Ein Schritt im Verlauf");
    gleich(masse(&p), NUR_LAGE);
    assert!(p.ng.drafts.is_empty() && !p.campaign.open);

    // Quelle, Person und die zurückgewiesenen Werte bleiben nachvollziehbar.
    let n = p.book.history.last().unwrap();
    assert_eq!(n.id, 10);
    let text = n.origin.join("\n");
    assert!(text.contains(&format!("Lage übernommen. Quelle: {Q}. Geprüft von {PERSON}")), "{text}");
    assert!(text.contains(&format!("Dämmanschluss zurückgewiesen von {PERSON}. Grund: Falzmaß unklar.")), "{text}");
    assert!(text.contains("28 mm → 35 mm"), "{text}");

    p.history(false);
    assert!(p.book == vorher, "Der Bestand ist vollständig wieder da");
    gleich(masse(&p), BESTAND);
    p.history(true);
    gleich(masse(&p), NUR_LAGE);
}

#[test]
fn alle_gruppen_uebernehmen_und_nach_dem_speichern_wieder_lesen() {
    let mut p = plan();
    vorschlagen(&mut p, Some(vollstaendig()));
    for g in [Gruppe::Lage, Gruppe::Daemmanschluss, Gruppe::Abdichtung] {
        waehlen(&mut p, g, Wahl::Uebernehmen);
    }
    p.take_group().unwrap();
    gleich(masse(&p), ALLES);
    assert_eq!(gelesen(&p).1.abdichtung, vollstaendig());
    let text = encode(&p.doc, &p.book);
    let (_, book) = decode(text.as_bytes()).unwrap();
    assert!(book.windows == p.book.windows && book.anschlussdetails == p.book.anschlussdetails);
}

#[test]
fn abhaengige_gruppe_nennt_den_grund_und_die_passende_auswahl() {
    let mut p = plan();
    vorschlagen(&mut p, None);
    let k = Korrektur { teil: 10, masse: BTreeMap::from([(UEBERSTAND, 60.)]), eingabe: None };
    p.serie_vorbereiten(&[k], Durch::Hand).unwrap();
    waehlen(&mut p, Gruppe::Lage, Wahl::Zurueckweisen);
    waehlen(&mut p, Gruppe::Daemmanschluss, Wahl::Uebernehmen);
    let vorher = p.book.clone();
    let e = p.take_group().unwrap_err();
    assert!(e.contains("„Dämmanschluss“ hängt an „Lage“. Diese Gruppe ist zurückgewiesen."), "{e}");
    assert!(e.ends_with("Ohne sie passt keine der gewählten Gruppen."), "{e}");

    waehlen(&mut p, Gruppe::Fensterbank, Wahl::Uebernehmen);
    let e = p.take_group().unwrap_err();
    assert!(e.ends_with("Passende Auswahl: Fensterbank."), "{e}");
    assert!(p.book == vorher, "Eine abgelehnte Auswahl ändert nichts");

    // Die Auswahl annehmen: Der Dämmanschluss bleibt offen und liegen.
    let l = stand(&p);
    p.campaign.gruppen.anpassen(&l);
    assert_eq!(lage(&p, Gruppe::Daemmanschluss).wahl, Wahl::Offen);
    p.take_group().unwrap();
    gleich(masse(&p), BESTAND);
    let d = &p.ng.drafts[&10];
    assert_eq!((d.was.projection, d.spec.projection), (60., 60.));
    assert_eq!((d.was.recess, d.spec.recess), (155., 155.));
    assert_eq!((d.was.overlap, d.spec.overlap), (28., 35.));
    assert!(d.fresh(&p.doc, &p.book));
    let offen: Vec<_> = stand(&p).iter().map(|l| (l.gruppe, l.wahl)).collect();
    assert_eq!(offen, [(Gruppe::Daemmanschluss, Wahl::Offen)]);
}

#[test]
fn korrektur_nach_der_entscheidung_verlangt_eine_neue_pruefung() {
    let mut p = plan();
    vorschlagen(&mut p, None);
    waehlen(&mut p, Gruppe::Lage, Wahl::Uebernehmen);
    waehlen(&mut p, Gruppe::Daemmanschluss, Wahl::Uebernehmen);
    let k = Korrektur { teil: 10, masse: BTreeMap::from([(EINRUECKUNG, 140.)]), eingabe: None };
    p.serie_vorbereiten(&[k], Durch::Hand).unwrap();
    // Der Dämmanschluss baut auf der Lage auf und ist mit betroffen.
    assert!(stand(&p).iter().all(|l| l.ueberholt && l.wahl == Wahl::Offen));
    let e = p.take_group().unwrap_err();
    assert_eq!(e, "„Lage“ wurde nach der Entscheidung geändert. Bitte neu prüfen.");
    waehlen(&mut p, Gruppe::Lage, Wahl::Uebernehmen);
    waehlen(&mut p, Gruppe::Daemmanschluss, Wahl::Uebernehmen);
    p.take_group().unwrap();
    nah(masse(&p)[0], 140., "Einrückung");
}

#[test]
fn quelle_name_und_person_sind_pflicht() {
    let mut p = plan();
    vorschlagen(&mut p, None);
    waehlen(&mut p, Gruppe::Lage, Wahl::Uebernehmen);
    let vorher = p.book.clone();
    let e = p.serie_freigeben(Durch::Agent).unwrap_err();
    assert!(e.starts_with("Ein Agent kann keine Gruppe freigeben."), "{e}");
    p.campaign.gruppen.entscheide.get_mut(&Gruppe::Lage).unwrap().quelle = " ".into();
    assert_eq!(p.take_group().unwrap_err(), "„Lage“: Die Quelle der Prüfung fehlt.");
    p.campaign.gruppen.entscheide.get_mut(&Gruppe::Lage).unwrap().quelle = Q.into();
    p.campaign.gruppen.name.clear();
    assert!(p.take_group().unwrap_err().starts_with("Name der prüfenden Person"));
    waehlen(&mut p, Gruppe::Lage, Wahl::Zurueckweisen);
    assert!(p.take_group().unwrap_err().starts_with("Mindestens eine Gruppe übernehmen."));
    assert!(p.book == vorher && p.ng.drafts.contains_key(&10));
}

/// Mit der neuen Lage wird die Fuge breiter: Ein 92 mm breites Band reichte
/// vorher genau, danach fehlen 95 − 92 = 3 mm.
#[test]
fn abdichtung_wird_an_der_neuen_lage_geprueft() {
    let mut p = plan();
    let mut a = vollstaendig();
    a.innen.get_mut(&Anschluss::Laibung).unwrap().breite = Some(92.);
    let mut book = p.book.clone();
    book.anschlussdetails.setzen(10, super::super::Detail { abdichtung: a.clone(), ..Default::default() });
    p.try_commit_all(p.doc.clone(), book, false).unwrap();
    let fehlt = |p: &Plan| -> Vec<Option<f64>> {
        let (g, d) = gelesen(p);
        let v = ableiten(&g, &d.abdichtung, Anschluss::Laibung);
        let zu_schmal = |s: &&crate::anschlussdetail::verlauf::Stelle| {
            s.art == Stellenart::Ueberdeckung && s.ebene == Some(Ebene::Innen)
        };
        v.stellen.iter().filter(zu_schmal).map(|s| s.mm).collect()
    };
    assert!(fehlt(&p).is_empty(), "92 mm reichen im Bestand");
    vorschlagen(&mut p, None);
    waehlen(&mut p, Gruppe::Lage, Wahl::Uebernehmen);
    waehlen(&mut p, Gruppe::Daemmanschluss, Wahl::Zurueckweisen);
    p.take_group().unwrap();
    let ist = fehlt(&p);
    assert_eq!(ist.len(), 1);
    nah(ist[0].unwrap(), 3., "Bandbreite");
}

#[test]
fn angaben_ohne_beleg_bekommen_die_quelle_der_pruefung() {
    let mut p = plan();
    let mut a = vollstaendig();
    a.fugendaemmung.quelle.clear();
    a.luftdichte_ebene.quelle.clear();
    vorschlagen(&mut p, Some(a));
    for g in [Gruppe::Lage, Gruppe::Daemmanschluss, Gruppe::Abdichtung] {
        waehlen(&mut p, g, Wahl::Uebernehmen);
    }
    p.campaign.gruppen.entscheide.get_mut(&Gruppe::Daemmanschluss).unwrap().quelle = "Blatt D".into();
    p.campaign.gruppen.entscheide.get_mut(&Gruppe::Abdichtung).unwrap().quelle = "Blatt A".into();
    p.take_group().unwrap();
    let a = gelesen(&p).1.abdichtung;
    assert_eq!((a.fugendaemmung.quelle.as_str(), a.luftdichte_ebene.quelle.as_str()), ("Blatt D", "Blatt A"));
    // Eigene Quellen bleiben stehen.
    assert_eq!(a.innen[&Anschluss::Laibung].quelle, Q);
}

/// Die Freiräume gehen vor das Detail. Die übernommene Fuge gilt dort mit
/// eigenem Beleg, der Anschlag behält seinen.
#[test]
fn freiraeume_folgen_dem_uebernommenen_mass() {
    let mut p = plan();
    vorschlagen(&mut p, None);
    waehlen(&mut p, Gruppe::Lage, Wahl::Uebernehmen);
    p.campaign.gruppen.entscheide.get_mut(&Gruppe::Lage).unwrap().quelle = "Einbauanleitung 4".into();
    waehlen(&mut p, Gruppe::Daemmanschluss, Wahl::Zurueckweisen);
    p.take_group().unwrap();
    let f = p.book.freiraeume.zu(10).unwrap();
    assert_eq!((f.fuge_seitlich, f.fuge_oben, f.fuge_unten), (Some(15.), Some(15.), Some(15.)));
    assert_eq!((f.anschlag_seitlich, f.anschlag_oben), (Some(28.), Some(28.)));
    assert_eq!(f.quelle, format!("{Q}; Fuge: Einbauanleitung 4"));
    assert_eq!(quelle_ergaenzen(&f.quelle, "Anschlag", "Blatt 2", true), "Fuge: Einbauanleitung 4; Anschlag: Blatt 2");
    assert_eq!(quelle_ergaenzen("Aufmaß", "Fuge", "Blatt; 3", false), "Blatt, 3");
}

/// Zwölf Fenster. F-20 und F-60 sitzen in anderen Wänden und behalten ihre
/// Rahmenlage.
#[test]
fn serie_mit_zwei_abweichenden_waenden_uebernimmt_nur_die_lage() {
    let mut p = Plan::new(&Context::default());
    p.sample_connections();
    assert!(p.campaign.message.is_empty(), "{}", p.campaign.message);
    let bestand: BTreeMap<u32, Spec> = p.ng.drafts.iter().map(|(id, d)| (*id, d.was.clone())).collect();
    assert_eq!(bestand.len(), 12);
    waehlen(&mut p, Gruppe::Lage, Wahl::Uebernehmen);
    waehlen(&mut p, Gruppe::Daemmanschluss, Wahl::Zurueckweisen);
    waehlen(&mut p, Gruppe::Fensterbank, Wahl::Zurueckweisen);
    let (vorher, schritte) = (p.book.clone(), p.back.len());
    p.take_group().unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    for (id, alt) in &bestand {
        let neu = &p.book.windows[id];
        let einrueckung = match id {
            20 => 115.,
            60 => 135.,
            _ => 145.,
        };
        assert_eq!((neu.recess, neu.gap), (einrueckung, 15.), "F-{id}");
        assert_eq!((neu.overlap, neu.projection, neu.slope), (alt.overlap, alt.projection, alt.slope), "F-{id}");
    }
    p.history(false);
    assert!(p.book == vorher);
}

#[test]
fn angaben_der_vorlage_gehen_ohne_nachweis_in_die_serie() {
    let neu = nach_vorlage(&vollstaendig(), &Abdichtung::default());
    assert!(neu.anforderungen.values().all(|a| a.nachweis.is_empty() && !a.quelle.is_empty()));
    // Ein eigener Nachweis zur selben Vorgabe bleibt.
    assert_eq!(nach_vorlage(&vollstaendig(), &vollstaendig()), vollstaendig());
}

#[test]
fn veralteter_bestand_wird_nicht_ueberschrieben() {
    let mut p = plan();
    vorschlagen(&mut p, None);
    waehlen(&mut p, Gruppe::Lage, Wahl::Uebernehmen);
    let mut book = p.book.clone();
    let s = book.walls.get_mut(&1).unwrap();
    (s.insulation, s.core) = (180., 155.);
    let c = &p.campaign;
    let t = Teilfreigabe {
        serie: c.gruppen.vorschlaege(&p.ng.drafts, &c.chosen),
        entscheide: &c.gruppen.entscheide,
        name: PERSON,
        durch: Durch::Hand,
    };
    let e = t.anwenden(&p.doc, &book).err().unwrap();
    assert!(e.contains("hat sich geändert"), "{e}");
}

// --- KI-Agent ---------------------------------------------------------------

fn auftrag() -> Value {
    json!({"vorgang": "vorschlagen", "fenster": [10], "lage": {"einrueckung": 145, "fuge": 15},
        "daemmanschluss": {"ueberdaemmung": 35}, "quellen": {"lage": "Synthetisches Blatt 7"}})
}
fn entwuerfe(p: &Plan) -> String {
    let d: Vec<_> = p.ng.drafts.iter().map(|(id, d)| (id, &d.spec)).collect();
    format!("{d:?}{:?}{:?}", p.campaign.gruppen.eingaben, p.campaign.chosen)
}

#[test]
fn agent_bereitet_vor_und_die_ruecknahme_stellt_den_stand_her() {
    let mut unbekannt = auftrag();
    unbekannt["fenster"] = json!([999]);
    let fall = Fall { fach: &FACHAUFTRAG, gut: auftrag(), unbekannt, stand: entwuerfe };
    let v = ablauf(&mut plan(), &fall);
    assert_eq!(v.betroffen, ["Fenster F-10"]);
    assert!(v.unsicher.iter().any(|t| t.starts_with("„Dämmanschluss“: Die Quelle fehlt noch")), "{:?}", v.unsicher);
    assert!(!v.unsicher.iter().any(|t| t.starts_with("„Lage“")), "{:?}", v.unsicher);
}

#[test]
fn hand_und_agent_erzeugen_denselben_vorschlag_und_nur_die_person_entscheidet() {
    let (mut hand, mut agent) = (plan(), plan());
    vorschlagen(&mut hand, None);
    let vorher = agent.book.clone();
    (FACHAUFTRAG.ausfuehren)(&mut agent, &auftrag().to_string()).unwrap();
    assert_eq!(hand.ng.drafts[&10].spec, agent.ng.drafts[&10].spec);
    assert!(agent.ng.drafts[&10].ai && agent.book == vorher, "Das Projekt bleibt unverändert");
    assert!(stand(&agent).iter().all(|l| l.wahl == Wahl::Offen), "Der Agent entscheidet nichts");
    assert_eq!(agent.campaign.gruppen.entscheide[&Gruppe::Lage].quelle, "Synthetisches Blatt 7");

    // Freigabe, Nachweis und fremde Felder nimmt der Auftrag nicht an.
    for (feld, wert) in [
        ("freigabe", json!(true)),
        ("abdichtung", json!({"anforderungen": {"schlagregen": {"nachweis": "ja"}}})),
        ("abdichtung", json!({"vorwand": {"bezeichnung": "Zarge"}})),
    ] {
        let mut a = auftrag();
        a[feld] = wert;
        assert!((FACHAUFTRAG.vorschau)(&hand, &a.to_string()).is_err(), "{a}");
    }
}
