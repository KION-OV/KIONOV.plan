//! Öffnungsmaße wirken nur auf die betreffende Skizzenöffnung. Wird eine
//! Innenwand entfernt, bleiben alle noch zugeordneten Angaben am selben Objekt.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::entwurf) struct Profil {
    pub bruestung: f64,
    pub hoehe: f64,
    pub band_wechseln: bool,
    pub richtung_wechseln: bool,
}
impl Profil {
    pub fn standard(fenster: bool) -> Self {
        let (hoehe, bruestung) =
            kern::oeffnungsmasse(if fenster { Kind::Window } else { Kind::Door });
        Self {
            bruestung,
            hoehe,
            band_wechseln: false,
            richtung_wechseln: false,
        }
    }
    pub(in crate::entwurf) fn pruefen(self, fenster: bool) -> R<()> {
        if !(0.3..=100.).contains(&self.hoehe)
            || !(0.0..=100.).contains(&self.bruestung)
            || !fenster && self.bruestung != 0.
            || fenster && (self.band_wechseln || self.richtung_wechseln)
        {
            return Err("Öffnungsart, Höhe, Brüstung und Anschlag prüfen.".into());
        }
        Ok(())
    }
    pub(super) fn anschlag(self, o: &mut Item) {
        if o.kind == Kind::Door {
            if self.band_wechseln {
                o.reverse_hinge();
            }
            if self.richtung_wechseln {
                o.back_swing ^= true;
            }
        }
    }
    pub(super) fn vertraeglich(self, o: &Item, wand: &Item) -> bool {
        if (self.hoehe - o.height).abs() > 1e-6 || (self.bruestung - o.sill).abs() > 1e-6 {
            return false;
        }
        if o.kind != Kind::Door {
            return true;
        }
        let u = o.b - o.a;
        let v = wand.b - wand.a;
        let band = (u.x * v.x + u.y * v.y) < 0.;
        band == self.band_wechseln && (o.back_swing ^ band) == self.richtung_wechseln
    }
}
impl Sketch {
    pub(in crate::entwurf) fn oeffnung_entfernen(&mut self, stelle: usize) {
        self.lines.cuts.remove(stelle);
        self.profile.remove(&stelle);
        let danach = self.profile.split_off(&(stelle + 1));
        self.profile
            .extend(danach.into_iter().map(|(i, m)| (i - 1, m)));
    }
    pub(in crate::entwurf) fn oeffnungen_behalten(&mut self, wahl: impl Fn(usize) -> bool) {
        for i in (0..self.lines.cuts.len()).rev() {
            if !wahl(self.lines.cuts[i].0) {
                self.oeffnung_entfernen(i);
            }
        }
    }
}
