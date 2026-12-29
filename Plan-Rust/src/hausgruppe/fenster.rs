//! Arbeitsbereich „Häuser und Gebäudefugen“: Lageplan aller Häuser, daneben
//! Häuser, Haustrennwände und offene Punkte.
//!
//! Jede Änderung ist ein [`Vorgang`]. Der Lageplan zeigt sie zuerst als
//! Vorschau, „Übernehmen“ schreibt einen Schritt, Strg+Z nimmt ihn zurück.
use super::mengen::Umfang;
use super::vorgang::{befunde, Muster, Wechsel};
use super::*;
use crate::app::{bold, sem, txt, Plan, EDGE, HAUPT, INK, PAPER, RED, SOFT, SUB, TEAL, WARNUNG, WHITE};
use crate::platte;
use eframe::egui::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Eingaben als Text, bis sie übernommen sind. Längen in Metern, Fuge und
/// Schale in Millimetern wie am Bauteil.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Formular {
    Reihe { anzahl: usize, muster: Muster, art: Art, fuge: String, schale: String, hoehen: String, stoff: String },
    /// Ohne Kennung ein neues Haus.
    Haus {
        kennung: Option<String>,
        vorbild: Option<String>,
        gespiegelt: bool,
        name: String,
        /// x, y, Drehung, Höhe.
        werte: [String; 4],
        beheizt: bool,
        fest: bool,
    },
    Fuge { a: String, b: String, art: Art, breite: String, stoff: String },
    Entfernen(Vorgang, String),
}
fn text(v: f64) -> String {
    let v = (v * 1e4).round() / 1e4;
    v.to_string().replace('.', ",")
}
fn zahl(t: &str, name: &str) -> R<f64> {
    if t.trim().is_empty() {
        return Err(format!("{name} eingeben."));
    }
    let v = t.trim().replace(',', ".").replace('−', "-").parse::<f64>().ok().filter(|v| v.is_finite());
    v.ok_or_else(|| format!("{name}: „{}“ ist keine Zahl.", t.trim()))
}
impl Formular {
    pub fn reihe() -> Self {
        Self::Reihe {
            anzahl: 2,
            muster: Muster::Gespiegelt,
            art: Art::Zweischalig,
            fuge: String::new(),
            schale: String::new(),
            hoehen: String::new(),
            stoff: String::new(),
        }
    }
    fn haus(h: &Haus, fest: bool) -> Self {
        Self::Haus {
            kennung: Some(h.kennung.clone()),
            vorbild: None,
            gespiegelt: false,
            name: h.name.clone(),
            werte: [h.lage.x, h.lage.y, h.drehung, h.hoehe].map(text),
            beheizt: h.beheizt,
            fest,
        }
    }
    fn neues_haus(vorbild: Option<String>) -> Self {
        Self::Haus {
            kennung: None,
            vorbild,
            gespiegelt: false,
            name: String::new(),
            werte: [String::new(), String::new(), "0".into(), "0".into()],
            beheizt: true,
            fest: false,
        }
    }
    fn fuge(f: &Fuge) -> Self {
        Self::Fuge {
            a: f.a.clone(),
            b: f.b.clone(),
            art: f.art,
            breite: if f.art == Art::Einschalig { String::new() } else { text(f.breite * 1000.) },
            stoff: f.stoff.clone(),
        }
    }
    /// Der Vorgang aus den Eingaben oder der Grund, warum er noch fehlt.
    pub fn gelesen(&self) -> R<Vorgang> {
        let fuge = |art: Art, t: &str| match art {
            Art::Einschalig => Ok(0.),
            Art::Zweischalig => Ok::<_, String>(zahl(t, "Breite der Gebäudefuge in mm")? / 1000.),
        };
        Ok(match self {
            Self::Reihe { anzahl, muster, art, fuge: breite, schale, hoehen, stoff } => Vorgang::Reihe {
                anzahl: *anzahl,
                muster: *muster,
                art: *art,
                fuge: fuge(*art, breite)?,
                schale: match schale.trim() {
                    "" => None,
                    t => Some(zahl(t, "Dicke je Schale in mm")? / 1000.),
                },
                hoehen: hoehen
                    .split([';', ' '])
                    .filter(|t| !t.trim().is_empty())
                    .map(|t| zahl(t, "Höhen in m"))
                    .collect::<R<_>>()?,
                stoff: stoff.trim().into(),
            },
            Self::Haus { kennung, vorbild, gespiegelt, name, werte, beheizt, fest } => {
                let w = |i: usize, n: &str| zahl(&werte[i], n);
                match kennung {
                    Some(k) if *fest => Vorgang::Setzen {
                        haus: k.clone(),
                        name: Some(name.trim().into()),
                        lage: None,
                        drehung: None,
                        hoehe: None,
                        beheizt: Some(*beheizt),
                    },
                    Some(k) => Vorgang::Setzen {
                        haus: k.clone(),
                        name: Some(name.trim().into()),
                        lage: Some(Pt::new(w(0, "X in m")?, w(1, "Y in m")?)),
                        drehung: Some(w(2, "Drehung in Grad")?),
                        hoehe: Some(w(3, "Höhe in m")?),
                        beheizt: Some(*beheizt),
                    },
                    None => Vorgang::Hinzufuegen {
                        vorbild: vorbild.clone(),
                        gespiegelt: *gespiegelt && vorbild.is_some(),
                        name: name.trim().into(),
                        lage: Pt::new(w(0, "X in m")?, w(1, "Y in m")?),
                        drehung: w(2, "Drehung in Grad")?,
                        hoehe: w(3, "Höhe in m")?,
                    },
                }
            }
            Self::Fuge { a, b, art, breite, stoff } => {
                if a.is_empty() || b.is_empty() {
                    return Err("Beide Häuser wählen.".into());
                }
                Vorgang::Fuge {
                    a: a.clone(),
                    b: b.clone(),
                    art: *art,
                    breite: fuge(*art, breite)?,
                    stoff: stoff.trim().into(),
                }
            }
            Self::Entfernen(v, _) => v.clone(),
        })
    }
}

/// Umriss eines Hauses im Projekt.
struct Umriss {
    kennung: String,
    name: String,
    ring: Vec<Pt>,
    hoehe: f64,
}
struct Lageplan {
    haeuser: Vec<Umriss>,
    fugen: Vec<[Pt; 4]>,
    /// Fläche und Volumen je Fuge.
    maße: Vec<(String, f64, f64)>,
    befunde: Vec<String>,
}
fn lageplan(doc: &Doc, book: &Book) -> Lageplan {
    let g = &book.hausgruppe;
    let umriss = |h: &Haus| {
        let (d, b) = inhalt(doc, book, h);
        let plan = b.house.as_ref().map_or(d, |x| x.doc(d, x.datum.ground));
        let ring = platte::umriss(plan).unwrap_or_default().iter().map(|p| h.projekt(*p)).collect();
        Umriss { kennung: h.kennung.clone(), name: h.name.clone(), ring, hoehe: h.hoehe }
    };
    let (mut fugen, mut maße) = (Vec::new(), Vec::new());
    for f in &g.fugen {
        let m = fuge::messen(doc, book, f);
        maße.push((f.kennung.clone(), m.flaeche(), m.volumen(f.art)));
        fugen.extend(m.laeufe.iter().map(|l| l.grundriss()));
    }
    let haeuser = g.haeuser.iter().map(umriss).collect();
    Lageplan { haeuser, fugen, maße, befunde: befunde(doc, book) }
}

/// Ergebnisse zu genau einem Planstand und einer Eingabe.
struct Bild {
    revision: [u64; 2],
    bisher: Rc<Lageplan>,
    entwurf: Option<R<Vorgang>>,
    vorschau: Option<R<(Wechsel, Lageplan)>>,
}
impl Bild {
    fn gezeigt(&self) -> &Lageplan {
        match &self.vorschau {
            Some(Ok((_, l))) => l,
            _ => &self.bisher,
        }
    }
}

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    /// Gemessene Fugen und Nachbarhäuser für den Grundriss.
    pub(super) stand: RefCell<Option<Rc<super::ansicht::Stand>>>,
    formular: Option<Formular>,
    geladen: Option<Formular>,
    bild: Option<Bild>,
    fehler: String,
    /// Planstand nach dem letzten Schritt aus diesem Bereich.
    letzter: Option<[u64; 2]>,
}
impl Editor {
    /// Eingaben, die noch nicht übernommen sind.
    pub fn pending(&self) -> bool {
        self.open && self.formular.is_some() && self.formular != self.geladen
    }
    fn oeffnen(&mut self, f: Formular) {
        self.geladen = Some(f.clone());
        self.formular = Some(f);
        self.fehler.clear();
    }
    fn beenden(&mut self) {
        self.formular = None;
        self.geladen = None;
        self.fehler.clear();
    }
}

enum Tat {
    Formular(Formular),
    Haus(String),
    Uebernehmen,
    /// Ohne Formular, etwa „Fuge schließen“.
    Sofort(Vorgang),
    Verwerfen,
    Zurueck,
    Schliessen,
}

fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}
fn feld(ui: &mut Ui, name: &str, wert: &mut String, hinweis: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(vec2(170., 30.), Label::new(txt(name)).truncate());
        let r = ui.add_sized(
            vec2((ui.available_width() - 4.).min(210.), 30.),
            TextEdit::singleline(wert).hint_text(hinweis).font(sem(13.)).text_color(INK).margin(Margin::symmetric(8, 6)),
        );
        r.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, name));
    });
}
fn m(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

impl Plan {
    fn hausgruppe_revision(&self) -> [u64; 2] {
        [self.revision.epoch(), self.revision.current()]
    }
    pub(crate) fn hausgruppe_oeffnen(&mut self) {
        if self.hausgruppe.open {
            return;
        }
        if self.tech.pending() || self.proposal.is_some() {
            self.note("Zuerst die Planvorschau abschließen.", true);
            return;
        }
        self.hausgruppe.open = true;
    }
    /// Prüfbild: ausgefülltes Formular für eine Reihe.
    pub(crate) fn hausgruppe_formular_probe(&mut self) {
        self.hausgruppe.oeffnen(Formular::Reihe {
            anzahl: 3,
            muster: Muster::Gespiegelt,
            art: Art::Zweischalig,
            fuge: "40".into(),
            schale: "175".into(),
            hoehen: "0,40; 0".into(),
            stoff: "Mineralwolle".into(),
        });
    }

    /// Rechnet nur bei geändertem Plan oder geänderter Eingabe.
    fn hausgruppe_rechnen(&self, e: &mut Editor) {
        let revision = self.hausgruppe_revision();
        let entwurf = e.formular.as_ref().map(Formular::gelesen);
        let alt = e.bild.take().filter(|b| b.revision == revision);
        if alt.as_ref().is_some_and(|b| b.entwurf == entwurf) {
            e.bild = alt;
            return;
        }
        let bisher = alt.map_or_else(|| Rc::new(lageplan(&self.doc, &self.book)), |b| b.bisher);
        let vorschau = entwurf.as_ref().map(|v| {
            let w = self.hausgruppe_pruefen(v.as_ref().map_err(Clone::clone)?)?;
            let l = lageplan(&w.doc, &w.book);
            Ok((w, l))
        });
        e.bild = Some(Bild { revision, bisher, entwurf, vorschau });
    }

    fn hausgruppe_tat(&mut self, e: &mut Editor, tat: Tat) -> R<()> {
        e.fehler.clear();
        match tat {
            Tat::Formular(f) => {
                if e.pending() {
                    return Err("Zuerst die Eingaben übernehmen oder verwerfen.".into());
                }
                e.oeffnen(f);
            }
            Tat::Haus(k) => {
                if e.pending() {
                    return Err("Zuerst die Eingaben übernehmen oder verwerfen.".into());
                }
                e.beenden();
                self.haus_wechseln(&k);
            }
            Tat::Uebernehmen => {
                self.hausgruppe_rechnen(e);
                let v = e.bild.take().and_then(|b| b.vorschau).ok_or("Die Angaben sind noch nicht vollständig.")?;
                self.hausgruppe_uebernehmen(v?.0)?;
                e.beenden();
                e.letzter = Some(self.hausgruppe_revision());
            }
            Tat::Sofort(v) => {
                self.hausgruppe_setzen(&v)?;
                e.letzter = Some(self.hausgruppe_revision());
            }
            Tat::Verwerfen => e.beenden(),
            Tat::Zurueck => {
                self.history(false);
                e.letzter = None;
            }
            Tat::Schliessen => {}
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn hausgruppe_ui(&mut self, c: &Context) {
        if !self.hausgruppe.open {
            return;
        }
        let mut e = std::mem::take(&mut self.hausgruppe);
        self.hausgruppe_rechnen(&mut e);
        let id = Id::new("hausgruppe");
        let zurueck = e.formular.is_none() && e.letzter == Some(self.hausgruppe_revision());
        let (w, h) = (crate::bereich::breite(c, 600.), crate::bereich::hoehe(c, id, 110., 320.));
        let book = &self.book;
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(w);
            inhalt_zeigen(ui, c, book, vec2(w, h), zurueck, &mut e)
        });
        let ende = antwort.should_close();
        let mut tat = antwort.inner;
        if zurueck && !self.entry.open && !c.wants_keyboard_input() && c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            tat = Some(Tat::Zurueck);
        }
        let zu = ende || matches!(tat, Some(Tat::Schliessen));
        if let Some(t) = tat {
            if let Err(f) = self.hausgruppe_tat(&mut e, t) {
                e.fehler = f;
            }
        }
        if zu {
            if e.pending() {
                e.fehler = "Zuerst die Eingaben übernehmen oder verwerfen.".into();
            } else {
                *e = Editor::default();
            }
        }
        self.hausgruppe = e;
    }

    /// Auswahl „Alle Häuser“ oder ein Haus für Listen und Export. `true`, wenn
    /// ein einzelnes Haus gewählt ist.
    pub(crate) fn hausauswahl(&mut self, ui: &mut Ui) -> bool {
        let g = &self.book.hausgruppe;
        if g.is_empty() {
            return false;
        }
        let umfang = &mut self.out.haeuser.umfang;
        let name = match umfang {
            Umfang::Haus(k) => g.haus(k).map(|h| h.name.as_str()),
            Umfang::Alle => None,
        };
        let jetzt = name.unwrap_or("Alle Häuser").to_owned();
        if name.is_none() {
            *umfang = Umfang::Alle;
        }
        ui.horizontal(|ui| {
            ui.label(txt("Ausgabe für"));
            ComboBox::from_id_salt("ausgabe-haus").selected_text(jetzt).show_ui(ui, |ui| {
                ui.selectable_value(umfang, Umfang::Alle, "Alle Häuser");
                for h in &g.haeuser {
                    ui.selectable_value(umfang, Umfang::Haus(h.kennung.clone()), &h.name);
                }
            });
        });
        ui.add_space(6.);
        matches!(self.out.haeuser.umfang, Umfang::Haus(_))
    }
}

/// Kopf, darunter Lageplan und Spalte. Im schmalen Fenster steht die Spalte
/// unter dem Lageplan.
fn inhalt_zeigen(ui: &mut Ui, c: &Context, book: &Book, g: Vec2, zurueck: bool, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 430.;
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Häuser und Gebäudefugen"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
            let hilfe = "Letzte Änderung aus diesem Bereich zurücknehmen (Strg+Z)";
            if zurueck && ui.add(knopf("Rückgängig", false)).on_hover_text(hilfe).clicked() {
                tat = Some(Tat::Zurueck);
            }
        });
    });
    ui.separator();
    let block = |ui: &mut Ui, groesse: Vec2, add: &mut dyn FnMut(&mut Ui) -> Option<Tat>| {
        ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
            ui.set_width(groesse.x);
            add(ui)
        })
        .inner
    };
    let neu = if g.x < 860. {
        let oben = (g.y * 0.38).max(130.);
        let unten = (g.y - oben - 12.).max(170.);
        let a = block(ui, vec2(g.x, oben), &mut |ui| zeichnen(ui, vec2(g.x, oben), book, e));
        block(ui, vec2(g.x, unten), &mut |ui| spalte(ui, unten, book, e)).or(a)
    } else {
        ui.horizontal_top(|ui| {
            let links = vec2(g.x - SPALTE - 32., g.y);
            let a = block(ui, links, &mut |ui| zeichnen(ui, links, book, e));
            ui.add_space(12.);
            block(ui, vec2(SPALTE, g.y), &mut |ui| spalte(ui, g.y, book, e)).or(a)
        })
        .inner
    };
    if !e.fehler.is_empty() {
        ui.label(RichText::new(e.fehler.as_str()).size(14.).color(RED));
    }
    tat.or(neu)
}

/// Lageplan. Ein Klick öffnet das Haus zum Bearbeiten.
fn zeichnen(ui: &mut Ui, g: Vec2, book: &Book, e: &Editor) -> Option<Tat> {
    let (r, antwort) = ui.allocate_exact_size(g, Sense::click());
    let p = ui.painter().with_clip_rect(r);
    p.rect(r, 9., PAPER, Stroke::new(1f32, EDGE), StrokeKind::Inside);
    let l = e.bild.as_ref()?.gezeigt();
    let ecken = || l.haeuser.iter().flat_map(|h| &h.ring);
    if ecken().next().is_none() {
        let t = if l.haeuser.is_empty() { "Das Projekt hat ein Haus." } else { "Noch keine geschlossenen Außenwände." };
        p.text(r.center(), Align2::CENTER_CENTER, t, sem(14.), SUB);
        return None;
    }
    let (mut lo, mut hi) = (Pt::new(f64::MAX, f64::MAX), Pt::new(f64::MIN, f64::MIN));
    for q in ecken() {
        lo = Pt::new(lo.x.min(q.x), lo.y.min(q.y));
        hi = Pt::new(hi.x.max(q.x), hi.y.max(q.y));
    }
    let frei = (r.size() - vec2(56., 56.)).max(vec2(20., 20.));
    let k = (frei.x / (hi.x - lo.x).max(1.) as f32).min(frei.y / (hi.y - lo.y).max(1.) as f32);
    let mitte = (lo + hi) * 0.5;
    let map = |q: Pt| r.center() + vec2((q.x - mitte.x) as f32, (q.y - mitte.y) as f32) * k;
    let maus = antwort.hover_pos().map(|m| {
        let v = (m - r.center()) / k;
        mitte + Pt::new(v.x as f64, v.y as f64)
    });
    let mut tat = None;
    for h in l.haeuser.iter().filter(|h| h.ring.len() > 2) {
        let aktiv = book.hausgruppe.haus(&h.kennung).is_some_and(|x| x.inhalt.is_none());
        let drin = maus.is_some_and(|q| crate::teilgeschoss::innen(&h.ring, q));
        let farbe = if aktiv { SOFT } else { WHITE };
        for t in platte::dreiecke(&h.ring) {
            p.add(Shape::convex_polygon(t.map(map).to_vec(), farbe, Stroke::NONE));
        }
        let rand = Stroke::new(if aktiv || drin { 2.2f32 } else { 1.2 }, if aktiv { TEAL } else { INK });
        p.add(Shape::closed_line(h.ring.iter().map(|q| map(*q)).collect(), rand));
        let m0 = h.ring.iter().fold(Pt::default(), |s, q| s + *q) * (h.ring.len() as f64).recip();
        p.text(map(m0) - vec2(0., 9.), Align2::CENTER_CENTER, &h.name, sem(14.), INK);
        p.text(map(m0) + vec2(0., 9.), Align2::CENTER_CENTER, format!("Höhe {} m", m(h.hoehe)), sem(12.), SUB);
        if drin && antwort.clicked() && !aktiv && book.hausgruppe.haus(&h.kennung).is_some() {
            tat = Some(Tat::Haus(h.kennung.clone()));
        }
    }
    let [a, b, c] = super::ansicht::FUGE;
    for f in &l.fugen {
        let q = f.map(map);
        p.add(Shape::convex_polygon(q.to_vec(), Color32::from_rgb(a, b, c), Stroke::new(1.6f32, Color32::from_rgb(a, b, c))));
    }
    if matches!(e.bild.as_ref().and_then(|b| b.vorschau.as_ref()), Some(Ok(_))) {
        p.text(r.left_top() + vec2(12., 10.), Align2::LEFT_TOP, "Vorschau", sem(13.), TEAL);
    }
    tat
}

fn spalte(ui: &mut Ui, h: f32, book: &Book, e: &mut Editor) -> Option<Tat> {
    ScrollArea::vertical()
        .id_salt("hausgruppe-spalte")
        .max_height(h)
        .auto_shrink([false, false])
        .show(ui, |ui| if e.formular.is_some() { formular(ui, book, e) } else { uebersicht(ui, book, e) })
        .inner
}

fn uebersicht(ui: &mut Ui, book: &Book, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    let g = &book.hausgruppe;
    if g.is_empty() {
        ui.label(bold("Ein Haus im Projekt", 16.));
        ui.label(txt("Aus dem vorhandenen Haus eine Reihe oder ein Doppelhaus machen. Jedes Haus lässt sich danach für sich ändern."));
        ui.add_space(8.);
        if ui.add(knopf("Reihe oder Doppelhaus …", true)).clicked() {
            tat = Some(Tat::Formular(Formular::reihe()));
        }
        ui.add_space(4.);
        if ui.add(knopf("Freistehendes Haus hinzufügen …", false)).clicked() {
            tat = Some(Tat::Formular(Formular::neues_haus(None)));
        }
        return tat;
    }
    let l = e.bild.as_ref().map(|b| b.bisher.clone());
    ui.label(bold("Häuser", 16.));
    for (i, h) in g.haeuser.iter().enumerate() {
        ui.push_id(&h.kennung, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(&h.name, 14.));
                let mut t = format!("x {} · y {} · Höhe {} m", m(h.lage.x), m(h.lage.y), m(h.hoehe));
                if h.drehung != 0. {
                    t += &format!(" · {}°", text(h.drehung));
                }
                if !h.beheizt {
                    t += " · unbeheizt";
                }
                ui.label(txt(t));
            });
            ui.horizontal(|ui| {
                if h.inhalt.is_none() {
                    ui.label(bold("In der Zeichnung", 13.).color(TEAL));
                } else if ui.button("Öffnen").on_hover_text("Dieses Haus in die Zeichnung holen").clicked() {
                    tat = Some(Tat::Haus(h.kennung.clone()));
                }
                if ui.button("Ändern").clicked() {
                    tat = Some(Tat::Formular(Formular::haus(h, i == 0)));
                }
                if i > 0 && h.inhalt.is_some() && ui.button("Entfernen").clicked() {
                    let frage = format!("{} mit allen Geschossen und Gebäudefugen entfernen.", h.name);
                    tat = Some(Tat::Formular(Formular::Entfernen(Vorgang::Entfernen { haus: h.kennung.clone() }, frage)));
                }
            });
        });
        ui.add_space(4.);
    }
    if ui.add(knopf("Haus hinzufügen …", false)).clicked() {
        tat = Some(Tat::Formular(Formular::neues_haus(aktives(book).map(str::to_owned))));
    }
    ui.add_space(12.);
    ui.label(bold("Haustrennwände", 16.));
    if g.fugen.is_empty() {
        ui.label(txt("Noch keine. Zwei nebeneinanderliegende Häuser mit einer Gebäudefuge verbinden."));
    }
    let name = |k: &str| g.haus(k).map_or("?", |h| h.name.as_str());
    for f in &g.fugen {
        ui.push_id(&f.kennung, |ui| {
            ui.label(bold(format!("{} · {}", name(&f.a), name(&f.b)), 14.));
            let mut t = f.art.titel().to_owned();
            if f.art == Art::Zweischalig {
                let stoff = if f.stoff.is_empty() { "Füllung offen" } else { f.stoff.as_str() };
                t += &format!(" · {} mm · {stoff}", text(f.breite * 1000.));
            }
            if let Some((_, q, v)) = l.iter().flat_map(|l| &l.maße).find(|x| x.0 == f.kennung) {
                t += &format!(" · {} m²", m(*q));
                if *v > 0. {
                    t += &format!(" · {v:.3} m³").replace('.', ",");
                }
            }
            ui.label(txt(t));
            ui.horizontal(|ui| {
                if ui.button("Ändern").clicked() {
                    tat = Some(Tat::Formular(Formular::fuge(f)));
                }
                let hilfe = "Rückt das zweite Haus auf den eingetragenen Abstand";
                if ui.button("Fuge schließen").on_hover_text(hilfe).clicked() {
                    tat = Some(Tat::Sofort(Vorgang::Fuge {
                        a: f.a.clone(),
                        b: f.b.clone(),
                        art: f.art,
                        breite: f.breite,
                        stoff: f.stoff.clone(),
                    }));
                }
                if ui.button("Entfernen").clicked() {
                    tat = Some(Tat::Sofort(Vorgang::FugeEntfernen { fuge: f.kennung.clone() }));
                }
            });
        });
        ui.add_space(4.);
    }
    if g.haeuser.len() > 1 && ui.add(knopf("Haustrennwand festlegen …", false)).clicked() {
        tat = Some(Tat::Formular(Formular::Fuge {
            a: String::new(),
            b: String::new(),
            art: Art::Zweischalig,
            breite: String::new(),
            stoff: String::new(),
        }));
    }
    if let Some(l) = l.filter(|l| !l.befunde.is_empty()) {
        ui.add_space(12.);
        ui.label(bold("Zu prüfen", 16.));
        for t in &l.befunde {
            ui.label(txt(t).color(WARNUNG));
        }
    }
    tat
}

fn art_waehlen(ui: &mut Ui, art: &mut Art) {
    ui.horizontal(|ui| {
        ui.add_sized(vec2(170., 30.), Label::new(txt("Haustrennwand")));
        ui.selectable_value(art, Art::Zweischalig, "zweischalig");
        ui.selectable_value(art, Art::Einschalig, "einschalig");
    });
}
fn haus_waehlen(ui: &mut Ui, titel: &str, g: &Hausgruppe, wahl: &mut String) {
    ui.horizontal(|ui| {
        ui.add_sized(vec2(170., 30.), Label::new(txt(titel)));
        let jetzt = g.haus(wahl).map_or("Haus wählen", |h| h.name.as_str()).to_owned();
        ComboBox::from_id_salt(titel).selected_text(jetzt).show_ui(ui, |ui| {
            for h in &g.haeuser {
                ui.selectable_value(wahl, h.kennung.clone(), &h.name);
            }
        });
    });
}

fn formular(ui: &mut Ui, book: &Book, e: &mut Editor) -> Option<Tat> {
    let g = &book.hausgruppe;
    let f = e.formular.as_mut()?;
    match f {
        Formular::Reihe { anzahl, muster, art, fuge, schale, hoehen, stoff } => {
            ui.label(bold("Reihe oder Doppelhaus", 16.));
            ui.label(txt("Das vorhandene Haus ist das linke. Die weiteren schließen rechts an."));
            ui.add_space(6.);
            ui.horizontal(|ui| {
                ui.add_sized(vec2(170., 30.), Label::new(txt("Häuser insgesamt")));
                ui.add(DragValue::new(anzahl).range(2..=MAX_HAEUSER));
            });
            ui.horizontal(|ui| {
                ui.add_sized(vec2(170., 30.), Label::new(txt("Jedes zweite Haus")));
                ui.selectable_value(muster, Muster::Gespiegelt, "gespiegelt");
                ui.selectable_value(muster, Muster::Gleich, "gleich");
            });
            art_waehlen(ui, art);
            if *art == Art::Zweischalig {
                feld(ui, "Gebäudefuge mm", fuge, "Breite eingeben");
                feld(ui, "Füllung der Fuge", stoff, "offen");
            }
            feld(ui, "Dicke je Schale mm", schale, "wie Außenwand");
            feld(ui, "Höhen ab Haus 2 in m", hoehen, "0,40; 0,80");
        }
        Formular::Haus { kennung, vorbild, gespiegelt, name, werte, beheizt, fest } => {
            ui.label(bold(if kennung.is_some() { "Haus ändern" } else { "Haus hinzufügen" }, 16.));
            ui.add_space(6.);
            if kennung.is_none() && !g.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_sized(vec2(170., 30.), Label::new(txt("Vorbild")));
                    let jetzt = vorbild.as_deref().and_then(|k| g.haus(k)).map_or("Leeres Haus", |h| h.name.as_str());
                    ComboBox::from_id_salt("hausgruppe-vorbild").selected_text(jetzt.to_owned()).show_ui(ui, |ui| {
                        ui.selectable_value(vorbild, None, "Leeres Haus");
                        for h in &g.haeuser {
                            ui.selectable_value(vorbild, Some(h.kennung.clone()), &h.name);
                        }
                    });
                });
                if vorbild.is_some() {
                    ui.checkbox(gespiegelt, "gespiegelt");
                }
            }
            feld(ui, "Name", name, "wird vergeben");
            if *fest {
                ui.label(txt("Das Bezugshaus liegt fest im Projektnullpunkt. Die anderen Häuser dazu verschieben."));
            } else {
                let namen = ["X in m", "Y in m, nach unten", "Drehung in Grad", "Höhe in m"];
                for (n, w) in namen.into_iter().zip(werte) {
                    feld(ui, n, w, "");
                }
            }
            if kennung.is_some() {
                ui.checkbox(beheizt, "beheizt");
            }
        }
        Formular::Fuge { a, b, art, breite, stoff } => {
            ui.label(bold("Haustrennwand", 16.));
            ui.label(txt("Das zweite Haus rückt auf den Abstand, die dahinter angeschlossenen rücken mit."));
            ui.add_space(6.);
            haus_waehlen(ui, "Erstes Haus", g, a);
            haus_waehlen(ui, "Zweites Haus", g, b);
            art_waehlen(ui, art);
            if *art == Art::Zweischalig {
                feld(ui, "Gebäudefuge mm", breite, "Breite eingeben");
                feld(ui, "Füllung der Fuge", stoff, "offen");
            }
        }
        Formular::Entfernen(_, frage) => {
            ui.label(bold("Haus entfernen", 16.));
            ui.label(txt(frage.as_str()));
        }
    }
    let loeschen = matches!(f, Formular::Entfernen(..));
    // Vorschläge für etwas Neues gelten auch ohne eigene Eingabe.
    let neu = matches!(f, Formular::Reihe { .. } | Formular::Haus { kennung: None, .. });
    ui.add_space(8.);
    let mut bereit = false;
    match e.bild.as_ref().and_then(|b| b.vorschau.as_ref()) {
        Some(Err(t)) => {
            ui.label(txt(t).color(WARNUNG));
        }
        Some(Ok((w, l))) => {
            bereit = loeschen || neu || e.formular != e.geladen;
            for t in w.hinweise.iter().chain(&l.befunde) {
                ui.label(txt(t).color(WARNUNG));
            }
        }
        None => {}
    }
    ui.add_space(8.);
    ui.horizontal(|ui| {
        let titel = if loeschen { "Entfernen" } else { "Übernehmen" };
        if ui.add_enabled(bereit, knopf(titel, true)).clicked() {
            return Some(Tat::Uebernehmen);
        }
        ui.add(knopf("Verwerfen", false)).clicked().then_some(Tat::Verwerfen)
    })
    .inner
}
