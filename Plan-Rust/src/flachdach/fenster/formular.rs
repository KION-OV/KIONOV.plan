//! Eingabeformular für genau eine Änderung, mit Vorschau der Ergebnisse.
use super::*;
use crate::app::{SUB, TEAL, WARNUNG};
use crate::trinkwasser::maske::Maske;

/// Zahl mit Komma. Ein Punkt wird abgelehnt, weil „1.200“ sonst als 1,2
/// gelesen würde.
fn lesen(t: &str, was: &str) -> R<f64> {
    let t = t.trim();
    if t.is_empty() {
        return Err(format!("{was} eingeben."));
    }
    if t.contains('.') {
        return Err(format!("{was} mit Komma und ohne Tausenderpunkt eingeben."));
    }
    t.replace(',', ".").replace('−', "-").parse().ok().filter(|v: &f64| v.is_finite()).ok_or_else(|| format!("{was} als Zahl eingeben."))
}
/// Ungerundet, damit ein erneutes Lesen denselben Wert ergibt.
fn text(v: f64) -> String {
    v.to_string().replace('.', ",")
}
/// Zentimeter genügen für einen Klick im Plan.
fn gerundet(v: f64) -> f64 {
    (v * 100.).round() / 100. + 0.
}
fn maske(form: &Form, b: Option<&Block>) -> Maske {
    let mut m = Maske::default();
    m.laden("flachdach", form, Some(b.unwrap_or(&Block::default())));
    m
}

/// Texte eines Notwegs.
#[derive(Clone, PartialEq)]
pub(crate) struct Wegtexte {
    pub name: String,
    pub art: Wegart,
    pub ort: [String; 2],
    pub breite: String,
    pub hoehe: String,
    pub ueber: String,
}
pub(crate) struct Wegformular {
    id: String,
    pub texte: Wegtexte,
    geladen: Wegtexte,
    maske: Maske,
}
pub(crate) enum Formular {
    /// Gefälle und Mindestdicke, dazu die belegten Angaben zum Dach.
    Gefaelle { neu: bool, texte: [String; 2], geladen: [String; 2], maske: Box<Maske> },
    Notweg(Box<Wegformular>),
    /// Entfernen mit Vorschau. Der Text nennt, was entfällt.
    Entfernen(Vorgang, String),
}

impl Formular {
    pub fn gefaelle(g: Option<&Flachdach>) -> Self {
        let texte = g.map_or_else(Default::default, |g| [text(g.gefaelle), text(g.mindestdicke)]);
        let maske = Box::new(maske(&DACH, g.map(|g| &g.angaben)));
        Self::Gefaelle { neu: g.is_none(), geladen: texte.clone(), texte, maske }
    }
    pub fn notweg(w: Option<&Notweg>) -> Self {
        let texte = match w {
            Some(w) => Wegtexte {
                name: w.name.clone(),
                art: w.art,
                ort: [text(w.ort.x), text(w.ort.y)],
                breite: text(w.breite),
                hoehe: if w.hoehe > 0. { text(w.hoehe) } else { String::new() },
                ueber: text(w.ueber),
            },
            None => Wegtexte {
                name: String::new(),
                art: Wegart::Ueberlauf,
                ort: Default::default(),
                breite: String::new(),
                hoehe: String::new(),
                ueber: String::new(),
            },
        };
        Self::Notweg(Box::new(Wegformular {
            id: w.map(|w| w.id.clone()).unwrap_or_default(),
            geladen: texte.clone(),
            texte,
            maske: maske(&WEG, w.map(|w| &w.angaben)),
        }))
    }

    pub fn geaendert(&self) -> bool {
        match self {
            Self::Gefaelle { texte, geladen, maske, .. } => texte != geladen || maske.geaendert(),
            Self::Notweg(f) => f.texte != f.geladen || f.maske.geaendert(),
            Self::Entfernen(..) => false,
        }
    }
    pub fn weg_id(&self) -> Option<&str> {
        match self {
            Self::Notweg(f) if !f.id.is_empty() => Some(&f.id),
            _ => None,
        }
    }
    /// Eingetragene Lage, auch solange andere Angaben noch fehlen.
    pub fn ort(&self) -> Option<Pt> {
        match self {
            Self::Notweg(f) => Some(Pt::new(lesen(&f.texte.ort[0], "X").ok()?, lesen(&f.texte.ort[1], "Y").ok()?)),
            _ => None,
        }
    }
    pub fn klickhinweis(&self) -> &'static str {
        match self {
            Self::Notweg(f) if f.texte.art == Wegart::Ueberlauf => "Klick nahe der Attika setzt den Notüberlauf",
            Self::Notweg(_) => "Klick auf die Dachfläche setzt den Notablauf",
            _ => "Der Plan zeigt die Vorschau",
        }
    }
    pub fn klick(&mut self, p: Pt) {
        if let Self::Notweg(f) = self {
            f.texte.ort = [text(gerundet(p.x)), text(gerundet(p.y))];
        }
    }

    /// Der Vorgang aus den Eingaben oder der Grund, warum er noch fehlt.
    pub fn gelesen(&self, dach: &str) -> R<Vorgang> {
        let dach = dach.to_string();
        Ok(match self {
            Self::Gefaelle { texte, maske, .. } => Vorgang::Gefaelle {
                dach,
                gefaelle: lesen(&texte[0], "Gefälle in %")?,
                mindestdicke: lesen(&texte[1], "Mindestdicke in mm")?,
                angaben: maske.block(&DACH)?,
            },
            Self::Notweg(f) => {
                let t = &f.texte;
                if t.ort.iter().all(|x| x.trim().is_empty()) {
                    return Err(format!("{}.", self.klickhinweis()));
                }
                let ueberlauf = t.art == Wegart::Ueberlauf;
                let notweg = Notweg {
                    id: f.id.clone(),
                    name: t.name.trim().into(),
                    art: t.art,
                    ort: Pt::new(lesen(&t.ort[0], "X in m")?, lesen(&t.ort[1], "Y in m")?),
                    breite: lesen(&t.breite, if ueberlauf { "Lichte Breite in mm" } else { "Durchmesser in mm" })?,
                    hoehe: if ueberlauf { lesen(&t.hoehe, "Lichte Höhe in mm")? } else { 0. },
                    ueber: lesen(&t.ueber, "Höhe über der Abdichtung in mm")?,
                    angaben: f.maske.block(&WEG)?,
                };
                Vorgang::Notweg { dach, notweg }
            }
            Self::Entfernen(v, _) => v.clone(),
        })
    }
    fn titel(&self) -> (String, &'static str) {
        match self {
            Self::Gefaelle { neu: true, .. } => ("Gefälledämmung anlegen".into(), "Übernehmen"),
            Self::Gefaelle { .. } => ("Gefälle und Angaben".into(), "Übernehmen"),
            Self::Notweg(f) if f.id.is_empty() => ("Neuer Notweg".into(), "Übernehmen"),
            Self::Notweg(f) => (f.geladen.name.clone(), "Übernehmen"),
            Self::Entfernen(_, was) => (format!("{was} entfernen"), "Entfernen"),
        }
    }
}

fn textfeld(ui: &mut Ui, name: &str, hinweis: &str, wert: &mut String, breite: f32) {
    ui.horizontal(|ui| {
        let l = ui.label(bold(name, 12.5));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(TextEdit::singleline(wert).hint_text(hinweis).desired_width(breite)).labelled_by(l.id);
        });
    });
}
/// Zahlenfeld mit der Einheit dahinter.
fn zahlfeld(ui: &mut Ui, name: &str, einheit: &str, wert: &mut String) {
    ui.horizontal(|ui| {
        let l = ui.label(bold(name, 12.5));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_sized([26., 18.], Label::new(txt(einheit).size(13.)));
            ui.add(TextEdit::singleline(wert).desired_width(90.)).labelled_by(l.id);
        });
    });
}

fn felder(ui: &mut Ui, f: &mut Formular) {
    match f {
        Formular::Gefaelle { texte: [gefaelle, dicke], maske, .. } => {
            zahlfeld(ui, "Gefälle zum Ablauf", "%", gefaelle);
            zahlfeld(ui, "Mindestdicke am Ablauf", "mm", dicke);
            ui.label(txt("Gilt für jede Dachfläche. In den Kehlen ist das Gefälle kleiner.").size(12.));
            ui.add_space(8.);
            maske.quelle_merken(&DACH);
            maske.zeigen(ui, &DACH, &[], &[]);
        }
        Formular::Notweg(f) => {
            let t = &mut f.texte;
            ui.horizontal(|ui| {
                for art in Wegart::ALLE {
                    ui.selectable_value(&mut t.art, art, art.name());
                }
            });
            ui.add_space(6.);
            textfeld(ui, "Name", "wird sonst vergeben", &mut t.name, 200.);
            zahlfeld(ui, "X", "m", &mut t.ort[0]);
            zahlfeld(ui, "Y", "m", &mut t.ort[1]);
            if t.art == Wegart::Ueberlauf {
                zahlfeld(ui, "Lichte Breite", "mm", &mut t.breite);
                zahlfeld(ui, "Lichte Höhe", "mm", &mut t.hoehe);
            } else {
                zahlfeld(ui, "Durchmesser", "mm", &mut t.breite);
            }
            zahlfeld(ui, "Höhe über Abdichtung", "mm", &mut t.ueber);
            ui.label(txt("Gemessen an dieser Stelle bis zur Unterkante des Einlaufs.").size(12.));
            ui.add_space(8.);
            f.maske.quelle_merken(&WEG);
            f.maske.zeigen(ui, &WEG, &[], &[]);
        }
        Formular::Entfernen(..) => {}
    }
}

/// Neue Werte neben den bisherigen, soweit sie sich ändern.
fn vergleich(ui: &mut Ui, alt: Option<&Ergebnis>, neu: Option<&Ergebnis>) {
    type Wert = fn(&Ergebnis) -> Option<f64>;
    let zeilen: [(&str, Wert, usize, &str); 6] = [
        ("Größte Dicke", |e| Some(e.stand.keil.groesste * 1000.), 0, "mm"),
        ("Dämmung", |e| Some(e.stand.keil.volumen), 3, "m³"),
        ("Anschlusshöhe über Belag", |e| e.anschluss.map(|a| a * 1000.), 0, "mm"),
        ("Anstau am Ablauf", |e| e.anstau().map(|a| a.0 * 1000.), 0, "mm"),
        ("Wasser bis zum Überlauf", |e| e.anstau().map(|a| a.1), 3, "m³"),
        ("Offene Angaben", |e| Some(e.offen() as f64), 0, ""),
    ];
    for (name, f, stellen, einheit) in zeilen {
        let text = |e: Option<&Ergebnis>| e.map(|e| f(e).map_or("offen".into(), |v| format!("{} {einheit}", zahl(v, stellen)).trim_end().to_string()));
        let (a, n) = (text(alt), text(neu).unwrap_or_else(|| "entfällt".into()));
        let zeile = match a {
            Some(a) if a != n => format!("{name}: {a} → {n}"),
            _ => format!("{name}: {n}"),
        };
        ui.label(txt(zeile).size(13.).color(INK));
    }
}

pub(super) fn zeigen(ui: &mut Ui, h: f32, e: &mut Editor) -> Option<Tat> {
    let Editor { formular, bild, verwerfen, .. } = e;
    let f = formular.as_mut()?;
    let bild = bild.as_ref()?;
    let (titel, aktion) = f.titel();
    ScrollArea::vertical().id_salt("flachdach-formular").max_height((h - 50.).max(110.)).auto_shrink([false, false]).show(ui, |ui| {
        ui.label(bold(titel, 18.));
        felder(ui, f);
        ui.add_space(8.);
        match &bild.vorschau {
            Some(Ok(w)) => {
                ui.label(txt(format!("Vorschau: {}", w.text)).size(13.).color(TEAL));
                vergleich(ui, bild.bisher.as_ref().and_then(|x| x.as_ref().ok()), w.ergebnis.as_ref());
                crate::trinkwasser::nachweis::befunde(ui, w.ergebnis.as_ref().map_or(&[][..], |x| &x.meldungen), None);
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
