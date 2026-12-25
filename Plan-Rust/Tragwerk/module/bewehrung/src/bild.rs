//! Stabachsen der Detailplanung. Linien kommen aus der Verlegung, nicht aus Bildschirmkoordinaten.
use super::{Bereich, Plan, Stand};
type P = [f64; 3];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lage {
    Laengs,
    Buegel,
    MinusX,
    MinusY,
    PlusX,
    PlusY,
    Rand,
    Spannstahl,
}
#[derive(Clone, Debug)]
pub struct Linie {
    pub teil: String,
    pub partner: Option<String>,
    /// Teilmodell oder Anschluss innerhalb genau dieses Fachstands.
    pub liste: Option<usize>,
    pub bereich: Bereich,
    pub position: String,
    pub lage: Lage,
    pub d: f64,
    pub punkte_m: Vec<P>,
    /// Positionsnummer der jeweiligen Stahlliste, ohne laufende Stabnummer.
    pub marke: String,
    pub form: String,
    /// Bezeichnung aus den Eingaben. Leer heißt nicht festgelegt.
    pub stahl: String,
    pub laenge_mm: Option<f64>,
    pub kg: Option<f64>,
    /// Ein Stab kann aus mehreren Linien bestehen. Nur eine davon zählt.
    pub stueck: bool,
    /// Eingaben und Detail sind für genau diesen Stand bestätigt. Das ist
    /// keine Bemessungs- oder Fertigungsfreigabe.
    pub bestaetigt: bool,
}
impl Linie {
    /// Listenwerte aus der Verlegung des Fachteils übernehmen.
    pub(crate) fn zuschnitt(
        &mut self,
        marke: impl ToString,
        form: &str,
        stahl: &str,
        laenge_mm: Option<f64>,
        kg: Option<f64>,
    ) {
        self.marke = marke.to_string();
        self.form = form.into();
        self.stahl = stahl.trim().into();
        self.laenge_mm = laenge_mm;
        self.kg = kg;
        self.stueck = true;
    }
}
#[derive(Default, Debug)]
pub struct Bild {
    pub eisen: Vec<Linie>,
    pub offen: Vec<String>,
    /// Hinweise mit Kennung des Teils, für die Zuordnung in der Schnittstelle.
    pub(crate) hinweise: Vec<(String, String)>,
    pub(crate) gekuerzt: bool,
    segmente: usize,
    /// Nur übernommene Entwürfe zeigen, keine offene Vorschau.
    pub(crate) uebernommen: bool,
    pub(crate) bestaetigt: bool,
}
impl Bild {
    pub(crate) fn nur_uebernommen() -> Self {
        Self {
            uebernommen: true,
            ..Default::default()
        }
    }
    pub(crate) fn problem(&mut self, teil: &str, hinweis: impl AsRef<str>) {
        if self.hinweise.len() < 4096 {
            self.hinweise.push((teil.into(), hinweis.as_ref().into()))
        }
        if self.offen.len() < 80 {
            self.offen.push(format!("{teil} · {}", hinweis.as_ref()))
        }
    }
    pub(crate) fn stab(
        &mut self,
        teil: &str,
        bereich: Bereich,
        position: String,
        lage: Lage,
        d: f64,
        mut punkte: Vec<P>,
    ) -> Option<&mut Linie> {
        if self.segmente >= 300000 {
            return None;
        }
        punkte.dedup_by(|a, b| a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-10));
        if teil.trim().is_empty()
            || !(1.0..=500.).contains(&d)
            || !(2..=8192).contains(&punkte.len())
            || punkte
                .iter()
                .flatten()
                .any(|x| !x.is_finite() || x.abs() > 1e7)
        {
            self.problem(teil, format!("{position} · Lage oder Durchmesser offen."));
            return None;
        }
        self.aufnehmen(teil, bereich, position, lage, d, punkte)
    }
    /// Stab ohne bekannte Lage im Raum, nur für Auszug und Stahlliste.
    pub(crate) fn ohne_lage(
        &mut self,
        teil: &str,
        bereich: Bereich,
        position: String,
        lage: Lage,
        d: f64,
    ) -> Option<&mut Linie> {
        if !self.uebernommen || self.segmente >= 300000 {
            return None;
        }
        self.aufnehmen(teil, bereich, position, lage, d, vec![])
    }
    fn aufnehmen(
        &mut self,
        teil: &str,
        bereich: Bereich,
        position: String,
        lage: Lage,
        d: f64,
        punkte: Vec<P>,
    ) -> Option<&mut Linie> {
        self.segmente += punkte.len().saturating_sub(1).max(1);
        if self.segmente >= 300000 {
            self.gekuerzt = true;
            self.problem(
                teil,
                "Anzeigegrenze 300.000 Segmente erreicht. Darstellung unvollständig.",
            );
            return None;
        }
        self.eisen.push(Linie {
            partner: None,
            liste: None,
            teil: teil.into(),
            bereich,
            position,
            lage,
            d,
            punkte_m: punkte,
            marke: String::new(),
            form: String::new(),
            stahl: String::new(),
            laenge_mm: None,
            kg: None,
            stueck: false,
            bestaetigt: self.bestaetigt,
        });
        self.eisen.last_mut()
    }
}
impl Stand {
    pub fn bild(&self, p: &Plan, run: &str) -> Bild {
        self.zeichnen(p, run, Bild::default())
    }
    pub(crate) fn zeichnen(&self, p: &Plan, run: &str, mut b: Bild) -> Bild {
        for z in Bereich::ALLE {
            b.bestaetigt = false;
            if self.laeufe(z).iter().any(|x| *x != run) {
                b.problem(
                    z.titel(),
                    "Veralteter Lauf. Bewehrung vor Anzeige neu zuordnen.",
                );
                continue;
            }
            match z {
                Bereich::Traeger => {
                    for t in self.fach.alle() {
                        if let Err(e) = crate::kollision::bild(t, &self.blatt.profil(t), &mut b) {
                            b.problem(&t.quelle.plan.member_id, e)
                        }
                    }
                }
                Bereich::Flaechen => {
                    if let Err(e) = crate::flaechen::plattenanschluss::bild(
                        p,
                        &self.flaechen,
                        &self.plattenanschluesse,
                        &mut b,
                    ) {
                        b.problem("Plattenanschlüsse", e)
                    }
                    for f in &self.flaechen {
                        if let Err(e) = f.bild(&mut b) {
                            b.problem(f.kennung(), e)
                        }
                    }
                }
                Bereich::Stuetzen => {
                    if let Some(v) = &self.stuetzenkorb {
                        v.bild(p, &mut b)
                    }
                }
                Bereich::Fundamente => {
                    if let Some(v) = &self.fundament {
                        v.bild(p, &mut b)
                    }
                }
                Bereich::Pfahlkopf => {
                    if let Some(v) = &self.pfahlkopf {
                        v.bild(p, &mut b)
                    }
                }
                Bereich::Spannstahl => {
                    if let Some(v) = &self.spannstahl {
                        v.bild(p, &mut b)
                    }
                }
                Bereich::Zugband => {
                    if let Some(v) = &self.zugband {
                        v.bild(p, &mut b)
                    }
                }
            }
        }
        b
    }
}
