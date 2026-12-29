//! Bauteile mit ihren Mengen aus der Mengenliste (KOS-02). Türen und Fenster
//! haben eigene Listen und fehlen hier, ihre Verschattung steht dabei.
use super::grundlage::plan;
use super::{Abzug, Art, Bezug, Menge, Spalte, Vorgang, Zeile};
use crate::ausbau::Ort;
use crate::brandschutz::formen;
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::mitrechnung::mengenliste::{zahl, Einheit, Posten, Speicher, Zustand};
use crate::mitrechnung::Abbruch;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn zeilen(doc: &Doc, book: &Book) -> Vec<Zeile> {
    let liste = Speicher::default().liste(doc, book, &Abbruch::default()).unwrap_or_default();
    aus(doc, book, liste)
}

fn eigene_liste(p: &Posten) -> bool {
    matches!(p.art.as_str(), "rueckbau/tuer" | "rueckbau/fenster")
        || (p.gruppe() == "oeffnung" && p.art != "oeffnung/verschattung")
}

/// Übersetzt schon gerechnete Posten.
pub(super) fn aus(doc: &Doc, book: &Book, liste: Vec<Posten>) -> Vec<Zeile> {
    let bestand = !book.phases.is_empty();
    let stamm = |p: &Posten| p.kennung.trim_end_matches("/rueckbau").to_owned();
    let rueck: BTreeSet<String> =
        liste.iter().filter(|p| p.zustand == Zustand::Rueckbau).map(&stamm).collect();
    let neu: BTreeSet<String> = liste.iter().filter(|p| p.zustand == Zustand::Neubau).map(&stamm).collect();
    let umrisse = Umrisse::lesen(doc, book);
    let mut gezaehlt = BTreeMap::<(String, String), usize>::new();
    let mut out = Vec::new();
    for p in liste.into_iter().filter(|p| !eigene_liste(p)) {
        let mut z = Zeile::neu(Art::Bauteil, Some(p.geschoss), &p.kennung);
        // Gleiche Schichten eines Bauteils unterscheidet eine laufende Nummer.
        let nr = gezaehlt.entry((p.kennung.clone(), p.art.clone())).or_default();
        *nr += 1;
        z.teil = if *nr == 1 { p.art.clone() } else { format!("{}#{nr}", p.art) };
        z.titel = p.bezeichnung.clone();
        z.objekt = p.objekt;
        z.zustand = p.zustand;
        let doppelt = rueck.contains(&stamm(&p)) && neu.contains(&stamm(&p));
        z.vorgang = match p.zustand {
            _ if !bestand => Vorgang::Keiner,
            Zustand::Bestand => Vorgang::Bleibt,
            Zustand::Ungeklaert => Vorgang::Offen,
            _ if doppelt => Vorgang::Geaendert,
            Zustand::Neubau => Vorgang::Neu,
            Zustand::Rueckbau => Vorgang::Entfaellt,
        };
        z.bezug = umrisse.zu(doc, book, &p);
        z.setzen(Spalte::Bezeichnung, &p.bezeichnung);
        z.setzen(Spalte::Bauteilart, bauteilart(&p));
        z.setzen(Spalte::Baustoff, p.baustoff.clone().unwrap_or_default());
        if let Some(d) = p.dicke {
            z.mengen.insert(Spalte::Dicke, Menge::neu(d, Einheit::Meter, "Schicht- oder Bauteildicke"));
        }
        z.mengen.insert(Spalte::Menge, menge(doc, book, &p));
        let sonst = p.weitere.iter().filter(|_| p.offen.is_none());
        let sonst: Vec<String> = sonst.map(|(e, v)| format!("{} {}", zahl(*v, 3), e.kurz())).collect();
        z.setzen(Spalte::Weitere, sonst.join(" · "));
        out.push(z);
    }
    out
}

fn menge(doc: &Doc, book: &Book, p: &Posten) -> Menge {
    if let Some(grund) = &p.offen {
        return Menge::fehlt(p.einheit, grund.clone());
    }
    let mut m = Menge::neu(p.menge, p.einheit, &p.herleitung);
    // Die Öffnungen gehören zur Abrechnungsmenge am einzelnen Bauteil. Sie
    // stehen in m² und bleiben auch bei Mengen in m³ lesbar.
    let Some(e) = p.einzel.as_ref().filter(|e| !e.oeffnungen.is_empty()) else { return m };
    let faktor = match p.einheit {
        Einheit::Quadratmeter => 1.,
        Einheit::Kubikmeter if e.tiefe > 0. => e.tiefe,
        _ => return m,
    };
    let d = plan(doc, book, p.geschoss);
    let name = |id: u32| {
        d.items.iter().find(|i| i.id == id).map_or_else(|| format!("Öffnung {id}"), crate::oeffnung::kennung)
    };
    m.abzuege = e
        .oeffnungen
        .iter()
        .map(|&(id, f)| Abzug { text: format!("{} {} m²", name(id), zahl(f, 3)), wert: f * faktor, objekt: Some(id) })
        .collect();
    m
}

fn bauteilart(p: &Posten) -> String {
    let name = match p.gruppe() {
        "wand" => "Wand",
        "decke" => "Decke",
        "boden" => "Fußboden",
        "ausbau" => "Ausbau",
        "dach" => "Dach",
        "gruendung" => "Gründung",
        "treppe" => "Treppe",
        "schacht" => "Schacht",
        "fassade" => "Fassade",
        "balkon" => "Balkon",
        "vorbau" => "Vorbau",
        "halle" => "Halle",
        "technik" => "Technik",
        "moebel" => "Möbel",
        "oeffnung" => "Verschattung",
        "rueckbau" => "Rückbau",
        anderes => {
            let mut c = anderes.chars();
            return c.next().map_or_else(String::new, |a| a.to_uppercase().chain(c).collect());
        }
    };
    name.into()
}

/// Umrisse der Bauteile, die kein Objekt im Grundriss sind.
pub(crate) struct Umrisse(BTreeMap<String, Vec<Pt>>);
impl Umrisse {
    pub(crate) fn lesen(doc: &Doc, book: &Book) -> Self {
        let mut m = BTreeMap::new();
        let mut raeume = BTreeMap::new();
        for a in book.ausbau.liste.values() {
            let punkte = match &a.ort {
                Ort::Bereich { kontur } => Some(kontur.clone()),
                Ort::Raum { punkt } => {
                    let hier = raeume.entry(a.ebene).or_insert_with(|| {
                        if a.ebene < super::grundlage::ebenen(book) {
                            crate::raeume::im_modell(plan(doc, book, a.ebene), book)
                        } else {
                            Vec::new()
                        }
                    });
                    let im = |r: &&crate::raeume::Raum| formen::enthaelt(&formen::aus(&r.punkte), *punkt);
                    hier.iter().find(im).map(|r| r.punkte.clone())
                }
            };
            m.extend(punkte.map(|p| (format!("ausbau/{}", a.name()), p)));
        }
        for p in &book.volumes.furniture {
            m.insert(format!("moebel/{}", p.id), p.umriss().to_vec());
        }
        for d in book.decken.liste.values() {
            m.insert(format!("decke/{}", d.id), d.kontur.clone());
        }
        for b in book.balkone.liste.values() {
            m.insert(format!("balkon/{}", b.id), b.angabe.umriss.clone());
        }
        for (ix, l) in book.house.iter().flat_map(|h| h.levels.iter().enumerate()) {
            for rolle in ["slab", "floor"] {
                m.insert(book.identity.key(&format!("{rolle}/{ix}")), l.plate.outline.clone());
            }
        }
        if let Some(h) = &book.house {
            m.insert(book.identity.key("roof-slab"), h.roof.outline.clone());
        }
        Self(m)
    }
    pub(crate) fn zu(&self, doc: &Doc, book: &Book, p: &Posten) -> Bezug {
        let d = plan(doc, book, p.geschoss);
        if let Some(i) = p.objekt.and_then(|id| d.items.iter().find(|i| i.id == id)) {
            return Bezug::Strecke(i.a, i.b);
        }
        let alt = p.kennung.strip_suffix("/rueckbau").and_then(|k| crate::phasen::vergleich::alte_wand(book, k));
        if let Some((a, b)) = alt {
            return Bezug::Strecke(a, b);
        }
        self.0.get(&p.kennung).filter(|k| k.len() > 2).map_or(Bezug::Keiner, |k| Bezug::Flaeche(k.clone()))
    }
}
