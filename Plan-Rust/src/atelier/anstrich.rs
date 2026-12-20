use super::*;
use bildkern::{fassade::Region, licht::Plaster};
#[derive(Default)]
pub(super) struct Choice {
    pub field: Option<u32>,
    pub band: Option<bildkern::fassade::Band>,
    pub pick: bool,
    pub reverse: bool,
    pub crop: bool,
    pub begin: Option<[f32; 2]>,
    pub hide: bool,
    pub stencil: super::dialog::flaeche::Stencil,
    pub info: Option<Region>,
    pub anchor: Option<bildkern::V>,
}
impl Session {
    fn field_lock(&self) -> bool {
        self.order.is_some()
            || self.voice
            || self.remote.open()
            || self.offer.is_some()
            || self.stale
    }
    pub(super) fn select_at(&mut self, shot: &Shot, x: f32, y: f32) -> R<()> {
        if self.field_lock()
            || self.recipe != shot.recipe
            || self.final_mode
            || self.compare != Compare::After
        {
            return Err("Aktuelle Bildvorschau abwarten.".into());
        }
        let scene = self.ready()?;
        let k = scene.tree.pick_field(shot, x, y)?;
        let hit = scene
            .tree
            .front(shot, x, y)
            .ok_or("Die Fläche liegt außerhalb des Bilds.")?;
        let (origin, dir) = shot.frame.ray(x, y);
        let t = hit
            .intersection(origin, dir, 2e6)
            .ok_or("Kein Wandtreffer.")?;
        self.select_field(Some(k))?;
        self.finish.anchor = Some(origin + dir * t);
        Ok(())
    }
    pub(super) fn select_field(&mut self, field: Option<u32>) -> R<()> {
        if self.field_lock() {
            return Err("Zuerst den Bildauftrag abschließen.".into());
        }
        let info = field.map(|id| self.ready()?.tree.region(id)).transpose()?;
        let band = field.and_then(|k| self.recipe.paint.surfaces.band(k));
        self.finish = Choice {
            field,
            info,
            band,
            ..Default::default()
        };
        if field.is_some() {
            self.fixed = true;
        }
        self.error.clear();
        self.info.clear();
        Ok(())
    }
    pub(super) fn set_band(&mut self, band: Option<bildkern::fassade::Band>) -> R<()> {
        self.set_band_inner(band, false)
    }
    pub(super) fn set_band_inner(
        &mut self,
        band: Option<bildkern::fassade::Band>,
        drag: bool,
    ) -> R<()> {
        if self.field_lock() {
            return Err("Zuerst den Bildauftrag abschließen.".into());
        }
        let field = self
            .finish
            .field
            .ok_or("Zuerst eine sichtbare Wandfläche wählen.")?;
        if let Some(b) = band {
            self.ready()?.tree.check_band(field, b)?
        }
        self.finish.band = band;
        if let Some(p) = self.recipe.paint.surfaces.get(field) {
            let before = self.recipe;
            self.recipe
                .paint
                .surfaces
                .assign_clipped(field, Some(p), band)?;
            self.edit(before, drag)
        }
        self.finish.hide = false;
        self.info.clear();
        self.error.clear();
        Ok(())
    }
    pub(super) fn refinish(&mut self, v: Option<Plaster>) -> R<()> {
        let id = self
            .finish
            .field
            .ok_or("Zuerst eine sichtbare Wandfläche wählen.")?;
        if self.stale
            || self.order.is_some()
            || self.remote.open()
            || self.voice
            || self.offer.as_ref().is_some_and(|o| o.field != Some(id))
        {
            return Err("Aktuelle Auswahl und Auftrag prüfen.".into());
        }
        let prev = self.recipe;
        self.recipe
            .paint
            .surfaces
            .assign_clipped(id, v, self.finish.band)?;
        self.edit(prev, false);
        Ok(())
    }
    pub(super) fn area_name(&self) -> String {
        match self.finish.info {
            Some(q) => {
                let [w, h] = self.finish.band.unwrap_or(q.all).size();
                let what = if self.finish.band.is_some() {
                    "Teilfläche"
                } else {
                    "Fläche"
                };
                format!("{what} {}  ·  {:.2} × {:.2} m", q.field, w, h).replace('.', ",")
            }
            None => "Gesamte Fassade".into(),
        }
    }
}
