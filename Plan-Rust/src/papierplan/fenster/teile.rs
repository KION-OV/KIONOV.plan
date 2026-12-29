//! ENT-04 · Liste der gelesenen Teile mit Entscheidung und Korrektur.
use super::*;

/// Korrektur eines Teils oder ein neues Teil. Zahlen bleiben Text, bis alles
/// gültig ist.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Formular {
    /// Ohne Nummer entsteht ein neues Teil.
    pub teil: Option<u32>,
    was: Was,
    felder: Vec<String>,
}
impl Formular {
    pub fn neu(b: &Blatt, teil: Option<u32>, was: Was) -> Self {
        let m = schreiben;
        let felder = match &was {
            Was::Wand { a, b, dicke } => vec![m(a.x), m(a.y), m(b.x), m(b.y), m(*dicke)],
            Was::Oeffnung { wand, mitte, breite, .. } => {
                let abstand = match b.teil(*wand).map(|w| &w.was) {
                    Ok(Was::Wand { a, .. }) if teil.is_some() => m(a.dist(*mitte)),
                    _ => String::new(),
                };
                vec![wand.to_string(), abstand, if teil.is_some() { m(*breite) } else { String::new() }]
            }
            Was::Treppe { start, ende, breite, linien, .. } => {
                vec![m(start.x), m(start.y), m(ende.x), m(ende.y), m(*breite), linien.to_string()]
            }
            Was::Raum { punkt, name } => vec![m(punkt.x), m(punkt.y), name.clone()],
            Was::Mass { a, b, text } => vec![m(a.x), m(a.y), m(b.x), m(b.y), text.clone()],
        };
        Self { teil, was, felder }
    }
    /// Leere Eingabe für ein neues Teil. Maße gibt die Person an.
    fn leer(b: &Blatt, was: Was) -> Self {
        let mut f = Self::neu(b, None, was);
        if !matches!(f.was, Was::Oeffnung { .. }) {
            f.felder.iter_mut().for_each(String::clear);
        }
        f
    }
    fn namen(&self) -> &'static [(&'static str, &'static str)] {
        match self.was {
            Was::Wand { .. } => &[("Anfang X", "m"), ("Anfang Y", "m"), ("Ende X", "m"), ("Ende Y", "m"), ("Dicke", "m")],
            Was::Oeffnung { .. } => &[("Wand Nummer", ""), ("Mitte ab Wandanfang", "m"), ("Breite", "m")],
            Was::Treppe { .. } => &[
                ("Anfang X", "m"),
                ("Anfang Y", "m"),
                ("Ende X", "m"),
                ("Ende Y", "m"),
                ("Breite", "m"),
                ("Steigungen", ""),
            ],
            Was::Raum { .. } => &[("Punkt X", "m"), ("Punkt Y", "m"), ("Name", "")],
            Was::Mass { .. } => &[("Anfang X", "m"), ("Anfang Y", "m"), ("Ende X", "m"), ("Ende Y", "m"), ("Maßzahl", "")],
        }
    }
    pub fn vorgang(&self, b: &Blatt) -> R<Vorgang> {
        let namen = self.namen();
        let z = |i: usize| zahl(&self.felder[i], namen[i].0);
        let p = |i: usize| Ok::<_, String>(Pt::new(z(i)?, z(i + 1)?));
        let ganz = |i: usize| {
            self.felder[i].trim().parse::<u32>().map_err(|_| format!("{} als ganze Zahl eingeben.", namen[i].0))
        };
        let was = match &self.was {
            Was::Wand { .. } => Was::Wand { a: p(0)?, b: p(2)?, dicke: z(4)? },
            Was::Oeffnung { typ, anschlag, .. } => {
                let wand = ganz(0)?;
                let Was::Wand { a, b: e, .. } = &b.teil(wand)?.was else {
                    return Err(format!("W{wand} ist keine Wand."));
                };
                let mitte = *a + richtung(*a, *e) * z(1)?;
                Was::Oeffnung { wand, mitte, breite: z(2)?, typ: *typ, anschlag: *anschlag }
            }
            Was::Treppe { aufwaerts, .. } => Was::Treppe {
                start: p(0)?,
                ende: p(2)?,
                breite: z(4)?,
                linien: ganz(5)? as usize,
                aufwaerts: *aufwaerts,
            },
            Was::Raum { .. } => Was::Raum { punkt: p(0)?, name: self.felder[2].trim().into() },
            Was::Mass { .. } => Was::Mass { a: p(0)?, b: p(2)?, text: self.felder[4].trim().into() },
        };
        Ok(match self.teil {
            Some(teil) => Vorgang::Aendern { blatt: b.nr, teil, was },
            None => Vorgang::Ergaenzen { blatt: b.nr, was },
        })
    }
}

pub(super) fn zeigen(ui: &mut Ui, e: &mut Editor, b: &Blatt) -> Option<Tat> {
    let mut tat = None;
    if e.formular.is_some() {
        karton(ui, |ui| tat = eingabe(ui, e));
        return tat;
    }
    if let Some(t) = e.teil.and_then(|nr| b.teil(nr).ok()) {
        karton(ui, |ui| tat = einzeln(ui, e, b, t));
        ui.add_space(8.);
    }
    let hinweise = pruefung::hinweise(b);
    let schwer = hinweise.iter().filter(|h| h.schwer).count();
    let titel = if schwer > 0 {
        format!("Hinweise · {} zu klären", schwer)
    } else {
        format!("Hinweise · {}", hinweise.len())
    };
    CollapsingHeader::new(bold(titel, 14.)).id_salt((ID, "hinweise")).default_open(true).show(ui, |ui| {
        for (i, h) in hinweise.iter().enumerate() {
            let text = txt(&h.text).size(13.).color(if h.schwer { RED } else { WARNUNG });
            ui.push_id(i, |ui| match h.teil {
                Some(nr) => {
                    if ui.add(Label::new(text).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        e.teil = Some(nr);
                    }
                }
                None => {
                    ui.label(text);
                }
            });
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut e.nur_offene, "Nur offene");
        ui.menu_button("Teil ergänzen …", |ui| {
            let null = Pt::default();
            let wand = match e.teil.and_then(|nr| b.teil(nr).ok()).map(|t| (t.nr, &t.was)) {
                Some((nr, Was::Wand { .. })) => nr,
                Some((_, Was::Oeffnung { wand, .. })) => *wand,
                _ => 1,
            };
            let oeffnung = |typ| Was::Oeffnung { wand, mitte: null, breite: 1., typ, anschlag: None };
            for (name, was) in [
                ("Wand", Was::Wand { a: null, b: null, dicke: 0.1 }),
                ("Tür", oeffnung(Typ::Tuer)),
                ("Fenster", oeffnung(Typ::Fenster)),
                ("Stelle ohne Wand", oeffnung(Typ::Luecke)),
                ("Treppe", Was::Treppe { start: null, ende: null, breite: 1., linien: 2, aufwaerts: None }),
                ("Raum", Was::Raum { punkt: null, name: String::new() }),
                ("Maß", Was::Mass { a: null, b: null, text: String::new() }),
            ] {
                if ui.button(name).clicked() {
                    tat = Some(Tat::Formular(Box::new(Formular::leer(b, was))));
                    ui.close_menu();
                }
            }
        });
    });
    for t in &b.teile {
        if e.nur_offene && t.stand != Stand::Vorschlag {
            continue;
        }
        let frage = if t.unsicher.is_some() && t.stand == Stand::Vorschlag { " · unsicher" } else { "" };
        let geprueft = if t.geprueft.is_some() { " · geprüft" } else { "" };
        let text = format!("{} · {}\n{}{frage}{geprueft}", t.name(), fachauftrag::beschreibung(&t.was), t.stand.titel());
        if ui.selectable_label(e.teil == Some(t.nr), txt(text).size(13.).color(INK)).clicked() {
            e.teil = Some(t.nr);
        }
    }
    tat
}

fn einzeln(ui: &mut Ui, e: &mut Editor, b: &Blatt, t: &Teil) -> Option<Tat> {
    let mut tat = None;
    ui.label(bold(format!("{} · {}", t.name(), t.stand.titel()), 15.));
    ui.label(txt(fachauftrag::beschreibung(&t.was)).size(13.).color(INK));
    if let Some(g) = &t.unsicher {
        ui.label(txt(g).size(13.).color(WARNUNG));
    }
    if t.ergaenzt {
        ui.label(txt("Ergänzt, nicht im Bild erkannt.").size(13.));
    }
    if let Some(g) = &t.gelesen {
        ui.label(txt(format!("Ursprünglich gelesen: {}", fachauftrag::beschreibung(g))).size(13.));
    }
    match &t.geprueft {
        Some(p) => ui.label(txt(format!("Am Original geprüft von {} am {}", p.person, p.datum)).size(13.)),
        None => ui.label(txt("Unbestätigt").size(13.)),
    };
    let teile = vec![t.nr];
    ui.horizontal_wrapped(|ui| {
        if !t.stand.uebernommen() {
            if t.stand != Stand::Angenommen && ui.add(knopf("Annehmen", true)).clicked() {
                tat = Some(Tat::Vorgang(Vorgang::Annehmen { blatt: b.nr, teile: teile.clone() }));
            }
            if ui.add(knopf("Korrigieren …", false)).clicked() {
                tat = Some(Tat::Formular(Box::new(Formular::neu(b, Some(t.nr), t.was.clone()))));
            }
            if t.gilt() && ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Vorgang(Vorgang::Verwerfen { blatt: b.nr, teile: teile.clone() }));
            }
            if t.stand != Stand::Vorschlag && ui.add(knopf("Wieder offen", false)).clicked() {
                tat = Some(Tat::Vorgang(Vorgang::Zuruecksetzen { blatt: b.nr, teile: teile.clone() }));
            }
        }
    });
    if t.geprueft.is_none() && matches!(t.stand, Stand::Angenommen | Stand::Uebernommen(_)) {
        ui.horizontal_wrapped(|ui| {
            let l = ui.label(txt("Geprüft von").size(13.));
            ui.add(TextEdit::singleline(&mut e.person).desired_width(130.)).labelled_by(l.id);
            if ui.add_enabled(!e.person.trim().is_empty(), knopf("Am Original geprüft", false)).clicked() {
                tat = Some(Tat::Vorgang(Vorgang::Bestaetigen {
                    blatt: b.nr,
                    teile: teile.clone(),
                    person: e.person.clone(),
                    datum: crate::bestand::ansicht::heute(),
                }));
            }
        });
    }
    tat
}

fn eingabe(ui: &mut Ui, e: &mut Editor) -> Option<Tat> {
    let mut tat = None;
    let (f, _) = e.formular.as_mut()?;
    let titel = f.teil.map_or_else(|| "Teil ergänzen".to_owned(), |nr| format!("{}{nr} korrigieren", f.was.kuerzel()));
    ui.label(bold(titel, 15.));
    if f.teil.is_none() {
        ui.label(txt("Nur ergänzen, was auf dem Papier oder am Bau belegt ist.").size(13.));
    }
    let namen = f.namen();
    for ((name, einheit), wert) in namen.iter().zip(&mut f.felder) {
        feld(ui, name, einheit, wert);
    }
    match &mut f.was {
        Was::Oeffnung { typ, anschlag, .. } => {
            ui.horizontal_wrapped(|ui| {
                for t in Typ::ALLE {
                    ui.selectable_value(typ, t, t.titel());
                }
            });
            if *typ == Typ::Tuer {
                let mut a = anschlag.unwrap_or(Anschlag { anfang: true, seite: true });
                let offen = anschlag.is_none();
                ui.horizontal_wrapped(|ui| {
                    ui.label(txt("Band").size(13.));
                    ui.selectable_value(&mut a.anfang, true, "Am Wandanfang");
                    ui.selectable_value(&mut a.anfang, false, "Am Wandende");
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(txt("Flügel").size(13.));
                    ui.selectable_value(&mut a.seite, true, "Rechte Seite");
                    ui.selectable_value(&mut a.seite, false, "Linke Seite");
                });
                if offen {
                    ui.label(txt("Der Anschlag ist noch offen. Ohne Angabe gilt die Vorgabe des Zeichenwerkzeugs.").size(12.));
                }
                if !offen || a != (Anschlag { anfang: true, seite: true }) {
                    *anschlag = Some(a);
                }
                ui.label(txt("Seiten in Laufrichtung der Wand gesehen.").size(12.));
            }
        }
        Was::Treppe { aufwaerts, .. } => {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt("Aufwärts").size(13.));
                ui.selectable_value(aufwaerts, None, "Offen");
                ui.selectable_value(aufwaerts, Some(true), "Anfang zum Ende");
                ui.selectable_value(aufwaerts, Some(false), "Ende zum Anfang");
            });
        }
        _ => {}
    }
    ui.horizontal_wrapped(|ui| {
        if ui.add(knopf("Übernehmen", true)).clicked() {
            tat = Some(Tat::FormularUebernehmen);
        }
        if ui.add(knopf("Abbrechen", false)).clicked() {
            tat = Some(Tat::Verwerfen);
        }
    });
    tat
}
