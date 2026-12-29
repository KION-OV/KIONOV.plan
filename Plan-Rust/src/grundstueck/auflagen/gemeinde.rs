//! EUR-08 · Erfundener Prüffall mit zwei Häusern auf zwei Flurstücken und fünf
//! Grundlagen. Gemeinde, Vorschriften, Bescheid und Zahlen sind frei erfunden
//! und gelten nirgends. Die Rechnung steht in `Test/EUR-08/Handrechnung.md`.
use super::super::beispiel::grundstueck;
use super::*;
use crate::app::Plan;
use crate::gelaende::{hauslagen::Studie, Site};
use crate::regelwerk::grundlage::{Geltung, Grundlage, Grundlagenart};
use crate::regelwerk::{Gebiet, Projektbezug, Pruefvermerk, Regelwerk, Verantwortlich};
use crate::wegsuche::grenzwert::Angabe;

pub(crate) const HAUS_WEST: &str = "Haus West";
pub(crate) const HAUS_OST: &str = "Haus Ost";
pub(crate) const WEST: &str = "201/1";
pub(crate) const OST: &str = "201/2";

fn grundlage(art: Grundlagenart, titel: &str, [stelle, fundstelle]: [&str; 2], [ausgabe, ab]: [&str; 2], flurstueck: &str) -> Grundlage {
    Grundlage {
        art,
        titel: titel.into(),
        stelle: stelle.into(),
        fundstelle: fundstelle.into(),
        ausgabe: ausgabe.into(),
        gueltig_ab: ab.into(),
        geltung: if flurstueck.is_empty() { art.geltung() } else { Geltung::Flurstueck },
        flurstueck: flurstueck.into(),
        verantwortlich: Verantwortlich { name: "Beispielperson".into(), rolle: "Fachplanung".into() },
        ..Default::default()
    }
}
/// Die fünf erfundenen Grundlagen der Handrechnung.
pub(crate) fn grundlagen() -> [Grundlage; 5] {
    use Grundlagenart as A;
    [
        grundlage(A::Bauordnung, "Musterbauordnung", ["Musterland", "Mustergesetzblatt, Nummer 1"], ["2026", "2026-01-01"], ""),
        grundlage(A::Bebauungsplan, "Bebauungsplan Musterfeld", ["Gemeinde Musterdorf", "Bauamt, Musterakte B-3"], ["2026-03", "2026-03-01"], ""),
        grundlage(A::Grenzen, "Katasterauszug Musterdorf", ["Musterkataster", "Auszug 4711"], ["2026-11", "2026-11-03"], ""),
        grundlage(A::Auflage, "Leitungsrecht Mustertrasse", ["Musterwerke", "Urkunde 12"], ["2020", "2020-05-04"], OST),
        grundlage(A::Bescheid, "Bescheid M-17", ["Gemeinde Musterdorf", "Aktenzeichen M-17"], ["2026-11", "2026-11-20"], WEST),
    ]
}
/// Regelwerk mit den fünf Grundlagen. `beispiel` kennzeichnet sie als
/// erfunden, damit ist keine Freigabe möglich.
pub(crate) fn regelwerk(beispiel: bool) -> R<Regelwerk> {
    let ort = Gebiet { land: "XA".into(), region: "Musterland".into(), gemeinde: "Musterdorf".into(), ..Default::default() };
    let mut r = Regelwerk { bezug: Projektbezug { gebiet: ort, stichtag: "2026-12-01".into() }, ..Default::default() };
    for g in grundlagen() {
        for v in g.vorgaenge(&r)? {
            r = v.anwenden(&r)?.0;
        }
    }
    for p in &mut r.profile {
        p.beispiel = beispiel;
        p.pruefung = Some(Pruefvermerk { person: "Beispielperson".into(), datum: "2026-11-25".into(), faelle: "Handrechnung EUR-08".into(), inhalt: p.inhalt() });
    }
    Ok(r)
}
/// Kennung der gewählten Grundlage dieser Art.
pub(crate) fn kennung(r: &Regelwerk, art: Grundlagenart) -> R<String> {
    r.auswahl_profile().into_iter().find(|p| p.art == Some(art)).map(|p| p.kennung).ok_or_else(|| format!("{} fehlt.", art.titel()))
}

pub(crate) fn auflagen(r: &Regelwerk) -> R<Vec<Auflage>> {
    let angabe = |wert: f64, art: Grundlagenart, stelle: &str| -> R<Angabe> {
        let profil = kennung(r, art)?;
        let stand = r.auswahl.get(&profil).cloned().unwrap_or_default();
        Ok(Angabe { wert, fundstelle: stelle.into(), stand, profil })
    };
    let ordnung = |wert, stelle: &str| angabe(wert, Grundlagenart::Bauordnung, stelle);
    let plan = |wert| angabe(wert, Grundlagenart::Bebauungsplan, "Blatt 2")?.binden(r).map(Some);
    Ok(vec![
        Auflage { wert: Some(ordnung(3.25, "Abschnitt 5")?.binden(r)?), ..Auflage::neu("Grenzabstand", Art::Grenzabstand) },
        Auflage {
            wert: Some(ordnung(0.5, "Abschnitt 6")?.binden(r)?),
            mindest: Some(ordnung(3., "Abschnitt 6")?.binden(r)?),
            bezug: Some(Gelaendebezug::TiefsterPunkt),
            ansaetze: [(Posten::Ecken, Ansatz::binden(&ordnung(0., "Abschnitt 6")?, r)?)].into(),
            ..Auflage::neu("Abstandsfläche", Art::Abstandsflaeche)
        },
        Auflage { wert: plan(6.5)?, bezug: Some(Gelaendebezug::Eckenmittel), ..Auflage::neu("Gebäudehöhe", Art::Hoehe) },
        Auflage { wert: plan(0.08)?, ..Auflage::neu("Grundflächenzahl", Art::Grundflaechenzahl) },
    ])
}
/// Die Ausnahme nach Bescheid M-17, nur für 201/1.
pub(crate) fn ausnahme(r: &Regelwerk, auflage: &str, wert: f64, hauslage: &str, flurstueck: &str) -> R<Ausnahme> {
    Ok(Ausnahme {
        auflage: auflage.into(),
        hauslage: hauslage.into(),
        unten: false,
        wert: Some(wert),
        angaben: regelwerk::Ausnahme { gegenstand: format!("{auflage} · {hauslage}"), begruendung: "Erfundener schmaler Zuschnitt".into(), beleg: "Bescheid M-17 vom 2026-11-20".into() },
        flurstuecke: vec![flurstueck.into()],
        entscheidung: Some(Entscheidung {
            ergebnis: Ergebnis::Erteilt,
            durch: "Gemeinde Musterdorf".into(),
            datum: "2026-11-20".into(),
            bescheid: Some(Bindung::an(r, &kennung(r, Grundlagenart::Bescheid)?)?),
        }),
    })
}

/// Schiefe Ebene mit beiden Häusern. Norden ist in der Zeichnung −Y.
fn standort() -> R<Site> {
    let rand = [(-25., 10.), (60., 10.), (60., -65.), (-25., -65.)].map(|(x, y)| (Pt::new(x, y), 100. + 0.05 * x));
    let haus = |name: &str, x: f64| Studie {
        name: name.into(),
        ring: [Pt::new(x, -16.), Pt::new(x + 6., -16.), Pt::new(x + 6., -8.), Pt::new(x, -8.)],
        geschosse: 2,
        geschosshoehe: 3.,
        fuss: 100.5,
    };
    Site::beispielstudie("Erfundene schiefe Ebene", &rand, vec![haus(HAUS_WEST, 2.), haus(HAUS_OST, 26.)])
}

impl Plan {
    /// Lädt den Prüffall in ein leeres Projekt. Das Baugrundstück ist 201/1.
    pub(crate) fn gemeinde_beispiel(&mut self, beispiel: bool) -> R<()> {
        let r = regelwerk(beispiel)?;
        let mut g = grundstueck()?;
        let grenzen = grundlagen::grenzen_binden(&r, &kennung(&r, Grundlagenart::Grenzen)?)?;
        let mut schritte = vec![Vorgang::Baugrundstueck(vec![WEST.into()]), Vorgang::Grenzen(Some(grenzen))];
        schritte.extend(auflagen(&r)?.into_iter().map(Vorgang::Auflage));
        for (auflage, wert) in [("Grenzabstand", 2.), ("Abstandsfläche", 10.)] {
            schritte.push(Vorgang::Ausnahme(ausnahme(&r, auflage, wert, HAUS_WEST, WEST)?));
        }
        for v in schritte {
            g.anwenden(Schritt::Auflagen(v))?;
        }
        let mut b = self.book.clone();
        b.site = standort()?;
        b.site.grundstueck = Some(Box::new(g));
        b.regelwerk = r;
        self.try_commit_all(self.doc.clone(), b, false)
    }
}
