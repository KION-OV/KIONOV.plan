//! Gemeinsame Fachoperation für Luftmengen. Fenster und Agent übergeben
//! dieselben Aufträge, der Agent als JSON mit `"auftrag"`. Aufträge sammeln
//! sich als Vorschau und werden zusammen als ein Schritt übernommen.
use super::grundlage::Modell;
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(super) enum Auftrag {
    /// Zu- oder Abluft eines Raums in m³/h. Ein fehlender Wert bleibt, wie er
    /// ist. Beide Werte erhalten dieselbe Quelle.
    Raum {
        raum: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        zuluft: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        abluft: Option<f64>,
        quelle: Quelle,
    },
    RaumLeeren {
        raum: String,
    },
    /// Eingaben und Wege eines fehlenden Raums auf einen Raum im Modell legen.
    RaumZuordnen {
        alt: String,
        neu: String,
    },
    /// Überströmweg über eine Tür. Der zweite Raum folgt aus dem Modell.
    WegUeberTuer {
        tuer: u32,
        von: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        menge: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    /// Offene Verbindung ohne Tür, auch zwischen zwei Geschossen.
    WegOffen {
        name: String,
        von: String,
        nach: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        menge: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    /// Belegte Menge setzen. Ohne Menge wird der Weg wieder ermittelt.
    WegMenge {
        weg: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        menge: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    WegUmkehren {
        weg: u32,
    },
    WegEntfernen {
        weg: u32,
    },
}

fn belegt(menge: Option<f64>, quelle: &Option<Quelle>, eingabe: u32) -> R<Option<Sollwert>> {
    match (menge, quelle) {
        (None, None) => Ok(None),
        (Some(wert), Some(q)) => Ok(Some(Sollwert {
            wert,
            quelle: q.clone(),
            eingabe,
            flaeche: None,
        })),
        (Some(_), None) => Err("Zur Überströmmenge fehlt die Quelle.".into()),
        (None, Some(_)) => Err("Zur Quelle fehlt die Überströmmenge.".into()),
    }
}
fn weg_mut(l: &mut Lueftung, id: u32) -> R<&mut Weg> {
    l.wege
        .get_mut(&id)
        .ok_or_else(|| format!("Überströmweg Ü{id} gibt es nicht."))
}
fn menge_text(m: &Option<Sollwert>) -> String {
    m.as_ref().map_or_else(
        || "Menge aus der Raumbilanz".into(),
        |s| format!("{} m³/h aus {}", zahl(s.wert), s.quelle.text()),
    )
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Luftmengenauftrag unlesbar: {e}"))
    }

    /// Ändert nur den übergebenen Entwurf. Liefert die Beschreibung.
    fn anwenden(&self, m: &Modell, l: &mut Lueftung) -> R<String> {
        let eingabe = l.eingabe;
        let raum = |key: &str| {
            m.raum(key)
                .ok_or_else(|| "Der gewählte Raum fehlt im Modell.".to_string())
        };
        Ok(match self {
            Self::Raum {
                raum: key,
                zuluft,
                abluft,
                quelle,
            } => {
                let r = raum(key)?;
                if zuluft.is_none() && abluft.is_none() {
                    return Err(format!("{} · Zuluft oder Abluft eingeben.", r.name));
                }
                let neu = |wert: f64| Sollwert {
                    wert,
                    quelle: quelle.clone(),
                    eingabe,
                    flaeche: Some(r.flaeche),
                };
                let e = l.raeume.entry(key.clone()).or_default();
                e.name = r.name.clone();
                let mut text = r.name.clone();
                if let Some(v) = zuluft {
                    e.zuluft = Some(neu(*v));
                    text += &format!(" · Zuluft {} m³/h", zahl(*v));
                }
                if let Some(v) = abluft {
                    e.abluft = Some(neu(*v));
                    text += &format!(" · Abluft {} m³/h", zahl(*v));
                }
                format!("{text} · {}", quelle.text())
            }
            Self::RaumLeeren { raum: key } => {
                let e = l
                    .raeume
                    .remove(key)
                    .ok_or("Dieser Raum hat keine Luftmengen.")?;
                format!("{} · Luftmengen entfernt", e.name)
            }
            Self::RaumZuordnen { alt, neu } => {
                let r = raum(neu)?;
                if m.raum(alt).is_some() {
                    return Err("Der bisherige Raum ist im Modell noch vorhanden.".into());
                }
                if l.raeume.contains_key(neu) {
                    return Err(format!("{} hat bereits eigene Luftmengen.", r.name));
                }
                let mut wege = 0;
                for w in l.wege.values_mut() {
                    for ende in [&mut w.von, &mut w.nach] {
                        if *ende == *alt {
                            ende.clone_from(neu);
                            wege += 1;
                        }
                    }
                }
                let eintrag = l.raeume.remove(alt);
                if eintrag.is_none() && wege == 0 {
                    return Err("Zum bisherigen Raum gibt es keine Luftmengen.".into());
                }
                if let Some(mut e) = eintrag {
                    e.name = r.name.clone();
                    l.raeume.insert(neu.clone(), e);
                }
                format!("Luftmengen auf {} übertragen", r.name)
            }
            Self::WegUeberTuer {
                tuer,
                von,
                menge,
                quelle,
            } => {
                let [a, b] = m.tuerraeume(*tuer)?;
                let (a, b) = if &a.key == von {
                    (a, b)
                } else if &b.key == von {
                    (b, a)
                } else {
                    return Err(format!("Tür {tuer} gehört nicht zum gewählten Raum."));
                };
                let kennung = m.tuer(*tuer).map(|t| t.kennung.clone()).unwrap_or_default();
                let id = l.naechste_id();
                let w = Weg {
                    id,
                    von: a.key.clone(),
                    nach: b.key.clone(),
                    tuer: Some(Tuerbezug { id: *tuer, kennung }),
                    name: String::new(),
                    menge: belegt(*menge, quelle, eingabe)?,
                };
                let text = format!(
                    "{} · {} nach {} · {}",
                    w.titel(),
                    a.name,
                    b.name,
                    menge_text(&w.menge)
                );
                l.wege.insert(id, w);
                text
            }
            Self::WegOffen {
                name,
                von,
                nach,
                menge,
                quelle,
            } => {
                let (a, b) = (raum(von)?, raum(nach)?);
                let id = l.naechste_id();
                let w = Weg {
                    id,
                    von: von.clone(),
                    nach: nach.clone(),
                    tuer: None,
                    name: name.trim().to_owned(),
                    menge: belegt(*menge, quelle, eingabe)?,
                };
                let text = format!(
                    "{} · {} nach {} · {}",
                    w.titel(),
                    a.name,
                    b.name,
                    menge_text(&w.menge)
                );
                l.wege.insert(id, w);
                text
            }
            Self::WegMenge { weg, menge, quelle } => {
                let neu = belegt(*menge, quelle, eingabe)?;
                let w = weg_mut(l, *weg)?;
                w.menge = neu;
                format!("{} · {}", w.titel(), menge_text(&w.menge))
            }
            Self::WegUmkehren { weg } => {
                let w = weg_mut(l, *weg)?;
                std::mem::swap(&mut w.von, &mut w.nach);
                format!("{} · Richtung umgekehrt", w.titel())
            }
            Self::WegEntfernen { weg } => {
                let w = l
                    .wege
                    .remove(weg)
                    .ok_or_else(|| format!("Überströmweg Ü{weg} gibt es nicht."))?;
                format!("{} entfernt", w.titel())
            }
        })
    }
}

/// Mehrere Aufträge auf eine Kopie anwenden. Scheitert einer, bleibt alles.
/// Der gemeinsame Schritt erhält genau eine neue Eingaberevision.
pub(super) fn anwenden(
    liste: &[Auftrag],
    m: &Modell,
    alt: &Lueftung,
) -> R<(Lueftung, Vec<String>)> {
    if liste.is_empty() {
        return Err("Keine Änderung der Luftmengen.".into());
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
    pub(super) fn luft_ausfuehren(&mut self, liste: &[Auftrag]) -> R<String> {
        if self.proposal.is_some() {
            return Err("Zuerst die Planvorschau abschließen.".into());
        }
        let m = Modell::lesen(&self.doc, &self.book);
        let (neu, texte) = anwenden(liste, &m, &self.book.lueftung)?;
        let mut book = self.book.clone();
        book.lueftung = neu;
        self.try_commit_all(self.doc.clone(), book, false)?;
        let text = texte.join(" · ");
        self.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
    /// Eingang für den Agenten. Der Auftrag landet in der Vorschau des
    /// Fensters. Übernommen wird er dort von Hand.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn luft_json(&mut self, text: &str) -> R<()> {
        let a = Auftrag::aus_json(text)?;
        self.luft_vormerken(vec![a])
    }
}
