//! Gemeinsamer Fensterauftrag für Fachkarte und Folgefragen. Die Auswahl wird
//! am Modell aufgelöst, die Maße prüft die normale Öffnungsoperation.
use super::{lauf::Arbeiter, Halt, R};
use crate::{
    agent::fachauftraege::{liste, variante, zeile, Fachauftrag, Ruecknahme, Vorschau},
    app::Plan,
    detail::Book,
    kern::{Doc, Item, Kind, Pt},
    oeffnung::{Auftrag, Bezug},
};
use eframe::egui::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;

mod bild;

#[derive(Clone, Debug, PartialEq)]
struct Fenster {
    ebene: usize,
    alt: Item,
    wand: Item,
    raum: String,
    bad: bool,
    seite: Option<i32>,
}
impl Fenster {
    fn breite(&self) -> f64 {
        self.alt.a.dist(self.alt.b)
    }
    fn name(&self, b: &Book) -> String {
        format!("F-{:02} · {} · {}", self.alt.id, b.level_name(self.ebene), self.raum)
    }
}
fn auswahl(d: &Doc, b: &Book) -> Vec<Fenster> {
    let mut aus = Vec::new();
    for ebene in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        let doc = crate::listen::plan(d, b, ebene);
        let r = crate::raeume::im_projekt(doc, b, ebene);
        let st = crate::raumdaten::stamps(b, ebene, &r);
        let formen: Vec<_> = r.iter().map(|r| crate::brandschutz::formen::aus(&r.punkte)).collect();
        for o in doc.items.iter().filter(|o| o.kind == Kind::Window) {
            let Some(w) = doc.items.iter().find(|i| i.id == o.host && i.kind == Kind::Wall) else {
                continue;
            };
            let seiten = crate::raeume::vor_oeffnung(b, w, o).unwrap_or_else(|| crate::listen::seiten(o, w));
            let raum = seiten.map(|p| formen.iter().position(|f| crate::brandschutz::formen::enthaelt(f, p)));
            let aussen = match raum {
                [None, Some(_)] => Some(0),
                [Some(_), None] => Some(1),
                _ => None,
            };
            let seite = aussen
                .map(|i| {
                    let v = seiten[i] - seiten[1 - i];
                    (v.y.atan2(v.x).to_degrees() * 100.).round() as i32
                })
                .map(|i| i.rem_euclid(36000));
            let mut bad = false;
            let mut namen = Vec::new();
            for ix in raum.into_iter().flatten() {
                let info = &st[ix].info;
                let t = format!("{} {}", info.name, info.usage).to_lowercase();
                bad |= t.split(|c: char| !c.is_alphabetic()).any(|s| {
                    matches!(
                        s,
                        "bad" | "badezimmer" | "duschbad" | "badewanne" | "bagno" | "bathroom" | "bath"
                    )
                });
                namen.push(if info.name.is_empty() {
                    format!("Raum {}", info.number)
                } else {
                    info.name.clone()
                });
            }
            aus.push(Fenster {
                ebene,
                alt: o.clone(),
                wand: w.clone(),
                raum: namen.join(" / "),
                bad,
                seite,
            });
        }
    }
    aus
}
#[derive(Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Serie {
    fenster: Vec<u32>,
    delta_mm: f64,
}
impl Serie {
    fn lesen(text: &str) -> R<Self> {
        let s: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if s.fenster.is_empty()
            || s.fenster.iter().collect::<BTreeSet<_>>().len() != s.fenster.len()
            || !s.delta_mm.is_finite()
            || s.delta_mm == 0.
        {
            return Err("Fenster und eindeutige Breitenänderung angeben.".into());
        }
        Ok(s)
    }
    fn anwenden(&self, p: &mut Plan) -> R<Vec<Differenz>> {
        let start = p.book.index();
        let vorher = auswahl(&p.doc, &p.book);
        let wechsel = |p: &mut Plan, ebene: usize| -> R<()> {
            if p.book.index() != ebene {
                let h = p
                    .book
                    .house
                    .as_mut()
                    .filter(|h| ebene < h.levels.len())
                    .ok_or("Das Geschoss fehlt.")?;
                h.switch(&mut p.doc, ebene);
            }
            Ok(())
        };
        let mut aus = Vec::new();
        for id in self.fenster.iter().copied() {
            let ebene = p.book.level(id);
            wechsel(p, ebene)?;
            let alt = p
                .doc
                .items
                .iter()
                .find(|o| o.id == id && o.kind == Kind::Window)
                .cloned()
                .ok_or("Das Fenster fehlt.")?;
            let breite = alt.a.dist(alt.b) + self.delta_mm / 1000.;
            Auftrag::Masse {
                id,
                bezug: Bezug::Rohbau,
                breite: Some(breite),
                hoehe: None,
                bruestung: None,
            }
            .ausfuehren(p)
            .map_err(|e| format!("F-{id:02} · {e}"))?;
            let neu = p
                .doc
                .items
                .iter()
                .find(|o| o.id == id)
                .cloned()
                .ok_or("Das Fenster fehlt nach der Änderung.")?;
            if (neu.a.dist(neu.b) - breite).abs() > 1e-6 {
                return Err("Eine Maßbindung verhindert die gewünschte Breite.".into());
            }
            let anschluesse = p
                .book
                .detailauftraege
                .fuer(id)
                .map(|a| a.anschluss.name())
                .collect::<Vec<_>>()
                .join(", ");
            aus.push(Differenz { alt, neu, anschluesse });
        }
        wechsel(p, start)?;
        for f in vorher {
            let erwartet = aus.iter().find(|d| d.alt.id == f.alt.id).map_or(&f.alt, |d| &d.neu);
            if !crate::listen::plan(&p.doc, &p.book, f.ebene).items.contains(erwartet) {
                return Err(format!(
                    "Eine Bindung würde F-{:02} zusätzlich verändern. Bitte die Maßbindung prüfen.",
                    f.alt.id
                ));
            }
        }
        Ok(aus)
    }
    fn pruefen(
        &self,
        doc: Doc,
        book: Book,
        linked: bool,
        revision: crate::journal::Clock,
        h: &Halt,
        mit_kosten: bool,
        plaene: bool,
    ) -> R<Bild> {
        let mut p = Box::new(Plan::new(&Context::default()));
        (p.doc, p.book, p.linked, p.ng.auto) = (doc.clone(), book.clone(), linked, false);
        p.revision = revision;
        let diff = p.gemeinsam("Agent · Fenster", |p| self.anwenden(p))?;
        h.atempause()?;
        let wirkung = if mit_kosten {
            super::wirkung::vergleichen(&doc, &book, &p, h)?
        } else {
            Vec::new()
        };
        let kosten = mit_kosten
            .then(|| super::wirkung_kosten::folge(&doc, &book, &p, h))
            .transpose()?;
        h.atempause()?;
        let plan = plaene
            .then(|| super::folge::Folge::neu(&doc, &book, &p, h, true, false))
            .transpose()?;
        if !p.apply_step(false)? || p.doc != doc || p.book != book {
            return Err("Die Gruppe lässt sich nicht vollständig zurücknehmen.".into());
        }
        Ok(Bild {
            diff,
            kosten,
            wirkung,
            plan,
        })
    }
}
#[derive(Debug, PartialEq)]
struct Differenz {
    alt: Item,
    neu: Item,
    anschluesse: String,
}
fn mm(i: &Item) -> String {
    format!("{:.0} mm", 1000. * i.a.dist(i.b))
}
struct Bild {
    plan: Option<super::folge::Folge>,
    diff: Vec<Differenz>,
    kosten: Option<String>,
    wirkung: Vec<super::wirkung::Wirkung>,
}
impl Bild {
    fn folge(&self) -> String {
        let flaeche = self
            .diff
            .iter()
            .map(|d| d.neu.a.dist(d.neu.b) * d.neu.height - d.alt.a.dist(d.alt.b) * d.alt.height)
            .sum::<f64>();
        let mass = format!("{flaeche:+.3}").replace('.', ",");
        format!(
            "{} Fenster · Rohöffnungen {mass} m². Anschlüsse, Stürze und Bauphysik neu prüfen.",
            self.diff.len()
        )
    }
}
pub(crate) static SAMMLUNG: crate::agent::fachauftraege::Sammlung = crate::agent::fachauftraege::Sammlung {
    fach: "fensterbreite",
    antwort: |_| Ok(()),
    auswahl: |text, wahl| {
        let s = fachserie(text)?;
        if wahl.len() != s.fenster.len() || !wahl.contains(&true) {
            return Err("Bitte Fenster auswählen.".into());
        }
        let ids: Vec<_> = s
            .fenster
            .iter()
            .zip(wahl)
            .filter_map(|(id, an)| an.then_some(*id))
            .collect();
        Ok(json!({"vorgang":"breite","fenster":ids,"delta_mm":s.delta_mm}).to_string())
    },
};
pub(crate) static AUFTRAG:Fachauftrag=Fachauftrag{
    name:"fensterbreite",titel:"Fensterbreiten",beschreibung:"Rohöffnungen ausgewählter Fenster um dasselbe Maß ändern. Die Mitte bleibt fest.",
    anleitung:"Nur explizit bestimmte Fenster aus dem Auszug. delta_mm ist die Änderung der gesamten Rohbaubreite in Millimetern, beim Verkleinern negativ. Bei fehlendem Maß, unklarer Seite, Geschoss oder Ausnahme nachfragen. Keine Gartenseite annehmen.",
    schema:||json!({"anyOf":[variante("vorgang","breite",&["fenster","delta_mm"],json!({"fenster":{"type":"array","items":{"type":"integer"},"uniqueItems":true},"delta_mm":{"type":"number"}}))]}),
    auszug:|p|Ok(json!({"fenster":liste(auswahl(&p.doc,&p.book).iter().map(|f|json!({"id":f.alt.id,"geschoss":p.book.level_name(f.ebene),"raum":f.raum,"breite_mm":1000.*f.breite(),"auswahl":p.sel==Some(f.alt.id)})),2400)})),
    vorschau:|p,text|{
        let b=fachserie(text)?.pruefen(p.doc.clone(),p.book.clone(),p.linked,p.revision.clone(),&Halt::default(),false,false)?;
        let mut v=Vorschau::default();
        for d in &b.diff{
            let t=format!("F-{:02} · {}",d.alt.id,p.book.level_name(p.book.level(d.alt.id)));
            v.betroffen.push(t.clone());
            v.aenderungen.push(zeile(t,Some(mm(&d.alt)),Some(mm(&d.neu))));
        }
        v.unsicher.push(b.folge());Ok(v)
    },
    ausfuehren:|p,text|{
        let s=fachserie(text)?;
        p.gemeinsam("Agent · Fensterbreiten",|p|s.anwenden(p))?;
        Ok(format!("{} Fenster geändert.",s.fenster.len()))
    },stand:None,ruecknahme:Ruecknahme::Verlauf,
};
/// Ein Modell darf die ausdrücklich genannte Änderung nur übersetzen.
pub(crate) fn messwert_pruefen(text: &str, json: &str) -> R<()> {
    let s = fachserie(json)?;
    let t = text.to_lowercase();
    let delta = mass(&t).ok_or("Bitte die Änderung der Fensterbreite mit Einheit angeben.")?;
    if (delta - s.delta_mm.abs()).abs() > 1e-6 {
        return Err("Die vorgeschlagene Breite passt nicht zum genannten Maß.".into());
    }
    let schmaler = ["schmaler", "verkleiner", "narrower", "riduci", "strette"]
        .iter()
        .any(|w| t.contains(w));
    if schmaler != (s.delta_mm < 0.) {
        return Err("Soll die Öffnung breiter oder schmaler werden?".into());
    }
    Ok(())
}
fn fachserie(t: &str) -> R<Serie> {
    let mut json: Value = serde_json::from_str(t).map_err(|e| e.to_string())?;
    if json.as_object_mut().and_then(|o| o.remove("vorgang")) != Some(json!("breite")) {
        return Err("Unbekannter Fensterauftrag.".into());
    }
    Serie::lesen(&json.to_string())
}

#[derive(serde::Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stock {
    Beibehalten,
    Oben,
    Unten,
    Alle,
    Aktuell,
}

#[derive(Default)]
pub(crate) struct Fensterwunsch {
    pub start: bool,
    pub garten: bool,
    pub bad: bool,
    pub stock: Option<Stock>,
    pub nur: bool,
    pub folgen: bool,
}
#[derive(Default)]
pub(crate) struct Gespraech {
    pub(crate) aktiv: bool,
    pub(crate) nur_folgen: bool,
    plaene: bool,
    stand: Option<([u64; 2], u64, bool)>,
    fenster: Vec<Fenster>,
    auswahl: BTreeSet<u32>,
    garten: bool,
    seite: Option<i32>,
    bad: bool,
    ausnahme: Option<u32>,
    ebene: Option<usize>,
    delta: Option<f64>,
    abgelehnt: BTreeSet<u32>,
    bild: Option<Bild>,
    lauf: Option<Arbeiter<Bild>>,
    fehler: Option<String>,
    ansicht: usize,
    fokus: Option<u32>,
    ast_oeffnen: bool,
}
fn marke(p: &Plan) -> ([u64; 2], u64, bool) {
    (p.modellrevision(), crate::richtpreise::bestand::fassung(), p.linked)
}
pub(crate) fn mass(t: &str) -> Option<f64> {
    let t = t.replace(',', ".");
    let w: Vec<_> = t.split_whitespace().collect();
    let mut masse = vec![];
    for (i, s) in w.iter().enumerate() {
        let n = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').count();
        let Ok(x) = s[..n].parse::<f64>() else { continue };
        let einheit = if s.len() > n {
            &s[n..]
        } else {
            w.get(i + 1).copied().unwrap_or("")
        };
        let faktor = match einheit.trim_end_matches(['.', '?', '!']) {
            "mm" | "millimeter" | "millimetri" => 1.,
            "cm" | "zentimeter" | "centimetri" | "centimeters" => 10.,
            "m" | "meter" | "metri" | "meters" => 1000.,
            _ => continue,
        };
        masse.push(x * faktor);
    }
    (masse.len() == 1 && masse[0] > 0.).then(|| masse[0])
}
impl Gespraech {
    /// Die Fachwahl braucht nur die Art der Einschränkung. Konkrete
    /// Kennungen und Abmessungen bleiben bis zur Fachprüfung in PLAN.
    pub(crate) fn absicht(&self, b: &Book) -> Value {
        if !self.aktiv {
            return Value::Null;
        }
        let (anzahl, eg) = b.house.as_ref().map_or((1, 0), |h| (h.levels.len(), h.datum.ground));
        json!({
            "vorgang":"Fenster verbreitern",
            "gartenseite":self.garten,
            "bad_ausgenommen":self.bad,
            "geschoss_eingegrenzt": self.ebene.is_some(),
            "mass_bekannt":self.delta.is_some(),
            "geschosse":{"unter_eg":eg, "erdgeschoss":1, "ueber_eg":anzahl.saturating_sub(eg+1)}
        })
    }
    pub(crate) fn bezug(&self) -> String {
        format!(
            "{:?}",
            (
                self.aktiv,
                self.garten,
                self.seite,
                self.bad,
                self.ausnahme,
                self.ebene,
                self.delta,
                &self.auswahl,
                &self.abgelehnt,
                self.nur_folgen
            )
        )
    }
    pub(crate) fn kontext(&self, p: &Plan) -> Option<String> {
        if !self.aktiv || self.stand != Some(marke(p)) {
            return None;
        }
        let ebene = self
            .ebene
            .filter(|i| *i != usize::MAX)
            .map(|i| p.book.level_name(i))
            .unwrap_or_else(|| "Alle Geschosse".to_owned());
        let auswahl = if self.serie().is_some() {
            format!("{} Fenster", self.gewaehlt().len())
        } else {
            "Fensterauswahl".into()
        };
        Some(format!("{auswahl} · {ebene}"))
    }
    #[cfg(test)]
    pub(crate) fn oben_ausgewaehlt(&self, ebene: usize) -> bool {
        self.aktiv && self.ebene == Some(ebene) && self.bad && self.garten && self.delta.is_none()
    }
    fn kandidaten(&self) -> impl Iterator<Item = &Fenster> {
        self.fenster.iter().filter(|f| {
            self.ebene.is_none_or(|i| f.ebene == i)
                && (self.auswahl.is_empty() || self.auswahl.contains(&0) || self.auswahl.contains(&f.alt.id))
                && (!self.garten || f.seite.is_some() && self.seite.is_none_or(|s| Some(s) == f.seite))
        })
    }
    fn gewaehlt(&self) -> Vec<u32> {
        self.kandidaten()
            .filter(|f| !(self.bad && f.bad || self.ausnahme == Some(f.alt.id) || self.abgelehnt.contains(&f.alt.id)))
            .map(|f| f.alt.id)
            .collect()
    }
    fn bad_offen(&self) -> bool {
        self.bad
            && self.ausnahme.is_none()
            && (!self.garten || self.seite.is_some())
            && !self.kandidaten().any(|f| f.bad)
            && self
                .kandidaten()
                .any(|f| f.raum.is_empty() || f.raum.starts_with("Raum "))
    }
    fn frage(&self) -> Option<&'static str> {
        if self.auswahl.contains(&0) {
            return Some("Welche Fenster meinst du? Wähle im Grundriss oder nenne die F-Nummer.");
        }
        if self.kandidaten().next().is_none() {
            return Some("Hier finde ich keine passenden Fenster. Welche Fenster meinst du?");
        }
        if self.garten && self.seite.is_none() {
            return Some("Welche Seite zeigt zum Garten? Wähle im Grundriss ein Fenster auf dieser Seite.");
        }
        if self.bad_offen() {
            return Some("Welches Fenster gehört zum Bad? Wähle es im Bild oder nenne die F-Nummer.");
        }
        if self.gewaehlt().is_empty() {
            return Some("Mit diesen Ausnahmen bleibt kein Fenster übrig.");
        }
        if self.delta.is_none() {
            return Some("Um wie viel soll die gesamte Rohöffnung breiter werden? Bitte mit Einheit.");
        }
        None
    }
    fn serie(&self) -> Option<Serie> {
        if self.frage().is_some() {
            return None;
        }
        Some(Serie {
            fenster: self.gewaehlt(),
            delta_mm: self.delta?,
        })
    }
    fn neu(&mut self, p: &Plan, c: Option<&Context>) {
        self.stand = Some(marke(p));
        self.bild = None;
        self.lauf = None;
        self.fehler = None;
        let Some(s) = self.serie() else { return };
        let (doc, book, linked) = (p.doc.clone(), p.book.clone(), p.linked);
        let (revision, plaene) = (p.revision.clone(), self.plaene);
        match Arbeiter::starten("Fenster", &p.agentenlauf.plaetze, c.cloned(), move |h| {
            s.pruefen(doc, book, linked, revision, h, true, plaene)
        }) {
            Ok(a) => self.lauf = Some(a),
            Err(t) => self.fehler = Some(t),
        }
    }
    fn stand_pruefen(&mut self, p: &Plan, c: Option<&Context>) {
        if !self.aktiv {
            return;
        }
        if self.stand != Some(marke(p)) {
            let vorher = self.gewaehlt();
            let ids: BTreeSet<_> = self.fenster.iter().map(|f| f.alt.id).collect();
            let neue: Vec<_> = auswahl(&p.doc, &p.book)
                .into_iter()
                .filter(|f| ids.contains(&f.alt.id))
                .collect();
            for f in &self.fenster {
                if vorher.contains(&f.alt.id) && !neue.contains(f) {
                    self.abgelehnt.insert(f.alt.id);
                }
            }
            if self.bad
                && self
                    .ausnahme
                    .is_some_and(|id| id != 0 && !neue.iter().any(|f| f.alt.id == id))
            {
                self.ausnahme = None
            }
            self.fenster = neue;
            self.neu(p, c);
        }
    }
    /// Nur der aktuelle Arbeiter besitzt den Empfänger. Eine neue Auswahl,
    /// eine Änderung oder ein Abbruch verwirft den bisherigen Empfänger.
    fn aktualisieren(&mut self, p: &Plan, c: Option<&Context>) -> bool {
        self.stand_pruefen(p, c);
        if let Some(r) = self.lauf.as_ref().and_then(Arbeiter::holen) {
            self.lauf = None;
            match r {
                Ok(b) => self.bild = Some(b),
                Err(e) => self.fehler = Some(e),
            }
            return true;
        }
        false
    }
    fn antwort(&self) -> String {
        if let Some(t) = self.frage() {
            return t.into();
        }
        if let Some(t) = &self.fehler {
            return t.clone();
        }
        if let Some(b) = &self.bild {
            let fenster = b
                .diff
                .iter()
                .map(|d| format!("F-{:02} von {} auf {}", d.alt.id, mm(&d.alt), mm(&d.neu)))
                .collect::<Vec<_>>()
                .join(", ");
            let mut s = format!(
                "In der Vorschau werden die Rohöffnungen breiter. {fenster}. {}",
                b.folge()
            );
            if let Some(id) = self.ausnahme.filter(|id| *id != 0) {
                s.push_str(&format!(" F-{id:02} im Bad bleibt unverändert."));
            }
            if let Some(k) = &b.kosten {
                s.push('\n');
                s.push_str(k);
            }
            if let Some(plan) = &b.plan {
                for w in &b.wirkung {
                    s.push_str("\n");
                    s.push_str(&w.text);
                }
                s.push_str("\n");
                s.push_str(&plan.befund);
            }
            return s;
        }
        // Der Fortschritt wird live angezeigt. Im gespeicherten Gespräch
        // steht erst der abgeschlossene Befund.
        String::new()
    }
    fn waehlen(&mut self, f: &Fenster) {
        if self.auswahl.remove(&0) {
            self.auswahl.insert(f.alt.id);
        } else if self.garten && self.seite.is_none() {
            self.seite = f.seite;
        } else if self.bad_offen() {
            self.ausnahme = Some(f.alt.id);
        } else {
            self.fokus = Some(f.alt.id);
        }
    }
    fn uebernehmen(&mut self, p: &mut Plan) -> R<()> {
        self.annehmen(p, None)
    }
    fn annehmen(&mut self, p: &mut Plan, einzeln: Option<u32>) -> R<()> {
        if self.nur_folgen {
            return Err("Nur Vorschau. Die Fenster bleiben unverändert.".into());
        }
        if self.stand != Some(marke(p)) || p.agentenlauf_gesperrt() || p.bau.inputs.is_some() {
            return Err("Die Auswahl oder das Modell hat sich geändert. Bitte erneut prüfen.".into());
        }
        let b = self.bild.as_ref().ok_or("Die Vorschau fehlt.")?;
        let mut s = self.serie().ok_or("Die Auswahl fehlt.")?;
        let mut rest = BTreeSet::new();
        if let Some(id) = einzeln {
            if !s.fenster.contains(&id) {
                return Err("Dieses Fenster gehört nicht mehr zum Vorschlag.".into());
            }
            rest.extend(s.fenster.iter().copied().filter(|n| *n != id));
            s.fenster = vec![id];
        }
        p.gemeinsam("Agent · Fensterbreiten", |p| {
            let jetzt = s.anwenden(p)?;
            let erwartet = b.diff.iter().filter(|d| einzeln.is_none_or(|id| id == d.alt.id));
            if !jetzt.iter().eq(erwartet) {
                return Err("Die Öffnungen weichen von der Vorschau ab.".into());
            }
            if einzeln.is_none() {
                if let Some(f) = &b.plan {
                    f.uebernehmen(p)?;
                }
            }
            Ok(())
        })?;
        if einzeln.is_none() && b.plan.is_some() {
            crate::planbuch::folgen::aktualisieren(p);
        }
        if rest.is_empty() {
            *self = Self::default();
        } else {
            // Der Bestand enthält nun die Einzeländerung. Vor dem nächsten
            // Angebot auch Kosten und Folgewirkungen der Restgruppe neu lesen.
            self.auswahl = rest;
            self.fokus = None;
            self.bild = None;
            self.stand = None;
        }
        Ok(())
    }
}

impl Plan {
    /// Nur die Ansicht des Projektbaums folgt dem Auftrag. PLAN behält
    /// die echte Auswahl, die Suche und die übrigen offenen Zweige.
    pub(crate) fn fenster_im_baum(
        &mut self,
        ohne_filter: bool,
    ) -> (Option<usize>, std::collections::BTreeMap<u32, &'static str>) {
        let g = &self.agentenlauf.fenster;
        if !self.rahmen.agent.offen || !g.aktiv || g.stand != Some(marke(self)) {
            return Default::default();
        }
        let Some(ix) = g.ebene.filter(|i| *i != usize::MAX) else {
            return Default::default();
        };
        let ids = g.gewaehlt();
        let kandidaten = g
            .kandidaten()
            .map(|f| {
                let id = f.alt.id;
                let zusatz = if !ids.contains(&id) {
                    "bleibt"
                } else if g.bild.is_some() {
                    "Vorschlag"
                } else {
                    "?"
                };
                (id, zusatz)
            })
            .collect();
        let folgen = ohne_filter && std::mem::take(&mut self.agentenlauf.fenster.ast_oeffnen);
        (folgen.then_some(ix), kandidaten)
    }
    pub(super) fn fenster_abholen(&mut self, c: Option<&Context>) {
        if !self.agentenlauf.fenster.aktiv || self.drag.is_some() || self.group.previewing() {
            return;
        }
        let mut g = std::mem::take(&mut self.agentenlauf.fenster);
        if g.aktualisieren(self, c) {
            self.fenster_befund(g.antwort(), g.fehler.is_some());
        }
        self.agentenlauf.fenster = g;
    }
    pub(crate) fn fenster_auftrag(&mut self, text: &str, c: &Context) -> Option<String> {
        self.fenster_lesen(text, c, None)
    }
    pub(crate) fn fenster_lesen(&mut self, text: &str, c: &Context, anliegen: Option<Fensterwunsch>) -> Option<String> {
        let modell = anliegen.is_some();
        let Fensterwunsch {
            start,
            garten,
            bad,
            stock,
            nur,
            folgen,
        } = anliegen.unwrap_or_default();
        let t = text.to_lowercase();
        let hat = |teile: &[&str]| teile.iter().any(|s| t.contains(s));
        let woerter = t.split(|c: char| !c.is_alphanumeric()).collect::<BTreeSet<_>>();
        let neu = start
            || hat(&["fenster", "finestre", "windows", "window "])
                && hat(&[
                    "breiter",
                    "verbreiter",
                    "vergrößer",
                    "vergroess",
                    "wider",
                    "widen",
                    "allarga",
                    "larghe",
                ]);
        let id = t
            .split_once("f-")
            .and_then(|(_, n)| n.split(|c: char| !c.is_ascii_digit()).next()?.parse::<u32>().ok());
        let oben = stock == Some(Stock::Oben)
            || stock.is_none()
                && (hat(&[
                    "obergeschoss",
                    "upper floor",
                    "piano superiore",
                    "primo piano",
                    "über dem erdgeschoss",
                ]) || woerter.contains("og"));
        let unten = stock == Some(Stock::Unten)
            || stock.is_none()
                && !t.contains("über dem erdgeschoss")
                && (hat(&["erdgeschoss", "piano terra", "ground floor"]) || woerter.contains("eg"));
        let aktuell = stock == Some(Stock::Aktuell)
            || hat(&[
                "diesem geschoss",
                "aktuellem geschoss",
                "dieser ebene",
                "questo piano",
                "this floor",
            ]);
        let alle = stock == Some(Stock::Alle) || hat(&["alle geschosse", "all floors", "tutti i piani"]);
        let folge = folgen || hat(&["ändert sich", "auswirkung", "folgen", "what changes", "cosa cambia"]);
        let plaene = hat(&["pläne", "plaene", "disegni", "plans", "drawings"])
            && hat(&["bereit", "nachführ", "aktualisier", "prepar", "update"]);
        let kein_bad = hat(&["kein bad", "keines davon", "no bathroom", "nessun bagno"]);
        let ende = matches!(t.trim(), "abbrechen" | "verwerfen" | "cancel" | "annulla");
        let delta = mass(&t);
        let bezug = self.agentenlauf.fenster.aktiv;
        let pronomen = hat(&[
            "diese",
            "es breiter",
            "sie breiter",
            "das breiter",
            "them wider",
            "it wider",
        ]);
        if !(modell
            || neu
            || pronomen && hat(&["breiter", "wider"]) && (bezug || self.sel.is_some() || self.group_active())
            || bezug
                && (aktuell
                    || oben
                    || unten
                    || alle
                    || folge
                    || plaene
                    || ende
                    || kein_bad
                    || id.is_some()
                    || delta.is_some()
                    || hat(&["gartenseite", "garden side", "giardino", "zentimeter", " cm"])))
        {
            return None;
        }
        let mut g = std::mem::take(&mut self.agentenlauf.fenster);
        g.stand_pruefen(self, Some(c));
        let bisher = g.aktiv.then(|| g.frage()).flatten();
        if ende {
            return Some("Fenstervorschlag verworfen.".into());
        }
        let lesend = nur || crate::rahmen::agent::gespraech::nur_zeigen(&t);
        if neu && !lesend || !g.aktiv {
            g = Gespraech {
                aktiv: true,
                fenster: auswahl(&self.doc, &self.book),
                ..Default::default()
            };
            g.garten = garten || hat(&["garten", "garden", "giardino"]);
            g.bad = bad
                || hat(&["bad", "bathroom", "bagno"])
                    && hat(&[
                        "bleibt",
                        "außer",
                        "ausser",
                        "ohne",
                        "ausgenommen",
                        "except",
                        "tranne",
                        "lascia",
                        "nicht",
                    ]);
            if !g.garten && !hat(&["alle fenster", "all windows", "tutte le finestre"]) {
                let mut ids = self.highlighted();
                ids.extend(self.sel);
                g.auswahl = g
                    .fenster
                    .iter()
                    .filter(|f| ids.contains(&f.alt.id) || ids.contains(&f.alt.host))
                    .map(|f| f.alt.id)
                    .collect();
                if let Some(i) = id {
                    g.auswahl = BTreeSet::from([i]);
                }
                if g.auswahl.is_empty() && !oben && !unten && !alle {
                    g.auswahl.insert(0);
                }
            }
        }
        g.nur_folgen |= lesend;
        if plaene && !lesend {
            g.plaene = true;
        }
        if garten || hat(&["garten", "garden", "giardino"]) {
            g.garten = true;
            g.auswahl.remove(&0);
        }
        g.bad |= bad
            || hat(&["bad", "bathroom", "bagno"])
                && hat(&["ausnehmen", "lassen", "bleibt", "außer", "except", "tranne"]);
        let mut hinweis = None;
        if aktuell {
            g.ebene = Some(self.book.index());
        } else if alle {
            g.ebene = None
        } else if oben || unten {
            let grund = self.book.house.as_ref().map_or(0, |h| h.datum.ground);
            let mut ebenen = g
                .fenster
                .iter()
                .map(|f| f.ebene)
                .filter(|i| if oben { *i > grund } else { *i == grund })
                .collect::<BTreeSet<_>>();
            if ebenen.len() == 1 && !(oben && unten) {
                g.ebene = ebenen.pop_first()
            } else {
                g.ebene = Some(usize::MAX);
                hinweis = Some("Welches Geschoss meinst du? Bitte unten auswählen.");
            }
        }
        g.ast_oeffnen |= oben || unten || aktuell;
        if (oben || unten)
            && self.rahmen.agent.offen
            && self.sel.is_none()
            && !self.group_active()
            && self.bau.inputs.is_none()
            && self.drag.is_none()
            && !self.section.open
            && !self.perspective
        {
            if let Some(i) = g.ebene.filter(|i| *i != usize::MAX && *i != self.book.index()) {
                if self.switch_floor(i) {
                    self.agent_oeffnen();
                }
            }
        }
        if g.auswahl.contains(&0) && (oben || unten || alle || aktuell) {
            g.auswahl.clear()
        }
        if !neu {
            if let Some(i) = id {
                if g.auswahl.contains(&0) {
                    g.auswahl = BTreeSet::from([i]);
                }
                let f = g.kandidaten().find(|f| f.alt.id == i).cloned();
                if let Some(f) = f {
                    g.waehlen(&f)
                } else {
                    hinweis = Some("Dieses Fenster gehört nicht zur Auswahl.")
                }
            }
        }
        if kein_bad {
            g.ausnahme = Some(0)
        }
        if delta.is_some() || t.chars().any(|c| c.is_ascii_digit()) && id.is_none() && !oben && !unten {
            g.delta = if hat(&["auf ", " to ", " a "]) && !hat(&["um ", "by ", "di "]) {
                None
            } else {
                delta
            };
        }
        if !folge
            || plaene && !lesend
            || neu
            || aktuell
            || oben
            || unten
            || alle
            || delta.is_some()
            || id.is_some()
            || bad
            || garten
            || g.stand != Some(marke(self))
        {
            g.neu(self, Some(c));
        }
        let mut text = hinweis.map(str::to_string).unwrap_or_else(|| g.antwort());
        if hinweis.is_none() && !neu && !folge {
            let mut neu_genannt = Vec::new();
            if oben || unten || aktuell {
                if let Some(ix) = g.ebene.filter(|i| *i != usize::MAX) {
                    neu_genannt.push(format!("Ich berücksichtige nur das {}.", self.book.level_name(ix)));
                }
            }
            if let Some(mm) = delta.filter(|d| g.delta == Some(*d)) {
                let wert = mm.to_string().replace('.', ",");
                neu_genannt.push(format!("Die Rohöffnungen sollen je {wert} mm breiter werden."));
            }
            if let Some(i) = id.filter(|i| g.ausnahme == Some(*i)) {
                neu_genannt.push(format!("F-{i:02} im Bad bleibt unverändert."));
            } else if let Some(i) = id.filter(|_| g.garten && g.seite.is_some() && g.bad_offen()) {
                neu_genannt.push(format!("Die Seite bei F-{i:02} ist die Gartenseite."));
            }
            if !neu_genannt.is_empty() {
                if bisher.is_some() && bisher == g.frage() && g.garten && g.seite.is_none() {
                    text = if delta.is_some() {
                        "Markiere noch ein Fenster auf der Gartenseite oder nenne seine Nummer.".into()
                    } else {
                        "Welche der markierten Seiten liegt am Garten?".into()
                    };
                }
                neu_genannt.push(text);
                text = neu_genannt.join(" ").trim_end().to_owned();
            }
        }
        if g.nur_folgen && !text.is_empty() {
            text = format!("Nur Vorschau. Die Fenster bleiben unverändert. {text}");
        }
        self.agentenlauf.fenster = g;
        Some(text)
    }
    pub(crate) fn fenster_planfolge(&self) -> Option<&super::folge::Folge> {
        let g = &self.agentenlauf.fenster;
        if g.stand != Some(marke(self)) {
            return None;
        }
        g.bild.as_ref()?.plan.as_ref()
    }
    pub(crate) fn fenster_panel(&mut self, ui: &mut Ui) -> Option<String> {
        if !self.agentenlauf.fenster.aktiv {
            return None;
        }
        let mut g = std::mem::take(&mut self.agentenlauf.fenster);
        let mut notiz = None;
        if g.stand == Some(marke(self)) {
            notiz = g.anzeigen(self, ui);
        } else {
            ui.spinner();
        }
        self.agentenlauf.fenster = g;
        notiz
    }
}
impl Gespraech {
    fn anzeigen(&mut self, p: &mut Plan, ui: &mut Ui) -> Option<String> {
        let mut neu = false;
        ui.separator();
        let titel = self
            .ebene
            .filter(|i| *i != usize::MAX)
            .map(|i| p.book.level_name(i))
            .unwrap_or_else(|| "Alle Geschosse".into());
        ui.horizontal_wrapped(|ui| {
            ui.strong("Fenster");
            let ebene = self.ebene;
            ComboBox::from_id_salt("Fenstergeschoss")
                .selected_text(titel)
                .show_ui(ui, |ui| {
                    neu |= ui.selectable_value(&mut self.ebene, None, "Alle Geschosse").changed();
                    for i in self.fenster.iter().map(|f| f.ebene).collect::<BTreeSet<_>>() {
                        neu |= ui
                            .selectable_value(&mut self.ebene, Some(i), p.book.level_name(i))
                            .changed();
                    }
                });
            self.ast_oeffnen |= self.ebene != ebene;
            if self.garten && self.seite.is_some() && ui.link("Seite ändern").clicked() {
                self.seite = None;
                self.fokus = None;
                self.ausnahme = None;
                self.ansicht = 0;
                neu = true;
            }
        });
        if let Some(t) = self.frage() {
            ui.label(t);
        }
        if let Some(m) = self.delta {
            ui.label(format!("Rohbaubreite {m:+} mm · Mitte bleibt fest").replace('.', ","));
        }
        if self.lauf.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label("Ich prüfe die Fenster und ihre Anschlüsse am Modell.");
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(180));
        }
        if let Some(t) = &self.fehler {
            ui.colored_label(crate::app::RED, t);
        }
        if self.bad_offen() && ui.button("Keines davon ist im Bad").clicked() {
            self.ausnahme = Some(0);
            neu = true
        }
        if ui.checkbox(&mut self.plaene, "Betroffene Pläne vorbereiten").changed() {
            neu = true;
        }
        if !p.agentenlauf.offen && ui.link("In der Vorschlagsmappe prüfen").clicked() {
            p.fachmappe_oeffnen(None);
        }
        let mut einzeln = None;
        if let Some(b) = &self.bild {
            ui.label(b.folge());
            for d in &b.diff {
                let id = d.alt.id;
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .link(format!("F-{id:02} · {} → {}", mm(&d.alt), mm(&d.neu)))
                        .clicked()
                    {
                        self.fokus = Some(id);
                        p.meldung_zeigen(p.book.level(id), id);
                        p.agent_oeffnen();
                    }
                    if b.diff.len() > 1
                        && !self.nur_folgen
                        && ui
                            .small_button(if self.plaene {
                                "Einzeln ohne Pläne"
                            } else {
                                "Einzeln annehmen"
                            })
                            .clicked()
                    {
                        einzeln = Some(id);
                    }
                    if b.diff.len() > 1 && ui.small_button("Nur dieses").clicked() {
                        self.abgelehnt
                            .extend(b.diff.iter().filter(|x| x.alt.id != id).map(|d| d.alt.id));
                        neu = true;
                    }
                    if b.diff.len() > 1 && ui.small_button("Ausnehmen").clicked() {
                        self.abgelehnt.insert(id);
                        neu = true;
                    }
                });
                if !d.anschluesse.is_empty() {
                    ui.small(format!("W-{:02} · {}", d.alt.host, d.anschluesse));
                }
            }
            if p.agentenlauf.offen {
                if let Some(n) = self.ausnahme.filter(|n| *n != 0) {
                    ui.label(format!("F-{n:02} · Bad bleibt unverändert"));
                }
                if self.nur_folgen {
                    ui.strong("Nur Vorschau · keine Übernahme");
                }
            }
            if !b.wirkung.is_empty() {
                ui.collapsing("Weitere Auswirkungen", |ui| {
                    for w in &b.wirkung {
                        if ui.link(&w.text).clicked() {
                            w.zeigen(p);
                            if w.ort.is_some() {
                                p.agent_oeffnen();
                            }
                        }
                    }
                });
            }
            if let Some(t) = &b.kosten {
                if ui.link(t).clicked() {
                    p.run_entry_action(crate::einstieg::Action::Costs);
                }
            }
            if let Some(f) = &b.plan {
                ui.small("Die Blätter gelten nur für die gewählte Fenstergruppe. Bei Einzelübernahme wird die Restgruppe neu geprüft.");
                if p.agentenlauf.offen && crate::bereich::arbeitsbreite(ui.ctx(), 420.) >= 980. {
                    ui.label(&f.befund);
                } else if p.agentenlauf.offen {
                    f.zeigen(ui);
                } else {
                    ui.collapsing("Planfolge", |ui| f.zeigen(ui));
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.link("Bauphysik prüfen").clicked() {
                    p.open_analysis();
                }
                if ui.link("Rechenstände").clicked() {
                    p.run_entry_action(crate::einstieg::Action::Entscheidungen);
                }
            });
        }
        for f in &self.fenster {
            if self.abgelehnt.contains(&f.alt.id) || self.ausnahme == Some(f.alt.id) || (self.bad && f.bad) {
                ui.horizontal_wrapped(|ui| {
                    ui.small(format!("Unverändert · {}", f.name(&p.book)));
                    if self.abgelehnt.contains(&f.alt.id) && ui.link("Neu prüfen").clicked() {
                        self.abgelehnt.remove(&f.alt.id);
                        neu = true;
                    }
                });
            }
        }
        if !neu {
            if self.bild.is_some() {
                ui.horizontal_wrapped(|ui| {
                    for (i, t) in ["Grundriss", "Schnitt", "3D"].iter().enumerate() {
                        ui.selectable_value(&mut self.ansicht, i, *t);
                    }
                });
            }
            if let Some(f) = bild::zeigen(self, p, ui) {
                let vorher = (self.seite, self.ausnahme, self.auswahl.clone());
                self.waehlen(&f);
                neu = vorher != (self.seite, self.ausnahme, self.auswahl.clone());
                if self.fokus == Some(f.alt.id) {
                    p.meldung_zeigen(f.ebene, f.alt.id);
                    p.agent_oeffnen();
                }
            }
        }
        if let Some(id) = einzeln.filter(|_| !neu) {
            return Some(match self.annehmen(p, Some(id)) {
                Ok(()) => format!("F-{id:02} übernommen. Ich prüfe die übrigen Fenster erneut."),
                Err(e) => e,
            });
        }
        let mut notiz = None;
        ui.horizontal_wrapped(|ui| {
            if self.nur_folgen {
                ui.label("Nur Vorschau · keine Übernahme");
                if ui.button("Zur Entscheidung").clicked() {
                    self.nur_folgen = false;
                }
            }
            if !self.nur_folgen
                && !neu
                && self
                    .bild
                    .as_ref()
                    .is_some_and(|b| b.plan.as_ref().is_none_or(|f| f.bereit()))
                && ui
                    .button(if self.plaene {
                        "Mit Plänen annehmen"
                    } else {
                        "Annehmen"
                    })
                    .clicked()
            {
                notiz = Some(match self.uebernehmen(p) {
                    Ok(()) => "Auswahl gemeinsam übernommen. Strg+Z nimmt die Gruppe zurück.".into(),
                    Err(e) => e,
                });
            }
            if ui.button("Maß ändern").clicked() {
                p.prompt = "um ".into();
                p.agent_oeffnen();
            }
            if ui.button("Ablehnen").clicked() {
                *self = Self::default();
                notiz = Some("Vorschlag verworfen.".into());
            }
        });
        if neu && self.aktiv {
            self.neu(p, Some(ui.ctx()));
        }
        notiz
    }
}

/// Synthetisches Haus ohne benannte Gartenseite. Die Fensterprobe wählt
/// ausdrücklich die obere Außenwand und das rechte Fenster als Bad aus.
pub(crate) fn probe(p: &mut Plan, c: &Context, index: usize) {
    let sagen = |p: &mut Plan, t: &str| {
        p.prompt = t.into();
        p.agent_senden(c);
    };
    match index {
        0 => {
            p.entry.open = false;
            let haus = &crate::referenzwohnhaus::GEBAEUDE;
            p.show_reference(haus, crate::referenzgebaeude::bauen(haus).expect("Referenzwohnhaus"));
            p.ng.auto = false;
            p.perspective = false;
            p.fit = true;
            p.notice = None;
            p.agent_oeffnen();
            sagen(
                p,
                "Was fehlt diesem Haus noch bis zum Werkplan? Bereite alles vor, was du schon kannst.",
            );
        }
        1 => {
            p.agentenlauf.offen = true;
        }
        2 => {
            p.agentenlauf.offen = false;
            p.agent_oeffnen();
            sagen(p, "Mach die Fenster auf der Gartenseite breiter. Das im Bad bleibt so.");
            sagen(p, "Nur im Obergeschoss");
            sagen(p, "um 20 Zentimeter");
        }
        3 => {
            let mut ids: Vec<_> = p
                .agentenlauf
                .fenster
                .kandidaten()
                .filter(|f| f.alt.a.y.abs() < 0.001 && f.alt.b.y.abs() < 0.001)
                .collect();
            ids.sort_by(|a, b| a.alt.a.x.total_cmp(&b.alt.a.x));
            let (seite, bad) = (
                ids.first().expect("Gartenseite").alt.id,
                ids.last().expect("Bad").alt.id,
            );
            sagen(p, &format!("Die Seite bei F-{seite}"));
            sagen(p, &format!("Das Bad ist bei F-{bad}"));
            sagen(p, "Was ändert sich dadurch?");
        }
        4 | 5 => {
            p.agentenlauf.fenster.ansicht = index - 3;
        }
        6 => {
            let mut g = std::mem::take(&mut p.agentenlauf.fenster);
            let fenster = auswahl(&p.doc, &p.book);
            let ids = g.gewaehlt();
            let bad = g.ausnahme.expect("Bad muss geklärt sein");
            assert_eq!(ids.len(), 2);
            assert!(!ids.contains(&bad));
            let stand = p.revision.current();
            g.uebernehmen(p).expect("Fenster übernehmen");
            let nachher = auswahl(&p.doc, &p.book);
            for f in &fenster {
                let neu = nachher.iter().find(|x| x.alt.id == f.alt.id).unwrap();
                if ids.contains(&f.alt.id) {
                    assert!(f.ebene == 2 && (neu.breite() - f.breite() - 0.2).abs() < 1e-6);
                } else {
                    assert_eq!(f, neu);
                }
            }
            p.history(false);
            assert_eq!(p.revision.current(), stand);
            assert_eq!(fenster, auswahl(&p.doc, &p.book));
            assert!(p.fenster_im_baum(true).1.is_empty());
            let auswahl = (p.sel, p.highlighted());
            p.agent_oeffnen();
            sagen(p, "Mach die Fenster auf der Gartenseite breiter.");
            sagen(p, "Nur im Obergeschoss");
            assert_eq!(p.fenster_im_baum(true).0, Some(2));
            assert_eq!(p.fenster_im_baum(true).0, None);
            sagen(p, "Abbrechen");
            assert!(p.fenster_im_baum(true).1.is_empty() && p.agentenlauf.fenster.kontext(p).is_none());
            assert_eq!((p.sel, p.highlighted()), auswahl);
            println!("Übernahme und Rücknahme am Programmeinstieg geprüft · Fenster {ids:?} · Bad {bad}");
            sagen(p,"Mach die Fenster auf der Gartenseite im 1. OG um 20 cm breiter, außer im Bad. Prüfe, was das für die Bauphysik und die Kosten bedeutet, und bereite die betroffenen Pläne vor.");
            sagen(p, "Die Seite bei F-30");
            sagen(p, "Das Bad ist bei F-32");
            sagen(p, "Die Fenster noch nicht übernehmen, zeig mir nur die Folgen.");
            p.fachmappe_oeffnen(None);
        }
        7 => {
            let mut g = std::mem::take(&mut p.agentenlauf.fenster);
            assert!(g.nur_folgen && g.plaene && g.uebernehmen(p).is_err());
            let vor = (auswahl(&p.doc, &p.book), p.book.sheets.clone(), p.revision.current());
            assert_eq!(g.gewaehlt(), [30, 31]);
            println!("Gemeinsame Folge · {}", g.antwort());
            g.nur_folgen = false;
            g.uebernehmen(p).expect("Fenster und Plansatz");
            assert!(p.book.sheets != vor.1 && auswahl(&p.doc, &p.book) != vor.0);
            p.history(false);
            assert!(p.revision.current() == vor.2 && p.book.sheets == vor.1 && auswahl(&p.doc, &p.book) == vor.0);
            p.agentenlauf.offen = false;
            p.raumfolge_probe(c).expect("Raumfolge");
        }
        8 => p.raumfolge_abschluss().expect("Ausbau und Pläne"),
        _ => {}
    }
}
pub(crate) fn bereit(p: &Plan, i: usize) -> bool {
    if i == 7 {
        return p.raumfolge_bereit();
    }
    if i < 2 {
        p.agentenlauf.abgeglichen(p.modellrevision())
            && p.agentenlauf
                .liste
                .finde("plaene/ausfuehrung")
                .and_then(|e| e.vorschlag())
                .is_some()
    } else if i == 2 {
        p.agentenlauf.fenster.frage().is_some()
    } else {
        p.agentenlauf.fenster.bild.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn garten_og_bad_und_ruecknahme() -> R<()> {
        use super::super::wirkung_kosten::{vergleich, Grund};
        use crate::mitrechnung::kosten::Gebaeudekosten;
        let leer = Gebaeudekosten::default();
        let vorschlag = Gebaeudekosten {
            gezaehlt: 1,
            vorschlaege: 1,
            ..Default::default()
        };
        assert_eq!(
            vergleich(&vorschlag, &leer),
            Err([vec![Grund::Katalog(1)], vec![Grund::Leer]])
        );
        assert_eq!(
            vergleich(&leer, &vorschlag),
            Err([vec![Grund::Leer], vec![Grund::Katalog(1)]])
        );
        // Je eine einzige Position des erfundenen KOS-05-Katalogs,
        // einmal im Projekt gewählt und einmal noch als Vorschlag.
        use crate::mitrechnung::{
            kosten::{self, Herkunft},
            mengenliste::Speicher,
            Abbruch,
        };
        let (doc, book) = kosten::tests::innenputz_ohne_preis();
        let k = kosten::katalog::fuer(&book);
        let g = kosten::gebaeude(&mut Speicher::default(), &doc, &book, k.as_deref(), &Abbruch::default()).unwrap();
        let mut teil = g
            .bauteile
            .into_iter()
            .find(|t| t.vollstaendig() && t.cent() > 0)
            .unwrap();
        teil.herkunft = Herkunft::Gewaehlt;
        for z in &mut teil.zeilen {
            z.leistung = "Prüfposition".into();
        }
        let gewaehlt = Gebaeudekosten {
            gezaehlt: 1,
            netto: teil.cent(),
            bauteile: vec![teil],
            ..Default::default()
        };
        let mut offen = gewaehlt.clone();
        offen.bauteile[0].herkunft = Herkunft::Vorschlag;
        offen.vorschlaege = 1;
        assert_eq!(vergleich(&offen, &gewaehlt), Err([vec![Grund::Katalog(1)], vec![]]));
        assert_eq!(vergleich(&gewaehlt, &offen), Err([vec![], vec![Grund::Katalog(1)]]));
        assert_eq!(vergleich(&gewaehlt, &gewaehlt), Ok((gewaehlt.netto, gewaehlt.netto)));
        let c = Context::default();
        let mut p = Box::new(Plan::new(&c));
        p.konto.starten(true);
        p.prompt = "Was fehlt bis zum Werkplan? Bitte noch nichts vorbereiten.".into();
        p.agent_senden(&c);
        assert!(p.offenliste.open && !p.agentenlauf.werkplan && !p.agentenlauf.an);
        p.offenliste.open = false;
        probe(&mut p, &c, 0);
        assert!(p.agentenlauf.werkplan && p.agentenlauf.an);
        for (t, aktiv) in [("Pausiere bitte", false), ("Mach weiter", true)] {
            p.prompt = t.into();
            p.agent_senden(&c);
            assert_eq!(p.agentenlauf.an, aktiv);
        }
        let vor = p.back.len();
        let start = std::time::Instant::now();
        while !bereit(&p, 0) {
            p.agentenlauf_takt(None);
            if start.elapsed().as_secs() > 150
                || p.agentenlauf.fehler.is_some()
                || p.agentenlauf.ruhig(p.modellrevision()) && !bereit(&p, 0)
            {
                let fragen: Vec<_> = p
                    .agentenlauf
                    .liste
                    .eintraege
                    .iter()
                    .filter(|e| e.aufgabe.rolle == "plaene")
                    .map(|e| e.frage())
                    .collect();
                panic!("Planbuch {fragen:?} {:?}", p.agentenlauf.fehler);
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        let liste = p.offenliste.liste(p.modellrevision()).unwrap();
        assert!(!p.offenliste.open && !p.agentenlauf.offen);
        for e in liste
            .eintraege
            .iter()
            .filter(|e| e.entscheidung.is_some() || !e.pruefbar)
        {
            assert!(p.agentenlauf.liste.finde(&e.schluessel).is_none());
        }
        let key = "plaene/ausfuehrung".to_string();
        let v = p.agentenlauf.liste.finde(&key).unwrap().vorschlag().unwrap();
        assert!(!v.bilder.is_empty());
        let alt = p.book.sheets.clone();
        let vorher = liste.eintraege.len();
        let frei = liste.eintraege.iter().filter(|e| e.entscheidung.is_some()).count();
        let unklar = liste.eintraege.iter().filter(|e| !e.pruefbar).count();
        assert_eq!(p.back.len(), vor);
        p.agenten_uebernehmen(&[key])?;
        let nach = crate::offenliste::ableiten(&p.doc, &p.book);
        let anzahl = nach.blaetter.iter().filter(|b| b.angelegt).count();
        println!(
            "Werkplan: {vorher} offen, {frei} persönlich, {unklar} nicht prüfbar. {anzahl} Blätter, danach {} offen.",
            nach.eintraege.len()
        );
        assert!(anzahl > 0 && p.back.len() == (vor + 1).min(100));
        assert!(p.apply_step(false)? && p.book.sheets == alt);
        probe(&mut p, &c, 2);
        let g = &p.agentenlauf.fenster;
        assert!(g.seite.is_none() && g.serie().is_none() && g.ebene == Some(2) && g.delta == Some(200.));
        probe(&mut p, &c, 3);
        use crate::rahmen::agent::Rolle;
        let verlauf = p.rahmen.agent.verlauf.len();
        assert_eq!(p.rahmen.agent.verlauf.last().unwrap().rolle, Rolle::Nutzer);
        while p.agentenlauf.fenster.lauf.is_some() {
            p.fenster_abholen(None);
            assert!(start.elapsed().as_secs() < 200);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let mut g = std::mem::take(&mut p.agentenlauf.fenster);
        let d = &g.bild.as_ref().ok_or_else(|| g.antwort())?.diff;
        assert_eq!(p.rahmen.agent.verlauf.len(), verlauf + 1);
        assert_eq!(p.rahmen.agent.verlauf[verlauf].rolle, Rolle::Agent);
        assert_eq!(p.book.agent.0[verlauf].text, g.antwort());
        assert_eq!(d.len(), 2);
        let ids = g.gewaehlt();
        println!("OG {:?}, Bad {:?}, Änderung {}", ids, g.ausnahme, g.antwort());
        assert!(d.iter().all(|d| !d.anschluesse.is_empty()));
        let vorher = auswahl(&p.doc, &p.book);
        let n = p.back.len();
        let teil = (SAMMLUNG.auswahl)(
            &json!({"vorgang":"breite","fenster":ids,"delta_mm":200}).to_string(),
            &[true, false],
        )?;
        assert_eq!(fachserie(&teil)?.fenster, [ids[0]]);
        assert_eq!((AUFTRAG.vorschau)(&p, &teil)?.aenderungen.len(), 1);
        let stand = p.revision.current();
        g.annehmen(&mut p, Some(ids[0]))?;
        assert!(g.bild.is_none());
        assert_eq!(g.gewaehlt(), [ids[1]]);
        for (f, neu) in vorher.iter().zip(auswahl(&p.doc, &p.book)) {
            if f.alt.id == ids[0] {
                assert!((neu.breite() - f.breite() - 0.2).abs() < 1e-6);
            } else {
                assert_eq!(f, &neu);
            }
        }
        assert!(p.apply_step(false)?);
        g.auswahl.clear();
        g.aktualisieren(&p, None);
        while g.lauf.is_some() {
            g.aktualisieren(&p, None);
            assert!(start.elapsed().as_secs() < 220);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(g.gewaehlt(), ids);
        g.uebernehmen(&mut p)?;
        let nachher = auswahl(&p.doc, &p.book);
        for f in &vorher {
            let neu = nachher.iter().find(|x| x.alt.id == f.alt.id).unwrap();
            if ids.contains(&f.alt.id) {
                assert_eq!(f.ebene, 2);
                assert!((neu.breite() - f.breite() - 0.2).abs() < 1e-6);
            } else {
                assert_eq!(f, neu);
            }
        }
        assert_eq!(p.back.len(), (n + 1).min(100));
        assert!(p.apply_step(false)?);
        assert_eq!(p.revision.current(), stand);
        assert_eq!(vorher, auswahl(&p.doc, &p.book));
        probe(&mut p, &c, 2);
        probe(&mut p, &c, 3);
        for i in [3, 6, 7, 8] {
            if i >= 6 {
                probe(&mut p, &c, i);
            }
            while i < 8 && !bereit(&p, i) {
                p.fenster_abholen(None);
                p.agent_beobachten();
                assert!(start.elapsed().as_secs() < 340, "{}", p.agentenlauf.fenster.antwort());
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
        probe(&mut p, &c, 0);
        p.agent_beobachten();
        let stand = p.revision.current();
        // Die Folgefrage gilt dem korrigierten Maß, auch wenn der erste
        // Arbeiter noch läuft oder seine Antwort schon bereit liegt.
        probe(&mut p, &c, 2);
        probe(&mut p, &c, 3);
        for text in ["um 2000 Zentimeter", "Was ändert sich dadurch?"] {
            p.prompt = text.into();
            p.agent_senden(&c);
        }
        let vor_fehler = p.rahmen.agent.verlauf.len();
        while p.agentenlauf.fenster.lauf.is_some() {
            p.fenster_abholen(None);
            assert!(start.elapsed().as_secs() < 235);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(p.agentenlauf.fenster.bild.is_none());
        assert_eq!(p.rahmen.agent.verlauf.len(), vor_fehler + 1);
        assert_eq!(p.rahmen.agent.verlauf[vor_fehler].rolle, Rolle::Fehler);
        for text in ["um 20 Zentimeter", "Abbrechen"] {
            p.prompt = text.into();
            p.agent_senden(&c);
        }
        let verworfen = p.rahmen.agent.verlauf.len();
        p.fenster_abholen(None);
        assert!(!p.agentenlauf.fenster.aktiv && p.agentenlauf.fenster.lauf.is_none());
        assert_eq!(p.rahmen.agent.verlauf.len(), verworfen);
        p.prompt = "Mach die Fenster bitte nicht breiter, zeig mir nur die Folgen".into();
        p.agent_senden(&c);
        let mut g = std::mem::take(&mut p.agentenlauf.fenster);
        assert!(g.nur_folgen && g.uebernehmen(&mut p).is_err());
        assert_eq!(p.revision.current(), stand);
        p.agentenlauf.abbrechen();
        assert!(!p.agentenlauf.an && !p.agentenlauf.werkplan && p.agentenlauf.liste.leer());
        Ok(())
    }
}
