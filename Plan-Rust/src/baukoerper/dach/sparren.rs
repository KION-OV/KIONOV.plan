//! BIM-36 · Sparrenlage aller geneigten Dachformen und Mengen der Dachform.
//!
//! PLAN legt nur die Lage fest. Der Achsabstand ist eine Eingabe, einen
//! Vorschlag gibt es nicht. Querschnitt und Nachweis gehören ins Tragwerk.
//!
//! * Je Traufe teilt PLAN die Länge der Dachfläche in gleiche Felder, die
//!   höchstens so breit sind wie der eingegebene Achsabstand.
//! * Jeder Sparren läuft in Falllinie und endet an First, Grat, Kehle, Knick
//!   oder Dachrand. Oberhalb eines Knicks sitzt er in derselben Achse.
//! * Grat- und Kehlsparren liegen auf den Dachlinien.
//! * Auswechslungen an Gauben, Dachfenstern und anderen Dachöffnungen ergänzt
//!   `auswechslung.rs`.
use super::auswechslung::{schraeg, verlegen};
use super::flaechen::{linien, Art, Flaeche};
use super::formen::dot;
use super::*;
use crate::app::SUB;
use eframe::egui::{Painter, Pos2, Stroke};

/// Kürzere Stücke an Grat und Kehle sind keine eigenen Sparren.
pub(super) const KLEIN: f64 = 0.05;

/// Eingabe zur Sparrenlage eines Dachs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sparrenlage {
    pub dach: String,
    /// Größter Achsabstand in Metern.
    pub abstand: f64,
}

/// Achse eines Sparrens im Grundriss mit wahrer Länge. `a` liegt unten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sparren {
    pub a: Pt,
    pub b: Pt,
    pub laenge: f64,
    /// Einzugsbreite: die halben Felder links und rechts.
    pub einzug: f64,
    /// Dachteil, Nummer der Dachebene und Stelle in den Dachflächen.
    pub teil: usize,
    pub kante: usize,
    pub flaeche: usize,
    /// Nummer der Achse über ihrer Traufe, ab 0.
    pub achse: usize,
    /// Lage entlang der Traufe und waagerecht ins Dach, ab der Umrisskante.
    pub s: f64,
    pub t: (f64, f64),
    /// Lage der ersten Achse und Abstand der Achsen über dieser Traufe.
    pub raster: (f64, f64),
}
impl Sparren {
    /// Teilstück zwischen zwei Wechseln.
    pub(super) fn abschnitt(self, d: &Dach, t: (f64, f64)) -> Self {
        let (a, u, m) = d.teile[self.teil].umrisskante(self.kante);
        let laenge = self.laenge * (t.1 - t.0) / (self.t.1 - self.t.0);
        Self { a: a + u * self.s + m * t.0, b: a + u * self.s + m * t.1, laenge, t, ..self }
    }
}

pub(crate) fn lage<'a>(b: &'a Book, dach: &str) -> Option<&'a Sparrenlage> {
    b.volumes.fit.as_ref()?.sparrenlagen.iter().find(|s| s.dach == dach)
}
/// Prüft die Eingaben gegen die Dächer des Projekts.
pub(crate) fn pruefen(liste: &[Sparrenlage], daecher: &[Dach]) -> R<()> {
    for (i, s) in liste.iter().enumerate() {
        let d = daecher.iter().find(|d| d.id == s.dach).ok_or("Eine Sparrenlage hat kein Dach.")?;
        if liste[..i].iter().any(|x| x.dach == s.dach) {
            return Err(format!("{} · Die Sparrenlage ist doppelt eingetragen.", d.name));
        }
        moeglich(d, s.abstand)?;
    }
    Ok(())
}
pub(crate) fn moeglich(d: &Dach, abstand: f64) -> R<()> {
    if !(0.3..=1.5).contains(&abstand) {
        return Err(format!("{} · Der Sparrenabstand liegt zwischen 0,30 und 1,50 m.", d.name));
    }
    if d.teile.iter().any(Teil::gebogen) {
        return Err(format!(
            "{} · Ein Tonnendach trägt über gebogene Binder und hat keine Sparren. Die Binder als Träger im Tragwerk anlegen. Eine vorhandene Sparrenlage zuerst entfernen.",
            d.name
        ));
    }
    if !d.dachtyp().schichten.iter().any(|s| s.0.contains("Sparren")) {
        return Err(format!(
            "{} · Der Dachtyp „{}“ hat keine Sparren. Zuerst einen Dachtyp mit Sparren wählen oder die Sparrenlage entfernen.",
            d.name,
            d.dachtyp().name
        ));
    }
    Ok(())
}

/// Alle Sparren eines Dachs ohne Rücksicht auf Öffnungen, Traufe für Traufe.
pub(crate) fn legen(d: &Dach, f: &[Flaeche], abstand: f64) -> Vec<Sparren> {
    let mut out = Vec::new();
    for ((teil, kante), ix) in d.wasserflaechen(f) {
        let (a, u, m) = d.teile[teil].umrisskante(kante);
        let spanne = |r: Pt| {
            let p = ix.iter().flat_map(|i| &f[*i].ring).map(|p| dot(*p - a, r));
            p.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
        };
        let ((s0, s1), (t0, t1)) = (spanne(u), spanne(m));
        let felder = ((s1 - s0) / abstand - 1e-9).ceil().max(1.);
        let feld = (s1 - s0) / felder;
        for achse in 0..=felder as usize {
            let am_rand = achse == 0 || achse == felder as usize;
            let einzug = if am_rand { feld * 0.5 } else { feld };
            // Die Randsparren liegen eine Spur innen, sonst träfe ihre Achse
            // nur die Kante der Fläche.
            let s = (s0 + (s1 - s0) * achse as f64 / felder).clamp(s0 + 1e-6, s1 - 1e-6);
            let (p, q) = (a + u * s + m * (t0 - 1.), a + u * s + m * (t1 + 1.));
            let mut teile: Vec<(f64, f64, usize)> = Vec::new();
            for &i in &ix {
                teile.extend(crate::platte::strecken(&f[i].ring, p, q).into_iter().map(|(x, y)| (x, y, i)));
            }
            teile.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut lauf: Vec<(f64, f64, usize)> = Vec::new();
            for t in teile {
                match lauf.last_mut() {
                    // Zwei Stücke derselben Ebene ergeben einen Sparren.
                    Some(l) if t.0 <= l.1 + 1e-6 && f[t.2].kante == f[l.2].kante => l.1 = l.1.max(t.1),
                    _ => lauf.push(t),
                }
            }
            out.extend(lauf.into_iter().filter_map(|(x, y, i)| {
                let laenge = (y - x) / f[i].neigung.to_radians().cos();
                (laenge > KLEIN).then(|| Sparren {
                    a: p + m * x,
                    b: p + m * y,
                    laenge,
                    einzug,
                    teil,
                    kante: f[i].kante,
                    flaeche: i,
                    achse,
                    s,
                    t: (t0 - 1. + x, t0 - 1. + y),
                    raster: (s0, feld),
                })
            }));
        }
    }
    out
}

/// Sparrenlage mit Auswechslungen in der Aufsicht.
pub(super) fn zeichnen(p: &Painter, b: &Book, d: &Dach, f: &[Flaeche], map: impl Fn(Pt) -> Pos2) {
    let Some(l) = verlegen(b, d, f) else { return };
    for (x, y) in l.sparren.iter().map(|s| (s.a, s.b)).chain(l.wechsel.iter().map(|w| (w.a, w.b))) {
        p.line_segment([map(x), map(y)], Stroke::new(0.8_f32, SUB.gamma_multiply(0.7)));
    }
}

/// Eine Mengenzeile mit dauerhafter Kennung.
pub(crate) struct Zeile {
    pub id: String,
    /// Deutsch, Italienisch, Englisch, Französisch.
    pub bauteil: [&'static str; 4],
    pub baustoff: [&'static str; 4],
    pub stueck: usize,
    pub laenge: f64,
    pub flaeche: Option<f64>,
    pub offen: [&'static str; 4],
}
const HOLZ: [&str; 4] = ["Holz", "legno", "timber", "bois"];
const GLAS: [&str; 4] = ["Glas", "vetro", "glass", "verre"];
const QUERSCHNITT: [&str; 4] = ["Querschnitt", "sezione", "cross-section", "section"];
const AUFBAU: [&str; 4] = ["Aufbau, U-Wert", "stratigrafia, valore U", "build-up, U-value", "composition, valeur U"];

pub(crate) fn zeilen(b: &Book, d: &Dach) -> Vec<Zeile> {
    let mut out: Vec<Zeile> = d
        .glasbaender()
        .into_iter()
        .map(|g| Zeile {
            id: g.id,
            bauteil: ["Shedverglasung", "vetrata dello shed", "sawtooth glazing", "vitrage de shed"],
            baustoff: GLAS,
            stueck: 1,
            laenge: g.laenge,
            flaeche: Some(g.flaeche),
            offen: AUFBAU,
        })
        .collect();
    let Ok(f) = d.flaechen() else { return out };
    let Some(l) = verlegen(b, d, &f) else { return out };
    let mut holz = |key: &str, bauteil: [&'static str; 4], l: Vec<f64>| {
        if !l.is_empty() {
            out.push(Zeile {
                id: format!("{}-{key}", d.id),
                bauteil,
                baustoff: HOLZ,
                stueck: l.len(),
                laenge: l.iter().sum(),
                flaeche: None,
                offen: QUERSCHNITT,
            });
        }
    };
    let linie = linien(&f);
    let auf = |art: Art| linie.iter().filter(|l| schraeg(l, art)).map(|l| l.laenge()).collect::<Vec<_>>();
    holz("sparren", ["Sparren", "travetti", "rafters", "chevrons"], l.sparren.iter().map(|x| x.laenge).collect());
    holz("gratsparren", ["Gratsparren", "puntoni di displuvio", "hip rafters", "arêtiers"], auf(Art::Grat));
    holz("kehlsparren", ["Kehlsparren", "puntoni di compluvio", "valley rafters", "noues"], auf(Art::Kehle));
    holz("wechsel", ["Wechsel", "bilancini", "trimmers", "chevêtres"], l.wechsel.iter().map(|x| x.laenge).collect());
    out
}

/// Zeilen für die Mengenanzeige am Dach.
pub(crate) fn bericht(b: &Book, d: &Dach) -> String {
    let mut s = String::new();
    if let Some(x) = lage(b, &d.id) {
        s += &format!("Sparrenlage höchstens {:.2} m Achsabstand\n", x.abstand);
    }
    for z in zeilen(b, d) {
        s += &format!("{} · {} Stück · {:.2} m", z.bauteil[0], z.stueck, z.laenge);
        if let Some(f) = z.flaeche {
            s += &format!(" · {f:.2} m²");
        }
        s += &format!(" · offen: {}\n", z.offen[0]);
    }
    s
}

/// Mengentabelle für Sparrenlage und Shedverglasung aller Dächer.
pub(crate) fn tabelle(book: &Book, meta: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    let sprache = (meta.lang as usize).min(3);
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| meta.t(a, b, c, d).to_owned();
    let wert = |v: f64| if sprache == 2 { format!("{v:.2}") } else { format!("{v:.2}").replace('.', ",") };
    let mut rows: Vec<Vec<String>> = Vec::new();
    for d in daecher(book) {
        let ix = wand::ebene_von(book, d).unwrap_or(0);
        for z in zeilen(book, d) {
            rows.push(vec![
                book.level_label(ix, meta.lang, false),
                d.name.clone(),
                z.id,
                z.bauteil[sprache].into(),
                z.baustoff[sprache].into(),
                z.stueck.to_string(),
                wert(z.laenge),
                z.flaeche.map_or("–".into(), wert),
                z.offen[sprache].into(),
            ]);
        }
    }
    if rows.is_empty() {
        return None;
    }
    Some(crate::mengen::Table {
        title: s("Sparrenlage und Shedverglasung", "Travetti e vetrate degli shed", "Rafters and sawtooth glazing", "Chevrons et vitrages de shed"),
        columns: vec![
            s("Ebene", "Piano", "Storey", "Niveau"),
            s("Dach", "Copertura", "Roof", "Toiture"),
            s("Kennung", "Codice", "Identifier", "Identifiant"),
            s("Bauteil", "Elemento", "Element", "Élément"),
            s("Baustoff", "Materiale", "Material", "Matériau"),
            s("Stück", "Pezzi", "Pieces", "Pièces"),
            s("Länge m", "Lunghezza m", "Length m", "Longueur m"),
            s("Fläche m²", "Superficie m²", "Area m²", "Surface m²"),
            s("Offen", "Da definire", "Open", "À définir"),
        ],
        rows,
        info: s(
            "Wahre Längen in der Dachfläche, Überstand eingeschlossen. Sparren enden an Dachöffnungen an einem Wechsel. Entwurf ohne Bemessung.",
            "Lunghezze reali nella falda, sporto incluso. Alle aperture nel tetto i travetti terminano su un bilancino. Progetto senza dimensionamento.",
            "True lengths in the roof plane including overhang. At roof openings, rafters end at a trimmer. Design without sizing.",
            "Longueurs réelles dans le plan du toit, débord compris. Aux ouvertures du toit, les chevrons s’arrêtent sur un chevêtre. Projet sans dimensionnement.",
        ),
    })
}
