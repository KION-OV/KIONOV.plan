use super::super::tests::daten;
use super::*;
use crate::{
    entwurf::Stand,
    fem,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    system::{Lager, Last},
};

struct Fall {
    stand: Stand,
    netz: Netz,
    lauf: Lauf,
}
/// 500 kN mit 25 und 50 kNm am Kopf, ständig mit γ = 1,35.
fn fall(seite: f64, aendern: impl FnOnce(&mut Eingabe)) -> Fall {
    let (mut v, mut t) = daten();
    [t.b, t.h] = [seite; 2];
    aendern(&mut v);
    let p = Plan::neu();
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    s.name = "Stütze · synthetischer Softwaretest".into();
    s.revision = "C1".into();
    s.teilung = 2;
    s.teile.push(t);
    s.lager = vec![
        Lager {
            fix: [true; 6],
            ..Default::default()
        },
        Lager {
            ort: [0., 0., 3.2],
            fix: [true, true, false, false, false, false],
            ..Default::default()
        },
    ];
    s.lasten.push(Last {
        fall: "G".into(),
        id: "S1".into(),
        punkt: Some([0., 0., 3.2]),
        v: [0., 0., -500.],
        moment: Some([25., 50., 0.]),
        ..Default::default()
    });
    s.norm = Some(Ansatz {
        country: "DE".into(),
        region: "Bayern".into(),
        basis: "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05".into(),
        generation: 1,
        geltung: "Synthetischer Vergleich, keine Projektgeltung".into(),
        probe: true,
        aktionen: BTreeMap::from([(
            "G".into(),
            Aktion {
                art: Art::G,
                kategorie: "ständig".into(),
                quelle: "Prüfwert 6.10".into(),
                gamma: [1., 1.35],
                ..Default::default()
            },
        )]),
        ..Default::default()
    });
    s.pruefer = "Softwaretest".into();
    s.bestaetigt = s.stand(&p);
    let netz = s.netz(&p).unwrap();
    let lauf = fem::rechnen(&netz, false).unwrap();
    stand.stuetzen.insert("S1".into(), v);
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
    fn nachweis(&self, d: f64) -> (Nachweis, Befund) {
        let t = &self.stand.system.teile[0];
        let mut v = self.stand.stuetzen["S1"].clone();
        korb(&mut v, t, Kandidat { ny: 2, nz: 2, d }).unwrap();
        let fem = Some((&self.netz, &self.lauf));
        let n = berechnen(&v, t, &self.stand.system, fem, String::new()).unwrap();
        let f = auswerten(&n, &v);
        (n, f)
    }
}
fn gewaehlt(v: &Vorschlag) -> Eingabe {
    let e: Eingabe = serde_json::from_value(v.eingabe.clone()).unwrap();
    assert!(e.bestaetigt.is_empty(), "Vorschlag bleibt unbestätigt");
    e
}

/// Handrechnung 40/40, C30/37, N = 675 kN, l₀ = 3,2 m:
/// Mindeststahl 0,15 · 675 000 / 434,8 = 233 mm², 4 Ø 12 hätten also genug.
/// Mit eᵢ = 8 mm und e₂ ≈ 26 mm wird M ≈ 57 und 91 kNm. Eine unabhängige
/// Streifenintegration liefert für 5.39 mit 4 Ø 12 den Wert 1,06 und mit
/// 4 Ø 14 den Wert 0,98.
#[test]
fn kleinste_stuetzenbewehrung() {
    let f = fall(0.4, |_| {});
    let v = f.suche();
    assert_eq!(v.nachweis, STUETZE);
    assert!(v.offen.is_empty(), "{:?}", v.offen);
    assert!(v.annehmbar(), "{v:?}");
    let k = gewaehlt(&v).korb;
    assert_eq!((k.ny, k.nz, k.d), (2, 2, 14.));
    // 12 · 14 = 168 mm im Feld, 0,6 · 168 = 100,8 mm am Ende, abgerundet.
    assert_eq!((k.buegel, k.s, k.s_ende), (6., 160., 100.));
    assert!((v.ausnutzung.unwrap() - 0.977).abs() < 0.01, "{v:?}");
    assert_eq!(v.angaben[0].nachher, "400");
    // Unter diesen Namen liest der Bemessungslauf die Maße.
    assert_eq!(
        [&*v.angaben[0].name, &*v.angaben[1].name],
        ["Breite", "Höhe"]
    );

    let (n, gut) = f.nachweis(14.);
    assert!(gut.grund.is_none());
    // Betondruck mit 0,8095 und Schwerpunkt 0,416 x, beide Stahllagen
    // fließen: M = N (h/2 − 0,416 x) + As/2 · fyd · (h − 2 c).
    let fyd = 500. / 1.15;
    let x = 675_000. / (0.8095 * 400. * 17.);
    let hand = 675_000. * (200. - 0.416 * x) + 2. * stahl(14.) * fyd * (400. - 2. * 48.);
    let zeile = n
        .faelle
        .iter()
        .find(|z| (z.n_ed_kn - 675.).abs() < 1e-6)
        .unwrap();
    assert!(
        (zeile.y.m_rd_knm / (hand / 1e6) - 1.).abs() < 0.03,
        "{}",
        zeile.y.m_rd_knm
    );

    let (_, schlecht) = f.nachweis(12.);
    assert!(schlecht.grund.is_some() && (schlecht.eta - 1.061).abs() < 0.01);
}

/// 25/25 trägt dieselben Lasten mit keiner zulässigen Bewehrung. 3 × 3 Ø 32
/// lägen mit 6434 mm² über der Höchstbewehrung 0,09 · 62 500 = 5625 mm².
#[test]
fn querschnitt_waechst_wenn_keine_bewehrung_genuegt() {
    let v = fall(0.25, |_| {}).suche();
    let [b, h] = [0, 1].map(|i| v.angaben[i].nachher.parse::<f64>().unwrap());
    assert!(b * h > 62_500. && b >= 250. && h >= 250., "{v:?}");
    assert!(v.angaben[0].im_modell && v.angaben[1].im_modell);
    assert!(v.ausnutzung.unwrap() <= 1.);
    assert!(v.quellen.iter().any(|x| x == NEULAUF));
}

#[test]
fn fehlende_angabe_sperrt() {
    let v = fall(0.4, |v| v.braced = false).suche();
    assert!(!v.annehmbar() && v.angaben.is_empty());
    assert!(
        v.offen.iter().any(|x| x.starts_with("Aussteifung")),
        "{:?}",
        v.offen
    );
    let v = fall(0.4, |v| v.manuell = true).suche();
    assert!(v.offen[0].contains("eingegebenen Schnittgrößen"));
    let mut f = fall(0.4, |_| {});
    f.stand.stuetzen.clear();
    assert!(f.suche().offen[0].starts_with("Stützenangaben fehlen"));
}

/// Vorhandene Brandangaben werden mitgeprüft. Fehlt dort etwas, ist der
/// Vorschlag nicht annehmbar.
#[test]
fn unvollstaendiger_brandnachweis_sperrt() {
    let mut f = fall(0.4, |_| {});
    f.stand.betonbrand = Some(crate::betonbrand::Eingabe {
        teile: vec![crate::betonbrand::Nachweis {
            id: "B1".into(),
            objekt: "S1".into(),
            typ: crate::betonbrand::Typ::Stuetze,
            ..Default::default()
        }],
        ..Default::default()
    });
    let v = f.suche();
    assert!(
        v.offen.iter().any(|x| x.starts_with("Brand · B1")),
        "{:?}",
        v.offen
    );
    assert!(!v.annehmbar());
}

/// Holz mit ähnlicher Bezeichnung gehört nicht zum Beton.
#[test]
fn anderes_material_ist_nicht_zustaendig() {
    let mut f = fall(0.4, |_| {});
    f.stand.system.teile[0].material = "C24".into();
    let a = Auftrag {
        stand: &f.stand,
        run: &f.stand.system.bestaetigt,
        netz: &f.netz,
        lauf: &f.lauf,
    };
    let v = crate::bemessung::beton::suchen(&a, &f.stand.system.teile[0]).unwrap();
    assert!(v.is_none());
}
