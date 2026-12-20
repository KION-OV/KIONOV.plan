//! Ortsunabhängig eingebettete Fensterfamilien. Bürodateien werden nur
//! auf ausdrückliche Anforderung gelesen oder als neuer Stand geschrieben.
use super::{floor, floors, mm, Definition, Edit, TypeBook};
use crate::{
    app::{find, Plan},
    detail::Book,
    kern::{Doc, Item, Kind},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
type R<T> = Result<T, String>;
mod auftrag;
mod bibliothek;
mod dialog;
mod entwurf;
mod probe;
mod profil;
#[cfg(test)]
mod tests;
pub(crate) use auftrag::recognizes;
pub(crate) use dialog::Editor;
use entwurf::{Draft, Mode, Receipt};
pub(crate) use probe::{run, screen};
use profil::{Config, Entry};
pub(crate) use profil::{Division, Release};
fn mm_fmt(n: f64) -> String {
    format!("{} mm", super::fmt((n * 100.).round() * 0.01))
}
fn metres(n: f64) -> String {
    format!("{} m", super::fmt(n * 0.001))
}
fn hash(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(b))
}
fn uid() -> String {
    hash(crate::ausgabe::uid().as_bytes())[..32].to_owned()
}
