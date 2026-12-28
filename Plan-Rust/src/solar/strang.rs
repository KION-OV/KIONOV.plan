//! Stränge am Wechselrichter.
//!
//! Geprüft werden Spannung und Strom auf der Gleichstromseite mit den
//! Datenblattwerten von Modul und Wechselrichter und den belegten
//! Zelltemperaturen: höchste Leerlaufspannung, Arbeitsspannung am oberen und
//! unteren Rand des MPP-Bereichs, Betriebs- und Kurzschlussstrom je Eingang.
//! Leitungen, Schutzorgane, Blitzschutz und die Einspeisung gehören zur
//! Elektroplanung.
use super::belegung::{Auswertung, Feldstand};
use super::*;
use crate::detail::Book;

/// Elektrische Kennwerte eines Moduls bei Standardprüfbedingungen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Strom {
    /// Leerlaufspannung in V.
    pub uoc: f64,
    /// Spannung im Punkt größter Leistung in V.
    pub umpp: f64,
    /// Kurzschlussstrom in A.
    pub isc: f64,
    /// Strom im Punkt größter Leistung in A.
    pub impp: f64,
    /// Temperaturkoeffizient der Leerlaufspannung in % je K, negativ.
    pub tk_uoc: f64,
    /// Temperaturkoeffizient der MPP-Spannung in % je K. Fehlt er im
    /// Datenblatt, bleibt der MPP-Bereich offen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tk_umpp: Option<f64>,
}
impl Strom {
    pub(super) fn pruefe(&self, was: &str) -> R<()> {
        bereich(self.uoc, 1., 500., was, "Leerlaufspannung", "V")?;
        bereich(self.umpp, 1., 500., was, "MPP-Spannung", "V")?;
        bereich(self.isc, 0.1, 100., was, "Kurzschlussstrom", "A")?;
        bereich(self.impp, 0.1, 100., was, "MPP-Strom", "A")?;
        bereich(self.tk_uoc, -2., 0., was, "Temperaturkoeffizient der Leerlaufspannung", "% je K")?;
        if let Some(t) = self.tk_umpp {
            bereich(t, -2., 0., was, "Temperaturkoeffizient der MPP-Spannung", "% je K")?;
        }
        if self.umpp >= self.uoc || self.impp >= self.isc {
            return Err(format!("{was} · MPP-Spannung und MPP-Strom liegen unter Leerlaufspannung und Kurzschlussstrom."));
        }
        Ok(())
    }
}

impl Strom {
    pub(super) fn text(&self) -> String {
        let tk = self.tk_umpp.map_or("offen".to_owned(), |t| format!("{} % je K", komma(t)));
        format!(
            "Leerlauf {} V, MPP {} V und {} A, Kurzschluss {} A, Temperaturkoeffizient Leerlauf {} % je K, MPP {tk}",
            komma(self.uoc),
            komma(self.umpp),
            komma(self.impp),
            komma(self.isc),
            komma(self.tk_uoc)
        )
    }
}

/// Wechselrichter nach Datenblatt, alle Werte je MPP-Eingang.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wechselrichter {
    pub id: String,
    pub name: String,
    /// Höchste Eingangsspannung in V.
    pub umax: f64,
    /// Unterer und oberer Rand des MPP-Bereichs in V.
    pub mpp: [f64; 2],
    /// Größter Betriebsstrom in A.
    pub imax: f64,
    /// Größter Kurzschlussstrom in A.
    pub iscmax: f64,
    /// Zahl der MPP-Eingänge.
    pub eingaenge: u32,
    pub beleg: Beleg,
}
impl Wechselrichter {
    pub(super) fn pruefe(&self) -> R<()> {
        kennung(&self.id, "Wechselrichter")?;
        text(&self.name, 60, "Name des Wechselrichters")?;
        let was = self.name.trim();
        bereich(self.umax, 10., 2000., was, "Höchste Eingangsspannung", "V")?;
        bereich(self.mpp[0], 1., self.umax, was, "Unterer Rand des MPP-Bereichs", "V")?;
        bereich(self.mpp[1], self.mpp[0], self.umax, was, "Oberer Rand des MPP-Bereichs", "V")?;
        bereich(self.imax, 0.1, 1000., was, "Größter Betriebsstrom", "A")?;
        bereich(self.iscmax, 0.1, 1000., was, "Größter Kurzschlussstrom", "A")?;
        if !(1..=64).contains(&self.eingaenge) {
            return Err(format!("{was} · 1 bis 64 MPP-Eingänge eingeben."));
        }
        self.beleg.pruefe(was)
    }
    pub(super) fn text(&self) -> String {
        format!(
            "Je Eingang höchstens {} V, MPP {} bis {} V, {} A, Kurzschluss {} A · MPP-Eingänge: {}",
            komma(self.umax),
            komma(self.mpp[0]),
            komma(self.mpp[1]),
            komma(self.imax),
            komma(self.iscmax),
            self.eingaenge
        )
    }
}

/// Gleiche, parallel geschaltete Stränge aus einer Blickrichtung eines Felds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Strang {
    pub id: String,
    pub name: String,
    pub feld: String,
    /// 1 für die Gegenseite einer Doppelreihe.
    #[serde(default, skip_serializing_if = "ist_null")]
    pub seite: usize,
    /// Module in Reihe.
    pub module: u32,
    /// Gleiche Stränge parallel.
    pub parallel: u32,
    pub wechselrichter: String,
    /// MPP-Eingang, gezählt ab 1.
    pub eingang: u32,
}
impl Strang {
    pub(super) fn text(&self, s: &Solaranlage) -> String {
        let feld = s.feld(&self.feld).map_or("Feld fehlt", |f| f.name.as_str());
        let seite = if self.seite == 1 { ", Gegenseite" } else { "" };
        let w = s.wechselrichter.iter().find(|w| w.id == self.wechselrichter);
        let w = w.map_or_else(|| "Wechselrichter fehlt".into(), |w| eingangsname(w, self.eingang));
        format!("{feld}{seite} · {} in Reihe, {} parallel · {w}", self.module, self.parallel)
    }
}
fn ist_null(v: &usize) -> bool {
    *v == 0
}

/// Zelltemperaturen für die Auslegung in °C.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Temperatur {
    pub min: f64,
    pub max: f64,
    pub beleg: Beleg,
}

/// Prüft die Angaben für sich, `ids` sind die schon vergebenen Kennungen.
pub(super) fn pruefe<'a>(s: &'a Solaranlage, mut ids: BTreeSet<&'a String>) -> R<()> {
    if s.wechselrichter.len() > 100 || s.straenge.len() > 500 {
        return Err("Höchstens 100 Wechselrichter und 500 Stränge je Projekt.".into());
    }
    for w in &s.wechselrichter {
        w.pruefe()?;
        if !ids.insert(&w.id) {
            return Err(format!("{} · Die Kennung ist doppelt.", w.name));
        }
    }
    for x in &s.straenge {
        kennung(&x.id, "Strang")?;
        text(&x.name, 60, "Name des Strangs")?;
        if !ids.insert(&x.id) {
            return Err(format!("{} · Die Kennung ist doppelt.", x.name));
        }
        if x.seite > 1 || !(1..=100).contains(&x.module) || !(1..=100).contains(&x.parallel) {
            return Err(format!("{} · 1 bis 100 Module in Reihe und 1 bis 100 Stränge parallel eingeben.", x.name));
        }
        let Some(w) = s.wechselrichter.iter().find(|w| w.id == x.wechselrichter) else {
            return Err(format!("{} · Der Wechselrichter fehlt.", x.name));
        };
        if !(1..=w.eingaenge).contains(&x.eingang) {
            return Err(format!("{} · {} hat die MPP-Eingänge 1 bis {}.", x.name, w.name, w.eingaenge));
        }
        let feld = s.feld(&x.feld).ok_or_else(|| format!("{} · Das Modulfeld fehlt.", x.name))?;
        if s.modul(&feld.angabe.modul).is_some_and(|m| m.art == Art::Solarthermie) {
            return Err(format!("{} · Kollektoren haben keinen Strang.", x.name));
        }
    }
    if let Some(t) = &s.temperatur {
        bereich(t.min, -60., 25., "Auslegung", "Niedrigste Zelltemperatur", "°C")?;
        bereich(t.max, 25., 120., "Auslegung", "Höchste Zelltemperatur", "°C")?;
        t.beleg.pruefe("Zelltemperaturen")?;
    }
    Ok(())
}

/// Ein Vergleich mit Ergebnis.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Vergleich {
    pub was: &'static str,
    pub wert: f64,
    pub grenze: f64,
    pub einheit: &'static str,
    /// Die Grenze darf nicht unterschritten werden.
    pub mindestens: bool,
}
impl Vergleich {
    pub fn passt(&self) -> bool {
        // Rechenrauschen entscheidet nicht über die Grenze.
        let d = 1e-9 * self.grenze.abs().max(1.);
        if self.mindestens {
            self.wert >= self.grenze - d
        } else {
            self.wert <= self.grenze + d
        }
    }
    pub fn text(&self) -> String {
        let (wort, e) = (if self.mindestens { "mindestens" } else { "höchstens" }, self.einheit);
        format!("{} {} {e}, {wort} {} {e}", self.was, zahl(self.wert, 1), zahl(self.grenze, 1))
    }
}

/// Geprüfte Stränge oder ein geprüfter Eingang.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Pruefstand {
    /// Kennung des Strangs, bei Eingängen leer.
    pub id: String,
    pub name: String,
    pub vergleiche: Vec<Vergleich>,
    /// Widersprüche ohne Zahlenvergleich.
    pub fehler: Vec<String>,
    pub offen: Vec<String>,
}
impl Pruefstand {
    pub fn passt(&self) -> bool {
        self.fehler.is_empty() && self.vergleiche.iter().all(Vergleich::passt)
    }
    /// Verletzte Grenzen und Widersprüche.
    pub fn befunde(&self) -> Vec<String> {
        let verletzt = self.vergleiche.iter().filter(|v| !v.passt()).map(Vergleich::text);
        verletzt.chain(self.fehler.iter().cloned()).collect()
    }
    /// Alle Werte in einer Zeile.
    pub fn zeile(&self) -> String {
        let mut t: Vec<_> = self.vergleiche.iter().map(Vergleich::text).collect();
        t.extend(self.fehler.iter().cloned());
        t.extend(self.offen.iter().map(|o| format!("Offen: {o}")));
        if t.is_empty() {
            "ohne Befund".into()
        } else {
            t.join(" · ")
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Auslegung {
    pub straenge: Vec<Pruefstand>,
    pub eingaenge: Vec<Pruefstand>,
    /// Module ohne Strang oder zu viele Module je Feld.
    pub offen: Vec<String>,
}

/// Prüft alle Stränge mit der aktuellen Belegung.
pub(super) fn auslegen(b: &Book, a: &Auswertung) -> Auslegung {
    let s = &b.solar;
    let mut out = Auslegung::default();
    if s.straenge.is_empty() {
        return out;
    }
    let stand = |id: &str| a.felder.iter().find(|f| f.id == *id);
    let modul = |x: &Strang| s.feld(&x.feld).and_then(|f| s.modul(&f.angabe.modul));
    for x in &s.straenge {
        let mut p = Pruefstand { id: x.id.clone(), name: x.name.clone(), ..Default::default() };
        let w = s.wechselrichter.iter().find(|w| w.id == x.wechselrichter);
        match (modul(x).and_then(|m| m.strom.as_ref()), &s.temperatur, w) {
            (Some(m), Some(t), Some(w)) => {
                let n = x.module as f64;
                let bei = |u: f64, tk: f64, t: f64| n * u * (1. + tk / 100. * (t - 25.));
                let v = |was, wert, grenze, mindestens| Vergleich { was, wert, grenze, einheit: "V", mindestens };
                p.vergleiche.push(v("Leerlaufspannung", bei(m.uoc, m.tk_uoc, t.min), w.umax, false));
                match m.tk_umpp {
                    Some(tk) => {
                        p.vergleiche.push(v("MPP-Spannung bei Hitze", bei(m.umpp, tk, t.max), w.mpp[0], true));
                        p.vergleiche.push(v("MPP-Spannung bei Kälte", bei(m.umpp, tk, t.min), w.mpp[1], false));
                    }
                    None => p.offen.push("Temperaturkoeffizient der MPP-Spannung fehlt, MPP-Bereich nicht geprüft".into()),
                }
            }
            (m, t, _) => {
                if m.is_none() {
                    p.offen.push("Elektrische Kennwerte des Moduls fehlen".into());
                }
                if t.is_none() {
                    p.offen.push("Zelltemperaturen für die Auslegung fehlen".into());
                }
            }
        }
        if stand(&x.feld).is_some_and(|f| f.fehler.is_none() && x.seite >= f.seiten.len()) {
            p.fehler.push("Das Feld hat keine Gegenseite".into());
        }
        out.straenge.push(p);
    }
    for w in &s.wechselrichter {
        for nr in 1..=w.eingaenge {
            let hier: Vec<_> = s.straenge.iter().filter(|x| x.wechselrichter == w.id && x.eingang == nr).collect();
            if hier.is_empty() {
                continue;
            }
            let mut p = Pruefstand { name: eingangsname(w, nr), ..Default::default() };
            let summe = |f: fn(&Strom) -> f64| -> Option<f64> {
                hier.iter().map(|x| Some(x.parallel as f64 * f(modul(x)?.strom.as_ref()?))).sum()
            };
            match (summe(|m| m.impp), summe(|m| m.isc)) {
                (Some(i), Some(k)) => {
                    let v = |was, wert, grenze| Vergleich { was, wert, grenze, einheit: "A", mindestens: false };
                    p.vergleiche = vec![v("Betriebsstrom", i, w.imax), v("Kurzschlussstrom", k, w.iscmax)];
                }
                _ => p.offen.push("Elektrische Kennwerte des Moduls fehlen".into()),
            }
            let lage = |x: &Strang| {
                let f = stand(&x.feld)?;
                Some((f.neigung, f.seiten.get(x.seite)?.plan))
            };
            let ungleich = |f: &dyn Fn(&Strang, &Strang) -> bool| hier.iter().any(|x| f(hier[0], x));
            if ungleich(&|x, y| x.module != y.module) {
                p.fehler.push("Parallele Stränge haben verschieden viele Module".into());
            }
            if ungleich(&|x, y| modul(x).map(|m| &m.id) != modul(y).map(|m| &m.id)) {
                p.fehler.push("Parallele Stränge haben verschiedene Module".into());
            }
            if ungleich(&|x, y| match (lage(x), lage(y)) {
                (Some(x), Some(y)) => {
                    (x.0 - y.0).abs() > 0.1 || ((x.1 - y.1 + 180.).rem_euclid(360.) - 180.).abs() > 0.1
                }
                _ => false,
            }) {
                p.fehler.push("Parallele Stränge blicken in verschiedene Richtungen".into());
            }
            if hier.iter().map(|x| x.parallel).sum::<u32>() > 2 {
                p.offen.push("Ab drei parallelen Strängen Rückstrom und Strangsicherung prüfen".into());
            }
            out.eingaenge.push(p);
        }
    }
    for f in a.felder.iter().filter(|f| f.art == Art::Photovoltaik && f.fehler.is_none()) {
        for (i, x) in f.seiten.iter().enumerate() {
            let im: usize = verschaltet(s, f, i);
            let name = if f.doppelt() { format!("{} {}", f.name, x.text()) } else { f.name.clone() };
            if im > x.anzahl {
                out.offen.push(format!("{name}: Stränge brauchen {im} Module, belegt sind {}", x.anzahl));
            } else if im < x.anzahl {
                out.offen.push(format!("{name}: {} von {} Modulen ohne Strang", x.anzahl - im, x.anzahl));
            }
        }
    }
    out
}
/// Module eines Felds, die in Strängen stehen.
fn verschaltet(s: &Solaranlage, f: &Feldstand, seite: usize) -> usize {
    let hier = s.straenge.iter().filter(|x| x.feld == f.id && x.seite == seite);
    hier.map(|x| (x.module * x.parallel) as usize).sum()
}

/// Strangliste für die Mengen.
pub(crate) fn tabelle(b: &Book, m: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    if b.solar.straenge.is_empty() {
        return None;
    }
    let t = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    let offen = || t("offen", "da definire", "open", "à définir");
    let wert = |v: f64| if m.lang == 2 { zahl(v, 1).replace(',', ".") } else { zahl(v, 1) };
    let p = auslegen(b, &super::auswerten(b));
    let zeile = |x: &Strang, stand: &Pruefstand| {
        let w = b.solar.wechselrichter.iter().find(|w| w.id == x.wechselrichter);
        let kreis = w.map(|w| eingangsname(w, x.eingang)).unwrap_or_default();
        let kreis = p.eingaenge.iter().find(|e| e.name == kreis);
        let spannung = |i: usize| stand.vergleiche.get(i).map_or_else(offen, |v| wert(v.wert));
        let strom = |i: usize| kreis.and_then(|k| k.vergleiche.get(i)).map_or_else(offen, |v| wert(v.wert));
        let alle = [Some(stand), kreis];
        let ergebnis = if alle.iter().flatten().any(|p| !p.passt()) {
            t("Grenze verletzt", "limite superato", "limit violated", "limite dépassée")
        } else if alle.iter().flatten().any(|p| !p.offen.is_empty()) {
            offen()
        } else {
            t("passt", "conforme", "within limits", "conforme")
        };
        vec![
            x.name.clone(),
            b.solar.feld(&x.feld).map_or_else(offen, |f| f.name.clone()),
            x.module.to_string(),
            x.parallel.to_string(),
            w.map_or_else(offen, |w| format!("{} · {}", w.name, x.eingang)),
            spannung(0),
            spannung(1),
            spannung(2),
            strom(0),
            strom(1),
            ergebnis,
        ]
    };
    Some(crate::mengen::Table {
        title: t("PV-Stränge", "Stringhe fotovoltaiche", "PV strings", "Chaînes photovoltaïques"),
        columns: vec![
            t("Strang", "Stringa", "String", "Chaîne"),
            t("Modulfeld", "Campo moduli", "Module field", "Champ de modules"),
            t("Module in Reihe", "Moduli in serie", "Modules in series", "Modules en série"),
            t("Parallel", "In parallelo", "In parallel", "En parallèle"),
            t("Wechselrichter · Eingang", "Inverter · Ingresso", "Inverter · Input", "Onduleur · Entrée"),
            t("Leerlauf V", "A vuoto V", "Open circuit V", "Circuit ouvert V"),
            t("MPP bei Hitze V", "MPP a caldo V", "MPP hot V", "MPP à chaud V"),
            t("MPP bei Kälte V", "MPP a freddo V", "MPP cold V", "MPP à froid V"),
            t("Betriebsstrom Eingang A", "Corrente ingresso A", "Input current A", "Courant d'entrée A"),
            t("Kurzschluss Eingang A", "Cortocircuito ingresso A", "Input short circuit A", "Court-circuit entrée A"),
            t("Prüfung", "Verifica", "Check", "Contrôle"),
        ],
        rows: b.solar.straenge.iter().zip(&p.straenge).map(|(x, p)| zeile(x, p)).collect(),
        info: t(
            "Spannungen bei den belegten Zelltemperaturen, Ströme bei Standardprüfbedingungen. Ohne Leitungen, Schutzorgane und Einspeisung.",
            "Tensioni alle temperature di cella documentate, correnti in condizioni di prova standard. Senza cavi, protezioni e immissione.",
            "Voltages at the documented cell temperatures, currents at standard test conditions. Without cables, protection and grid feed.",
            "Tensions aux températures de cellule documentées, courants aux conditions d'essai standard. Sans câbles, protections ni injection.",
        ),
    })
}
pub(super) fn eingangsname(w: &Wechselrichter, nr: u32) -> String {
    format!("{} · Eingang {nr}", w.name)
}
