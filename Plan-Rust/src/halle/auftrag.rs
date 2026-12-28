//! Gemeinsame Fachoperation für Hallen und Tiefgaragen. Formular,
//! Kontextmenü und KI-Agent senden denselben Auftrag. Bauteil, Stützen und
//! Binder landen als ein Schritt im Verlauf.
use super::*;
use crate::app::Plan;
use crate::stuetze::Tragwerk;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Neue Halle oder neue Angaben für die vorhandene mit dieser Kennung.
    Halle {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<Bauteil>,
        angabe: Hallenangabe,
    },
    /// Neue Tiefgarage oder neue Angaben für die vorhandene.
    Garage {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<Bauteil>,
        angabe: Garagenangabe,
    },
    /// Entfernt das Bauteil mit seinen Stützen und Bindern.
    Entfernen { bauteil: Bauteil },
    /// Stellt Stützen und Binder nach den Angaben her. Ohne Bauteil für alle.
    Nachfuehren {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bauteil: Option<Bauteil>,
    },
}

/// Geprüfte, noch nicht übernommene Änderung.
#[derive(Clone, Debug)]
pub(crate) struct Ergebnis {
    pub hallenbau: Hallenbau,
    pub tragwerk: Tragwerk,
    pub text: String,
}
impl Ergebnis {
    pub fn eintragen(self, book: &mut Book) -> String {
        book.hallenbau = self.hallenbau;
        book.tragwerk = self.tragwerk;
        self.text
    }
}

fn kennung(b: Option<Bauteil>, halle: bool) -> R<Option<u32>> {
    match (b, halle) {
        (None, _) => Ok(None),
        (Some(Bauteil::Halle(id)), true) | (Some(Bauteil::Garage(id)), false) => Ok(Some(id)),
        (Some(b), true) => Err(format!("{} ist keine Halle.", b.kennung())),
        (Some(b), false) => Err(format!("{} ist keine Tiefgarage.", b.kennung())),
    }
}
fn neue_id<T>(m: &BTreeMap<u32, T>) -> u32 {
    m.keys().next_back().map_or(1, |k| k + 1)
}
fn fehlt(b: Bauteil) -> String {
    format!("{} gibt es nicht.", b.kennung())
}
fn wort(da: Option<u32>) -> &'static str {
    if da.is_some() {
        "geändert"
    } else {
        "angelegt"
    }
}

impl Auftrag {
    /// Einstieg für Agenten.
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zu Hallen und Tiefgaragen unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, book: &Book) -> R<Ergebnis> {
        self.rechnen(book).map_err(|e| format!("{}. Keine Änderung.", e.trim_end_matches('.')))
    }

    fn rechnen(&self, book: &Book) -> R<Ergebnis> {
        let h = Hoehen::aus(book);
        let mut neu = book.hallenbau.clone();
        let mut stand = book.tragwerk.clone();
        let text = match self {
            Self::Halle { bauteil, angabe } => {
                let da = kennung(*bauteil, true)?;
                let mut angabe = angabe.clone();
                angabe.name = angabe.name.trim().into();
                angabe.pruefe(h.anzahl())?;
                let id = da.unwrap_or_else(|| neue_id(&neu.hallen));
                let b = Bauteil::Halle(id);
                match neu.hallen.get_mut(&id) {
                    Some(x) if x.angabe == angabe => return Err("Die Angaben zur Halle sind unverändert.".into()),
                    Some(x) => x.angabe = angabe,
                    None if da.is_some() => return Err(fehlt(b)),
                    None => {
                        neu.hallen.insert(id, Halle { id, angabe, teile: BTreeMap::new() });
                    }
                }
                neu.ableiten(b, &mut stand, &h);
                let x = &neu.hallen[&id];
                format!(
                    "Halle {} {} · {} × {} m · {}",
                    x.titel(),
                    wort(da),
                    zahl(x.angabe.laenge(), 2),
                    zahl(x.angabe.breite, 2),
                    x.angabe.achsen.text()
                )
            }
            Self::Garage { bauteil, angabe } => {
                let da = kennung(*bauteil, false)?;
                let mut angabe = angabe.clone();
                angabe.name = angabe.name.trim().into();
                angabe.pruefe(h.anzahl())?;
                if let Some(r @ crate::erschliessung::Bauteil::Rampe(id)) = angabe.rampe {
                    if !book.erschliessung.rampen.contains_key(&id) {
                        return Err(format!("Die Rampe {} gibt es nicht. Zuerst unter „Erschließung“ anlegen.", r.kennung()));
                    }
                }
                let id = da.unwrap_or_else(|| neue_id(&neu.garagen));
                let b = Bauteil::Garage(id);
                match neu.garagen.get_mut(&id) {
                    Some(x) if x.angabe == angabe => return Err("Die Angaben zur Tiefgarage sind unverändert.".into()),
                    Some(x) => x.angabe = angabe,
                    None if da.is_some() => return Err(fehlt(b)),
                    None => {
                        neu.garagen.insert(id, Garage { id, angabe, teile: BTreeMap::new() });
                    }
                }
                neu.ableiten(b, &mut stand, &h);
                let x = &neu.garagen[&id];
                format!("Tiefgarage {} {} · {} Stellplätze", x.titel(), wort(da), x.angabe.plaetze().len())
            }
            Self::Entfernen { bauteil } => {
                let titel = neu.entfernen(*bauteil, &mut stand).ok_or_else(|| fehlt(*bauteil))?;
                format!("{titel} mit den zugehörigen Stützen und Bindern entfernt")
            }
            Self::Nachfuehren { bauteil } => {
                let ziele: Vec<(Bauteil, String)> =
                    neu.liste().into_iter().filter(|(b, _)| bauteil.is_none_or(|x| x == *b)).collect();
                if ziele.is_empty() {
                    return Err(bauteil.map_or("Es gibt noch keine Halle und keine Tiefgarage.".into(), fehlt));
                }
                for (b, _) in &ziele {
                    neu.ableiten(*b, &mut stand, &h);
                }
                let namen: Vec<&str> = ziele.iter().map(|z| z.1.as_str()).collect();
                format!("{} nachgeführt", namen.join(", "))
            }
        };
        if (&neu, &stand) == (&book.hallenbau, &book.tragwerk) {
            return Err("Stützen und Binder stimmen bereits mit den Angaben überein.".into());
        }
        neu.pruefe(h.anzahl())?;
        stand.pruefe(&h)?;
        Ok(Ergebnis { hallenbau: neu, tragwerk: stand, text })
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
