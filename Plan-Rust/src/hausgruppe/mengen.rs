//! Raumliste, Mengen, Öffnungen und Schichten je Haus und für alle Häuser.
//!
//! Gerechnet wird jedes Haus für sich mit denselben Regeln wie ein Projekt
//! mit einem Haus. Die gemeinsame Ausgabe stellt die Listen untereinander und
//! nennt in der ersten Spalte das Haus. Eine einschalige Haustrennwand zählt
//! beim ersten Haus der Fuge, eine zweischalige je Haus mit der eigenen Schale.
use super::fuge::Messung;
use super::*;
use crate::ausgabe::Meta;
use crate::mengen::{self, Summen, Table};

/// Was eine Ausgabe umfasst.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Umfang {
    #[default]
    Alle,
    /// Kennung eines Hauses.
    Haus(String),
}
impl Umfang {
    fn passt(&self, h: &Haus) -> bool {
        match self {
            Self::Alle => true,
            Self::Haus(k) => h.kennung == *k,
        }
    }
    /// Zusatz für den Dateinamen. Ohne Gruppe leer.
    pub fn dateizusatz(&self, book: &Book) -> String {
        match self {
            Self::Haus(k) if book.hausgruppe.haus(k).is_some() => format!("-{k}"),
            _ => String::new(),
        }
    }
}

fn auswahl(doc: &Doc, book: &Book, u: &Umfang) -> Vec<(Haus, Doc, Book)> {
    let mut v = sichten(doc, book);
    v.retain(|(h, ..)| u.passt(h));
    v
}
fn hausspalte(m: &Meta) -> String {
    m.t("Haus", "Casa", "House", "Maison").into()
}

/// Stellt gleiche Listen der Häuser untereinander. Fehlt einem Haus eine
/// Spalte, bleibt sie dort leer.
fn zusammen(m: &Meta, listen: Vec<(String, Vec<Table>)>) -> Vec<Table> {
    let mut out: Vec<Table> = Vec::new();
    for (name, tabellen) in listen {
        for t in tabellen {
            let ziel = match out.iter().position(|x| x.title == t.title) {
                Some(i) => &mut out[i],
                None => {
                    let columns = std::iter::once(hausspalte(m)).chain(t.columns.iter().cloned()).collect();
                    out.push(Table { title: t.title.clone(), columns, rows: Vec::new(), info: t.info.clone() });
                    out.last_mut().expect("eben angelegt")
                }
            };
            // Gleichnamige Spalten der Reihe nach zuordnen.
            let mut frei: Vec<usize> = (1..ziel.columns.len()).collect();
            let mut platz = Vec::with_capacity(t.columns.len());
            for c in &t.columns {
                let i = match frei.iter().position(|&i| ziel.columns[i] == *c) {
                    Some(k) => frei.remove(k),
                    None => {
                        ziel.columns.push(c.clone());
                        ziel.columns.len() - 1
                    }
                };
                platz.push(i);
            }
            for r in t.rows {
                let mut zeile = vec![String::new(); ziel.columns.len()];
                zeile[0].clone_from(&name);
                for (i, v) in platz.iter().zip(r) {
                    zeile[*i] = v;
                }
                ziel.rows.push(zeile);
            }
        }
    }
    for t in &mut out {
        let n = t.columns.len();
        t.rows.iter_mut().for_each(|r| r.resize(n, String::new()));
    }
    out
}

/// Listen eines Hauses oder aller Häuser. Räume, Mengen und Öffnungen stehen
/// wie bei einem Haus an den ersten drei Stellen.
pub(crate) fn tabellen(doc: &Doc, book: &Book, m: &Meta, u: &Umfang) -> Vec<Table> {
    if book.hausgruppe.is_empty() {
        return mengen::tables(doc, book, m);
    }
    let mut sichten = auswahl(doc, book, u);
    if matches!(u, Umfang::Haus(_)) {
        return sichten.pop().map_or_else(|| mengen::tables(doc, book, m), |(_, d, b)| mengen::tables(&d, &b, m));
    }
    let listen = sichten.iter().map(|(h, d, b)| (h.name.clone(), mengen::tables(d, b, m))).collect();
    let mut out = zusammen(m, listen);
    if let Some(q) = out.get_mut(1) {
        fugenzeilen(q, doc, book, m);
    }
    out.extend(haustrennwaende(doc, book, m));
    out
}

pub(crate) fn summen(doc: &Doc, book: &Book, u: &Umfang, tab: usize) -> Summen {
    if book.hausgruppe.is_empty() {
        return mengen::summen(doc, book, tab);
    }
    auswahl(doc, book, u).iter().map(|(_, d, b)| mengen::summen(d, b, tab)).fold(Summen::default(), |s, x| s.plus(&x))
}

/// Schichtenliste mit ihren Summen.
pub(crate) fn materialien(doc: &Doc, book: &Book, m: &Meta, u: &Umfang) -> (Table, [(String, String); 3]) {
    if book.hausgruppe.is_empty() {
        return mengen::materialien(doc, book, m);
    }
    let mut listen = Vec::new();
    let mut summe = [0.; 3];
    for (h, d, b) in auswahl(doc, book, u) {
        let (t, s) = mengen::schichtliste(&d, &b, m);
        summe = std::array::from_fn(|i| summe[i] + s[i]);
        listen.push((h.name, t));
    }
    let titel = mengen::schichtsummen(m, summe);
    if matches!(u, Umfang::Haus(_)) {
        return listen.pop().map_or_else(|| mengen::materialien(doc, book, m), |(_, t)| (t, titel));
    }
    let listen = listen.into_iter().map(|(n, t)| (n, vec![t])).collect();
    (zusammen(m, listen).pop().unwrap_or_default(), titel)
}

/// Liste und Summen für die Ausgabeansicht.
pub(crate) fn liste(doc: &Doc, book: &Book, m: &Meta, u: &Umfang, tab: usize) -> (Table, [(String, String); 3]) {
    if tab == 6 {
        return materialien(doc, book, m, u);
    }
    (tabellen(doc, book, m, u).swap_remove(tab - 1), summen(doc, book, u, tab).texte(m, tab))
}

fn paar(g: &Hausgruppe, f: &Fuge) -> String {
    let name = |k: &str| g.haus(k).map_or("?", |h| h.name.as_str());
    format!("{} · {}", name(&f.a), name(&f.b))
}
fn fuellung(f: &Fuge, m: &Meta) -> String {
    if f.stoff.is_empty() {
        m.t("offen", "da definire", "open", "à définir").into()
    } else {
        f.stoff.clone()
    }
}

/// Die Fugen am Ende der gemeinsamen Mengenliste. In das Wandvolumen gehen sie
/// nicht ein.
fn fugenzeilen(q: &mut Table, doc: &Doc, book: &Book, m: &Meta) {
    let g = &book.hausgruppe;
    let v = |x: f64| mengen::number(m, x, 4);
    for f in g.fugen.iter().filter(|f| f.art == Art::Zweischalig) {
        for l in fuge::messen(doc, book, f).laeufe {
            let [unten, oben] = l.hoehen();
            let flaeche = v(l.flaeche());
            let mut zeile = vec![
                paar(g, f),
                m.t("Projekt", "Progetto", "Project", "Projet").into(),
                format!("{} {} · {}", f.kennung, m.t("Gebäudefuge", "Giunto tra edifici", "Building joint", "Joint entre bâtiments"), fuellung(f, m)),
                format!("{} × {}", mengen::number(m, l.laenge(), 3), mengen::number(m, oben - unten, 3)),
                mengen::number(m, l.breite * 1000., 0),
                flaeche.clone(),
                v(0.),
                flaeche,
                v(l.flaeche() * l.breite),
            ];
            zeile.resize(q.columns.len(), String::new());
            q.rows.push(zeile);
        }
    }
}

/// Eine Zeile je Schalenwand und je Fuge, mit Kennung, Baustoff und Einheit.
/// Damit lassen sich Preise und Nachweise zuordnen.
pub(crate) fn haustrennwaende(doc: &Doc, book: &Book, m: &Meta) -> Option<Table> {
    let g = &book.hausgruppe;
    if g.fugen.is_empty() {
        return None;
    }
    let v = |x: f64, n: usize| mengen::number(m, x, n);
    let mut rows = Vec::new();
    for f in &g.fugen {
        let messung: Messung = fuge::messen(doc, book, f);
        for (i, k) in [&f.a, &f.b].into_iter().enumerate() {
            let Some(h) = g.haus(k) else { continue };
            let (d, b) = inhalt(doc, book, h);
            let mut gezaehlt = BTreeSet::new();
            for l in &messung.laeufe {
                // Einschalig zählt die Wand nur beim ersten Haus.
                let doppelt = if f.art == Art::Einschalig && i == 1 {
                    fuge::gemeinsame(&l.schalen[0], &l.schalen[1])
                } else {
                    Vec::new()
                };
                for w in l.schalen[i].iter().filter(|w| !doppelt.contains(&w.id)) {
                    if !gezaehlt.insert(w.id) {
                        continue;
                    }
                    let plan = b.house.as_ref().map_or(d, |x| x.doc(d, w.ebene));
                    let Some(wand) = plan.items.iter().find(|x| x.id == w.id) else { continue };
                    let offen: f64 = plan
                        .items
                        .iter()
                        .filter(|o| o.kind.is_opening() && o.host == w.id)
                        .map(|o| o.a.dist(o.b) * o.height)
                        .sum();
                    let laenge = wand.a.dist(wand.b);
                    let netto = laenge * wand.height - offen;
                    let stoff = match b.walls.get(&w.id) {
                        Some(s) if s.wood => m.t("Brettsperrholz", "Legno a strati incrociati", "Cross-laminated timber", "Bois lamellé-croisé"),
                        Some(_) => m.t("Mauerwerk", "Muratura", "Masonry", "Maçonnerie"),
                        None => m.t("offen", "da definire", "open", "à définir"),
                    };
                    rows.push(vec![
                        format!("{k}/W-{:02}", w.id),
                        h.name.clone(),
                        b.level_label(w.ebene, m.lang, false),
                        match f.art {
                            Art::Zweischalig => m.t("Eigene Schale", "Parete propria", "Own leaf", "Voile propre"),
                            Art::Einschalig => m.t("Gemeinsame Wand", "Parete comune", "Shared wall", "Mur commun"),
                        }
                        .into(),
                        stoff.into(),
                        v(w.dicke * 1000., 0),
                        v(laenge, 3),
                        v(wand.height, 3),
                        v(netto, 4),
                        v(netto * w.dicke, 4),
                    ]);
                }
            }
        }
        if f.art == Art::Zweischalig {
            for l in &messung.laeufe {
                let [unten, oben] = l.hoehen();
                rows.push(vec![
                    f.kennung.clone(),
                    paar(g, f),
                    m.t("Projekt", "Progetto", "Project", "Projet").into(),
                    m.t("Gebäudefuge", "Giunto tra edifici", "Building joint", "Joint entre bâtiments").into(),
                    fuellung(f, m),
                    v(l.breite * 1000., 0),
                    v(l.laenge(), 3),
                    v(oben - unten, 3),
                    v(l.flaeche(), 4),
                    v(l.flaeche() * l.breite, 4),
                ]);
            }
        }
    }
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(Table {
        title: s("Haustrennwände", "Pareti divisorie tra edifici", "Party walls", "Murs séparatifs"),
        columns: vec![
            s("Kennung", "ID", "ID", "ID"),
            hausspalte(m),
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Art", "Tipo", "Type", "Type"),
            s("Baustoff", "Materiale", "Material", "Matériau"),
            s("Dicke mm", "Spessore mm", "Depth mm", "Ép. mm"),
            s("Länge m", "Lunghezza m", "Length m", "Longueur m"),
            s("Höhe m", "Altezza m", "Height m", "Hauteur m"),
            s("Netto m²", "Netto m²", "Net m²", "Net m²"),
            s("Netto m³", "Netto m³", "Net m³", "Net m³"),
        ],
        rows,
        info: s(
            "Schalen wie in den Bauteilmengen, sie zählen dort beim eigenen Haus. Die Fuge reicht so weit, wie beide Häuser nebeneinanderstehen.",
            "Pareti come nelle quantità per elemento, conteggiate nella propria casa. Il giunto copre la parte in cui le due case sono affiancate.",
            "Leaves as in the element quantities, counted with their own house. The joint covers the area where both houses stand side by side.",
            "Voiles comme dans les quantités par élément, comptés avec leur maison. Le joint couvre la partie où les deux maisons sont côte à côte.",
        ),
    })
}

/// Gemerkte Liste der Ausgabeansicht. Neu gerechnet wird nur bei geändertem
/// Stand.
#[derive(Default)]
pub(crate) struct Ablage {
    pub umfang: Umfang,
    #[allow(clippy::type_complexity)]
    liste: Option<(([u64; 2], usize, Umfang, Meta), (Table, [(String, String); 3]))>,
}
impl Ablage {
    pub fn lesen(&mut self, revision: [u64; 2], doc: &Doc, book: &Book, m: &Meta, tab: usize) -> (Table, [(String, String); 3]) {
        if matches!(&self.umfang, Umfang::Haus(k) if book.hausgruppe.haus(k).is_none()) {
            self.umfang = Umfang::Alle;
        }
        let key = (revision, tab, self.umfang.clone(), m.clone());
        if let Some((k, v)) = &self.liste {
            if *k == key {
                return v.clone();
            }
        }
        let neu = liste(doc, book, m, &self.umfang, tab);
        self.liste = Some((key, neu.clone()));
        neu
    }
}

/// Zusätzliche Dateien im Ausgabepaket: jede Liste je Haus und die
/// Haustrennwände. Die Hauptdateien enthalten alle Häuser.
pub(crate) fn dateien(doc: &Doc, book: &Book, m: &Meta) -> R<crate::ausgabe::Files> {
    let mut out = Vec::new();
    let key = m.stem();
    for h in &book.hausgruppe.haeuser {
        let u = Umfang::Haus(h.kennung.clone());
        for (name, t) in ["Rooms", "Quantities", "Openings"].iter().zip(tabellen(doc, book, m, &u)) {
            out.push((format!("{key}-{}-{name}.csv", h.kennung), mengen::csv(&t, m).into_bytes()));
        }
        let ifc = crate::ifc::write_house(doc, book, m, crate::ifc_schema::Schema::Ifc4, &h.kennung)?;
        out.push((format!("{key}-{}.ifc", h.kennung), ifc.into_bytes()));
    }
    if let Some(t) = haustrennwaende(doc, book, m) {
        out.push((format!("{key}-PartyWalls.csv"), mengen::csv(&t, m).into_bytes()));
    }
    Ok(out)
}
