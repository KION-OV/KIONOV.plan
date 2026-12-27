//! STR-04 · Eigenlast der Anlage für den Lastansatz im Tragwerk.
//!
//! Jede lückenlose Modulreihe wird zu einer Streckenlast in ihrer Mittelachse.
//! Summe und Schwerpunkt der Reihe bleiben damit erhalten. Die Verteilung auf
//! einzelne Dachhaken oder Füße gehört zum Nachweis der Befestigung. Fehlt
//! eine Masse, geht keine Zahl ans Tragwerk, sondern ein offener Punkt.
use super::belegung::{auswerten, Feldstand};
use super::flaeche::ebene;
use super::schatten::zeilen;
use super::*;
use crate::baukoerper::dach::{daecher, innen, Flaeche};
use crate::detail::Book;
use crate::kern::Pt;

/// Lasten aller Felder für die Übergabe an das Tragwerk.
pub(crate) fn tragwerkslasten(b: &Book) -> Vec<tragwerk::Dachlast> {
    if b.solar.felder.is_empty() {
        return Vec::new();
    }
    let a = auswerten(b);
    a.felder
        .iter()
        .map(|f| {
            let (linien, mut offen) = match feldlast(b, f) {
                Ok(l) => (l, Vec::new()),
                Err(e) => (Vec::new(), vec![e]),
            };
            if f.ungueltig() > 0 && !linien.is_empty() {
                offen.push(format!("{} ungültige Module sind nicht angesetzt", f.ungueltig()));
            }
            tragwerk::Dachlast { id: f.id.clone(), name: f.name.clone(), quelle: beleg(b, f), linien, offen }
        })
        .collect()
}
fn beleg(b: &Book, f: &Feldstand) -> String {
    let Some(a) = b.solar.feld(&f.id).map(|x| &x.angabe) else { return String::new() };
    let modul = b.solar.modul(&a.modul).map(|m| format!("Module {}", m.beleg.text()));
    let unterbau = a.unterbau.as_ref().map(|u| format!("Unterkonstruktion {}", u.beleg.text()));
    [modul, unterbau].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

fn feldlast(b: &Book, f: &Feldstand) -> R<Vec<tragwerk::Dachlinie>> {
    if let Some(e) = &f.fehler {
        return Err(e.clone());
    }
    let a = &b.solar.feld(&f.id).ok_or("Das Modulfeld fehlt.")?.angabe;
    let masse = b.solar.modul(&a.modul).and_then(|m| m.masse).ok_or("Modulmasse fehlt")?;
    let unterbau = a.unterbau.as_ref().ok_or("Masse der Unterkonstruktion fehlt")?.wert;
    let kn = (masse + unterbau) * G / 1000.;
    let d = daecher(b).iter().find(|d| d.id == a.dach).ok_or("Das Dach fehlt.")?;
    let alle = d.flaechen()?;
    let gruppe = ebene(&alle, a.teil, a.kante);
    let mut out = Vec::new();
    for (von, bis) in zeilen(f) {
        let mitte = |p: Pt, q: Pt| (p + q) * 0.5;
        // Außenkanten der Reihe in halber Modultiefe.
        let (p, q) = (mitte(von.ecken[0], von.ecken[3]), mitte(bis.ecken[1], bis.ecken[2]));
        let gesamt = kn * (bis.platz[0] - von.platz[0] + 1) as f64;
        for (u, v, x) in stuecke(&gruppe, p, q) {
            let n = alle.iter().position(|y| std::ptr::eq(y, x)).unwrap_or(0);
            let koerper = d.flaechen.get(n).cloned().unwrap_or_else(|| d.flaechen_id(n));
            let (c, e) = (p + (q - p) * u, p + (q - p) * v);
            out.push(tragwerk::Dachlinie {
                bauteil: format!("koerper/{koerper}"),
                name: format!("{} · Reihe {}", f.name, von.platz[1] + 1),
                a: [c.x, c.y],
                b: [e.x, e.y],
                kn: gesamt * (v - u),
            });
        }
    }
    Ok(out)
}
/// Teilt die Strecke an den Grenzen der Flächenstücke, denn jedes Stück ist im
/// Tragwerk ein eigenes Bauteil.
fn stuecke<'a>(gruppe: &[&'a Flaeche], p: Pt, q: Pt) -> Vec<(f64, f64, &'a Flaeche)> {
    let d = q - p;
    let mut t = vec![0., 1.];
    for x in gruppe {
        for i in 0..x.ring.len() {
            let (a, b) = (x.ring[i], x.ring[(i + 1) % x.ring.len()]);
            let e = b - a;
            let det = d.x * e.y - d.y * e.x;
            if det.abs() > 1e-12 {
                let w = a - p;
                let (u, v) = ((w.x * e.y - w.y * e.x) / det, (w.x * d.y - w.y * d.x) / det);
                if (1e-9..=1. - 1e-9).contains(&u) && (-1e-9..=1. + 1e-9).contains(&v) {
                    t.push(u);
                }
            }
        }
    }
    t.sort_by(f64::total_cmp);
    t.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    let mut out: Vec<(f64, f64, &Flaeche)> = Vec::new();
    for w in t.windows(2) {
        let m = p + d * ((w[0] + w[1]) * 0.5);
        let Some(x) = gruppe.iter().copied().find(|x| innen(&x.ring, m)) else { continue };
        match out.last_mut() {
            Some(l) if std::ptr::eq(l.2, x) && l.1 == w[0] => l.1 = w[1],
            _ => out.push((w[0], w[1], x)),
        }
    }
    out
}
