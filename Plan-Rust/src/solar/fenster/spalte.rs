//! Kopfzeile und Spalte: nächster Schritt, Auswahl, Modulfelder mit
//! Ergebnissen, Module nach Datenblatt und offene Angaben.
use super::*;
use crate::app::{GUT, SUB, WARNUNG};
use crate::baukoerper::uid;
use crate::solar::ansicht::rgb;
use crate::solar::strang::{auslegen, Pruefstand};
use crate::solar::vorgang::kennwerte;

pub(super) fn kopf(ui: &mut Ui, c: &Context, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Solaranlage"));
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
    let Some(a) = e.bild.as_ref().map(Bild::gezeigt).filter(|a| !a.felder.is_empty()) else {
        return tat;
    };
    ui.horizontal_wrapped(|ui| {
        for art in Art::ALLE {
            if a.felder.iter().any(|f| f.art == art) {
                ui.label(bold(format!("{} {}", art.titel(), stueck(a.module(art))), 13.));
                ui.separator();
            }
        }
        ui.label(bold(format!("Modulfläche {} m²", zahl(a.modulflaeche(), 2)), 13.));
        ui.separator();
        if a.felder.iter().any(|f| f.art == Art::Photovoltaik) {
            let l = a.leistung().map_or("offen".to_owned(), |l| format!("{} kWp", zahl(l, 2)));
            ui.label(bold(format!("Leistung {l}"), 13.));
            ui.separator();
        }
        let (n, gestoert) = (a.ungueltig(), a.felder.iter().filter(|f| f.fehler.is_some()).count());
        if n > 0 {
            ui.label(bold(format!("{} ungültig", stueck(n)), 13.).color(RED));
        }
        if gestoert > 0 {
            let t = if gestoert == 1 { "1 Feld nicht prüfbar".into() } else { format!("{gestoert} Felder nicht prüfbar") };
            ui.label(bold(t, 13.).color(RED));
        }
        if n + gestoert == 0 {
            ui.label(bold("Alle Module passen", 13.).color(GUT));
        }
        ui.separator();
        ui.label(txt("Ohne Ertrag und Nachweis"));
    });
    tat
}

fn stueck(n: usize) -> String {
    if n == 1 {
        "1 Modul".into()
    } else {
        format!("{n} Module")
    }
}
fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(12.);
    ui.label(bold(text, 16.));
}
/// Nächster freier Name, etwa „Feld 3“.
fn neuer_name(b: &Book) -> String {
    let mut i = b.solar.felder.len() + 1;
    while b.solar.felder.iter().any(|f| f.name == format!("Feld {i}")) {
        i += 1;
    }
    format!("Feld {i}")
}
fn neues_modul() -> Formular {
    Formular::modul(uid(), None)
}
fn neues_feld(b: &Book, flaeche: Option<(String, usize, usize)>) -> Formular {
    Formular::feld_neu(uid(), neuer_name(b), b, flaeche)
}

pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let bild = e.bild.as_ref()?;
    let mut l = Liste {
        b: u.book,
        a: &bild.bisher,
        schatten: bild.schatten.as_ref(),
        zeigen: e.schatten_zeigen,
        ziel: e.ziel,
        wahl: &e.auswahl,
        tat: None,
    };
    l.naechster_schritt(ui);
    l.auswahl(ui);
    l.felder(ui);
    l.schatten(ui);
    l.module(ui);
    l.straenge(ui);
    l.tat
}

struct Liste<'a> {
    b: &'a Book,
    a: &'a Auswertung,
    schatten: Option<&'a R<Schatten>>,
    /// Die Aufsicht zeigt den Schatten.
    zeigen: bool,
    ziel: Option<&'static str>,
    wahl: &'a Auswahl,
    tat: Option<Tat>,
}
impl Liste<'_> {
    fn formular(&mut self, ui: &mut Ui, knopf: Button, f: impl FnOnce() -> Formular) {
        if ui.add(knopf).clicked() {
            self.tat = Some(Tat::Formular(Box::new(f())));
        }
    }

    /// Die eine Handlung, die als Nächstes weiterhilft.
    fn naechster_schritt(&mut self, ui: &mut Ui) {
        let b = self.b;
        if b.solar.module.is_empty() {
            ui.label(txt("Zuerst ein Modul oder einen Kollektor nach Datenblatt eintragen.").size(14.).color(INK));
            self.formular(ui, knopf("Modul eintragen …", true), neues_modul);
        } else if b.solar.felder.is_empty() {
            if !matches!(self.wahl, Auswahl::Flaeche(..)) {
                ui.label(txt("Eine Dachfläche anklicken oder das Feld im Formular zuordnen.").size(14.).color(INK));
                self.formular(ui, knopf("Modulfeld anlegen …", true), || neues_feld(b, None));
            }
        } else if let Some(f) = self.a.felder.iter().find(|f| f.fehler.is_none() && f.ungueltig() > 0) {
            ui.label(txt(format!("{}.", f.meldung().unwrap_or_default())).size(14.).color(RED));
            let id = f.id.clone();
            self.formular(ui, knopf("Neu belegen …", true), || {
                Formular::vorgang(format!("{} neu belegen", f.name), "Übernehmen", Vorgang::Belegen { id })
            });
        }
    }

    fn auswahl(&mut self, ui: &mut Ui) {
        let b = self.b;
        match self.wahl {
            Auswahl::Nichts => {}
            Auswahl::Flaeche(dach, teil, kante) => {
                let Some(d) = daecher(b).iter().find(|d| d.id == *dach) else { return };
                abschnitt(ui, "Gewählte Dachfläche");
                let neigung = d.teile.get(*teil).map_or(0., |t| t.neigung_von(*kante));
                let art = if neigung <= FLACH_BIS { "aufgeständert" } else { "dachparallel" };
                ui.label(txt(format!("{} · {}", d.name, d.teilname((*teil, *kante)))).size(14.).color(INK));
                ui.label(txt(format!("Neigung {}°, Module liegen {art}", zahl(neigung, 1))));
                if !b.solar.module.is_empty() {
                    let haupt = b.solar.felder.is_empty();
                    let ort = Some((dach.clone(), *teil, *kante));
                    self.formular(ui, knopf("Modulfeld auf dieser Fläche …", haupt), || neues_feld(b, ort));
                }
            }
            Auswahl::Feld(id, plaetze) if !plaetze.is_empty() => {
                let Some(f) = self.a.felder.iter().find(|f| f.id == *id) else { return };
                abschnitt(ui, &format!("{} gewählt", stueck(plaetze.len())));
                for x in f.plaetze.iter().filter(|x| plaetze.contains(&x.platz)).take(4) {
                    let ort = format!("{} · Spalte {}, Reihe {}", f.name, x.platz[0] + 1, x.platz[1] + 1);
                    match &x.grund {
                        Some(g) => ui.label(txt(format!("{ort} · {g}")).color(RED)),
                        None => ui.label(txt(ort)),
                    };
                }
                ui.label(txt("Weitere Klicks wählen Module dazu oder ab."));
                ui.horizontal_wrapped(|ui| {
                    if ui.add(knopf("Weglassen", false)).clicked() {
                        self.tat = Some(Tat::Sofort(Vorgang::Weglassen { id: id.clone(), plaetze: plaetze.clone() }));
                    }
                    if ui.add(knopf("Auswahl aufheben", false)).clicked() {
                        self.tat = Some(Tat::Waehlen(Auswahl::Feld(id.clone(), Vec::new())));
                    }
                });
            }
            Auswahl::Feld(..) => {}
        }
    }

    fn felder(&mut self, ui: &mut Ui) {
        let (b, a) = (self.b, self.a);
        if b.solar.felder.is_empty() {
            return;
        }
        abschnitt(ui, "Modulfelder");
        for (x, f) in a.felder.iter().zip(&b.solar.felder) {
            let gewaehlt = matches!(self.wahl, Auswahl::Feld(id, _) if *id == x.id);
            ui.push_id(("solarfeld", &x.id), |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
                    ui.painter().rect_filled(r, 2, rgb(x.art));
                    if ui.add(SelectableLabel::new(gewaehlt, bold(x.name.as_str(), 14.))).clicked() {
                        let ziel = if gewaehlt { Auswahl::Nichts } else { Auswahl::Feld(x.id.clone(), Vec::new()) };
                        self.tat = Some(Tat::Waehlen(ziel));
                    }
                    ui.label(txt(format!("{} · {}", x.art.titel(), x.dachname)));
                });
                if let Some(e) = &x.fehler {
                    ui.label(txt(format!("Nicht prüfbar: {e}")).size(13.).color(RED));
                } else {
                    ergebnis(ui, x);
                }
                ui.horizontal_wrapped(|ui| {
                    self.formular(ui, Button::new("Ändern …"), || Formular::feld(f));
                    let v = |titel: &str, aktion: &'static str, v: Vorgang| {
                        Formular::vorgang(format!("{} {titel}", f.name), aktion, v)
                    };
                    let id = || f.id.clone();
                    if x.fehler.is_none() {
                        self.formular(ui, Button::new("Neu belegen …"), || {
                            v("neu belegen", "Übernehmen", Vorgang::Belegen { id: id() })
                        });
                    }
                    if x.ungueltig() > 0 && x.anzahl > 0 {
                        self.formular(ui, Button::new("Ungültige entfernen …"), || {
                            v("bereinigen", "Entfernen", Vorgang::Bereinigen { id: id() })
                        });
                    }
                    self.formular(ui, Button::new("Entfernen …"), || {
                        v("entfernen", "Entfernen", Vorgang::FeldEntfernen { id: id() })
                    });
                });
                if gewaehlt {
                    quellen(ui, b, f);
                }
            });
            ui.add_space(6.);
        }
        self.formular(ui, Button::new("Neues Modulfeld …"), || neues_feld(b, None));
    }

    fn module(&mut self, ui: &mut Ui) {
        let b = self.b;
        if b.solar.module.is_empty() {
            return;
        }
        abschnitt(ui, "Module nach Datenblatt");
        for m in &b.solar.module {
            ui.push_id(("solarmodul", &m.id), |ui| {
                ui.label(txt(format!("{} · {}", m.name, m.art.titel())).size(14.).color(INK));
                ui.label(txt(modultext(m)));
                ui.label(txt(format!("Quelle: {}", m.beleg.text())));
                ui.horizontal_wrapped(|ui| {
                    self.formular(ui, Button::new("Ändern …"), || Formular::modul(m.id.clone(), Some(m)));
                    if !b.solar.felder.iter().any(|f| f.angabe.modul == m.id) {
                        self.formular(ui, Button::new("Entfernen …"), || {
                            let v = Vorgang::ModulEntfernen { id: m.id.clone() };
                            Formular::vorgang(format!("{} entfernen", m.name), "Entfernen", v)
                        });
                    }
                });
            });
            ui.add_space(4.);
        }
        self.formular(ui, Button::new("Neues Modul …"), neues_modul);
    }

    /// Besonnung der übernommenen Belegung.
    fn schatten(&mut self, ui: &mut Ui) {
        let Some(s) = self.schatten else { return };
        abschnitt(ui, "Schatten");
        let s = match s {
            Ok(s) => s,
            Err(e) => {
                ui.label(txt(format!("Offen: {e}")).color(WARNUNG));
                return;
            }
        };
        let mut an = self.zeigen;
        if ui.checkbox(&mut an, "Am 21. Dezember in der Aufsicht zeigen").changed() {
            self.tat = Some(Tat::Schatten(an));
        }
        for (x, f) in self.a.felder.iter().zip(&s.felder).filter(|(x, _)| x.anzahl > 0) {
            ui.label(txt(x.name.as_str()).size(13.).color(INK));
            for z in f.zeilen(x.anzahl) {
                ui.label(txt(z));
            }
        }
        if s.ohne_umgebung {
            ui.label(txt("Das Standortmodell ist zu fein und fehlt in dieser Prüfung.").color(WARNUNG));
        }
        ui.label(txt("Stunden mit Schatten auf mindestens einem Teil des Moduls, bei Sonnenhöhen ab 5°. Kein Ertrag."));
    }

    fn straenge(&mut self, ui: &mut Ui) {
        let b = self.b;
        if self.a.module(Art::Photovoltaik) == 0 && b.solar.straenge.is_empty() && b.solar.wechselrichter.is_empty() {
            return;
        }
        const TITEL: &str = "Stränge und Wechselrichter";
        if self.ziel == Some(TITEL) {
            ui.scroll_to_cursor(Some(Align::TOP));
        }
        abschnitt(ui, TITEL);
        let t = b.solar.temperatur.as_ref();
        match t {
            Some(t) => {
                ui.label(txt(format!("Zelltemperatur {} bis {} °C", komma(t.min), komma(t.max))).size(14.).color(INK));
                ui.label(txt(format!("Quelle: {}", t.beleg.text())));
            }
            None => {
                ui.label(txt("Offen: Zelltemperaturen für die Auslegung fehlen").color(WARNUNG));
            }
        }
        self.formular(ui, Button::new("Zelltemperaturen …"), || Formular::temperatur(t));
        ui.add_space(4.);
        for w in &b.solar.wechselrichter {
            ui.push_id(("solarwechselrichter", &w.id), |ui| {
                ui.label(txt(w.name.as_str()).size(14.).color(INK));
                ui.label(txt(w.text()));
                ui.label(txt(format!("Quelle: {}", w.beleg.text())));
                ui.horizontal_wrapped(|ui| {
                    self.formular(ui, Button::new("Ändern …"), || Formular::wechselrichter(w.id.clone(), Some(w)));
                    if !b.solar.straenge.iter().any(|x| x.wechselrichter == w.id) {
                        self.formular(ui, Button::new("Entfernen …"), || {
                            let v = Vorgang::WechselrichterEntfernen { id: w.id.clone() };
                            Formular::vorgang(format!("{} entfernen", w.name), "Entfernen", v)
                        });
                    }
                });
            });
            ui.add_space(4.);
        }
        self.formular(ui, Button::new("Neuer Wechselrichter …"), || Formular::wechselrichter(uid(), None));
        let s = auslegen(b, self.a);
        for (x, p) in b.solar.straenge.iter().zip(&s.straenge) {
            ui.add_space(4.);
            ui.push_id(("solarstrang", &x.id), |ui| {
                ui.label(txt(x.name.as_str()).size(14.).color(INK));
                ui.label(txt(x.text(&b.solar)));
                pruefstand(ui, p);
                ui.horizontal_wrapped(|ui| {
                    self.formular(ui, Button::new("Ändern …"), || Formular::strang(x));
                    self.formular(ui, Button::new("Entfernen …"), || {
                        let v = Vorgang::StrangEntfernen { id: x.id.clone() };
                        Formular::vorgang(format!("{} entfernen", x.name), "Entfernen", v)
                    });
                });
            });
        }
        for p in &s.eingaenge {
            ui.add_space(4.);
            ui.label(txt(p.name.as_str()).size(14.).color(INK));
            pruefstand(ui, p);
        }
        for o in &s.offen {
            ui.label(txt(o.as_str()).color(WARNUNG));
        }
        if !b.solar.wechselrichter.is_empty() && self.a.module(Art::Photovoltaik) > 0 {
            ui.add_space(4.);
            let mut i = b.solar.straenge.len() + 1;
            while b.solar.straenge.iter().any(|x| x.name == format!("Strang {i}")) {
                i += 1;
            }
            self.formular(ui, Button::new("Neuer Strang …"), || Formular::strang_neu(uid(), format!("Strang {i}"), b));
        }
        ui.label(txt("Ohne Leitungen, Schutzorgane und Einspeisung."));
    }
}

/// Vergleiche mit ihren Grenzen, Verletzungen in Rot.
fn pruefstand(ui: &mut Ui, p: &Pruefstand) {
    for v in &p.vergleiche {
        let (zusatz, farbe) = if v.passt() { ("passt", GUT) } else { ("Grenze verletzt", RED) };
        ui.label(txt(format!("{} · {zusatz}", v.text())).color(farbe));
    }
    for f in &p.fehler {
        ui.label(txt(f.as_str()).color(RED));
    }
    for o in &p.offen {
        ui.label(txt(format!("Offen: {o}")).color(WARNUNG));
    }
}

/// Strangprüfung in der Vorschau eines Formulars: der bearbeitete Strang mit
/// allen Werten, sonst nur, was nicht passt.
pub(super) fn strangbefunde(ui: &mut Ui, b: &Book, a: &Auswertung, id: Option<&String>) {
    let s = auslegen(b, a);
    for p in s.straenge.iter().chain(&s.eingaenge) {
        let eigen = id.is_some_and(|id| {
            p.id == *id
                || b.solar.straenge.iter().any(|x| {
                    let w = b.solar.wechselrichter.iter().find(|w| w.id == x.wechselrichter);
                    x.id == *id && w.is_some_and(|w| crate::solar::strang::eingangsname(w, x.eingang) == p.name)
                })
        });
        if eigen {
            ui.label(txt(p.name.as_str()).size(13.).color(INK));
            pruefstand(ui, p);
        } else {
            for t in p.befunde() {
                ui.label(txt(format!("{} · {t}", p.name)).size(13.).color(RED));
            }
        }
    }
}

fn modultext(m: &Modul) -> String {
    let wert = |v: Option<f64>, name: &str, einheit: &str| match v {
        Some(v) => format!("{name} {} {einheit}", komma(v)),
        None => format!("{name} offen"),
    };
    let mut t = format!("{} × {} mm", komma(m.breite), komma(m.laenge));
    t += &format!(" · {} · {}", wert(m.dicke, "Dicke", "mm"), wert(m.masse, "Masse", "kg"));
    if m.art == Art::Photovoltaik {
        t += &format!(" · {}", wert(m.leistung, "Leistung", "W"));
        t += &m.strom.as_ref().map_or(" · Elektrische Kennwerte offen".into(), |s| format!(" · {}", s.text()));
    } else {
        t += &format!(" · {}", wert(m.apertur, "Aperturfläche", "m²"));
    }
    t
}

/// Kennwerte, ungültige Module und offene Angaben eines Felds.
pub(super) fn ergebnis(ui: &mut Ui, f: &Feldstand) {
    for (name, wert) in kennwerte(f) {
        let farbe = if wert == "offen" { WARNUNG } else { SUB };
        ui.label(txt(format!("{name} {wert}")).color(farbe));
    }
    for (g, n) in f.gruende() {
        ui.label(txt(format!("{} ungültig: {g}", stueck(n))).size(13.).color(RED));
    }
    for o in &f.offen {
        ui.label(txt(format!("Offen: {o}")).color(WARNUNG));
    }
}

/// Eingaben des gewählten Felds mit ihrer Herkunft.
fn quellen(ui: &mut Ui, b: &Book, f: &Feld) {
    let a = &f.angabe;
    let mut zeilen = Vec::new();
    if let Some(m) = b.solar.modul(&a.modul) {
        zeilen.push(format!("{} · {} · Fuge {} mm", m.name, a.format.titel(), komma(a.fuge)));
    }
    if let Aufstellung::Aufgestaendert { sonnenhoehe, .. } = a.aufstellung {
        zeilen.push(format!("Reihenabstand für {}° Sonnenhöhe", komma(sonnenhoehe)));
    }
    if let Aufstellung::OstWest { spalt, gasse, .. } = a.aufstellung {
        zeilen.push(format!("Doppelreihen, Oberkanten {} mm auseinander, Gasse {} m", komma(spalt), komma(gasse)));
    }
    let x = &a.abstand;
    zeilen.push(format!(
        "Rand {} m, Hindernisse {} m · Quelle: {}",
        komma(x.rand),
        komma(x.hindernis),
        x.beleg.text()
    ));
    if let Some(x) = &a.brandschutz {
        let was = if x.abstand > 0. {
            let k: Vec<_> = x.kanten.iter().map(|k| k.name()).collect();
            format!("Brandschutzabstand {} m an {}", komma(x.abstand), k.join(", "))
        } else {
            "Kein Brandschutzabstand nötig".into()
        };
        zeilen.push(format!("{was} · Quelle: {}", x.beleg.text()));
    }
    if let Some(x) = &a.unterbau {
        zeilen.push(format!("Unterkonstruktion {} kg je Modul · Quelle: {}", komma(x.wert), x.beleg.text()));
    }
    for z in zeilen {
        ui.label(txt(z));
    }
}
