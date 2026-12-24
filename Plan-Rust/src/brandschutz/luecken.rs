//! Offene Stellen und Leitungsdurchgänge in der Abschnittsgrenze, jeweils mit
//! Geschoss, Grundrisspunkt und absoluter Höhe. Ob eine Stelle geschlossen
//! werden muss oder darf, entscheidet das Modul nicht.
use super::formen;
use super::grenze::{deckentitel, ebenenname, paartitel, Ebene, Grenzen, Paar};
use crate::detail::Book;
use crate::kern::Pt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Lueckenart {
    /// Schacht, Luftraum, Treppenloch oder andere Öffnung durch die Decke.
    Deckenoeffnung,
    /// Kein Bauteil im Modell zwischen den beiden Seiten.
    DeckeFehlt,
    /// Die Wand endet unter der Decke.
    UeberWand,
}
impl Lueckenart {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Deckenoeffnung => "Öffnung in der Decke",
            Self::DeckeFehlt => "Decke fehlt im Modell",
            Self::UeberWand => "Offen über der Wand",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Luecke {
    pub nummer: usize,
    pub art: Lueckenart,
    /// Geschoss der Wand oder Geschoss über der Decke.
    pub ebene: usize,
    pub paar: Paar,
    pub ort: Pt,
    pub z: f64,
    pub flaeche: f64,
    pub bauteil: String,
}
impl Luecke {
    pub fn kennung(&self) -> String {
        format!("L{}", self.nummer)
    }
    pub fn anzeige(&self) -> String {
        format!(
            "{} · {} · {} · {} · {} m² · x {} y {} z {}",
            self.kennung(),
            self.art.titel(),
            self.bauteil,
            paartitel(self.paar),
            super::ansicht::zahl(self.flaeche, 2),
            super::ansicht::zahl(self.ort.x, 2),
            super::ansicht::zahl(self.ort.y, 2),
            super::ansicht::zahl(self.z, 2)
        )
    }
}

/// Leitung, die durch eine Wand oder Decke der Grenze läuft.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Durchdringung {
    pub nummer: usize,
    pub key: String,
    pub titel: String,
    pub ebene: usize,
    pub paar: Paar,
    pub ort: Pt,
    pub z: f64,
}
impl Durchdringung {
    pub fn kennung(&self) -> String {
        format!("D{}", self.nummer)
    }
    pub fn anzeige(&self) -> String {
        format!(
            "{} · {} · {} · x {} y {} z {}",
            self.kennung(),
            self.titel,
            paartitel(self.paar),
            super::ansicht::zahl(self.ort.x, 2),
            super::ansicht::zahl(self.ort.y, 2),
            super::ansicht::zahl(self.z, 2)
        )
    }
}

/// Leitungsstück mit absoluten Höhen.
pub(super) struct Strecke {
    pub tag: String,
    pub system: String,
    pub von: (Pt, f64),
    pub bis: (Pt, f64),
}
impl Strecke {
    fn bei(&self, t: f64) -> (Pt, f64) {
        (
            self.von.0 + (self.bis.0 - self.von.0) * t,
            self.von.1 + (self.bis.1 - self.von.1) * t,
        )
    }
}

pub(super) fn finde(book: &Book, ebenen: &[Ebene], g: &mut Grenzen) {
    let mut luecken = Vec::new();
    for w in &g.waende {
        let rest = w.licht - w.hoehe;
        if rest > 1e-6 {
            luecken.push(Luecke {
                nummer: 0,
                art: Lueckenart::UeberWand,
                ebene: w.ebene,
                paar: w.paar,
                ort: (w.a + w.b) * 0.5,
                z: w.z + w.hoehe + rest * 0.5,
                flaeche: w.laenge() * rest,
                bauteil: format!("Wand #{} · {}", w.id, ebenenname(book, w.ebene)),
            });
        }
    }
    for d in &g.decken {
        let ort = deckentitel(book, d.ebene);
        let mut stelle = |art, form: &formen::Formen, bauteil: String| {
            for teil in form {
                luecken.push(Luecke {
                    nummer: 0,
                    art,
                    ebene: d.ebene,
                    paar: d.paar,
                    ort: formen::innenpunkt(teil),
                    z: d.mitte(),
                    flaeche: formen::flaeche(&vec![teil.clone()]),
                    bauteil: bauteil.clone(),
                });
            }
        };
        for o in &d.oeffnungen {
            stelle(
                Lueckenart::Deckenoeffnung,
                &o.formen,
                format!("{} · {ort}", o.name),
            );
        }
        stelle(Lueckenart::DeckeFehlt, &d.fehlt, ort.clone());
    }
    luecken.sort_by(|a, b| {
        (a.ebene, a.art)
            .cmp(&(b.ebene, b.art))
            .then(a.paar.cmp(&b.paar))
            .then(a.ort.y.total_cmp(&b.ort.y))
            .then(a.ort.x.total_cmp(&b.ort.x))
    });
    for (i, l) in luecken.iter_mut().enumerate() {
        l.nummer = i + 1;
    }
    g.luecken = luecken;
    match strecken(book, ebenen) {
        Ok(s) => g.durchdringungen = Some(durchdringungen(book, &s, g)),
        Err(e) => {
            g.durchdringungen = None;
            g.hinweise
                .push(format!("Durchdringungen nicht geprüft. {e}"));
        }
    }
}

fn strecken(book: &Book, ebenen: &[Ebene]) -> Result<Vec<Strecke>, String> {
    let Some(erste) = ebenen.first() else {
        return Ok(Vec::new());
    };
    // Das Netz braucht den Plan des aktiven Geschosses. Die anderen Pläne
    // liest es selbst aus dem Gebäude.
    let aktiv = ebenen.get(book.index()).unwrap_or(erste);
    let mut out = Vec::new();
    for p in book.network.products(aktiv.doc, book)? {
        let Some([dx, dy, dz]) = p.axis else {
            continue;
        };
        let z = ebenen.get(p.ix).map_or(0., |e| e.z) + p.p[2];
        // Das Austauschmodell hat Y nach oben, der Plan nach unten.
        let von = Pt::new(p.p[0], -p.p[1]);
        out.push(Strecke {
            tag: p.tag,
            system: p.system,
            von: (von, z),
            bis: (Pt::new(von.x + dx, von.y - dy), z + dz),
        });
    }
    Ok(out)
}

pub(super) fn durchdringungen(
    book: &Book,
    strecken: &[Strecke],
    g: &mut Grenzen,
) -> Vec<Durchdringung> {
    let mut out = Vec::new();
    let mut hinweise = Vec::new();
    for s in strecken {
        for w in &g.waende {
            let laenge = w.laenge();
            let u = (w.b - w.a) * (1. / laenge);
            let quer = |p: Pt| u.x * (p.y - w.a.y) - u.y * (p.x - w.a.x);
            let (q0, q1) = (quer(s.von.0), quer(s.bis.0));
            if q0.abs() < 1e-6 || q1.abs() < 1e-6 || (q0 > 0.) == (q1 > 0.) {
                continue;
            }
            let (ort, z) = s.bei(q0 / (q0 - q1));
            let station = (ort.x - w.a.x) * u.x + (ort.y - w.a.y) * u.y;
            let h = z - w.z;
            if !(0. ..laenge).contains(&station) || !(0. ..w.hoehe).contains(&h) {
                continue;
            }
            let titel = format!("Leitung {} ({}) durch Wand #{}", s.tag, s.system, w.id);
            if let Some(o) = w
                .oeffnungen
                .iter()
                .find(|o| o.von <= station && station <= o.bis && o.unten <= h && h <= o.oben)
            {
                hinweise.push(format!(
                    "{titel} · {}: Sie läuft durch {} und nicht durch die Wandfläche.",
                    ebenenname(book, w.ebene),
                    o.titel()
                ));
                continue;
            }
            out.push(Durchdringung {
                nummer: 0,
                key: format!("leitung/{}/{}", s.tag, w.key),
                titel,
                ebene: w.ebene,
                paar: w.paar,
                ort,
                z,
            });
        }
        for d in &g.decken {
            let m = d.mitte();
            let (z0, z1) = (s.von.1 - m, s.bis.1 - m);
            if (z0 > 0.) == (z1 > 0.) || (z1 - z0).abs() < 1e-6 {
                continue;
            }
            let (ort, z) = s.bei(z0 / (z0 - z1));
            if !formen::enthaelt(&d.flaeche, ort)
                || formen::enthaelt(&d.offen, ort)
                || formen::enthaelt(&d.fehlt, ort)
            {
                continue;
            }
            out.push(Durchdringung {
                nummer: 0,
                key: format!("leitung/{}/{}", s.tag, d.key),
                titel: format!(
                    "Leitung {} ({}) durch {}",
                    s.tag,
                    s.system,
                    deckentitel(book, d.ebene)
                ),
                ebene: d.ebene,
                paar: d.paar,
                ort,
                z,
            });
        }
    }
    g.hinweise.extend(hinweise);
    out.sort_by(|a, b| a.ebene.cmp(&b.ebene).then_with(|| a.key.cmp(&b.key)));
    for (i, d) in out.iter_mut().enumerate() {
        d.nummer = i + 1;
    }
    out
}

/// Zuordnungen und Belege, die im aktuellen Modell kein Ziel mehr haben, und
/// Vereinfachungen, die das Ergebnis betreffen.
pub(super) fn hinweise(book: &Book, g: &mut Grenzen) {
    let mut neu = Vec::new();
    for a in book.brandschutz.abschnitte.values() {
        if a.raeume.is_empty() {
            neu.push(format!("{} hat noch keine Räume.", a.titel()));
        }
        for (key, label) in &a.raeume {
            if !g.raeume.iter().any(|r| r.key == *key) {
                neu.push(format!(
                    "{}: Raum „{label}“ fehlt im Modell. Zuordnung prüfen.",
                    a.kennung()
                ));
            }
        }
    }
    let bauteile = g.bauteile(book);
    let b = &book.brandschutz;
    let schluessel: std::collections::BTreeSet<&String> =
        b.angaben.keys().chain(b.eigenschaften.keys()).collect();
    for key in schluessel {
        if !bauteile.iter().any(|b| b.key == *key) {
            neu.push(format!(
                "Beleg zu {key}: Das Bauteil liegt in keiner Abschnittsgrenze mehr."
            ));
        }
    }
    for t in book.teilebenen.teile.values() {
        if g.raeume.iter().any(|r| {
            r.ebene == t.ebene
                && r.abschnitt.is_some()
                && crate::teilgeschoss::schnittflaeche(&r.punkte, &t.kontur) > 1e-4
        }) {
            neu.push(format!(
                "{}: Die Halbebene gehört zum Abschnitt ihres Raums. Ihr Boden ist keine eigene Grenze.",
                t.kennung()
            ));
        }
    }
    g.hinweise.extend(neu);
    g.hinweise.sort();
    g.hinweise.dedup();
}
