//! Darstellung des Kellers: Grundriss am Bildschirm und im Druck, Körper für
//! 3D, Schnittflächen und Mengentabelle.
use super::stand::{summe, Feld, Seite};
use super::*;
use crate::ausgabe::Meta;
use crate::erschliessung::ansicht::{formen_drucken, Form};
use crate::planblatt::Drawing;
use crate::werkbereich::maske::zahl;
use eframe::egui::{Pos2, Rect};

const DICHT: u32 = 0x263e5c;
const ERDE: u32 = 0x9a7446;
const BETON: u32 = 0xb8b8b2;
const PAPIER: u32 = 0xffffff;
const TINTE: u32 = 0x24343d;
const GITTER: u32 = 0x68707a;
const ROHR: u32 = 0xb07a1c;
/// Schnitthöhe des Grundrisses über dem Fußboden.
const SCHNITTHOEHE: f64 = 1.0;

fn linie(punkte: Vec<Pt>, farbe: u32, kraeftig: bool, gestrichelt: bool) -> Form {
    Form::Linie { punkte, farbe, kraeftig, gestrichelt }
}
fn ring(p: &[Pt]) -> Vec<Pt> {
    p.iter().chain(p.first()).copied().collect()
}

/// Abschnitte einer Seite, an denen die Felder eine Höhe schneiden.
fn abschnitte(felder: &[Feld], z: f64) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    for f in felder {
        let [z0, z1] = f.oben;
        if f.unten > z || z0.max(z1) <= z {
            continue;
        }
        let [s0, s1] = f.s;
        let kreuz = |z0: f64, z1: f64| s0 + (z - z0) / (z1 - z0) * (s1 - s0);
        let von = if z0 > z { s0 } else { kreuz(z0, z1) };
        let bis = if z1 > z { s1 } else { kreuz(z0, z1) };
        match out.last_mut() {
            Some(v) if (v[1] - von).abs() < 1e-6 => v[1] = bis,
            _ => out.push([von, bis]),
        }
    }
    out
}

/// Zeichnung einer Ebene. Durchgezogen ist die Abdichtung dort, wo der Schnitt
/// sie trifft, gestrichelt darunter. Braun steht für Erdreich am Schnitt.
pub(super) fn formen(s: &Stand, ebene: usize) -> Vec<Form> {
    let mut f = Vec::new();
    let Some(&boden) = s.fussboden.get(ebene) else { return f };
    let schnitt = boden + SCHNITTHOEHE;
    let k = &s.keller;
    let wand = k.abdichtung.as_ref().is_some_and(|a| a.wand.is_some());
    for seite in &s.seiten {
        let strich = |a: [f64; 2], t: f64| a.map(|s| seite.punkt(s, t)).to_vec();
        if wand {
            let unter = seite.abdichtung.iter().filter(|x| x.oben[0].max(x.oben[1]) > boden - 0.5);
            f.extend(unter.map(|x| linie(strich(x.s, 0.05), DICHT, false, true)));
            f.extend(abschnitte(&seite.abdichtung, schnitt).into_iter().map(|a| linie(strich(a, 0.05), DICHT, true, false)));
        }
        f.extend(abschnitte(&seite.erde, schnitt).into_iter().map(|a| linie(strich(a, 0.14), ERDE, true, false)));
    }
    for l in s.schaechte.iter().filter(|l| l.ebene == ebene) {
        schacht(&mut f, l, &s.seiten[l.seite]);
    }
    if ebene > 0 {
        return f;
    }
    if let Some(r) = &s.ring {
        f.push(linie(r.punkte.iter().map(|p| p.0).collect(), ROHR, true, true));
        let d = r.punkte.first().map_or(Pt::default(), |p| p.0);
        for (p, name, z) in [(d, "Hochpunkt", r.hoch), (r.tiefpunkt, "Tiefpunkt", r.tief)] {
            f.push(Form::Kreis { ort: p, breite: 1. });
            f.push(Form::Text { ort: p + Pt::new(0., 0.35), text: format!("{name} {}", zahl(z, 2)), platz: 2.4 });
        }
    }
    for r in &s.rohre {
        f.push(Form::Kreis { ort: r.ort, breite: r.angabe.durchmesser.max(0.2) * 5. });
        f.push(Form::Text { ort: r.ort + Pt::new(0., 0.35), text: rohrkennung(r.id), platz: 1.2 });
    }
    f
}
fn schacht(f: &mut Vec<Form>, l: &stand::Schacht, seite: &Seite) {
    let [aussen, innen] = l.umrisse(seite);
    f.push(Form::Flaeche(aussen.clone(), BETON));
    f.push(Form::Flaeche(innen.clone(), PAPIER));
    f.push(linie(ring(&aussen), TINTE, true, false));
    f.push(linie(ring(&innen), TINTE, false, false));
    let a = &l.angabe;
    if a.rost.is_some() {
        let n = (a.breite / 0.1).round().clamp(2., 60.) as usize;
        f.extend((1..n).map(|i| {
            let s = l.s[0] + a.breite * i as f64 / n as f64;
            linie(vec![seite.punkt(s, 0.), seite.punkt(s, a.ausladung)], GITTER, false, false)
        }));
    }
    let ort = seite.punkt((l.s[0] + l.s[1]) * 0.5, a.ausladung * 0.5);
    f.push(Form::Text { ort, text: schachtkennung(l.id), platz: a.breite });
}

fn stand_fuer(doc: &Doc, book: &Book) -> Option<Stand> {
    if book.keller.is_empty() {
        return None;
    }
    auswerten(doc, book).ok()
}

/// Punkte außerhalb der Wände, die der Ausschnitt im Grundriss mit zeigen soll.
pub(crate) fn umfang(doc: &Doc, book: &Book, ebene: usize) -> Vec<Pt> {
    let Some(s) = stand_fuer(doc, book) else { return vec![] };
    let mut p: Vec<Pt> = s.schaechte.iter().filter(|l| l.ebene == ebene).flat_map(|l| l.umrisse(&s.seiten[l.seite])[0].clone()).collect();
    if ebene == 0 {
        p.extend(s.ring.iter().flat_map(|r| r.punkte.iter().map(|p| p.0)));
    }
    p
}

/// Grundriss auf Papier. `mm` sind Millimeter je Meter.
pub(crate) fn drucken(d: &mut Drawing, doc: &Doc, book: &Book, ebene: usize, mm: f32, avoid: &mut Vec<Rect>, at: impl Fn(Pt) -> Pos2) {
    let Some(s) = stand_fuer(doc, book) else { return };
    let f = formen(&s, ebene);
    avoid.extend(crate::werkbereich::flaechenrechtecke(&f).into_iter().map(|(lo, hi)| Rect::from_two_pos(at(lo), at(hi))));
    formen_drucken(d, f, mm, &at);
}

/// Dreiecke für die 3D-Ansicht. `single` zeigt nur eine Ebene.
pub(crate) fn flaechen(doc: &Doc, book: &Book, gap: f64, single: Option<usize>, mut f: impl FnMut([(Pt, f64); 3], [u8; 3])) {
    let Some(s) = stand_fuer(doc, book) else { return };
    for k in s.koerper().iter().filter(|k| single.is_none_or(|e| e == k.ebene)) {
        for t in k.stueck.dreiecke(gap * k.ebene as f64) {
            f(t.points, t.color);
        }
    }
}

/// Schnittflächen als Vielecke aus Weg ab A und Höhe.
pub(crate) fn schnitt(doc: &Doc, book: &Book, a: Pt, b: Pt) -> Vec<(Vec<[f64; 2]>, u32)> {
    let Some(s) = stand_fuer(doc, book) else { return Vec::new() };
    let teile = s.koerper().into_iter().map(|k| (k.stueck.schnitt(a, b, 0.), k.stueck.farbe.zahl()));
    teile.filter(|t| t.0.len() > 2).collect()
}

/// Mengen je Bauteil mit Kennung, Baustoff und Einheit.
pub(crate) fn tabelle(doc: &Doc, book: &Book, m: &Meta) -> Option<crate::mengen::Table> {
    let s = stand_fuer(doc, book)?;
    let k = &s.keller;
    let n = |v: f64, stellen: usize| if m.lang == 2 { format!("{v:.stellen$}") } else { zahl(v, stellen) };
    let offen = m.t("offen", "da definire", "open", "à définir");
    let menge = |v: Option<f64>| v.map_or(offen.to_owned(), |v| n(v, 2));
    let stoff = |t: Option<&String>| t.map_or(offen.to_owned(), |t| t.trim().to_owned());
    let dicke = |d: Option<f64>| match d {
        Some(d) => format!("{} {} mm", m.t("Dicke", "Spessore", "Thickness", "Épaisseur"), n(d * 1000., 1)),
        None => format!("{} {offen}", m.t("Dicke", "Spessore", "Thickness", "Épaisseur")),
    };
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut zeile = |kennung: String, bauteil: String, stoff: String, menge: String, einheit: &str, masse: String| {
        rows.push(vec![kennung, bauteil, stoff, menge, einheit.into(), masse]);
    };
    if let Some(a) = &k.abdichtung {
        let was = m.t("Bauwerksabdichtung", "Impermeabilizzazione", "Waterproofing", "Étanchéité");
        if let Some(x) = &a.boden {
            let ort = m.t("Bodenplatte", "platea", "base slab", "radier");
            zeile("AB-B".into(), format!("{was} · {ort}"), x.art.titel().into(), n(s.bodenflaeche(), 2), "m²", dicke(x.dicke));
        }
        if let Some(x) = &a.wand {
            for (i, seite) in s.seiten.iter().enumerate() {
                let v = seite.oben.as_ref().map(|_| summe(&seite.abdichtung));
                let ort = m.t("Wandseite", "lato parete", "wall side", "côté mur");
                zeile(format!("AB-W{}", i + 1), format!("{was} · {ort} {}", i + 1), x.art.titel().into(), menge(v), "m²", dicke(x.dicke));
            }
        }
        if a.boden.is_some() && a.wand.is_some() {
            let t = m.t("Anschluss Boden an Wand", "Raccordo platea-parete", "Slab to wall joint", "Raccord radier-mur");
            let art = a.anschluss.map_or(offen, Anschluss::titel);
            zeile("AB-A".into(), t.into(), art.into(), n(s.umfang(), 2), "m", String::new());
        }
        if let Some(x) = &a.schutz {
            let t = m.t("Schutzschicht der Abdichtung", "Strato di protezione", "Protection layer", "Couche de protection");
            zeile("AB-S".into(), t.into(), x.baustoff.trim().into(), menge(s.erdflaeche()), "m²", dicke(x.dicke));
        }
    }
    for (id, r) in &k.durchdringungen {
        let t = m.t("Durchdringung", "Attraversamento", "Penetration", "Traversée");
        let masse = format!("d {} mm", n(r.durchmesser * 1000., 0));
        zeile(rohrkennung(*id), format!("{t} · {}", r.name.trim()), stoff(r.abdichtung.as_ref()), "1".into(), "Stk", masse);
    }
    for l in &s.schaechte {
        let (id, a) = (schachtkennung(l.id), &l.angabe);
        let masse = format!("{} × {} × {} m", n(a.breite, 2), n(a.ausladung, 2), n(l.tiefe(), 2));
        let t = m.t("Lichtschacht", "Bocca di lupo", "Light well", "Cour anglaise");
        zeile(id.clone(), t.into(), stoff(a.baustoff.as_ref()), n(l.volumen(), 3), "m³", masse);
        let t = m.t("Rost", "Griglia", "Grating", "Caillebotis");
        zeile(format!("{id}-R"), t.into(), stoff(a.rost.as_ref()), n(l.rost(), 2), "m²", format!("{} × {} m", n(a.breite, 2), n(a.ausladung, 2)));
    }
    if let (Some(d), Some(r)) = (&k.drainage, &s.ring) {
        let masse = format!(
            "DN {} · {} % · {} {} m",
            n(d.durchmesser * 1000., 0),
            n(d.gefaelle * 100., 2),
            m.t("Tiefpunkt", "punto basso", "low point", "point bas"),
            n(r.tief, 2)
        );
        let t = m.t("Drainage", "Drenaggio", "Drainage", "Drainage");
        zeile(DRAINAGE.into(), t.into(), stoff(d.baustoff.as_ref()), n(r.laenge, 2), "m", masse);
    }
    if rows.is_empty() {
        return None;
    }
    let t = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(crate::mengen::Table {
        title: t(
            "Kellerabdichtung, Drainage und Lichtschächte",
            "Impermeabilizzazione, drenaggio e bocche di lupo",
            "Basement waterproofing, drainage and light wells",
            "Étanchéité, drainage et cours anglaises",
        ),
        columns: vec![
            t("Kennung", "Codice", "ID", "Repère"),
            t("Bauteil", "Elemento", "Element", "Élément"),
            t("Baustoff", "Materiale", "Material", "Matériau"),
            t("Menge", "Quantità", "Quantity", "Quantité"),
            t("Einheit", "Unità", "Unit", "Unité"),
            t("Maße", "Misure", "Dimensions", "Dimensions"),
        ],
        rows,
        info: t(
            "Bodenabdichtung bis zur Außenseite der Wände. Wandabdichtung von der Unterkante der Bodenplatte bis zur Sockelhöhe über dem Gelände, Fenster und Türen abgezogen. Schutzschicht auf der erdberührten Fläche ohne Lichtschächte. Überlappungen, Verschnitt und Durchdringungen sind nicht enthalten.",
            "Impermeabilizzazione della platea fino al filo esterno delle pareti. Pareti dal fondo della platea alla quota dello zoccolo, aperture detratte. Protezione sulla superficie controterra senza bocche di lupo. Sovrapposizioni, sfridi e attraversamenti esclusi.",
            "Slab waterproofing up to the outer wall face. Wall waterproofing from the slab underside to the plinth height above ground, openings deducted. Protection layer on the area touching soil, without light wells. Overlaps, waste and penetrations are not included.",
            "Étanchéité du radier jusqu'au nu extérieur des murs. Murs du dessous du radier jusqu'à la hauteur du socle, ouvertures déduites. Protection sur la surface enterrée, hors cours anglaises. Recouvrements, chutes et traversées non compris.",
        ),
    })
}
