//! Rechenverfahren zum Schall. Jeder Schritt führt alle Oktavbänder, für die
//! seine Eingaben vollständig sind.
//!
//! | Schritt | Inhalt |
//! |---|---|
//! | `schallgeraet` | Schallleistung am Gerät, gültig für die Luftmenge des Strangs |
//! | `schallteilung_<i>_<j>` | Aufteilung am Knoten, 10 · lg(Σ A / A_j) |
//! | `schalldaempfung_<s>` | Dämpfung der Teilstrecke, Σ D + D' · l |
//! | `schall_<s>` | Schallleistung am Ende der Teilstrecke mit Strömungsgeräusch |
//! | `schallauslass_<p>` | Schallleistung in den Raum |
//! | `schallpegel_<p>` | L_p = L_W + 10 · lg(Q / (4πr²) + 4 / A) |
//! | `schallweg_<n>_<p>_<p>` | Pegeldifferenz von Raum zu Raum über zwei Auslässe |
//! | `schallraum_<r>`, `schallbewertung_<r>` | Summe aller Auslässe, A-bewerteter Pegel |
//! | `schallpaar_<n>` | Pegeldifferenz über alle Wege |
//!
//! Pegel addieren sich energetisch. Schall aus einem Raum tritt mit
//! L_W = L_p + 10 · lg S − 6 in die Öffnung ein (diffuses Feld).
use super::*;
use crate::lueftung::kanaele::rechnen::{angabe, vollstaendig, vorstufe, LUFT};
use crate::rechnung::{Art, Ausgabe, Verfahren, Werte};
use std::f64::consts::PI;

pub(super) const GERAET: (&str, u32) = ("Schallleistung am Gerät", 1);
pub(super) const TEILUNG: (&str, u32) = ("Aufteilung der Schallleistung am Knoten", 1);
pub(super) const DAEMPFUNG: (&str, u32) = ("Schalldämpfung der Teilstrecke", 1);
pub(super) const STRECKE: (&str, u32) = ("Schallleistung am Ende der Teilstrecke", 1);
pub(super) const AUSLASS: (&str, u32) = ("Schallleistung des Auslasses", 1);
pub(super) const PEGEL: (&str, u32) = ("Schallpegel am Hörort", 1);
pub(super) const WEG: (&str, u32) = ("Schallweg zwischen zwei Räumen", 1);
pub(super) const RAUM: (&str, u32) = ("Schallpegel aller Auslässe im Raum", 1);
pub(super) const BEWERTUNG: (&str, u32) = ("A-bewerteter Schallpegel", 1);
pub(super) const PAAR: (&str, u32) = ("Pegeldifferenz zwischen zwei Räumen", 1);

const fn verfahren(n: (&'static str, u32), rechne: crate::rechnung::Rechnung) -> Verfahren {
    Verfahren {
        name: n.0,
        version: n.1,
        rechne,
    }
}
pub(in crate::lueftung::kanaele) const VERFAHREN: [Verfahren; 10] = [
    verfahren(GERAET, geraet),
    verfahren(TEILUNG, teilung),
    verfahren(DAEMPFUNG, daempfung),
    verfahren(STRECKE, strecke),
    verfahren(AUSLASS, auslass),
    verfahren(PEGEL, pegel),
    verfahren(WEG, weg),
    verfahren(RAUM, raum),
    verfahren(BEWERTUNG, bewertung),
    verfahren(PAAR, paar),
];

/// Schalleintrag aus einem diffusen Feld in eine Öffnung in dB, mit S in m².
const EINTRAG: f64 = 6.;

fn lg10(x: f64) -> f64 {
    10. * x.log10()
}
fn energie(l: f64) -> f64 {
    10_f64.powf(l / 10.)
}
fn plus(a: f64, b: f64) -> f64 {
    lg10(energie(a) + energie(b))
}
/// A-Bewertung in dB nach der Formel aus IEC 61672-1 bei der genauen Bandmitte
/// 1000 · 10^(0,3 · k) Hz.
fn a_bewertung(i: usize) -> f64 {
    let f2 = (1000. * 10_f64.powf(0.3 * (i as f64 - 4.))).powi(2);
    let q = |f: f64| f2 + f * f;
    let r = 12_194_f64.powi(2) * f2 * f2 / (q(20.6) * (q(107.7) * q(737.9)).sqrt() * q(12_194.));
    20. * r.log10() + 2.
}

/// Werte unter `<kopf>b63` bis `<kopf>b8000`. Ein Wert ohne Quelle sperrt den
/// Schritt.
fn spektrum(
    w: &Werte,
    kopf: &str,
    einheit: &str,
    was: &str,
    offen: &mut Vec<String>,
) -> R<Oktaven> {
    let mut out = [None; 8];
    let mut ohne = false;
    for (i, o) in out.iter_mut().enumerate() {
        let key = format!("{kopf}{}", band(i));
        *o = w.optional(&key, einheit)?;
        ohne |= w.0.get(&key).is_some_and(|e| e.art == Art::Annahme);
    }
    if ohne {
        offen.push(format!("Quelle zu {was}"));
    }
    Ok(out)
}
/// Alle verschiedenen Köpfe von Schlüsseln mit Bandname, die so beginnen.
fn koepfe(w: &Werte, anfang: &str) -> Vec<String> {
    let mut out: Vec<String> = (w.schluessel())
        .filter(|k| k.starts_with(anfang))
        .filter_map(|k| {
            let i = k.rfind(['/', '.'])?;
            k[i + 1..].starts_with('b').then(|| k[..=i].to_string())
        })
        .collect();
    out.sort();
    out.dedup();
    out
}
fn ausgeben(out: &mut Ausgabe, o: &Oktaven) {
    for (i, v) in o.iter().enumerate() {
        if let Some(v) = v {
            out.wert(&band(i), *v);
        }
    }
}
fn zwischen(out: &mut Ausgabe, name: &str, o: &Oktaven) {
    for (i, v) in o.iter().enumerate() {
        if let Some(v) = v {
            out.zwischenwert(&format!("{name}_{}", band(i)), *v, "dB");
        }
    }
}
fn gleiche_menge(was: &str, bei: f64, q: f64) -> R<()> {
    if (bei - q).abs() <= GENAU {
        Ok(())
    } else {
        Err(format!(
            "{was} gilt für {} m³/h, vorhanden sind {} m³/h. Den Wert für diese Luftmenge eintragen.",
            zahl(bei),
            zahl(q)
        ))
    }
}

fn geraet(w: &Werte) -> R<Ausgabe> {
    let mut offen = Vec::new();
    let l = spektrum(
        w,
        "schall/geraet/",
        "dB",
        "Schallleistung des Geräts",
        &mut offen,
    )?;
    vollstaendig(&offen)?;
    let mut q = 0.;
    for k in w.schluessel().filter(|k| k.starts_with("luft_")) {
        q += w.get(k, LUFT)?;
    }
    gleiche_menge(
        "Die Schallleistung des Geräts",
        w.get("schall/geraet/menge", LUFT)?,
        q,
    )?;
    let mut out = Ausgabe::default();
    ausgeben(&mut out, &l);
    Ok(out)
}

/// Alle Strecken am Knoten außer der, aus der der Schall kommt.
fn teilung(w: &Werte) -> R<Ausgabe> {
    let ziel = (w.schluessel())
        .find_map(|k| k.strip_prefix("schall/ziel/"))
        .ok_or("Ziel der Aufteilung fehlt.")?;
    let ziel = w.get(&format!("querschnitt_{ziel}.frei"), "m²")?;
    let mut summe = 0.;
    for k in w.schluessel().filter(|k| k.starts_with("querschnitt_")) {
        summe += w.get(k, "m²")?;
    }
    let mut out = Ausgabe::default();
    out.wert("teilung", lg10(summe / ziel))
        .zwischenwert("querschnitte", summe, "m²");
    Ok(out)
}

struct Teil {
    nr: u32,
    daempfung: Oktaven,
    geraeusch: Option<Oktaven>,
}
/// Kanaldämpfung in dB und Teile in ihrer Reihenfolge vom Gerät aus.
fn streckenteile(w: &Werte) -> R<(Oktaven, Vec<Teil>)> {
    let s = (w.schluessel())
        .find_map(|k| k.strip_prefix("schall/")?.strip_suffix("/passt"))
        .ok_or("Teilstrecke fehlt.")?;
    if w.get(&format!("schall/{s}/passt"), "1")? != 1. {
        return Err(
            "Die Strecke wurde im Leitungsnetz ersetzt. Schallangaben prüfen und neu erfassen."
                .into(),
        );
    }
    let mut offen = Vec::new();
    let laenge = w.get(&format!("strecke/{s}/laenge"), "m")?;
    let kopf = format!("schall/{s}/kanal/");
    let kanal = spektrum(w, &kopf, "dB/m", "Dämpfung des Kanals", &mut offen)?;
    let anfang = format!("schall/{s}/t");
    let mut nummern: Vec<u32> = (w.schluessel())
        .filter_map(|k| k.strip_prefix(&anfang)?.split('/').next()?.parse().ok())
        .collect();
    nummern.sort_unstable();
    nummern.dedup();
    let mut teile = Vec::new();
    for nr in nummern {
        let pfad = format!("{anfang}{nr}");
        let was = format!("Schallteil {nr}");
        let kopf = format!("{pfad}/daempfung/");
        let daempfung = spektrum(w, &kopf, "dB", &was, &mut offen)?;
        let geraeusch = match w.optional(&format!("{pfad}/menge"), LUFT)? {
            Some(bei) => {
                gleiche_menge(
                    &format!("Das Strömungsgeräusch von Schallteil {nr}"),
                    bei,
                    vorstufe(w, ".menge", LUFT)?,
                )?;
                let kopf = format!("{pfad}/geraeusch/");
                Some(spektrum(w, &kopf, "dB", &was, &mut Vec::new())?)
            }
            None => None,
        };
        teile.push(Teil {
            nr,
            daempfung,
            geraeusch,
        });
    }
    vollstaendig(&offen)?;
    Ok((kanal.map(|d| d.map(|d| d * laenge)), teile))
}

fn daempfung(w: &Werte) -> R<Ausgabe> {
    let (kanal, teile) = streckenteile(w)?;
    let summe: Oktaven = std::array::from_fn(|i| {
        let mut d = kanal[i]?;
        for t in &teile {
            d += t.daempfung[i]?;
        }
        Some(d)
    });
    let mut out = Ausgabe::default();
    ausgeben(&mut out, &summe);
    zwischen(&mut out, "kanal", &kanal);
    Ok(out)
}

/// Jedes Teil dämpft den ankommenden Schall und fügt danach sein eigenes
/// Strömungsgeräusch hinzu.
fn strecke(w: &Werte) -> R<Ausgabe> {
    let (kanal, teile) = streckenteile(w)?;
    let mut koepfe = koepfe(w, "schall_");
    koepfe.extend(self::koepfe(w, "schallgeraet."));
    let vor = koepfe.first().ok_or("Schallleistung davor fehlt.")?;
    let vor = spektrum(w, vor, "dB", "Schallleistung davor", &mut Vec::new())?;
    let teilung = match w.schluessel().find(|k| k.ends_with(".teilung")) {
        Some(k) => w.get(k, "dB")?,
        None => 0.,
    };
    let mut out = Ausgabe::default();
    let mut l: Oktaven = std::array::from_fn(|i| Some(vor[i]? - teilung - kanal[i]?));
    zwischen(&mut out, "nach_kanal", &l);
    for t in &teile {
        l = std::array::from_fn(|i| {
            let x = l[i]? - t.daempfung[i]?;
            match &t.geraeusch {
                Some(g) => Some(plus(x, g[i]?)),
                None => Some(x),
            }
        });
        zwischen(&mut out, &format!("nach_t{}", t.nr), &l);
    }
    ausgeben(&mut out, &l);
    Ok(out)
}

fn auslass(w: &Werte) -> R<Ausgabe> {
    let mut offen = Vec::new();
    let pfad = (w.schluessel())
        .find_map(|k| k.strip_prefix("schall/")?.strip_suffix("/menge"))
        .ok_or("Strömungsgeräusch des Auslasses fehlt.")?;
    let kopf = |art: &str| format!("schall/{pfad}/{art}/");
    let was = "Schallangaben des Auslasses";
    let d = spektrum(w, &kopf("daempfung"), "dB", was, &mut offen)?;
    let g = spektrum(w, &kopf("geraeusch"), "dB", was, &mut Vec::new())?;
    vollstaendig(&offen)?;
    let q = (w.schluessel())
        .find(|k| k.starts_with("auslass_"))
        .ok_or("Luftmenge des Auslasses fehlt.")?;
    gleiche_menge(
        "Das Strömungsgeräusch des Auslasses",
        w.get(&format!("schall/{pfad}/menge"), LUFT)?,
        w.get(q, LUFT)?,
    )?;
    let vor = koepfe(w, "schall_");
    let vor = vor.first().ok_or("Schallleistung im Kanal fehlt.")?;
    let vor = spektrum(w, vor, "dB", "Schallleistung im Kanal", &mut offen)?;
    let nach: Oktaven = std::array::from_fn(|i| Some(vor[i]? - d[i]?));
    let l: Oktaven = std::array::from_fn(|i| Some(plus(nach[i]?, g[i]?)));
    let mut out = Ausgabe::default();
    zwischen(&mut out, "aus_dem_kanal", &nach);
    ausgeben(&mut out, &l);
    Ok(out)
}

fn absorption(w: &Werte, offen: &mut Vec<String>) -> R<Oktaven> {
    let kopf = (w.schluessel())
        .find_map(|k| Some(&k[..k.find("/absorption/")? + "/absorption/".len()]))
        .ok_or("Absorptionsfläche fehlt.")?;
    spektrum(w, kopf, "m²", "Absorptionsfläche", offen)
}

fn pegel(w: &Werte) -> R<Ausgabe> {
    let mut offen = Vec::new();
    let a = absorption(w, &mut offen)?;
    let pfad = (w.schluessel())
        .find_map(|k| k.strip_suffix("/abstand"))
        .ok_or("Abstand zum Hörort fehlt.")?;
    let r = angabe(w, &format!("{pfad}/abstand"), "m", "Abstand", &mut offen)?;
    let q = w.get(&format!("{pfad}/richtfaktor"), "1")?;
    vollstaendig(&offen)?;
    let lw = koepfe(w, "schallauslass_");
    let lw = lw.first().ok_or("Schallleistung des Auslasses fehlt.")?;
    let lw = spektrum(w, lw, "dB", "Schallleistung", &mut offen)?;
    let direkt = q / (4. * PI * r * r);
    let raum: Oktaven = a.map(|a| a.map(|a| lg10(direkt + 4. / a)));
    let l: Oktaven = std::array::from_fn(|i| Some(lw[i]? + raum[i]?));
    let mut out = Ausgabe::default();
    ausgeben(&mut out, &l);
    zwischen(&mut out, "raum", &raum);
    Ok(out)
}

/// Eintritt, Dämpfung aller Strecken und beider Auslässe, Aufteilung an jedem
/// Knoten und Austritt in den anderen Raum. Unabhängig vom Pegel im Raum.
fn weg(w: &Werte) -> R<Ausgabe> {
    let mut offen = Vec::new();
    let a = absorption(w, &mut offen)?;
    let key = (w.schluessel())
        .find(|k| k.ends_with("/oeffnung"))
        .ok_or("Öffnungsfläche fehlt.")?;
    let s = angabe(w, key, "m²", "Öffnungsfläche", &mut offen)?;
    let mut summe = [Some(EINTRAG - lg10(s)); 8];
    let mut dazu = |d: Oktaven| {
        for (s, d) in summe.iter_mut().zip(d) {
            *s = s.zip(d).map(|(s, d)| s + d);
        }
    };
    for k in koepfe(w, "schall/p") {
        let was = "Dämpfung des Auslasses";
        dazu(spektrum(w, &k, "dB", was, &mut offen)?);
    }
    vollstaendig(&offen)?;
    for k in koepfe(w, "schalldaempfung_") {
        dazu(spektrum(w, &k, "dB", "Dämpfung", &mut offen)?);
    }
    let mut teilung = 0.;
    for k in w.schluessel().filter(|k| k.ends_with(".teilung")) {
        teilung += w.get(k, "dB")?;
    }
    dazu([Some(teilung); 8]);
    dazu(a.map(|a| a.map(|a| -lg10(4. / a))));
    let mut out = Ausgabe::default();
    ausgeben(&mut out, &summe);
    out.zwischenwert("eintritt", lg10(s) - EINTRAG, "dB")
        .zwischenwert("teilung", teilung, "dB");
    Ok(out)
}

/// Energetische Summe über alle Köpfe. Mit `vorzeichen` −1 für Differenzen.
fn energiesumme(w: &Werte, vorzeichen: f64) -> R<Oktaven> {
    let mut summe = [Some(0.); 8];
    let koepfe = koepfe(w, "schall/quelle/");
    if koepfe.is_empty() {
        return Err("Kein Schallweg vorhanden.".into());
    }
    for k in koepfe {
        let l = spektrum(w, &k, "dB", "Pegel", &mut Vec::new())?;
        for (s, l) in summe.iter_mut().zip(l) {
            *s = s.zip(l).map(|(s, l)| s + energie(vorzeichen * l));
        }
    }
    Ok(summe.map(|s| s.map(|s| vorzeichen * lg10(s))))
}
fn raum(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    ausgeben(&mut out, &energiesumme(w, 1.)?);
    Ok(out)
}
fn bewertung(w: &Werte) -> R<Ausgabe> {
    let mut offen = Vec::new();
    let grenze = match w.schluessel().find(|k| k.ends_with("/grenze")) {
        Some(k) => Some(angabe(w, k, "dB(A)", "Grenzwert", &mut offen)?),
        None => None,
    };
    vollstaendig(&offen)?;
    let vor = koepfe(w, "schallraum_");
    let vor = vor.first().ok_or("Schallpegel im Raum fehlt.")?;
    let l = spektrum(w, vor, "dB", "Schallpegel", &mut offen)?;
    let mut out = Ausgabe::default();
    let mut summe = 0.;
    for (i, l) in l.iter().enumerate() {
        let l = l.ok_or("Der A-bewertete Pegel braucht alle acht Oktavbänder.")?;
        let a = a_bewertung(i);
        summe += energie(l + a);
        out.zwischenwert(&format!("a_{}", band(i)), a, "dB");
    }
    let la = lg10(summe);
    out.wert("pegel", la);
    if let Some(g) = grenze {
        out.wert("reserve", g - la);
    }
    Ok(out)
}
fn paar(w: &Werte) -> R<Ausgabe> {
    let mut offen = Vec::new();
    let d = energiesumme(w, -1.)?;
    let was = "Geforderte Pegeldifferenz";
    let soll = match koepfe(w, "schall/mindest/").first() {
        Some(k) => spektrum(w, k, "dB", was, &mut offen)?,
        None => [None; 8],
    };
    vollstaendig(&offen)?;
    let mut out = Ausgabe::default();
    ausgeben(&mut out, &d);
    if soll.iter().any(Option::is_some) {
        let mut reserve = f64::INFINITY;
        for (i, soll) in soll.iter().enumerate() {
            let Some(soll) = soll else { continue };
            let d = d[i].ok_or_else(|| format!("Pegeldifferenz bei {} Hz fehlt.", BAENDER[i]))?;
            reserve = reserve.min(d - soll);
        }
        out.wert("reserve", reserve);
    }
    Ok(out)
}
