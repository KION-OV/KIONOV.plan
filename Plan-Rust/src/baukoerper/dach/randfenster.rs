//! Arbeitsbereich „Traufe und Attika“: Dachaufsicht mit Rinnen, Fallrohren,
//! Fußpfette, Traufbrett und Attikaabdeckung, daneben die Angaben zum gewählten Bauteil.
//!
//! Ein leeres Feld heißt offen. Jede Übernahme ist eine [`Aenderung`] am Dach
//! und damit ein Schritt, Strg+Z nimmt ihn zurück.
use super::rand::{self, Abschnitt};
use super::vorgang::Dachwechsel;
use super::*;
use crate::app::{bold, txt, Plan, EDGE, HAUPT, INK, PAPER, RED, SUB, TEAL, WARNUNG, WHITE};
use crate::einstieg::Action;
use crate::kern::Doc;
use crate::regenwasser::{Bauform, Rinnenmass, Rohrmass};
use eframe::egui::*;

/// Bauteil, dessen Angaben rechts stehen.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Wahl {
    #[default]
    Nichts,
    /// Dachteil und Kante der Traufe.
    Rinne(usize, usize),
    /// Kennung des Ablaufs.
    Rohr(String),
    Krone,
    /// Fußpfette an allen Traufen des Dachs.
    Pfette,
    /// Traufbrett an allen Traufen des Dachs.
    Brett,
}

/// Eingaben als Text. `art` ist Bauform oder Art der Abdeckung.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Felder {
    pub art: Option<usize>,
    pub werte: [String; 5],
}
const RINNE: [(&str, &str); 5] = [
    ("Zuschnitt oder Nennmaß", "mm"),
    ("Breite oben", "mm"),
    ("Tiefe", "mm"),
    ("Gefälle", "mm/m"),
    ("Oberkante unter Dachhaut", "mm"),
];
const ROHR: [(&str, &str); 5] = [
    ("Durchmesser außen", "mm"),
    ("Ablauf ab Rinnenanfang", "m"),
    ("Rohrachse X", "m"),
    ("Rohrachse Y", "m"),
    ("Unteres Ende über ±0,00", "m"),
];
const KRONE: [(&str, &str); 5] = [
    ("Dicke", "mm"),
    ("Überstand außen", "mm"),
    ("Überstand innen", "mm"),
    ("Tropfkante", "mm"),
    ("Gefälle nach innen", "%"),
];
const PFETTE: [(&str, &str); 5] = [
    ("Breite", "mm"),
    ("Höhe", "mm"),
    ("Kerventiefe", "mm"),
    ("Abstand von der Außenwandflucht", "mm"),
    ("Überstand am Giebel", "mm"),
];
/// Ein Feld ohne Namen entfällt.
const BRETT: [(&str, &str); 5] = [("Dicke", "mm"), ("Höhe", "mm"), ("", ""), ("", ""), ("", "")];

/// Leer ist offen. Ein Punkt wird abgelehnt, weil „1.200“ sonst 1,2 wäre.
fn lesen(t: &str, was: &str) -> R<Option<f64>> {
    let t = t.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if t.contains('.') {
        return Err(format!("{was} mit Komma und ohne Tausenderpunkt eingeben."));
    }
    let v = t.replace(',', ".").replace('−', "-").parse::<f64>().ok().filter(|v| v.is_finite());
    v.map(Some).ok_or_else(|| format!("{was} als Zahl eingeben."))
}
fn text(v: Option<f64>) -> String {
    v.map_or(String::new(), |v| ((v * 1e4).round() / 1e4 + 0.).to_string().replace('.', ","))
}

fn rinne_an<'a>(b: &'a Book, d: &Dach, teil: usize, kante: usize) -> Option<&'a crate::regenwasser::Rinne> {
    b.regenwasser.rinnen.iter().find(|r| r.dach == d.id && r.traufen.iter().any(|t| (t.teil, t.kante) == (teil, kante)))
}
fn rohr_an<'a>(b: &'a Book, ablauf: &str) -> Option<&'a crate::regenwasser::Fallrohr> {
    b.regenwasser.fallrohre.iter().find(|f| f.ablaeufe.iter().any(|a| a == ablauf))
}
/// Traufabschnitt eines Ablaufs, der in einer Rinne sitzt, und seine Lage.
fn stelle(b: &Book, d: &Dach, ablauf: &str) -> Option<(Abschnitt, f64)> {
    rand::laeufe(b, d).iter().find_map(|l| {
        let x = l.auslaeufe.iter().find(|x| x.ablauf == ablauf)?;
        Some((l.stuecke[x.stueck].ab, x.t))
    })
}

impl Felder {
    fn laden(b: &Book, d: &Dach, w: &Wahl) -> Self {
        match w {
            Wahl::Nichts => Self::default(),
            Wahl::Rinne(teil, kante) => {
                let m = rinne_an(b, d, *teil, *kante).map(|r| r.masse).unwrap_or_default();
                Self {
                    art: m.bauform.and_then(|f| Bauform::ALLE.iter().position(|x| *x == f)),
                    werte: [m.zuschnitt, m.breite, m.tiefe, m.gefaelle, m.absenkung].map(text),
                }
            }
            Wahl::Rohr(id) => {
                let m = rohr_an(b, id).map(|r| r.masse).unwrap_or_default();
                let t = stelle(b, d, id).map(|s| s.1);
                Self { art: None, werte: [m.durchmesser, t, m.ort.map(|p| p.x), m.ort.map(|p| p.y), m.unten].map(text) }
            }
            Wahl::Krone => {
                let Some(a) = d.attika.and_then(|a| a.abdeckung) else { return Self::default() };
                Self {
                    art: Abdeckungsart::ALLE.iter().position(|x| *x == a.art),
                    werte: [a.dicke, a.aussen, a.innen, a.tropfkante, a.gefaelle].map(text),
                }
            }
            Wahl::Pfette => {
                let p = d.traufholz.pfette.unwrap_or_default();
                Self { art: None, werte: [p.breite, p.hoehe, p.kerve, p.abstand, p.auskragung].map(text) }
            }
            Wahl::Brett => {
                let x = d.traufholz.brett.unwrap_or_default();
                Self { art: None, werte: [x.dicke, x.hoehe, None, None, None].map(text) }
            }
        }
    }
    /// Die Änderung aus den Eingaben. `alt` sind die geladenen Texte.
    fn aenderung(&self, alt: &Self, b: &Book, d: &Dach, w: &Wahl) -> R<Aenderung> {
        let namen = match w {
            Wahl::Rohr(_) => ROHR,
            Wahl::Krone => KRONE,
            Wahl::Pfette => PFETTE,
            Wahl::Brett => BRETT,
            _ => RINNE,
        };
        let mut v = [None; 5];
        for ((v, t), (name, _)) in v.iter_mut().zip(&self.werte).zip(namen) {
            *v = lesen(t, name)?;
        }
        let dach = d.id.clone();
        match w {
            Wahl::Nichts => Err("Ein Bauteil wählen.".into()),
            Wahl::Rinne(teil, kante) => {
                let bauform = self.art.map(|i| Bauform::ALLE[i]);
                let tiefe = v[2].filter(|_| bauform != Some(Bauform::Halbrund));
                let masse = Rinnenmass { bauform, zuschnitt: v[0], breite: v[1], tiefe, gefaelle: v[3], absenkung: v[4] };
                Ok(Aenderung::Rinne { dach, teil: *teil, kante: *kante, masse })
            }
            Wahl::Rohr(id) => {
                let mut ablauf = d.ablaeufe.iter().find(|a| a.id == *id).ok_or("Der Ablauf fehlt.")?.clone();
                if self.werte[1] != alt.werte[1] {
                    let (s, _) = stelle(b, d, id).ok_or("Der Ablauf sitzt in keiner Rinne.")?;
                    let t = v[1].ok_or("Die Lage des Ablaufs an der Rinne eingeben.")?;
                    if !(0.0..=s.laenge()).contains(&t) {
                        return Err(format!("Der Ablauf liegt zwischen 0 und {} m.", text(Some(s.laenge()))));
                    }
                    ablauf.ort = s.punkt(t);
                }
                let ort = match (v[2], v[3]) {
                    (Some(x), Some(y)) => Some(Pt::new(x, y)),
                    (None, None) => None,
                    _ => return Err("Für die Rohrachse X und Y eingeben oder beide leer lassen.".into()),
                };
                Ok(Aenderung::Fallrohr { dach, ablauf, masse: Rohrmass { durchmesser: v[0], ort, unten: v[4] } })
            }
            Wahl::Krone => {
                let attika = d.attika.ok_or("Dieses Dach hat keine Attika.")?;
                let art = self.art.ok_or("Blech oder Platte wählen.")?;
                let abdeckung = Abdeckung {
                    art: Abdeckungsart::ALLE[art],
                    dicke: v[0],
                    aussen: v[1],
                    innen: v[2],
                    tropfkante: v[3],
                    gefaelle: v[4],
                };
                Ok(Aenderung::Attika { dach, attika: Some(Attika { abdeckung: Some(abdeckung), ..attika }) })
            }
            Wahl::Pfette => {
                let pfette = Fusspfette { breite: v[0], hoehe: v[1], kerve: v[2], abstand: v[3], auskragung: v[4] };
                Ok(Aenderung::Fusspfette { dach, pfette: Some(pfette) })
            }
            Wahl::Brett => Ok(Aenderung::Traufbrett { dach, brett: Some(Traufbrett { dicke: v[0], hoehe: v[1] }) }),
        }
    }
}

/// Vorschau zu genau einem Planstand und einem Entwurf.
struct Bild {
    felder: Felder,
    vorschau: Option<R<Dachwechsel>>,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    dach: String,
    pub wahl: Wahl,
    pub felder: Felder,
    geladen: Felder,
    /// Planstand, aus dem `geladen` stammt.
    stand: Option<[u64; 2]>,
    bild: Option<Bild>,
    verwerfen: bool,
    fehler: String,
    /// Planstand nach dem letzten Schritt aus diesem Bereich.
    letzter: Option<[u64; 2]>,
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.open && self.felder != self.geladen
    }
    fn laden(&mut self, b: &Book) {
        let d = daecher(b).iter().find(|d| d.id == self.dach);
        self.geladen = d.map(|d| Felder::laden(b, d, &self.wahl)).unwrap_or_default();
        self.felder = self.geladen.clone();
        self.bild = None;
        self.verwerfen = false;
    }
}

enum Tat {
    Waehlen(Wahl),
    Dach(String),
    Klick(Pt),
    Uebernehmen,
    Verwerfen,
    Weiter,
    Zurueck,
    Entfernen,
    /// Neues Fallrohr an der Traufe, `true` am Ende.
    Rohr(Abschnitt, bool),
    DachZeichnen,
    Schliessen,
}

struct Umfeld<'a> {
    doc: &'a Doc,
    book: &'a Book,
    w: f32,
    h: f32,
    zurueck: bool,
}

fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}
/// Lage eines Bedienelements für die Bedientests.
#[allow(unused_variables)]
fn merken(ui: &Ui, name: &str, r: Rect) {
    #[cfg(test)]
    ui.ctx().data_mut(|d| d.insert_temp(Id::new(("Dachrand", name)), r));
}

impl Plan {
    fn dachrand_stand(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    /// Öffnet den Bereich für ein Dach, ohne Angabe für das erste.
    pub(crate) fn dachrand_oeffnen(&mut self, dach: Option<&str>, wahl: Wahl) {
        if self.dachrand.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        let erstes = || daecher(&self.book).first().map(|d| d.id.clone());
        let dach = dach.map(str::to_string).or_else(erstes).unwrap_or_default();
        *self.dachrand = Editor { open: true, dach, wahl, ..Default::default() };
    }
    /// Einträge im Rechtsklickmenü am Dach.
    pub(crate) fn kontext_rand(&mut self, ui: &mut Ui, d: &Dach, f: &[Flaeche], p: Pt) {
        use crate::kontext::punkt;
        if d.attika.is_some() {
            if punkt(ui, "Attikaabdeckung …", "") {
                self.dachrand_oeffnen(Some(&d.id), Wahl::Krone);
            }
            return;
        }
        let nah = |a: &Abschnitt| werkzeug::abstand(p, a.a, a.b);
        let Some(a) = rand::abschnitte(f).into_iter().min_by(|x, y| nah(x).total_cmp(&nah(y))) else { return };
        if punkt(ui, "Rinne und Fallrohr …", "") {
            self.dachrand_oeffnen(Some(&d.id), Wahl::Rinne(a.teil, a.kante));
        }
        if traufholz_waehlbar(d) && punkt(ui, "Fußpfette und Traufbrett …", "") {
            self.dachrand_oeffnen(Some(&d.id), Wahl::Pfette);
        }
        if rinne_an(&self.book, d, a.teil, a.kante).is_some() && punkt(ui, "Fallrohr hier setzen", "") {
            let ablauf = Ablauf { id: String::new(), name: String::new(), ort: a.punkt(a.lage(p)), durchmesser: None };
            let r = self.dach_setzen(Aenderung::Fallrohr { dach: d.id.clone(), ablauf, masse: Rohrmass::default() });
            self.dach_melden(r);
        }
    }

    /// Rechnet nur bei geändertem Plan oder Entwurf.
    fn dachrand_rechnen(&self, e: &mut Editor) {
        let stand = self.dachrand_stand();
        if !daecher(&self.book).iter().any(|d| d.id == e.dach) {
            e.dach = daecher(&self.book).first().map(|d| d.id.clone()).unwrap_or_default();
            e.wahl = Wahl::Nichts;
            e.stand = None;
        }
        let Some(d) = daecher(&self.book).iter().find(|d| d.id == e.dach) else { return };
        let gibt_es = match &e.wahl {
            Wahl::Nichts => true,
            Wahl::Rinne(t, k) => d.teile.get(*t).is_some_and(|t| matches!(t.kanten.get(*k), Some(Kante::Traufe | Kante::Krueppelwalm))),
            Wahl::Rohr(id) => d.ablaeufe.iter().any(|a| a.id == *id),
            Wahl::Krone => d.attika.is_some(),
            Wahl::Pfette | Wahl::Brett => traufholz_waehlbar(d),
        };
        if !gibt_es {
            e.wahl = Wahl::Nichts;
            e.stand = None;
        }
        if e.stand != Some(stand) {
            // Nach einer Rücknahme gelten die Angaben aus dem Plan.
            e.laden(&self.book);
            e.stand = Some(stand);
        }
        if e.bild.as_ref().is_some_and(|b| b.felder == e.felder) {
            return;
        }
        let vorschau = (e.felder != e.geladen)
            .then(|| self.dach_pruefen(e.felder.aenderung(&e.geladen, &self.book, d, &e.wahl)?));
        e.bild = Some(Bild { felder: e.felder.clone(), vorschau });
    }

    fn dachrand_tat(&mut self, c: &Context, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        let frei = |e: &Editor| {
            if e.pending() {
                Err("Zuerst die Eingaben übernehmen oder verwerfen.".to_string())
            } else {
                Ok(())
            }
        };
        match tat {
            Tat::Waehlen(w) => {
                frei(e)?;
                e.wahl = w;
                e.laden(&self.book);
            }
            Tat::Dach(id) => {
                frei(e)?;
                e.dach = id;
                e.wahl = Wahl::Nichts;
                e.laden(&self.book);
            }
            Tat::Klick(p) => {
                if let Wahl::Rohr(_) = e.wahl {
                    // Zentimeter genügen für einen Klick im Grundriss.
                    e.felder.werte[2] = text(Some((p.x * 100.).round() / 100.));
                    e.felder.werte[3] = text(Some((p.y * 100.).round() / 100.));
                    return Ok(());
                }
                frei(e)?;
                let Some(d) = daecher(&self.book).iter().find(|d| d.id == e.dach) else { return Ok(()) };
                let ablauf = d.ablaeufe.iter().filter(|a| a.ort.dist(p) < 0.4).min_by(|a, b| a.ort.dist(p).total_cmp(&b.ort.dist(p)));
                e.wahl = if d.attika.is_some() {
                    Wahl::Krone
                } else if let Some(a) = ablauf {
                    Wahl::Rohr(a.id.clone())
                } else {
                    let nah = |a: &Abschnitt| werkzeug::abstand(p, a.a, a.b);
                    let f = d.flaechen()?;
                    let a = rand::abschnitte(&f).into_iter().min_by(|x, y| nah(x).total_cmp(&nah(y)));
                    a.map_or(Wahl::Nichts, |a| Wahl::Rinne(a.teil, a.kante))
                };
                e.laden(&self.book);
            }
            Tat::Uebernehmen => {
                self.dachrand_rechnen(e);
                let w = e.bild.take().and_then(|b| b.vorschau).ok_or("Es gibt nichts zu übernehmen.")??;
                self.dachrand_uebernommen(e, |p| p.dach_uebernehmen(w))?;
            }
            Tat::Verwerfen => e.laden(&self.book),
            Tat::Weiter => e.verwerfen = false,
            Tat::Zurueck => {
                self.history(false);
                e.letzter = None;
            }
            Tat::Entfernen => {
                let d = daecher(&self.book).iter().find(|d| d.id == e.dach).ok_or("Das Dach fehlt.")?;
                let dach = d.id.clone();
                let a = match &e.wahl {
                    Wahl::Rinne(t, k) => Aenderung::RinneEntfernen { dach, id: rinne_an(&self.book, d, *t, *k).ok_or("Hier gibt es keine Rinne.")?.id.clone() },
                    Wahl::Rohr(id) => Aenderung::FallrohrEntfernen { dach, id: rohr_an(&self.book, id).ok_or("Hier gibt es kein Fallrohr.")?.id.clone() },
                    Wahl::Krone => Aenderung::Attika { dach, attika: d.attika.map(|a| Attika { abdeckung: None, ..a }) },
                    Wahl::Pfette => Aenderung::Fusspfette { dach, pfette: None },
                    Wahl::Brett => Aenderung::Traufbrett { dach, brett: None },
                    Wahl::Nichts => return Ok(()),
                };
                self.dachrand_uebernommen(e, |p| p.dach_setzen(a))?;
            }
            Tat::Rohr(a, ende) => {
                frei(e)?;
                // Ein Stück vom Endstück entfernt, die Lage ist danach änderbar.
                let ab = (a.laenge() * 0.25).min(0.2);
                let ort = a.punkt(if ende { a.laenge() - ab } else { ab });
                let ablauf = Ablauf { id: neue_id(), name: String::new(), ort, durchmesser: None };
                let id = ablauf.id.clone();
                let dach = e.dach.clone();
                self.dachrand_uebernommen(e, |p| p.dach_setzen(Aenderung::Fallrohr { dach, ablauf, masse: Rohrmass::default() }))?;
                e.wahl = Wahl::Rohr(id);
                e.laden(&self.book);
            }
            Tat::DachZeichnen => self.gehe_zu(c, Action::Palette(crate::rahmen::Werkzeug::Dach)),
            Tat::Schliessen => {}
        }
        Ok(())
    }
    fn dachrand_uebernommen(&mut self, e: &mut Editor, f: impl FnOnce(&mut Self) -> R<String>) -> R<()> {
        let s = f(self)?;
        self.note(format!("{s} · Strg+Z nimmt es zurück."), false);
        e.laden(&self.book);
        e.stand = Some(self.dachrand_stand());
        e.letzter = e.stand;
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn dachrand_ui(&mut self, c: &Context) {
        if !self.dachrand.open {
            return;
        }
        let mut e = std::mem::take(&mut self.dachrand);
        self.dachrand_rechnen(&mut e);
        let id = Id::new("dachrand");
        let zurueck = !e.pending() && e.letzter == Some(self.dachrand_stand());
        let u = Umfeld {
            doc: &self.doc,
            book: &self.book,
            w: crate::bereich::breite(c, 600.),
            h: crate::bereich::hoehe(c, id, 120., 320.),
            zurueck,
        };
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(u.w);
            inhalt(ui, c, &u, &mut e)
        });
        let ende = antwort.should_close();
        let mut tat = antwort.inner;
        if zurueck && !self.entry.open && !c.wants_keyboard_input() && c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            tat = Some(Tat::Zurueck);
        }
        let zu = ende || matches!(tat, Some(Tat::Schliessen));
        if let Some(t) = tat {
            if let Err(f) = self.dachrand_tat(c, &mut e, t) {
                e.fehler = f;
            }
        }
        if zu {
            if e.pending() {
                e.verwerfen = true;
            } else {
                *e = Editor::default();
            }
        }
        self.dachrand = e;
    }
}

/// Sparrendach mit freier Traufe, oder Angaben aus einem früheren Dachtyp.
fn traufholz_waehlbar(d: &Dach) -> bool {
    d.attika.is_none() && (rand::traufe::sparren(d.dachtyp()).is_some() || !d.traufholz.leer())
}

fn kopf(ui: &mut Ui, c: &Context, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Traufe und Attika"));
        let liste = daecher(u.book);
        let jetzt = liste.iter().find(|d| d.id == e.dach).map_or("", |d| d.name.as_str());
        if liste.len() > 1 {
            ComboBox::from_id_salt("dachrand-dach").selected_text(jetzt).show_ui(ui, |ui| {
                for d in liste {
                    if ui.selectable_label(d.id == e.dach, &d.name).clicked() && d.id != e.dach {
                        tat = Some(Tat::Dach(d.id.clone()));
                    }
                }
            });
        } else {
            ui.label(txt(jetzt).size(14.));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let r = ui.add(knopf("Schließen", false));
            merken(ui, "Schließen", r.rect);
            if r.clicked() {
                tat = Some(Tat::Schliessen);
            }
            if u.zurueck {
                let r = ui.add(knopf("Rückgängig", false)).on_hover_text("Letzte Änderung aus diesem Bereich zurücknehmen (Strg+Z)");
                merken(ui, "Rückgängig", r.rect);
                if r.clicked() {
                    tat = Some(Tat::Zurueck);
                }
            }
        });
    });
    tat
}

/// Kopf, darunter Aufsicht und Spalte nebeneinander. Im schmalen Fenster
/// steht die Spalte unter der Aufsicht.
fn inhalt(ui: &mut Ui, c: &Context, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 400.;
    let tat = kopf(ui, c, u, e);
    ui.separator();
    if daecher(u.book).is_empty() {
        ui.add_space(12.);
        ui.label(bold("Es gibt noch kein Dach.", 16.));
        ui.label(txt("Rinnen, Fallrohre, Fußpfette, Traufbrett und Attikaabdeckung gehören zu einem Dach."));
        ui.add_space(8.);
        return if ui.add(knopf("Dach zeichnen", true)).clicked() { Some(Tat::DachZeichnen) } else { tat };
    }
    let neu = if u.w < 860. {
        let oben = vec2(u.w, (u.h * 0.36).max(130.));
        let unten = (u.h - oben.y - 12.).max(170.);
        let plan = feld(ui, oben, |ui| aufsicht(ui, oben, u, e));
        feld(ui, vec2(u.w, unten), |ui| spalte(ui, unten, u, e)).or(plan)
    } else {
        ui.horizontal_top(|ui| {
            let links = vec2(u.w - SPALTE - 32., u.h);
            let plan = feld(ui, links, |ui| aufsicht(ui, links, u, e));
            ui.add_space(12.);
            feld(ui, vec2(SPALTE, u.h), |ui| spalte(ui, u.h, u, e)).or(plan)
        })
        .inner
    };
    if !e.fehler.is_empty() {
        ui.label(RichText::new(e.fehler.as_str()).size(14.).color(RED));
    }
    tat.or(neu)
}
fn feld<T>(ui: &mut Ui, groesse: Vec2, add: impl FnOnce(&mut Ui) -> T) -> T {
    ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
        ui.set_width(groesse.x);
        add(ui)
    })
    .inner
}

/// Dachaufsicht mit der Vorschau. Das gewählte Bauteil ist hervorgehoben.
fn aufsicht(ui: &mut Ui, groesse: Vec2, u: &Umfeld, e: &Editor) -> Option<Tat> {
    let (r, p) = ui.allocate_painter(groesse, Sense::click());
    let flaeche = r.rect;
    p.rect_filled(flaeche, 9, WHITE);
    let book = match e.bild.as_ref().and_then(|b| b.vorschau.as_ref()) {
        Some(Ok(w)) => &w.book,
        _ => u.book,
    };
    let d = daecher(book).iter().find(|d| d.id == e.dach)?;
    let f = d.flaechen().ok()?;
    let punkte = || f.iter().flat_map(|x| x.ring.iter().copied()).chain(d.umriss.iter().copied());
    let min = punkte().reduce(|a, b| Pt::new(a.x.min(b.x), a.y.min(b.y)))?;
    let max = punkte().reduce(|a, b| Pt::new(a.x.max(b.x), a.y.max(b.y)))?;
    let mitte = (min + max) * 0.5;
    let frei = flaeche.size() - vec2(120., 110.);
    let scale = (frei.x / ((max.x - min.x) as f32).max(1.)).min(frei.y / ((max.y - min.y) as f32).max(1.)).max(0.01);
    let o = flaeche.center() - vec2(mitte.x as f32, mitte.y as f32) * scale;
    let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
    let mut blass = p.clone();
    blass.multiply_opacity(0.2);
    crate::planbild::draw_layers(&blass, u.doc, book, o, scale, None, &[], None);
    rand::zeichnen(&p, u.doc, book, d, map);
    werkzeug::aufsicht(&p, d, &f, map);
    let marke = Stroke::new(4_f32, TEAL.gamma_multiply(0.55));
    match &e.wahl {
        Wahl::Rinne(t, k) => {
            for a in rand::abschnitte(&f).iter().filter(|a| (a.teil, a.kante) == (*t, *k)) {
                p.line_segment([map(a.a), map(a.b)], marke);
            }
        }
        Wahl::Rohr(id) => {
            let l = rand::laeufe(book, d);
            let ort = rand::rohre(book, d, &l).iter().find(|x| x.ablauf == *id).map(|x| x.ort);
            if let Some(q) = ort.or_else(|| d.ablaeufe.iter().find(|a| a.id == *id).map(|a| a.ort)) {
                p.circle_stroke(map(q), 12., marke);
            }
        }
        Wahl::Krone => {
            p.add(Shape::closed_line(d.umriss.iter().map(|q| map(*q)).collect(), marke));
        }
        Wahl::Pfette | Wahl::Brett => {
            let art = if e.wahl == Wahl::Pfette { rand::traufe::Holzart::Pfette } else { rand::traufe::Holzart::Brett };
            for s in rand::traufe::hoelzer(book, d).iter().filter(|h| h.art == art).flat_map(|h| &h.stuecke) {
                p.line_segment([map((s.grund[0] + s.grund[3]) * 0.5), map((s.grund[1] + s.grund[2]) * 0.5)], marke);
            }
        }
        Wahl::Nichts => {}
    }
    p.rect_stroke(flaeche, 9, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let hinweis = match e.wahl {
        Wahl::Rohr(_) => "Klick setzt die Rohrachse",
        _ if d.attika.is_some() => "Klick wählt die Attikaabdeckung",
        _ => "Klick wählt eine Traufe oder einen Ablauf",
    };
    p.text(flaeche.left_bottom() + vec2(10., -8.), Align2::LEFT_BOTTOM, hinweis, FontId::proportional(11.), SUB);
    #[cfg(test)]
    ui.ctx().data_mut(|d| d.insert_temp(Id::new("Dachrand.lage"), (o, scale)));
    let q = r.clicked().then(|| r.interact_pointer_pos()).flatten()?;
    let q = (q - o) / scale;
    Some(Tat::Klick(Pt::new(q.x as f64, q.y as f64)))
}

fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(10.);
    ui.label(bold(text, 14.));
}
fn eintrag(ui: &mut Ui, e: &Editor, w: Wahl, name: &str, stand: &str) -> Option<Tat> {
    let an = e.wahl == w;
    let r = ui.selectable_label(an, txt(format!("{name} · {stand}")).size(13.).color(INK));
    merken(ui, name, r.rect);
    (r.clicked() && !an).then_some(Tat::Waehlen(w))
}

fn spalte(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let d = daecher(u.book).iter().find(|d| d.id == e.dach)?;
    let mut tat = None;
    ScrollArea::vertical().id_salt("dachrand-spalte").max_height((h - 50.).max(110.)).auto_shrink([false, false]).show(ui, |ui| {
        tat = liste(ui, u.book, d, e);
        ui.add_space(8.);
        ui.separator();
        if e.wahl == Wahl::Nichts {
            ui.label(txt("Ein Bauteil wählen, dann stehen hier seine Maße.").size(13.));
        } else {
            tat = tat.take().or(formular(ui, u, d, e));
        }
    });
    ui.horizontal_wrapped(|ui| {
        if e.verwerfen {
            ui.label(bold("Eingaben verwerfen?", 14.).color(RED));
            if ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
            if ui.add(knopf("Weiter bearbeiten", true)).clicked() {
                tat = Some(Tat::Weiter);
            }
            return;
        }
        if !e.pending() {
            return;
        }
        if ui.add(knopf("Abbrechen", false)).clicked() {
            tat = Some(Tat::Verwerfen);
        }
        let bereit = e.bild.as_ref().is_some_and(|b| matches!(b.vorschau, Some(Ok(_))));
        let r = ui.add_enabled(bereit, knopf("Übernehmen", true));
        merken(ui, "Übernehmen", r.rect);
        if r.clicked() {
            tat = Some(Tat::Uebernehmen);
        }
    });
    tat
}

fn liste(ui: &mut Ui, b: &Book, d: &Dach, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    if d.attika.is_some() {
        abschnitt(ui, "Attika");
        let stand = d.attika.and_then(|a| a.abdeckung).map_or("offen", |a| a.art.titel());
        return eintrag(ui, e, Wahl::Krone, "Attikaabdeckung", stand);
    }
    let alle = d.flaechen().map(|f| rand::abschnitte(&f)).unwrap_or_default();
    abschnitt(ui, "Traufen");
    let mut schon: Vec<(usize, usize)> = Vec::new();
    for a in &alle {
        let key = (a.teil, a.kante);
        if schon.contains(&key) {
            continue;
        }
        schon.push(key);
        let laenge: f64 = alle.iter().filter(|x| (x.teil, x.kante) == key).map(Abschnitt::laenge).sum();
        let stand = if rinne_an(b, d, key.0, key.1).is_some() { "Rinne" } else { "ohne Rinne" };
        let stand = format!("{laenge:.2} m · {stand}").replace('.', ",");
        tat = tat.or(eintrag(ui, e, Wahl::Rinne(key.0, key.1), &d.teilname(key), &stand));
    }
    if traufholz_waehlbar(d) {
        abschnitt(ui, "Holz an allen Traufen");
        for (w, name, da) in [
            (Wahl::Pfette, "Fußpfette", d.traufholz.pfette.is_some()),
            (Wahl::Brett, "Traufbrett", d.traufholz.brett.is_some()),
        ] {
            tat = tat.or(eintrag(ui, e, w, name, if da { "eingetragen" } else { "nicht angelegt" }));
        }
    }
    if !d.ablaeufe.is_empty() {
        abschnitt(ui, "Abläufe und Fallrohre");
    }
    for a in &d.ablaeufe {
        let stand = rohr_an(b, &a.id).map_or("ohne Fallrohr", |f| f.name.as_str());
        tat = tat.or(eintrag(ui, e, Wahl::Rohr(a.id.clone()), &a.name, stand));
    }
    tat
}

fn formular(ui: &mut Ui, u: &Umfeld, d: &Dach, e: &mut Editor) -> Option<Tat> {
    let mut tat = None;
    let (titel, namen, arten, weg) = match &e.wahl {
        Wahl::Rinne(t, k) => (
            format!("Rinne · {}", d.teilname((*t, *k))),
            RINNE,
            Bauform::ALLE.map(Bauform::titel).to_vec(),
            rinne_an(u.book, d, *t, *k).map(|_| "Rinne entfernen"),
        ),
        Wahl::Rohr(id) => (
            format!("Fallrohr · {}", d.ablaeufe.iter().find(|a| a.id == *id).map_or("", |a| a.name.as_str())),
            ROHR,
            Vec::new(),
            rohr_an(u.book, id).map(|_| "Fallrohr entfernen"),
        ),
        Wahl::Krone => (
            "Attikaabdeckung".to_string(),
            KRONE,
            Abdeckungsart::ALLE.map(Abdeckungsart::titel).to_vec(),
            d.attika.and_then(|a| a.abdeckung).map(|_| "Abdeckung entfernen"),
        ),
        Wahl::Pfette => ("Fußpfette".to_string(), PFETTE, Vec::new(), d.traufholz.pfette.map(|_| "Fußpfette entfernen")),
        Wahl::Brett => ("Traufbrett".to_string(), BRETT, Vec::new(), d.traufholz.brett.map(|_| "Traufbrett entfernen")),
        Wahl::Nichts => return None,
    };
    ui.label(bold(titel, 16.));
    if !arten.is_empty() {
        ui.horizontal(|ui| {
            for (i, name) in arten.iter().enumerate() {
                let r = ui.selectable_label(e.felder.art == Some(i), *name);
                merken(ui, name, r.rect);
                if r.clicked() {
                    e.felder.art = Some(i);
                }
            }
        });
    }
    let halbrund = matches!(e.wahl, Wahl::Rinne(..)) && e.felder.art == Some(0);
    let in_rinne = match &e.wahl {
        Wahl::Rohr(id) => stelle(u.book, d, id).is_some(),
        _ => true,
    };
    for (i, (name, einheit)) in namen.into_iter().enumerate() {
        // Die Halbrundrinne ist halb so tief wie breit.
        if name.is_empty() || i == 2 && halbrund || i == 1 && !in_rinne {
            continue;
        }
        ui.horizontal(|ui| {
            let l = ui.label(txt(name).size(13.).color(INK));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_sized([34., 24.], Label::new(txt(einheit).size(12.)));
                let hinweis = if matches!(e.wahl, Wahl::Rohr(_)) && (i == 2 || i == 3) { "unter Ablauf" } else { "offen" };
                let r = ui.add(TextEdit::singleline(&mut e.felder.werte[i]).id_salt(("dachrand", i)).hint_text(hinweis).desired_width(96.));
                merken(ui, name, r.rect);
                r.labelled_by(l.id);
            });
        });
    }
    ui.add_space(6.);
    if let Some(Bild { vorschau: Some(Err(f)), .. }) = &e.bild {
        ui.label(txt(f.as_str()).size(13.).color(WARNUNG));
    } else {
        ergebnis(ui, u, e);
    }
    ui.add_space(6.);
    ui.horizontal_wrapped(|ui| {
        if let (Wahl::Rinne(t, k), Some(_), false) = (&e.wahl, weg, e.pending()) {
            let f = d.flaechen().unwrap_or_default();
            let a = rand::abschnitte(&f).into_iter().filter(|a| (a.teil, a.kante) == (*t, *k)).max_by(|a, b| a.laenge().total_cmp(&b.laenge()));
            if let Some(a) = a {
                // Auf dem Blatt zählt Y nach unten.
                let r = a.richtung();
                let namen = if r.x.abs() >= r.y.abs() { ["links", "rechts"] } else { ["oben", "unten"] };
                let vorn = if r.x.abs() >= r.y.abs() { r.x > 0. } else { r.y > 0. };
                for (i, name) in namen.into_iter().enumerate() {
                    let name = format!("Fallrohr {name}");
                    let k = ui.add(knopf(&name, false));
                    merken(ui, &name, k.rect);
                    if k.clicked() {
                        tat = Some(Tat::Rohr(a, (i == 1) == vorn));
                    }
                }
            }
        }
        if let Some(name) = weg.filter(|_| !e.pending()) {
            let r = ui.add(knopf(name, false));
            merken(ui, name, r.rect);
            if r.clicked() {
                tat = Some(Tat::Entfernen);
            }
        }
    });
    tat
}

/// Mengen und offene Angaben des gewählten Bauteils, mit Vorschau.
fn ergebnis(ui: &mut Ui, u: &Umfeld, e: &Editor) {
    let vorschau = match e.bild.as_ref().and_then(|b| b.vorschau.as_ref()) {
        Some(Ok(w)) => Some(&w.book),
        _ => None,
    };
    let book = vorschau.unwrap_or(u.book);
    let Some(d) = daecher(book).iter().find(|d| d.id == e.dach) else { return };
    if matches!(e.wahl, Wahl::Pfette | Wahl::Brett) {
        let art = if e.wahl == Wahl::Pfette { rand::traufe::Holzart::Pfette } else { rand::traufe::Holzart::Brett };
        let Some(h) = rand::traufe::hoelzer(book, d).into_iter().find(|h| h.art == art) else {
            ui.label(txt("Noch nicht angelegt. Ein Maß eintragen und übernehmen.").size(13.));
            return;
        };
        let text = format!("{}{}", if vorschau.is_some() { "Vorschau: " } else { "" }, rand::traufe::zeile(&h));
        ui.label(txt(text).size(13.).color(if vorschau.is_some() { TEAL } else { INK }));
        if !h.offen.is_empty() {
            ui.label(txt(format!("Offen: {}", rand::traufe::offen(&h))).size(13.).color(WARNUNG));
        }
        return;
    }
    let id = match &e.wahl {
        Wahl::Rinne(t, k) => rinne_an(book, d, *t, *k).map(|r| r.id.clone()),
        Wahl::Rohr(id) => rohr_an(book, id).map(|r| r.id.clone()),
        Wahl::Krone => Some(String::new()),
        Wahl::Nichts | Wahl::Pfette | Wahl::Brett => None,
    };
    let Some(id) = id else {
        ui.label(txt("Noch nicht angelegt. Ein Maß eintragen und übernehmen.").size(13.));
        return;
    };
    let Some(z) = rand::zeilen(u.doc, book, d, 0).into_iter().find(|z| z.id == id) else { return };
    let wert = |v: Option<f64>, einheit: &str| v.map_or("offen".to_string(), |v| format!("{v:.2} {einheit}").replace('.', ","));
    let mut text = format!("{}Länge {}", if vorschau.is_some() { "Vorschau: " } else { "" }, wert(z.laenge, "m"));
    if let Some(f) = z.flaeche {
        text += &format!(" · Fläche {}", wert(f, "m²"));
    }
    ui.label(txt(text).size(13.).color(if vorschau.is_some() { TEAL } else { INK }));
    if !z.offen.is_empty() {
        let offen = z.offen.iter().map(|o| o.text()).collect::<Vec<_>>().join(", ");
        ui.label(txt(format!("Offen: {offen}")).size(13.).color(WARNUNG));
    }
}
