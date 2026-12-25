//! Schmaler Lesezugang für PLAN: Stäbe je Bauteil und Stahlliste.
//!
//! Grundriss, Schnitt und Planbuch lesen hier, ohne die Fachteile zu kennen.
//! Alle Werte stammen aus der Verlegung der Fachteile, hier wird nichts
//! bemessen. Passt der Fachstand nicht mehr zum Modell oder zum Rechenlauf,
//! gibt es keine Stäbe, sondern einen Hinweis.
use crate::{
    bild::{Bild, Lage},
    plan::Bezug,
    Bereich, Plan, Stand,
};
use std::collections::{BTreeMap, HashMap};

type Punkt = [f64; 3];

/// Ein eingebauter Stab. Bögen am Stabende gehören zum selben Stück.
#[derive(Clone, Debug)]
pub struct Stab {
    /// PLAN-Kennung des Bauteils, in dessen Stahlliste der Stab steht.
    pub bauteil: String,
    /// Zweites Bauteil bei Anschlüssen, zum Beispiel die Wand an der Platte.
    pub partner: Option<String>,
    /// Kennung des Teils im Tragwerk. Mehrere Teile können zu einem Bauteil gehören.
    pub teil: String,
    pub bereich: Bereich,
    /// Positionsnummer der Stahlliste.
    pub position: String,
    /// Lesbare Bezeichnung des einzelnen Stabs.
    pub bezeichnung: String,
    pub lage: Lage,
    /// Bei Spanngliedern der Durchmesser des Hüllrohrs.
    pub d_mm: f64,
    pub form: String,
    /// Stahl nach Eingabe. Leer heißt nicht festgelegt.
    pub stahl: String,
    /// Stabachsen im Modell in Metern, ein Linienzug je Abschnitt.
    pub achsen_m: Vec<Vec<Punkt>>,
    /// Länge laut Stahlliste. `None` heißt offen, nicht null.
    pub laenge_mm: Option<f64>,
    pub masse_kg: Option<f64>,
    /// Eingaben für genau diesen Stand bestätigt. Keine Freigabe.
    pub bestaetigt: bool,
}

/// Eine Zeile der Stahlliste.
#[derive(Clone, Debug, PartialEq)]
pub struct Position {
    pub bauteil: String,
    pub teil: String,
    pub bereich: Bereich,
    pub position: String,
    pub form: String,
    pub stahl: String,
    pub d_mm: f64,
    pub anzahl: usize,
    /// Länge des einzelnen Stabs.
    pub laenge_mm: Option<f64>,
    /// Masse aller Stäbe dieser Zeile.
    pub masse_kg: Option<f64>,
    pub bestaetigt: bool,
}

/// Ohne Bauteil gilt ein Hinweis für den ganzen Fachstand.
#[derive(Clone, Debug, PartialEq)]
pub struct Hinweis {
    pub bauteil: Option<String>,
    pub text: String,
}

/// Auszug für genau einen Modellstand und einen Rechenlauf.
#[derive(Clone, Debug)]
pub struct Bewehrung {
    pub quelle: Bezug,
    pub lauf: String,
    pub staebe: Vec<Stab>,
    pub hinweise: Vec<Hinweis>,
}

impl Bewehrung {
    /// Ein gespeicherter Auszug gilt nur für unverändertes Modell und Lauf.
    pub fn gilt_fuer(&self, p: &Plan, lauf: &str) -> bool {
        !p.ausgabesperre && self.quelle == p.bezug && self.lauf == lauf
    }
    /// Stäbe eines Bauteils nach PLAN-Kennung. Anschlussstäbe erscheinen bei
    /// beiden Bauteilen, zählen in der Stahlliste aber nur einmal.
    pub fn bauteil<'a>(&'a self, kennung: &'a str) -> impl Iterator<Item = &'a Stab> + 'a {
        self.staebe
            .iter()
            .filter(move |s| s.bauteil == kennung || s.partner.as_deref() == Some(kennung))
    }
    /// Hinweise zu einem Bauteil samt denen für den ganzen Fachstand.
    pub fn hinweise_zu<'a>(&'a self, kennung: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.hinweise
            .iter()
            .filter(move |h| h.bauteil.as_deref().is_none_or(|b| b == kennung))
            .map(|h| h.text.as_str())
    }
    /// Stahlliste eines Bauteils oder, ohne Kennung, des ganzen Fachstands.
    pub fn stahlliste(&self, kennung: Option<&str>) -> Vec<Position> {
        let mut liste: Vec<Position> = vec![];
        let mut zeilen = HashMap::new();
        for s in &self.staebe {
            if kennung.is_some_and(|k| k != s.bauteil) {
                continue;
            }
            let schluessel = (
                s.bereich.titel(),
                s.teil.as_str(),
                s.position.as_str(),
                s.form.as_str(),
                s.stahl.as_str(),
                s.d_mm.to_bits(),
                // Rundungsreste trennen keine gleichen Stäbe.
                s.laenge_mm.map(|l| (l * 100.).round() as i64),
            );
            let nr = *zeilen.entry(schluessel).or_insert(liste.len());
            if let Some(z) = liste.get_mut(nr) {
                z.anzahl += 1;
                z.masse_kg = z.masse_kg.zip(s.masse_kg).map(|(a, b)| a + b);
                z.bestaetigt &= s.bestaetigt;
            } else {
                liste.push(Position {
                    bauteil: s.bauteil.clone(),
                    teil: s.teil.clone(),
                    bereich: s.bereich,
                    position: s.position.clone(),
                    form: s.form.clone(),
                    stahl: s.stahl.clone(),
                    d_mm: s.d_mm,
                    anzahl: 1,
                    laenge_mm: s.laenge_mm,
                    masse_kg: s.masse_kg,
                    bestaetigt: s.bestaetigt,
                });
            }
        }
        liste
    }
}

/// Summe einer Stahlliste. Eine offene Zeile lässt auch die Summe offen.
pub fn masse_kg(liste: &[Position]) -> Option<f64> {
    liste.iter().map(|z| z.masse_kg).sum()
}

impl Stand {
    /// Bewehrung für PLAN. `lauf` ist die Kennung des aktuellen Rechenlaufs.
    /// Offene Vorschauen aus der Bearbeitung sind nicht enthalten.
    pub fn bewehrung(&self, p: &Plan, lauf: &str) -> Bewehrung {
        let mut out = Bewehrung {
            quelle: p.bezug.clone(),
            lauf: lauf.into(),
            staebe: vec![],
            hinweise: vec![],
        };
        let sperre = if p.ausgabesperre {
            Err("Die Bewehrung bezieht sich auf einen veralteten Lauf.".to_owned())
        } else {
            self.pruefen(p)
        };
        if let Err(e) = sperre {
            out.hinweise.push(Hinweis {
                bauteil: None,
                text: format!("Bewehrung veraltet oder nicht zugeordnet · {e}"),
            });
            return out;
        }
        self.auszug(p, lauf, &mut out);
        out
    }
    /// Auszug ohne die Prüfung, ob der Fachstand zum Modell gehört.
    fn auszug(&self, p: &Plan, lauf: &str, out: &mut Bewehrung) {
        let bild = self.zeichnen(p, lauf, Bild::nur_uebernommen());
        // Tragwerkskennung zu PLAN-Kennung. Nur Flächen können davon abweichen.
        let mut kennung: BTreeMap<String, String> = self
            .bauteile()
            .into_iter()
            .map(|(id, _)| (id.clone(), id))
            .collect();
        for id in self.zugband.iter().flat_map(|z| z.bauteile(p)) {
            kennung.insert(id.clone(), id);
        }
        for f in &self.flaechen {
            kennung.insert(f.kennung().into(), f.plankennung().into());
        }
        let plan = |teil: &str| kennung.get(teil).map_or(teil, String::as_str).to_owned();
        if bild.gekuerzt {
            out.hinweise.push(Hinweis {
                bauteil: None,
                text: "Mehr als 300.000 Stababschnitte. Stäbe und Stahlliste sind unvollständig."
                    .into(),
            });
        }
        let mut fremd = BTreeMap::new();
        for l in bild.eisen {
            let bauteil = plan(&l.teil);
            if !l.stueck {
                if let Some(s) =
                    out.staebe.iter_mut().rev().find(|s| {
                        s.teil == l.teil && s.bereich == l.bereich && s.position == l.marke
                    })
                {
                    s.achsen_m
                        .extend((!l.punkte_m.is_empty()).then_some(l.punkte_m));
                }
                continue;
            }
            fremd
                .entry(bauteil.clone())
                .or_insert_with(|| !crate::flaechen::quelle_vorhanden(p, &bauteil));
            out.staebe.push(Stab {
                partner: l.partner.as_deref().map(plan),
                bauteil,
                teil: l.teil,
                bereich: l.bereich,
                position: l.marke,
                bezeichnung: l.position,
                lage: l.lage,
                d_mm: l.d,
                form: l.form,
                stahl: l.stahl,
                achsen_m: (!l.punkte_m.is_empty())
                    .then_some(l.punkte_m)
                    .into_iter()
                    .collect(),
                laenge_mm: l.laenge_mm,
                masse_kg: l.kg,
                bestaetigt: l.bestaetigt,
            });
        }
        for (id, _) in fremd.into_iter().filter(|(_, x)| *x) {
            out.hinweise.push(Hinweis {
                text: format!("{id} · Kein Bauteil mit dieser Kennung im Modell."),
                bauteil: Some(id),
            });
        }
        out.hinweise
            .extend(bild.hinweise.into_iter().map(|(teil, text)| Hinweis {
                bauteil: kennung.get(&teil).cloned(),
                text: format!("{teil} · {text}"),
            }));
    }
}

#[cfg(test)]
#[path = "schnittstelle_tests.rs"]
mod tests;
