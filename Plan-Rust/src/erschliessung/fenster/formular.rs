//! Eingabeformulare für genau eine Änderung, mit Vorschau. Zahlen bleiben
//! Text, bis sie lesbar sind. Startwerte sind Vorschläge, keine Normwerte.
use super::*;
use crate::app::{SUB, TEAL, WARNUNG};
use crate::barrierefrei::wege::Groesse;

/// Raster für Klicks im Grundriss.
const RASTER: f64 = 0.05;

/// Zahl mit Komma. Ein Punkt wird abgelehnt, weil „1.200“ sonst als 1,2
/// gelesen würde.
pub(crate) fn zahl_lesen(t: &str, name: &str) -> R<f64> {
    let t = t.trim();
    if t.is_empty() {
        return Err(format!("{name} eingeben."));
    }
    let v = if t.contains('.') { None } else { t.replace(',', ".").parse::<f64>().ok() };
    v.filter(|v| v.is_finite())
        .ok_or_else(|| format!("{name} als Zahl mit Komma eingeben, ohne Tausenderpunkt."))
}
/// Kürzeste Schreibweise, mindestens zwei Nachkommastellen.
pub(crate) fn komma(v: f64) -> String {
    let kurz = zahl(v, 6);
    let kurz = kurz.trim_end_matches('0');
    let stellen = kurz.split(',').nth(1).map_or(0, str::len).max(2);
    zahl(v, stellen)
}
pub(crate) fn punkte_text(p: &[Pt]) -> String {
    p.iter().map(|p| format!("{}; {}", komma(p.x), komma(p.y))).collect::<Vec<_>>().join("\n")
}
/// Ein Punkt je Zeile, x und y durch Strichpunkt getrennt.
pub(crate) fn punkte_lesen(t: &str) -> R<Vec<Pt>> {
    t.lines()
        .filter(|z| !z.trim().is_empty())
        .enumerate()
        .map(|(i, z)| {
            let name = format!("Punkt {}", i + 1);
            let (x, y) = z.split_once(';').ok_or_else(|| format!("{name} als „x; y“ in Metern eingeben."))?;
            Ok(Pt::new(zahl_lesen(x, &name)?, zahl_lesen(y, &name)?))
        })
        .collect()
}
pub(crate) fn raster(p: Pt) -> Pt {
    let r = |v: f64| ((v / RASTER).round() * RASTER * 1e3).round() / 1e3;
    Pt::new(r(p.x), r(p.y))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Seitenschutz {
    #[default]
    Keins,
    Handlauf,
    Gelaender,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Rampenform {
    id: Option<u32>,
    name: String,
    von: usize,
    /// Höhe im selben Geschoss statt ins Geschoss darüber.
    im_geschoss: bool,
    hoehe: String,
    punkte: String,
    breite: String,
    lauf: String,
    podest: String,
    dicke: String,
    schutz: Seitenschutz,
    schutzhoehe: String,
    grenze: bool,
    steigung: String,
    quelle: String,
    stand: String,
}
impl Rampenform {
    fn lesen(&self) -> R<Auftrag> {
        let punkte = punkte_lesen(&self.punkte)?;
        if punkte.len() < 2 {
            return Err("Die Lauflinie im Grundriss anklicken, vom unteren zum oberen Ende.".into());
        }
        let schutzhoehe = || zahl_lesen(&self.schutzhoehe, "Höhe von Handlauf oder Geländer");
        Ok(Auftrag::Rampe {
            bauteil: self.id.map(Bauteil::Rampe),
            angabe: Rampenangabe {
                name: self.name.trim().into(),
                von: self.von,
                hoehe: if self.im_geschoss { Some(zahl_lesen(&self.hoehe, "Höhe")?) } else { None },
                punkte,
                breite: zahl_lesen(&self.breite, "Breite")?,
                lauf: zahl_lesen(&self.lauf, "Größte Lauflänge")?,
                podest: zahl_lesen(&self.podest, "Podestlänge")?,
                dicke: zahl_lesen(&self.dicke, "Dicke")?,
                gelaender: match self.schutz {
                    Seitenschutz::Keins => Gelaender::Keins,
                    Seitenschutz::Handlauf => Gelaender::Handlauf { hoehe: schutzhoehe()? },
                    Seitenschutz::Gelaender => Gelaender::Gelaender { hoehe: schutzhoehe()? },
                },
                grenze: if self.grenze {
                    Some(Grenze {
                        steigung: zahl_lesen(&self.steigung, "Größte Steigung")?,
                        quelle: self.quelle.trim().into(),
                        stand: self.stand.trim().into(),
                    })
                } else {
                    None
                },
            },
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Schachtform {
    id: Option<u32>,
    name: String,
    aufzug: bool,
    von: usize,
    bis: usize,
    kontur: String,
    /// Erste Ecke eines Rechtecks aus zwei Klicks.
    ecke: Option<Pt>,
    wand: String,
    /// Kabinenbreite, Kabinentiefe, Türbreite, Türhöhe, Grube, Kopf, freie
    /// Fläche.
    zahlen: [String; 7],
    /// Dicke von Grubensohle und Grubenwänden, leer ist offen.
    grubenbau: [String; 2],
    /// Leere Eingaben erhalten die offene Prüfung älterer Projekte.
    schutzraum: [String; 3],
    tuerseite: usize,
    /// Zwischengeschosse ohne Halt.
    ohne: Vec<usize>,
}
impl Schachtform {
    fn angabe(&self) -> R<Schachtangabe> {
        let kontur = punkte_lesen(&self.kontur)?;
        if kontur.len() < 3 {
            return Err("Zwei gegenüberliegende Ecken im Grundriss anklicken oder die lichte Kontur eintragen.".into());
        }
        let [b, t, tb, th, g, k, v] = &self.zahlen;
        let wahlweise = |t: &str, name: &str| {
            if t.trim().is_empty() { Ok(None) } else { zahl_lesen(t, name).map(Some) }
        };
        let aufzug = if self.aufzug {
            Some(Aufzug {
                kabine_breite: zahl_lesen(b, "Kabinenbreite")?,
                kabine_tiefe: zahl_lesen(t, "Kabinentiefe")?,
                tuerseite: self.tuerseite.min(kontur.len() - 1),
                tuer_breite: zahl_lesen(tb, "Lichte Türbreite")?,
                tuer_hoehe: zahl_lesen(th, "Türhöhe")?,
                halte: (self.von..=self.bis).filter(|i| self.haelt(*i)).collect(),
                grube: zahl_lesen(g, "Schachtgrube")?,
                sohle: wahlweise(&self.grubenbau[0], "Dicke der Grubensohle")?,
                grubenwand: wahlweise(&self.grubenbau[1], "Dicke der Grubenwände")?,
                kopf: zahl_lesen(k, "Schachtkopf")?,
                vorplatz: zahl_lesen(v, "Freie Fläche vor der Tür")?,
                vorplatzhoehe: if self.schutzraum.iter().all(|w| w.trim().is_empty()) {
                    None
                } else {
                    let [hoehe, quelle, stand] = &self.schutzraum;
                    let wert = Vorplatzhoehe {
                        hoehe: zahl_lesen(hoehe, "Freie Höhe am Aufzugsvorplatz")?,
                        quelle: quelle.trim().to_owned(),
                        stand: stand.trim().to_owned(),
                    };
                    wert.pruefen()?;
                    Some(wert)
                },
            })
        } else {
            None
        };
        Ok(Schachtangabe {
            name: self.name.trim().into(),
            von: self.von,
            bis: self.bis,
            kontur,
            wand: zahl_lesen(&self.wand, "Wanddicke")?,
            aufzug,
        })
    }
    fn haelt(&self, i: usize) -> bool {
        i == self.von || i == self.bis || !self.ohne.contains(&i)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Eingabe {
    Rampe(Box<Rampenform>),
    Schacht(Box<Schachtform>),
    /// Nur Bestätigung mit Vorschau.
    Auftrag { titel: String, aktion: &'static str, auftrag: Auftrag },
}

pub(crate) struct Formular {
    eingabe: Eingabe,
    start: Eingabe,
}
impl Formular {
    fn neu(eingabe: Eingabe) -> Self {
        Self { start: eingabe.clone(), eingabe }
    }
    pub(super) fn auftrag(titel: String, aktion: &'static str, auftrag: Auftrag) -> Self {
        Self::neu(Eingabe::Auftrag { titel, aktion, auftrag })
    }
    pub(super) fn rampe_neu(b: &Book, ebene: usize, punkt: Option<Pt>) -> Self {
        let oben = b.house.as_ref().map_or(1, |h| h.levels.len());
        let f = Rampenform {
            von: ebene,
            im_geschoss: ebene + 1 >= oben,
            breite: "1,50".into(),
            lauf: "6,00".into(),
            podest: "1,50".into(),
            dicke: "0,20".into(),
            schutz: Seitenschutz::Handlauf,
            schutzhoehe: "0,90".into(),
            ..Default::default()
        };
        let mut f = Self::neu(Eingabe::Rampe(Box::new(f)));
        if let Some(p) = punkt {
            f.klick(p);
        }
        f
    }
    pub(super) fn schacht_neu(b: &Book, ebene: usize, aufzug: bool, punkt: Option<Pt>) -> Self {
        let oben = b.house.as_ref().map_or(1, |h| h.levels.len()).saturating_sub(1);
        let f = Schachtform {
            aufzug,
            von: ebene.min(oben.saturating_sub(1)),
            bis: oben,
            wand: "0,20".into(),
            zahlen: ["1,10", "1,40", "0,90", "2,10", "1,20", "3,40", "1,50"].map(String::from),
            ..Default::default()
        };
        let mut f = Self::neu(Eingabe::Schacht(Box::new(f)));
        if let Some(p) = punkt {
            f.klick(p);
        }
        f
    }
    /// Formular mit den Angaben eines vorhandenen Bauteils.
    pub(super) fn vorhanden(b: &Book, bauteil: Bauteil) -> Option<Self> {
        let e = &b.erschliessung;
        Some(Self::neu(match bauteil {
            Bauteil::Rampe(id) => {
                let a = &e.rampen.get(&id)?.angabe;
                let g = a.grenze.as_ref();
                Eingabe::Rampe(Box::new(Rampenform {
                    id: Some(id),
                    name: a.name.clone(),
                    von: a.von,
                    im_geschoss: a.hoehe.is_some(),
                    hoehe: a.hoehe.map_or(String::new(), komma),
                    punkte: punkte_text(&a.punkte),
                    breite: komma(a.breite),
                    lauf: komma(a.lauf),
                    podest: komma(a.podest),
                    dicke: komma(a.dicke),
                    schutz: match a.gelaender {
                        Gelaender::Keins => Seitenschutz::Keins,
                        Gelaender::Handlauf { .. } => Seitenschutz::Handlauf,
                        Gelaender::Gelaender { .. } => Seitenschutz::Gelaender,
                    },
                    schutzhoehe: a.gelaender.hoehe().map_or("0,90".into(), komma),
                    grenze: g.is_some(),
                    steigung: g.map_or(String::new(), |g| komma(g.steigung)),
                    quelle: g.map_or(String::new(), |g| g.quelle.clone()),
                    stand: g.map_or(String::new(), |g| g.stand.clone()),
                }))
            }
            Bauteil::Schacht(id) => {
                let a = &e.schaechte.get(&id)?.angabe;
                let Eingabe::Schacht(leer) = Self::schacht_neu(b, a.von, a.aufzug.is_some(), None).eingabe else {
                    return None;
                };
                let x = a.aufzug.as_ref();
                Eingabe::Schacht(Box::new(Schachtform {
                    id: Some(id),
                    name: a.name.clone(),
                    aufzug: x.is_some(),
                    von: a.von,
                    bis: a.bis,
                    kontur: punkte_text(&a.kontur),
                    ecke: None,
                    wand: komma(a.wand),
                    zahlen: x.map_or(leer.zahlen.clone(), |x| {
                        [x.kabine_breite, x.kabine_tiefe, x.tuer_breite, x.tuer_hoehe, x.grube, x.kopf, x.vorplatz]
                            .map(komma)
                    }),
                    grubenbau: x.map_or(Default::default(), |x| {
                        [x.sohle, x.grubenwand].map(|d| d.map_or(String::new(), komma))
                    }),
                    schutzraum: x.and_then(|a| a.vorplatzhoehe.as_ref()).map_or_else(Default::default, |w| {
                        [komma(w.hoehe), w.quelle.clone(), w.stand.clone()]
                    }),
                    tuerseite: x.map_or(0, |x| x.tuerseite),
                    ohne: x.map_or_else(Vec::new, |x| (a.von..=a.bis).filter(|i| !x.halte.contains(i)).collect()),
                }))
            }
        }))
    }

    pub(super) fn geaendert(&self) -> bool {
        self.eingabe != self.start
    }
    pub(super) fn gelesen(&self, _: &Book) -> R<Auftrag> {
        match &self.eingabe {
            Eingabe::Rampe(f) => f.lesen(),
            Eingabe::Schacht(f) => {
                Ok(Auftrag::Schacht { bauteil: f.id.map(Bauteil::Schacht), angabe: f.angabe()? })
            }
            Eingabe::Auftrag { auftrag, .. } => Ok(auftrag.clone()),
        }
    }
    /// Geschoss, auf dem das Bauteil beginnt.
    pub(super) fn ebene(&self) -> Option<usize> {
        match &self.eingabe {
            Eingabe::Rampe(f) => Some(f.von),
            Eingabe::Schacht(f) => Some(f.von),
            Eingabe::Auftrag { .. } => None,
        }
    }
    /// Punkte für die Zeichnung, solange die Eingabe noch nicht vollständig ist.
    pub(in crate::erschliessung) fn punkte(&self) -> Vec<Pt> {
        match &self.eingabe {
            Eingabe::Rampe(f) => punkte_lesen(&f.punkte).unwrap_or_default(),
            Eingabe::Schacht(f) => f.ecke.into_iter().collect(),
            Eingabe::Auftrag { .. } => Vec::new(),
        }
    }
    /// Klick im Grundriss. Die Rampe erhält den nächsten Punkt der Lauflinie,
    /// der Schacht ein Rechteck aus zwei Ecken.
    pub(super) fn klick(&mut self, p: Pt) {
        let p = raster(p);
        match &mut self.eingabe {
            Eingabe::Rampe(f) => {
                let Ok(mut k) = punkte_lesen(&f.punkte) else { return };
                let p = match k.last() {
                    Some(a) if (p.x - a.x).abs() >= (p.y - a.y).abs() => Pt::new(p.x, a.y),
                    Some(a) => Pt::new(a.x, p.y),
                    None => p,
                };
                if k.last() != Some(&p) {
                    k.push(p);
                    f.punkte = punkte_text(&k);
                }
            }
            Eingabe::Schacht(f) => match f.ecke.take() {
                Some(a) if (a.x - p.x).abs() >= 0.1 && (a.y - p.y).abs() >= 0.1 => {
                    let (lo, hi) = (Pt::new(a.x.min(p.x), a.y.min(p.y)), Pt::new(a.x.max(p.x), a.y.max(p.y)));
                    f.kontur = punkte_text(&[lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)]);
                }
                Some(a) => f.ecke = Some(a),
                None => f.ecke = Some(p),
            },
            Eingabe::Auftrag { .. } => {}
        }
    }
}

pub(super) fn zeigen(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let Editor { formular, bild, verwerfen, .. } = e;
    let f = formular.as_mut()?;
    let bild = bild.as_ref()?;
    let aktion = match &f.eingabe {
        Eingabe::Auftrag { aktion, .. } => *aktion,
        _ => "Übernehmen",
    };
    ScrollArea::vertical()
        .id_salt("erschliessung-formular")
        .max_height((h - 50.).max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            match &mut f.eingabe {
                Eingabe::Rampe(x) => rampenfelder(ui, u.book, x),
                Eingabe::Schacht(x) => schachtfelder(ui, u.book, x),
                Eingabe::Auftrag { titel, .. } => {
                    ui.label(bold(titel.as_str(), 18.));
                }
            }
            ui.add_space(8.);
            match &bild.vorschau {
                Some(Ok(v)) => {
                    ui.label(txt(format!("Vorschau: {}", v.text)).size(13.).color(TEAL));
                    if let Some(b) = v.bauteil {
                        spalte::kennwerte(ui, &v.book, b);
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

pub(crate) fn textfeld(ui: &mut Ui, name: &str, hinweis: &str, wert: &mut String) {
    let l = ui.label(bold(name, 13.));
    ui.add(TextEdit::singleline(wert).hint_text(hinweis).desired_width(300.)).labelled_by(l.id);
}
/// Zwei kurze Zahlenfelder nebeneinander.
pub(crate) fn paar(ui: &mut Ui, a: (&str, &mut String), b: (&str, &mut String)) {
    ui.horizontal(|ui| {
        for (name, wert) in [a, b] {
            ui.vertical(|ui| {
                ui.set_width(180.);
                let l = ui.label(bold(name, 13.));
                ui.add(TextEdit::singleline(wert).hint_text(name).desired_width(150.)).labelled_by(l.id);
            });
        }
    });
}
pub(crate) fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(10.);
    ui.label(bold(text, 15.));
}
fn vorschlag(ui: &mut Ui) {
    ui.label(txt("Startwerte sind Vorschläge zum Weiterarbeiten, keine Normwerte.").color(SUB));
}
pub(crate) fn geschosswahl(ui: &mut Ui, b: &Book, id: &str, name: &str, wert: &mut usize, bereich: std::ops::Range<usize>) {
    ui.label(bold(name, 13.));
    ComboBox::from_id_salt(id).selected_text(befund::geschoss(b, *wert)).width(300.).show_ui(ui, |ui| {
        for i in bereich {
            ui.selectable_value(wert, i, befund::geschoss(b, i));
        }
    });
}
fn anzahl(b: &Book) -> usize {
    b.house.as_ref().map_or(1, |h| h.levels.len())
}
pub(crate) fn punktefeld(ui: &mut Ui, name: &str, hinweis: &str, wert: &mut String) {
    let l = ui.label(bold(name, 13.));
    ui.add(TextEdit::multiline(wert).hint_text(hinweis).desired_rows(3).desired_width(300.)).labelled_by(l.id);
}

fn rampenfelder(ui: &mut Ui, b: &Book, f: &mut Rampenform) {
    ui.label(bold(if f.id.is_some() { "Rampe ändern" } else { "Neue Rampe" }, 18.));
    vorschlag(ui);
    textfeld(ui, "Name", "Name der Rampe, wahlweise", &mut f.name);
    geschosswahl(ui, b, "rampe-von", "Beginnt in", &mut f.von, 0..anzahl(b));
    ui.radio_value(&mut f.im_geschoss, false, "Führt ins Geschoss darüber");
    ui.radio_value(&mut f.im_geschoss, true, "Überwindet eine Höhe im selben Geschoss");
    if f.im_geschoss {
        textfeld(ui, "Höhe in m", "Höhe über dem Fußboden", &mut f.hoehe);
    }
    abschnitt(ui, "Lauflinie");
    ui.label(txt("Klicks im Grundriss setzen die Punkte vom unteren zum oberen Ende. Jeder Richtungswechsel wird ein Podest."));
    punktefeld(ui, "Punkte in m", "x; y je Zeile", &mut f.punkte);
    ui.horizontal_wrapped(|ui| {
        let da = !f.punkte.trim().is_empty();
        if ui.add_enabled(da, Button::new("Letzten Punkt entfernen")).clicked() {
            let mut z: Vec<&str> = f.punkte.trim_end().lines().collect();
            z.pop();
            f.punkte = z.join("\n");
        }
        if ui.add_enabled(da, Button::new("Lauflinie leeren")).clicked() {
            f.punkte.clear();
        }
    });
    abschnitt(ui, "Maße");
    paar(ui, ("Breite in m", &mut f.breite), ("Dicke in m", &mut f.dicke));
    paar(ui, ("Größte Lauflänge in m", &mut f.lauf), ("Podestlänge in m", &mut f.podest));
    ui.label(txt("Nach der größten Lauflänge folgt ein Podest. Die Steigung ergibt sich aus Höhe und Lauflänge."));
    abschnitt(ui, "Seiten");
    ui.horizontal_wrapped(|ui| {
        ui.radio_value(&mut f.schutz, Seitenschutz::Keins, "Ohne");
        ui.radio_value(&mut f.schutz, Seitenschutz::Handlauf, "Handlauf");
        ui.radio_value(&mut f.schutz, Seitenschutz::Gelaender, "Geländer");
    });
    if f.schutz != Seitenschutz::Keins {
        textfeld(ui, "Höhe über der Rampe in m", "Höhe des Handlaufs", &mut f.schutzhoehe);
    }
    abschnitt(ui, "Größte Steigung");
    ui.checkbox(&mut f.grenze, "Mit einem Grenzwert vergleichen");
    if f.grenze {
        textfeld(ui, "Größte Steigung in %", "Steigung in %", &mut f.steigung);
        textfeld(ui, "Quelle", "Regelwerk oder Festlegung", &mut f.quelle);
        textfeld(ui, "Stand der Quelle", "Ausgabe oder Datum", &mut f.stand);
        // Der Wert aus BAA-03 steht dort als Höhe je Meter Länge.
        if let Ok(g) = b.barrierefrei.wege.grenze(b, Groesse::Rampensteigung) {
            if ui.button("Aus der Barrierefreiheit übernehmen").clicked() {
                (f.steigung, f.quelle, f.stand) = (komma(g.wert * 100.), g.fundstelle.clone(), g.stand.clone());
            }
        }
    }
}

fn schachtfelder(ui: &mut Ui, b: &Book, f: &mut Schachtform) {
    let neu = f.id.is_none();
    ui.label(bold(if neu { "Neuer Schacht" } else { "Schacht ändern" }, 18.));
    vorschlag(ui);
    ui.horizontal_wrapped(|ui| {
        ui.radio_value(&mut f.aufzug, true, "Aufzug");
        ui.radio_value(&mut f.aufzug, false, "Installationen");
    });
    textfeld(ui, "Name", "Name des Schachts, wahlweise", &mut f.name);
    let n = anzahl(b);
    geschosswahl(ui, b, "schacht-von", "Von", &mut f.von, 0..n);
    geschosswahl(ui, b, "schacht-bis", "Bis", &mut f.bis, 0..n);
    abschnitt(ui, "Lichte Kontur");
    ui.label(txt(match f.ecke {
        Some(_) => "Jetzt die gegenüberliegende Ecke im Grundriss anklicken.",
        None => "Zwei Klicks im Grundriss setzen ein Rechteck. Andere Konturen als Punkte eintragen.",
    }));
    punktefeld(ui, "Ecken in m", "x; y je Zeile", &mut f.kontur);
    textfeld(ui, "Wanddicke in m, 0 bei vorhandenen Wänden", "Wanddicke", &mut f.wand);
    if !f.aufzug {
        return;
    }
    let [kb, kt, tb, th, _, _, platz] = &mut f.zahlen;
    abschnitt(ui, "Kabine und Tür");
    paar(ui, ("Kabinenbreite in m", kb), ("Kabinentiefe in m", kt));
    paar(ui, ("Lichte Türbreite in m", tb), ("Türhöhe in m", th));
    if let Some(a) = kontur_angabe(&f.kontur) {
        let ecken = a.kontur.len();
        f.tuerseite = f.tuerseite.min(ecken - 1);
        ui.label(bold("Türseite im Plan", 13.));
        ui.horizontal_wrapped(|ui| {
            for i in 0..ecken {
                ui.radio_value(&mut f.tuerseite, i, a.seitenname(i));
            }
        });
    }
    textfeld(ui, "Freie Fläche vor der Tür in m", "Tiefe, mindestens Türbreite quer dazu", platz);
    abschnitt(ui, "Vorplatz an allen Halten");
    let [hoehe, quelle, stand] = &mut f.schutzraum;
    textfeld(ui, "Freie Höhe über Fußboden in m", "Ohne Angabe offen", hoehe);
    textfeld(ui, "Quelle der freien Höhe", "Dokument oder Projektvorgabe", quelle);
    textfeld(ui, "Stand der Quelle", "Datum oder Ausgabe", stand);
    if f.schutzraum.iter().all(|wert|wert.trim().is_empty()) {
        ui.label(txt("Die Fläche bleibt eingezeichnet. Die Kollisionsprüfung kennt noch keine freie Höhe.").color(WARNUNG));
    } else if ui.button("Angabe zur Höhe entfernen").clicked() {
        f.schutzraum = Default::default();
    }
    abschnitt(ui, "Halte");
    for i in (f.von..=f.bis.max(f.von)).rev().filter(|i| *i < n) {
        let ende = i == f.von || i == f.bis;
        let mut an = f.haelt(i);
        if ui.add_enabled(!ende, Checkbox::new(&mut an, befund::geschoss(b, i))).changed() {
            f.ohne.retain(|x| *x != i);
            if !an {
                f.ohne.push(i);
            }
        }
    }
    let [.., grube, kopf, _] = &mut f.zahlen;
    paar(ui, ("Schachtgrube in m", grube), ("Schachtkopf in m", kopf));
    ui.label(txt("Grube unter dem untersten, Kopf über dem Fußboden des obersten Halts, nach Angabe des Herstellers."));
    let [sohle, wand] = &mut f.grubenbau;
    paar(ui, ("Grubensohle in m", sohle), ("Grubenwände in m", wand));
    ui.label(txt("Die Grube schneidet die Bodenplatte aus. Leere Felder bleiben offen, leere Grubenwände folgen der Wanddicke."));
}

/// Kontur für die Seitennamen, in der Reihenfolge des Textfelds.
fn kontur_angabe(t: &str) -> Option<Schachtangabe> {
    let kontur = punkte_lesen(t).ok().filter(|k| crate::platte::pruefe(k).is_ok())?;
    Some(Schachtangabe { name: String::new(), von: 0, bis: 1, kontur, wand: 0., aufzug: None })
}
