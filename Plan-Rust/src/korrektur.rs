//! Vorschau einer einzelnen Öffnungskorrektur ohne Wechsel der aktiven Ebene.
use crate::{
    anschluss,
    app::find,
    detail::{Basis, Book},
    kern::{self, Doc, Item, Kind, Op},
    prueflauf::Issue,
};

fn mm(m: f64) -> String {
    format!("{:.6}", m * 1000.)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}

// Der Rahmen muss auch in die verkleinerte Rohöffnung passen. Gespeicherte
// Anschlussdetails werden gegen die neue Geometrie gelesen, nicht neu angelegt.
pub(crate) fn details(plan: &Doc, book: &Book, opening: &Item) -> Result<(), String> {
    let wall = Basis::read(plan, opening.host).ok_or("Bezugswand fehlt.")?;
    if book.walls.contains_key(&wall.id) {
        let s = book.spec(&wall);
        s.validate(&wall)?;
        if (s.total() - wall.thickness).abs() > 0.01 {
            return Err(format!(
                "Der Schichtaufbau passt nicht zur Dicke von {}.",
                wall.code()
            ));
        }
    }
    for window in wall.members.iter().filter(|v| {
        v.kind == Kind::Window && (v.id == opening.id || book.windows.contains_key(&v.id))
    }) {
        let basis = Basis::read(plan, window.id).ok_or("Fenster fehlt.")?;
        book.spec(&basis)
            .validate(&basis)
            .map_err(|why| format!("{} · {why}", basis.code()))?;
    }
    Ok(())
}

pub fn prepare(d: &Doc, b: &Book, i: &Issue, goal_mm: u32) -> Result<(Doc, Book, String), String> {
    if !(1..=5000).contains(&goal_mm) {
        return Err("Für die Korrektur ein Ziel von 1 bis 5000 mm wählen.".into());
    }
    let plan = if let Some(h) = &b.house {
        h.check(d)?;
        if i.ix >= h.levels.len() {
            return Err("Das Geschoss des Hinweises fehlt.".into());
        }
        h.doc(d, i.ix)
    } else {
        if i.ix != 0 {
            return Err("Das Geschoss des Hinweises fehlt.".into());
        }
        kern::validate(d)?;
        d
    };
    let old = find(plan, i.id).ok_or("Die Öffnung fehlt auf der angegebenen Ebene.")?;
    let width = old.a.dist(old.b);
    let actual = match old.kind {
        Kind::Door => width,
        Kind::Window => old.sill,
        _ => return Err("Nur Türen und Fenster lassen sich hier korrigieren.".into()),
    };
    let goal = f64::from(goal_mm) / 1000.;
    if goal - actual <= 1e-9 {
        return Err("Das aktuelle Maß erreicht das Ziel bereits.".into());
    }
    let mut item = old.clone();
    let change = if old.kind == Kind::Door {
        let half = (goal - width) / 2.;
        let shift = (old.b - old.a) * (half / width);
        item.a = old.a - shift;
        item.b = old.b + shift;
        format!(
            "T-{:02} · Rohöffnung {} → {goal_mm} mm, je Laibung {} mm nach außen",
            old.id,
            mm(width),
            mm(half)
        )
    } else {
        let head = old.sill + old.height;
        if goal >= head {
            return Err(format!(
                "Die Brüstung muss unter dem Sturz bei {} mm bleiben.",
                mm(head)
            ));
        }
        item.sill = goal;
        item.height = head - goal;
        format!(
            "F-{:02} · Brüstung {} → {goal_mm} mm, Höhe {} → {} mm, Sturz unverändert bei {} mm",
            old.id,
            mm(old.sill),
            mm(old.height),
            mm(item.height),
            mm(head)
        )
    };

    let mut revised = anschluss::apply(plan, &[Op::Set { item }], true)?;
    let opening = revised
        .items
        .iter_mut()
        .find(|v| v.id == i.id)
        .ok_or("Öffnung fehlt.")?;
    // Der Kern ordnet Endpunkte in Wandrichtung. Bei einer reinen Höhenänderung
    // bleiben die ursprünglichen Planpunkte exakt, bei Türen die Anschlagseite.
    if old.kind == Kind::Window {
        (opening.a, opening.b) = (old.a, old.b);
    } else {
        if opening.a.dist(old.a) > opening.b.dist(old.a) {
            std::mem::swap(&mut opening.a, &mut opening.b);
        }
        // Die Intervallprüfung im Kern erfasst nur Öffnungen derselben Wand.
        // Der endliche Längsschnitt erkennt zusätzlich quer anstoßende Wände.
        if let Some(p) = crate::schnitt::berechne(plan, opening.a, opening.b)
            .parts
            .iter()
            .find(|p| p.wall != old.host)
        {
            return Err(format!("Die breitere Tür trifft auf Wand W-{:02}.", p.wall));
        }
    }
    let area = width * old.height - opening.a.dist(opening.b) * opening.height;
    let volume = area * opening.thick;
    let quantity = format!("{area:+.4} m² · {volume:+.4} m³").replace('.', ",");
    let proof = format!(
        "{} · {change}. W-{:02} netto {quantity}",
        b.level_name(i.ix),
        old.host
    );

    let mut book = b.clone();
    let next = if i.ix == book.index() {
        revised
    } else {
        let h = book.house.as_mut().ok_or("Geschoss fehlt.")?;
        h.levels[i.ix].plan = revised.into();
        d.clone()
    };
    if let Some(h) = &book.house {
        h.check(&next)?;
    } else {
        kern::validate(&next)?;
    }
    book.sync(&next);
    let checked = book.plan(&next, i.id);
    details(checked, &book, old)?;
    Ok((next, book, proof))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{beispiel, gebaeude::House, kern::Pt, prueflauf};

    fn issue(d: &Doc, b: &Book, id: u32) -> Issue {
        let mut m = b.meta.clone();
        m.door_mm = 950;
        m.sill_mm = 800;
        prueflauf::issues(d, b, &m)
            .into_iter()
            .find(|i| i.id == id)
            .unwrap()
    }

    #[test]
    fn door_moves_each_jamb_and_preserves_every_other_item() {
        let d = beispiel::haus();
        let b = Book::default();
        let i = issue(&d, &b, 15);
        let (after, book, proof) = prepare(&d, &b, &i, 950).unwrap();
        let door = find(&after, 15).unwrap();
        assert!(door.a.dist(Pt::new(7.575, 3.25)) < 1e-9);
        assert!(door.b.dist(Pt::new(6.625, 3.25)) < 1e-9);
        assert!(proof.contains("900 → 950 mm") && proof.contains("25 mm"));
        assert!(proof.contains("-0,1050 m²") && proof.contains("-0,0126 m³"));
        assert_eq!(b, book);
        assert_eq!(d, beispiel::haus());
        assert!(d
            .items
            .iter()
            .filter(|v| v.id != 15)
            .all(|v| find(&after, v.id) == Some(v)));
        assert!(prepare(&after, &book, &i, 950).is_err());
    }

    #[test]
    fn window_on_another_floor_keeps_head_and_frame_without_switching() {
        let d = beispiel::haus();
        let mut h = House::new(&d).unwrap();
        h.add(&d, true).unwrap();
        let id = h.levels[1]
            .plan
            .items
            .iter()
            .find(|v| v.kind == Kind::Window && v.sill == 0.15)
            .unwrap()
            .id;
        let mut b = Book {
            house: Some(h),
            ..Default::default()
        };
        let basis = Basis::read(b.plan(&d, id), id).unwrap();
        let mut spec = b.spec(&basis);
        spec.gap = 25.;
        b.store(&basis, &spec);
        let i = issue(&d, &b, id);
        let (after, book, proof) = prepare(&d, &b, &i, 800).unwrap();
        assert_eq!(d, after);
        assert_eq!(book.index(), 0);
        assert_eq!(book.level(id), 1);
        let new = Basis::read(book.plan(&after, id), id).unwrap();
        assert_eq!((new.sill, new.height), (800., 1600.));
        assert_eq!(new.height + new.sill, basis.height + basis.sill);
        assert_eq!(book.spec(&new), spec);
        assert_eq!(b.windows, book.windows);
        assert!(proof.contains("1. OG") && proof.contains("+2,0800 m²"));
        // 170 mm Resthöhe reichen für die Standardfuge, nicht für den gespeicherten Rahmen.
        assert!(prepare(&d, &b, &i, 2230).unwrap_err().contains("Rahmen"));
        assert!(prepare(&d, &b, &i, 2400).unwrap_err().contains("Sturz"));
        assert_eq!(Basis::read(b.plan(&d, id), id).unwrap(), basis);
    }

    #[test]
    fn rejects_wrong_level_invalid_targets_and_intersections() {
        let d = beispiel::haus();
        let b = Book::default();
        let mut i = issue(&d, &b, 16);
        for goal in [0, 899, 900, 5001] {
            assert!(prepare(&d, &b, &i, goal).is_err());
        }
        assert!(prepare(&d, &b, &i, 2000).unwrap_err().contains("W-11"));
        assert!(prepare(&d, &b, &i, 3100)
            .unwrap_err()
            .contains("überlappen"));
        i.ix = 1;
        assert!(prepare(&d, &b, &i, 950).is_err());
        i.ix = 0;
        i.id = 1;
        assert!(prepare(&d, &b, &i, 950).is_err());
        i.id = 15;
        assert!(prepare(&d, &b, &i, 2000).unwrap_err().contains("hinaus"));
    }
}
