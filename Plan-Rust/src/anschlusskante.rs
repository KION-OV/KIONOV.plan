//! DET-02 · Anschlusskanten und Referenzhöhen für Laibung, Sturz und Sohlbank.
//!
//! [`ableiten`] berechnet aus Fenstertyp, Wandaufbau, Einbaulage und den
//! eingegebenen Freiräumen die Kanten und Höhen der drei Fensteranschlüsse.
//! Gespeichert wird nur die Eingabe ([`Freiraum`]). Kanten und Höhen entstehen
//! bei jedem Lesen neu, ein zweiter Wert kann deshalb nicht abweichen.
//!
//! Jeder Anschluss trägt den Stand aus DET-01. Wer mit den Daten weiterarbeitet
//! (Dämmung, Befestigung, Detailstufen), prüft mit [`Fensteranschluss::veraltet`],
//! ob sich Fenster oder Wand seither geändert haben.
//!
//! Alle Maße in Millimetern. `tiefe` läuft von der fertigen Außenfläche der
//! Wand nach innen, `quer` je nach [`Bezug`] als Höhe über Fertigfußboden oder
//! ab der Rohbaukante in die Öffnung.
use crate::{
    detail::{Basis, Book, Spec},
    detailauftrag::{stand_fuer, Anschluss},
    kern::{Doc, Item, Kind},
    oeffnung::{Kastenlage, Seite},
};
use serde::Serialize;

pub(crate) mod anzeige;
mod befund;
mod daten;
mod freiraum;
#[cfg(test)]
mod tests;
mod wirksam; // DET-05

pub(crate) use befund::{eigene, merkmale};
pub(crate) use daten::*;
pub(crate) use freiraum::{Befehl, Freiraeume, Freiraum};
pub(crate) use wirksam::{bild, einbaulage, fensteranschluss, fugen, gezeichnet, Einbaulage};

type R<T> = Result<T, String>;

// Annahmen der bestehenden Detailzeichnung (`blatt.rs`). Kanten daraus sind
// als Annahme gekennzeichnet, bis ein Fensterbankprodukt gewählt ist.
/// Anschluss der Außenfensterbank über der Unterkante des Stocks.
const BANK_AUSSEN: f64 = 14.;
/// Oberkante der Innenfensterbank über der Unterkante des Stocks.
const BANK_INNEN: f64 = 18.;
/// Überstand der Innenfensterbank vor dem Innenputz.
const BANK_INNEN_UEBERSTAND: f64 = 22.;
/// Der Innenputz deckt den Rahmen höchstens um dieses Maß (`schichten.rs`).
const PUTZ_AUF_RAHMEN: f64 = 10.;

/// Rechenrauschen aus Metern und `f32` entfernen, auf ein Tausendstel mm.
fn glatt(mm: f64) -> f64 {
    (mm * 1000.).round() / 1000. + 0.
}

/// Millimeter mit höchstens einer Nachkommastelle, etwa „12“ oder „12,5“.
pub(crate) fn zahl(mm: f64) -> String {
    let v = (mm * 10.).round() / 10. + 0.;
    if v.fract() == 0. {
        format!("{v:.0}")
    } else {
        format!("{v:.1}").replace('.', ",")
    }
}

impl Fensteranschluss {
    /// Anschlüsse, deren Stand nicht mehr zum Modell passt. Maßgebend sind
    /// die Merkmale aus DET-01. Ohne Fenster sind alle drei veraltet.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn veraltet(&self, doc: &Doc, book: &Book) -> Vec<Anschluss> {
        let basis = Basis::read(book.plan(doc, self.fenster), self.fenster).filter(|b| b.window());
        let spec = basis.as_ref().map(|b| book.spec(b));
        self.schnitte
            .iter()
            .filter(|t| match (&basis, &spec) {
                (Some(b), Some(s)) => stand_fuer(t.anschluss, b, s, book) != t.stand,
                _ => true,
            })
            .map(|t| t.anschluss)
            .collect()
    }
}

/// Geschosslage für die Umrechnung der Referenzhöhen. Sie gehört nicht zum
/// gebundenen Stand: Eine neue Geschosshöhe ändert den Anschluss nicht.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Hoehenlage {
    /// Oberkante Fertigfußboden über Projektnull in Metern.
    pub fertigfussboden: f64,
    /// Fußbodenaufbau über der Rohdecke in mm.
    pub aufbau: f64,
}
impl Hoehenlage {
    pub(crate) fn neu(book: &Book, fenster: u32, s: &Spec) -> Self {
        Self {
            fertigfussboden: book.house.as_ref().map_or(0., |h| h.z(book.level(fenster))),
            aufbau: glatt((s.floor() - s.slab) as f64),
        }
    }
    /// Meter über Projektnull zu einer Höhe über Fertigfußboden.
    pub(crate) fn projekt(&self, mm: f64) -> f64 {
        self.fertigfussboden + mm / 1000.
    }
    /// Millimeter über Oberkante Rohdecke.
    pub(crate) fn ueber_rohdecke(&self, mm: f64) -> f64 {
        mm + self.aufbau
    }
}

/// Fenster und Bezugswand aus dem Ausschnitt.
fn bauteile(b: &Basis) -> Option<(&Item, &Item)> {
    let f = b.members.iter().find(|i| i.id == b.id && i.kind == Kind::Window)?;
    let w = b.members.iter().find(|i| i.id == b.wall && i.kind == Kind::Wall)?;
    Some((f, w))
}

fn einbau(fenster: u32, wand: u32, s: &Spec, book: &Book, frei: Option<&Freiraum>) -> Einbau {
    let typ = book.oeffnungen.zu(fenster).map(|a| a.rahmen);
    let herkunft = if book.windows.contains_key(&fenster) {
        Herkunft::Fensterdetail
    } else if book.walls.contains_key(&wand) {
        Herkunft::Wandaufbau
    } else {
        Herkunft::Vorlage
    };
    let wahl = |eingabe: Option<f64>, typ: Option<f64>, detail: f32| match (eingabe, typ) {
        (Some(mm), _) => Wert { mm, herkunft: Herkunft::Eingabe },
        (None, Some(m)) => Wert { mm: glatt(m * 1000.), herkunft: Herkunft::Fenstertyp },
        (None, None) => Wert { mm: glatt(detail as f64), herkunft },
    };
    Einbau {
        fuge_seitlich: wahl(frei.and_then(|f| f.fuge_seitlich), typ.map(|r| r.fuge), s.gap),
        fuge_oben: wahl(frei.and_then(|f| f.fuge_oben), typ.map(|r| r.fuge), s.gap),
        fuge_unten: wahl(frei.and_then(|f| f.fuge_unten), typ.map(|r| r.fuge_unten), s.gap),
        anschlag_seitlich: wahl(frei.and_then(|f| f.anschlag_seitlich), None, s.overlap),
        anschlag_oben: wahl(frei.and_then(|f| f.anschlag_oben), None, s.overlap),
        rahmentiefe: wahl(None, typ.map(|r| r.tiefe), s.frame),
        einbautiefe: wahl(None, None, s.recess),
    }
}

/// Wandschichten von außen nach innen mit ihrem Anteil an der Rahmentiefe.
fn schichten(s: &Spec, e: &Einbau) -> Vec<Schicht> {
    let (r, f) = (e.einbautiefe.mm, e.einbautiefe.mm + e.rahmentiefe.mm);
    let mut x = 0.;
    let mut out = Vec::new();
    for (schluessel, name, mm) in s.layers() {
        let (von, bis) = (x, glatt(x + mm as f64));
        x = bis;
        if bis > von {
            let rahmen = glatt((bis.min(f) - von.max(r)).max(0.));
            out.push(Schicht { schluessel, name, von, bis, rahmen });
        }
    }
    out
}

/// Aufweitung der Rohbauöffnung außen, links und rechts von innen gesehen.
/// Außen liegt im Wandaufbau links der Zeichenrichtung. Von innen gesehen
/// liegt der Wandanfang deshalb immer links.
fn aufweitung(b: &Basis, book: &Book) -> [f64; 2] {
    book.volumes
        .forms
        .0
        .get(&b.wall)
        .and_then(|p| p.openings.get(&b.id))
        .map_or([0., 0.], |s| [glatt(s.start * 1000.), glatt(s.end * 1000.)])
}

/// Fachdaten zum Fenster `id` im aktuellen Modell.
pub(crate) fn ableiten(doc: &Doc, book: &Book, id: u32) -> R<Fensteranschluss> {
    let b = Basis::read(book.plan(doc, id), id)
        .filter(|b| b.window())
        .ok_or_else(|| format!("Bauteil {id} ist kein Fenster mit Bezugswand."))?;
    aus(&b, &book.spec(&b), book, book.freiraeume.zu(id))
}

fn kante(art: Kantenart, von: [f64; 2], bis: [f64; 2]) -> Kante {
    Kante { art, seite: None, von: von.map(glatt), bis: bis.map(glatt), annahme: false }
}
fn hoehe(art: Hoehenart, mm: f64) -> Hoehe {
    Hoehe { art, mm: glatt(mm), annahme: false }
}

/// Tiefe der fertigen inneren Laibung ab Rohbau. `true`, wenn der Putz für
/// den Rahmen dünner angesetzt ist als in der Wand.
fn innenputz(s: &Spec, fuge: f64) -> (f64, bool) {
    let voll = glatt(s.inside as f64);
    let grenze = fuge + PUTZ_AUF_RAHMEN;
    (voll.min(grenze), voll > grenze)
}

/// Wie [`ableiten`] für einen Entwurf: Aufbau und Freiräume dürfen vom
/// gespeicherten Stand abweichen. Reine Funktion.
pub(crate) fn aus(b: &Basis, s: &Spec, book: &Book, frei: Option<&Freiraum>) -> R<Fensteranschluss> {
    let (item, wand) = bauteile(b).ok_or("Fenster oder Bezugswand fehlt.")?;
    let e = einbau(b.id, b.wall, s, book, frei);
    let rohbau = [glatt(item.a.dist(item.b) * 1000.), glatt(item.height * 1000.)];
    let sohle = glatt(item.sill * 1000.);
    let kasten = book.oeffnungen.zu(b.id).and_then(|a| a.verschattung).and_then(|v| v.kasten);
    let aufsatz = kasten.filter(|k| k.lage == Kastenlage::Aufsatz).map_or(0., |k| glatt(k.hoehe * 1000.));
    let (fs, fo, fu) = (e.fuge_seitlich.mm, e.fuge_oben.mm, e.fuge_unten.mm);
    let stock = [glatt(rohbau[0] - 2. * fs), glatt(rohbau[1] - fo - fu - aufsatz)];
    let aussen_frei = [stock[0] - 2. * e.anschlag_seitlich.mm, stock[1] - e.anschlag_oben.mm];
    if stock.iter().chain(&aussen_frei).any(|v| *v <= 0.) {
        return Err(format!(
            "F-{:02}: Mit diesen Freiräumen bleibt keine Öffnung. Rohbau {} × {} mm, Stock {} × {} mm.",
            b.id,
            zahl(rohbau[0]),
            zahl(rohbau[1]),
            zahl(stock[0]),
            zahl(stock[1])
        ));
    }
    let lage = Lage {
        s,
        e,
        dicke: glatt(wand.thick * 1000.),
        rahmen: [e.einbautiefe.mm, glatt(e.einbautiefe.mm + e.rahmentiefe.mm)],
        sohle,
        decke: glatt(sohle + rohbau[1]),
        sturz: s.opening_lintel(item).map(|v| v.map(f64::from)),
        kasten: kasten.map(|k| (k.lage, k.hoehe * 1000.)),
        aufsatz,
    };
    let schnitt = |anschluss, bezug, laenge, (kanten, hoehen): (Vec<Kante>, Vec<Hoehe>)| Schnitt {
        anschluss,
        stand: stand_fuer(anschluss, b, s, book),
        bezug,
        laenge,
        kanten,
        hoehen,
        befunde: vec![],
    };
    let schnitte = vec![
        schnitt(Anschluss::Fensterbank, Bezug::Fertigfussboden, rohbau[0], lage.sohlbank()),
        schnitt(Anschluss::Laibung, Bezug::Rohbaukante, rohbau[1], (lage.laibung(aufweitung(b, book)), vec![])),
        schnitt(Anschluss::Sturz, Bezug::Fertigfussboden, rohbau[0], lage.sturz()),
    ];
    let mut out = Fensteranschluss {
        fenster: b.id,
        wand: b.wall,
        wanddicke: lage.dicke,
        rohbau,
        stock,
        einbau: e,
        schichten: schichten(s, &e),
        sturz: lage.sturz,
        schnitte,
    };
    befund::ergaenzen(&mut out, b, s, book, frei);
    Ok(out)
}

/// Zwischenwerte für die drei Schnitte.
struct Lage<'a> {
    s: &'a Spec,
    e: Einbau,
    dicke: f64,
    /// Außen- und Innenkante des Rahmens.
    rahmen: [f64; 2],
    /// Rohe Brüstung und Unterkante Sturz über Fertigfußboden.
    sohle: f64,
    decke: f64,
    sturz: Option<[f64; 2]>,
    kasten: Option<(Kastenlage, f64)>,
    aufsatz: f64,
}
impl Lage<'_> {
    fn sohlbank(&self) -> (Vec<Kante>, Vec<Hoehe>) {
        let ([r, f], z) = (self.rahmen, self.sohle);
        let unten = z + self.e.fuge_unten.mm;
        let mut kanten = vec![
            kante(Kantenart::Rohbau, [0., z], [self.dicke, z]),
            kante(Kantenart::Stock, [r, unten], [f, unten]),
            kante(Kantenart::FugeAussen, [r, z], [r, unten]),
            kante(Kantenart::FugeInnen, [f, z], [f, unten]),
        ];
        let mut hoehen = vec![hoehe(Hoehenart::BruestungRoh, z), hoehe(Hoehenart::StockUnten, unten)];
        // Ein bodentiefes Fenster hat keine Fensterbank.
        if z > 0. {
            let (vorn, neigung) = (self.s.projection as f64, (self.s.slope as f64).to_radians().tan());
            let (am_rahmen, innen) = (unten + BANK_AUSSEN, unten + BANK_INNEN);
            let tropf = am_rahmen - (r + vorn) * neigung;
            let innen_vorn = self.dicke + BANK_INNEN_UEBERSTAND;
            for k in [
                kante(Kantenart::BankAussen, [-vorn, tropf], [r, am_rahmen]),
                kante(Kantenart::BankInnen, [f, innen], [innen_vorn, innen]),
            ] {
                kanten.push(Kante { annahme: true, ..k });
            }
            for h in [
                hoehe(Hoehenart::BankAussenAnschluss, am_rahmen),
                hoehe(Hoehenart::BankAussenTropfkante, tropf),
                hoehe(Hoehenart::BankInnen, innen),
            ] {
                hoehen.push(Hoehe { annahme: true, ..h });
            }
        }
        (kanten, hoehen)
    }

    /// Beide Seiten, jeweils ab ihrer eigenen Rohbaukante.
    fn laibung(&self, aufweitung: [f64; 2]) -> Vec<Kante> {
        let ([r, f], fuge) = (self.rahmen, self.e.fuge_seitlich.mm);
        let aussen = fuge + self.e.anschlag_seitlich.mm;
        let (innen, gekuerzt) = innenputz(self.s, fuge);
        let mut kanten = Vec::new();
        for (seite, weit) in [Seite::Links, Seite::Rechts].into_iter().zip(aufweitung) {
            for k in [
                kante(Kantenart::Rohbau, [0., -weit], [self.dicke, 0.]),
                kante(Kantenart::Stock, [r, fuge], [f, fuge]),
                kante(Kantenart::FugeAussen, [r, 0.], [r, fuge]),
                kante(Kantenart::FugeInnen, [f, 0.], [f, fuge]),
                Kante { annahme: weit != 0., ..kante(Kantenart::LaibungAussen, [0., aussen - weit], [r, aussen]) },
                Kante { annahme: gekuerzt, ..kante(Kantenart::LaibungInnen, [f, innen], [self.dicke, innen]) },
            ] {
                kanten.push(Kante { seite: Some(seite), ..k });
            }
        }
        kanten
    }

    fn sturz(&self) -> (Vec<Kante>, Vec<Hoehe>) {
        let ([r, f], z, fuge) = (self.rahmen, self.decke, self.e.fuge_oben.mm);
        let stock = z - fuge - self.aufsatz;
        let aussen = z - fuge - self.e.anschlag_oben.mm;
        let (tiefe, gekuerzt) = innenputz(self.s, fuge);
        let innen = z - tiefe;
        let mut kanten = vec![
            kante(Kantenart::Rohbau, [0., z], [self.dicke, z]),
            kante(Kantenart::Stock, [r, stock], [f, stock]),
            // Mit Aufsatzkasten liegt die Fuge über dem Kasten.
            kante(Kantenart::FugeAussen, [r, z], [r, z - fuge]),
            kante(Kantenart::FugeInnen, [f, z], [f, z - fuge]),
            kante(Kantenart::LaibungAussen, [0., aussen], [r, aussen]),
            Kante { annahme: gekuerzt, ..kante(Kantenart::LaibungInnen, [f, innen], [self.dicke, innen]) },
        ];
        let mut hoehen = vec![
            hoehe(Hoehenart::SturzRoh, z),
            hoehe(Hoehenart::StockOben, stock),
            hoehe(Hoehenart::LaibungAussenOben, aussen),
            Hoehe { annahme: gekuerzt, ..hoehe(Hoehenart::LaibungInnenOben, innen) },
        ];
        if let Some([hoch, _]) = self.sturz {
            let kern = (self.s.outside + self.s.insulation) as f64;
            let ende = kern + self.s.core as f64;
            kanten.push(kante(Kantenart::SturzOben, [kern, z + hoch], [ende, z + hoch]));
            hoehen.push(hoehe(Hoehenart::SturzOben, z + hoch));
        }
        if let Some((lage, hoch)) = self.kasten {
            let unten = match lage {
                Kastenlage::Aufsatz => stock,
                Kastenlage::Vorbau => z - fuge - hoch,
                Kastenlage::Sturz => z,
            };
            hoehen.push(hoehe(Hoehenart::KastenUnten, unten));
            hoehen.push(hoehe(Hoehenart::KastenOben, unten + hoch));
        }
        (kanten, hoehen)
    }
}
