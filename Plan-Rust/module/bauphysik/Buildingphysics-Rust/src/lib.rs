pub mod catalog;
pub mod expertise;
#[cfg(feature = "desktop")]
mod entry;
#[path = "../../Bibliothek/bibliothek.rs"]
pub mod library;
#[cfg(feature = "desktop")]
mod linux_window;
pub mod parts;
pub mod product;
#[cfg(feature = "desktop")]
mod windows_window;
#[cfg(feature = "desktop")]
pub use entry::launch;
pub mod engine;
pub mod klimahaus;
pub mod model;
pub mod pdf;
pub mod report;
pub mod rules;
pub mod store;
pub mod study;
#[cfg(feature = "desktop")]
pub mod ui;
pub mod weather;

pub mod link;
pub mod junctions;
mod plan;
pub use plan::Revision;

#[cfg(feature = "desktop")]
pub(crate) use egui as library_egui;
