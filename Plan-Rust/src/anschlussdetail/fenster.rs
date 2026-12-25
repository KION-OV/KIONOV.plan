//! Fenster „Anschluss ausarbeiten“: Entwurf mit Zeichnung und Fundstellen.
//! Übernommen wird erst mit der Schaltfläche, als ein Schritt im Verlauf.
use super::{
    verlauf::{self, Stellenart, Verlauf},
    zeichnung, Abdichtung, Anforderungsart, Angabe, Band, Befehl, Freigabestand, Grundlage, Paket, ANSCHLUESSE,
};
use crate::{
    app::{bold, txt, Plan, GUT, RED, SUB, WARNUNG},
    detailauftrag::{Anschluss, Durch},
    detailstufe::{zeichne_mit, Stufe, Zusatz},
    papier::{Bild, Mark},
};
use eframe::egui::*;

const HINWEIS: &str =
    "Geometrische Prüfung der eingegebenen Angaben. Feuchte, Luftdichtheit und Schlagregen weist KIONOV.buildingphysics nach.";
/// Maßstab der Zeichnung im Fenster.
const MASSSTAB: u32 = 5;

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
    pub(super) name: String,
}
impl Entwurf {
    fn geaendert(&self) -> bool {
        match self.paket {
            Paket::Abdichtung => self.abdichtung.bereinigt() != self.basis_abdichtung,
        }
    }
    /// Fremde Änderungen am Projekt, etwa Strg+Z, holen einen unberührten
    /// Entwurf nach. Eigene Eingaben bleiben stehen.
    fn nachfuehren(&mut self, p: &Plan) {
        let jetzt = p.book.anschlussdetails.zu(self.teil).cloned().unwrap_or_default();
        if self.basis_abdichtung != jetzt.abdichtung {
            if self.abdichtung.bereinigt() == self.basis_abdichtung {
                self.abdichtung = jetzt.abdichtung.clone();
            }
            self.basis_abdichtung = jetzt.abdichtung;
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

/// Merkt die Lage eines Bedienelements für die Bedientests.
#[cfg_attr(not(test), allow(unused_variables))]
fn merke(r: Response, name: &str) -> Response {
    #[cfg(test)]
    r.ctx.data_mut(|d| d.insert_temp(Id::new(("Anschluss ausarbeiten", name)), r.rect));
    r
}

fn lese_mass(t: &str) -> Option<f64> {
    t.trim().replace(',', ".").parse().ok().filter(|v: &f64| v.is_finite())
}
/// Maß in Millimetern. Ein leeres Feld bleibt offen, es gibt keinen Vorgabewert.
fn mass(ui: &mut Ui, schluessel: impl std::hash::Hash, name: &str, wert: &mut Option<f64>) {
    let id = Id::new(("anschlussdetail-mass", schluessel));
    let mut text = ui
        .data(|d| d.get_temp::<String>(id))
        .filter(|t| lese_mass(t) == *wert)
        .unwrap_or_else(|| wert.map_or_else(String::new, crate::anschlusskante::zahl));
    let falsch = !text.trim().is_empty() && lese_mass(&text).is_none();
    ui.horizontal(|ui| {
        let mut feld = TextEdit::singleline(&mut text).id(id.with("feld")).desired_width(64.).hint_text("offen");
        if falsch {
            feld = feld.text_color(RED);
        }
        if merke(ui.add(feld), name).changed() {
            *wert = lese_mass(&text);
        }
        ui.label(txt(if falsch { "mm · keine Zahl" } else { "mm" }));
    });
    ui.data_mut(|d| d.insert_temp(id, text));
}
fn text(ui: &mut Ui, name: &str, hinweis: &str, wert: &mut String) {
    merke(ui.add(TextEdit::singleline(wert).desired_width(260.).hint_text(hinweis)), name);
}
fn angabe(ui: &mut Ui, name: &str, hinweis: &str, a: &mut Angabe) {
    ui.label(name);
    text(ui, name, hinweis, &mut a.text);
    ui.end_row();
    ui.label(txt("Quelle"));
    text(ui, &format!("{name} Quelle"), "Dokument, Abschnitt, Stand", &mut a.quelle);
    ui.end_row();
}
fn raster(ui: &mut Ui, id: &str, inhalt: impl FnOnce(&mut Ui)) {
    Grid::new(("anschlussdetail", id)).num_columns(2).spacing(vec2(12., 6.)).show(ui, inhalt);
}

fn band(ui: &mut Ui, teil: u32, a: Anschluss, titel: &str, b: &mut Band) {
    ui.label(bold(titel, 12.5));
    raster(ui, titel, |ui| {
        ui.label("Produkt oder Bauart");
        text(ui, titel, "offen", &mut b.bezeichnung);
        ui.end_row();
        for (name, wert) in [
            ("Breite", &mut b.breite),
            ("Überdeckung auf dem Rahmen", &mut b.auf_rahmen),
            ("Überdeckung auf dem Bauteil", &mut b.auf_bauteil),
        ] {
            ui.label(name);
            let feld = format!("{titel} {name}");
            mass(ui, (teil, a.schluessel(), feld.as_str()), &feld, wert);
            ui.end_row();
        }
        ui.label(txt("Quelle"));
        text(ui, &format!("{titel} Quelle"), "Einbauanleitung, Stand", &mut b.quelle);
        ui.end_row();
    });
    ui.add_space(6.);
}

fn abdichtung_felder(ui: &mut Ui, g: &Grundlage, anschluss: Anschluss, teil: u32, a: &mut Abdichtung) {
    let schwelle = g.bodentief && anschluss == Anschluss::Fensterbank;
    if schwelle {
        raster(ui, "schwelle", |ui| angabe(ui, "Unterer Anschluss", "Schwelle, Abdichtung, Dämmung", &mut a.schwelle));
    } else {
        band(ui, teil, anschluss, "Innere Abdichtung", a.innen.entry(anschluss).or_default());
        band(ui, teil, anschluss, "Äußere Abdichtung", a.aussen.entry(anschluss).or_default());
        ui.label(bold("Für alle Anschlüsse", 12.5));
        raster(ui, "gemeinsam", |ui| {
            angabe(ui, "Dämmung der Fuge", "Stoff und Ausführung", &mut a.fugendaemmung);
            angabe(ui, "Luftdichte Ebene", "Schicht der Wand", &mut a.luftdichte_ebene);
            if g.spec.material().envelope() {
                angabe(ui, "Laibungsprofil", "Ständer neben der Öffnung", &mut a.laibungsprofil);
            }
            ui.label("Vorwandmontage");
            text(ui, "Vorwandmontage", "nur falls vorhanden", &mut a.vorwand.bezeichnung);
            ui.end_row();
            ui.label("Tiefe vor der Tragschicht");
            mass(ui, (teil, "vorwand"), "Vorwandtiefe", &mut a.vorwand.tiefe);
            ui.end_row();
            ui.label(txt("Quelle"));
            text(ui, "Vorwandmontage Quelle", "Dokument, Abschnitt, Stand", &mut a.vorwand.quelle);
            ui.end_row();
        });
    }
    let kasten = g.daten.schnitt(Anschluss::Sturz).and_then(|t| t.hoehe(crate::anschlusskante::Hoehenart::KastenOben));
    if anschluss == Anschluss::Sturz && kasten.is_some() {
        raster(ui, "kasten", |ui| angabe(ui, "Kasten einbinden", "Dämmung und Abdichtung", &mut a.kasten));
    }
    ui.add_space(6.);
    ui.label(bold("Anforderungen", 12.5));
    raster(ui, "anforderungen", |ui| {
        for art in Anforderungsart::ALLE {
            let f = a.anforderungen.entry(art).or_default();
            ui.label(art.titel());
            text(ui, art.titel(), "Anforderung", &mut f.vorgabe);
            ui.end_row();
            ui.label(txt("Quelle"));
            text(ui, &format!("{} Quelle", art.titel()), "Dokument, Abschnitt, Stand", &mut f.quelle);
            ui.end_row();
            ui.label(txt("Nachweis"));
            text(ui, &format!("{} Nachweis", art.titel()), "Beleg aus buildingphysics", &mut f.nachweis);
            ui.end_row();
        }
    });
}

/// Rückt eine Zeichnung samt Schrift auf 1000 Einheiten Breite ein. Liefert
/// das Verhältnis von Höhe zu Breite.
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
    (b, g.height() / g.width())
}

fn zeichnung_zeigen(ui: &mut Ui, g: &Grundlage, a: Anschluss, z: &Zusatz) {
    let bild =
        Stufe::neu(MASSSTAB).ok_or_else(String::new).and_then(|s| zeichne_mit(&g.daten, &g.spec, a.cut(), s, Some(z)));
    match bild {
        Ok(b) => {
            let (b, hoch) = einpassen(b);
            let breite = ui.available_width();
            let (r, _) = ui.allocate_exact_size(vec2(breite, breite * hoch), Sense::hover());
            ui.painter().rect_filled(r, 4, Color32::WHITE);
            b.paint(&ui.painter_at(r), r, false);
        }
        Err(e) => {
            ui.label(txt(e).color(RED));
        }
    }
}

fn farbe(art: Stellenart) -> Color32 {
    match art {
        Stellenart::Hinweis => SUB,
        Stellenart::Offen => WARNUNG,
        _ => RED,
    }
}
fn stellen_zeigen(ui: &mut Ui, g: &Grundlage, v: &Verlauf, a: &Abdichtung) {
    for (i, s) in v.stellen.iter().enumerate() {
        ui.label(bold(format!("{} · {}", i + 1, s.titel()), 12.).color(farbe(s.art)));
        ui.label(txt(&s.text));
        ui.label(txt(s.ort(g, v.anschluss)).color(SUB));
        ui.add_space(3.);
    }
    for (art, t) in a.offene_anforderungen() {
        ui.label(txt(format!("Offen · {}: {t}", art.titel())).color(WARNUNG));
    }
}
fn freigabe_zeigen(ui: &mut Ui, f: &Freigabestand) {
    let (t, c) = match f {
        Freigabestand::Offen => ("Vorschlag, nicht freigegeben.".to_owned(), SUB),
        Freigabestand::Gueltig(n) => (format!("Freigegeben von {n}."), GUT),
        Freigabestand::Veraltet(n) => {
            (format!("Freigabe von {n} ist veraltet. Modell oder Angaben haben sich geändert."), RED)
        }
    };
    ui.label(txt(t).color(c));
}

impl Plan {
    /// Aus dem Kontextmenü einer Tür oder eines Fensters.
    pub(crate) fn anschlussdetail_oeffnen(&mut self, teil: u32) {
        match Grundlage::neu(&self.doc, &self.book, teil) {
            Ok(g) => {
                let d = self.book.anschlussdetails.zu(teil).cloned().unwrap_or_default();
                self.anschlussdetail.entwurf = Some(Entwurf {
                    teil,
                    stand: g.stand(),
                    anschluss: Anschluss::Laibung,
                    paket: Paket::default(),
                    abdichtung: d.abdichtung.clone(),
                    basis_abdichtung: d.abdichtung,
                    name: String::new(),
                });
            }
            Err(e) => self.note(e, true),
        }
    }

    /// Einmal je Bild.
    pub(crate) fn anschlussdetail_fenster(&mut self, c: &Context) {
        let Some(mut e) = self.anschlussdetail.entwurf.take() else { return };
        e.nachfuehren(self);
        let g = match Grundlage::neu(&self.doc, &self.book, e.teil) {
            Ok(g) => g,
            Err(grund) => {
                self.note(format!("Anschluss ausarbeiten geschlossen. {grund}"), true);
                return;
            }
        };
        let (mut offen, mut wunsch) = (true, None);
        Window::new(format!("Anschluss ausarbeiten · {}", g.kennung()))
            .id(Id::new("anschluss-ausarbeiten"))
            .open(&mut offen)
            .default_width(980.)
            .collapsible(false)
            .show(c, |ui| self.anschlussdetail_inhalt(ui, &g, &mut e, &mut wunsch));
        let teil = e.teil;
        let befehl = match wunsch {
            None => None,
            Some(Wunsch::NeuerStand) => {
                e.stand = g.stand();
                None
            }
            Some(Wunsch::Verwerfen) => {
                e.abdichtung = e.basis_abdichtung.clone();
                None
            }
            Some(Wunsch::Entfernen) => Some(Befehl::Zuruecksetzen { teil, paket: e.paket }),
            Some(Wunsch::Uebernehmen) => Some(match e.paket {
                Paket::Abdichtung => {
                    Befehl::Abdichtung { teil, stand: e.stand.clone(), abdichtung: e.abdichtung.clone() }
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
                    let d = self.book.anschlussdetails.zu(teil).cloned().unwrap_or_default();
                    e.abdichtung = d.abdichtung.clone();
                    e.basis_abdichtung = d.abdichtung;
                    self.note(t, false);
                }
                Err(t) => self.note(t, true),
            }
        }
        if offen {
            self.anschlussdetail.entwurf = Some(e);
        }
    }

    fn anschlussdetail_inhalt(&self, ui: &mut Ui, g: &Grundlage, e: &mut Entwurf, wunsch: &mut Option<Wunsch>) {
        let gesperrt = self.proposal.is_some();
        if gesperrt {
            ui.label(txt("Zuerst den offenen Vorschlag übernehmen oder verwerfen.").color(WARNUNG));
        }
        ui.horizontal(|ui| {
            for a in ANSCHLUESSE {
                if merke(ui.selectable_label(e.anschluss == a, g.name(a)), g.name(a)).clicked() {
                    e.anschluss = a;
                }
            }
        });
        let veraltet = e.stand != g.stand();
        if veraltet {
            ui.horizontal(|ui| {
                ui.label(txt("Das Modell hat sich geändert. Der Entwurf gehört zum alten Stand.").color(RED));
                if merke(ui.button("Am neuen Stand prüfen"), "Am neuen Stand prüfen").clicked() {
                    *wunsch = Some(Wunsch::NeuerStand);
                }
            });
        }
        ui.separator();
        ui.columns(2, |spalten| {
            ScrollArea::vertical().id_salt("anschluss-eingabe").max_height(560.).show(&mut spalten[0], |ui| {
                ui.add_enabled_ui(!gesperrt, |ui| match e.paket {
                    Paket::Abdichtung => abdichtung_felder(ui, g, e.anschluss, e.teil, &mut e.abdichtung),
                });
            });
            ScrollArea::vertical().id_salt("anschluss-ergebnis").max_height(560.).show(&mut spalten[1], |ui| {
                match e.paket {
                    Paket::Abdichtung => {
                        let v = verlauf::ableiten(g, &e.abdichtung, e.anschluss);
                        let f = v.freigabe(self.book.anschlussdetails.zu(e.teil));
                        // Stand und Freigabe zuerst, die Zeichnung ist hoch.
                        let sperren = v.sperren(&e.abdichtung).len();
                        self.freigabe_bereich(ui, e, &f, sperren, v.stand.clone(), gesperrt || veraltet, wunsch);
                        ui.add_space(6.);
                        zeichnung_zeigen(ui, g, e.anschluss, &zeichnung::abdichtung(&v, &e.abdichtung, &f));
                        ui.add_space(6.);
                        stellen_zeigen(ui, g, &v, &e.abdichtung);
                    }
                }
                ui.label(txt(HINWEIS).color(SUB));
            });
        });
        ui.separator();
        let fehler = match e.paket {
            Paket::Abdichtung => e.abdichtung.pruefe().err(),
        };
        if let Some(t) = &fehler {
            ui.label(txt(t).color(RED));
        }
        let geaendert = e.geaendert();
        ui.horizontal(|ui| {
            let gut = geaendert && !gesperrt && !veraltet && fehler.is_none();
            if merke(ui.add_enabled(gut, Button::new("Übernehmen")), "Übernehmen").clicked() {
                *wunsch = Some(Wunsch::Uebernehmen);
            }
            if merke(ui.add_enabled(geaendert, Button::new("Verwerfen")), "Verwerfen").clicked() {
                *wunsch = Some(Wunsch::Verwerfen);
            }
            let da = match e.paket {
                Paket::Abdichtung => !e.basis_abdichtung.leer(),
            };
            if merke(ui.add_enabled(da && !gesperrt, Button::new("Angaben entfernen")), "Angaben entfernen").clicked() {
                *wunsch = Some(Wunsch::Entfernen);
            }
            ui.label(txt(if geaendert { "Entwurf, noch nicht übernommen" } else { "Gespeicherter Stand" }));
        });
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
        if e.geaendert() {
            ui.label(txt("Vorschau des Entwurfs. Freigeben geht erst nach der Übernahme.").color(SUB));
            return;
        }
        freigabe_zeigen(ui, f);
        if sperren > 0 {
            ui.label(txt(format!("Noch {sperren} Punkte bis zur Freigabe.")).color(WARNUNG));
        } else if !matches!(f, Freigabestand::Gueltig(_)) {
            ui.horizontal(|ui| {
                let feld = TextEdit::singleline(&mut e.name).desired_width(160.).hint_text("Name der Fachperson");
                merke(ui.add(feld), "Name");
                let gut = !gesperrt && !e.name.trim().is_empty();
                if merke(ui.add_enabled(gut, Button::new("Freigeben")), "Freigeben").clicked() {
                    *wunsch = Some(Wunsch::Freigeben(stand));
                }
            });
        }
    }
}
