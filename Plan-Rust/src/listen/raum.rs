//! Raumbuch: Flächen, Höhe, Inhalt, Wandflächen, Beläge und Ausstattung je
//! Raum. Maße gelten zwischen den Wandkanten aus dem Grundriss.
use super::grundlage::{ebenen, plan, Paar, Raumbild, Stand};
use super::{Abzug, Art, Bezug, Menge, Spalte, Vorgang, Zeile};
use crate::ausbau::{geometrie, Art as Ausbauart, Ausbau, Ort};
use crate::brandschutz::formen;
use crate::einheiten::rechnung::Raumhoehen;
use crate::kern::Kind;
use crate::mitrechnung::mengenliste::{zahl, Einheit, Zustand};
use crate::oeffnung::kennung;
use crate::teilgeschoss::Art as Bereichsart;
use std::collections::BTreeMap;

/// Kleinere Überdeckungen sind Rundung, in m².
const SPLITTER: f64 = 1e-3;

/// Ausbau und Höhen eines Geschosses.
struct Ebene {
    lagen: Vec<(u32, Result<geometrie::Lage, String>)>,
    hoehen: geometrie::Hoehen,
}

pub(super) fn zeilen(s: &Stand) -> Vec<Zeile> {
    let hoehen = Raumhoehen::neu(s.book);
    let ausbau: Vec<Ebene> = (0..ebenen(s.book))
        .map(|ix| Ebene {
            lagen: geometrie::ebene(s.doc, s.book, ix),
            hoehen: geometrie::hoehen(s.doc, s.book, ix),
        })
        .collect();
    let mut typen = BTreeMap::new();
    for v in crate::raumtypen::raumvorkommen(s.doc, s.book) {
        for (key, _) in &v.raeume {
            let anders = if v.abweichend { " (angepasst)" } else { "" };
            typen.insert(key.clone(), format!("{} · {}{anders}", v.typname, v.name));
        }
    }
    let mut out = Vec::new();
    for (r, paar) in s.raeume.iter().zip(&s.paare) {
        let ix = r.ix.unwrap_or(0);
        let mut z = grund(r);
        (z.zustand, z.vorgang) = match (s.vergleich.is_some(), paar) {
            (false, _) => (Zustand::Neubau, Vorgang::Keiner),
            (true, Paar::Gleich(_)) => (Zustand::Bestand, Vorgang::Bleibt),
            (true, Paar::Anders(_)) => (Zustand::Neubau, Vorgang::Geaendert),
            (true, Paar::Keins) => (Zustand::Neubau, Vorgang::Neu),
        };
        if let Some(t) = typen.get(&r.schluessel) {
            z.setzen(Spalte::Raumtyp, t.clone());
        }
        let einheit = s.book.einheiten.einheit_von(&r.schluessel).and_then(|id| s.book.einheiten.liste.get(&id));
        z.setzen(Spalte::Einheit, einheit.map_or_else(String::new, |e| e.titel()));
        let netto = nettoflaeche(s, r, ix);
        let licht = hoehe(s, r, ix, &ausbau[ix], &hoehen);
        inhalt(&mut z, r, &netto, licht);
        z.mengen.insert(Spalte::Flaeche, netto);
        belaege(s, r, ix, &mut z);
        ausstattung(s, r, ix, &mut z);
        out.push(z);
    }
    for (r, paar) in s.alte.iter().zip(&s.paare_alt) {
        let vorgang = match paar {
            Paar::Gleich(_) => continue,
            Paar::Anders(_) => Vorgang::Geaendert,
            Paar::Keins => Vorgang::Entfaellt,
        };
        let mut z = grund(r);
        (z.zustand, z.vorgang) = (Zustand::Rueckbau, vorgang);
        z.mengen.insert(Spalte::Flaeche, Menge::neu(r.raum.flaeche, Einheit::Quadratmeter, "Fläche zwischen den Wänden im Bestand"));
        let grund = "Der festgehaltene Bestand enthält keine Raumhöhe.";
        z.mengen.insert(Spalte::Hoehe, Menge::fehlt(Einheit::Meter, grund));
        z.mengen.insert(Spalte::Volumen, Menge::fehlt(Einheit::Kubikmeter, grund));
        z.mengen.insert(Spalte::Wandflaeche, Menge::fehlt(Einheit::Quadratmeter, grund));
        out.push(z);
    }
    out
}

/// Angaben, die Entwurf und Bestand gemeinsam haben.
fn grund(r: &Raumbild) -> Zeile {
    let mut z = Zeile::neu(Art::Raum, r.ix, &r.schluessel);
    z.bezug = Bezug::Flaeche(r.raum.punkte.clone());
    if let Some(i) = &r.info {
        z.nummer = i.number.clone();
        z.titel = i.name.clone();
        z.setzen(Spalte::Nutzung, &i.usage);
        z.setzen(Spalte::Boden, &i.finish);
        if i.target > 0. {
            z.mengen.insert(Spalte::Soll, Menge::neu(i.target, Einheit::Quadratmeter, "Sollfläche aus dem Raumbuch"));
        }
    }
    if !r.raum.innen {
        z.hinweise.push("Die Innenkanten schließen sich nicht. Maße gelten bis zu den Wandachsen.".into());
    }
    let umfang = r.raum.umfang();
    z.mengen.insert(Spalte::Umfang, Menge::neu(umfang, Einheit::Meter, "Summe der Raumkanten, Türen nicht abgezogen"));
    for (spalte, kind) in [(Spalte::Tueren, Kind::Door), (Spalte::Fenster, Kind::Window)] {
        let hier: Vec<_> = r.oeffnungen.iter().filter(|o| o.item.kind == kind).collect();
        let namen: Vec<String> = hier.iter().map(|o| kennung(&o.item)).collect();
        z.mengen.insert(spalte, Menge::neu(hier.len() as f64, Einheit::Stueck, namen.join(", ")));
    }
    z
}

/// Boden, den es wirklich gibt: ohne Treppenöffnung, Luftraum und Schacht.
fn nettoflaeche(s: &Stand, r: &Raumbild, ix: usize) -> Menge {
    let mut abzuege = Vec::new();
    for loch in s.book.house.iter().flat_map(|h| h.loecher(ix)) {
        let f = crate::mengen::room_cut(&r.raum.punkte, loch);
        if f > 1e-9 {
            abzuege.push(Abzug { text: "Treppenöffnung".into(), wert: f, objekt: None });
        }
    }
    let f = s.book.teilebenen.abzug(ix, &r.raum.punkte);
    if f > 1e-9 {
        abzuege.push(Abzug { text: "Luftraum, Rücksprung oder Schacht".into(), wert: f, objekt: None });
    }
    Menge::mit_abzug(r.raum.flaeche, abzuege, Einheit::Quadratmeter, "Fläche zwischen den Wänden")
}

/// Bauteile des Ausbaus im Raum, je mit ihrem Anteil an der Raumfläche.
fn im_raum<'a>(s: &'a Stand, r: &'a Raumbild, ix: usize) -> impl Iterator<Item = (&'a Ausbau, f64)> {
    let ganz = formen::flaeche(&r.form);
    s.book.ausbau.auf_ebene(ix).filter_map(move |a| {
        let f = match &a.ort {
            Ort::Raum { punkt } => {
                if formen::enthaelt(&r.form, *punkt) {
                    ganz
                } else {
                    0.
                }
            }
            Ort::Bereich { kontur } => formen::flaeche(&formen::schnitt(&formen::aus(kontur), &r.form)),
        };
        (f > SPLITTER).then_some((a, f))
    })
}

/// Lichte Höhe über Fertigfußboden und das Maß, um das der Boden vom
/// Geschossboden abweicht.
fn hoehe(s: &Stand, r: &Raumbild, ix: usize, e: &Ebene, dach: &Raumhoehen) -> Result<(f64, f64), String> {
    if !r.raum.innen {
        return Err("Die Innenkanten des Raums schließen sich nicht.".into());
    }
    let trifft = |k: &[crate::kern::Pt]| formen::flaeche(&formen::schnitt(&formen::aus(k), &r.form)) > SPLITTER;
    if let Some(t) = s.book.teilebenen.teile_auf(ix).find(|t| trifft(&t.kontur)) {
        return Err(format!("{} liegt im Raum. Dort gilt eine andere Höhe.", t.titel()));
    }
    // Ein Loch in der Decke darüber.
    let oben = |b: &&crate::teilgeschoss::Bereich| {
        b.offen_auf(ix + 1) && matches!(b.art, Bereichsart::Luftraum | Bereichsart::Ruecksprung) && trifft(&b.kontur)
    };
    if let Some(b) = s.book.teilebenen.bereiche.values().find(oben) {
        return Err(format!("{} öffnet die Decke über dem Raum.", b.oeffnung()));
    }
    let ganz = formen::flaeche(&r.form);
    for (a, f) in im_raum(s, r, ix).filter(|(a, _)| !a.art().an_wand()) {
        if f < ganz - SPLITTER {
            return Err(format!("{} gilt nur für einen Teil des Raums.", a.name()));
        }
        if let Some((_, Err(e))) = e.lagen.iter().find(|l| l.0 == a.id) {
            return Err(format!("{}: {e}", a.name()));
        }
    }
    let punkt = r.form.first().map_or(r.raum.mitte, |f| formen::innenpunkt(f));
    let h = geometrie::raumhoehe(&e.lagen, e.hoehen, punkt);
    let licht = dach.licht(ix, &r.form, h.okff, h.ukfd, e.hoehen.decke)?;
    if licht <= 0. {
        return Err("Boden und Decke lassen keine lichte Höhe übrig.".into());
    }
    Ok((licht, h.okff - e.hoehen.ffb))
}

fn inhalt(z: &mut Zeile, r: &Raumbild, netto: &Menge, licht: Result<(f64, f64), String>) {
    let (h, boden) = match licht {
        Ok(v) => v,
        Err(e) => {
            for (spalte, einheit) in [
                (Spalte::Hoehe, Einheit::Meter),
                (Spalte::Volumen, Einheit::Kubikmeter),
                (Spalte::Wandflaeche, Einheit::Quadratmeter),
            ] {
                z.mengen.insert(spalte, Menge::fehlt(einheit, e.clone()));
            }
            return;
        }
    };
    z.mengen.insert(Spalte::Hoehe, Menge::neu(h, Einheit::Meter, "Fertigfußboden bis fertige Decke"));
    let flaeche = netto.wert.unwrap_or(0.);
    // BIM-48: Neben einer geneigten Wand ändert sich die Fläche mit der Höhe.
    let schraeg = if r.raum.geneigt() { ", nach der Neigung der Wände" } else { "" };
    let offen = |einheit| Menge::fehlt(einheit, "Die Wandkanten schließen sich nicht in jeder Höhe des Raums.");
    let volumen = if r.raum.geneigt() { r.raum.inhalt(flaeche, boden, boden + h) } else { Some(flaeche * h) };
    let weg = format!("{} m² × {} m{schraeg}", zahl(flaeche, 3), zahl(h, 3));
    z.mengen.insert(
        Spalte::Volumen,
        volumen.map_or_else(|| offen(Einheit::Kubikmeter), |v| Menge::neu(v, Einheit::Kubikmeter, weg)),
    );
    let umfang = r.raum.umfang();
    let mut abzuege = Vec::new();
    for o in &r.oeffnungen {
        let i = &o.item;
        // Nur der Teil zwischen fertigem Boden und fertiger Decke zählt.
        let hoch = ((i.sill + i.height).min(boden + h) - i.sill.max(boden)).max(0.);
        let breit = i.a.dist(i.b);
        for nr in 0..o.seiten {
            let wert = r.raum.oeffnung(i.host, nr, breit, i.sill.max(boden), hoch);
            let seite = if (wert - breit * hoch).abs() > 1e-9 { ", auf der Wandseite gemessen" } else { "" };
            abzuege.push(Abzug {
                text: format!("{} {} × {} m{seite}", kennung(i), zahl(breit, 3), zahl(hoch, 3)),
                wert,
                objekt: Some(i.id),
            });
        }
    }
    abzuege.retain(|a| a.wert > 1e-9);
    let wand = if r.raum.geneigt() { r.raum.wandflaeche(boden, boden + h) } else { Some(umfang * h) };
    let weg = format!("{} m × {} m{schraeg}, ohne Laibungen", zahl(umfang, 3), zahl(h, 3));
    let wand = match wand {
        Some(f) => Menge::mit_abzug(f, abzuege, Einheit::Quadratmeter, weg),
        None => offen(Einheit::Quadratmeter),
    };
    z.mengen.insert(Spalte::Wandflaeche, wand);
}

/// Geplanter Aufbau geht vor der freien Angabe im Raumbuch.
fn belaege(s: &Stand, r: &Raumbild, ix: usize, z: &mut Zeile) {
    let ganz = formen::flaeche(&r.form);
    for (art, spalte) in [
        (Ausbauart::Boden, Spalte::Boden),
        (Ausbauart::Wand, Spalte::Wand),
        (Ausbauart::Decke, Spalte::Decke),
        (Ausbauart::Sockel, Spalte::Sockel),
    ] {
        let namen: Vec<String> = im_raum(s, r, ix)
            .filter(|(a, _)| a.art() == art)
            .map(|(a, f)| {
                let mut t = format!("{} {}", a.name(), a.typ.name);
                if f < ganz - SPLITTER {
                    t.push_str(&format!(" auf {} m²", zahl(f, 2)));
                } else if !a.waende.is_empty() {
                    t.push_str(" an einzelnen Wänden");
                }
                t
            })
            .collect();
        if namen.is_empty() {
            continue;
        }
        if spalte == Spalte::Boden {
            if let Some(alt) = z.angaben.get(&spalte) {
                z.hinweise.push(format!("Im Raumbuch steht als Bodenbelag: {alt}."));
            }
        }
        z.setzen(spalte, namen.join(", "));
    }
}

fn ausstattung(s: &Stand, r: &Raumbild, ix: usize, z: &mut Zeile) {
    let mut stueck = BTreeMap::<String, usize>::new();
    for p in s.book.volumes.furniture.iter().filter(|p| p.ix(s.book) == Some(ix)) {
        let u = p.umriss();
        if formen::enthaelt(&r.form, (u[0] + u[2]) * 0.5) {
            *stueck.entry(p.name().to_owned()).or_default() += 1;
        }
    }
    let luft = plan(s.doc, s.book, ix).items.iter().filter(|i| matches!(i.kind, Kind::Light | Kind::Air));
    for i in luft.filter(|i| formen::enthaelt(&r.form, (i.a + i.b) * 0.5)) {
        let name = if i.kind == Kind::Light { "Leuchte" } else { "Luftauslass" };
        *stueck.entry(name.into()).or_default() += 1;
    }
    let text: Vec<String> = stueck.iter().map(|(n, k)| format!("{k} × {n}")).collect();
    z.setzen(Spalte::Ausstattung, text.join(", "));
}
