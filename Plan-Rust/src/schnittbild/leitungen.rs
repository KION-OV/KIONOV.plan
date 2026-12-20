use super::*;
use crate::netze::schnitt::Trace;
#[cfg(test)]
const POWER: u32 = 0xb55a19;

pub(super) fn draw(
    b: &mut Bild,
    book: &Book,
    p: &Profil,
    v: &Page,
    [lo, hi]: [f64; 2],
    mut view: Option<&mut ModelView>,
) {
    let pos = |[s, z]: [f64; 2]| [v.x(s), v.y(z)];
    let (start,end)=(lo.max(0.),hi.min(p.len));
    if end<=start {return;}
    let axis=(p.b-p.a)*(1./p.len);
    let origin=p.a+axis*start;
    book.network.pipe_faces(book,None,0.,Some((origin,axis)),|tri,[r,g,blue]|{
        if let Some(pair)=super::einrichtung::cut(tri,origin,axis,end-start){
            let [a,c]=pair.map(|[s,h]|pos([s+start,h]));
            if a!=c { b.line(a,c,0.82,u32::from_be_bytes([0,r,g,blue])); }
        }
    });
    for (trace,ink) in book.network.service_section(book, p, lo, hi) {
        match trace {
            Trace::Run(a, c) => {
                if ink == 0xb55a19 {
                    b.line(pos(a), pos(c), 3.4, WHITE);
                    b.line(pos(a), pos(c), 1.8, ink);
                }else{
                    b.line(pos(a), pos(c), 0.55, ink);
                }
            }
            Trace::Crossing(at) => {
                b.circle(pos(at), 2.7, WHITE, ink, 1.);
                b.circle(pos(at), 0.9, ink, NONE, 0.);
            }
            Trace::Node { at, ix, id, device } => {
                let [x, y] = pos(at);
                if device {
                    b.rect(x - 3., y - 3., 6., 6., WHITE, ink, 1.4);
                } else {
                    b.circle([x, y], 2., ink, WHITE, 0.6);
                }
                if let Some(model) = view.as_deref_mut() {
                    model.add(
                        ix,
                        Pick::Network(id),
                        [x - 3.5, y - 3.5],
                        [x + 3.5, y + 3.5],
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::Plan, kern::Op, papier::Mark};
    #[test]
    fn hanghaus_rohr_schnitt_neben_achse()->Result<(),String>{
        let mut p=Plan::new(&eframe::egui::Context::default());
        p.kitchen_wall_case()?;
        let (at,u,_)=p.sink_at(9)?;
        let water=at-u*0.10;
        let n=Pt::new(-u.y,u.x);
        let view=Page{left:0.,k:1000.,ff:0.,top:0.};
        for offset in [0.010,0.013]{
            let centre=water+u*offset;
            let profile=Profil{a:centre-n,b:centre+n,len:2.,..Default::default()};
            let mut image=Bild::default();
            draw(&mut image,&p.book,&profile,&view,[0.,2.],None);
            // Beide Flanken zwischen 20 und 500 mm über FFB messen.
            // Die ebenfalls geschnittene Stirnfläche des Zuleitungsrohrs endet bei 12,5 mm.
            let height:f32=image.marks.iter().filter_map(|m|match m{
                Mark::Line(a,c,_,0x00867c) if (a[0]-c[0]).abs()<1e-6=>
                    Some((a[1].clamp(-500.,-20.)-c[1].clamp(-500.,-20.)).abs()),
                _=>None,
            }).sum();
            if offset<0.0125 {
                assert!((height-960.).abs()<0.01,"{height}");
            } else {
                assert_eq!(height,0.);
            }
        }
        Ok(())
    }
    #[test]
    fn hanghaus_leitung_schnitt() -> Result<(), String> {
        let mut p = Plan::new(&eframe::egui::Context::default());
        p.kitchen_wall_case()?;
        let check = |p: &mut Plan| {
            let profile = p.shared_profile();
            let drawing = p.section_drawing(&profile);
            assert!(std::sync::Arc::ptr_eq(
                &drawing,
                &p.section_drawing(&profile)
            ));
            let print = zeichne(&p.doc, &p.book, &profile, None).0;
            let [_, ff, k] = drawing.2.planes[1];
            let (_, _, left, right) = drawing
                .2
                .targets
                .iter()
                .find(|(ix, t, _, _)| *ix == 1 && *t == Pick::Item(9))
                .unwrap();
            let (lo, hi) = (left[0].min(right[0]), left[0].max(right[0]));
            assert!(((hi - lo) / k - 0.12).abs() < 1e-5);
            let mut socket = None;
            for &(ix, target, a, b) in &drawing.2.targets {
                if let Pick::Network(id) = target {
                    assert_eq!(ix, 1);
                    let z = match id {
                        4 => 1.15,
                        6 => 0.35,
                        _ => panic!("Fremder Punkt {id}"),
                    };
                    assert!(((ff - (a[1] + b[1]) * 0.5) / k - z).abs() < 1e-5);
                    if id == 6 {
                        socket = Some((a[0] + b[0]) * 0.5 / k);
                    }
                }
            }
            for image in [&drawing.0, &print] {
                let mut coats = image
                    .marks
                    .iter()
                    .filter_map(|m| match m {
                        Mark::Poly(points, 0xf6f2ec, _, _)
                            if points.len() == 4
                                && points[0][0] >= lo - 0.001
                                && points[1][0] <= hi + 0.001
                                && (points[2][1] - ff).abs() < 0.001 =>
                        {
                            Some((points[0][0], points[1][0]))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                coats.sort_by(|a, b| a.0.total_cmp(&b.0));
                assert_eq!(coats.len(), 2, "{coats:?}");
                assert!(((coats[0].1 - coats[0].0) / k - 0.01).abs() < 1e-5);
                assert!(((coats[1].0 - coats[0].1) / k - 0.1).abs() < 1e-5);
                assert!(((coats[1].1 - coats[1].0) / k - 0.01).abs() < 1e-5);
                let lengths = image
                    .marks
                    .iter()
                    .filter_map(|m| match m {
                        Mark::Line(a, b, _, POWER) => {
                            Some((a[1] - b[1]).abs() / (image.units_per_mm * 1000.))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(lengths.len(), 1);
                assert!((lengths[0] - 0.8).abs() < 1e-5);
            }
            socket.unwrap()
        };
        let x = check(&mut p);
        assert!(p.execute(&[Op::Move {
            id: 9,
            dx: 0.4,
            dy: 0.
        }]));
        assert!(((check(&mut p) - x).abs() - 0.4).abs() < 1e-5);
        p.history(false);
        assert_eq!(check(&mut p), x);
        Ok(())
    }
}
