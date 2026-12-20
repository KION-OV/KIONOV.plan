//! Explizite lokale Sitzung. Nur vollständige, eindeutig zerlegbare Aufträge.
use super::*;

impl Talk {
    pub(in crate::begleitung) fn use_local(&mut self) {
        self.account = None;
        self.parallel = false;
        self.local = true;
        self.active = true;
        self.clear_dialog();
        self.note(
            if self.italian {
                "Comandi CAD eseguiti su questo dispositivo"
            } else {
                "CAD-Befehle laufen auf diesem Gerät"
            }
            .into(),
        );
    }
}

pub(super) fn examples(it: bool) -> &'static [&'static str] {
    if it {
        &[
            "Parete interna portante in laterizio da 25 cm",
            "Porta centrale da 90 cm",
            "Fino al solaio",
            "Inverti asse",
            "Intonaco 15 mm",
            "Verifica i raccordi della parete",
        ]
    } else {
        &[
            "Tragende Innenwand mit 25 cm Ziegel",
            "Tür mittig 90 cm",
            "Bis UK Decke",
            "Bezugslinie spiegeln",
            "Putz 15 mm",
            "Wandanschluss prüfen",
        ]
    }
}

pub(super) fn mm(text: &str) -> Option<u16> {
    let (number, factor) = [
        ("mm", 1),
        ("cm", 10),
        ("zentimetern", 10),
        ("zentimeter", 10),
        ("centimetri", 10),
    ]
    .iter()
    .find_map(|&(suffix, factor)| text.strip_suffix(suffix).map(|s| (s.trim(), factor)))?;
    let number = crate::buero::spoken_number(number);
    if !number.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    number
        .parse::<u16>()
        .ok()?
        .checked_mul(factor)
        .filter(|n| *n > 0)
}

fn set(slot: &mut Option<u16>, text: &str) -> Option<()> {
    if slot.is_some() {
        return None;
    }
    *slot = Some(mm(text)?);
    Some(())
}

fn clause(a: &mut Action, s: &str) -> Option<()> {
    let s = s.strip_prefix("bitte ").unwrap_or(s);
    match s {
        "innenwand"
        | "das soll eine innenwand sein"
        | "diese wand soll eine innenwand sein"
        | "diese wand soll eine innenwand werden"
        | "nein, diese wand soll eine innenwand sein"
        | "die ausgewählte wand soll eine innenwand sein"
        | "die markierte wand soll eine innenwand sein"
        | "la parete selezionata deve essere interna"
        | "questa parete deve essere interna"
        | "nein, das soll eine innenwand sein"
        | "parete interna"
        | "deve essere una parete interna"
            if !a.innenwand =>
        {
            a.innenwand = true
        }
        "bezugslinie spiegeln"
        | "bezugslinie soll gespiegelt sein"
        | "inverti asse"
        | "achse spiegeln"
            if !a.spiegeln =>
        {
            a.spiegeln = true
        }
        "materialien" | "füge gleich richtige materialien hinzu" | "aggiungi materiali"
            if !a.material =>
        {
            a.material = true
        }
        "tragend" | "portante" | "sie soll tragend sein" | "deve essere portante"
            if !a.tragend => a.tragend = true,
        "tragabsicht aufheben" | "rimuovi intento portante" if !a.tragabsicht_aufheben => {
            a.tragabsicht_aufheben = true
        }
        "bis uk decke" | "bis unterkante decke" | "fino al solaio" if !a.bis_uk_decke => {
            a.bis_uk_decke = true;
            a.anschluss = true;
        }
        "wandanschluss prüfen"
        | "prüfe den anschluss an die decke"
        | "verifica il raccordo della parete"
        | "verifica i raccordi della parete"
        | "arbeite die details aus" => a.anschluss = true,
        _ => {
            if let Some(size) = s
                .strip_prefix("putz ")
                .or_else(|| s.strip_prefix("intonaco "))
            {
                set(&mut a.putz_mm, size)?;
            } else if let Some(size) = s
                .strip_prefix("tür mittig ")
                .or_else(|| s.strip_prefix("porta centrale da "))
                .or_else(|| {
                    s.strip_prefix("setze mittig eine ")
                        .and_then(|v| v.strip_suffix(" tür ein").or_else(|| {
                            v.strip_suffix("-tür ein").filter(|size| mm(size).is_some())
                        }))
                })
            {
                set(&mut a.tuer_mm, size)?;
            } else if let Some(cm) = s
                .strip_prefix("setze mittig eine ")
                .and_then(|v| v.strip_suffix("er-tür ein"))
            {
                set(&mut a.tuer_mm, &format!("{cm} cm"))?;
            } else {
                let s = s.strip_prefix("mach daraus eine ")
                    .or_else(|| s.strip_prefix("mach aus dieser wand eine "))
                    .or_else(|| s.strip_prefix("mach aus der ausgewählten wand eine "))
                    .or_else(|| s.strip_prefix("trasforma la parete selezionata in una "))
                    .or_else(|| s.strip_prefix("trasforma questa parete in una "))
                    .unwrap_or(s);
                let (size, bearing) = if let Some(v) = s
                    .strip_prefix("tragende innenwand mit ")
                    .and_then(|v| v.strip_suffix(" ziegel"))
                    .or_else(|| s.strip_prefix("parete interna portante in laterizio da "))
                {
                    (v, true)
                } else {
                    (
                        s.strip_prefix("innenwand mit ")
                            .and_then(|v| v.strip_suffix(" ziegel"))
                            .or_else(|| s.strip_prefix("parete interna in laterizio da "))?,
                        false,
                    )
                };
                if a.innenwand || (bearing && a.tragend) {
                    return None;
                }
                set(&mut a.kern_mm, size)?;
                a.innenwand = true;
                a.ziegel = true;
                a.tragend |= bearing;
            }
        }
    }
    Some(())
}

pub(super) fn parse(text: &str, it: bool) -> R<Message> {
    let line = text.trim().trim_end_matches(['.', '!']).to_lowercase();
    let line = line
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" und ", ";")
        .replace(" e ", ";")
        .replace(". ", ";");
    let line = line
        .strip_suffix(";ich mache inzwischen im obergeschoss weiter")
        .unwrap_or(&line);
    let line = line
        .strip_prefix("und ")
        .or_else(|| line.strip_prefix("e "))
        .unwrap_or(line);
    let mut a = Action::default();
    for part in line.split(';') {
        if clause(&mut a, part.trim()).is_none() {
            return Err(if it {
                "Comando locale non riconosciuto. Correggi la riga."
            } else {
                "Lokaler Befehl unklar. Zeile korrigieren oder entfernen."
            }
            .into());
        }
    }
    if a.tragend && a.tragabsicht_aufheben {
        return Err("Widersprüchliche Tragabsicht.".into());
    }
    Ok(Message {
        action: a,
        antwort: if it {
            "Comando locale"
        } else {
            "Lokaler Wandbefehl"
        }
        .into(),
    })
}
