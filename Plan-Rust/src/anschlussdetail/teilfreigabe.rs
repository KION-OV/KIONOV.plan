//! DET-06 · Teilfreigabe von Detailserien.
//!
//! Eine vorgeschlagene Serie zerfällt in Gruppen, siehe [`Gruppe`]. Über jede
//! wird für alle markierten Fenster gemeinsam entschieden, die Werte bleiben je
//! Fenster. Eine Entscheidung gilt nur für den Vorschlag, der dabei zu sehen
//! war. Wird er danach korrigiert, ist die Gruppe wieder offen.
//!
//! Hand und Agent bereiten Vorschläge über [`vorbereiten`] vor. Übernommen wird
//! mit [`Teilfreigabe`], als ein Schritt im Verlauf und nur von einer Person.
use super::{
    eingabe::voll,
    fachauftrag::{eintraege, titel},
    kurzhash, Abdichtung, Angabe, Grundlage, R,
};
use crate::{
    anschlusskante::{aus, zahl, Einbau},
    anschlussserie::{feld, gemeinsam},
    app::Plan,
    detail::{Basis, Book, Draft, Note, Spec},
    detailauftrag::Durch,
    kern::Doc,
    werkstatt::checked_group,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod anzeige;
#[cfg(test)]
mod bedientest;
mod fachauftrag;
#[cfg(test)]
mod tests;

pub(crate) use anzeige::Bearbeiten;
pub(crate) use fachauftrag::FACHAUFTRAG;

// Felder in `detail::FIELDS`.
const RAHMENTIEFE: usize = 4;
const EINRUECKUNG: usize = 5;
const FUGE: usize = 6;
const ANSCHLAG: usize = 7;
const GLAS: usize = 8;
const UEBERSTAND: usize = 9;
const NEIGUNG: usize = 10;
/// Kleinere Unterschiede in Millimetern sind Rechenrauschen.
const GLEICH: f64 = 0.05;
/// Fuge und Anschlag teilen sich in den Freiräumen eine Quelle mit höchstens
/// 200 Zeichen.
const QUELLE_ZEICHEN: usize = 90;

/// Teil einer Detailserie, über den gemeinsam entschieden wird. Die Reihenfolge
/// folgt den Abhängigkeiten.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Gruppe {
    /// Rahmen in der Wand: Einrückung, Rahmentiefe, Fuge und Verglasung.
    Lage,
    /// Überdämmung des Rahmens, Dämmung der Fuge und Vorwandmontage.
    Daemmanschluss,
    /// Bänder, luftdichte Ebene und die übrigen Angaben aus DET-03.
    Abdichtung,
    /// Überstand und Neigung.
    Fensterbank,
}
impl Gruppe {
    pub(crate) const ALLE: [Self; 4] = [Self::Lage, Self::Daemmanschluss, Self::Abdichtung, Self::Fensterbank];
    pub(crate) fn titel(self) -> &'static str {
        match self {
            Self::Lage => "Lage",
            Self::Daemmanschluss => "Dämmanschluss",
            Self::Abdichtung => "Abdichtung",
            Self::Fensterbank => "Fensterbank",
        }
    }
    fn felder(self) -> &'static [usize] {
        match self {
            Self::Lage => &[EINRUECKUNG, RAHMENTIEFE, FUGE, GLAS],
            Self::Daemmanschluss => &[ANSCHLAG],
            Self::Abdichtung => &[],
            Self::Fensterbank => &[UEBERSTAND, NEIGUNG],
        }
    }
    /// Gruppen, auf denen diese aufbaut, mit dem Grund. Überstand und Neigung
    /// zählen ab der Außenfläche und stehen für sich.
    fn braucht(self) -> &'static [(Self, &'static str)] {
        match self {
            Self::Lage | Self::Fensterbank => &[],
            Self::Daemmanschluss => &[(Self::Lage, "Die Überdämmung zählt ab der Stockkante.")],
            Self::Abdichtung => &[
                (Self::Lage, "Bandbreite und Klebefläche folgen aus Fuge und Rahmenlage."),
                (
                    Self::Daemmanschluss,
                    "Das äußere Band liegt unter der Überdämmung und schließt an die Vorwandmontage an.",
                ),
            ],
        }
    }
    /// Nur die Angaben dieser Gruppe.
    fn auszug(self, a: &Abdichtung) -> Abdichtung {
        let mut out = Abdichtung::default();
        self.uebertragen(&mut out, a);
        out
    }
    /// Ersetzt in `ziel` die Angaben dieser Gruppe.
    fn uebertragen(self, ziel: &mut Abdichtung, von: &Abdichtung) {
        match self {
            Self::Lage | Self::Fensterbank => {}
            Self::Daemmanschluss => {
                ziel.fugendaemmung = von.fugendaemmung.clone();
                ziel.vorwand = von.vorwand.clone();
            }
            Self::Abdichtung => {
                *ziel = Abdichtung {
                    fugendaemmung: std::mem::take(&mut ziel.fugendaemmung),
                    vorwand: std::mem::take(&mut ziel.vorwand),
                    ..von.clone()
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Wahl {
    #[default]
    Offen,
    Uebernehmen,
    Zurueckweisen,
}
/// Entscheidung über eine Gruppe.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Entscheid {
    pub wahl: Wahl,
    /// Womit die Gruppe geprüft wurde. Pflicht für die Übernahme.
    pub quelle: String,
    /// Warum sie zurückgewiesen wurde, freiwillig.
    pub grund: String,
    /// Vorschlag, dem die Entscheidung gilt.
    pub stand: String,
}

/// Vorgeschlagene Angaben zu Dämmung und Abdichtung eines Fensters.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Eingabevorschlag {
    /// Gespeicherte Angaben, aus denen der Vorschlag entstanden ist.
    pub vorher: Abdichtung,
    pub neu: Abdichtung,
}

/// Vorschlag für ein Fenster: Maße aus dem Detailstudio und Angaben.
#[derive(Clone, Copy)]
pub(crate) struct Vorschlag<'a> {
    pub draft: &'a Draft,
    pub eingabe: Option<&'a Eingabevorschlag>,
}
impl Vorschlag<'_> {
    pub(crate) fn id(&self) -> u32 {
        self.draft.base.id
    }
    fn felder(&self, g: Gruppe) -> Vec<usize> {
        let d = self.draft;
        g.felder().iter().copied().filter(|&k| d.was.get(k) != d.spec.get(k)).collect()
    }
    fn angaben(&self, g: Gruppe) -> [Abdichtung; 2] {
        self.eingabe.map_or_else(Default::default, |e| [g.auszug(&e.vorher), g.auszug(&e.neu)])
    }
    pub(crate) fn geaendert(&self, g: Gruppe) -> bool {
        let [alt, neu] = self.angaben(g);
        !self.felder(g).is_empty() || alt != neu
    }
    fn inhalt(&self, g: Gruppe) -> String {
        let d = self.draft;
        let masse: Vec<_> = g.felder().iter().map(|&k| (d.was.get(k), d.spec.get(k))).collect();
        let angaben = serde_json::to_string(&self.angaben(g)).unwrap_or_default();
        format!("{}|{masse:?}|{angaben}\n", self.id())
    }
    /// Entwurf, der außer den genannten Gruppen den Bestand behält.
    pub(crate) fn nur(&self, gruppen: &BTreeSet<Gruppe>) -> Draft {
        let mut d = self.draft.clone();
        for g in Gruppe::ALLE.iter().filter(|g| !gruppen.contains(g)) {
            for &k in g.felder() {
                let alt = d.was.get(k);
                *d.spec.value(k) = alt;
                if let Some(s) = &mut d.suggested {
                    *s.value(k) = alt;
                }
            }
        }
        d
    }
    /// Änderungen einer Gruppe als Merkmal, Bestand und Vorschlag. Die Maße des
    /// Bestands stehen so da, wie sie am Fenster wirken.
    pub(crate) fn zeilen(&self, g: Gruppe, book: &Book) -> Vec<[String; 3]> {
        let d = self.draft;
        let wirksam = aus(&d.base, &d.was, book, book.freiraeume.zu(self.id())).ok().map(|f| f.einbau);
        let mut out: Vec<[String; 3]> = self
            .felder(g)
            .into_iter()
            .map(|k| {
                let mut alt: Vec<f64> = wirksam.as_ref().map(|e| am_fenster(e, k)).unwrap_or_default();
                if alt.is_empty() {
                    alt.push(d.was.get(k) as f64);
                }
                alt.dedup_by(|a, b| (*a - *b).abs() < GLEICH);
                let einheit = if k == NEIGUNG { "°" } else { "mm" };
                let alt = alt.into_iter().map(zahl).collect::<Vec<_>>().join(" / ");
                [feld(k).to_owned(), format!("{alt} {einheit}"), format!("{} {einheit}", zahl(d.spec.get(k) as f64))]
            })
            .collect();
        let [alt, neu] = self.angaben(g).map(|a| {
            let mut werte: BTreeMap<Vec<String>, String> = BTreeMap::new();
            eintraege(&serde_json::to_value(a).unwrap_or_default(), &mut Vec::new(), &mut werte);
            werte
        });
        let pfade: BTreeSet<&Vec<String>> = alt.keys().chain(neu.keys()).collect();
        for pfad in pfade {
            let (a, n) = (alt.get(pfad), neu.get(pfad));
            if a != n {
                let wert = |w: Option<&String>| w.cloned().unwrap_or_else(|| "offen".into());
                out.push([titel(pfad), wert(a), wert(n)]);
            }
        }
        out
    }
}
/// Wirksame Maße zu einem Feld, je Anschluss.
fn am_fenster(e: &Einbau, k: usize) -> Vec<f64> {
    match k {
        RAHMENTIEFE => vec![e.rahmentiefe.mm],
        FUGE => vec![e.fuge_seitlich.mm, e.fuge_oben.mm, e.fuge_unten.mm],
        ANSCHLAG => vec![e.anschlag_seitlich.mm, e.anschlag_oben.mm],
        _ => vec![],
    }
}

/// Stand einer Gruppe in der markierten Serie.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gruppenlage {
    pub gruppe: Gruppe,
    /// Fenster, an denen sie etwas ändert.
    pub fenster: Vec<u32>,
    /// Gültige Entscheidung. Nach einer Korrektur wieder offen.
    pub wahl: Wahl,
    /// Der Vorschlag hat sich seit der Entscheidung geändert.
    pub ueberholt: bool,
    /// Voraussetzung, die nicht mit übernommen wird, und was das bedeutet.
    pub haengt: Option<(Gruppe, String)>,
    pub stand: String,
}

/// Alle Gruppen, die in der Serie vorkommen.
pub(crate) fn lagen(entscheide: &BTreeMap<Gruppe, Entscheid>, serie: &[Vorschlag]) -> Vec<Gruppenlage> {
    let mut out: Vec<Gruppenlage> = Vec::new();
    for g in Gruppe::ALLE {
        let fenster: Vec<u32> = serie.iter().filter(|v| v.geaendert(g)).map(|v| v.id()).collect();
        if fenster.is_empty() {
            continue;
        }
        // Zum Geprüften gehören auch die Gruppen, auf denen diese aufbaut.
        let teile = g.braucht().iter().map(|(b, _)| *b).chain([g]);
        let text: String = teile.flat_map(|t| serie.iter().map(move |v| v.inhalt(t))).collect();
        let stand = kurzhash(&text);
        let e = entscheide.get(&g).cloned().unwrap_or_default();
        let ueberholt = e.wahl != Wahl::Offen && e.stand != stand;
        // Ohne Änderung in der Voraussetzung gilt dort der Bestand.
        let haengt = g.braucht().iter().find_map(|(b, warum)| {
            let l = out.iter().find(|l| l.gruppe == *b)?;
            let lage = match l.wahl {
                Wahl::Zurueckweisen => "Diese Gruppe ist zurückgewiesen.",
                Wahl::Offen => "Darüber ist noch nicht entschieden.",
                Wahl::Uebernehmen if l.haengt.is_some() => "Diese Gruppe lässt sich so nicht übernehmen.",
                Wahl::Uebernehmen => return None,
            };
            Some((*b, format!("„{}“ hängt an „{}“. {lage} {warum}", g.titel(), b.titel())))
        });
        let wahl = if ueberholt { Wahl::Offen } else { e.wahl };
        out.push(Gruppenlage { gruppe: g, fenster, wahl, ueberholt, haengt, stand });
    }
    out
}
/// Größte Auswahl aus den zur Übernahme gewählten Gruppen, die für sich steht.
pub(crate) fn passende_auswahl(lagen: &[Gruppenlage]) -> BTreeSet<Gruppe> {
    lagen.iter().filter(|l| l.wahl == Wahl::Uebernehmen && l.haengt.is_none()).map(|l| l.gruppe).collect()
}
fn namen<'a>(gruppen: impl IntoIterator<Item = &'a Gruppe>) -> String {
    gruppen.into_iter().map(|g| g.titel()).collect::<Vec<_>>().join(", ")
}

/// Entscheidungen und Angaben zur offenen Serie. Sie gehören wie die Entwürfe
/// im Detailstudio zur Sitzung und nicht zum Projekt.
#[derive(Default)]
pub(crate) struct Gruppenwahl {
    pub entscheide: BTreeMap<Gruppe, Entscheid>,
    pub eingaben: BTreeMap<u32, Eingabevorschlag>,
    /// Prüfende Person.
    pub name: String,
    /// Stand vor dem letzten Vorschlag des Agenten.
    vorher: Option<Box<fachauftrag::Sicherung>>,
}
impl Gruppenwahl {
    pub(crate) fn vorschlaege<'a>(
        &'a self,
        drafts: &'a BTreeMap<u32, Draft>,
        ids: &BTreeSet<u32>,
    ) -> Vec<Vorschlag<'a>> {
        let zu = |id| Some(Vorschlag { draft: drafts.get(id)?, eingabe: self.eingaben.get(id) });
        ids.iter().filter_map(zu).collect()
    }
    /// Neue Serie. Frühere Entscheidungen gelten nicht weiter.
    pub(crate) fn beginnen(&mut self, book: &Book, ids: &[u32], vorlage: Option<u32>) {
        self.entscheide.clear();
        for &id in ids {
            self.eingaben.remove(&id);
            if let Some(e) = vorlage.filter(|v| *v != id).and_then(|v| aus_vorlage(book, v, id)) {
                self.eingaben.insert(id, e);
            }
        }
    }
    /// Sobald entschieden wurde oder Angaben vorliegen, gilt die Teilfreigabe.
    pub(crate) fn noetig(&self, ids: &BTreeSet<u32>) -> bool {
        self.entscheide.values().any(|e| e.wahl != Wahl::Offen) || ids.iter().any(|id| self.eingaben.contains_key(id))
    }
    /// Angaben ohne Entwurf gehören zu einem verworfenen Vorschlag.
    pub(crate) fn aufraeumen(&mut self, drafts: &BTreeMap<u32, Draft>) {
        self.eingaben.retain(|id, _| drafts.contains_key(id));
        if drafts.is_empty() {
            self.entscheide.clear();
        }
    }
    /// Hält die Entscheidung am gezeigten Vorschlag fest.
    pub(crate) fn entscheiden(&mut self, l: &Gruppenlage, wahl: Wahl) {
        let e = self.entscheide.entry(l.gruppe).or_default();
        (e.wahl, e.stand) = (wahl, l.stand.clone());
    }
    /// Nimmt die Gruppen zurück, deren Voraussetzung fehlt. Sie bleiben offen.
    pub(crate) fn anpassen(&mut self, lagen: &[Gruppenlage]) {
        let gut = passende_auswahl(lagen);
        for l in lagen.iter().filter(|l| l.wahl == Wahl::Uebernehmen && !gut.contains(&l.gruppe)) {
            self.entscheiden(l, Wahl::Offen);
        }
    }
    /// Entwurf ohne die zurückgewiesenen Gruppen, für Zeichnung und Tabelle.
    pub(crate) fn ergebnis(&self, drafts: &BTreeMap<u32, Draft>, ids: &BTreeSet<u32>, d: &Draft) -> Draft {
        let weg: BTreeSet<Gruppe> = lagen(&self.entscheide, &self.vorschlaege(drafts, ids))
            .into_iter()
            .filter(|l| l.wahl == Wahl::Zurueckweisen)
            .map(|l| l.gruppe)
            .collect();
        let bleibt = Gruppe::ALLE.into_iter().filter(|g| !weg.contains(g)).collect();
        Vorschlag { draft: d, eingabe: None }.nur(&bleibt)
    }
}

/// Fachoperation: übernimmt die gewählten Gruppen aller Fenster gemeinsam oder
/// gar nichts.
pub(crate) struct Teilfreigabe<'a> {
    pub serie: Vec<Vorschlag<'a>>,
    pub entscheide: &'a BTreeMap<Gruppe, Entscheid>,
    pub name: &'a str,
    pub durch: Durch,
}
impl Teilfreigabe<'_> {
    /// Neuer Projektstand und Meldung, ohne etwas zu ändern.
    pub(crate) fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Doc, Book, String)> {
        if self.durch == Durch::Agent {
            return Err("Ein Agent kann keine Gruppe freigeben. Das entscheidet eine Person.".into());
        }
        if self.serie.is_empty() {
            return Err("Fenster zur Übernahme markieren.".into());
        }
        let lagen = lagen(self.entscheide, &self.serie);
        if let Some(l) = lagen.iter().find(|l| l.ueberholt) {
            return Err(format!("„{}“ wurde nach der Entscheidung geändert. Bitte neu prüfen.", l.gruppe.titel()));
        }
        let gewaehlt = passende_auswahl(&lagen);
        let gehindert = lagen.iter().filter(|l| l.wahl == Wahl::Uebernehmen).find_map(|l| l.haengt.as_ref());
        if let Some((_, warum)) = gehindert {
            let statt = if gewaehlt.is_empty() {
                "Ohne sie passt keine der gewählten Gruppen.".to_owned()
            } else {
                format!("Passende Auswahl: {}.", namen(&gewaehlt))
            };
            return Err(format!("{warum} {statt}"));
        }
        if gewaehlt.is_empty() {
            return Err("Mindestens eine Gruppe übernehmen. „Verwerfen“ entfernt einen ganzen Vorschlag.".into());
        }
        let quelle = |g: Gruppe| self.entscheide.get(&g).map_or("", |e| e.quelle.trim());
        for &g in &gewaehlt {
            if !voll(quelle(g)) {
                return Err(format!("„{}“: Die Quelle der Prüfung fehlt.", g.titel()));
            }
            if quelle(g).chars().count() > QUELLE_ZEICHEN {
                return Err(format!("„{}“: Die Quelle ist länger als {QUELLE_ZEICHEN} Zeichen.", g.titel()));
            }
        }
        let name = self.name.trim();
        if !voll(name) || name.chars().count() > 80 {
            return Err("Name der prüfenden Person eintragen, bis 80 Zeichen.".into());
        }

        let mut masse = Vec::new();
        for v in &self.serie {
            let d = v.draft;
            if !d.fresh(doc, book) || v.eingabe.is_some_and(|e| e.vorher != gespeichert(book, v.id())) {
                return Err(format!("{} hat sich geändert. Vorschlag neu erstellen.", d.base.title()));
            }
            if gemeinsam(d) {
                let t = d.base.title();
                return Err(format!("{t} ändert auch Wand oder Platte. Bitte einzeln im Detail prüfen."));
            }
            let teil = v.nur(&gewaehlt);
            if teil.spec != teil.was {
                masse.push(teil);
            }
        }
        let bisher = book.history.last().map_or(0, |n| n.index);
        let (doc, mut neu) =
            if masse.is_empty() { (doc.clone(), book.clone()) } else { checked_group(doc, book, &masse)? };
        for v in &self.serie {
            let spec = v.nur(&gewaehlt).spec;
            for &g in &gewaehlt {
                nachziehen(&mut neu, &v.draft.base, &spec, &v.felder(g), quelle(g))?;
            }
            if let Some(e) = v.eingabe {
                let mut ziel = e.vorher.clone();
                for &g in &gewaehlt {
                    g.uebertragen(&mut ziel, &e.neu);
                    belegen(&mut ziel, &e.vorher, quelle(g), g);
                }
                let ziel = ziel.bereinigt();
                ziel.pruefe().map_err(|t| format!("{}: {t}", v.draft.base.title()))?;
                let mut detail = neu.anschlussdetails.zu(v.id()).cloned().unwrap_or_default();
                detail.abdichtung = ziel;
                neu.anschlussdetails.setzen(v.id(), detail);
            }
            self.vermerken(&mut neu, book, v, &lagen, bisher, name);
        }
        let mut teile = Vec::new();
        for (wahl, text) in [
            (Wahl::Uebernehmen, "übernommen"),
            (Wahl::Zurueckweisen, "zurückgewiesen"),
            (Wahl::Offen, "bleibt offen"),
        ] {
            let g: Vec<Gruppe> = lagen.iter().filter(|l| l.wahl == wahl).map(|l| l.gruppe).collect();
            if !g.is_empty() {
                teile.push(format!("{} {text}", namen(&g)));
            }
        }
        Ok((doc, neu, format!("{} Fensterdetails · {}", self.serie.len(), teile.join(", "))))
    }

    /// Entscheidung mit Quelle und Person im Verlauf der Details. Zurückgewiesene
    /// Werte bleiben dort lesbar.
    fn vermerken(&self, neu: &mut Book, alt: &Book, v: &Vorschlag, lagen: &[Gruppenlage], bisher: u64, name: &str) {
        let mut zeilen = Vec::new();
        for l in lagen.iter().filter(|l| l.fenster.contains(&v.id())) {
            let e = self.entscheide.get(&l.gruppe).cloned().unwrap_or_default();
            let titel = l.gruppe.titel();
            zeilen.push(match l.wahl {
                Wahl::Uebernehmen => {
                    format!("Teilfreigabe   ·   {titel} übernommen. Quelle: {}. Geprüft von {name}", e.quelle.trim())
                }
                Wahl::Zurueckweisen => {
                    let werte = v.zeilen(l.gruppe, alt).into_iter().map(|[n, a, b]| format!("{n} {a} → {b}"));
                    let werte = werte.collect::<Vec<_>>().join(", ");
                    let grund = if voll(&e.grund) { format!(" Grund: {}.", e.grund.trim()) } else { String::new() };
                    format!("Teilfreigabe   ·   {titel} zurückgewiesen von {name}.{grund} Nicht übernommen: {werte}")
                }
                Wahl::Offen => format!("Teilfreigabe   ·   {titel} bleibt offen"),
            });
        }
        if zeilen.is_empty() {
            return;
        }
        if let Some(n) = neu.history.iter_mut().rev().find(|n| n.id == v.id() && n.index > bisher) {
            n.origin.extend(zeilen);
            return;
        }
        // Die Maße dieses Fensters bleiben gleich. Der Schritt braucht trotzdem
        // einen Eintrag.
        let d = v.draft;
        neu.history.push(Note {
            origin: zeilen,
            suggested: None,
            index: neu.history.last().map_or(1, |n| n.index.saturating_add(1)),
            id: d.base.id,
            wall: d.base.wall,
            changes: vec!["Teilfreigabe ohne geänderte Maße".into()],
            request: d.request.clone(),
            reason: d.reason.clone(),
            check: d.check.clone(),
            ai: d.ai,
            edited: d.edited,
            source: d.base.clone(),
            after: d.was.clone(),
        });
        if neu.history.len() > 250 {
            neu.history.remove(0);
        }
    }
}
fn gespeichert(book: &Book, id: u32) -> Abdichtung {
    book.anschlussdetails.zu(id).map(|d| d.abdichtung.clone()).unwrap_or_default()
}

/// Eingetragene Freiräume gehen vor das Detail (DET-02). Ein übernommenes Maß
/// gilt deshalb auch dort, sonst bliebe es wirkungslos.
fn nachziehen(book: &mut Book, b: &Basis, s: &Spec, felder: &[usize], quelle: &str) -> R<()> {
    let e = aus(b, s, book, book.freiraeume.zu(b.id))?.einbau;
    let weicht = |ist: f64, soll: f32| (ist - soll as f64).abs() > GLEICH;
    if felder.contains(&RAHMENTIEFE) && weicht(e.rahmentiefe.mm, s.frame) {
        return Err(format!(
            "{}: Die Rahmentiefe {} mm kommt aus dem Fenstertyp. Bitte dort ändern oder im Vorschlag zurücksetzen.",
            b.title(),
            zahl(e.rahmentiefe.mm)
        ));
    }
    let mut f = book.freiraeume.zu(b.id).cloned().unwrap_or_default();
    let vorher = f.clone();
    let soll = |v: f32| Some((v as f64 * 100.).round() / 100.);
    if felder.contains(&FUGE) {
        for (ist, ziel) in [
            (e.fuge_seitlich.mm, &mut f.fuge_seitlich),
            (e.fuge_oben.mm, &mut f.fuge_oben),
            (e.fuge_unten.mm, &mut f.fuge_unten),
        ] {
            if weicht(ist, s.gap) {
                *ziel = soll(s.gap);
            }
        }
        if f != vorher {
            let andere = f.anschlag_seitlich.is_some() || f.anschlag_oben.is_some();
            f.quelle = quelle_ergaenzen(&f.quelle, "Fuge", quelle, andere);
        }
    }
    let zwischen = f.clone();
    if felder.contains(&ANSCHLAG) {
        for (ist, ziel) in
            [(e.anschlag_seitlich.mm, &mut f.anschlag_seitlich), (e.anschlag_oben.mm, &mut f.anschlag_oben)]
        {
            if weicht(ist, s.overlap) {
                *ziel = soll(s.overlap);
            }
        }
        if f != zwischen {
            let andere = f.fuge_seitlich.is_some() || f.fuge_oben.is_some() || f.fuge_unten.is_some();
            f.quelle = quelle_ergaenzen(&f.quelle, "Anschlag", quelle, andere);
        }
    }
    if f != vorher {
        f.pruefe().map_err(|t| format!("{}: {t}", b.title()))?;
        book.freiraeume.eintragen(b.id, Some(f));
    }
    Ok(())
}
/// Die Freiräume führen eine gemeinsame Quelle. Bleibt ein Teil der Maße
/// stehen, behält er seinen Beleg, etwa „Aufmaß; Fuge: Einbauanleitung“.
fn quelle_ergaenzen(alt: &str, was: &str, neu: &str, andere: bool) -> String {
    // Der Strichpunkt trennt die Belege.
    let neu = neu.trim().replace(';', ",");
    if !andere || !voll(alt) || neu.is_empty() {
        return neu;
    }
    let eigene = format!("{was}: ");
    let einzeln = |t: &str| t.starts_with("Fuge: ") || t.starts_with("Anschlag: ");
    let mut teile: Vec<String> =
        alt.split("; ").filter(|t| !t.starts_with(&eigene)).map(str::to_owned).collect();
    // Sind Fuge und Anschlag einzeln belegt, gilt der frühere Sammelbeleg nicht mehr.
    if teile.iter().any(|t| einzeln(t)) {
        teile.retain(|t| einzeln(t));
    }
    teile.push(eigene + &neu);
    teile.join("; ")
}
/// Geänderte Angaben ohne eigene Quelle bekommen die Quelle der Prüfung.
/// Anforderungen brauchen ihren eigenen Beleg und bleiben sonst offen.
fn belegen(a: &mut Abdichtung, alt: &Abdichtung, quelle: &str, g: Gruppe) {
    let setze = |q: &mut String| {
        if !voll(q) {
            *q = quelle.to_owned();
        }
    };
    let angabe = |x: &mut Angabe, y: &Angabe| {
        if x != y && voll(&x.text) {
            setze(&mut x.quelle);
        }
    };
    match g {
        Gruppe::Lage | Gruppe::Fensterbank => {}
        Gruppe::Daemmanschluss => {
            angabe(&mut a.fugendaemmung, &alt.fugendaemmung);
            if a.vorwand != alt.vorwand && !a.vorwand.leer() {
                setze(&mut a.vorwand.quelle);
            }
        }
        Gruppe::Abdichtung => {
            angabe(&mut a.luftdichte_ebene, &alt.luftdichte_ebene);
            angabe(&mut a.schwelle, &alt.schwelle);
            angabe(&mut a.kasten, &alt.kasten);
            angabe(&mut a.laibungsprofil, &alt.laibungsprofil);
            for (baender, vorher) in [(&mut a.innen, &alt.innen), (&mut a.aussen, &alt.aussen)] {
                for (k, b) in baender.iter_mut().filter(|(_, b)| !b.leer()) {
                    if vorher.get(k) != Some(&*b) {
                        setze(&mut b.quelle);
                    }
                }
            }
        }
    }
}

/// Neue Werte für den Vorschlag eines Fensters. Nicht genannte bleiben.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Korrektur {
    pub teil: u32,
    /// Feld in `detail::FIELDS` und Wert.
    pub masse: BTreeMap<usize, f32>,
    /// Angaben zu Dämmung und Abdichtung, vollständig.
    pub eingabe: Option<Abdichtung>,
}

/// Fachoperation für Hand und Agent: legt einen Vorschlag an oder korrigiert
/// ihn. Das Projekt bleibt unverändert.
pub(crate) fn vorbereiten(
    doc: &Doc,
    book: &Book,
    bisher: Option<Vorschlag>,
    k: &Korrektur,
    durch: Durch,
) -> R<(Draft, Option<Eingabevorschlag>)> {
    let id = k.teil;
    let basis = Basis::read(book.plan(doc, id), id).filter(|b| b.window());
    let basis = basis.ok_or_else(|| format!("F-{id:02}: Dieses Fenster gibt es nicht."))?;
    let mut d = match bisher {
        Some(v) if !v.draft.fresh(doc, book) => {
            return Err(format!("F-{id:02} hat sich geändert. Vorschlag neu erstellen."));
        }
        Some(v) => v.draft.clone(),
        None => {
            let mut d = Draft::new(book, basis);
            d.request = "Vorschlag für die Detailserie".into();
            d.check = "Stimmen Lage, Dämmanschluss und Abdichtung mit den Unterlagen überein?".into();
            d
        }
    };
    if (d.was.total() - d.base.thickness).abs() > 0.05 {
        return Err(format!("F-{id:02} benötigt zuerst einen passenden Wandaufbau."));
    }
    for (&k, &wert) in &k.masse {
        if !(RAHMENTIEFE..=NEIGUNG).contains(&k) || !wert.is_finite() {
            return Err(format!("F-{id:02}: Dieses Maß gehört nicht zum Fensterdetail."));
        }
        *d.spec.value(k) = wert;
    }
    d.spec.validate(&d.base).map_err(|e| format!("F-{id:02}: {e}"))?;
    match durch {
        Durch::Agent => {
            d.ai = true;
            d.suggested = Some(d.spec.clone());
        }
        Durch::Hand => d.edited = true,
    }
    let vorher = gespeichert(book, id);
    let eingabe = match (&k.eingabe, bisher.and_then(|v| v.eingabe)) {
        (Some(a), _) => {
            a.pruefe().map_err(|e| format!("F-{id:02}: {e}"))?;
            Some(Eingabevorschlag { neu: a.bereinigt(), vorher })
        }
        (None, Some(e)) if e.vorher != vorher => {
            return Err(format!("F-{id:02}: Die Angaben zum Anschluss haben sich geändert. Bitte neu prüfen."));
        }
        (None, e) => e.cloned(),
    };
    Ok((d, eingabe.filter(|e| e.neu != e.vorher)))
}

/// Angaben eines Vorlagefensters für ein anderes. Nachweise gelten nur für ihr
/// eigenes Bauteil und werden nicht übertragen.
fn nach_vorlage(vorlage: &Abdichtung, bestand: &Abdichtung) -> Abdichtung {
    let mut neu = vorlage.clone();
    for (art, f) in &mut neu.anforderungen {
        f.nachweis = match bestand.anforderungen.get(art) {
            Some(b) if (&b.vorgabe, &b.quelle) == (&f.vorgabe, &f.quelle) => b.nachweis.clone(),
            _ => String::new(),
        };
    }
    neu
}

/// Vorschlag mit den Angaben eines anderen Fensters, falls sie abweichen.
fn aus_vorlage(book: &Book, von: u32, nach: u32) -> Option<Eingabevorschlag> {
    let vorher = gespeichert(book, nach);
    let neu = nach_vorlage(&gespeichert(book, von), &vorher).bereinigt();
    (neu != vorher).then_some(Eingabevorschlag { vorher, neu })
}

/// Modellstand mit den Maßen des Vorschlags, damit sich Angaben daran prüfen
/// lassen. Die Maße gelten dort noch als unbelegt.
pub(super) fn grundlage(doc: &Doc, book: &Book, d: &Draft) -> R<Grundlage> {
    if !d.fresh(doc, book) {
        return Err(format!("{} hat sich geändert. Vorschlag neu erstellen.", d.base.title()));
    }
    let mut b = book.clone();
    b.store(&d.base, &d.spec);
    let v = Vorschlag { draft: d, eingabe: None };
    for g in Gruppe::ALLE {
        nachziehen(&mut b, &d.base, &d.spec, &v.felder(g), "")?;
    }
    Grundlage::neu(doc, &b, d.base.id)
}

impl Plan {
    /// Gemeinsamer Weg für Hand und Agent. Alle Fenster oder keines.
    pub(crate) fn serie_vorbereiten(&mut self, korrekturen: &[Korrektur], durch: Durch) -> R<()> {
        let mut fertig = Vec::new();
        for k in korrekturen {
            if self.ng.queue.contains(&k.teil) || self.ng.busy.as_ref().is_some_and(|w| w.id == k.teil) {
                return Err(format!("F-{:02} hat noch einen laufenden Auftrag.", k.teil));
            }
            fertig.push((k.teil, vorbereiten(&self.doc, &self.book, self.serienvorschlag(k.teil), k, durch)?));
        }
        let neu: Vec<u32> = fertig.iter().map(|(id, _)| *id).filter(|id| !self.ng.drafts.contains_key(id)).collect();
        self.ng.assign_groups(&neu, false);
        for (id, (d, eingabe)) in fertig {
            self.ng.drafts.insert(id, d);
            match eingabe {
                Some(e) => self.campaign.gruppen.eingaben.insert(id, e),
                None => self.campaign.gruppen.eingaben.remove(&id),
            };
        }
        Ok(())
    }
    pub(crate) fn serienvorschlag(&self, id: u32) -> Option<Vorschlag<'_>> {
        Some(Vorschlag { draft: self.ng.drafts.get(&id)?, eingabe: self.campaign.gruppen.eingaben.get(&id) })
    }

    /// Übernimmt die gewählten Gruppen der markierten Fenster in einem Schritt.
    /// Offene Gruppen bleiben als Vorschlag zum neuen Bestand liegen.
    pub(crate) fn serie_freigeben(&mut self, durch: Durch) -> R<()> {
        if self.proposal.is_some() {
            return Err("Zuerst den offenen Vorschlag übernehmen oder verwerfen.".into());
        }
        let c = &self.campaign;
        if let Some(id) = c.chosen.iter().find(|id| !self.ng.drafts.contains_key(id)) {
            return Err(format!("F-{id:02} ist noch nicht zur Prüfung bereit."));
        }
        let serie = c.gruppen.vorschlaege(&self.ng.drafts, &c.chosen);
        let offen: Vec<Gruppe> = lagen(&c.gruppen.entscheide, &serie)
            .into_iter()
            .filter(|l| l.wahl == Wahl::Offen)
            .map(|l| l.gruppe)
            .collect();
        let rest: Vec<(Draft, Option<Eingabevorschlag>)> = serie
            .iter()
            .filter(|v| offen.iter().any(|g| v.geaendert(*g)))
            .map(|v| (v.draft.clone(), v.eingabe.cloned()))
            .collect();
        let t = Teilfreigabe { serie, entscheide: &c.gruppen.entscheide, name: &c.gruppen.name, durch };
        let (doc, book, text) = t.anwenden(&self.doc, &self.book)?;
        self.try_commit_all(doc, book, false)?;

        for id in &self.campaign.chosen {
            self.ng.forget(*id);
            self.campaign.gruppen.eingaben.remove(id);
        }
        self.campaign.gruppen.entscheide.clear();
        let mut wieder = BTreeSet::new();
        for (alt, eingabe) in rest {
            let id = alt.base.id;
            let Some(b) = Basis::read(self.book.plan(&self.doc, id), id) else { continue };
            let mut d = Draft::new(&self.book, b);
            let v = Vorschlag { draft: &alt, eingabe: None };
            for k in offen.iter().flat_map(|g| v.felder(*g)) {
                *d.spec.value(k) = alt.spec.get(k);
            }
            (d.ai, d.edited) = (alt.ai, alt.edited);
            d.suggested = alt.suggested.is_some().then(|| d.spec.clone());
            (d.request, d.reason, d.check) = (alt.request, alt.reason, alt.check);
            if let Some(e) = eingabe {
                let vorher = gespeichert(&self.book, id);
                let mut neu = vorher.clone();
                offen.iter().for_each(|g| g.uebertragen(&mut neu, &e.neu));
                if neu != vorher {
                    self.campaign.gruppen.eingaben.insert(id, Eingabevorschlag { vorher, neu });
                }
            }
            self.ng.drafts.insert(id, d);
            wieder.insert(id);
        }
        self.campaign.message.clear();
        if wieder.is_empty() {
            self.campaign.open = false;
            self.campaign.review = false;
        } else {
            let ids: Vec<u32> = wieder.iter().copied().collect();
            self.ng.assign_groups(&ids, false);
            self.campaign.chosen = wieder;
        }
        self.note(format!("{text}. Strg+Z nimmt alles zusammen zurück."), false);
        Ok(())
    }
}
