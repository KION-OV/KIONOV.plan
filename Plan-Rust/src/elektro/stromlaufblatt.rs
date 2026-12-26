//! ELT-09 · Blätter und Listen zum Stromlaufplan. Bildschirm und PDF zeigen
//! dieselbe Zeichnung in Papiermillimetern. Fehlende Angaben stehen als
//! „offen“ auf dem Blatt, Widersprüche rot.
//!
//! Gezeichnet ist allpolig, was das Modell belegt: Außenleiter nach Phase,
//! Neutralleiter bei einphasiger Last und Schutzleiter. Schaltbilder zeigen
//! die Funktion und keine Polzahl oder Bauform des Geräts.
use super::stromlauf::*;
use super::*;
use crate::{
    ausgabe::{Files, Meta},
    detail::Book,
    kern::Doc,
    kosten::quote,
    planblatt::{self, document, Drawing, Mark, Page},
};
use eframe::egui::{pos2, vec2, Pos2, Rect};

pub(super) const HINWEIS: &str =
    "Planungsunterlage ohne fachliche Freigabe. Vor der Ausführung durch eine Elektrofachkraft prüfen.";
const NICHT_IM_MODELL: &str =
    "Nicht im Modell: Netzform, Zähler, Überspannungsschutz, Schaltgeräte, Leitung und Klemmen der Zuleitungen.";

/// DIN A3 quer.
pub(super) const BREITE: f32 = 420.;
pub(super) const HOEHE: f32 = 297.;
const LINKS: f32 = 10.;
const RECHTS: f32 = 410.;
const FUSS: f32 = 266.;

const INK: u32 = 0x112033;
const GRAU: u32 = 0x526278;
const LINIE: u32 = 0xb9c9ce;
const PETROL: u32 = 0x00788c;
const WARN: u32 = 0x914707;
const ROT: u32 = 0xb42318;
const HELL: u32 = 0xf1f5f7;

/// Abgänge je Blatt und Breite einer Spalte.
const SPALTEN: usize = 7;
const SPALTE: f32 = 52.;
const ERSTE: f32 = 46.;
/// Lage der Leiter L1, L2, L3, N und PE in der Spalte.
const LEITER_X: [f32; 5] = [5., 9., 13., 17., 21.];
const TEXT_X: f32 = 25.;
const TEXT_B: f32 = 26.;

const SCHIENEN: [f32; 5] = [62., 65.5, 69., 72.5, 76.];
const FI_OBEN: f32 = 86.;
const FI_UNTEN: f32 = 98.;
const GRUPPE: [f32; 4] = [106., 109., 112., 115.];
const LS_OBEN: f32 = 124.;
const LS_UNTEN: f32 = 136.;
const KLEMMEN: f32 = 156.;
const BUENDEL: f32 = 174.;
const KABELENDE: f32 = 200.;
const LAST: f32 = 258.;

/// Angaben für Kopf und Fuß aller Blätter.
pub(super) struct Kopf {
    projekt: String,
    code: String,
    autor: String,
    index: String,
    datum: String,
    stand: String,
    pub aktualitaet: Aktualitaet,
}
impl Kopf {
    pub fn neu(meta: &Meta, plan: &Stromlaufplan, e: &Elektro, m: &Modellstand) -> Self {
        Self::mit(meta, plan.stand(m).stand, plan.aktualitaet(e, m))
    }
    /// Mit schon gebildeten Prüfsummen, für die Anzeige in jedem Bild.
    pub fn mit(meta: &Meta, stand: String, aktualitaet: Aktualitaet) -> Self {
        Self {
            projekt: meta.project.clone(),
            code: meta.code.clone(),
            autor: meta.author.clone(),
            index: meta.revision.clone(),
            datum: meta.date.clone(),
            stand,
            aktualitaet,
        }
    }
    fn status(&self) -> String {
        format!("Stand {} · {}", self.stand, self.aktualitaet.text())
    }
}

/// Zeichen, die die Druckschrift nicht kennt, werden zu „?“. Ein Name aus dem
/// Modell darf die Ausgabe nicht verhindern.
fn druckbar(t: &str) -> String {
    t.chars()
        .map(|c| match planblatt::literal(c.encode_utf8(&mut [0; 4])) {
            Ok(_) => c,
            Err(_) => '?',
        })
        .collect()
}

struct Stift(Drawing);
impl Stift {
    fn text(&mut self, x: f32, y: f32, t: &str, size: f32, c: u32, fett: bool, seite: i8) {
        self.0.text(x, y, druckbar(t), size, c, fett, seite);
    }
    /// Text bis zur Breite `max`, sonst kleiner und zuletzt gekürzt.
    fn feld(&mut self, x: f32, y: f32, t: &str, size: f32, max: f32, c: u32, fett: bool) {
        self.0.field(x, y, &druckbar(t), size, max, fett);
        if let Some(Mark::Text(_, _, _, farbe, ..)) = self.0.marks.last_mut() {
            *farbe = c;
        }
    }
    /// Umbrochener Text. Liefert die Höhe nach der letzten Zeile.
    fn absatz(&mut self, x: f32, y: f32, t: &str, max: f32, zeilen: usize, c: u32) -> f32 {
        let mut y = y;
        for z in umbruch(t, 2.8, max, zeilen) {
            self.feld(x, y, &z, 2.8, max, c, false);
            y += 3.9;
        }
        y
    }
    fn linie(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: u32) {
        self.0.line(pos2(a.0, a.1), pos2(b.0, b.1), w, c);
    }
    fn gestrichelt(&mut self, a: (f32, f32), b: (f32, f32), c: u32) {
        let (a, b) = (pos2(a.0, a.1), pos2(b.0, b.1));
        let l = a.distance(b);
        let mut x = 0.;
        while x < l {
            let ende = (x + 1.8).min(l);
            self.0.line(a.lerp(b, x / l), a.lerp(b, ende / l), 0.3, c);
            x += 3.;
        }
    }
    fn punkt(&mut self, x: f32, y: f32) {
        let ecke = |i: usize| {
            let w = std::f32::consts::TAU * i as f32 / 12.;
            pos2(x + 0.75 * w.cos(), y + 0.75 * w.sin())
        };
        let ring: Vec<Pos2> = (0..12).map(ecke).collect();
        self.0.path(ring, INK, 0.);
    }
    fn senkrecht(&mut self, x: f32, y: f32, t: &str, size: f32, c: u32) {
        let winkel = -std::f32::consts::FRAC_PI_2;
        self.0
            .marks
            .push(Mark::Text(pos2(x, y), druckbar(t), size, c, false, winkel));
    }
    /// Schaltstrecke zwischen `oben` und `unten` in allen genannten Leitern.
    /// Ohne belegtes Gerät steht dort ein gestrichelter Rahmen.
    fn schaltstrecke(&mut self, xs: &[f32], (oben, unten): (f32, f32), g: &Geraet, fi: bool) {
        let (Some(&von), Some(&bis)) = (xs.first(), xs.last()) else {
            return;
        };
        if g.typ.offen() {
            let r = [
                (von - 2., oben),
                (bis + 2., oben),
                (bis + 2., unten),
                (von - 2., unten),
            ];
            for i in 0..4 {
                self.gestrichelt(r[i], r[(i + 1) % 4], WARN);
            }
            self.text(
                (von + bis) * 0.5,
                (oben + unten) * 0.5,
                "?",
                4.,
                WARN,
                true,
                0,
            );
            return;
        }
        let mitte = (oben + unten) * 0.5;
        for &x in xs {
            self.linie((x, oben), (x, oben + 3.), 0.3, INK);
            self.linie((x - 2.6, oben + 3.4), (x, unten - 3.), 0.4, INK);
            self.linie((x, unten - 3.), (x, unten), 0.3, INK);
            if !fi {
                // Kreuz am festen Kontakt: schaltet Überströme ab.
                for d in [-0.8, 0.8] {
                    self.linie(
                        (x - 0.8, oben + 3. - d),
                        (x + 0.8, oben + 3. + d),
                        0.25,
                        INK,
                    );
                }
            }
        }
        if xs.len() > 1 {
            self.gestrichelt((von - 1.3, mitte), (bis - 1.3, mitte), GRAU);
        }
        if fi {
            // Summenstromwandler um alle Leiter.
            let ring: Vec<Pos2> = (0..=28)
                .map(|i| {
                    let w = std::f32::consts::TAU * i as f32 / 28.;
                    let halb = (bis - von) * 0.5 + 1.8;
                    pos2(
                        (von + bis) * 0.5 + halb * w.cos(),
                        unten - 1.3 + 1.2 * w.sin(),
                    )
                })
                .collect();
            self.0.path(ring, INK, 0.3);
        }
    }
    fn geraetetext(&mut self, x: f32, y: f32, g: &Geraet, strom: &str) {
        self.feld(x, y, g.kurz(), 3.2, TEXT_B, INK, true);
        let farbe = |w: &Wert| if w.offen() { WARN } else { INK };
        let typ = g.typ.text.clone().unwrap_or_else(|| "Gerät offen".into());
        let y = self.absatz(x, y + 4.2, &typ, TEXT_B, 2, farbe(&g.typ));
        let text = format!("{strom} {}", g.strom.anzeige());
        self.feld(x, y, &text, 2.8, TEXT_B, farbe(&g.strom), false);
    }
}

fn umbruch(t: &str, size: f32, max: f32, zeilen: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for wort in druckbar(t).split_whitespace() {
        let passt = out
            .last()
            .map(|z| format!("{z} {wort}"))
            .filter(|z| out.len() == zeilen || planblatt::width(z, size, false) <= max);
        match (passt, out.last_mut()) {
            // Die letzte Zeile nimmt den Rest auf und wird beim Zeichnen gekürzt.
            (Some(z), Some(letzte)) => *letzte = z,
            _ => out.push(wort.into()),
        }
    }
    out
}

/// Blatt mit Kopf und Fuß. Die Seitenzahl kommt am Ende dazu.
fn blatt(k: &Kopf, titel: &str) -> Stift {
    let mut g = Stift(Drawing::default());
    g.feld(LINKS, 14., titel, 6., 270., INK, true);
    let farbe = match k.aktualitaet {
        Aktualitaet::Veraltet(_) => ROT,
        _ => GRAU,
    };
    g.feld(LINKS, 22., &k.status(), 3.2, 270., farbe, false);
    g.text(RECHTS, 14., "Planungsunterlage", 4.2, WARN, true, 1);
    g.text(RECHTS, 21., "ohne fachliche Freigabe", 3.4, WARN, true, 1);
    g.linie((LINKS, 27.), (RECHTS, 27.), 0.25, LINIE);
    g.linie((LINKS, FUSS), (RECHTS, FUSS), 0.4, INK);
    g.feld(LINKS, 272., &k.projekt, 4., 110., INK, true);
    g.feld(
        LINKS,
        278.5,
        &format!("Plan {}", k.code),
        3.2,
        110.,
        GRAU,
        false,
    );
    g.feld(LINKS, 284.5, &k.autor, 3.2, 110., GRAU, false);
    g.feld(126., 272., HINWEIS, 3.2, 210., WARN, true);
    g.feld(126., 278.5, NICHT_IM_MODELL, 2.9, 210., GRAU, false);
    let regel = "Kennzeichen nach fester Regel des Programms: +Einbauort -Betriebsmittel :Klemme. Keine Normprüfung.";
    g.feld(126., 284.5, regel, 2.9, 210., GRAU, false);
    g.text(
        RECHTS,
        272.,
        &format!("Index {}", k.index),
        3.6,
        INK,
        true,
        1,
    );
    g.text(RECHTS, 278.5, &k.datum, 3.2, GRAU, false, 1);
    g
}
fn seiten(blaetter: Vec<Stift>) -> Vec<Page> {
    let n = blaetter.len();
    let fertig = blaetter.into_iter().enumerate().map(|(i, mut g)| {
        let zahl = format!("Blatt {} von {n}", i + 1);
        g.text(RECHTS, 284.5, &zahl, 3.2, GRAU, false, 1);
        Page {
            w: BREITE,
            h: HOEHE,
            d: g.0,
        }
    });
    fertig.collect()
}

enum Spalte<'a> {
    Kreis(&'a Abgang),
    Verteiler(&'a Zuleitung),
}
fn spalten(f: &Feld) -> Vec<Spalte<'_>> {
    let kreise = f.abgaenge.iter().map(Spalte::Kreis);
    kreise
        .chain(f.zuleitungen.iter().map(Spalte::Verteiler))
        .collect()
}
/// Stromkreise eines Schemablatts mit ihrer Spalte in Papiermillimetern.
pub(super) fn treffer(f: &Feld, seite: usize) -> Vec<(u16, Rect)> {
    let liste = spalten(f);
    let auf_blatt = liste.iter().skip(seite * SPALTEN).take(SPALTEN).enumerate();
    auf_blatt
        .filter_map(|(i, s)| match s {
            Spalte::Kreis(a) => Some((
                a.nr,
                Rect::from_min_size(
                    pos2(ERSTE + SPALTE * i as f32, GRUPPE[0]),
                    vec2(SPALTE, LAST - GRUPPE[0]),
                ),
            )),
            Spalte::Verteiler(_) => None,
        })
        .collect()
}

pub(super) fn schemablaetter(k: &Kopf, plan: &Stromlaufplan, f: &Feld) -> Vec<Page> {
    seiten(schema(k, plan, f))
}
fn schema(k: &Kopf, plan: &Stromlaufplan, f: &Feld) -> Vec<Stift> {
    let liste = spalten(f);
    let anzahl = liste.len().div_ceil(SPALTEN).max(1);
    let mut out = Vec::new();
    for seite in 0..anzahl {
        let teil = &liste[(seite * SPALTEN).min(liste.len())..];
        let teil = &teil[..teil.len().min(SPALTEN)];
        let folge = if anzahl > 1 {
            format!(" · Teil {} von {anzahl}", seite + 1)
        } else {
            String::new()
        };
        let titel = format!("Stromlaufplan {} · {}{folge}", f.kennzeichen, f.name);
        let mut g = blatt(k, &titel);
        for (y, t) in [
            (40., "Einspeisung"),
            (69., "Schienen"),
            (92., "Fehlerstromschutz"),
            (130., "Überstromschutz"),
            (KLEMMEN, "Klemmen"),
            (187., "Leitung"),
            (208., "Verbraucher"),
        ] {
            g.feld(LINKS, y, t, 2.8, 24., GRAU, false);
        }
        einspeisung(&mut g, f);
        for (y, l) in SCHIENEN.into_iter().zip(Leiter::ALLE) {
            g.linie((ERSTE, y), (RECHTS, y), 0.45, INK);
            g.text(ERSTE - 2., y, l.titel(), 2.8, INK, true, 1);
        }
        gruppen(&mut g, f, teil, seite);
        for (i, s) in teil.iter().enumerate() {
            let x = ERSTE + SPALTE * i as f32;
            if i > 0 {
                g.linie((x, KABELENDE), (x, LAST), 0.2, LINIE);
            }
            match s {
                Spalte::Kreis(a) => strompfad(&mut g, plan, f, a, x),
                Spalte::Verteiler(z) => abgang_verteiler(&mut g, z, x),
            }
        }
        if teil.is_empty() {
            g.text(228., 130., "Noch keine Abgänge", 5., WARN, true, 0);
        }
        out.push(g);
    }
    out
}

fn einspeisung(g: &mut Stift, f: &Feld) {
    let xs: Vec<f32> = LEITER_X[..3].iter().map(|x| ERSTE + x).collect();
    g.feld(
        ERSTE + 2.,
        32.,
        &format!("von {}", f.quelle),
        3.2,
        90.,
        INK,
        true,
    );
    for (x, y) in xs.iter().zip(SCHIENEN) {
        g.linie((*x, 35.), (*x, 40.), 0.3, INK);
        g.linie((*x, 52.), (*x, y), 0.3, INK);
        g.punkt(*x, y);
    }
    g.schaltstrecke(&xs, (40., 52.), &f.einspeisung, false);
    let e = &f.einspeisung;
    let farbe = |w: &Wert| if w.offen() { WARN } else { INK };
    let x = ERSTE + 18.;
    g.feld(x, 41., &e.kennzeichen, 3.2, 60., INK, true);
    let typ = e.typ.text.clone().unwrap_or_else(|| "Gerät offen".into());
    g.feld(x, 46., &typ, 2.8, 60., farbe(&e.typ), false);
    let strom = format!("Nennstrom {}", e.strom.anzeige());
    g.feld(x, 50.5, &strom, 2.8, 60., farbe(&e.strom), false);
    let zeilen = [
        (
            format!("Leiterspannung {}", f.spannung.anzeige()),
            farbe(&f.spannung),
        ),
        (format!("Zuleitung {} · Leitung offen", f.zuleitung), WARN),
        (format!("Einbauort {} · {}", f.kennzeichen, f.ort), INK),
    ];
    for (i, (t, c)) in zeilen.into_iter().enumerate() {
        g.feld(160., 41. + 4.75 * i as f32, &t, 2.8, 120., c, false);
    }
    g.feld(
        290.,
        41.,
        "N und PE: Anschluss je nach Netzform, offen",
        2.8,
        118.,
        WARN,
        false,
    );
}

/// Gemeinsame Fehlerstrom-Schutzgeräte mit den Schienen dahinter.
fn gruppen(g: &mut Stift, f: &Feld, teil: &[Spalte], seite: usize) {
    for gruppe in &f.gruppen {
        let drin = |s: &Spalte| matches!(s, Spalte::Kreis(a) if gruppe.kreise.contains(&a.nr));
        let Some(von) = teil.iter().position(drin) else {
            continue;
        };
        let bis = teil.iter().rposition(drin).unwrap_or(von);
        let genutzt: BTreeSet<Leiter> = f
            .abgaenge
            .iter()
            .filter(|a| gruppe.kreise.contains(&a.nr))
            .flat_map(|a| a.klemmen.iter().map(|k| k.leiter))
            .filter(|l| *l != Leiter::Pe)
            .collect();
        let x0 = ERSTE + SPALTE * von as f32;
        let ende = ERSTE + SPALTE * bis as f32 + LEITER_X[3] + 3.;
        let xs: Vec<f32> = genutzt.iter().map(|&l| x0 + LEITER_X[l as usize]).collect();
        for (&l, &x) in genutzt.iter().zip(&xs) {
            let y = GRUPPE[l as usize];
            g.punkt(x, SCHIENEN[l as usize]);
            g.linie((x, SCHIENEN[l as usize]), (x, FI_OBEN), 0.3, INK);
            g.linie((x, FI_UNTEN), (x, y), 0.3, INK);
            g.punkt(x, y);
            g.linie((x, y), (ende.max(x + 2.), y), 0.45, PETROL);
        }
        g.schaltstrecke(&xs, (FI_OBEN, FI_UNTEN), &gruppe.geraet, true);
        g.geraetetext(x0 + TEXT_X, FI_OBEN, &gruppe.geraet, "Idn");
        let fortsetzung = seite > 0 && gruppe.kreise.first() != erster_kreis(teil, von).as_ref();
        if fortsetzung {
            g.feld(x0 + TEXT_X, 102., "Fortsetzung", 2.8, TEXT_B, GRAU, false);
        }
    }
}
fn erster_kreis(teil: &[Spalte], ix: usize) -> Option<u16> {
    match teil.get(ix)? {
        Spalte::Kreis(a) => Some(a.nr),
        Spalte::Verteiler(_) => None,
    }
}

fn strompfad(g: &mut Stift, plan: &Stromlaufplan, f: &Feld, a: &Abgang, x0: f32) {
    let x = |l: Leiter| x0 + LEITER_X[l as usize];
    let gruppe = matches!(a.fehlerstrom, Fehlerstromweg::Geraet(_));
    let anfang = |l: Leiter| match l {
        Leiter::Pe => SCHIENEN[4],
        l if gruppe => GRUPPE[l as usize],
        l => SCHIENEN[l as usize],
    };
    let text = x0 + TEXT_X;
    match &a.fehlerstrom {
        Fehlerstromweg::Geraet(_) => {}
        Fehlerstromweg::Ausnahme(w) => {
            g.feld(text, FI_OBEN, "ohne Gerät", 2.8, TEXT_B, INK, true);
            g.absatz(text, FI_OBEN + 4.2, w.anzeige(), TEXT_B, 3, INK);
        }
        Fehlerstromweg::OhneGeraet(w) => {
            let t = format!("Gerät offen, Idn {}", w.anzeige());
            g.absatz(text, FI_OBEN, &t, TEXT_B, 3, WARN);
        }
        Fehlerstromweg::Offen => {
            g.absatz(text, FI_OBEN, "Schutz offen", TEXT_B, 2, WARN);
        }
    }
    let aussen: Vec<f32> = a
        .klemmen
        .iter()
        .filter(|k| k.leiter.aussen())
        .map(|k| x(k.leiter))
        .collect();
    // Ohne Phase ist der Außenleiter unbekannt.
    let pole = if aussen.is_empty() {
        vec![x(Leiter::L1)]
    } else {
        aussen.clone()
    };
    if aussen.is_empty() {
        let xq = pole[0];
        g.text(xq, SCHIENEN[4] + 4., "?", 3.6, WARN, true, 0);
        g.gestrichelt((xq, SCHIENEN[4] + 7.), (xq, LS_OBEN), WARN);
        g.gestrichelt((xq, LS_UNTEN), (xq, KLEMMEN - 1.2), WARN);
    }
    for k in &a.klemmen {
        let (l, xl) = (k.leiter, x(k.leiter));
        g.punkt(xl, anfang(l));
        if l.aussen() {
            g.linie((xl, anfang(l)), (xl, LS_OBEN), 0.3, INK);
            g.linie((xl, LS_UNTEN), (xl, KLEMMEN - 1.2), 0.3, INK);
        } else {
            g.linie((xl, anfang(l)), (xl, KLEMMEN - 1.2), 0.3, INK);
        }
        let doppelt = k.ort.is_some_and(|o| belegungen(f, o) > 1);
        let farbe = match k.ort {
            None => WARN,
            Some(_) if doppelt => ROT,
            Some(_) => INK,
        };
        g.0.circle(pos2(xl, KLEMMEN), 1.2, farbe, 0.35);
        g.text(xl, KLEMMEN - 4., l.titel(), 2.1, GRAU, false, 0);
        let nr = k.ort.map_or_else(|| "?".to_string(), |o| o.1.to_string());
        g.senkrecht(xl - 1.7, KLEMMEN + 5., &nr, 2.6, farbe);
        g.linie((xl, KLEMMEN + 1.2), (xl, KLEMMEN + 10.), 0.3, INK);
        g.linie((xl, KLEMMEN + 10.), (x0 + 13., BUENDEL), 0.3, INK);
    }
    g.schaltstrecke(&pole, (LS_OBEN, LS_UNTEN), &a.schutz, false);
    g.geraetetext(text, LS_OBEN - 1., &a.schutz, "In");

    match a.klemmen.iter().find_map(|k| k.ort) {
        Some((leiste, _)) => g.feld(
            text,
            KLEMMEN - 1.,
            &format!("-XD{leiste}"),
            3.2,
            TEXT_B,
            INK,
            true,
        ),
        None => g.feld(
            text,
            KLEMMEN - 1.,
            "Klemmen offen",
            2.8,
            TEXT_B,
            WARN,
            false,
        ),
    }
    if a.klemmen
        .iter()
        .any(|k| k.ort.is_some_and(|o| belegungen(f, o) > 1))
    {
        g.feld(
            text,
            KLEMMEN + 4.,
            "mehrfach belegt",
            2.8,
            TEXT_B,
            ROT,
            true,
        );
    }
    g.linie((x0 + 13., BUENDEL), (x0 + 13., KABELENDE), 0.7, INK);
    g.feld(text, BUENDEL + 1., kurz(&a.leitung), 3.2, TEXT_B, INK, true);
    let farbe = |w: &Wert| if w.offen() { WARN } else { INK };
    let typ = a.typ.text.clone().unwrap_or_else(|| "Typ offen".into());
    let y = g.absatz(text, BUENDEL + 5.5, &typ, TEXT_B, 3, farbe(&a.typ));
    let q = a.querschnitt.text.clone();
    let q = q.unwrap_or_else(|| "Querschnitt offen".into());
    g.feld(text, y, &q, 2.8, TEXT_B, farbe(&a.querschnitt), false);

    let (x1, b) = (x0 + 2., SPALTE - 4.);
    g.feld(
        x1,
        204.,
        &format!("{} · {}", kreisname(a.nr), a.name),
        3.3,
        b,
        INK,
        true,
    );
    let phase = a.phase.map_or("Phase offen", Phase::titel);
    let c = if a.phase.is_none() { WARN } else { INK };
    g.feld(x1, 209., phase, 2.8, b, c, false);
    let leistung = a.leistung.map_or_else(
        || "Leistung offen".to_string(),
        |w| format!("Anschluss {} W", komma(w, 1)),
    );
    let c = if a.ohne_leistung > 0 || a.leistung.is_none() {
        WARN
    } else {
        INK
    };
    g.feld(x1, 213.5, &leistung, 2.8, b, c, false);
    let n = a.verbraucher.len();
    let c = if n == 0 { WARN } else { INK };
    g.feld(x1, 218., &format!("{n} Verbraucher"), 2.8, b, c, false);
    let mut y = 223.;
    for v in a.verbraucher.iter().take(3) {
        y = g.absatz(x1, y, v, b, 2, GRAU);
    }
    if n > 3 {
        g.feld(
            x1,
            y,
            &format!("und {} weitere", n - 3),
            2.8,
            b,
            GRAU,
            false,
        );
    }
    let punkte: Vec<Art> = plan
        .befunde
        .iter()
        .filter(|p| p.betrifft(a.nr))
        .map(|p| p.art)
        .collect();
    if !punkte.is_empty() {
        let c = if punkte.contains(&Art::Widerspruch) {
            ROT
        } else {
            WARN
        };
        let t = match punkte.len() {
            1 => "1 Hinweis, siehe Liste".to_string(),
            n => format!("{n} Hinweise, siehe Liste"),
        };
        g.feld(x1, LAST - 2., &t, 2.8, b, c, true);
    }
}
fn belegungen(f: &Feld, ort: (u16, u16)) -> usize {
    let klemmen = f.abgaenge.iter().flat_map(|a| &a.klemmen);
    klemmen.filter(|k| k.ort == Some(ort)).count()
}

fn abgang_verteiler(g: &mut Stift, z: &Zuleitung, x0: f32) {
    let xs: Vec<f32> = LEITER_X[..3].iter().map(|x| x0 + x).collect();
    for (x, y) in xs.iter().zip(SCHIENEN) {
        g.punkt(*x, y);
        g.linie((*x, y), (*x, LS_OBEN), 0.3, INK);
        g.gestrichelt((*x, LS_UNTEN), (x0 + 13., BUENDEL), WARN);
    }
    g.schaltstrecke(&xs, (LS_OBEN, LS_UNTEN), &z.schutz, false);
    let text = x0 + TEXT_X;
    g.geraetetext(text, LS_OBEN - 1., &z.schutz, "In");
    g.absatz(
        text,
        KLEMMEN - 1.,
        "Klemmen nicht im Modell",
        TEXT_B,
        2,
        WARN,
    );
    g.gestrichelt((x0 + 13., BUENDEL), (x0 + 13., KABELENDE), WARN);
    g.feld(text, BUENDEL + 1., kurz(&z.leitung), 3.2, TEXT_B, INK, true);
    g.absatz(
        text,
        BUENDEL + 5.5,
        "Leitung nicht im Modell",
        TEXT_B,
        2,
        WARN,
    );
    let b = SPALTE - 4.;
    let ziel = format!("nach {}", ortskennzeichen(z.id));
    g.feld(x0 + 2., 204., &ziel, 3.3, b, INK, true);
    g.absatz(x0 + 2., 209., &z.name, b, 3, INK);
}

/// Zeile der Klemmenliste.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Klemmenzeile {
    pub klemme: String,
    pub leiter: &'static str,
    /// Anschluss innerhalb des Verteilers.
    pub innen: String,
    pub kreis: u16,
    pub kreisname: String,
    pub leitung: String,
    pub typ: String,
    pub querschnitt: String,
    pub ziel: String,
    pub stand: &'static str,
}
impl Klemmenzeile {
    /// Typ und Querschnitt in einer Zelle.
    pub fn kabel(&self) -> String {
        let teil = |was: &str, t: &str| match t {
            "offen" => format!("{was} offen"),
            t => t.to_string(),
        };
        let typ = teil("Typ", &self.typ);
        format!("{typ} · {}", teil("Querschnitt", &self.querschnitt))
    }
}
/// Klemmen eines Verteilers nach Leiste und Nummer, offene am Ende.
pub(super) fn klemmenliste(f: &Feld) -> Vec<Klemmenzeile> {
    let mut out = Vec::new();
    for a in &f.abgaenge {
        for k in &a.klemmen {
            let innen = match (k.leiter, &a.fehlerstrom) {
                (Leiter::Pe, _) => format!("{} PE", f.kennzeichen),
                (Leiter::N, Fehlerstromweg::Geraet(g)) => format!("{}-FB{g} N", f.kennzeichen),
                (Leiter::N, _) => format!("{} N", f.kennzeichen),
                _ if a.schutz.typ.offen() => format!("{} · Gerät offen", a.schutz.kennzeichen),
                _ => a.schutz.kennzeichen.clone(),
            };
            let zeile = Klemmenzeile {
                klemme: k.kennzeichen(&f.kennzeichen),
                leiter: k.leiter.titel(),
                innen,
                kreis: a.nr,
                kreisname: format!("{} {}", kreisname(a.nr), a.name),
                leitung: a.leitung.clone(),
                typ: a.typ.anzeige().into(),
                querschnitt: a.querschnitt.anzeige().into(),
                ziel: if a.verbraucher.is_empty() {
                    "offen".into()
                } else {
                    aufzaehlung(&a.verbraucher, 2)
                },
                stand: match k.ort {
                    None => "offen",
                    Some(o) if belegungen(f, o) > 1 => "mehrfach belegt",
                    Some(_) => "belegt",
                },
            };
            out.push((k.ort.is_none(), k.ort, zeile));
        }
    }
    out.sort_by_key(|z| (z.0, z.1));
    out.into_iter().map(|z| z.2).collect()
}

/// Betriebsmittel mit Kennzeichen, Angabe und Quelle.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Mittel {
    pub kennzeichen: String,
    pub art: String,
    pub angabe: String,
    pub quelle: String,
    pub offen: bool,
}
pub(super) fn betriebsmittel(f: &Feld) -> Vec<Mittel> {
    let mut out = Vec::new();
    let mut neu = |kennzeichen: &str, art: String, teile: &[(&str, &Wert)]| {
        let angabe: Vec<String> = teile
            .iter()
            .map(|(t, w)| match (*t, w.offen()) {
                ("", true) => "Bezeichnung offen".into(),
                ("", false) => w.anzeige().to_string(),
                _ => format!("{t} {}", w.anzeige()),
            })
            .collect();
        // Gleiche Quellen nur einmal nennen.
        let mut quellen: Vec<&str> = Vec::new();
        for (_, w) in teile {
            if !w.quelle.is_empty() && !quellen.contains(&w.quelle.as_str()) {
                quellen.push(&w.quelle);
            }
        }
        out.push(Mittel {
            kennzeichen: kennzeichen.into(),
            art,
            angabe: angabe.join(" · "),
            quelle: if quellen.is_empty() {
                "offen".into()
            } else {
                quellen.join(" / ")
            },
            offen: teile.iter().any(|(_, w)| w.offen()),
        });
    };
    neu(
        &f.kennzeichen,
        format!("Verteiler {}", f.name),
        &[("Leiterspannung", &f.spannung)],
    );
    let e = &f.einspeisung;
    neu(
        &e.kennzeichen,
        format!("Schutzorgan der Zuleitung zu {}", f.kennzeichen),
        &[("", &e.typ), ("Nennstrom", &e.strom)],
    );
    let nicht_im_modell = Wert::default();
    neu(
        &f.zuleitung,
        format!("Zuleitung zu {}", f.kennzeichen),
        &[("Leitung", &nicht_im_modell)],
    );
    for g in &f.gruppen {
        let kreise: Vec<String> = g.kreise.iter().map(|&n| kreisname(n)).collect();
        neu(
            &g.geraet.kennzeichen,
            format!("Fehlerstrom-Schutzgerät für {}", aufzaehlung(&kreise, 6)),
            &[
                ("", &g.geraet.typ),
                ("Bemessungsfehlerstrom", &g.geraet.strom),
            ],
        );
    }
    for a in &f.abgaenge {
        let kreis = kreisname(a.nr);
        let s = &a.schutz;
        neu(
            &s.kennzeichen,
            format!("Schutzorgan {kreis} {}", a.name),
            &[("", &s.typ), ("Nennstrom", &s.strom)],
        );
        neu(
            &a.leitung,
            format!("Leitung {kreis} {}", a.name),
            &[("", &a.typ), ("Querschnitt", &a.querschnitt)],
        );
        match &a.fehlerstrom {
            Fehlerstromweg::Ausnahme(w) => {
                neu(
                    &kreis,
                    format!("{kreis} ohne Fehlerstromschutz"),
                    &[("", w)],
                );
            }
            Fehlerstromweg::OhneGeraet(w) => neu(
                "offen",
                format!("Fehlerstrom-Schutzgerät {kreis}, Zuordnung offen"),
                &[("Bemessungsfehlerstrom", w)],
            ),
            Fehlerstromweg::Offen => neu(
                "offen",
                format!("Fehlerstromschutz {kreis}"),
                &[("Angabe", &nicht_im_modell)],
            ),
            Fehlerstromweg::Geraet(_) => {}
        }
    }
    out
}

/// Tabelle über so viele Blätter wie nötig. Lange Texte brechen um.
fn tabelle(
    k: &Kopf,
    titel: &str,
    spalten: &[(&str, f32)],
    zeilen: &[(Vec<String>, u32)],
) -> Vec<Stift> {
    let mut out: Vec<Stift> = Vec::new();
    let mut y = f32::INFINITY;
    for (zeile, farbe) in zeilen {
        let zellen: Vec<Vec<String>> = zeile
            .iter()
            .zip(spalten)
            .map(|(t, (_, b))| umbruch(t, 2.9, b - 3., 4))
            .collect();
        let hoch = zellen.iter().map(Vec::len).max().unwrap_or(1).max(1) as f32 * 4. + 2.4;
        if y + hoch > FUSS - 3. {
            let folge = if out.is_empty() {
                ""
            } else {
                " · Fortsetzung"
            };
            let mut g = blatt(k, &format!("{titel}{folge}"));
            let kopf = Rect::from_min_max(pos2(LINKS, 31.), pos2(RECHTS, 38.));
            g.0.fill(kopf, HELL);
            let mut x = LINKS + 1.5;
            for (t, b) in spalten {
                g.feld(x, 34.5, t, 3., b - 3., INK, true);
                x += b;
            }
            y = 40.;
            out.push(g);
        }
        let Some(g) = out.last_mut() else {
            break;
        };
        let mut x = LINKS + 1.5;
        for (z, (_, b)) in zellen.iter().zip(spalten) {
            for (i, t) in z.iter().enumerate() {
                g.feld(x, y + 2.6 + 4. * i as f32, t, 2.9, b - 3., *farbe, false);
            }
            x += b;
        }
        y += hoch;
        g.linie((LINKS, y), (RECHTS, y), 0.15, LINIE);
    }
    out
}

/// Alle Blätter: Schema und Klemmenliste je Verteiler, danach Betriebsmittel
/// mit Quellen und die offenen Punkte.
pub(super) fn alle_blaetter(k: &Kopf, plan: &Stromlaufplan) -> Vec<Page> {
    let mut out = Vec::new();
    for f in &plan.felder {
        out.extend(schema(k, plan, f));
        let zeilen: Vec<(Vec<String>, u32)> = klemmenliste(f)
            .into_iter()
            .map(|z| {
                let farbe = match z.stand {
                    "belegt" => INK,
                    "offen" => WARN,
                    _ => ROT,
                };
                let kabel = z.kabel();
                let zellen = vec![
                    z.klemme,
                    z.leiter.into(),
                    z.innen,
                    z.kreisname,
                    z.leitung,
                    kabel,
                    z.ziel,
                    z.stand.into(),
                ];
                (zellen, farbe)
            })
            .collect();
        out.extend(tabelle(
            k,
            &format!("Klemmenliste {} · {}", f.kennzeichen, f.name),
            &[
                ("Klemme", 34.),
                ("Leiter", 16.),
                ("Innen", 52.),
                ("Stromkreis", 60.),
                ("Leitung", 32.),
                ("Typ und Querschnitt", 70.),
                ("Ziel", 106.),
                ("Stand", 30.),
            ],
            &zeilen,
        ));
    }
    let mittel: Vec<(Vec<String>, u32)> = plan
        .felder
        .iter()
        .flat_map(betriebsmittel)
        .map(|m| {
            let farbe = if m.offen { WARN } else { INK };
            (vec![m.kennzeichen, m.art, m.angabe, m.quelle], farbe)
        })
        .collect();
    out.extend(tabelle(
        k,
        "Betriebsmittel und Quellen",
        &[
            ("Kennzeichen", 40.),
            ("Betriebsmittel", 105.),
            ("Angabe", 115.),
            ("Quelle und Stand", 140.),
        ],
        &mittel,
    ));
    let punkte: Vec<(Vec<String>, u32)> = plan
        .befunde
        .iter()
        .map(|b| {
            let farbe = if b.art == Art::Widerspruch { ROT } else { INK };
            (vec![b.art.titel().into(), b.text.clone()], farbe)
        })
        .collect();
    out.extend(tabelle(
        k,
        "Offene Punkte",
        &[("Art", 30.), ("Punkt", 370.)],
        &punkte,
    ));
    seiten(out)
}

fn csv(kopf: &[&str], zeilen: impl Iterator<Item = Vec<String>>) -> Vec<u8> {
    let zeile = |z: Vec<String>| {
        let zellen: Vec<String> = z.iter().map(|t| quote(t)).collect();
        format!("{}\r\n", zellen.join(";"))
    };
    let mut out = String::from("\u{feff}");
    out.push_str(&zeile(kopf.iter().map(|t| t.to_string()).collect()));
    zeilen.for_each(|z| out.push_str(&zeile(z)));
    out.into_bytes()
}

/// Dateien für das Projektpaket. Ohne Stromkreise entsteht keine Datei.
pub(crate) fn stromlauf_dateien(d: &Doc, b: &Book) -> R<Files> {
    let e = &b.elektro;
    if e.kreise.is_empty() {
        return Ok(Vec::new());
    }
    let m = Modellstand::lies(d, b);
    let plan = Stromlaufplan::neu(e, &m)?;
    let k = Kopf::neu(&b.meta, &plan, e, &m);
    let status = |out: &mut Vec<String>| {
        out.push(k.status());
        out.push(HINWEIS.into());
    };
    let klemmen = plan.felder.iter().flat_map(klemmenliste).map(|z| {
        let mut out = vec![
            z.klemme,
            z.leiter.into(),
            z.innen,
            z.kreisname,
            z.leitung,
            z.typ,
            z.querschnitt,
            z.ziel,
            z.stand.into(),
        ];
        status(&mut out);
        out
    });
    let klemmen = csv(
        &[
            "Klemme",
            "Leiter",
            "Innen",
            "Stromkreis",
            "Leitung",
            "Leitungstyp",
            "Querschnitt",
            "Ziel",
            "Stand",
            "Planstand",
            "Status",
        ],
        klemmen,
    );
    let mittel = plan.felder.iter().flat_map(betriebsmittel).map(|m| {
        let mut out = vec![m.kennzeichen, m.art, m.angabe, m.quelle];
        status(&mut out);
        out
    });
    let mittel = csv(
        &[
            "Kennzeichen",
            "Betriebsmittel",
            "Angabe",
            "Quelle und Stand",
            "Planstand",
            "Status",
        ],
        mittel,
    );
    Ok(vec![
        (
            "Stromlaufplan.pdf".into(),
            document(alle_blaetter(&k, &plan))?,
        ),
        ("Klemmenliste.csv".into(), klemmen),
        ("Betriebsmittel.csv".into(), mittel),
    ])
}
