//! Gemeinsame Fachoperation für Tragangaben. Eigenschaften, Liste und Agent
//! übergeben denselben Auftrag, auch als JSON mit `"auftrag"`.
use super::bauteile::{bauteile, Bauteil, Ziel};
use super::{titel, Angabe, Tragangaben, R};
use crate::app::{Plan, Tool};
use crate::detail::Book;
use crate::kern::Doc;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Bauteile mit Quelle und Stand als tragend oder nicht tragend eintragen.
    Angeben {
        teile: Vec<String>,
        tragend: bool,
        quelle: String,
        stand: String,
    },
    /// Angabe zurücknehmen. Die Bauteile sind danach ungeklärt.
    Loesen { teile: Vec<String> },
}

/// Anzahl der Bauteile je Zustand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Zahlen {
    pub tragend: usize,
    pub nicht: usize,
    pub offen: usize,
}
impl Zahlen {
    pub fn aus(teile: &[Bauteil], angaben: &Tragangaben) -> Self {
        let mut z = Self::default();
        for t in teile {
            match angaben.zu(&t.key) {
                Some(a) if a.tragend => z.tragend += 1,
                Some(_) => z.nicht += 1,
                None => z.offen += 1,
            }
        }
        z
    }
    pub fn text(self) -> String {
        format!(
            "{} ungeklärt · {} tragend · {} nicht tragend",
            self.offen, self.tragend, self.nicht
        )
    }
}

/// Vorher und nachher, ohne das Projekt zu ändern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Vorschau {
    pub vorher: Zahlen,
    pub nachher: Zahlen,
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag nicht lesbar: {e}"))
    }

    fn teile(&self) -> &[String] {
        match self {
            Self::Angeben { teile, .. } | Self::Loesen { teile } => teile,
        }
    }

    /// Reine Fachoperation ohne Seiteneffekt. Liefert neuen Stand und Meldung.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Tragangaben, String)> {
        self.auf(&bauteile(doc, book), &book.tragangaben)
    }

    fn auf(&self, da: &[Bauteil], alt: &Tragangaben) -> R<(Tragangaben, String)> {
        let kennungen: BTreeSet<&str> = da.iter().map(|t| t.key.as_str()).collect();
        let gewaehlt: BTreeSet<&str> = self.teile().iter().map(String::as_str).collect();
        if gewaehlt.is_empty() {
            return Err("Mindestens ein Bauteil wählen.".into());
        }
        if let Some(k) = gewaehlt.iter().find(|k| !kennungen.contains(*k)) {
            return Err(format!("Das Bauteil {k} gibt es nicht."));
        }
        let mut neu = alt.clone();
        let wort = match self {
            Self::Angeben {
                tragend,
                quelle,
                stand,
                ..
            } => {
                let angabe = Angabe {
                    tragend: *tragend,
                    quelle: quelle.trim().into(),
                    stand: stand.trim().into(),
                };
                angabe.pruefe()?;
                for k in &gewaehlt {
                    neu.liste.insert((*k).to_owned(), angabe.clone());
                }
                titel(Some(&angabe))
            }
            Self::Loesen { .. } => {
                for k in &gewaehlt {
                    neu.liste.remove(*k);
                }
                titel(None)
            }
        };
        if neu == *alt {
            return Err("Der Auftrag ändert nichts.".into());
        }
        // Angaben zu Bauteilen, die es nicht mehr gibt, enden spätestens hier.
        neu.liste.retain(|k, _| kennungen.contains(k.as_str()));
        neu.pruefe()?;
        let text = match gewaehlt.len() {
            1 => format!("1 Bauteil als {wort} eingetragen"),
            n => format!("{n} Bauteile als {wort} eingetragen"),
        };
        Ok((neu, text))
    }

    pub(super) fn vorschau(&self, da: &[Bauteil], alt: &Tragangaben) -> R<Vorschau> {
        let (neu, _) = self.auf(da, alt)?;
        Ok(Vorschau {
            vorher: Zahlen::aus(da, alt),
            nachher: Zahlen::aus(da, &neu),
        })
    }

    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let (neu, text) = self.anwenden(&p.doc, &p.book)?;
        let mut book = p.book.clone();
        book.tragangaben = neu;
        p.try_commit_all(p.doc.clone(), book, false)?;
        Ok(text)
    }
}

impl Plan {
    /// Auftrag aus den Eigenschaften ausführen und das Ergebnis melden.
    pub(crate) fn tragangabe_auftrag(&mut self, a: &Auftrag) {
        match a.ausfuehren(self) {
            Ok(t) => self.note(format!("{t}. Strg+Z nimmt es zurück."), false),
            Err(e) => self.note(e, true),
        }
    }

    /// Eingang für den Agenten: derselbe Auftrag als JSON.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn tragangabe_json(&mut self, text: &str) -> R<String> {
        Auftrag::aus_json(text)?.ausfuehren(self)
    }

    /// Wechselt in das Geschoss, wählt das Bauteil und rückt es in die Mitte.
    pub(crate) fn tragangabe_zeigen(&mut self, key: &str) -> R<()> {
        let t = bauteile(&self.doc, &self.book)
            .into_iter()
            .find(|t| t.key == key)
            .ok_or("Das Bauteil gibt es nicht mehr.")?;
        if self.group_active()
            || self.bau.inputs.is_some()
            || self.proposal.is_some()
            || self.job.is_some()
        {
            return Err("Vor dem Sprung die aktuelle Bearbeitung abschließen.".into());
        }
        if let Ziel::Wand(id)=t.ziel {
            if !self.objekt_zeigen(t.ebene,Some(id),true){
                return Err("Die Wand lässt sich gerade nicht auswählen.".into());
            }
        }
        if self.book.index() != t.ebene && !self.switch_floor(t.ebene) {
            return Err("Das Geschoss lässt sich gerade nicht wechseln.".into());
        }
        self.tool(Tool::Select);
        self.ng.agenda = false;
        self.perspective = false;
        self.select(match t.ziel {
            Ziel::Wand(id) => Some(id),
            _ => None,
        });
        self.stuetze.gewaehlt = None;
        self.decke.gewaehlt = None;
        // Bei Stützen, Trägern und Decken steht die Angabe im eigenen
        // Fenster, bei Wänden in den Eigenschaften neben dem Grundriss.
        match t.ziel {
            Ziel::Stab(teil) => {
                self.stuetze.gewaehlt = Some(teil);
                self.stuetze.fenster = true;
            }
            Ziel::Decke(id) => {
                self.decke.gewaehlt = Some(id);
                self.decke.fenster = true;
            }
            Ziel::Wand(_) | Ziel::Ort => {}
        }
        self.workspace.plan_rect = None;
        self.tragwerkslauf.auswahl=key.to_owned();
        self.center = t.ort;
        self.scale = self.scale.clamp(45., 170.);
        self.fit = false;
        Ok(())
    }
}
