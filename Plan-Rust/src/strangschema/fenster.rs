//! Arbeitsbereich „Strangschema“: Zeichnung oder Liste, rechts die gewählte
//! Stelle mit Eingaben, Befunden und Abweichungen vom festgehaltenen Stand.
//!
//! Eingaben gehen als [`Vorgang`] in einen Entwurf. Zeichnung und Listen
//! zeigen ihn als Vorschau. „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt
//! ihn zurück.
use super::ableitung::{ueberzaehlig, Leitung, Mass, Medium, Stelle, Strang, Zuordnung};
use super::blatt::{farbe, Blatt, Wahl};
use super::*;
use crate::app::{bold, txt, Plan, EDGE, GUT, HAUPT, INK, PAPER, RED, SOFT, SUB, WARNUNG, WHITE};
use crate::detail::Book;
use crate::gebaeude::elevation;
use crate::kern::Doc;
use crate::trinkwasser::block::Stufe;
use crate::trinkwasser::inhalt::{gekuerzt, kurz, ZEILEN};
use crate::trinkwasser::maske::Maske;
use crate::trinkwasser::{nachweis, zahl};
use eframe::egui::*;
use std::sync::Arc;

/// Alles, was der Bereich zeigt. Mit Entwurf ist das die Vorschau.
pub(super) struct Bild {
    pub schema: Schema,
    pub vergleich: Vergleich,
    blatt: Blatt,
    angaben: Strangschema,
    texte: Vec<String>,
    folge: String,
}
impl Bild {
    fn neu(d: &Doc, b: &Book) -> Self {
        let schema = Schema::neu(d, b);
        Self {
            vergleich: Vergleich::neu(b.strangschema.stand.as_ref(), &schema.zeilen()),
            blatt: Blatt::neu(&schema),
            schema,
            angaben: b.strangschema.clone(),
            texte: vec![],
            folge: String::new(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    liste: bool,
    pub(super) wahl: Option<Wahl>,
    pub(super) entwurf: Vec<Vorgang>,
    pub(super) maske: Maske,
    /// Nennweite für alle Strecken des Strangs vormerken.
    alle: bool,
    /// Ohne Angabe bleibt die Zeichnung in lesbarer Größe.
    zoom: Option<f32>,
    /// Gewähltes in den Ausschnitt holen, sobald es gezeichnet ist.
    pub(super) zeige: bool,
    /// Planstand und Entwurf, zu denen das Bild gehört.
    schluessel: Option<([u64; 2], Vec<Vorgang>)>,
    pub(super) bild: Option<Arc<Bild>>,
    /// Schließen angefragt, obwohl etwas offen ist.
    verwerfen: bool,
    pub(super) fehler: String,
    /// Planstand nach dem letzten Schritt aus diesem Bereich.
    letzter: Option<[u64; 2]>,
}

pub(super) enum Tat {
    Waehlen(Wahl),
    Vormerken(Vec<Vorgang>),
    Uebernehmen,
    Verwerfen,
    /// Ohne Umweg über den Entwurf.
    Sofort(Vorgang),
    Zurueck,
    Liste(bool),
    Zoom(Option<f32>),
    Netze,
    Punkt(u32),
    Strecke(u32),
    Schliessen,
    /// Offenes verwerfen und schließen, sonst weiter bearbeiten.
    Ende(bool),
}

const OFFENE_EINGABE: &str = "Zuerst die Eingaben vormerken oder zurücksetzen.";
const OFFENE_VORSCHAU: &str = "Zuerst die Vorschau übernehmen oder verwerfen.";

fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}

impl Editor {
    /// Eingaben, die noch nicht übernommen sind.
    pub(crate) fn pending(&self) -> bool {
        self.open && (!self.entwurf.is_empty() || self.maske.geaendert())
    }
    fn aktualisiere(&mut self, d: &Doc, b: &Book, revision: [u64; 2]) {
        let gleich = |s: &([u64; 2], Vec<Vorgang>)| s.0 == revision && s.1 == self.entwurf;
        if self.schluessel.as_ref().is_some_and(gleich) {
            return;
        }
        self.schluessel = Some((revision, self.entwurf.clone()));
        self.maske.nachladen();
        self.fehler.clear();
        let mut bild = Bild::neu(d, b);
        if !self.entwurf.is_empty() {
            match Vorgang::alle(&self.entwurf, d, b) {
                Ok((neu, texte)) => {
                    let vorher = bild.schema.anzahl(Stufe::Offen);
                    bild = Bild::neu(d, &neu);
                    let nachher = bild.schema.anzahl(Stufe::Offen);
                    bild.folge = format!("Offene Punkte: bisher {vorher}, danach {nachher}");
                    bild.texte = texte;
                }
                Err(e) => self.fehler = format!("Der Entwurf passt nicht mehr zum Plan. {e}"),
            }
        }
        self.bild = Some(Arc::new(bild));
    }
}

impl Plan {
    fn strangschema_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    fn strangschema_stand(&mut self) {
        let revision = self.strangschema_revision();
        self.strangschema
            .aktualisiere(&self.doc, &self.book, revision);
    }
    pub(crate) fn strangschema_oeffnen(&mut self) {
        if self.strangschema.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        *self.strangschema = Editor {
            open: true,
            ..Default::default()
        };
        self.strangschema_stand();
    }

    /// Einmal je Bild.
    pub(crate) fn strangschema_ui(&mut self, c: &Context) {
        if !self.strangschema.open {
            return;
        }
        self.strangschema_stand();
        let id = Id::new("strangschema");
        let w = crate::bereich::breite(c, 600.);
        let h = crate::bereich::hoehe(c, id, 150., 320.);
        let stand = self.strangschema_revision();
        let e = &mut self.strangschema;
        let zurueck = !e.pending() && e.letzter == Some(stand);
        let mut taten = Vec::new();
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(w);
            inhalt(ui, c, (w, h), e, zurueck, &mut taten);
        });
        if antwort.should_close() {
            taten.push(Tat::Schliessen);
        }
        if zurueck
            && !self.entry.open
            && !c.wants_keyboard_input()
            && c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z))
        {
            taten.push(Tat::Zurueck);
        }
        for t in taten {
            if let Err(f) = self.strangschema_tat(t) {
                self.strangschema.fehler = f;
            }
        }
    }

    pub(super) fn strangschema_tat(&mut self, t: Tat) -> R<()> {
        let e = &mut self.strangschema;
        let frei = matches!(
            t,
            Tat::Vormerken(_) | Tat::Zoom(_) | Tat::Schliessen | Tat::Ende(_) | Tat::Verwerfen
        );
        if !frei && e.maske.geaendert() {
            return Err(OFFENE_EINGABE.into());
        }
        let geht_weg = matches!(
            t,
            Tat::Sofort(_) | Tat::Zurueck | Tat::Netze | Tat::Punkt(_) | Tat::Strecke(_)
        );
        if geht_weg && !e.entwurf.is_empty() {
            return Err(OFFENE_VORSCHAU.into());
        }
        e.fehler.clear();
        match t {
            Tat::Waehlen(w) => {
                e.wahl = Some(w);
                e.zeige = true;
                e.alle = false;
            }
            Tat::Vormerken(neu) => {
                let mut liste = e.entwurf.clone();
                liste.extend(neu);
                match Vorgang::alle(&liste, &self.doc, &self.book) {
                    Ok(_) => {
                        e.entwurf = liste;
                        e.maske.abschliessen();
                    }
                    Err(f) => e.maske.fehler = Some(f),
                }
            }
            Tat::Uebernehmen => {
                let liste = e.entwurf.clone();
                self.strangschema_ausfuehren(&liste)?;
                self.strangschema.entwurf.clear();
                self.strangschema.letzter = Some(self.strangschema_revision());
            }
            Tat::Verwerfen => {
                e.entwurf.clear();
                e.maske.zuruecksetzen();
                e.verwerfen = false;
            }
            Tat::Sofort(v) => {
                self.strangschema_ausfuehren(&[v])?;
                self.strangschema.letzter = Some(self.strangschema_revision());
            }
            Tat::Zurueck => {
                e.letzter = None;
                self.history(false);
            }
            Tat::Liste(an) => e.liste = an,
            Tat::Zoom(z) => e.zoom = z.map(|z| z.clamp(0.25, 3.)),
            Tat::Netze => {
                self.open_network();
                if self.network.open {
                    *self.strangschema = Editor::default();
                }
            }
            Tat::Punkt(id) => {
                self.netzpunkt_zeigen(id)?;
                *self.strangschema = Editor::default();
            }
            Tat::Strecke(id) => {
                self.netzstrecke_zeigen(id)?;
                *self.strangschema = Editor::default();
            }
            Tat::Schliessen if e.pending() => e.verwerfen = true,
            Tat::Schliessen | Tat::Ende(true) => *e = Default::default(),
            Tat::Ende(false) => e.verwerfen = false,
        }
        Ok(())
    }
}

/// Kopf, darunter Zeichnung und Spalte nebeneinander. Im schmalen Fenster
/// steht die Spalte unter der Zeichnung.
fn inhalt(
    ui: &mut Ui,
    c: &Context,
    (w, h): (f32, f32),
    e: &mut Editor,
    zurueck: bool,
    taten: &mut Vec<Tat>,
) {
    const SPALTE: f32 = 400.;
    let Some(b) = e.bild.clone() else {
        return;
    };
    let leer = b.schema.netze.is_empty();
    kopf(ui, c, e, &b, zurueck, taten);
    if e.verwerfen {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Noch nicht übernommene Angaben verwerfen?", 14.));
            if ui.add(knopf("Verwerfen und schließen", false)).clicked() {
                taten.push(Tat::Ende(true));
            }
            if ui.add(knopf("Weiter bearbeiten", true)).clicked() {
                taten.push(Tat::Ende(false));
            }
        });
    }
    if !e.entwurf.is_empty() {
        vorschau(ui, &b, e.fehler.is_empty(), taten);
    }
    if !e.fehler.is_empty() {
        ui.label(txt(e.fehler.as_str()).color(RED));
    }
    ui.separator();
    if leer {
        ui.add_space(12.);
        ui.label(bold("Noch kein Trink- oder Schmutzwassernetz", 16.));
        ui.label(txt(
            "Übergabe, Steigpunkte, Entnahmestellen und Strecken entstehen im Bereich Leitungsnetze. Das Schema folgt daraus.",
        ));
        ui.add_space(8.);
        if ui.add(knopf("Leitungsnetze öffnen", true)).clicked() {
            taten.push(Tat::Netze);
        }
        return;
    }
    if w < 860. {
        let oben = vec2(w, (h * 0.5).max(150.));
        feld(ui, oben, |ui| links(ui, oben, e, &b, taten));
        let unten = vec2(w, (h - oben.y - 12.).max(160.));
        feld(ui, unten, |ui| spalte(ui, unten.y, e, &b, taten));
    } else {
        ui.horizontal_top(|ui| {
            let platz = vec2(w - SPALTE - 32., h);
            feld(ui, platz, |ui| links(ui, platz, e, &b, taten));
            ui.add_space(12.);
            feld(ui, vec2(SPALTE, h), |ui| spalte(ui, h, e, &b, taten));
        });
    }
}
fn feld(ui: &mut Ui, groesse: Vec2, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
        ui.set_width(groesse.x);
        add(ui)
    });
}

fn kopf(ui: &mut Ui, c: &Context, e: &Editor, b: &Bild, zurueck: bool, taten: &mut Vec<Tat>) {
    let da = !b.schema.netze.is_empty();
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Strangschema"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                taten.push(Tat::Schliessen);
            }
            if da {
                let geht = !e.pending() && b.vergleich != Vergleich::Aktuell;
                let festhalten = ui
                    .add_enabled(geht, knopf("Stand festhalten", true))
                    .on_hover_text(
                        "Merkt sich den heutigen Inhalt. Ändert sich das Modell, nennt das Schema jede Abweichung.",
                    )
                    .on_disabled_hover_text(if e.pending() {
                        OFFENE_VORSCHAU
                    } else {
                        "Der festgehaltene Stand ist schon aktuell."
                    });
                if festhalten.clicked() {
                    taten.push(Tat::Sofort(Vorgang::Festhalten));
                }
            }
            if zurueck
                && ui
                    .add(knopf("Rückgängig", false))
                    .on_hover_text("Letzte Änderung aus diesem Bereich zurücknehmen (Strg+Z)")
                    .clicked()
            {
                taten.push(Tat::Zurueck);
            }
        });
    });
    if !da {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for (an, name) in [(false, "Schema"), (true, "Liste")] {
            if ui
                .selectable_label(e.liste == an, bold(name, 13.))
                .clicked()
                && e.liste != an
            {
                taten.push(Tat::Liste(an));
            }
        }
        ui.separator();
        let ton = match &b.vergleich {
            Vergleich::Ohne => SUB,
            Vergleich::Aktuell => GUT,
            Vergleich::Veraltet(_) => RED,
        };
        ui.label(bold(b.vergleich.text(), 13.).color(ton));
        ui.separator();
        let offen = b.schema.anzahl(Stufe::Offen);
        let pruefen = b.schema.anzahl(Stufe::Warnung);
        let ton = if offen + pruefen == 0 { GUT } else { WARNUNG };
        let text = format!("{offen} offen, {pruefen} zu prüfen");
        ui.label(bold(text, 13.).color(ton));
        ui.separator();
        ui.label(txt("Aus dem Leitungsnetz abgeleitet, ohne Bemessung"));
    });
}

fn vorschau(ui: &mut Ui, b: &Bild, moeglich: bool, taten: &mut Vec<Tat>) {
    Frame::new()
        .fill(SOFT)
        .stroke(Stroke::new(1_f32, EDGE))
        .corner_radius(9)
        .inner_margin(8)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold("Vorschau · noch nicht übernommen", 13.));
                if ui
                    .add_enabled(moeglich, knopf("Übernehmen", true))
                    .clicked()
                {
                    taten.push(Tat::Uebernehmen);
                }
                if ui.add(knopf("Verwerfen", false)).clicked() {
                    taten.push(Tat::Verwerfen);
                }
                let text = super::vorgang::zusammen(&b.texte);
                ui.label(txt(format!("{text}. {}", b.folge)))
                    .on_hover_text(b.texte.join("\n"));
            });
        });
}

fn links(ui: &mut Ui, platz: Vec2, e: &mut Editor, b: &Bild, taten: &mut Vec<Tat>) {
    if e.liste {
        ScrollArea::both()
            .id_salt("strangschema.liste")
            .max_height(platz.y)
            .auto_shrink([false, false])
            .show(ui, |ui| listen(ui, e, b, taten));
        return;
    }
    // Ohne Wahl bleibt die Schrift lesbar, „Einpassen“ zeigt alles.
    let g = b.blatt.groesse.max(vec2(1., 1.));
    let ganz = ((platz.x - 12.) / g.x).min((platz.y - 50.) / g.y);
    let k = e.zoom.unwrap_or(ganz.clamp(0.9, 1.25));
    ui.horizontal(|ui| {
        for (text, hilfe, z) in [
            ("–", "Verkleinern", Some(k / 1.2)),
            ("+", "Vergrößern", Some(k * 1.2)),
            ("Einpassen", "Ganzes Schema zeigen", Some(ganz)),
            ("Lesbar", "In lesbarer Größe zeigen", None),
        ] {
            if ui.button(text).on_hover_text(hilfe).clicked() {
                taten.push(Tat::Zoom(z));
            }
        }
        ui.label(txt(format!("{:.0} %", k * 100.)));
    });
    ScrollArea::both()
        .id_salt("strangschema.zeichnung")
        .max_height((platz.y - 34.).max(100.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (r, p) = ui.allocate_painter(b.blatt.groesse * k, Sense::click());
            let o = r.rect.min;
            p.rect_filled(r.rect, 0, WHITE);
            b.blatt.zeichnen(&p, o, k);
            let orte = e.wahl.map(|w| b.blatt.orte(&b.schema, w));
            for (i, feld) in orte.iter().flatten().enumerate() {
                let q = Rect::from_min_max(o + feld.min.to_vec2() * k, o + feld.max.to_vec2() * k);
                p.rect_stroke(q, 4, Stroke::new(1.6_f32, HAUPT), StrokeKind::Outside);
                if i == 0 && std::mem::take(&mut e.zeige) {
                    // Mit Umgebung, damit Strang und Beschriftung zu sehen sind.
                    ui.scroll_to_rect(q.expand2(vec2(170., 10.)), None);
                }
            }
            let leiste = b.blatt.leiste(p.clip_rect(), o, k);
            if let Some(l) = leiste {
                b.blatt.leiste_zeichnen(&p, l, o, k);
            }
            let unter = |q: Pos2| {
                let frei = !leiste.is_some_and(|l| l.contains(q));
                frei.then(|| b.blatt.treffer(((q - o) / k).to_pos2()))
                    .flatten()
            };
            if r.hover_pos().and_then(unter).is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r.hovered() {
                let d = ui.input(|i| i.zoom_delta());
                if d != 1. {
                    taten.push(Tat::Zoom(Some(k * d)));
                }
            }
            if r.clicked() {
                if let Some(w) = r.interact_pointer_pos().and_then(unter) {
                    taten.push(Tat::Waehlen(w));
                }
            }
        });
}

fn dn_text(ui: &mut Ui, m: &Mass) {
    let ton = if m.dn.is_some() { INK } else { WARNUNG };
    ui.label(txt(m.kurz()).color(ton));
}

fn listen(ui: &mut Ui, e: &Editor, b: &Bild, taten: &mut Vec<Tat>) {
    let s = &b.schema;
    let zelle = |ui: &mut Ui, w: Wahl, text: String, taten: &mut Vec<Tat>| {
        if ui.selectable_label(e.wahl == Some(w), text).clicked() {
            taten.push(Tat::Waehlen(w));
        }
    };
    let kopf = |ui: &mut Ui, namen: &[&str]| {
        for n in namen {
            ui.label(bold(*n, 12.));
        }
        ui.end_row();
    };
    ui.label(bold("Entnahmestellen", 15.));
    Grid::new("strangschema.stellen")
        .striped(true)
        .spacing(vec2(14., 5.))
        .show(ui, |ui| {
            kopf(
                ui,
                &["Entnahmestelle", "Geschoss", "Höhe", "Strang", "Nennweite"],
            );
            for p in s.stellen.iter().take(ZEILEN) {
                let name = format!("{} · {}", p.id, kurz(&p.name, 32));
                zelle(ui, Wahl::Stelle(p.id), name, taten);
                ui.label(&p.ebene);
                ui.label(elevation(p.hoehe));
                match &p.zuordnung {
                    Zuordnung::Strang(i, _) => {
                        let x = &s.straenge[*i];
                        zelle(ui, Wahl::Strang(x.anker()), x.kennzeichen.clone(), taten);
                    }
                    Zuordnung::Direkt => {
                        ui.label("ohne, direkt an der Übergabe");
                    }
                    Zuordnung::Offen(grund) => {
                        ui.label(txt(format!("offen, {grund}")).color(RED));
                    }
                }
                match p.anschluss.and_then(|id| s.leitungen.get(&id)) {
                    Some(l) => dn_text(ui, &l.mass),
                    None => {
                        ui.label(txt("ohne Leitung").color(WARNUNG));
                    }
                }
                ui.end_row();
            }
        });
    gekuerzt(ui, s.stellen.len());
    ui.add_space(12.);
    ui.label(bold("Strecken", 15.));
    Grid::new("strangschema.strecken")
        .striped(true)
        .spacing(vec2(14., 5.))
        .show(ui, |ui| {
            kopf(
                ui,
                &[
                    "Strecke",
                    "Netz",
                    "Strang",
                    "Länge",
                    "Nennweite",
                    "Zirkulation",
                    "Quelle",
                ],
            );
            for (id, l) in s.leitungen.iter().take(ZEILEN) {
                let name = format!("{id} · {} > {}", l.von, l.nach);
                zelle(ui, Wahl::Strecke(*id), name, taten);
                ui.label(&s.netze[l.netz].name);
                ui.label(l.strang.map_or("", |i| s.straenge[i].kennzeichen.as_str()));
                ui.label(format!("{} m", zahl(l.laenge, 2)));
                dn_text(ui, &l.mass);
                match &l.ruecklauf {
                    Some(m) => dn_text(ui, m),
                    None => {
                        ui.label("");
                    }
                }
                let quelle = l.mass.dn.as_ref().map(|a| a.quelle.kurz());
                ui.label(kurz(&quelle.unwrap_or_default(), 60));
                ui.end_row();
            }
        });
    gekuerzt(ui, s.leitungen.len());
}

fn spalte(ui: &mut Ui, h: f32, e: &mut Editor, b: &Bild, taten: &mut Vec<Tat>) {
    ScrollArea::vertical()
        .id_salt("strangschema.spalte")
        .max_height(h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let s = &b.schema;
            match e.wahl {
                Some(Wahl::Netz(nr)) if super::ableitung::netz_da(s, nr) => {
                    netz(ui, nr, e, b, taten);
                }
                Some(Wahl::Strang(id)) if s.teil(id).is_some() => strang(ui, id, e, b, taten),
                Some(Wahl::Strecke(id)) if s.leitungen.contains_key(&id) => {
                    strecke(ui, id, &s.leitungen[&id], e, b, taten);
                }
                Some(Wahl::Stelle(id)) if s.stellen.iter().any(|p| p.id == id) => {
                    for p in s.stellen.iter().filter(|p| p.id == id) {
                        stelle(ui, p, e, b, taten);
                    }
                }
                _ => {
                    ui.label(txt(
                        "Strang, Strecke oder Entnahmestelle in der Zeichnung oder Liste wählen.",
                    ));
                }
            }
            netzliste(ui, e, b, taten);
            abweichungen(ui, b);
            let ort = match e.wahl {
                Some(Wahl::Strang(id) | Wahl::Strecke(id) | Wahl::Stelle(id)) => Some(id),
                _ => None,
            };
            if let Some(id) = nachweis::befunde(ui, &s.meldungen, ort) {
                let strecke = s.leitungen.contains_key(&id);
                taten.push(Tat::Waehlen(if strecke {
                    Wahl::Strecke(id)
                } else {
                    Wahl::Stelle(id)
                }));
            }
            if !ueberzaehlig(s, &b.angaben).is_empty()
                && ui
                    .add_enabled(!e.pending(), knopf("Aufräumen", false))
                    .on_hover_text("Löscht Angaben zu Netzteilen, die es nicht mehr gibt.")
                    .on_disabled_hover_text(OFFENE_VORSCHAU)
                    .clicked()
            {
                taten.push(Tat::Sofort(Vorgang::Aufraeumen));
            }
        });
}

fn netzliste(ui: &mut Ui, e: &Editor, b: &Bild, taten: &mut Vec<Tat>) {
    ui.add_space(8.);
    ui.label(bold("Netze", 13.));
    for n in &b.schema.netze {
        let ton = farbe(n.medium);
        let text = txt(format!("{} · {}", n.name, n.medium.name())).color(ton);
        if n.medium == Medium::Schmutz {
            ui.label(text);
        } else {
            let w = Wahl::Netz(n.nr);
            let zeile = ui.selectable_label(e.wahl == Some(w), text);
            if zeile.on_hover_text("Medium wählen").clicked() {
                taten.push(Tat::Waehlen(w));
            }
        }
    }
}

fn abweichungen(ui: &mut Ui, b: &Bild) {
    let Vergleich::Veraltet(liste) = &b.vergleich else {
        return;
    };
    ui.add_space(8.);
    let titel = format!("Abweichungen vom festgehaltenen Stand ({})", liste.len());
    ui.label(bold(titel, 13.).color(RED));
    if let Some(k) = &b.angaben.stand {
        ui.label(txt(format!("Festgehalten zu Planindex {}", k.planindex)));
    }
    for t in liste.iter().take(20) {
        ui.label(txt(t.as_str()));
    }
    if liste.len() > 20 {
        ui.label(txt(format!("{} weitere im Bericht", liste.len() - 20)));
    }
}

fn eigenschaft(ui: &mut Ui, name: &str, wert: &str, ton: Color32) {
    ui.horizontal_wrapped(|ui| {
        ui.label(txt(name).color(SUB));
        ui.label(txt(wert).color(ton));
    });
}
fn sprung(ui: &mut Ui, tat: Tat, taten: &mut Vec<Tat>) {
    if ui
        .button("Im Leitungsnetz zeigen")
        .on_hover_text("Lage, Höhe und Verbindungen dort ändern.")
        .clicked()
    {
        taten.push(tat);
    }
}

fn netz(ui: &mut Ui, nr: u16, e: &mut Editor, b: &Bild, taten: &mut Vec<Tat>) {
    ui.label(bold(format!("Trinkwasser {nr:02}"), 16.));
    ui.label(txt(
        "Mit Angaben zum Warmwasser im Fenster Trinkwassernetz gilt das Netz ohne Wahl als warm.",
    ));
    let m = &mut e.maske;
    m.laden(&format!("netz/{nr}"), &NETZ, b.angaben.netze.get(&nr));
    let medien = MEDIEN.map(|(k, n)| (k.to_string(), n.to_string())).to_vec();
    m.zeigen(ui, &NETZ, &[("medium", medien)], &[]);
    if let Some(angabe) = m.knoepfe(ui, &NETZ) {
        taten.push(Tat::Vormerken(vec![Vorgang::Medium { netz: nr, angabe }]));
    }
}

fn strang(ui: &mut Ui, strecke: u32, e: &mut Editor, b: &Bild, taten: &mut Vec<Tat>) {
    let s = &b.schema;
    let Some((i, t)) = s.teil(strecke) else {
        return;
    };
    let x: &Strang = &s.straenge[i];
    let art = if x.fest { "" } else { " · vorläufig" };
    ui.label(bold(format!("Strang {}{art}", x.kennzeichen), 16.));
    let netz = &s.netze[x.netz];
    let wo = format!("{} · {}", netz.name, netz.medium.name());
    eigenschaft(ui, "Netz", &wo, farbe(netz.medium));
    let hoehen = format!("{} bis {}", elevation(x.unten()), elevation(x.oben()));
    eigenschaft(ui, "Höhen", &hoehen, INK);
    let anzahl = |p: &&Stelle| matches!(p.zuordnung, Zuordnung::Strang(k, _) if k == i);
    let anzahl = s.stellen.iter().filter(anzahl).count();
    eigenschaft(ui, "Entnahmestellen", &anzahl.to_string(), INK);
    if let Some(u) = x.ueber {
        eigenschaft(ui, "Hängt an Strang", &s.straenge[u].kennzeichen, INK);
    }
    sprung(ui, Tat::Strecke(strecke), taten);
    for (n, v) in x.verzuege.iter().enumerate() {
        let text = format!("Verzug {} m im Geschoss {}", zahl(v.laenge, 2), v.ebene);
        ui.label(txt(text));
        let Some(&erste) = x.teile[n + 1].strecken.first() else {
            continue;
        };
        if n + 1 != t
            && ui
                .button("Dahinter eigener Strang …")
                .on_hover_text("Ein eigenes Kennzeichen hinter dem Verzug trennt den Strang.")
                .clicked()
        {
            taten.push(Tat::Waehlen(Wahl::Strang(erste)));
        }
    }
    ui.separator();
    if t > 0 {
        ui.label(txt(format!(
            "Kennzeichen für den Teil ab Strecke {strecke}. Damit wird er ein eigener Strang."
        )));
    }
    let teil = &x.teile[t].strecken;
    let alt = teil.iter().find_map(|id| b.angaben.straenge.get(id));
    let anker = teil.first().copied().unwrap_or(strecke);
    let m = &mut e.maske;
    m.laden(&format!("strang/{anker}"), &STRANG, alt);
    m.zeigen(ui, &STRANG, &[], &[]);
    if let Some(angabe) = m.knoepfe(ui, &STRANG) {
        taten.push(Tat::Vormerken(vec![Vorgang::Kennzeichen {
            strecke: anker,
            angabe,
        }]));
    }
}

fn strecke(ui: &mut Ui, id: u32, l: &Leitung, e: &mut Editor, b: &Bild, taten: &mut Vec<Tat>) {
    let s = &b.schema;
    ui.label(bold(format!("Strecke {id}"), 16.));
    let wo = format!("{} · {} > {}", s.netze[l.netz].name, l.von, l.nach);
    eigenschaft(ui, "Netz", &wo, INK);
    if let Some(i) = l.strang {
        eigenschaft(ui, "Strang", &s.straenge[i].kennzeichen, INK);
    }
    eigenschaft(ui, "Länge", &format!("{} m", zahl(l.laenge, 2)), INK);
    let ton = |m: &Mass| if m.dn.is_some() { INK } else { WARNUNG };
    eigenschaft(ui, "Leitung", &l.mass.text(), ton(&l.mass));
    if let Some(m) = &l.ruecklauf {
        eigenschaft(ui, "Zirkulation", &m.text(), ton(m));
    }
    let gezeichnet = format!("{} mm, kein Beleg für die Nennweite", zahl(l.gezeichnet, 0));
    eigenschaft(ui, "Im Leitungsnetz gezeichnet", &gezeichnet, INK);
    sprung(ui, Tat::Strecke(id), taten);
    ui.separator();
    let m = &mut e.maske;
    m.laden(
        &format!("strecke/{id}"),
        &STRECKE,
        b.angaben.strecken.get(&id),
    );
    m.zeigen(ui, &STRECKE, &[], &[]);
    let strang = l.strang.map(|i| &s.straenge[i]);
    if let Some(x) = strang {
        let text = format!("Für alle Strecken von Strang {}", x.kennzeichen);
        ui.checkbox(&mut e.alle, text)
            .on_hover_text("Ersetzt auch schon eingetragene Nennweiten. Verzüge gehören dazu.");
    }
    if let Some(angabe) = m.knoepfe(ui, &STRECKE) {
        let ids = match strang.filter(|_| e.alle) {
            Some(x) => x.strecken(),
            None => vec![id],
        };
        let eine = |strecke: u32| {
            let mut angabe = angabe.clone();
            // Ohne Zirkulation gibt es dort keine Nennweite für sie.
            if strecke != id && s.leitungen[&strecke].ruecklauf.is_none() {
                angabe.angaben.remove("dn_rueck");
            }
            Vorgang::Nennweite { strecke, angabe }
        };
        taten.push(Tat::Vormerken(ids.into_iter().map(eine).collect()));
    }
}

fn stelle(ui: &mut Ui, p: &Stelle, e: &Editor, b: &Bild, taten: &mut Vec<Tat>) {
    let s = &b.schema;
    ui.label(bold(format!("Entnahmestelle {} · {}", p.id, p.name), 16.));
    let raum = p.raum.as_deref().unwrap_or("Raum offen");
    eigenschaft(ui, "Geschoss", &format!("{} · {raum}", p.ebene), INK);
    eigenschaft(ui, "Höhe", &elevation(p.hoehe), INK);
    let ton = match p.zuordnung {
        Zuordnung::Offen(_) => RED,
        _ => INK,
    };
    eigenschaft(ui, "Zuordnung", &s.ziel(&p.zuordnung), ton);
    let wert = p.wert.as_deref().unwrap_or("offen");
    let ton = if p.wert.is_some() { INK } else { WARNUNG };
    let schmutz = s.netze[p.netz].medium == Medium::Schmutz;
    let name = if schmutz {
        "Anschlusswert"
    } else {
        "Durchfluss"
    };
    eigenschaft(ui, name, wert, ton);
    sprung(ui, Tat::Punkt(p.id), taten);
    let Some((id, l)) = p.anschluss.and_then(|id| Some((id, s.leitungen.get(&id)?))) else {
        return;
    };
    eigenschaft(ui, "Anschlussleitung", &l.mass.text(), INK);
    let w = Wahl::Strecke(id);
    if e.wahl != Some(w) && ui.button("Nennweite der Anschlussleitung …").clicked() {
        taten.push(Tat::Waehlen(w));
    }
}
