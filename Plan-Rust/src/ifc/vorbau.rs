//! BIM-38 · Vordächer und Glasdächer von Wintergärten als IfcRoof mit eigenem
//! Körper. Wände, Fenster, Bodenplatte und Stützen stehen wie alle anderen in
//! der Datei.
use super::*;
use crate::baukoerper::Face;
use crate::dacheinbau::Farbe;
use crate::vorbau::{auswerten, Art, Stand};

impl File {
    pub(super) fn vorbauten(&mut self, doc: &Doc, book: &Book, level: Location, i: usize, contained: &mut Vec<Id>) {
        if book.vorbauten.is_empty() {
            return;
        }
        for s in auswerten(doc, book).iter().filter(|s| s.gueltig() && s.ebene == Some(i)) {
            contained.extend(self.vorbau(book, s, level));
        }
    }
    fn vorbau(&mut self, book: &Book, s: &Stand, level: Location) -> Option<Id> {
        let w = s.werte?;
        // Eine Darstellung je Farbe, zusammen ein Bauteil.
        let mut gruppen: BTreeMap<Farbe, Vec<Face>> = BTreeMap::new();
        for k in &s.koerper {
            gruppen.entry(k.farbe).or_default().extend(k.dreiecke(0.));
        }
        let flaechen: Vec<Id> = gruppen
            .iter()
            .map(|(f, d)| self.faceset(d, if *f == Farbe::Glas { GLASS } else { f.zahl() }))
            .collect();
        let rep = self.tessellation(&flaechen);
        let pos = self.place(level.place, 0., 0., 0., None);
        let form = if w.neigung > 0. { "SHED_ROOF" } else { "FLAT_ROOF" };
        let key = format!("canopy/{}", s.id);
        let obj = self.root("ROOF", &key, &s.name, &format!("$,#{pos},#{rep},{},.{form}.", label(&s.id)));
        let mut data = vec![
            ("Kind", identifier(s.art.titel())),
            ("Host", identifier(&book.identity.part("item", s.wand))),
            ("Width", length(w.breite)),
            ("Projection", length(w.tiefe)),
            ("ConnectionHeight", length(w.anschluss)),
            ("EavesHeight", length(w.vorn)),
            ("PitchDegrees", format!("IFCREAL({})", real(w.neigung))),
            ("RoofArea", area(w.dach)),
            ("RainArea", area(w.regen)),
        ];
        if let Some(g) = w.glas {
            data.push(("GlassArea", area(g.glas)));
            data.push(("FrameArea", area(g.rahmen)));
        }
        let v = &book.vorbauten;
        let (teilung, last, entwaesserung) = match s.art {
            Art::Vordach => {
                let x = v.vordach(&s.id)?;
                data.push(("Support", identifier(&x.tragart.titel())));
                data.push(("Covering", identifier(x.eindeckung.titel())));
                (x.verglasung.as_ref(), x.eigenlast.as_ref(), x.entwaesserung)
            }
            Art::Wintergarten => {
                let x = v.wintergarten(&s.id)?;
                if let Some(b) = x.beheizt {
                    data.push(("RoomHeated", format!("IFCBOOLEAN(.{}.)", if b { "T" } else { "F" })));
                }
                if let Some(p) = &x.produkt {
                    data.push(("Product", identifier(&p.text())));
                    data.push(("ProductSource", identifier(&p.beleg.text())));
                }
                (Some(&x.dach), x.eigenlast.as_ref(), x.entwaesserung)
            }
        };
        if let Some(t) = teilung {
            data.push(("Glazing", identifier(&t.text())));
        }
        if let Some(e) = entwaesserung {
            data.push(("Drainage", identifier(&e.text())));
        }
        if let Some(l) = last {
            data.push(("DeadLoadPerRoofArea", format!("IFCREAL({})", real(l.wert))));
            data.push(("DeadLoadSource", identifier(&l.beleg.text())));
        }
        self.properties(obj, &key, &s.id, &data);
        Some(obj)
    }
}
