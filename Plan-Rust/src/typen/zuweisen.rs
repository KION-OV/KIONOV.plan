//! BIM-20 · Wandtyp mit Schichtaufbau anlegen und Wänden zuordnen. Nutzt
//! denselben Entwurf und dieselbe Prüfung wie der Typdialog. Ein Aufruf ist
//! ein Schritt im Verlauf.
use super::*;
use crate::detail::Spec;

impl Plan {
    /// Ordnet den Wänden den Wandtyp `name` zu. Fehlt er im Projekt, entsteht
    /// er mit dem Aufbau `spec`. Ein vorhandener Typ behält seinen Aufbau.
    /// Weicht `spec` davon ab, meldet das Programm es (BIM-47).
    pub(crate) fn wandtyp_zuweisen(&mut self, name: &str, spec: &Spec, waende: &[u32]) -> Result<(), String> {
        let erste = *waende.first().ok_or("Keine Wand für den Wandtyp gewählt.")?;
        let vorhanden = self
            .book
            .types
            .definitions
            .iter()
            .find(|(_, d)| d.kind == Kind::Wall && d.name == name)
            .map(|(id, _)| *id);
        let anders = vorhanden.and_then(|id| abweichung(&self.book.types.definitions[&id], spec));
        let mut e = Edit::start(&self.doc, &self.book, Kind::Wall, vorhanden, Some(erste));
        if vorhanden.is_none() {
            e.def.name = name.into();
            e.bind_assembly(spec);
            e.rows.iter_mut().for_each(|r| r.selected = false);
        }
        let hoehe = e.def.mm[1];
        let mut offen: BTreeSet<u32> = waende.iter().copied().collect();
        for r in &mut e.rows {
            if !offen.remove(&r.item.id) {
                continue;
            }
            r.selected = true;
            // Die Dicke folgt dem Typ, eine andere Wandhöhe bleibt lokal.
            r.local = if (r.own[1] - hoehe).abs() > EPS { 2 } else { 0 };
        }
        if let Some(id) = offen.first() {
            return Err(format!("Wand {id} fehlt im Projekt."));
        }
        let v = e.trial(&self.doc, &self.book)?;
        self.try_commit_all(v.doc, v.book, false)?;
        if let Some(anders) = anders {
            self.note(format!("Den Wandtyp „{name}“ gibt es schon mit anderem Aufbau: {anders}. Die Wände haben den vorhandenen Aufbau erhalten. Für den anderen Aufbau einen neuen Namen vergeben."), true);
        }
        Ok(())
    }
}

/// BIM-47: Worin sich der vorhandene Typ von `spec` unterscheidet, zuerst der
/// vorhandene Wert. `None` bei gleichem Aufbau.
fn abweichung(def: &Definition, spec: &Spec) -> Option<String> {
    let mm = |x: f32| format!("{x:.1}").replace('.', ",");
    let Some(da) = def.assembly.as_ref().map(aufbau::Assembly::spec) else {
        return Some(format!("ohne Schichten, {} mm", mm(def.mm[0] as f32)));
    };
    if aufbau::Assembly::from_spec(&da) == aufbau::Assembly::from_spec(spec) {
        return None;
    }
    let mut out = vec![];
    if da.material() != spec.material() {
        out.push(format!("{} statt {}", da.material().name(), spec.material().name()));
    }
    for (was, a, b) in [
        ("Außenschicht", da.outside, spec.outside),
        ("Dämmung", da.insulation, spec.insulation),
        ("Kern", da.core, spec.core),
        ("Innenschicht", da.inside, spec.inside),
    ] {
        if (a - b).abs() > 1e-3 {
            out.push(format!("{was} {} statt {} mm", mm(a), mm(b)));
        }
    }
    if out.is_empty() {
        out.push("andere Baustoffe oder Fensterlage".into());
    }
    Some(out.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        detail::{decode, encode},
        kern::Pt,
        referenzgebaeude::innenwand,
    };

    /// Raum 8 × 6 m mit zwei gleichen Innenwänden 5 und 6, je 12 cm.
    fn plan() -> Box<Plan> {
        let wand = |(id, a, b, thick): (u32, [f64; 2], [f64; 2], f64)| Item {
            id,
            kind: Kind::Wall,
            a: Pt::new(a[0], a[1]),
            b: Pt::new(b[0], b[1]),
            thick,
            height: 2.6,
            ..Default::default()
        };
        let items = [
            (1, [0., 0.], [8., 0.], 0.3),
            (2, [8., 0.], [8., 6.], 0.3),
            (3, [8., 6.], [0., 6.], 0.3),
            (4, [0., 6.], [0., 0.], 0.3),
            (5, [3., 0.], [3., 6.], 0.12),
            (6, [5., 0.], [5., 6.], 0.12),
        ];
        let mut p = Box::new(Plan::new(&Context::default()));
        p.load_project(Doc { items: items.map(wand).into() }, Book::default(), "BIM-47");
        p
    }
    fn dicke(d: &Doc, id: u32) -> f64 {
        d.items.iter().find(|i| i.id == id).unwrap().thick
    }
    fn warnung(p: &Plan) -> Option<&str> {
        p.notice.as_ref().filter(|n| n.1).map(|n| n.0.as_str())
    }

    /// Sollwerte in Test/BIM-47/Handrechnung.md, Abschnitt 5.
    #[test]
    fn gleicher_name_mit_anderem_aufbau_wird_gemeldet() {
        let mut p = plan();
        p.wandtyp_zuweisen("Innenwand 20", &innenwand(12.5, 175.), &[5]).unwrap();
        assert!((dicke(&p.doc, 5) - 0.2).abs() < 1e-9);
        assert_eq!(warnung(&p), None);

        let vorher = (p.doc.clone(), p.back.len());
        p.wandtyp_zuweisen("Innenwand 20", &innenwand(12.5, 115.), &[6]).unwrap();
        assert_eq!(
            warnung(&p),
            Some("Den Wandtyp „Innenwand 20“ gibt es schon mit anderem Aufbau: Kern 175,0 statt 115,0 mm. Die Wände haben den vorhandenen Aufbau erhalten. Für den anderen Aufbau einen neuen Namen vergeben.")
        );
        // Der vorhandene Typ gilt unverändert, die Wand ist 20 statt 14 cm dick.
        assert!((dicke(&p.doc, 6) - 0.2).abs() < 1e-9);
        assert_eq!(p.book.types.wandtypen().len(), 1);
        assert_eq!(p.book.walls[&6].core, 175.);

        let (d, b) = decode(encode(&p.doc, &p.book).as_bytes()).unwrap();
        assert!(d == p.doc && b.types == p.book.types);
        assert_eq!(p.back.len(), vorher.1 + 1);
        p.history(false);
        assert_eq!(p.doc, vorher.0);

        // Derselbe Aufbau unter demselben Namen ist kein Befund.
        p.notice = None;
        p.wandtyp_zuweisen("Innenwand 20", &innenwand(12.5, 175.), &[6]).unwrap();
        assert_eq!(warnung(&p), None);
    }
}
