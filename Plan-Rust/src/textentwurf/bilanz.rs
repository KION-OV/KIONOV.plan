//! KI-08 · Flächenbilanz, Raumprogramm und Tageslichtbezug einer Variante. Die
//! Flächen kommen aus der vorhandenen Flächenrechnung (`einheiten`), gemessen
//! am gebauten Modell und nicht an den Maßen des Entwurfs.
use super::{
    grundriss::{Entwurf, AUFENTHALT, LICHTANTEIL},
    zahl, Verstaendnis,
};
use crate::{
    detail::Book,
    einheiten,
    kern::{Doc, Item, Kind, Pt},
    teilgeschoss::innen,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Himmel {
    Nord,
    Ost,
    Sued,
    West,
}
impl Himmel {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Nord => "Norden",
            Self::Ost => "Osten",
            Self::Sued => "Süden",
            Self::West => "Westen",
        }
    }
}

/// Eine Wohnung mit Soll und Ist.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wohnwert {
    pub nummer: String,
    pub barrierefrei: bool,
    pub zimmer_soll: usize,
    pub zimmer: usize,
    pub soll: f64,
    /// Raumflächen der Wohnung ohne Balkon.
    pub ist: f64,
}
/// Fenster eines Aufenthaltsraums. Rohbaumaße, kein Nachweis.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Licht {
    pub nummer: String,
    pub name: String,
    pub boden: f64,
    pub fenster: f64,
    pub himmel: Vec<Himmel>,
}
impl Licht {
    pub fn anteil(&self) -> f64 {
        if self.boden > 0. { self.fenster / self.boden } else { 0. }
    }
    pub fn genug(&self) -> bool {
        self.anteil() + 1e-9 >= LICHTANTEIL
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Bilanz {
    /// Alle Flächen in m².
    pub wohnen: f64,
    /// Räume außerhalb der Wohnungen ohne Flure und Treppen.
    pub neben: f64,
    /// Flure und Treppen außerhalb der Wohnungen.
    pub verkehr: f64,
    pub schacht: f64,
    pub brutto: Option<f64>,
    pub netto: f64,
    pub wohnungen_soll: usize,
    pub wohnungen: Vec<Wohnwert>,
    pub barrierefrei_soll: usize,
    pub licht: Vec<Licht>,
}

/// Verglaste Bauarten. Haustüren zählen nicht als Tageslicht.
fn verglast(i: &Item, book: &Book) -> bool {
    i.kind == Kind::Window
        || book.oeffnungen.zu(i.id).is_some_and(|a| matches!(a.vorlage.as_str(), "fenstertuer" | "hebeschiebe"))
}
fn himmel(n: Pt) -> Himmel {
    // Y zeigt im Plan nach Süden.
    if n.x.abs() > n.y.abs() {
        if n.x > 0. { Himmel::Ost } else { Himmel::West }
    } else if n.y > 0. {
        Himmel::Sued
    } else {
        Himmel::Nord
    }
}

impl Bilanz {
    pub(super) fn neu(e: &Entwurf, doc: &Doc, book: &Book) -> Self {
        let r = einheiten::rechnen(doc, book);
        let haus = r.gebaeude();
        let mut b = Self {
            brutto: haus.bgf,
            netto: haus.nrf,
            wohnungen_soll: e.werte.wohnungen,
            barrierefrei_soll: e.werte.barrierefrei,
            ..Default::default()
        };
        let plan = |ix: usize| book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
        // Name und Nutzung, wie sie im Modell stehen.
        let art = |nummer: &str| {
            e.geschosse.iter().flat_map(|g| &g.raeume).find(|q| q.nummer == nummer).map(|q| (q.name.as_str(), q.nutzung))
        };
        for raum in &r.raeume {
            let Some((name, nutzung)) = art(&raum.nummer) else {
                b.neben += raum.flaeche;
                continue;
            };
            if raum.einheit.is_some() {
                b.wohnen += raum.flaeche;
            } else if nutzung == "Schacht" {
                b.schacht += raum.flaeche;
            } else if nutzung == "Verkehrsfläche" {
                b.verkehr += raum.flaeche;
            } else {
                b.neben += raum.flaeche;
            }
            if nutzung != AUFENTHALT {
                continue;
            }
            let mut licht = Licht {
                nummer: raum.nummer.clone(),
                name: name.into(),
                boden: raum.flaeche,
                fenster: 0.,
                himmel: Vec::new(),
            };
            for i in plan(raum.ebene).items.iter().filter(|i| i.kind.is_opening() && verglast(i, book)) {
                let laenge = i.a.dist(i.b);
                if laenge < 1e-6 {
                    continue;
                }
                let mitte = (i.a + i.b) * 0.5;
                let n = Pt::new((i.b.y - i.a.y) / laenge, (i.a.x - i.b.x) / laenge);
                // 30 cm vor der Wandfläche, einmal auf jeder Seite.
                let weit = i.thick * 0.5 + 0.3;
                for s in [1., -1.] {
                    if innen(&raum.punkte, Pt::new(mitte.x + n.x * s * weit, mitte.y + n.y * s * weit)) {
                        licht.fenster += laenge * i.height;
                        let h = himmel(Pt::new(-n.x * s, -n.y * s));
                        if !licht.himmel.contains(&h) {
                            licht.himmel.push(h);
                        }
                    }
                }
            }
            licht.himmel.sort();
            b.licht.push(licht);
        }
        for w in &e.wohnungen {
            let vorn = format!("{}.", w.nummer);
            b.wohnungen.push(Wohnwert {
                nummer: w.nummer.clone(),
                barrierefrei: w.barrierefrei,
                zimmer_soll: e.werte.zimmer,
                zimmer: b.licht.iter().filter(|l| l.nummer.starts_with(&vorn)).count(),
                soll: e.werte.wohnflaeche,
                ist: r.einheiten.iter().find(|x| x.titel.starts_with(&format!("{} ·", w.nummer))).map_or(0., |x| x.nrf),
            });
        }
        b
    }
    /// Wände, Stützen und Schächte: Bruttofläche ohne Raumflächen.
    pub fn konstruktion(&self) -> Option<f64> {
        self.brutto.map(|b| b - self.netto)
    }
    pub fn soll(&self) -> f64 {
        self.wohnungen.iter().map(|w| w.soll).sum()
    }
    /// Abweichung der gesamten Wohnfläche vom Raumprogramm in m².
    pub fn abweichung(&self) -> f64 {
        self.wohnen - self.soll()
    }
    /// Zeilen „Titel, Wert“ für Fenster und Bericht.
    pub fn flaechen(&self) -> Vec<(&'static str, String)> {
        let m2 = |v: f64| format!("{} m²", zahl(v, 1));
        let mut out = vec![
            ("Wohnungen", m2(self.wohnen)),
            ("Nebenräume", m2(self.neben)),
            ("Flure und Treppen", m2(self.verkehr)),
        ];
        if self.schacht > 0. {
            out.push(("Aufzugsschacht", m2(self.schacht)));
        }
        out.push(("Wände und Bauteile", self.konstruktion().map_or("offen".into(), m2)));
        out.push(("Bruttofläche", self.brutto.map_or("offen".into(), m2)));
        out
    }
    /// Abweichung vom Raumprogramm in Worten.
    pub fn programm(&self) -> Vec<(&'static str, String)> {
        let frei = self.wohnungen.iter().filter(|w| w.barrierefrei).count();
        let anders = self.wohnungen.iter().filter(|w| w.zimmer != w.zimmer_soll).count();
        let d = self.abweichung();
        let prozent = if self.soll() > 0. { d / self.soll() * 100. } else { 0. };
        let zeichen = if d > 0. { "+" } else { "" };
        vec![
            ("Wohnungen", format!("{} von {}", self.wohnungen.len(), self.wohnungen_soll)),
            ("Davon barrierefrei geplant", format!("{frei} von {}", self.barrierefrei_soll)),
            (
                "Zimmer je Wohnung",
                if anders == 0 { "wie verlangt".into() } else { format!("bei {anders} Wohnungen abweichend") },
            ),
            ("Fläche aller Wohnungen", format!("{zeichen}{} m² ({zeichen}{} %)", zahl(d, 1), zahl(prozent, 1))),
        ]
    }
    /// Kleinster Fensteranteil und Lage der Aufenthaltsräume.
    pub fn tageslicht(&self) -> Vec<(&'static str, String)> {
        let knapp = self.licht.iter().min_by(|a, b| a.anteil().total_cmp(&b.anteil()));
        let sued = self.licht.iter().filter(|l| l.himmel.contains(&Himmel::Sued)).count();
        let genug = self.licht.iter().filter(|l| l.genug()).count();
        vec![
            ("Räume mit genug Fensterfläche", format!("{genug} von {}", self.licht.len())),
            (
                "Kleinster Fensteranteil",
                knapp.map_or("offen".into(), |l| {
                    format!("{} % der Bodenfläche, {} {}", zahl(l.anteil() * 100., 1), l.name, l.nummer)
                }),
            ),
            ("Aufenthaltsräume mit Südfenster", format!("{sued} von {}", self.licht.len())),
        ]
    }
}

/// Zeilen „Angabe, Wert, Herkunft“ für Fenster, Karte und Bericht.
pub(crate) fn verstanden(v: &Verstaendnis) -> Vec<(&'static str, String, String, bool)> {
    v.herkunft.iter().map(|(f, h)| (f.titel(), v.wert(*f), h.text(), h.angenommen())).collect()
}
