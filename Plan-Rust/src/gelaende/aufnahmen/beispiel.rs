//! LAND-01 · Synthetischer Prüffall aus `Test/LAND-01/Aufnahmen`. Die
//! Sollwerte stehen in `Test/LAND-01/Handrechnung.md`.
use super::*;
use crate::grundstueck::Grundstueck;
use sha2::{Digest, Sha256};

pub(crate) const TACHYMETER: &str = include_str!("../../../Test/LAND-01/Aufnahmen/Tachymeter.csv");
pub(crate) const GNSS: &str = include_str!("../../../Test/LAND-01/Aufnahmen/GNSS.csv");
#[cfg(test)]
pub(crate) const FESTPUNKTE: &str = include_str!("../../../Test/LAND-01/Aufnahmen/Festpunkte.csv");
/// Lokaler Nullpunkt des Grundstücks im Gitter.
pub(crate) const URSPRUNG: XY = [675_010., 5_151_020.];

pub(crate) fn aufnahme(name: &str, inhalt: &str) -> R<Aufnahme> {
    let mut q = lesen::text("csv", inhalt, None)?;
    q.datei = format!("{name}.csv");
    q.pruefsumme = Sha256::digest(inhalt).iter().map(|b| format!("{b:02x}")).collect();
    let mut a = Aufnahme::neu(name, q);
    if name == "Festpunkte" {
        a.zuordnung.art = Art::Festpunkte;
    }
    Ok(a)
}
/// GNSS-Datei mit den beiden Fehlern des Prüffalls.
pub(crate) fn gnss_fehlerhaft(tauschen: bool, versatz: f64) -> String {
    let zeilen = GNSS.lines().map(|z| {
        let mut v: Vec<String> = z.split(';').map(str::to_owned).collect();
        if v.len() == 7 && !z.starts_with("Punkt") {
            if tauschen {
                v.swap(1, 2);
            }
            v[3] = format!("{:.3}", v[3].parse::<f64>().unwrap_or(f64::NAN) + versatz);
        }
        v.join(";")
    });
    zeilen.collect::<Vec<_>>().join("\n")
}
/// Grundstück mit Lage und zwei unabhängigen Aufnahmen.
pub(crate) fn standort(fehler: bool) -> R<Site> {
    let mut g = Grundstueck::neu(Bezug::Utm32)?;
    g.lage = Some(Lage { ursprung: URSPRUNG, drehung: 0. });
    let gnss = if fehler { gnss_fehlerhaft(true, 0.3) } else { GNSS.into() };
    let site = Site {
        grundstueck: Some(Box::new(g)),
        aufnahmen: Aufnahmen { liste: vec![aufnahme("Tachymeter", TACHYMETER)?, aufnahme("GNSS", &gnss)?], uebernommen: None },
        ..Site::default()
    };
    site.validate()?;
    Ok(site)
}
impl Plan {
    /// Prüffall für die Fensterprobe, ohne Gebäude.
    pub(crate) fn aufnahmen_beispiel(&mut self, fehler: bool) -> R<()> {
        let b = Book { site: standort(fehler)?, ..Book::default() };
        self.load_project(Doc::default(), b, "Aufnahmen");
        Ok(())
    }
}
