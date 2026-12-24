//! STR-07: Walzprofile, Kaltprofile, Aluminium, Verbund und Stahlanschlüsse.
use super::{Auftrag, Vorschlag};
use crate::system::{Körper, R};

pub(crate) fn suchen(_: &Auftrag, _: &Körper) -> R<Option<Vorschlag>> {
    Ok(None)
}
