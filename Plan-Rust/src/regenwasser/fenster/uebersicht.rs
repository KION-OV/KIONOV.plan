//! Kopfzeile und Listen: nächster Schritt, Summen je Fallrohr, Eingaben mit
//! Quelle und offene Stellen.
use super::*;
use crate::app::{GUT, SUB, WARNUNG};
use crate::baukoerper::uid;

mod zuordnung;

/// Wert mit Einheit. Ein fehlender Wert ist ungeklärt, nicht null.
pub(super) fn wert(v: Option<f64>, stellen: usize, einheit: &str) -> String {
    v.map_or("ungeklärt".to_string(), |v| {
        format!("{} {einheit}", zahl(v, stellen))
    })
}
/// Dachfläche ohne Rinne und ohne Ablauf in m².
pub(super) fn ohne_ablauf(a: &Auswertung) -> f64 {
    let n = &a.netz;
    n.offen.iter().map(|&i| n.teilflaechen[i].grund).sum()
}
/// Abfluss an den Enden des Netzes. Weitergeleitetes Wasser zählt einmal.
fn gesamt(a: &Auswertung) -> Option<f64> {
    let mut enden = a.fallrohre.iter().filter(|f| f.weiter.is_none()).peekable();
    enden.peek()?;
    enden.map(|f| f.abfluss).sum()
}

pub(super) fn kopf(ui: &mut Ui, c: &Context, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Dachentwässerung"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
            if u.zurueck
                && ui
                    .add(knopf("Rückgängig", false))
                    .on_hover_text("Letzte Änderung aus diesem Bereich zurücknehmen (Strg+Z)")
                    .clicked()
            {
                tat = Some(Tat::Zurueck);
            }
        });
    });
    if let Some(a) = e.bild.as_ref().and_then(Bild::gezeigt) {
        ui.horizontal_wrapped(|ui| {
            let flaeche = format!("Dachfläche {} m²", zahl(a.netz.grund(), 2));
            ui.label(bold(flaeche, 13.));
            ui.separator();
            let offen = ohne_ablauf(a);
            if offen > 0. {
                let text = format!("{} m² ohne Ablauf", zahl(offen, 2));
                ui.label(bold(text, 13.).color(RED));
            } else {
                ui.label(bold("Alle Flächen haben einen Ablauf", 13.).color(GUT));
            }
            ui.separator();
            let abfluss = format!("Abfluss aller Fallrohre {}", wert(gesamt(a), 2, "l/s"));
            ui.label(bold(abfluss, 13.));
            ui.separator();
            ui.label(txt("Entwurf ohne Nachweis und Rohrbemessung"));
        });
    }
    tat
}

pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut l = Liste {
        book: u.book,
        a: e.bild.as_ref()?.gezeigt()?,
        wahl: &e.auswahl,
        tat: None,
    };
    l.naechster_schritt(ui);
    l.summen(ui);
    l.eingaben(ui);
    l.befunde(ui);
    l.teilflaechen(ui);
    l.rinnen(ui);
    l.ablaeufe(ui);
    l.tat
}

struct Liste<'a> {
    book: &'a Book,
    a: &'a Auswertung,
    wahl: &'a Auswahl,
    tat: Option<Tat>,
}

fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(12.);
    ui.label(bold(text, 16.));
}
fn beleg_text(b: &Beleg) -> String {
    format!("Quelle: {} · {}", b.quelle, b.stand)
}
fn leer() -> Beleg {
    Beleg {
        quelle: String::new(),
        stand: String::new(),
    }
}
/// Nächster freier Name, etwa „Rinne 3“.
fn neuer_name<'a>(art: &str, vorhanden: impl Iterator<Item = &'a str>) -> String {
    let belegt: BTreeSet<&str> = vorhanden.collect();
    let mut i = belegt.len() + 1;
    while belegt.contains(format!("{art} {i}").as_str()) {
        i += 1;
    }
    format!("{art} {i}")
}
fn neuer_ablauf(dach: &str) -> Formular {
    Formular::neu(Entwurf::Ablauf {
        dach: dach.into(),
        ablauf: Ablauf {
            id: uid(),
            // Ohne Namen zählt das Dachmodell die Abläufe durch.
            name: String::new(),
            ort: Pt::default(),
            durchmesser: None,
        },
    })
}
fn neue_regenspende() -> Formular {
    Formular::neu(Entwurf::Wasser(Vorgang::Regen {
        regen: Regen {
            spende: 0.,
            dauer: 0.,
            beleg: leer(),
        },
    }))
}
fn neuer_beiwert(dach: &str) -> Formular {
    Formular::neu(Entwurf::Wasser(Vorgang::Beiwert {
        dach: dach.into(),
        wert: 0.,
        beleg: leer(),
    }))
}

impl Liste<'_> {
    fn waehlbar(&mut self, ui: &mut Ui, ziel: Auswahl, text: RichText) {
        if ui
            .add(SelectableLabel::new(*self.wahl == ziel, text))
            .clicked()
        {
            self.tat = Some(Tat::Waehlen(ziel));
        }
    }
    fn formular(&mut self, ui: &mut Ui, text: &str, f: impl FnOnce() -> Formular) {
        if ui.button(text).clicked() {
            self.tat = Some(Tat::Formular(f()));
        }
    }
    fn vorgang(&mut self, ui: &mut Ui, text: &str, v: impl FnOnce() -> Vorgang) {
        self.formular(ui, text, || Formular::aendern(Entwurf::Wasser(v())));
    }

    /// Die eine Angabe, die als Nächstes weiterhilft.
    fn schritt(&self) -> Option<(String, &'static str, Formular)> {
        let e = &self.book.regenwasser;
        let alle = daecher(self.book);
        if let Some(d) = alle.iter().find(|d| d.ablaeufe.is_empty()) {
            return Some((
                format!("{} hat noch keinen Ablauf.", d.name),
                "Ablauf setzen …",
                neuer_ablauf(&d.id),
            ));
        }
        let luecke = alle.iter().find(|d| {
            let rohr = |id: &String| e.fallrohre.iter().any(|f| f.ablaeufe.contains(id));
            d.ablaeufe.iter().any(|a| !rohr(&a.id))
                || self.a.netz.teilflaechen.iter().any(|t| {
                    t.dach == d.id && !t.flach && self.rinne_an(t.traufe, &t.dach).is_none()
                })
        });
        if let Some(d) = luecke {
            return Some((
                format!(
                    "{} hat Traufen ohne Rinne oder Abläufe ohne Fallrohr.",
                    d.name
                ),
                "Rinnen und Fallrohre vorschlagen …",
                Formular::aendern(Entwurf::Wasser(Vorgang::Vorschlag { dach: d.id.clone() })),
            ));
        }
        if e.regen.is_none() {
            return Some((
                "Ohne Regenspende bleibt der Abfluss ungeklärt.".into(),
                "Regenspende eintragen …",
                neue_regenspende(),
            ));
        }
        let d = alle.iter().find(|d| {
            !e.beiwerte.contains_key(&d.id) && begruenung::dachbeiwert_noetig(self.book, &d.id)
        })?;
        Some((
            format!("{} hat noch keinen Abflussbeiwert.", d.name),
            "Abflussbeiwert eintragen …",
            neuer_beiwert(&d.id),
        ))
    }
    fn rinne_an(&self, t: Traufe, dach: &str) -> Option<&Rinne> {
        self.book
            .regenwasser
            .rinnen
            .iter()
            .find(|r| r.dach == dach && r.traufen.contains(&t))
    }
    fn naechster_schritt(&mut self, ui: &mut Ui) {
        if let Some((grund, aktion, f)) = self.schritt() {
            ui.label(txt(grund).size(14.).color(INK));
            if ui.add(knopf(aktion, true)).clicked() {
                self.tat = Some(Tat::Formular(f));
            }
        }
    }

    fn summen(&mut self, ui: &mut Ui) {
        let (book, a) = (self.book, self.a);
        abschnitt(ui, "Summen je Fallrohr");
        if a.fallrohre.is_empty() {
            ui.label(txt("Noch kein Fallrohr eingetragen."));
        }
        for (i, (s, f)) in a
            .fallrohre
            .iter()
            .zip(&book.regenwasser.fallrohre)
            .enumerate()
        {
            ui.push_id(("fallrohr", i), |ui| {
                ui.horizontal_wrapped(|ui| {
                    farbpunkt(ui, i);
                    self.waehlbar(
                        ui,
                        Auswahl::Fallrohr(s.id.clone()),
                        bold(s.name.as_str(), 14.),
                    );
                    let farbe = if s.abfluss.is_some() { INK } else { WARNUNG };
                    let text = format!("Abfluss {}", wert(s.abfluss, 2, "l/s"));
                    ui.label(bold(text, 14.).color(farbe));
                });
                ui.label(txt(format!(
                    "Grundfläche {} · abflusswirksam {}",
                    wert(s.grund, 2, "m²"),
                    wert(s.wirksam, 2, "m²")
                )));
                let ziel = match (&f.ziel, &s.weiter) {
                    (_, Some(z)) => format!("Entwässert auf das tiefere Dach in {z}"),
                    (Some(Ziel::Einleitung { name }), None) => format!("Einleitstelle: {name}"),
                    (Some(Ziel::Dach { .. }), None) => "Auslauf auf ein Dach ungeklärt".into(),
                    (None, None) => "Einleitstelle noch offen".into(),
                };
                ui.label(txt(ziel));
                if let Some(m) = &s.meldung {
                    ui.label(txt(m.as_str()).color(WARNUNG));
                }
                ui.horizontal_wrapped(|ui| {
                    self.vorgang(ui, "Ändern …", || Vorgang::Fallrohr {
                        fallrohr: f.clone(),
                    });
                    self.vorgang(ui, "Entfernen …", || Vorgang::FallrohrEntfernen {
                        id: f.id.clone(),
                    });
                });
            });
            ui.add_space(4.);
        }
        self.formular(ui, "Neues Fallrohr …", || {
            let alle = book.regenwasser.fallrohre.iter();
            Formular::neu(Entwurf::Wasser(Vorgang::Fallrohr {
                fallrohr: Fallrohr {
                    id: uid(),
                    name: neuer_name("Fallrohr", alle.map(|f| f.name.as_str())),
                    ablaeufe: Vec::new(),
                    ziel: None,
                    masse: Default::default(),
                },
            }))
        });
    }

    fn eingaben(&mut self, ui: &mut Ui) {
        let book = self.book;
        let e = &book.regenwasser;
        abschnitt(ui, "Eingaben mit Quelle");
        match &e.regen {
            Some(r) => {
                let text = format!(
                    "Regenspende {} l/(s·ha) über {} min",
                    zahl(r.spende, 1),
                    zahl(r.dauer, 0)
                );
                ui.label(txt(text).size(14.).color(INK));
                ui.label(txt(beleg_text(&r.beleg)));
                ui.push_id("regen", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        self.vorgang(ui, "Ändern …", || Vorgang::Regen { regen: r.clone() });
                        self.vorgang(ui, "Entfernen …", || Vorgang::RegenEntfernen);
                    });
                });
            }
            None => {
                ui.label(txt("Regenspende fehlt").size(14.).color(WARNUNG));
                ui.push_id("regen", |ui| {
                    self.formular(ui, "Eintragen …", neue_regenspende);
                });
            }
        }
        for d in daecher(book) {
            ui.add_space(6.);
            ui.push_id(("beiwert", &d.id), |ui| match e.beiwerte.get(&d.id) {
                Some(w) => {
                    let text = format!("{} · Abflussbeiwert {}", d.name, zahl(w.wert, 2));
                    ui.label(txt(text).size(14.).color(INK));
                    ui.label(txt(beleg_text(&w.beleg)));
                    ui.horizontal_wrapped(|ui| {
                        self.vorgang(ui, "Ändern …", || Vorgang::Beiwert {
                            dach: d.id.clone(),
                            wert: w.wert,
                            beleg: w.beleg.clone(),
                        });
                        self.vorgang(ui, "Entfernen …", || Vorgang::BeiwertEntfernen {
                            dach: d.id.clone(),
                        });
                    });
                }
                None if !begruenung::dachbeiwert_noetig(book, &d.id) => {
                    let text = format!("{} · Abflussbeiwerte aus dem Gründach", d.name);
                    ui.label(txt(text).size(14.).color(INK));
                }
                None => {
                    let text = format!("{} · Abflussbeiwert fehlt", d.name);
                    ui.label(txt(text).size(14.).color(WARNUNG));
                    self.formular(ui, "Eintragen …", || neuer_beiwert(&d.id));
                }
            });
        }
    }

    fn befunde(&mut self, ui: &mut Ui) {
        let a = self.a;
        for (stufe, titel, farbe) in [
            (Stufe::Offen, "Offene Stellen", RED),
            (Stufe::Hinweis, "Hinweise", SUB),
        ] {
            let liste: Vec<&Befund> = a.netz.befunde.iter().filter(|b| b.stufe == stufe).collect();
            if liste.is_empty() {
                continue;
            }
            abschnitt(ui, &format!("{titel} {}", liste.len()));
            for (i, b) in liste.into_iter().enumerate() {
                let mut text = b.text.clone();
                if b.grund > 0. {
                    text += &format!(" · {} m²", zahl(b.grund, 2));
                }
                let text = txt(text).size(13.).color(farbe);
                ui.push_id((titel, i), |ui| match b.ort {
                    Some(p) => self.waehlbar(ui, Auswahl::Stelle(p), text),
                    None => {
                        ui.label(text);
                    }
                });
            }
        }
    }
}

/// Farbe des Fallrohrs wie im Grundriss.
pub(super) fn farbpunkt(ui: &mut Ui, fallrohr: usize) {
    let (r, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
    ui.painter()
        .circle_filled(r.center(), 5., grundriss::farbe(fallrohr));
}
