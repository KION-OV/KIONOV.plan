//! Eingabeformular für genau einen Einbau, mit Vorschau. Zahlen bleiben Text,
//! bis sie lesbar sind. Es gibt keine Vorgabewerte für Maße und Kennwerte.
use super::*;
use crate::app::{SUB, TEAL, WARNUNG};
use crate::vorbau::glas::Glasform;

/// Zahl mit Komma. Ein Punkt wird abgelehnt, weil „1.200“ sonst als 1,2
/// gelesen würde.
fn zahl_lesen(t: &str, name: &str) -> R<f64> {
    let t = t.trim();
    if t.is_empty() {
        return Err(format!("{name} eingeben."));
    }
    let v = if t.contains('.') { None } else { t.replace(',', ".").parse::<f64>().ok() };
    v.filter(|v| v.is_finite())
        .ok_or_else(|| format!("{name} als Zahl mit Komma eingeben, ohne Tausenderpunkt."))
}
fn wahlweise(t: &str, name: &str) -> R<Option<f64>> {
    if t.trim().is_empty() {
        Ok(None)
    } else {
        zahl_lesen(t, name).map(Some)
    }
}
fn beleg_lesen(b: &Beleg, was: &str) -> R<Beleg> {
    for (t, name) in [(&b.quelle, "Quelle"), (&b.stand, "Stand der Quelle")] {
        if t.trim().is_empty() {
            return Err(format!("{was}: {name} eingeben."));
        }
    }
    Ok(Beleg { quelle: b.quelle.trim().into(), stand: b.stand.trim().into() })
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Produktform {
    hersteller: String,
    bezeichnung: String,
    /// U-Wert, g-Wert, Schalldämmmaß.
    werte: [String; 3],
    beleg: Beleg,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Einbauform {
    id: String,
    name: String,
    /// Vom Programm vergebener Name. Er folgt der Art, solange er so bleibt.
    vergeben: String,
    art: Art,
    dach: String,
    /// Mitte im Grundriss in Metern.
    ort: [String; 2],
    rund: bool,
    /// Breite oder Durchmesser, Länge und Höhe in Millimetern.
    masse: [String; 3],
    oeffnung: Option<Oeffnung>,
    abstand: Option<(String, Beleg)>,
    produkt: Option<Produktform>,
    /// BIM-38
    verglasung: Option<Glasform>,
}
impl Einbauform {
    fn lesen(&self) -> R<Vorgang> {
        if self.name.trim().is_empty() {
            return Err("Name des Einbaus eingeben.".into());
        }
        if self.dach.is_empty() {
            return Err("Stelle auf dem Dach in der Aufsicht anklicken.".into());
        }
        let [b, l, h] = &self.masse;
        let [x, y] = &self.ort;
        let rund = self.rund && self.art.rund();
        let breite = zahl_lesen(b, if rund { "Durchmesser" } else { "Breite" })? / 1000.;
        let laenge = if rund { breite } else { zahl_lesen(l, "Länge")? / 1000. };
        let hoehe = zahl_lesen(h, self.art.hoehenname())? / 1000.;
        let abstand = match &self.abstand {
            None => None,
            Some((m, q)) => Some(Mindestabstand {
                meter: zahl_lesen(m, "Mindestabstand")?,
                beleg: beleg_lesen(q, "Mindestabstand")?,
            }),
        };
        let produkt = match &self.produkt {
            None => None,
            Some(p) => {
                for (t, name) in [(&p.hersteller, "Hersteller"), (&p.bezeichnung, "Produktbezeichnung")] {
                    if t.trim().is_empty() {
                        return Err(format!("{name} eingeben."));
                    }
                }
                let [u, g, s] = &p.werte;
                // Durchdringungen haben keine Kennwerte.
                let wert = |t: &str, name: &str| if self.art.lotrecht() { Ok(None) } else { wahlweise(t, name) };
                Some(Produkt {
                    hersteller: p.hersteller.trim().into(),
                    bezeichnung: p.bezeichnung.trim().into(),
                    u_wert: wert(u, "U-Wert")?,
                    g_wert: wert(g, "g-Wert")?,
                    schall: wert(s, "Schalldämmmaß")?,
                    beleg: beleg_lesen(&p.beleg, "Produktdaten")?,
                })
            }
        };
        let verglasung = self.verglasung.as_ref().filter(|_| self.art.verglast());
        let verglasung = verglasung.map(Glasform::lesen).transpose()?;
        Ok(Vorgang::Setzen {
            einbau: Einbau {
                id: self.id.clone(),
                name: self.name.trim().into(),
                art: self.art,
                dach: self.dach.clone(),
                flaeche: Bezug::default(),
                ort: Pt::new(zahl_lesen(x, "Mitte X")?, zahl_lesen(y, "Mitte Y")?),
                breite,
                laenge,
                rund,
                hoehe,
                oeffnung: self.oeffnung.filter(|o| self.art.oeffnungen().contains(o)),
                abstand,
                produkt,
                verglasung,
            },
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Eingabe {
    Einbau(Box<Einbauform>),
    /// Nur Bestätigung mit Vorschau.
    Entfernen { id: String, name: String },
}

pub(crate) struct Formular {
    eingabe: Eingabe,
    start: Eingabe,
}
impl Formular {
    fn neu(eingabe: Eingabe) -> Self {
        Self { start: eingabe.clone(), eingabe }
    }
    pub(super) fn entfernen(e: &Einbau) -> Self {
        Self::neu(Eingabe::Entfernen { id: e.id.clone(), name: e.name.clone() })
    }
    pub(super) fn frisch(id: String, b: &Book, art: Art, ort: Option<(String, Pt)>) -> Self {
        let name = neuer_name(b, art);
        let mut f = Einbauform { id, vergeben: name.clone(), name, art, ..Default::default() };
        if let Some((dach, p)) = ort {
            f.dach = dach;
            f.ort = [komma(p.x), komma(p.y)];
        }
        Self::neu(Eingabe::Einbau(Box::new(f)))
    }
    pub(super) fn einbau(e: &Einbau) -> Self {
        let t = |v: Option<f64>| v.map_or(String::new(), komma);
        Self::neu(Eingabe::Einbau(Box::new(Einbauform {
            id: e.id.clone(),
            name: e.name.clone(),
            vergeben: String::new(),
            art: e.art,
            dach: e.dach.clone(),
            ort: [komma(e.ort.x), komma(e.ort.y)],
            rund: e.rund,
            masse: [komma(mm(e.breite)), komma(mm(e.laenge)), komma(mm(e.hoehe))],
            oeffnung: e.oeffnung,
            abstand: e.abstand.as_ref().map(|a| (komma(a.meter), a.beleg.clone())),
            produkt: e.produkt.as_ref().map(|p| Produktform {
                hersteller: p.hersteller.clone(),
                bezeichnung: p.bezeichnung.clone(),
                werte: [t(p.u_wert), t(p.g_wert), t(p.schall)],
                beleg: p.beleg.clone(),
            }),
            verglasung: e.verglasung.as_ref().map(Glasform::neu),
        })))
    }

    pub(super) fn geaendert(&self) -> bool {
        self.eingabe != self.start
    }
    pub(super) fn gelesen(&self) -> R<Vorgang> {
        match &self.eingabe {
            Eingabe::Einbau(f) => f.lesen(),
            Eingabe::Entfernen { id, .. } => Ok(Vorgang::Entfernen { id: id.clone() }),
        }
    }
    /// Kennung des bearbeiteten Einbaus.
    pub(super) fn id(&self) -> &str {
        match &self.eingabe {
            Eingabe::Einbau(f) => &f.id,
            Eingabe::Entfernen { id, .. } => id,
        }
    }
    /// Gewählte Mitte, solange noch Maße fehlen.
    pub(super) fn marke(&self) -> Option<Pt> {
        let Eingabe::Einbau(f) = &self.eingabe else { return None };
        let [x, y] = &f.ort;
        Some(Pt::new(zahl_lesen(x, "").ok()?, zahl_lesen(y, "").ok()?))
    }
    pub(super) fn ort_waehlen(&mut self, dach: String, p: Pt) {
        if let Eingabe::Einbau(f) = &mut self.eingabe {
            f.dach = dach;
            f.ort = [komma(p.x), komma(p.y)];
        }
    }
}

/// Nächster freier Name, etwa „Dachfenster 2“.
fn neuer_name(b: &Book, art: Art) -> String {
    let frei = |n: &String| !b.dacheinbauten.liste.iter().any(|e| e.name == *n);
    (1..).map(|i| format!("{} {i}", art.titel())).find(frei).unwrap_or_default()
}

pub(super) fn zeigen(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let Editor { formular, bild, verwerfen, .. } = e;
    let f = formular.as_mut()?;
    let bild = bild.as_ref()?;
    let aktion = match &f.eingabe {
        Eingabe::Einbau(_) => "Übernehmen",
        Eingabe::Entfernen { .. } => "Entfernen",
    };
    // Ergebnis oder Grund stehen fest über den Knöpfen.
    let meldung = match &bild.vorschau {
        Some(Ok(w)) => Some((format!("Vorschau: {}", w.text), TEAL)),
        // Ein eben geöffnetes Formular ist noch kein Fehler.
        Some(Err(g)) => Some((
            g.clone(),
            match (&bild.abgelehnt, f.geaendert()) {
                (Some(_), _) => RED,
                (None, true) => WARNUNG,
                (None, false) => SUB,
            },
        )),
        None => None,
    }
    .map(|(t, farbe)| ui.painter().layout(t, FontId::proportional(13.), farbe, ui.available_width()));
    let fuss = 50. + meldung.as_ref().map_or(0., |g| g.size().y + 14.);
    ScrollArea::vertical()
        .id_salt("dacheinbau-formular")
        .max_height((h - fuss).max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            match &mut f.eingabe {
                Eingabe::Einbau(x) => felder(ui, u.book, bild, x),
                Eingabe::Entfernen { name, .. } => {
                    ui.label(bold(format!("{name} entfernen"), 18.));
                    ui.label(txt("Die Öffnung im Dach wird geschlossen."));
                }
            }
            ui.add_space(8.);
            if let Some(Ok(w)) = &bild.vorschau {
                for s in w.ergebnis.iter().filter(|s| s.einbau.id == f.id()) {
                    spalte::ergebnis(ui, s);
                }
            }
        });
    if let Some(g) = meldung {
        ui.add_space(4.);
        ui.label(g);
    }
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

fn textfeld(ui: &mut Ui, name: &str, hinweis: &str, wert: &mut String) {
    let l = ui.label(bold(name, 13.));
    ui.add(TextEdit::singleline(wert).hint_text(hinweis).desired_width(300.)).labelled_by(l.id);
}
fn belegfelder(ui: &mut Ui, was: &str, b: &mut Beleg) {
    textfeld(ui, &format!("Quelle {was}"), "Datenblatt, Regelwerk oder Festlegung", &mut b.quelle);
    textfeld(ui, &format!("Stand der Quelle {was}"), "Ausgabe oder Datum", &mut b.stand);
}
fn abschnitt(ui: &mut Ui, text: &str) {
    ui.add_space(10.);
    ui.label(bold(text, 15.));
}

fn felder(ui: &mut Ui, b: &Book, bild: &Bild, f: &mut Einbauform) {
    ui.label(bold("Dacheinbau", 18.));
    // Nur was zur Neigung an dieser Stelle passt. Die gewählte Art bleibt
    // sichtbar, damit der Grund einer Ablehnung verständlich ist.
    let [x, y] = &f.ort;
    let ort = zahl_lesen(x, "").ok().zip(zahl_lesen(y, "").ok()).map(|(x, y)| Pt::new(x, y));
    let neigung = ort.and_then(|p| bild.dach_bei(p)).map(|(_, n)| n);
    let vorher = f.art;
    ui.horizontal_wrapped(|ui| {
        for art in Art::ALLE {
            if art == vorher || neigung.is_none_or(|n| art.passt(n)) {
                ui.radio_value(&mut f.art, art, art.titel());
            }
        }
    });
    if f.art != vorher && f.name == f.vergeben {
        f.name = neuer_name(b, f.art);
        f.vergeben = f.name.clone();
    }
    textfeld(ui, "Name", "Name des Einbaus", &mut f.name);

    abschnitt(ui, "Lage der Mitte im Grundriss");
    match neigung {
        Some(n) => ui.label(txt(format!("Dachneigung {}°. Ein Klick in der Aufsicht versetzt den Einbau.", zahl(n, 1)))),
        None => ui.label(txt("Stelle in der Aufsicht anklicken.")),
    };
    let [x, y] = &mut f.ort;
    textfeld(ui, "Mitte X in m", "X in m", x);
    textfeld(ui, "Mitte Y in m", "Y in m", y);

    abschnitt(ui, "Maße");
    if f.art.rund() {
        ui.checkbox(&mut f.rund, "Rund");
    }
    let rund = f.rund && f.art.rund();
    let [breite, laenge, hoehe] = &mut f.masse;
    if rund {
        textfeld(ui, "Durchmesser in mm", "Breite in mm", breite);
    } else {
        textfeld(ui, "Breite in mm, entlang der Traufe", "Breite in mm", breite);
        let name = if f.art.lotrecht() { "Länge in mm, waagerecht" } else { "Länge in mm, bergauf in der Dachfläche" };
        textfeld(ui, name, "Länge in mm", laenge);
    }
    textfeld(ui, &format!("{} in mm", f.art.hoehenname()), "Höhe in mm", hoehe);

    if !f.art.oeffnungen().is_empty() {
        abschnitt(ui, "Öffnungsart");
        ui.radio_value(&mut f.oeffnung, None, "Noch offen");
        for o in f.art.oeffnungen() {
            ui.radio_value(&mut f.oeffnung, Some(*o), o.titel());
        }
    }

    // BIM-38
    if f.art.verglast() {
        abschnitt(ui, "Verglasung");
        let mut an = f.verglasung.is_some();
        if ui.checkbox(&mut an, "Sprossenteilung festlegen").changed() {
            f.verglasung = an.then(Default::default);
        }
        if let Some(v) = &mut f.verglasung {
            v.zeigen(ui);
        }
    }

    abschnitt(ui, "Mindestabstand");
    let mut an = f.abstand.is_some();
    if ui.checkbox(&mut an, "Verlangter Abstand ist belegt").changed() {
        f.abstand = an.then(Default::default);
    }
    if let Some((m, q)) = &mut f.abstand {
        let andere = b.dacheinbauten.liste.iter().rev().filter(|x| x.id != f.id);
        if let Some((name, a)) = andere.filter_map(|x| Some((&x.name, x.abstand.as_ref()?))).next() {
            if m.is_empty() && ui.button(format!("Aus „{name}“ übernehmen")).clicked() {
                (*m, *q) = (komma(a.meter), a.beleg.clone());
            }
        }
        textfeld(ui, "Zu Dachlinien, Gauben, Abläufen und Einbauten in m", "Abstand in m", m);
        belegfelder(ui, "des Mindestabstands", q);
    }

    abschnitt(ui, "Hersteller und Kennwerte");
    let mut an = f.produkt.is_some();
    if ui.checkbox(&mut an, "Produktdaten sind belegt").changed() {
        f.produkt = an.then(Default::default);
    }
    if let Some(p) = &mut f.produkt {
        textfeld(ui, "Hersteller", "Name des Herstellers", &mut p.hersteller);
        textfeld(ui, "Produkt", "Bezeichnung laut Datenblatt", &mut p.bezeichnung);
        if !f.art.lotrecht() {
            let [u, g, s] = &mut p.werte;
            textfeld(ui, "U-Wert in W/(m²K)", "U-Wert, sonst offen", u);
            textfeld(ui, "g-Wert, 0 bis 1", "g-Wert, sonst offen", g);
            textfeld(ui, "Schalldämmmaß in dB", "Schalldämmmaß, sonst offen", s);
        }
        belegfelder(ui, "der Produktdaten", &mut p.beleg);
    }
}
