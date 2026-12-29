//! Gemeinsame Fachoperation für Decken. Dialog und Agent senden denselben
//! Auftrag. Er wird vollständig geprüft, bevor der Projektstand wechselt, und
//! landet als ein Schritt im Verlauf (Strg+Z).
use super::{deckentyp, Decke, Decken, Gefaelle, Oeffnung, Rand, Randart, R};
use crate::kern::Pt;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub enum Auftrag {
    /// Neue Decke mit einem Typ aus [`super::deckentypen`].
    Anlegen {
        ebene: usize,
        typ: String,
        kontur: Vec<Pt>,
        unterkante: f64,
    },
    /// Typwechsel. Gefälle, Ränder und Schichtwahl folgen Rolle und Reihenfolge.
    Typ { decke: u32, typ: String },
    Kontur { decke: u32, kontur: Vec<Pt> },
    /// BIM-11: Neue Unterkante, etwa wenn ein Teilgeschoss seine Höhe ändert.
    Hoehe { decke: u32, unterkante: f64 },
    /// Setzt oder entfernt (`gefaelle = None`) das Gefälle einer Schicht.
    Gefaelle {
        decke: u32,
        schicht: usize,
        gefaelle: Option<Gefaelle>,
    },
    /// Neue oder geänderte Öffnung, erkannt an der Nummer. Nummer 0 vergibt
    /// die nächste freie.
    Oeffnung { decke: u32, oeffnung: Oeffnung },
    OeffnungEntfernen { decke: u32, id: u32 },
    /// Setzt einen Randanschluss. Bündig entfernt ihn.
    Rand { decke: u32, rand: Rand },
    Entfernen { decke: u32 },
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Deckenauftrag unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt. Liefert neuen Stand und Meldung.
    pub fn anwenden(&self, alt: &Decken) -> R<(Decken, String)> {
        let mut neu = alt.clone();
        let decke = |n: &mut Decken, id: u32| -> R<Decke> {
            n.liste
                .remove(&id)
                .ok_or_else(|| format!("Decke D-{id:02} gibt es nicht."))
        };
        let (d, text) = match self {
            Self::Anlegen {
                ebene,
                typ,
                kontur,
                unterkante,
            } => {
                let t = deckentyp(typ).ok_or_else(|| format!("Deckentyp {typ} unbekannt."))?;
                let id = neu.naechste_id();
                let d = Decke {
                    id,
                    ebene: *ebene,
                    typ: t.clone(),
                    kontur: kontur.clone(),
                    unterkante: *unterkante,
                    gefaelle: vec![],
                    oeffnungen: vec![],
                    raender: vec![],
                };
                let text = format!("Decke D-{id:02} angelegt · {}", t.titel());
                (Some(d), text)
            }
            Self::Typ { decke: id, typ } => {
                let t = deckentyp(typ).ok_or_else(|| format!("Deckentyp {typ} unbekannt."))?;
                let mut d = decke(&mut neu, *id)?;
                let weg = d.typ_wechseln(t.clone());
                let mut text = format!("Decke D-{id:02} · Typ {}", t.titel());
                if !weg.is_empty() {
                    text.push_str(&format!(" · entfallen: {}", weg.join(", ")));
                }
                (Some(d), text)
            }
            Self::Kontur { decke: id, kontur } => {
                let mut d = decke(&mut neu, *id)?;
                if kontur.len() != d.kontur.len() && !d.raender.is_empty() {
                    return Err("Die Eckenzahl ändert sich. Zuerst die Randanschlüsse lösen.".into());
                }
                d.kontur = kontur.clone();
                (Some(d), format!("Decke D-{id:02} · Kontur geändert"))
            }
            // BIM-11
            Self::Hoehe { decke: id, unterkante } => {
                let mut d = decke(&mut neu, *id)?;
                d.unterkante = *unterkante;
                let text = format!("Decke D-{id:02} · Unterkante {unterkante:+.3} m").replace('.', ",");
                (Some(d), text)
            }
            Self::Gefaelle {
                decke: id,
                schicht,
                gefaelle,
            } => {
                let mut d = decke(&mut neu, *id)?;
                d.gefaelle.retain(|g| g.schicht != *schicht);
                let label = d
                    .typ
                    .schichten
                    .get(*schicht)
                    .map_or("Schicht", |s| s.rolle.label());
                let text = match gefaelle {
                    Some(g) => {
                        let mut g = g.clone();
                        g.schicht = *schicht;
                        let text = format!(
                            "Decke D-{id:02} · {label} mit {:.1} % Gefälle",
                            g.neigung * 100.
                        );
                        d.gefaelle.push(g);
                        text
                    }
                    None => format!("Decke D-{id:02} · {label} ohne Gefälle"),
                };
                d.gefaelle.sort_by_key(|g| g.schicht);
                (Some(d), text)
            }
            Self::Oeffnung { decke: id, oeffnung } => {
                let mut d = decke(&mut neu, *id)?;
                let mut o = oeffnung.clone();
                if o.id == 0 {
                    o.id = d.oeffnungen.iter().map(|o| o.id).max().unwrap_or(0) + 1;
                }
                if o.name.trim().is_empty() {
                    o.name = format!("Ö-{}", o.id);
                }
                let wirkung = o.schichten.as_ref().map_or("alle Schichten".into(), |l| {
                    format!("{} Schicht(en)", l.len())
                });
                let text = format!("Decke D-{id:02} · Öffnung {} · {wirkung}", o.name);
                match d.oeffnungen.iter_mut().find(|v| v.id == o.id) {
                    Some(v) => *v = o,
                    None => d.oeffnungen.push(o),
                }
                (Some(d), text)
            }
            Self::OeffnungEntfernen { decke: id, id: o } => {
                let mut d = decke(&mut neu, *id)?;
                let n = d.oeffnungen.len();
                d.oeffnungen.retain(|v| v.id != *o);
                if n == d.oeffnungen.len() {
                    return Err(format!("Öffnung {o} gibt es nicht."));
                }
                (Some(d), format!("Decke D-{id:02} · Öffnung {o} geschlossen"))
            }
            Self::Rand { decke: id, rand } => {
                let mut d = decke(&mut neu, *id)?;
                d.raender
                    .retain(|r| !(r.kante == rand.kante && r.schicht == rand.schicht));
                if rand.art != Randart::Buendig {
                    d.raender.push(rand.clone());
                    d.raender.sort_by_key(|r| (r.kante, r.schicht));
                }
                let label = d
                    .typ
                    .schichten
                    .get(rand.schicht)
                    .map_or("Schicht", |s| s.rolle.label());
                let text = format!(
                    "Decke D-{id:02} · {label} an Kante {} · {}",
                    rand.kante + 1,
                    match rand.art {
                        Randart::Buendig => "bündig".to_string(),
                        Randart::Ruecksprung { abstand } => format!("{:.0} mm Rücksprung", abstand * 1000.),
                        Randart::Randstreifen { dicke } => format!("{:.0} mm Randstreifen", dicke * 1000.),
                        Randart::Ueberstand { mass } => format!("{:.0} mm Überstand", mass * 1000.),
                    }
                );
                (Some(d), text)
            }
            Self::Entfernen { decke: id } => {
                decke(&mut neu, *id)?;
                (None, format!("Decke D-{id:02} entfernt"))
            }
        };
        if let Some(d) = d {
            d.pruefe()
                .map_err(|e| format!("Decke D-{:02}: {e} Keine Änderung.", d.id))?;
            neu.liste.insert(d.id, d);
        }
        Ok((neu, text))
    }

    /// Übernimmt den Auftrag in das Projekt als ein zurücknehmbarer Schritt.
    pub fn ausfuehren(&self, p: &mut crate::app::Plan) -> R<String> {
        let (mut decken, text) = self.anwenden(&p.book.decken)?;
        // BIM-11: Lufträume und Teilgeschosse schneiden auch neue und geänderte Decken aus.
        p.book.teilebenen.abgleichen_soweit(&mut decken);
        crate::schornstein::oeffnung::decken_oeffnen(&p.book, &mut decken); // BIM-37
        crate::durchbruch::decken_oeffnen(&p.book, &mut decken); // KOD-06
        let mut book = p.book.clone();
        book.decken = decken;
        p.install_ready(p.doc.clone(), book, false);
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
