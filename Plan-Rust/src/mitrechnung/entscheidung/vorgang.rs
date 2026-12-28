//! Eine Entscheidung als Vorgang. Oberfläche, Vorschläge und KI-Agent nutzen
//! dieselben Vorgänge und damit dieselben Fachoperationen.
use super::{schritt::zeichnung, zahl, R};
use crate::{
    app::Plan,
    detail::{Basis, Book, Draft},
    kern::{Doc, Item, Kind},
    oeffnung::{Auftrag, Bezug},
    phasen::varianten,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Nur Auskunft. Ohne Angaben geht es um den letzten Schritt, sonst um zwei
    /// Varianten. 0 steht für den aktuellen Entwurf.
    Erklaeren {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        von: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nach: Option<u32>,
    },
    /// Aktuellen Entwurf als Variante ablegen.
    Merken { name: String },
    /// Variante an die Stelle des aktuellen Entwurfs setzen.
    Uebernehmen { variante: u32 },
    /// Breite der Rohbauöffnung in Metern. Die Mitte bleibt stehen.
    Fensterbreite { geschoss: usize, fenster: u32, breite: f64 },
    /// Dicke der Wärmedämmung in Millimetern. Die Wand wird entsprechend dicker.
    Daemmung { geschoss: usize, wand: u32, dicke: f64 },
}

/// Eine Zeile „Merkmal: vorher → nachher“ zu einem Bauteil.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Folge {
    pub bauteil: String,
    pub merkmal: &'static str,
    pub vorher: String,
    pub nachher: String,
}
impl Folge {
    pub fn text(&self) -> String {
        format!("{} · {}: {} → {}", self.bauteil, self.merkmal, self.vorher, self.nachher)
    }
}

fn teil<'a>(doc: &'a Doc, book: &'a Book, ix: usize, id: u32, kind: Kind) -> R<&'a Item> {
    zeichnung(doc, book, ix)
        .and_then(|d| d.items.iter().find(|i| i.id == id && i.kind == kind))
        .ok_or_else(|| {
            let was = if kind == Kind::Wall { "eine Wand" } else { "ein Fenster" };
            format!("In diesem Geschoss gibt es nicht {was} mit der Nummer {id}.")
        })
}
/// Heutige Dämmdicke einer Außenwand in Millimetern.
pub(crate) fn daemmdicke(doc: &Doc, book: &Book, ix: usize, id: u32) -> R<f64> {
    teil(doc, book, ix, id, Kind::Wall)?;
    let plan = zeichnung(doc, book, ix).ok_or("Das Geschoss fehlt.")?;
    let s = book.spec(&Basis::read(plan, id).ok_or("Die Wand fehlt.")?);
    if s.partition() || s.insulation <= 0. {
        return Err(format!("Wand {id} hat keine Wärmedämmung."));
    }
    Ok(s.insulation as f64)
}
fn masse(id: u32, breite: f64) -> Auftrag {
    Auftrag::Masse { id, bezug: Bezug::Rohbau, breite: Some(breite), hoehe: None, bruestung: None }
}
/// Geprüfte Wand mit neuer Dämmdicke. Das Geschoss muss geöffnet sein.
fn gedaemmt(doc: &Doc, book: &Book, wand: u32, dicke: f64) -> R<(Doc, Book)> {
    if !dicke.is_finite() {
        return Err("Die Dämmdicke in Millimetern angeben.".into());
    }
    let mut draft = Draft::new(book, Basis::read(doc, wand).ok_or("Die Wand fehlt.")?);
    draft.spec.insulation = dicke as f32;
    let (d, b) = draft.checked(doc, book)?;
    let neu = b.spec(&Basis::read(&d, wand).ok_or("Die Wand fehlt.")?);
    if (neu.insulation - dicke as f32).abs() > 0.01 {
        return Err("Den Aufbau legt der Wandtyp fest. Bitte dort ändern.".into());
    }
    Ok((d, b))
}

impl Vorgang {
    /// Was sich am Bauteil ändert. Prüft zugleich, ob es das Bauteil gibt.
    pub fn folge(&self, doc: &Doc, book: &Book) -> R<Folge> {
        let ort = |art: &str, id: u32, ix: usize| format!("{art} {id} · {}", book.level_name(ix));
        match self {
            Self::Erklaeren { .. } => Err("Eine Auskunft ändert nichts.".into()),
            Self::Merken { name } => {
                let name = varianten::name_pruefen(book, name)?;
                Ok(Folge {
                    bauteil: "Varianten".into(),
                    merkmal: "Neuer Eintrag",
                    vorher: "aktueller Entwurf".into(),
                    nachher: format!("gemerkt als „{name}“"),
                })
            }
            Self::Uebernehmen { variante } => {
                let v = varianten::variante(book, *variante)?;
                Ok(Folge {
                    bauteil: "Entwurf".into(),
                    merkmal: "Variante",
                    vorher: "aktueller Entwurf, bleibt als Sicherung erhalten".into(),
                    nachher: v.name,
                })
            }
            Self::Fensterbreite { geschoss, fenster, breite } => {
                let i = teil(doc, book, *geschoss, *fenster, Kind::Window)?;
                Ok(Folge {
                    bauteil: ort("Fenster", *fenster, *geschoss),
                    merkmal: "Breite",
                    vorher: zahl::meter(i.a.dist(i.b)),
                    nachher: zahl::meter(*breite),
                })
            }
            Self::Daemmung { geschoss, wand, dicke } => Ok(Folge {
                bauteil: ort("Wand", *wand, *geschoss),
                merkmal: "Dämmung",
                vorher: zahl::mm(daemmdicke(doc, book, *geschoss, *wand)?),
                nachher: zahl::mm(*dicke),
            }),
        }
    }
    /// Geprüftes Modell nach dem Vorgang. Das Projekt bleibt unverändert. Läuft
    /// auch außerhalb der Oberfläche.
    pub fn erproben(&self, doc: &Doc, book: &Book, linked: bool) -> R<(Doc, Book)> {
        let ix = match self {
            Self::Erklaeren { .. } | Self::Merken { .. } => return Ok((doc.clone(), book.clone())),
            Self::Uebernehmen { variante } => {
                let (d, b) = varianten::modell(book, *variante)?;
                let b = varianten::pruefen((doc, book), &d, b)?;
                return Ok((d, b));
            }
            Self::Fensterbreite { geschoss, .. } | Self::Daemmung { geschoss, .. } => *geschoss,
        };
        self.folge(doc, book)?;
        // Die Fachoperationen arbeiten am geöffneten Geschoss.
        let aktiv = book.index();
        let (mut d0, mut b0) = (doc.clone(), book.clone());
        if let Some(h) = &mut b0.house {
            h.switch(&mut d0, ix);
        }
        let (mut d, mut b) = match self {
            Self::Daemmung { wand, dicke, .. } => gedaemmt(&d0, &b0, *wand, *dicke)?,
            Self::Fensterbreite { fenster, breite, .. } => {
                let (d, o, _, _) = masse(*fenster, *breite).anwenden(&d0, &b0.oeffnungen, linked)?;
                let mut b = b0.clone();
                b.oeffnungen = o;
                b.sync(&d);
                (d, b)
            }
            _ => unreachable!("oben behandelt"),
        };
        if let Some(h) = &b.house {
            h.check(&d)?;
        }
        crate::bindungen::follow(&d0, &b0, &mut d, &mut b)?;
        let mut b = varianten::pruefen((&d0, &b0), &d, b)?;
        if let Some(h) = &mut b.house {
            h.switch(&mut d, aktiv);
        }
        Ok((d, b))
    }
}

impl Plan {
    /// Führt eine Entscheidung als einen Schritt im Verlauf aus.
    pub(crate) fn entscheidung_ausfuehren(&mut self, v: &Vorgang) -> R<String> {
        let folge = v.folge(&self.doc, &self.book)?;
        match v {
            Vorgang::Erklaeren { .. } => Err("Eine Auskunft ändert nichts.".into()),
            Vorgang::Merken { name } => {
                self.variante_merken(name)?;
                Ok(format!("Variante „{}“ gemerkt", name.trim()))
            }
            Vorgang::Uebernehmen { variante } => {
                let name = self.variante_uebernehmen(*variante)?;
                Ok(format!("Variante „{name}“ übernommen"))
            }
            Vorgang::Fensterbreite { geschoss, .. } | Vorgang::Daemmung { geschoss, .. } => {
                let aktiv = self.book.index();
                if *geschoss != aktiv && !self.switch_floor(*geschoss) {
                    return Err("Vor dem Geschosswechsel die laufende Bearbeitung abschließen.".into());
                }
                let r = match v {
                    Vorgang::Fensterbreite { fenster, breite, .. } => {
                        masse(*fenster, *breite).ausfuehren(self).map(|_| ())
                    }
                    Vorgang::Daemmung { wand, dicke, .. } => gedaemmt(&self.doc, &self.book, *wand, *dicke)
                        .and_then(|(d, b)| self.try_commit_all(d, b, false)),
                    _ => unreachable!("oben behandelt"),
                };
                if r.is_err() && *geschoss != aktiv {
                    self.switch_floor(aktiv);
                }
                r.map(|_| folge.text())
            }
        }
    }
}
