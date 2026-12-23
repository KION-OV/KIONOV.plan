//! Stützen, Unterzüge und Leitungen aus dem Laserscan (AUF-15).
//!
//! Klasse, Querschnitt und Stand werden in ihrer gespeicherten JSON-Form
//! gelesen. Eine Klasse, die hier noch unbekannt ist, bleibt deshalb als
//! nicht eingeordneter Kandidat sichtbar.
//!
//! Ein verdeckter Abschnitt bleibt immer eine Annahme. Weder die Bestätigung
//! als Bestand noch eine Messung am sichtbaren Teil ändert daran etwas.
use super::{
    abgleich::{Urteil, REST},
    kontrolle::Kontrolle,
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
    Unbekannt(String),
}
impl Klasse {
    fn lesen(v: &Value) -> Self {
        match v.as_str() {
            Some("stuetze") => Self::Stuetze,
            Some("unterzug") => Self::Unterzug,
            Some("leitung") => Self::Leitung,
            Some(s) => Self::Unbekannt(s.chars().take(40).collect()),
            None => Self::Unbekannt("ohne lesbare Angabe".into()),
        }
    }
    fn name(&self) -> &str {
        match self {
            Self::Stuetze => "Stütze",
            Self::Unterzug => "Unterzug",
            Self::Leitung => "Leitung",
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
        Klasse::Unbekannt(_) => &[],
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

/// Wert, mit dem eine neue Kontrollmessung verglichen wird: das Maß im Modell
/// oder, ohne Bauteil, das Maß aus dem Scan.
pub(super) fn vergleichswert(b: &Book, k: &Messkandidat, m: Merkmal) -> R<f64> {
    match m {
        Merkmal::Einordnung => {
            return Err(
                "Die Klasse lässt sich nicht messen. Bitte den Kandidaten im Scan bestätigen oder verwerfen.".into(),
            )
        }
        Merkmal::Verlauf => {
            return Err(
                "Ein verdeckter Verlauf lässt sich so nicht belegen. Bitte freilegen und neu aufnehmen.".into(),
            )
        }
        _ => {}
    }
    let Some(s) = k.masse.iter().find(|s| s.merkmal == m) else {
        return Err(format!("{} gibt es an {} nicht.", m.name(), k.titel()));
    };
    match k.teil.and_then(|t| im_modell(&b.tragwerk, t)) {
        None => Ok(s.mm),
        Some((q, _)) => modellmass(q, m).ok_or_else(|| {
            format!(
                "Im Modell hat {} den Querschnitt {}. Zuerst die Querschnittsform klären.",
                k.titel(),
                q.text()
            )
        }),
    }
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
    let (u, danach) = einordnung(k, modell.is_some());
    dazu(Merkmal::Einordnung, None, u, danach)?;
    for s in &k.masse {
        let plan = modell.map(|(q, _)| (modellmass(q, s.merkmal), q.text()));
        let kontrollen = b.kontrollen.gueltig(k.id, &k.scan, s.merkmal);
        let mut u = urteilen(s, plan.as_ref(), &kontrollen);
        u.belege = kontrollen.iter().map(|x| x.text()).collect();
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
fn urteilen(
    s: &Scanmass,
    plan: Option<&(Option<f64>, String)>,
    kontrollen: &[&Kontrolle],
) -> Urteil {
    let urteil = |stand, ziel, grund| Urteil {
        stand,
        ziel,
        grund,
        belege: Vec::new(),
    };
    let plan_mm = match plan {
        Some((None, form)) => {
            return urteil(
                Stand::Widerspruch,
                None,
                format!(
                "Im Modell steht {form}. Die gemessene Form ist eine andere, am Scan sind es {}.",
                s.text()
            ),
            )
        }
        Some((Some(mm), _)) => Some(*mm),
        None => None,
    };
    // Ohne Bauteil wird mit dem Scanmaß und dessen Unsicherheit verglichen.
    let (soll, spiel, wo) = match plan_mm {
        Some(mm) => (mm, 0., format!("Im Modell stehen {} mm", zahl(mm))),
        None => (s.mm, s.sigma_mm, format!("Der Scan ergibt {}", s.text())),
    };
    let uneins = kontrollen.iter().enumerate().find_map(|(i, x)| {
        kontrollen[i + 1..]
            .iter()
            .find(|y| !x.passt(y.mm, y.unsicherheit_mm))
            .map(|y| (*x, *y))
    });
    if let Some((x, y)) = uneins {
        return urteil(
            Stand::Widerspruch,
            None,
            format!(
                "Zwei Messungen passen nicht zusammen: {} und {}. {wo}.",
                x.messwert(),
                y.messwert()
            ),
        );
    }
    if let Some(x) = kontrollen.iter().find(|x| !x.passt(soll, spiel)) {
        return urteil(
            Stand::Widerspruch,
            Some(x.mm),
            format!(
                "{wo}, die Kontrollmessung ergibt {}. Die Abweichung ist größer als die Messunsicherheit.",
                x.messwert()
            ),
        );
    }
    let unabhaengig = kontrollen
        .iter()
        .find(|x| (x.vergleich_mm - soll).abs() <= REST);
    if let Some(x) = unabhaengig {
        return urteil(
            Stand::Belegt,
            Some(plan_mm.unwrap_or(x.mm)),
            format!("{wo}, die Kontrollmessung {} passt dazu.", x.messwert()),
        );
    }
    if let Some(x) = kontrollen.first() {
        return urteil(
            Stand::Gestuetzt,
            Some(soll),
            format!(
                "{wo}. Der Wert folgt der Messung {}. Eine unabhängige Kontrolle fehlt.",
                x.messwert()
            ),
        );
    }
    aus_scan(s, plan_mm, wo, urteil)
}
fn aus_scan(
    s: &Scanmass,
    plan_mm: Option<f64>,
    wo: String,
    urteil: impl Fn(Stand, Option<f64>, String) -> Urteil,
) -> Urteil {
    if !s.gemessen {
        return urteil(
            Stand::Angenommen,
            None,
            format!(
                "{wo}. Diese Seite war verdeckt, {} sind aus der Umgebung abgeleitet und nicht gemessen.",
                s.text()
            ),
        );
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
                "{wo} nach dem Scan mit {}. Eine unabhängige Kontrolle fehlt.",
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
        (Stand::Belegt, _) => "Kein weiterer Schritt nötig.".into(),
        (Stand::Gestuetzt, _) => format!("{was} an {ort} bei Gelegenheit unabhängig nachmessen."),
        (Stand::Widerspruch, Some(z)) if form.is_some() => format!(
            "{} mm für {was} an {ort} prüfen. Danach den Querschnitt anpassen oder die Messung verwerfen.",
            zahl(z)
        ),
        (Stand::Widerspruch, Some(z)) => format!(
            "{} mm für {was} an {ort} prüfen. Danach den Kandidaten oder die Messung verwerfen.",
            zahl(z)
        ),
        (Stand::Widerspruch, None) if form == Some(false) => {
            format!("Querschnittsform an {ort} vor Ort prüfen und im Modell anpassen.")
        }
        (Stand::Widerspruch, None) => {
            format!("{was} an {ort} erneut messen und die falsche Messung verwerfen.")
        }
        _ => format!("{was} an {ort} vor Ort messen."),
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
