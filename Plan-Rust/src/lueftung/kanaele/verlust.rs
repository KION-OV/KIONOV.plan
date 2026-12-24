//! LUE-05 · Reibungszahl aus der Rauheit und ungünstigster Weg eines Strangs.
//!
//! | Schritt | Inhalt |
//! |---|---|
//! | `reibungszahl_<s>` | Re = v · dh / ν, daraus λ. Nur für Strecken mit Rauheit. |
//! | `unguenstig` | Größter Druckverlust ab Gerät, dazu die Mengenbilanz |
//!
//! Turbulent gilt die Gleichung von Colebrook (1939, Journal of the
//! Institution of Civil Engineers 11), bis Re 2320 im runden Kanal das Gesetz
//! von Hagen und Poiseuille mit λ = 64 / Re. Den Druckverlust daraus rechnet
//! der Schritt `druck_<s>` nach Darcy und Weisbach.
use super::aufbau::{pname, sname};
use super::netz::Baum;
use super::rechnen::{angabe, strecke, vollstaendig, vorstufe, LUFT};
use super::*;
use crate::rechnung::{Ausgabe, Rechenmodell, Werte};

pub(super) const REIBUNGSZAHL: (&str, u32) = ("Reibungszahl nach Colebrook", 1);
pub(super) const UNGUENSTIG: (&str, u32) = ("Ungünstigster Weg und Mengenbilanz", 1);
const REGEL: (&str, &str) = (
    "KIONOV.plan Druckverlust nach Darcy und Weisbach mit Reibungszahl nach Colebrook (1939), Vorbemessung",
    "LUE-05 v1",
);

/// Bis hier gilt die Strömung im Rohr als laminar.
const LAMINAR: f64 = 2320.;
/// Darunter schwankt die Strömung zwischen laminar und turbulent.
const TURBULENT: f64 = 4000.;
/// Größte bezogene Rauheit im üblichen Anwendungsbereich der Gleichung.
const RAUHEIT_BIS: f64 = 0.05;

/// Eingaben und Schritt der Reibungszahl. `druck` erhält den Bezug darauf.
pub(super) fn reibung_eintragen(r: &mut Rechenmodell, id: u32, druck: &mut Vec<String>) {
    let n = sname(id);
    let rauheit = format!("strecke/{n}/rauheit");
    if !r.eingaben.contains_key(&rauheit) {
        return;
    }
    let mut eingaben = vec![format!("strecke/{n}/passt"), rauheit];
    // Der Durchmesser zeigt dem Schritt, dass der Kanal rund ist.
    for key in [format!("strecke/{n}/d"), "strang/zaehigkeit".to_string()] {
        if r.eingaben.contains_key(&key) {
            eingaben.push(key);
        }
    }
    eingaben.push(format!("geschwindigkeit_{n}.v"));
    eingaben.push(format!("querschnitt_{n}.durchmesser"));
    r.schritt(
        &format!("reibungszahl_{n}"),
        REIBUNGSZAHL,
        REGEL,
        eingaben,
        &[("reynolds", "1"), ("lambda", "1")],
    );
    druck.push(format!("reibungszahl_{n}.lambda"));
}

/// Schritt über alle Auslässe. Die Wege müssen schon im Modell stehen.
pub(super) fn unguenstig_eintragen(
    r: &mut Rechenmodell,
    netz: &Kanalnetz,
    baum: &Baum,
    auslass: &BTreeMap<u32, String>,
) {
    let mut eingaben: Vec<String> = r
        .eingaben
        .keys()
        .filter(|k| k.starts_with("punkt/") && k.ends_with("/offen"))
        .cloned()
        .collect();
    // Mit offenem Ende fehlt dessen Luftmenge. Der Schritt nennt dann nur
    // diesen Grund.
    if !eingaben.is_empty() {
        abschliessen(r, eingaben);
        return;
    }
    for (id, schritt) in auslass {
        if netz.punkte.contains_key(id) {
            eingaben.push(format!("{schritt}.{}", pname(*id)));
            eingaben.push(format!("weg_{}.gesamt", pname(*id)));
        }
    }
    let geraet = netz
        .punkte
        .iter()
        .find(|(_, p)| p.art == Punktart::Geraet)
        .map(|(id, _)| *id);
    for s in geraet.and_then(|g| baum.ab.get(&g)).into_iter().flatten() {
        eingaben.push(format!("luft_{}.menge", sname(*s)));
    }
    abschliessen(r, eingaben);
}
fn abschliessen(r: &mut Rechenmodell, eingaben: Vec<String>) {
    r.schritt(
        "unguenstig",
        UNGUENSTIG,
        REGEL,
        eingaben,
        &[("druck", "Pa"), ("menge", LUFT), ("punkt", "1")],
    );
}

/// Colebrook: 1/√λ = −2 · lg(2,51 / (Re · √λ) + k / (3,71 · dh)). Die
/// Fixpunktrechnung über 1/√λ zieht sich im turbulenten Bereich sicher
/// zusammen. Liefert λ und die Zahl der Schritte.
pub(super) fn colebrook(re: f64, bezogen: f64) -> R<(f64, u32)> {
    let mut x = 7.;
    for n in 1..=100_u32 {
        let neu: f64 = -2. * (2.51 * x / re + bezogen / 3.71).log10();
        if !neu.is_finite() || neu <= 0. {
            break;
        }
        if (neu - x).abs() <= 1e-13 * neu {
            return Ok((1. / (neu * neu), n));
        }
        x = neu;
    }
    Err("Die Reibungszahl lässt sich mit dieser Rauheit und Luftmenge nicht bestimmen.".into())
}

pub(super) fn reibungszahl(w: &Werte) -> R<Ausgabe> {
    let s = strecke(w)?;
    let mut offen = Vec::new();
    let k = angabe(w, &format!("{s}/rauheit"), "mm", "Rauheit", &mut offen)? / 1000.;
    let nu = angabe(
        w,
        "strang/zaehigkeit",
        "mm²/s",
        "Zähigkeit der Luft",
        &mut offen,
    )? * 1e-6;
    vollstaendig(&offen)?;
    let rund = w.optional(&format!("{s}/d"), "mm")?.is_some();
    let v = vorstufe(w, ".v", "m/s")?;
    let dh = vorstufe(w, ".durchmesser", "m")?;
    let re = v * dh / nu;
    let bezogen = k / dh;
    let mut out = Ausgabe::default();
    let lambda = if re == 0. {
        out.warnung("Ohne Luftstrom gibt es keine Reibung. Die Reibungszahl steht auf null.");
        0.
    } else if re <= LAMINAR {
        if !rund {
            return Err(format!(
                "Laminare Strömung im Rechteckkanal (Re {}). Reibungszahl oder Druckgefälle mit Quelle eingeben.",
                fest(re, 0)
            ));
        }
        64. / re
    } else {
        if re < TURBULENT {
            out.warnung(format!(
                "Re {} liegt im Übergang zwischen laminarer und turbulenter Strömung. Gerechnet wird turbulent, der Wert ist unsicher.",
                fest(re, 0)
            ));
        }
        if bezogen > RAUHEIT_BIS {
            out.warnung(format!(
                "Die Rauheit beträgt {} % des Durchmessers. Üblich ist die Gleichung bis 5 %.",
                fest(bezogen * 100., 1)
            ));
        }
        let (lambda, schritte) = colebrook(re, bezogen)?;
        out.zwischenwert("rechenschritte", f64::from(schritte), "1");
        lambda
    };
    out.wert("reynolds", re)
        .wert("lambda", lambda)
        .zwischenwert("bezogene_rauheit", bezogen, "1");
    Ok(out)
}

/// Größter Druckverlust aller Auslässe mit Luftstrom. Ein offener Weg sperrt
/// das Ergebnis, denn er könnte der ungünstigste sein.
pub(super) fn unguenstig(w: &Werte) -> R<Ausgabe> {
    let ende = w
        .schluessel()
        .find_map(|k| k.strip_prefix("punkt/")?.strip_suffix("/offen"));
    if let Some(p) = ende {
        return Err(format!(
            "Offenes Ende an {p}. Der ungünstigste Weg steht erst mit vollständigem Verlauf fest."
        ));
    }
    let mut out = Ausgabe::default();
    let (mut am_geraet, mut summe) = (0., 0.);
    let mut groesster: Option<(f64, u32)> = None;
    for k in w.schluessel() {
        if k.starts_with("luft_") {
            am_geraet += w.get(k, LUFT)?;
        }
        let Some(id) = k
            .strip_prefix("weg_p")
            .and_then(|k| k.strip_suffix(".gesamt"))
            .and_then(|k| k.parse::<u32>().ok())
        else {
            continue;
        };
        let p = pname(id);
        let ende = format!(".{p}");
        let menge = w
            .schluessel()
            .find(|k| k.starts_with("auslass_") && k.ends_with(&ende))
            .ok_or_else(|| format!("Luftmenge {p} fehlt."))?;
        let q = w.get(menge, LUFT)?;
        summe += q;
        if q <= 0. {
            out.warnung(format!("{p} führt keine Luft und zählt hier nicht mit."));
            continue;
        }
        let dp = w.get(k, "Pa")?;
        out.zwischenwert(&format!("weg_{p}"), dp, "Pa");
        // Bei gleichem Druckverlust gilt die kleinere Nummer.
        if groesster.is_none_or(|(g, alt)| dp > g || (dp == g && id < alt)) {
            groesster = Some((dp, id));
        }
    }
    let (druck, punkt) = groesster.ok_or("Kein Auslass dieses Strangs führt Luft.")?;
    if (am_geraet - summe).abs() > GENAU {
        return Err(format!(
            "Mengenbilanz geht nicht auf: am Gerät {} m³/h, an den Auslässen {} m³/h.",
            zahl(am_geraet),
            zahl(summe)
        ));
    }
    out.wert("druck", druck)
        .wert("menge", summe)
        .wert("punkt", f64::from(punkt))
        .zwischenwert("am_geraet", am_geraet, LUFT);
    Ok(out)
}
