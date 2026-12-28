//! BIM-32 · Balkon von Hand gerechnet, Anschluss an Wand und Decke,
//! Darstellung, Mengen, IFC, Speichern und Rücknahme. Die Sollwerte stehen mit
//! ihrer Rechnung in Plan-Rust/Test/BIM-32/Balkone.md. Alle Maße und Lasten
//! sind frei gewählt.
use super::befund::{Befund, Thema};
use super::*;
use crate::app::Plan;
use crate::fensterprobe::balkonbild as probe;
use crate::ifc_schema::Schema;
use crate::schichten::Lage as Wandlage;
use eframe::egui::Context;
use serde_json::{json, Value};

mod agent;
mod bedienung;

fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}
fn leer() -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    probe::laden(&mut p);
    p
}
fn tu(p: &mut Plan, v: &Value) -> String {
    probe::auftrag(v).ausfuehren(p).unwrap()
}
fn nein(p: &mut Plan, v: &Value) -> String {
    let vorher = p.book.clone();
    let e = match Auftrag::aus_json(&v.to_string()) {
        Ok(a) => a.ausfuehren(p).unwrap_err(),
        Err(e) => return e,
    };
    assert!(e.ends_with("Keine Änderung."), "{e}");
    assert!(p.book == vorher, "Eine Ablehnung ändert nichts");
    e
}
fn mit() -> Box<Plan> {
    let mut p = leer();
    tu(&mut p, &probe::sued());
    p
}
fn geaendert(feld: &str, wert: Value) -> Value {
    let mut v = probe::sued();
    v["angabe"][feld] = wert;
    v
}
fn offen(p: &Plan) -> Vec<Befund> {
    befunde(&p.doc, &p.book)
}
fn themen(p: &Plan) -> Vec<Thema> {
    offen(p).iter().map(|b| b.thema).collect()
}
fn koerper(p: &Plan) -> Vec<Koerper> {
    bauteil(&p.doc, &p.book, &p.book.balkone.liste[&1])
}
fn volumen(p: &Plan, t: Teil) -> f64 {
    koerper(p).iter().filter(|k| k.teil == t).map(Koerper::volumen).sum()
}
/// Volumen von Randdämmung und Randputz der Südwand im Erdgeschoss.
fn rand(p: &Plan) -> [f64; 2] {
    let doc = p.book.house.as_ref().unwrap().doc(&p.doc, 1);
    let sued = doc.items.iter().find(|w| w.a.y > 11.9 && w.b.y > 11.9 && w.host == 0).unwrap();
    let modell = crate::schichten::modell(doc, &p.book);
    [Wandlage::Randdaemmung, Wandlage::Randputz]
        .map(|l| modell[&sued.id].teile.iter().filter(|t| t.lage == l).map(|t| t.volumen()).sum())
}

/// Freistehende Terrasse im untersten Geschoss, auch für die Prüfung der
/// 3D-Ansicht.
pub(crate) fn terrasse_setzen(p: &mut Plan, lo: Pt, hi: Pt) {
    let angabe = json!({"auftrag": "balkon", "angabe": {
        "art": "terrasse", "ebene": 0, "oberkante": 0.0, "dicke": 0.2,
        "umriss": [{"x": lo.x, "y": lo.y}, {"x": hi.x, "y": lo.y}, {"x": hi.x, "y": hi.y}, {"x": lo.x, "y": hi.y}]}});
    probe::auftrag(&angabe).ausfuehren(p).unwrap();
}

#[test]
fn balkon_von_hand_gerechnet() {
    let p = mit();
    let a = &p.book.balkone.liste[&1].angabe;
    nah(a.flaeche(), 7.2);
    nah(a.absenkung(), 0.036);
    nah(volumen(&p, Teil::Platte), 1.3104);
    nah(volumen(&p, Teil::Abdichtung), 0.036);
    nah(volumen(&p, Teil::Belag), 0.288);
    // Platte zwischen −0,265 und −0,065 m, am äußeren Rand −0,101 m.
    let alle = koerper(&p);
    let platte = alle.iter().find(|k| k.teil == Teil::Platte).unwrap();
    let (unten, oben) = platte.hoehen();
    nah(unten, -0.265);
    nah(oben, -0.065);
    nah(platte.oben.z(pt(7., 13.95)), -0.101);
    // Die Nutzfläche beginnt 2 cm unter dem Fußboden.
    let belag = alle.iter().find(|k| k.teil == Teil::Belag).unwrap();
    nah(belag.oben.z(pt(7., 12.15)), -0.02);
    // Das Geländer folgt dem Gefälle und beginnt 3 cm neben der Wand.
    let hoch = alle.iter().filter(|k| k.teil == Teil::Gelaender).map(|k| k.hoehen().1).fold(f64::MIN, f64::max);
    nah(hoch, 0.9794);
    assert!(offen(&p).is_empty(), "{:?}", offen(&p));
}

#[test]
fn anschluss_an_wand_und_decke() {
    let (ohne, p) = (leer(), mit());
    let a = &p.book.balkone.liste[&1].angabe;
    let an = strecken(&p.doc, &p.book, a);
    assert_eq!(an.iter().map(|s| s.kante).collect::<Vec<_>>(), [0]);
    nah(an[0].vor_kern.unwrap(), 0.115);
    nah(a.anschlusslaenge(&an), 4.);
    nah(a.gelaenderlaenge(&an), 7.6);
    let [unten, oben] = an[0].ueberdeckung(&p.book, a, &Hoehen::aus(&p.book)).unwrap();
    nah(unten, -0.265);
    nah(oben, -0.1);
    nah(volumen(&p, Teil::Anschluss), 0.0231);
    nah(volumen(&p, Teil::Trennung), 0.0528);
    // Dämmung und Putz am Deckenrand sind dort offen, sonst unverändert.
    let (vorher, nachher) = (rand(&ohne), rand(&p));
    nah(vorher[0] - nachher[0], 0.066);
    nah(vorher[1] - nachher[1], 0.0099);
    // Auf Stützen bleibt die Fassade geschlossen.
    let mut q = leer();
    let mut v = geaendert("lagerung", json!("stuetzen"));
    v["angabe"].as_object_mut().unwrap().remove("trennung");
    tu(&mut q, &v);
    nah(volumen(&q, Teil::Anschluss), 0.);
    let r = rand(&q);
    nah(r[0], vorher[0]);
    nah(r[1], vorher[1]);
    assert_eq!(themen(&q), [Thema::Stuetze]);
}

/// Ein Umriss gegen den Umlaufsinn meint dieselben Kanten.
#[test]
fn umlaufsinn_und_offene_kante() {
    let mut p = leer();
    let mut v = probe::sued();
    let mut ecken = v["angabe"]["umriss"].as_array().unwrap().clone();
    ecken.reverse();
    v["angabe"]["umriss"] = json!(ecken);
    // Umgekehrt ist die Südkante die erste, die Ostkante die zweite.
    v["angabe"]["gefaelle"]["nach"] = json!(0);
    v["angabe"]["gelaender"]["ohne"] = json!([1]);
    tu(&mut p, &v);
    let a = &p.book.balkone.liste[&1].angabe;
    assert_eq!(a.kantenname(a.gefaelle.unwrap().nach), "unten");
    let Some(Gelaender::Gelaender { ohne, .. }) = &a.gelaender else { panic!("{a:?}") };
    assert_eq!(ohne.iter().map(|i| a.kantenname(*i)).collect::<Vec<_>>(), ["rechts"]);
    nah(volumen(&p, Teil::Platte), 1.3104);
    nah(a.gelaenderlaenge(&strecken(&p.doc, &p.book, a)), 5.8);
}

#[test]
fn schnitt_ansicht_grundriss_und_3d() {
    let p = mit();
    let s = schnitt(&p.doc, &p.book, pt(7., -1.), pt(7., 15.));
    let platte = s.iter().find(|(q, c)| *c == Teil::Platte.farbe() && q[1][0] - q[0][0] > 1.).unwrap().0;
    for (ist, soll) in platte.iter().zip([[13.15, -0.265], [14.95, -0.265], [14.95, -0.101], [13.15, -0.065]]) {
        nah(ist[0], soll[0]);
        nah(ist[1], soll[1]);
    }
    // Neben dem Balkon trifft der Schnitt nichts.
    assert!(schnitt(&p.doc, &p.book, pt(12., -1.), pt(12., 15.)).is_empty());

    // Von Süden steht die Platte frei, von Norden verdeckt sie das Haus.
    let sued = ansicht(&p.doc, &p.book, |q| (q.x, q.y));
    let t = sued.iter().find(|t| t.farbe == Teil::Platte.farbe()).unwrap();
    for (ist, soll) in t.s.iter().chain(&t.z).zip([5., 9., -0.265, -0.065]) {
        nah(*ist, soll);
    }
    assert!(ansicht(&p.doc, &p.book, |q| (-q.x, -q.y)).is_empty());
    // Von Osten ragt sie 1,80 m vor die Südwand.
    let ost = ansicht(&p.doc, &p.book, |q| (-q.y, q.x));
    let t = ost.iter().find(|t| t.farbe == Teil::Platte.farbe()).unwrap();
    nah(t.s[1] - t.s[0], 1.8);

    // Grundriss: Fläche, drei Geländerseiten, Gefälle und Kennung.
    use crate::erschliessung::Form;
    let f = super::ansicht::plan(&p.doc, &p.book, &p.book.balkone.liste[&1]);
    assert_eq!(f.iter().filter(|f| matches!(f, Form::Linie { kraeftig: true, .. })).count(), 3);
    assert!(f.iter().any(|f| matches!(f, Form::Text { text, .. } if text == "BK-01 · 2,0 %")), "{f:?}");
    let pfeil = f.iter().find_map(|f| match f {
        Form::Pfeil { ort, von, .. } => Some((*ort, *von)),
        _ => None,
    });
    let (ort, von) = pfeil.unwrap();
    assert!(ort.y > von.y && (ort.x - von.x).abs() < 1e-9, "Der Pfeil zeigt zur Südkante");
    assert_eq!(rechtecke(&p.book, 1), [(pt(5., 12.15), pt(9., 13.95))]);
    assert!(rechtecke(&p.book, 2).is_empty());

    let dreiecke = |single| {
        let mut n = 0;
        flaechen(&p.doc, &p.book, 0., single, |_, _| n += 1);
        n
    };
    assert!(dreiecke(None) > 0 && dreiecke(None) == dreiecke(Some(1)));
    assert_eq!(dreiecke(Some(2)), 0);
}

#[test]
fn mengen_und_lastangaben() {
    let p = mit();
    let t = tabelle(&p.doc, &p.book, &p.book.meta).unwrap();
    let zeile = |was: &str| t.rows.iter().find(|z| z[1].starts_with(was)).unwrap_or_else(|| panic!("{was}: {:?}", t.rows));
    assert_eq!(zeile("Balkon BK-01")[3..7], ["1", "", "7,20", "1,310"]);
    assert_eq!(zeile("Abdichtung")[5..7], ["7,20", "0,036"]);
    assert_eq!(zeile("Belag")[5..7], ["7,20", "0,288"]);
    assert_eq!(zeile("Geländer")[4], "7,60");
    assert_eq!(zeile("Wandanschluss")[4..7], ["4,00", "", "0,023"]);
    assert!(tabelle(&p.doc, &leer().book, &p.book.meta).is_none());
    let l = lastzeilen(&p.book);
    for teil in ["BK-01 · Süd", "7,20 m²", "1,310 m³", "Nutzlast 4,00 kN/m²", "Holmlast 0,50 kN/m", "Synthetische Festlegung"] {
        assert!(l[0].contains(teil), "{teil}: {l:?}");
    }
    let teile = crate::tragangaben::bauteile(&p.doc, &p.book);
    assert!(teile.iter().any(|t| t.key == "balkon/1" && t.ebene == 1));
}

#[test]
fn offene_angaben_werden_genannt() {
    let mut p = leer();
    tu(&mut p, &probe::knapp());
    let o = offen(&p);
    // Im Obergeschoss gibt es dort keine Tür.
    assert_eq!(themen(&p), [Thema::Offen, Thema::Zugang]);
    for was in ["Gefälle", "Abdichtung", "Belag", "Geländer", "Entwässerung", "Lagerung", "Lasten"] {
        assert!(o[0].text.contains(was), "{was}: {o:?}");
    }
    // Ohne Angabe entsteht nur die Platte.
    assert!(koerper(&p).iter().all(|k| k.teil == Teil::Platte));

    // Gefälle zur Wand, zu tief für die Decke, neben dem Haus.
    let mut p = leer();
    tu(&mut p, &geaendert("gefaelle", json!({"prozent": 1.0, "nach": 0})));
    assert_eq!(themen(&p), [Thema::Wasser]);
    let mut p = leer();
    tu(&mut p, &geaendert("oberkante", json!(-0.5)));
    assert_eq!(themen(&p), [Thema::Decke]);
    let mut p = leer();
    let weg = json!([{"x": 5.0, "y": 14.0}, {"x": 9.0, "y": 14.0}, {"x": 9.0, "y": 15.0}, {"x": 5.0, "y": 15.0}]);
    tu(&mut p, &geaendert("umriss", weg));
    assert_eq!(themen(&p), [Thema::Lage]);
    // Zwei Balkone an derselben Stelle.
    let mut p = mit();
    tu(&mut p, &probe::sued());
    assert_eq!(themen(&p), [Thema::Lage, Thema::Lage]);
}

#[test]
fn ablehnungen_lassen_das_projekt_unveraendert() {
    let mut p = mit();
    let faelle = [
        (geaendert("dicke", json!(0.02)), "Plattendicke"),
        (geaendert("ebene", json!(9)), "Geschoss 10"),
        (geaendert("gefaelle", json!({"prozent": 2.0, "nach": 4})), "Gefällekante"),
        // 0,20 − 1,80 · 9 % = 0,038 m
        (geaendert("gefaelle", json!({"prozent": 9.0, "nach": 2})), "0,038 m Beton"),
        (geaendert("lagerung", json!("erdreich")), "thermische Trennung"),
        (geaendert("belag", json!({"art": "schicht", "stoff": " ", "dicke": 0.04})), "Baustoff"),
        (geaendert("lasten", json!({"quelle": "A", "stand": "B"})), "Mindestens eine Last"),
        (geaendert("lasten", json!({"nutzlast": 4.0, "quelle": "", "stand": "B"})), "Quelle der Lasten"),
        (geaendert("farbe", json!("rot")), "farbe"),
        (json!({"auftrag": "entfernen", "bauteil": "BK-07"}), "BK-07 gibt es nicht"),
        (json!({"auftrag": "entfernen", "bauteil": "SC-01"}), "keine Kennung"),
        (json!({"auftrag": "mehrere", "balkone": []}), "1 bis"),
    ];
    for (v, grund) in faelle {
        let e = nein(&mut p, &v);
        assert!(e.contains(grund), "{grund}: {e}");
    }
    let mut gleich = probe::sued();
    gleich["bauteil"] = json!("BK-01");
    assert!(nein(&mut p, &gleich).contains("unverändert"));
}

/// Mehrere Balkone sind ein Schritt. Ist einer falsch, entsteht keiner.
#[test]
fn mehrere_balkone_sind_ein_schritt() {
    let mut p = leer();
    let schritte = p.back.len();
    let (a, b) = (probe::sued()["angabe"].clone(), probe::knapp()["angabe"].clone());
    let mut falsch = b.clone();
    falsch["ebene"] = json!(9);
    let e = nein(&mut p, &json!({"auftrag": "mehrere", "balkone": [a, falsch]}));
    assert!(e.starts_with("Balkon 2: "), "{e}");
    let vorher = p.book.clone();
    let t = tu(&mut p, &json!({"auftrag": "mehrere", "balkone": [a, b]}));
    assert_eq!(t, "2 Balkone angelegt · 14,40 m²");
    assert_eq!((p.book.balkone.liste.len(), p.back.len()), (2, schritte + 1));
    p.history(false);
    assert!(p.book.balkone == vorher.balkone);
    p.history(true);
    assert_eq!(p.book.balkone.liste.len(), 2);
    tu(&mut p, &json!({"auftrag": "entfernen", "bauteil": "BK-01"}));
    assert_eq!(p.book.balkone.liste.keys().copied().collect::<Vec<_>>(), [2]);
}

#[test]
fn speichern_oeffnen_und_alte_datei() {
    let p = mit();
    let text = serde_json::to_string(&p.book).unwrap();
    let neu: Book = serde_json::from_str(&text).unwrap();
    assert!(neu.balkone == p.book.balkone);
    // Ein Projekt ohne Balkone nennt sie nicht und bleibt lesbar.
    let alt = serde_json::to_value(&leer().book).unwrap();
    assert!(alt.get("balkone").is_none());
    assert!(serde_json::from_value::<Book>(alt).unwrap().balkone.is_empty());
}

#[test]
fn balkone_folgen_der_geschossordnung() {
    let mut p = mit();
    tu(&mut p, &probe::knapp());
    let mut b = p.book.clone();
    let hinweise = Balkone::umordnen(&mut b, &[Some(0), None, Some(1), Some(2)]);
    assert_eq!(hinweise, ["BK-01 · Süd entfällt mit dem Geschoss"]);
    assert_eq!(b.balkone.liste[&2].angabe.ebene, 1);
    let mut b = p.book.clone();
    assert!(Balkone::umordnen(&mut b, &[Some(1), Some(2), Some(3), Some(4)]).is_empty());
    assert_eq!(b.balkone.liste.values().map(|b| b.angabe.ebene).collect::<Vec<_>>(), [2, 3]);
}

#[test]
fn ifc_mit_platte_lagen_und_gelaender() {
    let (p, ohne) = (mit(), leer());
    for schema in Schema::ALLE {
        let text = |p: &Plan| crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, schema).unwrap().0;
        let (mit, vorher) = (text(&p), text(&ohne));
        let zaehlen = |t: &str, k: &str| t.matches(&format!("=IFC{k}(")).count();
        // Abdichtung, Belag und thermische Trennung sind je eine Bekleidung.
        for (klasse, dazu) in [("SLAB", 1), ("COVERING", 3), ("RAILING", 1)] {
            assert_eq!(zaehlen(&mit, klasse), zaehlen(&vorher, klasse) + dazu, "{schema:?} {klasse}");
        }
        for t in ["Balkon BK-01", "IFCPLANARFORCEMEASURE(4000", "IFCLINEARFORCEMEASURE(500", "Fallrohr S"] {
            assert!(mit.contains(t), "{schema:?} {t}");
        }
    }
}
