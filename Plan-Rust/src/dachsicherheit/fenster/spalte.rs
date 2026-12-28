//! Kopfzeile und Spalte: nächster Schritt, Ergebnis der Kontrolle,
//! Grenzwerte mit Quelle und alle Bauteile des Dachs.
use super::formular::Art;
use super::*;
use crate::app::{GUT, SUB, WARNUNG};
use crate::baukoerper::uid;

pub(super) fn kopf(ui: &mut Ui, c: &Context, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Dachsicherheit"));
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
    ui.horizontal_wrapped(|ui| {
        if let Some(a) = e.bild.as_ref().map(Bild::gezeigt).filter(|a| !a.daecher.is_empty()) {
            let n = a.maengel();
            let offen = a.daecher.iter().flat_map(|d| &d.befunde).filter(|b| b.stufe == Stufe::Offen).count();
            if n > 0 {
                let t = if n == 1 { "1 Mangel".to_owned() } else { format!("{n} Mängel") };
                ui.label(bold(t, 13.).color(RED));
                ui.separator();
            }
            if offen > 0 {
                let t = if offen == 1 { "1 Angabe offen".to_owned() } else { format!("{offen} Angaben offen") };
                ui.label(bold(t, 13.).color(WARNUNG));
                ui.separator();
            }
            if n + offen == 0 {
                ui.label(bold("Geometrische Kontrolle ohne Mängel", 13.).color(GUT));
                ui.separator();
            }
        }
        ui.label(txt(KEIN_NACHWEIS));
    });
    tat
}

fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(12.);
    ui.label(bold(text, 16.));
}

/// Kennzahlen und Befunde eines Dachs.
pub(super) fn ergebnis(ui: &mut Ui, d: &Dachstand) {
    if let Some(f) = &d.fehler {
        ui.label(txt(f.as_str()).size(13.).color(RED));
        return;
    }
    if d.sichert {
        let t = match d.luecke() {
            Some(l) => format!("Dachrand {} m, davon {} m offen", zahl(d.randlaenge(), 2), zahl(l, 2)),
            None => format!("Dachrand {} m, Abdeckung offen", zahl(d.randlaenge(), 2)),
        };
        ui.label(txt(t).size(13.).color(INK));
        let summe = |wert: fn(&super::super::kontrolle::Randstand) -> f64| d.rand.iter().map(wert).sum::<f64>();
        let teile: Vec<String> = [
            ("Geländer", summe(|r| r.gelaender)),
            ("Attika", summe(|r| r.attika)),
            ("vom Seil erreicht", summe(|r| r.seil)),
        ]
        .into_iter()
        .filter(|x| x.1 > 0.)
        .map(|(name, l)| format!("{name} {} m", zahl(l, 2)))
        .collect();
        if !teile.is_empty() {
            ui.label(txt(teile.join(" · ")));
        }
    }
    for b in &d.befunde {
        let farbe = match b.stufe {
            Stufe::Mangel => RED,
            Stufe::Offen => WARNUNG,
            Stufe::Hinweis => SUB,
        };
        ui.label(txt(b.text.as_str()).size(13.).color(farbe));
    }
}

pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let bild = e.bild.as_ref()?;
    let d = u.dach(&e.auswahl)?;
    let mut l = Liste { u, d, a: bild.bisher.dach(&d.id), wahl: &e.auswahl, tat: None };
    l.naechster_schritt(ui);
    l.flaeche(ui);
    l.kontrolle(ui);
    l.bauteile(ui);
    l.grenzwerte(ui);
    l.tat
}

struct Liste<'a> {
    u: &'a Umfeld<'a>,
    d: &'a Dach,
    a: Option<&'a Dachstand>,
    wahl: &'a Auswahl,
    tat: Option<Tat>,
}
impl Liste<'_> {
    fn formular(&mut self, ui: &mut Ui, knopf: Button, f: impl FnOnce() -> Formular) {
        if ui.add(knopf).clicked() {
            self.tat = Some(Tat::Formular(Box::new(f())));
        }
    }

    /// Dach und die eine Handlung, die als Nächstes weiterhilft.
    fn naechster_schritt(&mut self, ui: &mut Ui) {
        let (b, d) = (self.u.book, self.d);
        ui.label(bold(d.name.as_str(), 16.));
        if daecher(b).len() > 1 {
            ui.label(txt("Ein Klick in der Aufsicht wechselt das Dach."));
        }
        let s = &b.dachsicherheit;
        let fehlt = [Grenze::Randabstand, Grenze::Seillaenge].iter().any(|g| s.grenze(&d.id, *g).is_none());
        if s.vorgabe(&d.id).is_none() {
            ui.label(txt("Zuerst Randabstand und Seillänge mit Quelle eintragen.").size(14.).color(INK));
            self.formular(ui, knopf("Grenzwerte eintragen …", true), || Formular::grenzwerte(b, &d.id));
        } else if !fehlt && self.a.is_none_or(|a| !a.sichert) && !matches!(self.wahl, Auswahl::Flaeche(..)) {
            ui.label(txt("Eine Dachfläche anklicken und Anschlagpunkte vorschlagen lassen.").size(14.).color(INK));
        }
    }

    /// Vorschläge für die gewählte Dachfläche.
    fn flaeche(&mut self, ui: &mut Ui) {
        let Auswahl::Flaeche(dach, teil, kante) = self.wahl else { return };
        let (d, b) = (self.d, self.u.book);
        let (teil, kante) = (*teil, *kante);
        abschnitt(ui, "Gewählte Dachfläche");
        let neigung = d.teile.get(teil).map_or(0., |t| t.neigung_von(kante));
        ui.label(txt(format!("{} · Neigung {}°", d.teilname((teil, kante)), zahl(neigung, 1))).size(14.).color(INK));
        let s = &b.dachsicherheit;
        if s.grenze(dach, Grenze::Randabstand).is_some() && s.grenze(dach, Grenze::Seillaenge).is_some() {
            let haupt = self.a.is_none_or(|a| !a.sichert);
            self.formular(ui, knopf("Anschlagpunkte vorschlagen …", haupt), || {
                let v = Vorgang::PunkteVorschlagen { id: uid(), dach: dach.clone(), teil, kante };
                Formular::vorgang("Anschlagpunkte vorschlagen".into(), "Übernehmen", v)
            });
        }
        if neigung > FLACH_BIS {
            self.formular(ui, knopf("Schneefang vorschlagen …", false), || {
                Formular::schneefang(uid(), (dach.clone(), teil, kante))
            });
        }
    }

    fn kontrolle(&mut self, ui: &mut Ui) {
        let Some(a) = self.a else { return };
        if a.fehler.is_none() && !a.sichert && a.befunde.is_empty() {
            return;
        }
        abschnitt(ui, "Kontrolle");
        ergebnis(ui, a);
    }

    fn bauteile(&mut self, ui: &mut Ui) {
        let (b, d) = (self.u.book, self.d);
        abschnitt(ui, "Bauteile");
        let liste: Vec<&Bauteil> = b.dachsicherheit.bauteile.iter().filter(|t| t.dach == d.id).collect();
        for t in &liste {
            let gewaehlt = matches!(self.wahl, Auswahl::Bauteil(id) if *id == t.id);
            ui.push_id(("dachsicherheit", &t.id), |ui| {
                ui.horizontal(|ui| {
                    if ui.add(SelectableLabel::new(gewaehlt, bold(t.name.as_str(), 14.))).clicked() {
                        let ziel = if gewaehlt { Auswahl::Nichts } else { Auswahl::Bauteil(t.id.clone()) };
                        self.tat = Some(Tat::Waehlen(ziel));
                    }
                    if let Some(k) = self.a.and_then(|a| kennzahl(a, &t.id)) {
                        ui.label(txt(k));
                    }
                });
                if gewaehlt {
                    ui.horizontal_wrapped(|ui| {
                        self.formular(ui, Button::new("Ändern …"), || Formular::bauteil(t));
                        self.formular(ui, Button::new("Entfernen …"), || {
                            let v = Vorgang::Entfernen { id: t.id.clone() };
                            Formular::vorgang(format!("{} entfernen", t.name), "Entfernen", v)
                        });
                    });
                }
            });
        }
        if liste.is_empty() {
            ui.label(txt("Noch keine Bauteile auf diesem Dach."));
        }
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| {
            let punkte = self.a.map_or(0, |a| a.punkte.len());
            for art in Art::ALLE {
                // Ein Seil braucht zwei Punkte, ein Schneefang eine Neigung.
                let geht = match art {
                    Art::Seilsystem => punkte >= 2,
                    Art::Schneefang => d.teile.iter().any(|t| t.neigung > FLACH_BIS),
                    _ => true,
                };
                if geht {
                    self.formular(ui, Button::new(format!("+ {}", art.titel())), || {
                        Formular::bauteil_neu(b, &d.id, art)
                    });
                }
            }
        });
    }

    fn grenzwerte(&mut self, ui: &mut Ui) {
        let (b, d) = (self.u.book, self.d);
        let Some(v) = b.dachsicherheit.vorgabe(&d.id) else { return };
        abschnitt(ui, "Grenzwerte");
        for g in Grenze::ALLE {
            match v.wert(g) {
                Some(w) => {
                    ui.label(txt(format!("{} {} m", g.titel(), komma(w.wert))).color(INK));
                    ui.label(txt(format!("Quelle: {}", w.beleg.text())));
                }
                None => {
                    ui.label(txt(format!("{} offen", g.titel())).color(WARNUNG));
                }
            }
        }
        self.formular(ui, Button::new("Grenzwerte ändern …"), || Formular::grenzwerte(b, &d.id));
    }
}

/// Die wichtigste Zahl zu einem Bauteil.
fn kennzahl(d: &Dachstand, id: &str) -> Option<String> {
    let m = |v: f64| format!("{} m", zahl(v, 2));
    if let Some(x) = d.punkte.iter().find(|x| x.id == id) {
        let rand = x.randabstand.map_or("neben dem Dach".to_owned(), |r| format!("Dachrand {}", m(r)));
        let flaeche = if x.bereich.is_empty() { String::new() } else { format!(" · erreicht {} m²", zahl(x.flaeche, 1)) };
        return Some(rand + &flaeche);
    }
    if let Some(x) = d.seile.iter().find(|x| x.id == id) {
        return Some(format!("Seil {} über {} Punkte", m(x.laenge), x.ecken.len()));
    }
    if let Some(x) = d.gelaender.iter().find(|x| x.id == id) {
        return Some(format!("{}, {} hoch", m(x.laenge), m(x.hoehe)));
    }
    if let Some(x) = d.wege.iter().find(|x| x.id == id) {
        return Some(format!("{}, {} breit", m(x.laenge), m(x.breite)));
    }
    let x = d.faenge.iter().find(|x| x.id == id)?;
    let traufe = x.abstand.map_or(String::new(), |a| format!(", {} zur Traufe", m(a)));
    Some(m(x.laenge) + &traufe)
}
