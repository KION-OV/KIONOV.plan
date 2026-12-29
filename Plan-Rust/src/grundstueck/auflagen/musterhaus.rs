//! LAND-14 · Erfundener Prüffall: Haus mit Satteldach und einem Keller, der
//! über die Grenze reicht. Alle Vorgaben sind frei erfunden und gelten
//! nirgends. Die Rechnung dazu steht in `Test/LAND-14/Handrechnung.md`.
use super::super::beispiel::{feld, grundstueck, regelwerk, standort, xy, PLAN, PROFIL, STAND};
use super::*;
use crate::app::Plan;
use crate::baukoerper::{dach, Body, Kind};
use crate::gebaeude::House;
use crate::kern::{Doc, Item, Kind as Bauteil};
use crate::regelwerk::Regelwerk;
use crate::wegsuche::grenzwert::Angabe;

pub(crate) const KELLER: &str = "Keller mit Tiefgarage";

fn angabe(wert: f64, abschnitt: &str) -> Angabe {
    Angabe { wert, fundstelle: format!("Erfundene Ortsregel, Abschnitt {abschnitt}"), stand: "2026".into(), profil: PROFIL.into() }
}
/// Ansatz aus der erfundenen Ortsregel.
pub(crate) fn ansatz(r: &Regelwerk, wert: f64) -> R<Ansatz> {
    Ansatz::binden(&angabe(wert, "7"), r)
}

pub(crate) fn auflagen(r: &Regelwerk) -> R<Vec<Auflage>> {
    let wert = |w: f64, abschnitt: &str| angabe(w, abschnitt).binden(r).map(Some);
    let saetze = |liste: &[(Posten, f64)]| liste.iter().map(|&(p, w)| Ok((p, ansatz(r, w)?))).collect::<R<BTreeMap<_, _>>>();
    let herkunft = || Some(Herkunft { dokument: PLAN.into(), stand: STAND.into() });
    let grundlage = Some(Bindung::an(r, PROFIL)?); // EUR-08
    let neu = |name: &str, art: Art| Auflage { grundlage: grundlage.clone().filter(|_| art.verlauf() != Verlauf::Keiner), ..Auflage::neu(name, art) };
    Ok(vec![
        Auflage {
            wert: wert(0.8, "7.1")?,
            mindest: wert(2.5, "7.1")?,
            bezug: Some(Gelaendebezug::TiefsterPunkt),
            ansaetze: saetze(&[(Posten::Traufe, 0.3), (Posten::Giebel, 0.5), (Posten::Neigung, 50.), (Posten::Ecken, 1.)])?,
            giebelform: Some(Giebelform::Verlauf),
            ..neu("Abstandsfläche", Art::Abstandsflaeche)
        },
        Auflage { wert: wert(3.25, "7.2")?, ansaetze: saetze(&[(Posten::Unten, 1.)])?, ..neu("Grenzabstand", Art::Grenzabstand) },
        Auflage { verlauf: feld([3., 33.], [3., 22.]), geschlossen: true, herkunft: herkunft(), ansaetze: saetze(&[(Posten::Unten, 1.)])?, ..neu("Baugrenze", Art::Baugrenze) },
        Auflage {
            verlauf: vec![xy(19., 0.), xy(19., 29.)],
            herkunft: herkunft(),
            wert: wert(1.75, "7.4")?,
            ansaetze: saetze(&[(Posten::Unten, 1.25)])?,
            ..neu("Schutzstreifen Leitung", Art::Schutzstreifen)
        },
        Auflage { wert: wert(8.5, "7.5")?, bezug: Some(Gelaendebezug::Eckenmittel), ..neu("Gebäudehöhe", Art::Hoehe) },
        Auflage { wert: wert(0.07, "7.6")?, ansaetze: saetze(&[(Posten::Ueberstand, 0.6), (Posten::Unten, 0.5)])?, ..neu("Grundflächenzahl", Art::Grundflaechenzahl) },
        Auflage { wert: wert(0.14, "7.7")?, ansaetze: saetze(&[(Posten::Unten, 0.4)])?, ..neu("Geschossflächenzahl", Art::Geschossflaechenzahl) },
    ])
}

/// Wände mit 10 × 8 m Außenflucht, Ost 4 bis 14 und Nord 4 bis 12. Norden ist
/// in der Zeichnung −Y.
pub(crate) fn waende() -> Doc {
    let e = [(4.18, -11.82), (13.82, -11.82), (13.82, -4.18), (4.18, -4.18)].map(|(x, y)| Pt::new(x, y));
    let mut d = Doc::default();
    for i in 0..4 {
        d.items.push(Item { id: i as u32 + 1, kind: Bauteil::Wall, a: e[i], b: e[(i + 1) % 4], thick: 0.36, height: 3., ..Item::default() });
    }
    d
}

impl Plan {
    /// Lädt den Prüffall in ein leeres Projekt.
    pub(crate) fn abstandsflaechen_beispiel(&mut self, form: dach::Form, neigung: f64) -> R<()> {
        self.abstandsflaechen_beispiel_mit(form, neigung, Default::default())
    }
    /// Derselbe Prüffall mit eigenen Maßen der Dachform.
    pub(crate) fn abstandsflaechen_beispiel_mit(&mut self, form: dach::Form, neigung: f64, masse: dach::Formmasse) -> R<()> {
        let r = regelwerk();
        let mut g = grundstueck()?;
        for a in auflagen(&r)? {
            g.anwenden(Schritt::Auflagen(Vorgang::Auflage(a)))?;
        }
        let doc = waende();
        let mut b = self.book.clone();
        b.house = Some(House::new(&doc)?);
        b.site = standort(2.)?;
        b.site.grundstueck = Some(Box::new(g));
        b.regelwerk = r;
        let ring = [(-1.5, -11.), (18., -11.), (18., -5.), (-1.5, -5.)].map(|(x, y)| Pt::new(x, y)).to_vec();
        let keller = Body { label: KELLER.into(), z: -3.3, clear: 2.4, ..Body::new(Kind::Basement, ring, &b) };
        b.volumes.bodies.push(keller);
        self.try_commit_all(doc, b, false)?;
        let mut v = dach::vorgabe(self, form);
        (v.neigung, v.traufe, v.ueberstand, v.masse) = (neigung, 3.6, 0.5, masse);
        self.dach_aus_gebaeude(Pt::new(9., -8.), &v).map(|_| ())
    }
}
