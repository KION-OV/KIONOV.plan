//! Fenster „Bewegungsflächen“: Liste, Eingabe mit Vorschau, Ergebnis mit
//! Zwischenwerten. Übernommen wird erst mit der Schaltfläche.
use super::ansicht::kurzzustand;
use super::auftrag::probe;
use super::bedienung::{Entwurf, Werkzeug};
use super::geometrie::{Art, Auswertung, Kontakt};
use super::rechnung::{schritt, OHNE_QUELLE};
use super::{komma, umgebung, Auftrag, Bezug, Form, MASS};
use crate::app::{bold, txt, Plan, RED, SUB, WARNUNG};
use crate::detail::Book;
use crate::kern::Pt;
use eframe::egui::*;

const HINWEIS: &str = "Geometrische Überschneidung im Grundriss, Türflügel bis 90° geöffnet. Keine Aussage zur Erfüllung einer Norm oder Vorschrift.";

enum Wunsch {
    Neu,
    Waehlen(u32),
    Bearbeiten(u32),
    Loesen(u32),
    Entfernen(u32),
    Uebernehmen,
    Verwerfen,
}

impl Plan {
    /// Aus der Befehlssuche. Ohne Bewegungsflächen beginnt gleich eine neue.
    pub(crate) fn bewegung_oeffnen(&mut self) {
        self.barrierefrei.fenster = true;
        if self.book.barrierefrei.is_empty() && self.barrierefrei.entwurf.is_none() {
            self.bewegung_neu(Bezug::Frei { mitte: self.center });
        }
    }

    /// Vorschau des Entwurfs. Rechnet nur, wenn sich Angaben oder Plan ändern.
    fn bewegung_entwurf_rechnen(&mut self) {
        let epoche = self.revision.epoch();
        let Some(e) = &mut self.barrierefrei.entwurf else {
            return;
        };
        let aktuell = e
            .vorschau
            .as_ref()
            .is_some_and(|(a, n, _)| *a == e.angaben && *n == epoche);
        if !aktuell {
            let v = probe(&self.doc, &self.book, e.ebene, &e.angaben);
            e.vorschau = Some((e.angaben.clone(), epoche, v));
        }
    }

    /// Einmal je Bild.
    pub(crate) fn bewegung_fenster(&mut self, c: &Context) {
        if !self.barrierefrei.fenster {
            return;
        }
        self.bewegung_nachfuehren();
        self.bewegung_entwurf_rechnen();
        let mut offen = true;
        let mut wunsch = None;
        let gesperrt = self.proposal.is_some();
        let wege = self.barrierewege_ansicht();
        let mut wegauftrag = None;
        let feld = crate::bereich::feld(c);
        let hoehe = (feld.height() - 116.).clamp(160., 620.);
        Window::new("Bewegungsflächen")
            .id(Id::new("bewegungsflaechen"))
            .open(&mut offen)
            .default_width(430.)
            .constrain_to(feld)
            .resizable(true)
            .collapsible(false)
            .show(c, |ui| {
                self.barrierefrei.wege.bereiche(ui);
                ScrollArea::vertical().max_height(hoehe).show(ui, |ui| {
                    if gesperrt {
                        ui.label(txt("Zuerst den offenen Vorschlag annehmen oder verwerfen.").color(WARNUNG));
                    }
                    if let Some(a) = &wege {
                        ui.add_enabled_ui(!gesperrt, |ui| {
                            let e = &mut self.barrierefrei.wege;
                            a.zeigen(ui, &self.book, e, &mut wegauftrag);
                        });
                        return;
                    }
                    ui.add_enabled_ui(!gesperrt, |ui| {
                        if let Some(e) = &mut self.barrierefrei.entwurf {
                            entwurf(ui, &self.book, e, &mut wunsch);
                        } else {
                            liste(ui, &self.book, &self.barrierefrei, &mut wunsch);
                        }
                    });
                    ui.add_space(8.);
                    ui.label(txt(HINWEIS).color(SUB));
                });
            });
        if !offen {
            self.barrierefrei.fenster = false;
            self.barrierefrei.entwurf = None;
        }
        if let Some(Err(e)) = wegauftrag.map(|a: super::wege::Wegauftrag| a.ausfuehren(self)) {
            self.note(e, true);
        }
        match wunsch {
            None => {}
            Some(Wunsch::Neu) => self.bewegung_neu(Bezug::Frei { mitte: self.center }),
            Some(Wunsch::Waehlen(id)) => self.bewegung_waehlen(id),
            Some(Wunsch::Bearbeiten(id)) => self.bewegung_bearbeiten(id),
            Some(Wunsch::Loesen(id)) => self.bewegung_loesen(id),
            Some(Wunsch::Entfernen(id)) => {
                self.bewegung_auftrag(Auftrag::Entfernen { flaeche: id });
            }
            Some(Wunsch::Verwerfen) => self.barrierefrei.entwurf = None,
            Some(Wunsch::Uebernehmen) => self.bewegung_uebernehmen(),
        }
    }

    fn bewegung_uebernehmen(&mut self) {
        let Some(e) = &self.barrierefrei.entwurf else {
            return;
        };
        let angaben = e.angaben.clone();
        let merken = (angaben.form, angaben.quelle.clone());
        let auftrag = match e.flaeche {
            Some(flaeche) => Auftrag::Aendern { flaeche, angaben },
            None => Auftrag::Anlegen {
                ebene: e.ebene,
                angaben,
            },
        };
        if let Some(id) = self.bewegung_auftrag(auftrag) {
            self.barrierefrei.entwurf = None;
            self.barrierefrei.letzte = Some(merken);
            self.bewegung_waehlen(id);
        }
    }
}

fn zahl<'a>(v: &'a mut f64, einheit: &'static str, stellen: usize) -> DragValue<'a> {
    DragValue::new(v)
        .speed(0.01)
        .suffix(einheit)
        .custom_formatter(move |v, _| komma(v, stellen))
        .custom_parser(|t| t.trim().replace(',', ".").parse().ok())
}

fn entwurf(ui: &mut Ui, book: &Book, e: &mut Entwurf, wunsch: &mut Option<Wunsch>) {
    let titel = match e.flaeche.and_then(|id| book.barrierefrei.liste.get(&id)) {
        Some(f) => format!("{} bearbeiten", f.kennung()),
        None => "Neue Bewegungsfläche".into(),
    };
    ui.label(bold(titel, 13.5));
    let a = &mut e.angaben;
    ui.label(
        txt(format!(
            "{} · {}",
            book.level_name(e.ebene),
            umgebung::bezug_text(book, &a.bezug)
        ))
        .color(SUB),
    );
    Grid::new("bewegung-angaben")
        .num_columns(2)
        .spacing(vec2(12., 6.))
        .show(ui, |ui| {
            ui.label("Name");
            ui.add(TextEdit::singleline(&mut a.name).hint_text("optional"));
            ui.end_row();

            ui.label("Form");
            ui.horizontal(|ui| {
                let rechteck = matches!(a.form, Form::Rechteck { .. });
                if ui.selectable_label(rechteck, "Rechteck").clicked() && !rechteck {
                    a.form = Form::Rechteck {
                        breite: 0.,
                        tiefe: 0.,
                    };
                }
                if ui.selectable_label(!rechteck, "Kreis").clicked() && rechteck {
                    a.form = Form::Kreis { durchmesser: 0. };
                }
            });
            ui.end_row();

            let bereich = 0.0..=MASS[1];
            match &mut a.form {
                Form::Rechteck { breite, tiefe } => {
                    ui.label("Gefordertes Maß");
                    ui.horizontal(|ui| {
                        ui.add(zahl(breite, " m", 3).range(bereich.clone()))
                            .on_hover_text("Breite entlang der Bezugskante");
                        ui.label("×");
                        ui.add(zahl(tiefe, " m", 3).range(bereich))
                            .on_hover_text("Tiefe vor der Bezugskante");
                    });
                }
                Form::Kreis { durchmesser } => {
                    ui.label("Geforderter Durchmesser");
                    ui.add(zahl(durchmesser, " m", 3).range(bereich));
                }
            }
            ui.end_row();

            ui.label("Quelle des Maßes");
            ui.add(
                TextEdit::singleline(&mut a.quelle.beleg)
                    .hint_text("Dokument, Abschnitt oder Vorgabe"),
            );
            ui.end_row();
            ui.label("Stand der Quelle");
            ui.add(TextEdit::singleline(&mut a.quelle.stand).hint_text("Ausgabe oder Datum"));
            ui.end_row();

            if let Bezug::Tuer { seite, .. } = &mut a.bezug {
                ui.label("Türseite");
                if ui
                    .button("Andere Seite")
                    .on_hover_text("Die Fläche liegt dann auf der anderen Seite der Wand.")
                    .clicked()
                {
                    *seite = seite.andere();
                }
                ui.end_row();
            }
            match &mut a.bezug {
                Bezug::Frei { mitte } => {
                    ui.label("Mitte x / y");
                    ui.horizontal(|ui| {
                        ui.add(zahl(&mut mitte.x, " m", 3));
                        ui.add(zahl(&mut mitte.y, " m", 3));
                    });
                }
                Bezug::Tuer { quer, vor, .. } | Bezug::Objekt { quer, vor, .. } => {
                    ui.label("Quer / Abstand davor");
                    ui.horizontal(|ui| {
                        ui.add(zahl(quer, " m", 3));
                        ui.add(zahl(vor, " m", 3));
                    });
                }
            }
            ui.end_row();

            ui.label("Drehung");
            ui.add(zahl(&mut a.drehung, "°", 1).speed(1.).range(-360.0..=360.0));
            ui.end_row();
        });
    let leer = match a.form {
        Form::Rechteck { breite, tiefe } => breite <= 0. || tiefe <= 0.,
        Form::Kreis { durchmesser } => durchmesser <= 0.,
    };
    if !a.quelle.belegt() {
        ui.label(txt("Quelle und Stand eintragen. Ohne sie bleibt das Ergebnis ungeklärt.").color(WARNUNG));
    }
    let belegt = a.quelle.belegt();
    ui.add_space(4.);
    let gut = match e.vorschau.as_ref().map(|v| &v.2) {
        _ if leer => {
            ui.label(txt("Das geforderte Maß eingeben.").color(SUB));
            false
        }
        Some(Ok((_, v))) => {
            ui.label(bold("Vorschau", 12.5));
            ergebnis(ui, book, v, belegt);
            true
        }
        Some(Err(t)) => {
            ui.label(txt(t).color(RED));
            false
        }
        None => false,
    };
    ui.add_space(6.);
    ui.horizontal(|ui| {
        if ui.add_enabled(gut, Button::new("Übernehmen")).clicked() {
            *wunsch = Some(Wunsch::Uebernehmen);
        }
        if ui.button("Verwerfen").clicked() {
            *wunsch = Some(Wunsch::Verwerfen);
        }
    });
}

fn liste(ui: &mut Ui, book: &Book, w: &Werkzeug, wunsch: &mut Option<Wunsch>) {
    if ui.button("Neue Fläche frei im Raum").clicked() {
        *wunsch = Some(Wunsch::Neu);
    }
    ui.label(txt("An einer Tür oder einem Möbel: im Grundriss mit der rechten Maustaste darauf klicken.").color(SUB));
    if book.barrierefrei.liste.is_empty() {
        return;
    }
    ui.add_space(6.);
    let aktiv = book.index();
    for f in book.barrierefrei.liste.values() {
        let ix = f.ix(book);
        let zustand = match (w.offen.get(&f.id), w.befunde.get(&f.id)) {
            (Some(grund), _) => grund.clone(),
            (_, Some(b)) => kurzzustand(&b.ergebnis, f.angaben.quelle.belegt()),
            _ => "Noch nicht gerechnet".into(),
        };
        let ort = ix.map_or("Geschoss fehlt".to_string(), |i| book.level_name(i).to_string());
        let gewaehlt = w.gewaehlt == Some(f.id);
        let zeile = format!("{} · {}\n{ort} · {zustand}", f.titel(), f.angaben.form.text());
        let mut r = ui.selectable_label(gewaehlt, txt(zeile));
        if ix != Some(aktiv) {
            r = r.on_hover_text("Liegt nicht im gezeigten Geschoss.");
        }
        if r.clicked() {
            *wunsch = Some(Wunsch::Waehlen(f.id));
        }
    }
    let Some(f) = w.gewaehlt.and_then(|id| book.barrierefrei.liste.get(&id)) else {
        return;
    };
    ui.add_space(8.);
    ui.separator();
    ui.label(bold(f.titel(), 13.5));
    let q = &f.angaben.quelle;
    ui.label(txt(format!(
        "{} · {} · Eingaberevision {}",
        f.angaben.form.text(),
        umgebung::bezug_text(book, &f.angaben.bezug),
        f.revision
    )));
    if q.belegt() {
        ui.label(txt(format!("Quelle des Maßes: {} · {}", q.beleg, q.stand)));
    }
    if let Some(grund) = w.offen.get(&f.id) {
        ui.label(txt(format!("Nicht gerechnet. {grund}")).color(WARNUNG));
    }
    match w.befunde.get(&f.id).map(|b| &b.ergebnis) {
        Some(Ok(a)) => {
            ergebnis(ui, book, a, q.belegt());
            protokoll(ui, w, f.id);
        }
        Some(Err(e)) => {
            ui.label(txt(e).color(RED));
        }
        None => {}
    }
    ui.add_space(6.);
    ui.horizontal(|ui| {
        if ui.button("Bearbeiten").clicked() {
            *wunsch = Some(Wunsch::Bearbeiten(f.id));
        }
        if !matches!(f.angaben.bezug, Bezug::Frei { .. })
            && ui
                .button("Vom Bezug lösen")
                .on_hover_text("Die Fläche bleibt liegen und folgt Tür oder Möbel nicht mehr.")
                .clicked()
        {
            *wunsch = Some(Wunsch::Loesen(f.id));
        }
        if ui.button("Entfernen").clicked() {
            *wunsch = Some(Wunsch::Entfernen(f.id));
        }
    });
}

fn ort(p: Pt) -> String {
    format!("x {} / y {} m", komma(p.x, 2), komma(p.y, 2))
}

fn ergebnis(ui: &mut Ui, book: &Book, a: &Auswertung, belegt: bool) {
    let farbe = if a.betroffen() > 0 { RED } else { SUB };
    ui.label(
        txt(format!(
            "Überschnitten {} m² von {} m² · frei {} m²",
            komma(a.gesamt, 3),
            komma(a.inhalt, 3),
            komma((a.inhalt - a.gesamt).max(0.), 3)
        ))
        .color(farbe),
    );
    for t in &a.treffer {
        let name = umgebung::name(book, t.art, &t.id);
        // Bei Möbeln nennt der Name allein nicht, worum es geht.
        let name = match t.art {
            Art::Moebel | Art::Sanitaer => format!("{} {name}", t.art.titel()),
            _ => name,
        };
        match t.kontakt {
            Kontakt::Ueberschneidung => {
                ui.label(
                    txt(format!(
                        "{name}: {} m² bei {}",
                        komma(t.flaeche, 3),
                        ort(t.ort)
                    ))
                    .color(RED),
                );
            }
            Kontakt::Beruehrung => {
                ui.label(txt(format!(
                    "{name}: berührt bei {}, keine Überschneidung",
                    ort(t.ort)
                )));
            }
            Kontakt::Getrennt => {}
        }
    }
    if !belegt {
        ui.label(txt(OHNE_QUELLE).color(WARNUNG));
    }
}

/// Eingaben und Zwischenwerte des letzten Laufs aus dem Rechenstand.
fn protokoll(ui: &mut Ui, w: &Werkzeug, id: u32) {
    let Some(l) = w
        .stand
        .ergebnisse
        .get(&schritt(id))
        .and_then(|e| e.gueltig())
    else {
        return;
    };
    CollapsingHeader::new("Eingaben und Zwischenwerte")
        .id_salt(("bewegung-protokoll", id))
        .show(ui, |ui| {
            ui.label(txt(format!(
                "{} · Version {} · {} · Prüfsumme {}",
                l.methode.name,
                l.methode.version,
                l.programmversion,
                &l.eingabe_hash[..l.eingabe_hash.len().min(12)]
            )));
            Grid::new(("bewegung-werte", id))
                .striped(true)
                .num_columns(3)
                .show(ui, |ui| {
                    let kopf = format!("bf/{id}/");
                    for (k, e) in l.eingaben.iter().filter(|(k, _)| k.starts_with(&kopf)) {
                        ui.label(txt(&k[kopf.len()..]));
                        ui.label(txt(format!("{} {}", komma(e.wert, 4), e.einheit)));
                        ui.label(txt(format!("{} · {}", e.herkunft.objekt, e.herkunft.stand)));
                        ui.end_row();
                    }
                    for (k, (v, einheit)) in l.werte.iter().chain(&l.zwischenwerte) {
                        ui.label(txt(k));
                        ui.label(txt(format!("{} {einheit}", komma(*v, 5))));
                        ui.label("");
                        ui.end_row();
                    }
                });
        });
}
