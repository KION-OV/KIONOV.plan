//! LAND-12 · Grundstück als eigene IFC-Datei: geplantes Gelände, Freianlagen,
//! Außenleitungen und Absteckpunkte. Das Gebäude bleibt in seiner Datei. Beide
//! haben denselben Nullpunkt, dieselben Kennungen und denselben Kartenbezug.
use super::*;
use crate::baukoerper::Face;
use crate::grundstueck::lageplan::Lagebild;

const BODEN: u32 = 0xa9b48c;

pub(crate) fn schreiben(doc: &Doc, book: &Book, meta: &Meta, l: &Lagebild, schema: Schema) -> Result<String, String> {
    l.ausgabe_pruefen()?;
    meta.validate()?;
    if let Some(g) = &book.coordinates {
        g.validate()?
    }
    let mut file = File { schema, uid: meta.uid.clone(), identity: book.identity.clone(), ..Default::default() };
    let site = file.project(meta, book.coordinates.as_ref());
    let mut drin = vec![];
    if let Some(n) = l.gelaende().filter(|_| l.rahmen.hoehen) {
        let faces: Vec<Face> = n
            .ecken()
            .map(|d| Face { points: d.map(|p| (Pt::new(p[0], p[1]), p[2] - l.null)), color: [0; 3] })
            .collect();
        let shape = file.triangulated(&faces, BODEN);
        let at = file.place(site.place, 0., 0., 0., None);
        let (name, status) = if l.planung.is_some() { ("Geplantes Gelände", "NEW") } else { ("Aufgenommenes Gelände", "EXISTING") };
        let obj = file.root("GEOGRAPHICELEMENT", "terrain", name, &format!("$,#{at},#{shape},'GELAENDE',.TERRAIN."));
        file.properties(obj, "terrain", "GELAENDE", &[("Status", identifier(status)), ("PlanArea", area(n.grundflaeche()))]);
        drin.push(obj);
    }
    // Ohne Höhe hat ein Punkt im Modell keinen Ort. Er steht in der Punktliste.
    for p in &l.punkte {
        let Some(z) = p.hoehe else { continue };
        let at = file.place(site.place, p.ort.x, 0. - p.ort.y, z - l.null, None);
        let punkt = file.entity("IFCCARTESIANPOINT((0.,0.,0.))".into());
        let rep = file.entity(format!("IFCSHAPEREPRESENTATION(#{},'Annotation','Point',(#{punkt}))", file.model));
        let shape = file.entity(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"));
        let key = format!("stake/{}", p.nummer);
        // IFC4.3 kennt zusätzlich eine freigestellte Art der Anmerkung.
        let art = if schema == Schema::Ifc4x3 { ",$" } else { "" };
        let obj = file.root("ANNOTATION", &key, &p.nummer, &format!("'Absteckpunkt',#{at},#{shape}{art}"));
        let [e, n] = l.rahmen.gitter(p.ort);
        let achsen = if l.rahmen.lokal { ["LocalX", "LocalNorth"] } else { ["Easting", "Northing"] };
        file.properties(
            obj,
            &key,
            &p.nummer,
            &[
                ("Kind", identifier(p.art.titel())),
                ("Description", format!("IFCTEXT({})", text(&p.beschreibung))),
                (achsen[0], length(e)),
                (achsen[1], length(n)),
                ("Elevation", length(z)),
                ("ElevationReference", identifier(p.bezug)),
            ],
        );
        drin.push(obj);
    }
    file.aussenleitungen(site, doc, book, 0., &mut drin);
    file.net_systems();
    if !drin.is_empty() {
        file.root("RELCONTAINEDINSPATIALSTRUCTURE", "siteplan", "", &format!("({}),#{}", refs(&drin), site.obj));
    }
    file.garten(book);
    ausgeben(file, meta)
}
