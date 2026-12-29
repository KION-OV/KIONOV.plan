//! Brandabschnitte als Verbraucher des Rechenstands aus RECH-01.
//!
//! Vier Schrittarten: Grundfläche je Abschnitt, Grenzfläche je Seitenpaar,
//! Belege je Seitenpaar und Summe. Jede Eingabe nennt Bauteil und Stand, jeder
//! Beleg seine Quelle. Eine geänderte Feuerwiderstandsangabe betrifft nur die
//! Belege ihres Paars und die Summe, nicht die Flächen.
use super::formen;
use super::grenze::{ableiten, Grenzen, Paar, Seite};
use super::{kurz, R};
use crate::detail::Book;
use crate::kern::Doc;
use crate::rechnung::{
    pruefsumme, Art, Ausgabe, Eingabe, Herkunft, Rechenmodell, Rechenstand, Verfahren, Werte,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const REGEL: (&str, &str) = (
    "KIONOV.plan Flächenermittlung ohne Aussage zur Zulässigkeit",
    "BRA-01/1",
);
const ABSCHNITT: (&str, u32) = ("Grundfläche des Brandabschnitts", 1);
const GRENZE: (&str, u32) = ("Grenzfläche zwischen zwei Seiten", 1);
const BELEGE: (&str, u32) = ("Belege zum Feuerwiderstand", 1);
const GESAMT: (&str, u32) = ("Summe der Abschnittsgrenzen", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: ABSCHNITT.0,
        version: ABSCHNITT.1,
        rechne: abschnitt,
    },
    Verfahren {
        name: GRENZE.0,
        version: GRENZE.1,
        rechne: grenze,
    },
    Verfahren {
        name: BELEGE.0,
        version: BELEGE.1,
        rechne: belege,
    },
    Verfahren {
        name: GESAMT.0,
        version: GESAMT.1,
        rechne: gesamt,
    },
    super::eigenschaften::VERFAHREN,
    super::abschottung::VERFAHREN,
];

const GRENZWERTE: [(&str, &str); 10] = [
    ("wand_laenge", "m"),
    ("wand_brutto", "m²"),
    ("wand_oeffnungen", "m²"),
    ("wand_netto", "m²"),
    ("wand_luecke", "m²"),
    ("decke_brutto", "m²"),
    ("decke_oeffnungen", "m²"),
    ("decke_fehlend", "m²"),
    ("decke_einbauten", "m²"), // BIM-47
    ("decke_netto", "m²"),
];
const BELEGWERTE: [(&str, &str); 5] = [
    ("anzahl", "1"),
    ("belegt", "1"),
    ("ungeklaert", "1"),
    ("vorhanden_kleiner", "1"),
    ("flaeche_ungeklaert", "m²"),
];

pub(crate) fn paarschluessel(p: Paar) -> String {
    format!("{}_{}", p[0].schluessel(), p[1].schluessel())
}
fn stand(daten: &impl Serialize) -> String {
    pruefsumme(daten)[..16].to_string()
}
/// Bauteilschlüssel als Herkunft. Lange Schlüssel bleiben über ihre
/// Prüfsumme eindeutig.
pub(super) fn objekt(key: &str) -> String {
    if key.chars().count() > 192 {
        format!("bauteil/{}", kurz(key))
    } else {
        key.to_string()
    }
}
fn geometrie(wert: f64, einheit: &str, key: &str, stand: &str) -> Eingabe {
    Eingabe::neu(Art::Geometrie, wert, einheit, &objekt(key), stand)
}

/// Eingaben und Rechenschritte aus der abgeleiteten Grenze.
pub(super) fn modell(g: &Grenzen, book: &Book) -> R<Rechenmodell> {
    let mut m = Rechenmodell::default();
    for a in book.brandschutz.abschnitte.values() {
        let mut e = Vec::new();
        for r in g.raeume.iter().filter(|r| r.abschnitt == Some(a.id)) {
            let id = kurz(&r.key);
            let form = stand(&r.punkte);
            for (name, wert) in [("flaeche", r.flaeche), ("abzug", r.abzug)] {
                let key = format!("geschoss/{}/raum/{id}/{name}", r.ebene);
                m.eingabe(
                    key.clone(),
                    geometrie(wert, "m²", &format!("raum/{id}"), &form),
                );
                e.push(key);
            }
        }
        m.schritt(
            &format!("abschnitt_{}", a.id),
            ABSCHNITT,
            REGEL,
            e,
            &[("grundflaeche", "m²"), ("raeume", "1"), ("geschosse", "1")],
        );
    }
    let mut summe = Vec::new();
    for paar in g.paare() {
        let ps = paarschluessel(paar);
        let e = grenzeingaben(g, paar, &ps, &mut m);
        let name = format!("grenze_{ps}");
        m.schritt(&name, GRENZE, REGEL, e, &GRENZWERTE);
        for (wert, _) in GRENZWERTE {
            summe.push(format!("{name}.{wert}"));
        }
    }
    belegschritte(g, book, &mut m, &mut summe);
    super::eigenschaften::schritte(g, book, &mut m); // BRA-02
    let mut ergebnisse = vec![
        ("netto_innen", "m²"),
        ("netto_aussen", "m²"),
        ("offen", "m²"),
        ("bauteile", "1"),
        ("ungeklaert", "1"),
        ("luecken", "1"),
    ];
    m.eingabe(
        "luecken/anzahl",
        geometrie(
            g.luecken.len() as f64,
            "1",
            "Abschnittsgrenzen",
            "abgeleitet",
        ),
    );
    summe.push("luecken/anzahl".into());
    if let Some(d) = &g.durchdringungen {
        m.eingabe(
            "durchdringungen/anzahl",
            geometrie(d.len() as f64, "1", "Leitungsnetz", "abgeleitet"),
        );
        summe.push("durchdringungen/anzahl".into());
        ergebnisse.push(("durchdringungen", "1"));
    }
    m.schritt("gesamt", GESAMT, REGEL, summe, &ergebnisse);
    Ok(m)
}

fn grenzeingaben(g: &Grenzen, paar: Paar, ps: &str, m: &mut Rechenmodell) -> Vec<String> {
    let mut e = Vec::new();
    let mut laufend: BTreeMap<&str, usize> = BTreeMap::new();
    let mut dazu = |key: String, eingabe: Eingabe| {
        m.eingabe(key.clone(), eingabe);
        e.push(key);
    };
    for w in g.waende.iter().filter(|w| w.paar == paar) {
        let n = laufend.entry(w.key.as_str()).or_default();
        *n += 1;
        let id = format!("{ps}/wandteil/{}", kurz(&format!("{}#{n}", w.key)));
        let form = stand(&(w.a, w.b, w.hoehe, w.licht));
        for (name, wert) in [
            ("laenge", w.laenge()),
            ("hoehe", w.hoehe),
            ("licht", w.licht),
        ] {
            dazu(format!("{id}/{name}"), geometrie(wert, "m", &w.key, &form));
        }
        for o in &w.oeffnungen {
            let form = stand(&(o.von, o.bis, o.unten, o.oben));
            for (name, wert) in [("breite", o.bis - o.von), ("hoehe", o.oben - o.unten)] {
                dazu(
                    format!("{id}/oeffnung/{}/{name}", kurz(&o.key)),
                    geometrie(wert, "m", &o.key, &form),
                );
            }
        }
    }
    for d in g.decken.iter().filter(|d| d.paar == paar) {
        let id = format!("{ps}/deckenteil/{}", kurz(&d.key));
        for (name, f) in [
            ("flaeche", &d.flaeche),
            ("offen", &d.offen),
            ("fehlt", &d.fehlt),
        ] {
            dazu(
                format!("{id}/{name}"),
                geometrie(formen::flaeche(f), "m²", &d.key, &stand(f)),
            );
        }
        // BIM-47: Ohne Einbauten bleibt die Eingaberevision wie bisher.
        if !d.einbauten.is_empty() {
            let f: Vec<_> = d.einbauten.iter().map(|e| (&e.key, &e.formen)).collect();
            dazu(format!("{id}/einbauten"), geometrie(d.einbauflaeche(), "m²", &d.key, &stand(&f)));
        }
    }
    e
}

/// Außenbauteile gehen nur ein, wenn zu ihnen ein Beleg vorliegt. Sonst wäre
/// jede Außenwand ein offener Punkt.
fn belegschritte(g: &Grenzen, book: &Book, m: &mut Rechenmodell, summe: &mut Vec<String>) {
    let mut je_paar: BTreeMap<Paar, Vec<String>> = BTreeMap::new();
    for b in g.bauteile(book) {
        let angabe = book.brandschutz.angaben.get(&b.key);
        if b.paar[1] == Seite::Aussen && angabe.is_none() {
            continue;
        }
        let id = format!("{}/beleg/{}", paarschluessel(b.paar), kurz(&b.key));
        let e = je_paar.entry(b.paar).or_default();
        let mut dazu = |name: &str, eingabe: Eingabe| {
            let key = format!("{id}/{name}");
            m.eingabe(key.clone(), eingabe);
            e.push(key);
        };
        // Leitungen haben keine Fläche und zählen als Stück mit 0 m².
        let f = b.flaeche.unwrap_or(0.);
        dazu("flaeche", geometrie(f, "m²", &b.key, &stand(&f)));
        let Some(a) = angabe else { continue };
        for (name, w) in [("anforderung", &a.anforderung), ("vorhanden", &a.vorhanden)] {
            if let Some(w) = w {
                let mut eingabe = geometrie(w.minuten, "min", &b.key, &w.herkunft());
                eingabe.art = if name == "anforderung" {
                    Art::Randbedingung
                } else {
                    Art::Kennwert
                };
                dazu(name, eingabe);
            }
        }
    }
    for (paar, e) in je_paar {
        let name = format!("belege_{}", paarschluessel(paar));
        m.schritt(&name, BELEGE, REGEL, e, &BELEGWERTE);
        for (wert, _) in BELEGWERTE {
            summe.push(format!("{name}.{wert}"));
        }
    }
}

fn abschnitt(w: &Werte) -> R<Ausgabe> {
    let mut geschosse: BTreeMap<String, f64> = BTreeMap::new();
    let (mut summe, mut raeume) = (0., 0.);
    for k in w.schluessel() {
        let Some(stamm) = k.strip_suffix("/flaeche") else {
            continue;
        };
        let netto = w.get(k, "m²")? - w.get(&format!("{stamm}/abzug"), "m²")?;
        summe += netto;
        raeume += 1.;
        let ebene = k.split('/').nth(1).unwrap_or("0");
        *geschosse.entry(ebene.to_string()).or_insert(0.) += netto;
    }
    let mut a = Ausgabe::default();
    a.wert("grundflaeche", summe)
        .wert("raeume", raeume)
        .wert("geschosse", geschosse.len() as f64);
    for (ebene, f) in geschosse {
        a.zwischenwert(&format!("geschoss_{ebene}"), f, "m²");
    }
    Ok(a)
}

fn grenze(w: &Werte) -> R<Ausgabe> {
    let mut a = Ausgabe::default();
    let mut s = [0_f64; 8];
    for k in w.schluessel() {
        if let Some(teil) = k.strip_suffix("/laenge") {
            let l = w.get(k, "m")?;
            let h = w.get(&format!("{teil}/hoehe"), "m")?;
            let licht = w.get(&format!("{teil}/licht"), "m")?;
            let vor = format!("{teil}/oeffnung/");
            let mut ab = 0.;
            for o in w.schluessel().filter(|o| o.starts_with(&vor)) {
                if let Some(o) = o.strip_suffix("/breite") {
                    ab +=
                        w.get(&format!("{o}/breite"), "m")? * w.get(&format!("{o}/hoehe"), "m")?;
                }
            }
            s[0] += l;
            s[1] += l * h;
            s[2] += ab;
            s[3] += l * (licht - h).max(0.);
            a.zwischenwert(&format!("{teil}/netto"), l * h - ab, "m²");
        } else if let Some(teil) = k.strip_suffix("/flaeche") {
            let f = w.get(k, "m²")?;
            let offen = w.get(&format!("{teil}/offen"), "m²")?;
            let fehlt = w.get(&format!("{teil}/fehlt"), "m²")?;
            s[4] += f;
            s[5] += offen;
            let einbauten = w.optional(&format!("{teil}/einbauten"), "m²")?.unwrap_or(0.);
            s[6] += fehlt;
            s[7] += einbauten;
            a.zwischenwert(&format!("{teil}/netto"), f - offen - fehlt - einbauten, "m²");
        }
    }
    a.wert("wand_laenge", s[0])
        .wert("wand_brutto", s[1])
        .wert("wand_oeffnungen", s[2])
        .wert("wand_netto", s[1] - s[2])
        .wert("wand_luecke", s[3])
        .wert("decke_brutto", s[4])
        .wert("decke_oeffnungen", s[5])
        .wert("decke_fehlend", s[6])
        .wert("decke_einbauten", s[7])
        .wert("decke_netto", s[4] - s[5] - s[6] - s[7]);
    Ok(a)
}

fn belege(w: &Werte) -> R<Ausgabe> {
    let mut a = Ausgabe::default();
    let (mut anzahl, mut belegt, mut kleiner, mut offen) = (0., 0., 0., 0.);
    for k in w.schluessel() {
        let Some(teil) = k.strip_suffix("/flaeche") else {
            continue;
        };
        anzahl += 1.;
        let soll = w.optional(&format!("{teil}/anforderung"), "min")?;
        let ist = w.optional(&format!("{teil}/vorhanden"), "min")?;
        match (soll, ist) {
            (Some(soll), Some(ist)) => {
                belegt += 1.;
                if ist < soll {
                    kleiner += 1.;
                }
                a.zwischenwert(&format!("{teil}/differenz"), ist - soll, "min");
            }
            _ => offen += w.get(k, "m²")?,
        }
    }
    if anzahl > belegt {
        a.warnung(format!(
            "{} von {anzahl} Bauteilen ungeklärt: Anforderung oder vorhandener Feuerwiderstand ohne Beleg.",
            anzahl - belegt
        ));
    }
    if kleiner > 0. {
        a.warnung(format!(
            "Bei {kleiner} Bauteilen ist der belegte Wert kleiner als die belegte Anforderung. Reiner Zahlenvergleich."
        ));
    }
    a.wert("anzahl", anzahl)
        .wert("belegt", belegt)
        .wert("ungeklaert", anzahl - belegt)
        .wert("vorhanden_kleiner", kleiner)
        .wert("flaeche_ungeklaert", offen);
    Ok(a)
}

fn gesamt(w: &Werte) -> R<Ausgabe> {
    let (mut innen, mut aussen, mut offen) = (0., 0., 0.);
    let (mut bauteile, mut ungeklaert) = (0., 0.);
    for k in w.schluessel() {
        let Some((schritt, wert)) = k.rsplit_once('.') else {
            continue;
        };
        match wert {
            "wand_netto" | "decke_netto" => {
                let v = w.get(k, "m²")?;
                if schritt.ends_with("_aussen") {
                    aussen += v;
                } else {
                    innen += v;
                }
            }
            "wand_luecke" | "decke_oeffnungen" | "decke_fehlend" => offen += w.get(k, "m²")?,
            "anzahl" => bauteile += w.get(k, "1")?,
            "ungeklaert" => ungeklaert += w.get(k, "1")?,
            _ => {}
        }
    }
    let mut a = Ausgabe::default();
    a.wert("netto_innen", innen)
        .wert("netto_aussen", aussen)
        .wert("offen", offen)
        .wert("bauteile", bauteile)
        .wert("ungeklaert", ungeklaert)
        .wert("luecken", w.get("luecken/anzahl", "1")?);
    match w.optional("durchdringungen/anzahl", "1")? {
        Some(n) => {
            a.wert("durchdringungen", n);
        }
        None => {
            a.warnung("Durchdringungen nicht geprüft, das Leitungsnetz ist nicht auswertbar.");
        }
    }
    Ok(a)
}

/// Abgeleitete Grenze und gerechneter Stand zu einem Modellstand.
#[derive(Clone, Debug)]
pub(crate) struct Auswertung {
    pub grenzen: Grenzen,
    /// Vergleich der belegten Eigenschaften je Bauteil (BRA-02).
    pub befunde: Vec<super::eigenschaften::Befund>,
    /// Leitungsdurchgänge mit ihrer Abschottung (BRA-04).
    pub stellen: Vec<super::abschottung::Stelle>,
    pub rechenstand: Rechenstand,
    /// Prüfsumme aller Eingaben. Gleiche Eingaben, gleiche Revision.
    pub eingaberevision: String,
    /// Schritte, die bei dieser Auswertung neu gerechnet wurden.
    #[cfg_attr(not(test), allow(dead_code))]
    pub neu: BTreeSet<String>,
}
impl Auswertung {
    pub fn wert(&self, bezug: &str) -> f64 {
        self.rechenstand.wert(bezug).unwrap_or(0.)
    }
}

/// Leitet die Grenze ab und rechnet nur, was sich gegenüber `vorher`
/// geändert hat.
pub(crate) fn auswerten(doc: &Doc, book: &Book, vorher: Option<Rechenstand>) -> R<Auswertung> {
    let grenzen = ableiten(doc, book);
    let mut m = modell(&grenzen, book)?;
    let stellen = super::abschottung::stellen(doc, book, &grenzen);
    super::abschottung::schritt(&stellen, book, &mut m); // BRA-04
    let eingaberevision = stand(&m.eingaben);
    let index = book.meta.revision.trim();
    m.fachmodell = Some(Herkunft {
        objekt: format!("Brandabschnitte {eingaberevision}"),
        stand: if index.is_empty() {
            "ohne Planindex".into()
        } else {
            index.chars().take(192).collect()
        },
    });
    let mut rechenstand = vorher.unwrap_or_default();
    rechenstand.uebernehme(m)?;
    let neu = rechenstand.rechne(VERFAHREN)?.into_iter().collect();
    let befunde = super::eigenschaften::befunde(book, &grenzen);
    Ok(Auswertung {
        grenzen,
        befunde,
        stellen,
        rechenstand,
        eingaberevision,
        neu,
    })
}
