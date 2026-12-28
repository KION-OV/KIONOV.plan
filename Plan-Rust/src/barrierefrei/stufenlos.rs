//! BAA-03 · Durchgängiger stufenloser Weg vom Eingang zu jedem
//! gekennzeichneten Raum.
//!
//! Gesucht wird mit der gemeinsamen Wegsuche, ohne Treppen. Geschosse
//! verbinden nur gezeichnete (BIM-16) und eingetragene Rampen und Aufzüge.
//! Fehlt ein solcher Weg, nennt der Befund die Stelle, an der er endet, und den Grund. Dafür fallen
//! die Forderungen der Reihe nach weg: erst die Maße, dann die
//! Stufenfreiheit, zuletzt Möbel und andere Einbauten.
use super::breiten::{abschliessen, mindestens, pflicht, sollwert, wert};
use super::wege::{alle_anlagen, Anlagenart, Groesse};
use super::{komma, lage, umgebung, Hindernisart, R};
use crate::ausbau::geometrie as bau;
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::rechnung::{
    pruefsumme, Art, Ausgabe, Eingabe, Rechenmodell, Rechenstand, Verfahren, Werte,
};
use crate::wegsuche::grenzwert::{Grenzwert, Urteil, RUNDUNG};
use crate::wegsuche::{
    ebenenname, strecke, Engstelle, Netz, Ohne, Verbindung, Verbindungsart, Vieleck, Vorgaben, Weg,
    Wegpunkt, Ziel,
};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

/// Größter Abstand in m, in dem ein Einbau noch als Grund genannt wird.
const NAH: f64 = 0.5;

/// Stelle, an der ein stufenloser Weg endet oder ein Maß nicht reicht.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Unterbrechung {
    pub ebene: usize,
    pub ort: Pt,
    pub grund: String,
    pub engstelle: Option<Engstelle>,
}

/// Ergebnis für einen Nutzungspunkt eines gekennzeichneten Raums.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zielbefund {
    /// Kennung aus Raum und Nutzungspunkt.
    pub key: String,
    pub label: String,
    pub ebene: usize,
    /// Bewegungsfläche als Nutzungspunkt oder die Raumtür.
    pub nutzung: String,
    /// Weg vom Eingang bis zum Ziel oder bis zur Unterbrechung.
    pub weg: Option<Weg>,
    /// Der gezeigte Weg führt bis zum Ziel.
    pub erreicht: bool,
    /// In Laufrichtung. Die erste Stelle bestimmt das Urteil.
    pub stellen: Vec<Unterbrechung>,
    pub urteil: Urteil,
}

/// Eingetragene Rampe oder Aufzug am aktuellen Modell.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Anlagenbefund {
    pub id: u32,
    pub titel: String,
    pub halte: Vec<(usize, Pt)>,
    /// Überwundene Höhe in m.
    pub hoehe: f64,
    pub steigung: Option<f64>,
    pub breite: Urteil,
    pub neigung: Option<Urteil>,
}

#[derive(Clone, Debug)]
pub(crate) struct Wegstand {
    /// Netz mit allen Verbindungen. Die Wege nennen deren Nummern.
    pub netz: Netz,
    pub befunde: Vec<Zielbefund>,
    pub anlagen: Vec<Anlagenbefund>,
    pub hinweise: Vec<String>,
    pub rechnung: Rechenstand,
}

pub(crate) fn wegstand(doc: &Doc, book: &Book) -> R<Wegstand> {
    let w = &book.barrierefrei.wege;
    let anlagen = anlagen(book);
    let verbindungen = verbindungen(book, &anlagen);
    let vorgaben = Vorgaben {
        treppen: true,
        weitere: verbindungen,
        ..Default::default()
    };
    let frei = Netz::neu(doc, book, &vorgaben)?;
    let (breite, tuerbreite) = (
        w.grenze(book, Groesse::Durchgangsbreite),
        w.grenze(book, Groesse::Tuerbreite),
    );
    let breit = Netz::neu(
        doc,
        book,
        &Vorgaben {
            breite: breite.as_ref().ok().map(|g| g.wert),
            // Ohne eigenen Grenzwert schließt keine Tür das Netz.
            tuerbreite: Some(tuerbreite.as_ref().map_or(0., |g| g.wert)),
            ..vorgaben.clone()
        },
    )?;
    let mut hinweise = frei.hinweise.clone();
    let mut starts = Vec::new();
    for id in &w.eingaenge {
        match frei.tuer(*id).filter(|t| t.nach_aussen()) {
            Some(t) => starts.push((t.ebene, t.mitte())),
            None => hinweise.push(format!(
                "Eingang Tür #{id} fehlt im Modell oder führt nicht mehr ins Freie."
            )),
        }
    }
    let alle = alle_anlagen(book);
    for a in &anlagen {
        let fehlt = alle[&a.id].halte.len() - a.halte.len();
        if fehlt > 0 {
            hinweise.push(format!(
                "{}: Anschlüsse in entfernten Geschossen: {fehlt}.",
                a.titel
            ));
        }
    }
    let nummern = |passt: &dyn Fn(&Verbindung) -> bool| -> BTreeSet<usize> {
        let alle = frei.verbindungen.iter().enumerate();
        alle.filter(|(_, v)| passt(v)).map(|(i, _)| i).collect()
    };
    let suche = Suche {
        doc,
        book,
        starts,
        treppen: nummern(&|v| matches!(v.art, Verbindungsart::Treppe(_))),
        rampen: nummern(&|v| {
            anlagen
                .iter()
                .any(|a| v.art == Verbindungsart::Stufenlos(a.id) && a.steigung.is_some())
        }),
        schlecht: schlechte(&frei, &anlagen),
        stufen: stufen(doc, book, &frei),
        breite,
        tuerbreite,
        stufe: w.grenze(book, Groesse::Stufenhoehe),
        steigung: w.grenze(book, Groesse::Rampensteigung),
        leer: OnceCell::new(),
        vorgaben: &vorgaben,
        frei: &frei,
        breit: &breit,
    };
    let mut befunde = Vec::new();
    for (key, label) in &w.ziele {
        let Some(i) = frei.raum(key) else {
            hinweise.push(format!("Gekennzeichneter Raum {label} fehlt im Modell."));
            continue;
        };
        for (n, (nutzung, ziele)) in suche.nutzungspunkte(i).into_iter().enumerate() {
            befunde.push(suche.befund(format!("{key}/{n}"), i, nutzung, &ziele)?);
        }
    }
    drop(suche);
    let rechnung = rechnen(&frei, &befunde, &anlagen, book)?;
    Ok(Wegstand {
        netz: frei,
        befunde,
        anlagen,
        hinweise,
        rechnung,
    })
}

fn hoechstens(ist: f64, grenze: &R<&Grenzwert>) -> Urteil {
    match grenze {
        Err(e) => Urteil::Offen(e.clone()),
        Ok(g) if ist > g.wert + RUNDUNG => Urteil::Abweichung(format!(
            "{} m, höchstens {} m",
            komma(ist, 3),
            komma(g.wert, 3)
        )),
        Ok(_) => Urteil::Eingehalten,
    }
}

fn anlagen(book: &Book) -> Vec<Anlagenbefund> {
    let w = &book.barrierefrei.wege;
    let steigung = w.grenze(book, Groesse::Rampensteigung);
    alle_anlagen(book)
        .iter()
        .map(|(id, a)| {
            let halte = a.lagen(book);
            let hoehe = match (&book.house, halte.first(), halte.last()) {
                (Some(h), Some(u), Some(o)) => h.z(o.0) - h.z(u.0),
                _ => 0.,
            };
            let neigung = a.lauf.map(|l| hoehe / l);
            let g = match a.art {
                Anlagenart::Aufzug => Groesse::Tuerbreite,
                Anlagenart::Rampe => Groesse::Durchgangsbreite,
            };
            Anlagenbefund {
                id: *id,
                titel: a.titel(*id),
                halte,
                hoehe,
                steigung: neigung,
                breite: mindestens(a.breite, &w.grenze(book, g)),
                neigung: neigung.map(|n| hoechstens(n, &steigung)),
            }
        })
        .collect()
}

/// Je zwei benachbarte Halte sind verbunden. Zwischen Aufzugtüren liegt kein
/// Gehweg. Die Rampe zählt mit ihrer schrägen Länge, Podeste fehlen darin.
fn verbindungen(book: &Book, anlagen: &[Anlagenbefund]) -> Vec<Verbindung> {
    let mut out = Vec::new();
    let alle = alle_anlagen(book);
    for a in anlagen {
        let lauf = alle[&a.id].lauf;
        // BIM-16: Eine gezeichnete Rampe kennt Podeste und Lauflinie.
        let bauteil = crate::erschliessung::laufweg(book, a.id);
        for h in a.halte.windows(2) {
            out.push(Verbindung {
                art: Verbindungsart::Stufenlos(a.id),
                titel: a.titel.clone(),
                von: h[0],
                nach: h[1],
                laenge: bauteil.as_ref().map_or_else(|| lauf.map_or(0., |l| l.hypot(a.hoehe)), |b| b.0),
                breite: None,
                linie: bauteil.as_ref().map_or_else(|| vec![h[0].1, h[1].1], |b| b.1.clone()),
            });
        }
    }
    out
}

/// Verbindungen, deren Breite oder Steigung nicht reicht, mit dem Grund.
fn schlechte(netz: &Netz, anlagen: &[Anlagenbefund]) -> BTreeMap<usize, String> {
    let mut out = BTreeMap::new();
    for (i, v) in netz.verbindungen.iter().enumerate() {
        let Some(a) = anlagen
            .iter()
            .find(|a| v.art == Verbindungsart::Stufenlos(a.id))
        else {
            continue;
        };
        let urteile = [
            ("Breite", Some(&a.breite)),
            ("Steigung", a.neigung.as_ref()),
        ];
        let gruende: Vec<String> = urteile
            .into_iter()
            .filter_map(|(was, u)| match u {
                Some(Urteil::Abweichung(t)) => Some(format!("{was} {t}")),
                _ => None,
            })
            .collect();
        if !gruende.is_empty() {
            out.insert(i, format!("{}: {}", a.titel, gruende.join(", ")));
        }
    }
    out
}

/// Türen, an denen die Fußbodenhöhen beider Räume verschieden sind.
fn stufen(doc: &Doc, book: &Book, netz: &Netz) -> BTreeMap<u32, f64> {
    let ebenen = umgebung::ebenen(book);
    let lagen: Vec<_> = (0..ebenen).map(|ix| bau::ebene(doc, book, ix)).collect();
    let mut out = BTreeMap::new();
    for t in &netz.tueren {
        let [Some(a), Some(b)] = t.raeume else {
            continue;
        };
        let hoehe = |r: usize| {
            let p = t.vor(&netz.raeume[r])?;
            let h = bau::hoehen(doc, book, t.ebene);
            Some(bau::raumhoehe(&lagen[t.ebene], h, p).okff)
        };
        if let (Some(x), Some(y)) = (hoehe(a), hoehe(b)) {
            if (x - y).abs() > RUNDUNG {
                out.insert(t.id, (x - y).abs());
            }
        }
    }
    out
}

struct Suche<'a> {
    doc: &'a Doc,
    book: &'a Book,
    /// Geschoss und Mitte jeder Eingangstür.
    starts: Vec<(usize, Pt)>,
    treppen: BTreeSet<usize>,
    rampen: BTreeSet<usize>,
    schlecht: BTreeMap<usize, String>,
    stufen: BTreeMap<u32, f64>,
    breite: R<&'a Grenzwert>,
    tuerbreite: R<&'a Grenzwert>,
    stufe: R<&'a Grenzwert>,
    steigung: R<&'a Grenzwert>,
    /// Netz ohne Einbauten, erst bei Bedarf gebildet.
    leer: OnceCell<R<Netz>>,
    vorgaben: &'a Vorgaben,
    frei: &'a Netz,
    breit: &'a Netz,
}

impl Suche<'_> {
    /// Bewegungsflächen im Raum sind seine Nutzungspunkte. Ohne sie genügt
    /// der Weg bis hinter eine Tür des Raums.
    fn nutzungspunkte(&self, raum: usize) -> Vec<(String, Vec<Ziel>)> {
        let r = &self.frei.raeume[raum];
        let ziel = |ort| Ziel {
            nummer: 0,
            ebene: r.ebene,
            ort,
        };
        let punkte: Vec<_> = self
            .book
            .barrierefrei
            .liste
            .values()
            .filter_map(|f| {
                let (ix, k) = lage::lage(self.doc, self.book, f).ok()?;
                (ix == r.ebene && r.form.enthaelt(k.mitte))
                    .then(|| (f.titel(), vec![ziel(k.mitte)]))
            })
            .collect();
        if !punkte.is_empty() {
            return punkte;
        }
        let tueren = self.frei.raumtueren(raum);
        let hinter = tueren.filter_map(|t| t.vor(r)).map(ziel).collect();
        vec![("bis hinter die Raumtür".into(), hinter)]
    }

    /// Kürzester Weg von einem der Eingänge.
    fn weg(&self, netz: &Netz, ziele: &[Ziel], ohne: &Ohne) -> Option<Weg> {
        let feld = netz.feld(ziele, ohne);
        self.starts
            .iter()
            .filter_map(|(e, p)| netz.weg(&feld, *e, *p))
            .min_by(|a, b| a.laenge.total_cmp(&b.laenge))
    }

    fn ohne_treppen(&self) -> Ohne {
        Ohne {
            verbindungen: self.treppen.clone(),
            ..Default::default()
        }
    }

    fn befund(&self, key: String, raum: usize, nutzung: String, ziele: &[Ziel]) -> R<Zielbefund> {
        let r = &self.frei.raeume[raum];
        let mut b = Zielbefund {
            key,
            label: r.label.clone(),
            ebene: r.ebene,
            nutzung,
            weg: None,
            erreicht: false,
            stellen: Vec::new(),
            urteil: Urteil::Offen("kein Eingang gekennzeichnet".into()),
        };
        if self.starts.is_empty() {
            return Ok(b);
        }
        let ohne_treppen = self.ohne_treppen();
        // Alles gefordert.
        let mut streng = self.ohne_treppen();
        streng.verbindungen.extend(self.schlecht.keys());
        streng.tueren = self
            .stufen
            .iter()
            .filter(|(_, h)| matches!(hoechstens(**h, &self.stufe), Urteil::Abweichung(_)))
            .map(|(t, _)| *t)
            .collect();
        if let Some(w) = self.weg(self.breit, ziele, &streng) {
            let offen = self.offene_angaben(&w);
            b.urteil = if offen.is_empty() {
                Urteil::Eingehalten
            } else {
                Urteil::Offen(offen.join(", "))
            };
            b.weg = Some(w);
            b.erreicht = true;
            return Ok(b);
        }
        // Stufenlos, aber ein Maß reicht nicht.
        if let Some(w) = self.weg(self.frei, ziele, &ohne_treppen) {
            b.stellen = self.stellen(&w);
            b.weg = Some(w);
            b.erreicht = true;
        } else if let Some(u) = self.bruch(raum, ziele, &ohne_treppen)? {
            let bis = Ziel {
                nummer: 0,
                ebene: u.ebene,
                ort: u.ort,
            };
            b.weg = self.weg(self.frei, &[bis], &ohne_treppen);
            // Auch vor dem Ende können Maße fehlen.
            b.stellen = b.weg.as_ref().map_or_else(Vec::new, |w| self.stellen(w));
            b.stellen.push(u);
        }
        let grund = b.stellen.first().map_or_else(
            || "kein durchgehend ausreichend breiter Weg gefunden".to_string(),
            |u| u.grund.clone(),
        );
        b.urteil = Urteil::Abweichung(grund);
        Ok(b)
    }

    /// Angaben, ohne die ein gefundener Weg nicht bewertet ist.
    fn offene_angaben(&self, w: &Weg) -> Vec<String> {
        let mut out = Vec::new();
        let mut fehlt = |g: &R<&Grenzwert>| out.extend(g.as_ref().err().cloned());
        fehlt(&self.breite);
        fehlt(&self.tuerbreite);
        if w.tueren.iter().any(|t| self.stufen.contains_key(t)) {
            fehlt(&self.stufe);
        }
        if w.verbindungen().iter().any(|v| self.rampen.contains(v)) {
            fehlt(&self.steigung);
        }
        let ohne: Vec<String> = w
            .tueren
            .iter()
            .filter(|t| self.frei.tuer(**t).is_some_and(|t| t.licht.is_none()))
            .map(|t| format!("#{t}"))
            .collect();
        if !ohne.is_empty() {
            out.push(format!("lichte Breite fehlt an Tür {}", ohne.join(", ")));
        }
        out
    }

    /// Alle Stellen eines stufenlosen Wegs, deren Maß nicht reicht.
    fn stellen(&self, w: &Weg) -> Vec<Unterbrechung> {
        let zu_klein = |w: &Weg| -> Vec<Unterbrechung> {
            let mut out: Vec<Unterbrechung> = Vec::new();
            for e in self.frei.engstellen(w, f64::INFINITY) {
                // Eine Tür oder ein Durchgang hat mehrere Ränder.
                for u in self.gruende(&e) {
                    if !out.iter().any(|x| x.grund == u.grund) {
                        out.push(u);
                    }
                }
            }
            out
        };
        let mut out = zu_klein(w);
        let mut versatz = 0;
        for (i, a, b) in w.abschnitte() {
            let Some(grund) = b.verbindung.and_then(|v| self.schlecht.get(&v)) else {
                continue;
            };
            if out.iter().any(|x| x.grund == *grund) {
                continue;
            }
            let davor = zu_klein(&w.bis(i)).len() + versatz;
            let u = Unterbrechung {
                ebene: a.ebene,
                ort: a.ort,
                grund: grund.clone(),
                engstelle: None,
            };
            out.insert(davor.min(out.len()), u);
            versatz += 1;
        }
        out
    }

    fn gruende(&self, e: &Engstelle) -> Vec<Unterbrechung> {
        let mut out = Vec::new();
        let wo = format!("{} in {}", e.name, ebenenname(self.book, e.ebene));
        let tuer = e.tuer.and_then(|t| self.frei.tuer(t));
        let ort = tuer.map_or(e.mitte(), |t| t.mitte());
        let mut dazu = |grund: String, engstelle: Option<Engstelle>| {
            out.push(Unterbrechung {
                ebene: e.ebene,
                ort,
                grund,
                engstelle,
            });
        };
        if let Some(h) = e.tuer.and_then(|t| self.stufen.get(&t)) {
            if let Urteil::Abweichung(t) = hoechstens(*h, &self.stufe) {
                dazu(format!("{wo}: Höhenunterschied {t}"), None);
            }
        }
        let (was, grenze) = match (e.tuer, e.roh) {
            (Some(_), true) => ("Rohbaubreite", &self.tuerbreite),
            (Some(_), false) => ("lichte Breite", &self.tuerbreite),
            (None, _) => ("Durchgang", &self.breite),
        };
        if let Urteil::Abweichung(t) = mindestens(e.breite, grenze) {
            dazu(format!("{wo}: {was} {t}"), Some(e.clone()));
        }
        out
    }

    /// Stelle, an der jeder stufenlose Weg endet.
    fn bruch(&self, raum: usize, ziele: &[Ziel], ohne: &Ohne) -> R<Option<Unterbrechung>> {
        // Mit Treppen käme man hin.
        let mit = Ohne::default();
        if let Some(w) = self.weg(self.frei, ziele, &mit) {
            return Ok(self.treppe(&w));
        }
        // Ohne Einbauten käme man hin.
        let leer = self
            .leer
            .get_or_init(|| {
                let v = Vorgaben {
                    ohne_einbauten: true,
                    ..self.vorgaben.clone()
                };
                Netz::neu(self.doc, self.book, &v)
            })
            .as_ref()
            .map_err(Clone::clone)?;
        let w = self
            .weg(leer, ziele, ohne)
            .or_else(|| self.weg(leer, ziele, &mit));
        if let Some(w) = w {
            return Ok(Some(self.versperrt(&w, ohne)));
        }
        let r = &self.frei.raeume[raum];
        let grund = if ziele.is_empty() {
            format!("{} hat keine Tür", r.label)
        } else {
            format!(
                "{} in {}: Vom Eingang führt keine Tür, Rampe, Treppe und kein Aufzug hierher",
                r.label,
                ebenenname(self.book, r.ebene)
            )
        };
        Ok(Some(Unterbrechung {
            ebene: r.ebene,
            ort: ziele.first().map_or(r.mitte, |z| z.ort),
            grund,
            engstelle: None,
        }))
    }

    /// Erste Treppe auf dem Weg.
    fn treppe(&self, w: &Weg) -> Option<Unterbrechung> {
        w.abschnitte().find_map(|(_, a, b)| {
            let v = b.verbindung.filter(|v| self.treppen.contains(v))?;
            Some(self.an_der_treppe(v, a))
        })
    }
    fn an_der_treppe(&self, v: usize, a: Wegpunkt) -> Unterbrechung {
        Unterbrechung {
            ebene: a.ebene,
            ort: a.ort,
            grund: format!(
                "{}: Stufen, hier fehlt eine Rampe oder ein Aufzug",
                self.frei.verbindungen[v].titel
            ),
            engstelle: None,
        }
    }

    /// Letzte erreichbare Stelle auf einem Weg, den Einbauten versperren.
    fn versperrt(&self, w: &Weg, ohne: &Ohne) -> Unterbrechung {
        let eingaenge: Vec<Ziel> = self
            .starts
            .iter()
            .map(|(ebene, ort)| Ziel {
                nummer: 0,
                ebene: *ebene,
                ort: *ort,
            })
            .collect();
        let feld = self.frei.feld(&eingaenge, ohne);
        let da = |ebene: usize, p: Pt| self.frei.laenge(&feld, ebene, p).is_some();
        let letzter = w.punkte.iter().rposition(|p| da(p.ebene, p.ort));
        let j = letzter.unwrap_or(0);
        let a = w.punkte[j];
        let Some(b) = w.punkte.get(j + 1).filter(|_| letzter.is_some()) else {
            return self.einbau(a.ebene, a.ort);
        };
        if let Some(v) = b.verbindung {
            if self.treppen.contains(&v) {
                return self.an_der_treppe(v, a);
            }
            let mut u = self.einbau(b.ebene, b.ort);
            u.grund = format!(
                "{}: Anschluss verstellt, {}",
                self.frei.verbindungen[v].titel, u.grund
            );
            return u;
        }
        let (mut frei, mut zu) = (a.ort, b.ort);
        for _ in 0..40 {
            let m = (frei + zu) * 0.5;
            if da(a.ebene, m) {
                frei = m;
            } else {
                zu = m;
            }
        }
        self.einbau(a.ebene, frei)
    }

    /// Nächster Einbau an einer Stelle, die er versperrt.
    fn einbau(&self, ebene: usize, ort: Pt) -> Unterbrechung {
        let alle = super::hindernisse(self.doc, self.book, ebene);
        let naechster = alle
            .iter()
            .map(|(h, _)| h)
            .filter(|h| !matches!(h.art, Hindernisart::Wand | Hindernisart::Tuer))
            .filter_map(|h| {
                let teile = h.teile.iter().filter_map(|t| Vieleck::neu(t.kontur()));
                let d = teile.map(|v| v.abstand(ort)).min_by(f64::total_cmp)?;
                (d <= NAH).then_some((d, h))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let wer = naechster.map_or("ein Einbau".to_string(), |(_, h)| {
            umgebung::name(self.book, h.art, &h.id)
        });
        Unterbrechung {
            ebene,
            ort,
            grund: format!(
                "{wer} versperrt den Weg in {}",
                ebenenname(self.book, ebene)
            ),
            engstelle: None,
        }
    }
}

const REGEL: (&str, &str) = (
    "KIONOV.plan Wegsuche ohne Aussage zur Zulässigkeit",
    "BAA-03/1",
);
const WEG: (&str, u32) = ("Länge eines stufenlosen Wegs", 1);
const ANLAGE: (&str, u32) = ("Breite und Steigung einer Verbindung", 1);
pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: WEG.0,
        version: WEG.1,
        rechne: rechne_weg,
    },
    Verfahren {
        name: ANLAGE.0,
        version: ANLAGE.1,
        rechne: rechne_anlage,
    },
];

pub(crate) fn wegschritt(key: &str) -> String {
    format!("stufenlos_{}", &pruefsumme(&key)[..16])
}
pub(crate) fn anlagenschritt(id: u32) -> String {
    format!("anlage_{id}")
}

fn rechnen(
    netz: &Netz,
    befunde: &[Zielbefund],
    anlagen: &[Anlagenbefund],
    book: &Book,
) -> R<Rechenstand> {
    let w = &book.barrierefrei.wege;
    let alle = alle_anlagen(book);
    let mut m = Rechenmodell::default();
    for b in befunde {
        if let Some(weg) = &b.weg {
            let name = wegschritt(&b.key);
            let e = strecke::eingaben(&mut m, netz, &name, weg);
            m.schritt(&name, WEG, REGEL, e, &[("laenge", "m")]);
        }
    }
    for a in anlagen {
        let anlage = &alle[&a.id];
        let name = anlagenschritt(a.id);
        let quelle: String = anlage.quelle.beleg.chars().take(192).collect();
        let mut e = Vec::new();
        let mut dazu = |m: &mut Rechenmodell, n: &str, eingabe: Eingabe| {
            let key = format!("{name}/{n}");
            m.eingabe(key.clone(), eingabe);
            e.push(key);
        };
        let kennwert = |v| Eingabe::neu(Art::Kennwert, v, "m", &quelle, &anlage.quelle.stand);
        dazu(&mut m, "breite", kennwert(anlage.breite));
        let mut ergebnisse = vec![("breite", "m")];
        let mut soll = vec![(
            match anlage.art {
                Anlagenart::Aufzug => Groesse::Tuerbreite,
                Anlagenart::Rampe => Groesse::Durchgangsbreite,
            },
            "soll_breite",
            "reserve_breite",
        )];
        if let Some(l) = anlage.lauf {
            let stand = pruefsumme(&a.hoehe)[..16].to_string();
            let hoehe = Eingabe::neu(Art::Geometrie, a.hoehe, "m", "Geschosshöhen", &stand);
            dazu(&mut m, "hoehe", hoehe);
            dazu(&mut m, "lauf", kennwert(l));
            ergebnisse.push(("steigung", "m"));
            soll.push((Groesse::Rampensteigung, "soll_steigung", "reserve_steigung"));
        }
        for (g, n, reserve) in soll {
            if sollwert(&mut m, &mut e, format!("{name}/{n}"), w.grenze(book, g)) {
                ergebnisse.push((reserve, "m"));
            }
        }
        m.schritt(&name, ANLAGE, REGEL, e, &ergebnisse);
    }
    abschliessen(m, "Stufenlose Wege", book, VERFAHREN)
}

fn rechne_weg(w: &Werte) -> R<Ausgabe> {
    let mut a = Ausgabe::default();
    a.wert("laenge", strecke::laenge(w)?);
    Ok(a)
}

/// Die Steigung steht als Höhe je Meter Länge im Grundriss.
fn rechne_anlage(w: &Werte) -> R<Ausgabe> {
    let mut a = Ausgabe::default();
    let breite = pflicht(w, "breite")?;
    a.wert("breite", breite);
    if let Some(soll) = wert(w, "soll_breite")? {
        a.wert("reserve_breite", breite - soll);
    }
    if let Some(lauf) = wert(w, "lauf")? {
        let steigung = pflicht(w, "hoehe")? / lauf;
        a.wert("steigung", steigung);
        if let Some(soll) = wert(w, "soll_steigung")? {
            a.wert("reserve_steigung", soll - steigung);
        }
    }
    Ok(a)
}
