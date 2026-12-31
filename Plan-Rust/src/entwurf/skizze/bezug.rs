//! Zwei Laibungen einer gewählten Öffnung als bekannte oder ausdrücklich
//! angenommene Referenz. Der Maßstab bleibt ein Bildbezug. Nachträgliche
//! Änderungen am Bauteil vergrößern nicht das ganze Haus.
use super::super::{linien::dist, R, XY};
use super::Sketch;

impl Sketch {
    // Eine mittlere Türbreite vorschlagen, Ausreißer nicht als Regelfall
    // vorwählen. Die Benutzerin oder der Benutzer bestimmt die Referenz.
    pub(in crate::entwurf) fn referenztuer(&self) -> Option<usize> {
        let mut v = self
            .lines
            .cuts
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.3 && c.2 >= 5.)
            .collect::<Vec<_>>();
        v.sort_by(|a, b| a.1 .2.total_cmp(&b.1 .2));
        v.get(v.len() / 2).map(|p| p.0)
    }
    pub(in crate::entwurf) fn oeffnungsbezug(&mut self, stelle: usize, annahme: bool) -> R<()> {
        if self.locked {
            return Err("Zuerst die Fixierung der Außenkontur lösen.".into());
        }
        let &(nr, t, w, fenster) = self.lines.cuts.get(stelle).ok_or("Öffnung wählen.")?;
        if annahme && fenster {
            return Err("Für ein Fenster die bekannte Breite eingeben.".into());
        }
        let [a, b] = self
            .lines
            .edges()
            .nth(nr)
            .ok_or("Öffnung einer Wand zuordnen.")?;
        let lang = dist(a, b);
        let halb = w * 0.5 / lang;
        if !lang.is_finite()
            || lang < 5.
            || !w.is_finite()
            || w < 5.
            || !t.is_finite()
            || t - halb < -1e-8
            || t + halb > 1. + 1e-8
        {
            return Err("Für das Bezugsmaß beide Laibungen auf der Wand markieren.".into());
        }
        let p = |v: f64| -> XY { [a[0] + v * (b[0] - a[0]), a[1] + v * (b[1] - a[1])] };
        self.reference = vec![p(t - halb), p(t + halb)];
        // Ein vorhandenes Maß gehört zur vorherigen Bezugsstrecke.
        self.length = if annahme { 0.90 } else { 0. };
        self.assumed = annahme;
        self.wahl = None;
        Ok(())
    }
}
