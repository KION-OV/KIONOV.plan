//! PLN-19 · Installationspläne 1:50, je Geschoss ein Blatt für Elektro,
//! Sanitär, Heizung und Lüftung.
//!
//! | Modul | Aufgabe |
//! |---|---|
//! | [`daten`] | Punkte, Leitungen und Listen aus den Fachmodulen |
//! | [`einmessung`] | Maße ab der Rohbaukante |
//! | [`symbole`] | Zeichen und Linien der Gewerke |
//! | [`blatt`] | Zeichnung mit Stückliste, dazu Legende und Maße für den Blattaufbau |
//! | [`beispiel`] | Angaben zum Beispielnetz für Prüffälle und Prüfbilder |
use crate::ausgabe::Meta;
use crate::detail::Book;
use crate::kern::Doc;
use crate::planbuch::blattarten::{Angebot, Blattart, Vorlage, Zeichnung};

pub(crate) mod beispiel;
pub(crate) mod blatt;
pub(crate) mod daten;
pub(crate) mod einmessung;
mod symbole;
#[cfg(test)]
mod tests;
use daten::Gewerk;

pub(crate) static ELEKTRO: Blattart = Blattart {
    name: "installation_elektro",
    kuerzel: "E",
    massstaebe: &[50],
    titel: |m, b, o| titel(m, b, o, Gewerk::Elektro),
    angebot: |d, b| angebot(d, b, Gewerk::Elektro),
    zeichnen: |v| zeichnen(v, Gewerk::Elektro),
    ausfuehrung: true,
};
pub(crate) static SANITAER: Blattart = Blattart {
    name: "installation_sanitaer",
    kuerzel: "SA",
    massstaebe: &[50],
    titel: |m, b, o| titel(m, b, o, Gewerk::Sanitaer),
    angebot: |d, b| angebot(d, b, Gewerk::Sanitaer),
    zeichnen: |v| zeichnen(v, Gewerk::Sanitaer),
    ausfuehrung: true,
};
pub(crate) static HEIZUNG: Blattart = Blattart {
    name: "installation_heizung",
    kuerzel: "H",
    massstaebe: &[50],
    titel: |m, b, o| titel(m, b, o, Gewerk::Heizung),
    angebot: |d, b| angebot(d, b, Gewerk::Heizung),
    zeichnen: |v| zeichnen(v, Gewerk::Heizung),
    ausfuehrung: true,
};
pub(crate) static LUEFTUNG: Blattart = Blattart {
    name: "installation_lueftung",
    kuerzel: "RL",
    massstaebe: &[50],
    titel: |m, b, o| titel(m, b, o, Gewerk::Lueftung),
    angebot: |d, b| angebot(d, b, Gewerk::Lueftung),
    zeichnen: |v| zeichnen(v, Gewerk::Lueftung),
    ausfuehrung: true,
};

pub(crate) fn kennung(b: &Book, ix: usize) -> String {
    b.identity.key(&format!("storey/{ix}"))
}
/// Geschoss zur dauerhaften Kennung.
fn ebene(b: &Book, objekt: &str) -> Option<usize> {
    (0..b.house.as_ref().map_or(1, |h| h.levels.len())).find(|&ix| kennung(b, ix) == objekt)
}
fn titel(m: &Meta, b: &Book, objekt: &str, g: Gewerk) -> String {
    let art = match g {
        Gewerk::Elektro => m.t("Elektroinstallation", "Impianto elettrico", "Electrical installation", "Installation électrique"),
        Gewerk::Sanitaer => m.t("Sanitärinstallation", "Impianto idrosanitario", "Plumbing installation", "Installation sanitaire"),
        Gewerk::Heizung => m.t("Heizungsinstallation", "Impianto di riscaldamento", "Heating installation", "Installation de chauffage"),
        Gewerk::Lueftung => m.t("Lüftungsinstallation", "Impianto di ventilazione", "Ventilation installation", "Installation de ventilation"),
    };
    match ebene(b, objekt) {
        Some(ix) => format!("{art} · {}", b.level_label(ix, m.lang, true)),
        None => art.into(),
    }
}
/// Nicht im Plansatz enthalten, damit bestehende Projekte gleich bleiben.
fn angebot(d: &Doc, b: &Book, g: Gewerk) -> Vec<Angebot> {
    daten::vorhanden(d, b, g).into_iter().map(|ix| Angebot { objekt: kennung(b, ix), massstab: 50, im_satz: false }).collect()
}
fn zeichnen(v: &Vorlage<'_>, g: Gewerk) -> Result<Zeichnung, String> {
    let ix = ebene(v.book, v.objekt).ok_or("Das Geschoss ist nicht mehr vorhanden.")?;
    let b = blatt::zeichnen(v, ix, g)?;
    Ok(Zeichnung { bild: b.bild, verweise: Vec::new(), offen: b.offen, angaben: b.angaben })
}
