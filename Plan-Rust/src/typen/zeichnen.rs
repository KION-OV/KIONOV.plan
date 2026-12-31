//! Bauteiltypen beim Zeichnen. Die Typwahl liest dieselben Definitionen wie
//! der Typdialog und bindet neue Bauteile über dieselben Zuordnungen. Der
//! Wechsel eines bestehenden Bauteils läuft über die Typvorschau und bleibt
//! damit ein einzelner, zurücknehmbarer Schritt.
use super::*;
use crate::typwahl::Vorgabe;

/// Ein Eintrag der Typliste mit Schichten für die Schnittvorschau.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Eintrag {
    pub id: u32,
    pub name: String,
    pub kind: Kind,
    /// Dicke bzw. Breite, Höhe und Brüstung in Millimetern.
    pub mm: [f64; 3],
    /// Schichten von außen nach innen mit Dicke in Millimetern.
    pub schichten: Vec<(String, f64)>,
}
impl Eintrag {
    pub fn gesamt(&self) -> f64 {
        self.mm[0]
    }
    /// Suchbegriffe aus Name, Schichten und Maßen.
    pub fn passt(&self, suche: &str) -> bool {
        let mut keys = format!("{} {}", self.name, fmt(self.mm[0]));
        for (n, d) in &self.schichten {
            keys.push_str(&format!(" {n} {}", fmt(*d)));
        }
        let keys = keys.to_lowercase();
        suche
            .to_lowercase()
            .split_whitespace()
            .all(|w| keys.contains(w))
    }
}

fn schichten(d: &Definition) -> Vec<(String, f64)> {
    let Some(a) = &d.assembly else {
        return if d.kind == Kind::Wall {
            vec![("Wand ohne Schichtaufbau".into(), d.mm[0])]
        } else {
            vec![]
        };
    };
    let s = a.spec();
    [
        ("Außenputz".to_string(), s.outside),
        (s.insulation_name().to_string(), s.insulation),
        (s.core_name().to_string(), s.core),
        ("Innenputz".to_string(), s.inside),
    ]
    .into_iter()
    .filter(|(_, mm)| *mm > 0.)
    .map(|(n, mm)| (n, mm as f64))
    .collect()
}

impl TypeBook {
    pub(crate) fn eintraege(&self, kind: Kind) -> Vec<Eintrag> {
        self.definitions
            .iter()
            .filter(|(_, d)| d.kind == kind)
            .map(|(&id, d)| Eintrag {
                id,
                name: d
                    .family
                    .as_ref()
                    .map_or_else(|| d.office_title(), |q| q.title()),
                kind,
                mm: d.mm,
                schichten: schichten(d),
            })
            .collect()
    }
    pub(crate) fn eintrag(&self, id: u32) -> Option<Eintrag> {
        let kind = self.definitions.get(&id)?.kind;
        self.eintraege(kind).into_iter().find(|e| e.id == id)
    }
    /// Typ, dem ein Bauteil folgt.
    pub(crate) fn lokale_masse(&self,id:u32)->u8{self.links.get(&id).map_or(0,|l|l.local)}
    pub(crate) fn quelle(&self, item: u32) -> Option<u32> {
        self.links.get(&item).map(|l| l.source)
    }
    pub(crate) fn vorgaben(&self) -> &[Vorgabe] {
        &self.drawing
    }
    pub(crate) fn vorgabe_setzen(&mut self, v: Vorgabe) {
        self.drawing.retain(|o| o.kind != v.kind);
        if !v.neutral() {
            self.drawing.push(v);
            self.drawing.sort_by_key(|o| crate::app::name(o.kind));
        }
    }
    pub(super) fn validate_drawing(&self) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for v in &self.drawing {
            if !supported(v.kind) || !seen.insert(name(v.kind)) {
                return Err("Die Zeichenvorgaben der Bauteiltypen sind ungültig.".into());
            }
            v.pruefen()?;
        }
        Ok(())
    }
}

/// Bindet ein neu gezeichnetes Bauteil an einen Typ. Abweichende Maße werden
/// wie im Typdialog zu lokalen Ausnahmen. Ein Wandaufbau wird übernommen.
pub(crate) fn binden(book: &mut Book, item: &Item, source: u32) -> Result<(), String> {
    let def = book
        .types
        .definitions
        .get(&source)
        .filter(|d| d.kind == item.kind)
        .ok_or("Der gewählte Bauteiltyp fehlt. Bitte in der Typliste neu wählen.")?
        .clone();
    let mut local = differences(mm(item), def.mm);
    if let Some(a) = &def.assembly {
        if local & 1 == 0 {
            let mut spec = book
                .walls
                .get(&item.id)
                .cloned()
                .unwrap_or_else(|| Spec::for_wall(a.mm() as f32));
            a.write(&mut spec);
            book.walls.insert(item.id, spec);
        } else {
            local |= 1;
        }
    }
    book.types.links.insert(item.id, Link { source, local });
    Ok(())
}

impl Plan {
    /// Dieselbe Typprüfung für die ausdrücklich gewählten Bauteile im Geschoss.
    /// Die vorhandenen Zuordnungen außerhalb der Auswahl bleiben im Typentwurf.
    pub(crate) fn gruppentyp(&self,kind:Kind,ids:&BTreeSet<u32>,ziel:u32)->Result<(Doc,Book),String>{
        if self.book.types.eintrag(ziel).is_none_or(|t|t.kind!=kind){return Err("Typ passt nicht zur Auswahl.".into())}
        let mut edit=Edit::start(&self.doc,&self.book,kind,Some(ziel),ids.first().copied());
        let mut offen=ids.clone();
        for row in &mut edit.rows{
            if row.ix==self.book.index() && offen.remove(&row.item.id){
                row.selected=true;
                row.local=0;
            }
        }
        if !offen.is_empty(){return Err("Auswahl und Geschoss prüfen.".into())}
        let v=edit.trial(&self.doc,&self.book)?;
        // Die gemeinsame Geschossprüfung führt Möbel und Anschlüsse einmal nach.
        Ok((v.doc,v.book))
    }

    /// Wechselt den Typ eines Bauteils über die Typvorschau. `None` löst die
    /// Zuordnung und behält die Maße. Ein einziger Schritt im Verlauf.
    pub(crate) fn typ_wechseln(&mut self, id: u32, ziel: Option<u32>) -> Result<(), String> {
        if self.proposal.is_some() {
            return Err("Bitte zuerst den Zeichenvorschlag abschließen.".into());
        }
        let kind = self
            .book
            .plan(&self.doc, id)
            .items
            .iter()
            .find(|i| i.id == id)
            .map(|i| i.kind)
            .filter(|k| supported(*k))
            .ok_or("Typen gibt es für Wände, Türen und Fenster.")?;
        let bisher = self.book.types.quelle(id);
        if bisher == ziel {
            return Ok(());
        }
        let mut edit = match ziel {
            Some(t) => {
                if !self
                    .book
                    .types
                    .definitions
                    .get(&t)
                    .is_some_and(|d| d.kind == kind)
                {
                    return Err("Dieser Typ passt nicht zum Bauteil.".into());
                }
                Edit::start(&self.doc, &self.book, kind, Some(t), Some(id))
            }
            None => Edit::start(&self.doc, &self.book, kind, bisher, Some(id)),
        };
        let row = edit
            .rows
            .iter_mut()
            .find(|r| r.item.id == id)
            .ok_or("Bauteil nicht gefunden.")?;
        row.selected = ziel.is_some();
        row.local = 0;
        let mut trial = edit.trial(&self.doc, &self.book)?;
        let mut shift = std::mem::take(&mut trial.changes.shift);
        if self.furnishing.freeze {
            shift.hold();
        }
        shift.apply(&mut trial.book, false)?;
        self.try_commit_all(trial.doc, trial.book, true)?;
        self.show_reflow(shift);
        Ok(())
    }
}

#[cfg(test)]
impl TypeBook {
    /// Einfacher Typ ohne Schichten für Tests.
    pub(crate) fn typ_anlegen(&mut self, kind: Kind, name: &str, mm: [f64; 3]) -> u32 {
        let id = self
            .last
            .or_else(|| self.definitions.keys().next_back().copied())
            .unwrap_or_default()
            + 1;
        let def = Definition {
            kind,
            name: name.into(),
            mm,
            assembly: None,
            family: None,
            office: None,
        };
        def.validate().unwrap();
        self.definitions.insert(id, def);
        self.last = Some(id);
        id
    }
    /// Wandtyp mit Schichtaufbau für Tests. Die Dicke folgt dem Aufbau.
    pub(crate) fn wandtyp_mit_aufbau(&mut self, name: &str, dicke_mm: f32) -> u32 {
        let a = Assembly::from_spec(&Spec::for_wall(dicke_mm));
        let id = self.typ_anlegen(Kind::Wall, name, [a.mm(), 2800., 0.]);
        let def = self.definitions.get_mut(&id).unwrap();
        def.assembly = Some(a);
        def.validate().unwrap();
        id
    }
}
