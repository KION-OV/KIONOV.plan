use super::*;
fn sample() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.sample_office();
    p
}
#[test]
fn sprache_und_ziele_unabhaengig_und_rueckgaengig() {
    let mut p = sample();
    p.book.meta.door_mm = 1071;
    p.book.meta.sill_mm = 839;
    p.office = Editor::default();
    p.open_office();
    let mut e = std::mem::take(&mut p.office);
    let original = p.doc.clone();
    let old = p.book.clone();
    for italian in [true, false, true] {
        e.draft.regional(italian);
        assert_eq!((e.draft.meta.door_mm, e.draft.meta.sill_mm), (1071, 839));
    }
    assert!(e.apply(&mut p).is_err());
    assert_eq!(p.book, old);
    assert!(!e.start.differences(&e.draft, true).is_empty());
    e.confirm = true;
    e.apply(&mut p).unwrap();
    assert_eq!(p.doc, original);
    assert_eq!(p.book.meta.lang, 1);
    assert_eq!(p.book.meta.uid, old.meta.uid);
    assert_eq!(p.book.office.length(1071.), "107,1 cm");
    let bytes = crate::detail::encode(&p.doc, &p.book);
    let (_, loaded) = crate::detail::decode(bytes.as_bytes()).unwrap();
    assert_eq!(loaded.office, p.book.office);
    p.history(false);
    assert_eq!(p.book.office, old.office);
    assert_eq!(p.book.meta, old.meta);
}
#[test]
fn austausch_enthaelt_keine_projektkennung_und_ersetzt_ziele_nur_ausdruecklich() {
    let p = sample();
    let mut e = p.office;
    let mut t = Template::from(&e.draft);
    t.door_mm = 1200;
    let bytes = serde_json::to_vec_pretty(&t).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains(&p.book.meta.uid));
    assert_eq!(Template::read(&bytes).unwrap(), t);
    e.draft.meta.door_mm = 996;
    e.draft.transfer(&t, false);
    assert_eq!(e.draft.meta.door_mm, 996);
    e.draft.transfer(&t, true);
    assert_eq!(e.draft.meta.door_mm, 1200);
    t.lang = 7;
    assert!(Template::read(&serde_json::to_vec(&t).unwrap()).is_err());
    assert!(Template::read(&vec![0; 8193]).is_err());
}
#[test]
fn beide_zielvergleiche_positiv_negativ_grenze_unbestimmt() {
    use regeln::{compare, Resultat::*};
    for target in [809, 963] {
        let mm = target as f64;
        assert_eq!(compare(Some(mm + 1.), target), Above);
        assert_eq!(compare(Some(mm - 0.01), target), Below);
        assert_eq!(compare(Some(mm + 1e-8), target), Equal);
        assert_eq!(compare(None, target), Unknown);
        assert_eq!(compare(Some(mm), 0), Unknown);
        assert_eq!(compare(Some(f64::NAN), target), Unknown);
    }
}
#[test]
fn quellennotizen_koennen_keine_fremde_bestaetigung_erzeugen() {
    assert!(serde_json::from_str::<regeln::Source>(r#"{"approved":true}"#).is_err());
    let a: regeln::Source =
        serde_json::from_str(r#"{"edition":"Muster 1","start":"2026-03-20","end":"2026-03-19"}"#)
            .unwrap();
    assert!(a.validate().is_err());
    assert_eq!(a.missing(), 5);
    assert_eq!(regeln::Source::default().missing(), 8);
}
#[test]
fn seit_vorschau_geaenderte_werte_blockieren_die_uebernahme() {
    let mut p = sample();
    let mut e = std::mem::take(&mut p.office);
    e.confirm = true;
    p.book.meta.sill_mm = 912;
    assert!(e.apply(&mut p).is_err());
    assert_eq!(p.book.meta.sill_mm, 912);
}
