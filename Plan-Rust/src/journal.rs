//! Sitzungsjournal für manuelle und bestätigte Agentenänderungen.
//! Für die Revisionskette in der Datei bleibt der KPLAN-Speicher zuständig.
use crate::{
    app::Plan,
    detail::Book,
    kern::{Doc, Item},
};
use ausstattung::Meta;
use delta::Level;
mod ausstattung;
mod delta;
mod dialog;
mod probe;
mod versatz;
pub(crate) fn multi_move(text: &str) -> bool {
    versatz::multiple(text)
}
pub(crate) use dialog::{screen, Editor};
/// KOD-04: Namen der Felder in `Book`, die sich zwischen zwei Ständen
/// unterscheiden. Das gezeigte Geschoss zählt nicht dazu.
pub(crate) fn geaenderte_felder(a: &crate::detail::Book, b: &crate::detail::Book) -> Vec<&'static str> {
    Meta::new(a, b).felder()
}
pub(crate) use probe::run;
#[cfg(test)]
mod tests;

#[derive(Clone, Default)]
pub(crate) struct Clock {
    current: u64,
    high: u64,
    epoch: u64,
}
impl Clock {
    /// Laufende Bearbeitungsfolge. Bleibt auch nach Rücknahme eindeutig.
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn current(&self) -> u64 {
        self.current
    }
    /// DET-01: Revision, die der nächste Schritt erhält.
    pub fn next(&self) -> u64 {
        self.high + 1
    }
    /// BIM-40: Ein anderes Haus liegt in der Zeichnung. Zwischenstände der
    /// Fachbereiche gelten nicht mehr, der Verlauf schon.
    pub fn neue_ansicht(&mut self) {
        self.epoch += 1;
    }
    fn advance(&mut self) -> [u64; 2] {
        let old = self.current;
        self.high += 1;
        self.epoch += 1;
        self.current = self.high;
        [old, self.current]
    }
}
#[derive(Clone)]
pub(crate) struct Step {
    pub title: String,
    pub revisions: [u64; 2],
    uid: [String; 2],
    active: [usize; 2],
    /// BIM-40: Haus in der Zeichnung vor und nach dem Schritt.
    haus: [Option<String>; 2],
    floors: [usize; 2],
    levels: Vec<Level>,
    meta: Meta,
    /// UX-06 · Auftragstext, wenn der Schritt aus einem angenommenen
    /// Agentenvorschlag stammt. Von Hand erzeugte Schritte bleiben `None`.
    pub agent: Option<String>,
}
impl Step {
    pub fn record(d: &Doc, b: &Book, n: &Doc, t: &Book, title: &str, clock: &mut Clock) -> Self {
        Self {
            levels: Level::all(d, b, n, t),
            meta: Meta::new(b, t),
            title: title.into(),
            uid: [b.meta.uid.clone(), t.meta.uid.clone()],
            active: [b.index(), t.index()],
            haus: [b, t].map(|b| crate::hausgruppe::aktives(b).map(str::to_owned)),
            floors: [delta::count(b), delta::count(t)],
            revisions: clock.advance(),
            agent: None,
        }
    }
    /// DET-01: Registeränderung eines Schritts ohne kopiertes Projektbuch.
    pub(crate) fn detailauftraege(
        &mut self,
        alt: crate::detailauftrag::Register,
        neu: crate::detailauftrag::Register,
    ) {
        self.meta.detailauftraege(alt, neu)
    }
    fn check(&self, d: &Doc, b: &Book, revision: u64, from: usize) -> Result<(), String> {
        if self.revisions[from] != revision || b.meta.uid != self.uid[from] {
            return Err("Der Modellstand hat sich geändert. Bitte den Verlauf neu öffnen.".into());
        }
        if self.floors[from] != delta::count(b) || !self.meta.matches(b, from) {
            return Err("Geschosse oder Projektdaten wurden inzwischen geändert. Der Schritt bleibt unverändert.".into());
        }
        if let Some(q) = self.levels.iter().find(|q| !q.accepts(d, b, from)) {
            return Err(format!(
                "Bauteile auf {} stimmen nicht mit dem Verlauf überein. Keine Änderung übernommen.",
                q.name[from]
            ));
        }
        Ok(())
    }
    // Nur ein interner, bereits geprüfter Schritt erreicht diesen Abschnitt.
    // Bis hier wurden weder die Zeichnung noch ein Projekteintrag verändert.
    fn apply(&self, d: &mut Doc, b: &mut Book, to: usize) {
        self.meta.set(d, b, to);
        if let Some(h) = &mut b.house {
            h.switch(d, self.active[to])
        }
        for level in &self.levels {
            level.write(d, b, to)
        }
    }
    pub fn previous_floor(&self, p: &Plan) -> Option<(Doc, Book)> {
        if self.floors[0] != self.floors[1] + 1 || self.title != p.title {
            return None;
        }
        self.check(&p.doc, &p.book, p.revision.current(), 1).ok()?;
        let (mut d, mut b) = (p.doc.clone(), p.book.clone());
        self.apply(&mut d, &mut b, 0);
        Some((d, b))
    }
    /// KOD-02: geänderte Felder in `Book`, ohne Zeichnungsobjekte.
    pub(crate) fn felder(&self) -> Vec<&'static str> {
        self.meta.felder()
    }
    pub fn row_count(&self) -> usize {
        self.levels
            .iter()
            .map(|l| l.changes[0].len().max(l.changes[1].len()))
            .sum()
    }
    fn stored(&self) -> usize {
        self.levels
            .iter()
            .flat_map(|l| &l.changes)
            .map(|p| p.len())
            .sum()
    }
}
/// Vollständige Feldwerte der betroffenen Öffnung. Ein Geschosswechsel
/// oder eine neue Wandzuordnung erfordert einen neuen Szenenaufbau.
pub(crate) struct SceneDelta {
    pub floor: usize,
    pub wall: u32,
    pub offset: usize,
    pub before: Item,
    pub after: Item,
}
impl Step {
    pub fn scene_delta(&self, forward: bool) -> Option<SceneDelta> {
        let [l] = self.levels.as_slice() else {
            return None;
        };
        if l.count[0] != l.count[1] || self.active[0] != l.level || self.active[1] != l.level {
            return None;
        }
        let [a] = l.changes[usize::from(!forward)].as_slice() else {
            return None;
        };
        let [b] = l.changes[usize::from(forward)].as_slice() else {
            return None;
        };
        if a.row != b.row
            || a.token != b.token
            || a.part.id != b.part.id
            || !a.part.kind.is_opening()
            || a.part.kind != b.part.kind
            || a.part.host != b.part.host
        {
            return None;
        }
        Some(SceneDelta {
            floor: l.level,
            wall: b.part.host,
            offset: b.row,
            before: a.part.clone(),
            after: b.part.clone(),
        })
    }
}
impl Plan {
    /// KI-15: Mehrere Fachoperationen als ein Schritt im Verlauf. `f` arbeitet
    /// mit den vorhandenen Operationen am Projekt. Scheitert eine davon, gilt
    /// wieder der Stand davor, samt Verlauf und Wiederholen. `auftrag` steht
    /// als Herkunft am Schritt.
    pub(crate) fn gemeinsam<T>(
        &mut self,
        auftrag: &str,
        f: impl FnOnce(&mut Plan) -> Result<T, String>,
    ) -> Result<T, String> {
        let (doc, book) = (self.doc.clone(), self.book.clone());
        let (back, future) = (std::mem::take(&mut self.back), std::mem::take(&mut self.future));
        let vorher = self.revision.current;
        let ergebnis = f(self);
        let geaendert = self.doc != doc || self.book != book;
        self.back = back;
        // Die Teilschritte entfallen. Der gemeinsame Schritt trägt die Nummer
        // des letzten, auf die sich auch das Register der Details bezieht.
        self.revision.high -= u64::from(self.revision.current != vorher);
        self.revision.current = vorher;
        let ergebnis = match ergebnis {
            Ok(v) if geaendert => {
                let mut schritt = Step::record(&doc, &book, &self.doc, &self.book, &self.title, &mut self.revision);
                schritt.agent = Some(auftrag.to_owned());
                self.back.push(schritt);
                if self.back.len() > 100 {
                    self.back.remove(0);
                }
                Ok(v)
            }
            anders => {
                (self.doc, self.book, self.future) = (doc, book, future);
                self.revision.epoch += 1;
                self.select(self.sel);
                anders.and_then(|_| Err("An diesem Projektstand ändert sich nichts.".into()))
            }
        };
        self.status_dirty.set(None);
        self.view.renderer.invalidate();
        ergebnis
    }
    pub(crate) fn apply_step(&mut self, redo: bool) -> Result<bool, String> {
        let to = usize::from(redo);
        let src = if redo {
            &mut self.future
        } else {
            &mut self.back
        };
        let Some(next) = src.last() else {
            return Ok(false);
        };
        // BIM-40: Der Schritt gilt dem Haus, an dem er entstanden ist.
        let vorher = crate::hausgruppe::aktives(&self.book).map(str::to_owned);
        let gewechselt = match &next.haus[1 - to] {
            Some(h) if self.revision.current() == next.revisions[1 - to] => {
                crate::hausgruppe::wechseln(&mut self.doc, &mut self.book, h)?
            }
            _ => false,
        };
        if let Err(e) = next.check(&self.doc, &self.book, self.revision.current(), 1 - to) {
            if let Some(h) = vorher.filter(|_| gewechselt) {
                crate::hausgruppe::wechseln(&mut self.doc, &mut self.book, &h)?;
            }
            return Err(e);
        }
        let mut step = src.pop().expect("Schritt vor der Prüfung vorhanden");
        if gewechselt {
            self.view.renderer.invalidate();
            self.fit = true;
        }
        step.apply(&mut self.doc, &mut self.book, to);
        self.revision.current = step.revisions[to];
        self.revision.epoch += 1;
        if self.title != step.title {
            self.fit = true
        }
        std::mem::swap(&mut self.title, &mut step.title);
        if redo {
            self.back.push(step)
        } else {
            self.future.push(step)
        }
        Ok(true)
    }
}
