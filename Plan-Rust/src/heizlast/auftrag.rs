//! Gemeinsame Fachoperation für die Heizlast. Fenster und Agent übergeben
//! dieselben Aufträge, der Agent als JSON mit `"auftrag"`. Aufträge sammeln
//! sich als Vorschau und werden zusammen als ein Schritt übernommen.
use super::heizflaeche::{self, Flaechenangabe};
use super::*;
use crate::analyse::raumhuelle::{Aufbau as Waermeschutz, Nach, Raumhuelle, Zone};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(super) enum Auftrag {
    /// Wert für das ganze Projekt, etwa die Außentemperatur.
    Projektwert {
        groesse: Groesse,
        wert: f64,
        quelle: Quelle,
    },
    ProjektwertEntfernen {
        groesse: Groesse,
    },
    /// Raumtemperatur in °C für einen oder mehrere Räume.
    Raumtemperatur {
        raeume: Vec<String>,
        wert: f64,
        quelle: Quelle,
    },
    /// Unbeheizte Räume haben keine Heizlast und dienen nur als Gegenseite.
    Beheizung {
        raum: String,
        unbeheizt: bool,
    },
    /// Luftwechsel mit Außenluft in 1/h.
    Luftwechsel {
        raeume: Vec<String>,
        wert: f64,
        quelle: Quelle,
    },
    /// Zuluft, Abluft und Überströmung aus den Luftmengen (LUE-03) verwenden.
    Luftmengen {
        raum: String,
        /// °C. Nur nötig, wenn der Raum Zuluft erhält.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        zulufttemperatur: Option<f64>,
        /// Zusätzliche Außenluft in 1/h, etwa durch Undichtheiten.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        aussenluft: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    RaumLeeren {
        raum: String,
    },
    /// Eingaben eines fehlenden Raums auf einen Raum im Modell legen.
    RaumZuordnen {
        alt: String,
        neu: String,
    },
    /// U-Wert für Bauteile, zu denen das Modell keinen Aufbau kennt.
    UWert {
        bauteile: Vec<String>,
        wert: f64,
        quelle: Quelle,
    },
    /// Eigene Temperatur der Gegenseite in °C für Flächen ohne Nachbarraum.
    Gegenseite {
        bauteile: Vec<String>,
        wert: f64,
        quelle: Quelle,
    },
    BauteilLeeren {
        bauteil: String,
    },
    /// HEI-02: Vor- und Rücklauf in °C. Ohne Nummer entsteht ein neuer Kreis.
    Heizkreis {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nr: Option<u32>,
        name: String,
        vorlauf: f64,
        ruecklauf: f64,
        quelle: Quelle,
    },
    HeizkreisEntfernen {
        nr: u32,
    },
    /// Heizkörper oder Fußbodenheizung. Ohne Nummer entsteht eine neue
    /// Heizfläche, mit Nummer gelten danach genau diese Angaben.
    Heizflaeche {
        raum: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nr: Option<u32>,
        heizflaeche: Flaechenangabe,
    },
    HeizflaecheEntfernen {
        raum: String,
        nr: u32,
    },
}

fn belegt(g: Groesse, wert: f64, quelle: &Quelle, eingabe: u32) -> R<Kennwert> {
    g.pruefe(wert)?;
    quelle.pruefe()?;
    Ok(Kennwert {
        wert,
        quelle: quelle.clone(),
        eingabe,
    })
}
fn wertname(g: Groesse, wert: f64) -> String {
    format!("{} {} {}", g.name(), knapp(wert), g.einheit())
}
fn raum<'a>(m: &'a Raumhuelle, key: &str) -> R<&'a Zone> {
    m.zone(key)
        .ok_or_else(|| "Der gewählte Raum fehlt im Modell.".to_string())
}
pub(super) fn eintrag<'a>(h: &'a mut Heizung, z: &Zone) -> &'a mut Raumwerte {
    let e = h.raeume.entry(z.key.clone()).or_default();
    e.name.clone_from(&z.name);
    e
}
/// Name eines Bauteils mit einem angrenzenden Raum.
fn bauteilname(m: &Raumhuelle, key: &str) -> Option<String> {
    m.zonen.iter().find_map(|z| {
        let t = z.teile.iter().find(|t| t.key == key)?;
        Some(format!("{} ({})", t.name(), z.name))
    })
}
fn anzahl(namen: &[String], mehrzahl: &str) -> String {
    match namen {
        [einer] => einer.clone(),
        viele => format!("{} {mehrzahl}", viele.len()),
    }
}
fn nicht_leer(liste: &[String], was: &str) -> R<()> {
    if liste.is_empty() {
        Err(format!("Mindestens {was} wählen."))
    } else {
        Ok(())
    }
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Heizlastauftrag unlesbar: {e}"))
    }

    /// Ändert nur den übergebenen Entwurf. Liefert die Beschreibung.
    fn anwenden(&self, m: &Raumhuelle, h: &mut Heizung) -> R<String> {
        let eingabe = h.eingabe;
        Ok(match self {
            Self::Projektwert {
                groesse,
                wert,
                quelle,
            } => {
                if !Groesse::PROJEKT.contains(groesse) {
                    return Err(format!("{} gilt nicht projektweit.", groesse.name()));
                }
                let k = belegt(*groesse, *wert, quelle, eingabe)?;
                h.projekt.insert(*groesse, k);
                format!("{} · {}", wertname(*groesse, *wert), quelle.text())
            }
            Self::ProjektwertEntfernen { groesse } => {
                h.projekt
                    .remove(groesse)
                    .ok_or_else(|| format!("{} ist nicht eingetragen.", groesse.name()))?;
                format!("{} entfernt", groesse.name())
            }
            Self::Raumtemperatur {
                raeume,
                wert,
                quelle,
            } => {
                nicht_leer(raeume, "einen Raum")?;
                let k = belegt(Groesse::Raumtemperatur, *wert, quelle, eingabe)?;
                let mut namen = vec![];
                for key in raeume {
                    let z = raum(m, key)?;
                    eintrag(h, z).temperatur = Some(k.clone());
                    namen.push(z.name.clone());
                }
                format!(
                    "{} · {} · {}",
                    anzahl(&namen, "Räume"),
                    wertname(Groesse::Raumtemperatur, *wert),
                    quelle.text()
                )
            }
            Self::Beheizung {
                raum: key,
                unbeheizt,
            } => {
                let z = raum(m, key)?;
                let e = eintrag(h, z);
                e.unbeheizt = *unbeheizt;
                if e.leer() {
                    h.raeume.remove(key);
                }
                let art = if *unbeheizt { "unbeheizt" } else { "beheizt" };
                format!("{} · {art}", z.name)
            }
            Self::Luftwechsel {
                raeume,
                wert,
                quelle,
            } => {
                nicht_leer(raeume, "einen Raum")?;
                let k = belegt(Groesse::Luftwechsel, *wert, quelle, eingabe)?;
                let mut namen = vec![];
                for key in raeume {
                    let z = raum(m, key)?;
                    eintrag(h, z).luft = Some(Luft::Luftwechsel { wert: k.clone() });
                    namen.push(z.name.clone());
                }
                format!(
                    "{} · {} · {}",
                    anzahl(&namen, "Räume"),
                    wertname(Groesse::Luftwechsel, *wert),
                    quelle.text()
                )
            }
            Self::Luftmengen {
                raum: key,
                zulufttemperatur,
                aussenluft,
                quelle,
            } => {
                let z = raum(m, key)?;
                let mut text = format!("{} · Luftmengen aus LUE-03", z.name);
                let mut wert = |g: Groesse, v: &Option<f64>| -> R<Option<Kennwert>> {
                    let Some(v) = v else { return Ok(None) };
                    let q = quelle
                        .as_ref()
                        .ok_or_else(|| format!("{} · Quelle fehlt.", g.name()))?;
                    text += &format!(" · {}", wertname(g, *v));
                    belegt(g, *v, q, eingabe).map(Some)
                };
                let zulufttemperatur = wert(Groesse::Zulufttemperatur, zulufttemperatur)?;
                let aussenluft = wert(Groesse::Luftwechsel, aussenluft)?;
                eintrag(h, z).luft = Some(Luft::Luftmengen {
                    zulufttemperatur,
                    aussenluft,
                });
                text
            }
            Self::RaumLeeren { raum: key } => {
                let e = h
                    .raeume
                    .remove(key)
                    .ok_or("Dieser Raum hat keine Angaben zur Heizlast.")?;
                format!("{} · Angaben zur Heizlast entfernt", e.name)
            }
            Self::RaumZuordnen { alt, neu } => {
                let z = raum(m, neu)?;
                if m.zone(alt).is_some() {
                    return Err("Der bisherige Raum ist im Modell noch vorhanden.".into());
                }
                if h.raeume.contains_key(neu) {
                    return Err(format!("{} hat bereits eigene Angaben.", z.name));
                }
                let mut e = h
                    .raeume
                    .remove(alt)
                    .ok_or("Zum bisherigen Raum gibt es keine Angaben.")?;
                e.name.clone_from(&z.name);
                h.raeume.insert(neu.clone(), e);
                format!("Angaben zur Heizlast auf {} übertragen", z.name)
            }
            Self::UWert {
                bauteile,
                wert,
                quelle,
            } => {
                nicht_leer(bauteile, "ein Bauteil")?;
                let k = belegt(Groesse::UWert, *wert, quelle, eingabe)?;
                let mut namen = vec![];
                for key in bauteile {
                    let name = bauteilname(m, key).ok_or("Das Bauteil fehlt im Modell.")?;
                    if m.teile(key).any(|t| {
                        matches!(
                            t.aufbau,
                            Some(Waermeschutz::U { .. } | Waermeschutz::Schichten { .. })
                        )
                    }) {
                        return Err(format!(
                            "{name} · Der U-Wert folgt aus dem hinterlegten Aufbau. Aufbau am Bauteil ändern."
                        ));
                    }
                    let e = h.bauteile.entry(key.clone()).or_default();
                    e.name.clone_from(&name);
                    e.u = Some(k.clone());
                    namen.push(name);
                }
                format!(
                    "{} · {} · {}",
                    anzahl(&namen, "Bauteile"),
                    wertname(Groesse::UWert, *wert),
                    quelle.text()
                )
            }
            Self::Gegenseite {
                bauteile,
                wert,
                quelle,
            } => {
                nicht_leer(bauteile, "ein Bauteil")?;
                let k = belegt(Groesse::Randtemperatur, *wert, quelle, eingabe)?;
                let mut namen = vec![];
                for key in bauteile {
                    let name = bauteilname(m, key).ok_or("Das Bauteil fehlt im Modell.")?;
                    if m.teile(key).any(|t| matches!(t.nach, Nach::Zone(_))) {
                        return Err(format!(
                            "{name} · Hier gilt die Temperatur des Nachbarraums."
                        ));
                    }
                    let e = h.bauteile.entry(key.clone()).or_default();
                    e.name.clone_from(&name);
                    e.rand = Some(k.clone());
                    namen.push(name);
                }
                format!(
                    "{} · {} · {}",
                    anzahl(&namen, "Bauteile"),
                    wertname(Groesse::Randtemperatur, *wert),
                    quelle.text()
                )
            }
            Self::BauteilLeeren { bauteil } => {
                let e = h
                    .bauteile
                    .remove(bauteil)
                    .ok_or("Dieses Bauteil hat keine Angaben zur Heizlast.")?;
                format!("{} · Angaben zur Heizlast entfernt", e.name)
            }
            Self::Heizkreis {
                nr,
                name,
                vorlauf,
                ruecklauf,
                quelle,
            } => heizflaeche::kreis_setzen(h, *nr, name, [*vorlauf, *ruecklauf], quelle)?,
            Self::HeizkreisEntfernen { nr } => heizflaeche::kreis_entfernen(h, *nr)?,
            Self::Heizflaeche {
                raum: key,
                nr,
                heizflaeche,
            } => heizflaeche::flaeche_setzen(h, raum(m, key)?, *nr, heizflaeche)?,
            Self::HeizflaecheEntfernen { raum, nr } => {
                heizflaeche::flaeche_entfernen(h, raum, *nr)?
            }
        })
    }
}

/// Mehrere Aufträge auf eine Kopie anwenden. Scheitert einer, bleibt alles.
/// Der gemeinsame Schritt erhält genau eine neue Eingaberevision.
pub(super) fn anwenden(
    liste: &[Auftrag],
    m: &Raumhuelle,
    alt: &Heizung,
) -> R<(Heizung, Vec<String>)> {
    if liste.is_empty() {
        return Err("Keine Änderung an der Heizlast.".into());
    }
    let mut neu = alt.clone();
    neu.eingabe = alt
        .eingabe
        .checked_add(1)
        .ok_or("Keine weitere Eingaberevision möglich.")?;
    let texte = liste
        .iter()
        .map(|a| a.anwenden(m, &mut neu))
        .collect::<R<Vec<_>>>()?;
    neu.pruefe()?;
    Ok((neu, texte))
}

impl crate::app::Plan {
    /// Übernimmt die Aufträge als einen zurücknehmbaren Schritt.
    pub(super) fn heizlast_ausfuehren(&mut self, liste: &[Auftrag]) -> R<String> {
        if self.proposal.is_some() {
            return Err("Zuerst die Planvorschau abschließen.".into());
        }
        let m = Raumhuelle::lesen(&self.doc, &self.book);
        let (neu, texte) = anwenden(liste, &m, &self.book.heizung)?;
        let mut book = self.book.clone();
        book.heizung = neu;
        self.try_commit_all(self.doc.clone(), book, false)?;
        let text = texte.join(" · ");
        self.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
    /// Eingang für den Agenten. Der Auftrag landet in der Vorschau des
    /// Fensters. Übernommen wird er dort von Hand.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn heizlast_json(&mut self, text: &str) -> R<()> {
        let a = Auftrag::aus_json(text)?;
        self.heizlast_vormerken(vec![a])
    }
}
