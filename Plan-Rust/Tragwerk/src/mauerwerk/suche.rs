//! STR-07 · Wand oder Pfeiler mit anderer Dicke und anderem Mauerwerk prüfen.
//! Knicken, Schub und Teilflächenpressung rechnet der vorhandene Nachweis.
use super::{leer, positiv, Eingabe, Fall, Wand};
use crate::{
    bemessung::stahl::{mm, Befund},
    fem::{Lauf, Netz},
    system::{Körper, System, R},
};
use std::collections::BTreeSet;

/// Ein im Fachstand belegtes Mauerwerk: Dicke, Stein, Mörtel und alle
/// Kennwerte, die zu dieser Kombination gehören.
#[derive(Clone)]
pub(crate) struct Mauerwerk {
    w: Wand,
}
impl Mauerwerk {
    pub fn t_mm(&self) -> f64 {
        self.w.t * 1000.
    }
    pub fn stein(&self) -> &str {
        self.w.stein.trim()
    }
    pub fn moertel(&self) -> &str {
        self.w.moertel.trim()
    }
    pub fn fk(&self) -> f64 {
        self.w.fk
    }
    pub fn beleg(&self) -> &str {
        self.w.beleg.trim()
    }
    pub fn name(&self) -> String {
        format!(
            "{} mm, {}, {}, fk = {} MPa",
            mm(self.t_mm()),
            self.stein(),
            self.moertel(),
            mm(self.fk())
        )
    }
    /// Überträgt Dicke und Baustoff. Lage, Halterung, Lasten, Einwirkungsdauer
    /// und Teilsicherheitsbeiwert bleiben bei der Wand.
    fn einsetzen(&self, w: &Wand) -> Wand {
        let q = self.w.clone();
        let mut n = Wand {
            t: q.t,
            // Die strengere Mindestdicke gilt.
            tmin: q.tmin.max(w.tmin),
            stein: q.stein,
            moertel: q.moertel,
            beleg: q.beleg,
            material_ok: q.material_ok,
            fk: q.fk,
            emod: q.emod,
            kriechen: q.kriechen,
            steinhoehe: q.steinhoehe,
            steinlaenge: q.steinlaenge,
            verband: q.verband,
            vermortelt: q.vermortelt,
            fbt: q.fbt,
            fvk0: q.fvk0,
            schubgrenze: q.schubgrenze,
            reibung: q.reibung,
            quergrenze: q.quergrenze,
            plattenbeleg: q.plattenbeleg,
            ..w.clone()
        };
        if n.t != w.t {
            // Ein günstigerer Knickbeiwert ist für die alte Dicke belegt.
            n.rho = 1.;
        }
        n
    }
}

/// Alle Einträge einer Modellwand mit ihren Schnittgrößen aus dem Lauf.
pub(crate) struct Vorlage<'a> {
    s: &'a System,
    t: &'a Körper,
    run: &'a str,
    kopf: Eingabe,
    waende: Vec<(Wand, Vec<Fall>)>,
}
/// `None`, wenn für die Wand kein Eintrag vorhanden ist.
pub(crate) fn vorlage<'a>(
    e: &Eingabe,
    s: &'a System,
    t: &'a Körper,
    run: &'a str,
    m: &Netz,
    l: &Lauf,
) -> R<Option<Vorlage<'a>>> {
    let eigene: Vec<_> = e.waende.iter().filter(|w| w.objekt == t.id).collect();
    if eigene.is_empty() {
        return Ok(None);
    }
    let mut waende = vec![];
    for w in eigene {
        if !w.fem {
            return Err(format!("{} · Der Nachweis verwendet Schnittgrößen von Hand. Für die Suche auf den Gebäudelauf umstellen.", w.id));
        }
        // Die Kräfte gehören zur gerechneten Wand, nicht zum Kandidaten.
        let (faelle, _) = w
            .faelle(s, run, Some((m, l)))
            .map_err(|x| format!("{} · {x}", w.id))?;
        waende.push((w.clone(), faelle));
    }
    Ok(Some(Vorlage {
        s,
        t,
        run,
        kopf: Eingabe {
            waende: vec![],
            ..e.clone()
        },
        waende,
    }))
}
impl Vorlage<'_> {
    pub fn jetzt(&self) -> Mauerwerk {
        Mauerwerk {
            w: self.waende[0].0.clone(),
        }
    }
    pub fn rho(&self) -> f64 {
        self.waende[0].0.rho
    }
    pub fn massiv(&self) -> bool {
        self.waende[0].0.massiv
    }
    /// Belegte Kombinationen aus dem Fachstand, die dünnste zuerst und bei
    /// gleicher Dicke die mit der kleinsten Druckfestigkeit.
    pub fn kandidaten(&self, e: &Eingabe) -> Vec<Mauerwerk> {
        let mut r: Vec<Mauerwerk> = vec![];
        let eigene = self.waende.iter().map(|(w, _)| w);
        for w in eigene.chain(&e.waende) {
            let belegt = positiv(w.t)
                && positiv(w.fk)
                && ![&w.stein, &w.moertel, &w.beleg]
                    .into_iter()
                    .any(|x| leer(x));
            let gleich = |x: &Mauerwerk| {
                x.einsetzen(&Wand::default())
                    == Mauerwerk { w: w.clone() }.einsetzen(&Wand::default())
            };
            if belegt && !r.iter().any(gleich) {
                r.push(Mauerwerk { w: w.clone() });
            }
        }
        r.sort_by(|a, b| {
            a.w.t
                .total_cmp(&b.w.t)
                .then(a.w.fk.total_cmp(&b.w.fk))
                .then_with(|| a.name().cmp(&b.name()))
        });
        r
    }
    pub fn pruefen(&self, k: &Mauerwerk) -> R<(Eingabe, Befund)> {
        let mut s = self.s.clone();
        for t in s.teile.iter_mut().filter(|t| t.id == self.t.id) {
            t.b = k.w.t;
        }
        let mut e = self.kopf.clone();
        for (w, _) in &self.waende {
            let mut n = k.einsetzen(w);
            n.stand = n.key(&e, self.run);
            e.waende.push(n);
        }
        let mut b = Befund::default();
        for (n, (w, faelle)) in e.waende.iter().zip(&self.waende) {
            n.basis(&e, &s, self.run)
                .map_err(|x| format!("{} · {x}", n.id))?;
            // Der Modellwert zählt, damit auch ein abweichender Eintrag auffällt.
            let andere_dicke = (n.t - self.t.b).abs() > 1e-6;
            let (r, vorab) = n.auswerten(&e, self.run, faelle, serde_json::Value::Null)?;
            let alle: BTreeSet<String> = r["issues"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect();
            let mut verletzt: BTreeSet<_> = alle
                .into_iter()
                .filter(|x| !vorab.contains(x))
                .filter(|x| !(andere_dicke && x.contains("Relative Wege")))
                .collect();
            for f in r["cases"].as_array().into_iter().flatten() {
                let fall = f["case"].as_str().unwrap_or("–");
                for q in f["sections"].as_array().into_iter().flatten() {
                    let ort = q["location"].as_str().unwrap_or("–");
                    if let Some(x) = q["stability"]["utilization"].as_f64() {
                        b.merke(x, fall, &format!("Knicken und Biegedruck · {ort}"));
                    }
                    if let Some(x) = q["shear"]["sum"].as_f64() {
                        b.merke(x, fall, &format!("Schub · {ort}"));
                    }
                    // Der Nachweis nennt nur die Stelle, hier steht der Grund.
                    if verletzt.remove(&format!("{fall} · {ort}")) {
                        for x in q["issues"].as_array().into_iter().flatten() {
                            verletzt
                                .insert(format!("{fall} · {ort} · {}", x.as_str().unwrap_or("–")));
                        }
                    }
                }
            }
            for a in r["bearings"].as_array().into_iter().flatten() {
                let name = a["name"].as_str().unwrap_or("–");
                if let Some(x) = a["lintel"]["utilization"].as_f64() {
                    b.merke(
                        x,
                        a["case"].as_str().unwrap_or("–"),
                        &format!("Sturz · {name}"),
                    );
                }
                if let Some(x) = a["utilization"].as_f64() {
                    b.merke(
                        x,
                        a["case"].as_str().unwrap_or("–"),
                        &format!("Teilflächenpressung · {name}"),
                    );
                } else if let Some(x) = a["blocked"].as_str() {
                    verletzt.remove(&format!("{name} · Auflager prüfen"));
                    verletzt.insert(format!("{name} · {x}"));
                }
            }
            let mit = |x: String| format!("{} · {x}", n.id);
            b.verletzt.extend(verletzt.into_iter().map(mit));
            b.offen.extend(vorab.into_iter().map(mit));
            if andere_dicke && w.wege.is_some() {
                b.offen.insert(mit(
                    "Wegkontrolle nach dem Neulauf mit der neuen Wanddicke führen.".into(),
                ));
            }
            if n.emod != w.emod {
                b.offen.insert(mit(format!("E-Modul der Modellwand auf {} MPa ändern und das Gebäude neu rechnen. Die Schnittgrößen gelten für das bisherige Mauerwerk.", mm(n.emod))));
            }
        }
        Ok((e, b))
    }
}
