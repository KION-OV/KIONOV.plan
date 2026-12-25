//! STR-07: Kleinste ausreichende Zahl an Verbindungsmitteln. Produkt,
//! Durchmesser, Reihenlage und Teilung bleiben, wie sie belegt sind.
use super::*;
use crate::bemessung::holz::{erster, Urteil};

const HINWEISE: &[&str] = &[
    "Synthetische Einwirkungen",
    "Österreichische Ergänzungen, Projektwerte",
    "ULS_EQU",
];
/// Obergrenze je Reihe. Längere Reihen passen nicht mehr an ein Stabende.
const MAX_JE_REIHE: usize = 24;

pub(crate) struct Loesung {
    pub eingabe: Eingabe,
    pub urteil: Urteil,
    pub geprueft: usize,
}
impl Eingabe {
    /// Bindet eine Arbeitskopie an den Lauf. `false`, wenn die Eingabe dafür
    /// nicht bestätigt war.
    pub(crate) fn zeichnen(&mut self, id: &str, run: &str) -> bool {
        let neu = self.schluessel(run, id);
        std::mem::replace(&mut self.bestaetigt, neu.clone()) == neu
    }
    fn summe(&self) -> usize {
        self.reihen.iter().map(|r| r.anzahl).sum()
    }
    pub(crate) fn anzahlen(&self) -> String {
        let n = self
            .reihen
            .iter()
            .map(|r| r.anzahl.to_string())
            .collect::<Vec<_>>();
        if n.windows(2).all(|p| p[0] == p[1]) {
            n.first().cloned().unwrap_or_default()
        } else {
            n.join(" / ")
        }
    }
    pub(crate) fn uebergabe(&self) -> Value {
        let mut v = self.clone();
        v.bestaetigt.clear();
        json!(v)
    }
}
pub(crate) fn urteil(
    id: &str,
    v: &Eingabe,
    t: &Körper,
    run: &str,
    s: &System,
    m: &Netz,
    l: &Lauf,
) -> R<Urteil> {
    let e = rechnen(id, v, t, run, s, Some((m, l)))?;
    let sperren = e
        .faelle
        .iter()
        .flat_map(|f| f.sperren.iter().chain(&f.last.sperre))
        .cloned()
        .collect::<BTreeSet<_>>();
    let hoechst = e
        .faelle
        .iter()
        .filter_map(|f| Some((f.maximal?, f)))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    let Some((eta, f)) = hoechst else {
        return Err(sperren.into_iter().collect::<Vec<_>>().join(" "));
    };
    let offen = e.offen.into_iter().chain(sperren);
    Ok(Urteil::neu(
        eta,
        &f.last.fall,
        &f.massgebend,
        offen,
        HINWEISE,
    ))
}
/// Gleiche Anzahl in allen Reihen, geordnet nach der Gesamtzahl. Die
/// vorhandene Anordnung steht mit in der Reihe.
pub(crate) fn suchen(
    id: &str,
    v: &Eingabe,
    t: &Körper,
    run: &str,
    s: &System,
    m: &Netz,
    l: &Lauf,
) -> R<Loesung> {
    let mut reihe = vec![v.clone()];
    for n in 1..=MAX_JE_REIHE {
        let mut a = v.clone();
        for r in &mut a.reihen {
            r.anzahl = n;
        }
        // Ohne vorhandene Teilung lässt sich keine Reihe verlängern.
        if a.reihen != v.reihen && (n == 1 || a.reihen.iter().all(|r| r.a1_mm > 0.)) {
            a.bestaetigt = a.schluessel(run, id);
            reihe.push(a);
        }
    }
    reihe.sort_by_key(Eingabe::summe);
    let z = erster(reihe, MAX_JE_REIHE, |a| urteil(id, a, t, run, s, m, l));
    let (eingabe, urteil) = z.fund.ok_or_else(|| {
        format!(
            "Keine ausreichende Anzahl an Verbindungsmitteln. {}",
            z.grund
        )
    })?;
    Ok(Loesung {
        eingabe,
        urteil,
        geprueft: z.geprueft,
    })
}

#[cfg(test)]
mod proben {
    use super::*;
    use crate::{bemessung::holz::vorschlag, entwurf::Stand, holzbau::suche::probe};

    #[test]
    fn kleinste_ausreichende_anzahl() {
        let (p, s, mut v) = super::super::pruefung::beispiel(false);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        for r in &mut v.reihen {
            r.anzahl = 3;
        }
        let run = s.bestaetigt.as_str();
        v.bestaetigt = v.schluessel(run, "H1-A");
        let z = suchen("H1-A", &v, &s.teile[0], run, &s, &m, &l).unwrap();
        assert_eq!(z.eingabe.anzahlen(), "2");
        assert_eq!(v.anzahlen(), "3");
        // V = 21,6 kN auf 4 Bolzen mit je 2 Fugen, 5,943 kN je Fuge.
        let rd = 5.94309428276481 * 0.8 / 1.3;
        assert!((z.urteil.eta - 21.6 / 8. / rd).abs() < 1e-7);
        // Ein Bolzen je Reihe trägt schon ohne das Versatzmoment nicht.
        assert!(21.6 / 4. / rd > 1.);
        // Fehlende Produktquelle sperrt.
        let mut fehlt = v.clone();
        fehlt.stift.quelle.clear();
        fehlt.bestaetigt = fehlt.schluessel(run, "H1-A");
        assert!(suchen("H1-A", &fehlt, &s.teile[0], run, &s, &m, &l).is_err());
    }

    /// Erst wenn der Querschnitt passt, folgt der Vorschlag für den Anschluss.
    #[test]
    fn anschluss_nach_dem_querschnitt() {
        let (p, mut s, mut v) = super::super::pruefung::beispiel(false);
        let t = &mut s.teile[0];
        (t.b, t.h, t.g_gpa) = (0.08, 0.24, Some(0.69));
        for l in &mut s.lasten {
            l.v[2] = if l.fall == "G" { -0.4 } else { -0.6 };
        }
        s.bestaetigt = s.stand(&p);
        for (r, y) in v.reihen.iter_mut().zip([80., 160.]) {
            (r.anzahl, r.v_mm) = (3, y);
        }
        v.bestaetigt = v.schluessel(&s.bestaetigt, "H1-A");
        let mut stand = Stand::neu(&p);
        stand
            .holzbau
            .insert("H1".into(), probe(&s, &s.teile[0], 80.));
        stand.holzanschluss.insert("H1-A".into(), v);
        stand.system = s;
        let z = vorschlag(&stand, &p, "H1");
        assert!(z.annehmbar(), "{z:?}");
        assert_eq!(z.nachweis, 11);
        assert_eq!(z.angaben[0].vorher, "3");
        // Zwei Bolzen übereinander, V = 1,44·3 = 4,32 kN, Versatz 60 mm zur
        // Lagerachse, je 40 mm Abstand zum Schwerpunkt und je zwei Fugen.
        let quer = 4.32 / 2.;
        let laengs = 4.32 * 60. * 40. / (2. * 40_f64.powi(2));
        let je_fuge = f64::hypot(quer, laengs) / 2.;
        assert!(je_fuge < 5.4 * 0.8 / 1.3);
        // Ein Bolzen je Reihe trägt also. Der Versatz erzeugt dort aber ein
        // Moment im geschwächten Querschnitt, das gesondert nachzuweisen ist.
        // Zwei Bolzen liegen mittig zur Lagerachse und lassen nichts offen.
        let s = &stand.system;
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let mut einer = stand.holzanschluss["H1-A"].clone();
        for r in &mut einer.reihen {
            r.anzahl = 1;
        }
        einer.bestaetigt = einer.schluessel(&s.bestaetigt, "H1-A");
        let u = urteil("H1-A", &einer, &s.teile[0], &s.bestaetigt, s, &m, &l).unwrap();
        assert!(u.traegt() && u.offen.len() == 1, "{:?}", u.offen);
        assert_eq!(z.angaben[0].nachher, "2");
        assert!(!z.angaben[0].im_modell);
        // Der Querschnitt steht unverändert dabei.
        assert_eq!(z.angaben[1].name, "Breite");
        assert_eq!(z.angaben[2].name, "Höhe");
        assert!(z.angaben[1..]
            .iter()
            .all(|a| a.im_modell && a.vorher == a.nachher));
        assert_eq!(z.eingabe["H1-A"]["reihen"][0]["anzahl"], 2);
        assert_eq!(z.eingabe["H1-A"]["bestaetigt"], "");
    }
}
