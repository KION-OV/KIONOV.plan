//! A–A und B–B teilen die achsunabhängige Geometrie, auch beim Geschosswechsel.
//! Eingaben direkt vergleichen, da Vorschauen dieselbe Revision haben können.
use super::*;
use crate::{
    platte::boden::{Foot, FootprintIndex},
    raeume::Raum,
};

#[derive(Default)]
pub(crate) struct Prepared {
    levels: Vec<Level>,
}

#[derive(Default)]
pub(super) struct Level {
    pub elements: Elements,
    pub rooms: Vec<Raum>,
    /// BIM-48: Räume mit den Kanten geformter Wände. Leer ohne Wandform.
    pub geformt: Vec<Raum>,
    source: Option<Source>,
    pub rim: Vec<crate::schichten::Stueck>,
    pub feet: FootprintIndex,
    #[cfg(test)]
    builds: usize,
}

struct Source {
    plate: Plate,
    loecher: Vec<(Pt, Pt)>,
    walls: Vec<(Option<Spec>, Option<Foot>)>,
    windows: Vec<Option<Spec>>,
    /// BIM-32: Auskragende Balkone öffnen Dämmung und Putz am Deckenrand.
    balkone: Vec<crate::balkon::Balkon>,
    /// BIM-46: Eine gebogene Wand steht auf anderen Bodenstreifen.
    formen: crate::baukoerper::wandform::Profiles,
}

fn openings(doc: &Doc) -> impl Iterator<Item = &Item> {
    doc.items.iter().filter(|w| w.kind.is_opening())
}

impl Level {
    fn sync_rooms(&mut self, doc: &Doc) {
        let walls = doc.items.iter().filter(|w| w.kind == Kind::Wall);
        let changed = !self.elements.walls.iter().eq(walls);
        if changed || !self.elements.openings.iter().eq(openings(doc)) {
            self.elements = Elements::new(doc);
            self.source = None;
        }
        if changed {
            self.rooms = crate::raeume::erkennen(doc);
        }
    }

    fn sync(&mut self, doc: &Doc, book: &Book, house: &House, i: usize) {
        self.sync_rooms(doc);
        let plate = &house.levels[i].plate;
        let loecher = house.loecher(i);
        let wall_specs = self
            .elements
            .walls
            .iter()
            .map(|w| (book.walls.get(&w.id), book.feet.get(&w.id).copied()));
        let window_specs = || {
            openings(doc)
                .filter(|o| o.kind == Kind::Window)
                .map(|o| book.windows.get(&o.id))
        };
        // Die Flügelteilung betrifft nur den Fensterrahmen, keine Bodenfläche.
        if self.source.as_ref().is_some_and(|s| {
            &s.plate == plate
                && s.loecher == loecher
                && s.walls
                    .iter()
                    .map(|(spec, foot)| (spec.as_ref(), *foot))
                    .eq(wall_specs.clone())
                && s.windows.iter().map(Option::as_ref).eq(window_specs())
                && s.balkone.iter().eq(book.balkone.auf(i))
                && s.formen == book.volumes.forms
        }) {
            return;
        }
        self.source = Some(Source {
            plate: plate.clone(),
            loecher,
            walls: wall_specs
                .map(|(spec, foot)| (spec.cloned(), foot))
                .collect(),
            windows: window_specs().map(|spec| spec.cloned()).collect(),
            balkone: book.balkone.auf(i).cloned().collect(),
            formen: book.volumes.forms.clone(),
        });
        self.geformt =
            if book.volumes.forms.is_empty() { Vec::new() } else { crate::raeume::im_modell(doc, book) };
        self.rim = crate::schichten::randkoerper(doc, book, plate, i == 0);
        self.feet = FootprintIndex::new(doc, book, plate);
        #[cfg(test)]
        {
            self.builds += 1;
        }
    }
}

impl Prepared {
    pub(super) fn level(&self, i: usize) -> &Level {
        &self.levels[i]
    }

    #[cfg(test)]
    pub(crate) fn counts(&self) -> Vec<usize> {
        self.levels.iter().map(|f| f.builds).collect()
    }

    pub(crate) fn profile(&mut self, doc: &Doc, h: &House, floor: usize, a: Pt, b: Pt) -> Profil {
        self.levels.resize_with(h.levels.len(), Level::default);
        self.levels[floor].sync_rooms(doc);
        let level = &self.levels[floor];
        crate::schnitt::with_rooms(doc, a, b, &level.rooms, Some(&level.elements))
    }

    pub(super) fn prepare(&mut self, doc: &Doc, book: &Book, h: &House) {
        self.levels.resize_with(h.levels.len(), Level::default);
        for (i, data) in self.levels.iter_mut().enumerate() {
            data.sync(h.doc(doc, i), book, h, i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn draw(
        doc: &Doc,
        book: &Book,
        mut cache: Option<&mut Prepared>,
        offset: f64,
    ) -> (String, ModelView) {
        let axis = book.section.unwrap();
        let delta = Pt::new(offset, 0.);
        let house = book.house.as_ref().unwrap();
        let p = match cache.as_deref_mut() {
            Some(data) => data.profile(doc, house, house.active, axis.a + delta, axis.b + delta),
            None => crate::schnitt::berechne(doc, axis.a + delta, axis.b + delta),
        };
        let (image, _, view) = working(doc, book, &p, None, true, cache);
        (image.svg_body(), view)
    }

    fn compare(doc: &Doc, book: &Book, cache: &mut Prepared, offset: f64) {
        let (svg, view) = draw(doc, book, Some(cache), offset);
        let (fresh, reference) = draw(doc, book, None, offset);
        if svg != fresh {
            let mismatch = svg
                .lines()
                .zip(fresh.lines())
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .take(4)
                .collect::<Vec<_>>();
            panic!(
                "Achse {:?} um {offset}, {} statt {} Befehle. {mismatch:?}",
                book.section,
                svg.lines().count(),
                fresh.lines().count()
            );
        }
        assert_eq!(view.targets, reference.targets);
    }

    #[test]
    fn hanghaus_achsen_und_geschosswechsel() {
        let (mut doc, mut book) = crate::gelaende::erdarbeit::hanghaus::project().unwrap();
        let mut cache = Prepared::default();
        compare(&doc, &book, &mut cache, 0.);
        compare(&doc, &book, &mut cache, 1.3);
        let original = book.section;
        for (a, b) in [
            (Pt::new(-1., 1.4), Pt::new(14., 6.6)),
            (Pt::new(14., 6.6), Pt::new(-1., 1.4)),
        ] {
            book.section = Some(crate::querschnitt::Axis { a, b });
            compare(&doc, &book, &mut cache, 0.);
        }
        book.section = original;
        assert_eq!(cache.counts(), [1, 1, 1]);
        book.house.as_mut().unwrap().switch(&mut doc, 2);
        compare(&doc, &book, &mut cache, 0.);
        assert_eq!(cache.counts(), [1, 1, 1]);
        let id = doc.items.iter().find(|w| w.kind == Kind::Wall).unwrap().id;
        book.feet.insert(id, Foot::Estrich);
        compare(&doc, &book, &mut cache, 0.);
        assert_eq!(cache.counts(), [1, 1, 2]);
        doc.items
            .iter_mut()
            .find(|w| w.kind == Kind::Window)
            .unwrap()
            .sill = 0.;
        compare(&doc, &book, &mut cache, 0.);
        assert_eq!(cache.counts(), [1, 1, 3]);
        book.house.as_mut().unwrap().stairs.clear();
        compare(&doc, &book, &mut cache, 0.);
        assert_eq!(cache.counts(), [1, 2, 4]);
    }

    #[test]
    #[ignore = "Separater Lasttest mit 107904 Objekten"]
    fn bueropark_schnittfolge_xxl() {
        let (doc, book) = crate::messung::campus::example_xxl().unwrap();
        let house = book.house.as_ref().unwrap();
        let count: usize = (0..house.levels.len())
            .map(|i| house.doc(&doc, i).items.len())
            .sum();
        assert_eq!(count, 107_904);
        let mut cache = Prepared::default();
        for x in [181.5, 182.0, 182.5, 183.0] {
            let start = Instant::now();
            let a = Pt::new(x, -1.);
            let b = Pt::new(x, 247.);
            let p = cache.profile(&doc, house, house.active, a, b);
            let (image, _, view) = working(&doc, &book, &p, None, true, Some(&mut cache));
            let elapsed = start.elapsed();
            assert!(view
                .targets
                .iter()
                .any(|(_, pick, _, _)| matches!(pick, Pick::Item(_))));
            assert_eq!(cache.counts(), [1; 8]);
            println!(
                "{count} Objekte, x={x}, {} Zeichenbefehle in {elapsed:?}",
                image.marks.len()
            );
            if x == 183.0 {
                let profile = crate::schnitt::berechne(&doc, a, b);
                let (fresh, _, reference) = working(&doc, &book, &profile, None, true, None);
                assert!(image.svg_body() == fresh.svg_body());
                assert_eq!(view.targets, reference.targets);
            }
        }
    }

    #[test]
    fn hanghaus_schnittfolge() {
        let (doc, book) = crate::gelaende::erdarbeit::hanghaus::project().unwrap();
        let mut cache = Prepared::default();
        compare(&doc, &book, &mut cache, 0.);
        for warm in [false, true] {
            let start = Instant::now();
            for i in 0..24 {
                std::hint::black_box(draw(
                    &doc,
                    &book,
                    warm.then_some(&mut cache),
                    i as f64 * 0.05,
                ));
            }
            println!(
                "24 Schnitte mit SVG, Geschossspeicher {warm} {:?}",
                start.elapsed()
            );
        }
    }
}
