//! Gemeinsame Fachoperation für Teilgeschosse, Lufträume und Rücksprünge.
//! Zeichenwerkzeug, Projektbrowser, Rechtsklickmenü und Agent senden
//! denselben Auftrag. Er wird vollständig geprüft, bevor der Projektstand
//! wechselt. Halbebene, ihr Boden und alle Deckenausschnitte landen als ein
//! Schritt im Verlauf (Strg+Z).
use super::{meter, podesthoehe, Art, Bereich, Hoehen, Teilebenen, Teilgeschoss, R};
use crate::detail::Book;
use crate::kern::Pt;
use crate::platte::decke::{self, Decken};
use serde::{Deserialize, Serialize};

/// Ein Teilgeschoss oder ein Bereich.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ziel {
    Teil(u32),
    Bereich(u32),
}

fn standardtyp() -> String {
    decke::werkzeug::STANDARDTYP.into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub enum Auftrag {
    /// Neue Halbebene auf `ebene`, deren Fertigfußboden um `versatz` über
    /// (positiv) oder unter dem des Geschosses liegt. Legt den Boden als
    /// mehrschichtige Decke des Typs `typ` an.
    Teilgeschoss {
        ebene: usize,
        kontur: Vec<Pt>,
        versatz: f64,
        #[serde(default)]
        name: String,
        #[serde(default = "standardtyp")]
        typ: String,
    },
    /// Neuer Höhenversatz. Der Boden folgt. Eine Bindung an ein Podest
    /// wird gelöst.
    Versatz { teil: u32, versatz: f64 },
    Name { teil: u32, name: String },
    /// Legt die Halbebene auf das Zwischenpodest der Treppe ab Geschoss
    /// `treppe` und merkt die Bindung für die Kontrolle. `None` löst sie.
    /// `nr` wählt eine weitere Treppe desselben Geschosspaars.
    Podest {
        teil: u32,
        treppe: Option<usize>,
        #[serde(default, skip_serializing_if = "crate::treppe::null")]
        nr: u32,
    },
    /// Neuer Luftraum oder Rücksprung über dem Boden von `ebene`. Ohne `bis`
    /// reicht er ein Geschoss hoch.
    Bereich {
        #[serde(default)]
        art: Art,
        ebene: usize,
        #[serde(default)]
        bis: Option<usize>,
        kontur: Vec<Pt>,
    },
    /// Oberstes offenes Geschoss eines Bereichs.
    Bis { bereich: u32, bis: usize },
    Kontur { ziel: Ziel, kontur: Vec<Pt> },
    /// Entfernt Halbebene samt Boden oder schließt den Bereich wieder.
    Entfernen { ziel: Ziel },
}

fn teil(m: &mut Teilebenen, id: u32) -> R<&mut Teilgeschoss> {
    m.teile
        .get_mut(&id)
        .ok_or_else(|| format!("Teilgeschoss TG-{id:02} gibt es nicht."))
}
fn bereich(m: &mut Teilebenen, id: u32) -> R<&mut Bereich> {
    let b = m
        .bereiche
        .get_mut(&id)
        .ok_or_else(|| format!("Luftraum oder Rücksprung {id} gibt es nicht."))?;
    frei(b.art).map(|()| b)
}
/// BIM-16: Öffnungen von Schacht und Rampe ändern sich nur mit dem Bauteil.
fn frei(art: Art) -> R<()> {
    match art {
        Art::Luftraum | Art::Ruecksprung => Ok(()),
        Art::Schacht => {
            Err("Die Schachtöffnung folgt ihrem Schacht. Den Schacht im Bereich „Erschließung“ ändern.".into())
        }
        Art::Rampe => {
            Err("Die Rampenöffnung folgt ihrer Rampe. Die Rampe im Bereich „Erschließung“ ändern.".into())
        }
    }
}

/// Setzt die Unterkante des Bodens so, dass der Belag auf dem Fertigfußboden
/// der Halbebene liegt.
fn boden_setzen(decken: &mut Decken, t: &Teilgeschoss, h: &Hoehen) -> R<()> {
    let Some(id) = t.decke.filter(|d| decken.liste.contains_key(d)) else {
        return Ok(());
    };
    let dicke = decken.liste[&id].typ.dicke();
    let (neu, _) = decke::Auftrag::Hoehe { decke: id, unterkante: t.z(h) - dicke }.anwenden(decken)?;
    *decken = neu;
    Ok(())
}

impl Auftrag {
    /// Einstieg für Agenten.
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag für Teilgeschoss oder Luftraum unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt. Liefert das neue Modell, die
    /// nachgeführten Decken und die Meldung.
    pub fn anwenden(&self, book: &Book) -> R<(Teilebenen, Decken, String)> {
        let h = Hoehen::aus(book);
        let mut neu = book.teilebenen.clone();
        let mut decken = book.decken.clone();
        let text = match self {
            Self::Teilgeschoss { ebene, kontur, versatz, name, typ } => {
                let id = neu.naechstes_teil();
                let kontur = decke::werkzeug::ausrichten(kontur.clone());
                let mut t = Teilgeschoss {
                    id,
                    name: name.trim().into(),
                    ebene: *ebene,
                    versatz: *versatz,
                    kontur: kontur.clone(),
                    decke: None,
                    podest: None,
                    podest_nr: 0,
                };
                t.pruefe(&h).map_err(|e| format!("{e} Keine Änderung."))?;
                let typ = decke::deckentyp(typ).ok_or_else(|| format!("Deckentyp {typ} unbekannt."))?;
                let boden = decken.naechste_id();
                let (d, _) = decke::Auftrag::Anlegen {
                    ebene: *ebene,
                    typ: typ.id.clone(),
                    kontur,
                    unterkante: t.z(&h) - typ.dicke(),
                }
                .anwenden(&decken)?;
                decken = d;
                t.decke = Some(boden);
                let text = format!(
                    "Teilgeschoss {} angelegt · {} {} · {} m² · Boden D-{boden:02}",
                    t.titel(),
                    crate::gebaeude::name(*ebene),
                    meter(*versatz),
                    format!("{:.2}", t.flaeche()).replace('.', ",")
                );
                neu.teile.insert(id, t);
                text
            }
            Self::Versatz { teil: id, versatz } => {
                let t = teil(&mut neu, *id)?;
                t.versatz = *versatz;
                t.podest = None;
                t.podest_nr = 0;
                let t = t.clone();
                boden_setzen(&mut decken, &t, &h)?;
                format!("{} · Höhe {}", t.kennung(), meter(*versatz))
            }
            Self::Name { teil: id, name } => {
                let t = teil(&mut neu, *id)?;
                t.name = name.trim().into();
                format!("{} · Name „{}“", t.kennung(), t.name)
            }
            Self::Podest { teil: id, treppe, nr } => {
                let t = teil(&mut neu, *id)?;
                match treppe {
                    None => {
                        t.podest = None;
                        t.podest_nr = 0;
                        format!("{} · Bindung an das Podest gelöst", t.kennung())
                    }
                    Some(lower) => {
                        let name = crate::gebaeude::name(*lower);
                        let k = crate::treppe::Kennung { lower: *lower, nr: *nr };
                        let wort = k.wort();
                        let p = podesthoehe(book, k)
                            .ok_or_else(|| format!("Die {wort} ab {name} fehlt oder hat kein Podest."))?;
                        t.versatz = h.z(*lower) + p - h.z(t.ebene);
                        t.podest = Some(*lower);
                        t.podest_nr = *nr;
                        let t = t.clone();
                        boden_setzen(&mut decken, &t, &h)?;
                        format!(
                            "{} · auf dem Podest der {wort} ab {name} · {}",
                            t.kennung(),
                            crate::gebaeude::elevation(t.z(&h))
                        )
                    }
                }
            }
            Self::Bereich { art, ebene, bis, kontur } => {
                frei(*art)?; // BIM-16
                let id = neu.naechster_bereich();
                let b = Bereich {
                    id,
                    art: *art,
                    ebene: *ebene,
                    bis: bis.unwrap_or(ebene + 1),
                    kontur: decke::werkzeug::ausrichten(kontur.clone()),
                };
                let text = format!(
                    "{} {} angelegt · {} bis {} · {} m²",
                    art.label(),
                    b.kennung(),
                    crate::gebaeude::name(b.ebene),
                    crate::gebaeude::name(b.bis),
                    format!("{:.2}", b.flaeche()).replace('.', ",")
                );
                neu.bereiche.insert(id, b);
                text
            }
            Self::Bis { bereich: id, bis } => {
                let b = bereich(&mut neu, *id)?;
                b.bis = *bis;
                format!("{} · offen bis {}", b.kennung(), crate::gebaeude::name(*bis))
            }
            Self::Kontur { ziel, kontur } => {
                let kontur = decke::werkzeug::ausrichten(kontur.clone());
                match *ziel {
                    Ziel::Teil(id) => {
                        let t = teil(&mut neu, id)?;
                        t.kontur = kontur.clone();
                        let t = t.clone();
                        if let Some(d) = t.decke.filter(|d| decken.liste.contains_key(d)) {
                            let (n, _) = decke::Auftrag::Kontur { decke: d, kontur }.anwenden(&decken)?;
                            decken = n;
                        }
                        format!("{} · Kontur geändert", t.kennung())
                    }
                    Ziel::Bereich(id) => {
                        let b = bereich(&mut neu, id)?;
                        b.kontur = kontur;
                        format!("{} · Kontur geändert", b.kennung())
                    }
                }
            }
            Self::Entfernen { ziel } => match *ziel {
                Ziel::Teil(id) => {
                    let t = neu
                        .teile
                        .remove(&id)
                        .ok_or_else(|| format!("Teilgeschoss TG-{id:02} gibt es nicht."))?;
                    if let Some(d) = t.decke {
                        decken.liste.remove(&d);
                    }
                    format!("Teilgeschoss {} entfernt", t.titel())
                }
                Ziel::Bereich(id) => {
                    let b = bereich(&mut neu, id)?.clone();
                    neu.bereiche.remove(&id);
                    format!("{} {} geschlossen", b.art.label(), b.kennung())
                }
            },
        };
        neu.pruefe(&h).map_err(|e| format!("{e} Keine Änderung."))?;
        let n = neu.abgleichen(&mut decken).map_err(|e| format!("{e} Keine Änderung."))?;
        decken
            .pruefe(h.anzahl())
            .map_err(|e| format!("{e} Keine Änderung."))?;
        let text = match n {
            0 if matches!(self, Self::Bereich { .. }) && book.house.is_some() => {
                format!("{text} · darüber liegt keine mehrschichtige Decke, die Geschossplatte bleibt geschlossen")
            }
            0 => text,
            1 => format!("{text} · 1 Decke nachgeführt"),
            n => format!("{text} · {n} Decken nachgeführt"),
        };
        Ok((neu, decken, text))
    }

    /// Übernimmt den Auftrag in das Projekt als ein zurücknehmbarer Schritt.
    pub fn ausfuehren(&self, p: &mut crate::app::Plan) -> R<String> {
        if p.proposal.is_some() || p.job.is_some() {
            return Err("Laufende Änderung zuerst abschließen.".into());
        }
        let (teilebenen, decken, text) = self.anwenden(&p.book)?;
        let mut book = p.book.clone();
        book.teilebenen = teilebenen;
        book.decken = decken;
        p.install_ready(p.doc.clone(), book, false);
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}
