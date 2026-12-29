//! KOD-05 · Kollisionen und Wartungsräume des eigenen Modells.
//!
//! Drei getrennte Befundarten: Eine Leitung schneidet ein Bauteil, etwas
//! steht im Wartungsbereich, oder ein geforderter Mindestabstand ist nicht
//! eingehalten. Abstände und Wartungsmaße kommen immer mit Quelle vom Nutzer.
//! Fehlt eine Vorgabe, ist sie offen. Es gibt keine stillen Vorgabewerte.
//!
//! Eine geprüfte Ausnahme trägt Begründung, Beleg, Person und Datum. Sie hält
//! den Stand aller beteiligten Bauteile fest und verfällt, sobald sich eines
//! davon ändert. Fremde IFC-Modelle prüft weiterhin KIONOV.coordinate.
use crate::{app::Plan, detail::Book, kern::Doc, kern::Pt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod ansicht;
mod beispiel;
mod dienst;
mod fachauftrag;
pub(crate) mod fenster; // Felder und Spalten: KOD-06
mod pruefung;
#[cfg(test)]
mod tests;

pub(crate) use crate::trinkwasser::Quelle;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Editor;
pub(crate) use pruefung::{pruefen, raum, Art, Befund, Ergebnis, Umfang, Zustand};

type R<T> = Result<T, String>;

/// Gegenstück eines Mindestabstands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Gegen {
    Bauteil,
    Leitung,
}
impl Gegen {
    pub const ALLE: [Self; 2] = [Self::Bauteil, Self::Leitung];
    pub const fn titel(self) -> &'static str {
        match self {
            Self::Bauteil => "zu Bauteilen",
            Self::Leitung => "zu anderen Leitungen",
        }
    }
}

/// Geforderter lichter Abstand eines Leitungsnetzes, gemessen ab dem
/// eingetragenen Außenmaß der Strecke.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mindestabstand {
    pub netz: String,
    pub gegen: Gegen,
    pub mm: f64,
    pub quelle: Quelle,
}

/// Woran ein Wartungsbereich hängt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Ort {
    /// Punkt des Leitungsnetzes. Der Bereich zieht mit ihm um.
    Anschluss(u32),
    /// Freie Stelle. `geschoss` ist die dauerhafte Kennung des Geschosses.
    Frei { geschoss: String, p: Pt },
}

/// Quader, der für Bedienung und Wartung frei bleibt. Maße in m.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wartungsbereich {
    pub name: String,
    /// Wozu der Zugang nötig ist, etwa „Filter wechseln“.
    pub zweck: String,
    pub ort: Ort,
    /// Richtung vom Gerät in den Raum, in Grad im Plan: 0 rechts, 90 unten.
    pub richtung: f64,
    /// Abstand vom Bezugspunkt bis zur Vorderkante des Bereichs. Negativ,
    /// wenn der Bereich schon vor dem Punkt beginnt.
    pub versatz: f64,
    pub breite: f64,
    pub tiefe: f64,
    pub hoehe: f64,
    /// Unterkante über dem Fertigfußboden.
    pub unterkante: f64,
    pub quelle: Quelle,
}

/// Beteiligtes Bauteil mit seinem Stand bei der Prüfung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beteiligt {
    pub schluessel: String,
    pub name: String,
    pub stand: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ausnahme {
    pub begruendung: String,
    pub beleg: Quelle,
    pub person: String,
    pub datum: String,
    pub teile: Vec<Beteiligt>,
}

/// Angaben zur Prüfung im Projekt. Befunde stehen hier nie, sie entstehen aus
/// dem aktuellen Modell.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Pruefangaben {
    /// Höchste vergebene Nummer eines Wartungsbereichs. Sie wird nie erneut
    /// vergeben, sonst träfe eine alte Ausnahme einen neuen Bereich.
    zaehler: u32,
    pub abstaende: Vec<Mindestabstand>,
    pub bereiche: BTreeMap<u32, Wartungsbereich>,
    /// Schlüssel des Befunds → Ausnahme.
    pub ausnahmen: BTreeMap<String, Ausnahme>,
}

fn text_ok(t: &str, max: usize) -> bool {
    !t.trim().is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control)
}
fn quelle_ok(q: &Quelle, was: &str) -> R<()> {
    if !text_ok(&q.titel, 80) || !text_ok(&q.stand, 40) {
        return Err(format!("{was}: Quelle und deren Stand angeben."));
    }
    if !q.fundstelle.is_empty() && !text_ok(&q.fundstelle, 60) {
        return Err(format!("{was}: Fundstelle prüfen."));
    }
    Ok(())
}
/// Bezeichnung eines Netzes, `None` bei unbekannter Kennung.
pub(crate) fn netztitel(netz: &str) -> Option<&'static str> {
    crate::netze::gesamt::netze().into_iter().find(|n| n.0 == netz).map(|n| n.1)
}

impl Mindestabstand {
    fn pruefe(&self) -> R<()> {
        let titel = netztitel(&self.netz).ok_or("Dieses Leitungsnetz gibt es nicht.")?;
        if !(self.mm > 0. && self.mm <= 5000.) {
            return Err(format!("Mindestabstand {titel}: zwischen 0 und 5000 mm eingeben. Ohne Vorgabe den Eintrag weglassen."));
        }
        quelle_ok(&self.quelle, &format!("Mindestabstand {titel}"))
    }
    pub fn titel(&self) -> String {
        format!("{} {}", netztitel(&self.netz).unwrap_or("Leitung"), self.gegen.titel())
    }
}
impl Wartungsbereich {
    fn pruefe(&self) -> R<()> {
        if !text_ok(&self.name, 60) || !text_ok(&self.zweck, 120) {
            return Err("Wartungsbereich: Name und Zweck angeben.".into());
        }
        let name = &self.name;
        let masse = [("Breite", self.breite), ("Tiefe", self.tiefe), ("Höhe", self.hoehe)];
        for (was, v) in masse {
            if !(0.05..=20.).contains(&v) {
                return Err(format!("{name}: {was} zwischen 0,05 und 20 m angeben."));
            }
        }
        if !self.richtung.is_finite() || self.richtung.abs() > 360. {
            return Err(format!("{name}: Richtung zwischen −360 und 360 Grad angeben."));
        }
        if !(-20.0..=20.).contains(&self.versatz) || !(-5.0..=50.).contains(&self.unterkante) {
            return Err(format!("{name}: Versatz und Unterkante prüfen."));
        }
        if let Ort::Frei { geschoss, p } = &self.ort {
            if geschoss.is_empty() || geschoss.len() > 128 || ![p.x, p.y].iter().all(|v| v.abs() <= 100_000.) {
                return Err(format!("{name}: Stelle im Plan prüfen."));
            }
        }
        quelle_ok(&self.quelle, name)
    }
}
impl Ausnahme {
    fn pruefe(&self) -> R<()> {
        if !text_ok(&self.begruendung, 400) {
            return Err("Ausnahme: Begründung angeben.".into());
        }
        if !text_ok(&self.person, 80) {
            return Err("Ausnahme: Name der prüfenden Person angeben.".into());
        }
        if !crate::ausgabe::date_ok(&self.datum) {
            return Err("Ausnahme: Datum als JJJJ-MM-TT angeben.".into());
        }
        quelle_ok(&self.beleg, "Beleg der Ausnahme")
    }
}

/// Kennung eines Wartungsbereichs, etwa „WB-01“.
pub(crate) fn kennung(id: u32) -> String {
    format!("WB-{id:02}")
}

impl Pruefangaben {
    pub fn leer(&self) -> bool {
        *self == Self::default()
    }
    pub fn pruefe(&self) -> R<()> {
        if self.abstaende.len() > 100 || self.bereiche.len() > 5000 || self.ausnahmen.len() > 20_000 {
            return Err("Zu viele Angaben zur Kollisionsprüfung.".into());
        }
        for (i, a) in self.abstaende.iter().enumerate() {
            a.pruefe()?;
            if self.abstaende[..i].iter().any(|b| b.netz == a.netz && b.gegen == a.gegen) {
                return Err(format!("Mindestabstand {} ist doppelt.", a.titel()));
            }
        }
        for (id, b) in &self.bereiche {
            if *id == 0 || *id > self.zaehler {
                return Err(format!("Nummer von {} prüfen.", kennung(*id)));
            }
            b.pruefe()?;
        }
        for (schluessel, a) in &self.ausnahmen {
            let teile_ok = (2..=4).contains(&a.teile.len()) && a.teile.iter().all(|t| !t.stand.is_empty() && t.name.len() <= 512);
            if schluessel.is_empty() || schluessel.len() > 512 || !teile_ok {
                return Err("Eine Ausnahme der Kollisionsprüfung ist unvollständig.".into());
            }
            a.pruefe()?;
        }
        Ok(())
    }
    pub fn abstand(&self, netz: &str, gegen: Gegen) -> Option<&Mindestabstand> {
        self.abstaende.iter().find(|a| a.netz == netz && a.gegen == gegen)
    }
}

/// Fachoperation. Oberfläche und Agent senden dieselbe. Ein Vorgang ist ein
/// Schritt im Änderungsverlauf.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Legt einen Mindestabstand fest oder ersetzt ihn.
    AbstandSetzen { netz: String, gegen: Gegen, mm: f64, quelle: Quelle },
    AbstandEntfernen { netz: String, gegen: Gegen },
    /// Ohne `bereich` entsteht ein neuer.
    BereichSetzen {
        #[serde(default)]
        bereich: Option<u32>,
        angabe: Wartungsbereich,
    },
    BereichEntfernen { bereich: u32 },
    /// Trägt eine geprüfte Ausnahme zu einem bestehenden Befund ein.
    AusnahmeEintragen { befund: String, begruendung: String, beleg: Quelle, person: String, datum: String },
    AusnahmeEntfernen { befund: String },
}

/// Neuer Stand der Angaben und Text für den Verlauf.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Folge {
    pub angaben: Pruefangaben,
    pub text: String,
}

impl Vorgang {
    /// Rechnet die Änderung, ohne sie zu übernehmen.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<Folge> {
        let mut neu = book.kollisionen.clone();
        let text = match self {
            Self::AbstandSetzen { netz, gegen, mm, quelle } => {
                let a = Mindestabstand { netz: netz.clone(), gegen: *gegen, mm: *mm, quelle: quelle.clone() };
                a.pruefe()?;
                let text = format!("Mindestabstand {} · {} mm", a.titel(), zahl(*mm));
                match neu.abstaende.iter_mut().find(|b| b.netz == a.netz && b.gegen == a.gegen) {
                    Some(alt) => *alt = a,
                    None => neu.abstaende.push(a),
                }
                text
            }
            Self::AbstandEntfernen { netz, gegen } => {
                let i = neu.abstaende.iter().position(|a| a.netz == *netz && a.gegen == *gegen);
                let a = neu.abstaende.remove(i.ok_or("Diesen Mindestabstand gibt es nicht.")?);
                format!("Mindestabstand {} entfernt", a.titel())
            }
            Self::BereichSetzen { bereich, angabe } => {
                angabe.pruefe()?;
                raum(angabe, book)?;
                let id = match bereich {
                    Some(id) if neu.bereiche.contains_key(id) => *id,
                    Some(id) => return Err(format!("{} gibt es nicht.", kennung(*id))),
                    None => {
                        neu.zaehler += 1;
                        neu.zaehler
                    }
                };
                neu.bereiche.insert(id, angabe.clone());
                format!("{} · {}", kennung(id), angabe.name.trim())
            }
            Self::BereichEntfernen { bereich } => {
                let alt = neu.bereiche.remove(bereich).ok_or_else(|| format!("{} gibt es nicht.", kennung(*bereich)))?;
                // Ausnahmen zu diesem Bereich haben keinen Gegenstand mehr.
                let davon = format!("{}/{bereich}/", Art::Wartung.kennung());
                neu.ausnahmen.retain(|k, _| !k.starts_with(&davon));
                format!("{} · {} entfernt", kennung(*bereich), alt.name)
            }
            Self::AusnahmeEintragen { befund, begruendung, beleg, person, datum } => {
                let b = befund_finden(befund, doc, book)?;
                let a = Ausnahme {
                    begruendung: begruendung.trim().into(),
                    beleg: beleg.clone(),
                    person: person.trim().into(),
                    datum: datum.trim().into(),
                    teile: pruefung::beteiligte(&b, doc, book)?,
                };
                a.pruefe()?;
                neu.ausnahmen.insert(b.schluessel, a);
                format!("Ausnahme eingetragen · {}", b.titel)
            }
            Self::AusnahmeEntfernen { befund } => {
                neu.ausnahmen.remove(befund).ok_or("Zu diesem Befund gibt es keine Ausnahme.")?;
                "Ausnahme entfernt".into()
            }
        };
        neu.pruefe()?;
        if neu == book.kollisionen {
            return Err("Die Angaben sind unverändert.".into());
        }
        Ok(Folge { angaben: neu, text })
    }

    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let f = self.anwenden(&p.doc, &p.book)?;
        let mut book = p.book.clone();
        book.kollisionen = f.angaben;
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{}. Strg+Z nimmt es zurück.", f.text), false);
        Ok(f.text)
    }
}

/// Rechnet nur die Strecke oder den Bereich des Befunds neu.
pub(crate) fn befund_finden(schluessel: &str, doc: &Doc, book: &Book) -> R<Befund> {
    let umfang = Umfang::aus(schluessel).ok_or("Diesen Befund gibt es nicht.")?;
    let e = pruefen(doc, book, umfang, &Default::default()).ok_or("Die Prüfung ist abgebrochen.")?;
    let gefunden = e.befunde.into_iter().find(|b| b.schluessel == schluessel);
    gefunden.ok_or_else(|| "Diesen Befund gibt es im aktuellen Modell nicht mehr.".into())
}

/// Höchstens eine Nachkommastelle, mit Komma.
fn zahl(v: f64) -> String {
    let r = (v * 10.).round() / 10. + 0.;
    format!("{r}").replace('.', ",").replace('-', "−")
}
