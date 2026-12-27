//! Eingabeformular für genau eine Änderung, mit Vorschau der Ergebnisse.
use super::*;
use crate::app::{SUB, TEAL, WARNUNG};
use crate::gruendach::ergebnis::zahl;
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
/// Zentimeter genügen für einen Klick im Grundriss.
fn gerundet(v: f64) -> f64 {
    (v * 100.).round() / 100. + 0.
}

/// Texte einer begrünten Fläche.
#[derive(Clone, PartialEq)]
pub(crate) struct Feldtexte {
    pub name: String,
    pub art: Art,
    pub dicken: [String; 5],
    /// Schubschwellen: Abstand in m, Höhe und Breite in mm. Leer heißt keine.
    pub schwellen: [String; 3],
    /// Eigener Umriss statt des übrigen Dachs.
    pub eigen: bool,
    /// Eine Ecke je Zeile als „x; y“ in Metern.
    pub ecken: String,
    pub wechseln: bool,
}
pub(crate) struct Feldformular {
    id: String,
    /// Name des unpassenden und Schlüssel des passenden Dachtyps.
    dachtyp: Option<(&'static str, &'static Dachtyp)>,
    pub texte: Feldtexte,
    geladen: Feldtexte,
    maske: Maske,
}
pub(crate) struct Lochformular {
    id: String,
    /// Name, X, Y, Breite, Tiefe.
    pub texte: [String; 5],
    geladen: [String; 5],
}

pub(crate) enum Formular {
    Feld(Box<Feldformular>),
    /// Kiesdicke, dann Höhe und Breite des Randprofils, alles in mm.
    Angaben { texte: [String; 3], geladen: [String; 3], attika: bool, maske: Box<Maske> },
    Durchdringung(Box<Lochformular>),
    /// Entfernen mit Vorschau. Der Text nennt, was entfällt.
    Entfernen(Vorgang, String),
}

/// Zusammengehörige Zahlen: alle leer heißt nicht vorhanden.
fn gruppe<const N: usize>(texte: &[String; N], namen: [&str; N]) -> R<Option<[f64; N]>> {
    if texte.iter().all(|t| t.trim().is_empty()) {
        return Ok(None);
    }
    let mut out = [0.; N];
    for ((o, t), name) in out.iter_mut().zip(texte).zip(namen) {
        *o = lesen(t, name)?;
    }
    Ok(Some(out))
}
fn maske(form: &Form, b: &Block) -> Maske {
    let mut m = Maske::default();
    m.laden("gruendach", form, Some(b));
    m
}

impl Formular {
    pub fn feld(d: &Dach, f: &Feld) -> Self {
        let ecken: Vec<String> = f.umriss.iter().map(|p| format!("{}; {}", text(p.x), text(p.y))).collect();
        let texte = Feldtexte {
            name: f.name.clone(),
            art: f.art,
            dicken: f.schichten.werte().map(|v| if v > 0. { text(v) } else { String::new() }),
            schwellen: f.schwellen.map_or_else(Default::default, |s| [s.abstand, s.hoehe, s.breite].map(text)),
            eigen: !f.umriss.is_empty(),
            ecken: ecken.join("\n"),
            wechseln: false,
        };
        let typ = d.dachtyp();
        Self::Feld(Box::new(Feldformular {
            id: f.id.clone(),
            dachtyp: (!geeignet(typ)).then(|| (typ.name, passender_typ(&d.typ))),
            geladen: texte.clone(),
            texte,
            maske: maske(&FELD, &f.angaben),
        }))
    }
    pub fn neues_feld(d: &Dach, g: &Gruendach) -> Self {
        let f = Feld {
            id: String::new(),
            name: format!("Begrünung {}", g.felder.len() + 1),
            art: Art::Extensiv,
            umriss: Vec::new(),
            schichten: Schichten::default(),
            schwellen: None,
            angaben: Block::default(),
        };
        let mut neu = Self::feld(d, &f);
        if let Self::Feld(x) = &mut neu {
            // Das übrige Dach kann nur eine Fläche belegen.
            x.texte.eigen = g.felder.iter().any(|f| f.umriss.is_empty());
            x.geladen = x.texte.clone();
        }
        neu
    }
    pub fn angaben(d: &Dach, g: &Gruendach) -> Self {
        let kies = if g.kies > 0. { text(g.kies) } else { String::new() };
        let [hoehe, breite] = g.rand.map_or_else(Default::default, |r| [r.hoehe, r.breite].map(text));
        let texte = [kies, hoehe, breite];
        Self::Angaben { geladen: texte.clone(), texte, attika: d.attika.is_some(), maske: Box::new(maske(&DACH, &g.angaben)) }
    }
    pub fn durchdringung(x: Option<&Durchdringung>) -> Self {
        let texte = x.map_or_else(Default::default, |x| [x.name.clone(), text(x.ort.x), text(x.ort.y), text(x.breite), text(x.tiefe)]);
        let id = x.map(|x| x.id.clone()).unwrap_or_default();
        Self::Durchdringung(Box::new(Lochformular { id, geladen: texte.clone(), texte }))
    }

    pub fn geaendert(&self) -> bool {
        match self {
            Self::Feld(f) => f.texte != f.geladen || f.maske.geaendert(),
            Self::Angaben { texte, geladen, maske, .. } => texte != geladen || maske.geaendert(),
            Self::Durchdringung(x) => x.texte != x.geladen,
            Self::Entfernen(..) => false,
        }
    }
    pub fn feld_id(&self) -> Option<&str> {
        match self {
            Self::Feld(f) => Some(&f.id),
            _ => None,
        }
    }
    /// Lesbare Ecken des Umrisses für den Grundriss.
    pub fn ecken(&self) -> Vec<Pt> {
        match self {
            Self::Feld(f) if f.texte.eigen => f.texte.ecken.lines().filter_map(|z| ecke(z).ok()).collect(),
            _ => Vec::new(),
        }
    }
    pub fn klickhinweis(&self) -> &'static str {
        match self {
            Self::Feld(f) if f.texte.eigen => "Klick setzt die nächste Ecke des Umrisses",
            Self::Durchdringung(_) => "Klick setzt die Mitte der Durchdringung",
            _ => "Der Grundriss zeigt die Vorschau",
        }
    }
    pub fn klick(&mut self, p: Pt) {
        let (x, y) = (text(gerundet(p.x)), text(gerundet(p.y)));
        match self {
            Self::Feld(f) if f.texte.eigen => {
                let t = &mut f.texte.ecken;
                if !t.is_empty() && !t.ends_with('\n') {
                    t.push('\n');
                }
                t.push_str(&format!("{x}; {y}"));
            }
            Self::Durchdringung(l) => {
                l.texte[1] = x;
                l.texte[2] = y;
            }
            _ => {}
        }
    }

    /// Der Vorgang aus den Eingaben oder der Grund, warum er noch fehlt.
    pub fn gelesen(&self, dach: &str) -> R<Vorgang> {
        let dach = dach.to_string();
        Ok(match self {
            Self::Feld(f) => {
                let t = &f.texte;
                let mut dicken = [0.; 5];
                for ((wert, text), (key, name)) in dicken.iter_mut().zip(&t.dicken).zip(LAGEN) {
                    if key == "substrat" || !text.trim().is_empty() {
                        *wert = lesen(text, &format!("{name} in mm"))?;
                    }
                }
                let umriss = if t.eigen {
                    let zeilen = t.ecken.lines().filter(|z| !z.trim().is_empty());
                    let ecken = zeilen.map(ecke).collect::<R<Vec<Pt>>>()?;
                    if ecken.len() < 3 {
                        return Err("Mindestens drei Ecken im Grundriss anklicken oder eintragen.".into());
                    }
                    ecken
                } else {
                    Vec::new()
                };
                let schwellen = gruppe(&t.schwellen, ["Abstand der Schubschwellen in m", "Höhe der Schubschwellen in mm", "Breite der Schubschwellen in mm"])?
                    .map(|[abstand, hoehe, breite]| Schwellen { abstand, hoehe, breite });
                let feld = Feld {
                    id: f.id.clone(),
                    name: t.name.trim().into(),
                    art: t.art,
                    umriss,
                    schichten: Schichten::aus(dicken),
                    schwellen,
                    angaben: f.maske.block(&FELD)?,
                };
                let dachtyp = f.dachtyp.filter(|_| t.wechseln).map(|x| x.1.key.to_string());
                Vorgang::Feld { dach, feld, dachtyp }
            }
            Self::Angaben { texte: [kies, hoehe, breite], maske, .. } => {
                let rand = gruppe(&[hoehe.clone(), breite.clone()], ["Höhe des Randprofils in mm", "Breite des Randprofils in mm"])?
                    .map(|[hoehe, breite]| Randprofil { hoehe, breite });
                let kies = if kies.trim().is_empty() { 0. } else { lesen(kies, "Kiesschüttung in mm")? };
                Vorgang::Angaben { dach, kies, angaben: maske.block(&DACH)?, rand }
            }
            Self::Durchdringung(l) => {
                let [name, x, y, breite, tiefe] = &l.texte;
                let durchdringung = Durchdringung {
                    id: l.id.clone(),
                    name: name.trim().into(),
                    ort: Pt::new(lesen(x, "X in m")?, lesen(y, "Y in m")?),
                    breite: lesen(breite, "Breite in m")?,
                    tiefe: lesen(tiefe, "Tiefe in m")?,
                };
                Vorgang::Durchdringung { dach, durchdringung }
            }
            Self::Entfernen(v, _) => v.clone(),
        })
    }
    fn titel(&self) -> (String, &'static str) {
        match self {
            Self::Feld(f) if f.id.is_empty() => ("Neue Begrünung".into(), "Übernehmen"),
            Self::Feld(f) => (f.geladen.name.clone(), "Übernehmen"),
            Self::Angaben { .. } => ("Streifen, Rand und Kies".into(), "Übernehmen"),
            Self::Durchdringung(_) => ("Durchdringung".into(), "Übernehmen"),
            Self::Entfernen(_, was) => (format!("{was} entfernen"), "Entfernen"),
        }
    }
}

fn ecke(zeile: &str) -> R<Pt> {
    let (x, y) = zeile.split_once(';').ok_or_else(|| format!("Ecke „{}“ als „x; y“ in Metern eintragen.", zeile.trim()))?;
    Ok(Pt::new(lesen(x, "X der Ecke")?, lesen(y, "Y der Ecke")?))
}

fn textfeld(ui: &mut Ui, name: &str, hinweis: &str, wert: &mut String, breite: f32) {
    ui.horizontal(|ui| {
        let l = ui.label(bold(name, 12.5));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Eine Einheit bleibt auch neben dem eingetragenen Wert stehen.
            let einheit = matches!(hinweis, "m" | "mm");
            if einheit {
                ui.add_sized([26., 18.], Label::new(txt(hinweis)));
            }
            let feld = TextEdit::singleline(wert).hint_text(if einheit { "" } else { hinweis });
            ui.add(feld.desired_width(breite)).labelled_by(l.id);
        });
    });
}

fn felder(ui: &mut Ui, f: &mut Formular) {
    match f {
        Formular::Feld(f) => {
            let t = &mut f.texte;
            if let Some((alt, neu)) = f.dachtyp {
                ui.label(txt(format!("Der Dachtyp „{alt}“ hat schon eine eigene Deckschicht.")).size(13.).color(WARNUNG));
                ui.checkbox(&mut t.wechseln, format!("Zu „{}“ wechseln", neu.name));
                ui.add_space(6.);
            }
            textfeld(ui, "Name", "Name der Fläche", &mut t.name, 220.);
            ui.horizontal(|ui| {
                for art in Art::ALLE {
                    ui.selectable_value(&mut t.art, art, art.name());
                }
            });
            ui.add_space(6.);
            ui.label(bold("Lage", 13.5));
            ui.radio_value(&mut t.eigen, false, "Übriges Dach");
            ui.radio_value(&mut t.eigen, true, "Eigener Umriss");
            if t.eigen {
                let l = ui.label(txt("Ecken in Metern, je Zeile „x; y“, oder Klick im Grundriss"));
                ui.add(TextEdit::multiline(&mut t.ecken).hint_text("0; 0").desired_rows(4).desired_width(220.)).labelled_by(l.id);
                if ui.add_enabled(!t.ecken.is_empty(), Button::new("Letzte Ecke entfernen")).clicked() {
                    let zeilen: Vec<&str> = t.ecken.trim_end().lines().collect();
                    t.ecken = zeilen[..zeilen.len().saturating_sub(1)].join("\n");
                }
            }
            ui.add_space(6.);
            ui.label(bold("Schichten von oben nach unten", 13.5));
            for ((_, name), wert) in LAGEN.iter().zip(&mut t.dicken) {
                textfeld(ui, name, "mm", wert, 90.);
            }
            ui.add_space(6.);
            ui.label(bold("Schubschwellen quer zum Gefälle", 13.5));
            for ((name, einheit), wert) in [("Abstand in der Dachneigung", "m"), ("Höhe", "mm"), ("Breite", "mm")].into_iter().zip(&mut t.schwellen) {
                textfeld(ui, name, einheit, wert, 90.);
            }
            ui.add_space(8.);
            f.maske.quelle_merken(&FELD);
            // Die Frage nach der Rückhaltung stellt sich nur am Retentionsdach.
            if t.art == Art::Retention {
                let liste = SPEICHER.map(|(k, n)| (k.to_string(), n.to_string())).to_vec();
                f.maske.zeigen(ui, &FELD, &[(SPEICHERWAHL.0, liste)], &[]);
            } else {
                f.maske.zeigen(ui, &Form { wahl: &[], ..FELD }, &[], &[]);
            }
        }
        Formular::Angaben { texte: [kies, hoehe, breite], attika, maske, .. } => {
            textfeld(ui, "Kiesschüttung im Streifen", "mm", kies, 90.);
            // Mit Attika entfällt das Profil. Ein schon eingetragenes bleibt änderbar.
            if !*attika || !hoehe.is_empty() || !breite.is_empty() {
                ui.add_space(6.);
                ui.label(bold("Randprofil an Kanten ohne Attika", 13.5));
                textfeld(ui, "Höhe", "mm", hoehe, 90.);
                textfeld(ui, "Breite", "mm", breite, 90.);
            }
            ui.add_space(8.);
            maske.quelle_merken(&DACH);
            maske.zeigen(ui, &DACH, &[], &[]);
        }
        Formular::Durchdringung(l) => {
            let namen = [("Name", "etwa Lichtkuppel"), ("X der Mitte", "m"), ("Y der Mitte", "m"), ("Breite in X", "m"), ("Tiefe in Y", "m")];
            for (i, ((name, hinweis), wert)) in namen.into_iter().zip(&mut l.texte).enumerate() {
                textfeld(ui, name, hinweis, wert, if i == 0 { 220. } else { 90. });
            }
        }
        Formular::Entfernen(..) => {}
    }
}

/// Neue Werte neben den bisherigen, soweit sie sich ändern.
fn vergleich(ui: &mut Ui, alt: Option<&Ergebnis>, neu: Option<&Ergebnis>) {
    type Wert = fn(&Ergebnis) -> Option<f64>;
    let zeilen: [(&str, Wert, usize, &str); 6] = [
        ("Begrünte Fläche", |e| Some(e.gruen), 2, "m²"),
        ("Kiesstreifen", |e| Some(e.kies), 2, "m²"),
        ("Eigenlast trocken", |e| e.last(false), 2, "kN"),
        ("Eigenlast wassergesättigt", |e| e.last(true), 2, "kN"),
        ("Attika über Aufbau", |e| e.attika.map(|a| a * 100.), 1, "cm"),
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

pub(super) fn zeigen(ui: &mut Ui, h: f32, _: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let Editor { formular, bild, verwerfen, .. } = e;
    let f = formular.as_mut()?;
    let bild = bild.as_ref()?;
    let (titel, aktion) = f.titel();
    ScrollArea::vertical().id_salt("gruendach-formular").max_height((h - 50.).max(110.)).auto_shrink([false, false]).show(ui, |ui| {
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
