//! SAN-05 · Sohlhöhen, Mindestgefälle, Kanalanschluss, Rückstau, Überdeckung
//! und Lage zur Decke. Alle Höhen gelten im Höhensystem des Leitungsnetzes.
//!
//! | Schritt | Rechnung |
//! |---|---|
//! | `sohle_<Strecke>` | Sohle an beiden Enden, Vergleich mit dem Mindestgefälle |
//! | `anschluss_<Strecke>` | Höhe der Leitungssohle über der Kanalsohle |
//! | `rueckstau_<Punkt>` | Höhe des Gegenstands über der Rückstauebene |
//! | `deckung_<Strecke>` | Überdeckung erdverlegter Leitungen |
//! | `decke_<Strecke>` | größtes Maß, um das eine Leitung in einer Decke liegt |
//!
//! Leitungen gegen Wände, Unterzüge und andere Gewerke prüft
//! KIONOV.coordinate.
use super::auswertung::{eintrag, Leitung};
use super::*;
use crate::rechnung::{Ausgabe, Rechenmodell, Verfahren, Werte};
use crate::trinkwasser::block::{merke_angaben, merke_mass, pflicht, vor, Meldung, Stufe};
use crate::trinkwasser::zahl;

const REGEL: (&str, &str) = (
    "KIONOV.plan Sohlhöhen · gerade Leitungen zwischen den Netzpunkten",
    "kionov.sohlhoehen.v1",
);
const SOHLE: (&str, u32) = ("Sohlhöhen und Mindestgefälle", 1);
const ANSCHLUSS: (&str, u32) = ("Höhe über der Kanalsohle", 1);
const RUECKSTAU: (&str, u32) = ("Höhe über der Rückstauebene", 1);
const DECKUNG: (&str, u32) = ("Überdeckung im Erdreich", 1);
const DECKE: (&str, u32) = ("Leitung in der Decke", 1);

pub(super) const VERFAHREN: [Verfahren; 5] = [
    eintrag(SOHLE, sohle),
    eintrag(ANSCHLUSS, anschluss),
    eintrag(RUECKSTAU, rueckstau),
    eintrag(DECKUNG, deckung),
    eintrag(DECKE, decke),
];

/// Geschossdecke oder Bodenplatte unter einem Geschoss, von der Unterseite
/// der Rohdecke bis zum fertigen Fußboden.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Decke {
    pub geschoss: String,
    pub unten: f64,
    pub oben: f64,
}
pub(super) fn decken(b: &Book) -> Vec<Decke> {
    let Some(h) = &b.house else {
        return vec![];
    };
    let mut out = Vec::new();
    for (i, l) in h.levels.iter().enumerate() {
        let oben = h.z(i);
        out.push(Decke {
            geschoss: b.level_name(i),
            unten: oben - l.plate.depth(),
            oben,
        });
    }
    out
}

/// Nummer hinter dem ersten Schrägstrich nach `anfang`.
fn nummer(w: &Werte, anfang: &str) -> R<String> {
    w.schluessel()
        .find_map(|k| Some(k.strip_prefix(anfang)?.split_once('/')?.0))
        .map(String::from)
        .ok_or_else(|| "Bezug auf das Leitungsnetz fehlt.".to_string())
}
/// Achshöhen am Anfang und Ende in Fließrichtung.
fn achse(w: &Werte, nr: &str) -> R<(f64, f64)> {
    Ok((
        w.get(&format!("strecke/{nr}/oben"), "m")?,
        w.get(&format!("strecke/{nr}/unten"), "m")?,
    ))
}
/// Halber Außendurchmesser in m.
fn halb(w: &Werte, nr: &str) -> R<f64> {
    let was = format!("Strecke {nr} · Außendurchmesser");
    Ok(pflicht(w, &format!("leitung/{nr}/aussen"), "mm", &was)? * 0.0005)
}

fn sohle(w: &Werte) -> R<Ausgabe> {
    let nr = nummer(w, "strecke/")?;
    let (oben, unten) = achse(w, &nr)?;
    let was = format!("Strecke {nr} · Innendurchmesser");
    let innen = pflicht(w, &format!("leitung/{nr}/innen"), "mm", &was)?;
    let gefaelle = w.get(&format!("gefaelle_{nr}.gefaelle"), "%")?;
    let waagrecht = w.get(&format!("strecke/{nr}/waagrecht"), "m")?;
    let mut out = Ausgabe::default();
    out.wert("sohle_oben", oben - innen * 0.0005)
        .wert("sohle_unten", unten - innen * 0.0005);
    match w.optional(&format!("leitung/{nr}/mindestgefaelle"), "%")? {
        // Fehlendes Gefälle und Gegengefälle meldet schon der Schritt davor.
        Some(m) if gefaelle > 0. && gefaelle < m - 1e-6 => {
            let fehlt = (m - gefaelle) / 100. * waagrecht;
            out.zwischenwert("fehlende_hoehe", fehlt, "m");
            out.warnung(format!(
                "Strecke {nr} · Gefälle {} % unter den eingetragenen {} %. Auf {} m fehlen {} mm Höhe.",
                zahl(gefaelle, 2),
                zahl(m, 2),
                zahl(waagrecht, 2),
                zahl(fehlt * 1000., 0)
            ));
        }
        Some(_) => {}
        None => {
            out.warnung("Mindestgefälle ist nicht eingetragen.");
        }
    }
    Ok(out)
}

fn anschluss(w: &Werte) -> R<Ausgabe> {
    let nr = vor(w, ".sohle_unten")
        .first()
        .map(|b| b.trim_start_matches("sohle_").to_string())
        .ok_or("Sohle fehlt.")?;
    let sohle = w.get(&format!("sohle_{nr}.sohle_unten"), "m")?;
    let kanal = pflicht(w, "hoehen/kanal", "m", "Sohlhöhe des Kanals am Anschluss")?;
    let mut out = Ausgabe::default();
    out.wert("hoehe_ueber_kanal", sohle - kanal);
    if sohle < kanal - 1e-6 {
        out.warnung(format!(
            "Strecke {nr} · Sohle am Anschluss liegt {} mm unter der Kanalsohle. Freier Ablauf ist nicht möglich.",
            zahl((kanal - sohle) * 1000., 0)
        ));
    }
    Ok(out)
}

fn rueckstau(w: &Werte) -> R<Ausgabe> {
    let id = nummer(w, "gegenstand/")?;
    let hoehe = w.get(&format!("gegenstand/{id}/hoehe"), "m")?;
    let ebene = pflicht(w, "hoehen/rueckstau", "m", "Rückstauebene")?;
    let mut out = Ausgabe::default();
    out.wert("ueber_rueckstauebene", hoehe - ebene);
    if hoehe <= ebene + 1e-6 {
        out.warnung(format!(
            "Gegenstand {id} · Anschluss liegt nicht über der Rückstauebene, Unterschied {} m. Sicherung gegen Rückstau klären.",
            zahl(ebene - hoehe, 2)
        ));
    }
    Ok(out)
}

fn deckung(w: &Werte) -> R<Ausgabe> {
    let nr = nummer(w, "strecke/")?;
    let (oben, unten) = achse(w, &nr)?;
    let was = format!("Strecke {nr} · Geländehöhe");
    let gelaende = pflicht(w, &format!("leitung/{nr}/gelaende"), "m", &was)?;
    let scheitel = oben.max(unten) + halb(w, &nr)?;
    let mut out = Ausgabe::default();
    out.wert("ueberdeckung", gelaende - scheitel)
        .zwischenwert("rohrscheitel", scheitel, "m");
    match w.optional(&format!("leitung/{nr}/ueberdeckung"), "m")? {
        Some(m) if gelaende - scheitel < m - 1e-6 => {
            out.warnung(format!(
                "Strecke {nr} · Überdeckung {} m unter den eingetragenen {} m.",
                zahl(gelaende - scheitel, 2),
                zahl(m, 2)
            ));
        }
        Some(_) => {}
        None => {
            out.warnung("Mindestüberdeckung ist nicht eingetragen.");
        }
    }
    Ok(out)
}

fn decke(w: &Werte) -> R<Ausgabe> {
    let nr = nummer(w, "strecke/")?;
    let (a, b) = achse(w, &nr)?;
    let (tief, hoch) = (a.min(b), a.max(b));
    let r = halb(w, &nr)?;
    let mut groesste = 0.;
    let mut wo = String::new();
    for d in vor(w, "/unten").iter().filter(|d| d.starts_with("decke/")) {
        let unten = w.get(&format!("{d}/unten"), "m")?;
        let oben = w.get(&format!("{d}/oben"), "m")?;
        // Am tiefsten steckt das Rohr dort, wo seine Achse der Deckenmitte am
        // nächsten kommt.
        let h = ((unten + oben) / 2.).clamp(tief, hoch);
        let tiefe = (h + r).min(oben) - (h - r).max(unten);
        if tiefe > groesste {
            groesste = tiefe;
            wo = d.trim_start_matches("decke/").to_string();
        }
    }
    let mut out = Ausgabe::default();
    out.wert("tiefe", groesste * 1000.);
    if groesste > 1e-6 {
        // Den Namen des Geschosses setzt die Auswertung ein.
        out.warnung(format!(
            "Strecke {nr} · Leitung liegt {} mm in der Decke oder Bodenplatte unter Ebene {wo}.",
            zahl(groesste * 1000., 0)
        ));
    }
    Ok(out)
}

impl Auswertung {
    fn achsen(&self, r: &mut Rechenmodell, ein: &mut Vec<String>, id: u32, l: &Leitung) {
        for (key, p, was) in [
            ("oben", l.von, "Achshöhe am Anfang"),
            ("unten", l.nach, "Achshöhe am Ende"),
        ] {
            let objekt = format!("Netzstrecke {id}/{was}");
            let hoehe = self.netz.punkte[&p].hoehe;
            merke_mass(r, ein, format!("strecke/{id}/{key}"), (hoehe, "m"), &objekt);
        }
    }
    fn vorgabe(&self, r: &mut Rechenmodell, ein: &mut Vec<String>, s: &Strang, key: &str) {
        let q = ("Höhen", Some(&s.hoehen), &HOEHEN);
        merke_angaben(r, ein, "hoehen", q, &[key]);
    }

    /// Schritte zu Sohle, Anschluss, Rückstau, Überdeckung und Decke.
    pub(super) fn hoehen(&self, r: &mut Rechenmodell, s: &Strang) {
        for (&id, l) in &self.leitungen {
            if !l.fuehrt || l.lotrecht {
                continue;
            }
            let mut ein = vec![format!("gefaelle_{id}.gefaelle")];
            self.achsen(r, &mut ein, id, l);
            merke_mass(
                r,
                &mut ein,
                format!("strecke/{id}/waagrecht"),
                (l.waagrecht, "m"),
                &format!("Netzstrecke {id}/Waagrechte Länge"),
            );
            self.kennwerte(r, &mut ein, s, id, &["innen", "mindestgefaelle"]);
            r.schritt(
                &format!("sohle_{id}"),
                SOHLE,
                REGEL,
                ein,
                &[("sohle_oben", "m"), ("sohle_unten", "m")],
            );
            if self.ordnung.uebergabe == Some(l.nach) {
                let mut ein = vec![format!("sohle_{id}.sohle_unten")];
                self.vorgabe(r, &mut ein, s, "kanal");
                let name = format!("anschluss_{id}");
                r.schritt(&name, ANSCHLUSS, REGEL, ein, &[("hoehe_ueber_kanal", "m")]);
            }
            let mut ein = Vec::new();
            self.achsen(r, &mut ein, id, l);
            if s.lage(id) == Some("erde") {
                let keys = ["aussen", "gelaende", "ueberdeckung"];
                self.kennwerte(r, &mut ein, s, id, &keys);
                let name = format!("deckung_{id}");
                r.schritt(&name, DECKUNG, REGEL, ein, &[("ueberdeckung", "m")]);
            } else if !self.decken.is_empty() {
                self.kennwerte(r, &mut ein, s, id, &["aussen"]);
                for (i, d) in self.decken.iter().enumerate() {
                    for (key, wert) in [("unten", d.unten), ("oben", d.oben)] {
                        let objekt = format!("Decke unter {}/{key}", d.geschoss);
                        let key = format!("decke/{i:03}/{key}");
                        merke_mass(r, &mut ein, key, (wert, "m"), &objekt);
                    }
                }
                r.schritt(
                    &format!("decke_{id}"),
                    DECKE,
                    REGEL,
                    ein,
                    &[("tiefe", "mm")],
                );
            }
        }
        for (id, p) in self.netz.entnahmen() {
            let mut ein = Vec::new();
            merke_mass(
                r,
                &mut ein,
                format!("gegenstand/{id}/hoehe"),
                (p.hoehe, "m"),
                &format!("Netzpunkt {id}/Achshöhe"),
            );
            self.vorgabe(r, &mut ein, s, "rueckstau");
            let name = format!("rueckstau_{id}");
            r.schritt(
                &name,
                RUECKSTAU,
                REGEL,
                ein,
                &[("ueber_rueckstauebene", "m")],
            );
        }
    }

    /// Geschossnamen statt laufender Nummern in den Befunden.
    pub(super) fn ebenennamen(&mut self) {
        for (i, d) in self.decken.iter().enumerate() {
            let nummer = format!("unter Ebene {i:03}.");
            let name = format!("unter {}.", d.geschoss);
            for m in &mut self.meldungen {
                m.text = m.text.replace(&nummer, &name);
            }
        }
    }

    /// Unter Gelände muss klar sein, ob die Leitung im Erdreich liegt.
    pub(super) fn verlegung(&mut self, s: &Strang) {
        for (&id, l) in &self.leitungen {
            if !l.fuehrt || l.lotrecht || s.lage(id).is_some() {
                continue;
            }
            let hoch = self.netz.punkte[&l.von]
                .hoehe
                .max(self.netz.punkte[&l.nach].hoehe);
            if s.wert(id, "gelaende").is_some_and(|g| hoch < g) {
                let text = format!(
                    "Strecke {id} · Leitung liegt unter Gelände. Verlegung im Erdreich oder im Gebäude wählen."
                );
                self.meldungen
                    .push(Meldung::neu(Stufe::Offen, Some(id), text));
            }
        }
    }
}
