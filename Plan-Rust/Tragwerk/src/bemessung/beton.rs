//! STR-07: Wände, Decken, Träger und Stützen aus Stahlbeton.
use super::{Auftrag, Vorschlag};
use crate::system::{Körper, R};

pub(crate) fn suchen(_: &Auftrag, _: &Körper) -> R<Option<Vorschlag>> {
    Ok(None)
}
