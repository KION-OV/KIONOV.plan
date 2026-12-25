//! STR-07: Urteil des vorhandenen Deckennachweises für einen Kandidaten.
use super::*;
use crate::bemessung::holz::Urteil;

/// Beschreiben feste Grenzen des Verfahrens, keine fehlende Angabe.
const HINWEISE: &[&str] = &[
    "Synthetische Eingaben zum Rechenvergleich",
    "Die Punktlast- und Impulssuche erfasst die Knoten",
    "Die ergänzende Deckenrechnung verändert die FEM-Verformungen",
    "Die Masse der Querschichten ist auf die Balken verteilt",
    AT,
];
impl Eingabe {
    /// Decken, denen dieser Stab zugeordnet ist.
    pub(crate) fn decken(&self, stab: &str) -> Vec<String> {
        self.felder
            .iter()
            .filter(|(_, d)| d.staebe.contains(stab))
            .map(|(id, _)| id.clone())
            .collect()
    }
    pub(crate) fn staebe(&self, decke: &str) -> Vec<String> {
        self.felder
            .get(decke)
            .map(|d| d.staebe.iter().cloned().collect())
            .unwrap_or_default()
    }
    /// Bindet eine Arbeitskopie an den Lauf. `false`, wenn die Eingabe dafür
    /// nicht bestätigt war.
    pub(crate) fn zeichnen(&mut self, decke: &str, holz: &holzbau::Liste, run: &str) -> bool {
        let neu = self.gezeichnet(decke, holz, run);
        std::mem::replace(self, neu.clone()) == neu
    }
    /// Für einen Kandidaten mit geänderten Holzangaben neu gezeichnet.
    pub(crate) fn gezeichnet(&self, decke: &str, holz: &holzbau::Liste, run: &str) -> Self {
        let mut e = self.clone();
        if let Some(d) = e.felder.get_mut(decke) {
            d.bestaetigt = d.schluessel(decke, holz, run);
        }
        e
    }
}
pub(crate) fn urteil(
    decke: &str,
    v: &Eingabe,
    holz: &holzbau::Liste,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Urteil> {
    let d = v.felder.get(decke).ok_or("Decke fehlt.")?;
    let e = rechnen(decke, d, holz, s, run, m, l)?;
    let x = e
        .vergleich
        .iter()
        .max_by(|a, b| a.eta.total_cmp(&b.eta))
        .ok_or("Deckennachweis ohne Ergebnis.")?;
    let hinweise = [HINWEISE, holzbau::suche::HINWEISE].concat();
    Ok(Urteil::neu(x.eta, decke, &x.titel, e.offen, &hinweise))
}

#[cfg(test)]
mod proben {
    use super::*;
    use crate::{bemessung::holz::vorschlag, entwurf::Stand as Entwurf, holzbau::suche::bsh};

    fn stand(at: bool) -> (crate::plan::Plan, Entwurf) {
        let (p, s, h, v) = super::super::pruefung::beispiel(at);
        let mut stand = Entwurf::neu(&p);
        (stand.system, stand.holzbau, stand.holzdecke) = (s, h, Some(v));
        (p, stand)
    }

    #[test]
    fn kleinster_ausreichender_deckenbalken() {
        let (p, stand) = stand(false);
        let v = vorschlag(&stand, &p, "H1");
        assert!(v.annehmbar(), "{v:?}");
        assert_eq!(v.nachweis, 7);
        assert_eq!(v.angaben[0].nachher, "80");
        assert_eq!(v.angaben[1].nachher, "400");
        assert!(v.quellen.iter().any(|q| q.contains("Nr. 23")));
        // Einfeldträger 6 m mit 1,28 kN/m ständiger Last, Frequenz mit Schub.
        let hz = |b: f64, h: f64| {
            let ei = 11.5e9 * b * h.powi(3) / 12.;
            let schub = 1. + PI * PI * ei / (650e6 * b * h * 5. / 6. * 36.);
            PI / 72. * (ei * G / 1280. / schub).sqrt()
        };
        assert!((hz(0.08, 0.4) - 8.151).abs() < 1e-3);
        assert!((hz(0.1, 0.32) - 6.607).abs() < 1e-3);
        // Davor scheitert jeder Querschnitt an der Anfangsdurchbiegung, an
        // f1 > 8 Hz oder mit h/b > 4 am Kippen.
        let stelle = bsh().iter().position(|m| *m == [80., 400.]).unwrap();
        assert_eq!(v.geprueft, stelle + 1);
        for [b, h] in &bsh()[..stelle] {
            let ei = 11500. * b * h.powi(3) / 12.;
            let w = 5. * 3.08 * 6000_f64.powi(4) / (384. * ei);
            assert!(
                w > 20. || hz(b / 1000., h / 1000.) <= 8. || h / b > 4.,
                "{b}/{h}"
            );
        }
        // Alle Balken derselben Decke bekommen denselben Querschnitt.
        let v = vorschlag(&stand, &p, "H4");
        assert_eq!(v.angaben[1].nachher, "400");
        assert_eq!(v.eingabe["bestaetigt"], "");
    }

    #[test]
    fn fehlende_deckenangaben_sperren() {
        let (p, mut stand) = stand(false);
        let run = stand.system.bestaetigt.clone();
        let mut v = stand.holzdecke.clone().unwrap();
        v.felder.get_mut("D1").unwrap().daempfungsbeleg.clear();
        stand.holzdecke = Some(v.gezeichnet("D1", &stand.holzbau, &run));
        let v = vorschlag(&stand, &p, "H1");
        assert!(!v.annehmbar() && v.angaben.is_empty());
        assert_eq!(v.nachweis, 23);
        assert!(v.offen[0].contains("Dämpfung"), "{v:?}");
    }
}
