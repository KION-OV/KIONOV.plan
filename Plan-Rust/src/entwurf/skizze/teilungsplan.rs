//! ENT-03 · Innenwände nur innerhalb der fixierten Skizze vorschlagen.
//! Sollflächen bleiben im Raumbuch stehen, auch wenn sie hier unerreichbar sind.
use super::*;
mod fenster;
mod kompakt;

/// Verbleibende Fläche gleichmäßig verteilen. Die tatsächliche Wandfläche
/// wird bei der nächsten Auswertung der Raumgrenzen berücksichtigt.
fn gewichten(soll: &[f64], gesamt: f64) -> Vec<f64> {
    let offen = soll.iter().filter(|&&a| a == 0.).count();
    let rest = if offen > 0 {
        ((gesamt - soll.iter().sum::<f64>()) / offen as f64).max(1.)
    } else {
        0.
    };
    let mut summe = 0.;
    let mut ziel = Vec::new();
    for &wert in soll {
        summe += if wert > 0. { wert } else { rest };
        ziel.push(summe);
    }
    ziel.pop();
    ziel.iter_mut().for_each(|q| *q /= summe);
    ziel
}

impl Sketch {
    pub(super) fn grundriss(&self, v: &Vorlage) -> R<(Doc, Vec<crate::raeume::Raum>)> {
        let (f, delta) = self.floor(v)?;
        let mut d = Doc::default();
        insert(&mut d, &f, delta, 0, self.height, self)?;
        let raeume = crate::raeume::erkennen(&d);
        if raeume.is_empty() || raeume.iter().any(|r| !r.innen || r.flaeche <= 0.) {
            return Err("Raumkanten sind nicht geschlossen. Wandanschlüsse prüfen.".into());
        }
        Ok((d, raeume))
    }
    /// Einen Einzelraum am selben Innenpunkt beschriften, den das
    /// Raumbuch verwendet. Ein einfacher Schwerpunkt läge beim L unter
    /// Umständen außerhalb des Raums.
    pub(in crate::entwurf) fn einzelraum_beschriften(
        &mut self,
        name: &str,
        ziel: Option<f64>,
    ) -> R<()> {
        if !self.room || !self.lines.inside.is_empty() || self.labels.len() > 1 {
            return Err("Für mehrere Räume die Beschriftung in der Zeichnung setzen.".into());
        }
        if name.trim().is_empty()
            || name.trim() != name
            || name.chars().count() > 48
            || name.chars().any(char::is_control)
            || ziel.is_some_and(|x| !(1.0..=2000.).contains(&x))
        {
            return Err("Raumname oder Sollfläche prüfen.".into());
        }
        if !self.lines.luecken.is_empty() {
            return Err("Zuerst die unklaren Öffnungen zuordnen.".into());
        }
        let v = self.placement()?;
        let (_, raeume) = self.grundriss(&v)?;
        let [raum] = raeume.as_slice() else {
            return Err("Nur den gewünschten Einzelraum auswählen.".into());
        };
        let ort = if let Some((punkt, _)) = self.labels.first() {
            *punkt
        } else {
            v.bildpunkt(raum.mitte)
        };
        self.labels = vec![(ort, name.to_owned())];
        self.soll = vec![ziel.unwrap_or(0.)];
        Ok(())
    }
    fn teilungsbasis(
        &self,
        wuensche: &[(String, Option<f64>)],
        tuer: Option<f64>,
        ersetzen: bool,
    ) -> R<(Self, Vorlage, Doc, f64)> {
        if self.room || self.innen || !self.locked {
            return Err("Zuerst die Außenkontur des Gebäudes fixieren.".into());
        }
        if !self.lines.luecken.is_empty() {
            return Err("Zuerst alle unklaren Öffnungen zuordnen.".into());
        }
        if !ersetzen && self.mit_innenausbau() {
            return Err(
                "Zuerst das Ersetzen der eingezeichneten Innenaufteilung bestätigen.".into(),
            );
        }
        if !(2..=8).contains(&wuensche.len())
            || wuensche.iter().any(|(name, a)| {
                name.trim().is_empty() || a.is_some_and(|x| !(1.0..=2000.).contains(&x))
            })
        {
            return Err("Zwei bis acht Räume nennen. Flächen bei Bedarf in m² angeben.".into());
        }
        if tuer.is_some_and(|b| !(0.30..=8.).contains(&b)) {
            return Err("Breite der Innentüren prüfen.".into());
        }
        let v = self.placement()?;
        let n = self.lines.ring.len();
        let mut basis = self.clone();
        basis.lines.inside.clear();
        basis.oeffnungen_behalten(|wand| wand < n);
        basis.labels.clear();
        basis.soll = wuensche.iter().map(|r| r.1.unwrap_or(0.)).collect();
        let (aussen, huelle) = basis.grundriss(&v)?;
        if huelle.len() != 1 {
            return Err("Für die Teilung eine geschlossene Außenkontur zeichnen.".into());
        }
        // Dies ist bereits die lichte Fläche der leeren Hülle. Innenwände
        // kosten zusätzlichen Platz. Keine Kleinstreste als fertiges Zimmer
        // anbieten, wenn schon die bezifferten Wünsche nicht hineinpassen.
        let platz = huelle[0].flaeche;
        let verlangt = basis.soll.iter().sum::<f64>();
        if verlangt >= platz - 1e-8 {
            let wert = |x: f64| format!("{x:.2}").replace('.', ",");
            let offen = wuensche
                .iter()
                .filter(|(_, a)| a.is_none())
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>();
            let zusatz = if offen.is_empty() {
                String::new()
            } else {
                format!(
                    " Für {} ist noch keine Fläche berücksichtigt.",
                    offen.join(", ")
                )
            };
            return Err(format!("{} m² gewünscht, {} m² vor Abzug der Innenwände verfügbar.{zusatz} Sollflächen oder Außenkontur anpassen.",wert(verlangt),wert(platz)));
        }
        Ok((basis, v, aussen, platz))
    }
    fn abstand(&self, v: &Vorlage, k: usize) -> f64 {
        let ob = v.world([0., 0.]);
        let x = v.world([1., 0.]) - ob;
        let y = v.world([0., 1.]) - ob;
        let norm = (x.x * y.y - x.y * y.x).abs() / [y, x][k].dist(Pt::new(0., 0.));
        (self.widths[0].max(self.widths[1]) + 0.40) / norm
    }
    fn wand_frei(&self, v: &Vorlage, aussen: &Doc, paar: [XY; 2], tuer: Option<f64>) -> bool {
        let [a, b] = paar.map(|p| v.world(p));
        let l = a.dist(b);
        if l < 0.25 {
            return false;
        }
        // Die neue Wand soll incl. halber Dicke an einer Laibung vorbeigehen.
        let luft = self.widths[1] * 0.5 + 0.06;
        for o in aussen.items.iter().filter(|w| w.kind.is_opening()) {
            if quelle::intersects_opening(o.a, o.b, a, b)
                || [a, b].iter().any(|&p| quelle::distance(p, o.a, o.b) < luft)
                || [o.a, o.b].iter().any(|&p| quelle::distance(p, a, b) < luft)
            {
                return false;
            }
        }
        if let Some(breite) = tuer {
            if l < breite + self.widths[0] + 0.12 {
                return false;
            }
            let mitte = (a + b) * 0.5;
            let seite = (b - a) * (breite * 0.5 / l);
            for w in aussen.items.iter().filter(|w| w.kind == Kind::Wall) {
                if [mitte - seite, mitte + seite]
                    .iter()
                    .any(|&p| quelle::distance(p, w.a, w.b) < self.widths[0] * 0.5 + 0.06)
                {
                    return false;
                }
            }
        }
        true
    }

    /// Die Reihenfolge bezieht sich auf das Bild, auch nach Drehung des Gebäudes.
    /// Es werden nur die Innenwände der Skizze neu angeordnet. Im Modell
    /// vorhandene Wände und Öffnungen prüft weiterhin die gemeinsame Übernahme.
    pub(in crate::entwurf) fn aufteilung(
        &self,
        wuensche: &[(String, Option<f64>)],
        untereinander: bool,
        tuer: Option<f64>,
        ersetzen: bool,
    ) -> R<Self> {
        let (basis, v, aussen, flaeche) = self.teilungsbasis(wuensche, tuer, ersetzen)?;
        let n = self.lines.ring.len();
        let k = usize::from(untereinander);
        let abstand = self.abstand(&v, k);
        let frei = |paar| self.wand_frei(&v, &aussen, paar, tuer);
        let mut ziel = gewichten(&basis.soll, flaeche);
        let mut beste: Option<(f64, Self)> = None;
        // Nach jedem Schritt sind die wirksamen Innenkanten aus der echten
        // Raumerkennung bekannt. Die Achsflächen dienen nur der Platzsuche.
        for _ in 0..4 {
            let mut s = basis.clone();
            let schnitte =
                crate::textentwurf::skizze::aufteilen(&self.lines.ring, &ziel, k, abstand, frei);
            let mut waende = match schnitte {
                Ok(w) => w,
                Err(_) if beste.is_some() => break,
                Err(e) => return Err(e),
            };
            if let Some(breite) = tuer {
                for (j, &paar) in waende.iter().enumerate() {
                    let breite_px = breite / s.wandmass(paar)?;
                    s.lines.cuts.push((n + j, 0.5, breite_px, false));
                }
            }
            s.lines.inside.append(&mut waende);
            let ergebnis = s.grundriss(&v);
            let (_, mut raeume) = match ergebnis {
                Ok(v) => v,
                Err(_) if beste.is_some() => break,
                Err(e) => return Err(e),
            };
            if raeume.len() != wuensche.len() {
                if beste.is_some() {
                    break;
                }
                return Err(
                    "Die Aufteilung erzeugt nicht für jeden Raum einen geschlossenen Umriss."
                        .into(),
                );
            }
            let ort = |r: &crate::raeume::Raum| v.bildpunkt(r.mitte);
            raeume.sort_by(|a, b| ort(a)[k].total_cmp(&ort(b)[k]));
            for (raum, wunsch) in raeume.iter().zip(wuensche) {
                s.labels.push((ort(raum), wunsch.0.clone()));
            }
            let summe = raeume.iter().map(|r| r.flaeche).sum::<f64>();
            let anteile = gewichten(&basis.soll, summe);
            let mut ist = 0.;
            let mut fehler = 0.;
            for (i, &anteil) in anteile.iter().enumerate() {
                ist += raeume[i].flaeche / summe;
                let delta = anteil - ist;
                fehler += delta.powi(2);
                ziel[i] += delta;
            }
            if beste
                .as_ref()
                .is_some_and(|(alt, _)| fehler >= *alt - 1e-14)
            {
                break;
            }
            beste = Some((fehler, s));
            if fehler * summe.powi(2) < 0.0001 {
                break;
            }
        }
        beste
            .map(|(_, s)| s)
            .ok_or_else(|| "Keine passende Teilung gefunden.".into())
    }

    pub(in crate::entwurf) fn vergleichen(
        &self,
        wuensche: &[(String, Option<f64>)],
        tuer: Option<f64>,
        ersetzen: bool,
    ) -> R<Self> {
        let v = self.placement()?;
        let pruefen = |richtung| -> R<(f64, Self)> {
            let s = self.aufteilung(wuensche, richtung, tuer, ersetzen)?;
            let (_, mut raeume) = s.grundriss(&v)?;
            let k = usize::from(richtung);
            raeume.sort_by(|a, b| v.bildpunkt(a.mitte)[k].total_cmp(&v.bildpunkt(b.mitte)[k]));
            let summe = raeume.iter().map(|r| r.flaeche).sum::<f64>();
            let gleich = summe / raeume.len() as f64;
            let ohne_ziel = s.soll.iter().all(|&q| q == 0.);
            let mut fehler = 0.;
            for (r, &wert) in raeume.iter().zip(&s.soll) {
                let ziel = if ohne_ziel { gleich } else { wert };
                if ziel > 0. {
                    fehler += ((r.flaeche - ziel) / ziel).powi(2);
                }
            }
            Ok((fehler, s))
        };
        match (pruefen(false), pruefen(true)) {
            (Ok(a), Ok(b)) => Ok(if a.0 <= b.0 { a.1 } else { b.1 }),
            (Ok(v), Err(_)) | (Err(_), Ok(v)) => Ok(v.1),
            (Err(e), Err(_)) => Err(e),
        }
    }

    pub(in crate::entwurf) fn mit_innenausbau(&self) -> bool {
        !self.lines.inside.is_empty()
            || !self.labels.is_empty()
            || self.lines.cuts.iter().any(|c| c.0 >= self.lines.ring.len())
    }
}
