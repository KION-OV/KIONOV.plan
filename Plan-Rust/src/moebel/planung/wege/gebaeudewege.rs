//! ENT-01. Die freien Rasterteile eines Raums bleiben getrennt. Nur zwei
//! erreichbare Seiten derselben Tür bzw. Treppe verbinden die Teilflächen.
use super::*;
use std::collections::BTreeMap;

type Knoten = usize;
#[derive(Default)]
struct Netz {
    wege: Vec<Vec<(Knoten, Durchgang)>>,
    seiten: BTreeMap<Durchgang, Vec<(usize, Option<Knoten>)>>,
    ziele: Vec<(String, Option<Knoten>)>,
    offen: Vec<String>,
}

impl Netz {
    fn raum(&mut self, grid: &Grid, items: &[Piece], titel: String) {
        let (_, frei, zugaenge) = grid.zugaenge(items);
        let mut teile = vec![NONE; frei.len()];
        let raum = self.ziele.len();
        let mut mitte = None;
        let mut abstand = f64::INFINITY;
        for i in 0..frei.len() {
            if !frei[i] {
                continue;
            }
            let d = grid.points[i].dist(grid.middle);
            if d < abstand {
                mitte = Some(i);
                abstand = d
            }
            if teile[i] != NONE {
                continue;
            }
            let nr = self.wege.len();
            self.wege.push(vec![]);
            let mut queue = VecDeque::from([i]);
            teile[i] = nr;
            while let Some(p) = queue.pop_front() {
                for q in grid.nachbarn(p) {
                    if frei[q] && teile[q] == NONE {
                        teile[q] = nr;
                        queue.push_back(q);
                    }
                }
            }
        }
        self.ziele.push((titel.clone(), mitte.map(|i| teile[i])));
        for (eingang, start) in grid.entries.iter().zip(zugaenge) {
            if start.is_none() {
                self.offen
                    .push(format!("{titel} · {} blockiert", name(eingang.durchgang)));
            }
            self.seiten
                .entry(eingang.durchgang)
                .or_default()
                .push((raum, start.map(|i| teile[i])));
        }
    }
    fn verbinden(&mut self) {
        for (&portal, seiten) in &self.seiten {
            match seiten.as_slice() {
                [(r, Some(a)), (s, Some(b))] if r != s => {
                    self.wege[*a].push((*b, portal));
                    self.wege[*b].push((*a, portal));
                }
                [_] if matches!(portal, Durchgang::Tuer(..)) => (), // z.B. eine Außentür
                [_, _] if seiten.iter().any(|(_, p)| p.is_none()) => (),
                _ => self.offen.push(format!(
                    "{} · Zuordnung der beiden Seiten prüfen",
                    name(portal)
                )),
            }
        }
    }
    fn bericht(&self, start: usize, breite: u16) -> Result<String, String> {
        let (titel, von) = &self.ziele[start];
        let von = von.ok_or("Im Startraum gibt es keine freie Stelle für diese Breite.")?;
        let mut vorher = vec![None; self.wege.len()];
        let mut queue = VecDeque::from([von]);
        while let Some(i) = queue.pop_front() {
            for &(j, portal) in &self.wege[i] {
                if j != von && vorher[j].is_none() {
                    vorher[j] = Some((i, portal));
                    queue.push_back(j);
                }
            }
        }
        let mut erreicht = 0;
        let mut zeilen = Vec::new();
        for (ziel, ort) in &self.ziele {
            let Some(mut i) = *ort else {
                zeilen.push(format!("{ziel} · keine freie Fläche"));
                continue;
            };
            if i != von && vorher[i].is_none() {
                zeilen.push(format!("{ziel} · kein durchgehender Weg"));
                continue;
            }
            erreicht += 1;
            let mut weg = vec![];
            while let Some((j, portal)) = vorher[i] {
                weg.push(name(portal));
                i = j;
            }
            weg.reverse();
            if !weg.is_empty() {
                zeilen.push(format!("{ziel} · {}", weg.join(" → ")))
            }
        }
        zeilen.extend(self.offen.iter().cloned());
        Ok(format!("{titel} · {erreicht} von {} Räumen bei {breite} cm erreichbar\nFreier Rasterpunkt nahe der Raummitte, einschließlich Startraum.\n{}",self.ziele.len(),zeilen.join("\n")))
    }
}
fn name(d: Durchgang) -> String {
    match d {
        Durchgang::Tuer(_, id) => format!("Tür {id}"),
        Durchgang::Treppe(k) => k.wort(),
    }
}
pub(in crate::moebel) fn pruefen(
    doc: &Doc,
    book: &Book,
    key: &str,
    breite: u16,
) -> Result<String, String> {
    if !(30..=300).contains(&breite) {
        return Err("Wegbreite von 30 bis 300 cm wählen.".into());
    }
    let mut b = book.clone();
    let mut d = doc.clone();
    let mut start = None;
    let mut netz = Netz::default();
    for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        if let Some(h) = &mut b.house {
            h.switch(&mut d, ix);
        }
        for r in spaces(&d, &b) {
            if ix == book.index() && r.key == key {
                start = Some(netz.ziele.len())
            }
            let grid = Grid::new(&r, &d, &b, breite)?;
            let items = b
                .volumes
                .furniture
                .iter()
                .filter(|f| f.ix(&b) == Some(ix) && r.contains(f.centre))
                .cloned()
                .collect::<Vec<_>>();
            netz.raum(
                &grid,
                &items,
                format!("{} · {}", b.level_name(ix), r.title()),
            );
        }
    }
    netz.verbinden();
    netz.bericht(start.ok_or("Startraum erneut wählen.")?, breite)
}

#[test]
fn gebaeudewege_nach_tueraenderung() -> Result<(), String> {
    let mut d = crate::beispiel::haus();
    let mut h = crate::gebaeude::House::new(&d)?;
    h.add(&d, true)?;
    let treppe = crate::treppe::Stair {
        lower: 0,
        nr: 0,
        start: Pt::new(0.9, 1.55),
        end: Pt::new(4.65, 1.55),
        width: 1.,
        rises: 16,
        covered: 0,
        margin: 0.03,
        art: Default::default(),
    };
    h.set_stair(0, Some(treppe));
    h.check(&d)?;
    let b = Book {
        house: Some(h),
        ..Default::default()
    };
    let key = spaces(&d, &b)
        .into_iter()
        .find(|r| r.contains(Pt::new(6.7, 1.5)))
        .unwrap()
        .key;
    let verbunden = pruefen(&d, &b, &key, 60)?;
    assert!(
        verbunden.contains("Treppe") && verbunden.contains("→"),
        "{verbunden}"
    );
    d.items.retain(|i| i.id != 15);
    let einzeln = pruefen(&d, &b, &key, 60)?;
    assert!(
        einzeln.contains("1 von ") && !einzeln.contains("→"),
        "{einzeln}"
    );
    Ok(())
}
