//! KOD-05 · Bereich „Kollisionen & Wartungsräume“. Links die Befunde, rechts
//! Einzelheiten, Vorgaben und die Eingabe. Jede Änderung ist ein [`Vorgang`].
use super::{ansicht::farbe, dienst::Dienst, *};
use crate::app::{bold, txt, HAUPT, INK, PAPER, RED, SUB, WARNUNG, WHITE};
use crate::netze::gesamt;
use eframe::egui::*;

const ID: &str = "kollisionen";
mod lage;

#[derive(Default)]
pub(crate) struct Editor {
    pub open: bool,
    pub(super) dienst: Dienst,
    lage: lage::Karte,
    /// Schlüssel des gewählten Befunds.
    pub(super) wahl: Option<String>,
    /// Zuletzt ausgewerteter Planstand und die damals verfallenen Ausnahmen.
    pub(super) gemeldet: Option<[u64; 2]>,
    pub(super) verfallen: Vec<String>,
    /// KOD-06: Seite „Durchbrüche“.
    pub durchbruch: crate::durchbruch::Seite,
    art: Option<Art>,
    nur_offene: bool,
    /// Eingabe und ihr Anfangszustand.
    formular: Option<(Formular, Formular)>,
    verwerfen: bool,
    fehler: String,
}
impl Editor {
    /// Eingaben, die noch nicht übernommen sind.
    pub fn pending(&self) -> bool {
        self.open && (self.durchbruch.pending() || self.formular.as_ref().is_some_and(|(jetzt, anfang)| jetzt != anfang))
    }
    /// Ergebnis genau zu diesem Planstand.
    pub fn befunde(&self, revision: [u64; 2]) -> Option<&Ergebnis> {
        self.dienst.aktuell(revision)
    }
    fn beginnen(&mut self, f: Formular) {
        self.formular = Some((f.clone(), f));
        self.verwerfen = false;
        self.fehler.clear();
    }
    pub(super) fn bereich_bearbeiten(&mut self, id: u32, book: &Book) {
        if let Some(w) = book.kollisionen.bereiche.get(&id) {
            self.beginnen(Formular::bereich(Some(id), Some(w), book));
        }
    }
}

/// Titel, Stand und Fundstelle einer Quelle.
type Quellform = [String; 3];
fn quelle_aus(q: &Quelle) -> Quellform {
    [q.titel.clone(), q.stand.clone(), q.fundstelle.clone()]
}
fn quelle_lesen([titel, stand, fundstelle]: &Quellform) -> Quelle {
    let t = |t: &String| t.trim().to_owned();
    Quelle { titel: t(titel), stand: t(stand), fundstelle: t(fundstelle) }
}
/// Komma als Dezimalzeichen. „1.200“ wäre mehrdeutig und gilt nicht.
pub(crate) fn lesen(t: &str, name: &str) -> R<f64> {
    let t = t.trim().replace('−', "-");
    if t.is_empty() {
        return Err(format!("{name} eingeben."));
    }
    let v = if t.contains('.') { None } else { t.replace(',', ".").parse::<f64>().ok() };
    v.filter(|v| v.is_finite()).ok_or_else(|| format!("{name} als Zahl mit Komma eingeben."))
}
pub(crate) fn schreiben(v: f64) -> String {
    format!("{}", (v * 1e6).round() / 1e6 + 0.).replace('.', ",")
}

const MASSE: [(&str, &str); 6] = [
    ("Breite", "m"),
    ("Tiefe", "m"),
    ("Höhe", "m"),
    ("Unterkante über Fußboden", "m"),
    ("Versatz bis Vorderkante", "m"),
    ("Richtung", "Grad"),
];
const RICHTUNGEN: [(&str, f64); 4] = [("Rechts", 0.), ("Unten", 90.), ("Links", 180.), ("Oben", 270.)];

#[derive(Clone, Debug, PartialEq)]
enum Formular {
    Abstand { netz: String, gegen: Gegen, mm: String, quelle: Quellform },
    Bereich {
        id: Option<u32>,
        name: String,
        zweck: String,
        /// `None` ist eine freie Stelle mit den Werten in `p`.
        anschluss: Option<u32>,
        geschoss: String,
        p: [String; 2],
        /// Reihenfolge wie [`MASSE`]. Leer heißt: noch nicht angegeben.
        masse: [String; 6],
        quelle: Quellform,
    },
    Ausnahme { befund: String, stand: Vec<Beteiligt>, titel: String, begruendung: String, beleg: Quellform, person: String, datum: String },
}
impl Formular {
    fn bereich(id: Option<u32>, w: Option<&Wartungsbereich>, book: &Book) -> Self {
        let hier = book.identity.key(&format!("storey/{}", book.index()));
        let (mut geschoss, mut p, mut anschluss) = (hier, [String::new(), String::new()], None);
        match w.map(|w| &w.ort) {
            Some(Ort::Anschluss(a)) => anschluss = Some(*a),
            Some(Ort::Frei { geschoss: g, p: q }) => (geschoss, p) = (g.clone(), [schreiben(q.x), schreiben(q.y)]),
            None => anschluss = gesamt::anschluesse(book, book.index()).first().map(|a| a.0),
        }
        Self::Bereich {
            id,
            name: w.map_or(String::new(), |w| w.name.clone()),
            zweck: w.map_or(String::new(), |w| w.zweck.clone()),
            anschluss,
            geschoss,
            p,
            masse: w.map_or_else(Default::default, |w| {
                [w.breite, w.tiefe, w.hoehe, w.unterkante, w.versatz, w.richtung].map(schreiben)
            }),
            quelle: w.map_or_else(Default::default, |w| quelle_aus(&w.quelle)),
        }
    }
    fn gelesen(&self) -> R<Vorgang> {
        Ok(match self {
            Self::Abstand { netz, gegen, mm, quelle } => Vorgang::AbstandSetzen {
                netz: netz.clone(),
                gegen: *gegen,
                mm: lesen(mm, "Mindestabstand")?,
                quelle: quelle_lesen(quelle),
            },
            Self::Bereich { id, name, zweck, anschluss, geschoss, p, masse, quelle } => {
                let mut m = [0.; 6];
                for ((wert, text), (was, _)) in m.iter_mut().zip(masse).zip(MASSE) {
                    *wert = lesen(text, was)?;
                }
                let ort = match anschluss {
                    Some(a) => Ort::Anschluss(*a),
                    None => Ort::Frei { geschoss: geschoss.clone(), p: Pt::new(lesen(&p[0], "X")?, lesen(&p[1], "Y")?) },
                };
                let [breite, tiefe, hoehe, unterkante, versatz, richtung] = m;
                let angabe = Wartungsbereich {
                    name: name.trim().into(),
                    zweck: zweck.trim().into(),
                    ort,
                    richtung,
                    versatz,
                    breite,
                    tiefe,
                    hoehe,
                    unterkante,
                    quelle: quelle_lesen(quelle),
                };
                Vorgang::BereichSetzen { bereich: *id, angabe }
            }
            Self::Ausnahme { befund, begruendung, beleg, person, datum, .. } => Vorgang::AusnahmeEintragen {
                befund: befund.clone(),
                begruendung: begruendung.clone(),
                beleg: quelle_lesen(beleg),
                person: person.clone(),
                datum: datum.clone(),
            },
        })
    }
}

enum Tat {
    Waehlen(String),
    Formular(Formular),
    Vorgang(Vorgang),
    Uebernehmen,
    Verwerfen,
    Weiter,
    Zeigen(usize, String),
    Netz,
    Schliessen,
    /// KOD-06: Seite wechseln, Anfrage beginnen und Schritte der Anfrage.
    Seite(bool),
    Anfordern(String),
    Durchbruch(crate::durchbruch::Tat),
}

pub(crate) fn knopf(text: &str, haupt: bool) -> Button<'static> {
    Button::new(bold(text, 13.).color(if haupt { WHITE } else { INK }))
        .fill(if haupt { HAUPT } else { PAPER })
        .min_size(vec2(0., 36.))
        .corner_radius(9)
}

impl Plan {
    pub(crate) fn kollision_oeffnen(&mut self, befund: Option<String>) {
        if self.proposal.is_some() || self.job.is_some() || self.tech.pending() {
            self.note("Zuerst die laufende Änderung abschließen.", true);
            return;
        }
        self.kollision.open = true;
        self.kollision.wahl = befund.or(self.kollision.wahl.take());
    }

    fn kollision_tat(&mut self, tat: Tat) -> R<()> {
        self.kollision.fehler.clear();
        match tat {
            Tat::Waehlen(k) => {
                if self.kollision.pending() {
                    self.kollision.verwerfen = true;
                } else {
                    self.kollision.formular = None;
                    self.kollision.wahl = Some(k);
                }
            }
            Tat::Formular(mut f) => {
                if let Formular::Ausnahme { befund, stand, .. } = &mut f {
                    let b = befund_finden(befund, &self.doc, &self.book)?;
                    *stand = pruefung::beteiligte(&b, &self.doc, &self.book)?;
                }
                self.kollision.beginnen(f);
            }
            Tat::Vorgang(v) => {
                v.ausfuehren(self)?;
            }
            Tat::Uebernehmen => {
                let (f, _) = self.kollision.formular.as_ref().ok_or("Es gibt keine Eingabe.")?;
                if let Formular::Ausnahme { befund, stand, .. } = f {
                    let b = befund_finden(befund, &self.doc, &self.book)?;
                    if &pruefung::beteiligte(&b, &self.doc, &self.book)? != stand {
                        return Err("Der Bezug hat sich geändert. Den aktuellen Befund erneut prüfen.".into());
                    }
                }
                f.gelesen()?.ausfuehren(self)?;
                self.kollision.formular = None;
                self.kollision.verwerfen = false;
            }
            Tat::Verwerfen => {
                self.kollision.formular = None;
                self.kollision.durchbruch.verwerfen();
                self.kollision.verwerfen = false;
            }
            Tat::Weiter => self.kollision.verwerfen = false,
            Tat::Zeigen(ix, k) => {
                if ix != self.book.index() && !self.switch_floor(ix) {
                    return Err("Das Geschoss lässt sich gerade nicht wechseln.".into());
                }
                self.kollision.wahl = Some(k);
                self.kollision.open = false;
                self.fit = true;
            }
            Tat::Netz => {
                self.kollision.open = false;
                self.run_entry_action(crate::einstieg::Action::Network);
            }
            Tat::Schliessen => self.kollision.open = false,
            Tat::Seite(durchbruch) => {
                if self.kollision.pending() {
                    self.kollision.verwerfen = true;
                } else {
                    self.kollision.formular = None;
                    self.kollision.durchbruch.verwerfen();
                    self.kollision.durchbruch.offen = durchbruch;
                }
            }
            Tat::Anfordern(k) => self.kollision.durchbruch.anfordern(&k, &self.doc, &self.book)?,
            Tat::Durchbruch(t) => {
                let waehlt = matches!(t, crate::durchbruch::Tat::Waehlen(_) | crate::durchbruch::Tat::Zeigen(_));
                if waehlt && self.kollision.pending() {
                    self.kollision.verwerfen = true;
                } else {
                    self.durchbruch_tat(t)?;
                    self.kollision.verwerfen = false;
                }
            }
        }
        Ok(())
    }

    /// Einmal je Bild.
    pub(crate) fn kollision_ui(&mut self, c: &Context) {
        if !self.kollision.open {
            return;
        }
        let id = Id::new(ID);
        let breite = if self.kollision.durchbruch.offen {
            crate::bereich::breite(c, 600.)
        } else {
            crate::bereich::arbeitsbreite(c, 600.)
        };
        let flaeche = vec2(breite, crate::bereich::hoehe(c, id, 170., 300.));
        let revision = self.modellrevision();
        self.durchbruch_nachfuehren(revision); // KOD-06
        let mut e = std::mem::take(&mut self.kollision);
        let antwort = crate::bereich::show(c, id, |ui| {
            ui.set_width(flaeche.x);
            inhalt(ui, c, flaeche, self, revision, &mut e)
        });
        let ende = antwort.should_close() || matches!(antwort.inner, Some(Tat::Schliessen));
        self.kollision = e;
        if ende {
            if self.kollision.pending() {
                self.kollision.verwerfen = true;
            } else {
                self.kollision.formular = None;
                self.kollision.durchbruch.verwerfen();
                self.kollision.open = false;
            }
        } else if let Some(tat) = antwort.inner {
            if let Err(f) = self.kollision_tat(tat) {
                self.kollision.fehler = f;
            }
        }
    }
}

fn inhalt(ui: &mut Ui, c: &Context, flaeche: Vec2, plan: &Plan, revision: [u64; 2], e: &mut Editor) -> Option<Tat> {
    let book = &plan.book;
    let mut tat = None;
    ui.horizontal(|ui| {
        ui.label(crate::bereich::titel(c, "Kollisionen & Wartungsräume"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(knopf("Schließen", false)).clicked() {
                tat = Some(Tat::Schliessen);
            }
        });
    });
    let leer = Ergebnis::default();
    // Der Dienst bleibt während des Zeichnens beiseite, damit die Liste das
    // Ergebnis lesen und der Editor sich trotzdem ändern kann.
    let dienst = std::mem::take(&mut e.dienst);
    let r = dienst.aktuell(revision).unwrap_or(&leer);
    ui.horizontal_wrapped(|ui| {
        if let Some(f) = dienst.fehler(revision) {
            ui.label(bold(f, 14.).color(RED));
        } else if dienst.aktuell(revision).is_none() {
            ui.spinner();
            ui.label(txt("Die Prüfung läuft im Hintergrund.").size(13.));
        } else if r.strecken == 0 && r.bereiche == 0 {
            ui.label(txt("Im Leitungsnetz gibt es noch keine Strecke und keinen Wartungsbereich.").size(13.));
            if ui.button("Leitungsnetz öffnen").clicked() {
                tat = Some(Tat::Netz);
            }
        } else {
            ui.label(bold(r.text(), 14.));
            if ui.button("Prüfbericht kopieren").clicked() {
                c.copy_text(r.bericht(book));
            }
            ui.label(txt(r.umfang()).size(13.));
        }
    });
    if !e.fehler.is_empty() {
        ui.label(txt(&e.fehler).size(13.).color(RED));
    }
    // KOD-06: Anfragen stehen auf einer eigenen Seite.
    let durchbruch = e.durchbruch.offen;
    ui.horizontal_wrapped(|ui| {
        let anfragen = format!("Durchbrüche {}", book.durchbruchsanfragen.liste.len());
        for (titel, ziel) in [(format!("Befunde {}", r.befunde.len()), false), (anfragen, true)] {
            if ui.selectable_label(durchbruch == ziel, txt(titel).size(14.).color(INK)).clicked() && durchbruch != ziel {
                tat = Some(Tat::Seite(ziel));
            }
        }
    });
    ui.separator();
    if durchbruch {
        if e.verwerfen {
            tat = nachfrage(ui).or(tat);
        }
        let flaeche = flaeche - vec2(0., 34.);
        tat = plan.durchbruch_seite(ui, flaeche, &mut e.durchbruch).map(Tat::Durchbruch).or(tat);
        e.dienst = dienst;
        return tat;
    }
    let aktuell = dienst.aktuell(revision).is_some() && (r.strecken>0 || r.bereiche>0 || !r.befunde.is_empty());
    let mit_karte = aktuell && flaeche.x >= 1410.;
    let kompakt = |ui:&mut Ui,e:&mut Editor| {
        let mut tat=rechts(ui,book,e,r);
        if aktuell && !mit_karte && e.formular.is_none() {
            ui.separator();
            CollapsingHeader::new("Fundstellen im Geschoss")
                .default_open(flaeche.x>=860. && flaeche.y>=475.)
                .show(ui, |ui| {
                    tat = lage::zeichnen(ui,plan,e,r,(flaeche.y*0.68).clamp(380.,690.)).or(tat.take());
                });
        }
        tat
    };
    if mit_karte {
        let links = (flaeche.x * 0.26).clamp(350.,630.);
        let details = (flaeche.x * 0.285).clamp(385.,650.);
        let bild = flaeche.x - links - details - 4. * ui.spacing().item_spacing.x - 26.;
        ui.horizontal_top(|ui| {
            spalte(ui, "befunde", vec2(links, flaeche.y), |ui| {
                tat = liste(ui, book, e, r).or(tat.take());
            });
            ui.separator();
            spalte(ui, "lage", vec2(bild, flaeche.y), |ui| {
                tat = lage::zeichnen(ui, plan,e,r,flaeche.y).or(tat.take());
            });
            ui.separator();
            spalte(ui, "rechts", vec2(details, flaeche.y), |ui| {
                tat = rechts(ui,book,e,r).or(tat.take());
            });
        });
    } else if flaeche.x < 860. {
        spalte(ui, "befunde", vec2(flaeche.x, flaeche.y * 0.42), |ui| {
            tat = liste(ui, book, e, r).or(tat.take());
        });
        ui.separator();
        spalte(ui, "rechts", vec2(flaeche.x, flaeche.y * 0.52), |ui| {
            tat = kompakt(ui,e).or(tat.take());
        });
    } else {
        ui.horizontal_top(|ui| {
            spalte(ui, "befunde", vec2(flaeche.x * 0.44, flaeche.y), |ui| {
                tat = liste(ui, book, e, r).or(tat.take());
            });
            ui.separator();
            spalte(ui, "rechts", vec2(flaeche.x * 0.52, flaeche.y), |ui| {
                tat = kompakt(ui,e).or(tat.take());
            });
        });
    }
    e.dienst = dienst;
    tat
}
pub(crate) fn spalte(ui: &mut Ui, name: &str, groesse: Vec2, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(groesse, Layout::top_down(Align::Min), |ui| {
        ui.set_width(groesse.x);
        ScrollArea::vertical()
            .id_salt((ID, name))
            .max_height(groesse.y)
            .auto_shrink([false, false])
            .show(ui, add);
    });
}

fn liste(ui: &mut Ui, book: &Book, e: &mut Editor, r: &Ergebnis) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut e.art, None, "Alle");
        for a in Art::ALLE {
            ui.selectable_value(&mut e.art, Some(a), format!("{} {}", a.titel(), r.zahl(a)));
        }
        ui.checkbox(&mut e.nur_offene, "Nur offene");
    });
    let sichtbar = |b: &&Befund| e.art.is_none_or(|a| a == b.art) && (!e.nur_offene || b.zustand.offen());
    let mut leer = true;
    for b in r.befunde.iter().filter(sichtbar) {
        leer = false;
        let text = txt(format!("{}\n{} · {} · {}", b.titel, book.level_name(b.ix), b.art.titel(), b.zustand.titel())).size(13.);
        let gewaehlt = e.wahl.as_ref() == Some(&b.schluessel);
        let farbe = if b.zustand.offen() { INK } else { farbe(&b.zustand) };
        if ui.selectable_label(gewaehlt, text.color(farbe)).clicked() {
            tat = Some(Tat::Waehlen(b.schluessel.clone()));
        }
    }
    if leer {
        ui.label(txt("Kein Befund in dieser Auswahl.").size(13.));
    }
    if !r.durchgaenge.is_empty() {
        ui.collapsing(format!("Hergestellte Durchbrüche · {}",r.durchgaenge.len()), |ui| {
            for t in &r.durchgaenge { ui.label(txt(t).size(13.)); }
        });
    }
    if !r.luecken.is_empty() {
        ui.add_space(8.);
        ui.label(bold(format!("Nicht vollständig geprüft · {}", r.luecken.len()), 14.).color(WARNUNG));
        for l in &r.luecken {
            ui.label(txt(l).size(13.));
        }
    }
    tat
}

fn rechts(ui: &mut Ui, book: &Book, e: &mut Editor, r: &Ergebnis) -> Option<Tat> {
    if e.formular.is_some() {
        return eingabe(ui, book, e);
    }
    let gewaehlt = r.befunde.iter().find(|b| Some(&b.schluessel) == e.wahl.as_ref());
    let tat = gewaehlt.filter(|b| e.art.is_none_or(|a| a == b.art) && (!e.nur_offene || b.zustand.offen()))
        .and_then(|b| einzelheiten(ui, book, b));
    vorgaben(ui, book, r).or(tat)
}

fn einzelheiten(ui: &mut Ui, book: &Book, b: &Befund) -> Option<Tat> {
    let mut tat = None;
    ui.label(bold(&b.titel, 16.));
    ui.label(txt(format!("{} · {}", b.art.titel(), b.zustand.titel())).size(13.).color(farbe(&b.zustand)));
    ui.label(txt(&b.text).size(14.).color(INK));
    ui.label(txt(b.lage(book)).size(13.));
    ui.label(txt(&b.schluessel).size(12.).color(SUB));
    let ausnahme = book.kollisionen.ausnahmen.get(&b.schluessel);
    if let Some(a) = ausnahme {
        ui.add_space(6.);
        ui.label(txt(format!("Ausnahme: {}", a.begruendung)).size(14.).color(INK));
        ui.label(txt(format!("Geprüft von {} am {} · Beleg: {}", a.person, a.datum, a.beleg.kurz())).size(13.));
    }
    ui.horizontal_wrapped(|ui| {
        // KOD-06: Aus der Überschneidung wird eine Anfrage an das Tragwerk.
        if let Zustand::Durchbruch(id, _) = b.zustand {
            if ui.add(knopf(&format!("{} öffnen", crate::durchbruch::kennung(id)), true)).clicked() {
                tat = Some(Tat::Durchbruch(crate::durchbruch::Tat::Waehlen(id)));
            }
        } else if b.art == Art::Ueberschneidung
            && !b.teile[1].0.starts_with("route/")
            && !gesamt::eigener_koerper(&b.teile[1].0)
            && b.teile[1].0 != book.identity.key("roof-slab")
            && ui.add(knopf("Durchbruch anfragen …", true)).clicked()
        {
            tat = Some(Tat::Anfordern(b.schluessel.clone()));
        }
        if ui.add(knopf("Im Grundriss zeigen", false)).clicked() {
            tat = Some(Tat::Zeigen(b.ix, b.schluessel.clone()));
        }
        let text = if ausnahme.is_some() { "Erneut prüfen …" } else { "Ausnahme eintragen …" };
        if ui.add(knopf(text, false)).clicked() {
            // Begründung und Beleg gelten für den alten Stand und werden
            // deshalb nicht übernommen.
            tat = Some(Tat::Formular(Formular::Ausnahme {
                befund: b.schluessel.clone(),
                stand: Vec::new(),
                titel: b.titel.clone(),
                begruendung: String::new(),
                beleg: Default::default(),
                person: String::new(),
                datum: crate::bestand::ansicht::heute(),
            }));
        }
        if ausnahme.is_some() && ui.add(knopf("Ausnahme entfernen", false)).clicked() {
            tat = Some(Tat::Vorgang(Vorgang::AusnahmeEntfernen { befund: b.schluessel.clone() }));
        }
    });
    ui.separator();
    tat
}

fn vorgaben(ui: &mut Ui, book: &Book, r: &Ergebnis) -> Option<Tat> {
    let a = &book.kollisionen;
    let mut tat = None;
    ui.label(bold("Wartungsbereiche", 14.));
    for (id, w) in &a.bereiche {
        ui.push_id(("bereich", id), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(format!("{} · {} · {}", kennung(*id), w.name, w.zweck)).size(13.).color(INK));
                if ui.button("Ändern …").clicked() {
                    tat = Some(Tat::Formular(Formular::bereich(Some(*id), Some(w), book)));
                }
                if ui.button("Entfernen").clicked() {
                    tat = Some(Tat::Vorgang(Vorgang::BereichEntfernen { bereich: *id }));
                }
            });
        });
    }
    if ui.add(knopf("Wartungsbereich …", false)).clicked() {
        tat = Some(Tat::Formular(Formular::bereich(None, None, book)));
    }
    ui.add_space(10.);
    ui.label(bold("Mindestabstände", 14.));
    for m in &a.abstaende {
        ui.push_id(("abstand", &m.netz, m.gegen), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(format!("{} · {} mm · {}", m.titel(), zahl(m.mm), m.quelle.kurz())).size(13.).color(INK));
                if ui.button("Ändern …").clicked() {
                    tat = Some(Tat::Formular(Formular::Abstand {
                        netz: m.netz.clone(),
                        gegen: m.gegen,
                        mm: schreiben(m.mm),
                        quelle: quelle_aus(&m.quelle),
                    }));
                }
                if ui.button("Entfernen").clicked() {
                    tat = Some(Tat::Vorgang(Vorgang::AbstandEntfernen { netz: m.netz.clone(), gegen: m.gegen }));
                }
            });
        });
    }
    if ui.add(knopf("Mindestabstand …", false)).clicked() {
        let netz = gesamt::strecken(book).0.first().map_or_else(|| "power".to_owned(), |s| s.netz.clone());
        tat = Some(Tat::Formular(Formular::Abstand {
            netz,
            gegen: Gegen::Bauteil,
            mm: String::new(),
            quelle: Default::default(),
        }));
    }
    if !r.erledigt.is_empty() {
        ui.add_space(10.);
        ui.label(bold("Ausnahmen ohne aktuellen Befund · nicht wirksam", 14.));
        for k in r.erledigt.iter().filter(|k| a.ausnahmen.contains_key(*k)) {
            let teile: Vec<&str> = a.ausnahmen[k].teile.iter().map(|t| t.name.as_str()).collect();
            ui.push_id(k, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(txt(teile.join(" · ")).size(13.));
                    if ui.button("Entfernen").clicked() {
                        tat = Some(Tat::Vorgang(Vorgang::AusnahmeEntfernen { befund: k.clone() }));
                    }
                });
            });
        }
    }
    ui.add_space(10.);
    ui.label(txt("Fremde IFC-Modelle prüft KIONOV.coordinate.").color(SUB));
    tat
}

pub(crate) fn feld(ui: &mut Ui, name: &str, text: &mut String, einheit: &str) {
    ui.label(txt(name).size(13.));
    ui.horizontal(|ui| {
        ui.add(TextEdit::singleline(text).desired_width(if einheit.is_empty() { 260. } else { 90. }));
        ui.label(txt(einheit));
    });
    ui.end_row();
}
fn quellfelder(ui: &mut Ui, q: &mut Quellform, was: &str) {
    for (name, text) in [was, "Stand oder Datum", "Fundstelle (freiwillig)"].into_iter().zip(q) {
        feld(ui, name, text, "");
    }
}

fn eingabe(ui: &mut Ui, book: &Book, e: &mut Editor) -> Option<Tat> {
    let mut tat = None;
    let (f, _) = e.formular.as_mut()?;
    ui.label(bold(
        match &*f {
            Formular::Abstand { .. } => "Mindestabstand".to_owned(),
            Formular::Bereich { id: Some(id), .. } => format!("Wartungsbereich {}", kennung(*id)),
            Formular::Bereich { .. } => "Neuer Wartungsbereich".to_owned(),
            Formular::Ausnahme { titel, .. } => format!("Ausnahme · {titel}"),
        },
        16.,
    ));
    Grid::new("kollision-eingabe").num_columns(2).spacing([12., 8.]).show(ui, |ui| match f {
        Formular::Abstand { netz, gegen, mm, quelle } => {
            ui.label(txt("Leitungsnetz").size(13.));
            ComboBox::from_id_salt("abstand-netz").selected_text(netztitel(netz).unwrap_or("Wählen")).show_ui(ui, |ui| {
                for (k, titel) in gesamt::netze() {
                    ui.selectable_value(netz, k, titel);
                }
            });
            ui.end_row();
            ui.label(txt("Abstand").size(13.));
            ui.horizontal(|ui| {
                for g in Gegen::ALLE {
                    ui.selectable_value(gegen, g, g.titel());
                }
            });
            ui.end_row();
            feld(ui, "Mindestens", mm, "mm");
            quellfelder(ui, quelle, "Quelle der Vorgabe");
        }
        Formular::Bereich { name, zweck, anschluss, p, masse, quelle, .. } => {
            feld(ui, "Name", name, "");
            feld(ui, "Zweck", zweck, "");
            ui.label(txt("Bezug").size(13.));
            let punkte = gesamt::anschluesse(book, book.index());
            let gewaehlt = match anschluss {
                None => "Freie Stelle".to_owned(),
                Some(a) => gesamt::anschluss(book, *a).map_or_else(|| "Anschluss fehlt".to_owned(), |x| x.2),
            };
            ComboBox::from_id_salt("bereich-ort").width(260.).selected_text(gewaehlt).show_ui(ui, |ui| {
                ui.selectable_value(anschluss, None, "Freie Stelle");
                for (id, titel) in punkte {
                    ui.selectable_value(anschluss, Some(id), titel);
                }
            });
            ui.end_row();
            if anschluss.is_none() {
                for (name, text) in ["X im Plan", "Y im Plan"].into_iter().zip(p) {
                    feld(ui, name, text, "m");
                }
            }
            for ((was, einheit), text) in MASSE.into_iter().zip(masse.iter_mut()) {
                feld(ui, was, text, einheit);
            }
            ui.label("");
            ui.horizontal(|ui| {
                for (titel, grad) in RICHTUNGEN {
                    if ui.selectable_label(masse[5] == schreiben(grad), titel).clicked() {
                        masse[5] = schreiben(grad);
                    }
                }
            });
            ui.end_row();
            quellfelder(ui, quelle, "Quelle der Maße");
        }
        Formular::Ausnahme { begruendung, beleg, person, datum, .. } => {
            ui.label(txt("Begründung").size(13.));
            ui.add(TextEdit::multiline(begruendung).desired_rows(3).desired_width(260.));
            ui.end_row();
            quellfelder(ui, beleg, "Beleg");
            feld(ui, "Geprüft von", person, "");
            feld(ui, "Datum", datum, "");
        }
    });
    if matches!(f, Formular::Ausnahme { .. }) {
        ui.label(txt("Die Ausnahme verfällt, sobald sich ein beteiligtes Bauteil ändert.").size(13.));
    }
    ui.add_space(8.);
    ui.horizontal_wrapped(|ui| {
        if ui.add(knopf("Übernehmen", true)).clicked() {
            tat = Some(Tat::Uebernehmen);
        }
        if ui.add(knopf("Abbrechen", false)).clicked() {
            tat = Some(Tat::Verwerfen);
        }
    });
    if e.verwerfen {
        tat = nachfrage(ui).or(tat);
    }
    tat
}
fn nachfrage(ui: &mut Ui) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(txt("Die Eingabe ist noch nicht übernommen.").size(13.).color(WARNUNG));
        if ui.button("Verwerfen").clicked() {
            tat = Some(Tat::Verwerfen);
        }
        if ui.button("Weiter bearbeiten").clicked() {
            tat = Some(Tat::Weiter);
        }
    });
    tat
}
