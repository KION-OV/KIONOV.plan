//! BIM-40 · Mehrere Häuser in einer IFC-Datei. Ein Projekt und ein Grundstück,
//! je Haus ein IfcBuilding mit Lage, Drehung und Höhe und den eigenen
//! Geschossen. Die Kennungen des Bezugshauses sind dieselben wie in früheren
//! Exporten mit einem Haus, die übrigen Häuser haben ihren eigenen Namensraum.
use super::*;
use crate::hausgruppe::{ansicht, fuge, namensraum, sichten, Art, Haus};

/// Alle Häuser oder nur das mit der Kennung `nur`, an derselben Stelle.
pub(super) fn schreiben(
    doc: &Doc,
    book: &Book,
    meta: &Meta,
    schema: Schema,
    nur: Option<&str>,
) -> Result<String, String> {
    let alle = sichten(doc, book);
    let (_, bezug_doc, bezug) = alle.first().ok_or("Das Projekt enthält kein Haus.")?;
    let gewaehlt: Vec<_> = alle.iter().filter(|(h, ..)| nur.is_none_or(|k| h.kennung == k)).collect();
    if gewaehlt.is_empty() {
        return Err("Dieses Haus gibt es nicht.".into());
    }
    for (h, d, b) in &gewaehlt {
        gepruft(d, b, meta).map_err(|e| format!("{}: {e}", h.name))?;
    }
    let mut file = File {
        schema,
        uid: meta.uid.clone(),
        identity: bezug.identity.clone(),
        ..Default::default()
    };
    if let Some(g) = &bezug.coordinates {
        g.validate()?
    }
    let site = file.project(meta, bezug.coordinates.as_ref());
    let mut gebaeude = Vec::new();
    for (h, d, b) in gewaehlt {
        file.uid = namensraum(b, &meta.uid);
        file.identity = b.identity.clone();
        let building = file.building(&h.name, site, Some(h));
        file.properties(
            building.obj,
            "building",
            &h.kennung,
            &[
                ("Height", length(h.hoehe)),
                ("RotationDegreesCCW", format!("IFCREAL({})", real(h.drehung))),
                ("Heated", format!("IFCBOOLEAN({})", if h.beheizt { ".T." } else { ".F." })),
            ],
        );
        inhalt(&mut file, d, b, meta, building)?;
        gebaeude.push(building.obj);
    }
    file.uid = meta.uid.clone();
    file.identity = Default::default();
    file.group("site", site.obj, &gebaeude);
    if nur.is_none() {
        file.gebaeudefugen(bezug_doc, bezug, meta, site);
    }
    ausgeben(file, meta)
}

impl File {
    /// Ein Gebäude auf dem Grundstück. Ohne Haus steht es im Nullpunkt.
    pub(super) fn building(&mut self, name: &str, site: Location, h: Option<&Haus>) -> Location {
        let (ort, z, dir) = h.map_or((Pt::default(), 0., None), |h| {
            (h.lage, h.hoehe, (h.drehung != 0.).then(|| h.drehen(Pt::new(1., 0.))))
        });
        let place = self.place(site.place, ort.x, 0. - ort.y, z, dir);
        let obj = self.root("BUILDING", "building", name, &format!("$,#{place},$,$,.ELEMENT.,$,$,$"));
        Location { obj, place }
    }

    /// Fugen gehören keinem Haus allein und stehen deshalb am Grundstück.
    fn gebaeudefugen(&mut self, doc: &Doc, book: &Book, m: &Meta, site: Location) {
        let titel = tr(m, ["Gebäudefuge", "Giunto tra edifici", "Building joint", "Joint entre bâtiments"]);
        let g = &book.hausgruppe;
        let mut ids = Vec::new();
        for f in g.fugen.iter().filter(|f| f.art == Art::Zweischalig) {
            for (i, l) in fuge::messen(doc, book, f).laeufe.iter().enumerate() {
                let [r, g, b] = ansicht::FUGE;
                let shape = self.triangulated(&ansicht::fugenkoerper(l), u32::from_be_bytes([0, r, g, b]));
                let at = self.place(site.place, 0., 0., 0., None);
                let key = format!("building-joint/{}/{i}", f.kennung);
                let id = self.root(
                    "BUILDINGELEMENTPROXY",
                    &key,
                    titel,
                    &format!("$,#{at},#{shape},{},.NOTDEFINED.", label(&f.kennung)),
                );
                let [unten, oben] = l.hoehen();
                let stoff = if f.stoff.is_empty() { "offen" } else { f.stoff.as_str() };
                self.properties(
                    id,
                    &key,
                    &f.kennung,
                    &[
                        ("FirstBuilding", identifier(&f.a)),
                        ("SecondBuilding", identifier(&f.b)),
                        ("Filling", format!("IFCTEXT({})", text(stoff))),
                        ("Width", length(l.breite)),
                        ("Length", length(l.laenge())),
                        ("Height", length(oben - unten)),
                        ("Area", area(l.flaeche())),
                        ("Volume", volume(l.flaeche() * l.breite)),
                    ],
                );
                ids.push(id);
            }
        }
        if !ids.is_empty() {
            let obj = site.obj;
            self.root("RELCONTAINEDINSPATIALSTRUCTURE", "site", "", &format!("({}),#{obj}", refs(&ids)));
        }
    }
}
