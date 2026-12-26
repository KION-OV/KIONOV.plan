//! Ableitung des Schemas aus dem Leitungsnetz.
//!
//! 1. Lotrechte Strecken, die sich in einem Punkt treffen, bilden ein Teil.
//! 2. Ein Teil gehört zu einem Strang, wenn es eine Geschossgrenze quert. Führt
//!    es ohne Abzweig über höchstens eine Grenze zu einer Entnahmestelle, ist
//!    es deren Anschlussleitung.
//! 3. Setzt sich ein Teil an seinem Ende über eine Leitung im Geschoss in genau
//!    einem weiteren Teil gleicher Richtung fort, ist das ein Verzug und beide
//!    bleiben ein Strang. Ein eigenes Kennzeichen am weiteren Teil trennt sie.
//! 4. Eine Entnahmestelle gehört zu dem Strang, auf den ihr Weg zur Übergabe
//!    zuerst trifft. Ihre Lage im Grundriss spielt keine Rolle. Ist der Weg
//!    nicht eindeutig, bleibt sie mit Grund offen.
use super::*;
use crate::abwasser::{kanaltext, LOTRECHT};
use crate::detail::Book;
use crate::gebaeude::elevation;
use crate::kern::Doc;
use crate::netze::trinkwasser::{abwasser, straenge};
use crate::trinkwasser::block::{ordne, Meldung, Stufe};
use crate::trinkwasser::{ruecklauf, zahl, Angabe, Befundart, Netz, Ordnung, Punktart, Quelle};

/// 1 mm, wie bei der kürzesten Leitung im Leitungsnetz.
const EPS: f64 = 0.001;

/// Fußboden eines Geschosses. Von `decke` bis `oben` reicht die Platte darunter.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ebene {
    pub name: String,
    pub oben: f64,
    pub decke: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Medium {
    Kalt,
    Warm,
    /// Trinkwasser, dessen Medium noch nicht gewählt ist.
    Offen,
    Schmutz,
}
impl Medium {
    pub fn name(self) -> &'static str {
        match self {
            Self::Kalt => "Trinkwasser kalt",
            Self::Warm => "Trinkwasser warm",
            Self::Offen => "Trinkwasser, Medium offen",
            Self::Schmutz => "Schmutzwasser",
        }
    }
    /// Kurzzeichen für vorläufige Kennzeichen.
    fn kurz(self) -> &'static str {
        match self {
            Self::Kalt => "PWC",
            Self::Warm => "PWH",
            Self::Offen => "PW",
            Self::Schmutz => "SW",
        }
    }
}

/// Lotrechtes Stück eines Strangs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Teil {
    pub strecken: BTreeSet<u32>,
    pub punkte: BTreeSet<u32>,
    /// Punkt, an dem das Teil von der Übergabe her beginnt.
    pub eintritt: u32,
    /// Anderes Ende, falls der Eintritt selbst ein Ende ist.
    pub ende: Option<u32>,
    pub unten: f64,
    pub oben: f64,
    /// Höhe des Eintritts.
    pub hoehe: f64,
    /// Von der Übergabe weg nach oben?
    pub aufwaerts: bool,
    /// Zahl der gequerten Geschossgrenzen.
    grenzen: usize,
    /// Führt ohne Abzweig zu einer einzigen Entnahmestelle.
    einzeln: bool,
}

/// Leitung im Geschoss zwischen zwei Teilen eines Strangs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Verzug {
    pub strecken: Vec<u32>,
    pub laenge: f64,
    pub hoehe: f64,
    pub ebene: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Strang {
    pub netz: usize,
    pub kennzeichen: String,
    /// Kennzeichen eingetragen? Sonst ist es vorläufig.
    pub fest: bool,
    /// Vom Eintritt aus geordnet. Zwischen zwei Teilen liegt ein Verzug.
    pub teile: Vec<Teil>,
    pub verzuege: Vec<Verzug>,
    /// Strang, über den dieser an der Übergabe hängt.
    pub ueber: Option<usize>,
    /// Leitung im Geschoss vom Eintritt zurück bis dorthin oder zur Übergabe.
    pub zuleitung: Vec<u32>,
    /// Falleitung mit offenem oberem Ende.
    pub lueftung: bool,
}
impl Strang {
    /// Kleinste Strecke des ersten Teils. Sie trägt das Kennzeichen.
    pub fn anker(&self) -> u32 {
        self.teile[0].strecken.first().copied().unwrap_or_default()
    }
    pub fn strecken(&self) -> Vec<u32> {
        let teile = self.teile.iter().flat_map(|t| t.strecken.iter().copied());
        let verzug = self
            .verzuege
            .iter()
            .flat_map(|v| v.strecken.iter().copied());
        let mut out: Vec<u32> = teile.chain(verzug).collect();
        out.sort_unstable();
        out
    }
    pub fn unten(&self) -> f64 {
        self.teile
            .iter()
            .map(|t| t.unten)
            .fold(f64::INFINITY, f64::min)
    }
    pub fn oben(&self) -> f64 {
        self.teile
            .iter()
            .map(|t| t.oben)
            .fold(f64::NEG_INFINITY, f64::max)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Zuordnung {
    /// Nummer in [`Schema::straenge`] und des Teils darin.
    Strang(usize, usize),
    /// Hängt vor jedem Strang an der Leitung zur Übergabe.
    Direkt,
    Offen(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stelle {
    pub id: u32,
    pub netz: usize,
    pub name: String,
    pub geschoss: usize,
    pub ebene: String,
    pub raum: Option<String>,
    pub hoehe: f64,
    pub zuordnung: Zuordnung,
    /// Letzte Strecke vor der Entnahmestelle.
    pub anschluss: Option<u32>,
    /// Durchfluss oder Anschlusswert mit Einheit und Quelle, sonst offen.
    pub wert: Option<String>,
}

/// Was über die Abmessung einer Leitung bekannt ist.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Mass {
    pub dn: Option<Angabe>,
    /// Bezeichnung des Rohrs, falls gewählt.
    pub rohr: Option<String>,
    pub innen: Option<(f64, Quelle)>,
}
impl Mass {
    pub fn kurz(&self) -> String {
        match &self.dn {
            Some(a) => format!("DN {}", stellen(a.wert)),
            None => "DN offen".into(),
        }
    }
    pub fn text(&self) -> String {
        let mut t = match &self.dn {
            Some(a) => format!("DN {} · {}", stellen(a.wert), a.quelle.kurz()),
            None => "Nennweite offen".into(),
        };
        if let Some(r) = &self.rohr {
            t.push_str(&format!(" · Rohr {r}"));
        }
        if let Some((v, q)) = &self.innen {
            t.push_str(&format!(" · innen {} mm · {}", stellen(*v), q.kurz()));
        }
        t
    }
}
fn stellen(v: f64) -> String {
    v.to_string().replace('.', ",")
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Leitung {
    pub netz: usize,
    pub von: u32,
    pub nach: u32,
    /// Achshöhen an `von` und `nach`.
    pub hoehen: [f64; 2],
    pub laenge: f64,
    /// Im Leitungsnetz gezeichnet, ohne Beleg.
    pub gezeichnet: f64,
    pub mass: Mass,
    /// Nur wo die Zirkulation umläuft.
    pub ruecklauf: Option<Mass>,
    pub strang: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Teilnetz {
    pub nr: u16,
    pub name: String,
    pub medium: Medium,
    pub uebergabe: Option<(u32, String, f64)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Schema {
    pub ebenen: Vec<Ebene>,
    pub netze: Vec<Teilnetz>,
    pub straenge: Vec<Strang>,
    pub stellen: Vec<Stelle>,
    pub leitungen: BTreeMap<u32, Leitung>,
    pub meldungen: Vec<Meldung>,
}

/// Ein Netz während der Ableitung.
struct Gang<'a> {
    n: &'a Netz,
    o: Ordnung,
    /// Strecken in einem Ring.
    ring: BTreeSet<u32>,
    /// Geschosswechsel, der weder lotrecht noch liegend ist.
    schraeg: BTreeSet<u32>,
    /// Punkte mit Verbindung zur einzigen Übergabe.
    verbunden: BTreeSet<u32>,
    teile: Vec<Teil>,
}
impl<'a> Gang<'a> {
    fn neu(n: &'a Netz, ebenen: &[Ebene]) -> Self {
        let o = n.ordne();
        let ringe = o.befunde.iter().filter(|b| b.art == Befundart::Ring);
        let ring = ringe.flat_map(|b| b.strecken.iter().copied()).collect();
        let mut g = Self {
            n,
            ring,
            schraeg: BTreeSet::new(),
            verbunden: BTreeSet::new(),
            teile: vec![],
            o,
        };
        if let Some(q) = g.o.uebergabe {
            let da = |p: &u32| g.o.wegpunkte(n, *p).first() == Some(&q);
            g.verbunden = n.punkte.keys().copied().filter(da).collect();
        }
        let mut lotrecht = BTreeSet::new();
        for (&id, s) in &n.strecken {
            if !g.verbunden.contains(&s.von) || !g.verbunden.contains(&s.nach) {
                continue;
            }
            let (a, b) = (&n.punkte[&s.von], &n.punkte[&s.nach]);
            if a.bezug.is_some() || b.bezug.is_some() {
                continue;
            }
            let hoch = (a.hoehe - b.hoehe).abs();
            let seitlich = a.ort.dist(b.ort);
            if hoch > EPS && seitlich <= LOTRECHT * hoch {
                lotrecht.insert(id);
            } else if a.geschoss != b.geschoss && hoch > LOTRECHT * seitlich {
                g.schraeg.insert(id);
            }
        }
        g.teile = g.gruppen(lotrecht, ebenen);
        g
    }

    /// Zusammenhängende lotrechte Strecken, die eine Geschossgrenze queren.
    fn gruppen(&self, mut frei: BTreeSet<u32>, ebenen: &[Ebene]) -> Vec<Teil> {
        let n = self.n;
        let mut out = Vec::new();
        while let Some(erste) = frei.pop_first() {
            let mut strecken = BTreeSet::from([erste]);
            let s = &n.strecken[&erste];
            let mut punkte = BTreeSet::from([s.von, s.nach]);
            loop {
                let passt = |id: &&u32| {
                    let s = &n.strecken[*id];
                    punkte.contains(&s.von) || punkte.contains(&s.nach)
                };
                let Some(id) = frei.iter().find(passt).copied() else {
                    break;
                };
                frei.remove(&id);
                strecken.insert(id);
                punkte.extend([n.strecken[&id].von, n.strecken[&id].nach]);
            }
            let t = self.teil(strecken, punkte, ebenen);
            if t.grenzen > 1 || (t.grenzen == 1 && !t.einzeln) {
                out.push(t);
            }
        }
        out
    }

    fn teil(&self, strecken: BTreeSet<u32>, punkte: BTreeSet<u32>, ebenen: &[Ebene]) -> Teil {
        let (n, o) = (self.n, &self.o);
        let hoehe = |p: u32| n.punkte[&p].hoehe;
        let nach_hoehe = |a: &&u32, b: &&u32| hoehe(**a).total_cmp(&hoehe(**b));
        let tief = punkte
            .iter()
            .min_by(nach_hoehe)
            .copied()
            .unwrap_or_default();
        let hoch = punkte
            .iter()
            .max_by(nach_hoehe)
            .copied()
            .unwrap_or_default();
        // Der Punkt, der von außerhalb des Teils versorgt wird. In einem Ring
        // kann es mehrere geben, dann zählt der mit dem kürzesten Weg.
        let eintritt = punkte
            .iter()
            .copied()
            .filter(|p| o.zulauf.get(p).is_none_or(|s| !strecken.contains(s)))
            .min_by_key(|p| (o.weg(n, *p).len(), *p))
            .unwrap_or(tief);
        let ende = if eintritt == tief {
            Some(hoch)
        } else if eintritt == hoch {
            Some(tief)
        } else {
            None
        };
        let (unten, oben) = (hoehe(tief), hoehe(hoch));
        let geschosse = punkte.iter().map(|p| n.punkte[p].geschoss);
        let (min, max) = geschosse.fold((usize::MAX, 0), |(a, b), g| (a.min(g), b.max(g)));
        let quert = |e: &&Ebene| unten < e.decke - EPS && oben > e.oben + EPS;
        let einzeln = ende.is_some_and(|z| {
            let abzweige = punkte.iter().filter(|p| **p != eintritt);
            let ohne = abzweige.clone().all(|p| {
                let ab = o.abgang.get(p).into_iter().flatten();
                ab.into_iter().all(|s| strecken.contains(s))
            });
            let entnahmen = abzweige.filter(|p| n.punkte[p].art == Punktart::Entnahme);
            ohne && entnahmen.count() == 1 && n.punkte[&z].art == Punktart::Entnahme
        });
        Teil {
            eintritt,
            ende,
            unten,
            oben,
            hoehe: hoehe(eintritt),
            aufwaerts: ende == Some(hoch),
            grenzen: (max - min).max(ebenen.iter().filter(quert).count()),
            einzeln,
            strecken,
            punkte,
        }
    }

    fn teil_von(&self, strecke: u32) -> Option<usize> {
        self.teile
            .iter()
            .position(|t| t.strecken.contains(&strecke))
    }

    /// Vom Punkt zur Übergabe bis zum ersten Teil: dessen Nummer, der Punkt
    /// darauf und die Strecken bis dorthin.
    fn hinauf(&self, punkt: u32) -> (Option<(usize, u32)>, Vec<u32>) {
        let mut p = punkt;
        let mut weg = Vec::new();
        while let Some(&s) = self.o.zulauf.get(&p) {
            if let Some(t) = self.teil_von(s) {
                return (Some((t, p)), weg);
            }
            weg.push(s);
            p = self.n.strecken[&s].anderes_ende(p);
        }
        (None, weg)
    }

    /// Welche Teile hängen woran? Nummer des vorgelagerten Teils und Verzug.
    fn verbindungen(&self, eigen: &BTreeSet<usize>) -> Vec<(Option<usize>, Option<Vec<u32>>)> {
        let wege: Vec<_> = self.teile.iter().map(|t| self.hinauf(t.eintritt)).collect();
        wege.iter()
            .enumerate()
            .map(|(i, (vor, weg))| {
                let Some((v, punkt)) = *vor else {
                    return (None, None);
                };
                let (t, davor) = (&self.teile[i], &self.teile[v]);
                let am_ende = davor.ende == Some(punkt);
                let allein = wege.iter().filter(|w| w.0 == Some((v, punkt))).count() == 1;
                let gleich = t.ende.is_some() && t.aufwaerts == davor.aufwaerts;
                let klar = !weg
                    .iter()
                    .any(|s| self.ring.contains(s) || self.schraeg.contains(s));
                let verzug = am_ende && allein && gleich && klar && !eigen.contains(&i);
                let mut weg = weg.clone();
                weg.reverse();
                (Some(v), verzug.then_some(weg))
            })
            .collect()
    }

    /// Teil des Strangs, der die Entnahmestelle versorgt oder entwässert.
    fn zuordnen(&self, id: u32, kanal: bool) -> Result<Option<usize>, String> {
        let ziel = if kanal { "Kanalanschluss" } else { "Übergabe" };
        if self.o.uebergabe.is_none() {
            let mehrere = self.n.punkte.values().any(|p| p.art == Punktart::Uebergabe);
            let was = if mehrere {
                "mehrfach vorhanden"
            } else {
                "fehlt"
            };
            return Err(format!("{ziel} {was}"));
        }
        if !self.verbunden.contains(&id) {
            return Err(format!("nicht mit {ziel} verbunden"));
        }
        let mut p = id;
        loop {
            if self.n.punkte[&p].bezug.is_some() {
                return Err(format!("Geschoss oder Wandbezug an Punkt {p} ungültig"));
            }
            let Some(&s) = self.o.zulauf.get(&p) else {
                return Ok(None);
            };
            if let Some(t) = self.teil_von(s) {
                return Ok(Some(t));
            }
            if self.ring.contains(&s) {
                return Err(format!("Weg über den Ring an Strecke {s} nicht eindeutig"));
            }
            if self.schraeg.contains(&s) {
                return Err(format!("Strecke {s} wechselt das Geschoss schräg"));
            }
            p = self.n.strecken[&s].anderes_ende(p);
        }
    }
}

fn ebenen(b: &Book) -> Vec<Ebene> {
    match &b.house {
        None => vec![Ebene {
            name: b.level_name(0),
            oben: 0.,
            decke: 0.,
        }],
        Some(h) => (0..h.levels.len())
            .map(|i| Ebene {
                name: b.level_name(i),
                oben: h.z(i),
                decke: h.z(i) - h.levels[i].plate.depth(),
            })
            .collect(),
    }
}

fn alle(v: &[u32]) -> String {
    let texte: Vec<String> = v.iter().map(|n| n.to_string()).collect();
    texte.join(", ")
}
/// „Strecke 7“ oder „Strecken 7, 8“, in lesbarer Länge.
fn strecken(v: &[u32]) -> String {
    let was = if v.len() == 1 { "Strecke" } else { "Strecken" };
    let kurz = alle(&v[..v.len().min(12)]);
    let mehr = match v.len().saturating_sub(12) {
        0 => String::new(),
        n => format!(" und {n} weiteren"),
    };
    format!("{was} {kurz}{mehr}")
}

impl Schema {
    pub fn neu(d: &Doc, b: &Book) -> Self {
        let mut out = Self {
            ebenen: ebenen(b),
            ..Default::default()
        };
        // Vorläufige Kennzeichen weichen den eingetragenen aus.
        let vergeben: BTreeSet<String> = b
            .strangschema
            .straenge
            .values()
            .filter_map(|s| Some(s.text("kennzeichen")?.to_lowercase()))
            .collect();
        for n in straenge(d, b).values() {
            out.netz(b, n, false, &vergeben);
        }
        for n in abwasser(d, b).values() {
            out.netz(b, n, true, &vergeben);
        }
        out.verwaist(b);
        ordne(&mut out.meldungen);
        out
    }
    pub fn anzahl(&self, stufe: Stufe) -> usize {
        self.meldungen.iter().filter(|m| m.stufe == stufe).count()
    }
    fn melde(&mut self, stufe: Stufe, ort: Option<u32>, text: String) {
        self.meldungen.push(Meldung::neu(stufe, ort, text));
    }

    fn medium(&mut self, b: &Book, n: &Netz, kanal: bool) -> Medium {
        if kanal {
            return Medium::Schmutz;
        }
        let warm = b
            .trinkwasser
            .warm
            .get(&n.strang)
            .is_some_and(|w| !w.is_empty());
        let wahl = b
            .strangschema
            .netze
            .get(&n.strang)
            .and_then(|x| x.text("medium"));
        match (wahl, warm) {
            (Some("kalt"), true) => {
                let text = format!(
                    "{} · Als kalt gewählt, im Fenster Trinkwassernetz stehen aber Angaben zum Warmwasser.",
                    n.name
                );
                self.melde(Stufe::Offen, None, text);
                Medium::Offen
            }
            (Some("kalt"), false) => Medium::Kalt,
            (Some("warm"), _) | (None, true) => Medium::Warm,
            _ => {
                let text = format!("{} · Medium offen. Kalt oder warm wählen.", n.name);
                self.melde(Stufe::Offen, None, text);
                Medium::Offen
            }
        }
    }

    fn netz(&mut self, b: &Book, n: &Netz, kanal: bool, vergeben: &BTreeSet<String>) {
        let g = Gang::neu(n, &self.ebenen);
        let ix = self.netze.len();
        let medium = self.medium(b, n, kanal);
        self.netze.push(Teilnetz {
            nr: n.strang,
            name: n.name.clone(),
            medium,
            uebergabe: g.o.uebergabe.map(|id| {
                let p = &n.punkte[&id];
                (id, p.name.clone(), p.hoehe)
            }),
        });
        let platz = self.straenge_bilden(b, &g, ix, vergeben);
        self.leitungen_lesen(b, &g, ix, kanal);
        self.netzbefunde(&g, kanal);
        for (id, p) in n.entnahmen() {
            let zuordnung = match g.zuordnen(id, kanal) {
                Ok(Some(t)) => Zuordnung::Strang(platz[t].0, platz[t].1),
                Ok(None) => Zuordnung::Direkt,
                Err(grund) => {
                    let text = format!(
                        "Entnahmestelle {id} {} · Keinem Strang zugeordnet, {grund}.",
                        p.name
                    );
                    self.melde(Stufe::Offen, Some(id), text);
                    Zuordnung::Offen(grund)
                }
            };
            if p.bezug.is_none() {
                self.hoehe_pruefen(id, &p.name, p.geschoss, p.hoehe);
            }
            self.stellen.push(Stelle {
                id,
                netz: ix,
                name: p.name.clone(),
                geschoss: p.geschoss.min(self.ebenen.len() - 1),
                ebene: p.ebene.clone(),
                raum: p.raum.clone(),
                hoehe: p.hoehe,
                zuordnung,
                anschluss: g.o.zulauf.get(&id).copied(),
                wert: wert(b, n, id, kanal),
            });
        }
        if n.entnahmen().next().is_none() {
            let text = format!("{} · Noch keine Entnahmestelle im Leitungsnetz.", n.name);
            self.melde(Stufe::Offen, None, text);
        }
    }

    /// Teile zu Strängen verbinden. Liefert je Teil Strang und Stelle darin.
    fn straenge_bilden(
        &mut self,
        b: &Book,
        g: &Gang<'_>,
        netz: usize,
        vergeben: &BTreeSet<String>,
    ) -> Vec<(usize, usize)> {
        let angaben = &b.strangschema.straenge;
        let kennung = |t: &Teil| -> Vec<(u32, String)> {
            let ids = t.strecken.iter();
            ids.filter_map(|s| Some((*s, angaben.get(s)?.text("kennzeichen")?.to_string())))
                .collect()
        };
        let eigen: BTreeSet<usize> = (0..g.teile.len())
            .filter(|i| !kennung(&g.teile[*i]).is_empty())
            .collect();
        let vor = g.verbindungen(&eigen);
        // Von der Übergabe aus, damit der vorige Teil schon seinen Platz hat.
        let mut folge: Vec<usize> = (0..g.teile.len()).collect();
        folge.sort_by_key(|i| {
            let mut tiefe = 0;
            let mut t = *i;
            while let Some(v) = vor[t].0.filter(|_| tiefe <= g.teile.len()) {
                tiefe += 1;
                t = v;
            }
            (tiefe, *i)
        });
        let start = self.straenge.len();
        let mut platz = vec![(usize::MAX, 0); g.teile.len()];
        for i in folge {
            let teil = g.teile[i].clone();
            if let (Some(v), Some(weg)) = &vor[i] {
                let s = platz[*v].0;
                let ende = &g.n.punkte[&teil.eintritt];
                let verzug = Verzug {
                    laenge: weg.iter().map(|id| g.n.strecken[id].laenge).sum(),
                    strecken: weg.clone(),
                    hoehe: ende.hoehe,
                    ebene: ende.ebene.clone(),
                };
                let strang = &mut self.straenge[s];
                strang.verzuege.push(verzug);
                strang.teile.push(teil);
                platz[i] = (s, strang.teile.len() - 1);
                continue;
            }
            platz[i] = (self.straenge.len(), 0);
            self.straenge.push(Strang {
                netz,
                kennzeichen: String::new(),
                fest: false,
                ueber: vor[i].0.map(|v| platz[v].0),
                zuleitung: g.hinauf(g.teile[i].eintritt).1,
                teile: vec![teil],
                verzuege: vec![],
                lueftung: false,
            });
        }
        // Vorläufige Nummern folgen der kleinsten Strecke. Ein später
        // gezeichneter Strang ändert die übrigen nicht.
        let mut nach_anker: Vec<usize> = (start..self.straenge.len()).collect();
        nach_anker.sort_by_key(|i| self.straenge[*i].anker());
        let (kurz, nr) = (self.netze[netz].medium.kurz(), self.netze[netz].nr);
        let mut laufend = 0;
        for i in nach_anker {
            let gefunden = kennung(&self.straenge[i].teile[0]);
            if let Some((_, k)) = gefunden.first() {
                self.straenge[i].kennzeichen = k.clone();
                self.straenge[i].fest = true;
                if gefunden.len() > 1 {
                    let (orte, namen): (Vec<u32>, Vec<String>) = gefunden.into_iter().unzip();
                    let text = format!(
                        "Mehrere Kennzeichen an einem Strang: {} an {}.",
                        namen.join(", "),
                        strecken(&orte)
                    );
                    self.melde(Stufe::Warnung, orte.first().copied(), text);
                }
                continue;
            }
            self.straenge[i].kennzeichen = loop {
                laufend += 1;
                let k = format!("{kurz} {nr:02}.{laufend}");
                if !vergeben.contains(&k.to_lowercase()) {
                    break k;
                }
            };
        }
        for i in start..self.straenge.len() {
            let s = &mut self.straenge[i];
            s.lueftung = self.netze[netz].medium == Medium::Schmutz
                && s.teile.last().is_some_and(|t| {
                    let oben = t.ende.filter(|_| t.aufwaerts);
                    oben.is_some_and(|p| g.n.punkte[&p].art == Punktart::Offen)
                });
            let texte: Vec<(Option<u32>, String)> = s
                .verzuege
                .iter()
                .map(|v| {
                    let text = format!(
                        "{} · Verzug {} m im Geschoss {} über {}.",
                        s.kennzeichen,
                        zahl(v.laenge, 2),
                        v.ebene,
                        strecken(&v.strecken)
                    );
                    (v.strecken.first().copied(), text)
                })
                .collect();
            for (ort, text) in texte {
                self.melde(Stufe::Hinweis, ort, text);
            }
        }
        platz
    }

    fn leitungen_lesen(&mut self, b: &Book, g: &Gang<'_>, netz: usize, kanal: bool) {
        let n = g.n;
        let leer = Default::default();
        let warm = b.trinkwasser.warm.get(&n.strang).filter(|_| !kanal);
        let rueck = warm.map(|w| ruecklauf(n, &g.o, w)).unwrap_or_default();
        if rueck.luecke {
            let text = format!(
                "{} · Zirkulation hat eine Lücke und fehlt deshalb im Schema. Strecken im Fenster Trinkwassernetz prüfen.",
                n.name
            );
            self.melde(Stufe::Offen, None, text);
        } else if self.netze[netz].medium == Medium::Warm && rueck.strecken.is_empty() {
            let text = format!("{} · Keine Zirkulation eingetragen.", n.name);
            self.melde(Stufe::Hinweis, None, text);
        }
        let rohr = |k: Option<&String>| {
            let r = k.and_then(|k| b.trinkwasser.rohre.get(k));
            let name = r.map(|r| r.bezeichnung.clone());
            (name, r.map(|r| (r.innen, r.quelle.clone())))
        };
        let mut im_strang = BTreeMap::new();
        for (i, s) in self
            .straenge
            .iter()
            .enumerate()
            .filter(|s| s.1.netz == netz)
        {
            im_strang.extend(s.strecken().into_iter().map(|id| (id, i)));
        }
        let (mut offen, mut offen_rueck) = (Vec::new(), Vec::new());
        for (&id, s) in &n.strecken {
            let block = b.strangschema.strecken.get(&id).unwrap_or(&leer);
            let dn = |key: &str| block.angaben.get(key).cloned();
            let (name, innen) = if kanal {
                let a = b.abwasser.straenge.get(&n.strang);
                let innen = a.and_then(|a| a.innen(id));
                (None, innen.map(|a| (a.wert, a.quelle.clone())))
            } else {
                let a = b.trinkwasser.straenge.get(&n.strang);
                rohr(a.and_then(|a| a.strecken.get(&id)?.rohr.as_ref()))
            };
            let mass = Mass {
                dn: dn("dn"),
                rohr: name,
                innen,
            };
            let zurueck = rueck.strecken.get(&id).map(|k| {
                let (name, innen) = rohr(k.as_ref());
                Mass {
                    dn: dn("dn_rueck"),
                    rohr: name,
                    innen,
                }
            });
            if mass.dn.is_none() {
                offen.push(id);
            }
            if zurueck.as_ref().is_some_and(|m| m.dn.is_none()) {
                offen_rueck.push(id);
            }
            if zurueck.is_none() && dn("dn_rueck").is_some() {
                let text = format!("Strecke {id} · Nennweite der Zirkulation ohne Zirkulation.");
                self.melde(Stufe::Warnung, Some(id), text);
            }
            // Vom Eintritt weg gelesen, Abwasser in Fließrichtung.
            let hin = g.o.zulauf.get(&s.nach) == Some(&id);
            let (von, nach) = if hin == kanal {
                (s.nach, s.von)
            } else {
                (s.von, s.nach)
            };
            self.leitungen.insert(
                id,
                Leitung {
                    netz,
                    von,
                    nach,
                    hoehen: [von, nach].map(|p| n.punkte.get(&p).map_or(0., |p| p.hoehe)),
                    laenge: s.laenge,
                    gezeichnet: s.nennmass,
                    mass,
                    ruecklauf: zurueck,
                    strang: im_strang.get(&id).copied(),
                },
            );
        }
        for (liste, was) in [
            (offen, "Nennweite"),
            (offen_rueck, "Nennweite der Zirkulation"),
        ] {
            if let Some(&erste) = liste.first() {
                let text = format!("{} · {was} offen an {}.", n.name, strecken(&liste));
                self.melde(Stufe::Offen, Some(erste), text);
            }
        }
        for id in &g.schraeg {
            let text = format!(
                "Strecke {id} wechselt das Geschoss schräg und gilt nicht als Strang. Lotrechten Verlauf im Leitungsnetz klären."
            );
            self.melde(Stufe::Warnung, Some(*id), text);
        }
    }

    fn netzbefunde(&mut self, g: &Gang<'_>, kanal: bool) {
        for b in &g.o.befunde {
            if b.art == Befundart::Richtung {
                continue;
            }
            // Ein offenes Ende über seinem Anschluss ist die Lüftung, wie in SAN-04.
            let lueftung = kanal
                && b.art == Befundart::OffenesEnde
                && b.punkte.iter().all(|p| {
                    let davor = g.o.zulauf.get(p).map(|s| g.n.strecken[s].anderes_ende(*p));
                    davor.is_some_and(|q| g.n.punkte[p].hoehe > g.n.punkte[&q].hoehe)
                });
            if lueftung {
                continue;
            }
            let text = if kanal {
                kanaltext(&b.text)
            } else {
                b.text.clone()
            };
            let ort = b.strecken.first().or(b.punkte.first()).copied();
            self.melde(Stufe::Offen, ort, format!("{} · {text}", g.n.name));
        }
    }

    /// Die Höhe muss zum eingetragenen Geschoss passen.
    fn hoehe_pruefen(&mut self, id: u32, name: &str, geschoss: usize, hoehe: f64) {
        let Some(e) = self.ebenen.get(geschoss) else {
            return;
        };
        let darueber = self.ebenen.get(geschoss + 1);
        if hoehe < e.decke - EPS || darueber.is_some_and(|o| hoehe > o.oben + EPS) {
            let text = format!(
                "Entnahmestelle {id} {name} · Höhe {} liegt nicht im Geschoss {}.",
                elevation(hoehe),
                e.name
            );
            self.melde(Stufe::Warnung, Some(id), text);
        }
    }

    /// Eingetragene Angaben, deren Netzteil es nicht mehr gibt.
    fn verwaist(&mut self, b: &Book) {
        for text in ueberzaehlig(self, &b.strangschema) {
            self.melde(
                Stufe::Warnung,
                None,
                format!("{text} „Aufräumen“ entfernt die Angabe."),
            );
        }
    }

    /// Strang, zu dem eine Strecke gehört, und das Teil darin.
    pub fn teil(&self, strecke: u32) -> Option<(usize, usize)> {
        self.straenge.iter().enumerate().find_map(|(i, s)| {
            let t = s.teile.iter().position(|t| t.strecken.contains(&strecke))?;
            Some((i, t))
        })
    }

    /// Inhalt des Schemas als Zeilen. Daran erkennt [`Vergleich`] Änderungen.
    pub fn zeilen(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for (i, e) in self.ebenen.iter().enumerate() {
            let text = format!("{} · Fußboden {}", e.name, elevation(e.oben));
            out.insert(format!("Geschoss {i}"), text);
        }
        for n in &self.netze {
            let u = match &n.uebergabe {
                Some((id, name, z)) => format!("{id} {name} · {}", elevation(*z)),
                None => "offen".into(),
            };
            out.insert(
                n.name.clone(),
                format!("{} · Übergabe {u}", n.medium.name()),
            );
        }
        for s in &self.straenge {
            let mut t = format!(
                "{} · {} bis {} · Strecken {}",
                s.kennzeichen,
                elevation(s.unten()),
                elevation(s.oben()),
                alle(&s.strecken())
            );
            if let Some(u) = s.ueber {
                t.push_str(&format!(" · über {}", self.straenge[u].kennzeichen));
            }
            for v in &s.verzuege {
                t.push_str(&format!(" · Verzug {} m in {}", zahl(v.laenge, 3), v.ebene));
            }
            out.insert(format!("Strang ab Strecke {}", s.anker()), t);
        }
        for s in &self.stellen {
            let raum = s.raum.as_deref().unwrap_or("Raum offen");
            let wert = s.wert.as_deref().unwrap_or("Anschlusswert offen");
            let text = format!(
                "{} · {} · {raum} · {} · {} · {wert}",
                s.name,
                s.ebene,
                elevation(s.hoehe),
                self.ziel(&s.zuordnung)
            );
            out.insert(format!("Entnahmestelle {}", s.id), text);
        }
        for (id, l) in &self.leitungen {
            let mut t = format!(
                "{} > {} · {} bis {} · {} m · {}",
                l.von,
                l.nach,
                elevation(l.hoehen[0]),
                elevation(l.hoehen[1]),
                zahl(l.laenge, 3),
                l.mass.text()
            );
            if let Some(r) = &l.ruecklauf {
                t.push_str(&format!(" · Zirkulation {}", r.text()));
            }
            t.push_str(&format!(" · gezeichnet {} mm", stellen(l.gezeichnet)));
            out.insert(format!("Strecke {id}"), t);
        }
        out
    }
    /// Strang oder Grund, in Worten.
    pub fn ziel(&self, z: &Zuordnung) -> String {
        match z {
            Zuordnung::Strang(i, _) => format!("Strang {}", self.straenge[*i].kennzeichen),
            Zuordnung::Direkt => "ohne Strang, direkt an der Leitung zur Übergabe".into(),
            Zuordnung::Offen(grund) => format!("nicht zugeordnet, {grund}"),
        }
    }
}

/// Durchfluss aus dem Leitungsnetz oder Anschlusswert aus SAN-04, mit Quelle.
fn wert(b: &Book, n: &Netz, id: u32, kanal: bool) -> Option<String> {
    if kanal {
        let s = b.abwasser.straenge.get(&n.strang)?;
        let a = s.gegenstaende.get(&id)?.angaben.get("du")?;
        return Some(format!("DU {} l/s · {}", stellen(a.wert), a.quelle.kurz()));
    }
    let p = &n.punkte[&id];
    let menge = p.menge?;
    let e = b.trinkwasser.straenge.get(&n.strang);
    let beleg = e.and_then(|s| s.entnahmen.get(&id)?.durchfluss.as_ref());
    let quelle = beleg
        .filter(|b| b.passt(p))
        .map_or("Quelle offen".to_string(), |b| b.quelle.kurz());
    Some(format!("{} l/h · {quelle}", stellen(menge)))
}

/// Angaben ohne zugehörigen Netzteil, je Angabe ein Satz.
pub(super) fn ueberzaehlig(s: &Schema, k: &Strangschema) -> Vec<String> {
    let mut out = Vec::new();
    for nr in k.netze.keys().filter(|nr| !netz_da(s, **nr)) {
        out.push(format!("Trinkwasser {nr:02} fehlt im Leitungsnetz."));
    }
    for (id, b) in k.straenge.iter().filter(|(id, _)| s.teil(**id).is_none()) {
        let name = b.text("kennzeichen").unwrap_or_default();
        out.push(format!(
            "Kennzeichen {name} · Strecke {id} ist kein Strang mehr."
        ));
    }
    for id in k.strecken.keys().filter(|id| !s.leitungen.contains_key(id)) {
        out.push(format!(
            "Nennweite an Strecke {id} · Die Strecke fehlt im Leitungsnetz."
        ));
    }
    out
}
pub(super) fn netz_da(s: &Schema, nr: u16) -> bool {
    s.netze
        .iter()
        .any(|n| n.nr == nr && n.medium != Medium::Schmutz)
}
