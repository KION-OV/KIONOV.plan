//! Lineare Überlagerung gelöster Basisfälle zu Kombinationen.
//! Die Basisfälle löst weiterhin der gemeinsame Kern in `solver`. Hier werden
//! nur vorzeichenbehaftete Komponenten addiert. Beträge, Hauptwerte und
//! Umhüllende bilden die Auswertungen danach am fertigen Fall.
use super::{kreuz, Fall, Lauf, Netz, Punkt};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
type R<T> = Result<T, String>;
/// Bis hierhin wird jeder Fall einzeln gelöst, linear und nichtlinear.
pub(crate) const DIREKT: usize = 512;
/// Obergrenze bei linearer Rechnung mit Überlagerung. Unabhängig davon
/// begrenzt `system::MAX_ANTWORTEN` das Produkt aus Netz und Fällen.
pub(crate) const UEBERLAGERT: usize = 4096;

fn addieren<const N: usize>(ziel: &mut [f64; N], w: f64, x: &[f64; N]) {
    for (a, b) in ziel.iter_mut().zip(x) {
        *a += w * b;
    }
}
fn feld<const N: usize>(
    teile: &[(f64, &Fall)],
    lesen: impl Fn(&Fall) -> &Vec<[f64; N]>,
) -> Vec<[f64; N]> {
    let mut aus = vec![[0.; N]; teile.first().map_or(0, |t| lesen(t.1).len())];
    for &(w, f) in teile {
        for (a, x) in aus.iter_mut().zip(lesen(f)) {
            addieren(a, w, x);
        }
    }
    aus
}
impl Fall {
    /// Summe Faktor × Fall für alle linearen Ergebnisgrößen. Der Restfehler
    /// ist die Schranke aus den Beträgen der Faktoren.
    pub(super) fn summe(teile: &[(f64, &Fall)]) -> R<Fall> {
        let Some(&(_, erster)) = teile.first() else {
            return Err("Kombination ohne Basisfall".into());
        };
        if teile.iter().any(|(_, f)| !f.schritte.is_empty()) {
            return Err("Nichtlineare Lastfälle dürfen nicht überlagert werden".into());
        }
        let mut schalen: Vec<_> = erster.schalen.iter().map(|v| vec![0.; v.len()]).collect();
        let mut armkraefte: Vec<_> = erster
            .armkraefte
            .iter()
            .map(|_| super::arm::Armkraft {
                am_ende: [0.; 6],
                am_bezug: [0.; 6],
            })
            .collect();
        let (mut last, mut reaktion, mut fehler) = ([0.; 6], [0.; 6], 0_f64);
        for &(w, f) in teile {
            for (a, x) in schalen.iter_mut().zip(&f.schalen) {
                for (v, y) in a.iter_mut().zip(x) {
                    *v += w * y;
                }
            }
            for (a, x) in armkraefte.iter_mut().zip(&f.armkraefte) {
                addieren(&mut a.am_ende, w, &x.am_ende);
                addieren(&mut a.am_bezug, w, &x.am_bezug);
            }
            addieren(&mut last, w, &f.last);
            addieren(&mut reaktion, w, &f.reaktion);
            fehler += w.abs() * f.fehler;
        }
        Ok(Fall {
            arbeit: None,
            netzvergleich: None,
            schubfeld: None,
            schritte: vec![],
            zusatzmoment: [0.; 3],
            u: feld(teile, |f| &f.u),
            drehung: feld(teile, |f| &f.drehung),
            armkraefte,
            last,
            reaktion,
            enden: feld(teile, |f| &f.enden),
            schalen,
            mitte: feld(teile, |f| &f.mitte),
            my: feld(teile, |f| &f.my),
            lager: feld(teile, |f| &f.lager),
            fehler,
        })
    }
    /// Kräfte- und Momentengleichgewicht des überlagerten Falls. Die Reaktion
    /// entsteht neu aus den überlagerten Kräften der einzelnen Lager.
    fn gleichgewicht(&mut self, m: &Netz) -> R<()> {
        let mut summe = [0.; 6];
        for (&i, a) in m.lager.iter().zip(&self.lager) {
            let moment = kreuz(m.punkte[i], [a[0], a[1], a[2]]);
            for j in 0..3 {
                summe[j] += a[j];
                summe[j + 3] += a[j + 3] + moment[j];
            }
        }
        for (a, b) in self.last.iter().zip(&summe) {
            self.fehler = self.fehler.max((a + b).abs());
        }
        self.reaktion = summe;
        let endlich = self.last.iter().chain(&summe).all(|x| x.is_finite());
        if !endlich || !self.fehler.is_finite() || self.fehler >= 1e-5 {
            return Err("Kräfte oder Momente sind nicht im Gleichgewicht.".into());
        }
        Ok(())
    }
}
impl Netz {
    /// Rechenverfahren in Worten für Ergebnisansicht und Bericht.
    pub(crate) fn verfahren(&self) -> String {
        let n = self.faelle.len();
        if self.iteration.is_some() {
            format!("{n} Fälle einzeln in Lastschritten gelöst, keine Überlagerung")
        } else if self.faktoren.is_empty() {
            format!("{n} Fälle einzeln direkt gelöst")
        } else {
            format!(
                "{} Basisfälle direkt gelöst, {} Kombinationen daraus linear überlagert",
                self.basisanzahl,
                self.faktoren.len()
            )
        }
    }
    /// Knotenlasten aller Fälle an den gewählten Knoten. Bei Überlagerung
    /// entstehen die Anteile der Kombinationen hier aus ihren Basisfällen.
    pub(crate) fn knotenlasten<'a>(
        &'a self,
        am: impl Fn(usize) -> bool + 'a,
    ) -> impl Iterator<Item = (usize, usize, f64, usize)> + 'a {
        let mut folge: Vec<Vec<(usize, f64)>> = vec![];
        if !self.faktoren.is_empty() {
            folge.resize(self.basisanzahl, vec![]);
        }
        for (n, z) in self.faktoren.iter().enumerate() {
            for &(k, w) in z {
                folge[k].push((self.basisanzahl + n, w));
            }
        }
        self.lasten
            .iter()
            .filter(move |l| am(l.0))
            .flat_map(move |&(i, j, x, k)| {
                let weitere = folge.get(k).cloned().unwrap_or_default();
                std::iter::once((i, j, x, k))
                    .chain(weitere.into_iter().map(move |(n, w)| (i, j, w * x, n)))
            })
    }
    /// Beiwerte, mit denen die gespeicherten Knotenlasten in einen Fall eingehen.
    pub(super) fn gewichte(&self, fall: usize) -> BTreeMap<usize, f64> {
        let mut w: BTreeMap<_, _> = fall
            .checked_sub(self.basisanzahl)
            .and_then(|n| self.faktoren.get(n))
            .into_iter()
            .flatten()
            .copied()
            .collect();
        w.insert(fall, 1.);
        w
    }
    /// Dasselbe Tragwerk nur mit den Lasten eines einzigen Falls.
    pub(super) fn einzelfall(&self, fall: usize) -> Option<Netz> {
        let name = self.faelle.get(fall)?.clone();
        let w = self.gewichte(fall);
        let mut q = self.clone();
        q.lasten = self
            .lasten
            .iter()
            .filter_map(|&(i, j, x, k)| w.get(&k).map(|f| (i, j, f * x, 0)))
            .collect();
        for v in q.linien.values_mut().chain(q.segmentlast.values_mut()) {
            *v = vec![v.get(fall).copied().unwrap_or_default()];
        }
        q.faelle = vec![name];
        q.basisanzahl = 1;
        q.faktoren.clear();
        q.design.clear();
        Some(q)
    }
    fn basisnetz(&self) -> Netz {
        let n = self.basisanzahl;
        let mut q = self.clone();
        for v in q.linien.values_mut().chain(q.segmentlast.values_mut()) {
            v.truncate(n);
        }
        q.faelle.truncate(n);
        q.faktoren.clear();
        q.design.clear();
        q
    }
    /// Überlagert wird nur, wenn das Netz linear ist und jede Last einer
    /// Kombination genau aus ihren Basisfällen stammt.
    fn ueberlagerbar(&self) -> R<()> {
        if self.iteration.is_some()
            || !self.verhalten.is_empty()
            || !self.kontakt.is_empty()
            || self.polster.iter().any(|q| q.einseitig)
        {
            return Err("Kontakt, Ausfall, abhebende Auflager und Theorie II. Ordnung lassen keine Überlagerung zu.".into());
        }
        let n = self.basisanzahl;
        if n == 0 || n + self.faktoren.len() != self.faelle.len() {
            return Err("Überlagerung · Fälle und Faktoren stimmen nicht überein.".into());
        }
        for (z, name) in self.faktoren.iter().zip(&self.faelle[n..]) {
            if z.is_empty() || z.iter().any(|&(k, w)| k >= n || !w.is_finite()) {
                return Err(format!("{name} · Basisfälle oder Faktoren prüfen."));
            }
        }
        if self.lasten.iter().any(|l| l.3 >= n) {
            return Err("Überlagerung · Knotenlast außerhalb der Basisfälle.".into());
        }
        for v in self.linien.values().chain(self.segmentlast.values()) {
            self.linienlast(v)?;
        }
        Ok(())
    }
    fn linienlast(&self, v: &[Punkt]) -> R<()> {
        if v.len() != self.faelle.len() {
            return Err("Überlagerung · Streckenlasten unvollständig.".into());
        }
        let (basis, rest) = v.split_at(self.basisanzahl);
        for ((ist, z), name) in rest
            .iter()
            .zip(&self.faktoren)
            .zip(&self.faelle[self.basisanzahl..])
        {
            for j in 0..3 {
                let (mut soll, mut mass) = (0_f64, 0_f64);
                for &(k, w) in z {
                    soll += w * basis[k][j];
                    mass += (w * basis[k][j]).abs();
                }
                let rest = (ist[j] - soll).abs();
                if !rest.is_finite() || rest > 1e-9 * (1. + mass) {
                    return Err(format!(
                        "{name} · Streckenlast folgt nicht aus den Basisfällen."
                    ));
                }
            }
        }
        Ok(())
    }
}
pub(super) fn loesen(m: &Netz, gelenk: bool, stop: &AtomicBool) -> R<Lauf> {
    m.ueberlagerbar()?;
    let mut lauf = super::mit_abbruch(&m.basisnetz(), gelenk, stop)?;
    lauf.faelle.reserve(m.faktoren.len());
    for (z, name) in m.faktoren.iter().zip(&m.faelle[m.basisanzahl..]) {
        if stop.load(Ordering::Relaxed) {
            return Err("Rechnung abgebrochen.".into());
        }
        let teile: Vec<_> = z.iter().map(|&(k, w)| (w, &lauf.faelle[k])).collect();
        let mut f = Fall::summe(&teile).map_err(|e| format!("{name} · {e}"))?;
        f.gleichgewicht(m).map_err(|e| format!("{name} · {e}"))?;
        lauf.faelle.push(f);
    }
    Ok(lauf)
}
