//! STR-18 · Bemessungslauf im Nachweisplan. Die Bauteilliste bleibt dieselbe,
//! hier entstehen nur die zusätzlichen Zeilen, Filter und die Annahme.
use super::sicht::Ziel;
use crate::{
    arbeit::Ergebnis,
    bemessung::{
        annahme::{annehmen, Folge, Zustand},
        fachbuch::titel,
        lauf::{Bericht, Eintrag, Faecher, Lage, Laufend, MAX_DURCHLAEUFE},
        Angabe, Fach, FAECHER,
    },
    design::{GUT, RED, WARNUNG},
    entwurf::Stand,
    plan::Plan,
    system::R,
};
use eframe::egui::*;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Filter {
    #[default]
    Alle,
    Offen,
    Ueberschritten,
    Vorschlag,
}
impl Filter {
    fn passt(self, b: &Bericht, id: &str) -> bool {
        match self {
            Self::Alle => true,
            Self::Offen => b.hat(id, Lage::Offen) || b.hat(id, Lage::Gesperrt),
            Self::Ueberschritten => b.hat(id, Lage::Ueberschritten),
            Self::Vorschlag => b.hat(id, Lage::Vorschlag),
        }
    }
}

/// Ausgewählte Bauteile mit den Folgen ihrer Annahme.
struct Vorschau {
    basis: String,
    auswahl: BTreeSet<String>,
    folge: Folge,
}

#[derive(Default)]
pub(super) struct Bemessung {
    laufend: Option<Laufend>,
    bericht: Option<Bericht>,
    filter: Filter,
    auswahl: BTreeSet<String>,
    vorschau: Option<Vorschau>,
    meldung: String,
    /// Fundamente aus dem Auftrag, die PLAN im Modell gefunden hat.
    pub(super) im_modell: BTreeSet<String>,
    /// Im Test eigene Fächer mit bekanntem Ergebnis.
    #[cfg(test)]
    pub(super) faecher: Option<Faecher>,
}

fn quote(x: Option<f64>) -> String {
    match x {
        Some(x) if x > 1. && x < 1.0005 => "Ausnutzung über 1,000".into(),
        Some(x) if x.is_finite() => format!("Ausnutzung {x:.3}").replace('.', ","),
        _ => "Ausnutzung offen".into(),
    }
}
fn wert(a: &Angabe) -> String {
    let e = a.einheit.trim();
    if a.geaendert() {
        format!("{} {} → {} {e}", a.name, a.vorher, a.nachher)
    } else {
        format!("{} {} {e}", a.name, a.nachher)
    }
    .trim_end()
    .to_owned()
}
fn name(e: &Eintrag) -> String {
    if e.vorschlag.nachweis != 0 {
        return titel(e.vorschlag.nachweis).into();
    }
    match e.fach {
        Some(Fach::Beton) => "Stahlbeton",
        Some(Fach::Holz) => "Holz",
        Some(Fach::Stahl) => "Stahl",
        Some(Fach::Mauerwerk) => "Mauerwerk",
        Some(Fach::Gruendung) => "Gründung",
        None => "Ohne Nachweis",
    }
    .into()
}
fn zeile(e: &Eintrag) -> String {
    let v = &e.vorschlag;
    let mut t = vec![name(e)];
    if !v.angaben.is_empty() {
        t.push(v.angaben.iter().map(wert).collect::<Vec<_>>().join(", "));
    }
    if v.ausnutzung.is_some() {
        t.push(quote(v.ausnutzung));
    }
    if let Some((fall, _)) = &v.massgebend {
        t.push(fall.clone());
    }
    if let Some(n) = e.aus {
        t.push(format!("aus Durchlauf {n}"));
    }
    t.push(e.lage.text().into());
    let mut t = t.join(" · ");
    if let Some(x) = v.offen.first() {
        t.push_str(&format!("\n{x}"));
        if v.offen.len() > 1 {
            t.push_str(&format!(" Und {} weitere.", v.offen.len() - 1));
        }
    }
    t
}
fn farbe(l: Lage) -> Color32 {
    match l {
        Lage::Ueberschritten => RED,
        Lage::Offen | Lage::Gesperrt => WARNUNG,
        Lage::Vorschlag | Lage::Unveraendert => GUT,
    }
}
fn punkte(ui: &mut Ui, kopf: &str, v: &[String]) {
    if v.is_empty() {
        return;
    }
    ui.strong(kopf);
    for x in v {
        ui.label(format!("• {x}"));
    }
}

impl Bemessung {
    fn faecher(&self) -> Faecher {
        #[cfg(test)]
        if let Some(f) = self.faecher {
            return f;
        }
        &FAECHER
    }
    /// Ergebnis nur für genau den Stand, für den gerechnet wurde. Nach dem
    /// Zurücknehmen einer Annahme gilt es wieder.
    pub fn gueltig(&self, s: &Stand, run: &str, basis: &str) -> Option<&Bericht> {
        self.bericht.as_ref().filter(|b| {
            b.run == run
                && b.basis == basis
                && b.pruefplan == crate::system::hash(&s.pruefplan)
                && s.system.bestaetigt == run
        })
    }
    #[cfg(test)]
    pub fn laeuft(&self) -> bool {
        self.laufend.is_some()
    }
    fn starten(
        &mut self,
        p: &Plan,
        s: &Stand,
        e: &Ergebnis,
        fertig: impl FnOnce() + Send + 'static,
    ) {
        self.meldung.clear();
        self.vorschau = None;
        let rechnung = (e.m.clone(), e.l.clone());
        self.laufend = Some(Laufend::starten(p, s, rechnung, self.faecher(), fertig));
    }
    pub(super) fn fachauftrag(
        &mut self,
        ctx: &Context,
        p: &Plan,
        s: &Stand,
        e: &Ergebnis,
        wahl: Option<&str>,
        text: &str,
    ) -> R<()> {
        self.abholen();
        let run = s.system.stand(p);
        if run.is_empty() || run != s.system.bestaetigt {
            return Err("Das bestätigte System fehlt.".into());
        }
        let basis = crate::nachweisplan::basis(s, &run);
        match text {
            "/bemessung starten" if self.laufend.is_some() => return Err("Die Bemessung läuft bereits.".into()),
            "/bemessung starten" => {
                let ctx = ctx.clone();
                self.starten(p, s, e, move || ctx.request_repaint());
            }
            "/bemessung anzeigen" => (),
            "/bemessung vorschau" => {
                let id = wahl.ok_or("Ein Bauteil für die Vorschau auswählen.")?;
                if self.laufend.is_some() || self.gueltig(s, &run, &basis).is_none() {
                    return Err("Für die Vorschau fehlt ein aktueller Bemessungslauf.".into());
                }
                self.vorschau(p, s, &basis, BTreeSet::from([id.to_owned()]));
                if self.vorschau.is_none() {
                    return Err(self.meldung.clone());
                }
            }
            _ => return Err("Lokal sind starten, anzeigen und Vorschau möglich. Die Übernahme erfolgt im Nachweisplan.".into()),
        }
        Ok(())
    }
    fn abholen(&mut self) {
        let Some(r) = self.laufend.as_ref().and_then(Laufend::abholen) else {
            return;
        };
        self.laufend = None;
        match r {
            Ok(b) => {
                self.auswahl.clear();
                self.vorschau = None;
                self.bericht = Some(b);
            }
            Err(x) => self.meldung = x,
        }
    }
    /// Derselbe Lauf wie über die Schaltfläche, wartet aber auf das Ergebnis.
    pub fn abwarten(&mut self, p: &Plan, s: &Stand, e: &Ergebnis, frist: Duration) -> R<()> {
        self.starten(p, s, e, || ());
        let bis = Instant::now() + frist;
        while self.laufend.is_some() {
            self.abholen();
            if Instant::now() > bis {
                self.laufend = None;
                return Err("Der Bemessungslauf dauert zu lange.".into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        if self.meldung.is_empty() {
            Ok(())
        } else {
            Err(self.meldung.clone())
        }
    }

    /// Start, Fortschritt und Ergebnis des Laufs.
    pub fn kopf(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        s: &mut Stand,
        run: &str,
        basis: &str,
        e: Option<&Ergebnis>,
    ) {
        ui.separator();
        ui.strong("Bemessungslauf");
        if self.laufend.as_ref().is_some_and(|l| l.basis != basis) {
            self.laufend = None;
            self.meldung =
                "Modell oder Fachstand geändert. Der Bemessungslauf wurde verworfen.".into();
        }
        self.abholen();
        let mut abbrechen = false;
        if let Some(l) = &self.laufend {
            let [durchlauf, fertig, gesamt] = l.fort.werte();
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(if fertig < gesamt {
                    format!(
                        "Durchlauf {durchlauf} · Bauteil {} von {gesamt}",
                        fertig + 1
                    )
                } else {
                    format!("Durchlauf {durchlauf} · Gebäude wird neu gerechnet")
                });
                abbrechen = ui.button("Bemessungslauf abbrechen").clicked();
            });
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        } else if let Some(e) = e {
            ui.label(format!("Sucht für jedes tragende Bauteil Maße, Bewehrung oder Profil und rechnet das Gebäude damit neu, höchstens {MAX_DURCHLAEUFE} Mal. Modell und Fachstand ändern sich erst mit der Annahme."));
            if ui.button("Alle tragenden Bauteile bemessen").clicked() {
                let ctx = ui.ctx().clone();
                self.starten(p, s, e, move || ctx.request_repaint());
            }
        } else if s.bemessung.is_some() {
            ui.label("Angenommene Maße gelten erst nach einem neuen Gesamtlauf. Modell bestätigen, rechnen und den Bemessungslauf wiederholen.");
        } else {
            ui.label("Für den Bemessungslauf fehlt ein bestätigter Gesamtlauf.");
        }
        if abbrechen {
            self.laufend = None;
            self.meldung = "Bemessungslauf abgebrochen. Es wurde nichts geändert.".into();
        }
        if !self.meldung.is_empty() {
            ui.colored_label(RED, &self.meldung);
        }
        if let Some(b) = self.gueltig(s, run, basis) {
            ui.colored_label(if b.ruhig() { GUT } else { RED }, b.meldung());
            for x in &b.hinweise {
                ui.label(x);
            }
        }
        self.auftrag(ui, s);
    }
    /// Maße, die im PLAN-Modell noch fehlen.
    fn auftrag(&mut self, ui: &mut Ui, s: &mut Stand) {
        let Some(a) = s.bemessung.as_ref() else {
            return;
        };
        let texte = |z| -> Vec<String> {
            a.im_zustand(&s.system, z)
                .into_iter()
                .map(|x| x.text())
                .collect()
        };
        let (wartet, ueberholt) = (texte(Zustand::Wartet), texte(Zustand::Ueberholt));
        let (da, fehlt): (Vec<_>, Vec<_>) = a
            .fundamente()
            .iter()
            .partition(|x| self.im_modell.contains(&x.kennung));
        let [da, fehlt] = [da, fehlt].map(|v| v.iter().map(|x| x.text()).collect::<Vec<_>>());
        if [&wartet, &ueberholt, &da, &fehlt]
            .iter()
            .all(|v| v.is_empty())
        {
            return;
        }
        let mut weg = false;
        ui.group(|ui| {
            punkte(ui, "Diese Maße muss PLAN noch ändern", &wartet);
            punkte(
                ui,
                "Im Modell inzwischen anders geändert oder entfernt",
                &ueberholt,
            );
            punkte(
                ui,
                "Diese Fundamente muss PLAN anlegen oder anpassen",
                &fehlt,
            );
            punkte(ui, "Fundamente im PLAN-Modell", &da);
            if wartet.is_empty() && fehlt.is_empty() {
                ui.label("Im PLAN-Modell ist nichts mehr offen. Der Auftrag kann weg.");
            }
            weg = ui
                .button("Änderungsauftrag zurückziehen")
                .on_hover_text("Die übernommenen Fachangaben bleiben erhalten.")
                .clicked();
        });
        if weg {
            if let Some(a) = &mut s.bemessung {
                a.auftrag = None;
            }
        }
    }
    pub fn filterleiste(&mut self, ui: &mut Ui, s: &Stand, run: &str, basis: &str) {
        let Some(b) = self.gueltig(s, run, basis) else {
            return;
        };
        let zahl = |f: Filter| b.teile.keys().filter(|id| f.passt(b, id)).count();
        let texte = [
            (Filter::Alle, "Alle"),
            (Filter::Offen, "Offen"),
            (Filter::Ueberschritten, "Überschritten"),
            (Filter::Vorschlag, "Vorschlag"),
        ]
        .map(|(f, t)| (f, format!("{t} ({})", zahl(f))));
        ui.horizontal_wrapped(|ui| {
            for (f, t) in texte {
                ui.selectable_value(&mut self.filter, f, t);
            }
        });
    }
    pub fn sichtbar(&self, b: Option<&Bericht>, id: &str) -> bool {
        b.is_none_or(|b| self.filter.passt(b, id))
    }
    /// Zweite Zeile zum Bauteil. Ohne gültigen Lauf die letzte Annahme.
    pub fn zusatz(b: Option<&Bericht>, s: &Stand, id: &str) -> Option<String> {
        if let Some(b) = b {
            return b
                .teile
                .get(id)
                .map(|v| v.iter().map(zeile).collect::<Vec<_>>().join("\n"));
        }
        let v = s.bemessung.as_ref()?.belege.get(id)?;
        Some(
            v.iter()
                .map(|x| {
                    let werte = x.vorschlag.angaben.iter().map(wert).collect::<Vec<_>>();
                    format!(
                        "{} · {} · angenommen, neu rechnen",
                        titel(x.vorschlag.nachweis),
                        werte.join(", ")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }
    pub fn haken(&self, b: Option<&Bericht>, id: &str) -> Option<bool> {
        b.filter(|b| b.sperre(id).is_none())
            .map(|_| self.auswahl.contains(id))
    }
    pub fn umschalten(&mut self, id: &str) {
        self.vorschau = None;
        if !self.auswahl.remove(id) {
            self.auswahl.insert(id.into());
        }
    }
    fn vorschau(&mut self, p: &Plan, s: &Stand, basis: &str, auswahl: BTreeSet<String>) {
        self.meldung.clear();
        self.vorschau = None;
        let Some(b) = &self.bericht else { return };
        match annehmen(p, s, b, &auswahl) {
            Ok(folge) => {
                self.vorschau = Some(Vorschau {
                    basis: basis.into(),
                    auswahl,
                    folge,
                })
            }
            Err(x) => self.meldung = x,
        }
    }
    /// Gesammelte Auswahl und Vorschau. `true` nach einer Annahme.
    pub fn sammlung(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        s: &mut Stand,
        run: &str,
        basis: &str,
        sichtbar: &[String],
    ) -> bool {
        let Some(b) = self.gueltig(s, run, basis) else {
            self.vorschau = None;
            self.auswahl.clear();
            return false;
        };
        let waehlbar: BTreeSet<String> = sichtbar
            .iter()
            .filter(|id| b.sperre(id).is_none())
            .cloned()
            .collect();
        let auswahl = self.auswahl.clone();
        ui.horizontal_wrapped(|ui| {
            if !waehlbar.is_empty() && !waehlbar.is_subset(&auswahl) {
                if ui
                    .button(format!("Alle Vorschläge auswählen ({})", waehlbar.len()))
                    .clicked()
                {
                    self.auswahl.extend(waehlbar);
                    self.vorschau = None;
                }
            }
            if !auswahl.is_empty() {
                if ui.button("Auswahl leeren").clicked() {
                    self.auswahl.clear();
                    self.vorschau = None;
                }
                if ui
                    .button(format!("Auswahl prüfen ({})", auswahl.len()))
                    .clicked()
                {
                    self.vorschau(p, s, basis, auswahl);
                }
            }
        });
        let Some(v) = self.vorschau.as_ref().filter(|v| v.basis == basis) else {
            return false;
        };
        let (mut ja, mut nein) = (false, false);
        ui.group(|ui| {
            ui.strong(format!(
                "Vorschau · {} {}",
                v.auswahl.len(),
                if v.auswahl.len() == 1 {
                    "Bauteil"
                } else {
                    "Bauteile"
                }
            ));
            punkte(ui, "Maße im Tragwerk", &v.folge.masse);
            punkte(ui, "Änderungsauftrag an PLAN", &v.folge.an_plan);
            punkte(ui, "Eingaben im Fachstand", &v.folge.fach);
            punkte(ui, "Hinweise", &v.folge.hinweise);
            ui.label("Nach der Annahme ist der Gesamtlauf veraltet. Bestätigungen in den Fachbereichen bleiben offen. Die Annahme ist keine Freigabe und lässt sich mit „Rückgängig“ in einem Schritt zurücknehmen.");
            ui.horizontal_wrapped(|ui| {
                ja = ui.button("Vorschläge annehmen").clicked();
                nein = ui.button("Vorschau schließen").clicked()
                    || ui.input(|i| i.key_pressed(Key::Escape));
            });
        });
        if nein {
            self.vorschau = None;
        } else if ja {
            let v = self.vorschau.take().expect("gerade angezeigt");
            // Zwischen Vorschau und Klick kann sich die Datei geändert haben.
            let folge = self
                .bericht
                .as_ref()
                .ok_or_else(|| "Der Bemessungslauf fehlt.".to_owned())
                .and_then(|b| annehmen(p, s, b, &v.auswahl));
            match folge {
                Ok(f) => {
                    *s = f.stand;
                    self.auswahl.clear();
                    return true;
                }
                Err(x) => self.meldung = x,
            }
        }
        false
    }
    /// Alles zum gewählten Bauteil.
    pub fn detail(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        s: &Stand,
        run: &str,
        basis: &str,
        id: &str,
        e: Option<&Ergebnis>,
    ) -> Option<Ziel> {
        let b = self.gueltig(s, run, basis)?;
        let mut ziel = None;
        ui.strong("Bemessung");
        for (i, x) in b.teile.get(id)?.iter().enumerate() {
            let v = &x.vorschlag;
            ui.push_id(("bemessung", i), |ui| {
                ui.group(|ui| {
                    ui.strong(name(x));
                    ui.colored_label(farbe(x.lage), x.lage.text());
                    if !v.angaben.is_empty() {
                        Grid::new("angaben").striped(true).show(ui, |ui| {
                            for t in ["Angabe", "Vorher", "Nachher", "Gilt für"] {
                                ui.strong(t);
                            }
                            ui.end_row();
                            for a in &v.angaben {
                                ui.label(&a.name);
                                ui.label(format!("{} {}", a.vorher, a.einheit));
                                ui.label(format!("{} {}", a.nachher, a.einheit));
                                ui.label(if a.im_modell { "Modell" } else { "Fachstand" });
                                ui.end_row();
                            }
                        });
                    }
                    if v.ausnutzung.is_some() {
                        ui.label(quote(v.ausnutzung));
                    }
                    if let Some((fall, art)) = &v.massgebend {
                        ui.label(format!("Maßgebend: {art} im Fall {fall}"));
                        let stelle = e.and_then(|e| e.m.faelle.iter().position(|f| f == fall));
                        if let Some(n) = stelle {
                            if ui.button("Zum maßgebenden Fall").clicked() {
                                ziel = Some(Ziel::Fall(n));
                            }
                        }
                    }
                    if let Some(n) = x.aus {
                        ui.small(format!("Aus Durchlauf {n}. Mit den letzten Schnittgrößen nicht erneut ausgegeben."));
                    }
                    if v.geprueft > 0 {
                        ui.small(format!("{} Kandidaten geprüft", v.geprueft));
                    }
                    for t in &v.offen {
                        ui.colored_label(WARNUNG, t);
                    }
                    if !v.quellen.is_empty() {
                        ui.collapsing("Quellen", |ui| {
                            for t in &v.quellen {
                                ui.label(t);
                            }
                        });
                    }
                    if v.nachweis != 0
                        && ui
                            .button(format!("{} im Fachbereich", titel(v.nachweis)))
                            .clicked()
                    {
                        ziel = Some(Ziel::Fach(v.nachweis, None));
                    }
                });
            });
        }
        let mut pruefen = false;
        match b.sperre(id) {
            Some(x) => {
                ui.label(x);
            }
            None => pruefen = ui.button("Vorschlag prüfen").clicked(),
        }
        if pruefen {
            self.vorschau(p, s, basis, BTreeSet::from([id.to_owned()]));
            ui.ctx().request_repaint();
        }
        ziel
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bemessung::probe::{drei_traeger, PROFILWECHSEL},
        nachweisplan::Sicht,
        stahlbau::Profil,
    };

    struct Probe {
        ctx: Context,
        sicht: Sicht,
        p: Plan,
        s: Stand,
        e: Ergebnis,
        wahl: Option<String>,
        ziel: Option<Ziel>,
    }
    impl Probe {
        fn bild(&mut self, events: Vec<Event>) -> Vec<(String, Pos2)> {
            let (ctx, eingabe) = (
                self.ctx.clone(),
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400., 4000.))),
                    events,
                    ..Default::default()
                },
            );
            let bild = ctx.run(eingabe, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let run = self.s.system.stand(&self.p);
                    let e = (self.s.system.bestaetigt == run).then_some(&self.e);
                    let z = self
                        .sicht
                        .zeigen(ui, &self.p, &mut self.s, &mut self.wahl, &run, e);
                    if z.is_some() {
                        self.ziel = z;
                    }
                });
            });
            bild.shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) => {
                        let pos = t.pos + t.galley.size() * 0.5;
                        s.clip_rect
                            .contains(pos)
                            .then(|| (t.galley.text().to_owned(), pos))
                    }
                    _ => None,
                })
                .collect()
        }
        fn texte(&mut self) -> Vec<(String, Pos2)> {
            self.bild(vec![]);
            self.bild(vec![])
        }
        fn hat(&mut self, text: &str) -> bool {
            self.texte().iter().any(|(t, _)| t.contains(text))
        }
        fn klick(&mut self, text: &str) {
            let alle = self.texte();
            let pos = alle
                .iter()
                .find(|(t, _)| t == text)
                .or_else(|| alle.iter().find(|(t, _)| t.starts_with(text)))
                .unwrap_or_else(|| panic!("{text} fehlt in {alle:#?}"))
                .1;
            let knopf = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.bild(vec![Event::PointerMoved(pos)]);
            self.bild(vec![knopf(true)]);
            self.bild(vec![knopf(false)]);
        }
        fn warten(&mut self) {
            let start = std::time::Instant::now();
            while self.sicht.bemessung.laeuft() {
                assert!(start.elapsed().as_secs() < 30, "Lauf endet nicht");
                std::thread::sleep(std::time::Duration::from_millis(10));
                self.bild(vec![]);
            }
        }
    }

    #[test]
    fn uebersicht_vom_lauf_bis_zur_annahme() {
        let (p, s) = drei_traeger();
        let e = crate::arbeit::vollstaendig(&p, &s).unwrap();
        let ctx = Context::default();
        crate::design::style(&ctx);
        let mut sicht = Sicht::default();
        sicht.bemessung.faecher = Some(PROFILWECHSEL);
        let mut x = Probe {
            ctx,
            sicht,
            p,
            s,
            e,
            wahl: None,
            ziel: None,
        };
        let original = x.s.clone();
        x.klick("Alle tragenden Bauteile bemessen");
        x.warten();
        assert_eq!(x.sicht.bemessung.meldung, "");
        assert_eq!(x.s, original, "Der Lauf ändert nichts");
        assert!(x.hat("Nach 2 Durchläufen ändert sich kein Maß mehr."));
        // Alle drei Bauteile stehen in derselben Liste.
        assert!(x.hat("Profil IPE 300 → HE 200 B · Ausnutzung 0,914"));
        assert!(x.hat("Stahlgüte fehlt."));
        assert!(x.hat("Ausnutzung 1,250"));
        for (filter, da) in [
            ("Offen (1)", "ST-02"),
            ("Überschritten (1)", "ST-03"),
            ("Vorschlag (1)", "ST-01"),
        ] {
            x.klick(filter);
            for id in ["ST-01", "ST-02", "ST-03"] {
                let zeile = format!("{id} · ");
                let sichtbar = x.texte().iter().any(|(t, _)| t.starts_with(&zeile));
                assert_eq!(sichtbar, id == da, "{filter} {id}");
            }
        }
        x.klick("ST-01 · ");
        assert_eq!(x.wahl.as_deref(), Some("ST-01"));
        x.klick("Zum maßgebenden Fall");
        assert!(matches!(x.ziel, Some(Ziel::Fall(0))));

        x.sicht
            .fachauftrag(
                &x.ctx,
                &x.p,
                &x.s,
                &x.e,
                Some("ST-01"),
                "/bemessung vorschau",
            )
            .unwrap();
        assert!(x.hat("Vorschau · 1 Bauteil"));
        assert_eq!(x.s, original);
        x.s.pruefplan.entry("ST-01".into()).or_default();
        assert!(!x.hat("Vorschläge annehmen"));
        assert!(x.sicht.bemessung.vorschau.is_none());
        assert!(x
            .sicht
            .fachauftrag(
                &x.ctx,
                &x.p,
                &x.s,
                &x.e,
                Some("ST-01"),
                "/bemessung vorschau"
            )
            .is_err());
        x.s = original.clone();
        // Gesammelt auswählen, ansehen und schließen ändert nichts.
        x.klick("Alle Vorschläge auswählen (1)");
        x.klick("Auswahl prüfen (1)");
        assert!(x.hat("Vorschau · 1 Bauteil"));
        x.klick("Vorschau schließen");
        assert_eq!(x.s, original);
        x.klick("Vorschlag prüfen");
        x.klick("Vorschläge annehmen");
        assert_eq!(x.s.system.teile[0].stahlprofil, Some(Profil::heb200()));
        assert!(x.s.system.bestaetigt.is_empty());
        assert!(x.hat("angenommen, neu rechnen"));
        assert!(x.hat("Angenommene Maße gelten erst nach einem neuen Gesamtlauf."));

        // Nach dem Zurücknehmen gilt das Ergebnis wieder.
        x.s = original;
        assert!(x.hat("Nach 2 Durchläufen ändert sich kein Maß mehr."));
    }
    #[test]
    fn grenznahe_ausnutzung_wird_nicht_schoengerundet() {
        assert_eq!(quote(Some(1.)), "Ausnutzung 1,000");
        assert_eq!(quote(Some(1.0001)), "Ausnutzung über 1,000");
        assert_eq!(quote(Some(0.9137)), "Ausnutzung 0,914");
        assert_eq!(quote(None), "Ausnutzung offen");
    }
}
