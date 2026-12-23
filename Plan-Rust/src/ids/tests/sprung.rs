//! Rückweg vom eigenen IFC-Export in den Grundriss.
use super::*;
use crate::{
    detail::Book,
    gebaeude::House,
    ids::sprung::{ziel, Ziel},
    ifc::global_id,
    kern::Kind,
};

#[test]
fn jedes_bauteil_des_eigenen_exports_ist_auffindbar() {
    let d = crate::beispiel::haus();
    let mut b = Book::default();
    let mut h = House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    b.house = Some(h);
    let raw = crate::ifc::write(&d, &b, &b.meta).unwrap();
    let modell = Modell::lesen(raw.as_bytes(), &AtomicBool::new(false)).unwrap();
    let mut geschosse = [0usize; 2];
    let mut fenster = 0;
    for o in &modell.objekte {
        let erwartet = matches!(
            o.klasse.as_str(),
            "IFCWALL" | "IFCDOOR" | "IFCWINDOW" | "IFCLIGHTFIXTURE" | "IFCAIRTERMINAL"
        );
        match ziel(&d, &b, &o.guid) {
            Some(Ziel::Bauteil { geschoss, id }) => {
                let plan = b.house.as_ref().unwrap().doc(&d, geschoss);
                let item = plan.items.iter().find(|i| i.id == id).unwrap();
                assert!(erwartet);
                geschosse[geschoss] += 1;
                if o.klasse == "IFCWINDOW" {
                    assert_eq!(item.kind, Kind::Window);
                    fenster += 1;
                }
            }
            Some(Ziel::Geschoss(_)) => {
                assert!(matches!(o.klasse.as_str(), "IFCBUILDINGSTOREY" | "IFCSLAB"));
            }
            None => assert!(!erwartet, "{} {} fehlt", o.klasse, o.name),
        }
    }
    assert!(geschosse.iter().all(|n| *n > 0), "{geschosse:?}");
    assert!(fenster > 0);
}
#[test]
fn fremde_kennung_fuehrt_nirgendwohin() {
    let d = crate::beispiel::haus();
    let b = Book::default();
    assert_eq!(ziel(&d, &b, &guid(27)), None);
    // Dieselbe Bauteilnummer in einem anderen Projekt ist ein anderes Bauteil.
    let wand = d.items.iter().find(|i| i.kind == Kind::Wall).unwrap().id;
    let fremd = global_id("anderes-projekt", "WALL", &format!("item/{wand}"));
    assert_eq!(ziel(&d, &b, &fremd), None);
}
