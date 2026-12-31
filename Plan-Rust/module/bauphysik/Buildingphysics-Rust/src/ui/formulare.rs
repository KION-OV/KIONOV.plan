//! Native panels for a host application. The calculation crate stays headless.
//! These are the same controls compiled into the standalone desktop editor.
pub use bp::{engine,klimahaus,library,model,store,study};
pub(crate) use crate as ui;
mod building {use egui::*; include!("fach/outline.rs");}
mod style {
    use egui::*;
    use std::{collections::BTreeMap,sync::OnceLock};
    include!("fach/farben.rs");
    pub fn title(s:f32)->FontId { FontId::new(s,FontFamily::Proportional) }
    include!("fach/elemente.rs");
}
mod pages {
    use super::{style::*,model::Lang};
    use egui::*;
    include!("fach/zahlen.rs");
    include!("fach/kennwert.rs");
    include!("fach/tabelle.rs");
}
mod glaser {
    use super::{pages::split_layer,style::*,model::Lang};
    use crate::klimahaus::static137::review::moisture::{Month,Section,saturation};
    use egui::{Align2,RichText,Sense,Stroke,Ui,pos2,vec2};
    pub(super) fn label(l:Lang)->&'static str { l.t("Dampfdruck","Pressione di vapore") }
    include!("fach/glaser.rs");
}
#[path="klimahaus/static_view/form.rs"]
mod view;
pub use view::Forms;
