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
//! Eine Decke zählt nur dort, wo die Leitungsachse über ihrem Grundriss liegt.
//! Öffnungen und Lufträume in der Decke sind nicht abgezogen. Leitungen gegen
//! Wände, Unterzüge und andere Gewerke prüft KIONOV.coordinate.
use super::auswertung::{eintrag, Leitung};
use super::*;
use crate::kern::Pt;
use crate::rechnung::{Ausgabe, Rechenmodell, Verfahren, Werte};
use crate::teilgeschoss::innen;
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
const DECKE: (&str, u32) = ("Leitung in der Decke", 2);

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
    /// Plattenrand im Grundriss.
    pub umriss: Vec<Pt>,
}
impl Decke {
    /// Abschnitte einer geraden Leitung über dem Grundriss der Decke, als
    /// Anteile ihrer Länge von 0 bis 1. Maßgebend ist die Achse. Berührt sie
    /// den Rand nur in einem Punkt, zählt das nicht.
    pub fn abschnitte(&self, a: Pt, b: Pt) -> Vec<(f64, f64)> {
        let kreuz = |p: Pt, q: Pt| p.x * q.y - p.y * q.x;
        let d = b - a;
        let mut t = vec![0., 1.];
        for (i, &p) in self.umriss.iter().enumerate() {
            let q = self.umriss[(i + 1) % self.umriss.len()];
            let e = q - p;
            let nenner = kreuz(d, e);
            // Eine Kante längs der Leitung teilt sie nicht. Ihre Nachbarn tun es.
            if nenner.abs() > 1e-12 {
                let s = kreuz(p - a, e) / nenner;
                let u = kreuz(p - a, d) / nenner;
                if s > 0. && s < 1. && (-1e-9..=1. + 1e-9).contains(&u) {
                    t.push(s);
                }
            }
        }
        t.sort_by(f64::total_cmp);
        let mut out: Vec<(f64, f64)> = Vec::new();
        for x in t.windows(2) {
            let (von, bis) = (x[0], x[1]);
            if bis - von < 1e-9 || !innen(&self.umriss, a + d * ((von + bis) / 2.)) {
                continue;
            }
            match out.last_mut() {
                Some(l) if von - l.1 < 1e-9 => l.1 = bis,
                _ => out.push((von, bis)),
            }
        }
        out
    }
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
            umriss: l.plate.outline.clone(),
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
    let r = halb(w, &nr)?;
    let mut groesste = 0.;
    let mut wo = String::new();
    for d in vor(w, "/von").iter().filter(|d| d.starts_with("decke/")) {
        // decke/<Ebene>/<Abschnitt>
        let platte = d.rsplit_once('/').ok_or("Bezug auf die Decke fehlt.")?.0;
        let unten = w.get(&format!("{platte}/unten"), "m")?;
        let oben = w.get(&format!("{platte}/oben"), "m")?;
        let von = w.get(&format!("{d}/von"), "m")?;
        let bis = w.get(&format!("{d}/bis"), "m")?;
        // Am tiefsten steckt das Rohr dort, wo seine Achse der Deckenmitte am
        // nächsten kommt.
        let h = ((unten + oben) / 2.).clamp(von.min(bis), von.max(bis));
        let tiefe = (h + r).min(oben) - (h - r).max(unten);
        if tiefe > groesste {
            groesste = tiefe;
            wo = platte.trim_start_matches("decke/").to_string();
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

    /// Decken, die die Leitung im Grundriss kreuzt, mit den Achshöhen an den
    /// Enden jedes gemeinsamen Abschnitts.
    fn deckenlage(&self, r: &mut Rechenmodell, ein: &mut Vec<String>, id: u32, l: &Leitung) {
        let (a, b) = (&self.netz.punkte[&l.von], &self.netz.punkte[&l.nach]);
        let hoehe = |t: f64| a.hoehe + (b.hoehe - a.hoehe) * t;
        for (i, d) in self.decken.iter().enumerate() {
            let abschnitte = d.abschnitte(a.ort, b.ort);
            if abschnitte.is_empty() {
                continue;
            }
            for (key, wert) in [("unten", d.unten), ("oben", d.oben)] {
                let objekt = format!("Decke unter {}/{key}", d.geschoss);
                let key = format!("decke/{i:03}/{key}");
                merke_mass(r, ein, key, (wert, "m"), &objekt);
            }
            for (n, (von, bis)) in abschnitte.into_iter().enumerate() {
                for (key, t) in [("von", von), ("bis", bis)] {
                    let objekt = format!("Netzstrecke {id}/Achshöhe in Decke {i}, Abschnitt {n}");
                    // Die Achshöhen gehören zur Leitung, nicht nur zur Decke.
                    let key = format!("decke/{i:03}/{id}-{n}/{key}");
                    merke_mass(r, ein, key, (hoehe(t), "m"), &objekt);
                }
            }
        }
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
            } else {
                self.deckenlage(r, &mut ein, id, l);
                // Ohne Decke über oder unter der Leitung ist nichts zu prüfen.
                if !ein.iter().any(|k| k.starts_with("decke/")) {
                    continue;
                }
                self.kennwerte(r, &mut ein, s, id, &["aussen"]);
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
