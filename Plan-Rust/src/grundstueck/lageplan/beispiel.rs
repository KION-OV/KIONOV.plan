//! LAND-12 · Synthetischer Abnahmefall: Hanghaus mit Zufahrt, Zugang und zwei
//! geplanten Leitungen in einem erfundenen Lage- und Höhenbezug. Die Sollwerte
//! dazu stehen in der Handrechnung. Tests und Prüfbilder lesen denselben Fall.
use super::*;
use crate::aussenleitungen::{beispiel as leitung, Graben, Herkunft, Sparte, Vorgang as Leitungsvorgang, Zustand};
use crate::gelaende::erdarbeit::hanghaus::formen::lageplan::hanghaus;
use crate::vermessung::{Placement, System};

/// Name des Stands, den die Prüfbilder als übergeben zeigen.
pub(crate) const STAND: &str = "Ausführung A";

/// Lage- und Höhenbezug. Projekt-Null liegt auf der Höhe `null`.
pub(crate) fn bezug(null: f64) -> System {
    System {
        crs: "EPSG:25832".into(),
        height: "Übungsbezug H1".into(),
        evidence: "Synthetischer Prüffall".into(),
        placement: Placement { local: [0.; 3], grid: [600_000., 5_200_000., null], angle: 30., scale: 1. },
        ..System::default()
    }
}
/// Hanghaus, dessen Erdgeschoss um `cm` höher liegt.
pub(crate) fn projekt(cm: i16) -> R<(Doc, Book)> {
    let (d, mut b) = hanghaus(cm)?;
    b.coordinates = Some(bezug(b.site.projektnull()));
    // AL-01 mit belegter Sohle, AL-02 ohne Höhe.
    let mut ablauf = leitung::linie(Sparte::Schmutzwasser, Zustand::Geplant, Herkunft::Plan, &[[2., 8.4], [2., 18.]]);
    ablauf.name = "Hausanschluss".into();
    (ablauf.aussen, ablauf.innen) = (Some(0.16), Some(0.15));
    ablauf.punkte[0].hoehe = leitung::sohle(637.9, Herkunft::Plan);
    ablauf.punkte[1].hoehe = leitung::sohle(637.7, Herkunft::Plan);
    ablauf.graben = Some(Graben { breite: 0.8, bettung: 0.1 });
    let mut wasser = leitung::linie(Sparte::Trinkwasser, Zustand::Geplant, Herkunft::Plan, &[[4., 8.4], [4., 18.]]);
    wasser.name = "Trinkwasser".into();
    for angabe in [ablauf, wasser] {
        b.aussenleitungen = Leitungsvorgang::LeitungSetzen { teil: None, angabe }.anwenden(&d, &b)?.leitungen;
    }
    Ok((d, b))
}
/// Der übergebene Stand liegt vor der Anhebung des Erdgeschosses um 10 cm.
pub(crate) fn veraltet() -> R<(Doc, Book)> {
    let (d, b) = projekt(0)?;
    let v = Vorgang::StandFesthalten { name: STAND.into() };
    let (alt, _) = b.site.lageplan.anwenden(&d, &b, &v, "2026-12-29")?;
    let (d, mut b) = projekt(10)?;
    b.site.lageplan = alt;
    Ok((d, b))
}

impl Plan {
    /// Lädt den Abnahmefall für Prüfbilder und Tests.
    pub(crate) fn lageplan_beispiel(&mut self, alt: bool) -> R<()> {
        let (d, b) = if alt { veraltet()? } else { projekt(0)? };
        self.load_project(d, b, "Hanghaus");
        Ok(())
    }
}
