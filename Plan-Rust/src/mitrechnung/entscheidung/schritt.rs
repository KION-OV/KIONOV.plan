//! Satz zur Wirkung eines Schritts, etwa „Fenster 0,50 m breiter: +640 €,
//! +45 W Heizlast“. Verglichen werden zwei vollständig gerechnete Stände.
use super::{
    vergleich::{fachname, Gesamtstand, Grund, Vergleich, FAECHER},
    zahl,
};
use crate::{
    detail::{Book, Spec},
    kern::{Doc, Item, Kind},
    mitrechnung::{
        dienst::{Dienst, Lage},
        Modellstand,
    },
};
use std::{collections::BTreeMap, sync::Arc};

/// Kleinere Unterschiede entstehen beim Nachführen der Anschlüsse.
const KLEIN: f64 = 0.005;
/// So viele verschiedene Änderungen nennt der Satz einzeln.
const GRUPPEN: usize = 2;

/// Modell und alle Ergebnisse zu demselben Stand.
#[derive(Clone)]
pub(crate) struct Lauf {
    pub modell: Arc<Modellstand>,
    pub ergebnis: Gesamtstand,
}

/// Ergebnisse des Rechendienstes, die genau zu diesem Stand gehören. Ein Fach
/// mit älterem Ergebnis gilt als ausstehend, denn es rechnet gerade neu.
pub(crate) fn gesamt(d: &Dienst, revision: [u64; 2]) -> Gesamtstand {
    let mut g = Gesamtstand::neu(revision);
    for f in FAECHER {
        match d.lage(f, revision) {
            Lage::Aktuell => {
                if let Some(e) = d.ergebnis(f) {
                    g.eintragen(f, revision, Ok(e.stand.clone()));
                }
            }
            Lage::Fehler => {
                let grund = d.fehler(f).unwrap_or("Die Rechnung ist gescheitert.");
                g.eintragen(f, revision, Err(grund.to_owned()));
            }
            Lage::Wartet | Lage::Veraltet => {}
        }
    }
    g
}

type Teile<'a> = BTreeMap<(usize, u32), &'a Item>;
fn geschosse(m: &Modellstand) -> usize {
    m.book.house.as_ref().map_or(1, |h| h.levels.len())
}
/// Zeichnung eines Geschosses, auch wenn es nicht geöffnet ist.
pub(crate) fn zeichnung<'a>(doc: &'a Doc, book: &'a Book, ix: usize) -> Option<&'a Doc> {
    match &book.house {
        Some(h) => (ix < h.levels.len()).then(|| h.doc(doc, ix)),
        None => (ix == 0).then_some(doc),
    }
}
fn teile(m: &Modellstand) -> Teile<'_> {
    (0..geschosse(m))
        .filter_map(|ix| Some((ix, zeichnung(&m.doc, &m.book, ix)?)))
        .flat_map(|(ix, d)| d.items.iter().map(move |i| ((ix, i.id), i)))
        .collect()
}
fn laenge(i: &Item) -> f64 {
    i.a.dist(i.b)
}
fn wort(d: f64, mehr: &'static str, weniger: &'static str) -> &'static str {
    if d > 0. {
        mehr
    } else {
        weniger
    }
}
fn aufbau(b: &Book, wand: &Item) -> Spec {
    b.walls.get(&wand.id).cloned().unwrap_or_else(|| Spec::for_wall((wand.thick * 1000.) as f32))
}
fn wandaufbau((a, x): (&Book, &Item), (b, y): (&Book, &Item), out: &mut Vec<String>) {
    let mut dicke = (y.thick - x.thick) * 1000.;
    // Ohne eigenen Aufbau folgt die Dämmung nur rechnerisch der Wanddicke.
    if a.walls.contains_key(&x.id) || b.walls.contains_key(&y.id) {
        let (s, t) = (aufbau(a, x), aufbau(b, y));
        let d = (t.insulation - s.insulation) as f64;
        if d.abs() >= 0.5 {
            out.push(format!("mit {} {} Dämmung", zahl::mm(d), wort(d, "mehr", "weniger")));
            dicke -= d;
        }
        if s.wood != t.wood {
            out.push(format!("mit anderem Dämmstoff ({})", t.insulation_name()));
        }
        let rest = |s: &Spec| (s.concrete, s.system.clone(), s.core, s.inside, s.outside);
        if rest(&s) != rest(&t) {
            out.push("mit geändertem Aufbau".into());
            dicke = 0.;
        }
    }
    if dicke.abs() >= 0.5 {
        out.push(format!("{} {}", zahl::mm(dicke), wort(dicke, "dicker", "dünner")));
    }
}
/// Was sich an einem Bauteil geändert hat. `versetzt` heißt: Die Wand der
/// Öffnung hat sich bewegt, die Öffnung ist nur mitgegangen.
fn aenderung(a: (&Book, &Item), b: (&Book, &Item), versetzt: bool) -> Option<String> {
    let (x, y) = (a.1, b.1);
    let offen = y.kind.is_opening();
    let mut v = Vec::new();
    let breite = if offen { ("breiter", "schmaler") } else { ("länger", "kürzer") };
    for (d, (mehr, weniger)) in [(laenge(y) - laenge(x), breite), (y.height - x.height, ("höher", "niedriger"))] {
        if d.abs() >= KLEIN {
            v.push(format!("{} {}", zahl::meter(d), wort(d, mehr, weniger)));
        }
    }
    let d = y.sill - x.sill;
    if y.kind == Kind::Window && d.abs() >= KLEIN {
        v.push(format!("mit {} {} Brüstung", zahl::meter(d), wort(d, "höherer", "tieferer")));
    }
    if y.kind == Kind::Wall {
        wandaufbau(a, b, &mut v);
    }
    let weg = ((x.a + x.b) * 0.5).dist((y.a + y.b) * 0.5) >= KLEIN;
    if v.is_empty() && weg && !versetzt {
        v.push("verschoben".into());
    }
    if v.is_empty() && offen {
        let art = |b: &Book| (b.oeffnungen.zu(y.id).cloned(), b.windows.get(&y.id).cloned());
        if art(a.0) != art(b.0) || x.back_swing != y.back_swing {
            v.push("mit anderer Ausführung".into());
        }
    }
    (!v.is_empty()).then(|| v.join(" und "))
}
fn name(kind: Kind, anzahl: usize) -> String {
    let viele = match kind {
        Kind::Wall => "Wände",
        Kind::Door => "Türen",
        k => crate::app::name(k),
    };
    match anzahl {
        1 => crate::app::name(kind).to_owned(),
        n => format!("{n} {viele}"),
    }
}
/// Kurzer Text zu den geänderten Bauteilen, `None` ohne sichtbare Änderung.
pub(crate) fn aenderungen(alt: &Modellstand, neu: &Modellstand) -> Option<String> {
    let (vor, nach) = (geschosse(alt), geschosse(neu));
    if vor != nach {
        let was = match vor.abs_diff(nach) {
            1 => "Geschoss".to_owned(),
            d => format!("{d} Geschosse"),
        };
        return Some(format!("{was} {}", if nach > vor { "ergänzt" } else { "entfernt" }));
    }
    let (a, b) = (teile(alt), teile(neu));
    let mut gruppen: Vec<(Kind, String, usize)> = Vec::new();
    let mut zaehlen = |kind: Kind, text: String| match gruppen.iter_mut().find(|g| g.0 == kind && g.1 == text) {
        Some(g) => g.2 += 1,
        None => gruppen.push((kind, text, 1)),
    };
    for (k, y) in &b {
        match a.get(k) {
            Some(x) if x.kind == y.kind => {
                let wand = |t: &Teile| t.get(&(k.0, y.host)).map(|w| (w.a, w.b));
                let versetzt = y.kind.is_opening() && wand(&a) != wand(&b);
                if let Some(t) = aenderung((&alt.book, x), (&neu.book, y), versetzt) {
                    zaehlen(y.kind, t);
                }
            }
            _ => zaehlen(y.kind, "ergänzt".into()),
        }
    }
    for (k, x) in &a {
        if b.get(k).is_none_or(|y| y.kind != x.kind) {
            zaehlen(x.kind, "entfernt".into());
        }
    }
    if gruppen.is_empty() {
        return None;
    }
    let weitere: usize = gruppen.iter().skip(GRUPPEN).map(|g| g.2).sum();
    let mut t: Vec<String> = gruppen.iter().take(GRUPPEN).map(|(k, t, n)| format!("{} {t}", name(*k, *n))).collect();
    match weitere {
        0 => {}
        1 => t.push("1 weitere Änderung".into()),
        n => t.push(format!("{n} weitere Änderungen")),
    }
    Some(t.join(", "))
}

/// Wirkung zwischen zwei Ständen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wirkung {
    pub was: String,
    pub vergleich: Vergleich,
}
impl Wirkung {
    fn neu(alt: &Lauf, neu: &Lauf) -> Self {
        Self {
            was: aenderungen(&alt.modell, &neu.modell).unwrap_or_else(|| "Weitere Angaben geändert".into()),
            vergleich: Vergleich::neu(&alt.ergebnis, &neu.ergebnis),
        }
    }
    pub fn satz(&self) -> String {
        let teile = self.vergleich.teile();
        let verglichen = self.vergleich.faecher.iter().any(|f| f.grund.is_none());
        let mut s = match (teile.is_empty(), verglichen) {
            (false, _) => format!("{}: {}.", self.was, teile.join(", ")),
            (true, true) => format!("{}: Kennzahlen unverändert.", self.was),
            (true, false) => format!("{}.", self.was),
        };
        for h in self.hinweise() {
            s.push(' ');
            s.push_str(&h);
        }
        s
    }
    /// Was der Satz nicht beziffern kann, je Grund einmal.
    pub fn hinweise(&self) -> Vec<String> {
        let mut gruppen: [(&str, Vec<&str>); 6] = [
            ("Rechnet noch", vec![]),
            ("Alter Stand", vec![]),
            ("Nicht gerechnet", vec![]),
            ("Ohne Vergleich, weil Angaben fehlen", vec![]),
            ("Weiterhin unvollständig", vec![]),
            ("Preisbasis oder Bauphase prüfen", vec![]),
        ];
        for f in &self.vergleich.faecher {
            let ix = match &f.grund {
                Some(Grund::Ausstehend(_)) => 0,
                Some(Grund::Veraltet(_)) => 1,
                Some(Grund::Fehler(_)) => 2,
                Some(Grund::Preisbasis) => 5,
                Some(Grund::Luecke(_)) => 3,
                None if !f.gemeinsam_offen.is_empty() => 4,
                None => continue,
            };
            gruppen[ix].1.push(fachname(f.fach));
        }
        gruppen.iter().filter(|g| !g.1.is_empty()).map(|(t, f)| format!("{t}: {}.", f.join(", "))).collect()
    }
}

/// Merkt sich den Stand vor dem letzten Schritt und den heutigen.
#[derive(Default)]
pub(crate) struct Verfolger {
    basis: Option<Lauf>,
    aktuell: Option<Lauf>,
    laufend: Option<Lauf>,
    wirkung: Option<Wirkung>,
}
impl Verfolger {
    /// Einmal je Bild. Ohne neues Ergebnis kostet das nur wenige Vergleiche.
    pub fn takt(&mut self, d: &Dienst, revision: [u64; 2], doc: &Doc, book: &Book) {
        if self.aktuell.as_ref().is_some_and(|l| l.modell.book.meta.uid != book.meta.uid) {
            *self = Self::default();
        }
        if self.heute(revision).is_some() {
            return;
        }
        let da = FAECHER.iter().filter(|f| matches!(d.lage(**f, revision), Lage::Aktuell | Lage::Fehler)).count();
        if da == 0 {
            return;
        }
        let fertig = d.fertig(revision);
        let bisher = self.laufend.take().filter(|l| l.ergebnis.revision == revision);
        if !fertig && bisher.as_ref().is_some_and(|l| l.ergebnis.anzahl() == da) {
            self.laufend = bisher;
            return;
        }
        let modell = bisher
            .map(|l| l.modell)
            .unwrap_or_else(|| Arc::new(Modellstand { doc: doc.clone(), book: book.clone(), revision }));
        let neu = Lauf { modell, ergebnis: gesamt(d, revision) };
        if !fertig {
            if let Some(alt) = &self.aktuell {
                self.wirkung = Some(Wirkung::neu(alt, &neu));
            }
            self.laufend = Some(neu);
            return;
        }
        if let Some(alt) = self.aktuell.take() {
            // Etwa eine gemerkte Variante: Der Bezug bleibt der Stand davor.
            let gleich = aenderungen(&alt.modell, &neu.modell).is_none() && alt.ergebnis.gleich(&neu.ergebnis);
            if !gleich {
                self.basis = Some(alt);
            }
        }
        self.wirkung = self.basis.as_ref().map(|a| Wirkung::neu(a, &neu));
        self.aktuell = Some(neu);
    }
    /// Der letzte Schritt mit bezifferter Wirkung.
    pub fn wirkung(&self) -> Option<&Wirkung> {
        self.wirkung.as_ref()
    }
    /// Die Wirkung beschreibt den heutigen Stand, wenn auch noch unvollständig.
    /// Sonst gehört sie zu einem früheren Schritt.
    pub fn passt(&self, revision: [u64; 2]) -> bool {
        self.aktuell.iter().chain(&self.laufend).any(|l| l.ergebnis.revision == revision)
    }
    /// Vollständig gerechneter heutiger Stand.
    pub fn heute(&self, revision: [u64; 2]) -> Option<&Lauf> {
        self.aktuell.as_ref().filter(|l| l.ergebnis.revision == revision)
    }
    /// Stand vor und nach dem letzten Schritt, wenn beide vollständig sind.
    pub fn schritt(&self, revision: [u64; 2]) -> Option<(&Lauf, &Lauf)> {
        self.basis.as_ref().zip(self.heute(revision))
    }
}
