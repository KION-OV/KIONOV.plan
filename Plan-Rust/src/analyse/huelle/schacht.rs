//! BIM-16. Eine geführte Schachtöffnung nimmt die Decke zwischen genau den
//! beiden übereinander liegenden Räumen weg. Die Raumkontur und damit die
//! Bezugsfläche von Raumprofilen bleiben erhalten, auch im reinen Schachtraum.
//! Freie Lufträume, Rücksprünge und unklare Zuordnungen bleiben offen.
use super::{Book, Model, Pt, EPS};
use crate::erschliessung::Schacht;
use crate::platte::flaeche;
use crate::teilgeschoss::{schnittflaeche, Art, Hoehen};

#[derive(Clone, Debug)]
pub(crate) struct Abschnitt {
    pub schacht: u32,
    pub bereich: u32,
    pub raum: usize,
    pub schluessel: String,
    pub unten: Option<usize>,
    pub oben: Option<usize>,
    pub flaeche: f64,
    pub wand: f64,
    /// Ausschnitt am untersten Halt. Die Grube ist keine Verbindung mit einem Nachbarraum.
    pub grube: Option<f64>,
}

impl Abschnitt {
    pub fn bodenloch(&self) -> f64 {
        if self.unten.is_some() || self.grube.is_some() {
            self.flaeche
        } else {
            0.
        }
    }
}

fn trifft(a: &[Pt], b: &[Pt]) -> bool {
    schnittflaeche(a, b) > EPS
}

/// Auch die Wandkontur prüfen. Zwei aneinandergrenzende Schachträume
/// dürfen dieselbe Wand berühren, aber kein gemeinsames Volumen belegen.
fn raum(m: &Model, ring: &[Pt], ebene: usize) -> Option<usize> {
    let a = flaeche(ring);
    let mut ix = None;
    for (i, z) in m.zones.iter().enumerate().filter(|(_, z)| z.floor == ebene) {
        let q = schnittflaeche(&z.contour, ring);
        if q <= EPS {
            continue;
        }
        if !q.is_finite() || (a - q).abs() > EPS || ix.is_some() || !z.inside {
            return None;
        }
        if super::ausgeschnitten(ring, &z.stair_openings) > EPS {
            return None;
        }
        ix = Some(i);
    }
    ix
}

/// Die Zeilen für beide Deckenseiten werden erst geändert, wenn der
/// gesamte Schacht passt. So bleibt kein halber Abzug an der letzten Decke.
fn zuordnen(m: &Model, book: &Book, s: &Schacht, h: &Hoehen) -> Option<Vec<Abschnitt>> {
    let a = &s.angabe;
    let b = book.teilebenen.bereiche.get(&s.bereich)?;
    if b.id != s.bereich
        || b.art != Art::Schacht
        || b.ebene != a.von
        || b.bis != a.bis
        || b.kontur != a.kontur
        || a.von >= a.bis
        || a.bis >= h.anzahl()
    {
        return None;
    }
    let grube = a.aufzug.as_ref().map(|q| q.grube).filter(|v| *v > EPS);
    if let Some(tiefe) = grube {
        let platte = &book.house.as_ref()?.levels.get(a.von)?.plate;
        if a.von > 0 && tiefe > platte.depth() + EPS {
            // Der Grubenkörper ragt ins darunterliegende Geschoss.
            // Das ist kein durchgehendes Loch zum dortigen Raum.
            return None;
        }
    }
    let ring = a.aussen().ok()?;
    let loch = b.flaeche();
    if !loch.is_finite() || loch <= EPS {
        return None;
    }
    for q in book
        .erschliessung
        .schaechte
        .values()
        .filter(|q| q.id != s.id)
    {
        if q.angabe.von <= a.bis && a.von <= q.angabe.bis && trifft(&ring, &q.angabe.aussen().ok()?)
        {
            return None;
        }
    }
    for q in book.teilebenen.bereiche.values().filter(|q| q.id != b.id) {
        if q.ebene <= a.bis && a.von <= q.bis && trifft(&ring, &q.kontur) {
            return None;
        }
    }
    let ids = (a.von..=a.bis)
        .map(|k| raum(m, &ring, k))
        .collect::<Option<Vec<_>>>()?;
    let mut folge = Vec::new();
    for (i, &j) in ids.iter().enumerate() {
        let z = &m.zones[j];
        let unten = i.checked_sub(1).map(|n| ids[n]);
        let oben = ids.get(i + 1).copied();
        if let Some(u) = unten {
            let decke = |von, nach, top| {
                let mut d = m
                    .horizontal
                    .iter()
                    .filter(|e| e.from == von && e.to == Some(nach) && e.top == top && !e.junction);
                let wert = d.next()?.area;
                (d.next().is_none() && wert.is_finite() && wert + EPS >= loch).then_some(wert)
            };
            if (decke(u, j, true)? - decke(j, u, false)?).abs() > EPS {
                return None;
            }
        }
        // Nur den Teil der zusätzlichen Schachtwände innerhalb der lichten
        // Raumhöhe abziehen. Die Türöffnungen sind bereits ausgespart.
        // Bei vorhandenen Grundrisswänden liefert waende() keine Körper.
        let waende = a.waende(z.floor, h);
        let mut wand = 0.;
        for w in &waende {
            let hoehe = w.oben[0].min(z.z + z.height) - w.unten[0].max(z.z);
            wand += hoehe.max(0.) * flaeche(&w.ecken);
        }
        if !wand.is_finite()
            || z.volume <= wand + EPS
            || (a.wand > EPS
                && (waende.is_empty()
                    || m.vorbau.contains_key(&j)
                    || (m.shell.boundary.insulated_roof.is_some() && z.floor + 1 == h.anzahl())))
        {
            return None;
        }
        folge.push(Abschnitt {
            schacht: s.id,
            bereich: s.bereich,
            raum: j,
            schluessel: z.id.clone(),
            unten,
            oben,
            flaeche: loch,
            grube: if i == 0 { grube } else { None },
            wand,
        });
    }
    Some(folge)
}

impl Model {
    pub(super) fn schachtabzug(&mut self, book: &Book) {
        if book.erschliessung.schaechte.is_empty() {
            return;
        }
        let h = Hoehen::aus(book);
        for (&id, s) in &book.erschliessung.schaechte {
            let Some(reihe) = zuordnen(self, book, s, &h).filter(|_| id == s.id) else {
                self.gap(
                    s.angabe.von,
                    None,
                    s.angabe.kontur.first().copied().unwrap_or_default(),
                    &format!(
                        "{} · Schachtöffnung, Raumgrenzen und Schachtwände gemeinsam prüfen.",
                        s.titel()
                    ),
                );
                continue;
            };
            for a in &reihe {
                self.zones[a.raum].volume -= a.wand;
                if let Some(u) = a.unten {
                    // Bereits als gemeinsame Innenfläche berechnet. Ein Loch
                    // ergibt weder eine zweite Außenfläche noch einen Luftstrom.
                    for d in self.horizontal.iter_mut().filter(|d| {
                        !d.junction
                            && (d.from == u && d.to == Some(a.raum) && d.top
                                || d.from == a.raum && d.to == Some(u) && !d.top)
                    }) {
                        d.area = (d.area - a.flaeche).max(0.);
                    }
                }
            }
            self.schaechte.extend(reihe);
        }
        self.horizontal.retain(|d| d.area > EPS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::referenzgebaeude::bauen;

    fn wert(blatt: &str, kennung: &str) -> f64 {
        blatt
            .lines()
            .filter_map(|s| {
                let mut f = s.split(';');
                (f.next()? == kennung)
                    .then(|| f.nth(1)?.parse::<f64>().ok())
                    .flatten()
            })
            .next()
            .unwrap()
    }
    fn nah(a: f64, b: f64) {
        assert!((a - b).abs() < 2e-6, "berechnet {a:.8}, erwartet {b:.8}");
    }
    fn gemeinsam(m: &Model, i: usize, j: usize) -> f64 {
        m.horizontal
            .iter()
            .filter(|d| d.from == i && d.to == Some(j) && !d.junction)
            .map(|d| d.area)
            .sum()
    }
    fn aussen(m: &Model) -> f64 {
        m.horizontal
            .iter()
            .filter(|d| d.to.is_none() && !d.junction)
            .map(|d| d.area)
            .sum()
    }

    /// Die drei Prüfblätter sind unabhängig von der Analyse. Der Vergleich
    /// gegen den Stand ohne geführten Schacht prüft beide Deckenseiten,
    /// nicht nur die angezeigte Lochfläche. Die Raumkonturen bleiben gleich.
    #[test]
    fn schachtabzug_in_beiden_richtungen() -> Result<(), String> {
        let buero = include_str!("../../../Test/BIM-29/Pruefblatt.csv");
        let hotel = include_str!("../../../Test/BIM-28/Pruefblatt.csv");
        let haus = include_str!("../../../Test/BIM-30/Pruefblatt.csv");
        for (g, blatt, keys) in [
            (&crate::referenzbuero::GEBAEUDE, buero, &["E1", "E2"][..]),
            (&crate::referenzhotel::GEBAEUDE, hotel, &["S1", "S2"][..]),
            (
                &crate::referenzmehrfamilienhaus::GEBAEUDE,
                haus,
                &["T6"][..],
            ),
        ] {
            let mut p = bauen(g)?;
            let m = Model::from_plan(&p.doc, &p.book);
            assert_eq!(
                m.schaechte.len(),
                keys.len() * 4,
                "{} · {:?}",
                g.name,
                m.gaps.iter().map(|g| &g.reason).collect::<Vec<_>>()
            );
            let mut soll: Vec<f64> = keys.iter().map(|k| wert(blatt, k)).collect();
            soll.sort_by(f64::total_cmp);
            for k in 1..=3 {
                let mut ist: Vec<_> = m
                    .schaechte
                    .iter()
                    .filter(|a| m.zones[a.raum].floor == k)
                    .map(Abschnitt::bodenloch)
                    .collect();
                ist.sort_by(f64::total_cmp);
                assert_eq!(ist.len(), soll.len());
                for (&a, &b) in ist.iter().zip(&soll) {
                    nah(a, b);
                }
            }
            p.book.erschliessung.schaechte.clear();
            p.book
                .teilebenen
                .bereiche
                .retain(|_, b| b.art != Art::Schacht);
            let roh = Model::from_plan(&p.doc, &p.book);
            assert!(roh.schaechte.is_empty());
            assert_ne!(roh.fingerprint, m.fingerprint);
            nah(aussen(&m), aussen(&roh));
            let mut abzug = 0.;
            for a in &m.schaechte {
                let j = a.raum;
                assert_eq!(m.zones[j].id, roh.zones[j].id);
                nah(m.zones[j].area, roh.zones[j].area);
                let massiv = if (a.flaeche - 4.3896).abs() < EPS {
                    (2.76 * 2.26 - 2.36 * 1.86) * 3.09 - 0.90 * 2.10 * 0.20
                } else {
                    0.
                };
                nah(roh.zones[j].volume - m.zones[j].volume, massiv);
                if a.unten.is_none() {
                    let grube = (a.flaeche - 4.3896).abs() < EPS
                        || (a.flaeche - 3.4496).abs() < EPS
                        || (a.flaeche - 3.60).abs() < EPS;
                    assert_eq!(a.grube.is_some(), grube);
                    nah(a.bodenloch(), if grube { a.flaeche } else { 0. });
                }
                if let Some(i) = a.unten {
                    for (u, o) in [(i, j), (j, i)] {
                        nah(gemeinsam(&roh, u, o) - gemeinsam(&m, u, o), a.flaeche);
                    }
                    if (a.flaeche - 3.4496).abs() < EPS {
                        nah(gemeinsam(&m, i, j), 0.);
                        nah(m.zones[j].area - a.bodenloch(), 0.);
                        nah(m.zones[j].volume, 3.4496 * 2.73);
                    }
                    abzug += a.flaeche;
                }
            }
            nah(abzug, soll.iter().sum::<f64>() * 3.);
            println!(
                "{} · 3 Decken · je Schacht {soll:?} m² · zusammen {abzug:.4} m² pro Seite",
                g.name
            );
        }
        Ok(())
    }

    #[test]
    fn abweichende_schachtkontur_und_freier_luftraum_bleiben_offen() -> Result<(), String> {
        let mut p = bauen(&crate::referenzmehrfamilienhaus::GEBAEUDE)?;
        let (&id, s) = p.book.erschliessung.schaechte.iter().next().unwrap();
        let k = s.bereich;
        let vor = Model::from_plan(&p.doc, &p.book);
        p.book.teilebenen.bereiche.get_mut(&k).unwrap().kontur[0].x += 0.01;
        let a = Model::from_plan(&p.doc, &p.book);
        assert!(a.schaechte.is_empty());
        assert_ne!(a.fingerprint, vor.fingerprint);
        assert!(a.gaps.iter().any(|g| g.reason.contains("Schachtöffnung")));
        p.book.erschliessung.schaechte.remove(&id);
        p.book.teilebenen.bereiche.get_mut(&k).unwrap().art = Art::Luftraum;
        let b = crate::analyse::raumhuelle::Raumhuelle::lesen(&p.doc, &p.book);
        assert!(b
            .zonen
            .iter()
            .any(|z| z.unklar.iter().any(|q| q.contains("Luftraum"))));
        Ok(())
    }
}
