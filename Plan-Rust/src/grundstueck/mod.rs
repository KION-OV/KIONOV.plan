//! ENT-02 · Baugrundstück aus Kataster und OpenStreetMap.
//!
//! Amtliche Flurstücke, nicht amtlicher Kontext (OSM, Kartenausschnitt)
//! und die bearbeitbare Lage im Projekt bleiben getrennte Daten. Die
//! amtlichen Koordinaten werden nach dem Einlesen nie verändert. Alle
//! Änderungen laufen über [`Schritt`], gleich ob sie aus der Oberfläche
//! oder von einem Agenten kommen, und werden als ein Projektschritt
//! gespeichert. Es gibt keinen Netzabruf.
use crate::kern::Pt;
use crate::vermessung::{Placement, System};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub(crate) mod auflagen; // LAND-04
pub(crate) mod austausch; // LAND-03
pub(crate) mod beispiel;
pub(crate) mod bezug;
pub(crate) mod dialog;
pub(crate) mod einlesen;
pub(crate) mod fachauftrag;
pub(crate) mod flurstuecke; // LAND-03
mod pruefung;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod landtest; // LAND-03
pub(crate) mod umgebung; // LAND-03

pub(crate) use bezug::{Bezug, XY};
pub(crate) use einlesen::Format;
pub(crate) use pruefung::{Meldung, Stufe, Thema};

type R<T> = Result<T, String>;

const MAX_AUSWAHL: usize = 24;
const FANG: f64 = 0.5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Quelle {
    pub datei: String,
    pub format: Format,
    /// Bezugssystem der Datei vor einer Umrechnung.
    pub bezug: Bezug,
    /// Quellen- und Lizenzhinweis. Für Kontext Pflicht.
    pub hinweis: String,
    /// SHA-256 der eingelesenen Datei.
    pub pruefsumme: String,
    /// Meldungen beim Einlesen, etwa Aliase oder Zonenwechsel.
    #[serde(default)]
    pub meldungen: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Flurstueck {
    pub kennung: String,
    /// Gitterkoordinaten Ost/Nord in Metern, ohne Schlusspunkt.
    pub aussen: Vec<XY>,
    #[serde(default)]
    pub innen: Vec<Vec<XY>>,
}
impl Flurstueck {
    pub(crate) fn flaeche(&self) -> f64 {
        einlesen::flaeche_signiert(&self.aussen).abs()
            - self.innen.iter().map(|r| einlesen::flaeche_signiert(r).abs()).sum::<f64>()
    }
    fn punkte(&self) -> impl Iterator<Item = &XY> {
        self.aussen.iter().chain(self.innen.iter().flatten())
    }
}

/// Amtlicher Bestand. Nach dem Einlesen unveränderlich.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kataster {
    /// System der gespeicherten Koordinaten nach einer Umrechnung.
    pub bezug: Bezug,
    pub quelle: Quelle,
    pub flurstuecke: Vec<Flurstueck>,
}
impl Kataster {
    pub(crate) fn finden(&self, k: &str) -> Option<&Flurstueck> {
        self.flurstuecke.iter().find(|f| f.kennung == k)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum KontextArt {
    Osm,
    Karte,
    Plan,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Linie {
    pub art: String,
    pub punkte: Vec<XY>,
    pub geschlossen: bool,
}

/// Georeferenz eines lokalen Kartenbilds. Das Bild selbst bleibt eine
/// externe Datei, festgehalten über Name und Prüfsumme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Karte {
    pub breite_px: u32,
    pub hoehe_px: u32,
    pub dpi: f64,
    /// Gitterkoordinate der linken oberen Bildecke.
    pub ursprung: XY,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kontext {
    /// System der gespeicherten Koordinaten nach einer Umrechnung.
    pub bezug: Bezug,
    pub quelle: Quelle,
    pub art: KontextArt,
    pub linien: Vec<Linie>,
    #[serde(default)]
    pub karte: Option<Karte>,
    /// Kartenbild: Richtung von Bild oben, im Uhrzeigersinn ab Gitternord.
    /// Vektordaten: Gitternord nach geografisch Nord (Meridiankonvergenz).
    pub nord: f64,
    /// Kartenmaßstab 1:n. Vektordaten haben keinen Kartenmaßstab.
    pub massstab: Option<u32>,
    /// Punktmaßstab der Abbildung an der Stelle, etwa 0,9996.
    pub faktor: f64,
}
impl Kontext {
    pub(crate) fn meter_je_px(&self) -> Option<f64> {
        Some(self.massstab? as f64 * 0.0254 / self.karte.as_ref()?.dpi)
    }
}

/// Lage des lokalen Zeichnungsursprungs im Gitter. Bearbeitbar, ohne die
/// amtlichen Koordinaten zu verändern. Maßstab 1, wie die IFC-Ausgabe.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lage {
    pub ursprung: XY,
    /// Winkel der lokalen X-Achse ab Gitterost gegen den Uhrzeigersinn.
    pub drehung: f64,
}
impl Lage {
    pub(crate) fn placement(self) -> Placement {
        Placement {
            local: [0.; 3],
            grid: [self.ursprung[0], self.ursprung[1], 0.],
            angle: self.drehung,
            scale: 1.,
        }
    }
    pub(crate) fn gitter(self, p: Pt) -> XY {
        let q = self.placement().map([p.x, p.y, 0.]);
        [q[0], q[1]]
    }
    pub(crate) fn lokal(self, p: XY) -> Pt {
        let q = self.placement().inverse([p[0], p[1], 0.]);
        Pt::new(q[0], q[1])
    }
    /// Übernimmt die Lage aus der Projektvermessung, wenn beide Systeme
    /// übereinstimmen und die Vermessung ohne Maßstab arbeitet.
    pub(crate) fn aus_vermessung(s: &System, bezug: Bezug) -> R<Self> {
        let e = Bezug::erkennen(&s.crs)
            .map_err(|e| format!("Projektvermessung: {e}"))?;
        if e.bezug != bezug {
            return Err(format!(
                "Falsches Bezugssystem: Die Vermessung nutzt {}, das Grundstück {}.",
                e.bezug.text(),
                bezug.text()
            ));
        }
        if !s.exact_ifc() {
            return Err("Die Vermessung hat einen Maßstab ungleich 1. Lage manuell festlegen.".into());
        }
        let o = s.placement.map([0.; 3]);
        Ok(Self { ursprung: [o[0], o[1]], drehung: s.placement.angle })
    }
}

/// Unabhängig gemessene Strecke zwischen zwei Grenzpunkten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kontrollstrecke {
    pub name: String,
    pub von: XY,
    pub bis: XY,
    /// In der Örtlichkeit gemessene Horizontalstrecke in Metern.
    pub gemessen: f64,
    pub toleranz: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grundstueck {
    /// Metrisches Zielsystem aller gespeicherten Koordinaten.
    pub bezug: Bezug,
    #[serde(default)]
    pub kataster: Option<Kataster>,
    #[serde(default)]
    pub kontext: Vec<Kontext>,
    #[serde(default)]
    pub auswahl: Vec<String>,
    #[serde(default)]
    pub lage: Option<Lage>,
    #[serde(default)]
    pub kontrollen: Vec<Kontrollstrecke>,
    /// LAND-03 · Eingriffe auf dem unveränderten Kataster.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entwurf: Vec<flurstuecke::Eingriff>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flaechen: Vec<flurstuecke::Flaechenangabe>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ebenen: Vec<umgebung::Ebene>,
    /// LAND-04
    #[serde(default, skip_serializing_if = "auflagen::Auflagen::ist_leer")]
    pub auflagen: auflagen::Auflagen,
}

/// Gemeinsame Fachoperationen für Oberfläche und Agenten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Schritt {
    Kataster(Kataster),
    KatasterEntfernen,
    Kontext(Kontext),
    KontextEntfernen(usize),
    Waehlen(Vec<String>),
    Lage(Lage),
    Kontrolle(Kontrollstrecke),
    KontrolleEntfernen(usize),
    /// LAND-03
    Flurstuecke(flurstuecke::Vorgang),
    Umgebung(umgebung::Vorgang),
    /// Von PLAN geschriebene Austauschdatei übernehmen.
    Einlesen(Box<Grundstueck>),
    /// LAND-04
    Auflagen(auflagen::Vorgang),
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}
fn sauber(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().to_owned()
}
/// Zahl mit Dezimalkomma, ohne negative Null.
pub(crate) fn de(v: f64, stellen: usize) -> String {
    let t = format!("{v:.stellen$}");
    let null = !t.bytes().any(|c| (b'1'..=b'9').contains(&c));
    t.strip_prefix('-').filter(|_| null).unwrap_or(&t).replace('.', ",")
}
/// Datum als JJJJ-MM-TT oder leer, wenn es nicht bekannt ist.
fn stand_pruefen(t: &str, was: &str) -> R<()> {
    if t.is_empty() || crate::ausgabe::date_ok(t) {
        Ok(())
    } else {
        Err(format!("{was}: Datum als JJJJ-MM-TT eingeben oder leer lassen."))
    }
}
fn endlich(p: XY) -> bool {
    p.iter().all(|v| v.is_finite())
}
fn kreuzen(a: XY, b: XY, c: XY, d: XY) -> bool {
    let o = |p: XY, q: XY, r: XY| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let (d1, d2, d3, d4) = (o(a, b, c), o(a, b, d), o(c, d, a), o(c, d, b));
    d1 * d2 < 0. && d3 * d4 < 0.
}
/// Einfache, schnittfreie Ringe mit Fläche.
pub(crate) fn ring_pruefen(r: &[XY], was: &str) -> R<()> {
    if r.len() < 3 || !r.iter().all(|&p| endlich(p)) {
        return Err(format!("{was}: mindestens drei Punkte mit endlichen Koordinaten."));
    }
    if r.len() > 5000 {
        return Err(format!("{was}: höchstens 5.000 Punkte je Ring."));
    }
    if einlesen::flaeche_signiert(r).abs() < 0.01 {
        return Err(format!("{was}: Ring ohne Fläche."));
    }
    let n = r.len();
    for i in 0..n {
        let (a, b) = (r[i], r[(i + 1) % n]);
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            if kreuzen(a, b, r[j], r[(j + 1) % n]) {
                return Err(format!("{was}: Kanten {} und {} schneiden sich.", i + 1, j + 1));
            }
        }
    }
    Ok(())
}
fn innen_punkt(p: XY, ring: &[XY]) -> bool {
    let mut c = false;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + n - 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            c = !c;
        }
    }
    c
}
fn ringe_kreuzen(a: &[XY], b: &[XY]) -> bool {
    (0..a.len()).any(|i| {
        (0..b.len()).any(|j| kreuzen(a[i], a[(i + 1) % a.len()], b[j], b[(j + 1) % b.len()]))
    })
}

impl Flurstueck {
    fn pruefen(&self, bezug: Bezug) -> R<()> {
        let k = &self.kennung;
        if k.is_empty() || k.chars().count() > 80 {
            return Err("Jedes Flurstück braucht eine Kennung mit höchstens 80 Zeichen.".into());
        }
        ring_pruefen(&self.aussen, &format!("Flurstück {k}"))?;
        if self.innen.len() > 200 {
            return Err(format!("Flurstück {k}: höchstens 200 Innenringe."));
        }
        for (i, h) in self.innen.iter().enumerate() {
            ring_pruefen(h, &format!("Flurstück {k}, Innenring {}", i + 1))?;
            if ringe_kreuzen(h, &self.aussen) || !h.iter().all(|&p| innen_punkt(p, &self.aussen)) {
                return Err(format!("Flurstück {k}: Innenring {} liegt nicht vollständig innerhalb der Grenze.", i + 1));
            }
        }
        if let Some(p) = self.punkte().find(|&&p| !bezug.plausibel(p)) {
            return Err(format!(
                "Falsches Bezugssystem: Flurstück {k} hat {:.1}/{:.1}, das passt nicht zu {}.",
                p[0],
                p[1],
                bezug.text()
            ));
        }
        Ok(())
    }
}

fn quelle_pruefen(q: &Quelle, pflicht: bool) -> R<()> {
    if q.datei.trim().is_empty() || q.datei.chars().count() > 160 || q.pruefsumme.len() != 64 {
        return Err("Quelle mit Dateiname und Prüfsumme angeben.".into());
    }
    if pflicht && q.hinweis.trim().len() < 3 {
        return Err(format!("{}: Quellenhinweis angeben, etwa Herausgeber, Lizenz und Stand.", q.datei));
    }
    if q.hinweis.chars().count() > 240 {
        return Err("Quellenhinweis auf 240 Zeichen kürzen.".into());
    }
    Ok(())
}

impl Grundstueck {
    pub(crate) fn neu(bezug: Bezug) -> R<Self> {
        if !bezug.metrisch() {
            return Err("Das Grundstück braucht ein metrisches Bezugssystem.".into());
        }
        Ok(Self { bezug, kataster: None, kontext: vec![], auswahl: vec![], lage: None, kontrollen: vec![], entwurf: vec![], flaechen: vec![], ebenen: vec![], auflagen: Default::default() })
    }
    pub(crate) fn ist_leer(&self) -> bool {
        self.kataster.is_none() && self.kontext.is_empty() && self.ebenen.is_empty() && self.auflagen.ist_leer()
    }
    pub(crate) fn validate(&self) -> R<()> {
        if !self.bezug.metrisch() {
            return Err("Das Grundstück braucht ein metrisches Bezugssystem.".into());
        }
        let mut namen = BTreeSet::new();
        if let Some(k) = &self.kataster {
            quelle_pruefen(&k.quelle, false)?;
            if k.bezug != self.bezug {
                return Err("Falsches Bezugssystem: Kataster und Grundstück unterscheiden sich.".into());
            }
            if k.flurstuecke.is_empty() || k.flurstuecke.len() > 5000 {
                return Err("Das Kataster braucht 1 bis 5.000 Flurstücke.".into());
            }
            for f in &k.flurstuecke {
                f.pruefen(self.bezug)?;
                if !namen.insert(f.kennung.as_str()) {
                    return Err(format!("Flurstück {} ist doppelt vorhanden.", f.kennung));
                }
            }
        }
        if self.kataster.is_none() && !self.entwurf.is_empty() {
            return Err("Ein Entwurf braucht das Kataster, auf dem er beruht.".into());
        }
        let stand = if self.entwurf.is_empty() { vec![] } else { self.parzellen()? };
        if !self.entwurf.is_empty() {
            namen = stand.iter().map(|p| p.flurstueck.kennung.as_str()).collect();
        }
        if self.flaechen.len() > 500 {
            return Err("Höchstens 500 Flächenangaben.".into());
        }
        self.flaechen.iter().try_for_each(|a| a.pruefen())?;
        self.ebenen_validieren()?;
        self.auflagen.validate(self.bezug)?;
        if self.auswahl.len() > MAX_AUSWAHL {
            return Err(format!("Höchstens {MAX_AUSWAHL} Flurstücke wählen."));
        }
        let mut gewaehlt = BTreeSet::new();
        for a in &self.auswahl {
            if !namen.contains(a.as_str()) || !gewaehlt.insert(a) {
                return Err(format!("Gewähltes Flurstück {a} fehlt im Kataster oder ist doppelt."));
            }
        }
        if let Some(l) = self.lage {
            if !endlich(l.ursprung) || !self.bezug.plausibel(l.ursprung) || !(-360.0..=360.).contains(&l.drehung) {
                return Err(format!("Lage: Ursprung in {} und Drehung zwischen −360° und 360° angeben.", self.bezug.text()));
            }
        } else if !self.auswahl.is_empty() {
            return Err("Für gewählte Flurstücke eine Lage im Projekt festlegen.".into());
        }
        if self.kontext.len() > 12 {
            return Err("Höchstens 12 Kontextebenen verwenden.".into());
        }
        for k in &self.kontext {
            quelle_pruefen(&k.quelle, true)?;
            if k.bezug != self.bezug {
                return Err("Falsches Bezugssystem: Kontext und Grundstück unterscheiden sich.".into());
            }
            if !(-180.0..=180.).contains(&k.nord) || !(0.99..=1.01).contains(&k.faktor) {
                return Err(format!("{}: Nordrichtung oder Maßstabsfaktor prüfen.", k.quelle.datei));
            }
            if k.linien.iter().any(|l| l.punkte.len() < 2 || !l.punkte.iter().all(|&p| endlich(p) && self.bezug.plausibel(p))) {
                return Err(format!("Falsches Bezugssystem: Kontext {} passt nicht zu {}.", k.quelle.datei, self.bezug.text()));
            }
            match (k.art, &k.karte, k.massstab) {
                (KontextArt::Karte, Some(c), Some(m)) => {
                    if !(100..=100_000).contains(&m) || !(50.0..=1200.).contains(&c.dpi) || c.breite_px == 0 || c.hoehe_px == 0 || c.breite_px > 20_000 || c.hoehe_px > 20_000 || !self.bezug.plausibel(c.ursprung) {
                        return Err(format!("{}: Maßstab 1:100 bis 1:100.000, 50 bis 1.200 dpi und Ursprung im Projektbezug angeben.", k.quelle.datei));
                    }
                }
                (KontextArt::Karte, ..) => return Err("Kartenausschnitt braucht Maßstab, Auflösung und Ursprung.".into()),
                (_, None, None) => {}
                _ => return Err("Vektorkontext hat keinen Kartenmaßstab.".into()),
            }
        }
        if self.kontrollen.len() > 32 {
            return Err("Höchstens 32 Kontrollstrecken.".into());
        }
        for c in &self.kontrollen {
            if c.name.trim().is_empty() || c.name.chars().count() > 40 {
                return Err("Kontrollstrecke benennen.".into());
            }
            if !(0.1..=10_000.).contains(&c.gemessen) || !(0.001..=1.).contains(&c.toleranz) || !endlich(c.von) || !endlich(c.bis) {
                return Err(format!("{}: Strecke 0,1 bis 10.000 m und Toleranz 1 mm bis 1 m angeben.", c.name));
            }
        }
        Ok(())
    }

    /// Wendet einen Schritt auf eine Kopie an und übernimmt sie nur
    /// vollständig geprüft. Das Ergebnis ist eine kurze Protokollzeile.
    pub(crate) fn anwenden(&mut self, s: Schritt) -> R<String> {
        let mut n = self.clone();
        let text = match s {
            Schritt::Kataster(k) => {
                if k.bezug != self.bezug {
                    return Err(format!("Falsches Bezugssystem: Kataster liegt in {}, das Grundstück in {}.", k.bezug.text(), self.bezug.text()));
                }
                // Ein Entwurf muss auch auf dem neuen Bestand aufgehen.
                let stand = flurstuecke::rechnen(&k, &n.entwurf).map_err(|e| format!("Die Entwürfe passen nicht zum neuen Kataster. Zuerst aufheben. {e}"))?;
                let fehlend: Vec<String> = n.auswahl.iter().filter(|a| flurstuecke::finden(&stand, a).is_none()).cloned().collect();
                n.auswahl.retain(|a| flurstuecke::finden(&stand, a).is_some());
                let t = format!(
                    "Kataster {} mit {} Flurstücken eingelesen{}.",
                    k.quelle.datei,
                    k.flurstuecke.len(),
                    if fehlend.is_empty() { String::new() } else { format!(". Nicht mehr enthalten: {}", fehlend.join(", ")) }
                );
                n.kataster = Some(k);
                t
            }
            Schritt::KatasterEntfernen => {
                if !n.entwurf.is_empty() {
                    return Err("Auf dem Kataster beruhen Entwürfe. Diese zuerst aufheben.".into());
                }
                n.kataster = None;
                n.auswahl.clear();
                "Kataster entfernt. Kontext, Lage und Kontrollstrecken bleiben.".into()
            }
            Schritt::Kontext(k) => {
                if k.bezug != self.bezug {
                    return Err(format!("Falsches Bezugssystem: Kontext liegt in {}, das Grundstück in {}.", k.bezug.text(), self.bezug.text()));
                }
                let t = format!("Kontext {} ({}) zugeordnet.", k.quelle.datei, k.quelle.hinweis);
                n.kontext.push(k);
                t
            }
            Schritt::KontextEntfernen(i) => {
                if i >= n.kontext.len() {
                    return Err("Kontext nicht vorhanden.".into());
                }
                format!("Kontext {} entfernt.", n.kontext.remove(i).quelle.datei)
            }
            Schritt::Waehlen(liste) => {
                let stand = n.parzellen()?;
                if stand.is_empty() {
                    return Err("Zuerst ein Kataster einlesen.".into());
                }
                let mut neu: Vec<String> = Vec::new();
                for a in liste {
                    let a = a.trim().to_owned();
                    if flurstuecke::finden(&stand, &a).is_none() {
                        return Err(format!("Flurstück {a} ist im Kataster nicht enthalten."));
                    }
                    if !neu.contains(&a) {
                        neu.push(a);
                    }
                }
                if n.lage.is_none() && !neu.is_empty() {
                    // Erste Lage: linke untere Ecke der Auswahl auf ganze Meter.
                    let mut min = [f64::INFINITY; 2];
                    for f in neu.iter().filter_map(|a| flurstuecke::finden(&stand, a)) {
                        for p in &f.flurstueck.aussen {
                            min = [min[0].min(p[0]), min[1].min(p[1])];
                        }
                    }
                    n.lage = Some(Lage { ursprung: [min[0].floor(), min[1].floor()], drehung: 0. });
                }
                n.auswahl = neu;
                if n.auswahl.is_empty() {
                    "Auswahl aufgehoben.".into()
                } else {
                    format!("Flurstücke {} gewählt.", n.auswahl.join(", "))
                }
            }
            Schritt::Lage(l) => {
                n.lage = Some(l);
                format!("Lage: Ursprung {:.3} / {:.3}, Drehung {:.4}°.", l.ursprung[0], l.ursprung[1], l.drehung)
            }
            Schritt::Kontrolle(mut c) => {
                c.name = sauber(&c.name, 40);
                let t = format!("Kontrollstrecke {} mit {:.3} m eingetragen.", c.name, c.gemessen);
                if n.kontrollen.iter().any(|q| q.name == c.name) {
                    return Err("Kontrollstrecke mit diesem Namen ist bereits vorhanden.".into());
                }
                n.kontrollen.push(c);
                t
            }
            Schritt::KontrolleEntfernen(i) => {
                if i >= n.kontrollen.len() {
                    return Err("Kontrollstrecke nicht vorhanden.".into());
                }
                format!("Kontrollstrecke {} entfernt.", n.kontrollen.remove(i).name)
            }
            Schritt::Flurstuecke(v) => flurstuecke::anwenden(&mut n, v)?,
            Schritt::Umgebung(v) => umgebung::anwenden(&mut n, v)?,
            Schritt::Einlesen(neu) => austausch::uebernehmen(&mut n, *neu)?,
            Schritt::Auflagen(v) => auflagen::anwenden(&mut n, v)?,
        };
        n.validate()?;
        *self = n;
        Ok(text)
    }

    /// Gewählte Flurstücke im aktuellen Stand aus Kataster und Entwurf.
    pub(crate) fn gewaehlt(&self) -> Vec<Flurstueck> {
        if self.entwurf.is_empty() {
            return self
                .kataster
                .as_ref()
                .map(|k| self.auswahl.iter().filter_map(|a| k.finden(a)).cloned().collect())
                .unwrap_or_default();
        }
        let stand = self.parzellen().unwrap_or_default();
        self.auswahl.iter().filter_map(|a| flurstuecke::finden(&stand, a)).map(|p| p.flurstueck.clone()).collect()
    }

    /// Nächster amtlicher Grenzpunkt innerhalb von 0,5 m.
    pub(crate) fn grenzpunkt(&self, p: XY) -> Option<XY> {
        let k = self.kataster.as_ref()?;
        k.flurstuecke
            .iter()
            .flat_map(|f| f.punkte())
            .map(|&q| (q, (q[0] - p[0]).hypot(q[1] - p[1])))
            .filter(|&(_, d)| d <= FANG)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(q, _)| q)
    }

    /// Umriss der gewählten Flurstücke in lokalen Metern für Gelände,
    /// Handskizze (ENT-03) und Flurstücksbearbeitung (LAND-03).
    pub(crate) fn umriss_lokal(&self) -> R<Vec<Vec<Vec<Pt>>>> {
        let lage = self.lage.ok_or("Zuerst Flurstücke wählen.")?;
        let teile = pruefung::vereinigung(&self.gewaehlt().iter().collect::<Vec<_>>());
        if teile.is_empty() {
            return Err("Zuerst Flurstücke wählen.".into());
        }
        Ok(teile
            .into_iter()
            .map(|s| s.into_iter().map(|r| r.into_iter().map(|p| lage.lokal(p)).collect()).collect())
            .collect())
    }
}

// ------------------------------------------------------------ Einlesen

/// Erkennt das Bezugssystem einer Datei und prüft, ob die Werte dazu
/// passen. Liefert das Dateisystem und gesammelte Hinweise.
fn bezug_der_datei(roh: &einlesen::Roh, gewaehlt: Option<Bezug>) -> R<(Bezug, Vec<String>)> {
    let mut hinweise = roh.meldungen.clone();
    let erster = einlesen::erster_punkt(roh).ok_or("Die Datei enthält keine verwendbare Geometrie.")?;
    let datei = roh.bezug.as_ref().map(|e| e.bezug);
    if let Some(h) = roh.bezug.as_ref().and_then(|e| e.hinweis.clone()) {
        hinweise.push(h);
    }
    let bezug = match (datei, gewaehlt) {
        (Some(d), Some(g)) if d != g => {
            return Err(format!(
                "Falsches Bezugssystem: Die Datei nennt {}, gewählt ist {}.",
                d.text(),
                g.text()
            ))
        }
        (Some(d), _) => d,
        (None, Some(g)) => g,
        (None, None) => {
            let v = Bezug::vermutet(erster);
            return Err(format!(
                "Bezugssystem fehlt in der Datei. Bitte wählen{}.",
                if v.is_empty() {
                    String::new()
                } else {
                    format!(" · die Werte passen zu {}", v.iter().map(|b| format!("EPSG:{}", b.epsg())).collect::<Vec<_>>().join(" oder "))
                }
            ));
        }
    };
    let alle = roh
        .flaechen
        .iter()
        .flat_map(|f| f.ringe.iter().flatten())
        .chain(roh.linien.iter().flat_map(|l| l.punkte.iter()));
    for &p in alle {
        if !bezug.plausibel(p) {
            let v = Bezug::vermutet(p);
            return Err(format!(
                "Falsches Bezugssystem: {:.3}/{:.3} passt nicht zu {}{}.",
                p[0],
                p[1],
                bezug.text(),
                if v.is_empty() {
                    ". Einheit und Achsenfolge prüfen".into()
                } else {
                    format!(". Die Werte sprechen für {}", v.iter().map(|b| b.text()).collect::<Vec<_>>().join(" oder "))
                }
            ));
        }
    }
    // Mitteleuropa und Italien: Breite 35–72°, Länge −25–45°. Liegt der
    // erste Wert im Breiten- und der zweite im Längenbereich, sind die
    // Achsen vertauscht.
    if bezug == Bezug::Wgs84 {
        let [x, y] = erster;
        if (35.0..=72.).contains(&x) && (-25.0..35.).contains(&y) {
            return Err("Falsches Bezugssystem: Breite und Länge scheinen vertauscht. Achsenfolge der Datei prüfen.".into());
        }
    }
    if bezug.gauss_boaga() {
        hinweise.push(format!("{} erkannt. Ohne amtliche Datumsverschiebung nur im gleichen System verwendbar.", bezug.text()));
    }
    Ok((bezug, hinweise))
}

fn ziel_fuer(bezug: Bezug, ziel: Option<Bezug>, roh: &einlesen::Roh) -> Bezug {
    ziel.unwrap_or_else(|| {
        if bezug.metrisch() {
            bezug
        } else {
            Bezug::utm_fuer(einlesen::erster_punkt(roh).map_or(9., |p| p[0]))
        }
    })
}

fn projizieren(r: &[XY], von: Bezug, nach: Bezug) -> R<Vec<XY>> {
    r.iter().map(|&p| bezug::umrechnen(von, nach, p)).collect()
}

/// Liest amtliche Flurstücke aus GeoJSON, DXF oder GML und rechnet sie in
/// das Zielsystem um. `ziel` ist das System eines vorhandenen Grundstücks.
pub(crate) fn kataster_lesen(datei: &str, bytes: &[u8], gewaehlt: Option<Bezug>, ziel: Option<Bezug>) -> R<Kataster> {
    let format = Format::aus_endung(datei)?;
    if !matches!(format, Format::GeoJson | Format::Dxf | Format::Gml) {
        return Err("Kataster als GeoJSON, DXF oder GML einlesen. OSM ist Kontext, kein amtlicher Bestand.".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Bitte UTF-8 verwenden.")?;
    if format == Format::GeoJson && austausch::erkannt(text) {
        return Err("Diese Datei hat PLAN geschrieben und kann Entwürfe enthalten. Bitte unter „Flurstücke“ mit „Austausch einlesen“ öffnen.".into());
    }
    let roh = einlesen::lesen(format, text)?;
    if roh.osm {
        return Err("Die Datei stammt aus OpenStreetMap. Als Kontext zuordnen, nicht als Kataster.".into());
    }
    if roh.flaechen.is_empty() {
        return Err("Keine geschlossenen Flurstücke gefunden.".into());
    }
    let (von, mut meldungen) = bezug_der_datei(&roh, gewaehlt)?;
    let nach = ziel_fuer(von, ziel, &roh);
    if von != nach {
        meldungen.push(format!("Von {} nach {} umgerechnet.", von.text(), nach.text()));
    }
    let mut flurstuecke: Vec<Flurstueck> = Vec::new();
    let mut namen = BTreeSet::new();
    for f in &roh.flaechen {
        let mut ringe = f.ringe.iter().map(|r| projizieren(r, von, nach));
        let aussen = ringe.next().ok_or("Flurstück ohne Grenze.")??;
        let innen = ringe.collect::<R<Vec<_>>>()?;
        let mut kennung = sauber(&f.kennung, 80);
        if kennung.is_empty() {
            kennung = format!("F{}", flurstuecke.len() + 1);
        }
        let basis = kennung.clone();
        let mut i = 2;
        while !namen.insert(kennung.clone()) {
            kennung = format!("{basis} ({i})");
            i += 1;
        }
        if kennung != basis {
            meldungen.push(format!("Kennung {basis} mehrfach vorhanden, als {kennung} geführt."));
        }
        let fs = Flurstueck { kennung, aussen, innen };
        fs.pruefen(nach)?;
        flurstuecke.push(fs);
    }
    let ringe: usize = flurstuecke.iter().map(|f| f.innen.len()).sum();
    if ringe > 0 {
        meldungen.push(format!("{ringe} Innenringe erkannt und von der Fläche abgezogen."));
    }
    Ok(Kataster {
        bezug: nach,
        quelle: Quelle {
            datei: sauber(datei, 160),
            format,
            bezug: von,
            hinweis: sauber(roh.hinweis.as_deref().unwrap_or("Amtliches Kataster laut Datei"), 240),
            pruefsumme: sha(bytes),
            meldungen,
        },
        flurstuecke,
    })
}

/// Ordnet einen OSM-Auszug oder einen anderen Vektorplan als Kontext zu.
pub(crate) fn kontext_lesen(datei: &str, bytes: &[u8], gewaehlt: Option<Bezug>, ziel: Option<Bezug>, hinweis: &str) -> R<Kontext> {
    let format = Format::aus_endung(datei)?;
    if format == Format::Karte {
        return Err("Kartenbilder über „Kartenausschnitt“ zuordnen.".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Bitte UTF-8 verwenden.")?;
    let roh = einlesen::lesen(format, text)?;
    let (von, mut meldungen) = bezug_der_datei(&roh, gewaehlt)?;
    let nach = ziel_fuer(von, ziel, &roh);
    if von != nach {
        meldungen.push(format!("Von {} nach {} umgerechnet.", von.text(), nach.text()));
    }
    let hinweis = if roh.osm {
        match roh.hinweis.as_deref().map(str::trim) {
            Some(h) if !h.is_empty() && h != einlesen::OSM_HINWEIS => format!("{} · {h}", einlesen::OSM_HINWEIS),
            _ => einlesen::OSM_HINWEIS.into(),
        }
    } else {
        let h = sauber(hinweis, 240);
        if h.len() >= 3 { h } else { roh.hinweis.clone().unwrap_or_default() }
    };
    if hinweis.trim().len() < 3 {
        return Err("Quellenhinweis angeben, etwa Herausgeber, Lizenz und Stand.".into());
    }
    let mut linien = Vec::new();
    for f in &roh.flaechen {
        for r in &f.ringe {
            linien.push(Linie { art: if roh.osm { "Fläche".into() } else { format!("Fläche {}", f.kennung) }, punkte: projizieren(r, von, nach)?, geschlossen: true });
        }
    }
    for l in &roh.linien {
        if l.punkte.len() >= 2 {
            linien.push(Linie { art: l.art.clone(), punkte: projizieren(&l.punkte, von, nach)?, geschlossen: l.geschlossen });
        }
    }
    if linien.is_empty() {
        return Err("Der Auszug enthält keine Linien oder Flächen.".into());
    }
    let mitte = pruefung::mitte(linien.iter().flat_map(|l| l.punkte.iter()));
    let (nord, faktor) = bezug::abbildung_bei(nach, mitte).map_or((0., 1.), |a| (a.konvergenz, a.faktor));
    Ok(Kontext {
        bezug: nach,
        quelle: Quelle { datei: sauber(datei, 160), format, bezug: von, hinweis: sauber(&hinweis, 240), pruefsumme: sha(bytes), meldungen },
        art: if roh.osm { KontextArt::Osm } else { KontextArt::Plan },
        linien,
        karte: None,
        nord,
        massstab: None,
        faktor,
    })
}

/// Angaben zu einem lokalen Kartenbild.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KartenAngabe {
    pub breite_px: u32,
    pub hoehe_px: u32,
    pub massstab: u32,
    pub dpi: f64,
    pub ursprung: XY,
    pub nord: f64,
    pub bezug: Bezug,
    pub hinweis: String,
}

/// Ordnet einen Kartenausschnitt mit Quellenhinweis, Bezugssystem,
/// Nordrichtung und Maßstab zu. Das Bild selbst wird nicht ausgewertet.
pub(crate) fn karte_zuordnen(datei: &str, bytes: &[u8], a: &KartenAngabe, ziel: Bezug) -> R<Kontext> {
    if Format::aus_endung(datei)? != Format::Karte {
        return Err("Kartenausschnitt als PNG oder JPEG wählen.".into());
    }
    let hinweis = sauber(&a.hinweis, 240);
    if hinweis.len() < 3 {
        return Err("Quellenhinweis zum Kartenausschnitt angeben, etwa Herausgeber, Lizenz und Stand.".into());
    }
    if !a.bezug.plausibel(a.ursprung) {
        return Err(format!("Falsches Bezugssystem: Der Ursprung passt nicht zu {}.", a.bezug.text()));
    }
    if a.bezug != ziel {
        return Err(format!("Falsches Bezugssystem: Kartenausschnitt in {} angeben, wie das Grundstück.", ziel.text()));
    }
    if !(-180.0..=180.).contains(&a.nord) {
        return Err("Nordrichtung zwischen −180° und 180° angeben.".into());
    }
    let m = a.massstab as f64 * 0.0254 / a.dpi;
    let karte = Karte { breite_px: a.breite_px, hoehe_px: a.hoehe_px, dpi: a.dpi, ursprung: a.ursprung };
    let (s, c) = a.nord.to_radians().sin_cos();
    let oben = [s, c];
    let rechts = [c, -s];
    let ecke = |u: f64, v: f64| [a.ursprung[0] + u * m * rechts[0] - v * m * oben[0], a.ursprung[1] + u * m * rechts[1] - v * m * oben[1]];
    let (w, h) = (a.breite_px as f64, a.hoehe_px as f64);
    let rahmen = vec![ecke(0., 0.), ecke(w, 0.), ecke(w, h), ecke(0., h)];
    let faktor = bezug::abbildung_bei(ziel, rahmen[0]).map_or(1., |x| x.faktor);
    let k = Kontext {
        bezug: ziel,
        quelle: Quelle { datei: sauber(datei, 160), format: Format::Karte, bezug: a.bezug, hinweis, pruefsumme: sha(bytes), meldungen: vec![] },
        art: KontextArt::Karte,
        linien: vec![Linie { art: "Kartenrahmen".into(), punkte: rahmen, geschlossen: true }],
        karte: Some(karte),
        nord: a.nord,
        massstab: Some(a.massstab),
        faktor,
    };
    let mut probe = Grundstueck::neu(ziel)?;
    probe.kontext.push(k.clone());
    probe.validate()?;
    Ok(k)
}
