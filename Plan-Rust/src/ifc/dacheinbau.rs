//! BIM-24 · Dacheinbauten als Öffnung im Dach mit IfcWindow, IfcDoor,
//! IfcChimney oder IfcBuildingElementProxy.
use super::*;
use crate::baukoerper::{Body, Face};
use crate::dacheinbau::{auswerten, koerper, leer, oeffnungskoerper, Art, Farbe, Stand};

/// Dachkörper ohne die Öffnungen der Einbauten. Diese stehen in der Datei als
/// eigene IfcOpeningElement, sonst wären sie doppelt abgezogen.
pub(super) fn huelle(book: &Book, v: &Body) -> Body {
    let mut v = v.clone();
    if !leer(book) && !v.cuts.is_empty() {
        let zuege = crate::schornstein::durchfuehrungen(book); // BIM-37
        v.cuts.retain(|c| !book.dacheinbauten.liste.iter().chain(&zuege).any(|e| e.oeffnung_id() == c.id));
    }
    v
}

impl File {
    /// Öffnungen der Einbauten in der Dachplatte `host` des Gebäudes.
    pub(super) fn dachplattenloecher(&mut self, book: &Book, m: &Meta, host: Location, dicke: f64) {
        // So weit reicht der Öffnungskörper über beide Plattenseiten hinaus.
        const UEBER: f64 = 0.01;
        for l in crate::dacheinbau::platte::loecher(book) {
            let at = self.place(host.place, 0., 0., -UEBER, None);
            let profil = self.profile(&l.ring, &[]);
            let shape = self.prism(profil, dicke + 2. * UEBER, Farbe::Oeffnung.zahl());
            let key = format!("roofslab-cut/{}", l.id);
            let name = format!("{} {}", tr(m, ["Öffnung", "Apertura", "Opening", "Ouverture"]), l.name);
            let tag = format!("P-{}", l.id);
            let cut = self.root("OPENINGELEMENT", &key, &name, &format!("$,#{at},#{shape},{},.OPENING.", label(&tag)));
            self.root("RELVOIDSELEMENT", &key, "", &format!("#{},#{cut}", host.obj));
            self.properties(cut, &key, &tag, &[("Area", area(l.flaeche))]);
        }
    }
    /// Öffnungen und Einbauten zur Dachfläche `v`, deren IFC-Objekt `dach` ist.
    pub(super) fn dacheinbauten(
        &mut self,
        book: &Book,
        m: &Meta,
        v: &Body,
        dach: Id,
        level: Location,
        contained: &mut Vec<Id>,
    ) {
        if leer(book) {
            return;
        }
        for s in auswerten(book) {
            if s.gueltig() && v.cuts.iter().any(|c| c.id == s.einbau.oeffnung_id()) {
                self.dacheinbau(m, &s, v, dach, level, contained);
            }
        }
    }
    pub(super) fn dacheinbau(&mut self, m: &Meta, s: &Stand, v: &Body, dach: Id, level: Location, contained: &mut Vec<Id>) {
        let Some(loch) = oeffnungskoerper(s) else { return };
        let e = &s.einbau;
        let shape = self.triangulated(&loch.dreiecke(0.), Farbe::Oeffnung.zahl());
        let at = self.place(level.place, 0., 0., 0., None);
        let key = format!("roofcut/{}", e.id);
        let name = format!("{} {}", tr(m, ["Öffnung", "Apertura", "Opening", "Ouverture"]), e.name);
        let cut = self.root(
            "OPENINGELEMENT",
            &key,
            &name,
            &format!("$,#{at},#{shape},{},.OPENING.", label(&format!("O-{}", e.id))),
        );
        self.root("RELVOIDSELEMENT", &key, "", &format!("#{dach},#{cut}"));
        self.properties(cut, &key, &e.oeffnung_id(), &[("Host", identifier(&v.id)), ("Area", area(s.flaeche))]);
        // BIM-37: Der Zug steht als eigenes Bauteil in der Datei.
        if s.gefuehrt {
            return;
        }

        // Eine Darstellung je Farbe, zusammen ein Körper.
        let mut gruppen: BTreeMap<Farbe, Vec<Face>> = BTreeMap::new();
        for k in koerper(s) {
            gruppen.entry(k.farbe).or_default().extend(k.dreiecke(0.));
        }
        let flaechen: Vec<Id> = gruppen
            .iter()
            .map(|(f, d)| self.faceset(d, if *f == Farbe::Glas { GLASS } else { f.zahl() }))
            .collect();
        let rep = self.tessellation(&flaechen);
        let pos = self.place(level.place, 0., 0., 0., None);
        let (kind, tail) = match e.art {
            Art::Dachfenster => ("WINDOW", ".SKYLIGHT.,.NOTDEFINED.,$"),
            Art::Lichtband | Art::Glasdach => ("WINDOW", ".SKYLIGHT.,.NOTDEFINED.,$"), // BIM-38
            Art::Lichtkuppel => ("WINDOW", ".LIGHTDOME.,.NOTDEFINED.,$"),
            Art::Dachausstieg => ("DOOR", ".TRAPDOOR.,.NOTDEFINED.,$"),
            Art::Kamin => ("CHIMNEY", ".NOTDEFINED."),
            Art::Luefter => ("BUILDINGELEMENTPROXY", ".NOTDEFINED."),
        };
        let tag = label(&e.id);
        let masse = if e.art.lotrecht() {
            tag
        } else {
            format!("{tag},{},{}", real(e.laenge), real(e.breite))
        };
        let key = format!("roofitem/{}", e.id);
        let obj = self.root(kind, &key, &e.name, &format!("$,#{pos},#{rep},{masse},{tail}"));
        if !e.art.lotrecht() {
            self.root("RELFILLSELEMENT", &key, "", &format!("#{cut},#{obj}"));
        }
        let mut data = vec![
            ("Host", identifier(&v.id)),
            ("Kind", identifier(e.art.titel())),
            ("Width", length(e.breite)),
            ("Length", length(e.laenge)),
            ("UpstandHeight", length(e.hoehe)),
        ];
        if let Some(o) = e.oeffnung {
            data.push(("Operation", identifier(o.titel())));
        }
        if let (Some(v), Some(g)) = (&e.verglasung, s.glas()) {
            data.push(("Glazing", identifier(&v.text())));
            data.push(("GlassArea", area(g.glas)));
            data.push(("FrameArea", area(g.rahmen)));
        }
        if let Some(p) = &e.produkt {
            data.push(("Product", identifier(&p.text())));
            data.push(("ProductSource", identifier(&p.beleg.text())));
        }
        if let Some(a) = &e.abstand {
            data.push(("MinimumDistance", length(a.meter)));
            data.push(("MinimumDistanceSource", identifier(&a.beleg.text())));
        }
        self.properties(obj, &key, &e.id, &data);
        contained.push(obj);
    }
}
