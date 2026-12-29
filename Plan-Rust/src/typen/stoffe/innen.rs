//! Beim symmetrischen Innenwandaufbau ist der Putz auf beiden Seiten gleich.
//! Leere Angaben werden nicht anhand von Stärke oder Typname ergänzt.
use super::*;
use crate::detail::material::System;
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Interior {
    core: Option<Key>,
    plaster: Option<Key>,
}
impl Interior {
    pub(in crate::typen) fn example() -> Self {
        let e = Library::examples().remove(0);
        Self {
            core: Some(Key::at(&e, 2)),
            plaster: Some(Key::at(&e, 3)),
        }
    }
    #[cfg(test)]
    pub(in crate::typen) fn beispiel(kern: System) -> Self {
        let passt = |e: &Entry| e.materials[2].role == kern.code();
        let e = Library::examples().into_iter().find(passt).expect("Aufbau mit diesem Kern");
        Self {
            core: Some(Key::at(&e, 2)),
            plaster: Some(Key::at(&e, 3)),
        }
    }
    /// Der Putz gilt für jeden Kern, die Zuordnung des Kerns nur für ihren Baustoff.
    pub(crate) fn ohne_kern(self) -> Option<Self> {
        self.plaster.is_some().then_some(Self { core: None, ..self })
    }
    /// `kern` ist der Baustoffschlüssel der Tragschicht.
    pub(crate) fn validate(&self, kern: &str) -> R<()> {
        if self.core.is_none() && self.plaster.is_none() {
            return Err("Innenwand ohne Materialzuordnung.".into());
        }
        for (slot, role) in [(&self.core, kern), (&self.plaster, "INTERIOR_PLASTER")] {
            let Some(k) = slot else { continue };
            if k.value.role != role
                || k.id.trim().is_empty()
                || k.id.len() > 500
                || k.id.chars().any(char::is_control)
            {
                return Err("Material und Schicht der Innenwand passen nicht zusammen.".into());
            }
            let card = Card::new(&k.value)?;
            if k.id.starts_with("KM-") && k.id != card.key().id {
                return Err("Prüfsumme des Innenwandbaustoffs stimmt nicht.".into());
            }
        }
        Ok(())
    }
    pub(super) fn key(&self, layer: usize) -> Option<&Key> {
        match layer {
            2 => self.core.as_ref(),
            0 | 3 => self.plaster.as_ref(),
            _ => None,
        }
    }
    pub(super) fn replace(&mut self, layer: usize, old: &Key, new: &Card) -> R<()> {
        let slot = match layer {
            2 => &mut self.core,
            3 => &mut self.plaster,
            _ => return Err("Ungültige Innenwandschicht.".into()),
        };
        if slot.as_ref() != Some(old) || old.value.role != new.value.role || old.value == new.value
        {
            return Err("Innenwandbaustoff verändert, unpassend oder identisch.".into());
        }
        *slot = Some(new.key());
        let kern = self.core.as_ref().map_or("MASONRY", |k| k.value.role.as_str());
        self.validate(kern)
    }
}
impl Spec {
    /// Synthetische Bibliothekszuordnung nur für das eingerichtete Hanghaus.
    pub(crate) fn kitchen_partition() -> Self {
        let mut s = Spec::default();
        s.inside = 10.;
        s.core = 100.;
        s.set_partition(true);
        s.interior = Some(Box::new(Interior::example()));
        s
    }

    pub(crate) fn layer_material(&self, index: usize) -> Option<&Material> {
        if self.partition() {
            return self.interior.as_ref()?.key(index).map(|k| &k.value);
        }
        self.library_entry()?.materials.get(index)
    }
    pub(crate) fn interior_label(&self) -> String {
        let name = |i| self.layer_material(i).map_or("offen", |m| m.name.as_str());
        format!("Kern · {}   Putz · {}", name(2), name(3))
    }
}
pub(crate) fn interior_ui(ui: &mut Ui, store: &mut Option<Box<Interior>>, kern: System) {
    ui.collapsing("Baustoffe der Innenwand", |ui| {
        let entries = ui
            .data(|d| d.get_temp::<Vec<Entry>>(Id::new("kionov.library")))
            .unwrap_or_else(Library::examples);
        let cards = ui
            .data(|d| d.get_temp::<std::sync::Arc<Vec<Card>>>(View::shelf()))
            .unwrap_or_default();
        let mut model = store.as_deref().cloned().unwrap_or_default();
        for (title, index, role, slot) in [
            ("Kern", 2, kern.code(), &mut model.core),
            (
                "Putz · beide Seiten",
                3,
                "INTERIOR_PLASTER",
                &mut model.plaster,
            ),
        ] {
            ui.label(txt(title).size(12.).color(SUB));
            let mut list = Vec::new();
            for key in entries
                .iter()
                .map(|e| Key::at(e, index))
                .chain(cards.iter().map(|c| c.key()))
            {
                if key.value.role == role && !list.contains(&key) {
                    list.push(key)
                }
            }
            ComboBox::from_id_salt(("innen-material", index))
                .width((ui.available_width() - 8.).max(90.))
                .selected_text(
                    slot.as_ref()
                        .map_or("Nicht zugeordnet", |k| k.value.name.as_str()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(slot, None, "Nicht zugeordnet");
                    for k in list {
                        let m = &k.value;
                        let name = m.name.clone();
                        let source =
                            format!("{} · λ {} W/(m·K) · {} kg/m³", m.source, m.lambda, m.rho);
                        ui.selectable_value(slot, Some(k), name)
                            .on_hover_text(source);
                    }
                });
            if let Some(k) = slot.as_ref() {
                ui.add(Label::new(txt(&k.value.source).size(12.).color(SUB)).truncate())
                    .on_hover_text(&k.value.source);
            }
        }
        *store = (model.core.is_some() || model.plaster.is_some()).then(|| Box::new(model));
    });
}
