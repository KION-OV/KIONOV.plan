//! BAA-02, BAA-03 · Breiten, Höhen und stufenlose Wege im Fenster
//! „Bewegungsflächen“ und im Grundriss. Jede Änderung wird ein
//! [`Wegauftrag`].
use super::breiten::{
    breitenstand, raumschritt, tuerschritt, Breitenstand, Raumbefund, Tuerbefund,
};
use super::stufenlos::{
    anlagenschritt, wegschritt, wegstand, Anlagenbefund, Unterbrechung, Wegstand, Zielbefund,
};
use super::wege::{alle_anlagen, Anlagenangabe, Anlagenart, Groesse, Haltangabe, Wegauftrag, Wege};
use super::{komma, umgebung, Quelle, R};
use crate::app::{bold, txt, Plan, INK, RED, SUB, TEAL, WARNUNG};
use crate::detail::Book;
use crate::kern::Pt;
use crate::wegsuche::ansicht::{engstelle_zeichnen, marke, unterbrechung_zeichnen, weg_zeichnen};
use crate::wegsuche::ebenenname;
use crate::wegsuche::grenzwert::{self, feldzeile, meter, Urteil};
use crate::wegsuche::Engstelle;
use eframe::egui::*;
use std::cell::RefCell;
use std::sync::Arc;

#[derive(Clone, Copy, Default, PartialEq)]
enum Bereich {
    #[default]
    Flaechen,
    Breiten,
    Stufenlos,
}

/// Gewählte Zeile, ihre Stelle steht im Grundriss.
#[derive(Clone, PartialEq)]
enum Wahl {
    Tuer(u32),
    Raum(String),
    Ziel(String),
}

type Gemerkt<T> = RefCell<Option<(u64, R<Arc<T>>)>>;

/// Rampe oder Aufzug vor dem Eintragen.
struct Anlagenentwurf {
    /// `None` bei einer neuen Anlage.
    id: Option<u32>,
    art: Anlagenart,
    name: String,
    halte: Vec<Haltangabe>,
    breite: String,
    lauf: String,
    quelle: Quelle,
}
impl Anlagenentwurf {
    fn neu() -> Self {
        Self {
            id: None,
            art: Anlagenart::Aufzug,
            name: String::new(),
            halte: Vec::new(),
            breite: String::new(),
            lauf: String::new(),
            quelle: Quelle::default(),
        }
    }
    /// Ein Punkt je Geschoss, ein neuer ersetzt den alten.
    fn halt(&mut self, ebene: usize, ort: Pt) {
        self.halte.retain(|h| h.ebene != ebene);
        self.halte.push(Haltangabe { ebene, ort });
        self.halte.sort_by_key(|h| h.ebene);
    }
    fn angabe(&self) -> R<Anlagenangabe> {
        let feld = |was: &str, t: &str| meter(t).map_err(|e| format!("{was}: {e}"));
        Ok(Anlagenangabe {
            art: self.art,
            name: self.name.clone(),
            halte: self.halte.clone(),
            breite: feld("Breite", &self.breite)?,
            lauf: match self.art {
                Anlagenart::Aufzug => None,
                Anlagenart::Rampe => Some(feld("Lauflänge", &self.lauf)?),
            },
            quelle: self.quelle.clone(),
        })
    }
}

/// Sitzungszustand. Nicht im Projekt gespeichert.
#[derive(Default)]
pub(super) struct Eingabe {
    bereich: Bereich,
    wahl: Option<Wahl>,
    groesse: Groesse,
    grenzwert: grenzwert::Eingabe,
    breiten: Gemerkt<Breitenstand>,
    stufenlos: Gemerkt<Wegstand>,
    anlage: Option<Anlagenentwurf>,
}
impl Eingabe {
    pub(super) fn zu_den_flaechen(&mut self) {
        self.bereich = Bereich::Flaechen;
    }
    /// Umschalter oben im Fenster.
    pub(super) fn bereiche(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (b, titel) in [
                (Bereich::Flaechen, "Flächen"),
                (Bereich::Breiten, "Breiten und Höhen"),
                (Bereich::Stufenlos, "Stufenloser Weg"),
            ] {
                ui.selectable_value(&mut self.bereich, b, txt(titel));
            }
        });
    }
}

/// Ausgewerteter Bereich für ein Bild.
pub(super) enum Ansicht {
    Breiten(R<Arc<Breitenstand>>),
    Stufenlos(R<Arc<Wegstand>>),
}

/// Rechnet einmal je Modellstand. Nach einer Änderung am Plan bleibt kein
/// altes Ergebnis stehen.
fn gemerkt<T>(cache: &Gemerkt<T>, epoche: u64, neu: impl FnOnce() -> R<T>) -> R<Arc<T>> {
    let mut cache = cache.borrow_mut();
    if let Some((e, s)) = cache.as_ref() {
        if *e == epoche {
            return s.clone();
        }
    }
    let s = neu().map(Arc::new);
    *cache = Some((epoche, s.clone()));
    s
}

impl Plan {
    pub(super) fn breiten_stand(&self) -> R<Arc<Breitenstand>> {
        gemerkt(
            &self.barrierefrei.wege.breiten,
            self.revision.epoch(),
            || breitenstand(&self.doc, &self.book),
        )
    }

    pub(super) fn stufenlos_stand(&self) -> R<Arc<Wegstand>> {
        gemerkt(
            &self.barrierefrei.wege.stufenlos,
            self.revision.epoch(),
            || wegstand(&self.doc, &self.book),
        )
    }

    /// Aus dem Rechtsklickmenü: Anschluss einer Rampe oder eines Aufzugs auf
    /// dem aktiven Geschoss, auf volle Zentimeter.
    pub(super) fn anlage_anschliessen(&mut self, p: Pt) {
        let rund = |v: f64| (v * 100.).round() / 100.;
        let ebene = self.book.index();
        let w = &mut self.barrierefrei;
        w.fenster = true;
        w.wege.bereich = Bereich::Stufenlos;
        w.wege
            .anlage
            .get_or_insert_with(Anlagenentwurf::neu)
            .halt(ebene, Pt::new(rund(p.x), rund(p.y)));
    }

    /// Offener Bereich neben den Bewegungsflächen. Gerechnet wird nur er.
    pub(super) fn barrierewege_ansicht(&self) -> Option<Ansicht> {
        match self.barrierefrei.wege.bereich {
            Bereich::Flaechen => None,
            Bereich::Breiten => Some(Ansicht::Breiten(self.breiten_stand())),
            Bereich::Stufenlos => Some(Ansicht::Stufenlos(self.stufenlos_stand())),
        }
    }

    /// Gewählte Stelle im aktiven Geschoss.
    pub(super) fn barrierewege_zeichnen(&self, p: &Painter, map: &dyn Fn(Pt) -> Pos2) {
        let ebene = self.book.index();
        let e = &self.barrierefrei.wege;
        match self.barrierewege_ansicht() {
            Some(Ansicht::Breiten(Ok(s))) => match &e.wahl {
                Some(Wahl::Tuer(id)) => {
                    let t = s.tueren.iter().find(|t| t.id == *id && t.ebene == ebene);
                    if let Some(t) = t {
                        tuer_zeichnen(p, t, map);
                    }
                }
                Some(Wahl::Raum(key)) => {
                    let r = s.raeume.iter().find(|r| r.key == *key && r.ebene == ebene);
                    if let Some(r) = r {
                        raum_zeichnen(p, r, map);
                    }
                }
                _ => {}
            },
            Some(Ansicht::Stufenlos(Ok(s))) => stufenlos_zeichnen(p, &s, e, ebene, map),
            _ => {}
        }
    }
}

/// Kein Urteil steht im Plan in Weiß oder Schwarz, damit die Marke lesbar bleibt.
fn markenfarbe(u: &Urteil) -> Color32 {
    match u {
        Urteil::Eingehalten => TEAL,
        andere => andere.farbe(),
    }
}

fn tuer_zeichnen(p: &Painter, t: &Tuerbefund, map: &dyn Fn(Pt) -> Pos2) {
    let stelle = Engstelle {
        ebene: t.ebene,
        von: t.von,
        bis: t.bis,
        breite: t.licht.map_or(t.rohbau[0], |l| l[0]),
        name: format!("Tür #{}", t.id),
        tuer: Some(t.id),
        roh: t.licht.is_none(),
    };
    engstelle_zeichnen(p, &stelle, markenfarbe(&t.breite), map);
}

fn raum_zeichnen(p: &Painter, r: &Raumbefund, map: &dyn Fn(Pt) -> Pos2) {
    if let (Some(e), Some(u)) = (&r.engste, &r.breite) {
        engstelle_zeichnen(p, e, markenfarbe(u), map);
    }
    let text = format!("lichte Höhe {} m", komma(r.hoehe.frei(), 2));
    marke(p, map(r.niedrig), &text, markenfarbe(&r.raumhoehe));
}

/// Anschlüsse immer, dazu der gewählte Weg. Ohne Wahl stehen alle
/// Unterbrechungen des Geschosses im Plan.
fn stufenlos_zeichnen(
    p: &Painter,
    s: &Wegstand,
    e: &Eingabe,
    ebene: usize,
    map: &dyn Fn(Pt) -> Pos2,
) {
    for a in &s.anlagen {
        for (_, ort) in a.halte.iter().filter(|h| h.0 == ebene) {
            anschluss_zeichnen(p, map(*ort), &a.titel, TEAL);
        }
    }
    for h in e.anlage.iter().flat_map(|a| &a.halte) {
        if h.ebene == ebene {
            anschluss_zeichnen(p, map(h.ort), "Entwurf", WARNUNG);
        }
    }
    let gewaehlt = |b: &&Zielbefund| match &e.wahl {
        Some(Wahl::Ziel(key)) => *key == b.key,
        _ => false,
    };
    let einer = s.befunde.iter().find(gewaehlt);
    if let Some((b, w)) = einer.and_then(|b| Some((b, b.weg.as_ref()?))) {
        let farbe = markenfarbe(&b.urteil);
        weg_zeichnen(p, &s.netz, w, ebene, "Weg", farbe, false, map);
    }
    for b in s.befunde.iter().filter(|b| einer.is_none_or(|x| x == *b)) {
        for u in b.stellen.iter().filter(|u| u.ebene == ebene) {
            stelle_zeichnen(p, u, map);
        }
    }
}

fn stelle_zeichnen(p: &Painter, u: &Unterbrechung, map: &dyn Fn(Pt) -> Pos2) {
    match &u.engstelle {
        Some(x) => engstelle_zeichnen(p, x, RED, map),
        None => unterbrechung_zeichnen(p, map(u.ort), "Unterbrechung"),
    }
}

fn anschluss_zeichnen(p: &Painter, at: Pos2, titel: &str, farbe: Color32) {
    let r = Rect::from_center_size(at, vec2(12., 12.));
    p.rect_filled(r, 2_f32, farbe);
    marke(p, at + vec2(0., 16.), titel, farbe);
}

impl Ansicht {
    pub(super) fn zeigen(
        &self,
        ui: &mut Ui,
        book: &Book,
        e: &mut Eingabe,
        neu: &mut Option<Wegauftrag>,
    ) {
        match self {
            Self::Breiten(Ok(s)) => breiten(ui, book, s, e, neu),
            Self::Stufenlos(Ok(s)) => stufenlos(ui, book, s, e, neu),
            Self::Breiten(Err(t)) | Self::Stufenlos(Err(t)) => {
                ui.label(txt(t.as_str()).color(RED));
            }
        }
    }
}

fn urteil(ui: &mut Ui, was: &str, u: &Urteil) {
    ui.label(txt(format!("{was}: {}", u.text())).color(u.farbe()));
}

fn breiten(
    ui: &mut Ui,
    book: &Book,
    s: &Breitenstand,
    e: &mut Eingabe,
    neu: &mut Option<Wegauftrag>,
) {
    ui.label(bold("Türen", 12.5).color(SUB));
    if s.tueren.is_empty() {
        ui.label(txt("Im Modell gibt es noch keine Tür.").color(SUB));
    }
    for t in &s.tueren {
        let u = t.schwerstes();
        let mass = t.licht.map_or_else(
            || format!("Rohbau {} m", komma(t.rohbau[0], 3)),
            |l| format!("licht {} m", komma(l[0], 3)),
        );
        let titel = format!(
            "Tür #{} · {} · {mass} · {}",
            t.id,
            ebenenname(book, t.ebene),
            u.titel()
        );
        if zeile(ui, titel, u, &mut e.wahl, Wahl::Tuer(t.id)) {
            ui.label(txt(t.masse()).color(INK));
            urteil(ui, Groesse::Tuerbreite.kurz(), &t.breite);
            urteil(ui, Groesse::Tuerhoehe.kurz(), &t.hoehe);
            reserve(ui, s, &tuerschritt(t.id));
        }
    }
    ui.separator();
    ui.label(bold("Räume und Flure", 12.5).color(SUB));
    if s.raeume.is_empty() {
        ui.label(txt("Im Modell gibt es noch keinen geschlossenen Raum.").color(SUB));
    }
    for r in &s.raeume {
        let u = r.schwerstes();
        let eng = r.engste.as_ref().map_or(String::new(), |x| {
            format!("engste Stelle {} m · ", komma(x.breite, 3))
        });
        let titel = format!(
            "{} · {} · {eng}Höhe {} m · {}",
            r.label,
            ebenenname(book, r.ebene),
            komma(r.hoehe.frei(), 3),
            u.titel()
        );
        if zeile(ui, titel, u, &mut e.wahl, Wahl::Raum(r.key.clone())) {
            raumtext(ui, r);
            reserve(ui, s, &raumschritt(&r.key));
        }
    }
    for h in &s.hinweise {
        ui.label(txt(format!("! {h}")).color(WARNUNG));
    }
    ui.separator();
    ui.label(bold("Grenzwerte", 12.5).color(SUB));
    grenzwerte(ui, book, &book.barrierefrei.wege, &Groesse::BREITEN, e, neu);
    ui.add_space(4.);
    ui.label(
        txt("Verglichen wird die lichte Öffnung zwischen den Rahmen, nicht das Rohbaumaß und nicht der Flügel. Ein offenes Türblatt oder ein Griff kann sie weiter verengen, beides ist nicht modelliert. Vorbemessung, keine Aussage zur Erfüllung einer Norm.")
            .size(11.)
            .color(SUB),
    );
}

/// Abstand zum Grenzwert aus dem Rechenstand.
fn reserve(ui: &mut Ui, s: &Breitenstand, schritt: &str) {
    let teile: Vec<String> = [("Breite", "reserve_breite"), ("Höhe", "reserve_hoehe")]
        .into_iter()
        .filter_map(|(was, n)| {
            let v = s.rechnung.wert(&format!("{schritt}.{n}"))?;
            Some(format!("{was} {} m", komma(v, 3)))
        })
        .collect();
    if !teile.is_empty() {
        let text = format!("Abstand zum Grenzwert: {}", teile.join(", "));
        ui.label(txt(text).color(SUB));
    }
}

fn raumtext(ui: &mut Ui, r: &Raumbefund) {
    if let (Some(x), Some((a, b))) = (&r.engste, r.zwischen) {
        let m = x.mitte();
        ui.label(txt(format!(
            "Engste Stelle zwischen Tür #{a} und Tür #{b} bei x {} m, y {} m",
            komma(m.x, 2),
            komma(m.y, 2)
        )));
    }
    match &r.breite {
        Some(u) => urteil(ui, Groesse::Durchgangsbreite.kurz(), u),
        None => {
            ui.label(txt("Durchgangsbreite: nicht gemessen, weniger als zwei Türen").color(SUB));
        }
    }
    urteil(ui, Groesse::Raumhoehe.kurz(), &r.raumhoehe);
}

/// Wählbare Zeile. `true`, wenn darunter die Einzelheiten stehen.
fn zeile(ui: &mut Ui, titel: String, u: &Urteil, wahl: &mut Option<Wahl>, hier: Wahl) -> bool {
    let aktiv = wahl.as_ref() == Some(&hier);
    if ui
        .selectable_label(aktiv, txt(titel).color(u.farbe()))
        .on_hover_text("Stelle im Grundriss zeigen")
        .clicked()
    {
        *wahl = (!aktiv).then_some(hier);
    }
    aktiv
}

/// Grenzwerte der genannten Größen lesen, eintragen und entfernen.
fn grenzwerte(
    ui: &mut Ui,
    book: &Book,
    w: &Wege,
    groessen: &[Groesse],
    e: &mut Eingabe,
    neu: &mut Option<Wegauftrag>,
) {
    for groesse in groessen.iter().copied() {
        let g = w.grenzwerte.get(&groesse);
        let (text, farbe) = match g {
            None => ("offen".to_string(), WARNUNG),
            Some(g) => match g.gilt(&book.regelwerk) {
                Ok(()) => (g.anzeige(), INK),
                Err(t) => (Urteil::Offen(t).text(), WARNUNG),
            },
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(format!("{}: {text}", groesse.titel())).color(farbe));
            if g.is_some() && ui.button(txt("Grenzwert entfernen")).clicked() {
                *neu = Some(Wegauftrag::GrenzwertEntfernen { groesse });
            }
        });
    }
    if !groessen.contains(&e.groesse) {
        e.groesse = groessen[0];
    }
    ui.horizontal_wrapped(|ui| {
        for g in groessen.iter().copied() {
            ui.selectable_value(&mut e.groesse, g, txt(g.kurz()));
        }
    });
    if !e.grenzwert.zeigen(ui, book) {
        return;
    }
    match e.grenzwert.angabe() {
        Ok(angabe) => {
            if ui.button(txt("Grenzwert eintragen")).clicked() {
                *neu = Some(Wegauftrag::GrenzwertSetzen {
                    groesse: e.groesse,
                    angabe,
                });
            }
        }
        Err(t) => {
            ui.label(txt(t).color(SUB));
        }
    }
}

fn stufenlos(
    ui: &mut Ui,
    book: &Book,
    s: &Wegstand,
    e: &mut Eingabe,
    neu: &mut Option<Wegauftrag>,
) {
    ui.label(bold("Wege vom Eingang", 12.5).color(SUB));
    if s.befunde.is_empty() {
        ui.label(txt("Zuerst Eingang und Räume unten kennzeichnen.").color(SUB));
    }
    for b in &s.befunde {
        let laenge = b.weg.as_ref().filter(|_| b.stellen.is_empty());
        let laenge = laenge.map_or(String::new(), |w| format!("{} m · ", komma(w.laenge, 2)));
        let titel = format!(
            "{} · {} · {} · {laenge}{}",
            b.label,
            ebenenname(book, b.ebene),
            b.nutzung,
            b.urteil.titel()
        );
        if zeile(ui, titel, &b.urteil, &mut e.wahl, Wahl::Ziel(b.key.clone())) {
            zieltext(ui, s, b);
        }
    }
    for h in &s.hinweise {
        ui.label(txt(format!("! {h}")).color(WARNUNG));
    }
    ui.separator();
    ui.label(bold("Eingänge", 12.5).color(SUB));
    eingaenge(ui, book, s, neu);
    ui.separator();
    ui.label(bold("Räume mit stufenlosem Zugang", 12.5).color(SUB));
    zielraeume(ui, book, s, neu);
    ui.separator();
    ui.label(bold("Rampen und Aufzüge", 12.5).color(SUB));
    anlagen(ui, book, s, e, neu);
    ui.separator();
    ui.label(bold("Grenzwerte", 12.5).color(SUB));
    grenzwerte(ui, book, &book.barrierefrei.wege, &Groesse::WEG, e, neu);
    ui.add_space(4.);
    ui.label(
        txt("Schwellen, das Gelände vor dem Eingang und die Kabine des Aufzugs sind nicht modelliert. Vorbemessung, keine Aussage zur Erfüllung einer Norm.")
            .size(11.)
            .color(SUB),
    );
}

fn zieltext(ui: &mut Ui, s: &Wegstand, b: &Zielbefund) {
    for (n, u) in b.stellen.iter().enumerate() {
        let text = format!(
            "{}. {} · x {} m, y {} m",
            n + 1,
            u.grund,
            komma(u.ort.x, 2),
            komma(u.ort.y, 2)
        );
        ui.label(txt(text).color(RED));
    }
    if b.stellen.is_empty() {
        ui.label(txt(b.urteil.text()).color(b.urteil.farbe()));
    }
    let Some(w) = &b.weg else { return };
    let mut ueber: Vec<String> = w.tueren.iter().map(|t| format!("Tür #{t}")).collect();
    ueber.extend(
        w.verbindungen()
            .iter()
            .map(|v| s.netz.verbindungen[*v].titel.clone()),
    );
    let laenge = s.rechnung.wert(&format!("{}.laenge", wegschritt(&b.key)));
    let bis = if b.erreicht {
        ""
    } else {
        " bis zur Unterbrechung"
    };
    ui.label(
        txt(format!(
            "Gezeigter Weg {} m{bis} über {}",
            komma(laenge.unwrap_or(w.laenge), 2),
            ueber.join(", ")
        ))
        .color(SUB),
    );
}

fn eingaenge(ui: &mut Ui, book: &Book, s: &Wegstand, neu: &mut Option<Wegauftrag>) {
    let w = &book.barrierefrei.wege;
    let aussen = s.netz.tueren.iter().filter(|t| t.nach_aussen());
    let mut liste: Vec<(u32, String)> = aussen.map(|t| (t.id, ebenenname(book, t.ebene))).collect();
    for id in &w.eingaenge {
        if !liste.iter().any(|(x, _)| x == id) {
            liste.push((*id, "führt nicht ins Freie".into()));
        }
    }
    if liste.is_empty() {
        ui.label(txt("Keine Tür führt ins Freie.").color(WARNUNG));
    }
    for (tuer, wo) in liste {
        let mut an = w.eingaenge.contains(&tuer);
        let text = format!("Eingang #{tuer} · {wo}");
        if ui.checkbox(&mut an, txt(text)).changed() {
            *neu = Some(if an {
                Wegauftrag::EingangSetzen { tuer }
            } else {
                Wegauftrag::EingangEntfernen { tuer }
            });
        }
    }
}

fn zielraeume(ui: &mut Ui, book: &Book, s: &Wegstand, neu: &mut Option<Wegauftrag>) {
    let w = &book.barrierefrei.wege;
    let da = s.netz.raeume.iter().filter(|r| r.boden);
    let mut liste: Vec<(String, String)> = da
        .map(|r| {
            let text = format!("{} · {}", r.label, ebenenname(book, r.ebene));
            (r.key.clone(), text)
        })
        .collect();
    for (key, label) in &w.ziele {
        if s.netz.raum(key).is_none() {
            liste.push((key.clone(), format!("{label} · nicht im Modell")));
        }
    }
    for (raum, text) in liste {
        let mut an = w.ziele.contains_key(&raum);
        if ui.checkbox(&mut an, txt(text)).changed() {
            *neu = Some(if an {
                Wegauftrag::RaumKennzeichnen { raum }
            } else {
                Wegauftrag::RaumLoesen { raum }
            });
        }
    }
    ui.label(
        txt("Bewegungsflächen im Raum sind seine Nutzungspunkte. Ohne Bewegungsfläche endet der Weg hinter der Raumtür.")
            .size(11.)
            .color(SUB),
    );
}

fn anlagen(ui: &mut Ui, book: &Book, s: &Wegstand, e: &mut Eingabe, neu: &mut Option<Wegauftrag>) {
    for a in &s.anlagen {
        anlagentext(ui, book, s, a);
        // BIM-16: Ein gezeichnetes Bauteil ändert man dort, wo es entstand.
        if crate::erschliessung::bauteil(a.id).is_some() {
            ui.label(txt("Maße unter „Erschließung“ ändern.").color(SUB));
            continue;
        }
        ui.horizontal(|ui| {
            if ui.button(txt(format!("{} bearbeiten", a.titel))).clicked() {
                e.anlage = Some(bearbeiten(a.id, book));
            }
            if ui.button(txt(format!("{} entfernen", a.titel))).clicked() {
                *neu = Some(Wegauftrag::AnlageEntfernen { anlage: a.id });
            }
        });
    }
    if umgebung::ebenen(book) < 2 {
        ui.label(
            txt("Rampe und Aufzug brauchen ein Gebäude mit mindestens zwei Geschossen.").color(SUB),
        );
        return;
    }
    let Some(entwurf) = &mut e.anlage else {
        ui.label(
            txt("Neue Rampe oder neuer Aufzug: im Grundriss mit der rechten Maustaste auf den Anschluss klicken.")
                .color(SUB),
        );
        return;
    };
    let (fertig, auftrag) = anlagenfelder(ui, book, entwurf);
    if auftrag.is_some() {
        *neu = auftrag;
    }
    if fertig {
        e.anlage = None;
    }
}

fn anlagentext(ui: &mut Ui, book: &Book, s: &Wegstand, a: &Anlagenbefund) {
    let wo: Vec<String> = a.halte.iter().map(|h| ebenenname(book, h.0)).collect();
    let alle = alle_anlagen(book);
    let anlage = &alle[&a.id];
    let mut text = format!(
        "{} · {} · {} {} m",
        a.titel,
        wo.join(", "),
        anlage.art.breite(),
        komma(anlage.breite, 3)
    );
    let steigung = format!("{}.steigung", anlagenschritt(a.id));
    if let Some(v) = s.rechnung.wert(&steigung).or(a.steigung) {
        text += &format!(" · Steigung {} m je 1 m", komma(v, 3));
    }
    ui.label(txt(text));
    let quelle = &anlage.quelle;
    ui.label(txt(format!("{} · {}", quelle.beleg, quelle.stand)).color(SUB));
    urteil(ui, "Breite", &a.breite);
    if let Some(u) = &a.neigung {
        urteil(ui, "Steigung", u);
    }
}

fn bearbeiten(id: u32, book: &Book) -> Anlagenentwurf {
    let a = &book.barrierefrei.wege.anlagen[&id];
    let zahl = |v: f64| v.to_string().replace('.', ",");
    Anlagenentwurf {
        id: Some(id),
        art: a.art,
        name: a.name.clone(),
        halte: a
            .lagen(book)
            .into_iter()
            .map(|(ebene, ort)| Haltangabe { ebene, ort })
            .collect(),
        breite: zahl(a.breite),
        lauf: a.lauf.map_or(String::new(), zahl),
        quelle: a.quelle.clone(),
    }
}

/// Felder des Entwurfs. `true` schließt ihn, dazu der Auftrag beim Eintragen.
fn anlagenfelder(ui: &mut Ui, book: &Book, e: &mut Anlagenentwurf) -> (bool, Option<Wegauftrag>) {
    ui.add_space(4.);
    ui.label(bold("Entwurf", 12.5).color(WARNUNG));
    ui.horizontal(|ui| {
        for art in [Anlagenart::Aufzug, Anlagenart::Rampe] {
            ui.selectable_value(&mut e.art, art, txt(art.titel()));
        }
    });
    let mut weg = None;
    for (i, h) in e.halte.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(txt(format!(
                "Anschluss {} · x {} m, y {} m",
                ebenenname(book, h.ebene),
                komma(h.ort.x, 2),
                komma(h.ort.y, 2)
            )));
            if ui
                .button(txt("×"))
                .on_hover_text("Anschluss entfernen")
                .clicked()
            {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        e.halte.remove(i);
    }
    ui.label(
        txt("Weitere Anschlüsse: Geschoss wechseln und im Grundriss rechts klicken.").color(SUB),
    );
    if e.art == Anlagenart::Aufzug
        && !e.halte.is_empty()
        && ui.button(txt("Hält in allen Geschossen hier")).clicked()
    {
        let ort = e.halte[0].ort;
        (0..umgebung::ebenen(book)).for_each(|ix| e.halt(ix, ort));
    }
    feldzeile(ui, "Name", &mut e.name, "Bezeichnung, freiwillig");
    let breite = match e.art {
        Anlagenart::Aufzug => "Lichte Türbreite in m",
        Anlagenart::Rampe => "Lichte Laufbreite in m",
    };
    feldzeile(ui, "Breite", &mut e.breite, breite);
    if e.art == Anlagenart::Rampe {
        let hinweis = "Läufe im Grundriss ohne Podeste, in m";
        feldzeile(ui, "Lauflänge", &mut e.lauf, hinweis);
    }
    feldzeile(ui, "Quelle", &mut e.quelle.beleg, "Datenblatt oder Planung");
    feldzeile(ui, "Stand", &mut e.quelle.stand, "Fassung der Quelle");
    let mut auftrag = None;
    match e.angabe().and_then(|a| a.binden(book).map(|_| a)) {
        Ok(angabe) => {
            if ui
                .button(txt(format!("{} eintragen", e.art.titel())))
                .clicked()
            {
                auftrag = Some(match e.id {
                    Some(anlage) => Wegauftrag::AnlageAendern { anlage, angabe },
                    None => Wegauftrag::AnlageAnlegen { angabe },
                });
            }
        }
        Err(t) => {
            ui.label(txt(t).color(SUB));
        }
    }
    let verworfen = ui.button(txt("Entwurf verwerfen")).clicked();
    (verworfen || auftrag.is_some(), auftrag)
}

/// Für die Fensterprobe.
impl super::Werkzeug {
    pub(crate) fn wege_zeigen(&mut self, stufenlos: bool) {
        self.wege.bereich = if stufenlos { Bereich::Stufenlos } else { Bereich::Breiten };
    }
}
