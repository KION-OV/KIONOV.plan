//! PLN-18 · Prüfung vor der Ausgabe. Sie liest die Sollwerte selbst aus dem
//! Modell und vergleicht sie mit dem, was auf dem Blatt geschrieben steht.
//! Jeder offene Punkt nennt seine Stelle auf dem Blatt und im Modell.
use super::ausfuehrungsblatt::{aufsicht, gezeichnet, SCHRIFT};
use super::blattangaben::{Befund, Befundart, Blattangaben, Grundriss, Kette, Mass, Ziel};
use super::*;
use crate::ausfuehrung::{kennung::Verzeichnis, mass, oeffnung, rohbau::Rohbau, schraffur::Baustoff};

/// Erlaubte Abweichung in Metern. Geschriebene Maße sind auf 1 mm gerundet.
const TOLERANZ: f64 = 0.001 + 1e-6;

pub(super) const ENTWURF: &str = "Entwurfszeichnung auf einem Ausführungsblatt. Ihre Maße lassen sich nicht prüfen.";
/// KI-16: Fehlende Angaben im Plankopf, in der Reihenfolge von [`plankopf`].
pub(super) const PLANKOPF: [&str; 4] = [
    "Plankopf: Die Bauherrschaft fehlt.",
    "Plankopf: „Gezeichnet“ fehlt.",
    "Plankopf: Die Nordrichtung fehlt.",
    "Plankopf: Die absolute Höhe von ±0,00 fehlt.",
];
/// Ende des Befunds zu einer Öffnung ohne Maß im Modell.
pub(super) const MASS_OFFEN: &str = "ist im Modell offen";

/// Offener Punkt an seiner Stelle auf dem Blatt.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Punkt {
    /// Ansicht auf dem Blatt. Ohne Angabe gilt er für das ganze Blatt.
    pub ansicht: Option<usize>,
    /// `ort` in Papiermillimetern des Blatts.
    pub befund: Befund,
}
impl Punkt {
    pub fn blatt(art: Befundart, text: impl Into<String>, ort: Option<Pos2>) -> Self {
        Self { ansicht: None, befund: Befund::neu(art, text, ort, None) }
    }
    pub fn auf_blatt(ansicht: usize, mut befund: Befund, versatz: Vec2) -> Self {
        befund.ort = befund.ort.map(|p| p + versatz);
        Self { ansicht: Some(ansicht), befund }
    }
}

/// `1,135 m` und `36,5 cm`, unabhängig von der Schreibweise auf dem Blatt.
fn lang(meter: f64) -> String {
    let n = mass::mm(meter);
    if n.abs() >= 1000 {
        format!("{} m", format!("{:.3}", n as f64 / 1000.).replace('.', ","))
    } else {
        format!("{n} mm")
    }
}
fn dot(p: Pt, r: Pt) -> f64 {
    p.x * r.x + p.y * r.y
}

/// Alle offenen Punkte einer Zeichnung, in ihren eigenen Koordinaten.
pub(super) fn ansicht(doc: &Doc, b: &Book, q: &Source, d: &Drawing, a: &Blattangaben) -> Vec<Befund> {
    let mut out = a.befunde.clone();
    if !q.ausfuehrung() && !planliste::ohne_massstab(q) {
        out.push(Befund::neu(Befundart::Angabe, ENTWURF, None, None));
    } else if a.ketten.is_empty() && !a.ohne_masse && !planliste::ohne_massstab(q) {
        out.push(Befund::neu(Befundart::Mass, "Die Zeichnung enthält keine Maßkette.", None, None));
    }
    for k in &a.ketten {
        kette(k, a.grundriss.map(|g| g.ebene), &mut out);
    }
    for m in &a.zu_messen {
        if !gemessen(&a.ketten, m.richtung, m.bei, m.teil) {
            out.push(Befund::neu(Befundart::Mass, format!("{} steht in keiner Maßkette.", m.was), Some(m.ort), m.ziel.clone()));
        }
    }
    // Ein Rohbaublatt bemaßt keine Fenster und nennt seine Kanten selbst.
    if let Some(g) = a.grundriss.as_ref().filter(|g| g.raeume || !a.oeffnungen.is_empty()) {
        grundriss(doc, b, g, a, &mut out);
    }
    for x in &a.aufbauten {
        if x.schichten.is_empty() {
            out.push(Befund::neu(Befundart::Aufbau, format!("{}: Der Aufbau hat keine Schichten.", x.kuerzel), None, None));
        }
        for s in x.schichten.iter().filter(|s| s.dicke.is_none()) {
            out.push(Befund::neu(Befundart::Aufbau, format!("{}: Die Dicke von „{}“ ist offen.", x.kuerzel, s.name), None, None));
        }
    }
    baustoffe(doc, b, a, &mut out);
    schrift(d, &mut out);
    // Derselbe Punkt kann vom Zeichner und aus der Prüfung kommen.
    let mut da: Vec<Befund> = Vec::new();
    for x in out {
        if !da.iter().any(|y| y.art == x.art && y.text == x.text && y.ziel == x.ziel) {
            da.push(x);
        }
    }
    da
}

/// Steht die Kante `bei` des Bauteils in einer Kette dieser Richtung?
fn gemessen(ketten: &[Kette], richtung: Pt, bei: f64, teil: u32) -> bool {
    let len = richtung.dist(Pt::default()).max(1e-9);
    let r = richtung * len.recip();
    ketten.iter().any(|k| {
        // Eine Kette darf in Gegenrichtung laufen.
        let cos = dot(k.richtung, r);
        if (cos.abs() - 1.).abs() > 1e-6 {
            return false;
        }
        k.stationen.iter().any(|s| s.teile.contains(&teil) && (s.bei * cos.signum() - bei / len).abs() <= TOLERANZ)
    })
}

/// Fehlende Zahlen, falsche Zahlen und eine Summe, die nicht aufgeht.
fn kette(k: &Kette, ebene: Option<usize>, out: &mut Vec<Befund>) {
    let ort = |m: &Mass| Some(m.ort);
    // Lücken haben keine eigene Zahl. Der Nachbar zeigt, wo sie liegen.
    let nachbar = |i: usize| {
        let vor = k.masse[..i.min(k.masse.len())].iter().rev().flatten().next();
        vor.or_else(|| k.masse.iter().skip(i).flatten().next()).or(k.gesamt.as_ref()).map(|m| m.ort)
    };
    let teile = k.stationen.windows(2).map(|w| (w[1].bei - w[0].bei).abs());
    if k.masse.len() != k.stationen.len().saturating_sub(1) {
        let t = format!("{}: {} Maße für {} Felder.", k.name, k.masse.len(), k.stationen.len().saturating_sub(1));
        out.push(Befund::neu(Befundart::Kette, t, nachbar(0), None));
        return;
    }
    let ziel = |i: usize| {
        let id = *k.stationen[i + 1].teile.first().or(k.stationen[i].teile.first())?;
        Some(Ziel::Bauteil { ebene: ebene?, id })
    };
    for (i, (m, soll)) in k.masse.iter().zip(teile).enumerate() {
        match m {
            None => {
                let t = format!("{}: Im {}. Feld fehlt das Maß {}.", k.name, i + 1, lang(soll));
                out.push(Befund::neu(Befundart::Mass, t, nachbar(i), ziel(i)));
            }
            Some(m) if (m.wert - soll).abs() > TOLERANZ => {
                let t = format!("{}: Im {}. Feld steht {} statt {}.", k.name, i + 1, lang(m.wert), lang(soll));
                out.push(Befund::neu(Befundart::Kette, t, ort(m), ziel(i)));
            }
            _ => {}
        }
    }
    let Some(gesamt) = &k.gesamt else { return };
    if let (Some(a), Some(b)) = (k.stationen.first(), k.stationen.last()) {
        let soll = (b.bei - a.bei).abs();
        if (gesamt.wert - soll).abs() > TOLERANZ {
            let t = format!("{}: Das Gesamtmaß {} passt nicht zur Strecke {}.", k.name, lang(gesamt.wert), lang(soll));
            out.push(Befund::neu(Befundart::Kette, t, ort(gesamt), None));
        }
    }
    if let Some(summe) = k.masse.iter().map(|m| m.as_ref().map(|m| m.wert)).sum::<Option<f64>>() {
        if (summe - gesamt.wert).abs() > TOLERANZ {
            let t = format!("{}: Die Kette ergibt {} statt {}.", k.name, lang(summe), lang(gesamt.wert));
            out.push(Befund::neu(Befundart::Kette, t, ort(gesamt), None));
        }
    }
}

/// Jede gerade Wand, jede Öffnung und jeder Raum des Geschosses.
fn grundriss(doc: &Doc, b: &Book, g: &Grundriss, a: &Blattangaben, out: &mut Vec<Befund>) {
    let model = match &b.house {
        Some(h) if g.ebene < h.levels.len() => h.doc(doc, g.ebene),
        None if g.ebene == 0 => doc,
        _ => return,
    };
    let bild = |p: Pt| Some(g.abbildung.bild(p));
    let teil = |id: u32| Some(Ziel::Bauteil { ebene: g.ebene, id });
    let rohbau = Rohbau::lesen(model, b);
    let aufbauten = Verzeichnis::lesen(doc, b);
    for w in &rohbau.waende {
        let ort = w.ort(w.a.dist(w.b) * 0.5, (w.quer[0] + w.quer[1]) * 0.5);
        if !w.glas {
            match aufbauten.wand(w.id) {
                None => out.push(Befund::neu(Befundart::Aufbau, format!("Wand {:02}: Der Aufbau ist nicht festgelegt.", w.id), bild(ort), teil(w.id))),
                Some(x) => {
                    for s in x.schichten.iter().filter(|s| s.stoff.is_none() && !s.hohl) {
                        let t = format!("Wand {:02}: Der Baustoff „{}“ ist unbekannt und hat keine Schraffur.", w.id, s.name);
                        out.push(Befund::neu(Befundart::Baustoff, t, bild(ort), teil(w.id)));
                    }
                }
            }
        }
        // Ein Bogen wird über Radius und Sehne bemaßt, nicht über seine Dicke
        // in einer geraden Kette.
        if w.gerade() {
            let offen = w.quer.iter().filter(|q| !gemessen(&a.ketten, w.v, dot(w.ort(0., **q), w.v), w.id)).count();
            if offen > 0 {
                let was = if offen == 1 { "Eine Kante steht" } else { "Beide Kanten stehen" };
                let t = format!("Wand {:02}: {was} in keiner Maßkette.", w.id);
                out.push(Befund::neu(Befundart::Mass, t, bild(ort), teil(w.id)));
            }
        }
    }
    for o in oeffnung::alle(model, b, g.ebene) {
        let melden = |art, t: String| Befund::neu(art, format!("{}: {t}", o.nummer), bild(o.mitte()), teil(o.id));
        if rohbau.wand(o.wand).is_some_and(|w| w.gerade()) {
            let u = (o.b - o.a) * o.a.dist(o.b).max(1e-9).recip();
            let offen = [o.a, o.b].iter().filter(|p| !gemessen(&a.ketten, u, dot(**p, u), o.id)).count();
            if offen > 0 {
                let was = if offen == 1 { "Eine Kante steht" } else { "Die Lage steht" };
                out.push(melden(Befundart::Mass, format!("{was} in keiner Maßkette.")));
            }
        }
        let Some(x) = a.oeffnungen.iter().find(|x| x.id == o.id) else {
            out.push(melden(Befundart::Oeffnung, "Breite, Höhe und Nummer fehlen auf dem Blatt.".into()));
            continue;
        };
        let mut werte = vec![("Breite", x.breite, vec![o.breite]), ("Höhe", x.hoehe, vec![o.hoehe])];
        if o.fenster {
            // Die Brüstung zählt ab Fertigfußboden oder ab Rohdecke.
            let soll = std::iter::once(o.bruestung).chain(o.bruestung_roh).collect();
            werte.push(("Brüstung", x.bruestung, soll));
        }
        for (was, ist, soll) in werte {
            let was_fehlt = if soll[0] <= 1e-6 && was != "Brüstung" { MASS_OFFEN } else { "fehlt" };
            match ist {
                Some(v) if soll[0] > 1e-6 || was == "Brüstung" => {
                    let ab = soll.iter().map(|s| (v - s).abs()).fold(f64::INFINITY, f64::min);
                    if ab > TOLERANZ {
                        let t = format!("{was} {} weicht um {} vom Modell ab.", lang(v), lang(ab));
                        out.push(melden(Befundart::Oeffnung, t));
                    }
                }
                _ => out.push(melden(Befundart::Oeffnung, format!("{was} {was_fehlt}."))),
            }
        }
    }
    if g.raeume {
        raeume(model, b, g, a, out);
    }
}
fn raeume(model: &Doc, b: &Book, g: &Grundriss, a: &Blattangaben, out: &mut Vec<Befund>) {
    let rooms = crate::raeume::im_projekt(model, b, g.ebene);
    let stempel = crate::raumdaten::stamps(b, g.ebene, &rooms);
    for (r, s) in rooms.iter().zip(&stempel) {
        let name = [s.info.number.as_str(), s.info.name.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        let name = if name.is_empty() { "Raum ohne Namen".to_owned() } else { format!("Raum {name}") };
        let melden = |t: String| {
            let ziel = Ziel::Raum { ebene: g.ebene, schluessel: s.key.clone() };
            Befund::neu(Befundart::Aufbau, format!("{name}: {t}"), Some(g.abbildung.bild(r.mitte)), Some(ziel))
        };
        let Some(x) = a.raeume.iter().find(|x| x.schluessel == s.key) else {
            out.push(melden("Angaben zu Boden, Wand und Decke fehlen auf dem Blatt.".into()));
            continue;
        };
        let fehlt: Vec<_> =
            [("Boden", &x.boden), ("Wand", &x.wand), ("Decke", &x.decke)].into_iter().filter(|(_, t)| t.as_ref().is_none_or(|t| t.trim().is_empty())).map(|t| t.0).collect();
        if !fehlt.is_empty() {
            out.push(melden(format!("Aufbau offen für {}.", fehlt.join(", "))));
        }
    }
}

/// Schichten auf dem Blatt, für die es keine Schraffur gibt.
fn baustoffe(doc: &Doc, b: &Book, a: &Blattangaben, out: &mut Vec<Befund>) {
    let fremd = |t: &str| Baustoff::aus_name(t).is_none();
    if !a.aufbauten.iter().flat_map(|x| &x.schichten).any(|s| fremd(&s.name)) {
        return;
    }
    // Im Modell kann der Baustoff eindeutiger festgelegt sein als im Namen.
    let v = Verzeichnis::lesen(doc, b);
    let bekannt = |t: &str| v.aufbauten.iter().flat_map(|x| &x.schichten).any(|s| s.name == t && (s.stoff.is_some() || s.hohl));
    let hohl = |t: &str| ["luft", "hohlraum"].iter().any(|h| t.to_lowercase().contains(h));
    for x in &a.aufbauten {
        for s in x.schichten.iter().filter(|s| fremd(&s.name) && !bekannt(&s.name) && !hohl(&s.name)) {
            let zitat = format!("„{}“", s.name);
            if !out.iter().any(|y| y.art == Befundart::Baustoff && y.text.contains(&zitat)) {
                let t = format!("{}: Der Baustoff {zitat} ist unbekannt und hat keine Schraffur.", x.kuerzel);
                out.push(Befund::neu(Befundart::Baustoff, t, None, None));
            }
        }
    }
}

/// Ein Befund je Zeichnung mit der Stelle des kleinsten Texts.
fn schrift(d: &Drawing, out: &mut Vec<Befund>) {
    let klein: Vec<_> = d
        .marks
        .iter()
        .filter_map(|m| match m {
            Mark::Text(p, t, g, ..) if *g < SCHRIFT - 0.005 && !t.trim().is_empty() => Some((*g, t.trim(), *p)),
            _ => None,
        })
        .collect();
    if let Some((g, t, p)) = klein.iter().min_by(|a, b| a.0.total_cmp(&b.0)) {
        let was = if klein.len() == 1 { "1 Text ist".to_owned() } else { format!("{} Texte sind", klein.len()) };
        let t: String = t.chars().take(24).collect();
        let g = format!("{g:.1}").replace('.', ",");
        out.push(Befund::neu(Befundart::Schrift, format!("{was} kleiner als 2 mm. Am kleinsten ist „{t}“ mit {g} mm."), Some(*p), None));
    }
}

/// Fehlende Angaben im Plankopf.
pub(super) fn plankopf(s: &Sheets, m: &Meta, b: &Book, kopf: Rect, quellen: &[&Source], angaben: &[Blattangaben]) -> Vec<Punkt> {
    let nur_listen = quellen.iter().all(|q| planliste::ohne_massstab(q));
    let ohne_nord = aufsicht(quellen, angaben) && b.analysis.nordwinkel().is_none();
    [
        (s.kopf.bauherrschaft.trim().is_empty(), PLANKOPF[0], [30., 19.]),
        (gezeichnet(&s.kopf, m).is_empty(), PLANKOPF[1], [20., 59.]),
        (ohne_nord, PLANKOPF[2], [165., 75.]),
        (!nur_listen && b.site.projektnull().abs() <= 1e-9, PLANKOPF[3], [60., 79.]),
    ]
    .into_iter()
    .filter(|x| x.0)
    .map(|(_, t, [x, y])| Punkt::blatt(Befundart::Angabe, t, Some(kopf.min + vec2(x, y))))
    .collect()
}
