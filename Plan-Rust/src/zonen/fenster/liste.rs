//! Filter bleiben beim Sprung zum Modell erhalten. Auswahl über die
//! Raumkennung, niemals über die aktuelle Position in der Ergebnisliste.
use super::*;
use crate::zonen::stand::Raumwert;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Liste {
    pub zuordnung: String,
    pub flaeche: String,
    pub art: Option<Grenzart>,
    pub befund: String,
    pub stufe: Option<Stufe>,
    pub punkt: Option<usize>,
    pub suche: String,
    pub sprung: bool,
    nur_wahl: bool,
    wahl: BTreeSet<String>,
    ersetzen: bool,
    temperatur: bool,
    feld: Wertfeld,
    pub probe: Option<Probe>,
}
pub(super) struct Probe {
    pub revision: [u64; 2],
    pub stand: Box<Book>,
    pub n: usize,
    text: String,
}
pub(super) fn suchen(ui: &mut Ui, wort: &mut String, h: &str) -> bool {
    let mut neu = ui
        .add(TextEdit::singleline(wort).hint_text(h).desired_width(200.))
        .changed();
    if !wort.is_empty() && ui.small_button("Leeren").clicked() {
        wort.clear();
        neu = true;
    }
    neu
}
pub(super) fn passt(wort: &str, text: &str) -> bool {
    if wort.trim().is_empty() {
        return true;
    }
    let s = text.to_lowercase();
    wort.to_lowercase()
        .split_whitespace()
        .all(|w| s.contains(w))
}
pub(super) fn zeilen(
    ui: &mut Ui,
    id: &str,
    n: usize,
    h: f32,
    sprung: Option<usize>,
    mut zeile: impl FnMut(&mut Ui, usize),
) {
    let mut sprung = sprung;
    if n > 200 && matches!(id, "Grenzflächen" | "Befunde") {
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("Zum Anfang").clicked() {
                sprung = Some(0);
            }
            if ui.small_button("Zum Ende").clicked() {
                sprung = Some(n - 1);
            }
        });
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        let mut scroll = ScrollArea::vertical().id_salt(id).max_height(h);
        if let Some(ix) = sprung {
            let offset = if ix + 1 == n { (26. * n as f32 - h).max(0.) }
                else { crate::rahmen::zeilensprung(ix, n, h, 26.) };
            scroll = scroll.vertical_scroll_offset(offset);
        }
        scroll.show_rows(ui, 26., n, |ui, r| {
            for j in r {
                ui.push_id(j, |ui| {
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 26.),
                        Layout::left_to_right(Align::Center),
                        |ui| zeile(ui, j),
                    );
                });
            }
        });
    });
}

fn schutz(s: &Zonenstand, i: usize, temperatur: bool, ersetzen: bool) -> Option<&'static str> {
    let r = &s.raeume[i];
    if temperatur && (r.unbeheizt || s.raumzone(i).is_some_and(|z| !z.konditionierung.beheizt())) {
        return Some("unbeheizt");
    }
    if !ersetzen
        && if temperatur {
            !r.soll.annahme
        } else {
            r.last.is_some()
        }
    {
        return Some("belegt");
    }
    None
}
fn wert(r: &Raumwert, temp: bool) -> String {
    if temp {
        if r.unbeheizt {
            "unbeheizt".into()
        } else {
            format!(
                "{} °C{}",
                zahl(r.soll.wert, 1),
                if r.soll.annahme { " *" } else { "" }
            )
        }
    } else {
        r.last
            .as_ref()
            .map_or_else(|| "offen".into(), |l| format!("{} W", zahl(l.last.wert, 1)))
    }
}
fn quelle(r: &Raumwert, temp: bool) -> String {
    if temp {
        r.soll.herkunft.clone()
    } else {
        r.last
            .as_ref()
            .map_or_else(|| "Quelle offen".into(), |l| l.last.stand())
    }
}
fn labels(book: &Book, s: &Zonenstand) -> Vec<String> {
    let nummer: BTreeMap<_, _> = book
        .rooms
        .linked_labels()
        .map(|(_, key, i)| (key, &i.number))
        .collect();
    s.raeume
        .iter()
        .map(|r| {
            let nr = nummer.get(r.key.as_str()).map_or("", |n| n.as_str());
            if r.name.starts_with(nr) {
                r.name.clone()
            } else {
                format!("{nr} · {}", r.name)
            }
        })
        .collect()
}
impl Liste {
    fn treffer(&self, s: &Zonenstand, book: &Book, namen: &[String]) -> Vec<usize> {
        s.raeume
            .iter()
            .enumerate()
            .filter(|(i, r)| {
                (!self.nur_wahl || self.wahl.contains(&r.key))
                    && (self.suche.trim().is_empty()
                        || passt(
                            &self.suche,
                            &format!(
                                "{} {} {} {} {} {}",
                                namen[*i],
                                book.level_name(r.ix),
                                r.nutzung,
                                s.raumzone(*i).map_or("ohne Zone", |z| z.name.as_str()),
                                quelle(r, self.temperatur),
                                wert(r, self.temperatur)
                            ),
                        ))
            })
            .map(|(i, _)| i)
            .collect()
    }
    fn ziel(&self, s: &Zonenstand) -> Vec<Raumbezug> {
        s.raeume
            .iter()
            .enumerate()
            .filter(|(i, r)| {
                self.wahl.contains(&r.key)
                    && schutz(s, *i, self.temperatur, self.ersetzen).is_none()
            })
            .map(|(_, r)| Raumbezug::schluessel(r.ix, &r.key))
            .collect()
    }
    fn einheit(&self) -> &'static str {
        if self.temperatur {
            "°C"
        } else {
            "W"
        }
    }
    pub(super) fn pruefen(&self, p: &Plan, s: &Zonenstand) -> R<Probe> {
        let ziel = self.ziel(s);
        if ziel.is_empty() {
            return Err("Kein freier Raum in der Auswahl.".into());
        }
        let einheit = self.einheit();
        let zahl = self.feld.wert.trim().to_uppercase();
        let feld = Wertfeld {
            wert: zahl.strip_suffix(einheit).unwrap_or(&zahl).trim().into(),
            titel: self.feld.titel.clone(),
            stand: self.feld.stand.clone(),
        };
        let (w, q) = feld.lesen()?;
        let b = crate::zonen::auftrag::profil(&p.doc, &p.book, &ziel, self.temperatur, w, &q)?;
        Ok(Probe {
            revision: p.modellrevision(),
            stand: Box::new(b),
            n: ziel.len(),
            text: format!(
                "{} Räume → {} {einheit} · {} · {}",
                ziel.len(),
                feld.wert,
                q.titel,
                q.stand
            ),
        })
    }
}
pub(super) fn raumliste(
    ui: &mut Ui,
    book: &Book,
    s: &Zonenstand,
    e: &mut Eingabe,
    folge: &mut Folge,
    hoehe: f32,
) {
    let namen = labels(book, s);
    let l = &mut e.liste;
    let mut neu = false;
    ui.horizontal_wrapped(|ui| {
        l.sprung |= suchen(ui, &mut l.suche, "Raum, Nutzung, Zone, Quelle");
        l.sprung |= ui.checkbox(&mut l.nur_wahl, "Nur Auswahl").changed();
        if ui
            .selectable_value(&mut l.temperatur, false, "Innere Last")
            .changed()
            || ui
                .selectable_value(&mut l.temperatur, true, "Heizsollwert")
                .changed()
        {
            neu = true;
            l.ersetzen = false;
            l.feld = Default::default();
        }
    });
    let treffer = l.treffer(s, book, &namen);
    ui.horizontal_wrapped(|ui| {
        ui.label(bold(
            format!("{} von {} Räumen", treffer.len(), s.raeume.len()),
            13.,
        ));
        if ui
            .button("Treffer wählen")
            .on_hover_text("Zur bisherigen Auswahl hinzufügen")
            .clicked()
        {
            l.wahl
                .extend(treffer.iter().map(|&i| s.raeume[i].key.clone()));
            neu = true;
        }
        if ui.button("Auswahl lösen").clicked() {
            l.wahl.clear();
            l.nur_wahl = false;
            neu = true;
        }
        ui.label(txt("Haken für Gruppe · * Annahme").size(11.).color(SUB));
    });
    let sprung = std::mem::take(&mut l.sprung).then(|| {
        treffer
            .iter()
            .position(|&i| Some(&s.raeume[i].key) == e.raum.as_ref())
            .unwrap_or(0)
    });
    // Die verfügbare Fläche kann durch die Modellwerttabelle und die
    // Teilung kleiner sein als der Bildschirm. Den Platz für Vorschau
    // und Übernahme schon beim ersten Tastendruck freihalten.
    let reserve = if !l.wahl.is_empty() { 425. } else { 350. };
    let umbruch = if ui.available_width() < 660. { 78. } else { 0. };
    let h = (hoehe - reserve - umbruch).clamp(82., 342.);
    zeilen(ui, "Raumtabelle", treffer.len(), h, sprung, |ui, j| {
        let i = treffer[j];
        let r = &s.raeume[i];
        let mut aktiv = l.wahl.contains(&r.key);
        if ui
            .checkbox(&mut aktiv, "")
            .on_hover_text("Raum in die Gruppe aufnehmen oder ausnehmen")
            .changed()
        {
            if aktiv {
                l.wahl.insert(r.key.clone());
            } else {
                l.wahl.remove(&r.key);
            }
            neu = true;
        }
        let zone = s.raumzone(i).map_or("ohne Zone", |z| z.name.as_str());
        let breit = ui.available_width() > 550.;
        let name = format!("{} · {}", book.level_name(r.ix), namen[i]);
        let a = ui
            .add_sized(
                [
                    (ui.available_width() - if breit { 385. } else { 193. }).max(100.),
                    22.,
                ],
                Button::new(txt(&name))
                    .fill(if e.raum.as_ref() == Some(&r.key) {
                        Color32::from_rgb(212, 240, 236)
                    } else {
                        Color32::TRANSPARENT
                    })
                    .truncate(),
            )
            .on_hover_text(format!("{name} · {} · {zone}", r.nutzung));
        if a.hovered() {
            e.zeiger = Some(r.key.clone());
        }
        if a.clicked() && e.raum.as_ref() != Some(&r.key) {
            e.raum = Some(r.key.clone());
            e.last = Default::default();
        }
        if breit {
            ui.add_sized([131., 22.], Label::new(txt(r.nutzung)).truncate())
                .on_hover_text(zone);
        }
        let q = quelle(r, l.temperatur);
        ui.add_sized(
            [94., 22.],
            Label::new(txt(wert(r, l.temperatur))).truncate(),
        )
        .on_hover_text(&q);
        let aus = schutz(s, i, l.temperatur, l.ersetzen);
        let status = if !aktiv {
            q.clone()
        } else if let Some(a) = aus {
            format!("bleibt · {a}")
        } else if l.probe.is_some() {
            format!("→ {}", l.feld.wert)
        } else {
            "gewählt".into()
        };
        ui.add(
            Label::new(txt(status).color(if aktiv && aus.is_some() { WARNUNG } else { SUB }))
                .truncate(),
        )
        .on_hover_text(q);
    });
    if let Some((i, r)) = s
        .raeume
        .iter()
        .enumerate()
        .find(|(_, r)| e.raum.as_ref() == Some(&r.key))
    {
        e.zeiger.get_or_insert_with(|| r.key.clone());
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(
                format!(
                    "{} · {} m² · {} m³",
                    namen[i],
                    zahl(r.flaeche, 2),
                    zahl(r.volumen, 2)
                ),
                14.,
            ));
            if ui.small_button("Im Plan zeigen").clicked() {
                folge.sprung = Some(Ziel::Ort {
                    ix: r.ix,
                    punkt: r.mitte,
                });
            }
            if ui.small_button("Zur Zeile").clicked() {
                l.suche.clear();
                l.nur_wahl = false;
                l.sprung = true;
            }
        });
        ui.label(txt(format!(
            "{} · Nutzung {} · Zone {} · {}",
            book.level_name(r.ix),
            r.nutzung,
            s.raumzone(i).map_or("ohne Zone", |z| z.name.as_str()),
            wert(r, true)
        )));
        ui.label(
            txt(format!(
                "Heizsoll · {}   |   Last · {} · {}",
                quelle(r, true),
                wert(r, false),
                quelle(r, false)
            ))
            .size(12.)
            .color(SUB),
        );
        let raum = Raumbezug::schluessel(r.ix, &r.key);
        if l.wahl.is_empty() {
            if e.last.zeile(ui, "Innere Last", "W") {
                match e.last.lesen() {
                    Ok((wert, quelle)) => {
                        folge.auftrag = Some(Auftrag::InnereLast {
                            raum: raum.clone(),
                            wert,
                            quelle,
                        })
                    }
                    Err(t) => folge.fehler = Some(t),
                }
            }
            if r.last.is_some() && ui.small_button("Innere Last entfernen").clicked() {
                folge.auftrag = Some(Auftrag::InnereLastEntfernen { raum });
            }
        }
        for (was, m) in [
            ("Zuluft", &r.zuluft),
            ("Abluft", &r.abluft),
            ("Außenluft", &r.aussenluft),
        ] {
            if let Some(m) = m {
                ui.label(
                    txt(format!("{was} {} m³/h · {}", zahl(m.wert, 1), m.herkunft))
                        .size(11.)
                        .color(SUB),
                );
            }
        }
    }
    if !l.wahl.is_empty() {
        ui.separator();
        neu |= ui
            .checkbox(&mut l.ersetzen, "Belegte Werte und ihre Quellen ersetzen")
            .changed();
        let n = l.ziel(s).len();
        let weg = l.wahl.len()
            - treffer
                .iter()
                .filter(|&&i| l.wahl.contains(&s.raeume[i].key))
                .count();
        ui.label(bold(
            format!(
                "{} gewählt · {n} bearbeiten · {} geschützt · {weg} außerhalb des Filters",
                l.wahl.len(),
                l.wahl.len() - n
            ),
            13.,
        ));
        let einheit = l.einheit();
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(
                if l.temperatur {
                    "Heizsollwert"
                } else {
                    "Innere Last"
                },
                13.,
            ));
            let a = ui.add(
                TextEdit::singleline(&mut l.feld.wert)
                    .desired_width(73.)
                    .hint_text("Wert"),
            );
            if !l.feld.wert.trim_end().to_uppercase().ends_with(einheit) {
                ui.label(txt(einheit));
            }
            let b = ui.add(
                TextEdit::singleline(&mut l.feld.titel)
                    .desired_width(144.)
                    .hint_text("Quelle"),
            );
            let c = ui.add(
                TextEdit::singleline(&mut l.feld.stand)
                    .desired_width(110.)
                    .hint_text("Quellenstand"),
            );
            neu |= a.changed() || b.changed() || c.changed();
            folge.pruefen = ui.button("Profil prüfen").clicked()
                || ((a.lost_focus() || b.lost_focus() || c.lost_focus())
                    && ui.input(|i| i.key_pressed(Key::Enter)));
        });
        if let Some(v) = l.probe.as_ref().filter(|_| !neu) {
            ui.label(bold(&v.text, 13.));
            folge.profil = ui.button("Raumprofil übernehmen").clicked();
        }
    }
    if neu {
        l.probe = None;
        e.fehler = None;
    }
}

impl Plan {
    pub(crate) fn hotelprofil_probe(&mut self) {
        self.zonen.zeigen(2, None);
        self.zonen_abwarten(std::time::Duration::from_secs(90));
        let s = self.zonen.stand().expect("Zonen des Referenzhotels");
        let key = self
            .book
            .rooms
            .linked_labels()
            .find(|(_, _, i)| i.name.contains("Restaurant"))
            .unwrap()
            .1
            .to_owned();
        assert!(s.raeume.iter().any(|r| r.key == key));
        let e = &mut self.zonen.eingabe;
        e.raum = Some(key.clone());
        e.liste.sprung = true;
        e.liste.wahl = s
            .raeume
            .iter()
            .filter(|r| r.ix == self.book.index() && r.key != key && !r.unbeheizt)
            .map(|r| r.key.clone())
            .collect();
    }
}

#[cfg(test)]
fn raumraster() -> Box<Plan> {
    use crate::referenzgebaeude::{leer, zeichnen};
    let mut p = leer("Raumprobe");
    // 15 × 14 echte Raumkonturen. Keine vorausgefüllten Ergebniszeilen.
    let mut waende = vec![];
    for x in 0..=15 {
        let x = x as f64 * 4.;
        waende.push(((Pt::new(x, 0.), Pt::new(x, 56.)), 0.2));
    }
    for y in 0..=14 {
        let y = y as f64 * 4.;
        waende.push(((Pt::new(0., y), Pt::new(60., y)), 0.2));
    }
    zeichnen(&mut p, 2.7, &waende).unwrap();
    p
}

#[test]
fn cae_raumprofil_grosse_liste() {
    let mut p = raumraster();
    let s = crate::zonen::stand::auswerten(&p.doc, &p.book).unwrap();
    assert_eq!(s.raeume.len(), 210);
    let mut l = Liste::default();
    let namen = labels(&p.book, &s);
    assert_eq!(l.treffer(&s, &p.book, &namen)[209], 209);
    let c = Context::default();
    let mut gesehen = BTreeSet::new();
    for _ in 0..3 {
        let _ = c.run(RawInput::default(), |c| {
            CentralPanel::default().show(c, |ui| {
                zeilen(
                    ui,
                    "Große Liste",
                    s.raeume.len(),
                    128.,
                    Some(209),
                    |ui, i| {
                        gesehen.insert(i);
                        ui.label(&namen[i]);
                    },
                );
            });
        });
    }
    assert!(gesehen.contains(&209) && gesehen.len() < 50, "{gesehen:?}");
    l.wahl
        .extend([200, 205, 209].map(|i| s.raeume[i].key.clone()));
    l.nur_wahl = true;
    assert_eq!(l.treffer(&s, &p.book, &namen), [200, 205, 209]);
    l.wahl.remove(&s.raeume[205].key);
    let vorher = p.back.len();
    l.feld = Wertfeld {
        wert: "-4 W".into(),
        titel: "Prüfblatt".into(),
        stand: "A".into(),
    };
    assert!(l.pruefen(&p, &s).is_err());
    assert_eq!(p.back.len(), vorher);
    l.feld.wert = "125,5 W".into();
    let v = l.pruefen(&p, &s).unwrap();
    assert_eq!(v.n, 2);
    assert!(p.book.zonen.lasten.is_empty());
    p.try_commit_all(p.doc.clone(), *v.stand, false).unwrap();
    assert_eq!(p.back.len(), vorher + 1);
    let neu = crate::zonen::stand::auswerten(&p.doc, &p.book).unwrap();
    assert_eq!(neu.gebaeude.last, Some(251.));
    assert!(l.ziel(&neu).is_empty());
    assert!(!p.book.zonen.lasten.contains_key(&s.raeume[205].key));
    assert_eq!(
        p.book.zonen.lasten[&s.raeume[209].key].last.quelle.titel,
        "Prüfblatt"
    );
    p.projektschritt(false);
    assert!(p.book.zonen.lasten.is_empty());
    p.projektschritt(true);
    assert_eq!(p.book.zonen.lasten.len(), 2);
}

#[test]
fn cae_grosse_grenzliste_und_befunde() {
    fn letzte_zeile(s: &Zonenstand, book: &Book, e: &mut Eingabe, flaechen: bool) -> Ziel {
        let c = Context::default();
        let _plan = Box::new(Plan::new(&c));
        let mut folge = Folge::default();
        let mut bild = |events| c.run(RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360., 960.))),
            events, focused: true, ..Default::default()
        }, |c| {
            CentralPanel::default().show(c, |ui| {
                if flaechen {
                    grenzen(ui, s, e, &mut folge);
                } else {
                    befunde(ui, book, s, e, &mut folge);
                }
            });
        });
        for text in ["Zum Ende", "Zeigen"] {
            for _ in 0..4 { bild(vec![]); }
            let ausgabe = bild(vec![]);
            let pos = ausgabe.shapes.iter().rev().find_map(|s| {
                let Shape::Text(t) = &s.shape else {return None};
                let r = Rect::from_min_size(t.pos, t.galley.size());
                (t.galley.text() == text && s.clip_rect.contains(r.center())).then_some(r.center())
            }).expect(text);
            bild(vec![Event::PointerMoved(pos)]);
            for pressed in [true,false] {
                bild(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
            }
        }
        folge.sprung.expect("Ziel der letzten sichtbaren Zeile")
    }
    let mut p = raumraster();
    let s = crate::zonen::stand::auswerten(&p.doc, &p.book).unwrap();
    let (ix,zone) = s.zonen.iter().enumerate().max_by_key(|(i,_)| s.grenzen_von(*i).count()).unwrap();
    let n = s.grenzen_von(ix).count();
    assert!(n > 210, "{n}");
    let mut e = Eingabe { zone: Some(zone.id), ..Default::default() };
    letzte_zeile(&s, &p.book, &mut e, true);
    assert!(s.grenzen_von(ix).skip(200).any(|g| Some(&s.raeume[g.raum].key) == e.raum.as_ref()));
    let r = &s.raeume[0];
    Auftrag::Anlegen { name: "Einzelraum".into(), konditionierung: Konditionierung::Beheizt,
        raeume: vec![Raumbezug::schluessel(r.ix,&r.key)] }.ausfuehren(&mut p).unwrap();
    let s = crate::zonen::stand::auswerten(&p.doc, &p.book).unwrap();
    assert!(s.befunde.len()>200);
    e.liste.befund = "keiner thermischen Zone".into();
    let ort = letzte_zeile(&s, &p.book, &mut e, false);
    let i = e.liste.punkt.unwrap();
    assert!(i>=200, "{i}");
    assert_eq!(s.befunde[i].ziel, Some(ort));
}
