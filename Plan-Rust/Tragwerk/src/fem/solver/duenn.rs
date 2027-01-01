//! Anbindung der globalen FEM an die dünn besetzte Blockzerlegung.
//! Reihenfolge, Federn und sämtliche Elementmatrizen stammen aus dem
//! gleichen Aufbau wie beim Profillöser. Keine zweite Elementberechnung.
use super::{AtomicBool, Ergebnis, Netz, Teil};
pub(super) struct Faktor(pub(super) gleichungen::Faktor);
impl Faktor {
    pub(super) fn aufbau(
        m: &Netz,
        teile: &[Teil],
        frei: &[usize],
        stop: &AtomicBool,
        grenze_mib: usize,
    ) -> Ergebnis<(Vec<usize>, Self)> {
        let k = teile
            .iter()
            .map(|t| gleichungen::Teil { nr: &t.nr, k: &t.k })
            .collect::<Vec<_>>();
        let (ids, f) =
            gleichungen::Faktor::begrenzt(m.punkte.len(), &m.federn, &k, frei, stop, grenze_mib)?;
        Ok((ids, Self(f)))
    }
    pub(super) fn zerlegen(&mut self, stop: &AtomicBool) -> Ergebnis<()> {
        self.0.zerlegen(stop)
    }
    pub(super) fn einsetzen(&self, f: &mut [Vec<f64>], stop: &AtomicBool) -> Ergebnis<()> {
        self.0.einsetzen(f, stop)
    }
}
