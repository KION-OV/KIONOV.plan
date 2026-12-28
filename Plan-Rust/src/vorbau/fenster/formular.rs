//! Eingabeformular für genau einen Vorbau, mit Vorschau. Zahlen bleiben Text,
//! bis sie lesbar sind. Es gibt keine Vorgabewerte für Maße und Kennwerte.
use super::*;
use crate::app::{SUB, TEAL, WARNUNG};
use crate::dacheinbau::Beleg;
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
fn anzahl_lesen(t: &str, name: &str) -> R<usize> {
    t.trim().parse().map_err(|_| format!("{name} als ganze Zahl eingeben."))
}
fn beleg_lesen(b: &Beleg, was: &str) -> R<Beleg> {
    for (t, name) in [(&b.quelle, "Quelle"), (&b.stand, "Stand der Quelle")] {
        if t.trim().is_empty() {
            return Err(format!("{was}: {name} eingeben."));
        }
    }
    Ok(Beleg { quelle: b.quelle.trim().into(), stand: b.stand.trim().into() })
}
type Lastform = Option<(String, Beleg)>;
fn last_lesen(l: &Lastform) -> R<Option<Wert>> {
    let Some((t, q)) = l else { return Ok(None) };
    Ok(Some(Wert { wert: zahl_lesen(t, "Eigenlast")?, beleg: beleg_lesen(q, "Eigenlast")? }))
}
fn last_text(w: &Option<Wert>) -> Lastform {
    w.as_ref().map(|w| (komma(w.wert), w.beleg.clone()))
}
fn meter_text(v: f64) -> String {
    komma((v * 1e5).round() / 1e5)
}

/// Lage, Maße und Entwässerung, für beide Arten gleich.
#[derive(Clone, Debug, Default, PartialEq)]
struct Grundform {
    id: String,
    name: String,
    wand: Option<(u32, Wandseite)>,
    mitte: String,
    breite: String,
    /// Ausladung oder Tiefe.
    tiefe: String,
    anschluss: String,
    /// Dicke des Dachs in Millimetern.
    dicke: String,
    entwaesserung: Option<Entwaesserung>,
    eigenlast: Lastform,
}
impl Grundform {
    fn stelle(&self) -> Option<Stelle> {
        let (wand, seite) = self.wand?;
        Some(Stelle { wand, seite, mitte: zahl_lesen(&self.mitte, "").ok()? })
    }
    fn kopf(&self) -> R<(String, (u32, Wandseite))> {
        if self.name.trim().is_empty() {
            return Err("Name eingeben.".into());
        }
        let wand = self.wand.ok_or("Im Grundriss neben die Wand klicken, an der der Vorbau sitzt.")?;
        Ok((self.name.trim().into(), wand))
    }
}

/// Welche Tragart gewählt ist. Offen ist erlaubt, bis geprüft wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Halt {
    Auskragend,
    Abgehaengt,
    Stuetzen,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Vordachform {
    grund: Grundform,
    neigung: String,
    eindeckung: Option<Eindeckung>,
    glas: Option<Glasform>,
    halt: Option<Halt>,
    /// Zugstangen oder Stützen.
    anzahl: String,
    befestigung: String,
    typ: String,
}
impl Vordachform {
    fn lesen(&self) -> R<Vorgang> {
        let g = &self.grund;
        let (name, (wand, seite)) = g.kopf()?;
        let eindeckung = self.eindeckung.ok_or("Eindeckung wählen.")?;
        let (mitte, breite) = (zahl_lesen(&g.mitte, "Mitte")?, zahl_lesen(&g.breite, "Breite")?);
        let ausladung = zahl_lesen(&g.tiefe, "Ausladung")?;
        let anschluss = zahl_lesen(&g.anschluss, "Höhe des Anschlusses")?;
        let neigung = zahl_lesen(&self.neigung, "Gefälle")?;
        let dicke = zahl_lesen(&g.dicke, "Dicke")? / 1000.;
        let tragart = match self.halt.ok_or("Tragart wählen.")? {
            Halt::Auskragend => Tragart::Auskragend {},
            Halt::Abgehaengt => Tragart::Abgehaengt {
                stangen: anzahl_lesen(&self.anzahl, "Anzahl der Zugstangen")?,
                hoehe: zahl_lesen(&self.befestigung, "Höhe der Befestigung")?,
            },
            Halt::Stuetzen => Tragart::Stuetzen {
                anzahl: anzahl_lesen(&self.anzahl, "Anzahl der Stützen")?,
                typ: if self.typ.is_empty() { return Err("Stützentyp wählen.".into()) } else { self.typ.clone() },
                ids: vec![],
            },
        };
        let glas = self.glas.as_ref().filter(|_| eindeckung == Eindeckung::Glas);
        Ok(Vorgang::VordachSetzen {
            vordach: Vordach {
                id: g.id.clone(),
                name,
                wand,
                seite,
                mitte,
                breite,
                ausladung,
                anschluss,
                neigung,
                dicke,
                eindeckung,
                verglasung: glas.map(Glasform::lesen).transpose()?,
                tragart,
                entwaesserung: g.entwaesserung,
                eigenlast: last_lesen(&g.eigenlast)?,
            },
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Produktform {
    hersteller: String,
    bezeichnung: String,
    /// U-Wert, g-Wert, Schalldämmmaß.
    werte: [String; 3],
    beleg: Beleg,
}
impl Produktform {
    fn lesen(&self) -> R<Produkt> {
        for (t, name) in [(&self.hersteller, "Hersteller"), (&self.bezeichnung, "Produktbezeichnung")] {
            if t.trim().is_empty() {
                return Err(format!("{name} eingeben."));
            }
        }
        let [u, g, s] = &self.werte;
        Ok(Produkt {
            hersteller: self.hersteller.trim().into(),
            bezeichnung: self.bezeichnung.trim().into(),
            u_wert: wahlweise(u, "U-Wert")?,
            g_wert: wahlweise(g, "g-Wert")?,
            schall: wahlweise(s, "Schalldämmmaß")?,
            beleg: beleg_lesen(&self.beleg, "Produktdaten")?,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Wintergartenform {
    grund: Grundform,
    traufe: String,
    /// Wände, Bodenplatte und Giebelrahmen in Millimetern.
    wanddicke: String,
    plattendicke: String,
    giebelrand: String,
    dach: Glasform,
    beheizt: Option<bool>,
    produkt: Option<Produktform>,
}
impl Wintergartenform {
    fn lesen(&self) -> R<Vorgang> {
        let g = &self.grund;
        let (name, (wand, seite)) = g.kopf()?;
        let milli = |t: &str, name: &str| zahl_lesen(t, name).map(|v| v / 1000.);
        Ok(Vorgang::WintergartenSetzen {
            wintergarten: Wintergartenangabe {
                id: g.id.clone(),
                name,
                wand,
                seite,
                mitte: zahl_lesen(&g.mitte, "Mitte")?,
                breite: zahl_lesen(&g.breite, "Breite")?,
                tiefe: zahl_lesen(&g.tiefe, "Tiefe")?,
                traufe: zahl_lesen(&self.traufe, "Traufhöhe")?,
                anschluss: zahl_lesen(&g.anschluss, "Höhe des Anschlusses")?,
                wanddicke: milli(&self.wanddicke, "Wanddicke")?,
                plattendicke: milli(&self.plattendicke, "Dicke der Bodenplatte")?,
                dicke: milli(&g.dicke, "Höhe der Dachprofile")?,
                dach: self.dach.lesen()?,
                giebelrand: milli(&self.giebelrand, "Rahmenbreite der Giebel")?,
                beheizt: self.beheizt,
                entwaesserung: g.entwaesserung,
                produkt: self.produkt.as_ref().map(Produktform::lesen).transpose()?,
                eigenlast: last_lesen(&g.eigenlast)?,
            },
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Eingabe {
    Vordach(Box<Vordachform>),
    Wintergarten(Box<Wintergartenform>),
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
    pub(super) fn entfernen(id: &str, name: &str) -> Self {
        Self::neu(Eingabe::Entfernen { id: id.into(), name: name.into() })
    }
    pub(super) fn frisch(id: String, b: &Book, art: Art, stelle: Option<Stelle>) -> Self {
        let grund = Grundform {
            id,
            name: neuer_name(b, art),
            wand: stelle.map(|s| (s.wand, s.seite)),
            mitte: stelle.map_or(String::new(), |s| meter_text(s.mitte)),
            ..Default::default()
        };
        Self::neu(match art {
            Art::Vordach => Eingabe::Vordach(Box::new(Vordachform { grund, ..Default::default() })),
            Art::Wintergarten => Eingabe::Wintergarten(Box::new(Wintergartenform { grund, ..Default::default() })),
        })
    }
    pub(super) fn vorhanden(doc: &Doc, book: &Book, id: &str) -> R<Self> {
        if let Some(v) = book.vorbauten.vordach(id) {
            let mut f = Vordachform {
                grund: Grundform {
                    id: v.id.clone(),
                    name: v.name.clone(),
                    wand: Some((v.wand, v.seite)),
                    mitte: meter_text(v.mitte),
                    breite: meter_text(v.breite),
                    tiefe: meter_text(v.ausladung),
                    anschluss: meter_text(v.anschluss),
                    dicke: komma(mm(v.dicke)),
                    entwaesserung: v.entwaesserung,
                    eigenlast: last_text(&v.eigenlast),
                },
                neigung: komma(v.neigung),
                eindeckung: Some(v.eindeckung),
                glas: v.verglasung.as_ref().map(Glasform::neu),
                ..Default::default()
            };
            f.halt = Some(match &v.tragart {
                Tragart::Auskragend {} => Halt::Auskragend,
                Tragart::Abgehaengt { stangen, hoehe } => {
                    (f.anzahl, f.befestigung) = (stangen.to_string(), meter_text(*hoehe));
                    Halt::Abgehaengt
                }
                Tragart::Stuetzen { anzahl, typ, .. } => {
                    (f.anzahl, f.typ) = (anzahl.to_string(), typ.clone());
                    Halt::Stuetzen
                }
            });
            return Ok(Self::neu(Eingabe::Vordach(Box::new(f))));
        }
        let a = book.vorbauten.wintergarten(id).ok_or("Diesen Vorbau gibt es nicht.")?.angabe(doc, book)?;
        let t = |v: Option<f64>| v.map_or(String::new(), komma);
        Ok(Self::neu(Eingabe::Wintergarten(Box::new(Wintergartenform {
            grund: Grundform {
                id: a.id,
                name: a.name,
                wand: Some((a.wand, a.seite)),
                mitte: meter_text(a.mitte),
                breite: meter_text(a.breite),
                tiefe: meter_text(a.tiefe),
                anschluss: meter_text(a.anschluss),
                dicke: komma(mm(a.dicke)),
                entwaesserung: a.entwaesserung,
                eigenlast: last_text(&a.eigenlast),
            },
            traufe: meter_text(a.traufe),
            wanddicke: komma(mm(a.wanddicke)),
            plattendicke: komma(mm(a.plattendicke)),
            giebelrand: komma(mm(a.giebelrand)),
            dach: Glasform::neu(&a.dach),
            beheizt: a.beheizt,
            produkt: a.produkt.map(|p| Produktform {
                werte: [t(p.u_wert), t(p.g_wert), t(p.schall)],
                hersteller: p.hersteller,
                bezeichnung: p.bezeichnung,
                beleg: p.beleg,
            }),
        }))))
    }

    pub(super) fn geaendert(&self) -> bool {
        self.eingabe != self.start
    }
    pub(super) fn gelesen(&self) -> R<Vorgang> {
        match &self.eingabe {
            Eingabe::Vordach(f) => f.lesen(),
            Eingabe::Wintergarten(f) => f.lesen(),
            Eingabe::Entfernen { id, .. } => Ok(Vorgang::Entfernen { id: id.clone() }),
        }
    }
    fn grund(&self) -> Option<&Grundform> {
        match &self.eingabe {
            Eingabe::Vordach(f) => Some(&f.grund),
            Eingabe::Wintergarten(f) => Some(&f.grund),
            Eingabe::Entfernen { .. } => None,
        }
    }
    /// Kennung des bearbeiteten Vorbaus.
    pub(super) fn id(&self) -> &str {
        match &self.eingabe {
            Eingabe::Vordach(f) => &f.grund.id,
            Eingabe::Wintergarten(f) => &f.grund.id,
            Eingabe::Entfernen { id, .. } => id,
        }
    }
    pub(super) fn stelle(&self) -> Option<Stelle> {
        self.grund()?.stelle()
    }
    pub(super) fn stelle_waehlen(&mut self, s: Stelle) {
        let g = match &mut self.eingabe {
            Eingabe::Vordach(f) => &mut f.grund,
            Eingabe::Wintergarten(f) => &mut f.grund,
            Eingabe::Entfernen { .. } => return,
        };
        g.wand = Some((s.wand, s.seite));
        g.mitte = meter_text(s.mitte);
    }
}

/// Nächster freier Name, etwa „Vordach 2“.
fn neuer_name(b: &Book, art: Art) -> String {
    let v = &b.vorbauten;
    let frei = |n: &String| !v.vordaecher.iter().any(|x| x.name == *n) && !v.wintergaerten.iter().any(|x| x.name == *n);
    (1..).map(|i| format!("{} {i}", art.titel())).find(frei).unwrap_or_default()
}

pub(super) fn zeigen(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    let Editor { formular, bild, verwerfen, .. } = e;
    let f = formular.as_mut()?;
    let bild = bild.as_ref()?;
    let aktion = match &f.eingabe {
        Eingabe::Entfernen { .. } => "Entfernen",
        _ => "Übernehmen",
    };
    // Ergebnis oder Grund stehen fest über den Knöpfen.
    let meldung = match &bild.vorschau {
        Some(Ok(w)) => Some((format!("Vorschau: {}", w.text), TEAL)),
        // Ein eben geöffnetes Formular ist noch kein Fehler.
        Some(Err(g)) => Some((
            g.clone(),
            match (matches!(bild.vorgang, Some(Ok(_))), f.geaendert()) {
                (true, true) => RED,
                (false, true) => WARNUNG,
                (_, false) => SUB,
            },
        )),
        None => None,
    }
    .map(|(t, farbe)| ui.painter().layout(t, FontId::proportional(13.), farbe, ui.available_width()));
    let fuss = 50. + meldung.as_ref().map_or(0., |g| g.size().y + 14.);
    ScrollArea::vertical()
        .id_salt("vorbau-formular")
        .max_height((h - fuss).max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            match &mut f.eingabe {
                Eingabe::Vordach(x) => vordach(ui, u, x),
                Eingabe::Wintergarten(x) => wintergarten(ui, u, x),
                Eingabe::Entfernen { id, name } => {
                    ui.label(bold(format!("{name} entfernen"), 18.));
                    ui.label(txt(if u.book.vorbauten.wintergarten(id).is_some() {
                        "Wände, Fenster, Bodenplatte und Raum des Wintergartens werden mit entfernt."
                    } else {
                        "Stützen des Vordachs werden mit entfernt."
                    }));
                }
            }
            ui.add_space(8.);
            if let Some(Ok(w)) = &bild.vorschau {
                for s in w.ergebnis.iter().filter(|s| s.id == f.id()) {
                    spalte::ergebnis(ui, &w.book, s);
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

fn lage(ui: &mut Ui, u: &Umfeld, g: &mut Grundform) {
    textfeld(ui, "Name", "Name des Vorbaus", &mut g.name);
    abschnitt(ui, "Lage an der Wand");
    match g.wand.and_then(|(w, s)| Some((w, Flucht::neu(u.doc, u.book, w, s)?))) {
        Some((w, f)) => {
            let t = format!("Wand {w}, {} m lang. Ein Klick im Grundriss wählt eine andere Stelle.", zahl(f.laenge, 2));
            ui.label(txt(t));
            if ui.button("Seite wechseln").clicked() {
                g.wand = g.wand.map(|(w, s)| (w, s.andere()));
            }
        }
        None => {
            ui.label(txt("Im Grundriss neben die Wand klicken."));
        }
    }
    textfeld(ui, "Mitte ab Wandanfang in m", "Mitte in m", &mut g.mitte);
}

fn wasser(ui: &mut Ui, e: &mut Option<Entwaesserung>) {
    abschnitt(ui, "Entwässerung");
    let mut art = e.map(|e| e.art);
    ui.horizontal_wrapped(|ui| {
        ui.radio_value(&mut art, None, "Noch offen");
        for a in [Traufart::Rinne, Traufart::Tropfkante] {
            ui.radio_value(&mut art, Some(a), a.titel());
        }
    });
    let mut rohr = e.and_then(|e| e.fallrohr).filter(|_| art == Some(Traufart::Rinne));
    if art == Some(Traufart::Rinne) {
        ui.label(bold("Fallrohr", 13.));
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut rohr, None, "Noch offen");
            for (r, t) in [(Ende::Anfang, "Am Wandanfang"), (Ende::Ende, "Am Wandende")] {
                ui.radio_value(&mut rohr, Some(r), t);
            }
        });
    }
    *e = art.map(|art| Entwaesserung { art, fallrohr: rohr });
}

fn last(ui: &mut Ui, l: &mut Lastform) {
    abschnitt(ui, "Eigenlast für das Tragwerk");
    let mut an = l.is_some();
    if ui.checkbox(&mut an, "Eigenlast ist belegt").changed() {
        *l = an.then(Default::default);
    }
    if let Some((t, q)) = l {
        textfeld(ui, "Eigenlast in kN je m² Dachfläche", "Eigenlast in kN/m²", t);
        belegfelder(ui, "der Eigenlast", q);
    }
}

fn vordach(ui: &mut Ui, u: &Umfeld, f: &mut Vordachform) {
    ui.label(bold("Vordach", 18.));
    lage(ui, u, &mut f.grund);

    abschnitt(ui, "Maße");
    let g = &mut f.grund;
    textfeld(ui, "Breite in m, entlang der Wand", "Breite in m", &mut g.breite);
    textfeld(ui, "Ausladung in m, waagerecht", "Ausladung in m", &mut g.tiefe);
    textfeld(ui, "Unterkante am Anschluss in m über dem Fußboden", "Anschluss in m", &mut g.anschluss);
    textfeld(ui, "Gefälle nach außen in Grad", "Gefälle in Grad", &mut f.neigung);
    textfeld(ui, "Dicke in mm", "Dicke in mm", &mut g.dicke);

    abschnitt(ui, "Eindeckung");
    ui.horizontal_wrapped(|ui| {
        for e in Eindeckung::ALLE {
            ui.radio_value(&mut f.eindeckung, Some(e), e.titel());
        }
    });
    if f.eindeckung == Some(Eindeckung::Glas) {
        let mut an = f.glas.is_some();
        if ui.checkbox(&mut an, "Sprossenteilung festlegen").changed() {
            f.glas = an.then(Default::default);
        }
        if let Some(v) = &mut f.glas {
            v.zeigen(ui);
        }
    }

    abschnitt(ui, "Tragart");
    ui.horizontal_wrapped(|ui| {
        for (h, t) in
            [(Halt::Auskragend, "Auskragend"), (Halt::Abgehaengt, "Abgehängt"), (Halt::Stuetzen, "Auf Stützen")]
        {
            ui.radio_value(&mut f.halt, Some(h), t);
        }
    });
    match f.halt {
        Some(Halt::Abgehaengt) => {
            textfeld(ui, "Anzahl der Zugstangen", "Anzahl", &mut f.anzahl);
            let name = "Befestigung an der Wand in m über dem Fußboden";
            textfeld(ui, name, "Befestigung in m", &mut f.befestigung);
        }
        Some(Halt::Stuetzen) => {
            textfeld(ui, "Anzahl der Stützen", "Anzahl", &mut f.anzahl);
            let titel = |id: &str| crate::stuetze::typ(id).map_or("Stützentyp wählen".to_owned(), |t| t.titel());
            let l = ui.label(bold("Stützentyp", 13.));
            ComboBox::from_id_salt("vorbau-stuetzentyp")
                .width(300.)
                .selected_text(titel(&f.typ))
                .show_ui(ui, |ui| {
                    for t in crate::stuetze::typen_fuer(crate::stuetze::Art::Stuetze) {
                        ui.selectable_value(&mut f.typ, t.id.to_owned(), t.titel());
                    }
                })
                .response
                .labelled_by(l.id);
        }
        _ => {}
    }
    wasser(ui, &mut f.grund.entwaesserung);
    last(ui, &mut f.grund.eigenlast);
}

fn wintergarten(ui: &mut Ui, u: &Umfeld, f: &mut Wintergartenform) {
    ui.label(bold("Wintergarten", 18.));
    lage(ui, u, &mut f.grund);

    abschnitt(ui, "Raum");
    ui.horizontal_wrapped(|ui| {
        for (b, t) in [(Some(true), "Beheizt"), (Some(false), "Unbeheizt"), (None, "Noch offen")] {
            ui.radio_value(&mut f.beheizt, b, t);
        }
    });

    abschnitt(ui, "Maße");
    let g = &mut f.grund;
    textfeld(ui, "Breite außen in m, entlang der Wand", "Breite in m", &mut g.breite);
    textfeld(ui, "Tiefe außen in m, ab der Hauswand", "Tiefe in m", &mut g.tiefe);
    textfeld(ui, "Traufhöhe in m über dem Fußboden", "Traufe in m", &mut f.traufe);
    textfeld(ui, "Unterkante Glasdach am Haus in m über dem Fußboden", "Anschluss in m", &mut g.anschluss);
    textfeld(ui, "Dicke der verglasten Wände in mm", "Wanddicke in mm", &mut f.wanddicke);
    textfeld(ui, "Dicke der Bodenplatte in mm", "Bodenplatte in mm", &mut f.plattendicke);

    abschnitt(ui, "Glasdach");
    textfeld(ui, "Höhe der Dachprofile in mm", "Dachprofile in mm", &mut g.dicke);
    textfeld(ui, "Rahmenbreite der Giebel in mm", "Giebelrahmen in mm", &mut f.giebelrand);
    f.dach.zeigen(ui);
    ui.add_space(4.);
    ui.label(txt("Fenster und Sonnenschutz der Wände danach wie gewohnt an den Fenstern ändern."));

    let mut an = f.produkt.is_some();
    if ui.checkbox(&mut an, "Produktdaten der Dachverglasung sind belegt").changed() {
        f.produkt = an.then(Default::default);
    }
    if let Some(p) = &mut f.produkt {
        textfeld(ui, "Hersteller", "Name des Herstellers", &mut p.hersteller);
        textfeld(ui, "Produkt", "Bezeichnung laut Datenblatt", &mut p.bezeichnung);
        let [uw, gw, s] = &mut p.werte;
        textfeld(ui, "U-Wert in W/(m²K)", "U-Wert, sonst offen", uw);
        textfeld(ui, "g-Wert, 0 bis 1", "g-Wert, sonst offen", gw);
        textfeld(ui, "Schalldämmmaß in dB", "Schalldämmmaß, sonst offen", s);
        belegfelder(ui, "der Produktdaten", &mut p.beleg);
    }
    wasser(ui, &mut f.grund.entwaesserung);
    last(ui, &mut f.grund.eigenlast);
}
