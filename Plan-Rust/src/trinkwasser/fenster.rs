//! Fenster „Trinkwassernetz“. Eingaben gehen als [`Vorgang`] in einen
//! Entwurf. Erst „Übernehmen“ schreibt ihn als einen zurücknehmbaren Schritt
//! in den Plan. Bis dahin zeigen Tabellen und Grundriss die Vorschau.
use super::ergebnis::{ergebnis, urteil, vorschau};
use super::felder::Felder;
use super::vorgang::gegenueber;
use super::{editor, inhalt, *};
use crate::app::{bold, txt, Plan, RED};
use eframe::egui::*;
use std::sync::Arc;

/// Alles, was Fenster und Grundriss zeigen. Mit Entwurf ist das die Vorschau.
pub(super) struct Bild {
    pub straenge: Vec<Auswertung>,
    pub kennwerte: Kennwerte,
    /// Änderungen des Entwurfs und deren Folgen je Strang.
    pub texte: Vec<String>,
    pub folgen: Vec<String>,
    /// Offene Punkte zwischen Möblierung und Entnahmestellen.
    pub meldungen: Vec<String>,
    /// Sanitärobjekte: Kennung, Bezeichnung, Geschoss.
    pub objekte: Vec<(String, String, usize)>,
}
impl Bild {
    fn neu(book: &Book, straenge: Vec<Auswertung>) -> Self {
        let netze: BTreeMap<u16, Netz> = straenge
            .iter()
            .map(|a| (a.netz.strang, a.netz.clone()))
            .collect();
        Self {
            straenge,
            kennwerte: book.trinkwasser.clone(),
            texte: vec![],
            folgen: vec![],
            meldungen: objekte::meldungen(book, &netze),
            objekte: crate::moebel::sanitaerobjekte(book)
                .into_iter()
                .enumerate()
                .map(|(i, o)| {
                    let name = format!("{} {} · {}", o.art, i + 1, book.level_name(o.ix));
                    (o.id, name, o.ix)
                })
                .collect(),
        }
    }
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
    kennwerte: Kennwerte,
    entwurf: Vec<Vorgang>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Reiter {
    #[default]
    Ergebnis,
    Strecken,
    Entnahmen,
    Rohre,
    Versorgung,
}
impl Reiter {
    const ALLE: [(Self, &'static str); 5] = [
        (Self::Ergebnis, "Ergebnis"),
        (Self::Strecken, "Teilstrecken"),
        (Self::Entnahmen, "Entnahmestellen"),
        (Self::Rohre, "Rohre"),
        (Self::Versorgung, "Versorgung"),
    ];
}

#[derive(Default)]
pub(crate) struct Fenster {
    pub offen: bool,
    pub(super) reiter: Reiter,
    pub(super) strang: Option<u16>,
    /// Entnahmestelle, deren Weg der Grundriss zeigt. Ohne Wahl ist es die
    /// ungünstigste.
    pub(super) entnahme: Option<u32>,
    pub(super) strecke: Option<u32>,
    pub(super) rohr: Option<String>,
    pub(super) entwurf: Vec<Vorgang>,
    pub(super) felder: Felder,
    schluessel: Option<Schluessel>,
    pub(super) bild: Option<Arc<Bild>>,
    pub(super) fehler: Option<String>,
    /// War im vorigen Bild ein Eingabefeld aktiv?
    fokus: bool,
}

pub(super) enum Tat {
    Vormerken(Vec<Vorgang>),
    Zuruecksetzen,
    Uebernehmen,
    Verwerfen,
    Reiter(Reiter),
    Strang(u16),
    /// Ohne Punkt gilt wieder die ungünstigste Entnahmestelle.
    Entnahme(Option<u32>),
    Strecke(u32),
    Rohr(Option<String>),
    Geschoss(usize),
    /// Bereich Leitungsnetze öffnen, mit Punkt gleich dort.
    Netz(Option<u32>),
}

impl Fenster {
    /// Noch nicht übernommene Änderungen?
    pub(crate) fn pending(&self) -> bool {
        !self.entwurf.is_empty() || self.felder.geaendert()
    }

    /// Entnahmestelle, deren Weg hervorgehoben wird. Bei Ringen, fehlendem
    /// Zulauf oder mehreren Übergaben gibt es keinen eindeutigen Weg.
    pub(super) fn ziel(&self, a: &Auswertung) -> Option<u32> {
        if a.ordnung.gesperrt() {
            return None;
        }
        self.entnahme
            .filter(|id| a.netz.entnahmen().any(|(n, _)| n == *id))
            .or_else(|| a.unguenstigste().map(|z| z.punkt))
    }

    /// Bild nur bei geändertem Plan, Eingaben oder Entwurf neu rechnen.
    fn aktualisiere(&mut self, doc: &Doc, book: &Book, revision: [u64; 2]) {
        let gleich = self.schluessel.as_ref().is_some_and(|s| {
            s.revision == revision && s.kennwerte == book.trinkwasser && s.entwurf == self.entwurf
        });
        if gleich {
            return;
        }
        self.schluessel = Some(Schluessel {
            revision,
            kennwerte: book.trinkwasser.clone(),
            entwurf: self.entwurf.clone(),
        });
        self.felder.nachladen();
        self.fehler = None;
        let bisher = auswerten(doc, book);
        let mut bild = None;
        if !self.entwurf.is_empty() {
            match Vorgang::alle(&self.entwurf, doc, book) {
                Ok((neu, texte)) => {
                    let nachher = auswerten(doc, &neu);
                    let folgen = gegenueber(&bisher, &nachher);
                    let mut b = Bild::neu(&neu, nachher);
                    b.texte = texte;
                    b.folgen = folgen;
                    bild = Some(b);
                }
                Err(e) => {
                    self.fehler = Some(format!("Der Entwurf passt nicht mehr zum Plan. {e}"));
                }
            }
        }
        self.bild = Some(Arc::new(bild.unwrap_or_else(|| Bild::neu(book, bisher))));
    }
}

impl Plan {
    fn trinkwasser_stand(&mut self) {
        let revision = [self.revision.epoch(), self.revision.current()];
        self.trinkwasser
            .aktualisiere(&self.doc, &self.book, revision);
    }
    pub(crate) fn trinkwasser_oeffnen(&mut self) {
        self.trinkwasser.offen = true;
        self.trinkwasser_stand();
    }

    /// Geprüfte Vorgänge in den Entwurf legen und das Fenster zeigen. Der
    /// Plan bleibt unverändert.
    pub(crate) fn trinkwasser_vormerken(&mut self, neu: Vec<Vorgang>) -> R<()> {
        if self.proposal.is_some() {
            return Err("Zuerst die Planvorschau abschließen.".into());
        }
        let mut liste = self.trinkwasser.entwurf.clone();
        liste.extend(neu);
        Vorgang::alle(&liste, &self.doc, &self.book)?;
        self.trinkwasser.entwurf = liste;
        self.trinkwasser_oeffnen();
        Ok(())
    }
    /// Entwurf als einen Schritt übernehmen. Scheitert das, bleibt er stehen.
    pub(super) fn trinkwasser_uebernehmen(&mut self) -> R<()> {
        let liste = self.trinkwasser.entwurf.clone();
        self.trinkwasser_ausfuehren(&liste)?;
        self.trinkwasser.entwurf.clear();
        Ok(())
    }

    /// Einmal je Bild. Ein Arbeitsbereich verdeckt den Grundriss, solange
    /// ruht das Fenster.
    pub(crate) fn trinkwasser_fenster(&mut self, c: &Context) {
        if !self.trinkwasser.offen || crate::bereich::offen(c) {
            return;
        }
        self.trinkwasser_stand();
        let feld = crate::bereich::feld(c);
        let breite = (feld.width() - 56.).clamp(300., 690.);
        let ix = self.book.index();
        let mut taten = Vec::new();
        let mut offen = true;
        let f = &mut self.trinkwasser;
        let antwort = Window::new("Trinkwassernetz")
            .id(Id::new("trinkwassernetz"))
            .open(&mut offen)
            .default_pos(pos2(feld.right() - breite - 28., feld.top() + 8.))
            .default_width(breite)
            .max_width(breite)
            .constrain_to(feld)
            .resizable([true, false])
            .collapsible(false)
            .show(c, |ui| rahmen(ui, f, ix, feld.height(), &mut taten));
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
            if f.felder.geaendert() {
                f.felder.fehler = Some(OFFENE_EINGABE.into());
            } else {
                f.offen = false;
                if !f.entwurf.is_empty() {
                    self.note(
                        "Die Trinkwasser-Vorschau bleibt vorgemerkt und ist noch nicht übernommen.",
                        false,
                    );
                }
            }
        }
        for t in taten {
            self.trinkwasser_tat(t);
        }
    }

    pub(super) fn trinkwasser_tat(&mut self, t: Tat) {
        let f = &mut self.trinkwasser;
        let wechsel = !matches!(t, Tat::Vormerken(_) | Tat::Zuruecksetzen | Tat::Geschoss(_));
        if wechsel && f.felder.geaendert() {
            f.felder.fehler = Some(OFFENE_EINGABE.into());
            return;
        }
        match t {
            Tat::Vormerken(liste) => match self.trinkwasser_vormerken(liste.clone()) {
                Ok(()) => {
                    let f = &mut self.trinkwasser;
                    f.felder.abschliessen(&liste);
                    match liste.last() {
                        Some(Vorgang::Rohr { kennung, .. }) => f.rohr = Some(kennung.clone()),
                        Some(Vorgang::RohrEntfernen { .. }) => f.rohr = None,
                        _ => {}
                    }
                }
                Err(e) => self.trinkwasser.felder.fehler = Some(e),
            },
            Tat::Zuruecksetzen => f.felder.zuruecksetzen(),
            Tat::Uebernehmen => {
                if let Err(e) = self.trinkwasser_uebernehmen() {
                    self.note(e, true);
                }
            }
            Tat::Verwerfen => f.entwurf.clear(),
            Tat::Reiter(r) => f.reiter = r,
            Tat::Strang(nr) => {
                f.strang = Some(nr);
                f.entnahme = None;
                f.strecke = None;
            }
            Tat::Entnahme(id) => f.entnahme = id,
            Tat::Strecke(id) => f.strecke = Some(id),
            Tat::Rohr(k) => f.rohr = k,
            Tat::Geschoss(ix) => {
                self.switch_floor(ix);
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
                    Ok(()) => self.trinkwasser.offen = false,
                    Err(e) => self.note(e, true),
                }
            }
        }
    }
}

const OFFENE_EINGABE: &str = "Zuerst die Eingaben vormerken oder zurücksetzen.";

fn rahmen(ui: &mut Ui, f: &mut Fenster, ix: usize, hoehe: f32, taten: &mut Vec<Tat>) {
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
        ui.label(bold("Noch kein Trinkwassernetz", 15.));
        ui.label(txt(
            "Übergabe, Abzweige, Entnahmestellen und Strecken entstehen im Bereich Leitungsnetze.",
        ));
        if ui.button("Leitungsnetze öffnen").clicked() {
            taten.push(Tat::Netz(None));
        }
        return;
    };
    ui.horizontal_wrapped(|ui| {
        if b.straenge.len() > 1 {
            ComboBox::from_id_salt("trinkwasser.strang")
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
    // Kopf und Vorschau bleiben stehen, darunter scrollt der Inhalt.
    let kopf = ui.cursor().top() - ui.min_rect().top();
    let maske = f.reiter != Reiter::Ergebnis;
    let fuss = match (maske, &f.felder.fehler) {
        (false, _) => 0.,
        (true, None) => 46.,
        (true, Some(_)) => 86.,
    };
    ScrollArea::both()
        .id_salt(("trinkwasser.inhalt", f.reiter as u8))
        .max_height((hoehe - kopf - fuss - 76.).clamp(110., 600.))
        .auto_shrink([false, true])
        .show(ui, |ui| match f.reiter {
            Reiter::Ergebnis => ergebnis(ui, f, &b, a, ix, taten),
            Reiter::Strecken => {
                inhalt::strecken(ui, f, &b, a, taten);
                editor::strecke(ui, f, &b, a);
            }
            Reiter::Entnahmen => {
                inhalt::entnahmen(ui, f, &b, a, taten);
                editor::entnahme(ui, f, &b, a, taten);
            }
            Reiter::Rohre => {
                inhalt::rohre(ui, f, &b, taten);
                editor::rohr(ui, f, &b, a, taten);
            }
            Reiter::Versorgung => editor::versorgung(ui, f, &b, a),
        });
    if maske {
        ui.separator();
        editor::abschluss(ui, f, &b, a, taten);
    }
}
