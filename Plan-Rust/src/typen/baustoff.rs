//! Kennwerte als eigene Variante einer vorhandenen Katalogschicht.
//! Ohne eigene Quelle bleibt der zugehörige Entwurf unverändert.
use super::*;
use crate::library::{Entry, Material};

pub(super) struct Draft {
    base: Entry,
    layer: usize,
    value: Material,
}
impl Draft {
    fn new(base: &Entry, layer: usize) -> Self {
        let mut value = base.materials[layer].clone();
        value.source.clear();
        value.alpha = None;
        Self {
            base: base.clone(),
            layer,
            value,
        }
    }
    fn finish(&self, current: &Entry) -> Result<Entry, String> {
        if &self.base != current {
            return Err("Die Vorlage hat gewechselt. Baustoff neu wählen.".into());
        }
        let mut m = self.value.clone();
        m.name = m.name.trim().to_owned();
        m.source = m.source.trim().to_owned();
        if m.name.is_empty() || m.source.is_empty() {
            return Err("Name und eigene Quelle eintragen.".into());
        }
        if m.role != current.materials[self.layer].role {
            return Err("Abweichende Schichtrolle.".into());
        }
        m.alpha = None;
        let mut out = current.clone();
        let id = crate::ausgabe::uid();
        out.wall.name = format!("Aufbau mit {}", m.name);
        out.wall.source = format!("Projektvariante · {}", m.source);
        out.wall.id = format!("CAD-{id}");
        out.wall.revision = 1;
        out.wall.layers[self.layer] = format!("MAT-{id}");
        out.wall.r_db = None;
        out.wall.r_source = None;
        out.materials[self.layer] = m;
        out.check()?;
        Ok(out)
    }
}
pub(super) fn fields(ui: &mut Ui, m: &mut Material) {
    ui.add(
        TextEdit::singleline(&mut m.name)
            .hint_text("Name")
            .char_limit(90),
    );
    ui.add(
        TextEdit::singleline(&mut m.source)
            .hint_text("Quelle und Stand")
            .char_limit(100),
    );
    Grid::new("kennwerte").num_columns(2).show(ui, |ui| {
        for (name, value, speed) in [
            ("λ · W/(m·K)", &mut m.lambda, 0.001),
            ("ρ · kg/m³", &mut m.rho, 1.),
            ("c · J/(kg·K)", &mut m.cp, 1.),
            ("μ · ohne Einheit", &mut m.mu, 0.1),
        ] {
            ui.label(txt(name).size(12.));
            ui.add(
                DragValue::new(value)
                    .speed(speed)
                    .max_decimals(5)
                    .custom_parser(|s| {
                        s.trim()
                            .replace(',', ".")
                            .parse::<f64>()
                            .ok()
                            .filter(|v| v.is_finite())
                    }),
            );
            ui.end_row();
        }
    });
}
pub(super) fn show(
    ui: &mut Ui,
    draft: &mut Option<Box<Draft>>,
    a: &mut Assembly,
    error: &mut String,
) {
    let Some(e) = &mut a.catalogue else {
        *draft = None;
        return;
    };
    if draft.as_ref().is_some_and(|s| &s.base != e.as_ref()) {
        *draft = None
    }
    ui.collapsing("Baustoffe und Kennwerte",|ui|{
        if draft.is_none(){
            for(i,m) in e.materials.iter().enumerate(){
                if ui.selectable_label(false,format!("{} · {} mm",m.name,e.wall.mm[i])).on_hover_text(
                    format!("{}\nλ {} W/(m·K) · ρ {} kg/m³\nc {} J/(kg·K) · μ {}\nAls eigenen Baustoff bearbeiten",m.source,m.lambda,m.rho,m.cp,m.mu)
                ).clicked(){*draft=Some(Box::new(Draft::new(e,i)))}
            }
        }
        let Some(s)=draft.as_mut() else{return};
        if ui.button("Baustoff laden …").clicked(){
            if let Some(result)=super::stoffe::Card::pick(){
                match result.and_then(|card|card.replace(e,s.layer)){
                    Ok(changed)=>{**e=changed;error.clear();*draft=None;return;}
                    Err(msg)=>*error=msg
                }
            }
        }
        let m=&mut s.value;
        ui.label(bold("Eigener Baustoff",13.));
        fields(ui,m);
        ui.label(txt("Schallwerte für die geänderte Schicht und die Wand entfallen.").size(12.).color(SUB));
        let mut close=false;
        ui.horizontal_wrapped(|ui|{
            if ui.button("Baustoff übernehmen").clicked(){
                match s.finish(e){
                    Ok(changed)=>{**e=changed;error.clear();close=true;}
                    Err(msg)=>*error=msg
                }
            }
            if ui.button("Verwerfen").clicked(){error.clear();close=true}
        });
        if close{*draft=None}
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buero_baustoff_mit_quelle_ohne_fremde_schallwerte() {
        let mut e = crate::library::Library::examples().remove(0);
        e.materials[2].alpha = Some([0.3; 7]);
        e.wall.r_db = Some([40.; 7]);
        e.wall.r_source = Some("Probe".into());
        let mut s = Draft::new(&e, 2);
        s.value.name = "Testziegel".into();
        assert!(s.finish(&e).is_err());
        s.value.source = "Synthetische Messung".into();
        s.value.lambda = -1.;
        assert!(s.finish(&e).is_err());
        s.value.lambda = 0.242;
        let new = s.finish(&e).unwrap();
        assert_ne!(new.wall.id, e.wall.id);
        assert_ne!(new.wall.layers[2], e.wall.layers[2]);
        assert_eq!(new.materials[0], e.materials[0]);
        assert!(
            new.wall.r_db.is_none()
                && new.wall.r_source.is_none()
                && new.materials[2].alpha.is_none()
        );
        assert!(s.finish(&new).is_err());
        assert_eq!(e.wall.r_db, Some([40.; 7]));
    }
}
