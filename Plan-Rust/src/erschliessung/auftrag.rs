//! Gemeinsame Fachoperation für Rampen, Schächte und Aufzüge. Formular,
//! Kontextmenü und Agent senden denselben Auftrag. Bauteil, Deckenöffnung und
//! Ausschnitte der mehrschichtigen Decken landen als ein Schritt im Verlauf.
use super::*;
use crate::app::Plan;
use crate::platte::decke::{werkzeug::ausrichten, Decken};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Neue Rampe oder neue Angaben für die vorhandene mit dieser Kennung.
    Rampe {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<Bauteil>,
        angabe: Rampenangabe,
    },
    /// Neuer Schacht oder Aufzug, oder neue Angaben für den vorhandenen.
    Schacht {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<Bauteil>,
        angabe: Schachtangabe,
    },
    /// Entfernt das Bauteil und schließt seine Deckenöffnung.
    Entfernen { bauteil: Bauteil },
    /// Leitet Öffnungen und Steigung am aktuellen Modell neu ab. Ohne Bauteil
    /// für alle.
    Nachfuehren {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<Bauteil>,
    },
}

/// Geprüfte, noch nicht übernommene Änderung.
#[derive(Clone, Debug)]
pub(crate) struct Ergebnis {
    pub erschliessung: Erschliessung,
    pub teilebenen: Teilebenen,
    pub decken: Decken,
    pub text: String,
}
impl Ergebnis {
    pub fn eintragen(self, book: &mut Book) -> String {
        book.erschliessung = self.erschliessung;
        book.teilebenen = self.teilebenen;
        book.decken = self.decken;
        self.text
    }
}

/// Gleiche Kontur, linksherum. Die Türseite wandert mit.
fn geordnet(a: &Schachtangabe) -> Schachtangabe {
    let mut a = a.clone();
    a.name = a.name.trim().into();
    let neu = ausrichten(a.kontur.clone());
    let n = neu.len();
    if neu != a.kontur && n > 0 {
        if let Some(x) = a.aufzug.as_mut().filter(|x| x.tuerseite < n) {
            // Umgekehrte Reihenfolge: Kante i liegt danach an n − 2 − i.
            x.tuerseite = (2 * n - 2 - x.tuerseite) % n;
        }
    }
    a.kontur = neu;
    a
}
fn kennung(b: Option<Bauteil>, rampe: bool) -> R<Option<u32>> {
    match (b, rampe) {
        (None, _) => Ok(None),
        (Some(Bauteil::Rampe(id)), true) | (Some(Bauteil::Schacht(id)), false) => Ok(Some(id)),
        (Some(b), true) => Err(format!("{} ist keine Rampe.", b.kennung())),
        (Some(b), false) => Err(format!("{} ist kein Schacht.", b.kennung())),
    }
}
fn neue_id<T>(m: &BTreeMap<u32, T>) -> u32 {
    m.keys().next_back().map_or(1, |k| k + 1)
}
fn fehlt(b: Bauteil) -> String {
    format!("{} gibt es nicht.", b.kennung())
}

impl Auftrag {
    /// Einstieg für Agenten.
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zur Erschließung unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, book: &Book) -> R<Ergebnis> {
        self.rechnen(book).map_err(|e| format!("{} Keine Änderung.", punkt(e)))
    }

    fn rechnen(&self, book: &Book) -> R<Ergebnis> {
        let h = Hoehen::aus(book);
        let mut neu = book.erschliessung.clone();
        let mut ebenen = book.teilebenen.clone();
        let text = match self {
            Self::Rampe { bauteil, angabe } => {
                let da = kennung(*bauteil, true)?;
                let mut angabe = angabe.clone();
                angabe.name = angabe.name.trim().into();
                angabe.pruefe_form(h.anzahl())?;
                angabe.pruefe_hoehe(&h)?;
                let id = da.unwrap_or_else(|| neue_id(&neu.rampen));
                let b = Bauteil::Rampe(id);
                match neu.rampen.get_mut(&id) {
                    Some(r) if r.angabe == angabe => return Err("Die Angaben zur Rampe sind unverändert.".into()),
                    Some(r) => r.angabe = angabe,
                    None if da.is_some() => return Err(fehlt(b)),
                    None => {
                        neu.rampen.insert(id, Rampe { id, angabe, bereich: None, steigung: 0. });
                    }
                }
                neu.ableiten(b, book, &mut ebenen, &h)?;
                let r = &neu.rampen[&id];
                let v = r.angabe.verlauf(&h)?;
                format!(
                    "Rampe {} {} · {} % · Lauflänge {} m · Podeste {}",
                    r.titel(),
                    if da.is_some() { "geändert" } else { "angelegt" },
                    zahl(v.steigung * 100., 2),
                    zahl(v.lauflaenge, 2),
                    v.podeste
                )
            }
            Self::Schacht { bauteil, angabe } => {
                let da = kennung(*bauteil, false)?;
                let angabe = geordnet(angabe);
                angabe.pruefe_form(h.anzahl())?;
                angabe.pruefe_hoehe(book, &h)?;
                let id = da.unwrap_or_else(|| neue_id(&neu.schaechte));
                let b = Bauteil::Schacht(id);
                match neu.schaechte.get_mut(&id) {
                    Some(s) if s.angabe == angabe => return Err("Die Angaben zum Schacht sind unverändert.".into()),
                    Some(s) => s.angabe = angabe,
                    None if da.is_some() => return Err(fehlt(b)),
                    None => {
                        // Die Kennung der Öffnung vergibt das Ableiten.
                        let bereich = ebenen.naechster_bereich();
                        neu.schaechte.insert(id, Schacht { id, angabe, bereich });
                    }
                }
                neu.ableiten(b, book, &mut ebenen, &h)?;
                let s = &neu.schaechte[&id];
                format!(
                    "{} {} {} · {} bis {} · {} m² licht",
                    s.angabe.art(),
                    s.titel(),
                    if da.is_some() { "geändert" } else { "angelegt" },
                    befund::geschoss(book, s.angabe.von),
                    befund::geschoss(book, s.angabe.bis),
                    zahl(crate::platte::flaeche(&s.angabe.kontur), 2)
                )
            }
            Self::Entfernen { bauteil } => {
                if !neu.gibt_es(*bauteil) {
                    return Err(fehlt(*bauteil));
                }
                if let Some(id) = neu.bereich(*bauteil) {
                    ebenen.bereiche.remove(&id);
                }
                let titel = match bauteil {
                    Bauteil::Rampe(id) => neu.rampen.remove(id).map(|r| format!("Rampe {}", r.titel())),
                    Bauteil::Schacht(id) => {
                        neu.schaechte.remove(id).map(|s| format!("{} {}", s.angabe.art(), s.titel()))
                    }
                };
                format!("{} entfernt, die Decken sind wieder geschlossen", titel.unwrap_or_default())
            }
            Self::Nachfuehren { bauteil } => {
                let ziele: Vec<(Bauteil, String)> =
                    neu.liste().into_iter().filter(|(b, _)| bauteil.is_none_or(|x| x == *b)).collect();
                if ziele.is_empty() {
                    return Err(bauteil.map_or("Es gibt noch keine Rampe und keinen Schacht.".into(), fehlt));
                }
                for (b, titel) in &ziele {
                    neu.ableiten(*b, book, &mut ebenen, &h).map_err(|e| format!("{titel}: {e}"))?;
                }
                let namen: Vec<&str> = ziele.iter().map(|z| z.1.as_str()).collect();
                format!("{} nachgeführt", namen.join(", "))
            }
        };
        ebenen.pruefe(&h)?;
        let mut decken = book.decken.clone();
        let n = ebenen.abgleichen(&mut decken)?;
        decken.pruefe(h.anzahl())?;
        neu.pruefe(&ebenen, h.anzahl())?;
        if (&neu, &ebenen, &decken) == (&book.erschliessung, &book.teilebenen, &book.decken) {
            return Err("Öffnungen und Steigung stimmen bereits mit dem Modell überein.".into());
        }
        let text = match n {
            0 => text,
            1 => format!("{text} · 1 Decke nachgeführt"),
            n => format!("{text} · {n} Decken nachgeführt"),
        };
        Ok(Ergebnis { erschliessung: neu, teilebenen: ebenen, decken, text })
    }

    /// Übernimmt den Auftrag als einen zurücknehmbaren Schritt.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() || p.job.is_some() {
            return Err("Laufende Änderung zuerst abschließen.".into());
        }
        let ergebnis = self.anwenden(&p.book)?;
        let mut book = p.book.clone();
        let text = ergebnis.eintragen(&mut book);
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}

fn punkt(t: String) -> String {
    if t.ends_with('.') {
        t
    } else {
        format!("{t}.")
    }
}
