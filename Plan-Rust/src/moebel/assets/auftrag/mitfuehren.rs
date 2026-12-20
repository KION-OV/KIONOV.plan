//! Wandversatz und Schrankaufteilung getrennt zurücknehmen. Nur lückenlos
//! belegte Änderungen an der Teilung oder am Stellplatz miteinander verbinden.
//! Bereits laufende Agentenaufträge behalten ihren ursprünglichen Prüfstand.
use super::*;

fn translated(old: &Piece, new: &Piece) -> bool {
    if !old.automatic || !old.library_item() || old.centre == new.centre {
        return false;
    }
    let mut moved = old.clone();
    moved.centre = new.centre;
    moved == *new
}

fn interior(old: &Piece, new: &Piece) -> bool {
    if !old.automatic || !old.has_bays() || !new.has_bays() {
        return false;
    }
    let mut edited = old.clone();
    edited
        .asset
        .as_mut()
        .unwrap()
        .bays
        .clone_from(&new.asset.as_ref().unwrap().bays);
    edited == *new
}

// Ein bestätigter Innenausbau bleibt bei gezielter Wandrücknahme erhalten.
// Reihenfolge vom letzten zum ersten Wandversatz. Bei einem Bruch niemals
// weiter in die Vergangenheit raten. Die Raumprüfung erfolgt in Reflow::restore.
pub(crate) fn update_shifts<'a>(
    old: &Piece,
    new: &Piece,
    shifts: impl Iterator<Item = &'a mut Reflow>,
) {
    if !interior(old, new) {
        return;
    }
    let mut cursor = old.clone();
    for shift in shifts {
        let Some((from, to)) = shift.moves.iter_mut().find(|(_, b)| b.id == old.id) else {
            continue;
        };
        if *to != cursor || !translated(from, to) {
            break;
        }
        cursor = from.clone();
        let bays = &new.asset.as_ref().unwrap().bays;
        from.asset.as_mut().unwrap().bays.clone_from(bays);
        to.asset.as_mut().unwrap().bays.clone_from(bays);
    }
}

impl Plan {
    pub(crate) fn follow_cabinet_positions(&mut self, change: &Reflow, reverse: bool) {
        for (from, to) in &change.moves {
            let (old, new) = if reverse { (to, from) } else { (from, to) };
            if !translated(old, new) || !self.book.volumes.furniture.contains(new) {
                continue;
            }
            let mem = &self.furnishing.cabinet;
            if !mem.focus.as_ref().is_some_and(|t| t.piece == *old)
                && !mem.undo.iter().any(|(_, f, _)| f == old)
            {
                continue;
            }
            let Some(room) = sprache::room(self, new) else {
                continue;
            };
            let mem = &mut self.furnishing.cabinet;
            if let Some(t) = mem
                .focus
                .as_mut()
                .filter(|t| t.piece == *old && t.room == room)
            {
                if let Some(editor) = mem.editor.as_mut() {
                    editor.follow(t, new);
                }
                t.piece = new.clone();
            }
            // Nur den zusammenhängenden Teil der Rücknahmekette versetzen.
            // Eine Maßänderung oder ein fremder Eingriff bleibt eine Grenze.
            let mut cursor = old.clone();
            for (prev, current, _) in mem.undo.iter_mut().rev() {
                if current.id != old.id {
                    continue;
                }
                if *current != cursor || prev.room != room || !interior(&prev.piece, current) {
                    break;
                }
                cursor = prev.piece.clone();
                prev.piece.centre = new.centre;
                current.centre = new.centre;
            }
        }
    }
}
