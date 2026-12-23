//! Gemeinsame Fachoperation für Fassaden. Dialog und Agent senden denselben
//! Auftrag. Er wird am Gebäudemodell vollständig ausgewertet, bevor der
//! Projektstand wechselt, und landet als ein Schritt im Verlauf.
use super::{raster, typ, Aufbau, Ausrichtung, Fassade, Fassaden, Hoehenbezug, R};
use crate::detail::Book;
use crate::kern::{Doc, Kind};
use crate::oeffnung::Wandseite;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub enum Auftrag {
    /// Neue Fassade vor einer Wand mit einem Typ aus [`super::typen`]. Ohne
    /// Seite gilt die Wandseite ohne Raum.
    Anlegen {
        wand: u32,
        typ: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seite: Option<Wandseite>,
    },
    /// Anderer Typ. Raster und Ränder bleiben.
    Typ {
        fassade: u32,
        typ: String,
    },
    /// Fugen und Unterkonstruktion oder Pfosten und Riegel dieser Fassade.
    Aufbau {
        fassade: u32,
        aufbau: Aufbau,
        dicke: f64,
        wandabstand: f64,
    },
    /// Andere Bezugswand oder Seite.
    Bezug {
        fassade: u32,
        wand: u32,
        seite: Wandseite,
    },
    Geschosse {
        fassade: u32,
        geschosse: usize,
    },
    Raster {
        fassade: u32,
        raster: [f64; 2],
        ausrichtung: Ausrichtung,
        hoehenbezug: Hoehenbezug,
    },
    /// Unterkante, Zugaben an den Rändern und Fuge an Öffnungen.
    Raender {
        fassade: u32,
        sockel: f64,
        oben: f64,
        ueberstand: [f64; 2],
        anschluss: f64,
    },
    Entfernen {
        fassade: u32,
    },
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Fassadenauftrag unlesbar: {e}"))
    }

    /// Aufträge, die `alt` in `neu` überführen. Damit übernimmt das Fenster
    /// einen ganzen Entwurf als einen Schritt.
    pub fn unterschied(alt: &Fassade, neu: &Fassade) -> Vec<Self> {
        let fassade = alt.id;
        let mut out = Vec::new();
        let mut typ_alt = alt.typ.clone();
        if alt.typ.id != neu.typ.id {
            out.push(Self::Typ { fassade, typ: neu.typ.id.clone() });
            if let Some(t) = typ(&neu.typ.id) {
                typ_alt = t.clone();
            }
        }
        if typ_alt.aufbau != neu.typ.aufbau || typ_alt.dicke != neu.typ.dicke || typ_alt.wandabstand != neu.typ.wandabstand {
            out.push(Self::Aufbau {
                fassade,
                aufbau: neu.typ.aufbau.clone(),
                dicke: neu.typ.dicke,
                wandabstand: neu.typ.wandabstand,
            });
        }
        if (alt.wand, alt.seite) != (neu.wand, neu.seite) {
            out.push(Self::Bezug { fassade, wand: neu.wand, seite: neu.seite });
        }
        if alt.geschosse != neu.geschosse {
            out.push(Self::Geschosse { fassade, geschosse: neu.geschosse });
        }
        if (alt.raster, alt.ausrichtung, alt.hoehenbezug) != (neu.raster, neu.ausrichtung, neu.hoehenbezug) {
            out.push(Self::Raster { fassade, raster: neu.raster, ausrichtung: neu.ausrichtung, hoehenbezug: neu.hoehenbezug });
        }
        if (alt.sockel, alt.oben, alt.ueberstand, alt.anschluss) != (neu.sockel, neu.oben, neu.ueberstand, neu.anschluss) {
            out.push(Self::Raender {
                fassade,
                sockel: neu.sockel,
                oben: neu.oben,
                ueberstand: neu.ueberstand,
                anschluss: neu.anschluss,
            });
        }
        out
    }

    /// Neuer Stand ohne Auswertung am Modell.
    fn schritt(&self, doc: &Doc, book: &Book, alle: &mut Fassaden) -> R<(Option<u32>, String)> {
        let id = match self {
            Self::Anlegen { wand, typ: t, seite } => {
                let t = typ(t).ok_or_else(|| format!("Fassadentyp {t} unbekannt."))?;
                let id = alle.naechste_id();
                let f = Fassade::neu(id, t, *wand, seite.unwrap_or(aussenseite(doc, book, *wand)?));
                let text = format!("{} vor Wand {wand} angelegt · {}", f.name(), t.titel());
                alle.liste.insert(id, f);
                return Ok((Some(id), text));
            }
            Self::Entfernen { fassade } => {
                let f = alle.liste.remove(fassade).ok_or_else(|| format!("Fassade {fassade} gibt es nicht."))?;
                return Ok((None, format!("{} entfernt", f.name())));
            }
            Self::Typ { fassade, .. }
            | Self::Aufbau { fassade, .. }
            | Self::Bezug { fassade, .. }
            | Self::Geschosse { fassade, .. }
            | Self::Raster { fassade, .. }
            | Self::Raender { fassade, .. } => *fassade,
        };
        let f = alle.liste.get_mut(&id).ok_or_else(|| format!("Fassade {id} gibt es nicht."))?;
        let text = match self {
            Self::Typ { typ: t, .. } => {
                f.typ = typ(t).ok_or_else(|| format!("Fassadentyp {t} unbekannt."))?.clone();
                format!("Typ {}", f.typ.titel())
            }
            Self::Aufbau { aufbau, dicke, wandabstand, .. } => {
                if aufbau.pfosten_riegel() != f.typ.aufbau.pfosten_riegel() {
                    return Err("Die Bauart wechselt nur über den Fassadentyp.".into());
                }
                f.typ.aufbau = aufbau.clone();
                f.typ.dicke = *dicke;
                f.typ.wandabstand = *wandabstand;
                "Aufbau geändert".into()
            }
            Self::Bezug { wand, seite, .. } => {
                f.wand = *wand;
                f.seite = *seite;
                format!("Bezugswand {wand}")
            }
            Self::Geschosse { geschosse, .. } => {
                f.geschosse = *geschosse;
                if *geschosse == 1 {
                    "ein Geschoss".into()
                } else {
                    format!("{geschosse} Geschosse")
                }
            }
            Self::Raster { raster, ausrichtung, hoehenbezug, .. } => {
                f.raster = *raster;
                f.ausrichtung = *ausrichtung;
                f.hoehenbezug = *hoehenbezug;
                let mm = |v: f64| super::ansicht::komma(v * 1000., 0);
                format!("Raster {} × {} mm, {}", mm(raster[0]), mm(raster[1]), ausrichtung.label())
            }
            Self::Raender { sockel, oben, ueberstand, anschluss, .. } => {
                f.sockel = *sockel;
                f.oben = *oben;
                f.ueberstand = *ueberstand;
                f.anschluss = *anschluss;
                "Ränder geändert".into()
            }
            Self::Anlegen { .. } | Self::Entfernen { .. } => String::new(),
        };
        Ok((Some(id), format!("{} · {text}", f.name())))
    }

    /// Reine Fachoperation ohne Seiteneffekt. Liefert neuen Stand und Meldung.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Fassaden, String)> {
        Self::anwenden_alle(std::slice::from_ref(self), doc, book)
    }

    /// Mehrere Aufträge nacheinander. Geprüft wird der Endstand, damit ein
    /// Typwechsel mit neuem Raster keinen gültigen Zwischenstand braucht.
    pub fn anwenden_alle(liste: &[Self], doc: &Doc, book: &Book) -> R<(Fassaden, String)> {
        let mut neu = book.fassaden.clone();
        let mut betroffen = std::collections::BTreeSet::new();
        let mut texte = Vec::new();
        for a in liste {
            let (id, text) = a.schritt(doc, book, &mut neu).map_err(|e| format!("{e} Keine Änderung."))?;
            betroffen.extend(id);
            texte.push(text);
        }
        for f in betroffen.iter().filter_map(|id| neu.get(*id)) {
            raster::berechnen(doc, book, f).map_err(|e| format!("{}: {e} Keine Änderung.", f.name()))?;
        }
        neu.pruefe().map_err(|e| format!("{e} Keine Änderung."))?;
        Ok((neu, texte.join(" · ")))
    }

    /// Übernimmt den Auftrag in das Projekt als ein zurücknehmbarer Schritt.
    pub fn ausfuehren(&self, p: &mut crate::app::Plan) -> R<String> {
        Self::ausfuehren_alle(std::slice::from_ref(self), p)
    }

    /// Mehrere Aufträge als ein Schritt. Scheitert einer, bleibt alles.
    pub fn ausfuehren_alle(liste: &[Self], p: &mut crate::app::Plan) -> R<String> {
        let (neu, text) = Self::anwenden_alle(liste, &p.doc, &p.book)?;
        let mut book = p.book.clone();
        book.fassaden = neu;
        p.install_ready(p.doc.clone(), book, false);
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}

/// Außenseite der Bezugswand in ihrem Geschoss.
pub(crate) fn aussenseite(doc: &Doc, book: &Book, wand: u32) -> R<Wandseite> {
    let d = book.plan(doc, wand);
    let w = d.items.iter().find(|i| i.id == wand && i.kind == Kind::Wall).ok_or_else(|| format!("Wand {wand} gibt es nicht."))?;
    Ok(crate::oeffnung::aussenseite(d, w, (w.a + w.b) * 0.5))
}
