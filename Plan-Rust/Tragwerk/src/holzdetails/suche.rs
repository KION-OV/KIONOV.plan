//! STR-07: Kleinste ausreichende Stabzahl innerer Verstärkungen an
//! Ausklinkungen, Durchbrüchen und Queranschlüssen.
use super::*;
use crate::bemessung::holz::Urteil;

const HINWEISE: &[&str] = &["Synthetische Eingaben für Rechenvergleiche", "ULS_EQU", AT];
const MAX_STAEBE: u32 = 12;

pub(crate) struct Loesung {
    pub eingabe: Eingabe,
    pub urteil: Urteil,
    pub geprueft: usize,
    /// Stelle, vorher, nachher. Nur Stellen mit inneren Stäben.
    pub stellen: Vec<(String, u32, u32)>,
}
impl Stab {
    /// Gleiche Reihenfolge wie die Details im Nachweis.
    fn stelle(&mut self, nr: usize) -> Option<&mut Verstaerkung> {
        self.enden
            .iter_mut()
            .flatten()
            .map(|k| &mut k.verstaerkung)
            .chain(self.oeffnungen.iter_mut().map(|o| &mut o.verstaerkung))
            .chain(self.quer.iter_mut().map(|q| &mut q.verstaerkung))
            .nth(nr)
    }
}
impl Eingabe {
    pub(crate) fn hat(&self, id: &str) -> bool {
        self.staebe.contains_key(id)
    }
    /// Bindet eine Arbeitskopie an den Lauf. `false`, wenn die Eingabe dafür
    /// nicht bestätigt war.
    pub(crate) fn zeichnen(
        &mut self,
        id: &str,
        holz: &holzbau::Liste,
        s: &System,
        run: &str,
    ) -> R<bool> {
        let neu = self.gezeichnet(id, holz, s, run)?;
        Ok(std::mem::replace(self, neu.clone()) == neu)
    }
    /// Für einen Kandidaten mit geänderten Holzangaben neu gezeichnet.
    pub(crate) fn gezeichnet(
        &self,
        id: &str,
        holz: &holzbau::Liste,
        s: &System,
        run: &str,
    ) -> R<Self> {
        let mut e = self.clone();
        let v = e.staebe.get_mut(id).ok_or("Holzdetails fehlen.")?;
        v.bestaetigt = v.schluessel(run, id, &basis(id, holz, s, run)?);
        Ok(e)
    }
    pub(crate) fn uebergabe(&self, id: &str) -> Value {
        let mut e = self.clone();
        if let Some(v) = e.staebe.get_mut(id) {
            v.bestaetigt.clear();
        }
        json!(e)
    }
}
fn werten(e: Ergebnis) -> Urteil {
    let brutto = e
        .kombinationen
        .iter()
        .map(|k| &k.last)
        .max_by(|a, b| a.brutto_eta.total_cmp(&b.brutto_eta));
    let (eta, fall, regel) = match brutto {
        Some(b) if b.brutto_eta > e.maximal => {
            (b.brutto_eta, b.fall.as_str(), b.brutto_massgebend.as_str())
        }
        _ => e
            .massgebend
            .split_once(" · ")
            .map_or((e.maximal, "", e.massgebend.as_str()), |(f, r)| {
                (e.maximal, f, r)
            }),
    };
    Urteil::neu(eta, fall, regel, e.offen.iter().cloned(), HINWEISE)
}
pub(crate) fn urteil(
    id: &str,
    v: &Eingabe,
    holz: &holzbau::Liste,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Urteil> {
    let stab = v.staebe.get(id).ok_or("Holzdetails fehlen.")?;
    Ok(werten(rechnen(id, stab, holz, s, run, m, l)?))
}
/// Jede Stelle wird für sich gesucht, danach gilt der gemeinsame Nachweis.
pub(crate) fn suchen(
    id: &str,
    v: &Eingabe,
    holz: &holzbau::Liste,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Loesung> {
    let b = basis(id, holz, s, run)?;
    let alt = v.staebe.get(id).ok_or("Holzdetails fehlen.")?;
    let namen = rechnen(id, alt, holz, s, run, m, l)?
        .kombinationen
        .first()
        .map(|k| k.details.iter().map(|d| d.name.clone()).collect::<Vec<_>>())
        .unwrap_or_default();
    let mut neu = alt.clone();
    let mut geprueft = 0;
    let mut stellen = Vec::new();
    for (nr, name) in namen.iter().enumerate() {
        let Some(vorher) = alt.clone().stelle(nr).filter(|x| x.innen()).map(|x| x.n) else {
            continue;
        };
        let mut wahl = None;
        let mut grund = String::new();
        for n in 1..=MAX_STAEBE {
            let mut k = alt.clone();
            k.stelle(nr).ok_or("Detail fehlt.")?.n = n;
            k.bestaetigt = k.schluessel(run, id, &b);
            geprueft += 1;
            let e = match rechnen(id, &k, holz, s, run, m, l) {
                Ok(e) => e,
                Err(e) => {
                    grund = e;
                    continue;
                }
            };
            let details = || e.kombinationen.iter().filter_map(|k| k.details.get(nr));
            let eta = details()
                .flat_map(|d| d.vergleich.values())
                .map(|x| x.eta)
                .fold(0., f64::max);
            if eta > 1. {
                grund = format!("{n} Stäbe · η = {eta:.3}");
                continue;
            }
            let offen = details().map(|d| d.offen.len()).max().unwrap_or(0);
            if wahl.is_none_or(|(_, o)| offen < o) {
                wahl = Some((n, offen));
            }
            if offen == 0 {
                break;
            }
        }
        let (n, _) =
            wahl.ok_or_else(|| format!("{name} · Keine ausreichende Verstärkung. {grund}"))?;
        neu.stelle(nr).ok_or("Detail fehlt.")?.n = n;
        stellen.push((name.clone(), vorher, n));
    }
    neu.bestaetigt = neu.schluessel(run, id, &b);
    let mut eingabe = v.clone();
    eingabe.staebe.insert(id.into(), neu);
    geprueft += 1;
    Ok(Loesung {
        urteil: urteil(id, &eingabe, holz, s, run, m, l)?,
        eingabe,
        geprueft,
        stellen,
    })
}

#[cfg(test)]
mod proben {
    use super::*;

    #[test]
    fn kleinste_ausreichende_verstaerkung() {
        let (p, s, h, mut v) = super::super::pruefung::beispiel(false);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let run = s.bestaetigt.as_str();
        let k = v.staebe.get_mut("H1").unwrap().stelle(0).unwrap();
        // Halber Ausziehwiderstand gegenüber der Modulprüfung.
        (k.n, k.a2_mm, k.auszug_nd_mm) = (3, 40., 19.);
        let v = v.gezeichnet("H1", &h, &s, run).unwrap();
        let z = suchen("H1", &v, &h, &s, run, &m, &l).unwrap();
        assert_eq!(z.stellen[0], ("Ausklinkung A".into(), 3, 2));
        // Ft90 = 1,3·24,6·[3·0,2² − 2·0,2³] und 90 % · n · 105 mm · 19 N/mm.
        let ft = 1.3 * 24.6 * 0.104;
        let eta = |n: f64| ft / (0.9 * n * 105. * 0.019);
        assert!(eta(1.) > 1. && eta(2.) < 1.);
        let e = rechnen("H1", &z.eingabe.staebe["H1"], &h, &s, run, &m, &l).unwrap();
        let auszug = e
            .kombinationen
            .iter()
            .map(|k| k.details[0].vergleich["Ausziehen"].eta)
            .fold(0., f64::max);
        nah(auszug, eta(2.));
        // Ohne Produktbeleg gibt es keine Lösung.
        let mut fehlt = v.clone();
        let stab = fehlt.staebe.get_mut("H1").unwrap();
        stab.stelle(0).unwrap().beleg.clear();
        let fehlt = fehlt.gezeichnet("H1", &h, &s, run).unwrap();
        assert!(suchen("H1", &fehlt, &h, &s, run, &m, &l).is_err());
    }
    fn nah(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-7 * (1. + b.abs()), "{a} ≠ {b}")
    }
}
