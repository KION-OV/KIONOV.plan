//! STR-08: Streifen- und Einzelfundamente, Bodenplatte und Pfähle.
use super::{Auftrag, Vorschlag};
use crate::system::{Körper, R};

pub(crate) fn suchen(_: &Auftrag, _: &Körper) -> R<Option<Vorschlag>> {
    Ok(None)
}
