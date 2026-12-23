//! Fachoperationen für Fenster und KI-Agent. Jede Änderung ist ein
//! zurücknehmbarer Projektschritt und berührt nur das Buchfeld `blender`.
use super::abgabe::vorbereiten;
use super::rueckgabe::{pruefen, Pruefung, Stand};
use super::*;
use crate::app::Plan;
use std::io::{Read, Write};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Geänderte Teile der geprüften Rückgabe als neue Varianten anlegen.
    Uebernehmen {
        teile: Vec<u32>,
    },
    Zeigen {
        variante: String,
        sichtbar: bool,
    },
    Umbenennen {
        variante: String,
        name: String,
    },
    Entfernen {
        variante: String,
    },
    /// Nur ohne Varianten. Danach lässt sich die Datei nicht mehr zurückgeben.
    AbgabeEntfernen {
        abgabe: String,
    },
}

fn suchen<'a>(b: &'a mut Book, id: &str) -> R<&'a mut Variante> {
    b.blender
        .varianten
        .iter_mut()
        .find(|v| v.id == id)
        .ok_or_else(|| "Die Variante gibt es nicht mehr.".to_owned())
}

impl Vorgang {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Blender-Vorgang unlesbar: {e}"))
    }
    /// Reine Fachoperation ohne Seiteneffekt.
    pub(super) fn anwenden(
        &self,
        alt: &Book,
        pruefung: Option<&Pruefung>,
        datum: &str,
    ) -> R<(Book, String)> {
        let mut b = alt.clone();
        let text = match self {
            Self::Uebernehmen { teile } => {
                let p = pruefung.ok_or("Zuerst eine Rückgabe prüfen.")?;
                uebernehmen(&mut b, p, teile, datum)?
            }
            Self::Zeigen { variante, sichtbar } => {
                let v = suchen(&mut b, variante)?;
                v.sichtbar = *sichtbar;
                let was = if *sichtbar {
                    "eingeblendet"
                } else {
                    "ausgeblendet"
                };
                format!("{} {was}", v.name)
            }
            Self::Umbenennen { variante, name } => {
                let name = name.trim();
                if !name_gueltig(name, 120) {
                    return Err("Einen Namen mit bis zu 120 Zeichen eingeben.".into());
                }
                suchen(&mut b, variante)?.name = name.to_owned();
                format!("Variante heißt jetzt {name}")
            }
            Self::Entfernen { variante } => {
                let name = suchen(&mut b, variante)?.name.clone();
                b.blender.varianten.retain(|v| v.id != *variante);
                format!("{name} entfernt")
            }
            Self::AbgabeEntfernen { abgabe } => {
                if b.blender.abgabe(abgabe).is_none() {
                    return Err("Die Abgabe gibt es nicht mehr.".into());
                }
                let n = b
                    .blender
                    .varianten
                    .iter()
                    .filter(|v| v.abgabe == *abgabe)
                    .count();
                if n > 0 {
                    return Err(format!(
                        "Zu dieser Abgabe gehören noch {n} Varianten. Diese zuerst entfernen."
                    ));
                }
                b.blender.abgaben.retain(|a| a.id != *abgabe);
                format!("Abgabe {abgabe} entfernt")
            }
        };
        b.blender.pruefe()?;
        Ok((b, text))
    }
}

fn uebernehmen(b: &mut Book, p: &Pruefung, teile: &[u32], datum: &str) -> R<String> {
    if p.projekt != b.meta.uid {
        return Err("Die Prüfung gehört zu einem anderen Projekt.".into());
    }
    if let Some(grund) = p.sperren.first() {
        return Err(grund.clone());
    }
    let nummern = teile.iter().copied().collect::<BTreeSet<u32>>();
    if nummern.is_empty() {
        return Err("Mindestens ein geändertes Teil auswählen.".into());
    }
    let a = b
        .blender
        .abgabe(&p.abgabe)
        .cloned()
        .ok_or("Die zugehörige Abgabe wurde zurückgenommen.")?;
    let mut namen = Vec::new();
    for nr in nummern {
        let (t, z) = a
            .teil(nr)
            .zip(p.zeile(nr))
            .ok_or_else(|| format!("Teil {nr} gehört nicht zu dieser Rückgabe."))?;
        let netz = match (z.stand, &z.netz) {
            (Stand::Geaendert, Some(n)) => n.clone(),
            (Stand::Unveraendert, _) => {
                return Err(format!(
                    "{} ist unverändert. Dafür entsteht keine Variante.",
                    t.name
                ));
            }
            _ => {
                let grund = z.fehler.iter().chain(&z.hinweise).next();
                return Err(format!(
                    "{} lässt sich nicht übernehmen. {}",
                    t.name,
                    grund.map_or("", String::as_str)
                ));
            }
        };
        // Die kleinste freie Nummer hält die Namen eindeutig.
        let mut laufend = 1u32;
        let mut name = format!("{} · Variante {laufend}", t.name);
        while b.blender.varianten.iter().any(|v| v.name == name) {
            laufend += 1;
            name = format!("{} · Variante {laufend}", t.name);
        }
        namen.push(name.clone());
        b.blender.varianten.push(Variante {
            id: crate::baukoerper::uid(),
            name,
            abgabe: a.id.clone(),
            teil: nr,
            quelle: t.quelle.clone(),
            datum: datum.to_owned(),
            datei: p.datei.clone(),
            ebene: t.ebene.clone(),
            hoehe: t.hoehe,
            netz,
            sichtbar: true,
        });
    }
    Ok(if let [eine] = namen.as_slice() {
        format!("{eine} angelegt")
    } else {
        format!("{} Varianten angelegt", namen.len())
    })
}

fn dateiname(pfad: &Path) -> R<String> {
    pfad.file_name()
        .and_then(|n| n.to_str())
        .filter(|n| name_gueltig(n, 256))
        .map(str::to_owned)
        .ok_or_else(|| "Den Dateinamen prüfen.".to_owned())
}
fn datei_lesen(pfad: &Path) -> R<String> {
    let f = std::fs::File::open(pfad).map_err(|e| format!("Datei nicht lesbar. {e}"))?;
    let mut bytes = Vec::new();
    f.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Datei nicht lesbar. {e}"))?;
    if bytes.len() > MAX_BYTES {
        return Err("Die Datei ist größer als 32 MiB.".into());
    }
    // Andere Zeichensätze können nur frei vergebene Namen betreffen.
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
fn datei_schreiben(pfad: &Path, text: &str) -> R<()> {
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(pfad)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "Datei ist bereits vorhanden. Einen neuen Namen wählen.".to_owned()
            } else {
                format!("Datei nicht beschreibbar. {e}")
            }
        })?;
    let fertig = f
        .write_all(text.as_bytes())
        .and_then(|_| f.sync_all())
        .map_err(|e| format!("Datei nicht vollständig geschrieben. {e}"));
    drop(f);
    if fertig.is_err() {
        // Entfernt nur die eben selbst angelegte Datei.
        let _ = std::fs::remove_file(pfad);
    }
    fertig
}

impl Plan {
    fn blender_bereit(&self) -> R<()> {
        if self.proposal.is_some()
            || self.job.is_some()
            || self.group_active()
            || self.drag.is_some()
        {
            return Err("Die aktuelle Änderung zuerst beenden.".into());
        }
        Ok(())
    }
    fn blender_buchen(&mut self, book: Book, text: &str) -> R<()> {
        self.try_commit_all(self.doc.clone(), book, false)?;
        self.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(())
    }
    /// Schreibt eine neue Datei und hält den abgegebenen Stand im Projekt fest.
    pub(super) fn blender_abgeben(&mut self, wahl: &BTreeSet<Quelle>, pfad: &Path) -> R<String> {
        self.blender_bereit()?;
        let name = dateiname(pfad)?;
        let a = vorbereiten(
            &self.book,
            wahl,
            &crate::ausgabe::calendar(),
            self.revision.current(),
        )?;
        let text = obj::schreiben(&a);
        let meldung = format!("Abgabe {} · {} Teile in {name}", a.id, a.teile.len());
        let mut book = self.book.clone();
        book.blender.abgaben.push(a);
        book.blender.pruefe()?;
        datei_schreiben(pfad, &text)?;
        if let Err(e) = self.blender_buchen(book, &meldung) {
            let _ = std::fs::remove_file(pfad);
            return Err(e);
        }
        Ok(meldung)
    }
    pub(super) fn blender_pruefen(&self, pfad: &Path) -> R<Pruefung> {
        let name = dateiname(pfad)?;
        let text = datei_lesen(pfad)?;
        pruefen(&self.book, self.revision.current(), &name, &text)
    }
    pub(super) fn blender_ausfuehren(
        &mut self,
        v: &Vorgang,
        pruefung: Option<&Pruefung>,
    ) -> R<String> {
        self.blender_bereit()?;
        if matches!(v, Vorgang::Uebernehmen { .. })
            && pruefung.is_some_and(|p| p.stand != self.revision.current())
        {
            return Err(
                "Das Projekt hat sich seit der Prüfung geändert. Datei erneut prüfen.".into(),
            );
        }
        let (book, text) = v.anwenden(&self.book, pruefung, &crate::ausgabe::calendar())?;
        self.blender_buchen(book, &text)?;
        Ok(text)
    }
    /// Eingang für den KI-Agenten: derselbe Vorgang als JSON. Für eine
    /// Übernahme gilt die Prüfung, die im Fenster zu sehen ist.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn blender_json(&mut self, text: &str) -> R<String> {
        let v = Vorgang::aus_json(text)?;
        let p = self.blender.pruefung();
        self.blender_ausfuehren(&v, p.as_deref())
    }
}
