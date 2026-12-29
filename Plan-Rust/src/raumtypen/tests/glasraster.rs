//! BIM-47 · Das Raster einer Glastrennwand gehört zum Raumtyp. Sollwerte in
//! `Test/BIM-47/Handrechnung.md`, Abschnitt 6.
use super::*;
use crate::{
    fassade::Ausrichtung,
    glaswand::{raster, tests::buero_plan, Auftrag as Glasauftrag, Teilart},
};

fn glas(wand: u32, weite: f64) -> Glasauftrag {
    Glasauftrag::Setzen {
        wand,
        raster: Some(weite),
        ausrichtung: Some(Ausrichtung::Anfang),
        breite: None,
        tiefe: None,
        glas: None,
        riegel: None,
    }
}
/// Büro mit Glastür, das Raster beginnt am Wandanfang.
fn buero() -> Plan {
    let mut p = buero_plan().0;
    glas(1, 1.).ausfuehren(&mut p).unwrap();
    p
}
fn anlegen_buero(p: &mut Plan) {
    let punkte = vec![Pt::new(3., 2.5)];
    let a = Auftrag::Anlegen { name: "Büro".into(), geschoss: None, quelle: Quelle::Raeume { punkte } };
    a.ausfuehren(p).unwrap();
}
/// Glasfläche und Breiten der Glasfelder je Wand, vom Wandanfang aus.
fn felder(p: &Plan) -> Vec<(f64, Vec<f64>)> {
    let waende = alle(p).into_iter().filter(|(_, w)| p.book.glaswaende.zu(w.id).is_some());
    waende
        .map(|(ix, w)| {
            let r = raster(plan(&p.doc, &p.book, ix), &p.book, &w).expect("Raster");
            let breiten = r.teile.iter().filter(|t| t.art == Teilart::Glas).map(|t| t.x[1] - t.x[0]);
            (r.mengen().glas, breiten.collect())
        })
        .collect()
}
#[track_caller]
fn werte(ist: &[f64], soll: &[f64]) {
    let passt = ist.len() == soll.len() && ist.iter().zip(soll).all(|(a, b)| (a - b).abs() < 1e-6);
    assert!(passt, "{ist:?} statt {soll:?}");
}
#[track_caller]
fn flaechen(p: &Plan, soll: &[f64]) {
    werte(&felder(p).iter().map(|f| f.0).collect::<Vec<_>>(), soll);
}
fn abweichend(p: &Plan) -> Vec<String> {
    let rt = &p.book.raumtypen;
    rt.vorkommen.keys().flat_map(|v| rt.abweichungen(*v)).map(|a| a.1).collect()
}

#[test]
fn raster_folgt_dem_raumtyp_auch_gespiegelt() {
    let mut p = buero();
    flaechen(&p, &[14.285]);
    anlegen_buero(&mut p);
    let lagen = vec![Lage::an(Pt::new(20., 0.)), Lage { ursprung: Pt::new(50., 0.), winkel: 0., gespiegelt: true }];
    Auftrag::Einsetzen { typ: 1, geschoss: None, lagen }.ausfuehren(&mut p).unwrap();
    flaechen(&p, &[14.285; 3]);
    let f = felder(&p);
    werte(&f[0].1, &[0.9, 1., 0.95, 0.95, 0.95, 0.9]);
    werte(&f[1].1, &[0.9, 1., 0.95, 0.95, 0.95, 0.9]);
    werte(&f[2].1, &[0.9, 0.95, 0.95, 0.95, 1., 0.9]);
    assert!(abweichend(&p).is_empty(), "{:?}", abweichend(&p));

    // Ein anderes Raster ist zuerst eine Abweichung dieses Raums.
    glas(1, 2.).ausfuehren(&mut p).unwrap();
    flaechen(&p, &[14.575, 14.285, 14.285]);
    let a = abweichend(&p);
    assert!(a.len() == 1 && a[0].ends_with(": Glasraster"), "{a:?}");
    let v = p.book.raumtypen.besitzer(1).unwrap().0;
    let schritte = p.back.len();
    Auftrag::Uebernehmen { vorkommen: v, dazu: None }.ausfuehren(&mut p).unwrap();
    flaechen(&p, &[14.575; 3]);
    assert!(abweichend(&p).is_empty());
    assert_eq!(p.back.len(), schritte + 1);

    // Speichern und Öffnen, danach zurück.
    let (d, b) = detail::decode(stand(&p).as_bytes()).unwrap();
    assert!((&d, &b.glaswaende, &b.raumtypen) == (&p.doc, &p.book.glaswaende, &p.book.raumtypen));
    p.history(false);
    flaechen(&p, &[14.575, 14.285, 14.285]);
}

#[test]
fn dicke_am_typ_aendert_die_profile() {
    let mut p = buero();
    anlegen_buero(&mut p);
    let teil = p.book.raumtypen.besitzer(1).unwrap().1;
    let neu = |dicke, wandtyp| {
        let werte = Teilwerte { dicke, wandtyp, ..Default::default() };
        Auftrag::TeilAendern { typ: 1, teil, werte }
    };
    neu(Some(0.1), None).ausfuehren(&mut p).unwrap();
    assert!((finde(&p.doc, 1).unwrap().thick - 0.1).abs() < 1e-9);
    assert_eq!(p.book.glaswaende.zu(1).unwrap().profil, [0.05, 0.1]);
    let e = neu(None, Some(1)).ausfuehren(&mut p).unwrap_err();
    assert!(e.contains("Glastrennwand"), "{e}");
}

#[test]
fn kopien_ohne_raumtyp_nehmen_das_raster_mit() {
    // Gruppe im selben Geschoss.
    let mut p = buero();
    let ids: Vec<u32> = p.doc.items.iter().map(|i| i.id).collect();
    p.start_group(&ids);
    p.preview_group(true, Pt::new(20., 0.));
    p.finish_group();
    flaechen(&p, &[14.285; 2]);
    p.history(false);
    flaechen(&p, &[14.285]);

    // Ganzes Geschoss.
    let mut p = buero();
    p.create_building(Some(true)).unwrap();
    assert_eq!(ebenen(&p.book), 2);
    flaechen(&p, &[14.285; 2]);
}
