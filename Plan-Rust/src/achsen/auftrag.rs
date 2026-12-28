//! Gemeinsame Fachoperation für das Achsraster. Maus, Zahleneingabe und
//! KI-Agent senden denselben Auftrag. Er wird vollständig geprüft, bevor sich
//! das Projekt ändert, und ist ein Schritt im Verlauf (Strg+Z).
use super::bindung::{binden, orte, Glied, HALTEWEITE};
use super::folgen::{nachziehen, Folgen};
use super::{
    freier_name, hauptname, pruefe_name, zahl, Achse, Achsraster, Raster, Schar, ACHSEN, MINDEST, RASTER, R, UEBERSTAND,
};
use crate::app::Plan;
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

fn ja() -> bool {
    true
}
fn ueberstand() -> f64 {
    UEBERSTAND
}

/// Achse mit Bezeichnung und Abstand vom Ursprung des Rasters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Achsort {
    pub name: String,
    pub lage: f64,
    #[serde(default)]
    pub zwischen: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "auftrag", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Neues Raster aus Feldweiten. Ein weiteres Raster ist ein Teilraster.
    Anlegen {
        ursprung: Pt,
        #[serde(default)]
        drehung: f64,
        /// Felder zwischen den Achsen 1, 2, 3 in Metern.
        felder_zahlen: Vec<f64>,
        /// Felder zwischen den Achsen A, B, C in Metern.
        felder_buchstaben: Vec<f64>,
        /// Bauteile, die schon genau auf den Achsen liegen, gleich binden.
        #[serde(default = "ja")]
        binden: bool,
    },
    /// Raster mit eigenen Bezeichnungen und Lagen, etwa aus einer IFC-Datei.
    Uebernehmen {
        name: String,
        ursprung: Pt,
        #[serde(default)]
        drehung: f64,
        zahlen: Vec<Achsort>,
        buchstaben: Vec<Achsort>,
        #[serde(default = "ueberstand")]
        ueberstand: f64,
        #[serde(default = "ja")]
        binden: bool,
    },
    /// Neue Achse. Zwischen zwei Achsen ist es ohne Angabe eine Zwischenachse.
    Achse {
        raster: u32,
        schar: Schar,
        lage: f64,
        #[serde(default)]
        zwischen: Option<bool>,
        #[serde(default)]
        name: Option<String>,
    },
    /// Verschiebt eine Achse samt gebundener Bauteile. Mit `folgende` rücken
    /// alle höheren Achsen der Schar um dasselbe Maß, ihre Felder bleiben.
    Verschieben {
        achse: String,
        um: f64,
        #[serde(default)]
        folgende: bool,
    },
    Umbenennen { achse: String, name: String },
    /// Zählt die Hauptachsen einer Schar neu, Zwischenachsen heißen danach.
    Nummerieren { raster: u32, schar: Schar, ab: String },
    AchseEntfernen { achse: String },
    /// Lage, Drehung oder Überstand des ganzen Rasters.
    Raster {
        raster: u32,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        ursprung: Option<Pt>,
        #[serde(default)]
        drehung: Option<f64>,
        #[serde(default)]
        ueberstand: Option<f64>,
    },
    RasterEntfernen { raster: u32 },
    /// Bindet Bauteile an die nächsten Achsen bis zu diesem Abstand. Ohne
    /// Bauteile gilt der Auftrag für alle, die genau auf Achsen liegen.
    Binden {
        #[serde(default)]
        bauteile: Vec<Glied>,
        #[serde(default)]
        bis: f64,
    },
    /// Löst Bindungen. Die Bauteile bleiben stehen.
    Loesen { bauteile: Vec<Glied> },
    /// Neue Bauteile auf Achsen von selbst binden.
    Automatik { an: bool },
}

/// Neuer Stand nach einem Auftrag.
#[derive(Clone, Debug)]
pub(crate) struct Ergebnis {
    pub doc: Doc,
    pub book: Book,
    pub text: String,
    pub folgen: Folgen,
}

impl Auftrag {
    /// Einstieg für Agenten.
    pub(crate) fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Auftrag zum Achsraster unlesbar: {e}"))
    }

    /// Vorprüfung ohne Bauteile, schnell genug für jedes Bild.
    pub(crate) fn vorpruefen(&self, doc: &Doc, book: &Book) -> R<String> {
        let mut a = book.achsen.clone();
        let text = self.achsen(&mut a, doc, book)?;
        a.pruefe().map(|()| text)
    }

    /// Reine Fachoperation ohne Seiteneffekt.
    pub(crate) fn anwenden(&self, doc: &Doc, book: &Book) -> R<Ergebnis> {
        self.rechnen(doc, book).map_err(|e| {
            let punkt = if e.ends_with('.') { "" } else { "." };
            format!("{e}{punkt} Keine Änderung.")
        })
    }

    fn rechnen(&self, doc: &Doc, book: &Book) -> R<Ergebnis> {
        let mut a = book.achsen.clone();
        let mut text = self.achsen(&mut a, doc, book)?;
        if a == book.achsen {
            return Err("Das Achsraster ist schon so eingestellt".into());
        }
        a.pruefe()?;
        let (mut d, mut b) = (doc.clone(), book.clone());
        b.achsen = a;
        let folgen = nachziehen(doc, book, &mut d, &mut b)?;
        if matches!(self, Self::Verschieben { .. } | Self::Raster { .. }) {
            text = format!("{text} · {}", folgen.text());
        }
        Ok(Ergebnis { doc: d, book: b, text, folgen })
    }

    /// Ändert nur die Achsen und Bindungen, noch keine Bauteile. Damit rechnet
    /// auch die Vorschau beim Ziehen.
    pub(super) fn achsen(&self, a: &mut Achsraster, doc: &Doc, book: &Book) -> R<String> {
        Ok(match self {
            Self::Anlegen { ursprung, drehung, felder_zahlen, felder_buchstaben, binden: gleich } => {
                if a.raster.len() >= RASTER {
                    return Err(format!("Ein Projekt hat höchstens {RASTER} Achsraster."));
                }
                let id = a.raster.iter().map(|r| r.id).max().unwrap_or(0) + 1;
                let (mut nr, mut namen) = (a.naechste_id(), a.namen());
                let mut schar = |s: Schar, felder: &[f64]| -> R<Vec<Achse>> {
                    if felder.len() >= ACHSEN {
                        return Err(format!("Ein Raster hat höchstens {ACHSEN} Achsen je Richtung."));
                    }
                    let mut v = Vec::new();
                    let mut lage = 0.;
                    for f in std::iter::once(&0.).chain(felder) {
                        if !f.is_finite() || (!v.is_empty() && *f < MINDEST) {
                            return Err("Jedes Feld ist mindestens 10 cm breit. Die Feldweiten prüfen.".into());
                        }
                        lage += f;
                        let name = freier_name(s, &namen);
                        namen.insert(name.to_lowercase());
                        v.push(Achse { id: nr, name, lage: rund(lage), zwischen: false });
                        nr += 1;
                    }
                    Ok(v)
                };
                let zahlen = schar(Schar::Zahlen, felder_zahlen)?;
                let buchstaben = schar(Schar::Buchstaben, felder_buchstaben)?;
                let name = if id == 1 { "Raster 1".to_owned() } else { format!("Teilraster {id}") };
                let anzahl = (zahlen.len(), buchstaben.len());
                a.raster.push(Raster {
                    id,
                    name: name.clone(),
                    ursprung: *ursprung,
                    drehung: drehung.rem_euclid(360.),
                    zahlen,
                    buchstaben,
                    ueberstand: UEBERSTAND,
                });
                a.pruefe()?;
                let dazu = gleich_binden(*gleich, a, doc, book);
                format!("{name} mit {} × {} Achsen angelegt{dazu}", anzahl.0, anzahl.1)
            }
            Self::Uebernehmen { name, ursprung, drehung, zahlen, buchstaben, ueberstand, binden: gleich } => {
                let id = a.raster.iter().map(|r| r.id).max().unwrap_or(0) + 1;
                let mut nr = a.naechste_id();
                let mut namen = a.namen();
                namen.extend(zahlen.iter().chain(buchstaben).map(|x| x.name.trim().to_lowercase()));
                let mut schar = |s: Schar, v: &[Achsort]| -> Vec<Achse> {
                    let mut v: Vec<Achse> = v
                        .iter()
                        .map(|x| {
                            // Achsen ohne Bezeichnung erhalten die nächste freie.
                            let name = if x.name.trim().is_empty() { freier_name(s, &namen) } else { x.name.trim().to_owned() };
                            namen.insert(name.to_lowercase());
                            nr += 1;
                            Achse { id: nr - 1, name, lage: rund(x.lage), zwischen: x.zwischen }
                        })
                        .collect();
                    v.sort_by(|a, b| a.lage.total_cmp(&b.lage));
                    v
                };
                let (zahlen, buchstaben) = (schar(Schar::Zahlen, zahlen), schar(Schar::Buchstaben, buchstaben));
                let anzahl = (zahlen.len(), buchstaben.len());
                if !drehung.is_finite() {
                    return Err("Bitte einen Winkel in Grad eingeben.".into());
                }
                a.raster.push(Raster {
                    id,
                    name: name.trim().into(),
                    ursprung: *ursprung,
                    drehung: drehung.rem_euclid(360.),
                    zahlen,
                    buchstaben,
                    ueberstand: *ueberstand,
                });
                a.pruefe()?;
                let dazu = gleich_binden(*gleich, a, doc, book);
                format!("{} mit {} × {} Achsen übernommen{dazu}", name.trim(), anzahl.0, anzahl.1)
            }
            Self::Achse { raster, schar, lage, zwischen, name } => {
                let mut namen = a.namen();
                let id = a.naechste_id();
                if !lage.is_finite() {
                    return Err("Für die Lage der Achse fehlt eine gültige Länge.".into());
                }
                let lage = rund(*lage);
                let r = a.raster_mut(*raster)?;
                let v = r.schar_mut(*schar);
                let ort = v.partition_point(|x| x.lage < lage);
                let innen = ort > 0 && ort < v.len();
                let zwischen = zwischen.unwrap_or(innen);
                if zwischen && !innen {
                    return Err("Eine Zwischenachse liegt immer zwischen zwei Achsen.".into());
                }
                let name = match name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
                    Some(n) => n.to_owned(),
                    None if zwischen => {
                        let davor = v[..ort].iter().rev().find(|x| !x.zwischen).ok_or("Vor der Zwischenachse fehlt eine Hauptachse.")?;
                        zwischenname(&davor.name, &mut namen)
                    }
                    None => freier_name(*schar, &namen),
                };
                v.insert(ort, Achse { id, name: name.clone(), lage, zwischen });
                let art = if zwischen { "Zwischenachse" } else { "Achse" };
                let felder: Vec<String> = [ort.checked_sub(1), Some(ort + 1)]
                    .into_iter()
                    .flatten()
                    .filter_map(|i| v.get(i))
                    .map(|n| format!("{} m bis Achse {}", zahl((n.lage - lage).abs(), 2), n.name))
                    .collect();
                format!("{art} {name} angelegt · {}", felder.join(" · "))
            }
            Self::Verschieben { achse, um, folgende } => {
                if !um.is_finite() || um.abs() < 5e-4 {
                    return Err("Die Verschiebung beträgt mindestens 1 mm.".into());
                }
                let (raster, schar, id) = {
                    let (r, s, x) = a.achse(achse)?;
                    (r.id, s, x.id)
                };
                let v = a.raster_mut(raster)?.schar_mut(schar);
                let i = v.iter().position(|x| x.id == id).unwrap_or(0);
                let name = v[i].name.clone();
                let ende = if *folgende { v.len() } else { i + 1 };
                for x in &mut v[i..ende] {
                    x.lage = rund(x.lage + um);
                }
                // Nachbarn dürfen sich nicht überholen.
                let eng = |v: &[Achse], j: usize| v[j + 1].lage - v[j].lage < MINDEST - 1e-9;
                let grenze = [i.checked_sub(1), Some(ende - 1)].into_iter().flatten().filter(|j| j + 1 < v.len()).find(|&j| eng(v, j));
                if let Some(j) = grenze {
                    let nachbar = if j < i { &v[j].name } else { &v[j + 1].name };
                    return Err(format!(
                        "Achse {name} käme näher als 10 cm an Achse {nachbar} oder darüber hinaus. Weniger verschieben oder zuerst Achse {nachbar} bewegen."
                    ));
                }
                let mehr = if *folgende && ende - i > 1 { " mit allen folgenden Achsen" } else { "" };
                let richtung = match (schar, *um > 0.) {
                    (Schar::Zahlen, true) => "nach rechts",
                    (Schar::Zahlen, false) => "nach links",
                    (Schar::Buchstaben, true) => "nach unten",
                    (Schar::Buchstaben, false) => "nach oben",
                };
                // Bei gedrehten Rastern sagen rechts und unten nichts.
                let richtung = if a.raster(raster)?.drehung == 0. {
                    richtung.to_owned()
                } else {
                    format!("zu den {} Achsen", if *um > 0. { "höheren" } else { "niedrigeren" })
                };
                format!("Achse {name}{mehr} um {} m {richtung} verschoben", zahl(um.abs(), 3))
            }
            Self::Umbenennen { achse, name } => {
                let id = a.achse(achse)?.2.id;
                let neu = name.trim().to_owned();
                pruefe_name(&neu)?;
                let mut alt = String::new();
                for x in a.raster.iter_mut().flat_map(|r| r.zahlen.iter_mut().chain(&mut r.buchstaben)).filter(|x| x.id == id) {
                    alt = std::mem::replace(&mut x.name, neu.clone());
                }
                format!("Achse {alt} heißt jetzt {neu}")
            }
            Self::Nummerieren { raster, schar, ab } => {
                let start = (0..RASTER * ACHSEN)
                    .find(|&n| super::gleich(&hauptname(*schar, n), ab.trim()))
                    .ok_or_else(|| format!("Ab „{}“ lässt sich nicht weiterzählen. Möglich sind Zahlen ab 1 oder Buchstaben ab A.", ab.trim()))?;
                let r = a.raster_mut(*raster)?;
                let v = r.schar_mut(*schar);
                let (mut n, mut k) = (start, 0);
                for x in v.iter_mut() {
                    if x.zwischen {
                        k += 1;
                        x.name = format!("{}.{k}", hauptname(*schar, n - 1));
                    } else {
                        x.name = hauptname(*schar, n);
                        (n, k) = (n + 1, 0);
                    }
                }
                format!("Achsen {} bis {} neu bezeichnet", v[0].name, v[v.len() - 1].name)
            }
            Self::AchseEntfernen { achse } => {
                let (raster, schar, id, name) = {
                    let (r, s, x) = a.achse(achse)?;
                    (r.id, s, x.id, x.name.clone())
                };
                let v = a.raster_mut(raster)?.schar_mut(schar);
                if v.len() == 1 {
                    return Err(format!("Achse {name} ist die letzte in ihrer Richtung. Statt der Achse das ganze Raster entfernen."));
                }
                v.retain(|x| x.id != id);
                // Am Rand kann keine Zwischenachse stehen bleiben.
                if let Some(x) = v.iter().find(|x| x.zwischen).filter(|_| v[0].zwischen || v[v.len() - 1].zwischen) {
                    return Err(format!("Neben Achse {name} steht die Zwischenachse {}. Diese zuerst entfernen.", x.name));
                }
                let n = a.gebunden(id);
                bindungen_kuerzen(a, &[id].into());
                format!("Achse {name} entfernt{}", geloest(n))
            }
            Self::Raster { raster, name, ursprung, drehung, ueberstand } => {
                let r = a.raster_mut(*raster)?;
                if let Some(n) = name {
                    r.name = n.trim().into();
                }
                if let Some(u) = ursprung {
                    r.ursprung = *u;
                }
                if let Some(w) = drehung {
                    if !w.is_finite() {
                        return Err("Bitte einen Winkel in Grad eingeben.".into());
                    }
                    r.drehung = w.rem_euclid(360.);
                }
                if let Some(u) = ueberstand {
                    r.ueberstand = *u;
                }
                format!("{} geändert", r.name)
            }
            Self::RasterEntfernen { raster } => {
                let r = a.raster(*raster)?.clone();
                let ids: BTreeSet<u32> = r.linien().map(|(_, x, _)| x.id).collect();
                let n = a.bindungen.values().filter(|b| b.achsen().any(|x| ids.contains(&x))).count();
                a.raster.retain(|x| x.id != *raster);
                bindungen_kuerzen(a, &ids);
                format!("{} entfernt{}", r.name, geloest(n))
            }
            Self::Binden { bauteile, bis } => {
                if !(0. ..=HALTEWEITE).contains(bis) {
                    return Err("Gebunden wird bis zu einem Abstand von 1 m.".into());
                }
                if a.raster.is_empty() {
                    return Err("Es gibt noch kein Achsraster. Zuerst ein Raster anlegen.".into());
                }
                if bauteile.is_empty() {
                    let n = alle_binden(a, doc, book);
                    if n == 0 {
                        return Err("Kein weiteres Bauteil liegt genau auf einer Achse.".into());
                    }
                    if n == 1 { "1 Bauteil an Achsen gebunden".into() } else { format!("{n} Bauteile an Achsen gebunden") }
                } else {
                    let (linien, alle) = (a.linien(), orte(doc, book));
                    for g in bauteile {
                        let o = alle.get(g).ok_or_else(|| fehlt(g, book))?;
                        let b = binden(&linien, o, *bis)
                            .ok_or_else(|| format!("{} liegt an keiner Achse. Näher heranrücken oder eine Achse ergänzen.", g.titel(book)))?;
                        a.bindungen.insert(g.clone(), b);
                    }
                    match &bauteile[..] {
                        [g] => format!("{} an {} gebunden", g.titel(book), a.bindungen[g].text(a)),
                        v => format!("{} Bauteile an Achsen gebunden", v.len()),
                    }
                }
            }
            Self::Loesen { bauteile } => {
                if bauteile.is_empty() {
                    return Err("Es fehlt das Bauteil, das frei werden soll.".into());
                }
                for g in bauteile {
                    a.bindungen.remove(g).ok_or_else(|| format!("{} hängt an keiner Achse.", g.titel(book)))?;
                }
                match &bauteile[..] {
                    [g] => format!("{} von den Achsen gelöst und bleibt stehen", g.titel(book)),
                    v => format!("{} Bauteile von den Achsen gelöst, sie bleiben stehen", v.len()),
                }
            }
            Self::Automatik { an } => {
                a.automatisch = *an;
                if *an { "Neue Bauteile auf Achsen werden gebunden".into() } else { "Neue Bauteile bleiben frei".into() }
            }
        })
    }

    /// Übernimmt den Auftrag als einen zurücknehmbaren Schritt.
    pub(crate) fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() || p.job.is_some() {
            return Err("Laufende Änderung zuerst abschließen.".into());
        }
        let Ergebnis { doc, mut book, mut text, folgen } = self.anwenden(&p.doc, &p.book)?;
        // Automatisch gestellte Möbel folgen den Wänden wie bei jeder Wandänderung.
        for &i in folgen.geschosse.iter().filter(|_| folgen.waende > 0) {
            let mut m = crate::moebel::follow(&p.doc, &p.book, &doc, &book, i);
            if p.furnishing.freeze {
                m.hold();
            }
            if !m.blocked.is_empty() {
                text.push_str(&format!(" · {}: {} Möbel stehen im Weg, Stellplatz prüfen", book.level_name(i), m.blocked.len()));
            }
            m.apply(&mut book, false)?;
            m.follow_fridges(&doc, &mut book, i)?;
        }
        p.commit_followed(doc, book, folgen.waende > 0)?;
        let hinweise = folgen.hinweise.iter().map(|h| format!(" {h}")).collect::<String>();
        p.note(format!("{text}. Strg+Z nimmt es zurück.{hinweise}"), false);
        Ok(text)
    }
}

/// Auf ein Tausendstel Millimeter, damit Feldweiten glatt bleiben.
pub(super) fn rund(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}
fn geloest(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => " · 1 Bauteil ist dort frei und bleibt stehen".into(),
        n => format!(" · {n} Bauteile sind dort frei und bleiben stehen"),
    }
}
fn fehlt(g: &Glied, book: &Book) -> String {
    let wand = match g {
        Glied::Fundament(id) => book.volumes.footings.items.iter().find(|f| f.id == *id).and_then(|f| f.tie.as_ref()),
        _ => None,
    };
    match wand {
        Some(t) => format!("{} hängt an Wand W-{:02} und folgt ihr. Die Wand an die Achse binden.", g.titel(book), t.number),
        None => format!("{} gibt es nicht.", g.titel(book)),
    }
}
/// „2.1“, „2.2“ nach der Hauptachse 2.
fn zwischenname(davor: &str, vergeben: &mut BTreeSet<String>) -> String {
    (1..=ACHSEN)
        .map(|k| format!("{davor}.{k}"))
        .find(|n| vergeben.insert(n.to_lowercase()))
        .unwrap_or_else(|| format!("{davor}."))
}
/// Bindet alle noch freien Bauteile, die genau auf Achsen liegen.
fn alle_binden(a: &mut Achsraster, doc: &Doc, book: &Book) -> usize {
    let linien = a.linien();
    let mut n = 0;
    for (g, o) in orte(doc, book) {
        if a.bindungen.contains_key(&g) {
            continue;
        }
        if let Some(b) = binden(&linien, &o, 0.) {
            a.bindungen.insert(g, b);
            n += 1;
        }
    }
    n
}
fn gleich_binden(an: bool, a: &mut Achsraster, doc: &Doc, book: &Book) -> String {
    match if an { alle_binden(a, doc, book) } else { 0 } {
        0 => String::new(),
        1 => " · 1 Bauteil gebunden".into(),
        n => format!(" · {n} Bauteile gebunden"),
    }
}
/// Entfernt die Halte an gelöschten Achsen.
fn bindungen_kuerzen(a: &mut Achsraster, ids: &BTreeSet<u32>) {
    for b in a.bindungen.values_mut() {
        for p in &mut b.punkte {
            p.retain(|h| !ids.contains(&h.achse));
        }
    }
    a.bindungen.retain(|_, b| !b.leer());
}
