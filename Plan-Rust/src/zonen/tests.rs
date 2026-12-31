//! ENE-01, KUE-01 · Abnahme und Regeln. Die Sollwerte stehen von Hand
//! gerechnet in `Test/ENE-01/Pruefblatt.csv` und lagen vor dem ersten
//! Programmwert fest.
use super::pruefhaus::{self, bei, quelle, wohnhaus, wohnhaus_mit_keller, zwei_raeume, zwei_zonen, KELLER, RAUM_A, RAUM_B};
use super::stand::{auswerten, Grenzart, Stufe, Summen, Ziel, Zonensoll, Zonenstand, Zonenwert};
use super::uebergabe::{Uebergabe, SCHEMA};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, Fall};
use crate::analyse::raumhuelle::Raumhuelle;
use crate::app::Plan;
use crate::detail::{decode, encode};
use crate::einheiten::Raumbezug;
use crate::kern::Pt;
use crate::mitrechnung::{energie::Energie, Abbruch, Modellstand, Rechner};
use crate::raumdaten::auftrag::{Angabe, Auftrag as Raumauftrag, Bezug};
use crate::rechnung::Rechenstand;
use crate::referenzgebaeude::{wand, zeichnen};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

const PRUEFBLATT: &str = include_str!("../../Test/ENE-01/Pruefblatt.csv");
const GEDULD: Duration = Duration::from_secs(60);

fn soll(kennung: &str) -> f64 {
    let zeile = PRUEFBLATT.lines().find(|z| z.split(';').next() == Some(kennung));
    let zeile = zeile.unwrap_or_else(|| panic!("{kennung} fehlt im Prüfblatt"));
    zeile.split(';').nth(3).unwrap().replace(',', ".").parse().unwrap()
}
#[track_caller]
fn nah(ist: f64, kennung: &str) {
    let soll = soll(kennung);
    assert!((ist - soll).abs() < 1e-3, "{kennung}: {ist:.5} statt {soll:.5}");
}
fn stand(p: &Plan) -> Zonenstand {
    auswerten(&p.doc, &p.book).unwrap()
}
#[track_caller]
fn zone<'a>(s: &'a Zonenstand, name: &str) -> &'a Zonenwert {
    s.zonen.iter().find(|z| z.name == name).unwrap_or_else(|| panic!("{name} fehlt"))
}
/// Außenluft, Erdreich, unbeheizt, Nachbarzone. Ein leeres Kürzel heißt null.
#[track_caller]
fn arten(s: &Summen, soll: [&str; 4]) {
    let liste = [Grenzart::Aussenluft, Grenzart::Erdreich, Grenzart::Unbeheizt, Grenzart::Nachbarzone];
    for (art, k) in liste.into_iter().zip(soll) {
        if k.is_empty() {
            assert_eq!(s.art(art), 0., "{}", art.titel());
        } else {
            nah(s.art(art), k);
        }
    }
    assert_eq!(s.art(Grenzart::Offen), 0.);
}
fn anlegen(name: &str, konditionierung: Konditionierung, raeume: Vec<Raumbezug>) -> Auftrag {
    Auftrag::Anlegen { name: name.into(), konditionierung, raeume }
}
fn umstellen(zone: u32, k: Konditionierung) -> Auftrag {
    Auftrag::Aendern { zone, name: None, konditionierung: Some(k) }
}

// ---- Abnahme ----

#[test]
fn flaechen_je_grenzart_am_wohnhaus_mit_keller() {
    let p = wohnhaus_mit_keller().unwrap();
    let s = stand(&p);
    assert!(!s.vorschlag && s.zonen.len() == 2);
    let (haus, keller) = (zone(&s, "Wohnen und Nebenräume"), zone(&s, "Keller"));
    arten(&haus.summen, ["B1", "B2", "B5", ""]);
    arten(&keller.summen, ["", "K3", "", "K4"]);
    arten(&s.gebaeude, ["G1", "G2", "G3", ""]);
    nah(haus.summen.flaeche, "V1");
    nah(keller.summen.flaeche, "V2");
    nah(haus.summen.volumen, "V3");
    nah(keller.summen.volumen, "V4");
    // Ohne Gelände ist das Erdreich an den Kellerwänden nur angenommen.
    let angenommen: f64 = s.grenzen.iter().filter(|g| g.annahme).map(|g| g.flaeche).sum();
    nah(angenommen, "K1");
    assert!(s.befunde.iter().any(|b| b.text.contains("Geländehöhen fehlen") && b.ziel.is_some()));
    // Die offene Treppe trennt kein Bauteil und steht als Hinweis da.
    assert!(s.befunde.iter().any(|b| b.text.contains("Offene Treppe") && b.text.contains("3,86 m²")));
    // Jede Grenze nennt Bauteil, Herkunft und Fläche.
    assert!(s.grenzen.iter().all(|g| !g.bauteil.is_empty() && !g.herkunft.is_empty() && g.flaeche > 0.));
}

#[test]
fn mit_gelaende_teilt_sich_die_kellerwand() {
    let mut p = wohnhaus_mit_keller().unwrap();
    let mut b = p.book.clone();
    b.site = pruefhaus::gelaende().unwrap();
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let s = stand(&p);
    assert!(s.gelaende.is_some() && s.grenzen.iter().all(|g| !g.annahme));
    arten(&zone(&s, "Keller").summen, ["T2", "T3", "", "K4"]);
    // Oberhalb des Geländes ändert sich nichts.
    arten(&zone(&s, "Wohnen und Nebenräume").summen, ["B1", "B2", "B5", ""]);
}

#[test]
fn gemeinsame_wand_zaehlt_je_zone_einmal_und_im_gebaeude_einmal() {
    let mut p = zwei_zonen().unwrap();
    let s = stand(&p);
    for name in ["Wohnen", "Bad"] {
        let z = zone(&s, name);
        nah(z.summen.flaeche, "Z1");
        arten(&z.summen, ["Z5", "Z1", "", "Z6"]);
    }
    nah(s.gebaeude.art(Grenzart::Aussenluft), "Z7");
    nah(s.gebaeude.art(Grenzart::Nachbarzone), "Z6");
    // Wand und Tür stehen auf beiden Seiten mit derselben Kennung.
    let innen: Vec<_> = s.grenzen.iter().filter(|g| g.gegenraum.is_some()).collect();
    assert_eq!(innen.len(), 4);
    for g in &innen {
        let paar: Vec<_> = innen.iter().filter(|h| h.kennung == g.kennung).collect();
        assert_eq!(paar.len(), 2);
        assert_eq!(Some(paar[0].raum), paar[1].gegenraum);
        assert!((paar[0].flaeche - paar[1].flaeche).abs() < 1e-9);
    }

    // Wird das Bad unbeheizt, wechselt nur die Grenzart.
    umstellen(2, Konditionierung::Unbeheizt).ausfuehren(&mut p).unwrap();
    let s = stand(&p);
    arten(&zone(&s, "Wohnen").summen, ["Z5", "Z1", "Z6", ""]);
    arten(&zone(&s, "Bad").summen, ["Z5", "Z1", "", "Z6"]);
    nah(s.gebaeude.art(Grenzart::Unbeheizt), "Z6");
    assert_eq!(s.gebaeude.art(Grenzart::Nachbarzone), 0.);
}

#[test]
fn innere_last_und_luft_zaehlen_unabhaengig_von_den_zonen_einmal() {
    let mut p = zwei_zonen().unwrap();
    let s = stand(&p);
    let (a, b) = (&zone(&s, "Wohnen").summen, &zone(&s, "Bad").summen);
    nah(a.last.unwrap(), "L1");
    nah(b.last.unwrap(), "L2");
    nah(s.gebaeude.last.unwrap(), "L3");
    for luft in [a.zuluft, a.aus, b.ein, b.abluft] {
        nah(luft.unwrap(), "L4");
    }
    nah(a.aussenluft.unwrap(), "L5");
    // Was fehlt, bleibt offen und wird nicht null.
    assert!(a.abluft.is_none() && b.zuluft.is_none() && b.aussenluft.is_none());

    // Beide Räume in einer Zone: Die Wand ist keine Grenze mehr, die Last
    // bleibt 200 W, die Überströmung hebt sich auf.
    Auftrag::Zuordnen { zone: 1, raeume: vec![bei(0, RAUM_B)] }.ausfuehren(&mut p).unwrap();
    let s = stand(&p);
    let a = &zone(&s, "Wohnen").summen;
    nah(a.last.unwrap(), "L3");
    nah(s.gebaeude.last.unwrap(), "L3");
    assert!(a.ein.is_none() && a.aus.is_none());
    nah(a.art(Grenzart::Aussenluft), "Z7");
    assert_eq!(a.art(Grenzart::Nachbarzone), 0.);
    assert!((a.art(Grenzart::Erdreich) - 2. * soll("Z1")).abs() < 1e-3);
}

// ---- Nichts ändert sich ungefragt ----

type Raumlast = (String, Option<f64>, Option<f64>);
/// Heizlast je Raum und Zahlen der Kennzahlenleiste.
fn kennzahlen(p: &Plan) -> (Vec<Raumlast>, Vec<f64>) {
    let huelle = Raumhuelle::lesen(&p.doc, &p.book);
    let mut rechnung = Rechenstand::default();
    let bilanz = crate::heizlast::Bilanz::neu(&huelle, &p.book.lueftung, &p.book.heizung, &mut rechnung).unwrap();
    let raeume = bilanz.raeume.iter().map(|r| (r.key.clone(), r.huelle, r.summe)).collect();
    let m = Modellstand { doc: p.doc.clone(), book: p.book.clone(), revision: [0, 0] };
    let energie = Energie.rechne(&m, &Abbruch::default()).unwrap().unwrap();
    (raeume, energie.werte.iter().map(|w| w.wert).collect())
}

#[test]
fn ansehen_aendert_weder_projekt_noch_kennzahlen() {
    let mut p = crate::referenzgebaeude::bauen(&crate::referenzwohnhaus::GEBAEUDE).unwrap();
    let (vorher, datei) = (kennzahlen(&p), encode(&p.doc, &p.book));
    let schritte = p.back.len();
    p.zonen.zeigen(0, None);
    p.zonen_abwarten(GEDULD);
    let s = p.zonen.stand().expect("Ergebnis");
    assert!(s.vorschlag && !s.zonen.is_empty() && s.raeume.iter().all(|r| r.zone.is_some()));
    assert!(p.book.zonen.is_empty() && p.back.len() == schritte);
    assert_eq!(encode(&p.doc, &p.book), datei);
    assert!(!datei.contains("\"zonen\""));
    assert_eq!(kennzahlen(&p), vorher);
}

#[test]
fn uebernommener_vorschlag_laesst_heizlast_und_leitwerte_stehen() {
    let mut p = wohnhaus().unwrap();
    let vorher = kennzahlen(&p);
    Auftrag::VorschlagUebernehmen.ausfuehren(&mut p).unwrap();
    assert_eq!(kennzahlen(&p), vorher);
}

#[test]
fn beheizte_zone_geht_der_vermutung_aus_dem_namen_vor() {
    let mut p = zwei_raeume().unwrap();
    let mut a = Angabe::neu(0, Bezug::Punkt(RAUM_B));
    a.name = Some("Technik".into());
    let mut b = p.book.clone();
    b.rooms = Raumauftrag::Benennen { raeume: vec![a] }.anwenden(&p.doc, &p.book).unwrap().0;
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let s = stand(&p);
    assert!(s.zonen.iter().any(|z| z.konditionierung == Konditionierung::Unbeheizt), "Vorschlag aus dem Namen");
    let kalt = kennzahlen(&p).1;
    let alle = vec![bei(0, RAUM_A), bei(0, RAUM_B)];
    anlegen("Alles warm", Konditionierung::Beheizt, alle).ausfuehren(&mut p).unwrap();
    assert_ne!(kennzahlen(&p).1, kalt);
}

// ---- Aufträge ----

#[test]
fn vorschlag_trennt_nach_nutzung_und_ergaenzt_nur_freie_raeume() {
    let mut p = zwei_raeume().unwrap();
    let s = stand(&p);
    assert!(s.vorschlag);
    assert_eq!(zone(&s, "Wohnen und Nebenräume").soll, Zonensoll::Einheitlich { wert: 20., annahme: true });
    assert_eq!(zone(&s, "Bäder").soll, Zonensoll::Einheitlich { wert: 24., annahme: true });

    anlegen("Eigene Zone", Konditionierung::Beheizt, vec![bei(0, RAUM_A)]).ausfuehren(&mut p).unwrap();
    let s = stand(&p);
    let ohne = s.befunde.iter().find(|b| b.text.contains("gehört zu keiner thermischen Zone")).unwrap();
    assert!(ohne.stufe == Stufe::Offen && matches!(ohne.ziel, Some(Ziel::Ort { ix: 0, .. })));
    nah(zone(&s, "Eigene Zone").summen.art(Grenzart::Offen), "Z6");

    Auftrag::VorschlagUebernehmen.ausfuehren(&mut p).unwrap();
    let namen: Vec<_> = p.book.zonen.liste.values().map(|z| (z.name.as_str(), z.raeume.len())).collect();
    assert_eq!(namen, [("Eigene Zone", 1), ("Bäder", 1)]);
    let nochmal = Auftrag::VorschlagUebernehmen.anwenden(&p.doc, &p.book).map(|_| ()).unwrap_err();
    assert!(nochmal.contains("Alle Räume"), "{nochmal}");
}

#[test]
fn jeder_auftrag_ist_ein_schritt_und_laesst_sich_zuruecknehmen() {
    let mut p = zwei_zonen().unwrap();
    let gekuehlt = Some(Konditionierung::BeheiztGekuehlt);
    let auftraege = [
        Auftrag::Aendern { zone: 1, name: Some("Wohnbereich".into()), konditionierung: gekuehlt },
        Auftrag::Kuehlsollwert { zone: 1, wert: 26., quelle: quelle() },
        Auftrag::Heizsollwert { zone: 1, wert: 21., quelle: quelle() },
        Auftrag::InnereLast { raum: bei(0, RAUM_A), wert: 150., quelle: quelle() },
        Auftrag::InnereLastEntfernen { raum: bei(0, RAUM_B) },
        Auftrag::Loesen { raeume: vec![bei(0, RAUM_B)] },
        Auftrag::Zuordnen { zone: 1, raeume: vec![bei(0, RAUM_B)] },
        Auftrag::Anzeigen { sichtbar: true },
        Auftrag::Entfernen { zone: 2 },
    ];
    for a in auftraege {
        // Der Weg des KI-Agenten: derselbe Auftrag als JSON.
        let a = Auftrag::aus_json(&serde_json::to_string(&a).unwrap()).unwrap();
        let (vorher, schritte) = (p.book.clone(), p.back.len());
        a.ausfuehren(&mut p).unwrap_or_else(|e| panic!("{a:?}: {e}"));
        assert_eq!(p.back.len(), schritte + 1, "{a:?}");
        let nachher = p.book.clone();
        p.history(false);
        assert!(p.book.zonen == vorher.zonen && p.book.heizung == vorher.heizung, "{a:?}");
        p.history(true);
        assert!(p.book.zonen == nachher.zonen && p.book.heizung == nachher.heizung, "{a:?}");
    }
    let z = &p.book.zonen.liste[&1];
    assert_eq!((z.name.as_str(), z.kuehlsoll.as_ref().unwrap().wert), ("Wohnbereich", 26.));
    // Der Heizsollwert steht nur in der Heizlast.
    let a = pruefhaus::raum(&p, 0, RAUM_A).unwrap();
    assert_eq!(p.book.heizung.raeume[&a].temperatur.as_ref().unwrap().wert, 21.);
}

#[test]
fn unzulaessige_auftraege_aendern_nichts() {
    let p = zwei_zonen().unwrap();
    let fehler = |a: &Auftrag| a.anwenden(&p.doc, &p.book).map(|_| ()).unwrap_err();
    for (a, teil) in [
        (Auftrag::Entfernen { zone: 9 }, "gibt es nicht"),
        (Auftrag::Zuordnen { zone: 1, raeume: vec![] }, "Mindestens einen Raum"),
        (Auftrag::Zuordnen { zone: 1, raeume: vec![bei(0, Pt::new(50., 50.))] }, "kein geschlossener Raum"),
        (Auftrag::Zuordnen { zone: 1, raeume: vec![bei(0, RAUM_A)] }, "ändert nichts"),
        (anlegen("wohnen", Konditionierung::Beheizt, vec![]), "gibt es schon"),
        (anlegen(" ", Konditionierung::Beheizt, vec![]), "fehlt"),
        (Auftrag::Kuehlsollwert { zone: 1, wert: 26., quelle: quelle() }, "Beheizt und gekühlt"),
        (Auftrag::InnereLast { raum: bei(0, RAUM_A), wert: -1., quelle: quelle() }, "ab 0 W"),
        (Auftrag::InnereLast { raum: bei(0, RAUM_A), wert: f64::NAN, quelle: quelle() }, "ab 0 W"),
    ] {
        let e = fehler(&a);
        assert!(e.contains(teil), "{a:?}: {e}");
    }
    let ohne = Quelle { titel: String::new(), stand: String::new() };
    assert!(!fehler(&Auftrag::Heizsollwert { zone: 1, wert: 21., quelle: ohne }).is_empty());
    assert!(Auftrag::aus_json(r#"{"auftrag":"entfernen","zone":1,"mehr":2}"#).is_err());
}

#[test]
fn unbeheizt_steht_an_zone_heizlast_und_analyse_gleich() {
    let mut p = zwei_zonen().unwrap();
    let b = pruefhaus::raum(&p, 0, RAUM_B).unwrap();
    let kalt = |p: &Plan| [p.book.heizung.unbeheizt(&b), p.book.analysis.unbeheizt(&b)];
    umstellen(2, Konditionierung::Unbeheizt).ausfuehren(&mut p).unwrap();
    assert_eq!(kalt(&p), [true, true]);
    let e = Auftrag::Heizsollwert { zone: 2, wert: 20., quelle: quelle() };
    let e = e.anwenden(&p.doc, &p.book).map(|_| ()).unwrap_err();
    assert!(e.contains("unbeheizt"), "{e}");

    // Die Heizlast stellt den einzigen Raum wieder auf beheizt: Die Zone folgt.
    let mut neu = p.book.clone();
    neu.heizung.unbeheizt_setzen(&b, "Bad", false);
    p.try_commit_all(p.doc.clone(), neu, false).unwrap();
    assert_eq!(kalt(&p), [false, false]);
    assert_eq!(p.book.zonen.liste[&2].konditionierung, Konditionierung::Beheizt);

    // In einer Zone mit zwei Räumen verlässt der geänderte Raum die Zone.
    Auftrag::Zuordnen { zone: 1, raeume: vec![bei(0, RAUM_B)] }.ausfuehren(&mut p).unwrap();
    let mut neu = p.book.clone();
    neu.analysis.unbeheizt_setzen(&b, true);
    p.try_commit_all(p.doc.clone(), neu, false).unwrap();
    assert_eq!(kalt(&p), [true, true]);
    assert!(p.book.zonen.zone_von(&b).is_none());
    assert_eq!(p.book.zonen.liste[&1].konditionierung, Konditionierung::Beheizt);
    // Eine Rücknahme genügt für alles.
    p.history(false);
    assert!(kalt(&p) == [false, false] && p.book.zonen.zone_von(&b).is_some());
}

#[test]
fn fehlender_raum_bleibt_genannt() {
    let mut p = zwei_zonen().unwrap();
    // Ohne Trennwand und Tür bleibt ein Raum übrig.
    let trennwand = wand(&p, (Pt::new(4., 0.), Pt::new(4., 5.))).unwrap();
    let mut d = p.doc.clone();
    d.items.retain(|i| i.id != trennwand && i.host != trennwand);
    p.try_commit_all(d, p.book.clone(), false).unwrap();
    let s = stand(&p);
    assert_eq!(s.raeume.len(), 1);
    assert_eq!(p.book.zonen.liste.len(), 2);
    assert!(s.befunde.iter().any(|b| b.stufe == Stufe::Offen && b.text.contains("fehlt im Modell")));
}

#[test]
fn luecke_in_der_huelle_fuehrt_zur_stelle() {
    let mut p = zwei_zonen().unwrap();
    let vorher = stand(&p).offen();
    // Raumhohe Innenwand mit zwei Seiten im selben Raum. Weiterhin anklickbar.
    let innen = (Pt::new(0., 1.2), Pt::new(1.5, 1.2));
    zeichnen(&mut p, 2.5, &[(innen, 0.1)]).unwrap();
    let innen_id = wand(&p, innen).unwrap();
    let s = stand(&p);
    let ort = Ziel::Bauteil { ix: 0, id: innen_id };
    assert_eq!(s.offen(), vorher, "{:?}", s.befunde);
    assert_eq!(s.befunde.iter().filter(|b| b.ziel == Some(ort)
        && b.stufe == Stufe::Hinweis && b.text.contains("Innenwand")).count(), 1);
    p.perspective = true;
    p.zonen_sprung(ort);
    assert!(!p.perspective && p.book.index() == ort.geschoss());

    // Ein freier Anschluss außerhalb der Hülle bleibt am betroffenen Bauteil offen.
    let aussen = (Pt::new(0., 3.8), Pt::new(-1.5, 3.8));
    zeichnen(&mut p, 2.5, &[(aussen, 0.1)]).unwrap();
    let aussen_id = wand(&p, aussen).unwrap();
    let s = stand(&p);
    let b = s.befunde.iter().find(|b| b.text.starts_with("Lücke in der Hülle")
        && b.stufe == Stufe::Offen && b.ziel == Some(Ziel::Bauteil { ix: 0, id: aussen_id }))
        .expect("Offener Wandabschnitt außerhalb des Raums");
    assert!(s.offen() > vorher && !s.befunde.iter().any(|b| b.ziel == Some(ort) && b.stufe == Stufe::Offen));
    let ziel = b.ziel.expect("Stelle");
    p.perspective = true;
    p.zonen_sprung(ziel);
    assert!(!p.perspective && p.book.index() == ziel.geschoss());
}

// ---- Datei, Hintergrund, Übergabe, KI-Agent ----

#[test]
fn speichern_laden_und_aeltere_dateien() {
    let p = zwei_zonen().unwrap();
    let voll: Value = serde_json::from_str(&encode(&p.doc, &p.book)).unwrap();
    let (d, b) = decode(voll.to_string().as_bytes()).unwrap();
    assert!(d == p.doc && b.zonen == p.book.zonen);

    // So sieht eine Datei aus der Zeit vor den Zonen aus.
    let mut alt = voll.clone();
    assert!(alt["cad_ng"].as_object_mut().unwrap().remove("zonen").is_some());
    let (d, b) = decode(alt.to_string().as_bytes()).unwrap();
    assert!(b.zonen.is_empty());
    let neu: Value = serde_json::from_str(&encode(&d, &b)).unwrap();
    assert_eq!(neu, alt, "Laden und Speichern ergänzt nichts");

    // Ein Raum in zwei Zonen wird beim Öffnen abgelehnt.
    let mut doppelt = voll;
    let raeume = doppelt["cad_ng"]["zonen"]["liste"]["1"]["raeume"].clone();
    doppelt["cad_ng"]["zonen"]["liste"]["2"]["raeume"] = raeume;
    assert!(decode(doppelt.to_string().as_bytes()).is_err());
}

#[test]
fn beim_zeichnen_bleibt_das_letzte_ergebnis_stehen() {
    let mut p = zwei_zonen().unwrap();
    p.zonen.zeigen(1, Some(1));
    p.zonen_abwarten(GEDULD);
    let alt = p.zonen.stand().unwrap();
    zeichnen(&mut p, 2.5, &[((Pt::new(0., 2.), Pt::new(4., 2.)), 0.1)]).unwrap();
    // Vor dem nächsten Takt steht unverändert das alte Ergebnis da.
    assert!(Arc::ptr_eq(&alt, &p.zonen.stand().unwrap()));
    p.zonen_abwarten(GEDULD);
    let neu = p.zonen.stand().unwrap();
    assert_eq!((alt.raeume.len(), neu.raeume.len()), (2, 3));
}

#[test]
fn uebergabe_nennt_jede_flaeche_einmal() {
    let mut p = zwei_zonen().unwrap();
    umstellen(2, Konditionierung::Unbeheizt).ausfuehren(&mut p).unwrap();
    let u = Uebergabe::aus(&stand(&p));
    assert!(u.schema == SCHEMA && u.bestaetigt);
    let innen: Vec<_> = u.inhalt.grenzen.iter().filter(|g| g.gegenraum.is_some()).collect();
    assert_eq!(innen.len(), 2);
    // Aus Sicht des beheizten Raums.
    assert!(innen.iter().all(|g| g.art == Grenzart::Unbeheizt && g.zone == "TZ-01"));
    nah(innen.iter().map(|g| g.flaeche).sum(), "Z6");
    let lasten = u.inhalt.raeume.iter().filter_map(|r| r.innere_last.as_ref());
    nah(lasten.map(|w| w.wert).sum(), "L3");
    // Offen ist null und nicht 0. Ein unbeheizter Raum hat keinen Heizsollwert.
    let v: Value = serde_json::from_str(&u.json()).unwrap();
    let raeume = v["inhalt"]["raeume"].as_array().unwrap();
    let bad = raeume.iter().find(|r| r["zone"] == "TZ-02").unwrap();
    assert!(bad["zuluft"].is_null() && bad["heizsoll"].is_null());
    assert_eq!(Uebergabe::aus(&stand(&p)).pruefsumme, u.pruefsumme);
    // Die Summen sind mit Eingaben und Verfahren nachvollziehbar.
    nah(u.rechnung.wert("last_gebaeude.summe").unwrap(), "L3");
    assert!(v["rechnung"].is_object());
}

#[test]
fn ki_agent_arbeitet_mit_demselben_auftrag() {
    let mut p = zwei_zonen().unwrap();
    let raeume = json!([{"geschoss": 0, "raum": {"nummer": "2"}}]);
    let gut = json!({"auftrag": "zuordnen", "zone": 1, "raeume": raeume});
    let unbekannt = json!({"auftrag": "zuordnen", "zone": 9, "raeume": raeume});
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut, unbekannt, stand: |p| p.book.zonen.clone() });
    assert!(v.betroffen.contains(&"Wohnen".to_owned()) && v.betroffen.contains(&"Bad".to_owned()));
    // Eine Last ohne Quelle erreicht den Plan nicht.
    let ohne = json!({"auftrag": "innere_last", "raum": {"geschoss": 0, "raum": {"nummer": "1"}}, "wert": 100});
    assert!(Auftrag::aus_json(&ohne.to_string()).is_err());
}

#[test]
fn keller_ist_im_wohnhaus_ein_schritt() {
    let mut p = wohnhaus().unwrap();
    Auftrag::VorschlagUebernehmen.ausfuehren(&mut p).unwrap();
    let schritte = p.back.len();
    let raeume = KELLER.map(|k| bei(0, k)).to_vec();
    anlegen("Keller", Konditionierung::Unbeheizt, raeume).ausfuehren(&mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    assert_eq!(p.book.heizung.raeume.values().filter(|r| r.unbeheizt).count(), 3);
    p.history(false);
    assert!(p.book.heizung.raeume.values().all(|r| !r.unbeheizt));
}
