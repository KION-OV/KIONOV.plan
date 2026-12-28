//! LAND-10 · Abnahmefall Leitungsquerung mit Baugrube und Stützmauer. Die
//! Sollwerte stehen in Plan-Rust/Test/LAND-10/Handrechnung.md und sind vor dem
//! ersten Vergleich gerechnet. Alle Maße und Quellen sind frei gewählt.
use super::auftrag::Messung;
use super::lauf::{ACHSE, SCHEITEL, SOHLE, UNTEN};
use super::mengen::Art;
use super::pruefung::{deckung, gefaelle, Befund, Ergebnis};
use super::*;
use crate::app::Plan;
use crate::gelaende::Site;
use crate::ifc_schema::Schema;
use crate::kern::Doc;
use eframe::egui::Context;

mod agent;
mod bedienung;

fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn projekt() -> (Doc, Book) {
    let d = Doc::default();
    let b = beispiel::projekt(&d, &Book::default()).unwrap();
    (d, b)
}
fn plan() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    let (d, b) = projekt();
    p.load_project(d, b, "LAND-10");
    p
}
fn tu(d: &Doc, b: &mut Book, v: &Vorgang) -> String {
    let neu = v.anwenden(d, b).unwrap();
    b.aussenleitungen = neu.leitungen;
    neu.text
}
fn nein(d: &Doc, b: &Book, v: &Vorgang) -> String {
    let e = v.anwenden(d, b).unwrap_err();
    assert!(e.ends_with("Keine Änderung."), "{e}");
    e
}
fn gemessen() -> (Doc, Book) {
    let (d, mut b) = projekt();
    for m in beispiel::messungen() {
        tu(&d, &mut b, &m);
    }
    (d, b)
}
fn finde<'a>(r: &'a Ergebnis, t: Teil, text: &str) -> &'a Befund {
    let alle: Vec<&Befund> = r.befunde.iter().filter(|b| b.teil == t).collect();
    alle.iter().find(|b| b.text.contains(text)).unwrap_or_else(|| panic!("{text} fehlt: {alle:#?}"))
}
fn ortungen(r: &Ergebnis, id: u32) -> Vec<f64> {
    r.bedarf.iter().filter(|b| b.leitung == id).map(|b| b.station).collect()
}
const KANAL: Teil = Teil::Leitung(1);
const GAS: Teil = Teil::Leitung(2);
const ANSCHLUSS: Teil = Teil::Leitung(3);

/// Kanal mit Höhen und Durchmesser, auch für die Prüfung der 3D-Ansicht.
pub(crate) fn kanal_setzen(p: &mut Plan) {
    let mut l = beispiel::linie(Sparte::Regenwasser, Zustand::Geplant, Herkunft::Plan, &[[-3., 1.], [-3., 9.]]);
    (l.aussen, l.innen) = (Some(0.2), Some(0.188));
    for (p, z) in l.punkte.iter_mut().zip([-1.2, -1.4]) {
        p.hoehe = beispiel::sohle(z, Herkunft::Plan);
    }
    Vorgang::LeitungSetzen { teil: None, angabe: l }.ausfuehren(p).unwrap();
}

#[test]
fn hoehen_gefaelle_und_ueberdeckung_von_hand() {
    let (d, b) = projekt();
    let r = pruefen(&d, &b);
    let l = r.lauf(1).unwrap();
    nah(l.laenge(), 36.);
    nah(l.kote(SOHLE, 0.).unwrap(), 100.1);
    nah(l.kote(SCHEITEL, 0.).unwrap(), 100.294);
    nah(l.kote(UNTEN, 0.).unwrap(), 100.094);
    nah(l.kote(SCHEITEL, 36.).unwrap(), 99.574);
    nah(gefaelle(l)[0].1.unwrap(), 2.);
    nah(l.rohrlaenge().0, 36_f64.hypot(0.72));
    let [s, u] = deckung(l, &r.profile[&1].bestand).unwrap();
    nah(s, 0.);
    nah(u, 1.106);
    nah(pruefung::hoehe(&r.profile[&1].bestand, 36.).unwrap() - l.kote(SCHEITEL, 36.).unwrap(), 1.826);

    // Hausanschluss mit Zulauf am Schacht.
    let l = r.lauf(3).unwrap();
    let zweiter = 13_f64.sqrt();
    nah(l.laenge(), 10. + zweiter);
    let g: Vec<f64> = gefaelle(l).into_iter().map(|x| x.1.unwrap()).collect();
    nah(g[0], 2.);
    nah(g[1], 5. / zweiter);
    let boden = &r.profile[&3].planung;
    for (s, soll) in [(0., 1.545), (10., 1.745), (10. + zweiter, 1.695)] {
        nah(pruefung::hoehe(boden, s).unwrap() - l.kote(SCHEITEL, s).unwrap(), soll);
    }
    nah(l.rohrlaenge().0, 10_f64.hypot(0.2) + zweiter.hypot(0.05));
    assert_eq!(finde(&r, ANSCHLUSS, "Überdeckung im geplanten Gelände").urteil, Urteil::Abweichung);
    let g = finde(&r, ANSCHLUSS, "Gefälle 1,39 %");
    assert_eq!(g.urteil, Urteil::Abweichung);
    nah(g.station.unwrap(), 10.);
    assert!(g.text.contains("Prüfvorgabe, kein Normwert"), "Die Quelle steht beim Wert");
    nah(b.aussenleitungen.schaechte[&1].tiefe().unwrap(), 2.02);
}

/// Die Gasleitung hat keine Tiefe. Es gibt vier Messstellen und keine Zahl.
#[test]
fn unbekannte_tiefe_fordert_ortungen() {
    let (d, b) = projekt();
    let r = pruefen(&d, &b);
    let l = r.lauf(2).unwrap();
    assert!(l.stellen.iter().all(|s| s.kote == [None; 4] && s.hoehe.is_none()));
    let stationen = ortungen(&r, 2);
    let soll = [8., 30. - 36.7 / 2.05, 18., 30. - 11.3 / 1.95];
    assert_eq!(stationen.len(), soll.len(), "{:?}", r.bedarf);
    for (a, b) in stationen.iter().zip(soll) {
        nah(*a, b);
    }
    assert!(ortungen(&r, 1).is_empty() && ortungen(&r, 3).is_empty());
    // Nichts davon ist schon entschieden.
    let alle: Vec<_> = r.befunde.iter().filter(|b| b.teil == GAS).collect();
    assert!(alle.iter().all(|b| b.urteil == Urteil::Offen), "{alle:#?}");
    for text in ["Tiefe an den Punkten 1, 2 unbekannt", "quert den Aushub", "quert die Mauer", "Querung mit AL-01"] {
        finde(&r, GAS, text);
    }
    assert!(schnitt(&d, &b, pt(0., 12.), pt(40., 12.)).iter().all(|(q, _)| q.len() == 4), "Kein erfundenes Rohr");
}

#[test]
fn baugrube_legt_den_kanal_frei() {
    let (d, b) = projekt();
    let r = pruefen(&d, &b);
    let a = &r.profile[&1].aushub;
    assert_eq!(a.len(), 1, "{a:?}");
    nah(a[0][0][0], 9.95);
    nah(a[0].last().unwrap()[0], 24.05);
    nah(pruefung::hoehe(a, 17.).unwrap(), 98.5);
    let f = finde(&r, KANAL, "Baugrube Keller");
    assert_eq!(f.urteil, Urteil::Abweichung);
    nah(f.station.unwrap(), 24.966 / 1.98 - 2.);
    let soll = "von Station 10,61 m bis 23,26 auf 12,66 m frei, auf 12,46 m verliert sie ihr Auflager.";
    assert!(f.text.contains(soll), "{}", f.text);
    assert!(f.hilfe.contains("Umlegen"));
    // Eine geplante Leitung kommt erst nach dem Hinterfüllen.
    assert_eq!(finde(&r, ANSCHLUSS, "Hinterfüllen").urteil, Urteil::Gut);
    // Stillgelegt ist das erst nach einer Bestätigung unkritisch.
    let mut b = b;
    b.aussenleitungen.leitungen.get_mut(&1).unwrap().zustand = Zustand::Stillgelegt;
    assert_eq!(finde(&pruefen(&d, &b), KANAL, "Baugrube Keller").urteil, Urteil::Offen);
}

#[test]
fn bestaetigte_ortungen_aktualisieren_den_schnitt() {
    let (d, mut b) = projekt();
    let [erste, zweite, dritte] = beispiel::messungen();
    assert!(tu(&d, &mut b, &erste).contains("Scheitel auf 99,80 m"));
    let r = pruefen(&d, &b);
    nah(r.lauf(2).unwrap().kote(SCHEITEL, 8.).unwrap(), 99.8);
    let mauer = r.profile[&2].mauern[0];
    nah(mauer.fuss, 100.9);
    nah(mauer.fuss - r.lauf(2).unwrap().kote(SCHEITEL, mauer.station).unwrap(), 1.1);
    let f = finde(&r, GAS, "Stützmauer 1");
    assert!(f.urteil == Urteil::Offen && f.text.contains("1,10 m unter dem Mauerfuß"), "{f:?}");
    // An der Baugrube bleibt die Tiefe offen.
    assert_eq!(finde(&r, GAS, "quert den Aushub").urteil, Urteil::Offen);
    assert!(!ortungen(&r, 2).is_empty());

    tu(&d, &mut b, &zweite);
    tu(&d, &mut b, &dritte);
    let r = pruefen(&d, &b);
    assert!(ortungen(&r, 2).is_empty(), "{:?}", r.bedarf);
    let (gas, kanal) = (r.lauf(2).unwrap(), r.lauf(1).unwrap());
    nah(gas.kote(SCHEITEL, 18.).unwrap(), 99.9 + 0.6 * 6. / 13.);
    nah(kanal.kote(SCHEITEL, 18.).unwrap(), 99.934);
    nah(gas.kote(UNTEN, 18.).unwrap() - kanal.kote(SCHEITEL, 18.).unwrap(), 99.9 + 3.6 / 13. - 0.063 - 99.934);
    let f = finde(&r, GAS, "Querung mit AL-01");
    assert!(f.urteil == Urteil::Abweichung && f.text.contains("Lichter Abstand 0,180 m"), "{f:?}");
    assert_eq!(finde(&r, GAS, "legt die Leitung").urteil, Urteil::Abweichung);
    // Außerhalb der Messungen bleibt die Leitung ohne Höhe.
    assert!(gas.kote(SCHEITEL, 4.).is_none() && gas.kote(SCHEITEL, 27.).is_none());

    // Gebäudeschnitt längs des Kanals: Rohrquerschnitt der Gasleitung bei x = 20.
    let q = schnitt(&d, &b, pt(0., 12.0001), pt(40., 12.0001));
    let rohr = q.iter().find(|(q, _)| q.len() > 4).expect("Rohr im Schnitt");
    let mitte = rohr.0.iter().map(|p| p[1]).sum::<f64>() / rohr.0.len() as f64;
    assert!((mitte - (100.176923 - 0.0315 - 102.)).abs() < 1e-4, "{mitte}");
}

/// Tiefere Baugrube: Der Schnitt folgt ohne eigene Rechnung an der Leitung.
#[test]
fn geaenderte_baugrube_aendert_das_ergebnis() {
    let (d, mut b) = projekt();
    let vorher = pruefen(&d, &b);
    b.site = Site::leitungsbeispiel(98.).unwrap();
    let r = pruefen(&d, &b);
    // Oberkante bei x = 13,40 − 3,40 · 0,50 = 11,70.
    nah(r.profile[&1].aushub[0][0][0], 9.7);
    let f = |r: &Ergebnis| finde(r, KANAL, "Baugrube Keller").station.unwrap();
    // 98,00 + 2 (13,40 − x) = 100,334 − 0,02 x
    nah(f(&r), 24.466 / 1.98 - 2.);
    assert!(f(&r) < f(&vorher));
}

#[test]
fn ortung_berichtigt_die_lage() {
    let (d, mut b) = projekt();
    let quelle = beispiel::quelle("Suchschachtung");
    let v = Vorgang::OrtungEintragen {
        teil: GAS,
        ort: pt(20.4, 18.),
        messung: Messung::Scheitel(99.9),
        genauigkeit: None,
        quelle: quelle.clone(),
    };
    assert!(tu(&d, &mut b, &v).ends_with("Lage um 0,40 m berichtigt"));
    let l = &b.aussenleitungen.leitungen[&2];
    assert_eq!(l.punkte.len(), 3);
    assert_eq!(l.punkte[1].ort, pt(20.4, 18.));
    assert_eq!(l.punkte[1].lage.as_ref().unwrap().herkunft, Herkunft::Gemessen);
    // Eine zweite Messung daneben ersetzt den Punkt.
    let v = Vorgang::OrtungEintragen { teil: GAS, ort: pt(20.45, 18.1), messung: Messung::Scheitel(99.95), genauigkeit: None, quelle };
    tu(&d, &mut b, &v);
    assert_eq!(b.aussenleitungen.leitungen[&2].punkte.len(), 3);
}

#[test]
fn anforderung_bleibt_bis_zur_messung() {
    let (d, mut b) = projekt();
    let v = |ort| Vorgang::OrtungAnfordern { teil: GAS, ort, grund: "Stützmauer 1".into(), datum: "2026-12-28".into() };
    tu(&d, &mut b, &v(pt(20., 22.)));
    tu(&d, &mut b, &v(pt(20., 12.)));
    assert!(nein(&d, &b, &v(pt(20., 22.1))).contains("schon eine Ortung angefordert"));
    assert_eq!(b.aussenleitungen.ortungen.len(), 2);
    tu(&d, &mut b, &beispiel::messungen()[0]);
    assert_eq!(b.aussenleitungen.ortungen.keys().copied().collect::<Vec<_>>(), [2]);
    tu(&d, &mut b, &Vorgang::OrtungStreichen { nummer: 2 });
    assert!(b.aussenleitungen.ortungen.is_empty());
}

/// Vermutete und ungenaue Lagen ergeben kein sicheres Urteil.
#[test]
fn lagegenauigkeit_bestimmt_das_urteil() {
    let (d, mut b) = projekt();
    let bauen = |b: &mut Book, herkunft, genau, x: f64| {
        let mut l = beispiel::linie(Sparte::Strom, Zustand::Bestand, herkunft, &[[x, 2.], [x, 28.]]);
        l.lage.genauigkeit = genau;
        l.vorgaben.schutzraum = beispiel::vorgabe(1.);
        b.aussenleitungen = Aussenleitungen::default();
        tu(&d, b, &Vorgang::LeitungSetzen { teil: None, angabe: l });
        let r = pruefen(&d, b);
        (r.befunde.iter().find(|b| b.text.contains("Schutzraum · Stützmauer")).map(|b| b.urteil), ortungen(&r, 1).len())
    };
    // Die Mauer endet bei x = 26. Abzüglich der halben Dicke bleiben 0,85 und 1,35 m.
    assert_eq!(bauen(&mut b, Herkunft::Gemessen, Some(0.05), 27.), (Some(Urteil::Abweichung), 0));
    assert_eq!(bauen(&mut b, Herkunft::Gemessen, Some(0.05), 27.5), (None, 0));
    assert_eq!(bauen(&mut b, Herkunft::Plan, Some(0.5), 27.5), (Some(Urteil::Offen), 0));
    let (u, n) = bauen(&mut b, Herkunft::Vermutet, Some(0.5), 27.);
    assert!(u == Some(Urteil::Offen) && n >= 1);
}

#[test]
fn mengen_von_hand() {
    let (d, b) = projekt();
    let m = mengen(&b, &pruefen(&d, &b));
    let wert = |k: &str| m.iter().find(|m| m.schluessel == k).unwrap_or_else(|| panic!("{k}")).clone();
    nah(wert("AL-03/rohr").menge.unwrap(), 13.607898);
    let g = wert("AL-03/graben");
    nah((g.menge.unwrap() * 1e6).round() / 1e6, 20.014089);
    assert_eq!((g.einheit, g.art, g.baustoff.as_str()), ("m³", Art::Graben, "Boden"));
    nah(wert("AS-01/tiefe").menge.unwrap(), 2.02);
    assert_eq!(wert("AL-03/rohr").baustoff, "PP");
    // Unbekannte Tiefe: Länge im Grundriss mit Hinweis. Bestand hat keinen Graben.
    assert_eq!((wert("AL-02/rohr").menge, wert("AL-02/rohr").hinweis.is_empty()), (Some(29.), false));
    assert!(!m.iter().any(|m| m.schluessel == "AL-01/graben"));
    let mut namen: Vec<_> = m.iter().map(|m| &m.schluessel).collect();
    namen.sort();
    namen.dedup();
    assert_eq!(namen.len(), m.len());

    let mut meta = b.meta.clone();
    for lang in 0..4 {
        meta.lang = lang;
        let t = tabelle(&d, &b, &meta).unwrap();
        assert!(t.columns.len() == 8 && t.rows.iter().all(|r| r.len() == 8));
        assert!(t.rows.iter().any(|r| r[5] == if lang == 2 { "20.01" } else { "20,01" }), "{:?}", t.rows);
        assert!(crate::mengen::tables(&d, &b, &meta).iter().any(|x| x.title == t.title));
    }
    assert!(tabelle(&d, &Book::default(), &meta).is_none());
    // Ohne Höhen gibt es keinen Aushub, auch nicht geschätzt.
    let mut b = b;
    b.aussenleitungen.leitungen.get_mut(&3).unwrap().punkte[1].hoehe = None;
    let m = mengen(&b, &pruefen(&d, &b));
    let g = m.iter().find(|m| m.schluessel == "AL-03/graben").unwrap();
    assert!(g.menge.is_none() && g.hinweis.contains("fehlen"));
}

#[test]
fn abgelehnte_eingaben_nennen_den_grund() {
    let (d, b) = projekt();
    let messen = |teil, x, messung| Vorgang::OrtungEintragen {
        teil,
        ort: pt(x, 18.),
        messung,
        genauigkeit: None,
        quelle: beispiel::quelle("Protokoll"),
    };
    let alt = b.aussenleitungen.leitungen[&1].clone();
    let setzen = |teil, f: &dyn Fn(&mut Leitung)| {
        let mut angabe = alt.clone();
        f(&mut angabe);
        Vorgang::LeitungSetzen { teil, angabe }
    };
    for (v, soll) in [
        (messen(ANSCHLUSS, 30., Messung::Scheitel(99.)), "AL-03 ist geplant"),
        (messen(GAS, 26., Messung::Scheitel(99.)), "6,00 m neben AL-02"),
        (messen(Teil::Leitung(9), 20., Messung::Scheitel(99.)), "AL-09 gibt es nicht"),
        (messen(GAS, 20., Messung::Ueberdeckung(-1.)), "zwischen 0 und 50 m"),
        (setzen(Some(KANAL), &|_| {}), "unverändert"),
        (setzen(None, &|l| l.lage.quelle.titel.clear()), "Quelle und deren Stand"),
        (setzen(None, &|l| l.innen = Some(0.3)), "größer als der Außendurchmesser"),
        (setzen(None, &|l| l.punkte[1].an = Some(Anschluss::Schacht(7))), "AS-07 gibt es nicht"),
        (setzen(None, &|l| l.punkte[1].an = Some(Anschluss::Haus("netz/99".into()))), "fehlt im Haus"),
        (setzen(None, &|l| l.punkte[0].ort = pt(38., 12.)), "liegen aufeinander"),
        (Vorgang::Entfernen { teil: Teil::Schacht(3) }, "AS-03 gibt es nicht"),
    ] {
        let e = nein(&d, &b, &v);
        assert!(e.contains(soll), "{soll}: {e}");
    }
    // Ohne Gelände gibt es zu einer Überdeckung keine absolute Höhe.
    let mut ohne = b.clone();
    ohne.site = Site::default();
    assert!(nein(&d, &ohne, &messen(GAS, 20., Messung::Ueberdeckung(1.))).contains("Grundstück"));
    // Zwei Gräben in einer Trasse zählten doppelt.
    let mut v = b.aussenleitungen.leitungen[&3].clone();
    v.trasse = "Straße".into();
    let mut b = b;
    tu(&d, &mut b, &Vorgang::LeitungSetzen { teil: Some(ANSCHLUSS), angabe: v.clone() });
    v.name = "Zweite".into();
    let e = nein(&d, &b, &Vorgang::LeitungSetzen { teil: None, angabe: v });
    assert!(e.contains("genau einer Leitung"), "{e}");
}

#[test]
fn kennungen_kommen_nicht_wieder() {
    let (d, mut b) = projekt();
    let l = b.aussenleitungen.leitungen[&3].clone();
    tu(&d, &mut b, &Vorgang::Entfernen { teil: ANSCHLUSS });
    assert!(tu(&d, &mut b, &Vorgang::LeitungSetzen { teil: None, angabe: l }).starts_with("Leitung AL-04"));
    // Die Leitungen am entfernten Schacht enden frei an derselben Stelle.
    let text = tu(&d, &mut b, &Vorgang::Entfernen { teil: Teil::Schacht(1) });
    assert!(text.contains("2 Leitungspunkte liegen jetzt frei"), "{text}");
    for i in [1, 4] {
        let p = b.aussenleitungen.leitungen[&i].punkte.last().unwrap();
        assert!(p.an.is_none() && p.ort == pt(38., 12.));
    }
}

#[test]
fn ein_schritt_je_aenderung_und_ruecknahme() {
    let mut p = plan();
    for v in beispiel::messungen() {
        let (vorher, schritte) = (p.book.clone(), p.back.len());
        v.ausfuehren(&mut p).unwrap();
        assert_eq!(p.back.len(), schritte + 1);
        let nachher = p.book.clone();
        p.history(false);
        assert!(p.book == vorher);
        p.history(true);
        assert!(p.book == nachher);
    }
}

#[test]
fn speichern_oeffnen_und_alte_datei() {
    use crate::detail::{decode, encode};
    let leer = encode(&Doc::default(), &Book::default());
    assert!(!leer.contains("aussenleitungen"), "Ohne Leitungen steht das Feld nicht in der Datei");
    let (d, b) = gemessen();
    let text = encode(&d, &b);
    let (d2, b2) = decode(text.as_bytes()).unwrap();
    assert_eq!(b2.aussenleitungen, b.aussenleitungen);
    assert!(encode(&d2, &b2) == text);
    assert_eq!(pruefen(&d2, &b2), pruefen(&d, &b));
    // Ein ungültiger Stand wird beim Öffnen abgelehnt.
    let mut kaputt = b.clone();
    kaputt.aussenleitungen.schaechte.clear();
    let e = decode(encode(&d, &kaputt).as_bytes()).err().expect("abgelehnt");
    assert!(e.contains("AS-01 gibt es nicht"), "{e}");
}

/// Die Leitung beginnt am Übergabepunkt des Hausnetzes und folgt ihm.
#[test]
fn hausanschluss_folgt_dem_leitungsnetz() {
    let (d, mut b) = crate::wohnhaus::project().unwrap();
    b.network = crate::netze::trinkwasser::abwassernetz(&b);
    let u = crate::netze::uebergabe::uebergaben(&d, &b);
    let kanal = u.iter().find(|u| u.sparte == Sparte::Schmutzwasser).expect("Kanal").clone();
    let mut l = beispiel::linie(Sparte::Schmutzwasser, Zustand::Geplant, Herkunft::Plan, &[[1., 1.], [60., 40.]]);
    (l.aussen, l.innen) = (Some(0.16), Some(0.15));
    l.punkte[0].an = Some(Anschluss::Haus(kanal.kennung.clone()));
    tu(&d, &mut b, &Vorgang::LeitungSetzen { teil: None, angabe: l });
    let achse = |b: &Book| laeufe(&d, b)[0].stellen[0].kote[ACHSE];
    let l = &laeufe(&d, &b)[0];
    assert_eq!(l.stellen[0].ort, kanal.ort);
    let null = b.site.projektnull();
    nah(achse(&b).unwrap(), kanal.hoehe.unwrap() + null);
    assert!(l.stellen[1].kote[ACHSE].is_none());
    // Tieferer Kanalpunkt im Haus, tieferer Anfang draußen.
    b.network.probe_hoehe(1, -1.2);
    nah(achse(&b).unwrap(), kanal.hoehe.unwrap() + null - 0.2);
    // Fällt der Punkt weg, bleibt die Leitung stehen und meldet sich.
    b.network = Default::default();
    assert!(laeufe(&d, &b)[0].stellen[0].lose);
    finde(&pruefen(&d, &b), KANAL, "Übergabepunkt im Haus fehlt");
}

/// Eine Linie aus einem DXF im Grundstück wird zum Verlauf, ohne Höhe und mit
/// der Datei als Quelle. Ursprung des Plans bei 676000 | 5151000.
#[test]
fn linie_aus_einem_eingelesenen_plan() {
    use crate::grundstueck::{kontext_lesen, Bezug, Grundstueck, Lage, Schritt};
    let dxf = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nGASLEITUNG\n90\n2\n70\n0\n10\n676002\n20\n5150995\n10\n676010\n20\n5150990\n0\nENDSEC\n0\nEOF\n";
    let k = kontext_lesen("Leitungsplan.dxf", dxf.as_bytes(), Some(Bezug::Utm32), None, "Synthetische Testdaten").unwrap();
    let mut g = Grundstueck::neu(Bezug::Utm32).unwrap();
    g.anwenden(Schritt::Kontext(k)).unwrap();
    let mut b = Book::default();
    b.site.grundstueck = Some(Box::new(g.clone()));
    assert_eq!(vorlage::vorlagen(&b).count(), 0, "Ohne Lage im Projekt gibt es keinen Verlauf");
    g.anwenden(Schritt::Lage(Lage { ursprung: [676000., 5151000.], drehung: 0. })).unwrap();
    b.site.grundstueck = Some(Box::new(g));
    let v: Vec<_> = vorlage::vorlagen(&b).collect();
    assert_eq!(v.len(), 1);
    // Norden liegt im Plan oben, y zeigt nach unten.
    for (p, soll) in v[0].punkte.iter().zip([pt(2., 5.), pt(10., 10.)]) {
        nah(p.dist(soll), 0.);
    }
    assert_eq!((v[0].quelle.titel.as_str(), v[0].quelle.stand.as_str()), ("Leitungsplan.dxf", ""));
}

#[test]
fn koerper_in_3d_mit_denselben_hoehen() {
    let (d, b) = projekt();
    let mut z: BTreeMap<[u8; 3], (f64, f64)> = BTreeMap::new();
    flaechen(&d, &b, None, |t, c| {
        for (_, h) in t {
            let e = z.entry(c).or_insert((h, h));
            *e = (e.0.min(h), e.1.max(h));
        }
    });
    // Regenwasser, Schmutzwasser und Schacht. Die Gasleitung hat keine Tiefe.
    assert_eq!(z.len(), 3, "{z:?}");
    let c = Sparte::Regenwasser.farbe().to_be_bytes();
    let (unten, oben) = z[&[c[1], c[2], c[3]]];
    // Scheitel am Anfang und Unterkante am Ende, über Projekt-Null 102,00.
    assert!((oben - (100.294 - 102.)).abs() < 1e-3 && (unten - (99.374 - 102.)).abs() < 1e-3, "{unten} {oben}");
    let mut n = 0;
    let (d, b) = gemessen();
    flaechen(&d, &b, None, |_, c| n += usize::from(c == [0xb0, 0x8a, 0]));
    assert!(n > 0, "Nach der Ortung erscheint die Gasleitung");
}

#[test]
fn ifc_schreibt_nur_bekannte_hoehen() {
    let (d, haus) = crate::wohnhaus::project().unwrap();
    let mut b = beispiel::projekt(&d, &haus).unwrap();
    for schema in Schema::ALLE {
        let zaehlen = |b: &Book| {
            let (t, _) = crate::ifc_check::checked_schema(&d, b, &b.meta, schema).unwrap();
            ["PIPESEGMENT", "DISTRIBUTIONCHAMBERELEMENT"].map(|k| t.matches(&format!("=IFC{k}(")).count())
        };
        let vorher = zaehlen(&haus);
        let ohne = zaehlen(&b);
        assert_eq!([ohne[0] - vorher[0], ohne[1] - vorher[1]], [2, 1], "{schema:?}");
        let mut mit = b.clone();
        for m in beispiel::messungen() {
            tu(&d, &mut mit, &m);
        }
        assert_eq!(zaehlen(&mit)[0] - vorher[0], 3, "{schema:?}");
    }
    b.aussenleitungen = Aussenleitungen::default();
    assert!(b.aussenleitungen.is_empty());
}
