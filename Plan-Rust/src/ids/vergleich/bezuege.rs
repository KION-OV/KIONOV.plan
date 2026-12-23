//! Klassifikation, Material und Zugehörigkeit eines Bauteils.
use super::klasse;
use crate::ids::{
    anforderung::Anzahl,
    kurz,
    modell::{Modell, Objekt, Weg},
    pruefung::{Befund, Stand},
    wert::{Ist, Vorgabe},
};

/// Die geforderte Angabe ist da.
fn da(anzahl: Anzahl, text: String) -> Befund {
    if anzahl == Anzahl::Verboten {
        (Stand::Verletzt, format!("{text} Das ist nicht erlaubt."))
    } else {
        (Stand::Erfuellt, text)
    }
}
fn fehlt(anzahl: Anzahl, text: String) -> Befund {
    match anzahl {
        Anzahl::Pflicht => (Stand::Fehlt, text),
        Anzahl::Optional => (
            Stand::Erfuellt,
            "Nicht angegeben. Die Angabe ist optional.".into(),
        ),
        Anzahl::Verboten => nicht_da(),
    }
}
fn nicht_da() -> Befund {
    (Stand::Erfuellt, "Wie gefordert nicht vorhanden.".into())
}
/// Eine Angabe ist zugeordnet, aber ohne den nötigen Inhalt. Eine optionale
/// Vorgabe ist damit verletzt, so auch in den Prüffällen von buildingSMART.
fn ohne_inhalt(anzahl: Anzahl, text: String) -> Befund {
    if anzahl == Anzahl::Optional {
        (Stand::Verletzt, text)
    } else {
        (Stand::Fehlt, text)
    }
}
/// Ein Treffer genügt. `Err` heißt: Ohne Treffer bleibt mindestens ein Text
/// offen, etwa weil er für ein Muster zu lang ist.
fn einer<'a>(soll: &Vorgabe, texte: impl Iterator<Item = &'a String>) -> Result<bool, String> {
    let mut offen = None;
    for t in texte {
        match soll.passt(&Ist::Text(t)) {
            Ok(true) => return Ok(true),
            Ok(false) => {}
            Err(grund) => offen = Some(grund),
        }
    }
    offen.map_or(Ok(false), Err)
}
fn aufzaehlung<'a>(texte: impl Iterator<Item = &'a String>) -> String {
    let mut liste = texte
        .take(7)
        .map(|t| format!("„{}“", kurz(t)))
        .collect::<Vec<_>>();
    if liste.is_empty() {
        return "ohne Namen".into();
    }
    if liste.len() > 6 {
        liste[6] = "…".into();
    }
    liste.join(", ")
}

pub(super) fn material(
    modell: &Modell,
    o: &Objekt,
    soll: Option<&Vorgabe>,
    anzahl: Anzahl,
) -> Befund {
    let liste = modell.material(o);
    if liste.is_empty() {
        return fehlt(anzahl, "Dem Bauteil ist kein Material zugeordnet.".into());
    }
    let texte = || liste.iter().flat_map(|m| m.texte.iter());
    let lesbar = liste.iter().all(|m| m.lesbar);
    let ist = format!("Material {}", aufzaehlung(texte()));
    let gefunden = match soll {
        Some(soll) => einer(soll, texte()),
        // Ohne Sollwert zählt nur, dass ein Material zugeordnet ist.
        None => Ok(lesbar || texte().next().is_some()),
    };
    match (gefunden, soll) {
        (Err(grund), _) => (Stand::Ungeklaert, grund),
        (Ok(true), _) => da(anzahl, format!("{ist}.")),
        (Ok(false), _) if !lesbar => (
            Stand::Ungeklaert,
            "Das zugeordnete Material ist nicht vollständig lesbar.".into(),
        ),
        (Ok(false), Some(soll)) if anzahl != Anzahl::Verboten => (
            Stand::Verletzt,
            format!("{ist}, gefordert {}.", soll.anzeige()),
        ),
        (Ok(false), _) => nicht_da(),
    }
}

pub(super) fn einordnung(
    modell: &Modell,
    o: &Objekt,
    system: &Vorgabe,
    soll: Option<&Vorgabe>,
    anzahl: Anzahl,
) -> Befund {
    let liste = modell.einordnungen(o);
    if liste.is_empty() {
        let text = "Dem Bauteil ist keine Klassifikation zugeordnet.";
        return fehlt(anzahl, text.into());
    }
    let ohne_system = "Die zugeordnete Klassifikation nennt kein System.";
    let mut offen = None;
    let mut anderer_code = None;
    let mut namenlos = false;
    // System und Code müssen zur selben Zuordnung gehören.
    for e in liste {
        let code = soll.map_or(Ok(true), |s| einer(s, e.kennungen.iter()));
        let Some(name) = &e.system else {
            if !e.lesbar {
                let text = "Die zugeordnete Klassifikation ist nicht vollständig lesbar.";
                offen = Some(text.to_owned());
            } else {
                namenlos = true;
                // Sie könnte zum verbotenen System gehören.
                if anzahl == Anzahl::Verboten && code != Ok(false) {
                    offen = Some(ohne_system.to_owned());
                }
            }
            continue;
        };
        match (einer(system, std::iter::once(name)), code) {
            (Ok(false), _) => {}
            (Ok(true), Ok(true)) => {
                let codes = if e.kennungen.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", aufzaehlung(e.kennungen.iter()))
                };
                return da(anzahl, format!("Klassifikation {}{codes}.", kurz(name)));
            }
            (Ok(true), Ok(false)) => anderer_code = Some((name, &e.kennungen)),
            (Err(grund), _) | (_, Err(grund)) => offen = Some(grund),
        }
    }
    if let Some(grund) = offen {
        return (Stand::Ungeklaert, grund);
    }
    if anzahl == Anzahl::Verboten {
        return nicht_da();
    }
    if let (Some((name, kennungen)), Some(soll)) = (anderer_code, soll) {
        let name = kurz(name);
        if kennungen.is_empty() {
            let text = format!("Zur Klassifikation {name} fehlt der Code.");
            return ohne_inhalt(anzahl, text);
        }
        let ist = aufzaehlung(kennungen.iter());
        let text = format!(
            "Klassifikation {name} · {ist}, gefordert {}.",
            soll.anzeige()
        );
        return (Stand::Verletzt, text);
    }
    if namenlos {
        return ohne_inhalt(anzahl, ohne_system.into());
    }
    let text = format!("Die Klassifikation {} fehlt.", system.anzeige());
    fehlt(anzahl, text)
}

pub(super) fn teil_von(
    modell: &Modell,
    o: &Objekt,
    (name, typ): (&Vorgabe, Option<&Vorgabe>),
    weg: Option<Weg>,
    anzahl: Anzahl,
) -> Befund {
    let (ganze, vollstaendig) = modell.ganze(o, weg);
    let zeigen = |w: Weg, g: &Objekt| {
        let name = if g.name.is_empty() {
            String::new()
        } else {
            format!(" „{}“", kurz(&g.name))
        };
        format!("Teil von {}{name} ({})", g.klasse, w.text())
    };
    for (w, g) in &ganze {
        if klasse(modell, g, name, typ).0 == Stand::Erfuellt {
            return da(anzahl, format!("{}.", zeigen(*w, g)));
        }
    }
    if !vollstaendig {
        let text = "Die übergeordneten Objekte sind nicht vollständig lesbar.";
        return (Stand::Ungeklaert, text.into());
    }
    if anzahl == Anzahl::Verboten {
        return nicht_da();
    }
    let soll = match typ {
        Some(t) => format!("{} · Typ {}", name.anzeige(), t.anzeige()),
        None => name.anzeige(),
    };
    match ganze.first() {
        Some((w, g)) => (
            Stand::Verletzt,
            format!("{}, gefordert {soll}.", zeigen(*w, g)),
        ),
        None => (
            Stand::Fehlt,
            format!("Das Bauteil ist keinem Ganzen zugeordnet, gefordert {soll}."),
        ),
    }
}
