//! STR-07: Urteil des vorhandenen Brandnachweises für einen Kandidaten.
use super::*;
use crate::bemessung::holz::Urteil;

const HINWEISE: &[&str] = &[
    "Synthetische Einwirkungen",
    "Österreichische Anwendung und Projektparameter",
];
impl Eingabe {
    /// Bindet eine Arbeitskopie an den Lauf. `false`, wenn die Eingabe dafür
    /// nicht bestätigt war.
    pub(crate) fn zeichnen(&mut self, id: &str, run: &str) -> bool {
        let neu = self.schluessel(run, id);
        std::mem::replace(&mut self.bestaetigt, neu.clone()) == neu
    }
}
/// Alle außergewöhnlichen Kombinationen des Laufs gehören zu diesem Brandfall.
pub(crate) fn deckt(v: &Eingabe, m: &Netz) -> bool {
    m.design
        .iter()
        .filter(|f| f.kind == "ULS_ACC")
        .all(|f| v.brand.iter().any(|x| f.factors.get(x) == Some(&1.)))
}
pub(crate) fn urteil(
    v: &Eingabe,
    t: &Körper,
    run: &str,
    s: &System,
    m: &Netz,
    l: &Lauf,
) -> R<Urteil> {
    let e = rechnen(v, t, run, s, m, l)?;
    let stab = e.zeitreihe.iter().filter_map(|x| {
        let sp = x.spitze.as_ref()?;
        Some((sp.eta, e.ziel[x.fall?].fall.as_str(), sp.regel))
    });
    let enden = e
        .anschluesse
        .iter()
        .filter_map(|a| Some((a.eta?, a.fall.as_str(), "Verbindung im Brandfall")));
    let hoechst = stab.chain(enden).max_by(|a, b| a.0.total_cmp(&b.0));
    let grund = || {
        e.ueberschritten
            .iter()
            .chain(&e.gesperrt)
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let offen = e.offen.iter().chain(&e.gesperrt).cloned();
    // Verlorener Querschnitt oder verletzte Mindestmaße haben keine endliche
    // Ausnutzung. Der Kandidat fällt durch, die Eingaben sind vollständig.
    if hoechst.is_none_or(|x| x.0 <= 1.)
        && (!e.ueberschritten.is_empty() || e.zeitreihe.last().is_none_or(|x| x.werte.is_none()))
    {
        let regel = format!("Restquerschnitt reicht nicht. {}", grund());
        return Ok(Urteil::neu(f64::INFINITY, "", &regel, offen, HINWEISE));
    }
    let (eta, fall, regel) = hoechst.ok_or("Brandnachweis ohne Ergebnis.")?;
    Ok(Urteil::neu(eta, fall, regel, offen, HINWEISE))
}

#[cfg(test)]
mod proben {
    use crate::{
        bemessung::holz::vorschlag,
        entwurf::Stand,
        holzbau::suche::{kvh, probe},
    };

    #[test]
    fn brand_verlangt_den_groesseren_querschnitt() {
        let (p, mut s, mut v) = super::super::pruefung::beispiel(false);
        for l in s.lasten.iter_mut().filter(|l| !l.thermisch) {
            l.v[2] = if l.fall == "G" { -0.4 } else { -0.6 };
        }
        s.bestaetigt = s.stand(&p);
        v.bestaetigt = v.schluessel(&s.bestaetigt, "H1");
        let mut stand = Stand::neu(&p);
        stand
            .holzbau
            .insert("H1".into(), probe(&s, &s.teile[0], 180.));
        stand.holzbrand.insert("H1".into(), v);
        stand.system = s;
        let z = vorschlag(&stand, &p, "H1");
        assert!(z.annehmbar(), "{z:?}");
        // Kalt genügt 80/240. Nach 30 min dreiseitigem Abbrand bleiben davon
        // 80 − 2·31 = 18 mm Breite und 240 − 31 = 209 mm Höhe.
        assert_eq!(z.angaben[0].nachher, "120");
        assert_eq!(z.angaben[1].nachher, "200");
        let stelle = kvh().iter().position(|m| *m == [120., 200.]).unwrap();
        assert_eq!(z.geprueft, stelle + 1);
        // Schlanker Rest: Die Biegespannung liegt weit über der Kippspannung.
        let sigma = (0.4 + 0.3 * 0.6) * 36. / 8. * 1e6 * 6. / (18. * 209_f64.powi(2));
        let kritisch = 0.78 * 18_f64.powi(2) * 7400. * 1.25 / (209. * 5400.);
        assert!(sigma > 5. * kritisch);
        // Ohne Brandangaben bleibt die außergewöhnliche Kombination offen.
        stand.holzbrand.clear();
        let z = vorschlag(&stand, &p, "H1");
        assert!(!z.annehmbar());
        assert!(z.offen.iter().any(|x| x.contains("ULS_ACC")), "{z:?}");
    }
}
