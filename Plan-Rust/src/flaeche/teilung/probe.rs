use super::*;
use crate::{
    app::Tool,
    kern::{Kind, Pt},
};
#[test]
fn hanghaus_anschlussmenue_und_auftrag(){
    for size in [vec2(1280.,720.),vec2(1440.,900.)]{
        let mut d=Desk::new(size);
        d.p.kitchen_wall_case().unwrap();
        d.run(vec![]);
        d.run(vec![]);
        let old=d.p.axis();
        let view=(d.p.center,d.p.scale);
        let (id,name)=d.p.book.network.sections_on_wall(9,1).into_iter()
            .find(|(_,s)|s.starts_with("Abwasser")).unwrap();
        d.click("Anschlüsse");
        d.click_front(&name);
        d.run(vec![]);
        let next=d.p.axis();
        assert_ne!(old,next);
        assert_eq!((d.p.center,d.p.scale),view);
        assert_eq!(d.p.sel,None);
        assert!(d.c.data(|a|a.get_temp::<Pos2>(Id::new(("Schnittobjekt",1usize,format!("Network({id})"))))).is_some());
        d.p.history(false);
        assert_eq!(d.p.axis(),old);
        assert!(d.p.furniture_command("Schnitt durch den Abwasseranschluss"));
        assert_eq!(d.p.axis(),next);
        d.p.select(Some(2));
        assert!(d.p.connection_command("Abwasser").is_err());
        assert_eq!(d.p.axis(),next);
    }
}
#[test]
fn hanghaus_leitung_aus_schnitt_oeffnen() {
    let mut d=Desk::new(vec2(1440.,900.));
    d.p.kitchen_wall_case().unwrap();
    d.run(vec![]);
    d.run(vec![]);
    let at=d.c.data(|a| a.get_temp::<Pos2>(Id::new(("Schnittobjekt",1usize,"Network(6)".to_string())))).unwrap();
    d.press(at);
    d.run(vec![]);
    assert!(d.p.network.open);
}
#[test]
fn zwei_geschosse_und_schnitt_im_zeichenfenster() {
    for size in [vec2(1440., 900.), vec2(1280., 720.), vec2(720., 640.)] {
        let mut d = Desk::new(size);
        d.p.sample_house();
        d.p.tool(Tool::Select);
        d.p.select(None);
        d.click("Teilen");
        d.click_front("Nebeneinander");
        d.run(vec![]);
        assert!(d.p.section.panes.enabled);
        let left = d.p.area;
        assert!(
            left.width() > 135. && left.width() < size.x * 0.65,
            "{left:?}"
        );
        let middle = left.right() + 4.;
        d.press(pos2(middle + left.width() * 0.5, left.center().y));
        d.run(vec![]);
        assert_eq!(d.p.book.index(), 1);
        assert!(d.p.area.center().x > middle);
        let original = d.p.doc.clone();
        let lower = d.p.book.house.as_ref().unwrap().doc(&d.p.doc, 0).clone();
        d.p.tool(Tool::Draw(Kind::Line));
        d.p.place(Pt::new(1., 1.));
        d.p.place(Pt::new(2., 2.));
        d.p.tool(Tool::Select);
        assert_ne!(d.p.doc, original);
        assert_eq!(d.p.book.house.as_ref().unwrap().doc(&d.p.doc, 0), &lower);
        d.click("Teilen");
        d.click_front("Übereinander");
        d.run(vec![]);
        assert!(d.p.area.height() < left.height() * 0.7);
        d.click("Schnitt");
        d.run(vec![]);
        assert!(d.p.section.panes.section_visible() && !d.p.section.open);
        d.click("Schnittlinie");
        let (a, b) = (
            d.p.area.center() - vec2(50., 0.),
            d.p.area.center() + vec2(50., 0.),
        );
        let old = d.p.book.section;
        d.press(a);
        d.press(b);
        assert_ne!(old, d.p.book.section);
        d.p.history(false);
        assert_eq!(d.p.book.section, old);
        d.click("Grundriss");
        assert!(!d.p.section.panes.enabled);
        d.click("Teilen");
        d.click_front("Grundriss + 3D");
        d.run(vec![]);
        assert!(d.p.section.panes.model_visible() && !d.p.perspective);
        let y = d.p.view.yaw;
        let pos = d.p.area.center() + vec2(0., d.p.area.height() + 44.);
        d.run(vec![Event::PointerMoved(pos)]);
        d.run(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        let pos = pos + vec2(42., 0.);
        d.run(vec![Event::PointerMoved(pos)]);
        d.run(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        assert_ne!(y, d.p.view.yaw);
        assert_eq!(d.p.book.index(), 1);
    }
}

#[test]
fn grundrisse_gekoppelt_und_wieder_frei() {
    let mut d = Desk::new(vec2(1440., 900.));
    d.p.sample_house();
    d.p.tool(Tool::Select);
    d.p.select(None);
    d.click("Teilen");
    d.click_front("Nebeneinander");
    d.run(vec![]);
    d.click("Koppeln");
    d.p.center = Pt::new(4., 7.);
    d.p.scale = 55.;
    d.run(vec![]);
    let paired = Some((d.p.center, d.p.scale));
    assert_eq!(d.p.section.panes.reference_camera(), paired);
    d.click("Koppeln");
    d.p.scale = 36.;
    d.run(vec![]);
    assert_eq!(d.p.section.panes.reference_camera(), paired);
    assert_ne!(paired, Some((d.p.center, d.p.scale)));
}

#[test]
fn hanghaus_bauteile_direkt_im_schnitt() {
    use crate::schnittbild::Pick;
    let mut d=Desk::new(vec2(1440.,900.));
    d.p.request_hill();
    d.p.split_section();
    d.run(vec![]);
    d.run(vec![]);
    let p=d.p.shared_profile();
    let model=d.p.section_drawing(&p);
    let print=crate::schnittbild::zeichne(&d.p.doc,&d.p.book,&p,None);
    assert!(model.0.marks.len()<print.0.marks.len());
    let active = d.p.book.index();
    let picked = model.2.targets.iter().find_map(|(floor,kind,_,_)| match kind {
        Pick::Item(id) if *floor == active => Some(*id),
        _ => None,
    }).unwrap();
    d.p.select(Some(picked));
    assert!(std::sync::Arc::ptr_eq(&model, &d.p.section_drawing(&p)));
    d.p.select(None);
    let point=|d:&Desk,ix:usize,t:Pick| d.c.data(|a| a.get_temp::<Pos2>(Id::new(("Schnittobjekt",ix,format!("{t:?}"))))).unwrap();
    let slab=point(&d,2,Pick::Plate);
    d.press(slab);
    d.run(vec![]);
    assert_eq!(d.p.book.index(),2);
    assert!(d.p.plate_highlight(2,Pick::Plate));
    d.click("OK Fertigfußboden halten");
    d.click("Verwerfen");
    d.click("Eigenschaften");
    d.run(vec![]);
    assert!(!d.p.plate_selected());
    let (ix,t,_,_)=model.2.targets.iter().copied().find(|(ix,t,_,_)| *ix==2 && matches!(t,Pick::Item(_))).unwrap();
    let Pick::Item(id)=t else { unreachable!() };
    let at=point(&d,ix,t);
    d.press(at);
    d.run(vec![]);
    assert_eq!(d.p.book.index(),2);
    assert_eq!(d.p.sel,Some(id));
    let (lower,_,_,_)=model.2.targets.iter().copied().find(|(_,t,_,_)|*t==Pick::Stair(0)).unwrap();
    d.press(point(&d,lower,Pick::Stair(0)));
    d.run(vec![]);
    assert_eq!(d.p.book.index(),lower);
    assert_eq!(d.p.section.panes.picked_stair().unwrap().lower,lower);
    assert!(!d.p.st.open);
    assert!(d.p.stair_selected());
    assert!(d.p.inspector_open(&d.c));
    d.click("Schnitt durch Lauf");
    d.run(vec![]);
    assert!(d.p.stair_selected() && d.p.section.panes.section_visible());
    let original = d.p.book.house.as_ref().unwrap().stair(lower).unwrap().clone();
    assert_eq!(d.p.book.section, Some(original.line()));
    d.click("Laufrichtung umkehren");
    d.run(vec![]);
    let h = d.p.book.house.as_ref().unwrap();
    let reversed = h.stair(lower).unwrap();
    assert_eq!(d.p.axis(),reversed.line());
    assert_eq!(reversed.start, original.end);
    assert_eq!(reversed.end, original.start);
    assert_ne!(reversed.hole(), original.hole());
    assert!((h.cut_area(lower+1) - reversed.area()).abs() < 1e-8);
    d.p.history(false);
    assert_eq!(d.p.book.house.as_ref().unwrap().stair(lower), Some(&original));
    d.p.select(None);
    assert!(!d.p.stair_selected());
}

#[test]
fn schnittarchiv_vergleich_am_hang() {
    let mut d=Desk::new(vec2(1440.,900.));
    d.p.request_hill();
    d.p.workspace.inspector=None;
    d.p.split_section();
    let stair=d.p.book.house.as_ref().unwrap().stair(1).unwrap().line();
    d.p.set_axis(stair);
    d.p.store_line("Treppenhaus").unwrap();
    let cross=crate::querschnitt::Axis::middle(&d.p.doc,false);
    d.p.set_axis(cross);
    d.click("Schnitte");
    d.click_front("Als B–B");
    d.run(vec![]);
    d.run(vec![]);
    assert_eq!(d.p.comparison_axis(),Some(stair));
    assert_eq!(d.p.axis(),cross);
    assert_eq!(d.p.section.prepared.counts(), [1,1,1]);
    let (zoom,first)=d.p.compare_test();
    d.p.section.zoom=1.6;
    d.run(vec![]);
    assert_eq!(zoom,d.p.compare_test().0);
    assert!(std::sync::Arc::ptr_eq(&first,&d.p.compare_test().1));
    let mut book=d.p.book.clone();
    book.house.as_mut().unwrap().set_stair(1,None);
    d.p.try_commit_all(d.p.doc.clone(),book,false).unwrap();
    d.run(vec![]);
    let after=d.p.compare_test().1;
    assert_eq!(d.p.section.prepared.counts(), [1,1,2]);
    assert!(!std::sync::Arc::ptr_eq(&first,&after));
    let has_stair=|v:&crate::querschnitt::Drawing| v.2.targets.iter().any(|(i,k,_,_)|
        *i==1 && *k==crate::schnittbild::Pick::Stair(0));
    assert!(has_stair(&first) && !has_stair(&after));
    d.click("Schnitte");
    d.click_front("Treppenhaus");
    d.run(vec![]);
    assert_eq!(d.p.book.section,Some(stair));
    d.p.history(false);
    assert_eq!(d.p.book.section,Some(cross));
}
#[test]
fn hanghaus_vier_ansichten() {
    for size in [vec2(1440.,900.), vec2(1280.,720.)] {
        let mut d=Desk::new(size);
        d.p.request_hill();
        d.p.split_section();
        d.click("Teilen");
        d.click_front("Zwei Geschosse + Schnitt + 3D");
        d.run(vec![]);
        d.run(vec![]);
        assert!(d.p.section.panes.model_visible() && d.p.section.panes.section_visible());
        let rect=|id| d.c.data(|a| a.get_temp::<Rect>(id)).unwrap();
        let other=rect(Id::new("Vergleichsfläche"));
        let cut=rect(Id::new(("Zusatzfläche",false)));
        let model=rect(Id::new(("Zusatzfläche",true)));
        assert!(d.p.area.bottom()<other.top() && other.right()<cut.left());
        assert!(cut.bottom()<model.top() && model.height()>60.);
        let eg = d.p.book.index();
        d.press(other.center());
        d.run(vec![]);
        assert_eq!(d.p.book.index(),eg+1);
        assert!(d.p.area.top()>other.top()-2.);
        let start = d.p.view.yaw;
        let pos = model.center();
        d.run(vec![Event::PointerMoved(pos)]);
        let button=|pos,pressed| Event::PointerButton{pos,button: PointerButton::Primary,pressed,modifiers:Modifiers::NONE};
        d.run(vec![button(pos,true)]);
        let end=pos+vec2(38.,0.);
        d.run(vec![Event::PointerMoved(end)]);
        d.run(vec![button(end,false)]);
        assert_ne!(d.p.view.yaw,start);
        assert_eq!(d.p.book.index(),eg+1);
        d.click("Teilen");
        d.click_front("Zwei Geschosse + Schnitt");
        d.run(vec![]);
        assert!(d.p.section.panes.section_visible() && !d.p.section.panes.model_visible());
        d.click("Teilen");
        d.click_front("Grundriss + Schnitt + 3D");
        d.run(vec![]);
        assert!(d.p.section.panes.section_visible() && d.p.section.panes.model_visible());
        d.click("Grundriss");
        assert!(!d.p.section.panes.enabled);
    }
}

#[test]
fn hanghaus_einpassen_und_detail_behalten() {
    let mut d=Desk::new(vec2(1440.,900.));
    d.p.request_hill();
    d.p.workspace.inspector=None;
    d.p.split_section();
    d.run(vec![]);
    d.run(vec![]);
    assert!(!d.p.inspector_open(&d.c));
    let width=d.p.area.width();
    let center=d.p.center;
    let scale=d.p.scale;
    d.p.pick_model_stair(1);
    d.run(vec![]);
    d.run(vec![]);
    assert!(d.p.inspector_open(&d.c) && d.p.area.width() < width);
    assert_eq!(center,d.p.center);
    assert!(d.p.scale < scale);
    d.p.center=Pt::new(4.,7.);
    d.p.scale=80.;
    d.click("Eigenschaften");
    d.run(vec![]);
    assert_eq!(d.p.center,Pt::new(4.,7.));
    assert_eq!(d.p.scale,80.);
}

#[test]
fn hanghaus_schnitt_teiler_verschieben() {
    let mut d = Desk::new(vec2(1440., 900.));
    d.p.request_hill();
    assert!(d.p.perspective && d.p.book.house.is_some());
    d.p.split_section();
    d.run(vec![]);
    d.run(vec![]);
    assert!(d.p.section.panes.section_visible() && !d.p.perspective);
    let r = d.p.area;
    let pos = pos2(r.right() + 4., r.center().y);
    d.run(vec![Event::PointerMoved(pos)]);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    d.run(vec![button(pos, true)]);
    let end = pos + vec2(60., 0.);
    d.run(vec![Event::PointerMoved(end)]);
    d.run(vec![button(end, false)]);
    d.run(vec![]);
    assert!((d.p.area.width() - r.width() - 60.).abs() < 2., "{r:?} {:?}", d.p.area);
}
