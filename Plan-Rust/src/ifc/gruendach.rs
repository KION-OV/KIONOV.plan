//! BIM-23 · Schichten, Kiesstreifen, Schubschwellen und Randprofil eines
//! Gründachs als IfcCovering mit eigenem Körper im Bezugsgeschoss des Dachs.
use super::*;

impl File {
    pub(super) fn gruendach(&mut self, level: Location, book: &Book, i: usize, contained: &mut Vec<Id>) {
        for (nr, t) in crate::gruendach::fachteile(book, i).into_iter().enumerate() {
            let [r, g, b] = t.farbe;
            let shape = self.triangulated(&t.netz, (r as u32) << 16 | (g as u32) << 8 | b as u32);
            let at = self.place(level.place, 0., 0., 0., None);
            let art = t.name.split(" · ").next().unwrap_or(&t.name);
            let tag = format!("GD-{i}-{:02}", nr + 1);
            let tail = format!("{},#{at},#{shape},{},.USERDEFINED.", label(art), label(&tag));
            let id = self.root("COVERING", &t.key, &t.name, &tail);
            let mut werte = vec![("Roof", identifier(&t.dach))];
            if t.schicht {
                let [dicke, flaeche, volumen] = t.mengen;
                werte.extend([("Thickness", length(dicke)), ("NetArea", area(flaeche)), ("NetVolume", volume(volumen))]);
            } else {
                werte.push(("Length", length(t.laenge)));
            }
            self.properties(id, &t.key, &tag, &werte);
            contained.push(id);
        }
    }
}
