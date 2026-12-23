//! Gemeinsame Fachoperation für das Trinkwasser. Person und Agent übergeben
//! denselben Vorgang, auch als JSON mit `"vorgang"`. Mehrere Vorgänge werden
//! vollständig geprüft und landen als ein Schritt in der Projektgeschichte.
use super::*;
use crate::netze::trinkwasser::straenge;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Fließdruck an der Übergabe in Pa und Dichte in kg/m³.
    Versorgung {
        strang: u16,
        druck: Angabe,
        dichte: Angabe,
    },
    /// Rohr anlegen oder ersetzen.
    Rohr {
        kennung: String,
        rohr: Rohr,
    },
    RohrEntfernen {
        kennung: String,
    },
    /// Rohr, Einzelwiderstände und Geräte einer Strecke ersetzen.
    Strecke {
        strang: u16,
        strecke: u32,
        angabe: Streckenangabe,
    },
    /// Quelle für den im Leitungsnetz eingetragenen Durchfluss.
    DurchflussBelegen {
        strang: u16,
        entnahme: u32,
        quelle: Quelle,
    },
    /// Mindestfließdruck in Pa.
    Mindestdruck {
        strang: u16,
        entnahme: u32,
        druck: Angabe,
    },
    /// Sanitärobjekt zuordnen oder mit `null` lösen.
    ObjektZuordnen {
        strang: u16,
        entnahme: u32,
        objekt: Option<String>,
    },
    /// Neue Entnahmestelle an der Rückseite eines Sanitärobjekts, gerade
    /// verbunden mit dem Punkt `von`. `hoehe` in m über Fertigfußboden.
    ObjektAnschliessen {
        strang: u16,
        von: u32,
        objekt: String,
        hoehe: f64,
    },
    /// Angaben zu entfernten Strecken und Entnahmestellen löschen.
    Aufraeumen {
        strang: u16,
    },
}

/// Folgen eines Vorgangs vor der Übernahme.
#[derive(Clone, Debug)]
pub(crate) struct Vorschau {
    pub book: Book,
    pub text: String,
}

fn stelle(netze: &BTreeMap<u16, Netz>, strang: u16, id: u32) -> R<&Punkt> {
    netze
        .get(&strang)
        .and_then(|n| n.punkte.get(&id))
        .filter(|p| p.art == Punktart::Entnahme)
        .ok_or_else(|| format!("Entnahmestelle {id} fehlt in Trinkwasser {strang:02}."))
}
fn entnahme(k: &mut Kennwerte, strang: u16, id: u32) -> &mut Entnahmeangabe {
    k.straenge
        .entry(strang)
        .or_default()
        .entnahmen
        .entry(id)
        .or_default()
}
fn objekt(b: &Book, id: &str) -> R<crate::moebel::Sanitaerobjekt> {
    crate::moebel::sanitaerobjekte(b)
        .into_iter()
        .find(|o| o.id == id)
        .ok_or_else(|| "Sanitärobjekt fehlt in der Möblierung.".to_string())
}

impl Vorgang {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Trinkwasservorgang unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, doc: &Doc, alt: &Book) -> R<(Book, String)> {
        let mut book = alt.clone();
        let netze = straenge(doc, alt);
        let netz = |nr: u16| {
            netze
                .get(&nr)
                .ok_or_else(|| format!("Trinkwasser {nr:02} fehlt im Leitungsnetz."))
        };
        let k = &mut book.trinkwasser;
        let text = match self {
            Self::Versorgung {
                strang,
                druck,
                dichte,
            } => {
                netz(*strang)?;
                let s = k.straenge.entry(*strang).or_default();
                s.druck = Some(druck.clone());
                s.dichte = Some(dichte.clone());
                format!("Versorgung für Trinkwasser {strang:02} eingetragen")
            }
            Self::Rohr { kennung, rohr } => {
                k.rohre.insert(kennung.clone(), rohr.clone());
                format!("Rohr {kennung} eingetragen")
            }
            Self::RohrEntfernen { kennung } => {
                if k.rohre.remove(kennung).is_none() {
                    return Err(format!("Rohr {kennung} fehlt."));
                }
                if let Some(id) = k
                    .straenge
                    .values()
                    .flat_map(|s| &s.strecken)
                    .find(|(_, a)| a.rohr.as_ref() == Some(kennung))
                    .map(|(id, _)| *id)
                {
                    return Err(format!("Rohr {kennung} wird in Strecke {id} verwendet."));
                }
                format!("Rohr {kennung} entfernt")
            }
            Self::Strecke {
                strang,
                strecke,
                angabe,
            } => {
                if !netz(*strang)?.strecken.contains_key(strecke) {
                    return Err(format!(
                        "Strecke {strecke} fehlt in Trinkwasser {strang:02}."
                    ));
                }
                let s = k.straenge.entry(*strang).or_default();
                s.strecken.insert(*strecke, angabe.clone());
                format!("Strecke {strecke} eingetragen")
            }
            Self::DurchflussBelegen {
                strang,
                entnahme: id,
                quelle,
            } => {
                let p = stelle(&netze, *strang, *id)?;
                let menge = p.menge.ok_or_else(|| {
                    format!("Entnahmestelle {id} · Durchfluss zuerst im Leitungsnetz eintragen.")
                })?;
                entnahme(k, *strang, *id).durchfluss = Some(Durchflussbeleg {
                    menge,
                    gleichzeitigkeit: p.gleichzeitigkeit,
                    quelle: quelle.clone(),
                });
                format!("Durchfluss an Entnahmestelle {id} belegt")
            }
            Self::Mindestdruck {
                strang,
                entnahme: id,
                druck,
            } => {
                stelle(&netze, *strang, *id)?;
                entnahme(k, *strang, *id).mindestdruck = Some(druck.clone());
                format!("Mindestfließdruck an Entnahmestelle {id} eingetragen")
            }
            Self::ObjektZuordnen {
                strang,
                entnahme: id,
                objekt: o,
            } => {
                let p = stelle(&netze, *strang, *id)?;
                let text = match o {
                    Some(o) => {
                        let o = objekt(alt, o)?;
                        if o.ix != p.geschoss {
                            return Err(format!(
                                "{} und Entnahmestelle {id} liegen in verschiedenen Geschossen.",
                                o.art
                            ));
                        }
                        format!("{} mit Entnahmestelle {id} verbunden", o.art)
                    }
                    None => format!("Zuordnung an Entnahmestelle {id} gelöst"),
                };
                entnahme(k, *strang, *id).objekt = o.clone();
                text
            }
            Self::ObjektAnschliessen {
                strang,
                von,
                objekt: o,
                hoehe,
            } => {
                netz(*strang)?;
                bereich(*hoehe, -10., 10., "Anschlusshöhe in m")?;
                let o = objekt(alt, o)?;
                if objekte::zuordnung(alt, &netze).values().any(|v| *v == o.id) {
                    return Err(format!("{} ist bereits angeschlossen.", o.art));
                }
                let id = book.network.entnahme_anschliessen(
                    alt,
                    *strang,
                    *von,
                    (o.ix, o.anschluss, *hoehe),
                    o.art,
                )?;
                entnahme(k, *strang, id).objekt = Some(o.id.clone());
                format!("{} als Entnahmestelle {id} angeschlossen", o.art)
            }
            Self::Aufraeumen { strang } => {
                let n = netz(*strang)?;
                let s = k.straenge.entry(*strang).or_default();
                let vorher = s.strecken.len() + s.entnahmen.len();
                s.strecken.retain(|id, _| n.strecken.contains_key(id));
                s.entnahmen.retain(|id, _| {
                    n.punkte
                        .get(id)
                        .is_some_and(|p| p.art == Punktart::Entnahme)
                });
                let weg = vorher - s.strecken.len() - s.entnahmen.len();
                if weg == 0 {
                    return Err("Keine überzähligen Angaben.".into());
                }
                format!("{weg} überzählige Angaben entfernt")
            }
        };
        k.revision = k.revision.saturating_add(1);
        k.pruefe()?;
        Ok((book, text))
    }

    /// Mehrere Vorgänge nacheinander anwenden. Der erste Fehler verwirft alle.
    fn alle(liste: &[Self], doc: &Doc, alt: &Book) -> R<(Book, String)> {
        if liste.is_empty() {
            return Err("Kein Trinkwasservorgang.".into());
        }
        let mut book = alt.clone();
        let mut texte = Vec::new();
        for v in liste {
            let (neu, text) = v.anwenden(doc, &book)?;
            book = neu;
            texte.push(text);
        }
        Ok((book, texte.join(" · ")))
    }
}

fn kurzfassung(a: &Auswertung) -> String {
    match a.unguenstigste() {
        Some(z) => format!(
            "Entnahmestelle {} mit {} kPa Reserve{}",
            z.punkt,
            bericht::zahl(z.reserve / 1000., 1),
            if a.offen.is_empty() {
                ""
            } else {
                ", Angaben offen"
            }
        ),
        None => format!("kein Vergleich, {} Angaben offen", a.offen.len()),
    }
}

impl Vorschau {
    /// Vorgänge auf einer Kopie anwenden und die ungünstigste Entnahmestelle
    /// je Strang vorher und nachher nennen.
    pub fn neu(liste: &[Vorgang], doc: &Doc, alt: &Book) -> R<Self> {
        let (book, mut text) = Vorgang::alle(liste, doc, alt)?;
        let vorher = auswerten(doc, alt);
        for n in auswerten(doc, &book) {
            let v = vorher
                .iter()
                .find(|v| v.netz.strang == n.netz.strang)
                .map_or_else(|| "nicht vorhanden".to_string(), kurzfassung);
            let neu = kurzfassung(&n);
            text.push_str(&if v == neu {
                format!("\n{} · unverändert: {neu}", n.netz.name)
            } else {
                format!("\n{} · bisher: {v} · neu: {neu}", n.netz.name)
            });
        }
        Ok(Self { book, text })
    }
}

impl crate::app::Plan {
    /// Folgen zeigen, ohne den Projektstand zu ändern.
    pub(crate) fn trinkwasser_vorschau(&self, liste: &[Vorgang]) -> R<Vorschau> {
        Vorschau::neu(liste, &self.doc, &self.book)
    }
    /// Vorgänge als einen zurücknehmbaren Schritt übernehmen.
    pub(crate) fn trinkwasser_ausfuehren(&mut self, liste: &[Vorgang]) -> R<String> {
        let (book, text) = Vorgang::alle(liste, &self.doc, &self.book)?;
        self.try_commit_all(self.doc.clone(), book, false)?;
        self.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
    /// Eingang für den Agenten: derselbe Vorgang als JSON.
    pub(crate) fn trinkwasser_json(&mut self, text: &str) -> R<String> {
        let v = Vorgang::aus_json(text)?;
        self.trinkwasser_ausfuehren(std::slice::from_ref(&v))
    }
}
