//! Rolle Konstruktion. Sie bearbeitet die offenen Detailaufträge aus DET-01.
//! Zuerst gilt die Regel aus DET-06: Ein schon übernommenes Fensterdetail mit
//! gleichem Wandaufbau dient als Vorlage. Sonst fragt sie das Sprachmodell und
//! prüft die Antwort wie die Detailansicht.
use super::{
    Anfrage, Arbeit, Arbeitsquelle, Aufgabe, Beleg, Fachrolle, Gelesen, Halt, Lage, Rolle, Schritt, Vorschlag, R,
};
use crate::{
    anschlussserie::{self as serie, Vorlage},
    app::Plan,
    assistenz,
    detail::{Basis, Draft, Spec},
    kern::Kind,
    rahmen::agent::Zeile,
    studio::automatic_request,
    werkstatt::checked_group,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub(super) struct Konstruktion;
static ROLLE: Rolle = Rolle {
    name: "konstruktion",
    titel: "Konstruktion",
    zustaendig: "Offene Anschlüsse nach einer Änderung an Wand, Fenster oder Platte",
    regeln: "Übernimmt zuerst ein bestätigtes Fensterdetail mit gleichem Wandaufbau. Die Wanddicke bleibt. Brandschutz, Abdichtung und Standsicherheit prüft eine Person.",
    fachauftraege: &[],
    felder: &["windows", "walls", "history", "detailauftraege", "types", "house"],
    zeichnung: false,
    antwortform: "Geänderte Detailmaße, ein Satz zum Grund und ein offener Prüfpunkt",
};

fn nummer(a: &Aufgabe) -> R<u32> {
    a.schluessel
        .strip_prefix("detail/")
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| format!("Zu „{}“ gibt es kein Bauteil.", a.was))
}
fn basis(l: &Lage, id: u32) -> Option<Basis> {
    Basis::read(l.plan(id), id)
}
/// Detailwerte des Bauteils. Ohne eigenes Detail zählen die Fenstermaße der
/// Wand nicht, sonst hinge jedes Fenster am Detail seines Nachbarn.
fn werte(l: &Lage, b: &Basis) -> Spec {
    let mut s = l.stand.book.spec(b);
    if !b.window() || !l.stand.book.windows.contains_key(&b.id) {
        s.window_from(&Spec::for_wall(s.total()));
    }
    s
}
fn meter(mm: f32) -> String {
    format!("{:.3} m", mm / 1000.).replace('.', ",")
}
fn json(s: &Spec) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// Jüngstes übernommenes Fensterdetail, das zum Wandaufbau passt.
fn vorlage(l: &Lage, d: &Draft) -> Option<Vorlage> {
    if !d.base.window() {
        return None;
    }
    let book = &l.stand.book;
    let mut gesehen = BTreeSet::from([d.base.id]);
    book.history
        .iter()
        .rev()
        .filter(|n| n.source.window() && gesehen.insert(n.id))
        .map(|n| Vorlage::neu(&l.stand.doc, book, Some(n.id)))
        .find(|v| v.id.is_some() && !v.ausnahme(&d.was))
}

impl Arbeitsquelle for Konstruktion {
    fn aufgaben(&self, l: &Lage, h: &Halt) -> R<Vec<Aufgabe>> {
        let book = &l.stand.book;
        let mut teile: BTreeMap<u32, Vec<&'static str>> = BTreeMap::new();
        for o in &book.detailauftraege.offen {
            teile.entry(o.teil).or_default().push(o.anschluss.name());
        }
        let mut aus = Vec::new();
        for (id, namen) in teile {
            h.atempause()?;
            // Woran die Detailansicht schon arbeitet, bleibt dort.
            if l.belegt.contains(&id) {
                continue;
            }
            let Some(b) = basis(l, id) else { continue };
            // Die Anschlüsse einer Wand mit Fenstern entstehen mit deren Details.
            if !b.window() && l.plan(id).items.iter().any(|i| i.kind == Kind::Window && i.host == id) {
                continue;
            }
            aus.push(Aufgabe {
                schluessel: format!("detail/{id}"),
                rolle: ROLLE.name.into(),
                ziel: Some((book.level(id), id)),
                was: format!("{} · {}", b.code(), namen.join(", ")),
                abhaengig_von: Vec::new(),
                sperrt_blatt: true,
            });
        }
        Ok(aus)
    }
}
impl Fachrolle for Konstruktion {
    fn rolle(&self) -> &'static Rolle {
        &ROLLE
    }
    fn gelesen(&self, l: &Lage, a: &Aufgabe, bezug: Option<u32>) -> R<Option<Gelesen>> {
        // Andere Quellen dürfen Punkte nennen, die diese Rolle nicht kennt.
        let Some((id, b)) = nummer(a).ok().and_then(|id| Some((id, basis(l, id)?))) else { return Ok(None) };
        let mut aus = Gelesen::new();
        let mut dazu = |n: &str, w: String| {
            aus.insert(n.to_owned(), w);
        };
        let mut anschluesse: Vec<_> = l.stand.book.detailauftraege.fuer(id).map(|o| o.anschluss.schluessel()).collect();
        anschluesse.sort();
        dazu("Anschlüsse", anschluesse.join(", "));
        dazu("Wandhöhe", meter(b.wall_height));
        dazu("Wanddicke", meter(b.thickness));
        dazu("Aufbau und Detailmaße", json(&werte(l, &b)));
        if b.window() {
            dazu("Wand", format!("W-{:02}", b.wall));
            dazu("Fensterbreite", meter(b.width));
            dazu("Fensterhöhe", meter(b.height));
            dazu("Brüstungshöhe", meter(b.sill));
        } else {
            dazu("Wandlänge", meter(b.length));
        }
        for m in l.stand.book.detailauftraege.fuer(id).flat_map(|o| &o.jetzt) {
            if ["Versatz zur Wandachse", "Wandfuß"].contains(&m.name.as_str()) {
                dazu(&m.name, m.wert.clone());
            }
        }
        if let Some(v) = bezug {
            let wert = basis(l, v).map(|b| json(&l.stand.book.spec(&b)));
            dazu(&format!("Vorlage F-{v:02}"), wert.unwrap_or_else(|| "nicht mehr vorhanden".into()));
        }
        Ok(Some(aus))
    }
    fn arbeiten(&self, l: &Lage, a: &Aufgabe, hinweis: Option<&str>, h: &Halt) -> R<Arbeit> {
        let mut d = entwurf(l, nummer(a)?)?;
        if let Some(v) = vorlage(l, &d) {
            d.spec.window_from(&v.spec);
            if d.spec.validate(&d.base).is_ok() {
                let name = v.id.unwrap_or_default();
                d.reason = format!("Gleicher Wandaufbau wie F-{name:02}. Das dort übernommene Detail passt auch hier.");
                d.check = "Passen Rahmenlage und Fensterbank auch an dieser Stelle?".into();
                return Ok(Arbeit::Vorschlag(vorschlag(l, d, v.id)));
            }
            d.spec = d.was.clone();
        }
        h.atempause()?;
        let hinweis: Option<String> = hinweis.map(|t| t.chars().take(250).collect());
        Ok(Arbeit::Anfragen(vec![Anfrage(assistenz::anfrage(&d, hinweis.as_deref()))]))
    }
    fn auswerten(&self, l: &Lage, a: &Aufgabe, antworten: &[String], _: &Halt) -> R<Vorschlag> {
        let d = entwurf(l, nummer(a)?)?;
        let d = assistenz::parse(&d, antworten.first().ok_or("Die Antwort fehlt.")?)?;
        if d.base.window() && serie::gemeinsam(&d) {
            return Err("Nur Maße des Fensters ändern. Wand- und Bodenaufbau bleiben.".into());
        }
        if (d.spec.total() - d.base.thickness).abs() > 0.05 {
            return Err("Die Wanddicke muss gleich bleiben.".into());
        }
        Ok(vorschlag(l, d, None))
    }
}

fn entwurf(l: &Lage, id: u32) -> R<Draft> {
    let book = &l.stand.book;
    let b = basis(l, id).ok_or("Das Bauteil gibt es nicht mehr.")?;
    let mut d = Draft::new(book, b);
    d.request = automatic_request(d.base.window(), book.level(id)).into();
    if d.base.window() {
        d.request = serie::auftrag(book, &d, &Vorlage::neu(&l.stand.doc, book, None), None, &d.request);
    }
    if let Some(t) = book.detailauftraege.fuer_agent(id) {
        d.request = format!("{} {t}", d.request).chars().take(1700).collect();
    }
    Ok(d)
}

fn vorschlag(l: &Lage, d: Draft, bezug: Option<u32>) -> Vorschlag {
    let book = &l.stand.book;
    let code = d.base.code();
    let mut zeilen: Vec<Zeile> = (0..19)
        .map(|k| (k, serie::wert(&d.was, k), serie::wert(&d.spec, k)))
        .filter(|(_, alt, neu)| alt != neu)
        .map(|(k, alt, neu)| Zeile {
            titel: format!("{code} · {}", serie::feld(k)),
            vorher: Some(alt),
            nachher: Some(neu),
        })
        .collect();
    if d.was == d.spec {
        zeilen.push(Zeile {
            titel: format!("{code} · Detail an die geänderten Maße anpassen"),
            vorher: None,
            nachher: Some("Detailmaße wie bisher".into()),
        });
    } else {
        // Ein anderer Bodenaufbau wirkt auf Platte, Treppen und Höhen.
        let eigene = d.was.changes(&d.spec).len();
        zeilen.extend(d.changes().into_iter().skip(eigene).map(|t| Zeile { titel: t, vorher: None, nachher: None }));
    }
    let beleg = match bezug {
        Some(v) => Beleg::Quelle(format!("Übernommenes Detail F-{v:02} in diesem Projekt")),
        None => Beleg::Annahme("Maße vom KI-Agenten gewählt, ohne Nachweis".into()),
    };
    let art = if d.base.window() { "Fensterdetails" } else { "Wandanschlüsse" };
    let d = Arc::new(d);
    let offen = d.clone();
    Vorschlag {
        bilder: Vec::new(),
        titel: format!("Detail {}", d.base.title()),
        gruppe: format!("{art} · {}", book.level_name(book.level(d.base.id))),
        grund: d.reason.clone(),
        belege: vec![beleg],
        fragen: vec![d.check.clone()],
        zeilen,
        bezug,
        schritte: vec![Schritt::Operation(Arc::new(move |p: &mut Plan| anwenden(p, &d)))],
        aendern: Some(Arc::new(move |p: &mut Plan| oeffnen(p, &offen))),
    }
}

/// Setzt den Vorschlag auf den heutigen Stand. Innerhalb einer Gruppe darf ein
/// früheres Fenster nur seine eigenen Maße geändert haben.
fn heutig(p: &Plan, v: &Draft) -> R<Draft> {
    let id = v.base.id;
    let geaendert = || format!("{} hat sich geändert. Der Vorschlag wird neu erstellt.", v.base.title());
    let b = Basis::read(p.book.plan(&p.doc, id), id).ok_or_else(geaendert)?;
    let mut d = Draft::new(&p.book, b);
    let mut gleich = d.was.clone();
    gleich.window_from(&v.was);
    if gleich != v.was || (d.base.thickness - v.base.thickness).abs() > 0.05 {
        return Err(geaendert());
    }
    d.spec = v.spec.clone();
    d.suggested = v.suggested.clone();
    (d.ai, d.request, d.reason, d.check) = (v.ai, v.request.clone(), v.reason.clone(), v.check.clone());
    Ok(d)
}
fn anwenden(p: &mut Plan, v: &Draft) -> R<String> {
    let mut d = heutig(p, v)?;
    let (doc, book) = if d.base.window() {
        checked_group(&p.doc, &p.book, std::slice::from_ref(&d))?
    } else {
        // Ein Wanddetail lässt sich nur auf seinem Geschoss prüfen.
        let (mut doc, mut book, hier) = (p.doc.clone(), p.book.clone(), p.book.index());
        let dort = book.level(d.base.id);
        if let Some(h) = book.house.as_mut() {
            h.switch(&mut doc, dort);
        }
        d.cache = book.relevant(&d.base);
        let (mut doc, mut book) = d.checked(&doc, &book)?;
        if let Some(h) = book.house.as_mut() {
            h.switch(&mut doc, hier);
        }
        (doc, book)
    };
    p.try_commit_all(doc, book, false)?;
    Ok(format!("{}: Detail übernommen.", v.base.title()))
}
/// Öffnet die Detailansicht mit dem Vorschlag als Entwurf.
fn oeffnen(p: &mut Plan, v: &Draft) -> R<()> {
    let d = heutig(p, v)?;
    let id = d.base.id;
    p.open_detail(id);
    if !p.ng.open || p.ng.id != id {
        return Err("Zuerst die laufende Bearbeitung abschließen, dann den Vorschlag ändern.".into());
    }
    p.ng.tab = 1;
    p.ng.drafts.insert(id, d);
    Ok(())
}
