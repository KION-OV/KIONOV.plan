//! Darstellung der Fußbodenheizung: Linien für den Grundriss, Rohre in 3D und
//! Mengentabelle. Den Verlegeplan auf Papier zeichnet PLN-19 aus [`formen`].
use super::*;
use crate::ausbau::ansicht::ANZEIGE_VERSATZ;
use crate::ausbau::geometrie::{hoehen, raender, Lage};
use crate::ausbau::Art;
use crate::ausgabe::Meta;
use crate::erschliessung::ansicht::Form;
use crate::werkbereich::maske::zahl;

const TINTE: u32 = 0x24343d;
const SCHRANK: u32 = 0xe4ddd6;
const FUGE: u32 = 0x2f6f9f;
const VERALTET: u32 = 0x9a9a9a;
/// Farben benachbarter Kreise wechseln, damit man sie auseinanderhält.
const KREISE: [u32; 3] = [0xb4532a, 0x8a3f73, 0x9a7414];
const ROHR_3D: [u8; 3] = [196, 92, 48];
const ROHR_VERALTET: [u8; 3] = [150, 150, 150];
/// Halber Abstand von Vorlauf und Rücklauf in der Anbindung in m.
const PAAR: f64 = 0.025;
/// Anzeigemaß in m, solange kein Rohr festgelegt ist.
const ANZEIGEROHR: f64 = 0.016;

/// Laufrichtung von `a` nach `b`.
fn lauf(a: Pt, b: Pt) -> Pt {
    (b - a) * a.dist(b).max(1e-12).recip()
}
/// Linie im Abstand `d` neben einem Linienzug, mit spitzen Ecken.
pub(super) fn neben(p: &[Pt], d: f64) -> Vec<Pt> {
    let n: Vec<Pt> = (p.windows(2))
        .map(|w| {
            let u = lauf(w[0], w[1]);
            Pt::new(-u.y, u.x)
        })
        .collect();
    let am = |i: usize| {
        let (a, b) = (n[i.saturating_sub(1).min(n.len() - 1)], n[i.min(n.len() - 1)]);
        let s = a + b;
        // Bei einer Kehre bleibt die Ecke auf der ersten Seite.
        let l = s.x * s.x + s.y * s.y;
        if l < 0.2 { a * d } else { s * (2. * d / l) }
    };
    if n.is_empty() {
        return p.to_vec();
    }
    p.iter().enumerate().map(|(i, q)| *q + am(i)).collect()
}

/// Zeichnung einer Ebene: Verteiler, Bewegungsfugen, Rohre und Anbindungen mit
/// Nummer und Länge. Veraltete Kreise sind grau gestrichelt.
pub(crate) fn formen(v: &Verlegung, ebene: usize) -> Vec<Form> {
    let mut f = Vec::new();
    let mut linie = |punkte: Vec<Pt>, farbe: u32, kraeftig: bool, gestrichelt: bool| {
        if punkte.len() > 1 {
            f.push(Form::Linie { punkte, farbe, kraeftig, gestrichelt });
        }
    };
    let hier = || v.raeume.iter().filter(|r| r.ebene == ebene);
    for r in hier() {
        for (i, k) in r.kreise.iter().enumerate() {
            let farbe = if k.veraltet { VERALTET } else { KREISE[i % KREISE.len()] };
            linie(k.feldweg.as_ref().unwrap_or(&k.rohr).clone(), farbe, k.zone == Zone::Rand, k.veraltet || k.bogenfehler);
            for a in k.anbindung.iter().filter(|a| a.len() > 1) {
                linie(neben(a, PAAR), farbe, false, k.veraltet);
                linie(neben(a, -PAAR), farbe, false, k.veraltet);
            }
        }
        for g in &r.fugen {
            linie(g.to_vec(), FUGE, true, true);
        }
    }
    for x in v.verteiler.iter().filter(|x| x.ebene == ebene) {
        f.push(Form::Flaeche(x.umriss.clone(), SCHRANK));
        let ring = x.umriss.iter().chain(x.umriss.first()).copied().collect();
        f.push(Form::Linie { punkte: ring, farbe: TINTE, kraeftig: true, gestrichelt: false });
        let mitte = x.umriss.iter().fold(Pt::default(), |a, p| a + *p) * (x.umriss.len().max(1) as f64).recip();
        let platz = x.umriss.windows(2).map(|w| w[0].dist(w[1])).fold(0., f64::max);
        f.push(Form::Text { ort: mitte, text: verteilerkennung(x.id), platz });
    }
    for r in hier() {
        for k in &r.kreise {
            let nr = k.nummer.as_ref().unwrap_or(&k.kennung);
            let text = match k.gesamtlaenge.filter(|_| !k.bogenfehler && !k.veraltet) {
                Some(l) => format!("{nr} · {} m", zahl(l, 1)),
                None => format!("{nr} · Länge offen"),
            };
            f.push(Form::Text { ort: k.mitte, text, platz: k.flaeche.sqrt().max(0.6) * 1.2 });
        }
    }
    f
}

/// Höhe, ab der 3D die Schichten eines beheizten Bodens weglässt. Ohne Wunsch
/// oder ohne Heizung im Raum unendlich, dann bleibt der Boden vollständig.
pub(crate) fn freigelegt(book: &Book, ebene: usize, l: &Lage) -> f64 {
    let f = &book.fussbodenheizung;
    if !f.vorgaben.rohre_in_3d || l.art != Art::Boden {
        return f64::INFINITY;
    }
    let kanten = raender(&l.umriss);
    if !f.raeume.values().any(|r| r.ebene == ebene && super::raster::enthalten(&kanten, r.punkt)) {
        return f64::INFINITY;
    }
    let estrich = l.teile.iter().filter(|t| t.stoff == crate::ausbau::Stoff::Estrich);
    estrich.map(|t| t.unten).max_by(f64::total_cmp).map_or(f64::INFINITY, |z| z - 1e-6)
}

/// Dreiecke für die 3D-Ansicht. `single` zeigt nur eine Ebene. Die Rohre liegen
/// auf der Unterkante des Estrichs.
pub(crate) fn flaechen(doc: &Doc, book: &Book, gap: f64, single: Option<usize>, mut f: impl FnMut([(Pt, f64); 3], [u8; 3])) {
    if book.fussbodenheizung.is_empty() {
        return;
    }
    let v = verlegung(doc, book);
    for r in v.raeume.iter().filter(|r| single.is_none_or(|e| e == r.ebene)) {
        let d = r.rohr.as_ref().map_or(ANZEIGEROHR, |r| r.aussen);
        let versatz = gap * r.ebene as f64 + ANZEIGE_VERSATZ;
        // Ohne Bodenaufbau liegen die Rohre sichtbar auf dem Fußboden.
        let unten = r.aufbau.as_ref().map_or_else(|| hoehen(doc, book, r.ebene).ffb, |a| a.unten);
        for k in &r.kreise {
            let farbe = if k.veraltet { ROHR_VERALTET } else { ROHR_3D };
            feldkoerper(k.feldweg.as_ref().unwrap_or(&k.rohr), d, unten + versatz, |dreieck| f(dreieck, farbe));
            for a in k.anbindung.iter().filter(|a| a.len() > 1) {
                stab(&neben(a, PAAR), d, unten + versatz, farbe, &mut f);
                stab(&neben(a, -PAAR), d, unten + versatz, farbe, &mut f);
            }
        }
    }
    let schraenke = book.fussbodenheizung.verteiler.values();
    for x in schraenke.filter(|x| single.is_none_or(|e| e == x.ebene)) {
        let z = hoehen(doc, book, x.ebene).ffb + gap * x.ebene as f64;
        kasten(&x.umriss(), z, z + x.hoehe, [214, 206, 196], &mut f);
    }
}
/// Gemeinsame Mantelfläche für das Feld in PLAN und IFC. Auf der Achse
/// stehen die Ringe senkrecht zur Winkelhalbierenden der Laufrichtungen.
pub(crate) fn feldkoerper(p: &[Pt], d: f64, unten: f64, mut f: impl FnMut([(Pt, f64); 3])) {
    const N: usize = 12;
    let r = d * 0.5;
    let ring = |i: usize| -> [(Pt, f64); N] {
        let q = p[i];
        let vor = lauf(p[i.saturating_sub(1)], q);
        let nach = lauf(q, p[(i + 1).min(p.len() - 1)]);
        let t = vor + nach;
        let l = t.x.hypot(t.y);
        let u = if l < 1e-9 { vor } else { t * l.recip() };
        let n = Pt::new(-u.y, u.x);
        std::array::from_fn(|j| {
            let (s, c) = (std::f64::consts::TAU * j as f64 / N as f64).sin_cos();
            (q + n * (r * c), unten + r + r * s)
        })
    };
    if p.len() < 2 {
        return;
    }
    let mut a = ring(0);
    for i in 1..p.len() {
        let b = ring(i);
        for j in 0..N {
            let k = (j + 1) % N;
            f([a[j], a[k], b[k]]);
            f([a[j], b[k], b[j]]);
        }
        a = b;
    }
}

/// Rohr als vierkantiger Stab. Die Stücke überlappen an den Ecken.
fn stab(p: &[Pt], d: f64, unten: f64, farbe: [u8; 3], f: &mut impl FnMut([(Pt, f64); 3], [u8; 3])) {
    let r = d * 0.5;
    for w in p.windows(2).filter(|w| w[0].dist(w[1]) > 1e-6) {
        let u = lauf(w[0], w[1]) * r;
        let n = Pt::new(-u.y, u.x);
        let (a, b) = (w[0] - u, w[1] + u);
        kasten(&[a - n, b - n, b + n, a + n], unten, unten + d, farbe, f);
    }
}
/// Prisma über einem konvexen Viereck.
fn kasten(k: &[Pt], unten: f64, oben: f64, farbe: [u8; 3], f: &mut impl FnMut([(Pt, f64); 3], [u8; 3])) {
    let n = k.len();
    for i in 1..n.saturating_sub(1) {
        f([(k[0], oben), (k[i], oben), (k[i + 1], oben)], farbe);
        f([(k[0], unten), (k[i + 1], unten), (k[i], unten)], farbe);
    }
    for i in 0..n {
        let (a, b) = (k[i], k[(i + 1) % n]);
        f([(a, unten), (b, unten), (b, oben)], farbe);
        f([(a, unten), (b, oben), (a, oben)], farbe);
    }
}

/// Mengen je Kreis, Raum und Verteiler. Offene Längen heißen „offen“.
pub(crate) fn tabelle(doc: &Doc, book: &Book, m: &Meta) -> Option<crate::mengen::Table> {
    if book.fussbodenheizung.is_empty() {
        return None;
    }
    let v = verlegung(doc, book);
    let n = |v: f64, stellen: usize| if m.lang == 2 { format!("{v:.stellen$}") } else { zahl(v, stellen) };
    let offen = m.t("offen", "da definire", "open", "à définir");
    let stk = m.t("Stk", "pz", "pcs", "pce");
    let mut rows: Vec<Vec<String>> = Vec::new();
    for r in &v.raeume {
        let t = m.t("Beheizte Bodenfläche", "Superficie riscaldata", "Heated floor area", "Surface chauffée");
        let name = if r.name.trim().is_empty() { t.to_owned() } else { format!("{t} · {}", r.name.trim()) };
        let menge = if r.veraltet() { offen.to_owned() } else { n(r.belegt, 2) };
        rows.push(vec![r.kennung.clone(), name, String::new(), menge, "m²".into(), book.level_label(r.ebene, m.lang, false)]);
        for k in &r.kreise {
            let t = m.t("Heizrohr", "Tubo riscaldante", "Heating pipe", "Tube chauffant");
            let nr = k.nummer.as_ref().map_or(String::new(), |x| format!(" · {x}"));
            let stoff = r.rohr.as_ref().map_or(offen.to_owned(), |x| x.bezeichnung.trim().to_owned());
            let menge = k.gesamtlaenge.filter(|_| !k.veraltet && !k.bogenfehler).map_or(offen.to_owned(), |l| n(l, 1));
            let abstand = m.t("Verlegeabstand", "Interasse", "Spacing", "Espacement");
            rows.push(vec![k.kennung.clone(), format!("{t}{nr}"), stoff, menge, "m".into(), format!("{abstand} {} cm", n(k.abstand * 100., 1))]);
        }
    }
    for x in book.fussbodenheizung.verteiler.iter() {
        let kreise = v.verteiler.iter().find(|s| s.id == *x.0).map_or(0, |s| s.kreise);
        let t = m.t("Heizkreisverteiler", "Collettore", "Manifold", "Collecteur");
        let k = m.t("Kreise", "circuiti", "circuits", "circuits");
        let masse = format!("{} × {} × {} m · {kreise} {k}", n(x.1.breite, 2), n(x.1.tiefe, 2), n(x.1.hoehe, 2));
        rows.push(vec![verteilerkennung(*x.0), t.into(), String::new(), "1".into(), stk.into(), masse]);
    }
    if rows.is_empty() {
        return None;
    }
    let t = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(crate::mengen::Table {
        title: t("Fußbodenheizung", "Riscaldamento a pavimento", "Underfloor heating", "Plancher chauffant"),
        columns: vec![
            t("Kennung", "Codice", "ID", "Repère"),
            t("Bauteil", "Elemento", "Element", "Élément"),
            t("Baustoff", "Materiale", "Material", "Matériau"),
            t("Menge", "Quantità", "Quantity", "Quantité"),
            t("Einheit", "Unità", "Unit", "Unité"),
            t("Angaben", "Dati", "Details", "Données"),
        ],
        rows,
        info: t(
            "Rohrlänge je Kreis samt Vorlauf und Rücklauf bis zum Verteiler, ohne Verschnitt und ohne Leitungen im Schrank. Veraltete Kreise haben keine Menge.",
            "Lunghezza per circuito con andata e ritorno fino al collettore, senza sfridi.",
            "Pipe length per circuit including flow and return to the manifold, without waste.",
            "Longueur par circuit avec aller et retour jusqu'au collecteur, sans chutes.",
        ),
    })
}
