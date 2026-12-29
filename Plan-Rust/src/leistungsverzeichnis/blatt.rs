//! Leistungsverzeichnis als PDF auf A4: zuerst die Positionen nach Gewerken,
//! danach die Mengenansätze mit Herleitung und einzelnen Abzügen.
use super::{ausgabe::hinweis, Position, Verzeichnis};
use crate::{
    detail::Book,
    listen::druckbar,
    mitrechnung::{kosten::geld, mengenliste::zahl},
    planblatt::{document, width, Drawing, Page},
};
use eframe::egui::{pos2, vec2, Rect};

const BLATT: (f32, f32) = (210., 297.);
const LINKS: f32 = 14.;
const RECHTS: f32 = 196.;
const OBEN: f32 = 28.;
const UNTEN: f32 = 280.;
const TINTE: u32 = 0x112033;
const GRAU: u32 = 0x526278;
const LINIE: u32 = 0xd7dfe8;
const BAND: u32 = 0xe7f4f4;
/// Schriftgrößen in mm und Zeilenabstand als Vielfaches.
const TEXT: f32 = 2.9;
const KLEIN: f32 = 2.45;
const ABSTAND: f32 = 1.45;

/// Rechte Kanten der Zahlenspalten und linke Kanten der Texte.
const X_TEXT: f32 = 31.;
const BREITE_TEXT: f32 = 82.;
const X_MENGE: f32 = 137.;
const X_EINHEIT: f32 = 139.;
const X_PREIS: f32 = 168.;

/// Bricht einen Text um. Zu lange Wörter teilen sich.
pub(super) fn umbrechen(text: &str, groesse: f32, breite: f32, fett: bool) -> Vec<String> {
    let passt = |t: &str| width(t, groesse, fett) <= breite;
    let mut out = Vec::new();
    for absatz in druckbar_mit_zeilen(text) {
        let mut zeile = String::new();
        for wort in absatz.split_whitespace() {
            let probe = if zeile.is_empty() { wort.to_owned() } else { format!("{zeile} {wort}") };
            if passt(&probe) {
                zeile = probe;
                continue;
            }
            if !zeile.is_empty() {
                out.push(std::mem::take(&mut zeile));
            }
            for c in wort.chars() {
                zeile.push(c);
                if !passt(&zeile) && zeile.chars().count() > 1 {
                    zeile.pop();
                    out.push(std::mem::take(&mut zeile));
                    zeile.push(c);
                }
            }
        }
        if !zeile.is_empty() {
            out.push(zeile);
        }
    }
    out
}
fn druckbar_mit_zeilen(text: &str) -> Vec<String> {
    text.lines().map(druckbar).collect()
}

struct Seiten {
    fertig: Vec<Drawing>,
    d: Drawing,
    y: f32,
}
impl Seiten {
    fn umbruch(&mut self) {
        self.fertig.push(std::mem::take(&mut self.d));
        self.y = OBEN;
    }
    /// Beginnt eine neue Seite, wenn `hoch` nicht mehr passt.
    fn platz(&mut self, hoch: f32) {
        if self.y + hoch > UNTEN && self.y > OBEN {
            self.umbruch();
        }
    }
    fn absatz(&mut self, x: f32, breite: f32, text: &str, groesse: f32, farbe: u32, fett: bool) {
        for z in umbrechen(text, groesse, breite, fett) {
            self.platz(groesse * ABSTAND);
            self.d.text(x, self.y + groesse * 0.6, z, groesse, farbe, fett, -1);
            self.y += groesse * ABSTAND;
        }
    }
    fn rechts(&mut self, x: f32, y: f32, text: &str, fett: bool) {
        self.d.text(x, y, druckbar(text), TEXT, TINTE, fett, 1);
    }
    fn band(&mut self, links: &str, rechts: &str) {
        self.platz(24.);
        self.y += 3.;
        self.d.fill(Rect::from_min_size(pos2(LINKS, self.y), vec2(RECHTS - LINKS, 7.)), BAND);
        let platz = RECHTS - LINKS - 4. - width(&druckbar(rechts), TEXT, true) - 4.;
        self.d.field(LINKS + 2., self.y + 3.5, &druckbar(links), 3.2, platz, true);
        self.rechts(RECHTS - 2., self.y + 3.5, rechts, true);
        self.y += 9.;
    }
    fn strich(&mut self) {
        self.d.line(pos2(LINKS, self.y), pos2(RECHTS, self.y), 0.1, LINIE);
        self.y += 1.2;
    }
}

fn betrag(cent: Option<i64>, offen: usize) -> String {
    match cent {
        None => "offen".into(),
        Some(c) if offen > 0 => format!("{} *", geld(c)),
        Some(c) => geld(c),
    }
}

fn position(s: &mut Seiten, p: &Position) {
    let texte = umbrechen(&p.kurztext, TEXT, BREITE_TEXT, true);
    s.platz(texte.len() as f32 * TEXT * ABSTAND + 6.);
    let y = s.y + TEXT * 0.6;
    s.d.text(LINKS + 2., y, p.nummer.clone(), TEXT, TINTE, false, -1);
    let menge = match p.menge {
        Some(m) if p.ohne_menge() > 0 => format!("{} *", zahl(m, 3)),
        Some(m) => zahl(m, 3),
        None => "offen".into(),
    };
    s.rechts(X_MENGE, y, &menge, false);
    s.d.text(X_EINHEIT, y, p.einheit.kurz(), TEXT, TINTE, false, -1);
    s.rechts(X_PREIS, y, &p.preis.map_or_else(|| "offen".into(), |v| zahl(v, 2)), false);
    s.rechts(RECHTS - 2., y, &betrag(p.cent, p.offene()), false);
    s.absatz(X_TEXT, BREITE_TEXT, &p.kurztext, TEXT, TINTE, true);
    if !p.langtext.is_empty() {
        s.absatz(X_TEXT, BREITE_TEXT, &p.langtext, KLEIN, TINTE, false);
    }
    let kodex = p.kodex.iter().map(|k| format!("Kodex {k}"));
    let klein: Vec<String> = kodex.chain(p.amtlich.clone()).collect();
    if !klein.is_empty() {
        s.absatz(X_TEXT, BREITE_TEXT, &klein.join(" · "), KLEIN, GRAU, false);
    }
    for grund in &p.offen {
        let n = p.ansaetze.iter().filter(|a| a.offen.as_ref() == Some(grund)).count();
        s.absatz(X_TEXT, BREITE_TEXT, &format!("Offen bei {n} von {} Bauteilen: {grund}", p.ansaetze.len()), KLEIN, GRAU, false);
    }
    for t in &p.hinweise {
        s.absatz(X_TEXT, BREITE_TEXT, t, KLEIN, GRAU, false);
    }
    s.y += 1.2;
    s.strich();
}

fn mengenansatz(s: &mut Seiten, p: &Position, book: &Book) {
    let summe = p.menge.map_or_else(|| "offen".into(), |m| format!("{} {}", zahl(m, 3), p.einheit.kurz()));
    s.band(&format!("{}  {}", p.nummer, p.kurztext), &summe);
    let breite = X_MENGE - LINKS + 20.;
    for a in &p.ansaetze {
        s.platz(9.);
        let y = s.y + TEXT * 0.6;
        let wert = match (a.menge.brutto, a.menge.wert) {
            (Some(b), _) => zahl(b, 3),
            (None, Some(w)) => zahl(w, 3),
            (None, None) => "offen".into(),
        };
        s.rechts(RECHTS - 2., y, &wert, false);
        s.absatz(LINKS + 2., breite, &format!("{} · {}", book.level_name(a.geschoss), a.bezeichnung), TEXT, TINTE, false);
        let weg = a.menge.offen.as_ref().unwrap_or(&a.menge.herleitung);
        s.absatz(LINKS + 6., breite - 4., weg, KLEIN, GRAU, false);
        for x in &a.menge.abzuege {
            s.platz(TEXT * ABSTAND);
            let y = s.y + TEXT * 0.6;
            s.rechts(RECHTS - 2., y, &format!("– {}", zahl(x.wert, 3)), false);
            s.absatz(LINKS + 6., breite - 4., &format!("Abzug {}", x.text), TEXT, TINTE, false);
        }
        if let (Some(_), Some(w)) = (a.menge.brutto, a.menge.wert) {
            s.platz(TEXT * ABSTAND);
            let y = s.y + TEXT * 0.6;
            s.rechts(RECHTS - 2., y, &format!("= {}", zahl(w, 3)), true);
            s.y += TEXT * ABSTAND;
        }
        s.y += 0.8;
        s.strich();
    }
}

pub(super) fn pdf(v: &Verzeichnis, book: &Book) -> Result<Vec<u8>, String> {
    if v.positionen.is_empty() {
        return Err("Das Leistungsverzeichnis hat noch keine Positionen.".into());
    }
    let mut s = Seiten { fertig: Vec::new(), d: Drawing::default(), y: OBEN };
    s.absatz(LINKS, RECHTS - LINKS, "Leistungsverzeichnis", 6., TINTE, true);
    s.y += 2.;
    s.absatz(LINKS, RECHTS - LINKS, &hinweis(v), KLEIN, GRAU, false);
    s.y += 2.;
    for g in v.summen() {
        s.platz(TEXT * ABSTAND + 1.);
        let y = s.y + TEXT * 0.6;
        s.rechts(RECHTS - 2., y, &betrag(g.cent, g.offen), false);
        s.absatz(LINKS + 2., 120., &format!("{:02}  {}", g.gewerk.nummer(), g.gewerk.titel()), TEXT, TINTE, false);
    }
    s.y += 1.;
    s.strich();
    let y = s.y + TEXT * 0.6;
    let summe = v.positionen.iter().any(|p| p.cent.is_some()).then_some(v.netto);
    s.rechts(RECHTS - 2., y, &betrag(summe, v.offen()), true);
    s.absatz(LINKS + 2., 120., "Summe netto", TEXT, TINTE, true);
    if v.offen() > 0 {
        s.absatz(LINKS + 2., 160., "* Teilbetrag oder Teilmenge. Offene Bauteile sind nicht enthalten.", KLEIN, GRAU, false);
    }
    s.y += 3.;
    let mut gewerk = None;
    let summen = v.summen();
    for p in &v.positionen {
        if gewerk != Some(p.gewerk) {
            gewerk = Some(p.gewerk);
            let g = summen.iter().find(|g| g.gewerk == p.gewerk).ok_or("Die Summe eines Gewerks fehlt.")?;
            s.band(&format!("{:02}  {}", p.gewerk.nummer(), p.gewerk.titel()), &betrag(g.cent, g.offen));
        }
        position(&mut s, p);
    }
    if !v.enthalten.is_empty() {
        s.band("Ohne eigene Position", "");
        for e in &v.enthalten {
            s.absatz(LINKS + 2., 170., &format!("{} ({} Bauteile): {}", e.titel, e.anzahl, e.grund), TEXT, TINTE, false);
        }
    }
    s.umbruch();
    s.absatz(LINKS, RECHTS - LINKS, "Mengenansätze", 5., TINTE, true);
    s.absatz(LINKS, RECHTS - LINKS, "Je Bauteil die Menge vor Abzug, jede abgezogene Öffnung und das Ergebnis.", KLEIN, GRAU, false);
    for p in &v.positionen {
        mengenansatz(&mut s, p, book);
    }
    s.fertig.push(s.d);

    let m = &book.meta;
    let n = s.fertig.len();
    let seiten = s.fertig.into_iter().enumerate().map(|(i, mut d)| {
        d.field(LINKS, 14., &druckbar(&m.project), 3.6, 110., true);
        d.text(RECHTS, 14., druckbar(&format!("{} · Index {} · {}", m.code, m.revision, m.date)), KLEIN, GRAU, false, 1);
        d.line(pos2(LINKS, 19.), pos2(RECHTS, 19.), 0.25, TINTE);
        d.text(LINKS, 288., druckbar(&format!("Leistungsverzeichnis · {}", m.author)), KLEIN, GRAU, false, -1);
        d.text(RECHTS, 288., format!("Seite {} von {n}", i + 1), KLEIN, GRAU, false, 1);
        Page { w: BLATT.0, h: BLATT.1, d }
    });
    document(seiten.collect())
}
