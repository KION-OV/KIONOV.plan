//! Schornstein am aktuellen Modell: Länge, Oberkante, Durchbrüche, Körper und
//! Befunde. Alle Ausgaben lesen denselben Stand. Höhen gelten über
//! Projekt-Null.
use super::oeffnung::{dachstellen, geschlossene_decken, Dachstelle};
use super::*;
use crate::baukoerper::dach::innen;
use crate::dacheinbau::{Farbe, Stueck};
use crate::kern::Kind;
use crate::teilgeschoss::schnittflaeche;
use crate::werkbereich::maske::zahl;
use crate::werkbereich::{Befund, Stufe};

const EPS: f64 = 1e-6;

/// Öffnung in einer Geschossplatte oder der Dachplatte.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Durchbruch {
    /// Geschossplatte, gleich der Geschosszahl für die Dachplatte.
    pub ebene: usize,
    pub kontur: Vec<Pt>,
    pub holz: bool,
    /// Fläche innerhalb der Platte.
    pub flaeche: f64,
}
/// Öffnung in einem Dach.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dachoeffnung {
    pub dach: String,
    /// In der Dachebene gemessen.
    pub flaeche: f64,
    pub gruende: Vec<String>,
    /// Umriss im Grundriss und Geschoss des Dachs.
    pub kontur: Vec<Pt>,
    pub ebene: usize,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zugstand {
    pub id: u32,
    pub angabe: Zug,
    pub unten: f64,
    pub oben: f64,
    /// Höchste Dachfläche über dem Zug. `None` ohne Dachmodell.
    pub dach: Option<Dachstelle>,
    pub decken: Vec<Durchbruch>,
    pub daecher: Vec<Dachoeffnung>,
}
impl Zugstand {
    pub fn laenge(&self) -> f64 {
        (self.oben - self.unten).max(0.)
    }
    /// Volumen je Schale, von innen nach außen.
    pub fn schalen(&self) -> Vec<f64> {
        let mut t = 0.;
        let je = |s: &Schale| {
            let innen = self.angabe.flaeche(t);
            t += s.dicke;
            (self.angabe.flaeche(t) - innen) * self.laenge()
        };
        self.angabe.schalen.iter().map(je).collect()
    }
    pub fn volumen(&self) -> f64 {
        self.schalen().iter().sum()
    }
    /// Oberkante über dem höchsten Punkt des Dachs.
    pub fn ueber_first(&self) -> Option<f64> {
        self.dach.as_ref().map(|d| self.oben - d.first)
    }
}
/// Rauchrohr von der Feuerstätte zum Zug.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Rauchrohr {
    pub zug: u32,
    /// Achse ab Oberkante oder Rückseite der Feuerstätte.
    pub punkte: Vec<(Pt, f64)>,
    pub durchmesser: f64,
}
impl Rauchrohr {
    pub fn laenge(&self) -> f64 {
        self.punkte.windows(2).map(|w| w[0].0.dist(w[1].0).hypot(w[0].1 - w[1].1)).sum()
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ofenstand {
    pub id: u32,
    pub angabe: Feuerstaette,
    /// Fußboden.
    pub z: f64,
    pub rohr: Option<Rauchrohr>,
}
/// Körper eines Bauteils für 3D, Schnitt und IFC.
#[derive(Clone, Debug)]
pub(crate) struct Koerper {
    pub kennung: String,
    /// Geschoss, mit dem der Körper ein- und ausgeblendet wird.
    pub ebene: usize,
    /// So viele Geschossfugen liegen in der aufgezogenen Ansicht darunter.
    pub fugen: usize,
    pub stueck: Stueck,
}
#[derive(Clone, Debug)]
pub(crate) struct Stand {
    pub fussboden: Vec<f64>,
    /// Unterkante der Dachplatte.
    pub decke: f64,
    pub zuege: Vec<Zugstand>,
    pub oefen: Vec<Ofenstand>,
    pub befunde: Vec<Befund>,
}

fn schalenfarbe(s: Schalenart) -> Option<Farbe> {
    match s {
        Schalenart::Innenrohr => Some(Farbe::Metall),
        Schalenart::Daemmung => Some(Farbe::Rohr),
        Schalenart::Luftspalt => None,
        Schalenart::Mantel => Some(Farbe::Mauerwerk),
    }
}
/// Konvexes Prisma über einem Umriss.
fn prisma(k: &[Pt], unten: f64, oben: f64, farbe: Farbe) -> Stueck {
    let k = crate::baukoerper::dach::ccw(k.to_vec());
    Stueck {
        unten: k.iter().map(|p| (*p, unten)).collect(),
        oben: k.iter().map(|p| (*p, oben)).collect(),
        farbe,
    }
}

impl Zugstand {
    /// Schalen zwischen zwei Höhen. Jede Schale besteht aus einem Stück je
    /// Seite, damit der Querschnitt frei bleibt.
    fn stuecke(&self, unten: f64, oben: f64) -> Vec<Stueck> {
        let mut out = Vec::new();
        let mut t = 0.;
        for s in &self.angabe.schalen {
            let (i, a) = (self.angabe.umriss(t), self.angabe.umriss(t + s.dicke));
            t += s.dicke;
            let Some(farbe) = schalenfarbe(s.art) else { continue };
            for k in 0..i.len() {
                let n = (k + 1) % i.len();
                out.push(prisma(&[a[k], a[n], i[n], i[k]], unten, oben, farbe));
            }
        }
        out
    }
    /// Türchen der Reinigungsöffnungen, 2 cm vor der Außenseite.
    fn tueren(&self, fussboden: &[f64]) -> Vec<(usize, Stueck)> {
        let z = &self.angabe;
        let je = |r: &Reinigung| {
            let (w, ab) = z.seite(r);
            let (s, c) = w.to_radians().sin_cos();
            let mitte = z.ort + Pt::new(c, s) * (ab + 0.01);
            let unten = fussboden[r.ebene] + r.hoehe;
            (r.ebene, prisma(&rechteck(mitte, w, 0.01, r.breite * 0.5), unten, unten + r.hoch, Farbe::Deckel))
        };
        z.reinigung.iter().map(je).collect()
    }
}
impl Ofenstand {
    fn stuecke(&self) -> Vec<Stueck> {
        let f = &self.angabe;
        let mut out = vec![prisma(&f.umriss(), self.z, self.z + f.hoehe, Farbe::Rahmen)];
        let Some(r) = &self.rohr else { return out };
        let h = r.durchmesser * 0.5;
        for w in r.punkte.windows(2) {
            let [(a, za), (b, zb)] = [w[0], w[1]];
            if a.dist(b) < EPS {
                out.push(prisma(&rechteck(a, f.drehung, h, h), za, zb, Farbe::Metall));
                continue;
            }
            let u = (b - a) * (1. / a.dist(b));
            let n = Pt::new(-u.y, u.x) * h;
            // Der Bogen reicht bis zur Außenkante des lotrechten Stücks.
            let a = if r.punkte.len() > 2 { a - u * h } else { a };
            out.push(prisma(&[a - n, b - n, b + n, a + n], za - h, za + h, Farbe::Metall));
        }
        out
    }
}
impl Stand {
    /// Körper je Geschoss, damit die aufgezogene Ansicht stimmt.
    pub fn koerper(&self) -> Vec<Koerper> {
        let n = self.fussboden.len();
        let mut out = Vec::new();
        for z in &self.zuege {
            let kennung = zugkennung(z.id);
            let mut neu = |ebene: usize, fugen: usize, s: Vec<Stueck>| {
                out.extend(s.into_iter().map(|stueck| Koerper { kennung: kennung.clone(), ebene, fugen, stueck }));
            };
            for i in z.angabe.von..=n {
                let von = if i == n { self.decke } else { self.fussboden[i] };
                let bis = match i {
                    _ if i == n => z.oben,
                    _ if i + 1 == n => self.decke,
                    _ => self.fussboden[i + 1],
                };
                let (von, bis) = (von.max(z.unten), bis.min(z.oben));
                if bis - von > EPS {
                    neu(i.min(n - 1), i, z.stuecke(von, bis));
                }
            }
            for (ebene, t) in z.tueren(&self.fussboden) {
                neu(ebene, ebene, vec![t]);
            }
        }
        for f in &self.oefen {
            let (ebene, kennung) = (f.angabe.ebene, ofenkennung(f.id));
            let neu = |stueck| Koerper { kennung: kennung.clone(), ebene, fugen: ebene, stueck };
            out.extend(f.stuecke().into_iter().map(neu));
        }
        out
    }
    /// Körper eines Bauteils ohne Trennung nach Geschossen.
    pub fn ganz(&self, kennung: &str) -> Vec<Stueck> {
        if let Some(z) = self.zuege.iter().find(|z| zugkennung(z.id) == kennung) {
            let mut out = z.stuecke(z.unten, z.oben);
            out.extend(z.tueren(&self.fussboden).into_iter().map(|t| t.1));
            return out;
        }
        self.oefen.iter().filter(|f| ofenkennung(f.id) == kennung).flat_map(Ofenstand::stuecke).collect()
    }
}

/// Stand am aktuellen Modell. Scheitert nur ohne Gebäude.
pub(crate) fn auswerten(doc: &Doc, book: &Book) -> R<Stand> {
    let h = book.house.as_ref().ok_or("Zuerst ein Gebäude mit Geschossen anlegen.")?;
    let n = h.levels.len();
    let fussboden: Vec<f64> = (0..n).map(|i| h.z(i)).collect();
    let decke = fussboden[n - 1] + h.levels[n - 1].clear;
    let einbauten = if book.schornsteine.zuege.is_empty() { Vec::new() } else { crate::dacheinbau::auswerten(book) };
    let zuege: Vec<Zugstand> = book
        .schornsteine
        .zuege
        .iter()
        .map(|(id, z)| {
            let unten = fussboden[z.von] + z.fuss;
            let stellen = dachstellen(book, z);
            let dachhoehe = stellen.first().map_or(h.top(), |s| s.z);
            let decken = (z.von + 1..=n).filter_map(|i| {
                let p = h.levels.get(i).map_or(&h.roof, |l| &l.plate);
                let holz = p.holz.is_some();
                let kontur = z.oeffnung(holz);
                let flaeche = schnittflaeche(&p.outline, &kontur);
                (p.depth() > EPS && flaeche > EPS).then_some(Durchbruch { ebene: i, kontur, holz, flaeche })
            });
            let daecher = stellen.iter().enumerate().filter_map(|(k, s)| {
                let kennung = oeffnung::durchfuehrungskennung(*id, z, k);
                let e = einbauten.iter().find(|e| e.einbau.id == kennung)?;
                Some(Dachoeffnung {
                    dach: s.name.clone(),
                    flaeche: if e.gueltig() { e.flaeche } else { 0. },
                    gruende: e.gruende.clone(),
                    kontur: e.umriss.clone(),
                    ebene: s.geschoss,
                })
            });
            Zugstand {
                id: *id,
                unten,
                oben: dachhoehe + z.ueber_dach,
                decken: decken.collect(),
                daecher: daecher.collect(),
                dach: stellen.into_iter().next(),
                angabe: z.clone(),
            }
        })
        .collect();
    let oefen: Vec<Ofenstand> = book
        .schornsteine
        .feuerstaetten
        .iter()
        .map(|(id, f)| {
            let z = fussboden[f.ebene];
            let rohr = f.anschluss.as_ref().and_then(|a| {
                let zug = book.schornsteine.zuege.get(&a.zug)?;
                rauchrohr(f, a, zug, z)
            });
            Ofenstand { id: *id, angabe: f.clone(), z, rohr }
        })
        .collect();
    let mut s = Stand { fussboden, decke, zuege, oefen, befunde: Vec::new() };
    if !book.schornsteine.is_empty() {
        s.befunde = befunde(&s, doc, book);
        s.befunde.sort_by_key(|b| b.stufe);
    }
    Ok(s)
}

/// Weg von `von` in Richtung `nach` bis zum Rand des Umrisses. Der letzte
/// Treffer zählt, wenn `von` darin liegt, sonst der erste.
fn rand(k: &[Pt], von: Pt, nach: Pt) -> Option<f64> {
    let l = von.dist(nach);
    if l < EPS {
        return None;
    }
    let s = crate::platte::strecken(k, von, nach);
    if innen(k, von) { s.first().map(|s| s.1) } else { s.first().map(|s| s.0) }
}
/// Rauchrohr zur Mitte des Zugs. Liegt der Anschluss über der Feuerstätte,
/// steigt es zuerst lotrecht. `None`, wenn beide ineinander stehen.
fn rauchrohr(f: &Feuerstaette, a: &Anschluss, zug: &Zug, z: f64) -> Option<Rauchrohr> {
    let bis = rand(&zug.umriss(zug.wandung()), f.ort, zug.ort).filter(|_| !innen(&zug.umriss(zug.wandung()), f.ort))?;
    let u = (zug.ort - f.ort) * (1. / f.ort.dist(zug.ort));
    let ende = (f.ort + u * bis, z + a.hoehe);
    let punkte = if a.hoehe > f.hoehe + EPS {
        vec![(f.ort, z + f.hoehe), (f.ort, z + a.hoehe), ende]
    } else {
        let ab = rand(&f.umriss(), f.ort, zug.ort)?;
        if ab > bis {
            return None;
        }
        vec![(f.ort + u * ab, z + a.hoehe), ende]
    };
    Some(Rauchrohr { zug: a.zug, punkte, durchmesser: a.durchmesser })
}

fn befunde(s: &Stand, doc: &Doc, book: &Book) -> Vec<Befund> {
    let mut b = Vec::new();
    let geschoss = |i: usize| book.level_label(i, 0, false);
    let geschlossen = geschlossene_decken(book);
    for z in &s.zuege {
        let (k, a) = (zugkennung(z.id), &z.angabe);
        let mut melden =
            |stufe, text: String, hilfe: &str| b.push(Befund::neu(stufe, k.clone(), text, hilfe).bei(a.ort));
        if z.oben <= z.unten + EPS {
            melden(Stufe::Fehler, "Oberkante liegt unter dem Fuß".into(), "Fuß oder Höhe über Dach ändern.");
        }
        if z.dach.is_none() {
            let hilfe = "Ein Dach über dem Zug anlegen. Bis dahin zählt die Höhe ab der Dachplatte.";
            melden(Stufe::Offen, "Dachmodell über dem Zug fehlt, die Oberkante bleibt offen".into(), hilfe);
        }
        for d in z.daecher.iter().filter(|d| !d.gruende.is_empty()) {
            let text = format!("Keine Öffnung in {}, der Zug {}", d.dach, d.gruende.join(", "));
            melden(Stufe::Fehler, text, "Den Zug versetzen, bis er ganz in einer Dachfläche liegt.");
        }
        for (_, d) in geschlossen.iter().filter(|g| g.0 == z.id) {
            let text = format!("Decke D-{d:02} nimmt die Öffnung nicht auf");
            melden(Stufe::Fehler, text, "Rand und Schichten der Decke prüfen und den Zug erneut übernehmen.");
        }
        let am_holz = z.dach.is_some() || z.decken.iter().any(|d| d.holz);
        if a.abstand.is_none() && am_holz {
            let hilfe = "Den Abstand aus Zulassung oder Vorschrift mit Quelle eintragen.";
            melden(Stufe::Offen, "Abstand zu Holz fehlt".into(), hilfe);
        }
        if a.reinigung.is_empty() {
            melden(Stufe::Offen, "Reinigungsöffnung fehlt".into(), "Lage und Größe eintragen.");
        }
        for r in &a.reinigung {
            let unten = s.fussboden[r.ebene] + r.hoehe;
            let (aussen, laengs) = a.aussen();
            let seite = if r.seite % 2 == 0 { aussen } else { laengs };
            if unten < z.unten - EPS || unten + r.hoch > z.oben + EPS {
                let text = format!("Reinigungsöffnung in {} liegt außerhalb des Zugs", geschoss(r.ebene));
                melden(Stufe::Fehler, text, "Geschoss oder Höhe ändern.");
            } else if r.breite > seite + EPS {
                melden(Stufe::Fehler, "Reinigungsöffnung ist breiter als der Zug".into(), "Die Breite verringern.");
            }
        }
        let aussen = a.umriss(a.wandung());
        if let Some(x) = s.zuege.iter().find(|x| {
            let w = x.angabe.umriss(x.angabe.wandung());
            x.id < z.id && x.unten < z.oben && z.unten < x.oben && schnittflaeche(&w, &aussen) > EPS
        }) {
            melden(Stufe::Fehler, format!("Überschneidet {}", zugkennung(x.id)), "Einen der beiden Züge versetzen.");
        }
        if let Some(h) = &book.house {
            for i in a.von..h.levels.len() {
                if let Some(w) = wand(h.doc(doc, i), &aussen) {
                    let text = format!("Steht in Wand {w} im {}", geschoss(i));
                    melden(Stufe::Hinweis, text, "Den Zug vor die Wand setzen oder die Wand dort aussparen.");
                }
            }
        }
        if !s.oefen.iter().any(|f| f.angabe.anschluss.as_ref().is_some_and(|a| a.zug == z.id)) {
            melden(Stufe::Offen, "Keine Feuerstätte angeschlossen".into(), "Ofen oder Kamin einsetzen und anschließen.");
        }
    }
    for f in &s.oefen {
        let (k, a) = (ofenkennung(f.id), &f.angabe);
        let mut melden =
            |stufe, text: String, hilfe: &str| b.push(Befund::neu(stufe, k.clone(), text, hilfe).bei(a.ort));
        let Some(x) = &a.anschluss else {
            melden(Stufe::Offen, "Anschluss an einen Schornstein fehlt".into(), "Zug, Höhe und Durchmesser wählen.");
            continue;
        };
        let Some(z) = s.zuege.iter().find(|z| z.id == x.zug) else { continue };
        let hoehe = f.z + x.hoehe;
        if f.rohr.is_none() || schnittflaeche(&a.umriss(), &z.angabe.umriss(z.angabe.wandung())) > EPS {
            melden(Stufe::Fehler, format!("Steht in {}", zugkennung(z.id)), "Die Feuerstätte versetzen.");
        }
        if hoehe < z.unten || hoehe > z.oben {
            let text = format!("Anschluss liegt außerhalb von {}", zugkennung(z.id));
            melden(Stufe::Fehler, text, "Höhe des Anschlusses oder Fuß des Zugs ändern.");
        }
        let licht = z.angabe.breite.min(z.angabe.tiefe);
        if x.durchmesser > licht + EPS {
            let text = format!("Rauchrohr ist weiter als der Zug mit {} m", zahl(licht, 2));
            melden(Stufe::Fehler, text, "Durchmesser oder Querschnitt anpassen.");
        }
    }
    b
}
/// Erste Wand, in der der Umriss steht.
fn wand(doc: &Doc, aussen: &[Pt]) -> Option<u32> {
    let steht = |w: &&crate::kern::Item| {
        let l = w.a.dist(w.b);
        if w.kind != Kind::Wall || l < EPS {
            return false;
        }
        let drehung = (w.b.y - w.a.y).atan2(w.b.x - w.a.x).to_degrees();
        schnittflaeche(&rechteck((w.a + w.b) * 0.5, drehung, l * 0.5, w.thick * 0.5), aussen) > 1e-4
    };
    doc.items.iter().find(steht).map(|w| w.id)
}
