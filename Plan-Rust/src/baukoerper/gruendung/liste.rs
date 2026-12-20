use super::*;
use crate::{
    ausgabe::Meta,
    mengen::{self, Table},
};
impl Set {
    pub fn schedule(&self, b: &Book, m: &Meta) -> R<Vec<u8>> {
        let col = [
            m.t("Kennung", "ID", "ID", "Identifiant"),
            m.t("Bauteil", "Elemento", "Element", "Élément"),
            m.t("Art", "Tipo", "Type", "Type"),
            m.t("Bezug", "Riferimento", "Reference", "Référence"),
            m.t("Achse Wand", "Asse parete", "Wall axis", "Axe du mur"),
            m.t("Teil", "Tratto", "Segment", "Tronçon"),
            m.t("Von m", "Da m", "From m", "Début m"),
            m.t("Bis m", "A m", "To m", "Fin m"),
            m.t("Breite m", "Larghezza m", "Width m", "Largeur m"),
            m.t("Höhe m", "Altezza m", "Height m", "Hauteur m"),
            m.t("OK m", "Estradosso m", "Top m", "Arase sup. m"),
            m.t("UK m", "Intradosso m", "Bottom m", "Arase inf. m"),
            m.t("Fläche m²", "Area m²", "Area m²", "Surface m²"),
            m.t("Volumen m³", "Volume m³", "Volume m³", "Volume m³"),
            "A X (m)",
            "A Y (m)",
            "B X (m)",
            "B Y (m)",
        ];
        let f = |v: f64| {
            let t = format!("{:.6}", if v.abs() < 0.0000005 { 0. } else { v });
            if m.lang == 2 {
                t
            } else {
                t.replace('.', ",")
            }
        };
        let mut table=Table{title:m.t("Gründung","Fondazioni","Foundations","Fondations").to_owned(),
            info:m.t(
                "Projektkoordinaten und absolute Projekthöhen. Die zugeordneten Platten stehen bereits in der Bauteilliste. Entwurf ohne Bemessung.",
                "Coordinate e quote assolute di progetto. Le platee sono già nel computo degli elementi. Progetto senza dimensionamento strutturale.",
                "Project coordinates and absolute project elevations. Slabs included in the element quantities. No structural design checks.",
                "Coordonnées et altitudes absolues du projet. Radiers compris dans le métré. Sans dimensionnement structurel.").to_owned(),
            columns:col.map(str::to_owned).into(),rows:vec![]};
        for id in &self.bases {
            let at = id.resolve(b)?;
            let typ = m.t("Bodenplatte", "Platea", "Base slab", "Radier");
            table.rows.push(vec![
                id.token().into(),
                at.title.clone(),
                typ.into(),
                b.level_name(at.level).into(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                f(at.thick),
                f(at.z + at.thick),
                f(at.z),
                f(at.area),
                f(at.concrete()),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ]);
        }
        for item in &self.items {
            let at = item.base.resolve(b)?;
            let z = at.z - item.drop;
            let name = match item.form {
                Form::Strip => m.t(
                    "Streifenfundament",
                    "Fondazione continua",
                    "Strip footing",
                    "Semelle filante",
                ),
                Form::Pad => m.t("Einzelfundament", "Plinto", "Pad footing", "Semelle isolée"),
            };
            for (ix, p) in item.parts().into_iter().enumerate() {
                let area = (p.end - p.start) * item.width;
                let a = item.a + item.tangent() * p.start;
                let end = item.a + item.tangent() * p.end;
                table.rows.push(vec![
                    item.id.clone(),
                    item.label.clone(),
                    name.into(),
                    at.title.clone(),
                    item.tie
                        .as_ref()
                        .map_or_else(String::new, |v| format!("#{}", v.number)),
                    (ix + 1).to_string(),
                    f(p.start),
                    f(p.end),
                    f(item.width),
                    f(p.depth),
                    f(z),
                    f(z - p.depth),
                    f(area),
                    f(area * p.depth),
                    f(a.x),
                    f(a.y),
                    f(end.x),
                    f(end.y),
                ]);
            }
        }
        Ok(mengen::csv(&table, m).into_bytes())
    }
}
