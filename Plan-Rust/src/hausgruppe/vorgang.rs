//! Gemeinsame Fachoperation für Häuser und Gebäudefugen. Bedienung und
//! KI-Agent übergeben denselben Vorgang, auch als JSON mit `"vorgang"`. Die
//! Prüfung liefert eine Vorschau, übernommen wird sie als ein Schritt.
//!
//! Kein Vorgang wechselt das Haus in der Zeichnung. Dafür gibt es
//! [`Plan::haus_wechseln`].
use super::fuge::Aussenwand;
use super::*;
use crate::app::{Plan, Tool};
use crate::detail::Spec;
use crate::kern::Kind;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Muster {
    #[default]
    Gleich,
    /// Jedes zweite Haus steht spiegelbildlich. Zwei Häuser ergeben so ein
    /// Doppelhaus.
    Gespiegelt,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Macht aus dem einen Haus des Projekts eine Reihe nach rechts.
    Reihe {
        /// Häuser insgesamt, mit dem vorhandenen.
        anzahl: usize,
        #[serde(default)]
        muster: Muster,
        #[serde(default)]
        art: Art,
        /// Breite der Gebäudefuge in Metern, einschalig 0.
        fuge: f64,
        /// Dicke jeder Schale in Metern. Ohne Angabe bleibt die Außenwand.
        #[serde(default)]
        schale: Option<f64>,
        /// Höhe des zweiten, dritten … Hauses über dem ersten in Metern.
        #[serde(default)]
        hoehen: Vec<f64>,
        #[serde(default)]
        stoff: String,
    },
    /// Weiteres Haus an freier Stelle, leer oder nach einem Vorbild.
    Hinzufuegen {
        #[serde(default)]
        vorbild: Option<String>,
        #[serde(default)]
        gespiegelt: bool,
        #[serde(default)]
        name: String,
        lage: Pt,
        #[serde(default)]
        drehung: f64,
        #[serde(default)]
        hoehe: f64,
    },
    /// Ändert nur, was genannt ist.
    Setzen {
        haus: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        lage: Option<Pt>,
        #[serde(default)]
        drehung: Option<f64>,
        #[serde(default)]
        hoehe: Option<f64>,
        #[serde(default)]
        beheizt: Option<bool>,
    },
    /// Legt die Fuge zwischen zwei Häusern an oder ändert sie und rückt das
    /// zweite Haus samt den dahinter angeschlossenen auf den Abstand.
    Fuge {
        a: String,
        b: String,
        #[serde(default)]
        art: Art,
        breite: f64,
        #[serde(default)]
        stoff: String,
    },
    FugeEntfernen { fuge: String },
    /// Löscht ein ruhendes Haus mit seinen Fugen.
    Entfernen { haus: String },
}

/// Ergebnis der Prüfung, noch nicht übernommen.
#[derive(Clone, Debug)]
pub(crate) struct Wechsel {
    pub doc: Doc,
    pub book: Book,
    pub text: String,
    /// Was der Vorgang nicht übernommen oder angenommen hat.
    pub hinweise: Vec<String>,
    pub(super) epoch: u64,
}

fn rund(v: f64) -> f64 {
    let v = (v * 1e9).round() / 1e9;
    if v == 0. {
        0.
    } else {
        v
    }
}
fn rund_pt(p: Pt) -> Pt {
    Pt::new(rund(p.x), rund(p.y))
}

impl Vorgang {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Vorgang zu den Häusern unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, doc: &Doc, book: &Book) -> R<(Doc, Book, String, Vec<String>)> {
        let (mut d, mut b) = (doc.clone(), book.clone());
        let mut hinweise = Vec::new();
        let text = match self {
            Self::Reihe { anzahl, muster, art, fuge, schale, hoehen, stoff } => {
                reihe(&mut d, &mut b, *anzahl, *muster, *art, *fuge, *schale, hoehen, stoff, &mut hinweise)?
            }
            Self::Hinzufuegen { vorbild, gespiegelt, name, lage, drehung, hoehe } => {
                gruppe_anlegen(&mut b.hausgruppe);
                let inhalt = match vorbild {
                    None => Ruhend::neu(Doc::default(), Book::default()),
                    Some(v) => {
                        // Ohne Gruppe hatte das Haus noch keine Kennung.
                        let h = b.hausgruppe.haus(v).ok_or_else(|| fehlt(v))?;
                        let (dv, bv) = inhalt(doc, book, h);
                        let k = if *gespiegelt { kopie::gespiegelt(dv, bv)? } else { kopie::gleich(dv, bv)? };
                        nicht_uebernommen(&mut hinweise, &k.fehlend);
                        Ruhend::neu(k.doc, k.book)
                    }
                };
                let nr = b.hausgruppe.nummer();
                let name = if name.is_empty() { freier_name(&b.hausgruppe) } else { name.clone() };
                let text = format!("{name} hinzugefügt");
                b.hausgruppe.haeuser.push(Haus {
                    kennung: format!("haus-{nr}"),
                    name,
                    lage: rund_pt(*lage),
                    drehung: *drehung,
                    hoehe: rund(*hoehe),
                    beheizt: true,
                    vorbild: vorbild.clone().map(|haus| Vorbild { haus, gespiegelt: *gespiegelt }),
                    inhalt: Some(inhalt),
                });
                text
            }
            Self::Setzen { haus, name, lage, drehung, hoehe, beheizt } => {
                let bezug = b.hausgruppe.bezug().is_some_and(|h| h.kennung == *haus);
                let h = b.hausgruppe.haus_mut(haus)?;
                if bezug
                    && (lage.is_some_and(|l| l != h.lage)
                        || drehung.is_some_and(|w| w != h.drehung)
                        || hoehe.is_some_and(|z| z != h.hoehe))
                {
                    return Err(format!(
                        "{} ist das Bezugshaus und liegt im Projektnullpunkt. Die anderen Häuser dazu verschieben.",
                        h.name
                    ));
                }
                if let Some(n) = name {
                    h.name.clone_from(n);
                }
                h.lage = lage.map_or(h.lage, rund_pt);
                h.drehung = drehung.map_or(h.drehung, rund);
                h.hoehe = hoehe.map_or(h.hoehe, rund);
                h.beheizt = beheizt.unwrap_or(h.beheizt);
                format!("{} geändert", h.name)
            }
            Self::Fuge { a, b: zweites, art, breite, stoff } => {
                fuge_setzen(&d, &mut b, a, zweites, *art, *breite, stoff)?
            }
            Self::FugeEntfernen { fuge } => {
                let g = &mut b.hausgruppe;
                let f = g.fuge(fuge).ok_or("Diese Gebäudefuge gibt es nicht.")?;
                let name = |k: &str| g.haus(k).map_or("?", |h| h.name.as_str());
                let text = format!("Gebäudefuge zwischen {} und {} entfernt", name(&f.a), name(&f.b));
                g.fugen.retain(|f| f.kennung != *fuge);
                text
            }
            Self::Entfernen { haus } => {
                let g = &mut b.hausgruppe;
                let i = g.haeuser.iter().position(|h| h.kennung == *haus).ok_or_else(|| fehlt(haus))?;
                let h = &g.haeuser[i];
                if i == 0 {
                    return Err(format!(
                        "{} ist das Bezugshaus mit Grundstück und Projektnullpunkt und bleibt erhalten.",
                        h.name
                    ));
                }
                if h.inhalt.is_none() {
                    return Err(format!("{} wird gerade bearbeitet. Zuerst ein anderes Haus öffnen.", h.name));
                }
                let text = format!("{} entfernt", h.name);
                g.haeuser.remove(i);
                g.fugen.retain(|f| !f.verbindet(haus));
                if g.haeuser.len() == 1 {
                    // Wieder ein gewöhnliches Projekt mit einem Haus.
                    g.haeuser.clear();
                }
                text
            }
        };
        b.hausgruppe.pruefe()?;
        Ok((d, b, text, hinweise))
    }
}

fn nicht_uebernommen(hinweise: &mut Vec<String>, fehlend: &[&str]) {
    if !fehlend.is_empty() {
        let t = format!("Nicht in das neue Haus übernommen: {}.", fehlend.join(", "));
        if !hinweise.contains(&t) {
            hinweise.push(t);
        }
    }
}

fn freier_name(g: &Hausgruppe) -> String {
    let frei = |n: &String| !g.haeuser.iter().any(|h| h.name.eq_ignore_ascii_case(n));
    (g.haeuser.len() + 1..).map(|i| format!("Haus {i}")).find(frei).unwrap_or_default()
}

/// Das bisher einzige Haus wird zum Bezugshaus.
fn gruppe_anlegen(g: &mut Hausgruppe) {
    if g.is_empty() {
        let nr = g.nummer();
        g.haeuser.push(Haus {
            kennung: format!("haus-{nr}"),
            name: "Haus 1".into(),
            lage: Pt::default(),
            drehung: 0.,
            hoehe: 0.,
            beheizt: true,
            vorbild: None,
            inhalt: None,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn reihe(
    doc: &mut Doc,
    book: &mut Book,
    anzahl: usize,
    muster: Muster,
    art: Art,
    breite: f64,
    schale: Option<f64>,
    hoehen: &[f64],
    stoff: &str,
    hinweise: &mut Vec<String>,
) -> R<String> {
    if !book.hausgruppe.is_empty() {
        return Err("Das Projekt hat schon mehrere Häuser. Ein weiteres Haus hinzufügen und mit einer Gebäudefuge anschließen.".into());
    }
    if !(2..=MAX_HAEUSER).contains(&anzahl) {
        return Err(format!("Eine Reihe hat 2 bis {MAX_HAEUSER} Häuser."));
    }
    if hoehen.len() > anzahl - 1 {
        return Err("Es sind mehr Höhen angegeben, als Häuser dazukommen.".into());
    }
    breite_pruefen(art, breite)?;
    stoff_pruefen(stoff)?;
    let hoehe = |k: usize| if k == 0 { 0. } else { rund(hoehen.get(k - 1).copied().unwrap_or(0.)) };
    if art == Art::Einschalig && (1..anzahl).any(|k| (hoehe(k) - hoehe(k - 1)).abs() > 1e-6) {
        return Err("Eine einschalige Haustrennwand braucht gleich hoch liegende Häuser. Bei einem Höhenversatz zweischalig trennen.".into());
    }
    let (lo, hi) = fuge::breite(doc, book).ok_or("Für eine Reihe braucht das Haus geschlossene Außenwände.")?;
    let (vor_doc, vor_book) = (doc.clone(), book.clone());
    gruppe_anlegen(&mut book.hausgruppe);
    let mut x = 0.;
    for k in 0..anzahl {
        let rechts = k + 1 < anzahl;
        let dicke = if k == 0 {
            schalen(doc, book, false, true, schale, art)?
        } else {
            let gespiegelt = muster == Muster::Gespiegelt && k % 2 == 1;
            let mut neu =
                if gespiegelt { kopie::gespiegelt(&vor_doc, &vor_book)? } else { kopie::gleich(&vor_doc, &vor_book)? };
            nicht_uebernommen(hinweise, &neu.fehlend);
            let dicke = schalen(&mut neu.doc, &mut neu.book, true, rechts, schale, art)?;
            // Dieselben Folgen wie beim Übernehmen einer Änderung, damit
            // Vorbauten, Raumtypen und Achsen zu den gerückten Wänden passen.
            crate::vorbau::nachfuehren(&vor_doc, &vor_book, &neu.doc, &mut neu.book);
            crate::zonen::nachfuehren(&vor_book, &mut neu.book); // ENE-01, KUE-01
            crate::raumtypen::abgleich::nachfuehren(&vor_book, &neu.doc, &mut neu.book);
            crate::achsen::abgleichen(&vor_doc, &vor_book, &neu.doc, &mut neu.book);
            detail::validate_geometry_edit(&neu.doc, &neu.book)?;
            x = rund(x + (hi - lo) + if art == Art::Einschalig { -dicke } else { breite });
            let nr = book.hausgruppe.nummer();
            let vorher = book.hausgruppe.haeuser[k - 1].kennung.clone();
            let bezug = book.hausgruppe.haeuser[0].kennung.clone();
            book.hausgruppe.haeuser.push(Haus {
                kennung: format!("haus-{nr}"),
                name: format!("Haus {}", k + 1),
                lage: Pt::new(x, 0.),
                drehung: 0.,
                hoehe: hoehe(k),
                beheizt: true,
                vorbild: Some(Vorbild { haus: bezug, gespiegelt }),
                inhalt: Some(Ruhend::neu(neu.doc, neu.book)),
            });
            let nr_fuge = book.hausgruppe.nummer();
            book.hausgruppe.fugen.push(Fuge {
                kennung: format!("fuge-{nr_fuge}"),
                a: vorher,
                b: format!("haus-{nr}"),
                art,
                breite,
                stoff: stoff.into(),
            });
            dicke
        };
        if art == Art::Einschalig && k == 0 && schale.is_none() {
            // Alle Trennwände der Reihe brauchen dieselbe Dicke, sonst fallen
            // die Achsen nicht zusammen.
            let andere = schalen(&mut vor_doc.clone(), &mut vor_book.clone(), true, false, None, art)?;
            if (andere - dicke).abs() > 1e-6 {
                return Err("Die linke und die rechte Außenwand sind verschieden dick. Für die gemeinsame Haustrennwand eine Dicke angeben.".into());
            }
        }
    }
    if schale.is_some() {
        hinweise.push("Die Haustrennwände stehen als Mauerwerk mit 15 mm Putz je Seite im Modell. Den Aufbau prüfen und bei Bedarf in den Details ändern.".into());
    } else if art == Art::Zweischalig {
        hinweise.push("Die Schalen haben noch den Aufbau der Außenwand. Eine eigene Schalendicke eingeben, wenn die Dämmung dort entfallen soll.".into());
    }
    Ok(match (anzahl, muster) {
        (2, Muster::Gespiegelt) => "Doppelhaus angelegt".into(),
        _ => format!("Reihe aus {anzahl} Häusern angelegt"),
    })
}

/// Macht die linke und die rechte Außenwand zu Schalen der Haustrennwand und
/// liefert ihre Dicke. Die Außenflucht bleibt stehen, die Achse rückt mit.
fn schalen(doc: &mut Doc, book: &mut Book, links: bool, rechts: bool, dicke: Option<f64>, art: Art) -> R<f64> {
    if dicke.is_some_and(|t| !(0.13..=0.35).contains(&t)) {
        return Err("Eine Schale der Haustrennwand muss zwischen 130 und 350 mm dick sein.".into());
    }
    let (vor_doc, vor_book) = (doc.clone(), book.clone());
    let mut ergebnis = 0f64;
    for (dran, r) in [(links, -1.), (rechts, 1.)] {
        if !dran {
            continue;
        }
        let (lo, hi) = fuge::breite(doc, book).ok_or("Die Außenwände des Hauses sind nicht geschlossen.")?;
        let flucht = if r > 0. { hi } else { lo };
        let waende: Vec<Aussenwand> = fuge::aussenwaende(doc, book)
            .into_iter()
            .filter(|w| w.aussen.x * r > 1. - 1e-9 && (w.a.x + r * w.dicke * 0.5 - flucht).abs() < 1e-3)
            .collect();
        if waende.is_empty() {
            return Err(format!(
                "An der {} Seite steht keine gerade Außenwand in der Hausflucht. Das Haus so ausrichten, dass die Trennwände senkrecht im Plan stehen.",
                if r > 0. { "rechten" } else { "linken" }
            ));
        }
        for w in &waende {
            let plan = book.house.as_ref().map_or(&*doc, |h| h.doc(doc, w.ebene));
            if let Some(o) = plan.items.iter().find(|o| o.kind.is_opening() && o.host == w.id) {
                return Err(format!(
                    "{} liegt in der künftigen Haustrennwand (Wand {}, {}). Die Öffnung vorher entfernen oder in eine andere Wand setzen.",
                    if o.kind == Kind::Window { format!("Fenster {}", o.id) } else { format!("Tür {}", o.id) },
                    w.id,
                    book.level_label(w.ebene, 0, false)
                ));
            }
        }
        ergebnis = waende.iter().map(|w| w.dicke).fold(ergebnis, f64::max);
        let Some(t) = dicke else {
            if art == Art::Einschalig && waende.iter().any(|w| (w.dicke - ergebnis).abs() > 1e-6) {
                return Err("Die Außenwände zum Nachbarhaus sind verschieden dick. Für die gemeinsame Haustrennwand eine Dicke angeben.".into());
            }
            continue;
        };
        ergebnis = t;
        if let Some(w) = waende.iter().find(|w| book.glaswaende.zu(w.id).is_some()) {
            return Err(format!(
                "Wand {} ist eine Glastrennwand und kann keine Haustrennwand werden. Das Glasraster vorher entfernen.",
                w.id
            ));
        }
        for w in &waende {
            wand_anpassen(doc, book, w, rund(flucht - r * t * 0.5), t)?;
        }
    }
    if dicke.is_some() {
        crate::baukoerper::gruendung::Set::bind(doc, book)?;
        book.sync(doc);
        crate::raumdaten::reconcile(&vor_doc, &vor_book, doc, book);
    }
    Ok(ergebnis)
}

/// Neue Dicke und Achse einer senkrechten Außenwand. Anschließende Wände und
/// Platten dieses Geschosses folgen der Achse.
fn wand_anpassen(doc: &mut Doc, book: &mut Book, w: &Aussenwand, neu: f64, dicke: f64) -> R<()> {
    let alt = w.a.x;
    let auf = |x: f64| (x - alt).abs() < 1e-6;
    let plan: &mut Doc = match &mut book.house {
        Some(h) if h.active != w.ebene => &mut h.levels[w.ebene].plan,
        _ => doc,
    };
    // Nur Anschlüsse an diesem Wandstück, kein zufällig gleicher x-Wert.
    let (y0, y1) = (w.a.y.min(w.b.y) - 1e-6, w.a.y.max(w.b.y) + 1e-6);
    for i in plan.items.iter_mut().filter(|i| i.kind == Kind::Wall) {
        if i.id == w.id {
            (i.a.x, i.b.x, i.thick) = (neu, neu, dicke);
        } else if (i.a.x - i.b.x).abs() > 1e-6 {
            for p in [&mut i.a, &mut i.b] {
                if auf(p.x) && (y0..=y1).contains(&p.y) {
                    p.x = neu;
                }
            }
        }
    }
    if let Some(h) = &mut book.house {
        let oben = w.ebene + 1 == h.levels.len();
        let mut umrisse = vec![&mut h.levels[w.ebene].plate.outline];
        if oben {
            umrisse.push(&mut h.roof.outline);
        }
        let decken = book.decken.liste.values_mut().filter(|d| d.ebene == w.ebene);
        umrisse.extend(decken.map(|d| &mut d.kontur));
        for p in umrisse.into_iter().flatten().filter(|p| auf(p.x)) {
            p.x = neu;
        }
    }
    let mm = |v: f64| (v * 1000.) as f32;
    let mut s = book.walls.get(&w.id).cloned().unwrap_or_else(|| Spec::for_wall(mm(w.dicke)));
    s.set_partition(true);
    (s.inside, s.outside) = (15., 15.);
    s.core = (mm(dicke) - 30.).round();
    s.range()?;
    book.walls.insert(w.id, s);
    book.types.loesen(w.id);
    Ok(())
}

fn fuge_setzen(doc: &Doc, book: &mut Book, a: &str, b: &str, art: Art, breite: f64, stoff: &str) -> R<String> {
    breite_pruefen(art, breite)?;
    stoff_pruefen(stoff)?;
    if a == b {
        return Err("Eine Gebäudefuge braucht zwei verschiedene Häuser.".into());
    }
    let g = &book.hausgruppe;
    let (ha, hb) = (g.haus(a).ok_or_else(|| fehlt(a))?, g.haus(b).ok_or_else(|| fehlt(b))?);
    if art == Art::Einschalig && (ha.hoehe - hb.hoehe).abs() > 1e-3 {
        return Err(format!(
            "{} und {} liegen verschieden hoch. Eine einschalige Haustrennwand braucht gleich hoch liegende Häuser, sonst zweischalig trennen.",
            ha.name, hb.name
        ));
    }
    let text = format!("Gebäudefuge zwischen {} und {} gesetzt", ha.name, hb.name);
    let paar = |f: &Fuge| f.verbindet(a) && f.verbindet(b);
    // Alle Häuser, die am bewegten hängen, rücken mit.
    let verbund = |start: &str| {
        let mut menge = BTreeSet::from([start.to_owned()]);
        loop {
            let vorher = menge.len();
            for f in g.fugen.iter().filter(|f| !paar(f)) {
                if menge.contains(&f.a) || menge.contains(&f.b) {
                    menge.extend([f.a.clone(), f.b.clone()]);
                }
            }
            if menge.len() == vorher {
                return menge;
            }
        }
    };
    let bezug = &g.haeuser[0].kennung;
    let fest_ist_a = !verbund(b).contains(bezug);
    let (fest, beweglich) = if fest_ist_a { (ha, hb) } else { (hb, ha) };
    let mit = verbund(&beweglich.kennung);
    let flaechen = |h: &Haus| {
        let (d, b) = inhalt(doc, book, h);
        fuge::im_projekt(h, fuge::aussenwaende(d, b))
    };
    let weg = fuge::schliessen(&flaechen(fest), &flaechen(beweglich), art, breite).ok_or_else(|| {
        format!(
            "{} und {} stehen sich nicht mit parallelen Außenwänden gegenüber. Lage oder Drehung zuerst anpassen.",
            ha.name, hb.name
        )
    })?;
    if weg.dist(Pt::default()) > 1e-9 {
        if mit.contains(&fest.kennung) || mit.contains(bezug) {
            return Err("Die Häuser hängen über andere Gebäudefugen schon fest zusammen und lassen sich nicht mehr verschieben. Eine der Fugen vorher entfernen.".into());
        }
        for h in book.hausgruppe.haeuser.iter_mut().filter(|h| mit.contains(&h.kennung)) {
            h.lage = rund_pt(h.lage + weg);
        }
    }
    let g = &mut book.hausgruppe;
    let kennung = match g.fugen.iter().find(|f| f.verbindet(a) && f.verbindet(b)) {
        Some(f) => f.kennung.clone(),
        None => format!("fuge-{}", g.nummer()),
    };
    let neu = Fuge { kennung, a: a.into(), b: b.into(), art, breite, stoff: stoff.into() };
    match g.fugen.iter_mut().find(|f| f.kennung == neu.kennung) {
        Some(f) => *f = neu,
        None => g.fugen.push(neu),
    }
    Ok(text)
}

/// Alles, was an Fugen und Lage der Häuser auffällt.
pub(crate) fn befunde(doc: &Doc, book: &Book) -> Vec<String> {
    let mut out = fuge::ueberschneidungen(doc, book);
    for f in &book.hausgruppe.fugen {
        for t in fuge::messen(doc, book, f).hinweise {
            if !out.contains(&t) {
                out.push(t);
            }
        }
    }
    // BIM-47: Ältere Projekte können den Außenbereich bei einem anderen Haus führen.
    for h in book.hausgruppe.haeuser.iter().skip(1) {
        for (was, _) in aussenbereich(inhalt(doc, book, h).1).iter().filter(|x| x.1) {
            out.push(format!(
                "{was} stehen bei {} und sind in den anderen Häusern nicht zu sehen. In {} neu eintragen und dort entfernen.",
                h.name, book.hausgruppe.haeuser[0].name
            ));
        }
    }
    let kalt: Vec<&str> = book.hausgruppe.haeuser.iter().filter(|h| !h.beheizt).map(|h| h.name.as_str()).collect();
    if !kalt.is_empty() {
        out.push(format!(
            "Unbeheizt: {}. Für die Nachbarhäuser gilt die Haustrennwand dort als Wand an Außenluft.",
            kalt.join(", ")
        ));
    }
    out
}

impl Plan {
    /// Prüft einen Vorgang, ohne etwas zu ändern.
    pub(crate) fn hausgruppe_pruefen(&self, v: &Vorgang) -> R<Wechsel> {
        let (doc, book, text, hinweise) = v.anwenden(&self.doc, &self.book)?;
        Ok(Wechsel { doc, book, text, hinweise, epoch: self.revision.epoch() })
    }
    pub(crate) fn hausgruppe_uebernehmen(&mut self, w: Wechsel) -> R<String> {
        if w.epoch != self.revision.epoch() {
            return Err("Das Modell wurde inzwischen geändert. Die Häuser erneut prüfen.".into());
        }
        self.try_commit_all(w.doc, w.book, false)?;
        self.note(format!("{}. Strg+Z nimmt es zurück.", w.text), false);
        Ok(w.text)
    }
    /// Prüfen und Übernehmen in einem Schritt, für Bedienung und KI-Agent.
    pub(crate) fn hausgruppe_setzen(&mut self, v: &Vorgang) -> R<String> {
        let w = self.hausgruppe_pruefen(v)?;
        self.hausgruppe_uebernehmen(w)
    }

    /// Öffnet ein anderes Haus der Gruppe zum Bearbeiten. Das Projekt ändert
    /// sich dabei nicht, der Verlauf bleibt gültig.
    pub(crate) fn haus_wechseln(&mut self, kennung: &str) -> bool {
        if aktives(&self.book) == Some(kennung) {
            return true;
        }
        if self.unsaved_tools() || self.group_active() {
            self.note("Vor dem Wechsel zu einem anderen Haus die offene Eingabe abschließen oder verwerfen.", false);
            return false;
        }
        match wechseln(&mut self.doc, &mut self.book, kennung) {
            Err(e) => {
                self.note(e, true);
                return false;
            }
            Ok(false) => return true,
            Ok(true) => {}
        }
        self.haus_gewechselt();
        true
    }
    /// BIM-47: Meldet, wenn der Außenbereich zu einem anderen Haus gehört.
    pub(crate) fn aussenbereich_offen(&mut self) -> bool {
        match aussenbereich_frei(&self.book) {
            Ok(()) => true,
            Err(e) => {
                self.note(e, true);
                false
            }
        }
    }
    /// Setzt alles zurück, was noch vom vorigen Haus stammt.
    pub(crate) fn haus_gewechselt(&mut self) {
        let (ansicht, spalt) = (self.perspective, (self.bau.gap, self.bau.cap));
        self.bereiche_zuruecksetzen();
        self.profiler = Default::default();
        self.former = Default::default();
        self.reshape = Default::default();
        self.cutter = Default::default();
        self.grips = Default::default();
        self.families = Default::default();
        self.furnishing = Default::default();
        self.revision.neue_ansicht();
        (self.bau.gap, self.bau.cap) = spalt;
        self.view.overview();
        self.view.renderer.invalidate();
        self.status_dirty.set(None);
        self.height = self.current_height();
        self.tool(Tool::Select);
        self.select(None);
        self.perspective = ansicht;
        self.fit = true;
    }
}
