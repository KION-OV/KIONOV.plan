//! UX-05 · Wandtypen für das Beispiel „Haus am Hof“. Ohne sie zeigt jede
//! Beispielwand „Ohne Typ“, und die Typliste ist leer. Je Wanddicke entsteht
//! ein Typ: dicke Wände als Außenwand mit Schichtaufbau, dünne als
//! Innenwand. Die Wände werden über dieselbe Zuordnung wie beim Zeichnen
//! gebunden. Gespeicherte Projekte bleiben unverändert, denn das geschieht
//! nur beim Öffnen des Beispiels.
use super::*;

/// Ab dieser Dicke in Metern gilt eine Wand als Außenwand.
const AUSSEN: f64 = 0.25;

impl TypeBook {
    fn grundtyp(&mut self, name: String, mm: [f64; 3], assembly: Option<Assembly>) -> u32 {
        let id = self
            .last
            .or_else(|| self.definitions.keys().next_back().copied())
            .unwrap_or_default()
            + 1;
        self.definitions.insert(
            id,
            Definition {
                kind: Kind::Wall,
                name,
                mm,
                assembly,
                family: None,
                office: None,
            },
        );
        self.last = Some(id);
        id
    }
}

fn aufbau(dicke_mm: f64) -> Option<Assembly> {
    Some(Assembly::from_spec(&crate::detail::Spec::for_wall(dicke_mm as f32)))
        .filter(|a| dicke_mm / 1000. >= AUSSEN && (a.mm() - dicke_mm).abs() < EPS)
}
fn name(dicke_mm: f64) -> String {
    let art = if dicke_mm / 1000. >= AUSSEN { "Außenwand" } else { "Innenwand" };
    format!("{art} {}", fmt(dicke_mm / 10.))
}

/// Ein neues, leeres Blatt erhält eine Außen- und eine Innenwand, damit die
/// Typliste beim ersten Wandzug nicht leer ist.
pub(crate) fn leer_anlegen(book: &mut Book) -> Result<(), String> {
    if !book.types.eintraege(Kind::Wall).is_empty() {
        return Ok(());
    }
    for dicke in [360., 120.] {
        let t = book.types.grundtyp(name(dicke), [dicke, 2800., 0.], aufbau(dicke));
        book.types.definitions[&t].validate()?;
    }
    Ok(())
}

/// Legt je Wanddicke einen Typ an und bindet alle Wände aller Geschosse.
/// Wände, die schon einem Typ folgen, bleiben unverändert.
pub(crate) fn beispiel_binden(doc: &Doc, book: &mut Book) -> Result<(), String> {
    let mut waende: Vec<Item> = Vec::new();
    for ix in 0..floors(book.house.as_ref()) {
        waende.extend(
            floor(doc, book.house.as_ref(), ix)
                .items
                .iter()
                .filter(|i| i.kind == Kind::Wall && book.types.quelle(i.id).is_none())
                .cloned(),
        );
    }
    let mut typen: Vec<(i64, u32)> = Vec::new();
    for w in &waende {
        let dicke = (w.thick * 1000.).round() as i64;
        let typ = match typen.iter().find(|(d, _)| *d == dicke) {
            Some((_, t)) => *t,
            None => {
                let d = dicke as f64;
                let t = book.types.grundtyp(name(d), [d, (w.height * 1000.).round(), 0.], aufbau(d));
                book.types.definitions[&t].validate()?;
                typen.push((dicke, t));
                t
            }
        };
        zeichnen::binden(book, w, typ)?;
    }
    Ok(())
}

impl Plan {
    /// Grundtypen für ein neues, leeres Blatt. Gilt als gespeicherter Stand.
    pub(crate) fn leer_typen(&mut self) {
        let mut book = self.book.clone();
        match leer_anlegen(&mut book) {
            Ok(()) => {
                self.book = book;
                *self.saved_book = self.book.clone();
            }
            Err(e) => self.note(e, true),
        }
    }
    /// Bindet die Wände des gerade geöffneten Beispiels an Grundtypen und
    /// übernimmt das als gespeicherten Stand, damit nichts als geändert gilt.
    pub(crate) fn beispiel_typen(&mut self) {
        let mut book = self.book.clone();
        match beispiel_binden(&self.doc, &mut book) {
            Ok(()) => {
                self.book = book;
                *self.saved_book = self.book.clone();
            }
            Err(e) => self.note(e, true),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::Plan;
    use crate::kern::Kind;

    #[test]
    fn beispielwaende_haben_einen_typ_und_gelten_nicht_als_geaendert() {
        let mut p = Plan::new(&Default::default());
        p.sample_workshop();
        let vorher = p.book.clone();
        p.beispiel_typen();
        assert!(!p.dirty());
        p.book.types.validate(&p.doc, p.book.house.as_ref()).unwrap();
        let h = p.book.house.as_ref().unwrap();
        for ix in 0..h.levels.len() {
            for w in h.doc(&p.doc, ix).items.iter().filter(|i| i.kind == Kind::Wall) {
                let t = p.book.types.quelle(w.id).unwrap_or_else(|| panic!("Wand {} ohne Typ", w.id));
                let e = p.book.types.eintrag(t).unwrap();
                assert!((e.gesamt() / 1000. - w.thick).abs() < 1e-9, "{} · {}", e.name, w.thick);
            }
        }
        let namen: Vec<_> = p.book.types.eintraege(Kind::Wall).into_iter().map(|e| e.name).collect();
        assert_eq!(namen, ["Außenwand 36", "Innenwand 12"]);
        // Zweiter Aufruf ändert nichts, alte Projekte bleiben ohne Typen.
        let einmal = p.book.clone();
        p.beispiel_typen();
        assert_eq!(p.book, einmal);
        assert!(vorher.types.eintraege(Kind::Wall).is_empty());
    }
}
