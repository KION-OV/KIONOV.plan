//! PLN-16 · Abnahme der Werkblätter gegen die Handrechnung. Die Sollwerte
//! stehen in `Test/PLN-16/Pruefblatt.csv` und stammen nicht aus dem Programm.
//! Die Blätter im Planbuch prüft `planbuch/werkblatttest.rs`.
use super::blatt::Blatt;
use super::*;
use crate::app::Plan;
use crate::ausfuehrung::mass::{lesen, mm};
use crate::ausfuehrung::Schreibweise;
use crate::kern::{Item, Kind, Pt};
use crate::listen::{self, Spalte};
use crate::oeffnung::{Auftrag as Oeffnung, Bezug};
use crate::planbuch::blattangaben::Gruppe;
use crate::planbuch::blattarten::Vorlage;
use crate::planblatt::Mark;
use crate::referenzgebaeude::{ausfuehren, bauen, geschoss, leer};
use crate::{referenzhotel, referenzwohnhaus};
use eframe::egui::Context;

const PRUEFBLATT: &str = include_str!("../../../Test/PLN-16/Pruefblatt.csv");
const EG: usize = 1;

fn soll(kennung: &str) -> (f64, f64) {
    let zeile = PRUEFBLATT.lines().find(|z| z.split(';').next() == Some(kennung)).unwrap_or_else(|| panic!("{kennung} fehlt"));
    let f: Vec<&str> = zeile.split(';').collect();
    (f[2].parse().unwrap(), f[4].parse().unwrap())
}
fn pruefe(kennung: &str, wert: f64) {
    let (s, toleranz) = soll(kennung);
    assert!((wert - s).abs() <= toleranz + 1e-9, "{kennung}: {wert} statt {s}");
}
/// Prüft einen Wert der Zeichnung in Millimetern gegen das Prüfblatt in Metern.
fn pruefe_mm(kennung: &str, wert: i64) {
    let s = mm(soll(kennung).0);
    assert!((wert - s).abs() <= 1, "{kennung}: {wert} mm statt {s} mm");
}

/// Texte brauchen die Schriften des Fensters.
fn schrift() -> Context {
    let c = Context::default();
    let _ = Plan::new(&c);
    c
}
/// Referenzwohnhaus nach dem Umbau.
fn haus() -> Box<Plan> {
    bauen(&referenzwohnhaus::GEBAEUDE).unwrap()
}
fn hotel() -> Box<Plan> {
    let mut p = leer(referenzhotel::NAME);
    ausfuehren(&mut p, referenzhotel::GEBAEUDE.neubau).unwrap();
    p
}
type Zeichner = fn(&Vorlage<'_>) -> Result<Blatt, String>;
fn blatt(p: &Plan, objekt: &str, f: Zeichner) -> Blatt {
    let v = Vorlage { doc: &p.doc, book: &p.book, objekt, massstab: 20, meta: &p.book.meta, zahlen: 0 };
    let b = f(&v).unwrap();
    assert!(!b.d.marks.is_empty());
    b
}
/// Eine Maßkette, wie sie auf dem Blatt steht, in Millimetern.
fn kette(b: &Blatt, key: &str) -> Vec<i64> {
    let k = b.ketten.iter().find(|k| k.schluessel == key).unwrap_or_else(|| {
        panic!("{key} fehlt: {:?}", b.ketten.iter().map(|k| &k.schluessel).collect::<Vec<_>>())
    });
    k.zahlen.iter().map(|z| lesen(z, Schreibweise::Baumass).unwrap()).collect()
}
#[track_caller]
fn nah(ist: &[i64], soll: &[i64]) {
    assert!(ist.len() == soll.len() && ist.iter().zip(soll).all(|(a, b)| (a - b).abs() <= 1), "{ist:?} statt {soll:?}");
}
fn hat(b: &Blatt, text: &str) -> bool {
    b.d.marks.iter().any(|m| matches!(m, Mark::Text(_, t, ..) if t.contains(text)))
}
fn oeffnung(p: &Plan, ix: usize, f: impl Fn(&Item) -> bool) -> Item {
    let d = p.book.house.as_ref().unwrap().doc(&p.doc, ix);
    d.items.iter().find(|i| f(i)).unwrap().clone()
}
/// Fenster in der Nordwand des Erdgeschosses bei x = 1,80.
fn fenster(p: &Plan) -> Item {
    oeffnung(p, EG, |i| i.kind == Kind::Window && ((i.a + i.b) * 0.5).dist(Pt::new(1.8, 0.)) < 0.01)
}
fn typ_von(p: &Plan, art: Art, id: u32) -> typen::Gruppe {
    typen::gruppen(&p.doc, &p.book, art).into_iter().find(|g| g.ids.iter().any(|x| x.1 == id)).unwrap()
}
fn fensterzeichnung(v: &Vorlage<'_>) -> Result<Blatt, String> {
    fensterblatt::zeichnung(v, Art::Fenster)
}
fn tuerzeichnung(v: &Vorlage<'_>) -> Result<Blatt, String> {
    fensterblatt::zeichnung(v, Art::Tuer)
}

#[test]
fn fensterblatt_hat_die_masse_der_handrechnung() {
    let _c = schrift();
    let p = haus();
    let g = typ_von(&p, Art::Fenster, fenster(&p).id);
    let typ = typen::lesen(&p.doc, &p.book, Art::Fenster, &g.objekt()).unwrap();
    let (stock, licht) = (typ.stock.unwrap(), typ.licht.unwrap());
    pruefe("F1", stock[0] * 1000.);
    pruefe("F2", stock[1] * 1000.);
    pruefe("F3", licht[0] * 1000.);
    pruefe("F4", licht[1] * 1000.);
    pruefe("F8", typ.stueck() as f64);
    let mut stueck: Vec<usize> = typ.varianten.iter().map(|v| v.nummern.len()).collect();
    stueck.sort_unstable();
    assert_eq!(stueck.len(), 2, "Mauerwerk und Brettsperrholz");
    pruefe("F9", stueck[0] as f64);
    pruefe("F10", stueck[1] as f64);

    let b = blatt(&p, &g.objekt(), fensterzeichnung);
    nah(&kette(&b, "ansicht:breite:teilung"), &[15, 80, 610, 100, 610, 80, 15]);
    pruefe("F5", kette(&b, "ansicht:breite:teilung")[2] as f64);
    nah(&kette(&b, "ansicht:breite:rahmen"), &[1480]);
    nah(&kette(&b, "ansicht:breite:rohbau"), &[1510]);
    nah(&kette(&b, "ansicht:hoehe:teilung"), &[30, 80, 1180, 80, 15]);
    nah(&kette(&b, "ansicht:hoehe:rahmen"), &[1340]);
    nah(&kette(&b, "ansicht:hoehe:rohbau"), &[900, 1385, 445]);
    nah(&kette(&b, "schnitt:0:bruestung"), &[900]);
    // Von innen nach außen gelesen: 36 cm weniger 90 und 80 mm.
    nah(&kette(&b, "grund:0:rahmenlage"), &[190, 80, 90]);
    // Alle acht Nummern stehen auf dem Blatt.
    for o in &typ.orte {
        assert!(hat(&b, &o.nummer), "{} fehlt", o.nummer);
    }
    // Glas ist im Referenzhaus nicht eingetragen und wird nicht erfunden.
    assert!(b.offen.iter().any(|t| t.contains("Glas") || t.contains("Verglasung")), "{:?}", b.offen);
}

#[test]
fn tuerblatt_hat_die_masse_der_handrechnung() {
    let _c = schrift();
    let p = haus();
    let innen = oeffnung(&p, EG, |i| {
        i.kind == Kind::Door && p.book.oeffnungen.zu(i.id).is_some_and(|a| a.vorlage == "tuer_innen")
    });
    let g = typ_von(&p, Art::Tuer, innen.id);
    let typ = typen::lesen(&p.doc, &p.book, Art::Tuer, &g.objekt()).unwrap();
    let (stock, licht) = (typ.stock.unwrap(), typ.licht.unwrap());
    pruefe("T1", stock[0] * 1000.);
    pruefe("T2", stock[1] * 1000.);
    pruefe("T3", licht[0] * 1000.);
    pruefe("T4", licht[1] * 1000.);
    pruefe("T5", typ.stueck() as f64);
    let mut stueck: Vec<usize> = typ.varianten.iter().map(|v| v.nummern.len()).collect();
    stueck.sort_unstable();
    assert_eq!(stueck.iter().sum::<usize>(), 11);
    let b = blatt(&p, &g.objekt(), tuerzeichnung);
    nah(&kette(&b, "ansicht:breite:teilung"), &[10, 30, 805, 30, 10]);
    nah(&kette(&b, "ansicht:breite:rohbau"), &[885]);
    nah(&kette(&b, "ansicht:hoehe:teilung"), &[1970, 30, 10]);
    // Wand 24 und Wand 12 nach ihrer Dicke aus dem Modell gezählt.
    let dicke = |ix: usize, id: u32| {
        let d = p.book.house.as_ref().unwrap().doc(&p.doc, ix);
        let o = d.items.iter().find(|i| i.id == id).unwrap();
        typen::wand_zu(d, o).unwrap().thick
    };
    let in_wand = |soll: f64| typ.orte.iter().filter(|o| (dicke(o.ix, o.id) - soll).abs() < 0.021).count() as f64;
    pruefe("T6", in_wand(0.24));
    pruefe("T7", in_wand(0.12));
}

/// Abnahme: Zeichnung, Stückzahl und Liste ändern sich gemeinsam.
#[test]
fn geaendertes_fenster_aendert_zeichnung_stueckzahl_und_liste() {
    let _c = schrift();
    let mut p = haus();
    let id = fenster(&p).id;
    let alt = typ_von(&p, Art::Fenster, id);
    let objekt = alt.objekt();
    let liste = |p: &Plan| {
        let mut out: Vec<String> = listen::zeilen(&p.doc, &p.book, listen::Art::Fenster)
            .iter()
            .filter(|z| z.objekt.is_some())
            .filter_map(|z| z.angaben.get(&Spalte::Rohbau).cloned())
            .collect();
        out.sort();
        out
    };
    let vorher = liste(&p);
    geschoss(&mut p, EG).unwrap();
    Oeffnung::Masse { id, bezug: Bezug::Rohbau, breite: Some(1.76), hoehe: None, bruestung: None }.ausfuehren(&mut p).unwrap();

    let neu = typ_von(&p, Art::Fenster, id);
    let typ = typen::lesen(&p.doc, &p.book, Art::Fenster, &neu.objekt()).unwrap();
    pruefe("G1", typ.stock.unwrap()[0] * 1000.);
    pruefe("G4", typ.stueck() as f64);
    let rest = alt.ids.iter().find(|x| x.1 != id).unwrap().1;
    let rest = typen::lesen(&p.doc, &p.book, Art::Fenster, &typ_von(&p, Art::Fenster, rest).objekt()).unwrap();
    pruefe("G3", rest.stueck() as f64);

    let b = blatt(&p, &neu.objekt(), fensterzeichnung);
    pruefe("G2", kette(&b, "ansicht:breite:teilung")[2] as f64);
    nah(&kette(&b, "ansicht:breite:rahmen"), &[1730]);

    // Die Fensterliste nennt gleich viele Fenster, eines mit dem neuen Maß.
    let nachher = liste(&p);
    assert_eq!(nachher.len(), vorher.len());
    let zahl = |l: &[String], t: &str| l.iter().filter(|x| x.as_str() == t).count();
    assert_eq!((zahl(&vorher, "1510 × 1385"), zahl(&nachher, "1510 × 1385")), (8, 7), "{nachher:?}");
    assert_eq!(zahl(&nachher, "1760 × 1385"), 1);

    // Ein altes Blatt bleibt gültig und nennt, was nicht mehr dazugehört.
    let g = typen::aufloesen(&p.doc, &p.book, Art::Fenster, &objekt).unwrap();
    let b = blatt(&p, &objekt, fensterzeichnung);
    if g.merkmal != alt.merkmal {
        assert!(b.offen.iter().any(|t| t.contains("eigener Typ")), "{:?}", b.offen);
    }
}

#[test]
fn treppe_ergibt_geschosshoehe_und_lauflaenge() {
    let _c = schrift();
    let p = haus();
    let gerade = treppendaten::kennungen(&p.book)
        .into_iter()
        .map(|k| k.schluessel())
        .find(|k| treppendaten::lesen(&p.book, k).is_ok_and(|t| (t.laenge - 4.32).abs() < 0.001 && (t.hoehe - 3.06).abs() < 0.001))
        .expect("Treppe vom Erdgeschoss ins Obergeschoss");
    let t = treppendaten::lesen(&p.book, &gerade).unwrap();
    pruefe("S1", t.steigungen as f64 * t.steigung);
    pruefe("S2", t.steigung);
    pruefe("S3", t.laeufe[0].auftritte as f64 * t.auftritt);
    pruefe("S4", t.auftritt);
    pruefe("S5", t.durchgang);
    let loch = [(t.loch.1.x - t.loch.0.x).abs(), (t.loch.1.y - t.loch.0.y).abs()];
    pruefe("S6", loch[0].max(loch[1]));
    pruefe("S7", loch[0].min(loch[1]));

    let b = blatt(&p, &gerade, treppenplan::zeichnung);
    let hoehen = kette(&b, "schnitt:steigungen");
    nah(&hoehen, &[180; 17]);
    assert_eq!(hoehen.iter().sum::<i64>(), kette(&b, "schnitt:geschosshoehe")[0]);
    pruefe_mm("S1", hoehen.iter().sum());
    let auftritte = kette(&b, "schnitt:auftritte");
    nah(&auftritte, &[270; 16]);
    assert_eq!(auftritte.iter().sum::<i64>(), kette(&b, "schnitt:lauflinie")[0]);
    pruefe_mm("S3", auftritte.iter().sum());
    pruefe_mm("S5", kette(&b, "durchgang")[0]);
    for wort in ["Handlauf", "Unterschneidung"] {
        assert!(b.offen.iter().any(|t| t.contains(wort)), "{wort}: {:?}", b.offen);
    }
}

#[test]
fn hoteltreppe_mit_podest() {
    let _c = schrift();
    let p = hotel();
    let k = treppendaten::kennungen(&p.book)[0].schluessel();
    let t = treppendaten::lesen(&p.book, &k).unwrap();
    assert_eq!((t.steigungen, t.laeufe.len(), t.podeste.len()), (20, 2, 1));
    for l in &t.laeufe {
        assert_eq!(l.steigungen, 10);
        pruefe("H1", l.auftritte as f64);
        pruefe("H2", l.laenge());
    }
    assert_eq!(t.podeste[0].nach, 10);
    let b = blatt(&p, &k, treppenplan::zeichnung);
    let hoehen = kette(&b, "schnitt:laufhoehen");
    assert_eq!(hoehen.len(), 2);
    assert!((hoehen[0] - hoehen[1]).abs() <= 1, "{hoehen:?}");
    assert_eq!(hoehen.iter().sum::<i64>(), kette(&b, "schnitt:geschosshoehe")[0]);
    let laeufe = kette(&b, "schnitt:laeufe");
    assert_eq!(laeufe.len(), 3, "Lauf, Podest, Lauf");
    pruefe_mm("H2", laeufe[0]);
    pruefe_mm("H2", laeufe[2]);
    // Breite beider Läufe samt Auge steht als Teil der Kette im Grundriss.
    let breite: i64 = mm(soll("H3").0);
    let k0 = kette(&b, "treppe:breite:0");
    let summe = |n: usize| k0.windows(n).any(|w| (w.iter().sum::<i64>() - breite).abs() <= 1);
    assert!((1..=k0.len()).any(summe), "{k0:?}");
    assert!(b.ketten.iter().any(|k| k.schluessel.starts_with("gelaender:")));
}

/// Die Wandseite, die in diese Richtung vom Raum weg liegt.
fn seite(bad: &baddaten::Bad, aussen: Pt) -> (String, &baddaten::Wandseite) {
    let passt = |s: &baddaten::Wandseite| baddaten::dot(s.richtung().1, aussen) < -0.99;
    let i = bad.seiten.iter().position(passt).unwrap();
    (abwicklung::buchstabe(i), &bad.seiten[i])
}
const NORD: Pt = Pt { x: 0., y: -1. };
const OST: Pt = Pt { x: 1., y: 0. };
const SUED: Pt = Pt { x: 0., y: 1. };
const WEST: Pt = Pt { x: -1., y: 0. };

#[test]
fn badplan_hat_achsen_anschluesse_und_vorwand() {
    let _c = schrift();
    let mut p = hotel();
    let key = beispiel::raum(&p).unwrap();
    beispiel::einrichten(&mut p).unwrap();
    assert_eq!(beispiel::raum(&p).unwrap(), key);
    let bad = baddaten::lesen(&p.doc, &p.book, &key).unwrap();
    assert_eq!(bad.seiten.len(), 4);
    let (n, nord) = seite(&bad, NORD);
    let (o, ost) = seite(&bad, OST);
    let (s, sued) = seite(&bad, SUED);
    let (w, _) = seite(&bad, WEST);
    pruefe("B1", nord.laenge);
    pruefe("B2", ost.laenge);
    pruefe("B3", bad.decke - bad.boden);
    pruefe("B4", ost.oeffnungen[0].von);
    let achse = |art: &str| {
        let i = bad.objekte.iter().position(|o| o.art == art).unwrap();
        nord.stellen.iter().find(|t| t.objekt == i).and_then(|t| t.achse).unwrap()
    };
    pruefe("B5", achse("WC"));
    pruefe("B6", achse("Waschtisch"));
    pruefe("B7", sued.stellen[0].von);
    pruefe("B8", ost.laenge - nord.vorwand().unwrap().dicke);
    // Fliesen auf drei Wänden, 2 m hoch. Die Nordwand bleibt offen.
    for x in [ost, sued] {
        assert!(x.bekleidung.iter().any(|b| b.belag && (b.z[1] - bad.boden - 2.).abs() < 0.0005), "{:?}", x.bekleidung);
    }
    assert!(bad.offen.iter().any(|t| t.contains(&format!("Wandbelag ist nicht eingegeben an Wand {n}."))), "{:?}", bad.offen);
    // Anschlüsse am Waschtisch mit ihrer Höhe über dem fertigen Fußboden.
    let hoehen: Vec<(bool, i64)> = nord.anschluesse.iter().map(|x| &bad.anschluesse[x.0]).map(|a| (a.abwasser, mm(a.hoehe))).collect();
    assert_eq!(hoehen, [(false, 550), (true, 500)]);
    assert!(bad.offen.iter().any(|t| t.contains("Trinkwasseranschluss") && t.contains("WC") && !t.contains("Waschtisch")), "{:?}", bad.offen);

    let b = blatt(&p, &key, badplan::zeichnung);
    nah(&kette(&b, &format!("wand:{n}:achsen")), &[350, 850, 640]);
    nah(&kette(&b, &format!("wand:{o}:achsen")), &[598, 885, 557]);
    nah(&kette(&b, &format!("wand:{s}:achsen")), &[890, 950]);
    nah(&kette(&b, &format!("wand:{w}:achsen")), &[950, 1090]);
    nah(&kette(&b, &format!("bad:{n}:vorwand")), &[150, 1890]);
    nah(&kette(&b, &format!("wand:{n}:laenge")), &[1840]);
    assert!(hat(&b, "Vor dem Waschtisch"));
    // Vorwand und Fliesen stehen mit ihren Schichten in der Aufbautenliste.
    for x in bad.seiten.iter().flat_map(|s| &s.bekleidung) {
        assert!(b.angaben.aufbauten.iter().any(|a| a.name == x.name), "{} fehlt", x.name);
    }
    // Die Nordwand trägt ihr Gesamtmaß an der Kette der Achsen.
    let z = b.abschluss();
    let k = z.angaben.ketten.iter().find(|k| k.masse.len() == 3 && k.name == format!("Wand {n}, Achsen")).unwrap();
    assert_eq!(k.gesamt.as_ref().map(|m| mm(m.wert)), Some(1840));
    for kurz in ["TW", "AW", "OKFF"] {
        assert!(z.angaben.legende.iter().any(|l| l.gruppe == Gruppe::Kuerzel && l.schluessel == kurz), "{kurz} fehlt");
    }
}

#[test]
fn leeres_bad_nennt_alles_fehlende() {
    let _c = schrift();
    let p = hotel();
    let key = beispiel::raum(&p).unwrap();
    let b = blatt(&p, &key, badplan::zeichnung);
    for wort in ["Sanitärobjekte", "Wandbelag", "Bewegungsflächen"] {
        assert!(b.offen.iter().any(|t| t.contains(wort)), "{wort}: {:?}", b.offen);
    }
    assert!(b.ketten.iter().any(|k| k.schluessel.starts_with("wand:")));
}

/// Was das Planbuch für Legende, Aufbauten und Prüfung erhält, muss zu dem
/// passen, was auf dem Blatt steht.
fn pruefe_angaben(titel: &str, z: &crate::planbuch::blattarten::Zeichnung) {
    let a = &z.angaben;
    // Die Legende steht nur in der Spalte des Planbuchs, nicht in der Zeichnung.
    assert!(!z.bild.marks.iter().any(|m| matches!(m, Mark::Text(_, t, ..) if t == "Legende")), "{titel}: zweite Legende");
    assert!(!a.legende.is_empty(), "{titel}: ohne Legende");
    for (i, l) in a.legende.iter().enumerate() {
        assert!(!a.legende[..i].iter().any(|x| x.gruppe == l.gruppe && x.schluessel == l.schluessel), "{titel}: {} doppelt", l.schluessel);
        assert_eq!(l.muster.is_none(), l.gruppe == Gruppe::Kuerzel, "{titel}: {}", l.schluessel);
    }
    assert!(a.aufbauten.iter().all(|x| !x.schichten.is_empty()), "{titel}: Aufbau ohne Schichten");
    assert!(!a.ketten.is_empty(), "{titel}: ohne Maßkette");
    for k in &a.ketten {
        assert_eq!(k.masse.len() + 1, k.stationen.len(), "{titel}: {}", k.name);
        let mut summe = 0.;
        for (m, w) in k.masse.iter().zip(k.stationen.windows(2)) {
            let m = m.as_ref().unwrap_or_else(|| panic!("{titel}: {} ohne Zahl", k.name));
            assert!((m.wert - (w[1].bei - w[0].bei)).abs() <= 0.001 + 1e-6, "{titel}: {} {}", k.name, m.wert);
            summe += m.wert;
        }
        if let Some(g) = &k.gesamt {
            assert!((g.wert - summe).abs() <= 0.001 + 1e-6, "{titel}: {} ergibt {summe} statt {}", k.name, g.wert);
        }
    }
    for m in &a.zu_messen {
        let steht = a.ketten.iter().filter(|k| k.richtung.dist(m.richtung) < 1e-6).flat_map(|k| &k.stationen);
        let steht = steht.filter(|s| s.teile.contains(&m.teil)).any(|s| (s.bei - m.bei).abs() <= 0.001 + 1e-6);
        assert!(steht, "{titel}: {} steht in keiner Kette", m.was);
    }
}

/// Alle Blätter beider Häuser: Ketten gehen auf, kein Text ist zu klein, zwei
/// Läufe liefern dasselbe Bild.
#[test]
fn jedes_blatt_ist_lesbar_und_wiederholbar() {
    let _c = schrift();
    let mut p = hotel();
    beispiel::einrichten(&mut p).unwrap();
    for p in [haus(), p] {
        for auswahl in Auswahl::ALLE {
            let art = auswahl.blattart();
            let alle = (art.angebot)(&p.doc, &p.book);
            // Das Hotel hat 42 Bäder. Zwei genügen, dazu das ausgestattete.
            let raum = beispiel::raum(&p).ok();
            let wahl = alle.iter().enumerate().filter(|(i, a)| *i < 2 || Some(&a.objekt) == raum.as_ref());
            for (_, a) in wahl {
                assert!(art.ausfuehrung && a.im_satz == (auswahl != Auswahl::Baeder) && a.massstab == 20);
                let v = Vorlage { doc: &p.doc, book: &p.book, objekt: &a.objekt, massstab: 20, meta: &p.book.meta, zahlen: 0 };
                let titel = (art.titel)(&p.book.meta, &p.book, &a.objekt);
                let eins = (art.zeichnen)(&v).unwrap_or_else(|e| panic!("{titel}: {e}"));
                pruefe_angaben(&titel, &eins);
                let zwei = (art.zeichnen)(&v).unwrap();
                assert_eq!(format!("{:?}", eins.bild.marks.len()), format!("{:?}", zwei.bild.marks.len()), "{titel}");
                for m in &eins.bild.marks {
                    if let Mark::Text(q, t, groesse, ..) = m {
                        assert!(*groesse >= 1.999 && q.x.is_finite() && q.y.is_finite(), "{titel}: „{t}“ {groesse} mm");
                        let zahl = |w: &str| w.contains("NaN") || w.trim_start_matches('-') == "inf";
                        assert!(!t.split_whitespace().any(zahl), "{titel}: {t}");
                    }
                }
            }
        }
    }
}

#[test]
fn unbekannte_gegenstaende_werden_benannt() {
    let _c = schrift();
    let p = haus();
    assert!(fehlende(&p.doc, &p.book, Auswahl::Fenster, Some("F-999"), &[]).unwrap_err().contains("F-999"));
    let id = fenster(&p).id;
    let g = typ_von(&p, Art::Fenster, id).objekt();
    let nummer = format!("F-{id:02}");
    assert_eq!(fehlende(&p.doc, &p.book, Auswahl::Fenster, Some(&nummer), &[]).unwrap(), [g.clone()]);
    assert!(fehlende(&p.doc, &p.book, Auswahl::Fenster, Some(&nummer), &[g]).unwrap().is_empty());
    let leer = leer("leer");
    for a in Auswahl::ALLE {
        assert!(fehlende(&leer.doc, &leer.book, a, None, &[]).is_err());
        assert!((a.blattart().angebot)(&leer.doc, &leer.book).is_empty());
    }
}
