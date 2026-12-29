//! DET-03, DET-04 · Schrift, Nummern und Bezugslinien ohne Überdeckung.
//!
//! Gilt nur für Zeichnungen mit eigenen Angaben zum Anschluss. Jede Schrift
//! behält ihre Größe auf dem Papier. Lange Texte brechen um, Nummern weichen
//! auf den nächsten freien Platz aus und zeigen mit einer Linie auf ihren Ort.
//! Alle Längen in Zeicheneinheiten, `E` davon sind 1 mm auf dem Papier.
use super::{
    stift::{grenzen, kennungen, seitennamen, spaltentext, Marke, DICK, E, FEIN, INK, NONE, P, SUB, TEAL, TEXT},
    Inhalt, Mass,
};
use crate::{
    papier::{Bild, Mark},
    planblatt::width,
    planbuch::Sprache,
};

/// Links, oben, rechts, unten.
pub(super) type Feld = [f32; 4];

/// Abstand zweier Zeilen und zweier Einträge einer Textspalte.
const ZEILE: f32 = 3. * E;
const EINTRAG: f32 = 1.8 * E;
/// Breite der Textspalten neben der Zeichnung.
const SPALTE: f32 = 34. * E;
/// Freier Rand um Schrift und Nummern.
const RAND: f32 = 0.3 * E;
/// Inter läuft bis zu 9 % breiter als die Näherung in `planblatt::width`.
const LAUFWEITE: f32 = 1.1;

/// Breite eines Textes in der einheitlichen Schriftgröße.
fn laenge(t: &str, fett: bool) -> f32 {
    width(t, TEXT, fett) * LAUFWEITE
}

/// Von einem Text bedeckte Fläche. Das Planbuch richtet Texte über ihre
/// genäherte Breite aus, die Schrift läuft dann nach beiden Seiten weiter.
fn schriftfeld([x, y]: P, t: &str, groesse: f32, fett: bool, seite: i8) -> Feld {
    let breite = width(t, groesse, fett);
    let mitte = x - breite * seite as f32 * 0.5;
    let (halb, hoch) = (breite * LAUFWEITE * 0.5, groesse * 0.6);
    [mitte - halb, y - hoch, mitte + halb, y + hoch]
}
/// Bedeckte Flächen aller Texte einer Zeichnung.
pub(super) fn schriftfelder(b: &Bild) -> Vec<Feld> {
    let feld = |m: &Mark| match m {
        Mark::Text(p, t, groesse, _, fett, seite) => Some(schriftfeld(*p, t, *groesse, *fett, *seite)),
        _ => None,
    };
    b.marks.iter().filter_map(feld).collect()
}
/// Grenzen der Zeichnung samt Schrift.
fn umriss(b: &Bild) -> Feld {
    schriftfelder(b)
        .into_iter()
        .fold(grenzen(b), |g, f| [g[0].min(f[0]), g[1].min(f[1]), g[2].max(f[2]), g[3].max(f[3])])
}
pub(super) fn um([x, y]: P, r: f32) -> Feld {
    [x - r, y - r, x + r, y + r]
}
pub(super) fn schneiden(a: &Feld, b: &Feld) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// Kreis um eine Nummer. „B12“ braucht mehr Platz als „1“.
pub(super) fn radius(nr: &str) -> f32 {
    (laenge(nr, true) * 0.5 + 0.5 * E).max(1.6 * E)
}
/// Nächster freier Platz für einen Kreis, beginnend am Ort selbst.
pub(super) fn freier_platz(ort: P, r: f32, belegt: &[Feld]) -> P {
    static RICHTUNGEN: [P; 8] =
        [[1., 0.], [0., -1.], [0., 1.], [-1., 0.], [0.7, -0.7], [0.7, 0.7], [-0.7, -0.7], [-0.7, 0.7]];
    let frei = |p: P| {
        let f = um(p, r + RAND);
        !belegt.iter().any(|b| schneiden(&f, b))
    };
    if frei(ort) {
        return ort;
    }
    for ring in 1..400 {
        let weit = ring as f32 * 1.8 * E;
        for [x, y] in &RICHTUNGEN {
            let p = [ort[0] + x * weit, ort[1] + y * weit];
            if frei(p) {
                return p;
            }
        }
    }
    ort
}

/// Anteil einer Strecke in einem Feld, als Beginn und Ende von 0 bis 1.
fn abschnitt(von: P, weg: P, f: &Feld) -> Option<[f32; 2]> {
    let (mut t0, mut t1) = (0f32, 1f32);
    for i in 0..2 {
        let (unten, oben) = (f[i] - RAND, f[i + 2] + RAND);
        if weg[i].abs() < 1e-6 {
            if von[i] < unten || von[i] > oben {
                return None;
            }
            continue;
        }
        let (a, c) = ((unten - von[i]) / weg[i], (oben - von[i]) / weg[i]);
        t0 = t0.max(a.min(c));
        t1 = t1.min(a.max(c));
    }
    (t0 < t1).then_some([t0, t1])
}
/// Bezugslinie, die Schrift und Nummern freilässt.
pub(super) fn bezugslinie(b: &mut Bild, von: P, bis: P, farbe: u32, belegt: &[Feld]) {
    let weg = [bis[0] - von[0], bis[1] - von[1]];
    let an = |t: f32| [von[0] + weg[0] * t, von[1] + weg[1] * t];
    let mut luecken: Vec<[f32; 2]> = belegt.iter().filter_map(|f| abschnitt(von, weg, f)).collect();
    luecken.sort_by(|a, c| a[0].total_cmp(&c[0]));
    luecken.push([1., 1.]);
    let mut t = 0f32;
    for [beginn, ende] in luecken {
        if beginn > t {
            b.line(an(t), an(beginn), FEIN, farbe);
        }
        t = t.max(ende);
    }
}

/// Bricht einen Text an Leerzeichen um, überlange Wörter an der Grenze. Was
/// in eine Zeile passt, bleibt eine Zeile.
pub(super) fn umbrechen(t: &str, breite: f32, fett: bool) -> Vec<String> {
    let mut zeilen: Vec<String> = Vec::new();
    for wort in t.split_whitespace() {
        if let Some(letzte) = zeilen.last_mut() {
            let versuch = format!("{letzte} {wort}");
            if laenge(&versuch, fett) <= breite {
                *letzte = versuch;
                continue;
            }
        }
        let mut teil = String::new();
        for c in wort.chars() {
            teil.push(c);
            if teil.chars().count() > 1 && laenge(&teil, fett) > breite {
                teil.pop();
                zeilen.push(std::mem::take(&mut teil));
                teil.push(c);
            }
        }
        zeilen.push(teil);
    }
    zeilen
}

/// Außen und innen benennen, neben Maßketten und Nummern.
pub(super) fn seiten(b: &mut Bild, laibung: bool, s: Sprache) {
    let ([x0, _, x1, _], [_, y0, _, y1]) = (grenzen(b), umriss(b));
    let (aussen, innen) = (s.begriff("AUSSEN"), s.begriff("INNEN"));
    let (mitte, oben) = ((x0 + x1) * 0.5, y0 - 2.5 * E);
    let orte = if laibung {
        [([mitte, oben], 0), ([mitte, y1 + 2.5 * E], 0)]
    } else if x1 - x0 > 30. * E {
        [([x0, oben], -1), ([x1, oben], 1)]
    } else {
        [([mitte - 1.5 * E, oben], 1), ([mitte + 1.5 * E, oben], -1)]
    };
    seitennamen(b, orte, [&aussen, &innen]);
}

/// Textspalten links und rechts in der Reihenfolge der Zielpunkte. Jeder
/// Eintrag bekommt die Höhe, die seine Zeilen brauchen. `nummern` sind die
/// Felder der Kreise, an deren Rand die Bezugslinie endet.
pub(super) fn beschriften(b: &mut Bild, mut marken: Vec<Marke>, nummern: &[Feld]) {
    kennungen(&mut marken);
    let ([_, y0, _, y1], [x0, _, x1, _]) = (grenzen(b), umriss(b));
    let mut belegt = schriftfelder(b);
    belegt.extend_from_slice(nummern);
    let (links, rechts): (Vec<_>, Vec<_>) = marken.into_iter().partition(|m| m.links);
    for (ist_links, mut spalte) in [(true, links), (false, rechts)] {
        spalte.sort_by(|a, c| a.ziel[1].total_cmp(&c.ziel[1]));
        let eintraege: Vec<(P, String, Vec<(String, bool)>)> = spalte
            .iter()
            .map(|m| {
                let name = umbrechen(&m.name, SPALTE, true).into_iter().map(|z| (z, true));
                let zusatz = umbrechen(&m.zusatz, SPALTE, false).into_iter().map(|z| (z, false));
                (m.ziel, m.schluessel.clone(), name.chain(zusatz).collect())
            })
            .collect();
        let hoch = |zeilen: &[(String, bool)]| zeilen.len() as f32 * ZEILE + EINTRAG;
        let summe: f32 = eintraege.iter().map(|(.., z)| hoch(z)).sum();
        let anzahl = eintraege.len() as f32;
        let luft = ((y1 - y0 - summe) / anzahl.max(1.)).max(0.);
        let mut oben = (y0 + y1 - summe - luft * anzahl) * 0.5;
        // Spalte 34 mm breit mit 3 mm Abstand zur Zeichnung.
        let (text, anfang) = if ist_links { (x0 - 38. * E, x0 - 3. * E) } else { (x1 + 4. * E, x1 + 3. * E) };
        for (ziel, schluessel, zeilen) in eintraege {
            let platz = hoch(&zeilen) + luft;
            let mitte = oben + platz * 0.5;
            let faden = b.marks.len();
            bezugslinie(b, [anfang, mitte], ziel, SUB, &belegt);
            let faden = faden..b.marks.len();
            // Bei einer Nummer ist der Kreis das Ziel.
            if !nummern.iter().any(|n| schneiden(n, &um(ziel, 0.1 * E))) {
                b.circle(ziel, 0.4 * E, TEAL, NONE, 0.);
            }
            let von = b.marks.len();
            let mut y = mitte - (zeilen.len() as f32 - 1.) * 0.5 * ZEILE;
            for (zeile, fett) in zeilen {
                b.text(text, y, zeile, TEXT, if fett { INK } else { SUB }, fett, -1);
                y += ZEILE;
            }
            spaltentext(b, von, &schluessel, ziel, faden);
            oben += platz;
        }
    }
}

/// Maßtafel unter Zeichnung und Textspalten. `hinweise` stehen darunter, jeder
/// in einer eigenen Zeile und bei Bedarf umbrochen.
pub(super) fn tafel(b: &mut Bild, zeilen: &[Mass], hinweise: &[(String, u32)], s: Sprache) {
    let ([x0, _, x1, y1], unten) = (grenzen(b), umriss(b)[3]);
    let spalten = if zeilen.len() > 4 { 2 } else { 1 };
    let je = zeilen.len().div_ceil(spalten);
    // Name und Wert einer Zeile berühren sich in keiner Sprache.
    let noetig = |m: &Mass| laenge(&m.name, m.inhalt == Inhalt::Rohbau) + laenge(&m.wert, true) + 3. * E;
    let breite = zeilen.iter().map(noetig).fold(60. * E, f32::max);
    let (abstand, hoch) = (6. * E, 3.9 * E);
    let gesamt = breite * spalten as f32 + abstand * (spalten - 1) as f32;
    let links = (x0 + x1 - gesamt) * 0.5;
    let oben = (y1 + 9. * E).max(unten + 4.5 * E);
    let von = b.marks.len();
    for (i, m) in zeilen.iter().enumerate() {
        let x = links + (i / je) as f32 * (breite + abstand);
        let y = oben + (i % je) as f32 * hoch;
        let rohbau = m.inhalt == Inhalt::Rohbau;
        b.text(x, y, m.name.as_str(), TEXT, if rohbau { INK } else { SUB }, rohbau, -1);
        b.text(x + breite, y, m.wert.as_str(), TEXT, INK, true, 1);
        b.line([x, y + 0.5 * hoch], [x + breite, y + 0.5 * hoch], 0.08 * E, 0xbdced4);
    }
    let mut y = oben + je as f32 * hoch + 0.6 * E;
    b.text(links, y, s.begriff("Höhen ab OK Fertigboden"), TEXT, SUB, false, -1);
    for (text, farbe) in hinweise {
        y += 0.9 * E;
        for zeile in umbrechen(text, gesamt, false) {
            y += ZEILE;
            b.text(links, y, zeile, TEXT, *farbe, false, -1);
        }
    }
    b.gruppe_fest(von, [links, oben]);
}

/// Kreis mit Nummer. Weicht er aus, führt eine Linie vom Ort zu ihm.
pub(super) struct Nummer {
    pub nr: String,
    pub ort: P,
    pub mitte: P,
    pub r: f32,
}
impl Nummer {
    pub(super) fn feld(&self) -> Feld {
        um(self.mitte, self.r)
    }
}
/// Erst alle Linien, dann die Kreise. So läuft keine Linie durch eine Zahl.
pub(super) fn nummern(b: &mut Bild, nummern: &[Nummer], farbe: u32) {
    let texte = schriftfelder(b);
    for n in nummern.iter().filter(|n| n.mitte != n.ort) {
        bezugslinie(b, n.ort, n.mitte, farbe, &texte);
        b.circle(n.ort, 0.4 * E, farbe, NONE, 0.);
    }
    for n in nummern {
        b.circle(n.mitte, n.r, 0xffffff, farbe, DICK);
        b.text(n.mitte[0], n.mitte[1], n.nr.as_str(), TEXT, INK, true, 0);
    }
}
