//! BIM-39 · Glastrennwand als IfcWall mit Pfosten, Riegeln und Glasfeldern aus
//! demselben Raster wie Grundriss und Schnitt. Dazu die Angaben einer Tür mit
//! ihrer Quelle.
use super::*;
use crate::glaswand::Teilart;
use crate::tuer::Angabenart;

/// Name und Quelle der Angabe im IFC-Export.
fn namen(art: Angabenart) -> (&'static str, &'static str) {
    match art {
        Angabenart::Beschlag => (art.ifc(), "HardwareSource"),
        Angabenart::Schliessung => (art.ifc(), "LockingSource"),
        Angabenart::Feuerschutz => (art.ifc(), "FireRatingSource"),
        Angabenart::Rauchschutz => (art.ifc(), "SmokeControlSource"),
        Angabenart::Schallschutz => (art.ifc(), "AcousticRatingSource"),
        Angabenart::Antrieb => (art.ifc(), "OperatorSource"),
        Angabenart::Verglasung => (art.ifc(), "GlazingSource"),
    }
}

/// Bauart, Anschlag, Beschlag, Schutz und Raumbedarf einer Öffnung.
pub(super) fn tuerangaben(book: &Book, wand: &Item, o: &Item, data: &mut Vec<(&'static str, String)>) {
    let Some(a) = book.oeffnungen.zu(o.id) else { return };
    if let Some(v) = crate::oeffnung::vorlage(&a.vorlage) {
        data.push(("ConstructionKind", identifier(v.titel)));
    }
    data.push(("OperationText", identifier(&crate::tuer::anschlagtext(o, wand, a))));
    for (art, x) in &a.tuer.angaben {
        let (name, quelle) = namen(*art);
        data.push((name, identifier(&x.wert)));
        data.push((quelle, identifier(&x.quelle)));
    }
    if let Some(r) = &a.tuer.raumbedarf {
        data.extend([
            ("RequiredHeadroom", length(r.sturz)),
            ("RequiredSideRoom", length(r.seite)),
            ("RequiredDepthAllowance", length(r.tiefe)),
            ("RequiredSpaceSource", identifier(&r.quelle)),
        ]);
    }
}

impl File {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn glastrennwand(
        &mut self,
        level: Location,
        m: &Meta,
        plan: &Doc,
        wand: &Item,
        cuts: &[&Item],
        book: &Book,
        contained: &mut Vec<Id>,
    ) -> Option<Id> {
        let g = book.glaswaende.zu(wand.id)?;
        let raster = crate::glaswand::raster(plan, book, wand)?;
        let len = wand.a.dist(wand.b);
        let u = (wand.b - wand.a) * (1. / len);
        let tag = wand.id.to_string();
        let key = format!("item/{tag}");
        let at = self.place(level.place, wand.a.x, -wand.a.y, 0., Some(u));
        let solids: Vec<Id> = raster
            .teile
            .iter()
            .map(|t| {
                let (dicke, rgb) = if t.art == Teilart::Glas { (g.glas, GLASS) } else { (raster.tiefe, FRAME) };
                self.brick([t.x[0], -dicke / 2., t.z[0]], [t.x[1] - t.x[0], dicke, t.z[1] - t.z[0]], rgb)
            })
            .collect();
        let rep = self.body(&solids);
        let titel = tr(m, ["Glastrennwand", "Parete vetrata", "Glazed partition", "Cloison vitrée"]);
        let name = format!("{titel} {:02}", wand.id);
        let id = self.root("WALL", &key, &name, &format!("$,#{at},#{rep},'{tag}',.PARTITIONING."));
        contained.push(id);
        for o in cuts {
            let fill = self.opening(Location { obj: id, place: at }, m, book, wand, u, o, None);
            contained.push(fill);
        }
        let q = raster.mengen();
        let mut fields = vec![
            ("Length", length(raster.x[1] - raster.x[0])),
            ("Height", length(raster.hoehe)),
            ("Thickness", length(raster.tiefe)),
            ("GlassThickness", length(g.glas)),
            ("GlassPaneCount", format!("IFCINTEGER({})", q.felder)),
            ("GlassArea", area(q.glas)),
            ("MullionLength", length(q.pfosten)),
            ("TransomLength", length(q.riegel)),
            ("ProfileWidth", length(g.profil[0])),
        ];
        for (art, x) in &g.angaben {
            let (name, quelle) = namen(*art);
            fields.push((name, identifier(&x.wert)));
            fields.push((quelle, identifier(&x.quelle)));
        }
        self.properties(id, &key, &tag, &fields);
        Some(id)
    }
}
