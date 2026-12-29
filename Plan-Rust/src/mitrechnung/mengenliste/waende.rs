//! Wandschichten, Öffnungen und der Umbau an Wänden. Die Schichten stammen aus
//! [`crate::schichten`], die Schlüssel aus den Einzelpreisen (MEN-01).
use super::{zahl, Einheit::*, Einzel, Posten, Stufen, Umgebung, Zustand};
use crate::{
    detail::{Book, Spec},
    kern::{Doc, Item, Kind},
    kosten,
    tuer::Angabenart,
};
use std::collections::{BTreeMap, BTreeSet};

/// Bauteilart zu einer Schichtbezeichnung aus dem Wandaufbau.
fn schichtart(stoff: &str) -> &'static str {
    match stoff {
        "Innenputz" => "wand/innenputz",
        "Außenputz" | "Deckenrandputz" | "Dachrandputz" => "wand/aussenputz",
        "Sockelputz" => "wand/sockelputz",
        "Perimeterdämmung" => "wand/perimeterdaemmung",
        "Mineralwolle" | "Holzfaser" => "wand/daemmung",
        "Plattenrand" | "Dachrand" => "decke/rand",
        "Randbohle" => "decke/randbohle",
        "Sturzbereich (Entwurf)" => "wand/sturz",
        "Ungeschichtet" => "wand/ungeschichtet",
        "Trennwandglas" => "wand/glastrennwand",
        "Trennwandprofil" => "wand/glasprofil",
        s if s.contains(" · ") => "wand/randdaemmung",
        _ => "wand/kern",
    }
}
/// Eigentlicher Baustoff. Lageangaben wie „Rand · “ gehören nicht dazu.
fn baustoff(stoff: &str) -> &str {
    match stoff {
        "Plattenrand" | "Dachrand" => "Stahlbeton",
        "Deckenrandputz" | "Dachrandputz" => "Außenputz",
        "Trennwandglas" => "Glas",
        "Trennwandprofil" => "Pfosten und Riegel",
        s => s.rsplit(" · ").next().unwrap_or(s),
    }
}

/// Widerstandsdauer in einer Klasse wie „EI2 60-C5“ oder „REI 120“.
pub(crate) fn klassenzahl(wert: &str) -> Option<&str> {
    wert.split(|c: char| !c.is_ascii_digit()).find(|t| t.len() > 1)
}

/// Eine Wand mit Dämmung trennt innen und außen.
fn aussenwand(book: &Book, w: &Item) -> bool {
    let mm = (w.thick * 1000.) as f32;
    let s = book.walls.get(&w.id).cloned().unwrap_or_else(|| Spec::for_wall(mm));
    book.glaswaende.zu(w.id).is_none() && (s.total() - mm).abs() < 0.05 && s.insulation > 0.
}

/// KOS-03 · Wände mit einer Dämmung im Aufbau.
pub(super) fn gedaemmte(plan: &Doc, book: &Book) -> BTreeSet<u32> {
    let daemmung = |s: &str| matches!(schichtart(s), "wand/daemmung" | "wand/perimeterdaemmung");
    let l = crate::schichten::mengen(plan, book).into_iter();
    l.filter(|m| !m.edge_band && daemmung(m.material)).map(|m| m.wall).collect()
}

pub(super) fn schichten(u: &Umgebung) -> Vec<Posten> {
    let plan = u.plan();
    let mut loecher = BTreeMap::<u32, Vec<(u32, f64)>>::new();
    for v in plan.items.iter().filter(|v| v.kind.is_opening()) {
        loecher.entry(v.host).or_default().push((v.id, v.a.dist(v.b) * v.height));
    }
    let mut gesehen = BTreeMap::new();
    // BIM-40: Die gemeinsame Haustrennwand zählt nur beim ersten Haus.
    let fremd = crate::hausgruppe::fremde_waende(u.doc, u.book);
    crate::schichten::mengen(plan, u.book)
        .into_iter()
        .filter(|m| !fremd.contains(&m.wall))
        .map(|m| {
            let schluessel = kosten::schichtschluessel(u.book, &m, &mut gesehen);
            let oeffnungen =
                if m.edge_band { Vec::new() } else { loecher.get(&m.wall).cloned().unwrap_or_default() };
            let art = schichtart(m.material);
            let mut weg = format!("{} m² × {} mm", zahl(m.area, 3), zahl(m.mm, 0));
            if m.geformt {
                // BIM-48: Bei Neigung und Enddicke ist die Fläche nicht Volumen durch Dicke.
                weg.push_str(&format!(" nach der Wandform, {} m³", zahl(m.volume, 3)));
            }
            if !oeffnungen.is_empty() {
                let weg_f: f64 = oeffnungen.iter().map(|o| o.1).sum();
                weg.push_str(&format!(", {} m² Öffnungen abgezogen, Laibungen enthalten", zahl(weg_f, 3)));
            }
            if !m.confirmed {
                weg.push_str(", Aufbau ist eine Vorlage");
            }
            let wand = u.kennung(&format!("item/{}", m.wall));
            let raum = matches!(art, "wand/kern" | "wand/ungeschichtet" | "wand/sturz" | "decke/rand" | "decke/randbohle");
            let menge = if raum { (m.volume, Kubikmeter) } else { (m.area, Quadratmeter) };
            let auch = if raum { (m.area, Quadratmeter) } else { (m.volume, Kubikmeter) };
            let mut p = Posten::neu(wand, u.ix, art, format!("Wand {} · {}", m.wall, m.material), menge)
                .am(m.wall)
                .aus(baustoff(m.material))
                .dick(m.mm / 1000.)
                .auch(auch.0, auch.1)
                .weil(weg);
            p.einzel = Some(Einzel {
                schluessel,
                basis: m.volume,
                einheit: Kubikmeter,
                oeffnungen,
                tiefe: m.mm / 1000.,
            });
            if art == "wand/glasprofil" {
                // BIM-39: Profile kosten nach Länge.
                let w = plan.items.iter().find(|w| w.id == m.wall);
                if let Some(q) = w.and_then(|w| crate::glaswand::raster(plan, u.book, w)).map(|r| r.mengen()) {
                    p = p.auch(q.pfosten + q.riegel, Meter);
                }
            }
            p
        })
        .collect()
}

/// Fenster, Türen, Verschattung, Leuchten und Luftauslässe aus dem Grundriss.
pub(super) fn objekte(u: &Umgebung) -> Vec<Posten> {
    let plan = u.plan();
    let mut out = Vec::new();
    let fremd = crate::hausgruppe::fremde_waende(u.doc, u.book);
    for v in plan.items.iter().filter(|v| !(v.kind.is_opening() && fremd.contains(&v.host))) {
        let wand = || plan.items.iter().find(|w| w.id == v.host);
        let bauart = u.book.oeffnungen.zu(v.id);
        // Diese Türen haben andere Preise als eine übliche Innentür.
        let schutz = bauart.and_then(|a| {
            let schutz = [Angabenart::Feuerschutz, Angabenart::Rauchschutz];
            schutz.iter().find_map(|art| a.tuer.angaben.get(art))
        });
        let (art, name) = match v.kind {
            Kind::Window => ("oeffnung/fenster", "Fenster"),
            Kind::Door if schutz.is_some() => ("oeffnung/schutztuer", "Tür mit Feuer- oder Rauchschutz"),
            Kind::Door if bauart.is_some_and(crate::tuer::glasblatt) => ("oeffnung/glastuer", "Glastür"),
            Kind::Door if wand().is_some_and(|w| aussenwand(u.book, w)) => ("oeffnung/aussentuer", "Außentür"),
            Kind::Door => ("oeffnung/innentuer", "Innentür"),
            Kind::Light => ("technik/leuchte", "Leuchte"),
            Kind::Air => ("technik/luftauslass", "Luftauslass"),
            _ => continue,
        };
        let kennung = u.kennung(&format!("item/{}", v.id));
        let mut p = Posten::neu(kennung.clone(), u.ix, art, format!("{name} {}", v.id), (1., Stueck)).am(v.id);
        if v.kind.is_opening() {
            let (b, h) = (v.a.dist(v.b), v.height);
            p.bezeichnung = format!("{name} {} · {} × {} m", v.id, zahl(b, 2), zahl(h, 2));
            p.herleitung = format!("Rohbaumaß {} × {} m = {} m²", zahl(b, 3), zahl(h, 3), zahl(b * h, 3));
            p.einzel = Some(Einzel {
                schluessel: kosten::oeffnungsschluessel(u.book, v.id),
                basis: 1.,
                einheit: Stueck,
                oeffnungen: Vec::new(),
                tiefe: 0.,
            });
            p = p.auch(b * h, Quadratmeter);
            if let Some(a) = bauart {
                let mut titel = crate::oeffnung::vorlage(&a.vorlage).map_or_else(|| a.vorlage.clone(), |x| x.titel.into());
                if let Some(s) = schutz {
                    titel.push_str(&format!(" · {}", s.wert));
                    // KOS-03: Brandschutztüren kosten je Breite.
                    if matches!(klassenzahl(&s.wert), Some("60" | "120")) {
                        p = p.dick(b);
                    }
                }
                p.baustoff = Some(titel);
                if let Some(s) = a.verschattung {
                    out.push(
                        Posten::neu(
                            format!("{kennung}/verschattung"),
                            u.ix,
                            "oeffnung/verschattung",
                            format!("Verschattung an {name} {}", v.id),
                            (1., Stueck),
                        )
                        .am(v.id)
                        .aus(s.text())
                        .auch(b * h, Quadratmeter)
                        .weil("Bezogen auf das Rohbaumaß der Öffnung"),
                    );
                }
            }
        }
        out.push(p);
    }
    out
}

/// Rückbau und geschlossene Öffnungen aus dem Vergleich mit dem Bestand.
pub(super) fn umbau(book: &Book, s: &Stufen) -> Vec<Posten> {
    let mut out = Vec::new();
    for e in &s.rueckbau {
        let wand = e.ausschnitt || e.art == Kind::Wall;
        let (art, menge) = match e.art {
            _ if wand => ("rueckbau/wand", (e.volumen, Kubikmeter)),
            Kind::Window => ("rueckbau/fenster", (1., Stueck)),
            Kind::Door => ("rueckbau/tuer", (1., Stueck)),
            _ => ("rueckbau/technik", (1., Stueck)),
        };
        let mut p = Posten::neu(format!("{}/rueckbau", e.kennung), e.ix, art, format!("{} · Rückbau", e.bezeichnung), menge)
            .weil(if wand { "Wandachse × Höhe × Dicke, ohne vorhandene Öffnungen" } else { "" });
        p.zustand = Zustand::Rueckbau;
        if wand {
            p = p.dick(e.dicke);
            p.einzel = Some(Einzel {
                schluessel: kosten::rueckbauschluessel(&e.kennung, e.id),
                basis: e.volumen,
                einheit: Kubikmeter,
                oeffnungen: Vec::new(),
                tiefe: 0.,
            });
        }
        // Eine entfallene Wand gibt es im Entwurf nicht mehr.
        if e.ausschnitt {
            p = p.am(e.id);
        }
        out.push(p);
    }
    for e in &s.schliessungen {
        let stoff = book.walls.get(&e.id).map_or("Mauerwerk", Spec::core_name);
        out.push(
            Posten::neu(
                format!("{}/schliessung", e.kennung),
                e.ix,
                "wand/schliessung",
                format!("Wand {} · alte Öffnung schließen", e.id),
                (e.volumen, Kubikmeter),
            )
            .am(e.id)
            .aus(stoff)
            .dick(e.dicke)
            .weil("Alte Öffnung × Wanddicke auf der Wandachse"),
        );
    }
    out
}
