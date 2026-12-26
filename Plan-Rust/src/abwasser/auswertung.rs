//! Rechenmodell und Befunde eines Abwasserstrangs. Gerechnet wird vom
//! Gegenstand zum Kanalanschluss.
//!
//! | Schritt | Rechnung |
//! |---|---|
//! | `abfluss_<Strecke>` | Schmutzwasserabfluss aus den Anschlusswerten |
//! | `gefaelle_<Strecke>` | Gefälle liegender Leitungen |
//! | `fuellung_<Strecke>` | Füllungsgrad und Geschwindigkeit |
//! | `falleitung_<Strecke>` | Vergleich mit dem zulässigen Abfluss |
//! | `winkel_<Strecke>` | Anschlussrichtung am Zusammenfluss |
//! | `unbelueftet_<Punkt>` | Länge bis zur ersten belüfteten Stelle |
use super::hoehen::{self, Decke};
use super::verfahren;
use super::*;
use crate::kern::Pt;
use crate::rechnung::{Herkunft, Rechenmodell, Rechenstand, Rechnung, Verfahren};
use crate::trinkwasser::block::{
    meldungen, merke_angaben, merke_mass, ordne, rechne, Meldung, Stufe,
};
use crate::trinkwasser::{zahl, Befundart, Netz, Ordnung, Punktart};
use std::collections::BTreeSet;

/// Weicht eine Leitung auf 1 m Höhe höchstens so viele Meter zur Seite aus,
/// gilt sie als lotrecht.
pub(crate) const LOTRECHT: f64 = 0.1;

/// Das Leitungsnetz spricht von der Übergabe, hier ist es der Kanal.
pub(crate) fn kanaltext(t: &str) -> String {
    t.replace("Mehrere Übergaben", "Mehrere Kanalanschlüsse")
        .replace("Je Übergabe", "Je Anschluss")
        .replace("Übergabepunkt", "Kanalanschluss")
        .replace("zur Übergabe", "zum Kanalanschluss")
}

const REGEL: (&str, &str) = (
    "KIONOV.plan Schmutzwasser · Anschlusswerte mit Abflusskennzahl, Teilfüllung nach Prandtl und Colebrook",
    "kionov.schmutzwasser.v1",
);
const ABFLUSS: (&str, u32) = ("Schmutzwasserabfluss", 1);
const GEFAELLE: (&str, u32) = ("Gefälle der Leitung", 1);
const FUELLUNGSGRAD: (&str, u32) = ("Füllungsgrad nach Prandtl und Colebrook", 1);
const FALL: (&str, u32) = ("Auslastung der Falleitung", 1);
const WINKEL: (&str, u32) = ("Anschlussrichtung", 1);
const LAENGE: (&str, u32) = ("Länge unbelüfteter Anschlussleitung", 1);

pub(super) const fn eintrag(m: (&'static str, u32), rechne: Rechnung) -> Verfahren {
    Verfahren {
        name: m.0,
        version: m.1,
        rechne,
    }
}
pub(super) const VERFAHREN: &[Verfahren] = &[
    hoehen::VERFAHREN[0],
    hoehen::VERFAHREN[1],
    hoehen::VERFAHREN[2],
    hoehen::VERFAHREN[3],
    hoehen::VERFAHREN[4],
    eintrag(ABFLUSS, verfahren::abfluss),
    eintrag(GEFAELLE, verfahren::gefaelle),
    eintrag(FUELLUNGSGRAD, verfahren::fuellung),
    eintrag(FALL, verfahren::falleitung),
    eintrag(WINKEL, verfahren::winkel),
    eintrag(LAENGE, verfahren::unbelueftet),
];

/// Strecke in Fließrichtung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Leitung {
    /// Punkt, aus dem das Wasser kommt.
    pub von: u32,
    /// Punkt auf der Seite des Kanalanschlusses.
    pub nach: u32,
    /// Waagrechte Länge in m.
    pub waagrecht: f64,
    pub lotrecht: bool,
    /// Liegt mindestens ein Gegenstand dahinter?
    pub fuehrt: bool,
}

/// Leitungen in Fließrichtung. Nur für ein eindeutig geordnetes Netz.
fn leitungen(netz: &Netz, o: &Ordnung) -> BTreeMap<u32, Leitung> {
    let mut fuehrt = BTreeSet::new();
    for (id, _) in netz.entnahmen() {
        fuehrt.extend(o.weg(netz, id));
    }
    o.zulauf
        .iter()
        .map(|(&von, &s)| {
            let nach = netz.strecken[&s].anderes_ende(von);
            let (a, b) = (&netz.punkte[&von], &netz.punkte[&nach]);
            let waagrecht = a.ort.dist(b.ort);
            let l = Leitung {
                von,
                nach,
                waagrecht,
                lotrecht: waagrecht <= LOTRECHT * (a.hoehe - b.hoehe).abs(),
                fuehrt: fuehrt.contains(&s),
            };
            (s, l)
        })
        .collect()
}
/// Winkel zwischen zwei Fließrichtungen im Grundriss.
fn winkel(a: (Pt, Pt), b: (Pt, Pt)) -> f64 {
    let (ax, ay) = (a.1.x - a.0.x, a.1.y - a.0.y);
    let (bx, by) = (b.1.x - b.0.x, b.1.y - b.0.y);
    (ax * by - ay * bx)
        .atan2(ax * bx + ay * by)
        .abs()
        .to_degrees()
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Auswertung {
    pub netz: Netz,
    pub ordnung: Ordnung,
    /// Leer, solange der Fließweg nicht eindeutig ist.
    pub leitungen: BTreeMap<u32, Leitung>,
    /// SAN-05: Decken und Bodenplatte des Gebäudes.
    pub decken: Vec<Decke>,
    pub stand: Option<Rechenstand>,
    pub meldungen: Vec<Meldung>,
}

impl Auswertung {
    pub fn neu(netz: Netz, b: &Book) -> Self {
        let leer = Strang::default();
        let s = b.abwasser.straenge.get(&netz.strang).unwrap_or(&leer);
        let decken = hoehen::decken(b);
        Self::rechne(netz, s, decken, (b.abwasser.revision, &b.meta.revision))
    }
    pub(super) fn rechne(netz: Netz, s: &Strang, decken: Vec<Decke>, stand: (u32, &str)) -> Self {
        let ordnung = netz.ordne();
        let mut out = Self {
            netz,
            ordnung,
            decken,
            ..Default::default()
        };
        if !out.ordnung.gesperrt() {
            out.leitungen = leitungen(&out.netz, &out.ordnung);
        }
        out.netzbefunde();
        if out.ordnung.gesperrt() {
            return out;
        }
        out.lueftung(s);
        out.durchmesser(s);
        out.verlegung(s);
        match rechne(out.modell(s, stand), VERFAHREN) {
            Ok(stand) => {
                out.meldungen.extend(meldungen(&stand));
                out.stand = Some(stand);
            }
            Err(e) => out.meldungen.push(Meldung::neu(Stufe::Offen, None, e)),
        }
        out.ebenennamen();
        ordne(&mut out.meldungen);
        out
    }

    pub fn wert(&self, bezug: &str) -> Option<f64> {
        self.stand.as_ref()?.wert(bezug)
    }
    pub fn anzahl(&self, stufe: Stufe) -> usize {
        self.meldungen.iter().filter(|m| m.stufe == stufe).count()
    }
    /// Strecken vom Gegenstand bis zum Kanalanschluss, in Fließrichtung.
    pub fn fliessweg(&self, gegenstand: u32) -> Vec<u32> {
        let mut weg = self.ordnung.weg(&self.netz, gegenstand);
        weg.reverse();
        weg
    }
    /// Strecken, die am Anfang der Strecke `s` einmünden.
    fn zufluesse(&self, s: u32) -> impl Iterator<Item = u32> + '_ {
        let von = self.leitungen[&s].von;
        self.ordnung
            .abgang
            .get(&von)
            .into_iter()
            .flatten()
            .copied()
            .filter(move |z| self.leitungen[z].fuehrt)
    }
    /// Offenes Ende, das höher liegt als sein Anschluss. Es belüftet das Netz.
    pub fn lueftungsende(&self, punkt: u32) -> bool {
        self.netz.punkte[&punkt].art == Punktart::Offen
            && self
                .ordnung
                .zulauf
                .get(&punkt)
                .and_then(|s| self.leitungen.get(s))
                .is_some_and(|l| self.netz.punkte[&l.von].hoehe > self.netz.punkte[&l.nach].hoehe)
    }

    fn netzbefunde(&mut self) {
        let mut liste = Vec::new();
        for b in &self.ordnung.befunde {
            if b.art == Befundart::OffenesEnde && b.punkte.iter().all(|p| self.lueftungsende(*p)) {
                continue;
            }
            let text = kanaltext(&b.text);
            let stufe = if b.art == Befundart::Richtung {
                Stufe::Hinweis
            } else {
                Stufe::Offen
            };
            let ort = b.strecken.first().or(b.punkte.first()).copied();
            liste.push(Meldung::neu(stufe, ort, text));
        }
        for (id, l) in &self.leitungen {
            let lueftet = self.lueftungsende(l.von);
            if !l.fuehrt && !lueftet {
                let text = format!("Strecke {id} · Dahinter liegt kein Entwässerungsgegenstand.");
                liste.push(Meldung::neu(Stufe::Hinweis, Some(*id), text));
            }
        }
        if self.netz.entnahmen().next().is_none() {
            let text = "Noch kein Entwässerungsgegenstand im Leitungsnetz.";
            liste.push(Meldung::neu(Stufe::Offen, None, text));
        }
        self.meldungen = liste;
        ordne(&mut self.meldungen);
    }

    /// Jede Falleitung braucht eine Lüftung. Eine Hauptlüftung muss auch im
    /// Modell nach oben offen enden.
    fn lueftung(&mut self, s: &Strang) {
        let mut liste = Vec::new();
        for (&id, l) in self
            .leitungen
            .iter()
            .filter(|(_, l)| l.lotrecht && l.fuehrt)
        {
            let art = s.lueftung(id).filter(|a| *a != BELUEFTET.0);
            if art.is_none() {
                let text = format!("Strecke {id} · Lüftung der Falleitung ist nicht gewählt.");
                liste.push(Meldung::neu(Stufe::Offen, Some(id), text));
            }
            // Geprüft wird nur am Kopf der Falleitung.
            if art != Some("haupt") || self.zufluesse(id).any(|z| self.leitungen[&z].lotrecht) {
                continue;
            }
            let kopf = self.netz.punkte[&l.von].hoehe;
            let offen = self.netz.punkte.iter().any(|(p, q)| {
                q.hoehe >= kopf
                    && self.lueftungsende(*p)
                    && self.ordnung.weg(&self.netz, *p).contains(&id)
            });
            if !offen {
                let text = format!(
                    "Strecke {id} · Hauptlüftung gewählt, über der Falleitung fehlt ein offenes Ende im Leitungsnetz."
                );
                liste.push(Meldung::neu(Stufe::Warnung, Some(id), text));
            }
        }
        self.meldungen.extend(liste);
    }

    /// In Fließrichtung darf der Durchmesser nicht kleiner werden.
    fn durchmesser(&mut self, s: &Strang) {
        let mut liste = Vec::new();
        for (&id, _) in self.leitungen.iter().filter(|(_, l)| l.fuehrt) {
            let Some(unten) = s.wert(id, "innen") else {
                continue;
            };
            for z in self.zufluesse(id) {
                if let Some(oben) = s.wert(z, "innen").filter(|oben| *oben > unten + 1e-9) {
                    let text = format!(
                        "Strecke {id} · Innendurchmesser wird in Fließrichtung kleiner, von {} auf {} mm.",
                        zahl(oben, 1),
                        zahl(unten, 1)
                    );
                    liste.push(Meldung::neu(Stufe::Warnung, Some(id), text));
                }
            }
        }
        self.meldungen.extend(liste);
    }

    pub(super) fn modell(&self, s: &Strang, (revision, index): (u32, &str)) -> Rechenmodell {
        let index = index.trim();
        let index = if index.is_empty() { "offen" } else { index };
        let mut r = Rechenmodell {
            fachmodell: Some(Herkunft {
                objekt: format!("Schmutzwasser · {}", self.netz.name),
                stand: format!("Planindex {index} · Eingaben r{revision}"),
            }),
            ..Default::default()
        };
        for (&id, l) in self.leitungen.iter().filter(|(_, l)| l.fuehrt) {
            self.abfluss(&mut r, s, id);
            if l.lotrecht {
                let mut ein = vec![format!("abfluss_{id}.abfluss")];
                self.kennwerte(&mut r, &mut ein, s, id, &["falleitung"]);
                let ergebnisse = [("reserve", "l/s")];
                r.schritt(&format!("falleitung_{id}"), FALL, REGEL, ein, &ergebnisse);
            } else {
                self.liegend(&mut r, s, id, l);
            }
        }
        self.winkel(&mut r, s);
        for (id, _) in self.netz.entnahmen() {
            self.unbelueftet(&mut r, s, id);
        }
        self.hoehen(&mut r, s);
        r
    }
    fn vorgaben(&self, r: &mut Rechenmodell, ein: &mut Vec<String>, s: &Strang, keys: &[&str]) {
        let q = ("Vorgaben", Some(&s.vorgaben), &VORGABEN);
        merke_angaben(r, ein, "vorgaben", q, keys);
    }
    pub(super) fn kennwerte(
        &self,
        r: &mut Rechenmodell,
        ein: &mut Vec<String>,
        s: &Strang,
        id: u32,
        keys: &[&str],
    ) {
        for key in keys {
            let (block, form) = s.quelle(id, key);
            let was = if form.titel == STRECKE.titel {
                format!("Strecke {id}")
            } else {
                form.titel.to_string()
            };
            let q = (was.as_str(), Some(block), form);
            merke_angaben(r, ein, &format!("leitung/{id}"), q, &[*key]);
        }
    }

    fn abfluss(&self, r: &mut Rechenmodell, s: &Strang, id: u32) {
        let mut ein = Vec::new();
        self.vorgaben(r, &mut ein, s, &["k"]);
        let von = self.leitungen[&id].von;
        let p = &self.netz.punkte[&von];
        if p.art == Punktart::Entnahme {
            let basis = format!("gegenstand/{von}");
            // Der Gegenstand steht auch ohne Anschlusswert in der Rechnung,
            // damit eine offene Angabe nicht als Null durchgeht.
            merke_mass(
                r,
                &mut ein,
                format!("{basis}/anzahl"),
                (1., "1"),
                &format!("Netzpunkt {von}/Gegenstand"),
            );
            let was = format!("Gegenstand {von}");
            let q = (was.as_str(), s.gegenstaende.get(&von), &GEGENSTAND);
            merke_angaben(r, &mut ein, &basis, q, &["du", "dauer"]);
        }
        for z in self.zufluesse(id) {
            for name in ["summe", "groesster", "dauer"] {
                ein.push(format!("abfluss_{z}.{name}"));
            }
        }
        r.schritt(
            &format!("abfluss_{id}"),
            ABFLUSS,
            REGEL,
            ein,
            &[
                ("summe", "l/s"),
                ("groesster", "l/s"),
                ("dauer", "l/s"),
                ("abfluss", "l/s"),
            ],
        );
    }

    fn liegend(&self, r: &mut Rechenmodell, s: &Strang, id: u32, l: &Leitung) {
        let hoehe = |p: u32| self.netz.punkte[&p].hoehe;
        let mut ein = Vec::new();
        for (key, wert, was) in [
            ("oben", hoehe(l.von), "Achshöhe am Anfang"),
            ("unten", hoehe(l.nach), "Achshöhe am Ende"),
            ("waagrecht", l.waagrecht, "Waagrechte Länge"),
        ] {
            let objekt = format!("Netzstrecke {id}/{was}");
            let key = format!("strecke/{id}/{key}");
            merke_mass(r, &mut ein, key, (wert, "m"), &objekt);
        }
        r.schritt(
            &format!("gefaelle_{id}"),
            GEFAELLE,
            REGEL,
            ein,
            &[("gefaelle", "%"), ("sohlgefaelle", "1")],
        );
        let mut ein = vec![
            format!("abfluss_{id}.abfluss"),
            format!("gefaelle_{id}.sohlgefaelle"),
        ];
        self.kennwerte(r, &mut ein, s, id, &["innen", "fuellung"]);
        self.vorgaben(r, &mut ein, s, &["rauheit", "zaeh", "tempo"]);
        r.schritt(
            &format!("fuellung_{id}"),
            FUELLUNGSGRAD,
            REGEL,
            ein,
            &[("fuellungsgrad", "1"), ("geschwindigkeit", "m/s")],
        );
    }

    /// Anschlusswinkel an jedem Zusammenfluss liegender Leitungen.
    fn winkel(&self, r: &mut Rechenmodell, s: &Strang) {
        let ort = |p: u32| self.netz.punkte[&p].ort;
        for (&id, l) in &self.leitungen {
            if !l.fuehrt || l.lotrecht {
                continue;
            }
            let zu: Vec<u32> = self.zufluesse(id).collect();
            if zu.len() < 2 {
                continue;
            }
            for z in zu {
                let q = &self.leitungen[&z];
                if q.lotrecht {
                    continue;
                }
                let grad = winkel((ort(q.von), ort(q.nach)), (ort(l.von), ort(l.nach)));
                let mut ein = Vec::new();
                merke_mass(
                    r,
                    &mut ein,
                    format!("strecke/{z}/winkel"),
                    (grad, "°"),
                    &format!("Netzstrecken {z} und {id}/Winkel"),
                );
                self.vorgaben(r, &mut ein, s, &["winkel"]);
                let name = format!("winkel_{z}");
                r.schritt(&name, WINKEL, REGEL, ein, &[("winkel", "°")]);
            }
        }
    }

    /// Liegende Strecken vom Gegenstand bis zur ersten Falleitung oder
    /// belüfteten Strecke.
    fn unbelueftet(&self, r: &mut Rechenmodell, s: &Strang, gegenstand: u32) {
        let mut ein = Vec::new();
        for id in self.fliessweg(gegenstand) {
            let belueftet = s
                .strecken
                .get(&id)
                .is_some_and(|b| b.text("lueftung").is_some());
            if self.leitungen[&id].lotrecht || belueftet {
                break;
            }
            merke_mass(
                r,
                &mut ein,
                format!("strecke/{id}/laenge"),
                (self.netz.strecken[&id].laenge, "m"),
                &format!("Netzstrecke {id}/Länge"),
            );
        }
        if ein.is_empty() {
            return;
        }
        self.vorgaben(r, &mut ein, s, &["unbelueftet"]);
        let name = format!("unbelueftet_{gegenstand}");
        r.schritt(&name, LAENGE, REGEL, ein, &[("laenge", "m")]);
    }
}

/// Lesbarer Name eines Schritts.
pub(super) fn titel(schritt: &str) -> Option<String> {
    let (art, nr) = schritt.split_once('_')?;
    let was = match art {
        "abfluss" => "Schmutzwasserabfluss",
        "gefaelle" => "Gefälle",
        "fuellung" => "Füllungsgrad",
        "falleitung" => "Falleitung",
        "winkel" => "Anschlussrichtung",
        "sohle" => "Sohlhöhen",
        "anschluss" => "Höhe über der Kanalsohle",
        "deckung" => "Überdeckung",
        "decke" => "Lage zur Decke",
        "rueckstau" => return Some(format!("Gegenstand {nr} · Rückstau")),
        "unbelueftet" => {
            return Some(format!("Gegenstand {nr} · Unbelüftete Anschlussleitung"));
        }
        _ => return None,
    };
    Some(format!("Strecke {nr} · {was}"))
}
