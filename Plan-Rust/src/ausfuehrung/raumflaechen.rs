//! PLN-17 · Böden und Decken eines Geschosses je Raum. Jede Stelle eines Raums
//! gehört zu genau einem Aufbau, zu einer Wandbekleidung, zu einer Öffnung in
//! der Rohdecke oder ist offen. Bodenplan, Deckenplan und Prüfung lesen nur von
//! hier. Die Flächen stammen aus dem Innenausbau wie Mengenliste und IFC.
use crate::ausbau::ansicht::komma;
use crate::ausbau::geometrie::{self, abziehen, aus_kontur, inhalt, schneiden, vereinigen, Flaeche, Hoehen, Lage};
use crate::ausbau::{Art, Ausbau};
use crate::detail::Book;
use crate::kern::{Doc, Kind, Pt};
use crate::raumdaten::Info;

/// Kleinere Reste sind Rundung, in m².
const SPLITTER: f64 = 1e-3;

/// Anteil eines Innenausbauteils an einem Raum.
#[derive(Clone, Debug)]
pub(crate) struct Stueck {
    pub ausbau: u32,
    pub flaeche: Flaeche,
}
impl Stueck {
    pub fn m2(&self) -> f64 {
        inhalt(&self.flaeche)
    }
}

/// Boden oder Decke eines Raums.
#[derive(Clone, Debug, Default)]
pub(crate) struct Belegung {
    pub stuecke: Vec<Stueck>,
    /// Ohne Aufbau im Modell.
    pub offen: Flaeche,
    /// Öffnung in der Rohdecke.
    pub loch: Flaeche,
}
impl Belegung {
    fn neu(form: &Flaeche, lagen: &[&Lage], bekleidung: &Flaeche, loecher: &Flaeche) -> Self {
        let mut belegt = vereinigen(bekleidung, loecher);
        let mut stuecke = Vec::new();
        for l in lagen {
            let Some(t) = l.teile.first() else { continue };
            let flaeche = schneiden(&t.flaeche, form);
            if inhalt(&flaeche) > SPLITTER {
                belegt = vereinigen(&belegt, &flaeche);
                stuecke.push(Stueck { ausbau: l.id, flaeche });
            }
        }
        Self { stuecke, offen: ohne_splitter(abziehen(form, &belegt)), loch: ohne_splitter(schneiden(form, loecher)) }
    }
    pub fn offen_m2(&self) -> f64 {
        inhalt(&self.offen)
    }
}
fn ohne_splitter(f: Flaeche) -> Flaeche {
    f.into_iter().filter(|s| inhalt(&vec![s.clone()]) > SPLITTER).collect()
}

#[derive(Clone, Debug)]
pub(crate) struct Raum {
    /// Dauerhafte Kennung aus dem Raumbuch.
    pub schluessel: String,
    pub info: Info,
    pub mitte: Pt,
    pub form: Flaeche,
    pub m2: f64,
    /// Die Innenkanten schließen sich.
    pub innen: bool,
    pub boden: Belegung,
    pub decke: Belegung,
    /// Grundfläche der Wandbekleidungen in m².
    pub bekleidung: f64,
    /// Anteil unter der Rohdecke des nächsten Geschosses, 0 bis 1.
    pub unter_decke: f64,
}
impl Raum {
    /// Nummer und Name, sonst leer.
    pub fn titel(&self) -> String {
        let t = [self.info.number.trim(), self.info.name.trim()];
        t.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
    }
    /// Name für Meldungen, nie leer.
    pub fn name(&self) -> String {
        let t = self.titel();
        if t.is_empty() {
            format!("Raum bei x {} / y {} m", komma(self.mitte.x, 2), komma(self.mitte.y, 2))
        } else {
            t
        }
    }
}

/// Fußboden auf einer Seite einer Tür.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seite {
    Aufbau(u32),
    /// Raum ohne Bodenaufbau.
    Offen,
    Aussen,
}
/// Übergang an einer Tür. Der Belag wechselt in der Mitte der Wand.
#[derive(Clone, Debug)]
pub(crate) struct Uebergang {
    pub tuer: u32,
    pub a: Pt,
    pub b: Pt,
    /// Richtung zur ersten Seite.
    pub quer: Pt,
    pub seiten: [Seite; 2],
    /// Fertigfußboden der ersten Seite über dem der zweiten in Metern. Fehlt,
    /// wenn eine Seite offen ist.
    pub stufe: Option<f64>,
    /// Profil aus dem Modell.
    pub profil: Option<&'static str>,
}
impl Uebergang {
    /// Zwei verschiedene Aufbauten treffen sich.
    pub fn wechsel(&self, book: &Book) -> bool {
        let [Seite::Aufbau(a), Seite::Aufbau(b)] = self.seiten else { return false };
        let typ = |id| book.ausbau.get(id).map(|a| &a.typ.schichten);
        a != b && typ(a) != typ(b)
    }
    /// Von einem Aufbau in einen Raum, dessen Boden noch fehlt.
    pub fn einseitig(&self) -> bool {
        self.seiten.contains(&Seite::Offen) && self.seiten.iter().any(|s| matches!(s, Seite::Aufbau(_)))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Geschoss {
    pub ix: usize,
    pub hoehen: Hoehen,
    pub lagen: Vec<Lage>,
    pub raeume: Vec<Raum>,
    pub tueren: Vec<Uebergang>,
    /// Angaben, die nicht zu den Räumen passen.
    pub meldungen: Vec<String>,
}

/// Punkt im Inneren, Löcher zählen als außen.
pub(crate) fn enthaelt(f: &Flaeche, p: Pt) -> bool {
    let mut treffer = 0;
    for r in f.iter().flatten() {
        for (i, a) in r.iter().enumerate() {
            let b = r[(i + 1) % r.len()];
            if (a[1] > p.y) != (b[1] > p.y) && p.x < a[0] + (p.y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                treffer += 1;
            }
        }
    }
    treffer % 2 == 1
}

fn sammeln<'a>(k: impl Iterator<Item = &'a Vec<Pt>>) -> Flaeche {
    let alle: Flaeche = k.filter(|k| k.len() > 2).flat_map(|k| aus_kontur(k)).collect();
    vereinigen(&alle, &Vec::new())
}

impl Geschoss {
    pub fn lesen(doc: &Doc, book: &Book, ix: usize) -> Option<Self> {
        let d = geometrie::ebenen_doc(doc, book, ix)?;
        let hoehen = geometrie::hoehen(doc, book, ix);
        let (mut lagen, mut meldungen) = (Vec::new(), Vec::new());
        for (id, l) in geometrie::ebene(doc, book, ix) {
            match l {
                Ok(l) => lagen.push(l),
                Err(e) => meldungen.push(format!("Innenausbau A-{id:02}: {e}")),
            }
        }
        let oeffnungen = geometrie::rohbau_mit_oeffnungen(d, book, ix).oeffnungen;
        let [unten, oben] = [sammeln(oeffnungen[0].iter()), sammeln(oeffnungen[1].iter())];
        let art = |a: Art| lagen.iter().filter(|l| l.art == a).collect::<Vec<_>>();
        // Böden und Decken enden an der raumhohen Bekleidung.
        let hoch = |l: &&&Lage| book.ausbau.get(l.id).is_some_and(|a| a.hoehe.is_none());
        let bekleidung: Flaeche = art(Art::Wand).iter().filter(hoch).flat_map(|l| l.umriss.iter().cloned()).collect();
        let bekleidung = vereinigen(&bekleidung, &Vec::new());
        let darueber = book.house.as_ref().map(|h| h.levels.get(ix + 1).map_or(&h.roof.outline, |f| &f.plate.outline));
        let darueber = darueber.map(|k| sammeln(std::iter::once(k)));
        let alle = crate::raeume::erkennen(d);
        let stempel = crate::raumdaten::stamps(book, ix, &alle);
        let mut raeume = Vec::new();
        for (r, s) in alle.iter().zip(stempel) {
            let form = aus_kontur(&r.punkte);
            let m2 = inhalt(&form);
            if !r.innen {
                meldungen.push(format!("Die Innenkanten eines Raums mit {} m² schließen sich nicht.", komma(m2, 2)));
            }
            raeume.push(Raum {
                schluessel: s.key,
                info: s.info,
                mitte: r.mitte,
                m2,
                innen: r.innen,
                boden: Belegung::neu(&form, &art(Art::Boden), &bekleidung, &unten),
                decke: Belegung::neu(&form, &art(Art::Decke), &bekleidung, &oben),
                bekleidung: inhalt(&schneiden(&bekleidung, &form)),
                unter_decke: darueber.as_ref().map_or(1., |k| inhalt(&schneiden(k, &form)) / m2.max(1e-9)),
                form,
            });
        }
        // Ein freier Bereich kann über einen Raum hinausreichen. Was zu keinem
        // Raum gehört, stünde sonst in der Mengenliste, aber nicht im Plan.
        let raumflaeche: Flaeche = raeume.iter().flat_map(|r| r.form.iter().cloned()).collect();
        let raumflaeche = vereinigen(&raumflaeche, &Vec::new());
        for l in lagen.iter().filter(|l| !l.art.an_wand()) {
            let rest = l.teile.first().map_or(0., |t| inhalt(&abziehen(&t.flaeche, &raumflaeche)));
            if rest > 0.01 {
                meldungen.push(format!("A-{:02} liegt mit {} m² außerhalb der erkannten Räume.", l.id, komma(rest, 2)));
            }
        }
        let mut out = Self { ix, hoehen, lagen, raeume, tueren: Vec::new(), meldungen };
        out.tueren = out.uebergaenge(d, book);
        Some(out)
    }

    fn uebergaenge(&self, d: &Doc, book: &Book) -> Vec<Uebergang> {
        let mut out = Vec::new();
        for t in d.items.iter().filter(|i| i.kind == Kind::Door && i.a.dist(i.b) > 1e-6) {
            let Some(w) = d.items.iter().find(|w| w.id == t.host && w.kind == Kind::Wall) else { continue };
            let u = (t.b - t.a) * t.a.dist(t.b).recip();
            let quer = Pt::new(-u.y, u.x);
            let m = (t.a + t.b) * 0.5;
            // Weit genug, um auch hinter einer Vorsatzschale im Belag zu liegen.
            let bei = |s: f64| {
                let p = m + quer * (s * (w.thick * 0.5 + 0.2));
                let Some(r) = self.raeume.iter().find(|r| enthaelt(&r.form, p)) else { return Seite::Aussen };
                r.boden.stuecke.iter().find(|s| enthaelt(&s.flaeche, p)).map_or(Seite::Offen, |s| Seite::Aufbau(s.ausbau))
            };
            let seiten = [bei(1.), bei(-1.)];
            let ok = |s: Seite| match s {
                Seite::Aufbau(id) => self.fertig(id),
                _ => None,
            };
            let stufe = ok(seiten[0]).zip(ok(seiten[1])).map(|(a, b)| a - b);
            let profil = crate::platte::boden::schwelle::installed(d, book).find(|p| p.0.id == t.id).map(|p| p.1.kind.title());
            out.push(Uebergang { tuer: t.id, a: t.a, b: t.b, quer, seiten, stufe, profil });
        }
        out
    }

    pub fn lage(&self, id: u32) -> Option<&Lage> {
        self.lagen.iter().find(|l| l.id == id)
    }
    /// Raumseitige Höhe des Aufbaus: Oberkante Boden oder Unterkante Decke.
    pub fn fertig(&self, id: u32) -> Option<f64> {
        let l = self.lage(id)?;
        let t = l.teile.last()?;
        Some(if l.art == Art::Boden { t.oben } else { t.unten })
    }
    /// Fläche in m² je Bauteil, über alle Räume.
    pub fn summe(&self, art: Art) -> Vec<(u32, f64)> {
        let mut out = std::collections::BTreeMap::<u32, f64>::new();
        for r in &self.raeume {
            let b = if art == Art::Boden { &r.boden } else { &r.decke };
            for s in &b.stuecke {
                *out.entry(s.ausbau).or_default() += s.m2();
            }
        }
        out.into_iter().collect()
    }
    /// Sockelleisten mit ihrer Lage.
    pub fn sockel<'a>(&'a self, book: &'a Book) -> impl Iterator<Item = (&'a Ausbau, &'a Lage)> {
        self.lagen.iter().filter(|l| l.art == Art::Sockel).filter_map(|l| Some((book.ausbau.get(l.id)?, l)))
    }
}
