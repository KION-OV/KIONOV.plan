//! PLN-08 · Raumbuch, Tür-, Fenster- und Bauteilliste auf Planblättern.
use super::*;
use crate::listen::{blatt, Blattliste};

/// Was beim Auflegen einer Liste entsteht. Blätter als Nummer und Name.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Gelegt {
    pub zeilen: usize,
    pub blaetter: usize,
    pub neu: Vec<(String, String)>,
    pub entfernt: Vec<(String, String)>,
}

impl Sheet {
    /// Blatt, auf dem nur Listen stehen. Dort gibt es keinen Maßstab.
    pub(super) fn nur_listen(&self) -> bool {
        !self.views.is_empty() && self.views.iter().all(|v| matches!(v.source, Source::Liste(_)))
    }
}
impl Sheets {
    /// Die Liste geht nach diesem Blatt weiter, aber die Fortsetzung fehlt.
    pub(super) fn fortsetzung_fehlt(&self, doc: &Doc, b: &Book, l: &Blattliste) -> bool {
        let danach = Blattliste { teil: l.teil + 1, ..*l };
        danach.teil < blatt::teile(doc, b, l) && layout::linked(self, &Source::Liste(danach)).is_none()
    }

    /// Legt eine Liste auf so viele Blätter wie nötig. Vorhandene Blätter der
    /// Liste bleiben, überzählige ohne eigene Ergänzung fallen weg. Bei einem
    /// Fehler bleibt das Planbuch unverändert.
    pub(crate) fn liste_legen(&mut self, doc: &Doc, b: &Book, l: Blattliste) -> Result<Gelegt, String> {
        let zeilen = blatt::anzahl(doc, b, &l);
        if zeilen == 0 {
            return Err("Diese Liste hat keine Zeilen.".into());
        }
        let teile = blatt::teile(doc, b, &l);
        let mut out = Gelegt { zeilen, blaetter: teile, ..Default::default() };
        let mut neu = self.clone();
        neu.pages.retain(|p| {
            let weg = match &p.views[..] {
                [v] => matches!(v.source, Source::Liste(x) if x.gleiche_liste(&l) && x.teil >= teile) && v.marks.is_empty(),
                _ => false,
            };
            if weg {
                out.entfernt.push((p.nr.clone(), p.name.clone()));
            }
            !weg
        });
        for teil in 0..teile {
            let hier = Blattliste { teil, ..l };
            if layout::linked(&neu, &Source::Liste(hier)).is_some() {
                continue;
            }
            if neu.pages.len() >= BLAETTER {
                return Err(format!("Die Liste braucht {teile} Blätter. Im Planbuch ist dafür kein Platz."));
            }
            let nr = (1..)
                .map(|i| format!("L-{i:02}"))
                .find(|nr| !neu.pages.iter().any(|p| p.nr.trim().eq_ignore_ascii_case(nr)))
                .ok_or("Keine freie Blattnummer.")?;
            let name: String = hier.titel(&b.meta, b).chars().take(64).collect();
            // Eine Fortsetzung steht hinter dem vorigen Stück.
            let vorher = teil.checked_sub(1).map(|teil| Source::Liste(Blattliste { teil, ..l }));
            let ort = vorher.and_then(|s| layout::linked(&neu, &s)).map_or(neu.pages.len(), |(i, _)| i + 1);
            out.neu.push((nr.clone(), name.clone()));
            neu.pages.insert(
                ort,
                Sheet {
                    nr,
                    name,
                    index: b.meta.revision.clone(),
                    format: 0,
                    views: vec![View::new(Source::Liste(hier), b, 14., 28., 1)],
                    ..Default::default() // Ohne Stand: Listen folgen laufend dem Modell.
                },
            );
        }
        if out.neu.is_empty() && out.entfernt.is_empty() {
            return Err("Diese Liste liegt schon auf Blättern und folgt dort dem Modell.".into());
        }
        for (nr, _) in &out.neu {
            let ix = neu.pages.iter().position(|p| p.nr == *nr).ok_or("Blatt fehlt.")?;
            if let Some(e) = layout::compose(doc, b, &neu, ix)?.errors.into_iter().next() {
                return Err(e);
            }
        }
        neu.validate()?;
        *self = neu;
        Ok(out)
    }
}
impl crate::app::Plan {
    /// Öffnet das Planbuch auf dem ersten Blatt der Liste.
    pub(crate) fn listenblatt_zeigen(&mut self, l: Blattliste) {
        self.open_sheets();
        if let Some((seite, ansicht)) = layout::linked(&self.sheets.draft, &Source::Liste(l)) {
            self.sheets.page = seite;
            self.sheets.active = ansicht;
        }
    }
}
#[cfg(test)]
impl Sheets {
    /// Fehler aller Blätter, für die Tests der Listen.
    pub(crate) fn fehler(&self, doc: &Doc, b: &Book) -> Vec<String> {
        (0..self.pages.len()).flat_map(|i| layout::compose(doc, b, self, i).unwrap().errors).collect()
    }
    pub(crate) fn blattzahl(&self) -> usize {
        self.pages.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listen::{Art, Sicht};

    /// Eine Liste über mehrere Blätter: vollständig, ohne Fortsetzung und mit
    /// einem überzähligen Blatt.
    #[test]
    fn lange_listen_laufen_ueber_mehrere_blaetter() {
        let p = crate::referenzgebaeude::bauen(&crate::referenzumbau::GEBAEUDE).unwrap();
        let (doc, book) = (&p.doc, &p.book);
        let l = Blattliste { art: Art::Bauteil, sicht: Sicht::Endstand, geschoss: None, teil: 0 };
        let mut s = book.sheets.clone();
        let vorher = s.pages.len();
        let g = s.liste_legen(doc, book, l).unwrap();
        assert!(g.blaetter > 1 && g.neu.len() == g.blaetter && g.entfernt.is_empty());
        assert_eq!(g.blaetter, g.zeilen.div_ceil(blatt::ZEILEN));
        assert_eq!(s.pages.len(), vorher + g.blaetter);
        assert!(s.fehler(doc, book).is_empty(), "{:?}", s.fehler(doc, book));
        assert!(s.pages[vorher..].iter().all(Sheet::nur_listen));

        // Fehlt das letzte Stück, meldet das Blatt davor die Lücke.
        let ganz = s.clone();
        s.pages.pop();
        assert!(s.fehler(doc, book).iter().any(|e| e.contains("länger geworden")));
        let g = s.liste_legen(doc, book, l).unwrap();
        assert_eq!(g.neu.len(), 1);
        assert!(s == ganz);

        // Ein Stück hinter dem Ende fällt beim nächsten Auflegen weg.
        let mut zuviel = ganz.pages.last().unwrap().clone();
        zuviel.nr = "L-99".into();
        zuviel.views[0].source = Source::Liste(Blattliste { teil: ganz.pages.len() - vorher, ..l });
        s.pages.push(zuviel);
        let g = s.liste_legen(doc, book, l).unwrap();
        assert_eq!((g.neu.len(), g.entfernt.len()), (0, 1));
        assert!(s == ganz);
    }

    #[test]
    fn liste_folgt_ihrem_geschoss_beim_umsortieren() {
        let p = crate::referenzgebaeude::bauen(&crate::referenzumbau::GEBAEUDE).unwrap();
        let l = Blattliste { art: Art::Tuer, sicht: Sicht::Endstand, geschoss: Some(1), teil: 0 };
        let mut s = Sheets::default();
        s.pages.clear();
        s.liste_legen(&p.doc, &p.book, l).unwrap();
        assert_eq!(s.reorder_levels(&p.book, &[Some(1), Some(2), Some(3)]), (1, 0));
        assert_eq!(s.pages[0].views[0].source, Source::Liste(Blattliste { geschoss: Some(2), ..l }));
    }
}
