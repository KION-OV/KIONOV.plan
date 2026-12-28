//! Der leere Schlüssel steht für die Arbeitsachse. Benannte Schnitte bleiben unabhängig.
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum Link {
    Element { id: u32, key: String, radius: f64 },
    Anschluss { id: u32, key: String, radius: f64, point: u32 },
    Flight { key: String },
    Missing,
}

impl Link {
    pub(crate) fn item(doc: &Doc, book: &Book, item: &Item) -> Self {
        let midpoint = (item.a + item.b) * 0.5;
        let mut radius = 1_f64;
        for w in doc.items.iter().filter(|w| w.kind == Kind::Wall) {
            radius = radius.max(midpoint.dist(w.a)).max(midpoint.dist(w.b));
        }
        if let Some(h) = &book.house {
            for p in h
                .levels
                .iter()
                .flat_map(|f| &f.plate.outline)
                .chain(&h.roof.outline)
            {
                radius = radius.max(midpoint.dist(*p));
            }
        }
        Self::Element {
            id: item.id,
            key: book.identity.key(&format!("item/{}", item.id)),
            radius: radius + 0.5,
        }
    }
    pub(crate) fn stair(book: &Book, k: impl Into<crate::treppe::Kennung>) -> Self {
        let k: crate::treppe::Kennung = k.into();
        Self::Flight {
            key: book.identity.key(&format!("stair/{}", k.schluessel())),
        }
    }
    pub(super) fn caption(&self) -> String {
        match self {
            Self::Element { id, .. } => format!("Bauteil #{id}"),
            Self::Anschluss { point, .. } => format!("Anschluss #{point}"),
            Self::Flight { .. } => "Treppenlauf".into(),
            Self::Missing => "Bezug fehlt".into(),
        }
    }
    pub(crate) fn axis(&self, d: &Doc, b: &Book) -> Option<Axis> {
        let axis = match self {
            Self::Missing => return None,
            Self::Flight { key } => b
                .house
                .as_ref()?
                .stairs
                .iter()
                .find(|s| b.identity.key(&format!("stair/{}", s.kennung().schluessel())) == *key)?
                .line(),
            Self::Element { id, key, radius } | Self::Anschluss { id,key,radius,.. } => {
                if b.identity.key(&format!("item/{id}")) != *key || *radius < 0.025 {
                    return None;
                }
                let item = find(b.plan(d, *id), *id)?;
                if item.kind != Kind::Wall && !item.kind.is_opening() {
                    return None;
                }
                let dir = item.b - item.a;
                let mid = match self {
                    Self::Anschluss { point,.. } => b.network.section_point(*point,*id,d,b)?,
                    _ => (item.a + item.b) * 0.5,
                };
                let n = Pt::new(-dir.y, dir.x) * (*radius / item.a.dist(item.b));
                Axis {
                    a: mid - n,
                    b: mid + n,
                }
            }
        };
        axis.valid().then_some(axis)
    }
}
pub(crate) fn check_links(d: &Doc, b: &Book) -> Result<(), String> {
    for (name, link) in &b.section_links {
        let Some(&saved) = (if name.is_empty() {
            b.section.as_ref()
        } else {
            b.section_lines.get(name)
        }) else {
            return Err("Schnittlinie zum Bauteilbezug fehlt.".into());
        };
        if *link == Link::Missing {
            continue;
        }
        let actual = link
            .axis(d, b)
            .ok_or("Ungültiger Bauteilbezug im Schnitt.")?;
        if actual.a.dist(saved.a) > 1e-7 || actual.b.dist(saved.b) > 1e-7 {
            return Err("Schnittlinie und Bauteilbezug widersprechen sich.".into());
        }
    }
    Ok(())
}
pub(crate) fn follow_links(d: &Doc, b: &mut Book) {
    if b.section_links.is_empty() {
        return;
    }
    let mut links = std::mem::take(&mut b.section_links);
    for (name, link) in &mut links {
        if let Some(axis) = link.axis(d, b) {
            if name.is_empty() {
                b.section = Some(axis)
            } else if let Some(line) = b.section_lines.get_mut(name) {
                *line = axis;
            }
        } else {
            *link = Link::Missing;
        }
    }
    b.section_links = links;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hanghaus_rohr_anschlussschnitt()->Result<(),String>{
        let mut p=Plan::new(&Context::default());
        p.kitchen_wall_case()?;
        let wall=find(&p.doc,9).unwrap().clone();
        let (id,_)=p.book.network.sections_on_wall(9,p.book.index()).into_iter()
            .find(|(_,s)|s.starts_with("Abwasser")).unwrap();
        p.section_through(&wall,Some(id));
        p.store_line("Spüle")?;
        let start=p.axis();
        let point=p.book.network.section_point(id,9,&p.doc,&p.book).unwrap();
        assert!(point.dist((start.a+start.b)*0.5)<1e-7);
        assert!(p.execute(&[Op::Move{id:9,dx:0.4,dy:0.}]));
        assert!((p.axis().a.x-start.a.x-0.4).abs()<1e-7);
        assert_eq!(p.book.section_lines["Spüle"],p.axis());
        let profile=p.shared_profile();
        let drawing=p.section_drawing(&profile);
        assert!(drawing.2.targets.iter().any(|(_,t,_,_)|*t==crate::schnittbild::Pick::Network(id)));
        let path=std::env::temp_dir().join(format!("{}.kplan",crate::ausgabe::uid()));
        crate::modellkern::save(&path,&p.doc,&p.book,None)?;
        let saved=crate::modellkern::load(&path);
        std::fs::remove_file(path).map_err(|e|e.to_string())?;
        let (d,b,_)=saved?;
        check_links(&d,&b)?;
        assert_eq!(b.section_links,p.book.section_links);
        p.history(false);
        assert_eq!(p.axis(),start);
        Ok(())
    }
    #[test]
    fn schnittbezug_fenster_tuer_und_wand() {
        for (id, dx, dy) in [(21, 0.2, 0.), (13, 0.1, 0.), (11, 0.1, 0.)] {
            let mut p = Plan::new(&Context::default());
            p.sample_house();
            let item = find(&p.doc, id).unwrap().clone();
            let link = Link::item(&p.doc, &p.book, &item);
            let start = link.axis(&p.doc, &p.book).unwrap();
            p.set_linked_axis(start, Some(link.clone()));
            p.store_line("Kontrolle").unwrap();
            assert!(p.execute(&[Op::Move { id, dx, dy }]), "Objekt {id}");
            let shifted = p.axis();
            assert!((shifted.a.x - start.a.x - dx).abs() < 1e-7);
            assert_eq!(p.book.section_lines["Kontrolle"], shifted);
            p.history(false);
            assert_eq!(p.axis(), start);
            p.history(true);
            assert_eq!(p.axis(), shifted);
            p.set_axis(start);
            assert!(!p.book.section_links.contains_key(""));
            assert!(p.execute(&[Op::Delete { id }]));
            assert_eq!(p.book.section_lines["Kontrolle"], shifted);
            assert_eq!(p.book.section_links["Kontrolle"], Link::Missing);
            p.history(false);
            assert_eq!(p.book.section_links["Kontrolle"], link);
            p.history(true);
            let mut doc = p.doc.clone();
            doc.items.push(item);
            p.try_commit_all(doc, p.book.clone(), false).unwrap();
            assert_eq!(p.book.section_links["Kontrolle"], Link::Missing);
            assert_eq!(p.book.section_lines["Kontrolle"], shifted);
            assert_eq!(p.axis(), start);
        }
    }
}
