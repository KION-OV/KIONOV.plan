//! Gemeinsame Fachoperation für Treppen. Zeichenwerkzeug, Rechtsklickmenü
//! und Agent senden denselben Auftrag. Er wird vollständig geprüft, bevor der
//! Projektstand wechselt, und landet mit Lauf, Plattenöffnung und den
//! Deckenöffnungen als ein Schritt im Verlauf (Strg+Z).
use super::form::{Bauart, Entwurf, Form, Gelaender, Nutzung};
use super::{null, oeffnung, Kennung, Log, Stair};
use crate::{detail::Book, gebaeude::House, kern::Doc};
use serde::{Deserialize, Serialize};

type R<T> = Result<T, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub enum Auftrag {
    /// Neue oder ersetzte Treppe ab Geschoss `treppe.lower`. BIM-27: `nr`
    /// unterscheidet mehrere Treppen desselben Geschosspaars, 0 oder keine
    /// Angabe meint die erste.
    Setzen { treppe: Stair },
    Entfernen {
        geschoss: usize,
        #[serde(default, skip_serializing_if = "null")]
        nr: u32,
    },
    /// Neue Form ab demselben Antritt in derselben Laufrichtung.
    Form {
        geschoss: usize,
        #[serde(default, skip_serializing_if = "null")]
        nr: u32,
        form: Form,
        #[serde(default)]
        links: bool,
    },
    Breite {
        geschoss: usize,
        #[serde(default, skip_serializing_if = "null")]
        nr: u32,
        breite: f64,
    },
    /// Antritt und Austritt tauschen.
    Umkehren {
        geschoss: usize,
        #[serde(default, skip_serializing_if = "null")]
        nr: u32,
    },
    Gelaender {
        geschoss: usize,
        #[serde(default, skip_serializing_if = "null")]
        nr: u32,
        gelaender: Gelaender,
    },
    Bauart {
        geschoss: usize,
        #[serde(default, skip_serializing_if = "null")]
        nr: u32,
        bauart: Bauart,
    },
    /// Verzogene Stufen statt Keilstufen bei gewendelten Treppen.
    Verziehen {
        geschoss: usize,
        #[serde(default, skip_serializing_if = "null")]
        nr: u32,
        #[serde(default = "an")]
        an: bool,
    },
    /// Gebäudeart für den Mindestauftritt nach DIN 18065.
    Nutzung {
        geschoss: usize,
        #[serde(default, skip_serializing_if = "null")]
        nr: u32,
        nutzung: Nutzung,
    },
    /// Austritt auf Teilgeschoss `teil` (BIM-11) oder ohne `teil` wieder auf
    /// dem nächsten Geschoss. Die Steigungszahl folgt der neuen Steighöhe.
    Ziel {
        geschoss: usize,
        #[serde(default, skip_serializing_if = "null")]
        nr: u32,
        #[serde(default)]
        teil: Option<u32>,
    },
    /// Öffnung auf die Kopfhöhe einpassen und Deckenöffnungen nachführen.
    Oeffnung {
        geschoss: usize,
        #[serde(default, skip_serializing_if = "null")]
        nr: u32,
        #[serde(default = "kopf")]
        kopfhoehe: f64,
    },
}
fn an() -> bool {
    true
}
fn kopf() -> f64 {
    oeffnung::KOPFHOEHE
}

/// Erster Lauf, Drehsinn und Auge einer vorhandenen Form.
fn kennwerte(s: &Stair) -> (Option<usize>, bool, f64) {
    let l = s.linie();
    if s.art.knicke.is_empty() {
        return (None, true, 0.10);
    }
    let links = l.linksdrehung(1);
    let auge = if s.art.knicke.len() == 2 {
        (s.art.knicke[0].dist(s.art.knicke[1]) - s.width).max(0.)
    } else {
        0.10
    };
    let erster = if s.art.form.podest() {
        l.teilung(s.art.form, s.rises - 1).iter().position(|t| t.2)
    } else {
        Some((l.bis(1) / s.going().max(1e-6)).round() as usize)
    };
    (erster, links, auge)
}

/// Legt eine Form am Antritt der Treppe neu an. Das Auftrittsmaß bleibt.
pub fn umformen(s: &Stair, form: Form, links: Option<bool>, breite: f64) -> R<Stair> {
    let (erster, war_links, auge) = kennwerte(s);
    let behalten = form == s.art.form;
    let e = Entwurf {
        start: s.start,
        richtung: s.axis(),
        breite,
        treads: s.rises.saturating_sub(1),
        auftritt: s.going(),
        nach_links: links.unwrap_or(war_links),
        erster: erster.filter(|_| behalten),
        auge,
    };
    let (knicke, end) = e.anlegen(form)?;
    let mut n = s.clone();
    n.width = breite;
    n.art.form = form;
    n.art.knicke = knicke;
    n.end = end;
    if !n.verziehbar() {
        n.art.verzogen = false;
    }
    Ok(n)
}

impl Auftrag {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Treppenauftrag unlesbar: {e}"))
    }
    pub fn kennung(&self) -> Kennung {
        match self {
            Self::Setzen { treppe } => treppe.kennung(),
            Self::Entfernen { geschoss, nr }
            | Self::Form { geschoss, nr, .. }
            | Self::Breite { geschoss, nr, .. }
            | Self::Umkehren { geschoss, nr }
            | Self::Gelaender { geschoss, nr, .. }
            | Self::Bauart { geschoss, nr, .. }
            | Self::Verziehen { geschoss, nr, .. }
            | Self::Nutzung { geschoss, nr, .. }
            | Self::Ziel { geschoss, nr, .. }
            | Self::Oeffnung { geschoss, nr, .. } => Kennung { lower: *geschoss, nr: *nr },
        }
    }
    fn neu(&self, h: &House, book: &Book) -> R<(Option<Stair>, String)> {
        let decken = &book.decken;
        let k = self.kennung();
        let ix = k.lower;
        let alt = h.treppe(k).cloned();
        let vorhanden = || alt.clone().ok_or_else(|| format!("Keine Treppe ab {}{}.", h.name(ix), k.zusatz()));
        let titel = oeffnung::name(h, k);
        Ok(match self {
            Self::Setzen { treppe } => (
                Some(treppe.clone()),
                format!(
                    "{titel} · {} · {} Steigungen",
                    treppe.art.form.label(),
                    treppe.rises
                ),
            ),
            Self::Entfernen { .. } => {
                vorhanden()?;
                (None, format!("{titel} entfernt"))
            }
            Self::Form { form, links, .. } => {
                let s = vorhanden()?;
                let mut n = umformen(&s, *form, Some(*links), s.width)?;
                oeffnung::einpassen(&mut n, h, decken, oeffnung::KOPFHOEHE)?;
                (Some(n), format!("{titel} · {}", form.label()))
            }
            Self::Breite { breite, .. } => {
                let s = vorhanden()?;
                if !(0.4..=4.).contains(breite) {
                    return Err("Laufbreite zwischen 0,40 und 4,00 m angeben.".into());
                }
                let mut n = if s.gerade() {
                    let mut n = s.clone();
                    n.width = *breite;
                    n
                } else {
                    umformen(&s, s.art.form, None, *breite)?
                };
                oeffnung::einpassen(&mut n, h, decken, oeffnung::KOPFHOEHE)?;
                (
                    Some(n),
                    format!("{titel} · Laufbreite {:.2} m", breite).replace('.', ","),
                )
            }
            Self::Umkehren { .. } => {
                let mut n = vorhanden()?;
                std::mem::swap(&mut n.start, &mut n.end);
                n.art.knicke.reverse();
                oeffnung::einpassen(&mut n, h, decken, oeffnung::KOPFHOEHE)?;
                (Some(n), format!("{titel} · Laufrichtung umgekehrt"))
            }
            Self::Gelaender { gelaender, .. } => {
                let mut n = vorhanden()?;
                if !(0.3..=2.).contains(&gelaender.hoehe) {
                    return Err("Geländerhöhe zwischen 0,30 und 2,00 m angeben.".into());
                }
                n.art.gelaender = gelaender.clone();
                (
                    Some(n),
                    format!("{titel} · Geländer {}", gelaender.seiten.label().to_lowercase()),
                )
            }
            Self::Bauart { bauart, .. } => {
                let mut n = vorhanden()?;
                n.art.bauart = *bauart;
                (Some(n), format!("{titel} · {}", bauart.label()))
            }
            Self::Verziehen { an, .. } => {
                let mut n = vorhanden()?;
                if !n.verziehbar() {
                    return Err("Nur viertel- und halbgewendelte Treppen haben verziehbare Stufen.".into());
                }
                n.art.verzogen = *an;
                oeffnung::einpassen(&mut n, h, decken, oeffnung::KOPFHOEHE)?;
                (
                    Some(n),
                    format!("{titel} · {}", if *an { "Stufen verzogen" } else { "Keilstufen" }),
                )
            }
            Self::Nutzung { nutzung, .. } => {
                let mut n = vorhanden()?;
                n.art.nutzung = *nutzung;
                (Some(n), format!("{titel} · {}", nutzung.label()))
            }
            Self::Ziel { teil, .. } => {
                let mut n = vorhanden()?;
                n.art.ziel = match teil {
                    None => None,
                    Some(id) => Some(ziel(book, &n, *id)?),
                };
                n.rises = ((n.height(h) / ZIELSTEIGUNG).round() as usize).clamp(3, 48);
                oeffnung::einpassen(&mut n, h, decken, oeffnung::KOPFHOEHE)?;
                let wo = match teil {
                    Some(id) => format!("endet auf TG-{id:02}"),
                    None => format!("endet im {}", h.name(ix + 1)),
                };
                (Some(n.clone()), format!("{titel} · {wo} · {} Steigungen", n.rises))
            }
            Self::Oeffnung { kopfhoehe, .. } => {
                let mut n = vorhanden()?;
                oeffnung::einpassen(&mut n, h, decken, *kopfhoehe)?;
                (Some(n), format!("{titel} · Öffnung eingepasst"))
            }
        })
    }

    /// Reine Fachoperation ohne Seiteneffekt. Liefert neuen Stand und Meldung.
    pub fn anwenden(&self, book: &Book, doc: &Doc) -> R<(Book, String)> {
        let mut next = book.clone();
        let h = next.house.as_mut().ok_or("Zuerst zwei Geschosse anlegen.")?;
        let k = self.kennung();
        let ix = k.lower;
        if ix + 1 >= h.levels.len() {
            return Err("Für den Austritt fehlt die nächste Ebene.".into());
        }
        let (neu, mut text) = self.neu(h, book)?;
        if let Some(s) = &neu {
            if s.kennung() != k {
                return Err("Treppe und Geschoss passen nicht zusammen.".into());
            }
        }
        let alt = h.treppe(k).cloned();
        if alt == neu && !matches!(self, Self::Oeffnung { .. }) {
            return Err("Keine Änderung.".into());
        }
        h.set_stair(k, neu.clone());
        h.stair_log.push(Log {
            original: alt,
            proposed: None,
            applied: neu.clone(),
            task: serde_json::to_string(self).unwrap_or_default(),
            question: String::new(),
            height: h.z(ix + 1) - h.z(ix),
            clear: h.levels[ix].clear,
        });
        if h.stair_log.len() > 100 {
            h.stair_log.remove(0);
        }
        h.check(doc)?;
        let decken = oeffnung::nachfuehren(&next.decken, next.house.as_ref().unwrap(), k, neu.as_ref())?;
        if decken != next.decken {
            next.decken = decken;
        } else if alt_gleich(book, &next) {
            return Err("Keine Änderung.".into());
        }
        if let Some(s) = &neu {
            let h = next.house.as_ref().unwrap();
            let k = oeffnung::kopfhoehe(s, h, &next.decken);
            text.push_str(&format!(" · Kopfhöhe {:.2} m", k).replace('.', ","));
            if k < oeffnung::KOPFHOEHE - 1e-6 {
                text.push_str(" unter 2,10 m");
            }
            if let Some(t) = s.auftritt_hinweis() {
                text.push_str(" · ");
                text.push_str(&t);
            }
        }
        Ok((next, text))
    }

    /// Übernimmt den Auftrag als einen zurücknehmbaren Schritt.
    pub fn ausfuehren(&self, p: &mut crate::app::Plan) -> R<String> {
        if p.proposal.is_some()
            || p.job.is_some()
            || p.st.job.is_some()
            || p.st.edit.as_ref().is_some_and(|e| e.changed())
        {
            return Err("Laufende Änderung zuerst abschließen.".into());
        }
        let (book, text) = self.anwenden(&p.book, &p.doc)?;
        let gewaehlt = p.section.panes.picked_stair().is_some();
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.st.edit = None;
        p.st.befunde = oeffnung::befunde(&p.book);
        if gewaehlt {
            p.section.panes.clear_stair();
            if p.book.house.as_ref().is_some_and(|h| h.treppe(self.kennung()).is_some()) {
                p.pick_model_stair(self.kennung());
            }
        }
        let fehlt = text.contains("unter 2,10 m") || text.contains("nach DIN 18065");
        p.note(format!("{text}. Strg+Z nimmt es zurück."), fehlt);
        Ok(text)
    }
}
/// Zielsteigung für die neue Steigungszahl nach einem Zielwechsel.
const ZIELSTEIGUNG: f64 = 0.175;

/// Ziel auf einem Teilgeschoss über die Schnittstelle von BIM-11. Die
/// Treppe muss durch die Decke darüber führen und auf der Halbebene enden.
pub fn ziel(book: &Book, s: &Stair, teil: u32) -> R<super::form::Ziel> {
    let z = crate::teilgeschoss::treppenziel(book, s.lower, teil)?;
    if !z.durch_decke {
        return Err(format!(
            "TG-{teil:02} liegt im selben Geschoss. Treppen dorthin folgen später. Die Halbebene dem Geschoss darüber zuordnen, mit Versatz nach unten."
        ));
    }
    if !crate::teilgeschoss::innen(&z.kontur, s.end) {
        return Err(format!("Der Austritt liegt nicht auf TG-{teil:02}. Treppe verschieben oder Kontur anpassen."));
    }
    Ok(super::form::Ziel { teil, hoehe: z.hoehe })
}

fn alt_gleich(alt: &Book, neu: &Book) -> bool {
    alt.house.as_ref().map(|h| &h.stairs) == neu.house.as_ref().map(|h| &h.stairs)
}
