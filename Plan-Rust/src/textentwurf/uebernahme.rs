//! KI-08 · Varianten ablegen und übernehmen. Jeder Weg ändert das Projekt in
//! einem Schritt oder gar nicht: Gearbeitet wird auf einem eigenen Blatt, erst
//! das geprüfte Ergebnis kommt ins Projekt.
use super::{
    bauen::{self, Fertig},
    grundriss::{Entwurf, Geschoss, Wandart},
    R,
};
use crate::{
    app::Plan,
    baukoerper::dach::{daecher, Aenderung},
    kern::{Kind, Op, Pt},
    phasen::varianten,
    referenzgebaeude::{geschoss, leer, wand, zeichnen, Achse},
};
use serde::{Deserialize, Serialize};

/// Was aus einer Variante in den Entwurf kommt.
///
/// In ein leeres Projekt kommen immer Geschosse, Hülle und tragende Wände. Der
/// Rest ist wählbar. In einem vorhandenen Haus ersetzt PLAN die genannten
/// Geschosse innen und auf Wunsch das Dach. Die Außenwände bleiben stehen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Umfang {
    /// Leichte Wände, Innentüren, Räume und Wohnungen.
    pub ausbau: bool,
    /// Treppen und Aufzüge.
    pub erschliessung: bool,
    pub freiflaechen: bool,
    pub dach: bool,
    pub gruendung: bool,
    pub gelaende: bool,
    /// Nur im vorhandenen Haus. Gezählt von unten ab 0.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub geschosse: Vec<usize>,
}
impl Default for Umfang {
    fn default() -> Self {
        Self {
            ausbau: true,
            erschliessung: true,
            freiflaechen: true,
            dach: true,
            gruendung: true,
            gelaende: true,
            geschosse: Vec::new(),
        }
    }
}

impl Plan {
    /// Legt fertige Varianten für den Vergleich ab. Ein Schritt im Verlauf. Der
    /// Entwurf selbst bleibt unverändert. Zurück kommen Nummer und Name.
    pub(crate) fn textentwurf_ablegen(&mut self, fertig: &[Fertig]) -> R<Vec<(u32, String)>> {
        let mut namen: Vec<String> = Vec::new();
        for f in fertig {
            let frei = |n: &String| varianten::name_pruefen(&self.book, n).is_ok() && !namen.contains(n);
            let name = std::iter::once(f.entwurf.name.clone())
                .chain((2..100).map(|i| format!("{} ({i})", f.entwurf.name)))
                .find(frei)
                .ok_or("Im Projekt liegen schon zu viele Varianten mit diesem Namen.")?;
            namen.push(name);
        }
        let neue: Vec<_> = fertig.iter().zip(&namen).map(|(f, n)| (n.clone(), &f.doc, &f.book)).collect();
        let nummern = self.varianten_ablegen(&neue)?;
        Ok(nummern.into_iter().zip(namen).collect())
    }

    /// Übernimmt Teile einer Variante. Ein Schritt im Verlauf.
    pub(crate) fn textentwurf_teile(&mut self, e: &Entwurf, u: &Umfang) -> R<String> {
        self.floor_change_ready()?;
        let mut w = leer(&e.name);
        let (d, b, text) = if bauen::leeres_projekt(self) {
            if !u.geschosse.is_empty() {
                return Err(
                    "Einzelne Geschosse lassen sich nur in ein vorhandenes Haus übernehmen. Das Projekt ist noch leer."
                        .into(),
                );
            }
            bauen::haus(&mut w, e, u)?;
            // Preise, Klima und Projektdaten gelten weiter.
            let (d, b) = varianten::einsetzen(&self.book, &w.doc, &w.book)?;
            (d, b, format!("„{}“ übernommen", e.name))
        } else {
            w.doc = self.doc.clone();
            w.book = self.book.clone();
            let text = ersetzen(&mut w, e, u)?;
            (std::mem::take(&mut w.doc), std::mem::take(&mut w.book), text)
        };
        let b = varianten::pruefen((&self.doc, &self.book), &d, b)?;
        self.commit_identified(d, b, false)?;
        self.select(None);
        self.fit = true;
        Ok(text)
    }
}

/// Ersetzt Geschosse und Dach im vorhandenen Haus auf dem Arbeitsblatt.
fn ersetzen(p: &mut Plan, e: &Entwurf, u: &Umfang) -> R<String> {
    if u.geschosse.is_empty() && !u.dach {
        return Err("Mindestens ein Geschoss oder das Dach wählen.".into());
    }
    if p.book.house.is_none() {
        p.create_building(None)?;
    }
    let zurueck = p.book.index();
    let anzahl = p.book.house.as_ref().map_or(1, |h| h.levels.len());
    let mut teile = Vec::new();
    for &ix in &u.geschosse {
        let g = e.geschosse.get(ix).filter(|_| ix < anzahl).ok_or_else(|| {
            format!("Das {}. Geschoss von unten gibt es nicht in Haus und Variante zugleich.", ix + 1)
        })?;
        geschoss(p, ix)?;
        innen_ersetzen(p, e, g).map_err(|f| format!("{}: {f}", e.geschossname(ix)))?;
        alte_angaben(p, e, ix)?;
        bauen::raeume(p, e, &[ix], true)?;
        teile.push(e.geschossname(ix));
    }
    if u.dach {
        geschoss(p, anzahl - 1)?;
        passt(p, e)?;
        let ids: Vec<String> = daecher(&p.book).iter().map(|d| d.id.clone()).collect();
        for dach in ids {
            p.dach_setzen(Aenderung::Loeschen { dach }).map_err(|f| format!("Vorhandenes Dach: {f}"))?;
        }
        bauen::bedachen(p, e)?;
        teile.push(e.dach.titel().into());
    }
    geschoss(p, zurueck)?;
    Ok(format!("{} aus „{}“ übernommen", teile.join(", "), e.name))
}
/// Stehen die Außenwände der Variante auch im aktiven Geschoss?
fn passt(p: &Plan, e: &Entwurf) -> R<()> {
    if e.aussenwaende().iter().all(|a| wand(p, *a).is_ok()) {
        return Ok(());
    }
    Err(format!(
        "Die Außenwände passen nicht zur Variante mit {} × {} m. Die Variante ganz übernehmen oder zuerst die Außenwände angleichen.",
        super::zahl(e.breite, 2),
        super::zahl(e.tiefe, 2)
    ))
}
fn innen_ersetzen(p: &mut Plan, e: &Entwurf, g: &Geschoss) -> R<()> {
    passt(p, e)?;
    let nah = |a: Pt, b: Pt| a.dist(b) < 1e-6;
    let soll =
        |a: Pt, b: Pt| g.waende.iter().any(|((c, d), _)| nah(a, *c) && nah(b, *d) || nah(a, *d) && nah(b, *c));
    // Zuerst die Öffnungen, dann die Wände, die es in der Variante nicht gibt.
    let mut weg: Vec<u32> = p.doc.items.iter().filter(|i| i.kind.is_opening()).map(|i| i.id).collect();
    weg.extend(p.doc.items.iter().filter(|i| i.kind == Kind::Wall && !soll(i.a, i.b)).map(|i| i.id));
    if !weg.is_empty() {
        let ops: Vec<Op> = weg.into_iter().map(|id| Op::Delete { id }).collect();
        let d = crate::anschluss::apply(&p.doc, &ops, p.linked)?;
        p.commit_drawing(d)?;
    }
    let mut innen = g.clone();
    innen.waende.retain(|w| w.1 != Wandart::Aussen);
    let neu: Vec<(Achse, f64)> =
        innen.waende.iter().map(|w| w.0).filter(|a| wand(p, *a).is_err()).map(|a| (a, 0.12)).collect();
    if !neu.is_empty() {
        let hoehe = p.book.house.as_ref().map_or(bauen::LICHT, |h| h.levels[h.active].clear);
        zeichnen(p, hoehe, &neu)?;
    }
    bauen::typen(p, &innen, e.werte.bauweise, true)?;
    bauen::loecher(p, &innen, true)
}
/// Wohnungen und Bewegungsflächen gleichen Namens weichen den neuen.
fn alte_angaben(p: &mut Plan, e: &Entwurf, ix: usize) -> R<()> {
    let neu: Vec<&str> = e.wohnungen.iter().filter(|w| w.geschoss == ix).map(|w| w.nummer.as_str()).collect();
    let mut b = p.book.clone();
    b.einheiten.liste.retain(|_, x| !neu.contains(&x.nummer.as_str()));
    b.barrierefrei
        .liste
        .retain(|_, x| !neu.iter().any(|n| x.angaben.name.ends_with(&format!(" Wohnung {n}"))));
    if b.einheiten == p.book.einheiten && b.barrierefrei == p.book.barrierefrei {
        return Ok(());
    }
    p.try_commit_all(p.doc.clone(), b, false)
}
