//! Rechenverfahren der Schmutzwasserleitungen. Sie lesen nur ihre Eingaben.
use super::R;
use crate::rechnung::{Ausgabe, Werte};
use crate::trinkwasser::block::{pflicht, vor};
use crate::trinkwasser::zahl;
use std::f64::consts::PI;

const G: f64 = 9.80665;

/// Nummer der Strecke aus `strecke/<Nummer>/…`.
fn nummer(w: &Werte) -> R<String> {
    w.schluessel()
        .find_map(|k| Some(k.strip_prefix("strecke/")?.split_once('/')?.0))
        .map(String::from)
        .ok_or_else(|| "Strecke fehlt.".to_string())
}

/// Nummer der Strecke aus dem Bezug `abfluss_<Nummer>.abfluss`.
fn leitung(w: &Werte) -> R<String> {
    vor(w, ".abfluss")
        .first()
        .map(|b| b.trim_start_matches("abfluss_").to_string())
        .ok_or_else(|| "Abfluss fehlt.".to_string())
}

/// Schmutzwasserabfluss aus den Anschlusswerten hinter der Strecke:
/// Q = K · √ΣDU, mindestens der größte einzelne Anschlusswert. Dazu kommt der
/// Dauerabfluss. K und DU gelten mit Werten in l/s.
pub(super) fn abfluss(w: &Werte) -> R<Ausgabe> {
    let (mut summe, mut groesster, mut dauer) = (0., 0_f64, 0.);
    for b in vor(w, "/anzahl") {
        let id = b.trim_start_matches("gegenstand/");
        let anzahl = w.get(&format!("{b}/anzahl"), "1")?;
        let was = format!("Gegenstand {id} · Anschlusswert DU");
        let du = pflicht(w, &format!("{b}/du"), "l/s", &was)?;
        summe += anzahl * du;
        groesster = groesster.max(du);
        dauer += w.optional(&format!("{b}/dauer"), "l/s")?.unwrap_or(0.);
    }
    for b in vor(w, ".summe") {
        summe += w.get(&format!("{b}.summe"), "l/s")?;
        groesster = groesster.max(w.get(&format!("{b}.groesster"), "l/s")?);
        dauer += w.get(&format!("{b}.dauer"), "l/s")?;
    }
    let k = pflicht(w, "vorgaben/k", "1", "Abflusskennzahl K")?;
    let gleichzeitig = k * summe.sqrt();
    let mut out = Ausgabe::default();
    out.wert("summe", summe)
        .wert("groesster", groesster)
        .wert("dauer", dauer)
        .wert("abfluss", gleichzeitig.max(groesster) + dauer)
        .zwischenwert("aus_anschlusswerten", gleichzeitig, "l/s");
    Ok(out)
}

/// Gefälle der Rohrachse in Fließrichtung.
pub(super) fn gefaelle(w: &Werte) -> R<Ausgabe> {
    let nr = nummer(w)?;
    let oben = w.get(&format!("strecke/{nr}/oben"), "m")?;
    let unten = w.get(&format!("strecke/{nr}/unten"), "m")?;
    let waagrecht = w.get(&format!("strecke/{nr}/waagrecht"), "m")?;
    let hoehe = oben - unten;
    let mut out = Ausgabe::default();
    out.wert("gefaelle", hoehe / waagrecht * 100.)
        .wert("sohlgefaelle", hoehe / waagrecht.hypot(hoehe))
        .zwischenwert("hoehenunterschied", hoehe, "m");
    if hoehe.abs() < 1e-6 {
        out.warnung(format!("Strecke {nr} · Leitung ohne Gefälle."));
    } else if hoehe < 0. {
        out.warnung(format!(
            "Strecke {nr} · Gegengefälle {} %.",
            zahl(-hoehe / waagrecht * 100., 2)
        ));
    }
    Ok(out)
}

/// Kreisrohr mit freiem Wasserspiegel.
#[derive(Clone, Copy, Debug)]
pub(super) struct Kreisrohr {
    /// Innendurchmesser in m.
    pub innen: f64,
    /// Sohlgefälle in m/m.
    pub gefaelle: f64,
    /// Betriebliche Rauheit in m.
    pub rauheit: f64,
    /// Kinematische Viskosität in m²/s.
    pub zaehigkeit: f64,
}
impl Kreisrohr {
    /// Abfluss in m³/s und Geschwindigkeit in m/s nach Prandtl und Colebrook
    /// mit dem hydraulischen Durchmesser. `h` ist der Füllungsgrad.
    pub fn bei(&self, h: f64) -> (f64, f64) {
        let h = h.clamp(0., 1.);
        if h <= 0. || self.gefaelle <= 0. {
            return (0., 0.);
        }
        let winkel = 2. * (1. - 2. * h).acos();
        let flaeche = self.innen * self.innen / 8. * (winkel - winkel.sin());
        let umfang = self.innen * winkel / 2.;
        let d = 4. * flaeche / umfang;
        let w = (2. * G * self.gefaelle * d).sqrt();
        if w <= 0. {
            return (0., 0.);
        }
        let zaeh = 2.51 * self.zaehigkeit / (d * w);
        let v = -2. * (zaeh + self.rauheit / (3.71 * d)).log10() * w;
        // Bei hauchdünner Strömung gilt der Ansatz nicht mehr.
        let v = v.max(0.);
        (flaeche * v, v)
    }
    /// Kleinster Füllungsgrad für den Abfluss `q` in m³/s. `None`, wenn das
    /// Rohr ihn auch bei günstigster Füllung nicht abführt.
    pub fn fuellung(&self, q: f64) -> Option<f64> {
        if q <= 0. {
            return Some(0.);
        }
        let mut oben = (1..=1000)
            .map(|i| f64::from(i) / 1000.)
            .find(|h| self.bei(*h).0 >= q)?;
        let mut unten = oben - 0.001;
        for _ in 0..60 {
            let mitte = (unten + oben) / 2.;
            if self.bei(mitte).0 < q {
                unten = mitte;
            } else {
                oben = mitte;
            }
        }
        Some(oben)
    }
}

pub(super) fn fuellung(w: &Werte) -> R<Ausgabe> {
    let nr = leitung(w)?;
    let q = w.get(&format!("abfluss_{nr}.abfluss"), "l/s")?;
    let gefaelle = w.get(&format!("gefaelle_{nr}.sohlgefaelle"), "1")?;
    if gefaelle <= 0. {
        return Err(format!(
            "Strecke {nr} · Füllungsgrad ohne Gefälle nicht berechenbar."
        ));
    }
    let innen = pflicht(
        w,
        &format!("leitung/{nr}/innen"),
        "mm",
        &format!("Strecke {nr} · Innendurchmesser"),
    )?;
    let rauheit = pflicht(w, "vorgaben/rauheit", "mm", "Betriebliche Rauheit")?;
    let zaeh = pflicht(w, "vorgaben/zaeh", "mm²/s", "Kinematische Viskosität")?;
    let rohr = Kreisrohr {
        innen: innen * 0.001,
        gefaelle,
        rauheit: rauheit * 0.001,
        zaehigkeit: zaeh * 1e-6,
    };
    let voll = rohr.bei(1.).0 * 1000.;
    let mut out = Ausgabe::default();
    out.zwischenwert("abfluss_bei_vollfuellung", voll, "l/s");
    let (grad, v) = match rohr.fuellung(q * 0.001) {
        Some(h) => (h, rohr.bei(h).1),
        None => {
            out.warnung(format!(
                "Strecke {nr} · {} l/s laufen bei diesem Gefälle nicht frei ab. Vollgefüllt sind es {} l/s.",
                zahl(q, 2),
                zahl(voll, 2)
            ));
            let flaeche = PI * rohr.innen * rohr.innen / 4.;
            (1., q * 0.001 / flaeche)
        }
    };
    out.wert("fuellungsgrad", grad).wert("geschwindigkeit", v);
    match w.optional(&format!("leitung/{nr}/fuellung"), "1")? {
        Some(grenze) => {
            let zulaessig = rohr.bei(grenze).0 * 1000.;
            out.zwischenwert("zulaessiger_abfluss", zulaessig, "l/s");
            if grad > grenze + 1e-9 {
                out.warnung(format!(
                    "Strecke {nr} · Füllungsgrad {} über den zulässigen {}. Gefälle oder Durchmesser prüfen.",
                    zahl(grad, 2),
                    zahl(grenze, 2)
                ));
            }
        }
        None => {
            out.warnung("Zulässiger Füllungsgrad ist nicht eingetragen.");
        }
    }
    if let Some(m) = w.optional("vorgaben/tempo", "m/s")? {
        if q > 0. && v < m - 1e-9 {
            out.warnung(format!(
                "Strecke {nr} · Geschwindigkeit {} m/s unter den eingetragenen {} m/s.",
                zahl(v, 2),
                zahl(m, 2)
            ));
        }
    }
    Ok(out)
}

/// Vergleich mit dem belegten zulässigen Abfluss der Falleitung. Er hängt von
/// Durchmesser, Abzweigform und Lüftung ab und ist deshalb eine Eingabe.
pub(super) fn falleitung(w: &Werte) -> R<Ausgabe> {
    let nr = leitung(w)?;
    let q = w.get(&format!("abfluss_{nr}.abfluss"), "l/s")?;
    let zulaessig = pflicht(
        w,
        &format!("leitung/{nr}/falleitung"),
        "l/s",
        &format!("Strecke {nr} · Zulässiger Abfluss der Falleitung"),
    )?;
    let mut out = Ausgabe::default();
    out.wert("reserve", zulaessig - q)
        .zwischenwert("auslastung", q / zulaessig * 100., "%");
    if q > zulaessig * (1. + 1e-9) {
        out.warnung(format!(
            "Strecke {nr} · Falleitung mit {} l/s über den zulässigen {} l/s.",
            zahl(q, 2),
            zahl(zulaessig, 2)
        ));
    }
    Ok(out)
}

/// Winkel zwischen Zufluss und Fließrichtung der Sammelleitung. Null heißt
/// geradeaus, über 90° fließt das Wasser gegen den Strom ein.
pub(super) fn winkel(w: &Werte) -> R<Ausgabe> {
    let nr = nummer(w)?;
    let winkel = w.get(&format!("strecke/{nr}/winkel"), "°")?;
    let mut out = Ausgabe::default();
    out.wert("winkel", winkel);
    if winkel > 90. + 1e-6 {
        out.warnung(format!(
            "Strecke {nr} · Zufluss mit {}° gegen die Fließrichtung der Sammelleitung.",
            zahl(winkel, 0)
        ));
    } else {
        match w.optional("vorgaben/winkel", "°")? {
            Some(m) if winkel > m + 1e-6 => {
                out.warnung(format!(
                    "Strecke {nr} · Anschlusswinkel {}° über den zulässigen {}°.",
                    zahl(winkel, 0),
                    zahl(m, 0)
                ));
            }
            Some(_) => {}
            None => {
                out.warnung("Zulässiger Anschlusswinkel ist nicht eingetragen.");
            }
        }
    }
    Ok(out)
}

/// Länge der Anschlussleitung vom Gegenstand bis zur ersten belüfteten Stelle.
pub(super) fn unbelueftet(w: &Werte) -> R<Ausgabe> {
    let mut laenge = 0.;
    let mut strecken = Vec::new();
    for b in vor(w, "/laenge") {
        laenge += w.get(&format!("{b}/laenge"), "m")?;
        strecken.push(b.trim_start_matches("strecke/").to_string());
    }
    let mut out = Ausgabe::default();
    out.wert("laenge", laenge);
    match w.optional("vorgaben/unbelueftet", "m")? {
        Some(m) if laenge > m + 1e-9 => {
            out.warnung(format!(
                "Anschlussleitung über Strecke {} · {} m ohne Belüftung, zulässig sind {} m.",
                strecken.join(", "),
                zahl(laenge, 2),
                zahl(m, 2)
            ));
        }
        Some(_) => {}
        None => {
            out.warnung("Größte Länge unbelüfteter Anschlussleitungen ist nicht eingetragen.");
        }
    }
    Ok(out)
}
