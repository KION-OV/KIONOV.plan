//! STR-07 · Fußplatte und Anker eines Stützenfußes suchen. Platte, Kontakt
//! und Verankerung rechnet der vorhandene Nachweis.
use super::{modell, produkt::URL, rechnen, Eingabe, Fuss, Produkt, System, R};
use crate::{
    bemessung::stahl::{kleinster, mm, Auswahl, Befund},
    fem::{Lauf, Netz},
    system::Körper,
};
use serde_json::json;

/// Durchmesser der hinterlegten Ankerbolzen in mm.
const ANKER: [u16; 5] = [16, 20, 24, 30, 39];
/// Plattendicken im zugelassenen Bereich des Nachweises.
const DICKEN: [f64; 18] = [
    6., 8., 10., 12., 15., 20., 25., 30., 35., 40., 45., 50., 55., 60., 65., 70., 75., 80.,
];
pub(crate) const RASTER: &str = "Fußplattendicke · Suchraster von KIONOV.plan zwischen 6 und 80 mm. Keine Lieferreihe, Blechdicke mit dem Lieferprogramm abgleichen.";

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Variante {
    pub(super) hpm: u16,
    pub(super) t_mm: f64,
    pub(super) loch_mm: f64,
    pub(super) quelle: String,
    pub(super) bezug: String,
}
impl Fuss {
    pub(super) fn variantenbezug(&self, b: &super::Bezug) -> String {
        let mut f = self.clone();
        if let Some(v) = &mut f.variante {
            v.bezug.clear();
        }
        f.stand(b)
    }
    pub(super) fn mit_beleg(&self, p: &Produkt, t: f64, b: &super::Bezug) -> Option<Self> {
        let v = self.variante.as_ref()?;
        if *p != Produkt::Hpm(v.hpm)
            || v.t_mm != t
            || !super::belegt(&v.quelle)
            || v.bezug != self.variantenbezug(b)
            || !v.loch_mm.is_finite()
            || v.loch_mm <= 0.
        {
            return None;
        }
        let mut neu = self.clone();
        neu.produkt = p.clone();
        neu.t_mm = t;
        neu.loch_mm = v.loch_mm;
        neu.steifigkeit = v.quelle.clone();
        neu.variante = None;
        neu.bestaetigt.clear();
        Some(neu)
    }
}

/// Ein Kandidat mit Plattendicke und, falls hinterlegt, Ankergröße.
#[derive(Clone)]
pub(crate) struct Kandidat {
    fuss: Fuss,
    anker: String,
    gleich: bool,
}
impl Kandidat {
    pub fn t_mm(&self) -> f64 {
        self.fuss.t_mm
    }
    pub fn anker(&self) -> &str {
        &self.anker
    }
    pub fn name(&self) -> String {
        format!("Platte {} mm, {}", mm(self.t_mm()), self.anker)
    }
}
fn ankername(p: &Produkt) -> String {
    match p {
        Produkt::Hpm(d) => format!("HPM {d} L"),
        Produkt::Spreiz(a) => a.name.clone(),
    }
}

pub(crate) struct Suche {
    pub jetzt: Kandidat,
    pub auswahl: Auswahl<Kandidat>,
    pub quellen: Vec<String>,
}
/// `None`, wenn für das Bauteil kein Fuß angelegt ist.
pub(crate) fn suchen(
    e: &Eingabe,
    s: &System,
    t: &Körper,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Option<Suche>> {
    let Some(v) = e.stuetzen.get(&t.id) else {
        return Ok(None);
    };
    let bezug = modell::uebernehmen(t, s, run, m, l)?;
    let jetzt = Kandidat {
        fuss: v.clone(),
        anker: ankername(&v.produkt),
        gleich: true,
    };
    let mut quellen = vec![RASTER.to_owned()];
    let mut dicken = DICKEN.to_vec();
    if !dicken.contains(&v.t_mm) {
        dicken.push(v.t_mm);
        dicken.sort_by(f64::total_cmp);
    }
    let anker: Vec<Produkt> = match &v.produkt {
        Produkt::Hpm(_) => {
            quellen.push(format!("Ankerbolzen HPM L 16 bis 39 · {URL}"));
            ANKER.map(Produkt::Hpm).to_vec()
        }
        // Für andere Anker liegt nur der eingetragene Datensatz vor.
        p => vec![p.clone()],
    };
    let mut kandidaten = vec![];
    for p in anker {
        for &t_mm in &dicken {
            let mut f = v.clone();
            f.t_mm = t_mm;
            if let (Produkt::Hpm(neu), Produkt::Hpm(alt)) = (&p, &v.produkt) {
                if neu != alt {
                    // Das eingetragene Lochspiel bleibt, bis 24 mm höchstens 2 mm.
                    let spiel = v.loch_mm - f64::from(*alt);
                    f.loch_mm = f64::from(*neu) + if *neu <= 24 { spiel.min(2.) } else { spiel };
                }
            }
            f.produkt = p.clone();
            let gleich = f == *v;
            if !gleich {
                if let Some(neu) = v.mit_beleg(&p, t_mm, &bezug) {
                    quellen.push(format!(
                        "{} · Platte {t_mm} mm · Loch {} mm · {}",
                        ankername(&p),
                        neu.loch_mm,
                        neu.steifigkeit
                    ));
                    f = neu;
                }
            }
            kandidaten.push(Kandidat {
                anker: ankername(&p),
                fuss: f,
                gleich,
            });
        }
    }
    let auswahl = kleinster(kandidaten, Kandidat::name, |k| {
        let mut f = k.fuss.clone();
        f.bestaetigt = f.stand(&bezug);
        let r = rechnen(&f, s, t, run, m, l)?;
        let mut b = Befund::default();
        for x in &r.faelle {
            b.merke(x.ausnutzung, &x.wirkung.fall, &x.massgebend);
            b.offen.extend(x.offen.iter().cloned());
        }
        // Diese beiden Hinweise gehören zum Umfang des Verfahrens und stehen
        // bei jedem Ergebnis. Alles andere ist eine offene Angabe.
        b.grenzen.extend(
            r.offen
                .iter()
                .filter(|x| {
                    x.starts_with("Anschlusssteifigkeit") || x.starts_with("Bemessung gilt")
                })
                .cloned(),
        );
        // Der Beleg der starren Platte gilt für die eingetragene Ausführung.
        // Eine dickere Platte bei gleichen Ankern ist steifer.
        if !k.gleich
            && (k.fuss.t_mm < v.t_mm || k.fuss.produkt != v.produkt)
            && v.mit_beleg(&k.fuss.produkt, k.fuss.t_mm, &bezug).is_none()
        {
            b.offen.insert("Steifigkeitsnachweis der Fußplatte nach EN 1992-4, 6.2.1 für die neue Ausführung führen und bestätigen.".into());
        }
        f.bestaetigt.clear();
        let e = Eingabe {
            stuetzen: [(t.id.clone(), f)].into(),
        };
        Ok((json!(e), b))
    });
    Ok(Some(Suche {
        jetzt,
        auswahl,
        quellen,
    }))
}

#[cfg(test)]
pub(crate) fn dicke_setzen(e: &mut Eingabe, id: &str, t_mm: f64) {
    e.stuetzen.get_mut(id).unwrap().t_mm = t_mm;
}
