//! Eigenschaften, Typleiste und Rechtsklickmenü einer Decke. Jede Änderung
//! geht als [`Auftrag`] über die gemeinsame Fachoperation.
use super::werkzeug::{Modus, Ziel};
use super::{deckentyp, deckentypen, Auftrag, Decke, Gefaelle, Rand, Randart, Rolle, R};
use crate::app::{bold, txt, Plan, Tool, EDGE, INK, RED, SUB, TEAL, WHITE};
use crate::kern::{Doc, Kind, Pt};
use eframe::egui::*;

/// Gefällestufen in Prozent. Jede Wahl ist ein Schritt im Verlauf.
const NEIGUNGEN: [f64; 7] = [0., 0.5, 1., 1.5, 2., 2.5, 3.];
/// Richtungen bergauf im Grundriss.
const RICHTUNGEN: [(&str, Pt); 4] = [
    ("nach rechts steigend", Pt { x: 1., y: 0. }),
    ("nach links steigend", Pt { x: -1., y: 0. }),
    ("nach unten steigend", Pt { x: 0., y: 1. }),
    ("nach oben steigend", Pt { x: 0., y: -1. }),
];
/// Vorgaben für Randanschlüsse.
const RANDARTEN: [(&str, Randart); 7] = [
    ("bündig", Randart::Buendig),
    ("Randstreifen 8 mm", Randart::Randstreifen { dicke: 0.008 }),
    ("Randstreifen 10 mm", Randart::Randstreifen { dicke: 0.010 }),
    ("Rücksprung 10 mm", Randart::Ruecksprung { abstand: 0.010 }),
    ("Rücksprung 20 mm", Randart::Ruecksprung { abstand: 0.020 }),
    ("Überstand 50 mm", Randart::Ueberstand { mass: 0.050 }),
    ("Überstand 100 mm", Randart::Ueberstand { mass: 0.100 }),
];

fn randtext(a: Randart) -> String {
    RANDARTEN
        .iter()
        .find(|(_, r)| *r == a)
        .map_or_else(|| format!("{:.0} mm", a.versatz() * 1000.), |(t, _)| (*t).into())
}

fn komma(v: f64, n: usize) -> String {
    format!("{v:.n$}").replace('.', ",")
}

/// Farbe je Rolle für Grundriss, Schnitt und 3D.
pub(crate) fn farbe(rolle: Rolle) -> Color32 {
    match rolle {
        Rolle::Unterdecke => Color32::from_rgb(226, 222, 212),
        Rolle::Tragschicht => Color32::from_rgb(170, 176, 184),
        Rolle::Trittschall => Color32::from_rgb(244, 222, 140),
        Rolle::Estrich => Color32::from_rgb(208, 200, 188),
        Rolle::Belag => Color32::from_rgb(196, 160, 112),
    }
}

/// Gefälle mit Tiefpunkt am niedrigsten Konturpunkt in Gegenrichtung.
pub(crate) fn gefaelle(d: &Decke, schicht: usize, richtung: Pt, prozent: f64) -> Option<Gefaelle> {
    if prozent <= 0. {
        return None;
    }
    let tief = d
        .kontur
        .iter()
        .copied()
        .min_by(|a, b| (a.x * richtung.x + a.y * richtung.y).total_cmp(&(b.x * richtung.x + b.y * richtung.y)))?;
    Some(Gefaelle {
        schicht,
        tiefpunkt: tief,
        richtung,
        neigung: prozent / 100.,
    })
}

/// Randanschlüsse an Wänden: Für jede Deckenkante, an der eine Wand des
/// Grundrisses parallel anliegt, bekommen Estrich und Trittschalldämmung einen
/// Randstreifen mit Bezug zur Wand.
pub(crate) fn raender_an_waenden(d: &Decke, doc: &Doc, dicke: f64) -> Vec<Auftrag> {
    let schichten: Vec<usize> = d
        .typ
        .schichten
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s.rolle, Rolle::Estrich | Rolle::Trittschall))
        .map(|(i, _)| i)
        .collect();
    let n = d.kontur.len();
    let mut out = Vec::new();
    for k in 0..n {
        let (a, b) = (d.kontur[k], d.kontur[(k + 1) % n]);
        let Some(w) = wand_an(doc, a, b) else {
            continue;
        };
        for &i in &schichten {
            out.push(Auftrag::Rand {
                decke: d.id,
                rand: Rand {
                    kante: k,
                    schicht: i,
                    art: Randart::Randstreifen { dicke },
                    wand: Some(w),
                },
            });
        }
    }
    out
}

/// Wand, deren Achse parallel zur Kante liegt und die Kante bis zur halben
/// Wanddicke berührt.
pub(crate) fn wand_an(doc: &Doc, a: Pt, b: Pt) -> Option<u32> {
    let l = a.dist(b);
    if l < 1e-6 {
        return None;
    }
    let u = (b - a) * l.recip();
    let m = (a + b) * 0.5;
    doc.items
        .iter()
        .filter(|w| w.kind == Kind::Wall && w.a.dist(w.b) > 1e-6)
        .filter_map(|w| {
            let wl = w.a.dist(w.b);
            let v = (w.b - w.a) * wl.recip();
            let quer = (u.x * v.y - u.y * v.x).abs();
            let d = m - w.a;
            let laengs = d.x * v.x + d.y * v.y;
            let abstand = (d.x * v.y - d.y * v.x).abs();
            (quer < 0.02 && (-0.05..=wl + 0.05).contains(&laengs) && abstand <= w.thick * 0.5 + 0.05)
                .then_some((abstand, w.id))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, id)| id)
}

impl Auftrag {
    /// Mehrere Aufträge als ein Schritt im Verlauf. Scheitert einer, ändert
    /// sich nichts.
    pub fn ausfuehren_alle(liste: &[Auftrag], p: &mut Plan) -> R<String> {
        if liste.is_empty() {
            return Err("Keine Änderung.".into());
        }
        let mut decken = p.book.decken.clone();
        let mut text = String::new();
        for a in liste {
            let (n, t) = a.anwenden(&decken)?;
            decken = n;
            text = t;
        }
        if liste.len() > 1 {
            text = format!("{} Deckenänderungen · zuletzt {text}", liste.len());
        }
        let mut book = p.book.clone();
        book.decken = decken;
        p.install_ready(p.doc.clone(), book, false);
        p.note(format!("{text}. Strg+Z nimmt es zurück."), false);
        Ok(text)
    }
}

impl Plan {
    fn decke_auftraege(&mut self, liste: Vec<Auftrag>) {
        if liste.is_empty() {
            return;
        }
        if let Err(e) = Auftrag::ausfuehren_alle(&liste, self) {
            self.note(e, true);
        }
    }

    /// Geschossplatte der aktiven Ebene als mehrschichtige Decke abbilden.
    /// Die Geschossplatte bleibt für die Höhen des Gebäudes maßgebend.
    pub(crate) fn decke_aus_geschossplatte(&mut self) -> R<String> {
        let ebene = self.book.index();
        let kontur = self
            .book
            .house
            .as_ref()
            .and_then(|h| h.levels.get(ebene))
            .map(|f| super::werkzeug::ausrichten(f.plate.outline.clone()))
            .ok_or("Ohne Gebäudemodell gibt es keine Geschossplatte.")?;
        let typ = self.decke.typ().to_owned();
        let uk = self.decke_unterkante(ebene, &typ);
        let r = Auftrag::Anlegen { ebene, typ, kontur, unterkante: uk }.ausfuehren(self);
        match &r {
            Ok(_) => self.decke.gewaehlt = self.book.decken.liste.keys().next_back().copied(),
            Err(e) => self.note(e.clone(), true),
        }
        r
    }

    /// Einträge im Rechtsklickmenü einer Decke.
    pub(crate) fn kontext_decke(&mut self, ui: &mut Ui, id: u32, _punkt: Pt) {
        let Some(d) = self.book.decken.get(id).cloned() else {
            ui.close_menu();
            return;
        };
        ui.add_space(2.);
        ui.label(bold(format!("Decke D-{id:02} · {}", d.typ.name), 12.5).color(SUB));
        ui.separator();
        use crate::kontext::punkt;
        if punkt(ui, "Eigenschaften …", "Doppelklick") {
            self.decke.gewaehlt = Some(id);
            self.decke.fenster = true;
        }
        if punkt(ui, "Öffnung durch alle Schichten", "") {
            self.decke_oeffnung_starten(id, None);
        }
        let boden: Vec<usize> = (0..d.schichten())
            .filter(|&i| d.typ.schichten[i].rolle > Rolle::Tragschicht)
            .collect();
        if !boden.is_empty() && punkt(ui, "Öffnung nur im Bodenaufbau", "") {
            self.decke_oeffnung_starten(id, Some(boden));
        }
        if punkt(ui, "Randstreifen an Wänden", "") {
            let l = raender_an_waenden(&d, self.current(), 0.01);
            if l.is_empty() {
                self.note("An dieser Decke liegt keine Wand an einer Kante.", true);
            }
            self.decke_auftraege(l);
        }
        ui.menu_button("Deckentyp", |ui| {
            for t in deckentypen() {
                if ui.selectable_label(t.id == d.typ.id, t.titel()).clicked() && t.id != d.typ.id {
                    self.decke_auftraege(vec![Auftrag::Typ { decke: id, typ: t.id.clone() }]);
                    ui.close_menu();
                }
            }
        });
        ui.separator();
        if punkt(ui, "Decke löschen", "Entf") {
            self.decke_auftraege(vec![Auftrag::Entfernen { decke: id }]);
            self.decke.gewaehlt = None;
            self.decke.fenster = false;
        }
    }

    /// Eigenschaftenfenster der gewählten Decke. Einmal je Bild.
    pub(crate) fn decke_fenster(&mut self, c: &Context) {
        let Some(id) = self.decke.gewaehlt.filter(|_| self.decke.fenster) else {
            return;
        };
        let Some(d) = self.book.decken.get(id).cloned() else {
            self.decke.fenster = false;
            return;
        };
        let mut offen = true;
        let mut auftraege = Vec::new();
        let mut oeffnung = None;
        let mut tragangabe = None; // STR-01
        Window::new(format!("Decke D-{id:02}"))
            .id(Id::new("decke-eigenschaften"))
            .open(&mut offen)
            .default_width(460.)
            .resizable(true)
            .collapsible(false)
            .show(c, |ui| {
                ScrollArea::vertical().max_height(560.).show(ui, |ui| {
                    fenster_inhalt(ui, &d, self.current(), &mut auftraege, &mut oeffnung);
                    let key = crate::tragangaben::decke(id);
                    tragangabe = crate::tragangaben::eigenschaften(ui, &self.book, &key);
                });
            });
        if !offen {
            self.decke.fenster = false;
        }
        self.decke_auftraege(auftraege);
        if let Some(a) = tragangabe {
            self.tragangabe_auftrag(&a);
        }
        if let Some(s) = oeffnung {
            self.decke_oeffnung_starten(id, s);
        }
    }
}

fn fenster_inhalt(
    ui: &mut Ui,
    d: &Decke,
    doc: &Doc,
    auftraege: &mut Vec<Auftrag>,
    oeffnung: &mut Option<Option<Vec<usize>>>,
) {
    let id = d.id;
    ui.horizontal(|ui| {
        ui.label(txt("Typ"));
        ComboBox::from_id_salt("decke-typ")
            .width(300.)
            .selected_text(d.typ.titel())
            .show_ui(ui, |ui| {
                for t in deckentypen() {
                    if ui.selectable_label(t.id == d.typ.id, t.titel()).on_hover_text(t.aufbau()).clicked()
                        && t.id != d.typ.id
                    {
                        auftraege.push(Auftrag::Typ { decke: id, typ: t.id.clone() });
                    }
                }
            });
    });
    let flaeche = crate::platte::flaeche(&d.kontur);
    ui.label(
        txt(format!(
            "Ebene {} · UK {} m · {} m² Kontur · {} Ecken",
            d.ebene,
            komma(d.unterkante, 3),
            komma(flaeche, 2),
            d.kontur.len()
        ))
        .color(SUB),
    );
    ui.add_space(6.);
    ui.label(bold("Schichten von oben", 13.));
    Grid::new("decke-schichten").striped(true).num_columns(4).show(ui, |ui| {
        for i in (0..d.schichten()).rev() {
            let s = &d.typ.schichten[i];
            let (r, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
            ui.painter().rect_filled(r, 2, farbe(s.rolle));
            ui.label(format!(
                "{} · {}",
                s.rolle.label(),
                super::baustoff(&s.stoff).map_or(s.stoff.as_str(), |m| super::kurz(&m.name))
            ));
            ui.label(format!("{:.0} mm", s.dicke * 1000.));
            let g = d.gefaelle.iter().find(|g| g.schicht == i);
            let jetzt = g.map_or(0., |g| (g.neigung * 1000.).round() / 10.);
            let richtung = g.map_or(RICHTUNGEN[0].1, |g| g.richtung);
            ui.horizontal(|ui| {
                ComboBox::from_id_salt(("decke-gefaelle", i))
                    .width(70.)
                    .selected_text(if jetzt > 0. { format!("{} %", komma(jetzt, 1)) } else { "eben".into() })
                    .show_ui(ui, |ui| {
                        for p in NEIGUNGEN {
                            let t = if p > 0. { format!("{} %", komma(p, 1)) } else { "eben".into() };
                            if ui.selectable_label((p - jetzt).abs() < 1e-6, t).clicked() && (p - jetzt).abs() > 1e-6 {
                                auftraege.push(Auftrag::Gefaelle {
                                    decke: id,
                                    schicht: i,
                                    gefaelle: gefaelle(d, i, richtung, p),
                                });
                            }
                        }
                    });
                if jetzt > 0. {
                    let titel = RICHTUNGEN
                        .iter()
                        .find(|(_, r)| (r.x - richtung.x).abs() + (r.y - richtung.y).abs() < 1e-6)
                        .map_or("frei", |(t, _)| t);
                    ComboBox::from_id_salt(("decke-richtung", i))
                        .width(140.)
                        .selected_text(titel)
                        .show_ui(ui, |ui| {
                            for (t, r) in RICHTUNGEN {
                                if ui.selectable_label(t == titel, t).clicked() && t != titel {
                                    auftraege.push(Auftrag::Gefaelle {
                                        decke: id,
                                        schicht: i,
                                        gefaelle: gefaelle(d, i, r, jetzt),
                                    });
                                }
                            }
                        });
                }
            });
            ui.end_row();
        }
    });
    ui.add_space(8.);
    ui.horizontal(|ui| {
        ui.label(bold("Öffnungen", 13.));
        if ui.button("Zeichnen · alle Schichten").clicked() {
            *oeffnung = Some(None);
        }
        let boden: Vec<usize> = (0..d.schichten())
            .filter(|&i| d.typ.schichten[i].rolle > Rolle::Tragschicht)
            .collect();
        if !boden.is_empty() && ui.button("Nur Bodenaufbau").clicked() {
            *oeffnung = Some(Some(boden));
        }
    });
    if d.oeffnungen.is_empty() {
        ui.label(txt("Keine Öffnung").color(SUB));
    }
    for o in &d.oeffnungen {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} · {} m²", o.name, komma(crate::platte::flaeche(&o.kontur), 2)));
            for i in 0..d.schichten() {
                let mut an = o.wirkt(i);
                let kurz = d.typ.schichten[i].rolle.label();
                if ui.checkbox(&mut an, "").on_hover_text(kurz).changed() {
                    let mut l: Vec<usize> = (0..d.schichten()).filter(|&j| if j == i { an } else { o.wirkt(j) }).collect();
                    l.sort();
                    let mut neu = o.clone();
                    neu.schichten = (l.len() != d.schichten()).then_some(l);
                    auftraege.push(Auftrag::Oeffnung { decke: id, oeffnung: neu });
                }
            }
            if ui.small_button("Schließen").clicked() {
                auftraege.push(Auftrag::OeffnungEntfernen { decke: id, id: o.id });
            }
        });
    }
    ui.add_space(8.);
    ui.horizontal(|ui| {
        ui.label(bold("Randanschlüsse", 13.));
        if ui.button("Randstreifen an Wänden").on_hover_text("Estrich und Trittschalldämmung an allen Kanten, an denen eine Wand anliegt").clicked() {
            auftraege.extend(raender_an_waenden(d, doc, 0.01));
        }
    });
    for r in &d.raender {
        ui.horizontal(|ui| {
            ui.label(format!(
                "Kante {} · {} · {}{}",
                r.kante + 1,
                d.typ.schichten.get(r.schicht).map_or("?", |s| s.rolle.label()),
                randtext(r.art),
                r.wand.map_or(String::new(), |w| format!(" · Wand {w}"))
            ));
            if ui.small_button("Lösen").clicked() {
                auftraege.push(Auftrag::Rand {
                    decke: id,
                    rand: Rand { art: Randart::Buendig, ..r.clone() },
                });
            }
        });
    }
    let neu_id = Id::new(("decke-rand-neu", id));
    let (mut kante, mut schicht, mut art) =
        ui.data(|m| m.get_temp::<(usize, usize, usize)>(neu_id)).unwrap_or((0, 0, 1));
    ui.horizontal(|ui| {
        ComboBox::from_id_salt("decke-rand-kante")
            .width(70.)
            .selected_text(format!("Kante {}", kante + 1))
            .show_ui(ui, |ui| {
                for k in 0..d.kontur.len() {
                    ui.selectable_value(&mut kante, k, format!("Kante {}", k + 1));
                }
            });
        ComboBox::from_id_salt("decke-rand-schicht")
            .width(120.)
            .selected_text(d.typ.schichten.get(schicht).map_or("?", |s| s.rolle.label()))
            .show_ui(ui, |ui| {
                for (i, s) in d.typ.schichten.iter().enumerate() {
                    ui.selectable_value(&mut schicht, i, s.rolle.label());
                }
            });
        ComboBox::from_id_salt("decke-rand-art")
            .width(130.)
            .selected_text(RANDARTEN[art.min(RANDARTEN.len() - 1)].0)
            .show_ui(ui, |ui| {
                for (n, (t, _)) in RANDARTEN.iter().enumerate() {
                    ui.selectable_value(&mut art, n, *t);
                }
            });
        if ui.button("Setzen").clicked() {
            let (a, b) = (d.kontur[kante % d.kontur.len()], d.kontur[(kante + 1) % d.kontur.len()]);
            auftraege.push(Auftrag::Rand {
                decke: id,
                rand: Rand {
                    kante,
                    schicht,
                    art: RANDARTEN[art.min(RANDARTEN.len() - 1)].1,
                    wand: wand_an(doc, a, b),
                },
            });
        }
    });
    ui.data_mut(|m| m.insert_temp(neu_id, (kante.min(d.kontur.len() - 1), schicht.min(d.schichten() - 1), art)));
    ui.add_space(8.);
    ui.label(bold("Mengen je Schicht", 13.));
    match super::geometrie::mengen(d) {
        Ok(m) => {
            Grid::new("decke-mengen").striped(true).num_columns(6).show(ui, |ui| {
                for t in ["Schicht", "Baustoff", "m²", "m³", "t", "Dicke mm"] {
                    ui.label(bold(t, 12.).color(SUB));
                }
                ui.end_row();
                for z in m.iter().rev() {
                    ui.label(z.rolle.label());
                    ui.label(&z.baustoff);
                    ui.label(komma(z.flaeche, 2));
                    ui.label(komma(z.volumen, 3));
                    ui.label(komma(z.masse / 1000., 2));
                    ui.label(if (z.dicke_max - z.dicke_min).abs() < 5e-4 {
                        format!("{:.0}", z.dicke_min * 1000.)
                    } else {
                        format!("{:.0}–{:.0}", z.dicke_min * 1000., z.dicke_max * 1000.)
                    });
                    ui.end_row();
                }
            });
            let streifen: f64 = m.iter().map(|z| z.randstreifen).sum();
            if streifen > 0. {
                ui.label(txt(format!("Randdämmstreifen {} m", komma(streifen, 2))).color(SUB));
            }
        }
        Err(e) => {
            ui.colored_label(RED, e);
        }
    }
    ui.add_space(8.);
    if ui.button(RichText::new("Decke löschen").color(RED)).clicked() {
        auftraege.push(Auftrag::Entfernen { decke: id });
    }
}

/// Typleiste der Typwahl für das Deckenwerkzeug und für eine gewählte Decke.
/// Liefert `true`, wenn sie die Leiste übernommen hat.
pub(crate) fn leiste(ui: &mut Ui, p: &mut Plan, werkzeug: Tool) -> bool {
    let zeichnen = p.decke_aktiv();
    let gewaehlt = (werkzeug == Tool::Select && p.sel.is_none())
        .then_some(p.decke.gewaehlt)
        .flatten()
        .and_then(|id| p.book.decken.get(id).cloned());
    if !zeichnen && gewaehlt.is_none() {
        return false;
    }
    let aktuell = match (&gewaehlt, p.decke.ziel) {
        (Some(d), _) if !zeichnen => d.typ.id.clone(),
        (_, Ziel::Oeffnung(d)) => p.book.decken.get(d).map_or(p.decke.typ().to_owned(), |d| d.typ.id.clone()),
        _ => p.decke.typ().to_owned(),
    };
    let t = deckentyp(&aktuell);
    ui.horizontal(|ui| {
        ui.label(txt("Typ"));
        let mut wahl = None;
        let r = ComboBox::from_id_salt("decke-typwahl")
            .width(230.)
            .selected_text(bold(t.map_or(aktuell.clone(), |t| t.titel()), 12.5))
            .show_ui(ui, |ui| {
                for t in deckentypen() {
                    if ui.selectable_label(t.id == aktuell, t.titel()).on_hover_text(t.aufbau()).clicked() {
                        wahl = Some(t.id.clone());
                    }
                }
            });
        r.response.on_hover_text("Deckentyp aus der Bauteilbibliothek");
        schichtbild(ui, t, vec2(56., 18.));
        if let Some(w) = wahl.filter(|w| *w != aktuell) {
            match (&gewaehlt, zeichnen) {
                (Some(d), false) => p.decke_auftraege(vec![Auftrag::Typ { decke: d.id, typ: w }]),
                _ => p.decke.typ = Some(w),
            }
        }
    });
    if zeichnen {
        ui.separator();
        let oeffnung = matches!(p.decke.ziel, Ziel::Oeffnung(_));
        for m in Modus::ALLE {
            if oeffnung && matches!(m, Modus::Raum | Modus::Waende) {
                continue;
            }
            if ui
                .selectable_label(p.decke.modus == m, m.titel())
                .on_hover_text(m.hinweis())
                .clicked()
            {
                p.decke.modus = m;
                p.decke.abbrechen();
            }
        }
        ui.separator();
        if let Ziel::Oeffnung(d) = p.decke.ziel {
            ui.label(bold(format!("Öffnung in D-{d:02}"), 12.5).color(RED));
            if ui.small_button("Fertig").clicked() {
                p.decke.ziel = Ziel::Decke;
                p.decke.abbrechen();
            }
        } else if p.book.house.is_some()
            && ui
                .button("Aus Geschossplatte")
                .on_hover_text("Kontur der Geschossplatte als mehrschichtige Decke übernehmen")
                .clicked()
        {
            let _ = p.decke_aus_geschossplatte();
        }
    } else if let Some(d) = gewaehlt {
        ui.label(bold(format!("D-{:02}", d.id), 13.).color(TEAL));
        if ui.button("Eigenschaften …").clicked() {
            p.decke.fenster = true;
        }
    }
    true
}

/// Kleines Schichtbild, Belag oben.
fn schichtbild(ui: &mut Ui, t: Option<&super::Deckentyp>, size: Vec2) {
    let (r, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 2, WHITE);
    if let Some(t) = t {
        let total = t.dicke().max(1e-6);
        let mut y = r.bottom();
        for s in &t.schichten {
            let h = (s.dicke / total) as f32 * r.height();
            let s_r = Rect::from_min_max(pos2(r.left(), y - h), pos2(r.right(), y));
            p.rect_filled(s_r, 0, farbe(s.rolle));
            p.hline(r.x_range(), y - h, Stroke::new(0.6f32, INK.gamma_multiply(0.4)));
            y -= h;
        }
        resp.on_hover_text(t.aufbau());
    }
    p.rect_stroke(r, 2, Stroke::new(1f32, EDGE), StrokeKind::Inside);
}
