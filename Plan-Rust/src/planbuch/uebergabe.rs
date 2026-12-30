//! PLN-12, KOD-07 · Was ein Übergabepaket vom Planbuch braucht: die letzte
//! Ausgabe mit ihren Blättern, der Vergleich mit dem heutigen Projekt und je
//! Blatt ein PDF. Geprüft und gezeichnet wird mit denselben Funktionen wie bei
//! der Ausgabe selbst.
use super::ausfuehrungsblatt::Status;
use super::fassung::{Fassung, Freigabe, Geoeffnet};
use super::revision::{self, Folge};
use super::*;

/// Blatt des Planbuchs zur Auswahl.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Blattwahl {
    pub nr: String,
    pub name: String,
    pub index: String,
    pub ausfuehrung: bool,
}

/// Ein Blatt, so wie es ausgegeben wurde.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ausgabeblatt {
    pub nr: String,
    pub name: String,
    pub index: String,
    pub massstab: String,
    pub format: String,
    /// Wer diesen Index geprüft hat, und wann.
    pub geprueft: String,
    pub datum: String,
    /// Freigabe zur Ausführung mit Person und Datum.
    pub freigabe: Option<(String, String)>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ausgabestand {
    pub nummer: usize,
    pub datum: String,
    pub person: String,
    /// Prüfsumme des Manifests dieser Ausgabe.
    pub manifest: String,
    pub blaetter: Vec<Ausgabeblatt>,
}

/// Freigabestand eines Blatts im heutigen Projekt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Blattstand {
    pub nr: String,
    pub ausfuehrung: bool,
    pub freigegeben: bool,
    pub offen: Vec<String>,
}
/// Vergleich des heutigen Projekts mit der letzten Ausgabe.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Planabgleich {
    /// Blätter, die nicht mehr der Ausgabe entsprechen.
    pub blaetter: Vec<String>,
    /// Bauteile, die sich seither geändert haben.
    pub bauteile: Vec<String>,
    pub stand: Vec<Blattstand>,
}

/// Prüft den Namen wie bei einer Ausgabe des Planbuchs. Nur eine Person kann
/// ein Paket ausgeben.
pub(crate) fn person(name: &str) -> Result<String, String> {
    Freigabe::neu(name).map(|f| f.person().to_owned())
}

impl Sheets {
    pub(crate) fn blattwahl(&self) -> Vec<Blattwahl> {
        let wahl = |p: &Sheet| Blattwahl {
            nr: p.nr.clone(),
            name: p.name.clone(),
            index: p.index.clone(),
            ausfuehrung: p.ausfuehrung.is_some(),
        };
        self.pages.iter().map(wahl).collect()
    }
    fn letzte_fassung(&self) -> Result<(&revision::Entry, &Fassung), String> {
        let e = self.log.last().ok_or("Das Planbuch ist noch nicht ausgegeben.")?;
        let f = e.fassung.as_ref();
        let f = f.ok_or_else(|| format!("Ausgabe {:02} liegt nicht mehr im Projekt.", e.number))?;
        Ok((e, f))
    }
    /// Die letzte Ausgabe mit Index, Prüfer und Freigabe jedes Blatts.
    pub(crate) fn letzte_ausgabe(&self) -> Result<Ausgabestand, String> {
        let (e, f) = self.letzte_fassung()?;
        let zeilen = planliste::zeilen(&Sheets { pages: f.blaetter.clone(), ..Default::default() });
        let blatt = |p: &Sheet| {
            let z = zeilen.iter().find(|z| z.nr == p.nr);
            let r = p.revisionen.last().filter(|r| r.index == p.index);
            let v = p.ausfuehrung.as_ref().and_then(|a| a.freigabe.as_ref()).filter(|v| v.index == p.index);
            Ausgabeblatt {
                nr: p.nr.clone(),
                name: p.name.clone(),
                index: p.index.clone(),
                massstab: z.map_or_else(String::new, |z| z.massstab.clone()),
                format: p.formatname(),
                geprueft: r.map_or_else(|| f.person.clone(), |r| r.geprueft.clone()),
                datum: r.map_or_else(|| e.date.clone(), |r| r.datum.clone()),
                freigabe: v.map(|v| (v.person.clone(), v.datum.clone())),
            }
        };
        Ok(Ausgabestand {
            nummer: e.number,
            datum: e.date.clone(),
            person: f.person.clone(),
            manifest: e.manifest.clone(),
            blaetter: f.blaetter.iter().map(blatt).collect(),
        })
    }
    /// Vergleicht alle Blätter und Bauteile mit der letzten Ausgabe.
    pub(crate) fn planabgleich(&self, doc: &Doc, b: &Book) -> Result<Planabgleich, String> {
        let alle = revision::abgleichen(doc, b, self)?;
        let mut out = Planabgleich::default();
        for a in &alle {
            let vorher = a.vorher.as_deref().unwrap_or("–");
            match a.folge {
                Folge::Gleich => {}
                Folge::Erste => out.blaetter.push(format!("{} · Index {} ist noch nicht ausgegeben", a.nr, a.index)),
                Folge::Index => out.blaetter.push(format!("{} · Ausgegeben ist Index {vorher}, im Planbuch steht {}", a.nr, a.index)),
                Folge::Inhalt => {
                    let was = a.was.first().map_or_else(String::new, |w| format!(". {w}"));
                    out.blaetter.push(format!("{} · Seit der Ausgabe mit Index {vorher} geändert{was}", a.nr));
                }
                Folge::Darstellung => {
                    out.blaetter.push(format!("{} · Darstellung oder Plankopf seit der Ausgabe mit Index {vorher} geändert", a.nr));
                }
            }
            out.stand.push(Blattstand {
                nr: a.nr.clone(),
                ausfuehrung: a.status.is_some(),
                freigegeben: matches!(a.status, Some(Status::Freigegeben { .. })),
                offen: a.offen.iter().map(|p| p.befund.text.clone()).collect(),
            });
        }
        let weg = revision::entfallen(self, &alle).into_iter();
        out.blaetter.extend(weg.map(|nr| format!("{nr} · Ausgegeben, steht aber nicht mehr im Planbuch")));
        out.bauteile = revision::seit_ausgabe(doc, b, self);
        Ok(out)
    }
    /// Modell der letzten Ausgabe, genau so wie es festgehalten wurde.
    pub(crate) fn ausgabemodell(&self) -> Result<(Doc, Book), String> {
        stand::lesen(self, self.letzte_fassung()?.1.stand)
    }
    /// Je Blatt ein PDF aus der letzten Ausgabe. `planbuch` ist das geprüfte
    /// Planbuch.pdf. Erst wenn sich daraus dieselbe Datei zeichnen lässt, gelten
    /// auch die einzelnen Blätter als dieser Stand.
    pub(crate) fn blatt_pdfs(&self, nummern: &[String], planbuch: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
        let (e, _) = self.letzte_fassung()?;
        let g = Geoeffnet::aus_projekt(self, e.number)?;
        if g.pdf()? != planbuch {
            return Err("Planbuch.pdf gehört nicht zur letzten Ausgabe dieses Projekts.".into());
        }
        let mut out = Vec::new();
        for nr in nummern {
            let ix = g.sheets.pages.iter().position(|p| p.nr == *nr);
            let ix = ix.ok_or_else(|| format!("Das Blatt {nr} fehlt in der letzten Ausgabe."))?;
            let blatt = g.blatt(ix)?;
            // Verweise auf andere Blätter bleiben lesbar, führen in einer
            // Datei mit nur einem Blatt aber nirgendwohin.
            let allein = Sheets { pages: vec![g.sheets.pages[ix].clone()], ..g.sheets.clone() };
            out.push((nr.clone(), druck::write(std::slice::from_ref(&blatt), &allein)?));
        }
        Ok(out)
    }
    /// Nur die letzte Fassung. Frühere stehen in ihren eigenen Paketordnern.
    pub(crate) fn nur_letzte_fassung(&mut self) {
        let frueher = self.log.len().saturating_sub(1);
        for e in &mut self.log[..frueher] {
            e.fassung = None;
        }
        self.aufraeumen();
    }
}

/// Prüfhaus mit einem Ausführungsplan X-01 und einem Entwurfsblatt A-01.
#[cfg(test)]
pub(crate) fn probe() -> Plan {
    let mut p = super::ausfuehrungstest::haus();
    let mut pages = vec![super::ausfuehrungstest::blatt("")];
    pages.extend(Sheets::first(&p.book).pages);
    p.book.sheets.pages = pages;
    p.book.sheets.validate().unwrap();
    p
}
/// Planbuch nur mit dem Entwurfsblatt A-01.
#[cfg(test)]
pub(crate) fn entwurf(b: &Book) -> Sheets {
    Sheets::first(b)
}
/// Gibt das Planbuch aus wie über das Fenster und liefert den Paketordner.
#[cfg(test)]
pub(crate) fn ausgeben(p: &mut Plan, ordner: &std::path::Path, frei: &[&str]) -> Result<std::path::PathBuf, String> {
    let frei: BTreeSet<String> = frei.iter().map(|t| (*t).to_owned()).collect();
    let draft = p.book.sheets.clone();
    let r = revision::prepare_mit(&p.doc, &p.book, &draft, &Freigabe::neu("Mara Beispiel")?, &frei)?;
    let text = r.save(p, &draft, ordner)?;
    let pfad = text.split_once("· ").map(|t| t.1).ok_or("Der Pfad fehlt.")?;
    Ok(pfad.into())
}
/// Setzt den Index eines Blatts von Hand weiter.
#[cfg(test)]
pub(crate) fn index_setzen(p: &mut Plan, nr: &str, index: &str) {
    p.book.sheets.pages.iter_mut().find(|x| x.nr == nr).unwrap().index = index.into();
}
