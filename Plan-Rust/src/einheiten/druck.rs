//! Farbiger Plan auf Planblatt, im Planbuch und im PDF. Alle drei zeichnen
//! über [`Blattplan`], die Farben entsprechen denen am Bildschirm.
use super::ansicht::ton;
use super::profil::{Beleg, Profilart};
use super::rechnung::{Einheitwert, Ergebnis, Raumwert};
use crate::ausgabe::Meta;
use crate::brandschutz::formen;
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::planblatt::{platz, width, Drawing};
use eframe::egui::{vec2, Color32, Pos2, Rect};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

const SCHRIFT: f32 = 2.45;
const ZEILE: f32 = 3.5;

type Merker = Option<(Doc, Box<Book>, Arc<Ergebnis>)>;
thread_local! {
    /// Die Blattansicht zeichnet laufend neu und jedes Geschoss einzeln.
    /// Gerechnet wird nur nach einer Änderung.
    static LETZTER: RefCell<Merker> = const { RefCell::new(None) };
}
fn stand(doc: &Doc, book: &Book) -> Arc<Ergebnis> {
    LETZTER.with(|l| {
        let mut l = l.borrow_mut();
        if let Some((d, b, s)) = l.as_ref() {
            if super::fenster::gleich(d, b, doc, book) {
                return s.clone();
            }
        }
        let s = Arc::new(super::rechnen(doc, book));
        *l = Some((doc.clone(), Box::new(book.clone()), s.clone()));
        s
    })
}

fn rgb(f: Color32) -> u32 {
    (u32::from(f.r()) << 16) | (u32::from(f.g()) << 8) | u32::from(f.b())
}
/// Ton auf weißem Papier mit dieser Deckkraft.
fn hell(f: Color32, deckung: f32) -> u32 {
    let k = |c: u8| (255. - (255. - f32::from(c)) * deckung).round() as u8;
    rgb(Color32::from_rgb(k(f.r()), k(f.g()), k(f.b())))
}

/// Einheiten eines Geschosses für ein Blatt.
pub(crate) struct Blattplan<'a> {
    book: &'a Book,
    m: &'a Meta,
    stand: Arc<Ergebnis>,
    ebene: usize,
}
impl<'a> Blattplan<'a> {
    /// `None`, solange der farbige Plan nicht für Blätter eingeschaltet ist.
    pub fn neu(doc: &Doc, book: &'a Book, m: &'a Meta, ebene: usize) -> Option<Self> {
        let e = &book.einheiten;
        (e.auf_blatt && !e.liste.is_empty()).then(|| Self { book, m, stand: stand(doc, book), ebene })
    }

    /// Farbflächen. Sie kommen zuerst, damit Wände und Maße darüber liegen.
    pub fn flaechen(&self, d: &mut Drawing, at: impl Fn(Pt) -> Pos2) {
        for r in self.stand.raeume.iter().filter(|r| r.ebene == self.ebene) {
            if let Some(id) = r.einheit {
                d.path(r.punkte.iter().map(|p| at(*p)).collect::<Vec<_>>(), hell(ton(id), 0.24), 0.);
            }
        }
        for f in self.stand.freie.iter().filter(|f| f.ebene == self.ebene) {
            let Some(id) = f.einheit else { continue };
            for ring in f.form.iter().filter_map(|x| x.first()) {
                let mut punkte: Vec<Pos2> = formen::punkte(ring).into_iter().map(&at).collect();
                d.path(punkte.clone(), hell(ton(id), 0.12), 0.);
                punkte.push(punkte[0]);
                d.path(punkte, rgb(ton(id)), 0.18);
            }
        }
    }

    fn zahl(&self, v: f64) -> String {
        if self.m.lang == 2 {
            format!("{:.2}", v + 0.)
        } else {
            super::zahl(v, 2)
        }
    }
    /// Name und Ergebnis. Unvollständige Werte sind auch gedruckt erkennbar.
    fn beschriftung(&self, e: &Einheitwert) -> Vec<String> {
        let m = self.m;
        let wert = match e.ergebnis {
            None => format!("{} {} m²", m.t("Netto", "Netto", "Net", "Net"), self.zahl(e.nrf)),
            Some(v) => {
                let zusatz = if e.wohn.offen > 0.005 {
                    m.t(" · unvollständig", " · incompleto", " · incomplete", " · incomplet")
                } else if e.wohn.beleg.is_some_and(Beleg::zu_pruefen) {
                    m.t(" · vorläufig", " · provvisorio", " · provisional", " · provisoire")
                } else {
                    ""
                };
                format!("{} {} m²{zusatz}", self.stand.mass, self.zahl(v))
            }
        };
        vec![e.titel.clone(), wert]
    }
    fn kurz(&self, id: u32) -> String {
        self.book.einheiten.liste.get(&id).map_or_else(String::new, |e| {
            if e.nummer.is_empty() {
                e.kennung()
            } else {
                e.nummer.clone()
            }
        })
    }

    /// Schilder neben den Raumstempeln. Zurück kommen die Einheiten, für die
    /// auf dem Blatt kein Platz war.
    pub fn namen(&self, d: &mut Drawing, at: impl Fn(Pt) -> Pos2, belegt: &mut Vec<Rect>) -> Vec<String> {
        let ebene = self.ebene;
        let hier = || self.stand.raeume.iter().filter(move |r| r.ebene == ebene);
        let umriss = |r: &Raumwert| -> Vec<Pos2> { r.punkte.iter().map(|p| at(*p)).collect() };
        let mut fehlt = Vec::new();
        for id in hier().filter_map(|r| r.einheit).collect::<BTreeSet<u32>>() {
            let Some(e) = self.stand.einheit(id) else { continue };
            let mut raeume: Vec<&Raumwert> = hier().filter(|r| r.einheit == Some(id)).collect();
            raeume.sort_by(|a, b| b.flaeche.total_cmp(&a.flaeche));
            let ganz = self.beschriftung(e);
            let kurz = [self.kurz(id)];
            // Der volle Text sucht sich den größten Raum, in den er passt.
            let mut haupt = None;
            for text in [&ganz[..], &ganz[..1]] {
                haupt = raeume.iter().position(|r| schild(d, &umriss(r), at(r.mitte), text, id, belegt));
                if haupt.is_some() {
                    break;
                }
            }
            let mut genannt = haupt.is_some();
            for (i, r) in raeume.iter().enumerate() {
                if haupt != Some(i) {
                    genannt |= schild(d, &umriss(r), at(r.mitte), &kurz, id, belegt);
                }
            }
            if !genannt {
                fehlt.push(e.titel.clone());
            }
        }
        for f in self.stand.freie.iter().filter(|f| f.ebene == self.ebene) {
            let (Some(id), Some(art)) = (f.einheit, f.art) else { continue };
            let lang = format!("{} · {}", self.kurz(id), art.titel());
            let mut passt = false;
            for ring in f.form.iter().filter_map(|x| x.first()) {
                let poly: Vec<Pos2> = formen::punkte(ring).into_iter().map(&at).collect();
                for text in [lang.clone(), self.kurz(id)] {
                    passt = passt || schild(d, &poly, at(f.mitte), &[text], id, belegt);
                }
            }
            if !passt {
                fehlt.push(lang);
            }
        }
        fehlt
    }

    /// Rechenregel und Stand, dazu alles, was im Plan keinen Platz fand.
    /// Zeilen mit höchstens dieser Breite in Papier-mm.
    pub fn hinweis(&self, fehlt: &[String], breite: f32) -> Vec<String> {
        let (m, p) = (self.m, self.book.einheiten.profil(Profilart::Wohnflaeche));
        let regel = format!(
            "{} · {}: {} ({}) · {}",
            m.t("Nutzungseinheiten", "Unità immobiliari", "Units", "Unités"),
            self.stand.mass,
            p.name,
            p.stand,
            m.t("Entwurf", "Progetto", "Draft", "Étude"),
        );
        let mut zeilen = umbrechen(&regel, breite);
        if !fehlt.is_empty() {
            let ohne =
                m.t("Ohne Platz im Plan", "Senza spazio in pianta", "No space on plan", "Sans place sur le plan");
            zeilen.extend(umbrechen(&format!("{ohne} ({}): {}", fehlt.len(), fehlt.join(", ")), breite));
        }
        zeilen
    }
}

/// Schriftgröße der Hinweiszeilen.
pub(crate) const HINWEIS: f32 = 2.45;

fn umbrechen(text: &str, breite: f32) -> Vec<String> {
    let mut zeilen = vec![String::new()];
    for wort in text.split(' ') {
        let zeile = zeilen.last_mut().unwrap();
        if zeile.is_empty() {
            *zeile = wort.to_owned();
        } else if width(&format!("{zeile} {wort}"), HINWEIS, false) <= breite {
            *zeile += &format!(" {wort}");
        } else {
            zeilen.push(wort.to_owned());
        }
    }
    zeilen
}

/// Setzt ein Schild in die Fläche, wenn es ganz hineinpasst.
fn schild(d: &mut Drawing, poly: &[Pos2], mitte: Pos2, zeilen: &[String], id: u32, belegt: &mut Vec<Rect>) -> bool {
    let breite = zeilen.iter().map(|t| width(t, SCHRIFT, true)).fold(0., f32::max);
    let size = vec2(breite + 2.4, zeilen.len() as f32 * ZEILE + 0.9);
    let Some(c) = platz(poly, mitte, size, belegt) else { return false };
    let r = Rect::from_center_size(c, size);
    belegt.push(r);
    d.fill(r, rgb(ton(id)));
    for (i, t) in zeilen.iter().enumerate() {
        let y = r.top() + 0.45 + ZEILE * (i as f32 + 0.5);
        d.text(c.x, y, t.clone(), SCHRIFT, 0xffffff, true, 0);
    }
    true
}
