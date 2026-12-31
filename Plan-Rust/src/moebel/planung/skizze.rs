//! Nur die in der Skizze benannten Räume einrichten. Bestandsmöbel und
//! unbeschriftete Nachbarräume sind keine Auftragsziele.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
impl Plan {
    pub(crate) fn skizzenmoebel() -> impl Iterator<Item = &'static str> {
        Family::ALL
            .iter()
            .copied()
            .filter(|&f| f != Family::Joinery)
            .map(|f| f.data().0)
    }
    pub(crate) fn einrichtung_fuer_skizze(
        d: &Doc,
        b: &Book,
        ix: usize,
        punkte: &[Pt],
        stop: &AtomicBool,
    ) -> Result<(Book, Vec<String>), String> {
        let wunsch = punkte.iter().map(|p| (*p, Vec::new())).collect::<Vec<_>>();
        Self::skizze_einrichten(d, b, ix, &wunsch, stop)
    }
    pub(crate) fn skizze_einrichten(
        d: &Doc,
        b: &Book,
        ix: usize,
        punkte: &[(Pt, Vec<String>)],
        stop: &AtomicBool,
    ) -> Result<(Book, Vec<String>), String> {
        if punkte.is_empty() || punkte.len() > 60 {
            return Err("Raumpunkte und Benennung prüfen.".into());
        }
        let mut plan = d.clone();
        let mut buch = b.clone();
        if let Some(h) = &mut buch.house {
            h.switch(&mut plan, ix);
        }
        if buch.index() != ix {
            return Err("Das Geschoss fehlt.".into());
        }
        let raeume = spaces(&plan, &buch);
        let mut gewaehlt = std::collections::BTreeSet::new();
        let mut zeilen = Vec::new();
        let mut items = b.volumes.furniture.clone();
        for (i, (punkt, teile)) in punkte.iter().enumerate() {
            if stop.load(Ordering::Acquire) {
                return Err("Einrichtung abgebrochen.".into());
            }
            let mut passend = raeume.iter().filter(|r| r.contains(*punkt));
            let raum = passend.next().ok_or_else(|| {
                format!(
                    "Raumpunkt {} liegt außerhalb der nutzbaren Fläche. Namen in den Raum ziehen.",
                    i + 1
                )
            })?;
            if passend.next().is_some() || !gewaehlt.insert(&raum.key) {
                return Err(format!(
                    "Raumpunkt {} ist nicht eindeutig. Pro Raum nur einen Namen setzen.",
                    i + 1
                ));
            }
            let nutzung = Use::detect(&raum.info);
            let programm = if teile.is_empty() {
                match raum
                    .info
                    .name
                    .to_lowercase()
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                {
                    "wc" => vec![Toilet, Basin],
                    "abstellraum" | "speisekammer" | "keller" => vec![Shelf, Shelf],
                    "gäste" => vec![Bed, Wardrobe, Night],
                    "ankleide" => vec![Wardrobe, Shelf],
                    "besprechung" => vec![Dining],
                    "atelier" => vec![Desk, Shelf],
                    "wohnküche" => vec![Kitchen, Fridge, Dining, Sofa],
                    _ => vec![],
                }
            } else {
                teile
                    .iter()
                    .map(|name| {
                        Family::ALL
                            .iter()
                            .copied()
                            .find(|&f| f != Family::Joinery && f.data().0 == name.as_str())
                            .ok_or("Das gewählte Möbel ist im Katalog nicht verfügbar.")
                    })
                    .collect::<Result<Vec<_>, _>>()?
            };
            match nutzung {
                Use::Auto if programm.is_empty() => {
                    zeilen.push(format!("{} · Nutzung offen", raum.title()));
                    continue;
                }
                Use::Circulation if !teile.is_empty() => {
                    return Err(format!(
                        "{} ist eine Verkehrsfläche. Möbelauswahl prüfen.",
                        raum.title()
                    ))
                }
                Use::Circulation => {
                    zeilen.push(format!("{} · Verkehrsfläche freihalten", raum.title()));
                    continue;
                }
                _ => {}
            }
            let ergebnis = Self::plan_spaces(
                &plan,
                &buch,
                &mut items,
                None,
                nutzung,
                false,
                true,
                std::slice::from_ref(raum),
                (!programm.is_empty()).then_some(programm.as_slice()),
            )?;
            zeilen.push(format!("{} · {}", raum.title(), ergebnis));
        }
        if stop.load(Ordering::Acquire) {
            return Err("Einrichtung abgebrochen.".into());
        }
        if !items.starts_with(&b.volumes.furniture) {
            return Err("Die bestehende Einrichtung muss erhalten bleiben.".into());
        }
        if let Some(h) = &mut buch.house {
            h.switch(&mut plan, b.index());
        }
        if &plan != d || buch.index() != b.index() {
            return Err("Geschossbezug der Einrichtung prüfen.".into());
        }
        super::super::sanitaer::anschluesse(&mut buch, &items)?;
        buch.volumes.furniture = items;
        buch.volumes.validate()?;
        let fertig = Self::checked_identified(d, b, d, buch)?;
        crate::modellkern::BuildingModel::new(d, &fertig)?;
        Ok((fertig, zeilen))
    }
}
