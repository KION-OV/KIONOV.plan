//! PLN-09 · Leistungsverzeichnis aus den laufenden Baukosten.
//!
//! Mengen und Preise kommen fertig aus `mitrechnung::kosten`. Dieses Modul
//! misst nichts. Es fasst gleiche Preispositionen zusammen, ordnet sie
//! Gewerken zu und behält zu jedem Bauteil Herleitung, Bezugsgeometrie und
//! einzelne Abzüge in der Form von `listen::Menge`. Gespeichert sind nur
//! eigene Texte, eigene Gewerke und festgehaltene Stände ([`Angaben`]).
use crate::{
    detail::Book,
    kern::{Doc, Item, Kind},
    listen::{plan, Abzug, Bezug, Menge, Umrisse},
    mitrechnung::{
        kosten::{self, katalog::Katalog, Bauteil, Fremd, Gebaeudekosten, Herkunft},
        mengenliste::{zahl, Einheit, Posten, Zustand},
    },
    kostenfortschreibung::Preisstand,
    richtpreise::{KeinPreis, Sprache},
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod angaben;
mod ausgabe;
pub(crate) mod auftrag;
mod blatt;
mod fachauftrag;
pub(crate) mod fenster;
mod gewerk;
#[cfg(test)]
mod tests;
mod vergleich;

pub(crate) use angaben::Angaben;
pub(crate) use fachauftrag::FACHAUFTRAG;
pub(crate) use fenster::Werkzeug;
pub(crate) use gewerk::Gewerk;

/// Menge eines Bauteils in einer Position.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ansatz {
    /// Dauerhafte Kennung des Bauteils mit seiner Schicht.
    pub teil: String,
    pub bezeichnung: String,
    pub geschoss: usize,
    /// Nummer im Grundriss des Geschosses.
    pub objekt: Option<u32>,
    pub bezug: Bezug,
    /// In der Einheit der Position. Abzüge ebenso.
    pub menge: Menge,
    pub cent: Option<i64>,
    /// Warum der Betrag fehlt.
    pub offen: Option<String>,
    /// Was am Preis zu prüfen ist.
    pub hinweis: Option<String>,
}

/// Eine Position des Leistungsverzeichnisses.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Position {
    /// Bleibt bei Modelländerungen gleich. Daran hängen Texte und Stände.
    pub schluessel: String,
    /// Laufende Nummer, etwa „03.002“. Sie folgt der heutigen Reihenfolge.
    pub nummer: String,
    pub gewerk: Gewerk,
    pub gewerk_eigen: bool,
    /// Eigener Text, sonst [`Position::vorgabe`].
    pub kurztext: String,
    pub vorgabe: String,
    pub langtext: String,
    /// Kodex ohne Jahr, wenn die Position im Preisverzeichnis steht.
    pub kodex: Option<String>,
    /// Kurztext aus dem geladenen Preisverzeichnis. Steht nie im Projekt.
    pub amtlich: Option<String>,
    pub quelle: String,
    pub einheit: Einheit,
    /// Summe der bekannten Mengen. `None`, wenn alle fehlen.
    pub menge: Option<f64>,
    /// Euro je Einheit.
    pub preis: Option<f64>,
    /// PLN-10 · Preis in seiner eigenen Währung, wenn sie nicht Euro ist.
    pub fremd: Option<Fremd>,
    /// Summe der gerundeten Beträge je Bauteil wie in den Baukosten.
    pub cent: Option<i64>,
    pub ansaetze: Vec<Ansatz>,
    /// Gründe für offene Mengen oder Beträge.
    pub offen: Vec<String>,
    /// Was am Preis zu prüfen ist.
    pub hinweise: Vec<String>,
}
impl Position {
    /// Bauteile ohne Betrag.
    pub fn offene(&self) -> usize {
        self.ansaetze.iter().filter(|a| a.cent.is_none()).count()
    }
    /// Bauteile ohne Menge.
    pub fn ohne_menge(&self) -> usize {
        self.ansaetze.iter().filter(|a| a.menge.wert.is_none()).count()
    }
    pub fn text_eigen(&self) -> bool {
        self.kurztext != self.vorgabe
    }
    /// Menge vor Abzug der Öffnungen, wenn es Abzüge gibt.
    pub fn brutto(&self) -> Option<f64> {
        let hat = self.ansaetze.iter().any(|a| a.menge.brutto.is_some());
        hat.then(|| self.ansaetze.iter().filter_map(|a| a.menge.brutto.or(a.menge.wert)).sum::<f64>())
    }
    pub fn abzuege(&self) -> f64 {
        self.ansaetze.iter().flat_map(|a| &a.menge.abzuege).map(|a| a.wert).sum()
    }
}

/// Bauteile, deren Leistung eine andere Position schon enthält.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Enthalten {
    pub titel: String,
    pub grund: String,
    pub anzahl: usize,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gewerksumme {
    pub gewerk: Gewerk,
    pub positionen: usize,
    /// `None`, solange keine Position einen Betrag hat.
    pub cent: Option<i64>,
    /// Positionen ohne vollständigen Betrag.
    pub offen: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Verzeichnis {
    /// Nach Gewerk und Nummer geordnet.
    pub positionen: Vec<Position>,
    pub enthalten: Vec<Enthalten>,
    /// Summe in Cent, gleich „Baukosten netto“.
    pub netto: i64,
    /// Quellenangabe des Preisverzeichnisses.
    pub quelle: Option<String>,
    /// Bei mehreren Häusern: welches gerechnet ist.
    pub haus: Option<String>,
    /// PLN-10 · Ausgabe des Preisverzeichnisses hinter den Preisen.
    pub preisstand: Option<Preisstand>,
}
impl Verzeichnis {
    pub fn position(&self, schluessel: &str) -> Option<&Position> {
        self.positionen.iter().find(|p| p.schluessel == schluessel)
    }
    /// Positionen ohne vollständigen Betrag.
    pub fn offen(&self) -> usize {
        self.positionen.iter().filter(|p| p.offene() > 0).count()
    }
    pub fn summen(&self) -> Vec<Gewerksumme> {
        let mut out: Vec<Gewerksumme> = Vec::new();
        for p in &self.positionen {
            if out.last().is_none_or(|s| s.gewerk != p.gewerk) {
                out.push(Gewerksumme { gewerk: p.gewerk, positionen: 0, cent: None, offen: 0 });
            }
            let s = out.last_mut().expect("Gewerk");
            s.positionen += 1;
            s.offen += usize::from(p.offene() > 0);
            if let Some(c) = p.cent {
                *s.cent.get_or_insert(0) += c;
            }
        }
        out
    }
}

/// Schichten, von deren Fläche die Öffnungen der Wand abgehen. Sturz, Glas und
/// Profile kennen ihre Wandöffnungen, ziehen sie aber nicht ab.
const MIT_ABZUG: [&str; 6] = [
    "wand/kern",
    "wand/daemmung",
    "wand/perimeterdaemmung",
    "wand/innenputz",
    "wand/aussenputz",
    "wand/ungeschichtet",
];

/// Öffnung in der Ansicht ihrer Wand, in Metern ab Wandanfang und Fußboden.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Loch {
    pub id: u32,
    pub name: String,
    pub x: [f64; 2],
    pub z: [f64; 2],
}
impl Loch {
    /// So geschnitten wie in `schichten`: nur der Teil innerhalb der Wand.
    pub fn neu(wand: &Item, o: &Item) -> Option<Self> {
        let l = wand.a.dist(wand.b);
        if o.host != wand.id || !o.kind.is_opening() || l < 1e-9 {
            return None;
        }
        let (ux, uy) = ((wand.b.x - wand.a.x) / l, (wand.b.y - wand.a.y) / l);
        let lage = |x: f64, y: f64| (x - wand.a.x) * ux + (y - wand.a.y) * uy;
        let (s, t) = (lage(o.a.x, o.a.y), lage(o.b.x, o.b.y));
        let x = [s.min(t).max(0.), s.max(t).min(l)];
        let z = [o.sill.max(0.), (o.sill + o.height).min(wand.height)];
        (x[1] > x[0] && z[1] > z[0]).then(|| Self { id: o.id, name: crate::oeffnung::kennung(o), x, z })
    }
    pub fn breite(&self) -> f64 {
        self.x[1] - self.x[0]
    }
    pub fn hoehe(&self) -> f64 {
        self.z[1] - self.z[0]
    }
    pub fn flaeche(&self) -> f64 {
        self.breite() * self.hoehe()
    }
}
/// Alle Öffnungen einer Wand.
pub(crate) fn loecher(d: &Doc, wand: u32) -> Vec<Loch> {
    let Some(w) = d.items.iter().find(|i| i.id == wand && i.kind == Kind::Wall) else { return Vec::new() };
    d.items.iter().filter_map(|o| Loch::neu(w, o)).collect()
}

/// Menge einer Kostenzeile, bei `genau` mit den einzelnen Öffnungen als Abzug.
fn menge(doc: &Doc, book: &Book, b: &Bauteil, z: &kosten::Zeile, genau: bool) -> Menge {
    let p = &b.posten;
    let Some(wert) = z.menge else {
        return Menge::fehlt(z.einheit, z.offen.clone().unwrap_or_else(|| "Die Menge fehlt.".into()));
    };
    if !genau {
        return Menge::neu(wert, z.einheit, "");
    }
    let mut weg = p.herleitung.clone();
    if z.einheit != p.einheit || (wert - p.menge).abs() > 1e-9 {
        let daraus = format!("{} {}", zahl(wert, 3), z.einheit.kurz());
        weg = if weg.is_empty() { daraus } else { format!("{weg}, daraus {daraus}") };
    }
    let mut m = Menge::neu(wert, z.einheit, weg);
    let Some((e, wand)) = p.einzel.as_ref().zip(p.objekt).filter(|_| MIT_ABZUG.contains(&p.art.as_str())) else {
        return m;
    };
    let einzelpreis = b.herkunft == Herkunft::Einzelpreis;
    // Ein Einzelpreis übermisst Öffnungen bis zu seiner eigenen Grenze.
    let grenze = match book.costs.rates().get(&e.schluessel) {
        Some(r) if einzelpreis => r.threshold,
        _ => 0.,
    };
    let faktor = match (einzelpreis, z.einheit, p.menge_in(Einheit::Quadratmeter)) {
        (true, _, _) => e.tiefe,
        (_, Einheit::Stueck | Einheit::Meter, _) => return m,
        (_, _, Some(f)) if f > 1e-9 => wert / f,
        _ => return m,
    };
    let mut uebermessen = 0;
    for l in loecher(plan(doc, book, p.geschoss), wand) {
        // Die Grenze gilt für das volle Maß der Öffnung wie in den Einzelpreisen.
        let voll = e.oeffnungen.iter().find(|o| o.0 == l.id).map_or(l.flaeche(), |o| o.1);
        if einzelpreis && voll <= grenze {
            uebermessen += 1;
            continue;
        }
        m.abzuege.push(Abzug {
            text: format!("{} · {} × {} m", l.name, zahl(l.breite(), 3), zahl(l.hoehe(), 3)),
            wert: l.flaeche() * faktor,
            objekt: Some(l.id),
        });
    }
    if uebermessen > 0 {
        m.herleitung.push_str(&format!(
            ", {uebermessen} Öffnungen bis {} m² nach der Regel im Einzelpreis nicht abgezogen",
            zahl(grenze, 2)
        ));
    }
    if !m.abzuege.is_empty() {
        m.brutto = Some(wert + m.abzuege.iter().map(|a| a.wert).sum::<f64>());
    }
    m
}

/// Was zwei Bauteile gemeinsam haben, damit sie in einer Position stehen.
struct Kopf {
    schluessel: String,
    vorgabe: String,
    kodex: Option<String>,
    quelle: String,
    einheit: Einheit,
    preis: Option<f64>,
    fremd: Option<Fremd>,
}
impl Kopf {
    /// Bauteil ohne Preisposition. Die Position bleibt offen.
    fn offen(b: &Bauteil) -> Self {
        let titel = kosten::typtitel(&b.typ);
        let ungeklaert = b.posten.zustand == Zustand::Ungeklaert;
        Self {
            schluessel: format!("{}|{}", if ungeklaert { "ungeklaert" } else { "typ" }, b.typ),
            vorgabe: if ungeklaert { format!("{titel} · Bestand oder Neubau offen") } else { titel },
            kodex: None,
            quelle: String::new(),
            einheit: b.posten.einheit,
            preis: None,
            fremd: None,
        }
    }
    fn neu(b: &Bauteil, z: &kosten::Zeile, k: Option<&Katalog>) -> Self {
        let titel = kosten::typtitel(&b.typ);
        let (schluessel, vorgabe) = if b.herkunft == Herkunft::Einzelpreis {
            // Verschiedene Einzelpreise ergeben eigene Positionen.
            // Der Kurs gehört nicht zur Kennung, sonst wäre jeder neue Kurs eine
            // neue Position.
            let preis = match (&z.fremd, z.preis) {
                (Some(f), _) => format!("{:.4} {}", f.preis, f.waehrung),
                (None, Some(v)) => format!("{v:.4}"),
                (None, None) => "offen".into(),
            };
            (format!("einzel|{}|{preis}", b.typ), format!("{titel} · Einzelpreis"))
        } else if let Some(kodex) = &z.kodex {
            let mut s = format!("kodex|{kodex}|{}", z.einheit.kurz());
            let mut text = z.leistung.clone();
            // Hängt der Einheitspreis an der Dicke, bekommt jede ihre Position.
            let mm = b.typ.rsplit('|').next().filter(|mm| !mm.is_empty());
            if let Some(mm) = mm.filter(|_| nach_dicke(k, kodex, z.einheit)) {
                s.push_str(&format!("|{mm}"));
                text.push_str(&format!(" · {} mm", mm.replace('.', ",")));
            }
            (s, text)
        } else {
            let s = format!("eigen|{}|{}|{}", b.typ, z.einheit.kurz(), z.leistung);
            (s, format!("{titel} · {}", z.leistung))
        };
        Self {
            schluessel,
            vorgabe,
            kodex: z.kodex.clone(),
            quelle: z.quelle.clone(),
            einheit: z.einheit,
            preis: z.preis,
            fremd: z.fremd.clone(),
        }
    }
}
/// Rechnet das Verzeichnis den Preis dieser Position erst über die Dicke um?
fn nach_dicke(k: Option<&Katalog>, kodex: &str, einheit: Einheit) -> bool {
    let mass = k.and_then(|k| k.position(kodex).map(|p| k.mass(p)));
    mass.is_some_and(|m| matches!(m.faktor(einheit, None), Err(KeinPreis::DickeFehlt)))
}

/// Leistungsverzeichnis zu schon gerechneten Baukosten.
pub(crate) fn lesen(doc: &Doc, book: &Book, g: &Gebaeudekosten, k: Option<&Katalog>) -> Verzeichnis {
    zusammenstellen(doc, book, g, k, true)
}
/// PLN-10 · Nur Positionen, Mengen und Beträge, ohne Umrisse und Abzüge. Für
/// den Vergleich mit einem Stand beim Zeichnen.
pub(crate) fn ueberblick(doc: &Doc, book: &Book, g: &Gebaeudekosten, k: Option<&Katalog>) -> Verzeichnis {
    zusammenstellen(doc, book, g, k, false)
}
fn zusammenstellen(doc: &Doc, book: &Book, g: &Gebaeudekosten, k: Option<&Katalog>, genau: bool) -> Verzeichnis {
    let umrisse = genau.then(|| Umrisse::lesen(doc, book));
    let mut je = BTreeMap::<String, Position>::new();
    let mut enthalten = BTreeMap::<(String, String), usize>::new();
    let mut gesehen = BTreeMap::<(&str, &str), usize>::new();
    for b in g.bauteile.iter().filter(|b| b.zaehlt()) {
        let p = &b.posten;
        // Gleiche Schichten eines Bauteils unterscheidet eine laufende Nummer.
        let nr = gesehen.entry((p.kennung.as_str(), p.art.as_str())).or_default();
        *nr += 1;
        let teil = if *nr == 1 { format!("{}|{}", p.kennung, p.art) } else { format!("{}|{}#{nr}", p.kennung, p.art) };
        if let Some(grund) = &b.ohne {
            *enthalten.entry((kosten::typtitel(&b.typ), grund.clone())).or_default() += 1;
            continue;
        }
        let ansatz = |menge: Menge, cent: Option<i64>, offen: Option<String>| Ansatz {
            teil: teil.clone(),
            bezeichnung: p.bezeichnung.clone(),
            geschoss: p.geschoss,
            objekt: p.objekt,
            bezug: umrisse.as_ref().map_or(Bezug::Keiner, |u| u.zu(doc, book, p)),
            menge,
            cent,
            offen,
            hinweis: None,
        };
        if b.zeilen.is_empty() {
            let grund = b.offen.clone().unwrap_or_else(|| "Der Preis fehlt.".into());
            let menge = match &p.offen {
                Some(m) => Menge::fehlt(p.einheit, m.clone()),
                None => Menge::neu(p.menge, p.einheit, p.herleitung.clone()),
            };
            einordnen(&mut je, Kopf::offen(b), p, ansatz(menge, None, Some(grund)));
        }
        for z in &b.zeilen {
            let mut a = ansatz(menge(doc, book, b, z, genau), z.cent, z.offen.clone());
            a.hinweis = z.hinweis.clone();
            einordnen(&mut je, Kopf::neu(b, z, k), p, a);
        }
    }
    let mut positionen: Vec<Position> = je.into_values().collect();
    for p in &mut positionen {
        abschliessen(p, &book.costs.leistungen, k);
    }
    positionen.sort_by_cached_key(|p| (p.gewerk, p.kodex.is_none(), p.kodex.clone(), p.schluessel.clone()));
    let mut letztes = None;
    let mut nr = 0;
    for p in &mut positionen {
        nr = if letztes == Some(p.gewerk) { nr + 1 } else { 1 };
        letztes = Some(p.gewerk);
        p.nummer = format!("{:02}.{nr:03}", p.gewerk.nummer());
    }
    Verzeichnis {
        positionen,
        enthalten: enthalten.into_iter().map(|((titel, grund), anzahl)| Enthalten { titel, grund, anzahl }).collect(),
        netto: g.netto,
        quelle: k.map(|k| k.kopf.quellenangabe()),
        haus: kosten::nur_dieses_haus(book),
        preisstand: k.map(Preisstand::aus),
    }
}

fn einordnen(je: &mut BTreeMap<String, Position>, kopf: Kopf, p: &Posten, mut a: Ansatz) {
    let Kopf { mut schluessel, vorgabe, kodex, quelle, einheit, preis, fremd } = kopf;
    // Eine Position hat genau einen Einheitspreis.
    while je.get(&schluessel).is_some_and(|q| q.preis.zip(preis).is_some_and(|(x, y)| x != y)) {
        schluessel.push('#');
    }
    let q = je.entry(schluessel.clone()).or_insert_with(|| Position {
        schluessel,
        nummer: String::new(),
        gewerk: gewerk::vorschlag(kodex.as_deref(), p),
        gewerk_eigen: false,
        kurztext: String::new(),
        vorgabe: vorgabe.clone(),
        langtext: String::new(),
        kodex,
        amtlich: None,
        quelle,
        einheit,
        menge: None,
        preis: None,
        fremd: None,
        cent: None,
        ansaetze: Vec::new(),
        offen: Vec::new(),
        hinweise: Vec::new(),
    });
    q.preis = q.preis.or(preis);
    q.fremd = q.fremd.take().or(fremd);
    // Bei verschiedenen Zusätzen gilt der kürzeste Text für alle.
    if (vorgabe.len(), &vorgabe) < (q.vorgabe.len(), &q.vorgabe) {
        q.vorgabe = vorgabe;
    }
    let schon = q.ansaetze.iter().filter(|x| x.teil.split('~').next() == Some(a.teil.as_str())).count();
    if schon > 0 {
        a.teil.push_str(&format!("~{}", schon + 1));
    }
    q.ansaetze.push(a);
}

fn abschliessen(p: &mut Position, angaben: &Angaben, k: Option<&Katalog>) {
    p.ansaetze.sort_by_key(|a| a.geschoss);
    let mengen: Vec<f64> = p.ansaetze.iter().filter_map(|a| a.menge.wert).collect();
    p.menge = (!mengen.is_empty()).then(|| mengen.iter().sum::<f64>());
    let cent: Vec<i64> = p.ansaetze.iter().filter_map(|a| a.cent).collect();
    p.cent = (!cent.is_empty()).then(|| cent.iter().sum::<i64>());
    let einmal = |t: BTreeSet<String>| t.into_iter().collect::<Vec<_>>();
    p.offen = einmal(p.ansaetze.iter().filter_map(|a| a.offen.clone()).collect());
    p.hinweise = einmal(p.ansaetze.iter().filter_map(|a| a.hinweis.clone()).collect());
    p.amtlich = k.zip(p.kodex.as_deref()).and_then(|(k, kodex)| {
        let q = k.position(kodex)?;
        Some(k.kurztext(q, Sprache::Deutsch))
    });
    p.kurztext = p.vorgabe.clone();
    if let Some(a) = angaben.zu(&p.schluessel) {
        if let Some(t) = &a.kurztext {
            p.kurztext = t.clone();
        }
        p.langtext = a.langtext.clone().unwrap_or_default();
        if let Some(g) = a.gewerk {
            (p.gewerk, p.gewerk_eigen) = (g, true);
        }
    }
}
