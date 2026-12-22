//! Gemeinsame Fachoperation für Bestand und Schäden. Inspektor und Agent
//! übergeben denselben Vorgang, auch als JSON mit `"vorgang"`. Mehrere
//! Vorgänge werden vollständig gegen das Modell geprüft und landen als ein
//! Schritt in der Projektgeschichte.
use super::*;
use crate::baukoerper::wandform::Profile;
use crate::detail::Book;
use crate::kern::Doc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Neuer Befund für eine Wand aus dem aktuellen Modell. Ein vorhandener
    /// Befund derselben Wand wird durch die neue Aufnahme ersetzt. Die
    /// gemessene Neigung geht in die Wandform des Modells.
    Aufnehmen {
        wand: u32,
        #[serde(default)]
        messpunkte: Vec<Messpunkt>,
        #[serde(default)]
        nischen: Vec<Nische>,
        quelle: Quelle,
    },
    /// Weiterer Messpunkt. Neigung und Versatz werden neu ausgeglichen.
    Messpunkt { wand: u32, punkt: Messpunkt },
    Nische { wand: u32, nische: Nische },
    NischeEntfernen { wand: u32, nummer: usize },
    /// Gemessene Neigung wieder in die Wandform des Modells übernehmen.
    InsModell { wand: u32 },
    /// Neubauvariante: Wandform des Modells lotrecht. Der Befund bleibt.
    Begradigen { wand: u32 },
    BefundEntfernen { wand: u32 },
    SchadenErfassen {
        wand: u32,
        station: f64,
        hoehe: f64,
        seite: Seite,
        kategorie: Kategorie,
        quelle: Quelle,
        #[serde(default)]
        notiz: String,
    },
    SchadenStand { schaden: u32, stand: Stand, datum: String },
    SchadenKategorie { schaden: u32, kategorie: Kategorie },
    SchadenEntfernen { schaden: u32 },
}

fn modellwand<'a>(doc: &'a Doc, book: &'a Book, wand: u32) -> R<(&'a Item, Vec<Item>)> {
    let d = book.plan(doc, wand);
    let w = d
        .items
        .iter()
        .find(|i| i.id == wand && i.kind == Kind::Wall)
        .ok_or_else(|| format!("Wand #{wand} fehlt im Modell."))?;
    let o = d
        .items
        .iter()
        .filter(|i| i.host == wand && i.kind.is_opening())
        .cloned()
        .collect();
    Ok((w, o))
}

/// Neigung der Modellwand setzen oder lösen, ohne andere Formangaben zu ändern.
fn neigung_setzen(doc: &Doc, book: &mut Book, wand: u32, neigung: f64) -> R<()> {
    let (item, _) = modellwand(doc, book, wand)?;
    let mut p = book
        .volumes
        .forms
        .0
        .get(&wand)
        .cloned()
        .unwrap_or_else(|| Profile::from_wall(item, book));
    p.lean = neigung;
    if p.schlicht() {
        book.volumes.forms.0.remove(&wand);
    } else {
        book.volumes.forms.0.insert(wand, p);
    }
    book.volumes.forms.verify(doc, book)
}

fn befund_mut(book: &mut Book, wand: u32) -> R<&mut Wandbefund> {
    book.bestand
        .waende
        .get_mut(&wand)
        .ok_or_else(|| format!("Für Wand #{wand} gibt es noch keinen Befund."))
}

impl Vorgang {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Bestandsvorgang unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, doc: &Doc, alt: &Book) -> R<(Book, String)> {
        let mut book = alt.clone();
        let text = match self {
            Self::Aufnehmen { wand, messpunkte, nischen, quelle } => {
                let (item, oeffnungen) = modellwand(doc, alt, *wand)?;
                let b = Wandbefund::aus_messung(
                    item.clone(),
                    oeffnungen,
                    alt.level(*wand),
                    messpunkte.clone(),
                    nischen.clone(),
                    quelle.clone(),
                )?;
                let neigung = b.neigung;
                let text = format!(
                    "Wand #{wand} · Befund aus {} · Neigung {:+.1} mm/m · {} Nischen",
                    quelle.text(),
                    neigung * 1000.,
                    b.nischen.len()
                );
                book.bestand.waende.insert(*wand, b);
                neigung_setzen(doc, &mut book, *wand, neigung)?;
                text
            }
            Self::Messpunkt { wand, punkt } => {
                let b = befund_mut(&mut book, *wand)?;
                let mut punkte = b.messpunkte.clone();
                punkte.push(*punkt);
                let neu = Wandbefund::aus_messung(
                    b.wand.clone(),
                    b.oeffnungen.clone(),
                    b.ebene,
                    punkte,
                    b.nischen.clone(),
                    b.quelle.clone(),
                )?;
                let text = format!(
                    "Wand #{wand} · Messpunkt ergänzt · Neigung {:+.1} mm/m",
                    neu.neigung * 1000.
                );
                *b = neu;
                text
            }
            Self::Nische { wand, nische } => {
                let b = befund_mut(&mut book, *wand)?;
                b.nischen.push(*nische);
                b.schnitt()?;
                format!("Wand #{wand} · Nische {} mm tief ergänzt", (nische.tiefe * 1000.).round())
            }
            Self::NischeEntfernen { wand, nummer } => {
                let b = befund_mut(&mut book, *wand)?;
                if *nummer >= b.nischen.len() {
                    return Err(format!("Wand #{wand} · Nische {} gibt es nicht.", nummer + 1));
                }
                b.nischen.remove(*nummer);
                format!("Wand #{wand} · Nische {} entfernt", nummer + 1)
            }
            Self::InsModell { wand } => {
                let b = alt
                    .bestand
                    .befund(*wand)
                    .ok_or_else(|| format!("Für Wand #{wand} gibt es noch keinen Befund."))?;
                neigung_setzen(doc, &mut book, *wand, b.neigung)?;
                format!("Wand #{wand} · Bestandsneigung {:+.1} mm/m im Modell", b.neigung * 1000.)
            }
            Self::Begradigen { wand } => {
                neigung_setzen(doc, &mut book, *wand, 0.)?;
                format!("Wand #{wand} · Neubauvariante lotrecht, Befund unverändert")
            }
            Self::BefundEntfernen { wand } => {
                book.bestand
                    .waende
                    .remove(wand)
                    .ok_or_else(|| format!("Für Wand #{wand} gibt es keinen Befund."))?;
                format!("Wand #{wand} · Befund entfernt")
            }
            Self::SchadenErfassen { wand, station, hoehe, seite, kategorie, quelle, notiz } => {
                let (ebene, laenge, hoehe_max, punkt) = match alt.bestand.befund(*wand) {
                    Some(b) => {
                        let s = b.schnitt()?;
                        let u = s.flaeche(*station, *seite, *hoehe);
                        (b.ebene, s.laenge(), b.wand.height, s.punkt(*station, u))
                    }
                    None => {
                        let (w, _) = modellwand(doc, alt, *wand)?;
                        let l = w.a.dist(w.b);
                        let d = (w.b - w.a) * (1. / l.max(1e-9));
                        let n = Pt::new(-d.y, d.x) * ((seite.q() - 0.5) * w.thick);
                        (alt.level(*wand), l, w.height, w.a + d * *station + n)
                    }
                };
                if !(station.is_finite() && hoehe.is_finite())
                    || *station < 0.
                    || *station > laenge + 1e-6
                    || *hoehe < 0.
                    || *hoehe > hoehe_max + 1e-6
                {
                    return Err(format!("Wand #{wand} · Der Schadensort liegt außerhalb der Wand."));
                }
                let id = book.bestand.naechste_id();
                let s = Schaden {
                    id,
                    ort: Ort {
                        bauteil: *wand,
                        ebene,
                        station: *station,
                        hoehe: *hoehe,
                        seite: *seite,
                        punkt,
                    },
                    kategorie: *kategorie,
                    quelle: quelle.clone(),
                    stand: Stand::Erfasst,
                    notiz: notiz.trim().to_owned(),
                    geaendert: quelle.datum.clone(),
                };
                let text = format!("S{id} {} erfasst · {}", kategorie.titel(), s.ort_text());
                book.bestand.schaeden.insert(id, s);
                text
            }
            Self::SchadenStand { schaden, stand, datum } => {
                let s = book
                    .bestand
                    .schaeden
                    .get_mut(schaden)
                    .ok_or_else(|| format!("Schaden {schaden} gibt es nicht."))?;
                if s.stand == *stand {
                    return Err(format!("S{schaden} ist bereits {}.", stand.titel()));
                }
                s.stand = *stand;
                s.geaendert = datum.clone();
                format!("S{schaden} · {}", stand.titel())
            }
            Self::SchadenKategorie { schaden, kategorie } => {
                let s = book
                    .bestand
                    .schaeden
                    .get_mut(schaden)
                    .ok_or_else(|| format!("Schaden {schaden} gibt es nicht."))?;
                s.kategorie = *kategorie;
                format!("S{schaden} · {}", kategorie.titel())
            }
            Self::SchadenEntfernen { schaden } => {
                book.bestand
                    .schaeden
                    .remove(schaden)
                    .ok_or_else(|| format!("Schaden {schaden} gibt es nicht."))?;
                format!("S{schaden} entfernt")
            }
        };
        if book == *alt {
            return Err("Der Bestand ist unverändert.".into());
        }
        book.bestand
            .pruefe(book.house.as_ref().map_or(1, |h| h.levels.len()))?;
        Ok((book, text))
    }
}

impl crate::app::Plan {
    /// Mehrere Vorgänge als ein Schritt. Scheitert einer, bleibt alles.
    pub(crate) fn bestand_ausfuehren(&mut self, liste: &[Vorgang]) -> R<String> {
        if liste.is_empty() {
            return Err("Kein Bestandsvorgang.".into());
        }
        let mut book = self.book.clone();
        let mut texte = Vec::new();
        for v in liste {
            let (neu, text) = v.anwenden(&self.doc, &book)?;
            book = neu;
            texte.push(text);
        }
        self.try_commit_all(self.doc.clone(), book, false)?;
        let text = texte.join(" · ");
        self.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
    /// Eingang für den Agenten: derselbe Vorgang als JSON.
    pub(crate) fn bestand_json(&mut self, text: &str) -> R<String> {
        let v = Vorgang::aus_json(text)?;
        self.bestand_ausfuehren(std::slice::from_ref(&v))
    }
}
