//! BIM-32 · Balkone als IfcSlab mit Abdichtung und Belag als IfcCovering und
//! Geländer als IfcRailing. Lagerung, Lasten und Entwässerung stehen als
//! Eigenschaften an der Platte. Was offen ist, fehlt in der Datei.
use super::*;
use crate::balkon::{bauteil, strecken, Balkon, Koerper, Lage, Teil};
use crate::stuetze::Hoehen;

impl File {
    fn balkonkoerper(&mut self, teile: &[&Koerper], dz: f64) -> Id {
        let mut faces = Vec::new();
        for k in teile {
            k.dreiecke(dz, |points| faces.push(crate::baukoerper::Face { points, color: [0; 3] }));
        }
        let rgb = teile.first().map_or(0, |k| k.teil.farbe());
        self.triangulated(&faces, rgb)
    }

    /// Balkone, die von Geschoss `i` aus betreten werden.
    pub(super) fn balkone(&mut self, level: Location, doc: &Doc, book: &Book, i: usize, contained: &mut Vec<Id>) {
        let dz = -Hoehen::aus(book).z(i);
        for b in book.balkone.auf(i) {
            self.balkon(level, doc, book, b, dz, contained);
        }
    }

    fn balkon(&mut self, level: Location, doc: &Doc, book: &Book, b: &Balkon, dz: f64, contained: &mut Vec<Id>) {
        let (a, tag) = (&b.angabe, b.kennung().text());
        let koerper = bauteil(doc, book, b);
        let nur = |t: Teil| koerper.iter().filter(|k| k.teil == t).collect::<Vec<_>>();
        let menge = |k: &[&Koerper]| volume(k.iter().map(|k| k.volumen()).sum());
        let flaeche = platte::flaeche(&a.umriss);

        // Der Beton in der Fassade gehört zur Platte.
        let mut beton = nur(Teil::Platte);
        beton.extend(nur(Teil::Anschluss));
        let shape = self.balkonkoerper(&beton, dz);
        let at = self.place(level.place, 0., 0., 0., None);
        let key = format!("balcony/{}", b.id);
        let titel = format!("{} {}", a.art.titel(), b.titel());
        let platte = self.root(
            "SLAB",
            &key,
            &titel,
            &format!("{},#{at},#{shape},{},.USERDEFINED.", label(a.art.titel()), label(&tag)),
        );
        let klartext = |t: &str| format!("IFCTEXT({})", text(t));
        let mut werte = vec![
            ("Thickness", length(a.dicke)),
            ("GrossArea", area(flaeche)),
            ("NetVolume", menge(&beton)),
        ];
        if let Some(g) = a.gefaelle {
            werte.push(("Slope", measure("RATIO", g.prozent / 100.)));
        }
        let anschluss = a.anschlusslaenge(&strecken(doc, book, a));
        if anschluss > 0. {
            werte.push(("WallConnectionLength", length(anschluss)));
        }
        if let Some(l) = a.lagerung {
            werte.push(("Support", klartext(l.titel())));
        }
        if let Some(e) = &a.entwaesserung {
            let ziel = if e.ziel.is_empty() { String::new() } else { format!(", {}", e.ziel) };
            werte.push(("Drainage", klartext(&format!("{}{ziel}", e.weg.titel()))));
        }
        if let Some(l) = &a.lasten {
            // IFC rechnet in Pascal und Newton je Meter.
            for (name, last, einheit) in [
                ("LiveLoad", l.nutzlast, "PLANARFORCE"),
                ("FinishLoad", l.ausbaulast, "PLANARFORCE"),
                ("RailingLoad", l.holmlast, "LINEARFORCE"),
            ] {
                if let Some(v) = last {
                    werte.push((name, measure(einheit, v * 1000.)));
                }
            }
            werte.push(("LoadSource", klartext(&format!("{} · {}", l.quelle, l.stand))));
        }
        self.properties(platte, &key, &tag, &werte);
        contained.push(platte);

        for (lage, teil, art, name) in [
            (&a.abdichtung, Teil::Abdichtung, "MEMBRANE", "Abdichtung"),
            (&a.belag, Teil::Belag, "FLOORING", "Belag"),
        ] {
            let (Some(Lage::Schicht { stoff, dicke: Some(d) }), schicht) = (lage, nur(teil)) else { continue };
            let shape = self.balkonkoerper(&schicht, dz);
            let at = self.place(level.place, 0., 0., 0., None);
            let key = format!("balcony-{}/{}", art.to_lowercase(), b.id);
            let obj = self.root(
                "COVERING",
                &key,
                &format!("{name} {tag}"),
                &format!("$,#{at},#{shape},{},.{art}.", label(&tag)),
            );
            self.properties(obj, &key, &tag, &[
                ("Material", klartext(stoff)),
                ("Thickness", length(*d)),
                ("GrossArea", area(flaeche)),
                ("NetVolume", menge(&schicht)),
            ]);
            contained.push(obj);
        }

        let trennung = nur(Teil::Trennung);
        if let Some(t) = a.trennung.filter(|_| !trennung.is_empty()) {
            let shape = self.balkonkoerper(&trennung, dz);
            let at = self.place(level.place, 0., 0., 0., None);
            let key = format!("balcony-break/{}", b.id);
            let obj = self.root(
                "COVERING",
                &key,
                &format!("Thermische Trennung {tag}"),
                &format!("$,#{at},#{shape},{},.INSULATION.", label(&tag)),
            );
            self.properties(obj, &key, &tag, &[("Thickness", length(t)), ("NetVolume", menge(&trennung))]);
            contained.push(obj);
        }

        let gelaender = nur(Teil::Gelaender);
        if let Some(hoch) = a.gelaender.as_ref().and_then(|g| g.hoehe()).filter(|_| !gelaender.is_empty()) {
            let shape = self.balkonkoerper(&gelaender, dz);
            let at = self.place(level.place, 0., 0., 0., None);
            let key = format!("balcony-rail/{}", b.id);
            let obj = self.root(
                "RAILING",
                &key,
                &format!("Geländer {tag}"),
                &format!("$,#{at},#{shape},{},.GUARDRAIL.", label(&tag)),
            );
            let laenge = a.gelaenderlaenge(&strecken(doc, book, a));
            self.properties(obj, &key, &tag, &[("Height", length(hoch)), ("Length", length(laenge))]);
            contained.push(obj);
        }
    }
}
