//! STR-07: Balken, Sparren, Stützen, Brettsperrholz, Holztafeln und Anschlüsse.
use super::{Auftrag, Vorschlag};
use crate::system::{Körper, R};

pub(crate) fn suchen(_: &Auftrag, _: &Körper) -> R<Option<Vorschlag>> {
    Ok(None)
}
