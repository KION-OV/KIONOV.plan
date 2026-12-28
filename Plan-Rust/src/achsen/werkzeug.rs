//! Achsenwerkzeug im Grundriss (Taste I). Drei Arten: Achse ziehen, Achse
//! einfügen und Raster setzen. Dazu der Fang aller Zeichenwerkzeuge auf
//! Achskreuze und Achsen. Jeder Abschluss geht als [`Auftrag`].
use super::ansicht::Zeichen;
use super::{Achsraster, Auftrag, Linie, Schar, MINDEST, R};
use crate::kern::Pt;
use eframe::egui::Pos2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Modus {
    /// Blase oder Linie anfassen und verschieben.
    #[default]
    Verschieben,
    /// Ein Klick fügt eine Achse ein.
    Einfuegen(Schar),
    /// Ein Klick setzt ein neues Raster mit den Feldern aus dem Fenster.
    Raster,
}
impl Modus {
    pub(crate) const ALLE: [Self; 4] =
        [Self::Verschieben, Self::Einfuegen(Schar::Zahlen), Self::Einfuegen(Schar::Buchstaben), Self::Raster];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Verschieben => "Verschieben",
            Self::Einfuegen(Schar::Zahlen) => "Achse 1, 2, 3",
            Self::Einfuegen(Schar::Buchstaben) => "Achse A, B, C",
            Self::Raster => "Neues Raster",
        }
    }
    pub(crate) fn hinweis(self) -> &'static str {
        match self {
            Self::Verschieben => "Achse anfassen und ziehen. Oder anklicken, Maß tippen und Enter drücken. Gebundene Bauteile gehen in allen Geschossen mit.",
            Self::Einfuegen(_) => "Klick setzt eine Achse. Zwischen zwei Achsen entsteht eine Zwischenachse. Getippt gilt der Abstand zur Achse davor.",
            Self::Raster => "Klick setzt die Ecke mit Achse 1 und A. Feldweiten und Drehung stehen rechts.",
        }
    }
}

/// Achse unter dem Zeiger beim Ziehen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zug {
    pub achse: u32,
    /// Abstand des Griffs von der Achse, damit sie nicht springt.
    pub griff: f64,
    pub um: f64,
}

/// Sitzungszustand. Nicht im Projekt gespeichert.
#[derive(Clone, Debug)]
pub(crate) struct Werkzeug {
    pub(crate) aktiv: bool,
    pub(crate) modus: Modus,
    /// Achsen in Grundriss und Fang ausblenden.
    pub(crate) verborgen: bool,
    pub(crate) gewaehlt: Option<u32>,
    /// Raster, das im Fenster offen ist und neue Achsen erhält.
    pub(crate) raster: u32,
    pub(crate) zug: Option<Zug>,
    /// Höhere Achsen beim Verschieben mitnehmen.
    pub(crate) folgende: bool,
    /// Getipptes Maß am Zeiger.
    pub(crate) eingabe: String,
    /// Felder und Drehung für ein neues Raster.
    pub(crate) felder: [String; 2],
    pub(crate) drehung: f64,
}
impl Default for Werkzeug {
    fn default() -> Self {
        Self {
            aktiv: false,
            modus: Modus::default(),
            verborgen: false,
            gewaehlt: None,
            raster: 0,
            zug: None,
            folgende: false,
            eingabe: String::new(),
            felder: ["4 x 6,00".into(), "3 x 5,00".into()],
            drehung: 0.,
        }
    }
}

impl Werkzeug {
    /// Bricht den laufenden Schritt ab. Liefert, ob etwas lief.
    pub(crate) fn abbrechen(&mut self) -> bool {
        let lief = self.zug.is_some() || !self.eingabe.is_empty() || self.gewaehlt.is_some();
        self.zug = None;
        self.gewaehlt = None;
        self.eingabe.clear();
        lief
    }
    pub(crate) fn beenden(&mut self) {
        self.abbrechen();
        self.aktiv = false;
    }
    pub(crate) fn tippen(&mut self, s: &str) {
        let zeichen = if self.modus == Modus::Raster { "0123456789.,-;=+< cCmM" } else { "0123456789.,-+ cCmM" };
        let beginn = s.chars().any(|c| c.is_ascii_digit() || "=+-.,;".contains(c));
        if s.chars().all(|c| zeichen.contains(c)) && (beginn || !self.eingabe.is_empty()) && self.eingabe.len() + s.len() <= 32 {
            self.eingabe.push_str(s);
        }
    }
    /// Auftrag für ein neues Raster mit dieser Ecke.
    pub(crate) fn anlegen(&self, ursprung: Pt) -> R<Auftrag> {
        Ok(Auftrag::Anlegen {
            ursprung,
            drehung: self.drehung,
            felder_zahlen: felder_lesen(&self.felder[0])?,
            felder_buchstaben: felder_lesen(&self.felder[1])?,
            binden: true,
        })
    }
    /// Verschiebung aus dem getippten Maß. Ohne Vorzeichen gilt die Richtung,
    /// in die schon gezogen wird.
    pub(crate) fn getippt(&self) -> R<Option<f64>> {
        let t = self.eingabe.trim();
        if t.is_empty() {
            return Ok(None);
        }
        let v = crate::einstieg::length(t.strip_prefix('+').unwrap_or(t))?;
        let zurueck = !t.starts_with(['+', '-']) && self.zug.as_ref().is_some_and(|z| z.um < 0.);
        Ok(Some(if zurueck { -v } else { v }))
    }
}

/// Liest Feldweiten: „6; 6; 4,5; 6“, „4 x 6“ oder gemischt „2x6; 4,5; 6“.
pub(crate) fn felder_lesen(text: &str) -> R<Vec<f64>> {
    let mut t = text.trim().to_lowercase().replace(['×', '*'], "x").replace('+', ";");
    for (von, nach) in [(" x", "x"), ("x ", "x"), (" m", "m"), (" cm", "cm")] {
        while t.contains(von) {
            t = t.replace(von, nach);
        }
    }
    let mut out = Vec::new();
    for teil in t.split([';', ' ']).filter(|s| !s.is_empty()) {
        let (n, w) = match teil.split_once('x') {
            Some((n, w)) => (
                n.parse::<usize>()
                    .ok()
                    .filter(|n| (1..super::ACHSEN).contains(n))
                    .ok_or_else(|| format!("„{teil}“ ist unklar. Vor dem x steht die Anzahl der Felder, etwa 4 x 6,00."))?,
                w,
            ),
            None => (1, teil),
        };
        let w = crate::einstieg::length(w)?;
        if w < MINDEST {
            return Err("Jedes Feld ist mindestens 10 cm breit.".into());
        }
        out.extend(std::iter::repeat_n(w, n));
    }
    if out.len() >= super::ACHSEN {
        return Err(format!("Ein Raster hat höchstens {} Achsen je Richtung.", super::ACHSEN));
    }
    Ok(out)
}
/// Feldweiten als Text, gleiche Nachbarn zusammengefasst.
pub(crate) fn felder_text(v: &[f64]) -> String {
    let mut out: Vec<(usize, f64)> = Vec::new();
    for w in v {
        match out.last_mut() {
            Some((n, x)) if (*x - w).abs() < 1e-9 => *n += 1,
            _ => out.push((1, *w)),
        }
    }
    let teile: Vec<String> = out
        .into_iter()
        .map(|(n, w)| if n > 1 { format!("{n} x {}", super::ansicht::mass(w)) } else { super::ansicht::mass(w) })
        .collect();
    teile.join("; ")
}

/// Fang auf Achskreuze und Achsen nach dem allgemeinen Fang. Ein näherer
/// Endpunkt oder Schnittpunkt von Bauteilen bleibt gültig.
pub(crate) fn fang(a: &Achsraster, roh: Pt, (q, art): (Pt, &'static str), tol: f64) -> (Pt, &'static str) {
    if a.raster.is_empty() {
        return (q, art);
    }
    let nahe: Vec<Linie> = a.alle().map(|x| x.3).filter(|l| l.abstand(roh).abs() <= tol && l.daneben(roh)).collect();
    let lose = matches!(art, "Raster" | "Frei" | "Kante" | "Mitte");
    let mut kreuz: Option<Pt> = None;
    for (i, l) in nahe.iter().enumerate() {
        for m in &nahe[i + 1..] {
            if let Some(p) = l.schnitt(m).filter(|p| p.dist(roh) <= tol * 1.5) {
                if kreuz.is_none_or(|k| p.dist(roh) < k.dist(roh)) {
                    kreuz = Some(p);
                }
            }
        }
    }
    if let Some(p) = kreuz.filter(|p| lose || p.dist(roh) <= q.dist(roh) + 1e-9) {
        return (p, "Achskreuz");
    }
    if matches!(art, "Raster" | "Frei" | "Kante") {
        let naechste = nahe.iter().min_by(|l, m| l.abstand(roh).abs().total_cmp(&m.abstand(roh).abs()));
        if let Some(l) = naechste {
            // Entlang der Achse gilt weiter das Zeichenraster.
            return (q - l.n * l.abstand(q), "Rasterachse");
        }
    }
    (q, art)
}

/// Achse unter dem Zeiger: Blasen vor Linien.
pub(crate) fn treffer(z: &[Zeichen], p: Pos2) -> Option<u32> {
    let blase = z.iter().find_map(|x| match x {
        Zeichen::Blase { achse, ort, .. } if ort.distance(p) <= super::ansicht::BILDSCHIRM.radius + 3. => Some(*achse),
        _ => None,
    });
    blase.or_else(|| {
        z.iter()
            .filter_map(|x| match x {
                Zeichen::Linie { achse, a, b, .. } => {
                    let d = *b - *a;
                    let t = ((p - *a).dot(d) / d.length_sq().max(1e-6)).clamp(0., 1.);
                    Some(((*a + d * t).distance(p), *achse))
                }
                _ => None,
            })
            .filter(|x| x.0 <= 6.)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    })
}
