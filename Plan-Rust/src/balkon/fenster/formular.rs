//! Eingabeformular für genau eine Änderung, mit Vorschau. Zahlen bleiben Text,
//! bis sie lesbar sind. Leere Felder bleiben offen. Startwerte sind
//! Vorschläge, keine Normwerte.
use super::*;
use crate::app::{SUB, TEAL, WARNUNG};
use crate::erschliessung::fenster::formular::{
    abschnitt, geschosswahl, komma, paar, punkte_lesen, punkte_text, punktefeld, raster, textfeld, zahl_lesen,
};

/// So nah rastet ein Klick an der Außenseite einer Wand ein.
const FANG: f64 = 0.25;

/// Klick im Raster von 5 cm. In der Nähe einer Wand gilt ihre Außenseite.
pub(super) fn fang(doc: &Doc, book: &Book, ebene: usize, p: Pt) -> Pt {
    let mut q = raster(p);
    for w in anschluss::aussenflaechen(doc, book, ebene) {
        let zwischen = |v: f64, a: f64, b: f64| v > a.min(b) - FANG && v < a.max(b) + FANG;
        if (w.a.y - w.b.y).abs() < 1e-6 && (p.y - w.a.y).abs() < FANG && zwischen(p.x, w.a.x, w.b.x) {
            q.y = w.a.y;
        }
        if (w.a.x - w.b.x).abs() < 1e-6 && (p.x - w.a.x).abs() < FANG && zwischen(p.y, w.a.y, w.b.y) {
            q.x = w.a.x;
        }
    }
    q
}

fn wahlweise(t: &str, name: &str) -> R<Option<f64>> {
    if t.trim().is_empty() {
        Ok(None)
    } else {
        zahl_lesen(t, name).map(Some)
    }
}
fn feld(v: Option<f64>) -> String {
    v.map_or(String::new(), komma)
}

/// Offen, ausdrücklich keine oder mit Angaben.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stufe {
    #[default]
    Offen,
    Keine,
    Mit,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Lagenfeld {
    stufe: Stufe,
    stoff: String,
    dicke: String,
}
impl Lagenfeld {
    fn aus(l: &Option<Lage>) -> Self {
        match l {
            None => Self::default(),
            Some(Lage::Keine) => Self { stufe: Stufe::Keine, ..Self::default() },
            Some(Lage::Schicht { stoff, dicke }) => {
                Self { stufe: Stufe::Mit, stoff: stoff.clone(), dicke: feld(*dicke) }
            }
        }
    }
    fn lesen(&self, name: &str) -> R<Option<Lage>> {
        Ok(match self.stufe {
            Stufe::Offen => None,
            Stufe::Keine => Some(Lage::Keine),
            Stufe::Mit => Some(Lage::Schicht {
                stoff: self.stoff.trim().into(),
                dicke: wahlweise(&self.dicke, &format!("{name}: Dicke"))?,
            }),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Form {
    id: Option<Kennung>,
    name: String,
    art: Art,
    ebene: usize,
    umriss: String,
    /// Erste Ecke eines Rechtecks aus zwei Klicks.
    ecke: Option<Pt>,
    oberkante: String,
    dicke: String,
    prozent: String,
    nach: usize,
    abdichtung: Lagenfeld,
    belag: Lagenfeld,
    gelaender: Stufe,
    hoehe: String,
    ohne: Vec<usize>,
    lagerung: Option<Lagerung>,
    trennung: String,
    weg: Option<Wasserweg>,
    ziel: String,
    /// Nutzlast, Ausbaulast und Holmlast.
    lasten: [String; 3],
    quelle: String,
    stand: String,
}
impl Form {
    fn angabe(&self) -> R<Angabe> {
        let umriss = punkte_lesen(&self.umriss)?;
        let n = umriss.len();
        if n < 3 {
            return Err("Zwei gegenüberliegende Ecken im Grundriss anklicken oder den Umriss eintragen.".into());
        }
        let prozent = wahlweise(&self.prozent, "Gefälle")?;
        let [nutz, ausbau, holm] = &self.lasten;
        let lasten = Lasten {
            nutzlast: wahlweise(nutz, "Nutzlast")?,
            ausbaulast: wahlweise(ausbau, "Ausbaulast")?,
            holmlast: wahlweise(holm, "Holmlast")?,
            quelle: self.quelle.trim().into(),
            stand: self.stand.trim().into(),
        };
        let leer = [lasten.nutzlast, lasten.ausbaulast, lasten.holmlast].iter().all(Option::is_none)
            && lasten.quelle.is_empty()
            && lasten.stand.is_empty();
        Ok(Angabe {
            name: self.name.trim().into(),
            art: self.art,
            ebene: self.ebene,
            umriss,
            oberkante: zahl_lesen(&self.oberkante, "Oberkante")?,
            dicke: zahl_lesen(&self.dicke, "Plattendicke")?,
            gefaelle: prozent.map(|prozent| Gefaelle { prozent, nach: self.nach.min(n - 1) }),
            abdichtung: self.abdichtung.lesen("Abdichtung")?,
            belag: self.belag.lesen("Belag")?,
            gelaender: match self.gelaender {
                Stufe::Offen => None,
                Stufe::Keine => Some(Gelaender::Keins),
                Stufe::Mit => Some(Gelaender::Gelaender {
                    hoehe: zahl_lesen(&self.hoehe, "Geländerhöhe")?,
                    ohne: self.ohne.iter().copied().filter(|i| *i < n).collect(),
                }),
            },
            lagerung: self.lagerung,
            trennung: match self.lagerung {
                Some(Lagerung::Auskragend) => wahlweise(&self.trennung, "Thermische Trennung")?,
                _ => None,
            },
            entwaesserung: self.weg.map(|weg| Entwaesserung { weg, ziel: self.ziel.trim().into() }),
            lasten: (!leer).then_some(lasten),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Eingabe {
    Balkon(Box<Form>),
    /// Nur Bestätigung mit Vorschau.
    Entfernen { titel: String, bauteil: Kennung },
}

pub(crate) struct Formular {
    eingabe: Eingabe,
    start: Eingabe,
}
impl Formular {
    fn aus(eingabe: Eingabe) -> Self {
        Self { start: eingabe.clone(), eingabe }
    }
    pub(super) fn neu(ebene: usize) -> Self {
        Self::aus(Eingabe::Balkon(Box::new(Form {
            ebene,
            oberkante: "-0,02".into(),
            dicke: "0,20".into(),
            nach: 2,
            ..Default::default()
        })))
    }
    pub(super) fn entfernen(b: &Balkon) -> Self {
        Self::aus(Eingabe::Entfernen { titel: format!("{} entfernen", b.titel()), bauteil: b.kennung() })
    }
    /// Formular mit den Angaben eines vorhandenen Balkons.
    pub(super) fn vorhanden(b: &Balkon) -> Self {
        let a = &b.angabe;
        let (stufe, hoehe, ohne) = match &a.gelaender {
            None => (Stufe::Offen, String::new(), Vec::new()),
            Some(Gelaender::Keins) => (Stufe::Keine, String::new(), Vec::new()),
            Some(Gelaender::Gelaender { hoehe, ohne }) => (Stufe::Mit, komma(*hoehe), ohne.clone()),
        };
        let l = a.lasten.as_ref();
        Self::aus(Eingabe::Balkon(Box::new(Form {
            id: Some(b.kennung()),
            name: a.name.clone(),
            art: a.art,
            ebene: a.ebene,
            umriss: punkte_text(&a.umriss),
            ecke: None,
            oberkante: komma(a.oberkante),
            dicke: komma(a.dicke),
            prozent: feld(a.gefaelle.map(|g| g.prozent)),
            nach: a.gefaelle.map_or(0, |g| g.nach),
            abdichtung: Lagenfeld::aus(&a.abdichtung),
            belag: Lagenfeld::aus(&a.belag),
            gelaender: stufe,
            hoehe,
            ohne,
            lagerung: a.lagerung,
            trennung: feld(a.trennung),
            weg: a.entwaesserung.as_ref().map(|e| e.weg),
            ziel: a.entwaesserung.as_ref().map_or(String::new(), |e| e.ziel.clone()),
            lasten: l.map_or(Default::default(), |l| [l.nutzlast, l.ausbaulast, l.holmlast].map(feld)),
            quelle: l.map_or(String::new(), |l| l.quelle.clone()),
            stand: l.map_or(String::new(), |l| l.stand.clone()),
        })))
    }

    pub(super) fn geaendert(&self) -> bool {
        self.eingabe != self.start
    }
    pub(super) fn gelesen(&self) -> R<Auftrag> {
        match &self.eingabe {
            Eingabe::Balkon(f) => Ok(Auftrag::Balkon { bauteil: f.id, angabe: f.angabe()? }),
            Eingabe::Entfernen { bauteil, .. } => Ok(Auftrag::Entfernen { bauteil: *bauteil }),
        }
    }
    pub(super) fn ebene(&self) -> Option<usize> {
        match &self.eingabe {
            Eingabe::Balkon(f) => Some(f.ebene),
            Eingabe::Entfernen { .. } => None,
        }
    }
    /// Ein neuer Balkon ohne Umriss wechselt mit der gezeigten Ebene.
    pub(super) fn folgen(&mut self, ebene: usize) {
        for e in [&mut self.eingabe, &mut self.start] {
            if let Eingabe::Balkon(f) = e {
                if f.id.is_none() && f.umriss.trim().is_empty() && f.ecke.is_none() {
                    f.ebene = ebene;
                }
            }
        }
    }
    /// Erste Ecke, solange die zweite fehlt.
    pub(super) fn ecke(&self) -> Option<Pt> {
        match &self.eingabe {
            Eingabe::Balkon(f) => f.ecke,
            Eingabe::Entfernen { .. } => None,
        }
    }
    /// Zwei Klicks im Grundriss setzen ein Rechteck.
    pub(super) fn klick(&mut self, p: Pt) {
        let Eingabe::Balkon(f) = &mut self.eingabe else { return };
        match f.ecke.take() {
            Some(a) if (a.x - p.x).abs() >= 0.1 && (a.y - p.y).abs() >= 0.1 => {
                let (lo, hi) = (Pt::new(a.x.min(p.x), a.y.min(p.y)), Pt::new(a.x.max(p.x), a.y.max(p.y)));
                f.umriss = punkte_text(&[lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)]);
                f.ohne.clear();
                // Vorschlag: Das Wasser läuft von der ersten Ecke weg.
                f.nach = if p.y >= a.y { 2 } else { 0 };
            }
            Some(a) => f.ecke = Some(a),
            None => f.ecke = Some(p),
        }
    }
}

pub(super) fn zeigen(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let Editor { formular, bild, verwerfen, .. } = e;
    let f = formular.as_mut()?;
    let bild = bild.as_ref()?;
    let aktion = match &f.eingabe {
        Eingabe::Entfernen { .. } => "Entfernen",
        Eingabe::Balkon(_) => "Übernehmen",
    };
    ScrollArea::vertical()
        .id_salt("balkon-formular")
        .max_height((h - 50.).max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            match &mut f.eingabe {
                Eingabe::Balkon(x) => felder(ui, u.book, x),
                Eingabe::Entfernen { titel, .. } => {
                    ui.label(bold(titel.as_str(), 18.));
                }
            }
            ui.add_space(8.);
            match &bild.vorschau {
                Some(Ok(v)) => {
                    ui.label(txt(format!("Vorschau: {}", v.text)).size(13.).color(TEAL));
                    if let Some(b) = v.balkon.and_then(|k| v.book.balkone.liste.get(&k.0)) {
                        spalte::kennwerte(ui, u.doc, &v.book, b);
                    }
                    for b in &v.befunde {
                        ui.label(txt(format!("{}.", b.text)).size(13.).color(WARNUNG));
                    }
                }
                Some(Err(g)) => {
                    // Ein eben geöffnetes Formular ist noch kein Fehler.
                    let farbe = if f.geaendert() { WARNUNG } else { SUB };
                    ui.label(txt(g.as_str()).size(13.).color(farbe));
                }
                None => {}
            }
        });
    let mut tat = None;
    ui.horizontal_wrapped(|ui| {
        if *verwerfen {
            ui.label(bold("Eingaben verwerfen?", 14.).color(RED));
            if ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
            if ui.add(knopf("Weiter bearbeiten", true)).clicked() {
                tat = Some(Tat::Weiter);
            }
            return;
        }
        if ui.add(knopf("Abbrechen", false)).clicked() {
            tat = Some(Tat::Verwerfen);
        }
        let bereit = matches!(bild.vorschau, Some(Ok(_)));
        if ui.add_enabled(bereit, knopf(aktion, true)).clicked() {
            tat = Some(Tat::Uebernehmen);
        }
    });
    tat
}

fn stufen(ui: &mut Ui, wert: &mut Stufe, keine: &str, mit: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.radio_value(wert, Stufe::Offen, "Noch offen");
        ui.radio_value(wert, Stufe::Keine, keine);
        ui.radio_value(wert, Stufe::Mit, mit);
    });
}
fn lagenfeld(ui: &mut Ui, name: &str, f: &mut Lagenfeld) {
    ui.push_id(name, |ui| {
        ui.label(bold(name, 13.));
        stufen(ui, &mut f.stufe, "Keine Schicht", "Mit Schicht");
        if f.stufe == Stufe::Mit {
            textfeld(ui, &format!("Baustoff {name}"), &format!("Baustoff der Lage {name}"), &mut f.stoff);
            textfeld(ui, &format!("Dicke {name} in m"), "leer, solange offen", &mut f.dicke);
        }
    });
}

fn felder(ui: &mut Ui, b: &Book, f: &mut Form) {
    ui.label(bold(if f.id.is_some() { "Balkon ändern" } else { "Neuer Balkon" }, 18.));
    ui.label(txt("Startwerte sind Vorschläge zum Weiterarbeiten. Leere Felder bleiben offen.").color(SUB));
    ui.horizontal_wrapped(|ui| {
        for a in Art::ALLE {
            ui.radio_value(&mut f.art, a, a.titel());
        }
    });
    textfeld(ui, "Name", "Name des Balkons, wahlweise", &mut f.name);
    let ebenen = b.house.as_ref().map_or(1, |h| h.levels.len());
    geschosswahl(ui, b, "balkon-ebene", "Zugang aus", &mut f.ebene, 0..ebenen);
    abschnitt(ui, "Umriss");
    ui.label(txt(match f.ecke {
        Some(_) => "Jetzt die gegenüberliegende Ecke im Grundriss anklicken.",
        None => "Zwei Klicks im Grundriss setzen ein Rechteck, an Wänden rastet die Außenseite ein. Andere Umrisse als Punkte eintragen.",
    }));
    punktefeld(ui, "Ecken in m", "x; y je Zeile", &mut f.umriss);
    abschnitt(ui, "Platte und Gefälle");
    paar(ui, ("Oberkante in m", &mut f.oberkante), ("Plattendicke in m", &mut f.dicke));
    ui.label(txt("Oberkante des Belags an der höchsten Stelle, bezogen auf den Fertigfußboden. Die Dicke gilt für den Beton an derselben Stelle."));
    textfeld(ui, "Gefälle in %", "leer, solange offen", &mut f.prozent);
    // Kantennamen in der Reihenfolge des Textfelds.
    let kanten = punkte_lesen(&f.umriss).ok().filter(|k| crate::platte::pruefe(k).is_ok()).map(|k| kantennamen(&k));
    if let Some(k) = &kanten {
        f.nach = f.nach.min(k.len() - 1);
        ui.label(bold("Wasser läuft im Plan nach", 13.));
        ui.push_id("balkon-nach", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, name) in k.iter().enumerate() {
                    ui.radio_value(&mut f.nach, i, name.as_str());
                }
            });
        });
    }
    abschnitt(ui, "Aufbau");
    lagenfeld(ui, "Abdichtung", &mut f.abdichtung);
    lagenfeld(ui, "Belag", &mut f.belag);
    abschnitt(ui, "Geländer");
    ui.push_id("balkon-gelaender", |ui| stufen(ui, &mut f.gelaender, "Ohne Geländer", "Mit Geländer"));
    if f.gelaender == Stufe::Mit {
        textfeld(ui, "Höhe über dem Belag in m", "Höhe des Geländers", &mut f.hoehe);
        if let Some(k) = &kanten {
            ui.label(txt("Kanten an Wänden bleiben von selbst frei. Weitere Kanten ohne Geländer:"));
            ui.horizontal_wrapped(|ui| {
                for (i, name) in k.iter().enumerate() {
                    let mut an = f.ohne.contains(&i);
                    if ui.checkbox(&mut an, name.as_str()).changed() {
                        f.ohne.retain(|x| *x != i);
                        if an {
                            f.ohne.push(i);
                            f.ohne.sort_unstable();
                        }
                    }
                }
            });
        }
    }
    abschnitt(ui, "Entwässerung");
    ui.horizontal_wrapped(|ui| {
        ui.radio_value(&mut f.weg, None, "Offen");
        for w in Wasserweg::ALLE {
            ui.radio_value(&mut f.weg, Some(w), w.titel());
        }
    });
    if f.weg.is_some() {
        textfeld(ui, "Wohin", "zum Beispiel Fallrohr Süd", &mut f.ziel);
    }
    abschnitt(ui, "Angaben für das Tragwerk");
    ui.label(txt("Lage und Lasten gehen an das Tragwerk. PLAN bemisst hier nichts."));
    ui.push_id("balkon-lagerung", |ui| {
        ui.radio_value(&mut f.lagerung, None, "Lagerung offen");
        for l in Lagerung::ALLE {
            ui.radio_value(&mut f.lagerung, Some(l), l.titel());
        }
    });
    if f.lagerung == Some(Lagerung::Auskragend) {
        textfeld(ui, "Thermische Trennung in m", "leer, solange offen", &mut f.trennung);
    }
    let [nutz, ausbau, holm] = &mut f.lasten;
    paar(ui, ("Nutzlast in kN/m²", nutz), ("Ausbaulast in kN/m²", ausbau));
    textfeld(ui, "Holmlast in kN/m", "waagrecht am Geländer", holm);
    textfeld(ui, "Quelle der Lasten", "Regelwerk oder Festlegung", &mut f.quelle);
    textfeld(ui, "Stand der Quelle", "Ausgabe oder Datum", &mut f.stand);
}

/// Namen der Kanten in der eingegebenen Reihenfolge, unabhängig vom
/// Umlaufsinn.
fn kantennamen(k: &[Pt]) -> Vec<String> {
    let n = k.len();
    let mut a = Angabe {
        name: String::new(),
        art: Art::Balkon,
        ebene: 0,
        umriss: k.to_vec(),
        oberkante: 0.,
        dicke: 0.2,
        gefaelle: None,
        abdichtung: None,
        belag: None,
        gelaender: None,
        lagerung: None,
        trennung: None,
        entwaesserung: None,
        lasten: None,
    };
    a.umriss = ausrichten(a.umriss);
    let gedreht = a.umriss != k;
    (0..n).map(|i| a.kantenname(if gedreht { (2 * n - 2 - i) % n } else { i })).collect()
}
