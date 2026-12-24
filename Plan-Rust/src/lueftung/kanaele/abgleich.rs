//! LUE-07 · Druckverlust am Auslass, Drosselorgane und Abgleich.
//!
//! | Schritt | Inhalt |
//! |---|---|
//! | `bauteil_<p>` | Druckverlust des Auslasses bei seiner Luftmenge |
//! | `drossel_<p>` | Druckverlust des Drosselorgans, offen und ganz geschlossen |
//! | `abgleich_<p>` | Nötige Drosselung, Restabweichung, Bewertung |
//!
//! Der Verlust am Auslass und das offene Drosselorgan gehören zum Weg. So
//! passen ungünstigster Weg, Anforderung an das Gerät und Abgleich zusammen.
//! Jeder andere Weg muss den Abstand zum ungünstigsten Weg abbauen.
//!
//! Eine feste Stellung hat einen festen Beiwert. Ihr Druckverlust steigt
//! deshalb mit dem Quadrat der Luftmenge.
use super::aufbau::{eingabe, pname};
use super::geraet::GENAU_PA;
use super::rechnen::{angabe, vollstaendig, vorstufe, LUFT};
use super::*;
use crate::rechnung::{Art, Ausgabe, Eingabe, Rechenmodell, Werte};

pub(super) const BAUTEIL: (&str, u32) = ("Druckverlust am Auslass", 1);
pub(super) const DROSSEL: (&str, u32) = ("Drosselorgan am Auslass", 1);
pub(super) const ABGLEICH: (&str, u32) = ("Drosselung für den Abgleich", 1);
const TOLERANZ: &str = "strang/abweichung";
const REGEL: (&str, &str) = (
    "KIONOV.plan Abgleich auf den ungünstigsten Weg aus belegten Eingaben, Vorbemessung",
    "LUE-07 v1",
);

/// Druckverlust des Auslasses bei der genannten Luftmenge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Auslassverlust {
    pub name: String,
    /// Pa
    pub druck: f64,
    /// m³/h
    pub menge: f64,
    pub beleg: Beleg,
}
/// Drosselorgan am Auslass. Alle Drücke in Pa bei der genannten Luftmenge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Drossel {
    pub name: String,
    pub offen: f64,
    /// Größter einstellbarer Druckverlust.
    pub voll: f64,
    /// Gewählte Einstellung. Ohne Angabe gilt die rechnerisch beste.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gewaehlt: Option<f64>,
    /// m³/h
    pub menge: f64,
    pub beleg: Beleg,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Auslassteil {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bauteil: Option<Auslassverlust>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drossel: Option<Drossel>,
}
impl Auslassteil {
    pub(super) fn leer(&self) -> bool {
        self.bauteil.is_none() && self.drossel.is_none()
    }
    pub(super) fn pruefe(&self, eingabe: u32) -> R<()> {
        if self.leer() {
            return Err("Eintrag ohne Angaben.".into());
        }
        let druck = |v: f64| (0.0..=1.0e5).contains(&v);
        let menge = |v: f64| {
            if v > 0. && v <= GRENZE {
                Ok(())
            } else {
                Err("Luftmenge zum Druckverlust über 0 m³/h eingeben.".to_string())
            }
        };
        if let Some(b) = &self.bauteil {
            text_ok(&b.name, 64, "Bezeichnung")?;
            if !druck(b.druck) {
                return Err("Druckverlust ab 0 Pa eingeben.".into());
            }
            menge(b.menge)?;
            b.beleg.pruefe(eingabe)?;
        }
        if let Some(d) = &self.drossel {
            text_ok(&d.name, 64, "Drosselorgan")?;
            if !druck(d.offen) || !druck(d.voll) || d.voll < d.offen {
                return Err(
                    "Druckverlust offen ab 0 Pa und geschlossen mindestens so groß eingeben."
                        .into(),
                );
            }
            if d.gewaehlt.is_some_and(|v| !(d.offen..=d.voll).contains(&v)) {
                return Err(format!(
                    "Die Einstellung muss zwischen {} und {} Pa liegen.",
                    glatt(d.offen),
                    glatt(d.voll)
                ));
            }
            menge(d.menge)?;
            d.beleg.pruefe(eingabe)?;
        }
        Ok(())
    }
}

/// Bauteil und Drosselorgan eines Auslasses eintragen. `weg` erhält die
/// Bezüge auf ihre Druckverluste.
pub(super) fn teile_eintragen(
    r: &mut Rechenmodell,
    k: &Kanaele,
    id: u32,
    schritt: &str,
    weg: &mut Vec<String>,
) {
    let Some(t) = k.auslassteile.get(&id) else {
        return;
    };
    let p = pname(id);
    let luft = format!("{schritt}.{p}");
    let obj = format!("Leitungsnetz Punkt {id}");
    let mut setze = |liste: &mut Vec<String>, name: &str, wert, einheit: &str, b: &Beleg| {
        let key = format!("auslassteil/{p}/{name}");
        r.eingabe(&key, eingabe(Art::Kennwert, wert, einheit, &obj, b));
        liste.push(key);
    };
    let (mut bauteil, mut drossel) = (vec![luft.clone()], vec![luft]);
    if let Some(b) = &t.bauteil {
        setze(&mut bauteil, "bauteil/druck", b.druck, "Pa", &b.beleg);
        setze(&mut bauteil, "bauteil/menge", b.menge, LUFT, &b.beleg);
    }
    if let Some(d) = &t.drossel {
        setze(&mut drossel, "drossel/offen", d.offen, "Pa", &d.beleg);
        setze(&mut drossel, "drossel/voll", d.voll, "Pa", &d.beleg);
        setze(&mut drossel, "drossel/menge", d.menge, LUFT, &d.beleg);
        if let Some(v) = d.gewaehlt {
            setze(&mut drossel, "drossel/gewaehlt", v, "Pa", &d.beleg);
        }
    }
    if t.bauteil.is_some() {
        // Derselbe Verlust darf nicht zweimal zählen.
        if k.einzelwiderstand_an(id) {
            let key = format!("auslassteil/{p}/doppelt");
            let stand = "Einzelwiderstand am Auslass erfasst";
            r.eingabe(&key, Eingabe::neu(Art::Geometrie, 1., "1", &obj, stand));
            bauteil.push(key);
        }
        let s = format!("bauteil_{p}");
        r.schritt(&s, BAUTEIL, REGEL, bauteil, &[("druck", "Pa")]);
        weg.push(format!("{s}.druck"));
    }
    if let Some(d) = &t.drossel {
        let s = format!("drossel_{p}");
        let mut ergebnisse = vec![("offen", "Pa"), ("voll", "Pa")];
        if d.gewaehlt.is_some() {
            ergebnisse.push(("gewaehlt", "Pa"));
        }
        r.schritt(&s, DROSSEL, REGEL, drossel, &ergebnisse);
        weg.push(format!("{s}.offen"));
    }
}

/// Ein Schritt je Auslass. Wege und ungünstigster Weg stehen schon im Modell.
pub(super) fn eintragen(
    r: &mut Rechenmodell,
    netz: &Kanalnetz,
    k: &Kanaele,
    auslass: &BTreeMap<u32, String>,
) {
    let toleranz = k
        .anlagen
        .get(&netz.kennung)
        .and_then(|a| a.toleranz.as_ref());
    if let Some(t) = toleranz {
        r.eingabe(
            TOLERANZ,
            eingabe(Art::Randbedingung, t.wert, "Pa", &netz.name, &t.beleg),
        );
    }
    for (id, schritt) in auslass {
        if !netz.punkte.contains_key(id) {
            continue;
        }
        let p = pname(*id);
        let mut eingaben = vec![
            format!("{schritt}.{p}"),
            "unguenstig.druck".into(),
            format!("weg_{p}.gesamt"),
        ];
        let mut ergebnisse = vec![
            ("ueberschuss", "Pa"),
            ("noetig", "Pa"),
            ("eingestellt", "Pa"),
            ("rest", "Pa"),
            ("abgleichbar", "1"),
        ];
        if let Some(d) = k.auslassteile.get(id).and_then(|t| t.drossel.as_ref()) {
            eingaben.push(format!("drossel_{p}.offen"));
            eingaben.push(format!("drossel_{p}.voll"));
            if d.gewaehlt.is_some() {
                eingaben.push(format!("drossel_{p}.gewaehlt"));
            }
        }
        if toleranz.is_some() {
            eingaben.push(TOLERANZ.into());
            ergebnisse.push(("eingehalten", "1"));
        }
        r.schritt(
            &format!("abgleich_{p}"),
            ABGLEICH,
            REGEL,
            eingaben,
            &ergebnisse,
        );
    }
}

/// Luftmenge des Auslasses aus dem Schritt `auslass_<raum>`.
fn luftmenge(w: &Werte) -> R<f64> {
    let key = w
        .schluessel()
        .find(|k| k.starts_with("auslass_"))
        .ok_or("Luftmenge des Auslasses fehlt.")?;
    w.get(key, LUFT)
}
/// Eingabepfad über seine Endung, etwa `auslassteil/p3/drossel`.
fn pfad(w: &Werte, ende: &str) -> R<String> {
    w.schluessel()
        .find_map(|k| k.strip_suffix(ende))
        .map(String::from)
        .ok_or_else(|| format!("Eingabe {ende} fehlt."))
}
/// Faktor vom belegten auf den vorhandenen Luftstrom, mit Hinweis.
fn faktor(out: &mut Ausgabe, was: &str, bei: f64, q: f64) -> f64 {
    if (bei - q).abs() > GENAU {
        out.warnung(format!(
            "{was} ist für {} m³/h belegt und mit dem Quadrat der Luftmenge auf {} m³/h umgerechnet.",
            zahl(bei),
            zahl(q)
        ));
    }
    (q / bei).powi(2)
}

pub(super) fn bauteil(w: &Werte) -> R<Ausgabe> {
    if w.schluessel().any(|k| k.ends_with("/doppelt")) {
        return Err("Der Druckverlust am Auslass ist doppelt erfasst, als Bauteil und als Einzelwiderstand der Strecke. Eine Angabe entfernen.".into());
    }
    let n = pfad(w, "/druck")?;
    let mut offen = Vec::new();
    let key = format!("{n}/druck");
    let dp = angabe(w, &key, "Pa", "Druckverlust am Auslass", &mut offen)?;
    vollstaendig(&offen)?;
    let q = luftmenge(w)?;
    let bei = w.get(&format!("{n}/menge"), LUFT)?;
    let mut out = Ausgabe::default();
    let f = faktor(&mut out, "Der Druckverlust am Auslass", bei, q);
    out.wert("druck", dp * f);
    Ok(out)
}

pub(super) fn drossel(w: &Werte) -> R<Ausgabe> {
    let n = pfad(w, "/offen")?;
    let mut offen = Vec::new();
    let auf = angabe(w, &format!("{n}/offen"), "Pa", "Drosselorgan", &mut offen)?;
    vollstaendig(&offen)?;
    let q = luftmenge(w)?;
    let bei = w.get(&format!("{n}/menge"), LUFT)?;
    let mut out = Ausgabe::default();
    let f = faktor(&mut out, "Das Drosselorgan", bei, q);
    out.wert("offen", auf * f)
        .wert("voll", w.get(&format!("{n}/voll"), "Pa")? * f);
    if let Some(v) = w.optional(&format!("{n}/gewaehlt"), "Pa")? {
        out.wert("gewaehlt", v * f);
    }
    Ok(out)
}

pub(super) fn abgleich(w: &Werte) -> R<Ausgabe> {
    if luftmenge(w)? <= 0. {
        return Err("Der Auslass führt keine Luft und gehört nicht zum Abgleich.".into());
    }
    let mut offen = Vec::new();
    let grenze = if w.optional(TOLERANZ, "Pa")?.is_some() {
        let was = "Abweichung beim Abgleich";
        Some(angabe(w, TOLERANZ, "Pa", was, &mut offen)?)
    } else {
        None
    };
    vollstaendig(&offen)?;
    let wahlweise = |ende: &str| {
        let key = w.schluessel().find(|k| k.ends_with(ende));
        key.map(|k| w.get(k, "Pa")).transpose()
    };
    let groesster = vorstufe(w, "unguenstig.druck", "Pa")?;
    let weg = vorstufe(w, ".gesamt", "Pa")?;
    let auf = wahlweise(".offen")?;
    let voll = wahlweise(".voll")?.unwrap_or(0.);
    let gewaehlt = wahlweise(".gewaehlt")?;

    // Der Weg enthält das offene Drosselorgan schon.
    let ueberschuss = (groesster - weg).max(0.);
    let noetig = ueberschuss + auf.unwrap_or(0.);
    let beste = noetig.min(voll);
    let abgleichbar = noetig - beste <= grenze.unwrap_or(GENAU_PA);
    let eingestellt = gewaehlt.unwrap_or(beste);
    // Über null fehlt Drosselung, unter null ist es zu viel.
    let rest = noetig - eingestellt;
    let zulaessig = rest.abs() <= grenze.unwrap_or(GENAU_PA);

    let mut out = Ausgabe::default();
    if !abgleichbar && auf.is_none() {
        out.warnung(format!(
            "Nicht abgleichbar. Abzubauen sind {} Pa, ein Drosselorgan fehlt.",
            fest(noetig, 2)
        ));
    } else if !abgleichbar {
        out.warnung(format!(
            "Nicht abgleichbar. Nötig sind {} Pa, das Drosselorgan baut höchstens {} Pa ab.",
            fest(noetig, 2),
            fest(voll, 2)
        ));
    } else if !zulaessig && rest > 0. {
        out.warnung(format!(
            "Zu wenig gedrosselt, es fehlen {} Pa. Der Auslass erhält mehr Luft als vorgesehen.",
            fest(rest, 2)
        ));
    } else if !zulaessig {
        out.warnung(format!(
            "Um {} Pa zu stark gedrosselt. Der Auslass erhält weniger Luft als vorgesehen.",
            fest(-rest, 2)
        ));
    }
    let ja = |v: bool| if v { 1. } else { 0. };
    out.wert("ueberschuss", ueberschuss)
        .wert("noetig", noetig)
        .wert("eingestellt", eingestellt)
        .wert("rest", rest)
        .wert("abgleichbar", ja(abgleichbar));
    if grenze.is_some() {
        out.wert("eingehalten", ja(zulaessig));
    }
    Ok(out)
}
