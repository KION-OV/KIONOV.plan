//! IFC-13 · Fenster „Ausgeben“ am Referenzhotel: ein Planformat, eine
//! Arbeitsmappe, ein Modellformat und die Grenze bei DWG.
use super::technikbild;
use crate::{
    app::Plan,
    fachformate::{umfang::Zahlen, Format},
    referenzgebaeude::bauen,
    referenzhotel,
};

pub(super) const NAMEN: [&str; 5] =
    ["Ausgeben-PDF", "Ausgeben-DXF", "Ausgeben-XLSX", "Ausgeben-glTF", "Ausgeben-DWG-gesperrt"];
const FORMATE: [Format; 5] = [Format::Pdf, Format::Dxf, Format::Xlsx, Format::Gltf, Format::Dwg];

pub(super) fn screen(p: &mut Plan, ix: usize) {
    if ix == 0 {
        technikbild::schliessen(p);
        p.entry.open = false;
        p.section.open = false;
        p.sheets.open = false;
        let g = &referenzhotel::GEBAEUDE;
        let mut q = bauen(g).expect(g.name);
        p.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), g.name);
        p.perspective = false;
        p.fit = true;
        p.ausgeben_oeffnen();
    }
    let zahlen = Zahlen::aus(&p.doc, &p.book);
    p.fachformate.zeigen(FORMATE[ix], p.modellrevision(), zahlen);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Context;

    #[test]
    fn jedes_bild_der_ausgabe_laesst_sich_herstellen() {
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.entry.open = false;
        p.konto.ohne_ki();
        for ix in 0..NAMEN.len() {
            screen(&mut p, ix);
            for _ in 0..3 {
                let _ = c.run(Default::default(), |c| p.ui(c));
            }
            assert!(p.fachformate.fenster, "{}", NAMEN[ix]);
        }
    }
}
