//! Raumbuch und realer Plattenzuschnitt. Die Wandachse teilt Türschwellen.
use super::*;
use std::collections::BTreeMap;

pub(crate) struct Part {
    pub name: String,
    pub field: Field,
}
impl Part {
    pub fn color(&self) -> Option<[u8; 3]> {
        match self.name.to_lowercase().as_str() {
            "korkstreifen 10 mm" => Some([149,107,63]),
            "edelstahlprofil 20 mm" => Some([104,125,138]),
            "messingprofil 20 mm" => Some([189,144,61]),
            "eichenparkett" | "parkett" => Some([193, 148, 96]),
            "feinsteinzeug" | "fliesen" => Some([204, 216, 218]),
            "naturstein" => Some([169, 164, 151]),
            "beton" => Some([147, 155, 158]),
            _ => None,
        }
    }
}

pub(crate) fn split(doc: &Doc, book: &Book, ix: usize, floor: &Field) -> Option<Vec<Part>> {
    if !book
        .rooms
        .linked_labels()
        .any(|(i, _, r)| i == ix && !r.finish.is_empty())
        || floor.faces.is_empty()
    {
        return None;
    }
    let rooms = crate::raeume::erkennen(doc);
    let stamps = crate::raumdaten::stamps(book, ix, &rooms);
    let mut groups = BTreeMap::<String, Vec<Ring>>::new();
    for (r, s) in rooms.iter().zip(stamps) {
        if s.custom && r.innen && !s.info.finish.is_empty() {
            groups
                .entry(s.info.finish)
                .or_default()
                .push(ring(&r.achsen, false));
        }
    }
    let mut source = floor
        .faces
        .iter()
        .map(|t| ring(t, false))
        .collect::<Vec<Ring>>();
    let mut all = Vec::new();
    let mut parts = Vec::new();
    // Das bündige Profil ersetzt einen Streifen der Deckfläche, ohne Überdeckung.
    for (door,record) in schwelle::installed(doc,book) {
        let paths=vec![ring(&record.strip(door),false)];
        let field=Field::build(source.overlay_as::<i64>(&paths,OverlayRule::Intersect,FillRule::NonZero))?;
        if field.area()<=EPS {continue}
        let cut=source.overlay_as::<i64>(&paths,OverlayRule::Difference,FillRule::NonZero);
        source=cut.into_iter().flatten().collect();
        parts.push(Part{name:record.kind.title().to_string(),field});
    }
    for (name, paths) in groups {
        let field = Field::build(source.overlay_as::<i64>(
            &paths,
            OverlayRule::Intersect,
            FillRule::NonZero,
        ))?;
        all.extend(paths);
        if field.area() > EPS {
            parts.push(Part { name, field });
        }
    }
    if parts.is_empty() {
        return None;
    }
    let rest =
        Field::build(source.overlay_as::<i64>(&all, OverlayRule::Difference, FillRule::NonZero))?;
    if rest.area() > EPS {
        parts.push(Part {
            name: String::new(),
            field: rest,
        });
    }
    // Bei widersprüchlicher Zuordnung keine doppelten Mengen oder überlagerten Flächen.
    let sum = parts.iter().map(|p| p.field.area()).sum::<f64>();
    ((sum - floor.area()).abs() < 1e-6).then_some(parts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::Plan, kern::Op};
    fn areas(d: &Doc, b: &Book) -> BTreeMap<String, f64> {
        let h = b.house.as_ref().unwrap();
        let doc = h.doc(d, 1);
        let l = layout(doc, b, &h.levels[1].plate, h.stair(0).map(|s| s.hole())).unwrap();
        let parts = split(doc, b, 1, &l.floor).unwrap();
        let result = parts
            .into_iter()
            .map(|p| (p.name, p.field.area()))
            .collect::<BTreeMap<_, _>>();
        println!("{result:?}");
        assert!((result.values().sum::<f64>() - l.floor.area()).abs() < 1e-6);
        result
    }
    #[test]
    fn hanghaus_belag_raumwechsel() -> Result<(), String> {
        let mut p = Plan::new(&eframe::egui::Context::default());
        p.kitchen_wall_case()?;
        let initial = areas(&p.doc, &p.book);
        assert!(p.execute(&[Op::Move {
            id: 9,
            dx: 0.4,
            dy: 0.
        }]));
        let changed = areas(&p.doc, &p.book);
        let gain = changed["Eichenparkett"] - initial["Eichenparkett"];
        let loss = initial["Feinsteinzeug"] - changed["Feinsteinzeug"];
        assert!((gain - 1.55).abs() < 0.01 && (gain - loss).abs() < 1e-6);
        assert!((initial["Naturstein"] - changed["Naturstein"]).abs() < 1e-6);
        assert!(p.switch_floor(2));
        assert_eq!(changed, areas(&p.doc, &p.book));
        let path = std::env::temp_dir().join(format!("{}.kplan", crate::ausgabe::uid()));
        crate::modellkern::save(&path, &p.doc, &p.book, None)?;
        let loaded = crate::modellkern::load(&path);
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
        let (doc, book, _) = loaded?;
        assert_eq!(changed, areas(&doc, &book));
        assert!(p.switch_floor(1));
        p.history(false);
        assert_eq!(initial, areas(&p.doc, &p.book));
        Ok(())
    }
}
