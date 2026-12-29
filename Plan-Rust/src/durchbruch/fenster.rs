//! Seite „Durchbrüche“ im Bereich „Kollisionen & Wartungsräume“. Links die
//! Anfragen, rechts Lage, Größe, Antworten und die Eingabe zum nächsten
//! Schritt. Jede Änderung ist ein [`Vorgang`].
use super::{ansicht::farbe, *};
use crate::app::{bold, txt, INK, SUB, WARNUNG};
use crate::kollision::fenster::{feld, knopf, lesen, schreiben, spalte};
use eframe::egui::*;

/// Anfrage oder Öffnung am heutigen Modell, je Planstand einmal gerechnet.
#[derive(Clone, Debug)]
pub(super) struct Eintrag {
    pub id: u32,
    pub stand: Stand,
    /// Geschoss und Umriss im Grundriss.
    pub ort: Option<(usize, Vec<Pt>)>,
    /// Die Öffnung ist im Modell, auch wenn ihre Zustimmung verfallen ist.
    pub offen: bool,
}

/// Zustand der Seite.
#[derive(Default)]
pub(crate) struct Seite {
    pub offen: bool,
    pub(super) wahl: Option<u32>,
    pub(super) eintraege: Option<([u64; 2], Vec<Eintrag>)>,
    nur_offene: bool,
    /// Eingabe und ihr Anfangszustand.
    formular: Option<(Formular, Formular)>,
}
impl Seite {
    pub fn pending(&self) -> bool {
        self.offen && self.formular.as_ref().is_some_and(|(jetzt, anfang)| jetzt != anfang)
    }
    pub fn verwerfen(&mut self) {
        self.formular = None;
    }
    /// Zeigt diese Anfrage.
    pub fn zeigen(&mut self, id: u32) {
        (self.offen, self.wahl, self.formular) = (true, Some(id), None);
    }
    fn beginnen(&mut self, f: Formular) {
        self.offen = true;
        self.formular = Some((f.clone(), f));
    }
    /// Eingabe für eine neue Anfrage zu dieser Überschneidung.
    pub fn anfordern(&mut self, befund: &str, d: &Doc, b: &Book) -> R<()> {
        self.beginnen(Formular::neu(befund, d, b)?);
        Ok(())
    }
    pub(super) fn schritt(&mut self, id: u32, art: Schritt, b: &Book) {
        if let Some(a) = b.durchbruchsanfragen.liste.get(&id) {
            self.wahl = Some(id);
            self.beginnen(Formular::zu(id, a, art));
        }
    }
    fn liste(&self) -> &[Eintrag] {
        self.eintraege.as_ref().map_or(&[], |e| &e.1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Schritt {
    Anfordern,
    Aendern,
    Zustimmen,
    Ablehnen,
    Uebernehmen,
}
impl Schritt {
    fn titel(self) -> &'static str {
        match self {
            Self::Anfordern => "Durchbruch anfragen",
            Self::Aendern => "Anfrage ändern",
            Self::Zustimmen => "Tragwerk stimmt zu",
            Self::Ablehnen => "Tragwerk lehnt ab",
            Self::Uebernehmen => "Architektur übernimmt",
        }
    }
    fn knopf(self) -> &'static str {
        match self {
            Self::Anfordern => "Anfragen",
            Self::Aendern => "Anfrage ändern",
            Self::Zustimmen => "Zustimmen",
            Self::Ablehnen => "Ablehnen",
            Self::Uebernehmen => "Öffnung herstellen",
        }
    }
    fn mit_mass(self) -> bool {
        matches!(self, Self::Anfordern | Self::Aendern | Self::Zustimmen)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Formular {
    art: Schritt,
    /// Null bei einer neuen Anfrage.
    id: u32,
    befund: String,
    /// Leitung und Bauteil für die Vorschau.
    entwurf: Anfrage,
    /// Breite, Höhe und Versatz in mm.
    mass: [String; 4],
    text: String,
    person: String,
    datum: String,
}
fn mass_text(m: &Mass) -> [String; 4] {
    [m.breite, m.hoehe, m.laengs, m.hoch].map(schreiben)
}
impl Formular {
    fn neu(befund: &str, d: &Doc, b: &Book) -> R<Self> {
        let (leitung, objekt, namen) = ausgangspunkt(befund, d, b)?;
        let mass = vorschlag(befund, d, b)?;
        let gestellt = Vermerk { person: String::new(), datum: String::new() };
        let bauteil = Bauteil::aus(&objekt, d, b)?;
        Ok(Self {
            art: Schritt::Anfordern,
            id: 0,
            befund: befund.into(),
            entwurf: Anfrage { leitung, bauteil, namen, grund: String::new(), mass, gestellt, entscheid: None },
            mass: mass_text(&mass),
            text: String::new(),
            person: String::new(),
            datum: crate::bestand::ansicht::heute(),
        })
    }
    fn zu(id: u32, a: &Anfrage, art: Schritt) -> Self {
        Self {
            art,
            id,
            befund: String::new(),
            entwurf: a.clone(),
            mass: mass_text(&if art == Schritt::Zustimmen { a.gilt() } else { a.mass }),
            text: if art == Schritt::Aendern { a.grund.clone() } else { String::new() },
            person: String::new(),
            datum: crate::bestand::ansicht::heute(),
        }
    }
    fn masse(&self) -> R<Mass> {
        let [breite, hoehe, laengs, hoch] = &self.mass;
        let versatz = |t: &String, was: &str| if t.trim().is_empty() { Ok(0.) } else { lesen(t, was) };
        Ok(Mass {
            breite: lesen(breite, "Breite")?,
            hoehe: lesen(hoehe, "Höhe")?,
            laengs: versatz(laengs, "Versatz")?,
            hoch: versatz(hoch, "Versatz")?,
        })
    }
    fn gelesen(&self) -> R<Vorgang> {
        let (anfrage, person, datum) = (self.id, self.person.clone(), self.datum.clone());
        let text = self.text.clone();
        Ok(match self.art {
            Schritt::Anfordern => {
                Vorgang::Anfordern { befund: self.befund.clone(), mass: self.masse()?, grund: text, person, datum }
            }
            Schritt::Aendern => Vorgang::Aendern { anfrage, mass: self.masse()?, grund: text, person, datum },
            Schritt::Zustimmen => {
                Vorgang::Zustimmen { anfrage, mass: Some(self.masse()?), anmerkung: text, person, datum }
            }
            Schritt::Ablehnen => Vorgang::Ablehnen { anfrage, grund: text, person, datum },
            Schritt::Uebernehmen => Vorgang::Uebernehmen { anfrage, person, datum },
        })
    }
}

pub(crate) enum Tat {
    Waehlen(u32),
    Schritt(u32, Schritt),
    Vorgang(Vorgang),
    Uebernehmen,
    Verwerfen,
    Zeigen(u32),
}

impl Plan {
    /// Rechnet Zustand und Lage aller Anfragen einmal je Planstand.
    pub(crate) fn durchbruch_nachfuehren(&mut self, revision: [u64; 2]) {
        let seite = &self.kollision.durchbruch;
        if seite.eintraege.as_ref().is_some_and(|e| e.0 == revision) {
            return;
        }
        let (d, b) = (&self.doc, &self.book);
        let ids: std::collections::BTreeSet<u32> =
            b.durchbruchsanfragen.liste.keys().chain(b.durchbrueche.0.keys()).copied().collect();
        let eintrag = |id: u32| {
            let (anfrage, da) = (b.durchbruchsanfragen.liste.get(&id), b.durchbrueche.0.get(&id));
            // Eine Öffnung steht dort, wo sie hergestellt ist. Sonst zählt die
            // Stelle, an der die Leitung heute durch das Bauteil führt.
            let ort = match (da, anfrage) {
                (Some(x), _) => Teil::neu(&x.bauteil, d, b).ok().map(|t| (t.ix, t.umriss(&x.lage))),
                (None, Some(a)) => a.stelle(d, b).ok().and_then(|(rohr, t)| Some((t.ix, t.umriss(&t.lage(&rohr, &a.gilt()).ok()?)))),
                (None, None) => None,
            };
            let stand = stand(id, d, b).unwrap_or_else(|| Stand::NeuPruefen(vec!["Die Anfrage fehlt".into()]));
            Eintrag { id, stand, ort, offen: da.is_some() }
        };
        let neu = ids.into_iter().map(eintrag).collect();
        self.kollision.durchbruch.eintraege = Some((revision, neu));
    }

    pub(crate) fn durchbruch_tat(&mut self, tat: Tat) -> R<()> {
        match tat {
            Tat::Waehlen(id) => self.kollision.durchbruch.zeigen(id),
            Tat::Schritt(id, art) => self.kollision.durchbruch.schritt(id, art, &self.book),
            Tat::Vorgang(v) => {
                v.ausfuehren(self)?;
            }
            Tat::Uebernehmen => {
                let (f, _) = self.kollision.durchbruch.formular.as_ref().ok_or("Es gibt keine Eingabe.")?;
                let (neu, id) = (f.art == Schritt::Anfordern, f.id);
                f.gelesen()?.ausfuehren(self)?;
                let id = if neu { self.book.durchbruchsanfragen.zaehler } else { id };
                self.kollision.durchbruch.zeigen(id);
            }
            Tat::Verwerfen => self.kollision.durchbruch.verwerfen(),
            Tat::Zeigen(id) => {
                let ort = self.kollision.durchbruch.liste().iter().find(|e| e.id == id).and_then(|e| e.ort.as_ref());
                let ix = ort.map(|o| o.0).ok_or("Diese Stelle gibt es im heutigen Modell nicht.")?;
                if ix != self.book.index() && !self.switch_floor(ix) {
                    return Err("Das Geschoss lässt sich gerade nicht wechseln.".into());
                }
                self.kollision.durchbruch.zeigen(id);
                self.kollision.open = false;
                self.fit = true;
            }
        }
        Ok(())
    }

    /// Inhalt der Seite. Der Aufrufer hält den Zustand während des Zeichnens.
    pub(crate) fn durchbruch_seite(&self, ui: &mut Ui, flaeche: Vec2, s: &mut Seite) -> Option<Tat> {
        let mut tat = None;
        if flaeche.x < 860. {
            spalte(ui, "anfragen", vec2(flaeche.x, flaeche.y * 0.36), |ui| tat = liste(ui, &self.book, s));
            ui.separator();
            spalte(ui, "anfrage", vec2(flaeche.x, flaeche.y * 0.58), |ui| tat = self.rechts(ui, s).or(tat.take()));
        } else {
            ui.horizontal_top(|ui| {
                spalte(ui, "anfragen", vec2(flaeche.x * 0.38, flaeche.y), |ui| tat = liste(ui, &self.book, s));
                ui.separator();
                spalte(ui, "anfrage", vec2(flaeche.x * 0.58, flaeche.y), |ui| tat = self.rechts(ui, s).or(tat.take()));
            });
        }
        tat
    }

    fn rechts(&self, ui: &mut Ui, s: &mut Seite) -> Option<Tat> {
        if let Some((f, _)) = s.formular.as_mut() {
            return self.eingabe(ui, f);
        }
        let Some(id) = s.wahl else {
            ui.label(txt("Links eine Anfrage wählen. Eine neue beginnt an einer Überschneidung auf der Seite „Befunde“.").size(13.));
            return None;
        };
        let e = s.liste().iter().find(|e| e.id == id)?;
        self.einzelheiten(ui, e)
    }

    fn einzelheiten(&self, ui: &mut Ui, e: &Eintrag) -> Option<Tat> {
        let (d, b, id) = (&self.doc, &self.book, e.id);
        ui.label(bold(format!("{} · {}", kennung(id), e.stand.titel()), 16.).color(farbe(&e.stand)));
        let Some(a) = b.durchbruchsanfragen.liste.get(&id) else {
            let knopf = ui.add(knopf("Öffnung schließen", false));
            return knopf.clicked().then_some(Tat::Vorgang(Vorgang::Schliessen { anfrage: id }));
        };
        let zeile = |ui: &mut Ui, t: String| ui.label(txt(t).size(14.).color(INK));
        zeile(ui, format!("{} durch {}", a.namen[0], a.namen[1]));
        zeile(ui, format!("Grund: {}", a.grund));
        ui.add_space(4.);
        zeile(ui, format!("Technik: {} · {}", a.mass.text(), a.gestellt.text()));
        match &a.entscheid {
            Some(Entscheid::Zugestimmt { vermerk, mass, anmerkung, .. }) => {
                zeile(ui, format!("Tragwerk: zugestimmt mit {} · {}", mass.text(), vermerk.text()));
                if !anmerkung.is_empty() {
                    zeile(ui, format!("Anmerkung: {anmerkung}"));
                }
            }
            Some(Entscheid::Abgelehnt { vermerk, grund }) => {
                zeile(ui, format!("Tragwerk: abgelehnt · {}", vermerk.text()));
                zeile(ui, format!("Grund der Ablehnung: {grund}"));
            }
            None => {}
        }
        if let Some(x) = b.durchbrueche.0.get(&id) {
            let [breite, hoehe] = [x.lage.breite, x.lage.hoehe].map(|v| zahl(v * 1000.));
            zeile(ui, format!("Architektur: Öffnung {breite} × {hoehe} mm im Modell · {}", x.uebernommen.text()));
        }
        if let Some(wer) = e.stand.naechster() {
            ui.label(txt(format!("Nächster Schritt: {wer}")).size(13.).color(SUB));
        }
        self.tragwerksangaben(ui, a, id, a.lage(id, &a.gilt(), d, b));

        let mut tat = None;
        let mut schritte: Vec<Schritt> = match e.stand {
            Stand::Angefragt | Stand::NeuPruefen(_) => vec![Schritt::Zustimmen, Schritt::Ablehnen, Schritt::Aendern],
            Stand::Zugestimmt => vec![Schritt::Uebernehmen, Schritt::Aendern],
            Stand::Abgelehnt => vec![Schritt::Aendern],
            Stand::Hergestellt => vec![Schritt::Aendern],
        };
        ui.add_space(8.);
        ui.horizontal_wrapped(|ui| {
            for (i, s) in schritte.drain(..).enumerate() {
                let erster = i == 0 && e.stand != Stand::Hergestellt;
                if ui.add(knopf(&format!("{} …", s.titel()), erster)).clicked() {
                    tat = Some(Tat::Schritt(id, s));
                }
            }
            if ui.add(knopf("Im Grundriss zeigen", false)).clicked() {
                tat = Some(Tat::Zeigen(id));
            }
            if e.offen {
                if ui.add(knopf("Öffnung schließen", false)).clicked() {
                    tat = Some(Tat::Vorgang(Vorgang::Schliessen { anfrage: id }));
                }
            } else if ui.add(knopf("Anfrage zurückziehen", false)).clicked() {
                tat = Some(Tat::Vorgang(Vorgang::Zurueckziehen { anfrage: id }));
            }
        });
        tat
    }

    /// Lage im Bauteil und vorhandene Werte. PLAN bewertet sie nicht.
    fn tragwerksangaben(&self, ui: &mut Ui, a: &Anfrage, id: u32, lage: R<Lage>) {
        let (d, b) = (&self.doc, &self.book);
        ui.add_space(8.);
        ui.label(bold("Lage im Bauteil", 14.));
        match lage.and_then(|l| Ok((l, a.stelle(d, b)?.1))) {
            Ok((l, teil)) => {
                Grid::new("durchbruch-lage").num_columns(2).spacing([16., 4.]).show(ui, |ui| {
                    let (flaeche, volumen) = teil.abzug(&l);
                    let k = |v: f64| format!("{v:.4}").replace('.', ",");
                    let menge = ("Öffnungsfläche und Abzug", format!("{} m² · {} m³", k(flaeche), k(volumen)));
                    for (was, wert) in teil.angaben(&l).into_iter().chain([menge]) {
                        ui.label(txt(was).size(13.));
                        ui.label(txt(wert).size(13.).color(INK));
                        ui.end_row();
                    }
                });
            }
            Err(e) => {
                ui.label(txt(e).size(13.).color(WARNUNG));
            }
        }
        let andere = b.durchbrueche.0.iter().filter(|(x, y)| **x != id && y.bauteil == a.bauteil);
        let andere: Vec<String> = andere.map(|(x, _)| kennung(*x)).collect();
        if !andere.is_empty() {
            ui.label(txt(format!("Weitere Durchbrüche in diesem Bauteil: {}", andere.join(", "))).size(13.).color(INK));
        }
        let key = a.bauteil.objekt(b);
        let angabe = b.tragangaben.zu(&key);
        let quelle = angabe.map_or_else(String::new, |x| format!(" ({})", x.herkunft()));
        ui.label(txt(format!("Tragfunktion: {}{quelle}", crate::tragangaben::titel(angabe))).size(13.));
        let wert = match self.tragwerkslauf_wert(&key) {
            Some(w) => format!("Probelauf ohne Durchbruch: {w}"),
            None => "Für dieses Bauteil liegt kein Rechenwert vor.".into(),
        };
        ui.label(txt(wert).size(13.));
        ui.label(txt("Ob der Durchbruch statisch zulässig ist, entscheidet die Tragwerksplanung.").size(13.).color(SUB));
    }

    fn eingabe(&self, ui: &mut Ui, f: &mut Formular) -> Option<Tat> {
        let titel = if f.id == 0 { f.art.titel().to_owned() } else { format!("{} · {}", kennung(f.id), f.art.titel()) };
        ui.label(bold(titel, 16.));
        ui.label(txt(format!("{} durch {}", f.entwurf.namen[0], f.entwurf.namen[1])).size(14.).color(INK));
        if f.art == Schritt::Zustimmen {
            ui.label(txt(format!("Angefragt: {}. Eine andere Größe gilt als Korrektur.", f.entwurf.mass.text())).size(13.));
        }
        let decke = matches!(f.entwurf.bauteil, Bauteil::Decke(_));
        let masse = if decke {
            ["Breite in X", "Breite in Y", "Versatz in X", "Versatz in Y"]
        } else {
            ["Breite", "Höhe", "Versatz zum Bauteilende", "Versatz nach oben"]
        };
        let (text, person) = match f.art {
            Schritt::Anfordern | Schritt::Aendern => (Some("Grund"), "Angefragt von"),
            Schritt::Zustimmen => (Some("Anmerkung (freiwillig)"), "Zugestimmt von"),
            Schritt::Ablehnen => (Some("Grund der Ablehnung"), "Abgelehnt von"),
            Schritt::Uebernehmen => (None, "Übernommen von"),
        };
        Grid::new("durchbruch-eingabe").num_columns(2).spacing([12., 8.]).show(ui, |ui| {
            if f.art.mit_mass() {
                for (was, wert) in masse.into_iter().zip(f.mass.iter_mut()) {
                    feld(ui, was, wert, "mm");
                }
            }
            if let Some(was) = text {
                feld(ui, was, &mut f.text, "");
            }
            feld(ui, person, &mut f.person, "");
            feld(ui, "Datum", &mut f.datum, "");
        });
        let mut tat = None;
        ui.add_space(8.);
        ui.horizontal_wrapped(|ui| {
            if ui.add(knopf(f.art.knopf(), true)).clicked() {
                tat = Some(Tat::Uebernehmen);
            }
            if ui.add(knopf("Abbrechen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
        });
        if f.art == Schritt::Zustimmen {
            ui.label(txt("Die Zustimmung verfällt, sobald sich Leitung oder Bauteil ändert.").size(13.));
        }
        if f.art != Schritt::Ablehnen {
            let mass = if f.art.mit_mass() { f.masse() } else { Ok(f.entwurf.gilt()) };
            let lage = mass.and_then(|m| f.entwurf.lage(f.id, &m, &self.doc, &self.book));
            self.tragwerksangaben(ui, &f.entwurf, f.id, lage);
        }
        tat
    }
}

fn liste(ui: &mut Ui, b: &Book, s: &mut Seite) -> Option<Tat> {
    let mut tat = None;
    ui.checkbox(&mut s.nur_offene, "Nur mit nächstem Schritt");
    let mut leer = true;
    for e in s.liste().iter().filter(|e| !s.nur_offene || e.stand.naechster().is_some()) {
        leer = false;
        let namen = b.durchbruchsanfragen.liste.get(&e.id).map_or_else(String::new, |a| format!(" · {}", a.namen[1]));
        let text = txt(format!("{}{namen}\n{}", kennung(e.id), e.stand.titel())).size(13.);
        if ui.selectable_label(s.wahl == Some(e.id), text.color(farbe(&e.stand))).clicked() {
            tat = Some(Tat::Waehlen(e.id));
        }
    }
    if leer {
        ui.label(txt("Hier steht noch keine Anfrage.").size(13.));
    }
    tat
}
