//! Belegbare Fläche eines Raums: Raumfläche abzüglich Randstreifen, fester
//! Einbauten, Schornstein und Treppen.
use super::*;
use crate::ausbau::geometrie::{
    abziehen, aus_kontur, ebenen_doc, inhalt, raender, raum, schneiden, vereinigen, Flaeche, Raum,
};
use crate::ausbau::Art;
use crate::kern::Kind;
use crate::platte::decke::werkzeug::innen;
use crate::werkbereich::{Befund, Stufe};

/// Kleinste Überschneidung in m², ab der ein Einbau zählt.
const SPUR: f64 = 1e-4;

/// Fester Einbau in einem beheizten Raum.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Einbau {
    pub name: String,
    pub umriss: Vec<Pt>,
}

/// Raum mit seiner belegbaren Fläche.
pub(super) struct Boden {
    pub raum: Raum,
    pub flaeche: Flaeche,
    pub belegbar: Flaeche,
    pub einbauten: Vec<Einbau>,
    pub befunde: Vec<Befund>,
}

/// Die Fläche samt einem Streifen der Breite `d` ringsum, mit rechten Ecken.
pub(super) fn aufweiten(f: &Flaeche, d: f64) -> Flaeche {
    vereinigen(f, &streifen(f, d, -1.))
}
/// Die Fläche ohne den Streifen der Breite `d` an ihrem Rand.
pub(super) fn einziehen(f: &Flaeche, d: f64) -> Flaeche {
    abziehen(f, &streifen(f, d, 1.))
}
/// Rechtecke an allen Randkanten, mit `seite` 1 nach innen und −1 nach außen.
/// Die Verlängerung um `d` schließt die Ecken. Der Rand läuft so um die
/// Fläche, dass ihr Inneres bei (−u.y, u.x) liegt.
fn streifen(f: &Flaeche, d: f64, seite: f64) -> Flaeche {
    if d <= 1e-9 {
        return vec![];
    }
    let mut out: Flaeche = Vec::new();
    for (a, b) in raender(f) {
        let l = a.dist(b);
        if l < 1e-9 {
            continue;
        }
        let u = (b - a) * l.recip();
        let n = Pt::new(-u.y, u.x) * (d * seite);
        let (a, b) = (a - u * d, b + u * d);
        out.extend(aus_kontur(&[a, b, b + n, a + n]));
    }
    vereinigen(&out, &vec![])
}

/// Alles auf dem Geschoss, worunter kein Rohr liegt. Der Schalter kennzeichnet
/// Schornstein und Feuerstätte, für sie gilt ein eigener Abstand.
fn hindernisse(book: &Book, r: &Raumheizung) -> Vec<(Einbau, bool)> {
    let ebene = r.ebene;
    let mut out: Vec<(Einbau, bool)> = Vec::new();
    let mut dazu = |name: String, umriss: Vec<Pt>, feuer: bool| {
        if umriss.len() > 2 {
            out.push((Einbau { name, umriss }, feuer));
        }
    };
    for m in book.volumes.furniture.iter().filter(|m| m.ix(book) == Some(ebene)) {
        let genannt = |liste: &[String]| liste.iter().any(|id| *id == m.id);
        if genannt(&r.fest) || (m.fest_verbaut() && !genannt(&r.frei)) {
            dazu(m.name().to_owned(), m.umriss().to_vec(), false);
        }
    }
    for s in book.tragwerk.stuetzen.values().filter(|s| s.ebene == ebene) {
        dazu("Stütze".into(), s.kontur(), false);
    }
    for v in book.fussbodenheizung.verteiler.values().filter(|v| v.ebene == ebene) {
        dazu("Verteiler".into(), v.umriss(), false);
    }
    if let Some(h) = &book.house {
        for s in h.laeufe(ebene) {
            for x in s.stufen() {
                dazu("Treppe".into(), x.ecken, false);
            }
        }
        for s in h.treppen_in(ebene) {
            if s.art.ziel.is_none() {
                let (lo, hi) = s.hole();
                dazu("Treppe".into(), vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)], false);
            }
        }
    }
    for b in book.teilebenen.bereiche.values().filter(|b| b.offen_auf(ebene)) {
        dazu("Luftraum".into(), b.kontur.clone(), false);
    }
    for t in book.teilebenen.teile_auf(ebene) {
        dazu(t.titel().to_string(), t.kontur.clone(), false);
    }
    for k in crate::erschliessung::hindernisse(book, ebene) {
        dazu("Rampe oder Schacht".into(), k, false);
    }
    for k in crate::schornstein::oeffnung::im_geschoss(book, ebene) {
        dazu("Schornstein".into(), k, true);
    }
    for f in book.schornsteine.feuerstaetten.values().filter(|f| f.ebene == ebene) {
        dazu(f.art.titel().into(), f.umriss(), true);
    }
    out
}

/// Liest den Raum am Punkt und zieht alles ab, worunter kein Rohr liegt.
pub(super) fn lesen(doc: &Doc, book: &Book, id: u32, r: &Raumheizung) -> R<Boden> {
    let kennung = raumkennung(id);
    let d = ebenen_doc(doc, book, r.ebene).ok_or("Das Geschoss fehlt")?;
    let raum = raum(d, r.punkt).ok_or("An dieser Stelle ist kein geschlossener Raum mehr")?;
    let flaeche = aus_kontur(&raum.kontur);
    // Vorsatzschalen und andere Bekleidungen stehen vor dem Heizestrich.
    let mut bekleidung: Flaeche = Vec::new();
    if !book.ausbau.is_empty() {
        for l in crate::ausbau::ansicht::ebene(doc, book, r.ebene).into_iter().filter_map(|(_, l)| l.ok()) {
            if l.art == Art::Wand {
                bekleidung.extend(l.umriss);
            }
        }
    }
    let frei = abziehen(&flaeche, &vereinigen(&bekleidung, &vec![]));
    let mut belegbar = einziehen(&frei, r.randabstand);
    let eigen = book.fussbodenheizung.vorgaben.schornstein.as_ref().map(|w| w.wert);
    let (mut einbauten, mut befunde): (Vec<Einbau>, Vec<Befund>) = (Vec::new(), Vec::new());
    for (e, feuer) in hindernisse(book, r) {
        let abstand = eigen.filter(|_| feuer).unwrap_or(r.randabstand);
        let ganz = aufweiten(&aus_kontur(&e.umriss), abstand);
        if inhalt(&schneiden(&flaeche, &ganz)) < SPUR {
            continue;
        }
        belegbar = abziehen(&belegbar, &ganz);
        if feuer && eigen.is_none() {
            let b = Befund::neu(
                Stufe::Offen,
                kennung.as_str(),
                format!("Der Abstand der Rohre zu „{}“ ist nicht festgelegt. Gerechnet ist mit dem Randabstand", e.name),
                "Den Abstand mit Quelle unter „Vorgaben“ eintragen.",
            );
            if !befunde.contains(&b) {
                befunde.push(b);
            }
        }
        einbauten.push(e);
    }
    Ok(Boden { raum, flaeche, belegbar, einbauten, befunde })
}

/// Streifen vor den Wänden der Randzone, noch ohne Abzug der Einbauten.
pub(super) fn randstreifen(doc: &Doc, book: &Book, r: &Raumheizung, z: &Randzone, raum: &Raum) -> Flaeche {
    let Some(d) = ebenen_doc(doc, book, r.ebene) else { return vec![] };
    let raeume = crate::raeume::im_modell(d, book); // BIM-48
    let mut out: Flaeche = Vec::new();
    for k in &raum.kanten {
        let wand = k.wand.and_then(|id| d.items.iter().find(|i| i.id == id && i.kind == Kind::Wall));
        let Some(w) = wand else { continue };
        let gewaehlt = if z.waende.is_empty() {
            // Außen liegt die Wand, wenn dahinter an drei Stellen kein Raum ist.
            [0.25, 0.5, 0.75].iter().all(|t| {
                let p = k.a + (k.b - k.a) * *t - k.innen * (w.thick + 0.05);
                !raeume.iter().any(|x| innen(&x.punkte, p))
            })
        } else {
            z.waende.contains(&w.id)
        };
        if gewaehlt {
            let n = k.innen * z.breite;
            out.extend(aus_kontur(&[k.a, k.b, k.b + n, k.a + n]));
        }
    }
    vereinigen(&out, &vec![])
}

/// Jeder Raum hat höchstens eine Fußbodenheizung.
pub(super) fn frei(doc: &Doc, book: &Book, selbst: Option<u32>, r: &Raumheizung) -> R<()> {
    let d = ebenen_doc(doc, book, r.ebene).ok_or("Das gewählte Geschoss gibt es nicht.")?;
    let k = raum(d, r.punkt).ok_or("An dieser Stelle ist kein geschlossener Raum. In den Raum klicken.")?.kontur;
    for (id, x) in &book.fussbodenheizung.raeume {
        if selbst != Some(*id) && x.ebene == r.ebene && innen(&k, x.punkt) {
            return Err(format!("Der Raum hat schon eine Fußbodenheizung: {}.", x.titel(*id)));
        }
    }
    Ok(())
}
