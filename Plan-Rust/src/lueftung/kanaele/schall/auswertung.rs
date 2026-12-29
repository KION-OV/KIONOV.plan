//! Schallwerte eines Strangs, gelesen aus dem Rechenstand.
use super::aufbau::{wegname, Schallaufbau};
use super::*;
use crate::lueftung::bilanz::{klartext, meldung};
use crate::lueftung::kanaele::aufbau::{pname, sname};
use crate::lueftung::kanaele::auswertung::{Befund, Ort};
use crate::lueftung::kanaele::netz::Lage;
use crate::rechnung::Rechenstand;

#[derive(Clone, Debug, PartialEq)]
pub(in crate::lueftung::kanaele) struct Schallstrecke {
    pub id: u32,
    pub daempfung: Oktaven,
    /// Schallleistung am Ende der Strecke in dB.
    pub leistung: Oktaven,
    pub offen: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub(in crate::lueftung::kanaele) struct Schallpunkt {
    pub id: u32,
    pub name: String,
    /// Raumschlüssel und Raumname.
    pub raum: Option<(String, String)>,
    /// Schallleistung in den Raum in dB.
    pub leistung: Oktaven,
    /// Schallpegel am Hörort in dB.
    pub pegel: Oktaven,
    /// Kennung des Laufs zum Pegel.
    pub lauf: String,
    pub offen: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub(in crate::lueftung::kanaele) struct Schallweg {
    pub nr: u32,
    pub enden: [u32; 2],
    pub differenz: Oktaven,
    pub lauf: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::lueftung::kanaele) struct Schallwerte {
    pub strecken: Vec<Schallstrecke>,
    pub auslaesse: Vec<Schallpunkt>,
    pub wege: Vec<Schallweg>,
    pub befunde: Vec<Befund>,
}
impl Schallwerte {
    pub fn strecke(&self, id: u32) -> Option<&Schallstrecke> {
        self.strecken.iter().find(|z| z.id == id)
    }
    pub fn auslass(&self, id: u32) -> Option<&Schallpunkt> {
        self.auslaesse.iter().find(|z| z.id == id)
    }
}

pub(super) fn lies(stand: &Rechenstand, schritt: &str) -> Oktaven {
    std::array::from_fn(|i| stand.wert(&format!("{schritt}.{}", band(i))))
}
fn lauf(stand: &Rechenstand, schritt: &str) -> String {
    (stand.ergebnisse.get(schritt).and_then(|e| e.gueltig()))
        .map(|l| l.id.chars().take(16).collect())
        .unwrap_or_default()
}
/// Grund für offene Bänder, wenn der Schritt selbst keinen nennt.
pub(super) fn luecke(o: &Oktaven) -> Option<String> {
    luecken(o).map(|b| {
        if o.iter().all(Option::is_none) {
            "Angaben fehlen".into()
        } else {
            format!("offen bei {b}")
        }
    })
}

pub(in crate::lueftung::kanaele) fn lesen(
    lage: &Lage,
    netz: &Kanalnetz,
    a: Schallaufbau,
    stand: &Rechenstand,
    namen: &BTreeMap<String, String>,
) -> Schallwerte {
    let mut out = Schallwerte {
        befunde: a.befunde,
        ..Default::default()
    };
    // Gründe aus dem Rechenkern. Jeder steht einmal am Ort seiner Entstehung.
    let mut grund = |ort: Ort, wo: &str, schritt: &str| {
        let (t, eigen) = meldung(stand, schritt)?;
        let t = klartext(&t, namen);
        if eigen {
            let text = format!("{wo} · {t}");
            out.befunde.push(Befund {
                ort,
                offen: true,
                text,
            });
        }
        Some(t)
    };
    grund(Ort::Strang, &netz.name, "schallgeraet");
    let mut strecken = Vec::new();
    for id in netz.strecken.keys() {
        let (n, wo, ort) = (sname(*id), format!("Strecke {id}"), Ort::Strecke(*id));
        let name = format!("schall_{n}");
        let leistung = lies(stand, &name);
        // Dämpfung und Pegel melden dieselbe Angabe nur einmal.
        let d = grund(ort, &wo, &format!("schalldaempfung_{n}"));
        let l = if d.is_some() {
            None
        } else {
            grund(ort, &wo, &name)
        };
        strecken.push(Schallstrecke {
            id: *id,
            daempfung: lies(stand, &format!("schalldaempfung_{n}")),
            offen: d.or(l).or_else(|| luecke(&leistung)),
            leistung,
        });
    }
    let mut auslaesse = Vec::new();
    for (id, p) in &netz.punkte {
        if p.art != Punktart::Auslass {
            continue;
        }
        let (n, ort) = (pname(*id), Ort::Punkt(*id));
        let schritt = format!("schallpegel_{n}");
        let pegel = lies(stand, &schritt);
        let g = grund(ort, &p.name, &format!("schallauslass_{n}"));
        let g = g.or_else(|| grund(ort, &p.name, &schritt));
        auslaesse.push(Schallpunkt {
            id: *id,
            name: p.name.clone(),
            raum: lage.raum(p).map(|r| (r.key.clone(), r.name.clone())),
            leistung: lies(stand, &format!("schallauslass_{n}")),
            offen: g.or_else(|| luecke(&pegel)),
            pegel,
            lauf: lauf(stand, &schritt),
        });
    }
    let mut wege = Vec::new();
    for (nr, enden) in a.wege {
        let schritt = wegname(nr, enden);
        grund(Ort::Punkt(enden[0]), &format!("Raumpaar {nr}"), &schritt);
        wege.push(Schallweg {
            nr,
            enden,
            differenz: lies(stand, &schritt),
            lauf: lauf(stand, &schritt),
        });
    }
    out.strecken = strecken;
    out.auslaesse = auslaesse;
    out.wege = wege;
    out
}
