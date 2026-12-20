use super::berechnung::*;
use super::probe::*;
use super::*;
use eframe::egui::Context;
fn setup() -> Plan {
    let mut p = Plan::new(&Context::default());
    initial(&mut p, true).unwrap();
    let a = all(&p).unwrap();
    assert_eq!(a.calculated(), 40);
    assert_eq!(a.dirty(), 40);
    a.apply(&mut p, None).unwrap();
    p
}
fn checked(p: &Plan, calc: &[u32]) -> Analysis {
    let a = all(p).unwrap();
    let dirty = a
        .rows
        .iter()
        .filter(|r| r.calculated)
        .map(|r| r.shown().id())
        .collect::<Vec<_>>();
    assert_eq!(dirty, calc);
    let mut materials = BTreeMap::new();
    for ix in 0..3 {
        for m in crate::schichten::mengen(p.book.house.as_ref().unwrap().doc(&p.doc, ix), &p.book) {
            materials.entry(m.wall).or_insert_with(Vec::new).push(m);
        }
    }
    let mut items = Vec::new();
    for pair in &a.rows {
        let Some(s) = &pair.current else { continue };
        s.check().unwrap();
        items.extend(s.prices.iter().cloned());
        let positions = s.prices.iter().filter(|r| !r.opening).collect::<Vec<_>>();
        let wall = &materials[&s.id()];
        assert_eq!(positions.len(), wall.len());
        for (row, m) in positions.into_iter().zip(wall) {
            assert_eq!(row.mm, m.mm);
            assert_eq!(row.volume, m.volume);
            assert_eq!(row.area, m.area);
        }
    }
    crate::kosten::check_wall(&p.doc, &p.book, &items);
    a
}
#[test]
fn dieselbe_verschiebung_manuell_und_per_vorschlag_veraltet_nur_den_eigenen_bezug() {
    let mut p = setup();
    let original = checked(&p, &[]);
    let draft =
        crate::detail::Draft::new(&p.book, crate::detail::Basis::read(&p.doc, 125).unwrap());
    assert_eq!((original.dirty(), original.reused()), (0, 40));
    let other = p.book.results.0[&key(&p.book, 9111)].0.clone();
    suggestion(&mut p, false).unwrap();
    assert_eq!(p.book.results.0.len(), 40);
    assert_eq!(all(&p).unwrap().dirty(), 0);
    suggestion(&mut p, true).unwrap();
    let a = checked(&p, &[122]);
    assert_eq!((a.dirty(), a.reused()), (1, 39));
    assert!(!draft.fresh(&p.doc, &p.book));
    let f = &a.rows[0];
    assert!(!f.change.net);
    assert!(f.change.documents);
    assert_eq!(f.change.openings, vec![125]);
    assert_eq!(f.shown().drawings.iter().filter(|v| v.direct).count(), 2);
    assert!(f
        .shown()
        .drawings
        .iter()
        .any(|v| !v.direct && v.nr == "A-03"));
    assert!(!f.shown().drawings.iter().any(|v| v.nr == "A-02"));
    let v = f.shown().shape.holes[0].range;
    assert!((v[0] - 0.925).abs() < 1e-8 && (v[1] - 3.725).abs() < 1e-8);
    p.history(false);
    assert!(draft.fresh(&p.doc, &p.book));
    move_manual(&mut p).unwrap();
    let m = checked(&p, &[122]);
    assert_eq!(checksum(&m).unwrap(), checksum(&a).unwrap());
    m.apply(&mut p, None).unwrap();
    assert!(Arc::ptr_eq(
        &other,
        &p.book.results.0[&key(&p.book, 9111)].0
    ));
}
#[test]
fn breite_dicke_gehrung_teiluebernahme_und_preisaenderung() {
    let mut p = setup();
    edit(&mut p, 125, |i| i.b.y += 0.2).unwrap();
    let wide = checked(&p, &[122]);
    assert!(wide.rows[0].change.net && wide.rows[0].change.material);
    assert!((wide.rows[0].shown().net - 13.26).abs() < 1e-8);
    edit(&mut p, 122, |i| i.thick = 0.36).unwrap();
    let b = p.book.clone();
    assert!(wide.apply(&mut p, None).is_err());
    assert_eq!(b, p.book);
    let layer = checked(&p, &[121, 122, 123]);
    let first = key(&p.book, 122);
    assert_eq!(layer.apply(&mut p, Some(&first)).unwrap(), 1);
    let open = checked(&p, &[121, 123]);
    assert!(open.rows.iter().take(2).all(|r| r.change.joints));
    open.apply(&mut p, None).unwrap();
    let mut b = p.book.clone();
    let pos = b
        .results
        .get(&first)
        .unwrap()
        .prices
        .iter()
        .find(|r| r.label == "Mauerwerk")
        .unwrap();
    crate::kosten::set_price(&mut b.costs, &pos.key, 391.);
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let priced = checked(&p, &[]);
    assert_eq!(priced.dirty(), 1);
    assert!(
        priced.rows[0].repriced && priced.rows[0].change.cost && !priced.rows[0].change.documents
    );
    priced.apply(&mut p, None).unwrap();
    assert_eq!(all(&p).unwrap().dirty(), 0);
    p.history(false);
    assert_eq!(all(&p).unwrap().dirty(), 1);
    p.history(true);
    assert_eq!(all(&p).unwrap().dirty(), 0);
}
#[test]
fn zweites_haus_pruefsumme_und_neue_kennung_nach_entfernung() {
    let mut p = setup();
    let (group, _) = p.book.scope_of(p.book.index(), 9111).unwrap();
    let a = Analysis::scan(&p.doc, &p.book, Scope::Wing(group)).unwrap();
    assert_eq!((a.rows.len(), a.dirty()), (1, 0));
    let mut broken = p.book.clone();
    let k = key(&broken, 9111);
    Arc::make_mut(&mut broken.results.0.get_mut(&k).unwrap().0).sum = "0".repeat(64);
    assert!(broken.results.validate().is_err());
    let saved = crate::detail::encode(&p.doc, &broken);
    assert!(crate::detail::decode(saved.as_bytes()).is_err());
    assert!(p.try_commit_all(p.doc.clone(), broken, false).is_err());
    let mut wall = find(&p.doc, 9111).unwrap().clone();
    assert!(p.execute(&[crate::kern::Op::Delete { id: 9111 }]));
    assert!(all(&p)
        .unwrap()
        .rows
        .iter()
        .any(|r| r.key == k && r.current.is_none()));
    wall.a.y += 1.;
    wall.b.y += 1.;
    let mut d = p.doc.clone();
    d.items.push(wall);
    p.commit(d);
    assert_ne!(k, key(&p.book, 9111));
    let a = checked(&p, &[9111]);
    assert_eq!(a.dirty(), 2);
    assert_eq!(a.rows.iter().filter(|r| r.current.is_none()).count(), 1);
    assert_eq!(a.rows.iter().filter(|r| r.prior.is_none()).count(), 1);
    a.apply(&mut p, None).unwrap();
    assert!(!p.book.results.0.contains_key(&k));
}
#[test]
fn eine_planverknuepfung_und_kosten_beruehren_die_geometrie_nicht() {
    let mut p = setup();
    let mut b = p.book.clone();
    b.sheets = Default::default();
    p.try_commit_all(p.doc.clone(), b, false).unwrap();
    let a = checked(&p, &[]);
    assert!(a.dirty() > 0);
    assert!(a.rows.iter().all(|r| r.change.documents && !r.change.net));
    let s = crate::detail::encode(&p.doc, &p.book);
    let (d, b) = crate::detail::decode(s.as_bytes()).unwrap();
    assert_eq!(Analysis::scan(&d, &b, Scope::Project).unwrap().reused(), 40);
}
#[test]
fn planinhalt_aus_dem_wandvergleich_oeffnen() {
    let mut p = setup();
    let a = all(&p).unwrap();
    let r = a.rows.iter().find(|v| v.shown().id() == 122).unwrap();
    let target = r
        .shown()
        .drawings
        .iter()
        .find(|v| v.id == Some(125))
        .unwrap();
    p.inspect_view(target);
    assert!(p.sheets.open && !p.sheets.pending())
}
