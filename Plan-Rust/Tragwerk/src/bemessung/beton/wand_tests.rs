use super::super::test::beispiel;
use super::*;
use crate::{entwurf::Stand, fem};

struct Fall {
    stand: Stand,
    netz: Netz,
    lauf: Lauf,
}
fn fall(aendern: impl FnOnce(&mut System, &mut Eingabe)) -> Fall {
    let (p, mut s, mut e) = beispiel(false);
    aendern(&mut s, &mut e);
    s.bestaetigt = s.stand(&p);
    let netz = s.netz(&p).unwrap();
    let lauf = fem::rechnen(&netz, false).unwrap();
    let mut stand = Stand::neu(&p);
    stand.system = s;
    stand.betonwand = Some(e);
    Fall { stand, netz, lauf }
}
impl Fall {
    fn suche(&self) -> Vorschlag {
        let a = Auftrag {
            stand: &self.stand,
            run: &self.stand.system.bestaetigt,
            netz: &self.netz,
            lauf: &self.lauf,
        };
        crate::bemessung::beton::suchen(&a, &self.stand.system.teile[0])
            .unwrap()
            .expect("Beton ist zuständig")
    }
    /// Voller Wandnachweis mit gegebener Bewehrung im Modellmaß.
    fn nachweis(&self, waagerecht: Stab, senkrecht: Stab) -> Value {
        let s = &self.stand.system;
        let mut e = self.stand.betonwand.clone().unwrap();
        e.waende[0].stahl = [[waagerecht, senkrecht]; 2];
        e.waende[0].stand = e.waende[0].key(&e, &s.bestaetigt);
        ausgabe(&e, s, &s.bestaetigt, &self.netz, &self.lauf)["walls"][0].clone()
    }
}

/// Handrechnung: 24 cm, C30/37, 222 kN/m Druck. Maßgebend ist die Bewehrung
/// zur Rissbreite aus der Angabe, 700 mm²/m je Seite und Richtung. Der Wert
/// aus dem Nachweis, 0,5 · 240 · 1000 · 2,9 / 500 = 696 mm²/m, liegt darunter.
/// Ø 12 / 150 hat 754 mm²/m, Ø 12 / 175 nur 646 mm²/m. Von allen Paaren der
/// Reihe hat Ø 12 / 150 die kleinste Stahlmenge ab 700 mm²/m.
#[test]
fn kleinste_wandbewehrung() {
    let f = fall(|_, _| {});
    let v = f.suche();
    assert!(v.offen.is_empty(), "{:?}", v.offen);
    assert!(v.annehmbar(), "{v:?}");
    assert_eq!(v.nachweis, WAND);
    let e: Eingabe = serde_json::from_value(v.eingabe.clone()).unwrap();
    let wahl = Stab { d: 12., s: 150. };
    assert_eq!(e.waende[0].stahl, [[wahl; 2]; 2]);
    assert!(e.waende[0].stand.is_empty(), "Vorschlag bleibt unbestätigt");
    assert_eq!(v.angaben[0].vorher, "240");
    assert_eq!(v.angaben[0].nachher, "240");
    let as_mm2 = 250. * PI * 144. / 150.;
    assert!((v.ausnutzung.unwrap() - 700. / as_mm2).abs() < 1e-9);
    assert_eq!(v.massgebend.as_ref().unwrap().1, "As,min Riss je Seite");
    assert_eq!(f.nachweis(wahl, wahl)["criteriaMet"], true);
    let kleiner = Stab { d: 12., s: 175. };
    for (h, s) in [(kleiner, wahl), (wahl, kleiner)] {
        assert_eq!(f.nachweis(h, s)["criteriaMet"], false);
    }
}

/// Die Mindestdicke von 250 mm verlangt mehr als das Modell mit 240 mm. Die
/// nächste Stufe ist 260 mm. Die Rissbewehrung ist nur für 240 mm belegt.
#[test]
fn dicke_waechst_und_verlangt_beleg() {
    let v = fall(|_, e| e.waende[0].dicke_min = 250.).suche();
    let dicke = &v.angaben[0];
    assert_eq!(dicke.name, "Dicke");
    assert_eq!(dicke.vorher, "240");
    assert_eq!(dicke.nachher, "260");
    assert!(dicke.im_modell);
    assert!(v.ausnutzung.unwrap() <= 1.);
    assert!(v
        .offen
        .iter()
        .any(|x| x.starts_with("Die Rissbewehrung der Vorlage")));
    assert!(v.quellen.iter().any(|x| x == NEULAUF));
    assert!(!v.annehmbar());
}

/// Ein dickerer Kandidat darf die Schnittgrößen des bestätigten Laufs nicht
/// verändern, auch nicht über das Eigengewicht in der Schnittbilanz.
#[test]
fn schnittgroessen_bleiben_aus_dem_lauf() {
    let f = fall(|s, _| {
        s.teile[0].wichte = Some(25.);
        let id = s.teile[0].id.clone();
        s.lasten.push(crate::system::Last {
            id,
            fall: "G".into(),
            eigengewicht: true,
            ..Default::default()
        });
    });
    let s = &f.stand.system;
    let e = f.stand.betonwand.as_ref().unwrap();
    let mut dick = s.clone();
    dick.teile[0].b = 0.3;
    let mut w = e.waende[0].clone();
    w.rand = 0.3;
    let fem = Some((&f.netz, &f.lauf));
    let alt = w.rechnen(e, s, &s.bestaetigt, fem).unwrap();
    let neu = w.rechnen_mit(e, &dick, &s.bestaetigt, fem, s).unwrap();
    assert_eq!(neu["thicknessMm"], 300.);
    let faelle = |r: &Value| r["cases"].as_array().unwrap().clone();
    for (a, b) in faelle(&alt).iter().zip(&faelle(&neu)) {
        assert_eq!(a["fieldCuts"], b["fieldCuts"]);
        assert_eq!(a["sectionControl"], b["sectionControl"]);
        let zeilen = |r: &Value| r["rows"].as_array().unwrap().clone();
        for (x, y) in zeilen(a).iter().zip(&zeilen(b)) {
            assert_eq!(x["wall"], y["wall"]);
        }
    }
    // Ohne den Bezug zum Lauf passt das Netz nicht zur neuen Dicke.
    assert!(w.rechnen(e, &dick, &s.bestaetigt, fem).is_err());
}

#[test]
fn fehlende_angabe_sperrt() {
    let ohne_kriechen = fall(|_, e| e.waende[0].phi = None).suche();
    let ohne_beleg = fall(|_, e| e.waende[0].material.clear()).suche();
    for (v, grund) in [(ohne_kriechen, "Kriechen"), (ohne_beleg, "Material")] {
        assert!(!v.annehmbar() && v.angaben.is_empty(), "{v:?}");
        assert!(v.offen[0].contains(grund), "{v:?}");
    }
    let mut f = fall(|_, _| {});
    f.stand.betonwand = None;
    assert!(f.suche().offen[0].starts_with("Wandangaben fehlen"));
    // Ein anderer Lauf als der bestätigte liefert keine Schnittgrößen.
    let a = Auftrag {
        stand: &f.stand,
        run: "alt",
        netz: &f.netz,
        lauf: &f.lauf,
    };
    let v = crate::bemessung::beton::suchen(&a, &f.stand.system.teile[0])
        .unwrap()
        .unwrap();
    assert!(v.offen[0].starts_with("Der Lauf ist nicht bestätigt"));
}
