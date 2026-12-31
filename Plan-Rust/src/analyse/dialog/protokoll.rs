//! Der Arbeitsplatz zeigt dieselben Laufbezüge wie die Projektdatei.
use super::*;
use crate::rechnung::{Akteur, Eingabe, Lauf, Rechenstand, Zustand};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Ansicht {
    pub(super) schritt: String,
    person: String,
    datum: String,
    grund: String,
    vorschau: Option<(String, Rechenstand)>,
}

fn titel(k: &str) -> String {
    if let Some((id, v)) = k.strip_prefix("druck/").and_then(|k| k.split_once('/')) {
        return format!("Druckverlust · Weg bis Strecke {id} · {}", v.to_uppercase());
    }
    match k {
        "transmission" => "Hüllflächen und Leitwerte",
        "gradstunden" => "Gradstunden",
        "variante_a" => "Leitwert A",
        "variante_b" => "Leitwert B",
        "energie_a" => "Energie A",
        "energie_b" => "Energie B",
        "anschluesse_1" => "Wandanschlüsse",
        "anschluesse_2" => "Decken- und Dachanschlüsse",
        "anschluesse_3" => "Öffnungsanschlüsse",
        "anschluesse" => "Anschlüsse gesamt",
        "sonnenstand" => "Sonnenhöhe",
        "stabschatten" => "Stabschatten",
        "besonnung" => "Direkt besonnte Fensterfläche",
        _ => k,
    }
    .into()
}
fn hauptwert(l: &Lauf) -> String {
    let name = match l.schritt.as_str() {
        "transmission" => "fenster",
        "gradstunden" => "kh",
        "energie_a" | "energie_b" => "kwh",
        "variante_a" | "variante_b" => "h",
        "sonnenstand" => "hoehe",
        "besonnung" => "standort",
        k if k.starts_with("druck/") => "weg",
        _ => "laenge",
    };
    l.werte
        .get(name)
        .map(|(v, u)| format!("{} {}", dec(*v, 3), u))
        .unwrap_or_default()
}

fn belege(ui: &mut Ui, l: &Lauf) {
    ui.label(txt(format!(
        "{} v{} · {} · {}",
        l.methode.name, l.methode.version, l.regel.regelwerk, l.regel.stand
    )));
    if let Some(h) = &l.fachmodell {
        ui.label(txt(format!("Projekt {} · Stand {}", h.objekt, h.stand)));
    }
    ui.label(txt(format!("{} · Lauf {}", l.programmversion, l.id)));
    ui.label(txt(format!("Prüfwert der Eingaben {}", l.eingabe_hash)));
    for warnung in &l.warnungen {
        note(ui, warnung);
    }
    ui.collapsing("Ergebnisse und Zwischenwerte", |ui| {
        for (k, (v, u)) in l.werte.iter().chain(&l.zwischenwerte) {
            let fenster = k
                .rsplit_once('/')
                .and_then(|(teil, _)| l.eingaben.get(&format!("{teil}/flaeche")));
            if let Some(i) = fenster {
                ui.label(format!("{} · {} · {v} {u}", i.herkunft.objekt, feld(k)));
            } else {
                ui.label(format!("{} · {v} {u}", feld(k)));
            }
        }
    });
    ui.collapsing("Eingaben und Quellen", |ui| {
        for (key, i) in &l.eingaben {
            ui.label(format!("{} · {} {}", feld(key), i.wert, i.einheit));
            ui.label(txt(format!("{} · {}", i.herkunft.objekt, i.herkunft.stand)));
            if let Some(m) = &i.material {
                ui.label(txt(format!("{} · {}", m.kennung, m.version)));
            }
        }
    });
}

fn feld(k: &str) -> &str {
    match k.rsplit('/').next().unwrap_or(k) {
        "sonnendatum" => "Tag im Jahr",
        "breitengrad" => "Breitengrad",
        "laengengrad" => "Längengrad",
        "stunde" => "Ortszeit",
        "minute" => "Minute",
        "utc" => "Versatz zu UTC",
        "azimut" => "Azimut ab Nord",
        "nord" => "Nordwinkel",
        "dreiecke" => "Standortdreiecke",
        "bruestung" => "Brüstung",
        "flaeche" => "Öffnungsfläche",
        "ax" => "Anfang X",
        "ay" => "Anfang Y",
        "bx" => "Ende X",
        "by" => "Ende Y",
        "nx" => "Außennormale X",
        "ny" => "Außennormale Y",
        "wanddicke" => "Wanddicke",
        "durchmesser" => "Hydraulischer Durchmesser",
        "reynolds" => "Reynoldszahl",
        "reibung" => "Rohrreibungszahl",
        "geschwindigkeit" => "Geschwindigkeit",
        "weg" => "Druckverlust ab Zentrale",
        "strecke" => "Druckverlust der Strecke",
        "von" => "Anfangsknoten",
        "nach" => "Endknoten",
        "dichte" => "Dichte",
        "viskositaet" => "Kinematische Viskosität",
        "rauheit" => "Rauheit",
        "zeta" => "Einzelverlust ζ",
        "last" => "Entnahme",
        "hoehe" => "Höhe",
        "niveau" => "Geschosshöhe über Projekt-Null",
        "huellkoerper" => "Eigenverschattung · Dreiecke",
        "standort" => "Mit Umgebung",
        "frei" => "Ohne Umgebung",
        "stab" => "Höhe Vergleichsstab",
        "nordwinkel" => "Nordwinkel",
        "volumenstrom" => "Volumenstrom",
        "laenge" => "Länge",
        "querschnitt_b" => "Querschnitt B",
        "breite" => "Breite",
        "fenster" => "Fensterfläche",
        "tuer" => "Türfläche",
        "wand" => "Wandfläche",
        "head" => "Fenstersturz",
        "sill" => "Fensterbank",
        "jamb" => "Laibung",
        "u" => "U-Wert",
        a => a,
    }
}

fn ursachen(
    ui: &mut Ui,
    m: &Model,
    stand: &Rechenstand,
    schritt: &str,
    zeige: &mut Option<(usize, u32)>,
    strecke: &mut Option<u32>,
) {
    let mut offen = vec![schritt];
    let mut gesehen = BTreeSet::new();
    while let Some(k) = offen.pop() {
        if !gesehen.insert(k) {
            continue;
        }
        let Some(e) = stand.ergebnisse.get(k) else {
            continue;
        };
        let Zustand::Veraltet { ursachen } = &e.zustand else {
            continue;
        };
        for grund in ursachen {
            if stand.ergebnisse.contains_key(grund) {
                ui.label(txt(format!(
                    "{} hängt von „{}“ ab.",
                    titel(k),
                    titel(grund)
                )));
                offen.push(grund);
                continue;
            }
            let key = grund.strip_suffix(" entfernt").unwrap_or(grund);
            let alt = e.lauf.as_ref().and_then(|l| l.eingaben.get(key));
            let neu = stand.modell.eingaben.get(key);
            let Some(i) = neu.or(alt) else {
                ui.label(grund);
                continue;
            };
            let wert = |i: &Eingabe| {
                if key == "sonne/sonnendatum" {
                    i.herkunft.stand.clone()
                } else {
                    format!("{} {}", dec(i.wert, 3), i.einheit)
                }
            };
            let aenderung = match (alt, neu) {
                (Some(a), Some(b)) if a.wert != b.wert || key == "sonne/sonnendatum" => {
                    format!("{} → {}", wert(a), wert(b))
                }
                (Some(_), Some(_)) => "Geometrie oder Quelle geändert".into(),
                (Some(a), None) => format!("{} entfernt", wert(a)),
                _ => format!("{} neu", wert(i)),
            };
            let token = &i.herkunft.objekt;
            ui.label(format!("{} · {aenderung}", feld(key)));
            if let Some(id) = token
                .strip_prefix("netz/leitung/")
                .and_then(|n| n.parse::<u32>().ok())
            {
                if ui.link(format!("Strecke {id} im Netz zeigen")).clicked() {
                    *strecke = Some(id);
                }
            } else if let Some((geschoss, item)) = m.trace.bauteil(token) {
                if ui
                    .link(format!(
                        "{} {} im Plan zeigen",
                        crate::app::name(item.kind),
                        item.id
                    ))
                    .on_hover_text(token)
                    .clicked()
                {
                    *zeige = Some((geschoss, item.id));
                }
            } else {
                ui.label(txt(token));
            }
        }
    }
}

impl Editor {
    pub(super) fn vorschau(&mut self) {
        if self.pending() && !self.draft.current(&self.model) {
            let hash = hash(&(&self.model.fingerprint, self.draft.signature()));
            if self
                .protokoll
                .vorschau
                .as_ref()
                .is_none_or(|(h, _)| h != &hash)
            {
                let mut v = self.stand.clone();
                let Some((d, b)) = &self.base else { return };
                match rechenstand::abgleichen(&mut v, &self.model, &self.draft, d, b) {
                    Ok(()) => self.protokoll.vorschau = Some((hash, v)),
                    Err(e) => self.error = e,
                }
            }
        } else {
            self.protokoll.vorschau = None;
        }
        if !self.stand.ergebnisse.contains_key(&self.protokoll.schritt) {
            self.protokoll.schritt = if self.stand.ergebnisse.contains_key("transmission") {
                "transmission"
            } else {
                "gradstunden"
            }
            .into();
        }
    }

    pub(super) fn protokoll_liste(&mut self, ui: &mut Ui, w: f32) {
        let v = &mut self.protokoll;
        let s = v.vorschau.as_ref().map_or(&self.stand, |(_, s)| s);
        ui.label(bold("Hülle und Anschlüsse", 18.));
        if let Some(grund) = &self.gesperrt {
            note(ui, grund);
            return;
        }
        if s.ergebnisse.is_empty() {
            ui.label(
                "Kein belegter Rechenstand. Eingaben und Quellen prüfen, berechnen und übernehmen.",
            );
        }
        if !s.ergebnisse.is_empty() && !s.ergebnisse.contains_key("transmission") {
            if let Err(grund) = rechenstand::modell(&self.model, &self.draft) {
                note(ui, &grund);
            }
        }
        let mut erster_weg = true;
        for k in [
            "transmission",
            "variante_a",
            "variante_b",
            "gradstunden",
            "energie_a",
            "energie_b",
            "anschluesse_1",
            "anschluesse_2",
            "anschluesse_3",
            "anschluesse",
            "sonnenstand",
            "stabschatten",
            "besonnung",
        ]
        .into_iter()
        .chain(
            s.ergebnisse
                .keys()
                .filter(|k| k.starts_with("druck/"))
                .map(String::as_str),
        ) {
            let Some(e) = s.ergebnisse.get(k) else {
                continue;
            };
            if k == "sonnenstand" {
                ui.separator();
                ui.label(bold("Sonnenlicht", 18.));
                if let Err(grund) = self.draft.check(3, true) {
                    note(ui, &grund);
                }
            }
            if k.starts_with("druck/") && erster_weg {
                erster_weg = false;
                ui.separator();
                ui.label(bold("Luft und Wasser", 18.));
                ui.label(txt(
                    "A mit gezeichnetem Querschnitt, B mit geänderten Abmessungen.",
                ));
                if self.draft.groups[4].source.trim().is_empty()
                    || self.draft.groups[4].version.trim().is_empty()
                {
                    note(ui, "Netzannahmen · Quelle und Version ergänzen.");
                }
            }
            let (status, farbe) = match &e.zustand {
                Zustand::Gueltig if e.freigegeben() => ("Persönlich freigegeben", TEAL),
                Zustand::Gueltig => ("Gültig", NAVY),
                Zustand::Veraltet { .. } => ("Veraltet · früherer Wert", RED),
                Zustand::Fehler { .. } => ("Fehler", RED),
                Zustand::Offen => ("Offen", SUB),
            };
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui.selectable_label(v.schritt == k, titel(k)).clicked() {
                    if v.schritt != k {
                        v.schritt = k.into();
                        v.grund.clear();
                        v.person.clear();
                        v.datum.clear();
                    }
                    if w < 850. {
                        self.eingaben_klein = true;
                    }
                }
                ui.label(bold(status, 13.).color(farbe));
                if let Some(l) = &e.lauf {
                    let prefix = if k == "transmission" { "Fenster " } else { "" };
                    ui.label(format!("{prefix}{}", hauptwert(l)));
                }
            });
            if let Zustand::Fehler { meldung } = &e.zustand {
                note(ui, meldung);
            }
            if v.schritt == k {
                ursachen(ui, &self.model, s, k, &mut self.zeige, &mut self.strecke);
            }
        }
        for hinweis in &self.netze.hinweise {
            ui.label(txt(hinweis));
        }
        ui.separator();
        ui.collapsing(format!("Archiv · {} Läufe", s.archiv.len()), |ui| {
            for l in s.archiv.iter().rev() {
                ui.push_id(&l.id, |ui| {
                    ui.collapsing(
                        format!("{} · {} · {}", titel(&l.schritt), hauptwert(l), &l.id[..10]),
                        |ui| {
                            if let Some(f) = &l.freigabe {
                                ui.label(format!(
                                    "Damals freigegeben von {} am {} · {}",
                                    f.person, f.datum, f.vermerk
                                ));
                            }
                            belege(ui, l);
                        },
                    );
                });
            }
        });
    }

    pub(super) fn details(&mut self, ui: &mut Ui, p: &mut Plan) {
        let pending = self.pending();
        let v = &mut self.protokoll;
        let s = v.vorschau.as_ref().map_or(&self.stand, |(_, s)| s);
        let k = v.schritt.clone();
        let Some(e) = s.ergebnisse.get(&k) else {
            return;
        };
        ui.label(bold(titel(&k), 16.).color(TEAL));
        if let Some(id) = k
            .strip_prefix("druck/")
            .and_then(|k| k.split_once('/'))
            .and_then(|(id, _)| id.parse::<u32>().ok())
        {
            if let Some((name, _)) = self
                .netze
                .strecken
                .iter()
                .find(|(_, ids)| ids.contains(&id))
            {
                ui.label(txt(name));
            }
            if ui.link(format!("Strecke {id} im Netz zeigen")).clicked() {
                self.strecke = Some(id);
            }
        }
        if let Zustand::Fehler { meldung } = &e.zustand {
            note(ui, meldung);
        }
        let Some(l) = &e.lauf else { return };
        let wert = hauptwert(l);
        let wert = if k == "transmission" {
            format!("Fensterfläche {wert}")
        } else {
            wert
        };
        ui.label(bold(wert, 18.));
        if e.gueltig().is_none() {
            note(ui, "Früherer Wert. Bitte Ursache prüfen und neu berechnen.");
        } else if let Some(f) = &l.freigabe {
            ui.label(format!(
                "Freigegeben von {} am {} · {}",
                f.person, f.datum, f.vermerk
            ));
        } else if pending {
            ui.label("Vor der persönlichen Freigabe den Entwurf übernehmen.");
        } else {
            ui.label("Persönliche Freigabe dieser Entwurfsrechnung");
            for (feld, hint, n) in [
                (&mut v.person, "Vor- und Nachname", 96),
                (&mut v.datum, "Datum JJJJ-MM-TT", 10),
                (&mut v.grund, "Begründung", 240),
            ] {
                ui.add(
                    TextEdit::singleline(feld)
                        .hint_text(hint)
                        .char_limit(n)
                        .desired_width(f32::INFINITY),
                );
            }
            if ui.button("Diesen Lauf persönlich freigeben").clicked() {
                let id = l.id.clone();
                if let Err(grund) = self.freigeben(p, &k, &id) {
                    self.error = grund;
                }
                return;
            }
        }
        ui.separator();
        belege(ui, l);
    }

    fn freigeben(&mut self, p: &mut Plan, k: &str, id: &str) -> Result<(), String> {
        let (doc, b) = self.base.as_ref().ok_or("Kein Projekt geöffnet.")?;
        if self.pending()
            || self.gesperrt.is_some()
            || p.proposal.is_some()
            || !b.equivalent(doc, &p.book, &p.doc)
        {
            return Err(
                "Zuerst offene Änderungen abschließen und den Rechenstand erneut prüfen.".into(),
            );
        }
        let v = &self.protokoll;
        if v.grund.trim().is_empty() {
            return Err("Bitte die Freigabe begründen.".into());
        }
        let mut stand = Rechenstand::aus_projekt(&p.book, rechenstand::FACH)?;
        let m = rechenstand::planmodell(&p.doc, &p.book);
        rechenstand::abgleichen(&mut stand, &m, &p.book.analysis, &p.doc, &p.book)?;
        let l = stand
            .ergebnisse
            .get(k)
            .and_then(|e| e.gueltig())
            .filter(|l| l.id == id && l.freigabe.is_none())
            .ok_or("Nur einen aktuellen, noch nicht freigegebenen Lauf auswählen.")?;
        if !crate::rechnung::reproduziere(l, rechenstand::VERFAHREN)?.is_empty() {
            return Err("Der Lauf ist nicht mehr reproduzierbar. Bitte neu berechnen.".into());
        }
        stand.freigeben(
            k,
            &Akteur::Person {
                name: v.person.trim().into(),
            },
            v.datum.trim(),
            v.grund.trim(),
        )?;
        // Wie STR-13 ist die Freigabe ein Protokolleintrag ohne Rücknahmeschritt.
        let mut probe = p.book.clone();
        stand.ins_projekt(&mut probe, rechenstand::FACH)?;
        p.book.rechenarchiv = probe.rechenarchiv;
        p.status_dirty.set(None);
        *self = Self::start(&p.doc, &p.book);
        self.tab = PROTOKOLL;
        self.protokoll.schritt = k.into();
        self.message = "Freigabe im Projekt vermerkt. Projekt speichern.".into();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
