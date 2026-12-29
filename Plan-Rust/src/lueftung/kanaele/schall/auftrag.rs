//! Aufträge zum Schall. Sie laufen als `{"auftrag": "schall", "angabe": …}`
//! über dieselbe Vorschau wie alle Kanalaufträge.
use super::*;
use crate::lueftung::kanaele::netz::Lage;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub(in crate::lueftung::kanaele) enum Schallauftrag {
    /// Schallleistungspegel am Kanalanschluss in dB bei der Luftmenge in m³/h.
    Geraet {
        strang: String,
        leistung: Oktaven,
        menge: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    GeraetEntfernen {
        strang: String,
    },
    /// Dämpfung des geraden Kanals in dB/m.
    Kanal {
        strecke: u32,
        daempfung: Oktaven,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    /// Neuer Schalldämpfer oder neues Formteil. Mit `nummer` wird ein
    /// vorhandenes ersetzt.
    Teil {
        strecke: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nummer: Option<u32>,
        name: String,
        teilart: Teilart,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        punkt: Option<u32>,
        daempfung: Oktaven,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        geraeusch: Option<Geraeusch>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    TeilEntfernen {
        strecke: u32,
        nummer: u32,
    },
    StreckeLeeren {
        strecke: u32,
    },
    Auslass {
        punkt: u32,
        name: String,
        daempfung: Oktaven,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        geraeusch: Option<Geraeusch>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        abstand: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        richtfaktor: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        oeffnung: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    AuslassEntfernen {
        punkt: u32,
    },
    /// Äquivalente Absorptionsfläche eines Raums in m².
    Absorption {
        raum: String,
        flaeche: Oktaven,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    /// Zulässiger Pegel in dB(A). Ohne Wert entfällt er.
    Grenze {
        raum: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wert: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    RaumLeeren {
        raum: String,
    },
    /// Schallweg von einem Raum in einen anderen, wahlweise mit geforderter
    /// Pegeldifferenz in dB.
    Raumpaar {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nummer: Option<u32>,
        von: String,
        nach: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mindest: Option<Oktaven>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    RaumpaarEntfernen {
        nummer: u32,
    },
}

fn quellentext(q: &Option<Quelle>) -> String {
    q.as_ref()
        .map_or_else(|| "ohne Quelle, ungeklärt".into(), Quelle::text)
}
/// Nummer eines neuen oder vorhandenen Eintrags.
fn nummer<T>(liste: &BTreeMap<u32, T>, nr: Option<u32>, was: &str) -> R<u32> {
    match nr {
        Some(n) if liste.contains_key(&n) => Ok(n),
        Some(n) => Err(format!("{was} {n} gibt es nicht.")),
        None => (liste.keys().next_back().copied().unwrap_or(0))
            .checked_add(1)
            .ok_or_else(|| "Keine weitere Nummer möglich.".to_string()),
    }
}
fn raumname(lage: &Lage, key: &str) -> R<String> {
    (lage.modell.raeume.iter().find(|r| r.key == key))
        .map(|r| r.name.clone())
        .ok_or_else(|| "Der gewählte Raum fehlt im Modell.".to_string())
}
fn strecke<'a>(lage: &Lage, s: &'a mut Schall, id: u32) -> R<&'a mut Schallkanal> {
    let enden = lage
        .strecke(id)
        .ok_or_else(|| format!("Strecke {id} gibt es in keinem Zu- oder Abluftstrang."))?
        .enden();
    let e = s.strecken.entry(id).or_insert_with(|| Schallkanal {
        enden,
        ..Default::default()
    });
    if e.enden == enden {
        Ok(e)
    } else {
        Err(format!(
            "Strecke {id} wurde im Leitungsnetz ersetzt. Zuerst die alten Schallangaben entfernen."
        ))
    }
}

impl Schallauftrag {
    /// Ändert nur den übergebenen Entwurf. Liefert die Beschreibung.
    pub(in crate::lueftung::kanaele) fn anwenden(
        &self,
        lage: &Lage,
        s: &mut Schall,
        eingabe: u32,
    ) -> R<String> {
        let beleg = |q: &Option<Quelle>| Beleg {
            quelle: q.clone(),
            eingabe,
        };
        Ok(match self {
            Self::Geraet {
                strang,
                leistung,
                menge,
                quelle,
            } => {
                let n = lage
                    .netz(strang)
                    .ok_or_else(|| format!("Den Strang {strang} gibt es nicht."))?;
                let geraeusch = Geraeusch {
                    werte: *leistung,
                    menge: *menge,
                };
                let g = Geraeteschall {
                    geraeusch,
                    beleg: beleg(quelle),
                };
                s.geraete.insert(strang.clone(), g);
                format!(
                    "{} · Schallleistung des Geräts bei {} m³/h · {}",
                    n.name,
                    glatt(*menge),
                    quellentext(quelle)
                )
            }
            Self::GeraetEntfernen { strang } => {
                s.geraete
                    .remove(strang)
                    .ok_or_else(|| format!("Der Strang {strang} hat keine Schallleistung."))?;
                format!("{strang} · Schallleistung des Geräts entfernt")
            }
            Self::Kanal {
                strecke: id,
                daempfung,
                quelle,
            } => {
                strecke(lage, s, *id)?.kanal = Some(Spektrum {
                    werte: *daempfung,
                    beleg: beleg(quelle),
                });
                format!(
                    "Strecke {id} · Dämpfung des Kanals · {}",
                    quellentext(quelle)
                )
            }
            Self::Teil {
                strecke: id,
                nummer: nr,
                name,
                teilart,
                punkt,
                daempfung,
                geraeusch,
                quelle,
            } => {
                let e = strecke(lage, s, *id)?;
                if punkt.is_some_and(|p| !e.enden.contains(&p)) {
                    return Err(format!(
                        "Das Teil muss an Punkt {} oder {} der Strecke {id} sitzen.",
                        e.enden[0], e.enden[1]
                    ));
                }
                let nr = nummer(&e.teile, *nr, "Schallteil")?;
                let t = Schallteil {
                    name: name.trim().into(),
                    teilart: *teilart,
                    punkt: *punkt,
                    daempfung: *daempfung,
                    geraeusch: geraeusch.clone(),
                    beleg: beleg(quelle),
                };
                e.teile.insert(nr, t);
                format!(
                    "Strecke {id} · {} {} · {}",
                    teilart.name(),
                    name.trim(),
                    quellentext(quelle)
                )
            }
            Self::TeilEntfernen {
                strecke: id,
                nummer,
            } => {
                let fehlt = || format!("Schallteil {nummer} gibt es an Strecke {id} nicht.");
                let e = s.strecken.get_mut(id).ok_or_else(fehlt)?;
                let t = e.teile.remove(nummer).ok_or_else(fehlt)?;
                if e.leer() {
                    s.strecken.remove(id);
                }
                format!("Strecke {id} · {} entfernt", t.name)
            }
            Self::StreckeLeeren { strecke: id } => {
                s.strecken
                    .remove(id)
                    .ok_or_else(|| format!("Strecke {id} hat keine Schallangaben."))?;
                format!("Strecke {id} · Schallangaben entfernt")
            }
            Self::Auslass {
                punkt,
                name,
                daempfung,
                geraeusch,
                abstand,
                richtfaktor,
                oeffnung,
                quelle,
            } => {
                let p = lage
                    .auslass(*punkt)
                    .ok_or_else(|| format!("Punkt {punkt} ist kein Zu- oder Abluftauslass."))?;
                let a = Schallauslass {
                    name: name.trim().into(),
                    daempfung: *daempfung,
                    geraeusch: geraeusch.clone(),
                    abstand: *abstand,
                    richtfaktor: *richtfaktor,
                    oeffnung: *oeffnung,
                    beleg: beleg(quelle),
                };
                s.auslaesse.insert(*punkt, a);
                format!(
                    "{} · Schall von {} · {}",
                    p.name,
                    name.trim(),
                    quellentext(quelle)
                )
            }
            Self::AuslassEntfernen { punkt } => {
                let a = s
                    .auslaesse
                    .remove(punkt)
                    .ok_or_else(|| format!("Auslass {punkt} hat keine Schallangaben."))?;
                format!("Auslass {punkt} · Schall von {} entfernt", a.name)
            }
            Self::Absorption {
                raum,
                flaeche,
                quelle,
            } => {
                let name = raumname(lage, raum)?;
                let e = s.raeume.entry(raum.clone()).or_default();
                e.name.clone_from(&name);
                e.absorption = Some(Spektrum {
                    werte: *flaeche,
                    beleg: beleg(quelle),
                });
                format!("{name} · Absorptionsfläche · {}", quellentext(quelle))
            }
            Self::Grenze {
                raum,
                wert: Some(v),
                quelle,
            } => {
                let name = raumname(lage, raum)?;
                let e = s.raeume.entry(raum.clone()).or_default();
                e.name.clone_from(&name);
                e.grenze = Some(Angabe {
                    wert: *v,
                    beleg: beleg(quelle),
                });
                format!(
                    "{name} · höchstens {} dB(A) · {}",
                    glatt(*v),
                    quellentext(quelle)
                )
            }
            Self::Grenze {
                raum,
                wert: None,
                quelle,
            } => {
                if quelle.is_some() {
                    return Err("Zur Quelle fehlt der Grenzwert.".into());
                }
                let fehlt = "Dieser Raum hat keinen Grenzwert.";
                let e = s.raeume.get_mut(raum).ok_or(fehlt)?;
                e.grenze.take().ok_or(fehlt)?;
                let text = format!("{} · Grenzwert entfernt", e.name);
                if e.absorption.is_none() {
                    s.raeume.remove(raum);
                }
                text
            }
            Self::RaumLeeren { raum } => {
                let e = s
                    .raeume
                    .remove(raum)
                    .ok_or("Dieser Raum hat keine Schallangaben.")?;
                format!("{} · Schallangaben entfernt", e.name)
            }
            Self::Raumpaar {
                nummer: nr,
                von,
                nach,
                mindest,
                quelle,
            } => {
                if mindest.is_none() && quelle.is_some() {
                    return Err("Zur Quelle fehlt die geforderte Pegeldifferenz.".into());
                }
                let nr = nummer(&s.paare, *nr, "Raumpaar")?;
                let gleich = |(n, p): (&u32, &Schallpaar)| {
                    *n != nr && p.von == *von && p.nach == *nach
                };
                if s.paare.iter().any(gleich) {
                    return Err("Dieser Schallweg ist schon eingetragen.".into());
                }
                let p = Schallpaar {
                    von: von.clone(),
                    nach: nach.clone(),
                    namen: [raumname(lage, von)?, raumname(lage, nach)?],
                    mindest: mindest.map(|werte| Spektrum {
                        werte,
                        beleg: beleg(quelle),
                    }),
                };
                let zusatz = if mindest.is_some() {
                    format!(" · geforderte Pegeldifferenz · {}", quellentext(quelle))
                } else {
                    String::new()
                };
                let text = format!("Schallweg {}{zusatz}", p.titel());
                s.paare.insert(nr, p);
                text
            }
            Self::RaumpaarEntfernen { nummer } => {
                let p = s
                    .paare
                    .remove(nummer)
                    .ok_or_else(|| format!("Raumpaar {nummer} gibt es nicht."))?;
                format!("Schallweg {} entfernt", p.titel())
            }
        })
    }
}
