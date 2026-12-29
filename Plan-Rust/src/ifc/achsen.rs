//! BIM-33 · Achsraster als IfcGrid am Gebäude. Achsen 1, 2, 3 sind UAxes,
//! Achsen A, B, C sind VAxes. Jede Achse ist eine Strecke in der Ebene mit
//! derselben Länge wie im Grundriss, einschließlich Überstand.
use super::*;
use crate::achsen::{Raster, Schar};

impl File {
    pub(super) fn achsraster(&mut self, book: &Book, building: Location) {
        if book.achsen.raster.is_empty() {
            return;
        }
        let kontext = self.entity(format!(
            "IFCGEOMETRICREPRESENTATIONSUBCONTEXT('FootPrint','Model',*,*,*,*,#{},$,.PLAN_VIEW.,$)",
            self.model
        ));
        let raster: Vec<Id> = book.achsen.raster.iter().map(|r| self.raster(r, kontext, building)).collect();
        self.root(
            "RELCONTAINEDINSPATIALSTRUCTURE",
            "axis-grids",
            "",
            &format!("({}),#{}", refs(&raster), building.obj),
        );
    }

    fn raster(&mut self, r: &Raster, kontext: Id, building: Location) -> Id {
        let mut linien = Vec::new();
        let [u, v] = Schar::BEIDE.map(|s| {
            r.schar(s)
                .iter()
                .map(|a| {
                    let l = r.linie(s, a.lage);
                    let [p, q] = [l.a, l.b]
                        .map(|p| self.entity(format!("IFCCARTESIANPOINT(({},{}))", real(p.x), real(-p.y))));
                    let linie = self.entity(format!("IFCPOLYLINE((#{p},#{q}))"));
                    linien.push(linie);
                    self.entity(format!("IFCGRIDAXIS({},#{linie},.T.)", label(&a.name)))
                })
                .collect::<Vec<_>>()
        });
        let menge = self.entity(format!("IFCGEOMETRICCURVESET(({}))", refs(&linien)));
        let bild = self.entity(format!(
            "IFCSHAPEREPRESENTATION(#{kontext},'FootPrint','GeometricCurveSet',(#{menge}))"
        ));
        let form = self.entity(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{bild}))"));
        let place = self.place(building.place, 0., 0., 0., None);
        self.root(
            "GRID",
            &format!("axis-grid/{}", r.id),
            &r.name,
            &format!("$,#{place},#{form},({}),({}),$,.RECTANGULAR.", refs(&u), refs(&v)),
        )
    }
}
