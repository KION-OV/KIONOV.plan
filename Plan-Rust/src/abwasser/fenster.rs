//! Fenster „Schmutzwasser“. Eingaben gehen als [`Vorgang`] in einen Entwurf.
//! Erst „Übernehmen“ schreibt ihn als einen zurücknehmbaren Schritt in den
//! Plan. Bis dahin zeigen Tabellen und Grundriss die Vorschau.
use super::auswertung::titel;
use super::vorgang::gegenueber;
use super::*;
use crate::app::{bold, txt, Plan, EDGE, GUT, HAUPT, INK, RED, SOFT, WARNUNG, WHITE};
use crate::trinkwasser::block::Stufe;
use crate::trinkwasser::inhalt::{gekuerzt, kopf, kurz, rechts, wert, ZEILEN};
use crate::trinkwasser::maske::{Eintrag, Maske};
use crate::trinkwasser::nachweis;
use crate::trinkwasser::zahl;
use eframe::egui::*;
use std::sync::Arc;

/// Alles, was Fenster und Grundriss zeigen. Mit Entwurf ist das die Vorschau.
pub(super) struct Bild {
    pub straenge: Vec<Auswertung>,
    pub angaben: Abwasser,
    pub texte: Vec<String>,
    pub folgen: Vec<String>,
}
impl Bild {
    /// Gewählter Strang, sonst der erste.
    pub fn strang(&self, nr: Option<u16>) -> Option<&Auswertung> {
        self.straenge
            .iter()
            .find(|a| Some(a.netz.strang) == nr)
            .or(self.straenge.first())
    }
}

/// Wovon das Bild abhängt.
struct Schluessel {
    revision: [u64; 2],
    angaben: Abwasser,
    entwurf: Vec<Vorgang>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Reiter {
    #[default]
    Strecken,
    Gegenstaende,
    Vorgaben,
    Hoehen, // SAN-05
}
impl Reiter {
    const ALLE: [(Self, &'static str); 4] = [
        (Self::Strecken, "Strecken"),
        (Self::Gegenstaende, "Gegenstände"),
        (Self::Vorgaben, "Vorgaben"),
        (Self::Hoehen, "Höhen"),
    ];
}

#[derive(Default)]
pub(crate) struct Fenster {
    pub offen: bool,
    pub(super) reiter: Reiter,
    pub(super) strang: Option<u16>,
    pub(super) strecke: Option<u32>,
    /// Gegenstand, dessen Fließweg der Grundriss zeigt.
    pub(super) gegenstand: Option<u32>,
    pub(super) entwurf: Vec<Vorgang>,
    pub(super) maske: Maske,
    schluessel: Option<Schluessel>,
    pub(super) bild: Option<Arc<Bild>>,
    pub(super) fehler: Option<String>,
    /// War im vorigen Bild ein Eingabefeld aktiv?
    fokus: bool,
}

pub(super) enum Tat {
    Vormerken(Vorgang),
    Uebernehmen,
    Verwerfen,
    Reiter(Reiter),
    Strang(u16),
    Strecke(u32),
    Gegenstand(u32),
    /// Bereich Leitungsnetze öffnen, mit Punkt gleich dort.
    Netz(Option<u32>),
}

impl Fenster {
    /// Noch nicht übernommene Änderungen?
    pub(crate) fn pending(&self) -> bool {
        !self.entwurf.is_empty() || self.maske.geaendert()
    }
    fn aktualisiere(&mut self, doc: &Doc, book: &Book, revision: [u64; 2]) {
        let gleich = self.schluessel.as_ref().is_some_and(|s| {
            s.revision == revision && s.angaben == book.abwasser && s.entwurf == self.entwurf
        });
        if gleich {
            return;
        }
        self.schluessel = Some(Schluessel {
            revision,
            angaben: book.abwasser.clone(),
            entwurf: self.entwurf.clone(),
        });
        self.maske.nachladen();
        self.fehler = None;
        let bisher = auswerten(doc, book);
        let mut bild = None;
        if !self.entwurf.is_empty() {
            match Vorgang::alle(&self.entwurf, doc, book) {
                Ok((neu, texte)) => {
                    let straenge = auswerten(doc, &neu);
                    bild = Some(Bild {
                        folgen: gegenueber(&bisher, &straenge),
                        straenge,
                        angaben: neu.abwasser,
                        texte,
                    });
                }
                Err(e) => {
                    self.fehler = Some(format!("Der Entwurf passt nicht mehr zum Plan. {e}"));
                }
            }
        }
        self.bild = Some(Arc::new(bild.unwrap_or_else(|| Bild {
            straenge: bisher,
            angaben: book.abwasser.clone(),
            texte: vec![],
            folgen: vec![],
        })));
    }
}

const OFFENE_EINGABE: &str = "Zuerst die Eingaben vormerken oder zurücksetzen.";

impl Plan {
    fn abwasser_stand(&mut self) {
        let revision = [self.revision.epoch(), self.revision.current()];
        self.abwasser.aktualisiere(&self.doc, &self.book, revision);
    }
    pub(crate) fn abwasser_oeffnen(&mut self) {
        self.abwasser.offen = true;
        self.abwasser_stand();
    }
    /// Geprüfte Vorgänge in den Entwurf legen und das Fenster zeigen. Der
    /// Plan bleibt unverändert.
    pub(crate) fn abwasser_vormerken(&mut self, neu: Vec<Vorgang>) -> R<()> {
        if self.proposal.is_some() {
            return Err("Zuerst die Planvorschau abschließen.".into());
        }
        let mut liste = self.abwasser.entwurf.clone();
        liste.extend(neu);
        Vorgang::alle(&liste, &self.doc, &self.book)?;
        self.abwasser.entwurf = liste;
        self.abwasser_oeffnen();
        Ok(())
    }

    /// Einmal je Bild. Ein Arbeitsbereich verdeckt den Grundriss, solange
    /// ruht das Fenster.
    pub(crate) fn abwasser_fenster(&mut self, c: &Context) {
        if !self.abwasser.offen || crate::bereich::offen(c) {
            return;
        }
        self.abwasser_stand();
        let feld = crate::bereich::feld(c);
        let breite = (feld.width() - 56.).clamp(300., 690.);
        let mut taten = Vec::new();
        let mut offen = true;
        let f = &mut self.abwasser;
        let antwort = Window::new("Schmutzwasser")
            .id(Id::new("schmutzwasser"))
            .open(&mut offen)
            .default_pos(pos2(feld.right() - breite - 28., feld.top() + 8.))
            .default_width(breite)
            .max_width(breite)
            .constrain_to(feld)
            .resizable([true, false])
            .collapsible(false)
            .show(c, |ui| rahmen(ui, f, feld.height(), &mut taten));
        // Esc gilt zuerst dem Eingabefeld und offenen Listen.
        let hier = antwort.is_some_and(|a| {
            c.input(|i| i.pointer.hover_pos())
                .is_some_and(|q| a.response.rect.contains(q))
        });
        if hier
            && !f.fokus
            && !c.memory(|m| m.any_popup_open())
            && c.input(|i| i.key_pressed(Key::Escape))
        {
            offen = false;
        }
        f.fokus = c.memory(|m| m.focused().is_some());
        if !offen {
            if f.maske.geaendert() {
                f.maske.fehler = Some(OFFENE_EINGABE.into());
            } else {
                f.offen = false;
                if !f.entwurf.is_empty() {
                    self.note(
                        "Die Vorschau zum Schmutzwasser bleibt vorgemerkt und ist noch nicht übernommen.",
                        false,
                    );
                }
            }
        }
        for t in taten {
            self.abwasser_tat(t);
        }
    }

    pub(super) fn abwasser_tat(&mut self, t: Tat) {
        let f = &mut self.abwasser;
        if !matches!(t, Tat::Vormerken(_)) && f.maske.geaendert() {
            f.maske.fehler = Some(OFFENE_EINGABE.into());
            return;
        }
        match t {
            Tat::Vormerken(v) => match self.abwasser_vormerken(vec![v]) {
                Ok(()) => self.abwasser.maske.abschliessen(),
                Err(e) => self.abwasser.maske.fehler = Some(e),
            },
            Tat::Uebernehmen => {
                let liste = f.entwurf.clone();
                match self.abwasser_ausfuehren(&liste) {
                    Ok(_) => self.abwasser.entwurf.clear(),
                    Err(e) => self.note(e, true),
                }
            }
            Tat::Verwerfen => f.entwurf.clear(),
            Tat::Reiter(r) => f.reiter = r,
            Tat::Strang(nr) => {
                f.strang = Some(nr);
                f.strecke = None;
                f.gegenstand = None;
            }
            Tat::Strecke(id) => {
                f.strecke = Some(id);
                f.gegenstand = None;
            }
            Tat::Gegenstand(id) => {
                f.gegenstand = Some(id);
                f.strecke = None;
            }
            Tat::Netz(punkt) => {
                let ergebnis = match punkt {
                    Some(id) => self.netzpunkt_zeigen(id),
                    None => {
                        self.open_network();
                        Ok(())
                    }
                };
                match ergebnis {
                    Ok(()) => self.abwasser.offen = false,
                    Err(e) => self.note(e, true),
                }
            }
        }
    }
}

/// Stand des Strangs in Worten. Die Farbe wiederholt ihn nur.
fn urteil(a: &Auswertung) -> (String, Color32) {
    match (a.anzahl(Stufe::Offen), a.anzahl(Stufe::Warnung)) {
        (0, 0) => ("Vorbemessung ohne Befund".into(), GUT),
        (0, n) => (format!("{n} zu prüfen"), RED),
        (o, 0) => (format!("ungeklärt · {o} offen"), WARNUNG),
        (o, n) => (format!("ungeklärt · {o} offen, {n} zu prüfen"), WARNUNG),
    }
}

fn vorschau(ui: &mut Ui, b: &Bild, moeglich: bool, taten: &mut Vec<Tat>) {
    Frame::new()
        .fill(SOFT)
        .stroke(Stroke::new(1_f32, EDGE))
        .corner_radius(6)
        .inner_margin(8)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold("Vorschau · noch nicht übernommen", 13.));
                let knopf = Button::new(RichText::new("Übernehmen").color(WHITE)).fill(HAUPT);
                if ui.add_enabled(moeglich, knopf).clicked() {
                    taten.push(Tat::Uebernehmen);
                }
                if ui.button("Verwerfen").clicked() {
                    taten.push(Tat::Verwerfen);
                }
            });
            let text = b.texte.join(" · ");
            ui.label(txt(kurz(&text, 160)))
                .on_hover_text(b.texte.join("\n"));
            for t in b.folgen.iter().take(3) {
                ui.label(txt(t));
            }
        });
    ui.add_space(4.);
}

fn rahmen(ui: &mut Ui, f: &mut Fenster, hoehe: f32, taten: &mut Vec<Tat>) {
    if let Some(e) = &f.fehler {
        ui.label(txt(e).color(RED));
    }
    let Some(b) = f.bild.clone() else {
        return;
    };
    if !f.entwurf.is_empty() {
        vorschau(ui, &b, f.fehler.is_none(), taten);
    }
    let Some(a) = b.strang(f.strang) else {
        ui.label(bold("Noch kein Abwassernetz", 15.));
        ui.label(txt(
            "Kanalanschluss, Gegenstände, Falleitungen und Strecken entstehen im Bereich Leitungsnetze im Gewerk Abwasser.",
        ));
        if ui.button("Leitungsnetze öffnen").clicked() {
            taten.push(Tat::Netz(None));
        }
        return;
    };
    ui.horizontal_wrapped(|ui| {
        if b.straenge.len() > 1 {
            ComboBox::from_id_salt("abwasser.strang")
                .selected_text(&a.netz.name)
                .show_ui(ui, |ui| {
                    for s in &b.straenge {
                        let an = s.netz.strang == a.netz.strang;
                        if ui.selectable_label(an, &s.netz.name).clicked() && !an {
                            taten.push(Tat::Strang(s.netz.strang));
                        }
                    }
                });
        } else {
            ui.label(bold(&a.netz.name, 14.));
        }
        let (text, farbe) = urteil(a);
        ui.label(bold(text, 12.5).color(farbe));
    });
    ui.horizontal_wrapped(|ui| {
        for (r, name) in Reiter::ALLE {
            if ui.selectable_label(f.reiter == r, name).clicked() && f.reiter != r {
                taten.push(Tat::Reiter(r));
            }
        }
    });
    ui.separator();
    let kopf = ui.cursor().top() - ui.min_rect().top();
    let fuss = if f.maske.fehler.is_some() { 86. } else { 46. };
    let leer = Strang::default();
    let s = b.angaben.straenge.get(&a.netz.strang).unwrap_or(&leer);
    ScrollArea::both()
        .id_salt(("abwasser.inhalt", f.reiter as u8))
        .max_height((hoehe - kopf - fuss - 76.).clamp(110., 600.))
        .auto_shrink([false, true])
        .show(ui, |ui| match f.reiter {
            Reiter::Strecken => {
                strecken(ui, f, a, s, taten);
                nachweise(ui, f, a, taten);
                strecke(ui, f, a, s, taten);
            }
            Reiter::Gegenstaende => {
                gegenstaende(ui, f, a, s, taten);
                gegenstand(ui, f, a, s, taten);
            }
            Reiter::Vorgaben => {
                let nr = a.netz.strang;
                let m = &mut f.maske;
                m.laden(&format!("vorgaben/{nr}"), &VORGABEN, Some(&s.vorgaben));
                ui.label(txt(
                    "Durchmesser, Füllungsgrad und zulässiger Abfluss gelten überall, wo an der Strecke nichts anderes steht. Die Abflusskennzahl gilt mit Anschlusswerten in l/s.",
                ));
                m.zeigen(ui, &VORGABEN, &[("lueftung", arten(false))], &[]);
            }
            Reiter::Hoehen => {
                schnitt::hoehen(ui, f, a, s, taten);
                nachweise(ui, f, a, taten);
            }
        });
    let strang = a.netz.strang;
    let strecke = f.strecke.filter(|id| a.netz.strecken.contains_key(id));
    let punkt = f
        .gegenstand
        .filter(|id| a.netz.entnahmen().any(|(p, _)| p == *id));
    let vorgang = match (f.reiter, strecke, punkt) {
        (Reiter::Vorgaben, _, _) => {
            ui.separator();
            let neu = f.maske.knoepfe(ui, &VORGABEN);
            neu.map(|angabe| Vorgang::Vorgaben { strang, angabe })
        }
        (Reiter::Hoehen, _, _) => {
            ui.separator();
            let neu = f.maske.knoepfe(ui, &HOEHEN);
            neu.map(|angabe| Vorgang::Hoehen { strang, angabe })
        }
        (Reiter::Strecken, Some(strecke), _) => {
            ui.separator();
            let neu = f.maske.knoepfe(ui, &STRECKE);
            neu.map(|angabe| Vorgang::Strecke {
                strang,
                strecke,
                angabe,
            })
        }
        (Reiter::Gegenstaende, _, Some(gegenstand)) => {
            ui.separator();
            let neu = f.maske.knoepfe(ui, &GEGENSTAND);
            neu.map(|angabe| Vorgang::Gegenstand {
                strang,
                gegenstand,
                angabe,
            })
        }
        _ => None,
    };
    if let Some(v) = vorgang {
        taten.push(Tat::Vormerken(v));
    }
}

fn arten(strecke: bool) -> Vec<Eintrag> {
    LUEFTUNG
        .iter()
        .chain([BELUEFTET].iter().filter(|_| strecke))
        .map(|(k, n)| (k.to_string(), n.to_string()))
        .collect()
}

fn strecken(ui: &mut Ui, f: &Fenster, a: &Auswertung, s: &Strang, taten: &mut Vec<Tat>) {
    ui.label(bold("Strecken in Fließrichtung", 13.));
    Grid::new("abwasser.strecken")
        .striped(true)
        .min_col_width(20.)
        .spacing(vec2(9., 4.))
        .show(ui, |ui| {
            kopf(
                ui,
                &["Strecke", "Lage"],
                &[
                    ("ΣDU l/s", 56.),
                    ("Abfluss l/s", 72.),
                    ("Innen mm", 62.),
                    ("Gefälle %", 64.),
                    ("Füllung h/d", 74.),
                    ("m/s", 40.),
                ],
            );
            for id in a.netz.strecken.keys().take(ZEILEN) {
                let l = a.leitungen.get(id);
                let name = match l {
                    Some(l) => format!("{id} · {} > {}", l.von, l.nach),
                    None => format!("{id}"),
                };
                if ui.selectable_label(f.strecke == Some(*id), name).clicked() {
                    taten.push(Tat::Strecke(*id));
                }
                ui.label(match l {
                    None => "ungeklärt",
                    Some(l) if !l.fuehrt && a.lueftungsende(l.von) => "Lüftung",
                    Some(l) if !l.fuehrt => "ohne Zufluss",
                    Some(l) if l.lotrecht => "Falleitung",
                    Some(_) => "liegend",
                });
                let liegt = l.is_some_and(|l| l.fuehrt && !l.lotrecht);
                let fuehrt = l.is_some_and(|l| l.fuehrt);
                // Wo es den Wert nicht gibt, bleibt die Zelle leer.
                let mut zelle = |gibt: bool, breite: f32, v: Option<f64>, stellen: usize| {
                    if gibt {
                        wert(ui, breite, v, stellen);
                    } else {
                        rechts(ui, breite, "", INK, false);
                    }
                };
                zelle(fuehrt, 56., a.wert(&format!("abfluss_{id}.summe")), 2);
                zelle(fuehrt, 72., a.wert(&format!("abfluss_{id}.abfluss")), 2);
                zelle(fuehrt, 62., s.wert(*id, "innen"), 1);
                zelle(liegt, 64., a.wert(&format!("gefaelle_{id}.gefaelle")), 2);
                let grad = a.wert(&format!("fuellung_{id}.fuellungsgrad"));
                zelle(liegt, 74., grad, 2);
                let v = a.wert(&format!("fuellung_{id}.geschwindigkeit"));
                zelle(liegt, 40., v, 2);
                ui.end_row();
            }
        });
    gekuerzt(ui, a.netz.strecken.len());
}

fn nachweise(ui: &mut Ui, f: &Fenster, a: &Auswertung, taten: &mut Vec<Tat>) {
    if let Some(id) = nachweis::befunde(ui, &a.meldungen, f.strecke.or(f.gegenstand)) {
        if a.netz.strecken.contains_key(&id) {
            taten.push(Tat::Strecke(id));
        } else {
            taten.push(Tat::Gegenstand(id));
        }
    }
    if let Some(s) = &a.stand {
        CollapsingHeader::new("Rechenweg")
            .id_salt("abwasser.rechenweg")
            .show(ui, |ui| nachweis::rechenweg(ui, s, "abwasser", &titel));
    }
}

fn strecke(ui: &mut Ui, f: &mut Fenster, a: &Auswertung, s: &Strang, taten: &mut Vec<Tat>) {
    ui.separator();
    let Some((id, l)) = f
        .strecke
        .and_then(|id| a.netz.strecken.get(&id).map(|l| (id, l)))
    else {
        ui.label(txt(
            "Eine Strecke wählen, um Innendurchmesser, zulässigen Abfluss und Lüftung einzugeben.",
        ));
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(bold(format!("Strecke {id}"), 14.));
        ui.label(txt(format!(
            "{} m · im Leitungsnetz mit {} mm gezeichnet",
            zahl(l.laenge, 2),
            zahl(l.nennmass, 0)
        )));
        netzsprung(ui, l.nach, taten);
    });
    let m = &mut f.maske;
    let ziel = format!("strecke/{}/{id}", a.netz.strang);
    m.laden(&ziel, &STRECKE, s.strecken.get(&id));
    ui.label(txt(
        "Offene Felder übernehmen die Vorgabe des ganzen Strangs.",
    ));
    let lage = LAGE.map(|(k, n)| (k.to_string(), n.to_string())).to_vec();
    let auswahl = [("lueftung", arten(true)), ("lage", lage)];
    m.zeigen(ui, &STRECKE, &auswahl, &[]);
}
fn netzsprung(ui: &mut Ui, punkt: u32, taten: &mut Vec<Tat>) {
    if ui
        .button("Im Leitungsnetz zeigen")
        .on_hover_text("Lage, Höhe und Verbindungen dort ändern.")
        .clicked()
    {
        taten.push(Tat::Netz(Some(punkt)));
    }
}

fn gegenstaende(ui: &mut Ui, f: &Fenster, a: &Auswertung, s: &Strang, taten: &mut Vec<Tat>) {
    ui.label(bold("Entwässerungsgegenstände", 13.));
    Grid::new("abwasser.gegenstaende")
        .striped(true)
        .min_col_width(20.)
        .spacing(vec2(9., 4.))
        .show(ui, |ui| {
            kopf(
                ui,
                &["Gegenstand", "Ebene"],
                &[("DU l/s", 54.), ("Dauer l/s", 64.), ("Unbelüftet m", 88.)],
            );
            for (id, p) in a.netz.entnahmen().take(ZEILEN) {
                let name = format!("{id} · {}", kurz(&p.name, 28));
                if ui
                    .selectable_label(f.gegenstand == Some(id), name)
                    .clicked()
                {
                    taten.push(Tat::Gegenstand(id));
                }
                ui.label(&p.ebene);
                let b = s.gegenstaende.get(&id);
                wert(ui, 54., b.and_then(|b| b.wert("du")), 2);
                // Ohne Dauerabfluss gibt es keinen, das ist nichts Offenes.
                match b.and_then(|b| b.wert("dauer")) {
                    Some(v) => wert(ui, 64., Some(v), 2),
                    None => rechts(ui, 64., "", INK, false),
                }
                match a.wert(&format!("unbelueftet_{id}.laenge")) {
                    Some(v) => wert(ui, 88., Some(v), 2),
                    None => rechts(ui, 88., "belüftet", INK, false),
                }
                ui.end_row();
            }
        });
    gekuerzt(ui, a.netz.entnahmen().count());
}

fn gegenstand(ui: &mut Ui, f: &mut Fenster, a: &Auswertung, s: &Strang, taten: &mut Vec<Tat>) {
    ui.separator();
    let gewaehlt = f
        .gegenstand
        .and_then(|id| a.netz.entnahmen().find(|(p, _)| *p == id));
    let Some((id, p)) = gewaehlt else {
        ui.label(txt(
            "Einen Gegenstand wählen, um den Anschlusswert mit Quelle einzugeben.",
        ));
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(bold(
            format!("Gegenstand {id} · {}", kurz(&p.name, 40)),
            14.,
        ));
        netzsprung(ui, id, taten);
    });
    if !a.ordnung.gesperrt() {
        let weg: Vec<String> = a.fliessweg(id).iter().map(|s| s.to_string()).collect();
        ui.label(txt(format!("Fließweg über Strecken {}", weg.join(" > "))));
    }
    let m = &mut f.maske;
    let ziel = format!("gegenstand/{}/{id}", a.netz.strang);
    m.laden(&ziel, &GEGENSTAND, s.gegenstaende.get(&id));
    m.zeigen(ui, &GEGENSTAND, &[], &[]);
}
