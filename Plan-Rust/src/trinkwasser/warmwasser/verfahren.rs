//! Rechenverfahren für Warmwasser. Sie lesen nur ihre Eingaben.
use super::super::bericht::zahl;
use super::super::block::{pflicht, vor};
use super::R;
use crate::rechnung::{Ausgabe, Werte};
use std::f64::consts::PI;

/// Sekunden eines Tages. Der Zapfplan wiederholt sich täglich.
const TAG: i64 = 86_400;

struct Zapfung {
    /// Beginn und Dauer in ganzen Sekunden. Zwei Zapfungen, die aneinander
    /// anschließen, gelten so nicht wegen Rundung als gleichzeitig.
    beginn: i64,
    dauer: i64,
    /// Wärme in kWh.
    energie: f64,
    /// Volumen bei Erwärmertemperatur in l.
    warm: f64,
}
impl Zapfung {
    fn laeuft(&self, t: i64) -> bool {
        (t - self.beginn).rem_euclid(TAG) < self.dauer
    }
    /// Leistung in kW.
    fn leistung(&self) -> f64 {
        self.energie * 3600. / self.dauer as f64
    }
}

/// Zapfplan mit den Stoffwerten des Wassers.
struct Plan {
    zapfungen: Vec<Zapfung>,
    /// Wärme je Liter zwischen Kaltwasser und Erwärmer in kWh/l.
    je_liter: f64,
}
impl Plan {
    fn lesen(w: &Werte) -> R<Self> {
        let kalt = pflicht(w, "wasser/kalt", "°C", "Kaltwassertemperatur")?;
        let heiss = pflicht(w, "wasser/heiss", "°C", "Temperatur am Erwärmer")?;
        let dichte = pflicht(w, "wasser/dichte", "kg/m³", "Dichte des Wassers")?;
        let waerme = pflicht(
            w,
            "wasser/waerme",
            "kJ/(kg·K)",
            "Spezifische Wärmekapazität",
        )?;
        if heiss <= kalt {
            return Err("Der Erwärmer muss wärmer sein als das Kaltwasser.".into());
        }
        // kg/m³ · 0,001 m³/l · kJ/(kg·K) / 3600 s/h
        let je_kelvin = dichte * 0.001 * waerme / 3600.;
        let mut zapfungen = Vec::new();
        for b in vor(w, "/menge") {
            let menge = w.get(&format!("{b}/menge"), "l")?;
            let nutz = w.get(&format!("{b}/temperatur"), "°C")?;
            if nutz < kalt || nutz > heiss {
                return Err(format!(
                    "Nutztemperatur {} °C liegt nicht zwischen Kaltwasser {} °C und Erwärmer {} °C.",
                    zahl(nutz, 1),
                    zahl(kalt, 1),
                    zahl(heiss, 1)
                ));
            }
            let beginn = (w.get(&format!("{b}/beginn"), "h")? * 3600.).round() as i64;
            let dauer = (w.get(&format!("{b}/dauer"), "min")? * 60.).round() as i64;
            zapfungen.push(Zapfung {
                beginn,
                dauer: dauer.clamp(1, TAG),
                energie: menge * je_kelvin * (nutz - kalt),
                warm: menge * (nutz - kalt) / (heiss - kalt),
            });
        }
        if zapfungen.is_empty() {
            return Err("Zapfungen fehlen. Bedarf mit Quelle eintragen.".into());
        }
        Ok(Self {
            zapfungen,
            je_liter: je_kelvin * (heiss - kalt),
        })
    }
    /// Zeitpunkte, an denen sich die Leistung ändert, mit Tagesanfang.
    fn wechsel(&self) -> Vec<i64> {
        let mut t = vec![0];
        for z in &self.zapfungen {
            t.push(z.beginn.rem_euclid(TAG));
            t.push((z.beginn + z.dauer).rem_euclid(TAG));
        }
        t.sort_unstable();
        t.dedup();
        t
    }
    /// Leistung aller gleichzeitigen Zapfungen in kW.
    fn leistung(&self, t: i64) -> f64 {
        let mut p = 0.;
        for z in &self.zapfungen {
            if z.laeuft(t) {
                p += z.leistung();
            }
        }
        p
    }
    fn energie(&self) -> f64 {
        self.zapfungen.iter().map(|z| z.energie).sum()
    }
}

pub(super) fn bedarf(w: &Werte) -> R<Ausgabe> {
    let p = Plan::lesen(w)?;
    let (mut spitze, mut zeit) = (0., 0);
    for t in p.wechsel() {
        let v = p.leistung(t);
        if v > spitze {
            (spitze, zeit) = (v, t);
        }
    }
    let gleichzeitig = p.zapfungen.iter().filter(|z| z.laeuft(zeit)).count();
    let mut out = Ausgabe::default();
    out.wert("tagesbedarf", p.energie())
        .wert("volumen", p.zapfungen.iter().map(|z| z.warm).sum())
        .wert("spitzenleistung", spitze * 1000.)
        // l/h bei Erwärmertemperatur, der Rechenstand führt m³/h.
        .wert("spitzendurchfluss", spitze / p.je_liter * 0.001)
        .zwischenwert("zeitpunkt_der_spitze", zeit as f64 / 3600., "h")
        .zwischenwert("gleichzeitige_zapfungen", gleichzeitig as f64, "1");
    Ok(out)
}

/// Durchflusserwärmung: Die Leistung muss die größte gleichzeitige Zapfung
/// decken.
pub(super) fn durchfluss(w: &Werte) -> R<Ausgabe> {
    let p = Plan::lesen(w)?;
    let spitze = p
        .wechsel()
        .into_iter()
        .map(|t| p.leistung(t))
        .fold(0., f64::max)
        * 1000.;
    let mut out = Ausgabe::default();
    out.wert("leistung", spitze).wert("speicher", 0.);
    if let Some(vorhanden) = vorhandene_leistung(w)? {
        out.zwischenwert("eingetragene_leistung", vorhanden, "W");
        if vorhanden < spitze * (1. - 1e-9) {
            out.warnung(format!(
                "Eingetragene Heizleistung {} W deckt die größte gleichzeitige Zapfung mit {} W nicht.",
                zahl(vorhanden, 0),
                zahl(spitze, 0)
            ));
        }
    }
    Ok(out)
}
fn vorhandene_leistung(w: &Werte) -> R<Option<f64>> {
    match vor(w, "/leistung").first() {
        Some(b) => w.optional(&format!("{b}/leistung"), "W"),
        None => Ok(None),
    }
}
fn eine(w: &Werte, endung: &str, einheit: &str, was: &str) -> R<f64> {
    match vor(w, endung).first() {
        Some(b) => w.get(&format!("{b}{endung}"), einheit),
        None => Err(format!("{was} fehlt. Wert mit Quelle eintragen.")),
    }
}

/// Speichererwärmung nach dem Summenlinienverfahren. Der Speicher startet
/// voll, wird bei Bedarf sofort nachgeheizt und braucht den größten Fehlbetrag
/// zwischen Entnahme und Nachheizung. Der zweite Tag erfasst einen Rückstand,
/// der über Mitternacht reicht.
pub(super) fn speicher(w: &Werte) -> R<Ausgabe> {
    let p = Plan::lesen(w)?;
    let leistung = eine(w, "/leistung", "W", "Heizleistung")? / 1000.;
    let nutzbar = eine(w, "/nutzbar", "1", "Nutzbarer Anteil des Speichers")?;
    let verlust = match vor(w, "/verlust").first() {
        Some(b) => w.get(&format!("{b}/verlust"), "W")? / 1000.,
        None => 0.,
    };
    let netto = leistung - verlust;
    let bedarf = p.energie();
    if netto * 24. < bedarf * (1. - 1e-9) {
        return Err(format!(
            "Die Heizleistung liefert {} kWh am Tag und deckt den Bedarf von {} kWh nicht. Mit keinem Speicher reicht das aus.",
            zahl(netto * 24., 2),
            zahl(bedarf, 2)
        ));
    }
    let zeiten = p.wechsel();
    let (mut fehlbetrag, mut groesster, mut nachgeheizt) = (0f64, 0f64, 0f64);
    for tag in 0..2 {
        for (i, t) in zeiten.iter().enumerate() {
            let ende = zeiten.get(i + 1).copied().unwrap_or(TAG);
            let stunden = (ende - t) as f64 / 3600.;
            let entnahme = p.leistung(*t) * stunden;
            let neu = (fehlbetrag + entnahme - netto * stunden).max(0.);
            if tag == 1 {
                nachgeheizt += fehlbetrag + entnahme - neu;
            }
            fehlbetrag = neu;
            groesster = groesster.max(neu);
        }
    }
    let mut out = Ausgabe::default();
    out.wert("leistung", leistung * 1000.)
        .wert("speicher", groesster / p.je_liter / nutzbar)
        .zwischenwert("groesster_fehlbetrag", groesster, "kWh")
        .zwischenwert("entnahme_je_tag", bedarf, "kWh")
        .zwischenwert("nachheizung_am_zweiten_tag", nachgeheizt, "kWh")
        .zwischenwert("bereitschaftsverlust", verlust * 1000., "W");
    if verlust == 0. {
        out.warnung("Bereitschaftsverlust des Speichers ist nicht angesetzt.");
    }
    Ok(out)
}

/// Ohne Wahl gibt es kein Ergebnis.
pub(super) fn ungewaehlt(_: &Werte) -> R<Ausgabe> {
    Err("Speicher oder Durchfluss wählen.".into())
}

/// Wasserinhalt vom Erwärmer oder vom letzten zirkulierten Punkt bis zur
/// Entnahmestelle.
pub(super) fn inhalt(w: &Werte) -> R<Ausgabe> {
    let (mut inhalt, mut weg) = (0., 0.);
    for b in vor(w, "/laenge") {
        let nr = b.rsplit('/').next().unwrap_or_default();
        let was = format!("Strecke {nr} · Rohr mit Innendurchmesser");
        let innen = pflicht(w, &format!("{b}/innen"), "mm", &was)? * 0.001;
        let laenge = w.get(&format!("{b}/laenge"), "m")?;
        inhalt += PI * innen * innen / 4. * laenge * 1000.;
        weg += laenge;
    }
    let mut out = Ausgabe::default();
    out.wert("inhalt", inhalt).wert("leitungsweg", weg);
    if let Some(b) = vor(w, "/durchfluss").first() {
        let q = w.get(&format!("{b}/durchfluss"), "m³/h")?;
        if q > 0. {
            out.zwischenwert("ausstosszeit", inhalt * 0.001 / q * 60., "min");
        }
    }
    Ok(out)
}

/// Vergleich mit der eingetragenen Grenze.
pub(super) fn grenze(w: &Werte) -> R<Ausgabe> {
    let grenze = pflicht(
        w,
        "wasser/grenze",
        "l",
        "Zulässiger Wasserinhalt bis zur Entnahme",
    )?;
    let bezug = w
        .schluessel()
        .find(|k| k.starts_with("inhalt_"))
        .ok_or("Wasserinhalt fehlt.")?;
    let inhalt = w.get(bezug, "l")?;
    let mut out = Ausgabe::default();
    out.wert("reserve", grenze - inhalt);
    if inhalt > grenze * (1. + 1e-9) {
        let nr = bezug
            .trim_start_matches("inhalt_")
            .trim_end_matches(".inhalt");
        out.warnung(format!(
            "Entnahmestelle {nr} · {} l stehen in der Leitung, eingetragen sind höchstens {} l. Zirkulation oder Begleitheizung vorsehen oder die Leitung verkürzen.",
            zahl(inhalt, 2),
            zahl(grenze, 2)
        ));
    }
    Ok(out)
}
