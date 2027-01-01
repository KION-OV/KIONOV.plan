//! Takt des Koordinators. Die Oberfläche ruft ihn einmal je Bild. Er nimmt den
//! Projektstand auf, gleicht die Mappe ab, verteilt Arbeit und holt Ergebnisse.
use super::{
    lauf::{Arbeiter, Eingebaut, Plaetze, Sprachmodell},
    pruefung,
    warteschlange::{Eintrag, Ertrag, Phase, Warteschlange},
    Arbeitsquelle, Aufgabe, Fachrolle, Gelesen, Lage, R,
};
use crate::{
    agent::fachauftraege::lauf::{Einstellung, Weg},
    app::Plan,
    journal::Step,
    konto::{massauftrag::{Packet, Reihenfreigabe}, Konto},
    lokal::Backend,
    mitrechnung::Modellstand,
};
use eframe::egui::Context;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{atomic::Ordering, Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};

/// Wartezeit nach dem letzten Schritt von Hand, bevor Agenten beginnen.
const RUHE: Duration = Duration::from_millis(700);
/// Wie lange die Prüfung von „KI und Konto“ gilt.
const WEG_GILT: Duration = Duration::from_secs(2);

/// Projektstand, zu dem ein Abgleich gehört.
#[derive(Clone, Debug, PartialEq)]
struct Marke {
    revision: [u64; 2],
    preise: u64,
    belegt: BTreeSet<u32>,
}
type Aufnahme = (Arc<Lage>, Vec<(Aufgabe, Gelesen)>, BTreeMap<String, u32>);

/// Übernommene Vorschläge und ihr Schritt im Verlauf.
pub(super) struct Uebernommen {
    pub schritt: u64,
    pub schluessel: Vec<String>,
    /// Bleiben erhalten, damit sie nach Strg+Z wieder offen sind.
    eintraege: Vec<Eintrag>,
}

/// Was der Takt vom Programm braucht.
struct Umgebung<'a> {
    marke: Marke,
    projekt: &'a Plan,
    /// Im Augenblick wird gezeichnet oder ein Vorschlag geprüft.
    beschaeftigt: bool,
    modell_frei: bool,
}

pub(crate) struct Agentenlauf {
    /// Agenten arbeiten beim Zeichnen mit. Gilt je Person und Gerät.
    pub an: bool,
    /// Die Mappe ist geöffnet.
    pub offen: bool,
    pub(crate) werkplan: bool,
    an_vor_auftrag: Option<bool>,
    pub(crate) fenster: super::fenster::Gespraech,
    pfad: Option<PathBuf>,
    pub(super) rollen: Vec<Arc<dyn Fachrolle>>,
    pub(super) quellen: Vec<Arc<dyn Arbeitsquelle>>,
    /// Fest eingesetztes Sprachmodell statt der Wahl aus „KI und Konto“.
    pub(super) modell: Option<Arc<dyn Sprachmodell>>,
    pub(super) ruhe: Duration,
    pub(super) parallel: usize,
    pub(super) plaetze: Plaetze,
    /// Das Sprachmodell rechnet in einem eigenen Dienst, immer nur eine Anfrage.
    modellplatz: Plaetze,
    heute: Option<(Marke, Instant)>,
    aufgenommen: Option<Marke>,
    aufnahme: Option<Arbeiter<Aufnahme>>,
    lage: Option<Arc<Lage>>,
    pub(super) liste: Warteschlange,
    pub(super) uebernommen: Vec<Uebernommen>,
    pub(super) freigabe: Reihenfreigabe,
    /// Schlüssel, Lauf und Teil zu jeder vorgelegten Anfrage.
    reihe: Vec<(String, u64, usize)>,
    antworten: BTreeMap<String, Vec<String>>,
    pub(super) weg: Option<(Instant, R<Weg>)>,
    pub(super) fehler: Option<String>,
    /// Gewählte Rolle und Gruppe in der Mappe.
    pub(super) wahl: Option<(String, String)>,
}
impl Default for Agentenlauf {
    fn default() -> Self {
        let plaetze = Plaetze::default();
        static KERNE: LazyLock<usize> = LazyLock::new(|| std::thread::available_parallelism().map_or(2, |n| n.get()));
        Self {
            an: false,
            offen: false,
            werkplan: false,
            an_vor_auftrag:None,
            fenster: Default::default(),
            pfad: None,
            rollen: super::verzeichnis(),
            quellen: super::arbeitsquellen(),
            modell: None,
            ruhe: RUHE,
            // Die Hälfte der Kerne bleibt der Zeichnung und den Kennzahlen.
            parallel: (*KERNE / 2).clamp(1, 3),
            modellplatz: plaetze.mit_eigenem_platz(),
            plaetze,
            heute: None,
            aufgenommen: None,
            aufnahme: None,
            lage: None,
            liste: Warteschlange::default(),
            uebernommen: Vec::new(),
            freigabe: Reihenfreigabe::default(),
            reihe: Vec::new(),
            antworten: BTreeMap::new(),
            weg: None,
            fehler: None,
            wahl: None,
        }
    }
}

impl Agentenlauf {
    /// Anderes Projekt oder anderes Haus. Die Mappe beginnt leer.
    pub(crate) fn zuruecksetzen(&mut self) {
        let alt = std::mem::take(self);
        *self = Self {
            an: alt.an_vor_auftrag.unwrap_or(alt.an),
            pfad: alt.pfad.clone(),
            rollen: alt.rollen.clone(),
            quellen: alt.quellen.clone(),
            modell: alt.modell.clone(),
            ruhe: alt.ruhe,
            parallel: alt.parallel,
            plaetze: alt.plaetze.clone(),
            modellplatz: alt.modellplatz.clone(),
            ..Self::default()
        };
    }
    /// In der App arbeiten die Agenten mit, bis jemand sie anhält.
    pub(crate) fn wiederherstellen(&mut self, ordner: &Path) {
        let pfad = ordner.join("Agenten.json");
        self.an = std::fs::read(&pfad).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(true);
        self.pfad = Some(pfad);
    }
    /// Anhalten oder weiterarbeiten. Vorschläge bleiben in der Mappe.
    pub(crate) fn umschalten(&mut self) -> std::io::Result<()> {
        self.an = !self.an;
        if !self.an {
            self.aufnahme = None;
            self.liste.anhalten();
            self.freigabe_beenden();
        }
        // Pause und Fortsetzung eines Projektauftrags ändern keine Geräteeinstellung.
        if self.werkplan {return Ok(());}
        if let Some(p) = &self.pfad {
            if let Some(ordner) = p.parent() {
                std::fs::create_dir_all(ordner)?;
            }
            std::fs::write(p, serde_json::to_vec(&self.an)?)?;
        }
        Ok(())
    }
    /// Ob die App den Stand der Agenten in der Statuszeile zeigt.
    pub(super) fn eingerichtet(&self) -> bool {
        self.pfad.is_some() || self.an || !self.liste.leer()
    }
    pub(super) fn rolle(&self, name: &str) -> Option<&Arc<dyn Fachrolle>> {
        self.rollen.iter().find(|r| r.rolle().name == name)
    }
    pub(super) fn freigabe_beenden(&mut self) {
        self.freigabe.beenden();
        self.reihe.clear();
        self.antworten.clear();
    }
    /// Die Mappe ist mit genau diesem Projektstand abgeglichen.
    pub(super) fn abgeglichen(&self, revision: [u64; 2]) -> bool {
        // Auch neue Preise und belegte Bauteile gehören zum Stand.
        self.heute.as_ref().is_some_and(|(m, _)| m.revision == revision && m.preise == crate::richtpreise::bestand::fassung() && self.aufgenommen.as_ref() == Some(m))
    }
    /// Der nächste Takt nimmt den Projektstand noch einmal auf.
    pub(crate) fn abbrechen(&mut self) {
        // Ein Gespräch über Fenster ist kein Teil der Hintergrundarbeit.
        let fenster=std::mem::take(&mut self.fenster);
        self.zuruecksetzen();
        self.an_vor_auftrag=Some(self.an);
        self.an=false;
        self.fenster=fenster;
    }
    pub(crate) fn werkplan_start(&mut self) {
        self.an_vor_auftrag.get_or_insert(self.an);
        self.werkplan = true;
        self.wahl = Some(super::werkplan::plangruppe());
        self.an = true;
        self.aufnahme = None;
        self.fehler = None;
        self.neu_abgleichen();
    }
    pub(crate) fn vorschlaege(&self, revision:[u64;2])-> Option<usize> {
        self.abgeglichen(revision).then(|| self.liste.eintraege.iter().filter(|e|e.vorschlag().is_some()).count())
    }
    pub(super) fn neu_abgleichen(&mut self) {
        self.aufgenommen = None;
    }
    /// Nichts läuft, und es gibt auch nichts mehr zu beginnen.
    #[cfg(test)]
    pub(super) fn ruhig(&self, revision: [u64; 2]) -> bool {
        self.abgeglichen(revision)
            && self.aufnahme.is_none()
            && self.liste.eintraege.iter().all(|e| e.arbeiter.is_none())
            && self.liste.naechste().is_none()
            && !(self.modell.is_some() && self.liste.eintraege.iter().any(|e| matches!(e.phase, Phase::Anfragen(_))))
    }

    /// Weg zum Sprachmodell. Ein fest eingesetztes Modell gilt als lokal.
    pub(super) fn weg(&mut self, k: &Konto) -> R<Weg> {
        if self.modell.is_some() {
            return Ok(Weg::Lokal);
        }
        match &self.weg {
            Some((seit, w)) if seit.elapsed() < WEG_GILT => w.clone(),
            _ => {
                let w = Einstellung::aus(k).weg(crate::lokal::available);
                self.weg = Some((Instant::now(), w.clone()));
                w
            }
        }
    }

    /// Anfragen gehen ohne weitere Freigabe an das eingebaute Sprachmodell.
    pub(super) fn fragt_selbst(&self) -> bool {
        self.modell.is_some() || matches!(self.weg, Some((_, Ok(Weg::Lokal))))
    }

    /// Einmal je Bild. Liefert einen neu gestarteten Dienst zum Mitbenutzen.
    fn takt(&mut self, u: &Umgebung, c: Option<&Context>) -> Option<Arc<Backend>> {
        self.plaetze.pause.store(u.beschaeftigt, Ordering::Release);
        if self.heute.as_ref().is_none_or(|(m, _)| *m != u.marke) {
            self.heute = Some((u.marke.clone(), Instant::now()));
            self.aufnahme = None;
            self.freigabe_beenden();
            self.fehler = None;
            self.verlauf_beachten(&u.projekt.back, &u.projekt.future);
        }
        if !self.an && self.liste.leer() {
            // Ausgeschaltet und nichts in der Mappe: kein Abgleich nötig.
            (self.lage, self.aufgenommen) = (None, None);
            return None;
        }
        let dienst = self.ergebnisse_holen();
        self.aufnehmen(u, c);
        if self.an && self.aufgenommen.as_ref() == Some(&u.marke) {
            self.verteilen(u, c);
        }
        let arbeitet = self.aufnahme.is_some() || self.liste.eintraege.iter().any(|e| e.arbeiter.is_some());
        if let (true, Some(c)) = (arbeitet || self.freigabe.laeuft(), c) {
            c.request_repaint_after(Duration::from_millis(250));
        }
        dienst
    }

    /// Strg+Z nimmt eine übernommene Gruppe zurück. Dann stehen ihre
    /// Vorschläge wieder offen in der Mappe, ohne neuen Lauf.
    fn verlauf_beachten(&mut self, back: &[Step], future: &[Step]) {
        let steht = |l: &[Step], nr: u64| l.iter().any(|s| s.revisions[1] == nr);
        for u in &mut self.uebernommen {
            if steht(future, u.schritt) {
                for e in std::mem::take(&mut u.eintraege) {
                    self.liste.eintraege.retain(|x| x.aufgabe.schluessel != e.aufgabe.schluessel);
                    self.liste.eintraege.push(e);
                }
            } else if u.eintraege.is_empty() && steht(back, u.schritt) {
                // Wiederholt: Die Vorschläge gelten wieder als übernommen.
                let l = std::mem::take(&mut self.liste.eintraege);
                let (weg, rest) = l.into_iter().partition(|e| {
                    u.schluessel.iter().any(|t| *t == e.aufgabe.schluessel) && e.vorschlag().is_some()
                });
                (u.eintraege, self.liste.eintraege) = (weg, rest);
            }
        }
        // Zurückgenommen und dann anders weitergezeichnet.
        self.uebernommen.retain(|u| steht(back, u.schritt) || steht(future, u.schritt));
    }
    /// Merkt sich die Vorschläge zu einem Schritt im Verlauf.
    pub(super) fn als_uebernommen(&mut self, schluessel: &[String], schritt: u64) {
        let l = std::mem::take(&mut self.liste.eintraege);
        let (eintraege, rest) = l.into_iter().partition(|e| schluessel.contains(&e.aufgabe.schluessel));
        self.liste.eintraege = rest;
        self.uebernommen.push(Uebernommen { schritt, schluessel: schluessel.to_vec(), eintraege });
        if self.uebernommen.len() > 20 {
            self.uebernommen.remove(0);
        }
        self.neu_abgleichen();
    }

    fn ergebnisse_holen(&mut self) -> Option<Arc<Backend>> {
        let mut dienst = None;
        for e in &mut self.liste.eintraege {
            let Some(mut r) = e.arbeiter.as_ref().and_then(Arbeiter::holen) else { continue };
            match &mut r {
                Ok(Ertrag::Antworten(_, d)) => dienst = d.take().or(dienst),
                // Das Bezugsbauteil gehört ab jetzt zum Abgleich.
                Ok(Ertrag::Geprueft(v, _)) if v.bezug.is_some() => self.aufgenommen = None,
                _ => {}
            }
            e.ergebnis(r);
        }
        dienst
    }

    /// Nimmt den Projektstand nach kurzer Ruhe auf und gleicht die Mappe ab.
    fn aufnehmen(&mut self, u: &Umgebung, c: Option<&Context>) {
        if let Some(r) = self.aufnahme.as_ref().and_then(Arbeiter::holen) {
            self.aufnahme = None;
            match r {
                Ok((lage, liste, bezuege)) => {
                    self.lage = Some(lage);
                    self.fehler = None;
                    let vollstaendig = self.liste.abgleichen(liste, &bezuege);
                    self.aufgenommen = vollstaendig.then(|| u.marke.clone());
                }
                // Nicht wiederholen, bis sich etwas ändert oder jemand fragt.
                Err(e) => {
                    self.lage = None;
                    self.liste.anhalten();
                    self.fehler = Some(e);
                }
            }
        }
        let fehlt = self.aufgenommen.as_ref() != Some(&u.marke) && self.aufnahme.is_none();
        let gescheitert = self.fehler.is_some() && self.lage.is_none();
        let seit = self.heute.as_ref().map_or(Duration::ZERO, |(_, t)| t.elapsed());
        if !fehlt || u.beschaeftigt || gescheitert {
            return;
        }
        let rest = self.ruhe.saturating_sub(seit);
        if !rest.is_zero() {
            if let Some(c) = c {
                c.request_repaint_after(rest);
            }
            return;
        }
        let Some(offen) = u.projekt.offenliste.aufnahme(u.marke.revision) else {
            if let Some(t) = u.projekt.offenliste.fehler() { self.fehler = Some(t.into()); }
            return;
        };
        let werkplan = self.werkplan;
        let stand = Modellstand {
            doc: u.projekt.doc.clone(),
            book: u.projekt.book.clone(),
            revision: u.marke.revision,
        };
        let (belegt, bezuege) = (u.marke.belegt.clone(), self.liste.bezuege());
        let (quellen, rollen) = (self.quellen.clone(), self.rollen.clone());
        let lauf = Arbeiter::starten("Bestandsaufnahme", &self.plaetze, c.cloned(), move |h| {
            let mut lage = Lage::neu(stand, belegt);
            lage.offen = offen;
            lage.werkplan = werkplan;
            let lage = Arc::new(lage);
            let mut liste: Vec<(Aufgabe, Gelesen)> = Vec::new();
            for q in &quellen {
                h.atempause()?;
                for a in q.aufgaben(&lage, h)? {
                    // Zwei Quellen dürfen denselben Punkt nennen.
                    if let Some((da, _)) = liste.iter_mut().find(|(x, _)| x.schluessel == a.schluessel) {
                        da.sperrt_blatt |= a.sperrt_blatt;
                        da.abhaengig_von.extend(a.abhaengig_von);
                        continue;
                    }
                    let Some(r) = rollen.iter().find(|r| r.rolle().name == a.rolle) else { continue };
                    h.atempause()?;
                    if let Some(g) = r.gelesen(&lage, &a, bezuege.get(&a.schluessel).copied())? {
                        liste.push((a, g));
                    }
                }
            }
            for (a, _) in &mut liste {
                a.abhaengig_von.sort();
                a.abhaengig_von.dedup();
            }
            Ok((lage, liste, bezuege))
        });
        match lauf {
            Ok(l) => self.aufnahme = Some(l),
            Err(e) => self.fehler = Some(e),
        }
    }

    /// Vergibt freie Plätze. Regeln laufen nebeneinander, Anfragen an das
    /// Sprachmodell nacheinander.
    fn verteilen(&mut self, u: &Umgebung, c: Option<&Context>) {
        while self.plaetze.belegt() < self.parallel {
            let Some(i) = self.liste.naechste() else { break };
            let Some(lage) = self.lage.clone() else {
                self.neu_abgleichen();
                return;
            };
            let name = self.liste.eintraege[i].aufgabe.rolle.clone();
            let Some(rolle) = self.rolle(&name).cloned() else { break };
            let nummer = self.liste.neue_nummer();
            let e = &mut self.liste.eintraege[i];
            let (a, hinweis, wecken) = (e.aufgabe.clone(), e.hinweis.clone(), c.cloned());
            let lauf = match &e.phase {
                Phase::Wartet => {
                    e.laeufe += 1;
                    e.nummer = nummer;
                    Arbeiter::starten(&name, &self.plaetze, wecken, move |h| {
                        rolle.arbeiten(&lage, &a, hinweis.as_deref(), h).map(Ertrag::Arbeit)
                    })
                }
                Phase::Antworten(texte) => {
                    let texte = texte.clone();
                    Arbeiter::starten(&name, &self.plaetze, wecken, move |h| {
                        rolle.auswerten(&lage, &a, &texte, h).map(Ertrag::from)
                    })
                }
                Phase::Pruefen(v) => {
                    let v = (**v).clone();
                    Arbeiter::starten("Prüfung", &self.plaetze, wecken, move |h| {
                        let v = pruefung::pruefen(&lage, rolle.rolle(), v, h)?;
                        let gelesen = rolle.gelesen(&lage, &a, v.bezug)?.ok_or("Die Aufgabe ist nicht mehr offen.")?;
                        Ok(Ertrag::Geprueft(Box::new(v), gelesen))
                    })
                }
                _ => break,
            };
            match lauf {
                Ok(l) => e.arbeiter = Some(l),
                Err(t) => e.ergebnis(Err(t)),
            }
        }
        if self.liste.eintraege.iter().any(|e| matches!(e.phase, Phase::Anfragen(_))) {
            match self.weg(&u.projekt.konto) {
                Ok(Weg::Lokal) => self.lokal_fragen(u, c),
                Ok(Weg::Freigabe) => {
                    if let Err(e) = self.freigabe_fuehren(u, c) {
                        self.freigabe_beenden();
                        self.fehler = Some(e);
                    }
                }
                // Die Mappe nennt den Grund. Ohne KI geht nichts hinaus.
                Err(_) => self.freigabe_beenden(),
            }
        } else if !self.reihe.is_empty() {
            self.freigabe_beenden();
        }
    }
    fn lokal_fragen(&mut self, u: &Umgebung, c: Option<&Context>) {
        let fragt = |e: &Eintrag| matches!(e.phase, Phase::Anfragen(_));
        if !u.modell_frei || self.modellplatz.belegt() > 0 || self.liste.eintraege.iter().any(|e| fragt(e) && e.arbeiter.is_some()) {
            return;
        }
        let Some(e) = self.liste.eintraege.iter_mut().find(|e| fragt(e)) else { return };
        let Phase::Anfragen(anfragen) = &e.phase else { return };
        let (anfragen, probe, server) = (anfragen.clone(), self.modell.clone(), u.projekt.server.clone());
        let lauf = Arbeiter::starten("Sprachmodell", &self.modellplatz, c.cloned(), move |h| {
            let eingebaut = Eingebaut(Mutex::new(server));
            let modell = probe.as_deref().unwrap_or(&eingebaut);
            let mut texte = Vec::new();
            for a in &anfragen {
                h.atempause()?;
                texte.push(modell.fragen(a, h)?);
            }
            Ok(Ertrag::Antworten(texte, eingebaut.0.into_inner().unwrap_or_else(|e| e.into_inner())))
        });
        match lauf {
            Ok(l) => e.arbeiter = Some(l),
            Err(t) => e.ergebnis(Err(t)),
        }
    }
    /// ChatGPT: Alle feststehenden Anfragen liegen gemeinsam zur Freigabe vor.
    /// Ändern sie sich vorher, wird die Reihe neu vorgelegt.
    fn freigabe_fuehren(&mut self, u: &Umgebung, c: Option<&Context>) -> R<()> {
        let konto = &u.projekt.konto;
        if self.freigabe.laeuft() {
            let Some(c) = c else { return Ok(()) };
            for (i, r) in self.freigabe.holen(konto, c)? {
                let Some((schluessel, nummer, _)) = self.reihe.get(i).cloned() else { continue };
                let text = r?;
                let Some(e) = self.liste.finde_mut(&schluessel).filter(|e| e.nummer == nummer) else { continue };
                let Phase::Anfragen(a) = &e.phase else { continue };
                let texte = self.antworten.entry(schluessel.clone()).or_default();
                texte.push(text);
                if texte.len() == a.len() {
                    e.phase = Phase::Antworten(self.antworten.remove(&schluessel).unwrap_or_default());
                }
            }
            if self.freigabe.fertig() {
                self.freigabe_beenden();
            }
            return Ok(());
        }
        // Erst wenn alle Regeln durch sind, steht fest, was zu senden wäre.
        if self.liste.eintraege.iter().any(|e| e.arbeiter.is_some()) {
            return Ok(());
        }
        let (mut reihe, mut daten) = (Vec::new(), Vec::new());
        for e in &self.liste.eintraege {
            let Phase::Anfragen(a) = &e.phase else { continue };
            for (n, a) in a.iter().enumerate() {
                reihe.push((e.aufgabe.schluessel.clone(), e.nummer, n));
                daten.push(Packet::from_numbers(&a.0, "agentenmappe".into())?);
            }
        }
        // Nur die geöffnete Mappe belegt die Freigabe.
        if self.reihe != reihe && self.offen {
            self.freigabe_beenden();
            self.freigabe.vorlegen(konto, daten)?;
            self.reihe = reihe;
        }
        Ok(())
    }
    pub(super) fn zur_freigabe(&self) -> usize {
        self.reihe.len()
    }
}

impl Plan {
    /// Einmal je Bild, auch ohne geöffnete Mappe.
    pub(crate) fn agentenlauf_takt(&mut self, c: Option<&Context>) {
        self.fenster_abholen(c);
        let braucht_liste = self.agentenlauf.an || self.agentenlauf.offen || !self.agentenlauf.liste.leer();
        self.offenliste.beobachten(braucht_liste);
        self.offenliste_takt(c);
        let ng = &self.ng;
        let belegt = ng
            .queue
            .iter()
            .chain(ng.drafts.keys())
            .chain(ng.briefs.keys())
            .copied()
            .chain(ng.busy.as_ref().map(|w| w.id))
            .collect();
        let marke = Marke {
            revision: self.modellrevision(),
            preise: crate::richtpreise::bestand::fassung(),
            belegt,
        };
        let zeigt = c.is_some_and(|c| c.input(|i| i.pointer.any_down()));
        let beschaeftigt = zeigt || self.agentenlauf_gesperrt();
        let modell_frei = self.ng.busy.is_none() && self.job.is_none() && self.st.job.is_none()
            && !self.rahmen.agent.fach.arbeitet();
        let mut lauf = std::mem::take(&mut self.agentenlauf);
        let u = Umgebung { marke, projekt: self, beschaeftigt, modell_frei };
        let dienst = lauf.takt(&u, c);
        self.agentenlauf = lauf;
        if self.server.is_none() {
            self.server = dienst;
        }
    }
    /// Eine laufende Bearbeitung hat Vorrang.
    pub(super) fn agentenlauf_gesperrt(&self) -> bool {
        self.proposal.is_some() || self.job.is_some() || self.drag.is_some() || self.group.previewing()
    }
}

/// Lesbarer Stand einer Aufgabe ohne Arbeitsergebnis.
pub(super) fn lagetext(l: &Warteschlange, e: &Eintrag) -> String {
    let vorher = l.wartet_auf(&e.aufgabe);
    match &e.phase {
        Phase::Wartet if !vorher.is_empty() => format!("Wartet auf: {}", vorher[0].was),
        Phase::Wartet if e.arbeiter.is_some() => "Wird vorbereitet".into(),
        Phase::Wartet => "In der Warteschlange".into(),
        Phase::Anfragen(_) if e.arbeiter.is_some() => "KI-Agent arbeitet daran".into(),
        Phase::Anfragen(_) => "Wartet auf den KI-Agenten".into(),
        Phase::Antworten(_) => "Antwort wird ausgewertet".into(),
        Phase::Pruefen(_) => "Vorschlag wird geprüft".into(),
        Phase::Vorschlag(_) => "Vorschlag liegt vor".into(),
        Phase::Frage(t) => t.clone(),
    }
}
