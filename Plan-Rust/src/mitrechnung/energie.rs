//! LIVE-03 · Wärmeverluste und Heizlast je Raum, sobald Räume bestehen.
//!
//! Die Zahlen liefert der gemeinsame Überschlag in `entwurf`. Hier entstehen
//! daraus Kennwerte, das schwächste Bauteil und der Rat. Heizwärmebedarf und
//! Überhitzung rechnet PLAN nicht. Beides steht deshalb unter „offen“.
use super::{Abbruch, Fach, Guete, Kennwert, Meldung, Modellstand, Rechner, Stand, Stufe};
use crate::analyse::raumhuelle::Art;
use entwurf::{zahl, Aussenteil, Entwurf, Speicher, Wirkung, MEHR, SPEICHER};
use std::collections::BTreeMap;

pub(crate) mod annahmen;
pub(crate) mod bruecken; // ENE-03
pub(crate) mod entwurf;
pub(crate) mod messung;
#[cfg(test)]
mod tests;

/// So viele Räume stehen in den Einzelheiten, der größte Bedarf zuerst.
const RAEUME: usize = 12;
const OHNE_KERN: [&str; 3] = [
    "Heizwärmebedarf im Jahr. PLAN bilanziert noch keine solaren und inneren Gewinne.",
    "Überhitzung im Sommer. Dafür gibt es in PLAN noch keine Berechnung.",
    "Wärmebrücken in der Heizlast je Raum. Sie zählen bisher nur im Wärmeverlust des Gebäudes.", // ENE-03
];

pub(crate) struct Energie;

impl Rechner for Energie {
    fn fach(&self) -> Fach {
        Fach::Energie
    }
    fn rechne(&self, m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
        rechne(&SPEICHER, m, abbruch)
    }
}
fn rechne(s: &Speicher, m: &Modellstand, abbruch: &Abbruch) -> Result<Option<Stand>, String> {
    Ok(s.hole(m, abbruch)?.map(|e| stand(&e)))
}

/// Einheit der Verluste. Ohne Außentemperatur gibt es keine Watt.
fn einheit(e: &Entwurf) -> &'static str {
    if e.aussen.is_some() { "W" } else { "W/K" }
}
/// Verlust als Kennwert, große Werte in kW.
fn kennwert(e: &Entwurf, name: &str, wert: f64) -> Kennwert {
    if e.aussen.is_some() {
        Kennwert { name: name.into(), wert: wert / 1000., einheit: "kW".into() }
    } else {
        Kennwert { name: format!("{name} je Grad"), wert, einheit: "W/K".into() }
    }
}
fn guete(e: &Entwurf, werte: &[Kennwert], annahmen: &[String]) -> Guete {
    if werte.is_empty() {
        Guete::Offen
    } else if annahmen.is_empty() && e.aussen.is_some() {
        Guete::Gerechnet
    } else {
        Guete::Ueberschlag
    }
}
/// Verlust im Text. Watt ganzzahlig, W/K mit einer Stelle.
fn verlust(e: &Entwurf, v: f64) -> String {
    let v = if e.aussen.is_some() { v.round() } else { (v * 10.).round() / 10. };
    format!("{} {}", zahl(v), einheit(e))
}

/// Räume nach ihrem Bedarf, der größte zuerst.
fn nach_bedarf(e: &Entwurf) -> Vec<&entwurf::Raum> {
    let mut v: Vec<_> = e.raeume.iter().collect();
    v.sort_by(|a, b| b.bedarf.total_cmp(&a.bedarf));
    v
}
/// Heizlast je Raum. Ohne Außentemperatur gibt es nur den Verlust je Grad.
fn raumwerte(e: &Entwurf) -> impl Iterator<Item = Kennwert> + '_ {
    let name = if e.aussen.is_some() { "Heizlast" } else { "Wärmeverlust" };
    nach_bedarf(e).into_iter().take(RAEUME).map(move |r| Kennwert {
        name: format!("{name} im Raum „{}“", r.name),
        wert: r.bedarf,
        einheit: einheit(e).into(),
    })
}

fn stand(e: &Entwurf) -> Stand {
    let mut werte = if e.raeume.is_empty() {
        vec![]
    } else {
        vec![
            kennwert(e, "Wärmeverlust", e.gesamt()),
            kennwert(e, "Durch die Hülle", e.huelle),
            kennwert(e, "Durch Lüftung", e.lueftung),
            kennwert(e, "Durch Wärmebrücken", e.bruecken.verlust), // ENE-03
        ]
    };
    werte.extend(raumwerte(e));
    let mut offen = e.offen_waerme.clone();
    if !werte.is_empty() {
        offen.extend(OHNE_KERN.map(String::from));
    }
    Stand {
        guete: guete(e, &werte, &e.annahmen_waerme),
        werte,
        annahmen: e.annahmen_waerme.clone(),
        offen,
        meldungen: meldungen(e),
        ..Default::default()
    }
}

/// Bauteil über alle Räume zusammengefasst. Dach und Boden zählen als Ganzes.
struct Bauteil<'a> {
    teil: &'a Aussenteil,
    /// Erster Raum, falls das Bauteil nur an einem liegt.
    raum: Option<&'a str>,
    flaeche: f64,
    verlust: f64,
}
fn bauteile(e: &Entwurf) -> Vec<Bauteil<'_>> {
    let mut v: BTreeMap<(Art, &str), Bauteil> = BTreeMap::new();
    // Flächen ohne Temperaturunterschied verlieren nichts und würden den
    // Mittelwert verfälschen, etwa die Wand zum beheizten Nachbarhaus.
    for t in e.teile.iter().filter(|t| t.faktor != 0.) {
        let key = if matches!(t.art, Art::Dach | Art::Boden) { "" } else { t.key.as_str() };
        let raum = Some(t.raum.as_str());
        let b = v.entry((t.art, key)).or_insert(Bauteil { teil: t, raum, flaeche: 0., verlust: 0. });
        if b.raum != raum {
            b.raum = None;
        }
        b.flaeche += t.flaeche;
        b.verlust += t.verlust();
    }
    v.into_values().collect()
}
pub(crate) fn himmelsrichtung(grad: f64) -> &'static str {
    const NAMEN: [&str; 8] = ["Nord", "Nordost", "Ost", "Südost", "Süd", "Südwest", "West", "Nordwest"];
    NAMEN[((grad.rem_euclid(360.) + 22.5) / 45.) as usize % 8]
}
/// Name mit Artikel, etwa „Das Nordfenster“. Der Raum steht dabei, wenn es
/// mehrere gleich benannte Bauteile gibt.
fn bezeichnung(e: &Entwurf, b: &Bauteil, alle: &[Bauteil]) -> String {
    let richtung = |t: &Aussenteil| e.azimut.get(&t.key).map(|w| himmelsrichtung(*w));
    let (artikel, wort) = match b.teil.art {
        Art::Fenster => ("Das", "Fenster"),
        Art::Aussenwand => ("Die", "Außenwand"),
        Art::Tuer => ("Die", "Tür"),
        Art::Dach => return "Das Dach".into(),
        Art::Glasdach => ("Das", "Glasdach"),
        Art::Lichtband => ("Das", "Lichtband"),
        Art::Giebel => ("Der", "Giebel"),
        Art::Boden => return "Der Boden".into(),
        Art::Innenwand => ("Die", "Wand zum unbeheizten Raum"),
        Art::DeckeOben | Art::DeckeUnten => ("Die", "Decke zum unbeheizten Raum"),
    };
    let r = richtung(b.teil);
    let name = match (r, b.teil.art) {
        (Some(r), Art::Aussenwand) => format!("{artikel} {r}wand"),
        (Some(r), _) => format!("{artikel} {r}{}", wort.to_lowercase()),
        (None, _) => format!("{artikel} {wort}"),
    };
    let gleiche = alle.iter().filter(|a| a.teil.art == b.teil.art && richtung(a.teil) == r).count();
    match b.raum.and_then(|k| e.namen.get(k)) {
        Some(raum) if gleiche > 1 => format!("{name} im Raum „{raum}“"),
        _ if gleiche > 1 => match b.teil.key.split_once('-') {
            Some((_, n)) if n.len() < 8 => format!("{name} (Nr. {n})"),
            _ => name,
        },
        _ => name,
    }
}
/// Geschoss und Objektnummer für den Klick zum Bauteil.
fn ort(t: &Aussenteil) -> Option<(usize, u32)> {
    let (art, n) = t.key.split_once('-')?;
    matches!(art, "W" | "I" | "F" | "T").then(|| n.parse().ok()).flatten().map(|n| (t.ix, n))
}

fn meldungen(e: &Entwurf) -> Vec<Meldung> {
    let info = |text: String, rat: Option<String>, ort| Meldung { stufe: Stufe::Info, text, rat, ort };
    let alle = bauteile(e);
    let mut m = vec![];
    let groesstes = alle.iter().filter(|b| b.verlust > 0.).max_by(|a, b| a.verlust.total_cmp(&b.verlust));
    // Je m² zeigt sich die schwächste Stelle unabhängig von der Größe.
    let je_m2 = |b: &Bauteil| b.verlust / b.flaeche;
    let schwaechstes = alle.iter().filter(|b| b.verlust > 0.).max_by(|a, b| je_m2(a).total_cmp(&je_m2(b)));
    if let (Some(g), Some(s)) = (groesstes, schwaechstes) {
        let anteil = if e.huelle > 0. { (g.verlust / e.huelle * 100.).round() } else { 0. };
        let text = format!(
            "{} verliert am meisten Wärme: {}, das sind {} % der Hülle.",
            bezeichnung(e, g, &alle),
            verlust(e, g.verlust),
            zahl(anteil)
        );
        m.push(info(text, None, ort(g.teil)));
        if !std::ptr::eq(g, s) {
            let text = format!(
                "{} ist die schwächste Stelle: {} je Quadratmeter, im Mittel sind es {}.",
                bezeichnung(e, s, &alle),
                verlust(e, je_m2(s)),
                verlust(e, e.huelle / alle.iter().map(|b| b.flaeche).sum::<f64>())
            );
            m.push(info(text, None, ort(s.teil)));
        }
    }
    for d in &e.daemmung {
        let (wer, wo) = match d.art {
            Art::Aussenwand => ("Die Außenwände verlieren zusammen", "an den Außenwänden"),
            Art::Dach => ("Das Dach verliert", "im Dach"),
            _ => ("Der Boden verliert", "unter dem Boden"),
        };
        let spart = d.vorher - d.nachher;
        let rat = format!(
            "{} cm mehr Dämmung {wo} senken den Wärmeverlust um {} auf {}.",
            zahl(MEHR / 10.),
            verlust(e, spart),
            verlust(e, e.gesamt() - spart)
        );
        m.push(info(format!("{wer} {}.", verlust(e, d.vorher)), Some(rat), None));
    }
    m.extend(bruecken::meldung(e)); // ENE-03
    let raeume = nach_bedarf(e);
    if let Some(r) = raeume.first().filter(|r| raeume.len() > 1 && r.bedarf > 0.) {
        m.push(info(format!("Der Raum „{}“ braucht am meisten Heizleistung.", r.name), None, None));
    }
    if raeume.len() > RAEUME {
        // Kein offener Punkt. Sonst sperrt eine andere Raumzahl den Vergleich.
        let text = format!(
            "{} weitere Räume stehen hier nicht. Alle Räume zeigt das Fenster „Heizlast“, sobald ihre Angaben eingetragen sind.",
            raeume.len() - RAEUME
        );
        m.push(info(text, None, None));
    }
    m.extend(e.wirkung.as_ref().and_then(|w| wirkungstext(e, w)).map(|t| info(t, None, None)));
    m
}
/// „Geänderte Flächen: +45 W. Geänderte Aufbauten: −80 W.“
fn wirkungstext(e: &Entwurf, w: &Wirkung) -> Option<String> {
    let teile: Vec<String> = [
        ("Geänderte Flächen", w.flaeche),
        ("Geänderte Aufbauten", w.aufbau),
        ("Geänderte Temperaturen", w.temperatur),
    ]
    .into_iter()
    .filter_map(|(name, v)| {
        let t = verlust(e, v);
        let sichtbar = t.chars().any(|c| ('1'..='9').contains(&c));
        sichtbar.then(|| format!("{name}: {}{t}", if v > 0. { "+" } else { "" }))
    })
    .collect();
    (!teile.is_empty())
        .then(|| format!("Seit der vorigen Rechnung hat sich der Verlust der Hülle geändert. {}.", teile.join(". ")))
}
