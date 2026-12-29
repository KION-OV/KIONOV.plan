//! Gemeinsame Fachoperation für Wandformen. Bedienung und Agent übergeben
//! dieselbe Änderung. Die Prüfung läuft gegen das ganze Modell, die Übernahme
//! ist ein einzelner Schritt der Projektgeschichte und lässt sich zurücknehmen.
use super::*;
use crate::app::Plan;

/// Geprüfter, noch nicht übernommener Wechsel der Wandform.
pub(crate) struct Formwechsel {
    pub wall: u32,
    pub book: Book,
    pub vorher: Measure,
    pub nachher: Measure,
    /// Möbel, deren Stellplatz die neue Form zusätzlich überdeckt.
    pub belegt: Vec<String>,
    epoch: u64,
}
impl Formwechsel {
    /// Neu belegte Stellplätze brauchen eine ausdrückliche Bestätigung.
    pub fn stellplaetze(&self, bestaetigt: bool) -> R<()> {
        if self.belegt.is_empty() || bestaetigt {
            return Ok(());
        }
        Err(format!("Wand #{} · Neu belegte Stellplätze:\n{}", self.wall, self.belegt.join("\n")))
    }
}
impl Profile {
    /// Ohne Abweichung von der geraden, lotrechten Wand des Grundrisses.
    pub fn schlicht(&self) -> bool {
        self.straight()
            && self.lean == 0.
            && self.end_depth.is_none()
            && self.end_height.is_none()
            && self.head.is_none()
            && self.change.is_none()
            && self.face == Finish::default()
            && self.openings.is_empty()
    }
}
fn wall_of(d: &Doc, b: &Book, id: u32, form: Option<&Profile>) -> R<Wall> {
    let plain;
    let profile = match form {
        Some(p) => p,
        None => {
            let doc = b.plan(d, id);
            let w = doc
                .items
                .iter()
                .find(|w| w.id == id && w.kind == Kind::Wall)
                .ok_or_else(|| format!("Wand #{id} fehlt."))?;
            plain = Profile::from_wall(w, b);
            &plain
        }
    };
    profile.from_plan(d, b, id)
}
/// Prüft eine neue Form für die Wand `wall` auf dem Stand `basis`, ohne ihn zu
/// ändern. Bedienung, KI-Agent und BIM-13 rechnen hier.
pub(crate) fn wechsel(d: &Doc, basis: &Book, wall: u32, form: Option<Profile>, epoch: u64) -> R<Formwechsel> {
    let doc = basis.plan(d, wall);
    let item = doc
        .items
        .iter()
        .find(|w| w.id == wall && w.kind == Kind::Wall)
        .ok_or_else(|| format!("Wand #{wall} fehlt."))?;
    let mut book = basis.clone();
    match form.filter(|p| !p.schlicht()) {
        Some(mut p) => {
            p.key = Profile::from_wall(item, basis).key;
            book.volumes.forms.0.insert(wall, p);
        }
        None => {
            book.volumes.forms.0.remove(&wall);
        }
    }
    if book == *basis {
        return Err(format!("Wand #{wall} · Die Wandform ist unverändert."));
    }
    let stich = |b: &Book| b.volumes.forms.0.get(&wall).map_or(0., |p| p.bow);
    if stich(basis) != stich(&book) {
        rand::nachziehen(d, basis, &mut book, wall); // BIM-48
    }
    book.volumes.forms.verify(d, &book)?;
    let old = wall_of(d, basis, wall, basis.volumes.forms.0.get(&wall))?;
    let new = wall_of(d, &book, wall, book.volumes.forms.0.get(&wall))?;
    let ix = basis.level(wall);
    let mut belegt = Vec::new();
    for piece in basis
        .volumes
        .furniture
        .iter()
        .filter(|f| f.ix(basis) == Some(ix))
    {
        let upto = piece.offset + piece.size[2];
        let rings = piece.outlines();
        if rings
            .iter()
            .any(|r| new.occupies(r, upto) && !old.occupies(r, upto))
        {
            belegt.push(format!("{} · Stellplatz prüfen", piece.name()));
        }
    }
    Ok(Formwechsel {
        wall,
        vorher: old.quantify(),
        nachher: new.quantify(),
        book,
        belegt,
        epoch,
    })
}
impl Plan {
    /// Prüft eine neue Form für die Wand `wall`. `None` oder eine schlichte
    /// Form löst die lokale Wandform wieder.
    pub(crate) fn wandform_pruefen(&self, wall: u32, form: Option<Profile>) -> R<Formwechsel> {
        self.wandform_wechsel(&self.book, wall, form)
    }
    /// Wie `wandform_pruefen`, aber auf einem Zwischenstand `basis`. Damit
    /// prüft BIM-13 mehrere Wände nacheinander und schreibt einen Schritt.
    pub(crate) fn wandform_wechsel(&self, basis: &Book, wall: u32, form: Option<Profile>) -> R<Formwechsel> {
        wechsel(&self.doc, basis, wall, form, self.revision.epoch())
    }
    /// Übernimmt einen geprüften Wechsel. Neu belegte Stellplätze verhindern
    /// die Übernahme, solange sie nicht ausdrücklich bestätigt sind.
    pub(crate) fn wandform_uebernehmen(&mut self, w: Formwechsel, trotzdem: bool) -> R<String> {
        if w.epoch != self.revision.epoch() {
            return Err("Das Modell wurde inzwischen geändert. Wandform erneut prüfen.".into());
        }
        w.stellplaetze(trotzdem)?;
        self.try_commit_all(self.doc.clone(), w.book, false)?;
        Ok(format!("Wand #{} · {}", w.wall, w.nachher.bericht()))
    }
    /// Prüfen und Übernehmen in einem Schritt, für Bedienung und Agent.
    pub(crate) fn wandform_setzen(
        &mut self,
        wall: u32,
        form: Option<Profile>,
        trotzdem: bool,
    ) -> R<String> {
        let w = self.wandform_pruefen(wall, form)?;
        self.wandform_uebernehmen(w, trotzdem)
    }
}
