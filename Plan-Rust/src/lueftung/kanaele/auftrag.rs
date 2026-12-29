//! Gemeinsame Fachoperation für Kanäle und Formteile. Fenster und Agent
//! übergeben dieselben Aufträge, der Agent als JSON mit `"auftrag"`. Sie
//! sammeln sich als Vorschau und werden zusammen als ein Schritt übernommen.
use super::netz::Lage;
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(super) enum Kanalauftrag {
    /// Innenmaße in mm, dazu bei Bedarf ein kleinerer freier Querschnitt in m².
    Querschnitt {
        strecke: u32,
        form: Querschnitt,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frei: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    Reibung {
        strecke: u32,
        angabe: Reibwert,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    /// Neuer Einzelwiderstand. Mit `nummer` wird ein vorhandener ersetzt.
    Formteil {
        strecke: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nummer: Option<u32>,
        name: String,
        anzahl: u16,
        beiwert: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bezug: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        punkt: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    FormteilEntfernen {
        strecke: u32,
        nummer: u32,
    },
    /// Alle Angaben einer Strecke entfernen, auch einer nicht mehr vorhandenen.
    StreckeLeeren {
        strecke: u32,
    },
    /// Luftmenge eines Auslasses in m³/h. Ohne Menge folgt sie aus dem Raum.
    Auslass {
        punkt: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        menge: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    /// Luftdichte eines Strangs in kg/m³, etwa für `zu-1`.
    Dichte {
        strang: String,
        wert: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    /// Kinematische Zähigkeit der Luft in mm²/s je Strang.
    Zaehigkeit {
        strang: String,
        wert: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    /// Druckverlust außerhalb des Leitungsnetzes, etwa ein Filter. Mit
    /// `nummer` wird ein vorhandener ersetzt.
    Zusatzverlust {
        strang: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nummer: Option<u32>,
        name: String,
        druck: f64,
        menge: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    ZusatzverlustEntfernen {
        strang: String,
        nummer: u32,
    },
    /// Gerätekennlinie aus dem Datenblatt.
    Kennlinie {
        strang: String,
        geraet: String,
        dichte: f64,
        punkte: Vec<Kennpunkt>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    KennlinieEntfernen {
        strang: String,
    },
    /// Druckverlust des Auslasses in Pa bei der Luftmenge in m³/h.
    Auslassverlust {
        punkt: u32,
        name: String,
        druck: f64,
        menge: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    AuslassverlustEntfernen {
        punkt: u32,
    },
    /// Drosselorgan am Auslass. Drücke in Pa bei der Luftmenge in m³/h.
    Drossel {
        punkt: u32,
        name: String,
        offen: f64,
        voll: f64,
        menge: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gewaehlt: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    DrosselEntfernen {
        punkt: u32,
    },
    /// Zulässige Restabweichung beim Abgleich in Pa. Ohne Wert entfällt sie.
    Abweichung {
        strang: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wert: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quelle: Option<Quelle>,
    },
    /// Dichte, Zähigkeit, Gerät und dessen Schall entfernen, auch wenn es ihn
    /// im Leitungsnetz nicht mehr gibt.
    StrangLeeren {
        strang: String,
    },
    /// LUE-08: Schallangaben zu Gerät, Strecke, Auslass oder Raum.
    Schall {
        angabe: schall::Schallauftrag,
    },
}

/// Leere Einträge verschwinden aus dem Projekt.
fn anlage_aufraeumen(k: &mut Kanaele, strang: &str) {
    if k.anlagen.get(strang).is_some_and(Anlage::leer) {
        k.anlagen.remove(strang);
    }
}
fn auslassteil_aufraeumen(k: &mut Kanaele, punkt: u32) {
    if k.auslassteile.get(&punkt).is_some_and(Auslassteil::leer) {
        k.auslassteile.remove(&punkt);
    }
}
fn auslassname(lage: &Lage, punkt: u32) -> R<String> {
    lage.auslass(punkt)
        .map(|p| p.name.clone())
        .ok_or_else(|| format!("Punkt {punkt} ist kein Zu- oder Abluftauslass."))
}
fn strangname(lage: &Lage, kennung: &str) -> R<String> {
    lage.netz(kennung)
        .map(|n| n.name.clone())
        .ok_or_else(|| format!("Den Strang {kennung} gibt es nicht."))
}
fn quellentext(q: &Option<Quelle>) -> String {
    q.as_ref()
        .map_or_else(|| "ohne Quelle, ungeklärt".into(), Quelle::text)
}
/// Eintrag der Strecke. Er entsteht beim ersten Mal mit ihren Endpunkten.
fn kanal<'a>(lage: &Lage, k: &'a mut Kanaele, id: u32) -> R<&'a mut Kanal> {
    let s = lage
        .strecke(id)
        .ok_or_else(|| format!("Strecke {id} gibt es in keinem Zu- oder Abluftstrang."))?;
    let enden = s.enden();
    let e = k.strecken.entry(id).or_insert_with(|| Kanal {
        enden,
        ..Default::default()
    });
    if e.enden != enden {
        return Err(format!(
            "Strecke {id} wurde im Leitungsnetz ersetzt. Zuerst die alten Angaben entfernen."
        ));
    }
    Ok(e)
}

impl Kanalauftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Kanalauftrag unlesbar: {e}"))
    }

    /// Ändert nur den übergebenen Entwurf. Liefert die Beschreibung.
    fn anwenden(&self, lage: &Lage, k: &mut Kanaele, eingabe: u32) -> R<String> {
        let beleg = |q: &Option<Quelle>| Beleg {
            quelle: q.clone(),
            eingabe,
        };
        Ok(match self {
            Self::Querschnitt {
                strecke,
                form,
                frei,
                quelle,
            } => {
                kanal(lage, k, *strecke)?.innen = Some(Innenmass {
                    form: *form,
                    frei: *frei,
                    beleg: beleg(quelle),
                });
                let zusatz = frei
                    .map(|f| format!(", frei {} m²", glatt(f)))
                    .unwrap_or_default();
                format!(
                    "Strecke {strecke} · innen {}{zusatz} · {}",
                    form.titel(),
                    quellentext(quelle)
                )
            }
            Self::Reibung {
                strecke,
                angabe,
                quelle,
            } => {
                kanal(lage, k, *strecke)?.reibung = Some(Reibung {
                    angabe: *angabe,
                    beleg: beleg(quelle),
                });
                format!(
                    "Strecke {strecke} · {} · {}",
                    angabe.titel(),
                    quellentext(quelle)
                )
            }
            Self::Formteil {
                strecke,
                nummer,
                name,
                anzahl,
                beiwert,
                bezug,
                punkt,
                quelle,
            } => {
                let e = kanal(lage, k, *strecke)?;
                if punkt.is_some_and(|p| !e.enden.contains(&p)) {
                    return Err(format!(
                        "Das Formteil muss an Punkt {} oder {} der Strecke {strecke} sitzen.",
                        e.enden[0], e.enden[1]
                    ));
                }
                let nr = match nummer {
                    Some(n) if e.formteile.contains_key(n) => *n,
                    Some(n) => {
                        return Err(format!("Formteil {n} gibt es an Strecke {strecke} nicht."))
                    }
                    None => e
                        .formteile
                        .keys()
                        .next_back()
                        .map_or(1, |n| n.saturating_add(1)),
                };
                e.formteile.insert(
                    nr,
                    Formteil {
                        name: name.trim().into(),
                        anzahl: *anzahl,
                        beiwert: *beiwert,
                        bezug: *bezug,
                        punkt: *punkt,
                        beleg: beleg(quelle),
                    },
                );
                format!(
                    "Strecke {strecke} · {anzahl} × {} mit Beiwert {} · {}",
                    name.trim(),
                    glatt(*beiwert),
                    quellentext(quelle)
                )
            }
            Self::FormteilEntfernen { strecke, nummer } => {
                let e = k
                    .strecken
                    .get_mut(strecke)
                    .ok_or_else(|| format!("Strecke {strecke} hat keine Angaben."))?;
                let f = e.formteile.remove(nummer).ok_or_else(|| {
                    format!("Formteil {nummer} gibt es an Strecke {strecke} nicht.")
                })?;
                if e.leer() {
                    k.strecken.remove(strecke);
                }
                format!("Strecke {strecke} · {} entfernt", f.name)
            }
            Self::StreckeLeeren { strecke } => {
                k.strecken
                    .remove(strecke)
                    .ok_or_else(|| format!("Strecke {strecke} hat keine Angaben."))?;
                format!("Strecke {strecke} · Angaben entfernt")
            }
            Self::Auslass {
                punkt,
                menge: Some(v),
                quelle,
            } => {
                lage.auslass(*punkt)
                    .ok_or_else(|| format!("Punkt {punkt} ist kein Zu- oder Abluftauslass."))?;
                k.auslaesse.insert(
                    *punkt,
                    Angabe {
                        wert: *v,
                        beleg: beleg(quelle),
                    },
                );
                format!(
                    "Auslass {punkt} · {} m³/h · {}",
                    zahl(*v),
                    quellentext(quelle)
                )
            }
            Self::Auslass {
                punkt,
                menge: None,
                quelle,
            } => {
                if quelle.is_some() {
                    return Err("Zur Quelle fehlt die Luftmenge des Auslasses.".into());
                }
                k.auslaesse
                    .remove(punkt)
                    .ok_or_else(|| format!("Auslass {punkt} hat keine eigene Luftmenge."))?;
                format!("Auslass {punkt} · Luftmenge folgt aus dem Raum")
            }
            Self::Dichte {
                strang,
                wert,
                quelle,
            } => {
                let n = strangname(lage, strang)?;
                k.dichten.insert(
                    strang.clone(),
                    Angabe {
                        wert: *wert,
                        beleg: beleg(quelle),
                    },
                );
                format!(
                    "{n} · Luftdichte {} kg/m³ · {}",
                    glatt(*wert),
                    quellentext(quelle)
                )
            }
            Self::Zaehigkeit {
                strang,
                wert,
                quelle,
            } => {
                let n = strangname(lage, strang)?;
                k.zaehigkeiten.insert(
                    strang.clone(),
                    Angabe {
                        wert: *wert,
                        beleg: beleg(quelle),
                    },
                );
                format!(
                    "{n} · Zähigkeit {} mm²/s · {}",
                    glatt(*wert),
                    quellentext(quelle)
                )
            }
            Self::Zusatzverlust {
                strang,
                nummer,
                name,
                druck,
                menge,
                quelle,
            } => {
                let n = strangname(lage, strang)?;
                let zusatz = &mut k.anlagen.entry(strang.clone()).or_default().zusatz;
                let nr = match nummer {
                    Some(x) if zusatz.contains_key(x) => *x,
                    Some(x) => return Err(format!("{n} · Weiteren Verlust {x} gibt es nicht.")),
                    None => zusatz.keys().next_back().map_or(1, |x| x.saturating_add(1)),
                };
                zusatz.insert(
                    nr,
                    Zusatzverlust {
                        name: name.trim().into(),
                        druck: *druck,
                        menge: *menge,
                        beleg: beleg(quelle),
                    },
                );
                format!(
                    "{n} · {} {} Pa bei {} m³/h · {}",
                    name.trim(),
                    glatt(*druck),
                    glatt(*menge),
                    quellentext(quelle)
                )
            }
            Self::ZusatzverlustEntfernen { strang, nummer } => {
                let z = k
                    .anlagen
                    .get_mut(strang)
                    .and_then(|a| a.zusatz.remove(nummer))
                    .ok_or_else(|| {
                        format!("Weiteren Verlust {nummer} gibt es am Strang {strang} nicht.")
                    })?;
                anlage_aufraeumen(k, strang);
                format!("{strang} · {} entfernt", z.name)
            }
            Self::Kennlinie {
                strang,
                geraet,
                dichte,
                punkte,
                quelle,
            } => {
                let n = strangname(lage, strang)?;
                k.anlagen.entry(strang.clone()).or_default().kennlinie = Some(Kennlinie {
                    geraet: geraet.trim().into(),
                    dichte: *dichte,
                    punkte: punkte.clone(),
                    beleg: beleg(quelle),
                });
                format!(
                    "{n} · Kennlinie {} mit {} Punkten · {}",
                    geraet.trim(),
                    punkte.len(),
                    quellentext(quelle)
                )
            }
            Self::KennlinieEntfernen { strang } => {
                let l = k
                    .anlagen
                    .get_mut(strang)
                    .and_then(|a| a.kennlinie.take())
                    .ok_or_else(|| format!("Der Strang {strang} hat keine Kennlinie."))?;
                anlage_aufraeumen(k, strang);
                format!("{strang} · Kennlinie {} entfernt", l.geraet)
            }
            Self::Auslassverlust {
                punkt,
                name,
                druck,
                menge,
                quelle,
            } => {
                let n = auslassname(lage, *punkt)?;
                k.auslassteile.entry(*punkt).or_default().bauteil = Some(Auslassverlust {
                    name: name.trim().into(),
                    druck: *druck,
                    menge: *menge,
                    beleg: beleg(quelle),
                });
                format!(
                    "{n} · {} {} Pa bei {} m³/h · {}",
                    name.trim(),
                    glatt(*druck),
                    glatt(*menge),
                    quellentext(quelle)
                )
            }
            Self::AuslassverlustEntfernen { punkt } => {
                let b = k
                    .auslassteile
                    .get_mut(punkt)
                    .and_then(|t| t.bauteil.take())
                    .ok_or_else(|| format!("Auslass {punkt} hat keinen eigenen Druckverlust."))?;
                auslassteil_aufraeumen(k, *punkt);
                format!("Auslass {punkt} · {} entfernt", b.name)
            }
            Self::Drossel {
                punkt,
                name,
                offen,
                voll,
                menge,
                gewaehlt,
                quelle,
            } => {
                let n = auslassname(lage, *punkt)?;
                k.auslassteile.entry(*punkt).or_default().drossel = Some(Drossel {
                    name: name.trim().into(),
                    offen: *offen,
                    voll: *voll,
                    gewaehlt: *gewaehlt,
                    menge: *menge,
                    beleg: beleg(quelle),
                });
                let stellung = gewaehlt
                    .map(|v| format!(", gewählt {} Pa", glatt(v)))
                    .unwrap_or_default();
                format!(
                    "{n} · {} {} bis {} Pa bei {} m³/h{stellung} · {}",
                    name.trim(),
                    glatt(*offen),
                    glatt(*voll),
                    glatt(*menge),
                    quellentext(quelle)
                )
            }
            Self::DrosselEntfernen { punkt } => {
                let d = k
                    .auslassteile
                    .get_mut(punkt)
                    .and_then(|t| t.drossel.take())
                    .ok_or_else(|| format!("Auslass {punkt} hat kein Drosselorgan."))?;
                auslassteil_aufraeumen(k, *punkt);
                format!("Auslass {punkt} · {} entfernt", d.name)
            }
            Self::Abweichung {
                strang,
                wert: Some(v),
                quelle,
            } => {
                let n = strangname(lage, strang)?;
                k.anlagen.entry(strang.clone()).or_default().toleranz = Some(Angabe {
                    wert: *v,
                    beleg: beleg(quelle),
                });
                format!(
                    "{n} · Zulässige Abweichung {} Pa · {}",
                    glatt(*v),
                    quellentext(quelle)
                )
            }
            Self::Abweichung {
                strang,
                wert: None,
                quelle,
            } => {
                if quelle.is_some() {
                    return Err("Zur Quelle fehlt die zulässige Abweichung.".into());
                }
                k.anlagen
                    .get_mut(strang)
                    .and_then(|a| a.toleranz.take())
                    .ok_or_else(|| {
                        format!("Der Strang {strang} hat keine zulässige Abweichung.")
                    })?;
                anlage_aufraeumen(k, strang);
                format!("{strang} · Zulässige Abweichung entfernt")
            }
            Self::StrangLeeren { strang } => {
                let da = [
                    k.dichten.remove(strang).is_some(),
                    k.zaehigkeiten.remove(strang).is_some(),
                    k.anlagen.remove(strang).is_some(),
                    k.schall.geraete.remove(strang).is_some(),
                ];
                if !da.contains(&true) {
                    return Err(format!("Der Strang {strang} hat keine eigenen Angaben."));
                }
                format!("{strang} · Angaben zu Luft und Gerät entfernt")
            }
            Self::Schall { angabe } => angabe.anwenden(lage, &mut k.schall, eingabe)?,
        })
    }
}

/// Mehrere Aufträge auf eine Kopie anwenden. Scheitert einer, bleibt alles.
/// Der gemeinsame Schritt erhält genau eine neue Eingaberevision.
pub(super) fn anwenden(
    liste: &[Kanalauftrag],
    lage: &Lage,
    alt: &Lueftung,
) -> R<(Lueftung, Vec<String>)> {
    if liste.is_empty() {
        return Err("Keine Änderung an Kanälen und Formteilen.".into());
    }
    let mut neu = alt.clone();
    neu.eingabe = alt
        .eingabe
        .checked_add(1)
        .ok_or("Keine weitere Eingaberevision möglich.")?;
    let eingabe = neu.eingabe;
    let texte = liste
        .iter()
        .map(|a| a.anwenden(lage, &mut neu.kanaele, eingabe))
        .collect::<R<Vec<_>>>()?;
    neu.pruefe()?;
    Ok((neu, texte))
}

impl crate::app::Plan {
    /// Übernimmt die Aufträge als einen zurücknehmbaren Schritt.
    pub(super) fn kanal_ausfuehren(&mut self, liste: &[Kanalauftrag]) -> R<String> {
        if self.proposal.is_some() {
            return Err("Zuerst die Planvorschau abschließen.".into());
        }
        let lage = Lage::lesen(&self.doc, &self.book);
        let (neu, texte) = anwenden(liste, &lage, &self.book.lueftung)?;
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
    pub(crate) fn kanal_json(&mut self, text: &str) -> R<()> {
        let a = Kanalauftrag::aus_json(text)?;
        self.kanal_vormerken(vec![a])
    }
}
