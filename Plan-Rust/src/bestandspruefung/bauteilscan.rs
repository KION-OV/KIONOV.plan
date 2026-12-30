//! Bauteil- und Anlagenkandidaten aus dem Laserscan (AUF-15).
//!
//! Klasse, Querschnitt und Stand werden in ihrer gespeicherten JSON-Form
//! gelesen. Eine Klasse, die hier noch unbekannt ist, bleibt deshalb als
//! nicht eingeordneter Kandidat sichtbar.
//!
//! Ein verdeckter Abschnitt bleibt immer eine Annahme. Weder die Bestätigung
//! als Bestand noch ein gemessener Querschnitt ändert daran etwas.
//!
//! Verglichen wird der Scanbefund mit dem Modell. Kontrollmessungen von Hand
//! führt PLAN nur an Wand, Fenster und Tür. Hier entsteht kein eigenes
//! Messbuch, ein Maß am Kandidaten wird deshalb nie „Belegt“.
use super::{
    abgleich::{Urteil, REST},
    *,
};
use crate::{
    folgen::checksum,
    laserscan::kandidaten::Eintrag,
    stuetze::{Querschnitt, Teil, Tragwerk},
};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Klasse {
    Stuetze,
    Unterzug,
    Leitung,
    Fachobjekt(&'static str),
    Unbekannt(String),
}
impl Klasse {
    fn lesen(v: &Value) -> Self {
        match v.as_str() {
            Some("stuetze") => Self::Stuetze,
            Some("unterzug") => Self::Unterzug,
            Some("leitung") => Self::Leitung,
            Some("treppe") => Self::Fachobjekt("Treppe"),
            Some("dach") => Self::Fachobjekt("Dach"),
            Some("front") => Self::Fachobjekt("Front"),
            Some("heizkoerper") => Self::Fachobjekt("Heizkörper"),
            Some("sanitaer") => Self::Fachobjekt("Sanitärobjekt"),
            Some(s) => Self::Unbekannt(s.chars().take(40).collect()),
            None => Self::Unbekannt("ohne lesbare Angabe".into()),
        }
    }
    fn name(&self) -> &str {
        match self {
            Self::Stuetze => "Stütze",
            Self::Unterzug => "Unterzug",
            Self::Leitung => "Leitung",
            Self::Fachobjekt(name) => name,
            Self::Unbekannt(_) => "Kandidat",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Zustand {
    Offen,
    Bestaetigt,
    Verworfen,
    Unbekannt,
}

/// Am Scan gemessenes Maß des Querschnitts in Millimetern.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Scanmass {
    pub merkmal: Merkmal,
    /// Auf ganze Millimeter, wie bei der Übernahme ins Modell.
    pub mm: f64,
    pub sigma_mm: f64,
    /// Von Messpunkten gestützt. Sonst nur aus einer Nachbarfläche abgeleitet.
    pub gemessen: bool,
}
impl Scanmass {
    fn text(&self) -> String {
        format!("{} ± {} mm", zahl(self.mm), zahl(self.sigma_mm))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Messkandidat {
    pub id: u32,
    /// Zum Beispiel „K-03“.
    pub kennung: String,
    pub scan: String,
    pub klasse: Klasse,
    pub alternativen: Vec<Klasse>,
    pub masse: Vec<Scanmass>,
    pub laenge: f64,
    /// Länge der Abschnitte ohne Messpunkte in Metern.
    pub angenommen: f64,
    pub punkte: usize,
    pub zustand: Zustand,
    pub teil: Option<Teil>,
}
impl Messkandidat {
    pub fn titel(&self) -> String {
        match self.teil {
            Some(t) => format!("{} {} ({})", self.klasse.name(), t.kennung(), self.kennung),
            None => format!("{} {}", self.klasse.name(), self.kennung),
        }
    }
    fn quelle(&self) -> String {
        format!(
            "Laserscan {} · {} · {} Messpunkte",
            self.scan.chars().take(8).collect::<String>(),
            self.kennung,
            self.punkte
        )
    }
}

fn wert<T: Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}
pub(super) fn lesen(e: &Eintrag) -> Messkandidat {
    let k = &e.kandidat;
    Messkandidat {
        id: e.id,
        kennung: e.kennung(),
        scan: e.scan.clone(),
        laenge: k.laenge(),
        angenommen: k.angenommen(),
        punkte: k.punkte.len(),
        ..aus_werten(
            &wert(&k.klasse),
            &wert(&k.alternativen),
            &wert(&k.querschnitt),
            &wert(&e.stand),
        )
    }
}
/// Teil des Kandidaten, der von Klassen und Zuständen abhängt.
pub(super) fn aus_werten(
    klasse: &Value,
    alternativen: &Value,
    querschnitt: &Value,
    stand: &Value,
) -> Messkandidat {
    let klasse = Klasse::lesen(klasse);
    let felder: &[(&str, Merkmal)] = match &klasse {
        Klasse::Stuetze => &[
            ("breite", Merkmal::Breite),
            ("tiefe", Merkmal::Tiefe),
            ("durchmesser", Merkmal::Durchmesser),
        ],
        Klasse::Unterzug => &[("breite", Merkmal::Breite), ("tiefe", Merkmal::Hoehe)],
        Klasse::Leitung => &[("durchmesser", Merkmal::Durchmesser)],
        Klasse::Unbekannt(_) | Klasse::Fachobjekt(_) => &[],
    };
    let masse = felder
        .iter()
        .filter_map(|&(feld, merkmal)| {
            let m = &querschnitt[feld];
            let zahl = |f: &str| m[f].as_f64().filter(|x| x.is_finite() && *x > 0.);
            Some(Scanmass {
                merkmal,
                mm: (zahl("wert")? * 1000.).round(),
                // Auf Zehntel aufgerundet, der Rechenrest zählt nicht mit.
                sigma_mm: (zahl("unsicherheit")? * 1e4 - 1e-6).ceil() / 10.,
                gemessen: m["herkunft"] == "gemessen",
            })
        })
        .collect();
    let zustand = match stand["stand"].as_str() {
        Some("offen") => Zustand::Offen,
        Some("bestaetigt") => Zustand::Bestaetigt,
        Some("verworfen") => Zustand::Verworfen,
        _ => Zustand::Unbekannt,
    };
    let teil = serde_json::from_value::<Option<Teil>>(stand["teil"].clone())
        .ok()
        .flatten()
        .filter(|_| zustand == Zustand::Bestaetigt);
    Messkandidat {
        id: 0,
        kennung: String::new(),
        scan: String::new(),
        alternativen: alternativen
            .as_array()
            .into_iter()
            .flatten()
            .map(Klasse::lesen)
            .collect(),
        klasse,
        masse,
        laenge: 0.,
        angenommen: 0.,
        punkte: 0,
        zustand,
        teil,
    }
}

/// Querschnitt und Geschoss des angelegten Bauteils.
fn im_modell(t: &Tragwerk, teil: Teil) -> Option<(&Querschnitt, usize)> {
    match teil {
        Teil::Stuetze(id) => t.stuetzen.get(&id).map(|s| (&s.querschnitt, s.ebene)),
        Teil::Traeger(id) => t.traeger.get(&id).map(|s| (&s.querschnitt, s.ebene)),
    }
}
/// Maß des Bauteils im Modell. `None` bei einer anderen Querschnittsform.
fn modellmass(q: &Querschnitt, m: Merkmal) -> Option<f64> {
    let v = match (q, m) {
        (Querschnitt::Rund { durchmesser }, Merkmal::Durchmesser) => *durchmesser,
        (Querschnitt::Rund { .. }, _) | (_, Merkmal::Durchmesser) => return None,
        (q, Merkmal::Breite) => q.breite(),
        (q, _) => q.tiefe(),
    };
    Some((v * 1e6).round() / 1e3)
}

/// Vorschläge zu allen Kandidaten, die nicht verworfen sind.
pub(super) fn vorschlaege(b: &Book) -> R<Vec<Vorschlag>> {
    let mut out = Vec::new();
    for e in b.kandidaten.eintraege.values() {
        let k = lesen(e);
        if k.zustand != Zustand::Verworfen {
            am_kandidaten(b, &k, &mut out)?;
        }
    }
    Ok(out)
}
pub(super) fn am_kandidaten(b: &Book, k: &Messkandidat, out: &mut Vec<Vorschlag>) -> R<()> {
    let modell = k.teil.and_then(|t| im_modell(&b.tragwerk, t));
    let mut dazu = |m: Merkmal, plan_mm: Option<f64>, u: Urteil, schritt: String| -> R<()> {
        let mut v = Vorschlag {
            stelle: Stelle::am_kandidaten(k.id, m),
            kennung: format!("scan/{}/{}", k.scan, k.kennung),
            bauteil: k.titel(),
            geschoss: modell.map_or_else(|| "Lage im Scan".into(), |(_, e)| b.level_name(e)),
            stand: u.stand,
            plan_mm,
            ziel_mm: u.ziel,
            grund: u.grund,
            schritt,
            belege: u.belege,
            folgt_aus: None,
            marke: String::new(),
        };
        v.marke = checksum(&v)?;
        out.push(v);
        Ok(())
    };
    let (mut u, mut danach) = einordnung(k, modell.is_some());
    if let Some(z) = b.kandidaten.eintraege.get(&k.id).and_then(|e| e.ziel.as_ref()) {
        let vorhanden = z.vollstaendig(b);
        u.stand = if vorhanden { Stand::Gestuetzt } else { Stand::Unklar };
        u.grund = if vorhanden {
            format!("{} · Übernahme bestätigt. Maße und fachliche Ergänzungen separat prüfen.", z.text())
        } else {
            format!("{} · Verknüpfung nach einer Modelländerung unvollständig.", z.text())
        };
        danach = "Lage und Abmessungen mit dem Scan und einer Kontrollmessung vergleichen.".into();
    }
    dazu(Merkmal::Einordnung, None, u, danach)?;
    for s in &k.masse {
        let plan = modell.map(|(q, _)| (modellmass(q, s.merkmal), q.text()));
        let mut u = urteilen(s, plan.as_ref());
        u.belege.push(k.quelle());
        let danach = schritt(k, s, &u, plan.as_ref().map(|p| p.0.is_some()));
        dazu(s.merkmal, plan.and_then(|p| p.0), u, danach)?;
    }
    if k.angenommen > 0. || k.klasse == Klasse::Leitung {
        let (u, danach) = verlauf(k);
        dazu(Merkmal::Verlauf, None, u, danach)?;
    }
    Ok(())
}

fn einordnung(k: &Messkandidat, im_modell: bool) -> (Urteil, String) {
    let pruefen = "Im Scan unter „Bauteile“ ansehen und bestätigen oder verwerfen.";
    let (stand, grund, schritt) = match (&k.klasse, k.zustand) {
        (Klasse::Unbekannt(s), _) => (
            Stand::Unklar,
            format!(
                "Die Klasse „{s}“ ist hier nicht bekannt. Die Maße sind deshalb nicht geprüft."
            ),
            pruefen.to_owned(),
        ),
        (c, Zustand::Offen) => {
            let mut t = format!(
                "Vorschlag aus dem Scan: {}. Bestätigt ist das noch nicht.",
                c.name()
            );
            let andere: Vec<&str> = k.alternativen.iter().map(Klasse::name).collect();
            if !andere.is_empty() {
                t.push_str(&format!(" Ebenfalls möglich: {}.", andere.join(", ")));
            }
            (Stand::Unklar, t, pruefen.to_owned())
        }
        (Klasse::Leitung, Zustand::Bestaetigt) => (
            Stand::Gestuetzt,
            "Als Bestand bestätigt. Medium und Nennweite sind nicht gemessen.".into(),
            "Medium und Nennweite bei Bedarf vor Ort feststellen.".into(),
        ),
        (_, Zustand::Bestaetigt) if im_modell => (
            Stand::Gestuetzt,
            "Bestätigt und als Bauteil im Modell. Der Baustoff ist nicht gemessen.".into(),
            "Baustoff bei Bedarf vor Ort feststellen.".into(),
        ),
        (_, Zustand::Bestaetigt) => (
            Stand::Unklar,
            "Bestätigt, aber im Modell gibt es kein zugehöriges Bauteil mehr.".into(),
            "Im Scan wieder öffnen und danach erneut bestätigen oder verwerfen.".into(),
        ),
        (_, Zustand::Verworfen | Zustand::Unbekannt) => (
            Stand::Unklar,
            "Der Bearbeitungsstand des Kandidaten ist hier nicht bekannt.".into(),
            pruefen.to_owned(),
        ),
    };
    let u = Urteil {
        stand,
        ziel: None,
        grund,
        belege: vec![k.quelle()],
    };
    (u, schritt)
}

/// `plan` fehlt ohne Bauteil im Modell. Das Maß darin fehlt, wenn das Bauteil
/// eine andere Querschnittsform hat.
fn urteilen(s: &Scanmass, plan: Option<&(Option<f64>, String)>) -> Urteil {
    let urteil = |stand, ziel, grund| Urteil {
        stand,
        ziel,
        grund,
        belege: Vec::new(),
    };
    let (plan_mm, wo) = match plan {
        Some((None, form)) => {
            let grund = format!(
                "Im Modell steht {form}. Die gemessene Form ist eine andere, am Scan sind es {}.",
                s.text()
            );
            return urteil(Stand::Widerspruch, None, grund);
        }
        Some((Some(mm), _)) => (Some(*mm), format!("Im Modell stehen {} mm", zahl(*mm))),
        None => (None, format!("Der Scan ergibt {}", s.text())),
    };
    if !s.gemessen {
        let grund = format!(
            "{wo}. Diese Seite war verdeckt, {} sind aus der Umgebung abgeleitet und nicht gemessen.",
            s.text()
        );
        return urteil(Stand::Angenommen, None, grund);
    }
    match plan_mm {
        Some(mm) if (mm - s.mm).abs() > s.sigma_mm + REST => urteil(
            Stand::Widerspruch,
            Some(s.mm),
            format!(
                "{wo}, der Scan ergibt {}. Die Abweichung ist größer als die Messunsicherheit.",
                s.text()
            ),
        ),
        Some(mm) => urteil(
            Stand::Gestuetzt,
            Some(mm),
            format!(
                "{wo}, der Scan mit {} passt dazu. Eine unabhängige Kontrolle fehlt.",
                s.text()
            ),
        ),
        None => urteil(
            Stand::Gestuetzt,
            Some(s.mm),
            format!("{wo}. Eine unabhängige Kontrolle fehlt."),
        ),
    }
}

/// `form` ist ohne Bauteil `None`, sonst ob die Querschnittsform passt.
fn schritt(k: &Messkandidat, s: &Scanmass, u: &Urteil, form: Option<bool>) -> String {
    let ort = k.titel();
    let was = s.merkmal.name();
    match (u.stand, u.ziel) {
        (Stand::Gestuetzt, _) => format!("{was} an {ort} bei Gelegenheit unabhängig nachmessen."),
        (Stand::Widerspruch, Some(z)) => format!(
            "{} mm für {was} an {ort} vor Ort prüfen. Danach den Querschnitt im Modell anpassen.",
            zahl(z)
        ),
        (Stand::Widerspruch, None) if form == Some(false) => {
            format!("Querschnittsform an {ort} vor Ort prüfen und im Modell anpassen.")
        }
        _ => format!("{was} an {ort} vor Ort messen oder die verdeckte Seite neu aufnehmen."),
    }
}

fn verlauf(k: &Messkandidat) -> (Urteil, String) {
    let meter = |x: f64| format!("{x:.2} m").replace('.', ",");
    let belege = vec![k.quelle()];
    if k.angenommen > 0. {
        let mut grund = format!(
            "{} von {} sind verdeckt oder unterbrochen. Dort gibt es keine Messpunkte, der Verlauf ist angenommen.",
            meter(k.angenommen),
            meter(k.laenge)
        );
        if k.zustand == Zustand::Bestaetigt {
            grund.push_str(" Die Bestätigung als Bestand ändert daran nichts.");
        }
        let u = Urteil {
            stand: Stand::Angenommen,
            ziel: None,
            grund,
            belege,
        };
        let schritt = format!(
            "Verdeckten Abschnitt von {} vor Eingriffen orten oder freilegen und neu aufnehmen.",
            k.titel()
        );
        return (u, schritt);
    }
    let u = Urteil {
        stand: Stand::Gestuetzt,
        ziel: None,
        grund: format!(
            "Auf den erfassten {} liegen durchgehend Messpunkte. Was dahinter anschließt, ist nicht erfasst.",
            meter(k.laenge)
        ),
        belege,
    };
    (u, "Kein weiterer Schritt nötig.".into())
}
