//! Eingabe, Vorschau, offene Punkte und Bestätigung des Lastansatzes.
use super::{
    ablauf::{ansetzen, loesen},
    vorschau::Vorschau,
    *,
};
use crate::{
    design::primary,
    lastmanager::eingabe::{aussuchen, belegfeld, optional, text, warnung, zahl},
};
use eframe::egui::{self, Ui};

#[derive(Default)]
pub(crate) struct Sicht {
    /// Angaben gelten nur für das Projekt, in dem sie eingetragen wurden.
    projekt: String,
    eingabe: Option<Eingabe>,
    /// Vorschau mit dem Stand von Modell und Eingabe, für den sie gilt.
    vorschau: Option<(String, Vorschau)>,
    pruefer: String,
    stoff: String,
    meldung: Option<R<String>>,
}
fn kn(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.2}").replace('.', ",")
    } else {
        "offen".into()
    }
}
fn kraft(k: Punkt) -> String {
    if k[0].abs() < 5e-4 && k[1].abs() < 5e-4 {
        kn(-k[2])
    } else {
        format!("{} / {} / {}", kn(k[0]), kn(k[1]), kn(k[2]))
    }
}
impl Sicht {
    pub(crate) fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &mut System,
        p: &Plan,
        wahl: &mut Option<String>,
    ) {
        ui.label("Lasten aus Schichten, Raumbuch und Gebäudeform zusammenstellen. Fehlende Angaben bleiben offen und werden mit Kennung genannt.");
        if self.projekt != p.bezug.projekt_id {
            *self = Self {
                projekt: p.bezug.projekt_id.clone(),
                ..Default::default()
            };
        }
        self.bestaetigung(ui, s, p);
        let mut e = self.eingabe.take().unwrap_or_else(|| {
            s.lastansatz.as_ref().map_or_else(
                || Eingabe {
                    land: "DE".into(),
                    rc: 2,
                    ..Default::default()
                },
                |a| a.eingabe.clone(),
            )
        });
        egui::CollapsingHeader::new("Angaben")
            .default_open(s.lastansatz.is_none())
            .show(ui, |ui| self.angaben(ui, &mut e, s, p));
        let stand = hash(&(s.stand(p), &e));
        if self.vorschau.as_ref().is_some_and(|(k, _)| *k != stand) {
            self.vorschau = None;
        }
        if primary(ui, "Vorschau bilden").clicked() {
            self.meldung = None;
            match ansetzen(s, p, &e) {
                Ok(v) => self.vorschau = Some((stand, v)),
                Err(x) => self.meldung = Some(Err(x)),
            }
        }
        self.eingabe = Some(e);
        match &self.meldung {
            Some(Ok(m)) => {
                ui.label(m);
            }
            Some(Err(m)) => warnung(ui, m),
            None => {}
        }
        let Some((_, v)) = &self.vorschau else { return };
        tabelle(ui, v, wahl);
        if ui.button("Ansatz in den Entwurf übernehmen").clicked() {
            *s = v.system.clone();
            self.vorschau = None;
            self.eingabe = None;
            self.meldung = Some(Ok(
                "Übernommen. Offene Punkte klären und den Ansatz bestätigen.".into(),
            ));
        }
    }
    fn bestaetigung(&mut self, ui: &mut Ui, s: &mut System, p: &Plan) {
        let Some(mut a) = s.lastansatz.clone() else {
            return;
        };
        let zustand = a.zustand(s, p);
        match zustand {
            Zustand::Bestaetigt => {
                ui.strong(format!("Bestätigt durch {}", a.pruefer));
            }
            Zustand::Veraltet => warnung(
                ui,
                "Veraltet. Modell oder Lasten haben sich seit der Bestätigung geändert.",
            ),
            Zustand::Unbestaetigt => warnung(
                ui,
                "Noch nicht bestätigt. Bis dahin ist kein Rechenlauf möglich.",
            ),
        }
        let vorher = a.eingabe.abgrenzung.clone();
        for o in &a.offen {
            ui.push_id(&o.kennung, |ui| {
                ui.strong(&o.kennung);
                ui.label(&o.text);
                if o.sperre {
                    warnung(ui, "Muss vor der Bestätigung behoben werden.");
                } else {
                    let grund = a.eingabe.abgrenzung.entry(o.kennung.clone()).or_default();
                    text(ui, "Begründung, falls der Punkt entfallen darf", grund);
                }
            });
        }
        a.eingabe.abgrenzung.retain(|_, t| !t.is_empty());
        if a.eingabe.abgrenzung != vorher {
            if let Some(e) = &mut self.eingabe {
                e.abgrenzung = a.eingabe.abgrenzung.clone();
            }
            s.lastansatz = Some(a.clone());
            s.bestaetigt.clear();
        }
        for h in &a.hinweise {
            ui.small(h);
        }
        if zustand != Zustand::Bestaetigt {
            let offen = a.ungeklaert().len();
            if offen > 0 {
                ui.label(format!("{offen} Punkte ohne Klärung"));
            }
            text(ui, "Geprüft durch", &mut self.pruefer);
            if ui
                .add_enabled(offen == 0, egui::Button::new("Lastansatz bestätigen"))
                .clicked()
            {
                self.meldung = Some(
                    bestaetigen(s, p, &self.pruefer).map(|_| "Lastansatz bestätigt.".to_string()),
                );
            }
        }
        if ui
            .small_button("Verknüpfung lösen, Lasten behalten")
            .clicked()
        {
            loesen(s);
        }
        ui.separator();
    }
    fn angaben(&mut self, ui: &mut Ui, e: &mut Eingabe, s: &System, p: &Plan) {
        aussuchen(ui, "Land", &mut e.land, ["DE", "AT"].into_iter(), "wählen");
        aussuchen(
            ui,
            "Bundesland",
            &mut e.region,
            crate::norm::regionen(&e.land).iter().copied(),
            "wählen",
        );
        text(ui, "Stichtag (JJJJ-MM-TT)", &mut e.datum);
        text(ui, "Eingeführte Landesregel", &mut e.regel);
        belegfeld(
            ui,
            "Projektgrundlage mit Ausgabe und Abschnitt",
            &mut e.beleg,
        );
        ui.horizontal(|ui| {
            ui.label("Zuverlässigkeitsklasse");
            for rc in 1..=3 {
                ui.selectable_value(&mut e.rc, rc, format!("RC{rc}"));
            }
        });
        ui.collapsing("Wichten", |ui| self.stoffe(ui, e, s));
        ui.collapsing("Nutzung", |ui| nutzungen(ui, e, p));
        ui.collapsing("Trennwände", |ui| {
            for (art, name) in [
                (Wandart::Offen, "Offen"),
                (Wandart::Zuschlag, "Zuschlag zur Nutzlast"),
                (Wandart::Linie, "Linienlast an der Wand"),
            ] {
                if art != Wandart::Zuschlag || e.land == "DE" {
                    ui.radio_value(&mut e.trennwand.art, art, name);
                }
            }
            zahl(ui, "Mittlere Wichte", &mut e.trennwand.wichte, " kN/m³");
            text(ui, "Quelle", &mut e.trennwand.quelle);
        });
        ui.collapsing("Dachaufbau und Wandschichten", |ui| schichten(ui, e, s));
        ui.collapsing("Wartung auf dem Dach", |ui| wartung(ui, e, s));
        ui.collapsing("Schnee und Wind", |ui| {
            let land = e.land.clone();
            e.klima
                .get_or_insert_with(Default::default)
                .zeigen(ui, p, s, &land)
        });
        if e.land != "DE" {
            ui.collapsing("γ und ψ nach ÖNORM", |ui| faktoren(ui, e));
        }
    }
    fn stoffe(&mut self, ui: &mut Ui, e: &mut Eingabe, s: &System) {
        for t in s
            .teile
            .iter()
            .filter(|t| t.rolle == Rolle::Tragend && t.wichte.is_none())
        {
            e.stoffe.entry(t.material.clone()).or_default();
        }
        for (name, g) in &mut e.stoffe {
            ui.push_id(name, |ui| {
                zahl(ui, name, &mut g.wichte, " kN/m³");
                text(ui, "Quelle", &mut g.quelle);
            });
        }
        text(ui, "Weiterer Baustoff oder Schichtname", &mut self.stoff);
        if ui.button("Baustoff hinzufügen").clicked() && !self.stoff.trim().is_empty() {
            e.stoffe
                .entry(std::mem::take(&mut self.stoff).trim().to_owned())
                .or_default();
        }
    }
}
fn nutzungen(ui: &mut Ui, e: &mut Eingabe, p: &Plan) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Decken mit ausreichender Querverteilung");
        for (v, name) in [(None, "offen"), (Some(true), "ja"), (Some(false), "nein")] {
            ui.selectable_value(&mut e.querverteilung, v, name);
        }
    });
    let namen: BTreeSet<&str> = p.raeume.iter().map(|r| r.nutzung.trim()).collect();
    let mut weg = None;
    for (i, n) in e.nutzungen.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            aussuchen(
                ui,
                "Nutzung",
                &mut n.nutzung,
                namen.iter().copied(),
                "wählen",
            );
            aussuchen(
                ui,
                "Geschoss",
                &mut n.geschoss,
                p.ebenen.iter().map(String::as_str),
                "alle",
            );
            text(ui, "Kategorie im Katalog", &mut n.code);
            text(ui, "Unterklasse", &mut n.klasse);
            optional(ui, "Abweichende Flächenlast", &mut n.qk, " kN/m²");
            optional(ui, "Einzellast", &mut n.einzelkn, " kN");
            optional(ui, "Lichte Höhe (A1) oder Fläche (D1)", &mut n.grenze, "");
            text(ui, "Beleg", &mut n.beleg);
            if ui.small_button("Regel entfernen").clicked() {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        e.nutzungen.remove(i);
    }
    if ui.button("Regel für eine Nutzung hinzufügen").clicked() {
        e.nutzungen.push(Nutzung::default());
    }
}
fn tragflaechen(s: &System) -> impl Iterator<Item = &str> {
    s.teile
        .iter()
        .filter(|t| t.flaeche && t.rolle == Rolle::Tragend)
        .map(|t| t.id.as_str())
}
fn schichten(ui: &mut Ui, e: &mut Eingabe, s: &System) {
    let mut neu = String::new();
    aussuchen(ui, "Bauteil ergänzen", &mut neu, tragflaechen(s), "wählen");
    if !neu.is_empty() {
        e.schichten.entry(neu).or_default();
    }
    let mut weg = None;
    for (id, lagen) in &mut e.schichten {
        ui.push_id(id, |ui| {
            ui.strong(id);
            let mut raus = None;
            for (i, l) in lagen.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    text(ui, "Baustoff aus der Wichtenliste", &mut l.stoff);
                    zahl(ui, "Dicke", &mut l.dicke_mm, " mm");
                    if ui.small_button("Schicht entfernen").clicked() {
                        raus = Some(i);
                    }
                });
            }
            if let Some(i) = raus {
                lagen.remove(i);
            }
            if ui.button("Schicht hinzufügen").clicked() {
                lagen.push(Schicht::default());
            }
            if ui.small_button("Eigenen Aufbau entfernen").clicked() {
                weg = Some(id.clone());
            }
        });
    }
    if let Some(id) = weg {
        e.schichten.remove(&id);
    }
}
fn wartung(ui: &mut Ui, e: &mut Eingabe, s: &System) {
    let mut weg = None;
    for (i, w) in e.wartung.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            aussuchen(ui, "Dachfläche", &mut w.bauteil, tragflaechen(s), "wählen");
            zahl(ui, "x", &mut w.ort[0], " m");
            zahl(ui, "y", &mut w.ort[1], " m");
            optional(ui, "Mannlast", &mut w.wert, " kN");
            text(ui, "Beleg", &mut w.beleg);
            if ui.small_button("Stelle entfernen").clicked() {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        e.wartung.remove(i);
    }
    if ui.button("Stelle hinzufügen").clicked() {
        e.wartung.push(Wartung::default());
    }
}
fn faktoren(ui: &mut Ui, e: &mut Eingabe) {
    let mut codes: BTreeSet<String> = ["G", "S", "W"].map(String::from).into();
    codes.extend(e.nutzungen.iter().map(|n| n.code.clone()));
    if !e.wartung.is_empty() {
        codes.insert("H".into());
    }
    for c in codes.into_iter().filter(|c| !c.is_empty()) {
        let f = e.faktoren.entry(c.clone()).or_default();
        ui.push_id(&c, |ui| {
            ui.collapsing(format!("Einwirkung {c}"), |ui| {
                text(ui, "Klasse", &mut f.klasse);
                text(ui, "Ausgabe und Abschnitt", &mut f.abschnitt);
                text(ui, "Einordnung", &mut f.hinweis);
                optional(ui, "γ ungünstig", &mut f.gamma[1], "");
                optional(ui, "γ günstig", &mut f.gamma[0], "");
                if c == "G" {
                    optional(ui, "ξ", &mut f.xi, "");
                } else {
                    for (i, x) in f.psi.iter_mut().enumerate() {
                        optional(ui, &format!("ψ{i}"), x, "");
                    }
                }
            });
        });
    }
}
fn tabelle(ui: &mut Ui, v: &Vorschau, wahl: &mut Option<String>) {
    let a = v.stand();
    ui.strong(format!(
        "{} Lastfälle · {} Lastzeilen · {} Kombinationen · {} offene Punkte",
        v.faelle.len(),
        v.zeilen.len(),
        v.kombinationen,
        a.offen.len()
    ));
    for o in &a.offen {
        warnung(ui, &format!("{} · {}", o.kennung, o.text));
    }
    for f in &v.faelle {
        fall(ui, v, f, wahl);
    }
    ui.collapsing("Ständige Lasten je Bauteil", |ui| {
        for (id, anteile) in &v.bilanz {
            let text: Vec<_> = anteile
                .iter()
                .map(|(h, q)| format!("{} {} kN", h.name(), kn(*q)))
                .collect();
            ui.label(format!("{id} · {}", text.join(" · ")));
        }
    });
}
fn fall(ui: &mut Ui, v: &Vorschau, f: &Fallbild, wahl: &mut Option<String>) {
    let titel = format!(
        "{} · {:?} {} · {} kN",
        f.fall,
        f.art,
        f.kategorie,
        kraft(f.kraft)
    );
    egui::CollapsingHeader::new(titel)
        .id_salt(&f.fall)
        .show(ui, |ui| {
            if !f.getrennt.is_empty() {
                let andere: Vec<_> = f.getrennt.iter().map(String::as_str).collect();
                ui.small(format!("Nie gleichzeitig mit: {}", andere.join(", ")));
            }
            ui.label(format!("Belastete Fläche {} m²", kn(f.flaeche)));
            egui::ScrollArea::horizontal().show(ui, |ui| {
                egui::Grid::new(&f.fall).striped(true).show(ui, |ui| {
                    for k in [
                        "Herkunft",
                        "Quelle",
                        "Bauteil",
                        "Menge",
                        "Wert",
                        "Summe in kN",
                    ] {
                        ui.strong(k);
                    }
                    ui.end_row();
                    for z in v.zeilen.iter().filter(|z| z.fall == f.fall) {
                        ui.label(z.herkunft.name());
                        ui.label(&z.quelle);
                        if ui.link(&z.empfaenger).clicked() {
                            *wahl = Some(z.empfaenger.clone());
                        }
                        ui.label(format!("{} {}", kn(z.bezug), z.einheit));
                        ui.label(kn(z.wert));
                        ui.label(kraft(z.kraft));
                        ui.end_row();
                    }
                });
            });
            ui.strong("Lastabtrag, erste Station");
            for (id, k) in &f.empfaenger {
                ui.label(format!("{id} · {} kN", kraft(*k)));
            }
        });
}
