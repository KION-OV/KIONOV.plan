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
mod library_editor;
mod plan { pub use bp::Revision; }
#[path="klimahaus/plan.rs"]
mod plans;

/// The host owns the wall assignment. This only exports an explicit four-layer
/// draft to a new local library and never writes to the model.
pub fn save_wall(ui: &mut egui::Ui, case: &model::Case, lang: model::Lang) {
    if case.fabric.layers.len() == 4 && case.fabric.strip.is_none() && case.fabric.extra_strips.is_empty() {
        library_editor::editor(ui, case, lang);
    } else {
        ui.small(lang.t(
            "Wandbibliothek · vier Schichten ohne Parallelpfade erforderlich.",
            "Libreria pareti · occorrono quattro strati senza percorsi paralleli.",
        ));
    }
}

/// Use the same Glaser diagram in the standalone editor and in native hosts.
/// Stored results are external input. Reject mismatched node arrays before
/// handing them to the indexed plot.
pub fn pressure(
    ui: &mut egui::Ui,
    l: model::Lang,
    section: &klimahaus::static137::review::moisture::Section,
    month: &klimahaus::static137::review::moisture::Month,
    depth: &mut bool,
) -> bool {
    let n = section.nodes.len();
    if n < 2 || n > 513 || month.temperature.len() != n || month.pressure.len() != n
        || month.stores.len() != n || section.layers.is_empty()
        || section.nodes.iter().skip(1).any(|p| !(1..=section.layers.len()).contains(&p.layer))
        || section.nodes.last().is_none_or(|p| p.mm <= 0. || p.sd <= 0.)
    {
        return false;
    }
    glaser::pressure(ui, l, section, month, depth);
    true
}
