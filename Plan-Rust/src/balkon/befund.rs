//! Offene Punkte je Balkon. Geprüft wird die Lage im Modell und ob Angaben
//! fehlen, keine Norm und kein Nachweis.
use super::anschluss::{belegte_laenge, strecken, Strecke};
use super::koerper::Koerper;
use super::*;
use crate::kern::{Doc, Item};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Thema {
    /// Eine Angabe fehlt.
    Offen,
    /// Lage zu Wand, Platte oder Nachbarbalkon.
    Lage,
    /// Anschluss an die Rohdecke.
    Decke,
    Zugang,
    Wasser,
    Stuetze,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub balkon: Kennung,
    pub thema: Thema,
    pub text: String,
}

/// Namen aller Angaben, die noch fehlen.
pub(super) fn offene(a: &Angabe) -> Vec<&'static str> {
    let mut out = Vec::new();
    let mut wenn = |fehlt: bool, was| {
        if fehlt {
            out.push(was)
        }
    };
    let ohne_dicke = |l: &Option<Lage>| matches!(l, Some(Lage::Schicht { dicke: None, .. }));
    wenn(a.gefaelle.is_none(), "Gefälle");
    wenn(a.abdichtung.is_none(), "Abdichtung");
    wenn(ohne_dicke(&a.abdichtung), "Dicke der Abdichtung");
    wenn(a.belag.is_none(), "Belag");
    wenn(ohne_dicke(&a.belag), "Dicke des Belags");
    wenn(a.gelaender.is_none(), "Geländer");
    wenn(a.entwaesserung.is_none(), "Entwässerung");
    wenn(a.lagerung.is_none(), "Lagerung");
    wenn(a.lagerung == Some(Lagerung::Auskragend) && a.trennung.is_none(), "thermische Trennung");
    match &a.lasten {
        None => wenn(true, "Lasten"),
        Some(l) => {
            wenn(l.nutzlast.is_none(), "Nutzlast");
            wenn(l.ausbaulast.is_none(), "Ausbaulast");
            wenn(l.holmlast.is_none() && a.gelaender.as_ref().is_some_and(|g| g.hoehe().is_some()), "Holmlast");
        }
    }
    out
}

/// Tür oder bodentiefes Fenster, das ganz an diesem Anschluss liegt.
fn zugang(plan: &Doc, s: &Strecke) -> bool {
    let Some(w) = plan.items.iter().find(|i| i.id == s.wand) else { return false };
    let u = (w.b - w.a) * w.a.dist(w.b).max(EPS).recip();
    let lage = |p: Pt| (p.x - w.a.x) * u.x + (p.y - w.a.y) * u.y;
    let passt = |o: &&Item| {
        let (p, q) = (lage(o.a), lage(o.b));
        o.kind.is_opening() && o.host == w.id && o.sill < 0.05 && p.min(q) > s.x[0] - 0.01 && p.max(q) < s.x[1] + 0.01
    };
    plan.items.iter().any(|o| passt(&o))
}

fn pruefen(doc: &Doc, book: &Book, h: &Hoehen, b: &Balkon) -> Vec<(Thema, String)> {
    let a = &b.angabe;
    let mut out = Vec::new();
    let offen = offene(a);
    if !offen.is_empty() {
        out.push((Thema::Offen, format!("Angaben offen: {}", offen.join(", "))));
    }
    let an = strecken(doc, book, a);
    if an.is_empty() {
        out.push((Thema::Lage, "Der Umriss liegt an keiner Wand des Geschosses".into()));
    } else {
        let plan = book.house.as_ref().map_or(doc, |x| x.doc(doc, a.ebene));
        if !an.iter().any(|s| zugang(plan, s)) {
            out.push((Thema::Zugang, "Keine Tür und kein bodentiefes Fenster führt hinaus".into()));
        }
    }
    if let Some(x) = &book.house {
        let platte = &x.levels[a.ebene].plate;
        if crate::teilgeschoss::schnittflaeche(&a.umriss, &platte.outline) > EPS_FLAECHE {
            out.push((Thema::Lage, "Der Umriss überschneidet die Geschossplatte".into()));
        }
        if a.lagerung == Some(Lagerung::Auskragend) && !an.is_empty() {
            if platte.holz.is_some() {
                out.push((Thema::Decke, "Der Anschluss an die Holzbalkendecke ist offen".into()));
            } else if an.iter().all(|s| s.ueberdeckung(book, a, h).is_none()) {
                out.push((Thema::Decke, "Balkonplatte und Rohdecke liegen nicht auf gleicher Höhe".into()));
            } else if an.iter().all(|s| s.vor_kern.is_none()) {
                out.push((Thema::Decke, "Der Wandaufbau am Anschluss ist unbekannt oder die Außenseite liegt innen".into()));
            }
        }
    }
    for x in book.balkone.auf(a.ebene).filter(|x| x.id != b.id) {
        if crate::teilgeschoss::schnittflaeche(&a.umriss, &x.angabe.umriss) > EPS_FLAECHE {
            out.push((Thema::Lage, format!("Überschneidet {}", x.kennung().text())));
        }
    }
    if let Some(g) = a.gefaelle.filter(|g| g.prozent > 0.) {
        let (p, q) = a.kante(g.nach);
        if belegte_laenge(&an, g.nach) > p.dist(q) * 0.5 {
            out.push((Thema::Wasser, "Das Gefälle führt zur Wand".into()));
        }
    }
    if a.lagerung == Some(Lagerung::Stuetzen) {
        let unten = a.platte(h).1.z(Pt::default());
        let traegt = book.tragwerk.stuetzen.values().any(|s| {
            let (fuss, _) = s.z(h);
            fuss < unten && crate::teilgeschoss::innen(&a.umriss, s.fuss) && s.ebene <= a.ebene && s.ebene + 1 >= a.ebene
        });
        if !traegt {
            out.push((Thema::Stuetze, "Unter der Platte steht keine Stütze".into()));
        }
    }
    out
}

/// Alle offenen Punkte in der Reihenfolge der Kennungen.
pub(crate) fn befunde(doc: &Doc, book: &Book) -> Vec<Befund> {
    let h = Hoehen::aus(book);
    let mut out = Vec::new();
    for b in book.balkone.liste.values().filter(|b| b.angabe.ebene < h.anzahl()) {
        out.extend(pruefen(doc, book, &h, b).into_iter().map(|(thema, text)| Befund { balkon: b.kennung(), thema, text }));
    }
    out
}

/// Maße und abgeleitete Werte als Text, für Spalte, Vorschau und Agent.
pub(crate) fn werte(doc: &Doc, book: &Book, b: &Balkon) -> Vec<(&'static str, String)> {
    let h = Hoehen::aus(book);
    let a = &b.angabe;
    let an = strecken(doc, book, a);
    let m = |v: f64, n: usize| format!("{} m", zahl(v, n).replace('-', "−"));
    let mut out = vec![
        ("Art", a.art.titel().to_owned()),
        ("Ebene", crate::erschliessung::geschoss(book, a.ebene)),
        ("Fläche", format!("{} m²", zahl(a.flaeche(), 2))),
        ("Oberkante zum Fußboden", m(a.oberkante, 3)),
        ("Betonplatte", format!("{} · {} m³", m(a.dicke, 3), zahl(a.schichten(&h)[0].volumen(), 3))),
    ];
    if let Some(g) = a.gefaelle {
        out.push((
            "Gefälle",
            format!("{} % nach {}, an der tiefsten Stelle {}", zahl(g.prozent, 2), a.kantenname(g.nach), m(a.absenkung(), 3)),
        ));
    }
    for (name, lage) in [("Abdichtung", &a.abdichtung), ("Belag", &a.belag)] {
        match lage {
            None => {}
            Some(Lage::Keine) => out.push((name, "nicht vorgesehen".into())),
            Some(Lage::Schicht { stoff, dicke: Some(d) }) => {
                out.push((name, format!("{stoff}, {} mm", zahl(d * 1000., 1))))
            }
            Some(Lage::Schicht { stoff, dicke: None }) => out.push((name, format!("{stoff}, Dicke offen"))),
        }
    }
    match &a.gelaender {
        None => {}
        Some(Gelaender::Keins) => out.push(("Geländer", "nicht vorgesehen".into())),
        Some(Gelaender::Gelaender { hoehe, .. }) => {
            let l = a.gelaenderlaenge(&an);
            out.push(("Geländer", format!("{} hoch, {} lang", m(*hoehe, 2), m(l, 2))));
        }
    }
    out.push(("Wandanschluss", m(a.anschlusslaenge(&an), 2)));
    if let Some(l) = a.lagerung {
        out.push(("Lagerung", l.titel().into()));
    }
    let beton: f64 = an.iter().flat_map(|s| s.koerper(book, a, &h)).filter(|k| k.teil == Teil::Anschluss).map(|k| Koerper::volumen(&k)).sum();
    if beton > 0. {
        out.push(("Beton im Anschluss", format!("{} m³", zahl(beton, 4))));
    }
    if let Some(t) = a.trennung {
        out.push(("Thermische Trennung", format!("{} mm", zahl(t * 1000., 0))));
    }
    if let Some(e) = &a.entwaesserung {
        let ziel = if e.ziel.trim().is_empty() { String::new() } else { format!(", {}", e.ziel.trim()) };
        out.push(("Entwässerung", format!("{}{ziel}", e.weg.titel())));
    }
    if let Some(l) = &a.lasten {
        out.push(("Lasten", format!("{} ({} · {})", super::mengen::lasttext(l).join(", "), l.quelle, l.stand)));
    }
    out
}
