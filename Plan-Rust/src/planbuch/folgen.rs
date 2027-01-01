//! Vom Fachauftrag zu den tatsächlich geänderten Zeichnungen.
//! Die Blattarten bestimmen die Darstellung, PLN-18 die Prüfung.
use super::*;
use crate::agentenlauf::Halt;
use auftrag::Auftrag;

type R<T> = Result<T, String>;

pub(crate) struct Vergleich {
    pub bilder: Vec<(String, Option<Drawing>, Drawing)>,
    pub offen: Vec<String>,
    auftraege: Vec<Auftrag>,
}

pub(crate) fn vergleichen(d: &Doc, b: &Book, p: &Plan, h: &Halt) -> R<Vergleich> {
    let (doc, neu) = (&p.doc, &p.book);
    let mut folge = Vergleich {
        bilder: vec![],
        offen: vec![],
        auftraege: vec![],
    };
    let mut blaetter = BTreeSet::new();
    for art in blattarten::BLATTARTEN.iter().filter(|a| a.ausfuehrung) {
        h.atempause()?;
        let alt = (art.angebot)(d, b);
        for x in (art.angebot)(doc, neu).into_iter().filter(|x| x.im_satz) {
            h.atempause()?;
            let q = Source::Fach(art.name.into(), x.objekt.clone());
            if planliste::ist(&q) {
                continue;
            }
            let titel = q.label(&neu.meta, neu);
            let scale = q.startmassstab(doc, neu);
            let vor = alt
                .iter()
                .find(|a| a.objekt == x.objekt)
                .map(|_| layout::vergleich(d, b, &q, scale));
            let (signatur, nach) = match layout::vergleich(doc, neu, &q, scale) {
                Ok(v) => v,
                Err(e) => {
                    if !matches!(&vor,Some(Err(a)) if *a==e) {
                        folge.offen.push(format!("{titel} · {e}"));
                    }
                    continue;
                }
            };
            let vor = vor.and_then(Result::ok);
            if vor.as_ref().is_some_and(|(s, _)| *s == signatur) {
                continue;
            }
            folge.bilder.push((titel, vor.map(|(_, d)| d), nach));
            let mut da = false;
            for blatt in neu.sheets.pages.iter().filter(|s| s.ausfuehrung.is_some()) {
                if blatt
                    .views
                    .iter()
                    .any(|v| offenliste::heutige(doc, neu, &v.source) == q)
                {
                    da = true;
                    blaetter.insert(blatt.nr.clone());
                }
            }
            if !da {
                folge.auftraege.push(Auftrag::Ausfuehrungsblatt {
                    zeichnung: art.name.into(),
                    gegenstand: x.objekt,
                });
            }
        }
    }
    if !blaetter.is_empty() {
        folge.auftraege.insert(
            0,
            Auftrag::Nachfuehren {
                blaetter: blaetter.into_iter().collect(),
            },
        );
    }
    // Der freie Schnitt ist auch ohne benannte Ausführungsschnitte verfügbar.
    let q = Source::Section(neu.index());
    if let (Ok((a, x)), Ok((z, y))) = (layout::vergleich(d, b, &q, 100), layout::vergleich(doc, neu, &q, 100)) {
        if a != z {
            folge.bilder.push((q.label(&neu.meta, neu), Some(x), y));
        }
    }
    Ok(folge)
}

impl Vergleich {
    pub(crate) fn vorbereiten(&self, p: &Plan, h: &Halt) -> R<Sheets> {
        if let Some(e) = self.offen.first() {
            return Err(e.clone());
        }
        if self.auftraege.is_empty() {
            return Err("Keine geänderte Ausführungszeichnung ableitbar.".into());
        }
        let mut b = p.book.clone();
        for a in &self.auftraege {
            h.atempause()?;
            b = a.anwenden(&p.doc, &b)?.0;
            if let Auftrag::Ausfuehrungsblatt { zeichnung, gegenstand } = a {
                let q = Source::Fach(zeichnung.clone(), gegenstand.clone());
                if !b
                    .sheets
                    .pages
                    .iter()
                    .any(|s| s.ausfuehrung.is_some() && s.views.iter().any(|v| v.source == q))
                {
                    return Err(format!("{} fehlt im Satz.", q.label(&b.meta, &b)));
                }
            }
        }
        Ok(b.sheets)
    }
}
pub(crate) fn aktualisieren(p: &mut Plan) {
    if p.sheets.open {
        p.sheets.neu_laden(&p.book.sheets);
    }
}
