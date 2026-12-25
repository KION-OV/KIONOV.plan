//! STR-07: Mauerwerkswände und Pfeiler.
use super::{Auftrag, Vorschlag};
use crate::system::{Körper, R};

pub(crate) fn suchen(_: &Auftrag, _: &Körper) -> R<Option<Vorschlag>> {
    Ok(None)
}
