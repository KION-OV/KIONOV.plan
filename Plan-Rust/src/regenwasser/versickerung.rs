//! REG-03 · Versickerung über eine Mulde oder eine Rigole.
//!
//! Regenreihe und Flächen funktionieren wie bei der Rückhaltung. An die Stelle
//! des Drosselabflusses tritt die Versickerung: Durchlässigkeitsbeiwert mal
//! Bemessungsfaktor mal Versickerungsfläche. Welche Faktoren gelten, steht im
//! Regelwerk am Ort. Hier sind sie Eingaben mit Quelle.
//!
//! | Schritt | Rechnung |
//! |---|---|
//! | `sicker-flaeche` | abflusswirksame Fläche der Fallrohre und weitere Flächen |
//! | `sicker-boden` | Versickerungsrate aus kf und Bemessungsfaktor |
//! | `sicker-dauer-NNN` | Muldenvolumen oder Rigolenlänge für eine Regendauer |
//! | `sicker-volumen` | größtes Muldenvolumen und Einstauhöhe |
//! | `sicker-laenge` | größte Rigolenlänge und ihr Speichervolumen |
//! | `sicker-entleerung` | Zeit bis zum Leerlaufen |
//! | `sicker-grundwasser` | Abstand der Sohle zum Grundwasser |
use super::speicher::{
    eintrag, flaechenschritt, groesster, leerzeit, regen, reihe, stufe, Anlage, FALLROHRE,
    HAEUFIGKEIT, HERKUNFT, LEERZEIT, ORT, REIHE, REIHENSPALTEN, REIHENWAHL, ZUSATZ, ZUSCHLAG,
};
use super::*;
use crate::rechnung::{Ausgabe, Rechenmodell, Verfahren, Werte};
use crate::trinkwasser::block::{feld, merke_angaben, Form};

const REGEL: (&str, &str) = (
    "KIONOV.plan Versickerung · Blockregen und gleichbleibende Versickerungsrate",
    "kionov.versickerung.v1",
);
const BODEN: (&str, u32) = ("Versickerungsrate des Bodens", 1);
const MULDE: (&str, u32) = ("Muldenvolumen je Regendauer", 1);
const RIGOLE: (&str, u32) = ("Rigolenlänge je Regendauer", 1);
const VOLUMEN: (&str, u32) = ("Maßgebendes Muldenvolumen", 1);
const LAENGE: (&str, u32) = ("Maßgebende Rigolenlänge", 1);
const LEER_MULDE: (&str, u32) = ("Entleerung der Mulde", 1);
const LEER_RIGOLE: (&str, u32) = ("Entleerung der Rigole", 1);
const GRUNDWASSER: (&str, u32) = ("Abstand zum Grundwasser", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    eintrag(BODEN, boden),
    eintrag(MULDE, mulde),
    eintrag(RIGOLE, rigole),
    eintrag(VOLUMEN, volumen),
    eintrag(LAENGE, laenge),
    eintrag(LEER_MULDE, leer_mulde),
    eintrag(LEER_RIGOLE, leer_rigole),
    eintrag(GRUNDWASSER, grundwasser),
];

/// Bauarten der Anlage.
pub(crate) const ART: [(&str, &str); 2] = [("mulde", "Mulde oder Fläche"), ("rigole", "Rigole")];

pub(crate) const VERSICKERUNG: Form = Form {
    titel: "Angaben zur Versickerung",
    felder: &[
        feld("kf", "Durchlässigkeitsbeiwert kf", "m/s", 1e-12, 1.),
        feld("faktor", "Bemessungsfaktor für kf", "1", 0.001, 10.),
        feld("kfmin", "Zulässiger kf-Wert ab", "m/s", 1e-12, 1.),
        feld("kfmax", "Zulässiger kf-Wert bis", "m/s", 1e-12, 1.),
        feld(
            "sohle",
            "Sohle der Versickerungsanlage",
            "m",
            -1000.,
            10_000.,
        ),
        feld(
            "grundwasser",
            "Höchster Grundwasserstand",
            "m",
            -1000.,
            10_000.,
        ),
        feld("abstand", "Mindestabstand zum Grundwasser", "m", 0., 100.),
        ZUSCHLAG,
        ZUSATZ,
        feld(
            "flaeche",
            "Mulde · Versickerungsfläche",
            "m²",
            0.01,
            1_000_000.,
        ),
        feld("einstau", "Mulde · zulässige Einstauhöhe", "m", 0.001, 10.),
        feld("breite", "Rigole · Breite", "m", 0.01, 100.),
        feld("hoehe", "Rigole · Höhe", "m", 0.01, 20.),
        feld("koeffizient", "Rigole · Speicherkoeffizient", "1", 0.01, 1.),
        feld(
            "wand",
            "Rigole · angerechneter Anteil je Seitenwand",
            "1",
            0.,
            1.,
        ),
        feld("laenge", "Rigole · vorhandene Länge", "m", 0.01, 10_000.),
        LEERZEIT,
    ],
    liste: REIHE,
    spalten: REIHENSPALTEN,
    wahl: &[("art", "Art der Anlage"), REIHENWAHL, ORT, HAEUFIGKEIT],
    bezug: FALLROHRE,
};

pub(super) fn pruefe(b: &Block) -> R<()> {
    b.pruefe(&VERSICKERUNG, "Versickerung")?;
    if let Some(t) = b.text(REIHENWAHL.0) {
        if !HERKUNFT.iter().any(|h| h.0 == t) {
            return Err(format!(
                "Versickerung · Herkunft der Regenreihe {t} ist unbekannt."
            ));
        }
    }
    match b.text("art") {
        Some(t) if !ART.iter().any(|a| a.0 == t) => {
            Err(format!("Versickerung · Art der Anlage {t} ist unbekannt."))
        }
        _ => Ok(()),
    }
}

pub(super) fn schritte(r: &mut Rechenmodell, b: &Block) {
    let a = Anlage::Versickerung;
    let q = (a.name(), Some(b), a.form());
    let rate = || vec!["sicker-boden.rate".to_string()];
    flaechenschritt(r, a, b);
    let mut ein = Vec::new();
    merke_angaben(r, &mut ein, a.key(), q, &["kf", "faktor", "kfmin", "kfmax"]);
    r.schritt("sicker-boden", BODEN, REGEL, ein, &[("rate", "m/s")]);
    let mut ein = Vec::new();
    merke_angaben(
        r,
        &mut ein,
        a.key(),
        q,
        &["sohle", "grundwasser", "abstand"],
    );
    r.schritt(
        "sicker-grundwasser",
        GRUNDWASSER,
        REGEL,
        ein,
        &[("abstand", "m")],
    );
    let ist_mulde = match b.text("art") {
        Some("mulde") => true,
        Some("rigole") => false,
        // Ohne Bauart gibt es keine Bemessung. Der Boden ist trotzdem geprüft.
        _ => return,
    };
    let (methode, wert) = if ist_mulde {
        (MULDE, ("volumen", "m³"))
    } else {
        (RIGOLE, ("laenge", "m"))
    };
    let keys: &[&str] = if ist_mulde {
        &["flaeche", "zuschlag"]
    } else {
        &["breite", "hoehe", "koeffizient", "wand", "zuschlag"]
    };
    let mut alle = reihe(r, a, b);
    for i in 0..b.posten.len() {
        let mut ein = stufe(a, i);
        ein.extend(rate());
        merke_angaben(r, &mut ein, a.key(), q, keys);
        let name = format!("sicker-dauer-{i:03}");
        r.schritt(&name, methode, REGEL, ein, &[wert]);
        alle.push(format!("{name}.{}", wert.0));
    }
    let mut leer = rate();
    if ist_mulde {
        merke_angaben(r, &mut alle, a.key(), q, &["flaeche", "einstau"]);
        r.schritt(
            "sicker-volumen",
            VOLUMEN,
            REGEL,
            alle,
            &[("volumen", "m³"), ("einstau", "m")],
        );
        leer.push("sicker-volumen.einstau".into());
        merke_angaben(r, &mut leer, a.key(), q, &["entleerung"]);
        r.schritt(
            "sicker-entleerung",
            LEER_MULDE,
            REGEL,
            leer,
            &[("dauer", "h")],
        );
    } else {
        let keys = ["breite", "hoehe", "koeffizient", "laenge"];
        merke_angaben(r, &mut alle, a.key(), q, &keys);
        r.schritt(
            "sicker-laenge",
            LAENGE,
            REGEL,
            alle,
            &[("laenge", "m"), ("volumen", "m³")],
        );
        let keys = ["breite", "hoehe", "koeffizient", "wand", "entleerung"];
        merke_angaben(r, &mut leer, a.key(), q, &keys);
        r.schritt(
            "sicker-entleerung",
            LEER_RIGOLE,
            REGEL,
            leer,
            &[("dauer", "h")],
        );
    }
}

/// Mehrere Pflichtwerte. Was fehlt, steht zusammen in einer Meldung.
fn alle<const N: usize>(w: &Werte, keys: [&str; N]) -> R<[f64; N]> {
    let mut out = [0.; N];
    let mut fehlt = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        let f = VERSICKERUNG
            .felder
            .iter()
            .find(|f| f.key == *k)
            .ok_or("Unbekannte Angabe zur Versickerung.")?;
        match w.optional(&format!("sicker/{k}"), f.einheit)? {
            Some(v) => out[i] = v,
            None => fehlt.push(f.name),
        }
    }
    if fehlt.is_empty() {
        Ok(out)
    } else {
        Err(format!(
            "Nicht eingetragen: {}. Werte mit Quelle ergänzen.",
            fehlt.join(", ")
        ))
    }
}
/// kf-Werte sind klein, deshalb Zehnerpotenzen.
fn hoch(v: f64) -> String {
    format!("{v:.1e}").replace('.', ",")
}

fn boden(w: &Werte) -> R<Ausgabe> {
    let [kf, faktor] = alle(w, ["kf", "faktor"])?;
    let min = w.optional("sicker/kfmin", "m/s")?;
    let max = w.optional("sicker/kfmax", "m/s")?;
    let mut out = Ausgabe::default();
    out.wert("rate", kf * faktor);
    if min.is_none() || max.is_none() {
        out.warnung("Zulässiger Bereich für kf ist nicht vollständig eingetragen.");
    }
    if let Some(m) = min.filter(|m| kf < *m) {
        out.warnung(format!(
            "Boden ist zu wenig durchlässig. kf {} m/s liegt unter {} m/s.",
            hoch(kf),
            hoch(m)
        ));
    }
    if let Some(m) = max.filter(|m| kf > *m) {
        out.warnung(format!(
            "Boden ist zu stark durchlässig. kf {} m/s liegt über {} m/s.",
            hoch(kf),
            hoch(m)
        ));
    }
    Ok(out)
}

/// Auf die Mulde fällt auch der Regen über ihrer eigenen Fläche.
fn mulde(w: &Werte) -> R<Ausgabe> {
    let [zulauf, dauer, spende] = regen(w)?;
    let rate = w.get("sicker-boden.rate", "m/s")?;
    let [flaeche, zuschlag] = alle(w, ["flaeche", "zuschlag"])?;
    let eigen = flaeche * spende / 10_000.;
    let versickert = flaeche * rate * 1000.;
    let rest = (zulauf + eigen - versickert).max(0.);
    let mut out = Ausgabe::default();
    out.wert("volumen", rest * dauer / 1000. * zuschlag)
        .zwischenwert("Zulauf", zulauf, "l/s")
        .zwischenwert("Regen auf die Mulde", eigen, "l/s")
        .zwischenwert("Versickerung", versickert, "l/s");
    Ok(out)
}

/// Versickernde Fläche je Meter Rigole: Sohle und angerechnete Wände.
fn umfang(breite: f64, hoehe: f64, wand: f64) -> f64 {
    breite + 2. * wand * hoehe
}

/// Zulauf · Dauer · Zuschlag = Länge · (Speicher je Meter + Versickerung je
/// Meter · Dauer · Zuschlag), nach der Länge aufgelöst.
fn rigole(w: &Werte) -> R<Ausgabe> {
    let [zulauf, dauer, _] = regen(w)?;
    let rate = w.get("sicker-boden.rate", "m/s")?;
    let [breite, hoehe, koeffizient, wand, zuschlag] =
        alle(w, ["breite", "hoehe", "koeffizient", "wand", "zuschlag"])?;
    let speicher = breite * hoehe * koeffizient;
    let versickert = umfang(breite, hoehe, wand) * rate;
    let zeit = dauer * zuschlag;
    let mut out = Ausgabe::default();
    out.wert(
        "laenge",
        zulauf / 1000. * zeit / (speicher + versickert * zeit),
    )
    .zwischenwert("Zulauf", zulauf, "l/s")
    .zwischenwert("Speicher je Meter", speicher * 1000., "l")
    .zwischenwert("Versickerung je Meter", versickert * 1000., "l/s");
    Ok(out)
}

fn volumen(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    let v = groesster(w, ".volumen", "m³", &mut out)?;
    let [flaeche] = alle(w, ["flaeche"])?;
    let einstau = v / flaeche;
    out.wert("volumen", v).wert("einstau", einstau);
    match w.optional("sicker/einstau", "m")? {
        Some(max) if einstau > max + 1e-9 => {
            out.warnung(format!(
                "Einstauhöhe {} m ist größer als die zulässigen {} m. Mulde vergrößern.",
                zahl(einstau, 2),
                zahl(max, 2)
            ));
        }
        Some(_) => {}
        None => {
            out.warnung("Zulässige Einstauhöhe der Mulde ist nicht eingetragen.");
        }
    }
    Ok(out)
}

fn laenge(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    let l = groesster(w, ".laenge", "m", &mut out)?;
    let [breite, hoehe, koeffizient] = alle(w, ["breite", "hoehe", "koeffizient"])?;
    out.wert("laenge", l)
        .wert("volumen", l * breite * hoehe * koeffizient);
    if let Some(da) = w.optional("sicker/laenge", "m")? {
        if da < l - 1e-9 {
            out.warnung(format!(
                "Vorhandene Rigole mit {} m ist zu kurz. Erforderlich sind {} m.",
                zahl(da, 2),
                zahl(l, 2)
            ));
        }
    }
    Ok(out)
}

fn leer_mulde(w: &Werte) -> R<Ausgabe> {
    let einstau = w.get("sicker-volumen.einstau", "m")?;
    let rate = w.get("sicker-boden.rate", "m/s")?;
    let mut out = Ausgabe::default();
    leerzeit(w, "sicker", einstau / rate / 3600., &mut out)?;
    Ok(out)
}
/// Die Zeit für eine volle Rigole hängt nicht von ihrer Länge ab.
fn leer_rigole(w: &Werte) -> R<Ausgabe> {
    let rate = w.get("sicker-boden.rate", "m/s")?;
    let [breite, hoehe, koeffizient, wand] = alle(w, ["breite", "hoehe", "koeffizient", "wand"])?;
    let speicher = breite * hoehe * koeffizient;
    let h = speicher / (umfang(breite, hoehe, wand) * rate) / 3600.;
    let mut out = Ausgabe::default();
    leerzeit(w, "sicker", h, &mut out)?;
    Ok(out)
}

fn grundwasser(w: &Werte) -> R<Ausgabe> {
    let [sohle, wasser, min] = alle(w, ["sohle", "grundwasser", "abstand"])?;
    let mut out = Ausgabe::default();
    out.wert("abstand", sohle - wasser);
    if sohle - wasser < min - 1e-9 {
        out.warnung(format!(
            "Abstand zum Grundwasser {} m ist kleiner als die eingetragenen {} m.",
            zahl(sohle - wasser, 2),
            zahl(min, 2)
        ));
    }
    Ok(out)
}
