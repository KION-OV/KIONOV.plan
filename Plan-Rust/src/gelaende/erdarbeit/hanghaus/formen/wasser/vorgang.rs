//! LAND-11 · Gemeinsame Fachoperation für die Hand und den KI-Agenten.
use super::*;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(in super::super) enum Wasservorgang {
    /// Legt eine Anlage an oder ersetzt die gleichnamige. Ihre Kennung bleibt.
    AnlageSetzen {
        name: String,
        art: Bauform,
        punkte: Vec<[f64; 2]>,
        #[serde(default)]
        abgabe: Option<Abgabe>,
    },
    AnlageEntfernen {
        name: String,
    },
    BeiwertSetzen {
        belag: Belag,
        wert: f64,
        quelle: String,
    },
    BeiwertEntfernen {
        belag: Belag,
    },
}
impl Wasser {
    fn vorgang(&mut self, e: &Wasservorgang) -> R<String> {
        Ok(match e {
            Wasservorgang::AnlageSetzen {
                name,
                art,
                punkte,
                abgabe,
            } => {
                let name = name.trim().to_owned();
                let da = self.anlagen.iter().position(|a| a.name == name);
                let kennung = match da {
                    Some(i) => self.anlagen[i].kennung.clone(),
                    None => {
                        self.nummer += 1;
                        format!("OW-{:03}", self.nummer)
                    }
                };
                let text = format!("{} „{name}“", art.titel());
                let neu = Anlage {
                    kennung,
                    name,
                    art: *art,
                    punkte: punkte.iter().map(|&[x, y]| Pt::new(x, y)).collect(),
                    abgabe: abgabe.clone(),
                };
                match da {
                    Some(i) if self.anlagen[i] == neu => {
                        return Err(format!("An „{}“ ändert sich nichts.", neu.name));
                    }
                    Some(i) => {
                        self.anlagen[i] = neu;
                        format!("{text} geändert")
                    }
                    None => {
                        self.anlagen.push(neu);
                        format!("{text} angelegt")
                    }
                }
            }
            Wasservorgang::AnlageEntfernen { name } => {
                let i = self
                    .anlagen
                    .iter()
                    .position(|a| a.name == name.trim())
                    .ok_or_else(|| format!("Die Anlage „{name}“ gibt es nicht."))?;
                self.anlagen.remove(i);
                format!("„{}“ entfernt", name.trim())
            }
            Wasservorgang::BeiwertSetzen {
                belag,
                wert,
                quelle,
            } => {
                let neu = Beiwert {
                    wert: *wert,
                    quelle: quelle.trim().into(),
                };
                if self.beiwerte.get(belag) == Some(&neu) {
                    return Err(format!(
                        "Am Abflussbeiwert für {} ändert sich nichts.",
                        belag.titel()
                    ));
                }
                self.beiwerte.insert(*belag, neu);
                format!(
                    "Abflussbeiwert {} auf {} gesetzt",
                    belag.titel(),
                    netz::meter(*wert)
                )
            }
            Wasservorgang::BeiwertEntfernen { belag } => {
                self.beiwerte.remove(belag).ok_or_else(|| {
                    format!("Für {} gibt es keinen Abflussbeiwert.", belag.titel())
                })?;
                format!("Abflussbeiwert {} entfernt", belag.titel())
            }
        })
    }
}
impl Study {
    /// Führt Vorgänge aus. Schlägt einer fehl, gilt keiner. Das Gelände ändert
    /// sich dadurch nicht. Gemeinsamer Weg von Hand und Agent.
    pub(in super::super) fn wasser_aendern(
        &self,
        base: &Site,
        forms: &Forms,
        alle: &[Wasservorgang],
    ) -> R<(Forms, Self, Vec<String>)> {
        if alle.is_empty() {
            return Err("Mindestens einen Vorgang angeben.".into());
        }
        let mut f = forms.clone();
        let mut w = f.wasser.take().unwrap_or_default();
        let mut texte = vec![];
        for (i, e) in alle.iter().enumerate() {
            let text = w.vorgang(e).map_err(|m| {
                if alle.len() > 1 {
                    format!("Schritt {} · {m}", i + 1)
                } else {
                    m
                }
            })?;
            texte.push(text);
        }
        w.pruefen(&self.surface)?;
        f.wasser = (*w != Wasser::default()).then_some(w);
        let neu = Self::prepare(base, &f)?;
        Ok((f, neu, texte))
    }
}
