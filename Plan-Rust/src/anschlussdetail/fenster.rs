//! Fenster „Anschluss ausarbeiten“: Entwurf mit Zeichnung und Fundstellen.
//! Übernommen wird erst mit der Schaltfläche, als ein Schritt im Verlauf.
//! Alle Texte folgen der Sprache der Bedienung aus dem Planbuch.
use super::{
    befestigung,
    sprache::Texte,
    teilfreigabe::{self, Korrektur},
    verlauf::{self, Stelle, Stellenart},
    zeichnung, Abdichtung, Anforderungsart, Angabe, Band, Befehl, Befestigung, Freigabestand, Grundlage, Mittel, Paket,
    Wartungsseite, ANSCHLUESSE, R,
};
use crate::{
    app::{bold, txt, Plan, GUT, RED, SUB, WARNUNG},
    detailauftrag::{Anschluss, Durch},
    detail::CUTS,
    detailstufe::{zeichne_mit, Stufe, Zusatz, MASSSTAEBE},
    papier::{Bild, Mark},
    planbuch::Sprache,
    text::{
        bildschirm,
        schild::{Abbildung, Ansicht, Hand},
    },
};
use eframe::egui::*;

const HINWEIS: &str =
    "Geometrische Prüfung der eingegebenen Angaben. Feuchte, Luftdichtheit und Schlagregen weist KIONOV.buildingphysics nach.";
const HINWEIS_BEFESTIGUNG: &str =
    "Geometrische Prüfung der eingegebenen Angaben. Die Tragfähigkeit der Befestigung wird hier nicht berechnet.";
/// Maßstab der Zeichnung beim Öffnen des Fensters.
const MASSSTAB: u32 = 5;
const VERSETZEN: &str = "Maße und Texte lassen sich ziehen. Ein Rechtsklick ordnet sie wieder automatisch an.";

#[derive(Default)]
pub(crate) struct Werkzeug {
    pub(super) entwurf: Option<Entwurf>,
}
impl Werkzeug {
    /// Nur für Tests und die Fensterprobe.
    #[cfg(test)]
    pub(super) fn offen(&self) -> Option<u32> {
        self.entwurf.as_ref().map(|e| e.teil)
    }
}

pub(super) struct Entwurf {
    pub(super) teil: u32,
    /// Modellstand, aus dem der Entwurf entstanden ist.
    pub(super) stand: String,
    pub(super) anschluss: Anschluss,
    pub(super) paket: Paket,
    pub(super) abdichtung: Abdichtung,
    /// Zuletzt gelesene gespeicherte Angaben.
    basis_abdichtung: Abdichtung,
    pub(super) befestigung: Befestigung,
    basis_befestigung: Befestigung,
    pub(super) name: String,
    /// DET-06: Der Entwurf gehört zum Vorschlag einer Detailserie. Er wird dort
    /// freigegeben und nicht hier.
    pub(super) serie: bool,
    /// Maßstab der Zeichnung. Versetzte Texte gelten nur in ihrem Maßstab.
    pub(super) massstab: u32,
}
impl Entwurf {
    fn geaendert(&self) -> bool {
        match self.paket {
            Paket::Abdichtung => self.abdichtung.bereinigt() != self.basis_abdichtung,
            Paket::Befestigung => self.befestigung.bereinigt() != self.basis_befestigung,
        }
    }
    /// Fremde Änderungen am Projekt, etwa Strg+Z, holen einen unberührten
    /// Entwurf nach. Eigene Eingaben bleiben stehen.
    fn nachfuehren(&mut self, p: &Plan) {
        let mut jetzt = p.book.anschlussdetails.zu(self.teil).cloned().unwrap_or_default();
        if let Some(e) = p.serienvorschlag(self.teil).and_then(|v| v.eingabe).filter(|_| self.serie) {
            jetzt.abdichtung = e.neu.clone();
        }
        if self.basis_abdichtung != jetzt.abdichtung {
            if self.abdichtung.bereinigt() == self.basis_abdichtung {
                self.abdichtung = jetzt.abdichtung.clone();
            }
            self.basis_abdichtung = jetzt.abdichtung;
        }
        if self.basis_befestigung != jetzt.befestigung {
            if self.befestigung.bereinigt() == self.basis_befestigung {
                self.befestigung = jetzt.befestigung.clone();
            }
            self.basis_befestigung = jetzt.befestigung;
        }
    }
    /// Setzt nur das gezeigte Paket auf den gespeicherten Stand.
    fn verwerfen(&mut self) {
        match self.paket {
            Paket::Abdichtung => self.abdichtung = self.basis_abdichtung.clone(),
            Paket::Befestigung => self.befestigung = self.basis_befestigung.clone(),
        }
    }
}

enum Wunsch {
    NeuerStand,
    Uebernehmen,
    Verwerfen,
    Entfernen,
    Freigeben(String),
}

/// Merkt die Lage eines Bedienelements für die Bedientests. Der Name ist in
/// jeder Sprache der deutsche.
#[cfg_attr(not(test), allow(unused_variables))]
pub(crate) fn merke(r: Response, name: &str) -> Response {
    #[cfg(test)]
    r.ctx.data_mut(|d| d.insert_temp(Id::new(("Anschluss ausarbeiten", name)), r.rect));
    r
}

fn lese_mass(t: &str) -> Option<f64> {
    t.trim().replace(',', ".").parse().ok().filter(|v: &f64| v.is_finite())
}
/// Maß in Millimetern. Ein leeres Feld bleibt offen, es gibt keinen Vorgabewert.
fn mass(ui: &mut Ui, s: Sprache, schluessel: impl std::hash::Hash, name: &str, wert: &mut Option<f64>) {
    let id = Id::new(("anschlussdetail-mass", schluessel));
    let mut text = ui
        .data(|d| d.get_temp::<String>(id))
        .filter(|t| lese_mass(t) == *wert)
        .unwrap_or_else(|| wert.map_or_else(String::new, crate::anschlusskante::zahl));
    let falsch = !text.trim().is_empty() && lese_mass(&text).is_none();
    ui.horizontal(|ui| {
        let mut feld = TextEdit::singleline(&mut text).id(id.with("feld")).desired_width(64.).hint_text(s.wort("offen"));
        if falsch {
            feld = feld.text_color(RED);
        }
        if merke(ui.add(feld), name).changed() {
            *wert = lese_mass(&text);
        }
        ui.label(txt(s.wort(if falsch { "mm · keine Zahl" } else { "mm" })));
    });
    ui.data_mut(|d| d.insert_temp(id, text));
}
fn text(ui: &mut Ui, s: Sprache, name: &str, hinweis: &'static str, wert: &mut String) {
    merke(ui.add(TextEdit::singleline(wert).desired_width(260.).hint_text(s.wort(hinweis))), name);
}
fn angabe(ui: &mut Ui, s: Sprache, name: &'static str, hinweis: &'static str, a: &mut Angabe) {
    ui.label(s.wort(name));
    text(ui, s, name, hinweis, &mut a.text);
    ui.end_row();
    ui.label(txt(s.wort("Quelle")));
    text(ui, s, &format!("{name} Quelle"), "Dokument, Abschnitt, Stand", &mut a.quelle);
    ui.end_row();
}
fn raster(ui: &mut Ui, id: &str, inhalt: impl FnOnce(&mut Ui)) {
    Grid::new(("anschlussdetail", id)).num_columns(2).spacing(vec2(12., 6.)).show(ui, inhalt);
}

fn band(ui: &mut Ui, s: Sprache, teil: u32, a: Anschluss, titel: &'static str, b: &mut Band) {
    ui.label(bold(s.wort(titel), 12.5));
    raster(ui, titel, |ui| {
        ui.label(s.wort("Produkt oder Bauart"));
        text(ui, s, titel, "offen", &mut b.bezeichnung);
        ui.end_row();
        for (name, wert) in [
            ("Breite", &mut b.breite),
            ("Überdeckung auf dem Rahmen", &mut b.auf_rahmen),
            ("Überdeckung auf dem Bauteil", &mut b.auf_bauteil),
        ] {
            ui.label(s.wort(name));
            let feld = format!("{titel} {name}");
            mass(ui, s, (teil, a.schluessel(), feld.as_str()), &feld, wert);
            ui.end_row();
        }
        ui.label(txt(s.wort("Quelle")));
        text(ui, s, &format!("{titel} Quelle"), "Einbauanleitung, Stand", &mut b.quelle);
        ui.end_row();
    });
    ui.add_space(6.);
}

fn abdichtung_felder(ui: &mut Ui, s: Sprache, g: &Grundlage, anschluss: Anschluss, teil: u32, a: &mut Abdichtung) {
    let schwelle = g.bodentief && anschluss == Anschluss::Fensterbank;
    if schwelle {
        raster(ui, "schwelle", |ui| angabe(ui, s, "Unterer Anschluss", "Schwelle, Abdichtung, Dämmung", &mut a.schwelle));
    } else {
        band(ui, s, teil, anschluss, "Innere Abdichtung", a.innen.entry(anschluss).or_default());
        band(ui, s, teil, anschluss, "Äußere Abdichtung", a.aussen.entry(anschluss).or_default());
        ui.label(bold(s.wort("Für alle Anschlüsse"), 12.5));
        raster(ui, "gemeinsam", |ui| {
            angabe(ui, s, "Dämmung der Fuge", "Stoff und Ausführung", &mut a.fugendaemmung);
            angabe(ui, s, "Luftdichte Ebene", "Schicht der Wand", &mut a.luftdichte_ebene);
            if g.spec.material().envelope() {
                angabe(ui, s, "Laibungsprofil", "Ständer neben der Öffnung", &mut a.laibungsprofil);
            }
            ui.label(s.wort("Vorwandmontage"));
            text(ui, s, "Vorwandmontage", "nur falls vorhanden", &mut a.vorwand.bezeichnung);
            ui.end_row();
            ui.label(s.wort("Tiefe vor der Tragschicht"));
            mass(ui, s, (teil, "vorwand"), "Vorwandtiefe", &mut a.vorwand.tiefe);
            ui.end_row();
            ui.label(txt(s.wort("Quelle")));
            text(ui, s, "Vorwandmontage Quelle", "Dokument, Abschnitt, Stand", &mut a.vorwand.quelle);
            ui.end_row();
        });
    }
    let kasten = g.daten.schnitt(Anschluss::Sturz).and_then(|t| t.hoehe(crate::anschlusskante::Hoehenart::KastenOben));
    if anschluss == Anschluss::Sturz && kasten.is_some() {
        raster(ui, "kasten", |ui| angabe(ui, s, "Kasten einbinden", "Dämmung und Abdichtung", &mut a.kasten));
    }
    ui.add_space(6.);
    ui.label(bold(s.wort("Anforderungen"), 12.5));
    raster(ui, "anforderungen", |ui| {
        for art in Anforderungsart::ALLE {
            let f = a.anforderungen.entry(art).or_default();
            ui.label(s.wort(art.titel()));
            text(ui, s, art.titel(), "Anforderung", &mut f.vorgabe);
            ui.end_row();
            ui.label(txt(s.wort("Quelle")));
            text(ui, s, &format!("{} Quelle", art.titel()), "Dokument, Abschnitt, Stand", &mut f.quelle);
            ui.end_row();
            ui.label(txt(s.wort("Nachweis")));
            text(ui, s, &format!("{} Nachweis", art.titel()), "Beleg aus buildingphysics", &mut f.nachweis);
            ui.end_row();
        }
    });
}

fn befestigung_felder(ui: &mut Ui, s: Sprache, g: &Grundlage, anschluss: Anschluss, teil: u32, b: &mut Befestigung) {
    ui.label(bold(s.wort("Befestigung des Rahmens"), 12.5));
    let m: &mut Mittel = b.mittel.entry(anschluss).or_default();
    merke(ui.checkbox(&mut m.entfaellt, s.wort("Hier nicht vorgesehen")), "Hier nicht vorgesehen");
    raster(ui, "mittel", |ui| {
        if !m.entfaellt {
            ui.label(s.wort("Befestigungsmittel"));
            text(ui, s, "Befestigungsmittel", "offen", &mut m.bezeichnung);
            ui.end_row();
            for (name, wert) in [
                ("Achse ab Außenkante Rahmen", &mut m.achse),
                ("Eckabstand", &mut m.eckabstand),
                ("Größter Abstand", &mut m.abstand),
                ("Randabstand im Grund", &mut m.randabstand),
                ("Verankerungstiefe", &mut m.verankerung),
            ] {
                ui.label(s.wort(name));
                mass(ui, s, (teil, anschluss.schluessel(), name), name, wert);
                ui.end_row();
            }
        }
        ui.label(txt(s.wort("Quelle")));
        text(ui, s, "Befestigungsmittel Quelle", "Anleitung, Zulassung, Stand", &mut m.quelle);
        ui.end_row();
        if g.bodentief && anschluss == Anschluss::Fensterbank {
            angabe(ui, s, "Unterbau der Schwelle", "Konsole bis Rohdecke", &mut b.unterbau);
        }
    });
    let verschattung = g.typ.as_ref().and_then(|t| t.verschattung).filter(|_| anschluss != Anschluss::Fensterbank);
    if let Some(v) = verschattung {
        let x = &mut b.sonnenschutz;
        let (sturz, kasten) = (anschluss == Anschluss::Sturz, v.kasten.is_some());
        ui.add_space(6.);
        ui.label(bold(s.satz(&v.text()), 12.5));
        raster(ui, "sonnenschutz", |ui| {
            let mut masse: Vec<(&'static str, &mut Option<f64>)> = Vec::new();
            if sturz && kasten {
                masse.push(("Einbauhöhe bis UK Kasten", &mut x.einbau_hoehe));
                masse.push(("Einbautiefe", &mut x.einbau_tiefe));
                masse.push(("Wartungsraum", &mut x.wartung_raum));
            } else if kasten {
                masse.push(("Tiefe der Führungsschiene", &mut x.schiene_tiefe));
            }
            for (name, wert) in masse {
                ui.label(s.wort(name));
                mass(ui, s, (teil, "sonnenschutz", name), name, wert);
                ui.end_row();
            }
            if sturz && kasten {
                ui.label(s.wort("Wartung"));
                ui.horizontal(|ui| {
                    for w in Wartungsseite::ALLE {
                        if merke(ui.selectable_label(x.wartung == Some(w), s.wort(w.titel())), w.titel()).clicked() {
                            x.wartung = if x.wartung == Some(w) { None } else { Some(w) };
                        }
                    }
                });
                ui.end_row();
            }
            angabe(ui, s, "Halterung", "Kasten, Führung oder Laden", &mut x.halterung);
            if kasten {
                ui.label(txt(s.wort("Quelle der Maße")));
                text(ui, s, "Sonnenschutz Quelle", "Montageanleitung, Stand", &mut x.quelle);
                ui.end_row();
            }
        });
    }
    ui.add_space(6.);
    ui.label(bold(s.wort("Tragfähigkeit für alle Anschlüsse"), 12.5));
    raster(ui, "tragfaehigkeit", |ui| {
        let t = &mut b.tragfaehigkeit;
        for (name, hinweis, wert) in [
            ("Lasten", "Einwirkungen mit eigenen Worten", &mut t.vorgabe),
            ("Lasten Quelle", "Dokument, Abschnitt, Stand", &mut t.quelle),
            ("Nachweis", "Zulassung oder Tragwerksplanung", &mut t.nachweis),
        ] {
            ui.label(s.wort(name.trim_start_matches("Lasten ")));
            text(ui, s, name, hinweis, wert);
            ui.end_row();
        }
    });
}

/// Rückt eine Zeichnung samt Schrift auf 1000 Einheiten Breite ein. Liefert
/// das Verhältnis von Höhe zu Breite. `nullpunkt` ist danach der Ursprung der
/// Detailstufe.
fn einpassen(mut b: Bild) -> (Bild, f32) {
    let mut g = Rect::NOTHING;
    for m in &b.marks {
        match m {
            Mark::Line(a, c, ..) => {
                g.extend_with(pos2(a[0], a[1]));
                g.extend_with(pos2(c[0], c[1]));
            }
            Mark::Poly(v, ..) => v.iter().for_each(|p| g.extend_with(pos2(p[0], p[1]))),
            Mark::Circle(a, r, ..) => {
                g.extend_with(pos2(a[0] - r, a[1] - r));
                g.extend_with(pos2(a[0] + r, a[1] + r));
            }
            Mark::Text(a, t, groesse, _, _, seite) => {
                let breite = t.chars().count() as f32 * groesse * 0.56;
                let x = a[0] - breite * (*seite as f32 + 1.) * 0.5;
                g.extend_with(pos2(x, a[1] - groesse));
                g.extend_with(pos2(x + breite, a[1] + groesse));
            }
        }
    }
    if !g.is_positive() {
        return (b, 0.);
    }
    let k = 1000. / g.width();
    let lage = |p: &mut [f32; 2]| *p = [(p[0] - g.min.x) * k, (p[1] - g.min.y) * k];
    for m in &mut b.marks {
        match m {
            Mark::Line(a, c, w, _) => {
                lage(a);
                lage(c);
                *w *= k;
            }
            Mark::Poly(v, _, _, w) => {
                v.iter_mut().for_each(lage);
                *w *= k;
            }
            Mark::Circle(a, r, _, _, w) => {
                lage(a);
                *r *= k;
                *w *= k;
            }
            Mark::Text(a, _, groesse, ..) => {
                lage(a);
                *groesse *= k;
            }
        }
    }
    b.gruppen.iter_mut().for_each(|g| lage(&mut g.anker));
    let mut null = [0.; 2];
    lage(&mut null);
    b.nullpunkt = Some(null);
    b.units_per_mm *= k;
    (b, g.height() / g.width())
}

fn farbe(art: Stellenart) -> Color32 {
    match art {
        Stellenart::Hinweis => SUB,
        Stellenart::Offen => WARNUNG,
        _ => RED,
    }
}
/// `vorsatz` wie in der Zeichnung, damit die Nummern übereinstimmen.
fn stellen_zeigen(
    ui: &mut Ui,
    sprache: Sprache,
    g: &Grundlage,
    anschluss: Anschluss,
    vorsatz: &str,
    stellen: &[Stelle],
) {
    for (i, s) in stellen.iter().enumerate() {
        ui.label(bold(format!("{vorsatz}{} · {}", i + 1, sprache.satz(&s.titel())), 12.).color(farbe(s.art)));
        ui.label(txt(sprache.satz(&s.text)));
        ui.label(txt(sprache.satz(&s.ort(g, anschluss))).color(SUB));
        ui.add_space(3.);
    }
}
fn offen_zeigen(ui: &mut Ui, s: Sprache, name: &str, text: &str) {
    ui.label(txt(s.satz(&format!("Offen · {name}: {text}"))).color(WARNUNG));
}
fn freigabe_zeigen(ui: &mut Ui, s: Sprache, f: &Freigabestand) {
    let (t, c) = match f {
        Freigabestand::Offen => ("Vorschlag, nicht freigegeben.".to_owned(), SUB),
        Freigabestand::Gueltig(n) => (format!("Freigegeben von {n}."), GUT),
        Freigabestand::Veraltet(n) => {
            (format!("Freigabe von {n} ist veraltet. Modell oder Angaben haben sich geändert."), RED)
        }
    };
    ui.label(txt(s.satz(&t)).color(c));
}

fn eingabe(ui: &mut Ui, s: Sprache, g: &Grundlage, e: &mut Entwurf, gesperrt: bool) {
    ui.add_enabled_ui(!gesperrt, |ui| match e.paket {
        Paket::Abdichtung => abdichtung_felder(ui, s, g, e.anschluss, e.teil, &mut e.abdichtung),
        Paket::Befestigung => befestigung_felder(ui, s, g, e.anschluss, e.teil, &mut e.befestigung),
    });
}

impl Plan {
    /// Aus dem Kontextmenü einer Tür oder eines Fensters.
    pub(crate) fn anschlussdetail_oeffnen(&mut self, teil: u32) {
        self.anschluss_oeffnen(teil, false)
    }
    /// DET-06: Angaben im Vorschlag der Detailserie korrigieren.
    pub(crate) fn serienangaben_oeffnen(&mut self, teil: u32) {
        self.anschluss_oeffnen(teil, true);
        self.campaign.open = self.anschlussdetail.entwurf.is_none();
    }
    /// Modellstand zum Entwurf. In der Serie gelten die vorgeschlagenen Maße.
    fn anschluss_grundlage(&self, teil: u32, serie: bool) -> R<Grundlage> {
        if !serie {
            return Grundlage::neu(&self.doc, &self.book, teil);
        }
        let d = self.ng.drafts.get(&teil).ok_or("Der Vorschlag wurde entfernt.")?;
        let d = self.campaign.gruppen.ergebnis(&self.ng.drafts, &self.campaign.chosen, d);
        teilfreigabe::grundlage(&self.doc, &self.book, &d)
    }
    fn anschluss_oeffnen(&mut self, teil: u32, serie: bool) {
        match self.anschluss_grundlage(teil, serie) {
            Ok(g) => {
                let mut d = self.book.anschlussdetails.zu(teil).cloned().unwrap_or_default();
                if let Some(e) = self.serienvorschlag(teil).and_then(|v| v.eingabe).filter(|_| serie) {
                    d.abdichtung = e.neu.clone();
                }
                self.anschlussdetail.entwurf = Some(Entwurf {
                    teil,
                    stand: g.stand(),
                    anschluss: Anschluss::Laibung,
                    paket: Paket::default(),
                    abdichtung: d.abdichtung.clone(),
                    basis_abdichtung: d.abdichtung,
                    befestigung: d.befestigung.clone(),
                    basis_befestigung: d.befestigung,
                    name: String::new(),
                    serie,
                    massstab: MASSSTAB,
                });
            }
            Err(e) => {
                let s = self.book.sheets.bedienung();
                self.note(s.satz(&e), true)
            }
        }
    }

    /// Einmal je Bild.
    pub(crate) fn anschlussdetail_fenster(&mut self, c: &Context) {
        let Some(mut e) = self.anschlussdetail.entwurf.take() else { return };
        let s = self.book.sheets.bedienung();
        e.nachfuehren(self);
        let g = match self.anschluss_grundlage(e.teil, e.serie) {
            Ok(g) => g,
            Err(grund) => {
                self.note(s.satz(&format!("Anschluss ausarbeiten geschlossen. {grund}")), true);
                return;
            }
        };
        let (mut offen, mut wunsch) = (true, None);
        let feld = crate::bereich::feld(c);
        let breite = (feld.width() - 40.).clamp(300., 980.);
        // Kopf und Schaltflächen bleiben auch im niedrigen Fenster sichtbar.
        let hoch = (feld.height() - 230.).clamp(150., 560.);
        Window::new(s.satz(&format!("Anschluss ausarbeiten · {}", g.kennung())))
            .id(Id::new("anschluss-ausarbeiten"))
            .open(&mut offen)
            .default_width(breite)
            .constrain_to(feld)
            .collapsible(false)
            .show(c, |ui| self.anschlussdetail_inhalt(ui, &g, &mut e, hoch, &mut wunsch));
        let teil = e.teil;
        if e.serie {
            if !offen {
                self.campaign.open = true;
                return;
            }
            if matches!(wunsch, Some(Wunsch::Uebernehmen)) {
                let k = Korrektur { teil, eingabe: Some(e.abdichtung.clone()), ..Default::default() };
                match self.serie_vorbereiten(&[k], Durch::Hand) {
                    Ok(()) => {
                        // Zurück zur Prüfung, dort wird entschieden.
                        self.campaign.review = true;
                        self.campaign.expanded = Some(teil);
                        self.campaign.open = true;
                        return;
                    }
                    Err(t) => self.note(s.satz(&t), true),
                }
                wunsch = None;
            }
        }
        let befehl = match wunsch {
            None => None,
            Some(Wunsch::NeuerStand) => {
                e.stand = g.stand();
                None
            }
            Some(Wunsch::Verwerfen) => {
                e.verwerfen();
                None
            }
            Some(Wunsch::Entfernen) => Some(Befehl::Zuruecksetzen { teil, paket: e.paket }),
            Some(Wunsch::Uebernehmen) => Some(match e.paket {
                Paket::Abdichtung => {
                    Befehl::Abdichtung { teil, stand: e.stand.clone(), abdichtung: e.abdichtung.clone() }
                }
                Paket::Befestigung => {
                    Befehl::Befestigung { teil, stand: e.stand.clone(), befestigung: e.befestigung.clone() }
                }
            }),
            Some(Wunsch::Freigeben(stand)) => Some(Befehl::Freigeben {
                teil,
                paket: e.paket,
                anschluss: e.anschluss,
                stand,
                name: e.name.clone(),
                durch: Durch::Hand,
            }),
        };
        if let Some(b) = befehl {
            match self.anschlussdetail(&b) {
                Ok(t) => {
                    // Der gespeicherte Stand gilt jetzt auch für den Entwurf.
                    // Offene Eingaben im anderen Paket bleiben stehen.
                    e.nachfuehren(self);
                    e.verwerfen();
                    self.note(s.satz(&t), false);
                }
                Err(t) => self.note(s.satz(&t), true),
            }
        }
        if offen {
            self.anschlussdetail.entwurf = Some(e);
        }
    }

    /// Zeichnung mit versetzbaren Maßen und Texten (DET-06). Der Vorschlag
    /// einer Serie ist noch keine gespeicherte Zeichnung, dort ruht das Ziehen.
    fn zeichnung_zeigen(&mut self, ui: &mut Ui, g: &Grundlage, e: &mut Entwurf, z: &Zusatz) {
        ui.horizontal_wrapped(|ui| {
            for m in MASSSTAEBE {
                let name = format!("1:{m}");
                if merke(ui.selectable_label(e.massstab == m, &name), &name).clicked() {
                    e.massstab = m;
                }
            }
        });
        let cut = e.anschluss.cut();
        let bild = Stufe::neu(e.massstab)
            .ok_or_else(|| "Unbekannter Maßstab.".to_owned())
            .and_then(|s| zeichne_mit(&g.daten, &g.spec, cut, s, Some(z)));
        let (b, hoch) = match bild {
            Ok(b) => einpassen(b),
            Err(t) => {
                ui.label(txt(z.sprache.satz(&t)).color(RED));
                return;
            }
        };
        let schnitt = CUTS.iter().position(|c| *c == cut).unwrap_or(0);
        let ansicht = Ansicht::Detail { fenster: e.teil, schnitt, massstab: e.massstab };
        let breite = ui.available_width();
        let sinn = if e.serie || self.proposal.is_some() { Sense::hover() } else { Sense::click_and_drag() };
        let (r, resp) = ui.allocate_exact_size(vec2(breite, breite * hoch), sinn);
        let pen = ui.painter_at(r);
        pen.rect_filled(r, 4, Color32::WHITE);
        if !e.serie {
            let zug = self.schild_eingabe(ui, &resp, ansicht);
            if !zug && resp.hover_pos().is_some_and(|p| self.schild_bei(ansicht, p)) {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
        }
        let f = r.width() / 1000.;
        let abbildung = b.nullpunkt.map(|[x, y]| Abbildung {
            null: r.min + vec2(x, y) * f,
            je_m: Vec2::splat(b.units_per_mm * 1000. * f),
        });
        let lauf = bildschirm::beginnen(&pen).ohne_rand();
        b.paint(&pen, r, false);
        let schilder = {
            let texte = self.schild_texte();
            lauf.ordnen(&pen, abbildung.map(|abbildung| Hand { ansicht, texte: &texte, abbildung }))
        };
        if let Some(abbildung) = abbildung.filter(|_| !e.serie) {
            self.schild_merken(bildschirm::Blick { ansicht, abbildung, schilder });
            ui.label(txt(z.sprache.wort(VERSETZEN)).color(SUB));
        }
    }

    fn anschlussdetail_inhalt(
        &mut self,
        ui: &mut Ui,
        g: &Grundlage,
        e: &mut Entwurf,
        hoch: f32,
        wunsch: &mut Option<Wunsch>,
    ) {
        let s = self.book.sheets.bedienung();
        let gesperrt = self.proposal.is_some();
        if gesperrt {
            ui.label(txt(s.wort("Zuerst den offenen Vorschlag übernehmen oder verwerfen.")).color(WARNUNG));
        }
        if e.serie {
            ui.label(txt(s.wort("Vorschlag für die Detailserie. Freigegeben wird unter „Fensterdetails“.")));
        } else {
            ui.horizontal_wrapped(|ui| {
                for p in Paket::ALLE {
                    if merke(ui.selectable_label(e.paket == p, s.wort(p.titel())), p.titel()).clicked() {
                        e.paket = p;
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            for a in ANSCHLUESSE {
                if merke(ui.selectable_label(e.anschluss == a, s.wort(g.name(a))), g.name(a)).clicked() {
                    e.anschluss = a;
                }
            }
        });
        let veraltet = e.stand != g.stand();
        if veraltet {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(s.wort("Das Modell hat sich geändert. Der Entwurf gehört zum alten Stand.")).color(RED));
                if merke(ui.button(s.wort("Am neuen Stand prüfen")), "Am neuen Stand prüfen").clicked() {
                    *wunsch = Some(Wunsch::NeuerStand);
                }
            });
        }
        ui.separator();
        let gesperrt_stand = gesperrt || veraltet;
        // Nebeneinander passen Eingabe und Zeichnung erst ab dieser Breite.
        if ui.available_width() < 760. {
            ScrollArea::vertical().id_salt("anschluss-schmal").max_height(hoch).show(ui, |ui| {
                eingabe(ui, s, g, e, gesperrt);
                ui.separator();
                self.ergebnis(ui, g, e, gesperrt_stand, wunsch);
            });
        } else {
            ui.columns(2, |spalten| {
                ScrollArea::vertical().id_salt("anschluss-eingabe").max_height(hoch).show(&mut spalten[0], |ui| {
                    eingabe(ui, s, g, e, gesperrt);
                });
                ScrollArea::vertical().id_salt("anschluss-ergebnis").max_height(hoch).show(&mut spalten[1], |ui| {
                    self.ergebnis(ui, g, e, gesperrt_stand, wunsch);
                });
            });
        }
        ui.separator();
        let fehler = match e.paket {
            Paket::Abdichtung => e.abdichtung.pruefe().err(),
            Paket::Befestigung => e.befestigung.pruefe().err(),
        };
        if let Some(t) = &fehler {
            ui.label(txt(s.satz(t)).color(RED));
        }
        let geaendert = e.geaendert();
        ui.horizontal(|ui| {
            let gut = geaendert && !gesperrt && !veraltet && fehler.is_none();
            let name = if e.serie { "In den Vorschlag übernehmen" } else { "Übernehmen" };
            if merke(ui.add_enabled(gut, Button::new(s.wort(name))), name).clicked() {
                *wunsch = Some(Wunsch::Uebernehmen);
            }
            if merke(ui.add_enabled(geaendert, Button::new(s.wort("Verwerfen"))), "Verwerfen").clicked() {
                *wunsch = Some(Wunsch::Verwerfen);
            }
            let da = match e.paket {
                Paket::Abdichtung => !e.basis_abdichtung.leer(),
                Paket::Befestigung => !e.basis_befestigung.leer(),
            };
            let entfernen = Button::new(s.wort("Angaben entfernen"));
            if !e.serie && merke(ui.add_enabled(da && !gesperrt, entfernen), "Angaben entfernen").clicked() {
                *wunsch = Some(Wunsch::Entfernen);
            }
            let stand = if geaendert { "Entwurf, noch nicht übernommen" } else { "Gespeicherter Stand" };
            ui.label(txt(s.wort(stand)));
        });
    }

    /// Freigabe, Zeichnung und Fundstellen zum gezeigten Paket.
    fn ergebnis(&mut self, ui: &mut Ui, g: &Grundlage, e: &mut Entwurf, gesperrt: bool, wunsch: &mut Option<Wunsch>) {
        let s = self.book.sheets.bedienung();
        match e.paket {
            Paket::Abdichtung => {
                let v = verlauf::ableiten(g, &e.abdichtung, e.anschluss);
                let f = v.freigabe(self.book.anschlussdetails.zu(e.teil).filter(|_| !e.serie));
                // Stand und Freigabe zuerst, die Zeichnung ist hoch.
                let sperren = v.sperren(&e.abdichtung).len();
                self.freigabe_bereich(ui, e, &f, sperren, v.stand.clone(), gesperrt, wunsch);
                ui.add_space(6.);
                let z = zeichnung::abdichtung(&v, &e.abdichtung, &f, s);
                self.zeichnung_zeigen(ui, g, e, &z);
                ui.add_space(6.);
                stellen_zeigen(ui, s, g, e.anschluss, "", &v.stellen);
                for (art, t) in e.abdichtung.offene_anforderungen() {
                    offen_zeigen(ui, s, art.titel(), t);
                }
                ui.label(txt(s.wort(HINWEIS)).color(SUB));
            }
            Paket::Befestigung => {
                // Vorwand und Laibungsprofil zählen erst, wenn sie übernommen sind.
                let p = befestigung::ableiten(g, &e.basis_abdichtung, &e.befestigung, e.anschluss);
                let f = p.freigabe(self.book.anschlussdetails.zu(e.teil));
                let sperren = p.sperren(&e.befestigung).len();
                self.freigabe_bereich(ui, e, &f, sperren, p.stand.clone(), gesperrt, wunsch);
                for t in p.grund.iter().map(|g| format!("Befestigungsgrund: {}", g.name)).chain(p.punkte_text())
                {
                    ui.label(txt(s.satz(&t)));
                }
                ui.add_space(6.);
                let z = zeichnung::befestigung(&p, &e.befestigung, &f, s);
                self.zeichnung_zeigen(ui, g, e, &z);
                ui.add_space(6.);
                stellen_zeigen(ui, s, g, e.anschluss, "B", &p.stellen);
                if let Some(t) = e.befestigung.offene_tragfaehigkeit() {
                    offen_zeigen(ui, s, "Tragfähigkeit", t);
                }
                ui.label(txt(s.wort(HINWEIS_BEFESTIGUNG)).color(SUB));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn freigabe_bereich(
        &self,
        ui: &mut Ui,
        e: &mut Entwurf,
        f: &Freigabestand,
        sperren: usize,
        stand: String,
        gesperrt: bool,
        wunsch: &mut Option<Wunsch>,
    ) {
        let s = self.book.sheets.bedienung();
        if e.serie {
            return;
        }
        if e.geaendert() {
            ui.label(txt(s.wort("Vorschau des Entwurfs. Freigeben geht erst nach der Übernahme.")).color(SUB));
            return;
        }
        freigabe_zeigen(ui, s, f);
        if sperren > 0 {
            ui.label(txt(s.satz(&format!("Noch {sperren} Punkte bis zur Freigabe."))).color(WARNUNG));
        } else if !matches!(f, Freigabestand::Gueltig(_)) {
            ui.horizontal(|ui| {
                let feld = TextEdit::singleline(&mut e.name).desired_width(160.);
                merke(ui.add(feld.hint_text(s.wort("Name der Fachperson"))), "Name");
                let gut = !gesperrt && !e.name.trim().is_empty();
                if merke(ui.add_enabled(gut, Button::new(s.wort("Freigeben"))), "Freigeben").clicked() {
                    *wunsch = Some(Wunsch::Freigeben(stand));
                }
            });
        }
    }
}

impl Werkzeug {
    /// Für die Fensterprobe.
    pub(crate) fn paket_zeigen(&mut self, befestigung: bool) {
        if let Some(e) = &mut self.entwurf {
            e.paket = if befestigung { Paket::Befestigung } else { Paket::Abdichtung };
        }
    }
    pub(crate) fn zeigt_etwas(&self) -> bool {
        self.entwurf.is_some()
    }
}
