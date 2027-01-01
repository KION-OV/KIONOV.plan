//! Übergang von den einzelnen Prüfstellen zu den ausführbaren Fachoperationen.
use super::*;
use crate::{
    ausbau::{Art, Ort},
    offenliste::{Eintrag, Rolle as Fach, Ziel},
};
use serde_json::json;

pub(super) struct Quelle;

const PLAN: &str = "plaene/ausfuehrung";
const PLANROLLE: Rolle = Rolle {
    name: "plaene",
    titel: "Pläne",
    zustaendig: "Ausführungspläne und Planliste",
    regeln: "Der heutige Modellstand ist die Quelle. Die Freigabe bleibt im Planbuch.",
    fachauftraege: &["planbuch"],
    felder: &["sheets", "section", "section_links", "section_lines"],
    zeichnung: false,
    antwortform: "Entwurf mit Prüfung vor der Ausgabe",
};
pub(super) fn plangruppe() -> (String, String) {
    (PLANROLLE.name.into(), PLANROLLE.zustaendig.into())
}
const AUSBAU: Rolle = Rolle {
    name: "ausbau",
    titel: "Ausbau",
    zustaendig: "Böden und Decken je Raum",
    regeln: "Nur eindeutige Projekttypen für dieselbe Nutzung, ohne vorhandene Aufbauten zu ersetzen.",
    fachauftraege: &["innenausbau", "raumbuch"],
    felder: &["ausbau", "rooms"],
    zeichnung: false,
    antwortform: "Raum und Typ mit Quelle",
};
const TECHNIK: Rolle = Rolle {
    name: "technik",
    titel: "Technik",
    zustaendig: "Außenleitungen und Durchbrüche",
    regeln: "Fehlende Angaben aus der Leitungsprüfung klären. Keine Zustimmung.",
    fachauftraege: &["aussenleitungen", "durchbrueche"],
    felder: &["aussenleitungen"],
    zeichnung: false,
    antwortform: "Prüfpunkt mit Bezug",
};
const KOORDINATION: Rolle = Rolle {
    name: "koordination",
    titel: "Koordination",
    zustaendig: "Kollisionen und Wartungsräume",
    regeln: "Nur Befunde des eigenen Modells. Keine Ausnahme genehmigen.",
    fachauftraege: &["kollisionen"],
    felder: &["network"],
    zeichnung: false,
    antwortform: "Befund und nächster Prüfschritt",
};

struct Bearbeiter(&'static Rolle);
pub(super) fn rollen() -> impl Iterator<Item = Arc<dyn Fachrolle>> {
    [&AUSBAU, &PLANROLLE, &TECHNIK, &KOORDINATION]
        .into_iter()
        .map(|r| Arc::new(Bearbeiter(r)) as Arc<dyn Fachrolle>)
}

fn ausbauart(k: &str) -> Option<Art> {
    match k.rsplit('/').next()? {
        "belag" | "boden" => Some(Art::Boden),
        "deckenbekleidung" | "decke" => Some(Art::Decke),
        _ => None,
    }
}
fn zustaendig(e: &Eintrag) -> Option<&'static Rolle> {
    let s = &e.schluessel;
    match e.rolle {
        Fach::Plaene if s.starts_with("blatt/") && (s.ends_with("/anlegen") || s.ends_with("/nachfuehren")) => {
            Some(&PLANROLLE)
        }
        Fach::Ausbau if matches!(e.ziel, Ziel::Raum { .. }) && ausbauart(s).is_some() => Some(&AUSBAU),
        Fach::Technik if s.starts_with("aussenleitung/") || s.starts_with("durchbruch/") => Some(&TECHNIK),
        Fach::Koordination if s.starts_with("kollision/") => Some(&KOORDINATION),
        _ => None,
    }
}
impl Arbeitsquelle for Quelle {
    fn aufgaben(&self, l: &Lage, h: &Halt) -> R<Vec<Aufgabe>> {
        let kosten = crate::mitrechnung::kosten::rolle::Kosten;
        let mut gruppen: BTreeMap<_, _> = l.preise(h.abbruch())?.schluessel().collect();
        let mut kandidaten: BTreeMap<_, _> = konstruktion::Konstruktion
            .aufgaben(l, h)?
            .into_iter()
            .chain(kosten.aufgaben(l, h)?)
            .map(|a| (a.schluessel.clone(), a))
            .collect();
        let alle = &l.offen.eintraege;
        let mut ausbau = BTreeMap::new();
        let mut trassen = BTreeMap::new();
        for e in alle {
            if let (Ziel::Raum { schluessel, .. }, Some(art)) = (&e.ziel, ausbauart(&e.schluessel)) {
                let k = ausbau
                    .entry((schluessel, art == Art::Boden))
                    .or_insert_with(|| e.schluessel.clone());
                gruppen.insert(e.schluessel.clone(), k.clone());
            }
            if let Some(s) = e.schluessel.strip_prefix("kollision/") {
                if let Some(crate::kollision::Umfang::Strecke(link)) = crate::kollision::Umfang::aus(s) {
                    let wand = s
                        .splitn(3, '/')
                        .nth(2)
                        .and_then(|k| crate::netze::gesamt::wand(&l.stand.doc, &l.stand.book, k));
                    if wand.is_some() {
                        let k = trassen.entry(link).or_insert_with(|| e.schluessel.clone());
                        gruppen.insert(e.schluessel.clone(), k.clone());
                    }
                }
            }
            if let Ziel::Bauteil { id, .. } = e.ziel {
                if e.schluessel.starts_with("detail/") {
                    gruppen.insert(e.schluessel.clone(), format!("detail/{id}"));
                }
            }
            if l.werkplan && zustaendig(e).is_some_and(|r| r.name == "plaene") && e.schluessel.ends_with("/anlegen") {
                gruppen.insert(e.schluessel.clone(), PLAN.into());
            }
        }
        let key = |s: &String| gruppen.get(s).unwrap_or(s).clone();
        let mut gesperrt = BTreeSet::new();
        let mut aus: Vec<Aufgabe> = Vec::new();
        for e in alle {
            h.atempause()?;
            let k = key(&e.schluessel);
            if !e.pruefbar || e.entscheidung.is_some() {
                gesperrt.insert(k);
                continue;
            }
            let i = if let Some(i) = aus.iter().position(|a| a.schluessel == k) {
                i
            } else {
                let a = if let Some(a) = kandidaten.remove(&k) {
                    a
                } else if let Some(r) = zustaendig(e).filter(|_| l.werkplan) {
                    Aufgabe {
                        schluessel: k.clone(),
                        rolle: r.name.into(),
                        ziel: None,
                        was: if k == PLAN {
                            "Fehlende Ausführungspläne mit Planliste".into()
                        } else {
                            e.was.clone()
                        },
                        abhaengig_von: Vec::new(),
                        sperrt_blatt: false,
                    }
                } else {
                    gesperrt.insert(k);
                    continue;
                };
                aus.push(a);
                aus.len() - 1
            };
            let a = &mut aus[i];
            a.sperrt_blatt |= !e.sperrt_blatt.is_empty();
            a.abhaengig_von
                .extend(e.abhaengig_von.iter().map(key).filter(|x| *x != k));
        }
        // Fehlende, manuelle oder im Detailfenster belegte Voraussetzungen sind nicht erledigt.
        loop {
            let n = gesperrt.len();
            for a in &aus {
                if a.abhaengig_von.iter().any(|k| gesperrt.contains(k)) {
                    gesperrt.insert(a.schluessel.clone());
                }
            }
            if n == gesperrt.len() {
                break;
            }
        }
        aus.retain(|a| !gesperrt.contains(&a.schluessel));
        Ok(aus)
    }
}

pub(super) type Vorlagen = BTreeMap<String, Result<(String, String, crate::ausbau::Auftrag), String>>;
fn vorlagen(l: &Lage) -> Vorlagen {
    let (b, d) = (&l.stand.book, &l.stand.doc);
    let mut raeume = Vec::new();
    for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        let r = crate::raeume::im_projekt(crate::listen::plan(d, b, ix), b, ix);
        let stamps = crate::raumdaten::stamps(b, ix, &r);
        for (raum, s) in r.into_iter().zip(stamps) {
            let nutzung = if s.info.usage.trim().is_empty() {
                &s.info.name
            } else {
                &s.info.usage
            }
            .trim()
            .to_lowercase();
            let teile: Vec<_> = b
                .ausbau
                .auf_ebene(ix)
                .filter(|a| match &a.ort {
                    Ort::Raum { punkt } => crate::gelaende::contains_path(&raum.punkte, &[*punkt]),
                    Ort::Bereich { .. } => false,
                })
                .collect();
            raeume.push((ix, s, raum, nutzung, teile));
        }
    }
    let mut out = Vorlagen::new();
    for (ix, s, r, nutzung, teile) in &raeume {
        for (merkmal, art) in [
            ("belag", Art::Boden),
            ("boden", Art::Boden),
            ("deckenbekleidung", Art::Decke),
            ("decke", Art::Decke),
        ] {
            let k = crate::offenliste::schluessel::raum(&s.key, merkmal);
            if l.offen.finden(&k).is_none() {
                continue;
            }
            let finden = || -> R<_> {
                if teile.iter().any(|a| a.typ.art == art)
                    || b.ausbau
                        .auf_ebene(*ix)
                        .any(|a| a.typ.art == art && matches!(a.ort, Ort::Bereich { .. }))
                {
                    return Err("Vorhandene Flächen und Verlegung im Ausbau prüfen.".into());
                }
                if nutzung.is_empty() {
                    return Err("Welche Nutzung hat dieser Raum?".into());
                }
                let mut typen = BTreeMap::new();
                for (eb, st, _, n, t) in &raeume {
                    if n != nutzung || st.info.finish != s.info.finish {
                        continue;
                    }
                    for a in t.iter().filter(|a| a.typ.art == art) {
                        if a.hoehe.is_some()
                            || a.feld.is_some()
                            || !a.revision.is_empty()
                            || a.verlegung.is_some()
                            || crate::ausbau::typ(&a.typ.id) != Some(&a.typ)
                        {
                            return Err(
                                "Die Vorlage hat eigene Maße oder eine besondere Verlegung. Bitte den Aufbau wählen."
                                    .into(),
                            );
                        }
                        typen.insert(
                            a.typ.id.clone(),
                            format!("{} · Raum {} · {}", b.level_name(*eb), st.info.number, a.typ.name),
                        );
                    }
                }
                if typen.len() != 1 {
                    return Err(format!(
                        "Welcher Aufbau gilt für „{nutzung}“? Es gibt keine eindeutige Projektvorlage."
                    ));
                }
                let (typ, quelle) = typen.pop_first().unwrap();
                Ok((
                    format!("{} · {} · {}", b.level_name(*ix), s.info.number, nutzung),
                    quelle,
                    crate::ausbau::Auftrag::Anlegen {
                        ebene: *ix,
                        typ,
                        ort: Ort::Raum { punkt: r.mitte },
                        waende: vec![],
                    },
                ))
            };
            out.insert(k, finden());
        }
    }
    out
}

impl Fachrolle for Bearbeiter {
    fn rolle(&self) -> &'static Rolle {
        self.0
    }
    fn gelesen(&self, l: &Lage, a: &Aufgabe, _: Option<u32>) -> R<Option<Gelesen>> {
        if !l.werkplan {
            return Ok(None);
        }
        let mut g = Gelesen::new();
        if self.0.name == "plaene" {
            // Der Plansatz friert das ganze Modell ein.
            g.insert("Planstand".into(), format!("{:?}", l.stand.revision));
        } else if self.0.name == "ausbau" {
            let Some(v) = l.vorlagen.get_or_init(|| vorlagen(l)).get(&a.schluessel) else {
                return Ok(None);
            };
            g.insert("Raum und Vorlage".into(), format!("{v:?}"));
        } else {
            g.insert("Befund".into(), a.was.clone());
            if self.0.name == "technik" {
                g.insert("Messpunkte".into(), format!("{:?}", super::ortung::zu(l, a)));
            }
            if let Some(s) = a.schluessel.strip_prefix("kollision/") {
                if let Some(crate::kollision::Umfang::Strecke(n)) = crate::kollision::Umfang::aus(s) {
                    for key in [format!("route/{n}"), s.splitn(3, '/').nth(2).unwrap_or_default().into()] {
                        if let Some(wert) = crate::netze::gesamt::fingerabdruck(&key, &l.stand.doc, &l.stand.book) {
                            g.insert(key, wert);
                        }
                    }
                }
            }
        }
        Ok(Some(g))
    }
    fn arbeiten(&self, l: &Lage, a: &Aufgabe, _: Option<&str>, h: &Halt) -> R<Arbeit> {
        h.atempause()?;
        let mut v = Vorschlag {
            bilder: Vec::new(),
            titel: a.was.clone(),
            gruppe: self.0.zustaendig.into(),
            grund: self.0.regeln.into(),
            belege: vec![],
            fragen: vec![],
            zeilen: vec![],
            schritte: vec![],
            bezug: None,
            aendern: None,
        };
        match self.0.name {
            "plaene" => {
                let auftrag = if a.schluessel == PLAN {
                    json!({"auftrag":"ausfuehrungssatz"})
                } else if let Some(Ziel::Blatt(nr)) = l.offen.finden(&a.schluessel).map(|e| &e.ziel) {
                    json!({"auftrag":"nachfuehren","blaetter":[nr]})
                } else {
                    return Err("Die Blattnummer fehlt.".into());
                };
                v.schritte.push(Schritt::Fachauftrag {
                    name: "planbuch",
                    json: auftrag.to_string(),
                });
                v.belege
                    .push(Beleg::Quelle("Planbuch · Prüfung vor der Ausgabe (PLN-18)".into()));
                v.aendern = Some(Arc::new(|p| {
                    p.open_sheets();
                    Ok(())
                }));
            }
            "ausbau" => {
                let (raum, quelle, auftrag) = match &l.vorlagen.get_or_init(|| vorlagen(l))[&a.schluessel] {
                    Err(t) => return Ok(Arbeit::Frage(t.clone())),
                    Ok(v) => v.clone(),
                };
                if let Some(e) = l.offen.finden(&a.schluessel).cloned() {
                    v.aendern = Some(Arc::new(move |p| p.offenliste_zeigen(&e)));
                }
                v.belege.push(Beleg::Quelle(quelle.clone()));
                v.belege
                    .push(Beleg::Annahme("Gleicher Aufbau bei gleicher Raumnutzung".into()));
                v.zeilen.push(Zeile {
                    titel: raum,
                    vorher: None,
                    nachher: Some(quelle),
                });
                v.schritte
                    .push(Schritt::Operation(Arc::new(move |p| auftrag.ausfuehren(p))));
            }
            "koordination" => return super::trasse::vorbereiten(l, a, h, v),
            "technik" => return super::ortung::vorbereiten(l, a, v),
            _ => return Err("Die Fachrolle fehlt.".into()),
        }
        Ok(Arbeit::Vorschlag(v))
    }
    fn auswerten(&self, _: &Lage, _: &Aufgabe, _: &[String], _: &Halt) -> R<Vorschlag> {
        Err("Diese Prüfung arbeitet ohne Sprachmodell.".into())
    }
}
