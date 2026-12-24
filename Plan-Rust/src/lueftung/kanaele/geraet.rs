//! LUE-06 · Anforderung an das Gerät, Betriebspunkt und spezifische
//! Ventilatorleistung je Strang.
//!
//! | Schritt | Inhalt |
//! |---|---|
//! | `anforderung` | Luftmenge, Druckverlust mit Außen- und Fortluftseite, Nutzleistung |
//! | `betriebspunkt` | Schnitt der Gerätekennlinie mit der Anlagenkennlinie |
//! | `ventilator` | Leistungsaufnahme, spezifische Ventilatorleistung, Wirkungsgrad |
//!
//! Die Anlagenkennlinie folgt dem quadratischen Gesetz Δp = Δp₀ · (Q / Q₀)².
//! Die Gerätekennlinie ist eine Eingabe mit Quelle. Zwischen zwei belegten
//! Punkten gilt eine Gerade, darüber hinaus wird nichts verlängert.
use super::aufbau::eingabe;
use super::rechnen::{angabe, vollstaendig, vorstufe, LUFT};
use super::*;
use crate::rechnung::{Art, Ausgabe, Rechenmodell, Werte};

pub(super) const ANFORDERUNG: (&str, u32) = ("Anforderung an das Gerät", 1);
pub(super) const BETRIEBSPUNKT: (&str, u32) = ("Betriebspunkt aus zwei Kennlinien", 1);
pub(super) const VENTILATOR: (&str, u32) = ("Spezifische Ventilatorleistung", 1);
/// W je m³/s
pub(super) const SFP: &str = "W/(m³/s)";
/// Halbe letzte angezeigte Stelle in Pa. Keine fachliche Toleranz.
pub(super) const GENAU_PA: f64 = 0.005;
const REGEL: (&str, &str) = (
    "KIONOV.plan Gerätevergleich aus belegter Kennlinie, Vorbemessung ohne Produktfreigabe",
    "LUE-06 v1",
);
const PUNKTE: usize = 50;

/// Belegter Punkt der Gerätekennlinie.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kennpunkt {
    /// Luftmenge in m³/h
    pub menge: f64,
    /// Verfügbarer Druck in Pa
    pub druck: f64,
    /// Elektrische Leistungsaufnahme in W
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leistung: Option<f64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kennlinie {
    pub geraet: String,
    /// Luftdichte in kg/m³, für die die Kennlinie gilt.
    pub dichte: f64,
    /// Nach Luftmenge aufsteigend.
    pub punkte: Vec<Kennpunkt>,
    pub beleg: Beleg,
}
/// Druckverlust außerhalb des Leitungsnetzes bei der genannten Luftmenge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Zusatzverlust {
    pub name: String,
    /// Pa
    pub druck: f64,
    /// m³/h
    pub menge: f64,
    pub beleg: Beleg,
}
/// Angaben zum Gerät eines Strangs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Anlage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kennlinie: Option<Kennlinie>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub zusatz: BTreeMap<u32, Zusatzverlust>,
    /// Zulässige Restabweichung beim Abgleich in Pa, siehe `abgleich`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toleranz: Option<Angabe>,
}
impl Anlage {
    pub(super) fn leer(&self) -> bool {
        self.kennlinie.is_none() && self.zusatz.is_empty() && self.toleranz.is_none()
    }
    pub(super) fn pruefe(&self, eingabe: u32) -> R<()> {
        if self.leer() {
            return Err("Eintrag ohne Angaben.".into());
        }
        if self.zusatz.len() > 50 {
            return Err("Höchstens 50 weitere Verluste je Strang.".into());
        }
        for (nr, z) in &self.zusatz {
            let ort = |e: String| format!("Weiterer Verlust {nr} · {e}");
            text_ok(&z.name, 64, "Bezeichnung").map_err(ort)?;
            if *nr == 0 || !(0.0..=1.0e5).contains(&z.druck) {
                return Err(ort("Druckverlust ab 0 Pa eingeben.".into()));
            }
            if !(0.0..=GRENZE).contains(&z.menge) {
                return Err(ort("Luftmenge ab 0 m³/h eingeben.".into()));
            }
            z.beleg.pruefe(eingabe).map_err(ort)?;
        }
        if let Some(k) = &self.kennlinie {
            k.pruefe(eingabe).map_err(|e| format!("Kennlinie · {e}"))?;
        }
        if let Some(t) = &self.toleranz {
            if !(0.0..=1.0e5).contains(&t.wert) {
                return Err("Zulässige Abweichung ab 0 Pa eingeben.".into());
            }
            t.beleg.pruefe(eingabe)?;
        }
        Ok(())
    }
}
impl Kennlinie {
    fn pruefe(&self, eingabe: u32) -> R<()> {
        text_ok(&self.geraet, 96, "Gerät")?;
        if !(self.dichte > 0. && self.dichte <= 10.) {
            return Err("Bezugsdichte über 0 und bis 10 kg/m³ eingeben.".into());
        }
        if !(2..=PUNKTE).contains(&self.punkte.len()) {
            return Err(format!("Zwischen 2 und {PUNKTE} Punkte eingeben."));
        }
        for p in &self.punkte {
            let gut = (0.0..=GRENZE).contains(&p.menge)
                && (0.0..=1.0e5).contains(&p.druck)
                && p.leistung.is_none_or(|w| w > 0. && w <= 1.0e6);
            if !gut {
                return Err(
                    "Luftmenge und Druck ab 0, Leistung über 0 W als Zahlen eingeben.".into(),
                );
            }
        }
        if self.punkte.windows(2).any(|p| p[1].menge <= p[0].menge) {
            return Err("Die Punkte müssen nach steigender Luftmenge geordnet sein.".into());
        }
        self.beleg.pruefe(eingabe)
    }
}

/// Wert der Kennlinie bei `q`, linear zwischen belegten Punkten. Außerhalb
/// oder ohne belegten Nachbarn gibt es keinen Wert.
pub(super) fn bei(
    punkte: &[Kennpunkt],
    q: f64,
    wert: impl Fn(&Kennpunkt) -> Option<f64>,
) -> Option<f64> {
    if let Some(p) = punkte.iter().find(|p| p.menge == q) {
        return wert(p);
    }
    let p = punkte
        .windows(2)
        .find(|p| p[0].menge < q && q < p[1].menge)?;
    let (a, b) = (wert(&p[0])?, wert(&p[1])?);
    Some(a + (b - a) * (q - p[0].menge) / (p[1].menge - p[0].menge))
}

/// Alle Schnittpunkte der Kennlinie mit p = r · Q². `r` ist größer als null.
pub(super) fn schnitte(punkte: &[Kennpunkt], r: f64) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for s in punkte.windows(2) {
        let (a, b) = (s[0], s[1]);
        // Gerade p = m · Q + c, also r · Q² − m · Q − c = 0.
        let m = (b.druck - a.druck) / (b.menge - a.menge);
        let c = a.druck - m * a.menge;
        let d = m * m + 4. * r * c;
        if d < 0. {
            continue;
        }
        // Beide Lösungen ohne Differenz fast gleicher Zahlen.
        let t = if m >= 0. {
            (m + d.sqrt()) / 2.
        } else {
            (m - d.sqrt()) / 2.
        };
        let mut loesungen = vec![t / r];
        if t != 0. {
            loesungen.push(-c / t);
        }
        let genau = 1e-9 * b.menge.max(1.);
        for q in loesungen {
            let innen = q >= a.menge - genau && q <= b.menge + genau;
            // Ein Schnitt genau an einem Punkt gehört zu zwei Abschnitten.
            let neu = !out.iter().any(|x| (x - q).abs() <= 1e-6 * b.menge.max(1.));
            if innen && neu {
                out.push(q.clamp(a.menge, b.menge));
            }
        }
    }
    out.sort_by(f64::total_cmp);
    out
}

/// Eingaben und Schritte zum Gerät. Der ungünstigste Weg steht schon im
/// Modell.
pub(super) fn eintragen(r: &mut Rechenmodell, netz: &Kanalnetz, k: &Kanaele) {
    let a = k.anlagen.get(&netz.kennung);
    let obj = format!("Gerät {}", netz.name);
    let mut eingaben = vec!["unguenstig.druck".to_string(), "unguenstig.menge".into()];
    for (nr, z) in a.into_iter().flat_map(|a| &a.zusatz) {
        for (name, wert, einheit) in [("druck", z.druck, "Pa"), ("menge", z.menge, LUFT)] {
            let key = format!("anlage/zusatz/{}/{name}", zname(*nr));
            r.eingabe(&key, eingabe(Art::Kennwert, wert, einheit, &obj, &z.beleg));
            eingaben.push(key);
        }
    }
    r.schritt(
        "anforderung",
        ANFORDERUNG,
        REGEL,
        eingaben,
        &[("menge", LUFT), ("druck", "Pa"), ("nutzleistung", "W")],
    );
    let Some(l) = a.and_then(|a| a.kennlinie.as_ref()) else {
        return;
    };
    let mut linie = Vec::new();
    let mut setze = |key: String, wert: f64, einheit: &str| {
        r.eingabe(&key, eingabe(Art::Kennwert, wert, einheit, &obj, &l.beleg));
        linie.push(key);
    };
    for (i, p) in l.punkte.iter().enumerate() {
        let punkt = format!("anlage/kennlinie/k{:02}", i + 1);
        setze(format!("{punkt}/menge"), p.menge, LUFT);
        setze(format!("{punkt}/druck"), p.druck, "Pa");
        if let Some(w) = p.leistung {
            setze(format!("{punkt}/leistung"), w, "W");
        }
    }
    let mut punkt = linie.clone();
    r.eingabe(
        "anlage/kennlinie/dichte",
        eingabe(Art::Randbedingung, l.dichte, "kg/m³", &obj, &l.beleg),
    );
    punkt.push("anlage/kennlinie/dichte".into());
    if r.eingaben.contains_key("strang/dichte") {
        punkt.push("strang/dichte".into());
    }
    punkt.push("anforderung.menge".into());
    punkt.push("anforderung.druck".into());
    r.schritt(
        "betriebspunkt",
        BETRIEBSPUNKT,
        REGEL,
        punkt,
        &[("menge", LUFT), ("druck", "Pa"), ("erfuellt", "1")],
    );
    linie.push("betriebspunkt.menge".into());
    linie.push("betriebspunkt.druck".into());
    r.schritt(
        "ventilator",
        VENTILATOR,
        REGEL,
        linie,
        &[("leistung", "W"), ("sfp", SFP), ("wirkungsgrad", "%")],
    );
}
pub(super) fn zname(nr: u32) -> String {
    format!("z{nr}")
}

pub(super) fn anforderung(w: &Werte) -> R<Ausgabe> {
    let netz = w.get("unguenstig.druck", "Pa")?;
    let menge = w.get("unguenstig.menge", LUFT)?;
    let namen: Vec<String> = w
        .schluessel()
        .filter_map(|k| k.strip_prefix("anlage/zusatz/")?.strip_suffix("/druck"))
        .map(String::from)
        .collect();
    let mut offen = Vec::new();
    if namen.is_empty() {
        offen.push(
            "Verluste außerhalb des Leitungsnetzes, etwa Außen- und Fortluftseite und Filter. Auch 0 Pa brauchen eine Quelle"
                .to_string(),
        );
    }
    let mut out = Ausgabe::default();
    let mut summe = netz;
    for n in &namen {
        let key = format!("anlage/zusatz/{n}/druck");
        let dp = angabe(w, &key, "Pa", &format!("Druckverlust {n}"), &mut offen)?;
        let gilt = w.get(&format!("anlage/zusatz/{n}/menge"), LUFT)?;
        if (gilt - menge).abs() > GENAU {
            return Err(format!(
                "Der Druckverlust {n} ist für {} m³/h belegt, das Gerät fördert {} m³/h.",
                zahl(gilt),
                zahl(menge)
            ));
        }
        summe += dp;
    }
    vollstaendig(&offen)?;
    if summe <= 0. {
        return Err("Ohne Druckverlust lässt sich keine Anlagenkennlinie bilden.".into());
    }
    out.wert("menge", menge)
        .wert("druck", summe)
        .wert("nutzleistung", menge / 3600. * summe)
        .zwischenwert("leitungsnetz", netz, "Pa")
        .zwischenwert("ausserhalb", summe - netz, "Pa");
    Ok(out)
}

/// Belegte Punkte in der Reihenfolge der Eingabe.
fn punkte(w: &Werte, offen: &mut Vec<String>) -> R<Vec<Kennpunkt>> {
    let namen: Vec<String> = w
        .schluessel()
        .filter_map(|k| k.strip_suffix("/menge"))
        .filter(|k| k.starts_with("anlage/kennlinie/"))
        .map(String::from)
        .collect();
    let mut out = Vec::new();
    for (i, n) in namen.iter().enumerate() {
        let key = format!("{n}/menge");
        // Alle Punkte haben dieselbe Quelle. Sie wird einmal genannt.
        let menge = if i == 0 {
            angabe(w, &key, LUFT, "Gerätekennlinie", offen)?
        } else {
            w.get(&key, LUFT)?
        };
        out.push(Kennpunkt {
            menge,
            druck: w.get(&format!("{n}/druck"), "Pa")?,
            leistung: w.optional(&format!("{n}/leistung"), "W")?,
        });
    }
    Ok(out)
}

pub(super) fn betriebspunkt(w: &Werte) -> R<Ausgabe> {
    let mut offen = Vec::new();
    let linie = punkte(w, &mut offen)?;
    let rho = angabe(w, "strang/dichte", "kg/m³", "Luftdichte", &mut offen)?;
    vollstaendig(&offen)?;
    let bezug = w.get("anlage/kennlinie/dichte", "kg/m³")?;
    if (bezug - rho).abs() > 1e-9 {
        return Err(format!(
            "Die Kennlinie gilt für {} kg/m³, der Strang rechnet mit {} kg/m³.",
            glatt(bezug),
            glatt(rho)
        ));
    }
    let soll = vorstufe(w, "anforderung.menge", LUFT)?;
    let dp = vorstufe(w, "anforderung.druck", "Pa")?;
    let (Some(erster), Some(letzter)) = (linie.first(), linie.last()) else {
        return Err("Die Gerätekennlinie hat keine Punkte.".into());
    };
    let r = dp / (soll * soll);
    let anlage = |q: f64| r * q * q;
    let q = match schnitte(&linie, r).as_slice() {
        [q] => *q,
        [] if erster.druck < anlage(erster.menge) => {
            return Err(format!(
                "Kein Betriebspunkt. Schon bei {} m³/h braucht die Anlage mehr Druck, als das Gerät liefert.",
                zahl(erster.menge)
            ))
        }
        [] => {
            return Err(format!(
                "Der Betriebspunkt liegt über {} m³/h, dem letzten belegten Punkt der Kennlinie. Weitere Punkte belegen.",
                zahl(letzter.menge)
            ))
        }
        alle => {
            let liste: Vec<String> = alle.iter().map(|q| zahl(*q)).collect();
            return Err(format!(
                "Die Kennlinien schneiden sich mehrfach, bei {} m³/h. Der Betriebspunkt ist nicht eindeutig.",
                liste.join(", ")
            ));
        }
    };
    let mut out = Ausgabe::default();
    let erfuellt = q >= soll - GENAU;
    // Grenzpunkt: Was liefert das Gerät bei der geforderten Luftmenge?
    if let Some(p) = bei(&linie, soll, |p| Some(p.druck)) {
        out.zwischenwert("druck_bei_sollmenge", p, "Pa")
            .zwischenwert("reserve", p - dp, "Pa");
    }
    if !erfuellt {
        out.warnung(format!(
            "Das Gerät erreicht {} statt {} m³/h.",
            zahl(q),
            zahl(soll)
        ));
    } else if q > soll + GENAU {
        out.warnung(format!(
            "Ungeregelt fördert das Gerät {} statt {} m³/h. Drehzahl anpassen oder drosseln.",
            zahl(q),
            zahl(soll)
        ));
    }
    out.wert("menge", q)
        .wert("druck", anlage(q))
        .wert("erfuellt", if erfuellt { 1. } else { 0. });
    Ok(out)
}

pub(super) fn ventilator(w: &Werte) -> R<Ausgabe> {
    let mut offen = Vec::new();
    let linie = punkte(w, &mut offen)?;
    vollstaendig(&offen)?;
    let q = vorstufe(w, "betriebspunkt.menge", LUFT)?;
    let dp = vorstufe(w, "betriebspunkt.druck", "Pa")?;
    let leistung = bei(&linie, q, |p| p.leistung)
        .ok_or("Die Kennlinie nennt am Betriebspunkt keine Leistungsaufnahme.")?;
    let strom = q / 3600.;
    if strom <= 0. {
        return Err("Am Betriebspunkt strömt keine Luft.".into());
    }
    let nutz = strom * dp;
    let mut out = Ausgabe::default();
    if nutz > leistung {
        out.warnung("Die Nutzleistung ist größer als die Leistungsaufnahme. Kennlinie prüfen.");
    }
    out.wert("leistung", leistung)
        .wert("sfp", leistung / strom)
        .wert("wirkungsgrad", nutz / leistung * 100.)
        .zwischenwert("nutzleistung", nutz, "W");
    Ok(out)
}
