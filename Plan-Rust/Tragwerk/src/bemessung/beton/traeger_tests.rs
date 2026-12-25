use super::super::test::probe;
use super::*;
use crate::{entwurf::Stand, fem};

struct Fall {
    stand: Stand,
    netz: Netz,
    lauf: Lauf,
}
fn fall(aendern: impl FnOnce(&mut System, &mut Balken)) -> Fall {
    let (p, mut stand) = probe(false);
    stand.system.teile[0].raster = Some(stabschnitt::Raster {
        teilung: 24,
        stationen: vec![],
    });
    let b = &mut stand.betontraeger.as_mut().unwrap().traeger[0];
    b.achsgrenze = 250.;
    aendern(&mut stand.system, b);
    stand.system.bestaetigt = stand.system.stand(&p);
    let netz = stand.system.netz(&p).unwrap();
    let lauf = fem::rechnen(&netz, false).unwrap();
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
    /// Voller Balkennachweis ohne jede Vorauswahl der Suche.
    fn genuegt(&self, k: &Kandidat) -> bool {
        let mut e = self.stand.betontraeger.clone().unwrap();
        k.einsetzen(&mut e.traeger[0]);
        e.traeger[0]
            .rechnen(&e, &self.stand.system, &self.netz, &self.lauf)
            .and_then(|r| auswerten(&r))
            .is_ok_and(|f| f.grund.is_none())
    }
}
fn gewaehlt(v: &Vorschlag) -> Balken {
    let e: Eingabe = serde_json::from_value(v.eingabe.clone()).unwrap();
    assert!(
        e.traeger[0].stand.is_empty(),
        "Vorschlag bleibt unbestätigt"
    );
    e.traeger[0].clone()
}

/// Handrechnung am Einfeldträger 6 m, 30/60, C30/37:
/// q = 1,35 · 4,5 + 1,5 · 15 = 28,575 kN/m, M = 128,6 kNm, V = 85,7 kN.
/// Bügel je Schenkel: V / (2 · z · fyd) = 85 725 / (2 · 470 · 434,8)
/// = 0,210 mm²/mm. Ø 8 / 200 hat 0,251, Ø 8 / 250 nur 0,201.
#[test]
fn kleinste_traegerbewehrung() {
    let f = fall(|_, _| {});
    let v = f.suche();
    assert_eq!(v.nachweis, TRAEGER);
    assert!(v.offen.is_empty(), "{:?}", v.offen);
    assert!(v.annehmbar(), "{v:?}");
    let b = gewaehlt(&v);
    assert_eq!((b.buegel, b.abstand), (8., 200.));
    assert_eq!(v.angaben[1].nachher, "600");

    // Rechteckiger Spannungsblock als unabhängige Gegenrechnung.
    let fyd = 500. / 1.15;
    let mrd = |a: f64, phi: f64| {
        let d = 600. - 30. - 8. - phi / 2.;
        a * fyd * (d - a * fyd / (2. * 300. * 17.)) / 1e6
    };
    let k = Kandidat {
        anzahl: b.anzahl,
        phi: b.phi,
        buegel: b.buegel,
        abstand: b.abstand,
    };
    assert!(mrd(k.laengs(0), b.phi[0]) > 0.98 * 128.6);
    // 3 Ø 14 unten tragen von Hand nur rund 107 kNm.
    assert!(mrd(3. * kreis(14.), 14.) < 110.);
    assert!(k.laengs(0) > 3. * kreis(14.));
    // Mindestbewehrung oben laut Trägerangabe.
    assert!(k.laengs(1) >= 390.);

    // Die unmittelbar leichteren Kandidaten fallen im vollen Nachweis durch.
    assert!(f.genuegt(&k));
    let liste = kandidaten(300., 600., 30.);
    let platz = liste
        .iter()
        .position(|x| x.gruppe() == k.gruppe() && x.abstand == k.abstand)
        .unwrap();
    for x in &liste[platz.saturating_sub(25)..platz] {
        assert!(
            !f.genuegt(x),
            "{:?} {:?} {} {}",
            x.anzahl,
            x.phi,
            x.buegel,
            x.abstand
        );
    }
    assert!(!f.genuegt(&Kandidat { abstand: 250., ..k }));
}

/// q = 1,35 · 4,5 + 1,5 · 100 = 156,1 kN/m, M = 702 kNm, V = 468 kN. Der
/// Bügelbedarf von 1,15 mm²/mm je Schenkel verlangt Ø 12 / 75. Dann passen
/// höchstens 4 Ø 28 nebeneinander. Bei 60 cm reicht selbst der größtmögliche
/// Hebelarm nicht.
#[test]
fn hoehe_waechst_wenn_keine_bewehrung_passt() {
    let f = fall(|s, _| s.lasten[1].v = [0., 0., -100.]);
    // Gleiche Lagen oben und unten: As · fyd · ((h − c) + c) um den Druckrand.
    let schranke = 4. * kreis(28.) * 500. / 1.15 * 600. / 1e6;
    assert!(schranke < 702.);
    let v = f.suche();
    let h: f64 = v.angaben[1].nachher.parse().unwrap();
    assert!(h > 600. && v.angaben[1].im_modell, "{v:?}");
    assert!(v.ausnutzung.unwrap() <= 1.);
    assert!(v.quellen.iter().any(|x| x == NEULAUF));
    let b = gewaehlt(&v);
    assert_eq!((b.buegel, b.abstand), (12., 75.));
}

#[test]
fn fehlende_angabe_sperrt() {
    let v = fall(|_, b| b.klima.clear()).suche();
    assert!(!v.annehmbar() && v.angaben.is_empty());
    assert!(
        v.offen.iter().any(|x| x.contains("Zeitansatz")),
        "{:?}",
        v.offen
    );
    let mut f = fall(|_, _| {});
    f.stand.betontraeger = None;
    assert!(f.suche().offen[0].starts_with("Trägerangaben fehlen"));
}

/// Die Gleichgewichtsschranke darf keinen ausreichenden Kandidaten streichen.
#[test]
fn vorauswahl_streicht_nichts_ausreichendes() {
    let f = fall(|_, _| {});
    let s = &f.stand.system;
    let b = &f.stand.betontraeger.as_ref().unwrap().traeger[0];
    let ids: Vec<_> = (0..f.netz.staebe.len()).collect();
    let serie = stabschnitt::auswerten(&s.teile[0], &f.netz, &f.lauf, &ids).unwrap();
    let arten: Vec<&str> = serie
        .cases
        .iter()
        .map(|x| {
            let d = f.netz.design.iter().find(|d| d.case == x.case);
            d.map_or("", |d| d.kind)
        })
        .collect();
    let bedarf = randmoment(&serie.cases, &arten, 600., 300.);
    assert!((bedarf[0] / 1e6 - 128.5875).abs() < 1e-3 && bedarf[1] < 1.);
    let gestrichen: Vec<_> = kandidaten(300., 600., 30.)
        .into_iter()
        .filter(|k| !gleichgewicht(k, bedarf, b.fyk / b.gs, b.deckung, 600.))
        .collect();
    assert!(!gestrichen.is_empty());
    for k in gestrichen.iter().step_by(gestrichen.len() / 20 + 1) {
        assert!(!f.genuegt(k));
    }
}
