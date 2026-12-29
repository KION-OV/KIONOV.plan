//! LAND-09 · Freianlagen am Grundstück: Beläge, Pflanzflächen, Mauern, Zäune,
//! Tore, Bäume, Leuchten und Ausstattung mit denselben Körpern wie in 3D.
use super::*;
use crate::gelaende::erdarbeit::hanghaus::formen::garten::koerper::{teile, Klasse, Teil};

fn wort(t: &str) -> String {
    format!("IFCTEXT({})", text(t))
}
/// Klasse und die Attribute nach der Kennung (Tag).
fn klasse(q: &Teil) -> (&'static str, String) {
    let mass = |n: &str| {
        let wert = q.laengen.iter().find(|l| l.0 == n);
        wert.map_or("$".into(), |l| real(l.1))
    };
    match q.klasse {
        Klasse::Belag => ("COVERING", ",.FLOORING.".into()),
        Klasse::Pflanzflaeche | Klasse::Baum => ("GEOGRAPHICELEMENT", ",.USERDEFINED.".into()),
        Klasse::Mauer => ("WALL", ",.SOLIDWALL.".into()),
        Klasse::Zaun => ("RAILING", ",.USERDEFINED.".into()),
        Klasse::Tor => (
            "DOOR",
            format!(
                ",{},{},.GATE.,.NOTDEFINED.,$",
                mass("Height"),
                mass("Width")
            ),
        ),
        Klasse::Leuchte => ("LIGHTFIXTURE", ",.NOTDEFINED.".into()),
        Klasse::Ausstattung => ("FURNISHINGELEMENT", String::new()),
    }
}
impl File {
    pub(super) fn garten(&mut self, book: &Book) {
        let Some(grund) = self.grund else {
            return;
        };
        // BIM-40: Der Garten liegt im Nullpunkt seines Hauses. Beim Bezugshaus
        // und ohne Gruppe ist das der Nullpunkt des Projekts.
        let (ort, z, dir) = match book.hausgruppe.aktiv() {
            Some(h) => {
                let dir = (h.drehung != 0.).then(|| h.drehen(Pt::new(1., 0.)));
                (h.lage, h.hoehe, dir)
            }
            None => (Pt::default(), 0., None),
        };
        let mut drin = vec![];
        for q in teile(book) {
            // Ein Baum ohne Höhe und Krone hat Angaben, aber keinen Körper.
            let shape = if q.faces.is_empty() {
                "$".to_owned()
            } else {
                let rgb = q.rgb.iter().fold(0, |n, c| (n << 8) | u32::from(*c));
                format!("#{}", self.triangulated(&q.faces, rgb))
            };
            let at = self.place(grund.place, ort.x, 0. - ort.y, z, dir);
            let key = format!("garden/{}", q.kennung);
            let (kind, ende) = klasse(&q);
            let tail = format!(
                "{},#{at},{shape},{}{ende}",
                label(q.art),
                label(&q.kennung)
            );
            let obj = self.root(kind, &key, &q.name, &tail);
            let mut werte = vec![("Status".to_owned(), wort(q.zustand))];
            if !q.stoff.is_empty() {
                werte.push(("Material".into(), wort(&q.stoff)));
            }
            werte.extend(q.laengen.iter().map(|l| (l.0.to_owned(), length(l.1))));
            werte.extend(q.flaeche.map(|x| ("NetArea".to_owned(), area(x))));
            werte.extend(q.volumen.map(|x| ("NetVolume".to_owned(), volume(x))));
            for (i, (id, stoff, dicke)) in q.schichten.iter().enumerate() {
                let i = i + 1;
                werte.push((format!("Layer{i}"), wort(stoff)));
                werte.push((format!("Layer{i}ID"), identifier(id)));
                werte.push((format!("Layer{i}Thickness"), length(*dicke)));
            }
            // Jeder Name steht im Satz nur einmal.
            let mut texte: Vec<(&str, Vec<&str>)> = vec![];
            for (n, t) in &q.texte {
                match texte.iter_mut().find(|q| q.0 == *n) {
                    Some(q) => q.1.push(t),
                    None => texte.push((n, vec![t])),
                }
            }
            let texte = texte.iter();
            werte.extend(texte.map(|(n, v)| (n.to_string(), wort(&v.join("; ")))));
            let werte = werte.iter().map(|(n, w)| (n.as_str(), w.clone()));
            self.properties(obj, &key, &q.kennung, &werte.collect::<Vec<_>>());
            drin.push(obj);
        }
        if !drin.is_empty() {
            self.root(
                "RELCONTAINEDINSPATIALSTRUCTURE",
                "garden",
                "",
                &format!("({}),#{}", refs(&drin), grund.obj),
            );
        }
    }
}
