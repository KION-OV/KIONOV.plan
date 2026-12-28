//! Darstellung des Schornsteins: Grundriss am Bildschirm und im Druck, Körper
//! für 3D, Schnittflächen und Mengentabelle.
use super::*;
use crate::ausgabe::Meta;
use crate::erschliessung::ansicht::{formen_drucken, Form};
use crate::planblatt::Drawing;
use crate::werkbereich::maske::zahl;
use eframe::egui::{Pos2, Rect};

const TINTE: u32 = 0x24343d;
const PAPIER: u32 = 0xffffff;
const OFEN: u32 = 0xe4ddd6;

fn linie(punkte: Vec<Pt>, kraeftig: bool, gestrichelt: bool) -> Form {
    Form::Linie { punkte, farbe: TINTE, kraeftig, gestrichelt }
}
fn ring(p: &[Pt]) -> Vec<Pt> {
    p.iter().chain(p.first()).copied().collect()
}
fn fuellung(s: Schalenart) -> u32 {
    match s {
        Schalenart::Innenrohr => 0xc9a08c,
        Schalenart::Daemmung => 0xf0dfa8,
        Schalenart::Luftspalt => PAPIER,
        Schalenart::Mantel => 0xb8b8b2,
    }
}

/// Zeichnung einer Ebene mit Schalen, Reinigungsöffnung und Feuerstätten. Die
/// Öffnungen in der Decke darunter und im Dach darüber sind gestrichelt.
pub(super) fn formen(s: &Stand, ebene: usize) -> Vec<Form> {
    let mut f = Vec::new();
    let Some(&boden) = s.fussboden.get(ebene) else { return f };
    let decke = s.fussboden.get(ebene + 1).copied().unwrap_or(s.decke);
    for o in s.oefen.iter().filter(|o| o.angabe.ebene == ebene) {
        let a = &o.angabe;
        let k = a.umriss();
        f.push(Form::Flaeche(k.clone(), OFEN));
        f.push(linie(ring(&k), true, false));
        // Die doppelte Kante zeigt die Feuerraumseite.
        let vorn = |i: usize, j: usize| k[i] + (k[j] - k[i]) * 0.12;
        f.push(linie(vec![vorn(0, 3), vorn(1, 2)], false, false));
        if let Some(r) = &o.rohr {
            for w in r.punkte.windows(2).filter(|w| w[0].0.dist(w[1].0) > 1e-6) {
                let u = (w[1].0 - w[0].0) * (1. / w[0].0.dist(w[1].0));
                let n = Pt::new(-u.y, u.x) * (r.durchmesser * 0.5);
                f.push(linie(vec![w[0].0 + n, w[1].0 + n], false, false));
                f.push(linie(vec![w[0].0 - n, w[1].0 - n], false, false));
            }
        }
        f.push(Form::Text { ort: a.ort, text: ofenkennung(o.id), platz: a.breite.max(a.tiefe) });
    }
    for z in s.zuege.iter().filter(|z| z.unten < decke && z.oben > boden) {
        let a = &z.angabe;
        let mut t = a.wandung();
        for d in z.decken.iter().filter(|d| d.ebene == ebene) {
            f.push(linie(ring(&d.kontur), false, true));
        }
        for d in z.daecher.iter().filter(|d| d.ebene == ebene && d.gruende.is_empty()) {
            f.push(linie(ring(&d.kontur), false, true));
        }
        f.push(Form::Flaeche(a.umriss(t), PAPIER));
        for s in a.schalen.iter().rev() {
            f.push(Form::Flaeche(a.umriss(t), fuellung(s.art)));
            f.push(linie(ring(&a.umriss(t)), t == a.wandung(), false));
            t -= s.dicke;
        }
        let licht = a.umriss(0.);
        f.push(Form::Flaeche(licht.clone(), PAPIER));
        f.push(linie(ring(&licht), false, false));
        let n = licht.len();
        f.push(linie(vec![licht[0], licht[n / 2]], false, false));
        f.push(linie(vec![licht[n / 4], licht[n / 4 + n / 2]], false, false));
        for r in a.reinigung.iter().filter(|r| r.ebene == ebene) {
            let [p, q] = a.seitenlinie(r);
            f.push(linie(vec![p, q], true, false));
        }
        let unter = a.ort + Pt::new(0., a.aussen().1 * 0.5 + 0.16);
        f.push(Form::Text { ort: unter, text: zugkennung(z.id), platz: 0.9 });
    }
    f
}

fn stand_fuer(doc: &Doc, book: &Book) -> Option<Stand> {
    if book.schornsteine.is_empty() {
        return None;
    }
    auswerten(doc, book).ok()
}

/// Grundriss auf Papier. `mm` sind Millimeter je Meter.
pub(crate) fn drucken(d: &mut Drawing, doc: &Doc, book: &Book, ebene: usize, mm: f32, avoid: &mut Vec<Rect>, at: impl Fn(Pt) -> Pos2) {
    let Some(s) = stand_fuer(doc, book) else { return };
    let f = formen(&s, ebene);
    formen_drucken(d, &f, mm, &at);
    avoid.extend(crate::werkbereich::flaechenrechtecke(&f).into_iter().map(|(lo, hi)| Rect::from_two_pos(at(lo), at(hi))));
}

/// Dreiecke für die 3D-Ansicht. `single` zeigt nur eine Ebene.
pub(crate) fn flaechen(doc: &Doc, book: &Book, gap: f64, single: Option<usize>, mut f: impl FnMut([(Pt, f64); 3], [u8; 3])) {
    let Some(s) = stand_fuer(doc, book) else { return };
    for k in s.koerper().iter().filter(|k| single.is_none_or(|e| e == k.ebene)) {
        for t in k.stueck.dreiecke(gap * k.fugen as f64) {
            f(t.points, t.color);
        }
    }
}

/// Schnittflächen als Vielecke aus Weg ab A und Höhe.
pub(crate) fn schnitt(doc: &Doc, book: &Book, a: Pt, b: Pt) -> Vec<(Vec<[f64; 2]>, u32)> {
    let Some(s) = stand_fuer(doc, book) else { return Vec::new() };
    let kennungen = s.zuege.iter().map(|z| zugkennung(z.id)).chain(s.oefen.iter().map(|o| ofenkennung(o.id)));
    let stuecke = kennungen.flat_map(|k| s.ganz(&k));
    stuecke.map(|k| (k.schnitt(a, b, 0.), k.farbe.zahl())).filter(|t| t.0.len() > 2).collect()
}

/// Mengen je Bauteil mit Kennung, Baustoff und Einheit.
pub(crate) fn tabelle(doc: &Doc, book: &Book, m: &Meta) -> Option<crate::mengen::Table> {
    let s = stand_fuer(doc, book)?;
    let n = |v: f64, stellen: usize| if m.lang == 2 { format!("{v:.stellen$}") } else { zahl(v, stellen) };
    let offen = m.t("offen", "da definire", "open", "à définir");
    let stoff = |t: Option<&String>| t.map_or(offen.to_owned(), |t| t.trim().to_owned());
    let stk = m.t("Stk", "pz", "pcs", "pce");
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut zeile = |kennung: String, bauteil: String, stoff: String, menge: String, einheit: &str, masse: String| {
        rows.push(vec![kennung, bauteil, stoff, menge, einheit.into(), masse]);
    };
    for z in &s.zuege {
        let (k, a) = (zugkennung(z.id), &z.angabe);
        let kreuz = |b: f64, t: f64| if a.rund { format!("d {} m", n(b, 2)) } else { format!("{} × {} m", n(b, 2), n(t, 2)) };
        let (b, t) = a.aussen();
        let zug = m.t("Schornsteinzug", "Canna fumaria", "Chimney flue", "Conduit de fumée");
        let licht = m.t("licht", "luce", "clear", "libre");
        let aussen = m.t("außen", "esterno", "outer", "extérieur");
        let masse = format!("{licht} {} · {aussen} {}", kreuz(a.breite, a.tiefe), kreuz(b, t));
        let name = if a.name.trim().is_empty() { zug.to_owned() } else { format!("{zug} · {}", a.name.trim()) };
        zeile(k.clone(), name, String::new(), n(z.laenge(), 3), "m", masse);
        for (i, (v, x)) in z.schalen().into_iter().zip(&a.schalen).enumerate() {
            let t = match x.art {
                Schalenart::Innenrohr => m.t("Innenrohr", "Canna interna", "Liner", "Conduit intérieur"),
                Schalenart::Daemmung => m.t("Wärmedämmung", "Isolamento", "Insulation", "Isolation"),
                Schalenart::Luftspalt => m.t("Luftspalt", "Intercapedine", "Air gap", "Lame d'air"),
                Schalenart::Mantel => m.t("Mantelstein", "Camicia", "Casing", "Boisseau"),
            };
            let was = if x.art == Schalenart::Luftspalt { String::new() } else { stoff(x.baustoff.as_ref()) };
            zeile(format!("{k}-S{}", i + 1), t.into(), was, n(v, 3), "m³", format!("{} mm", n(x.dicke * 1000., 1)));
        }
        for (i, r) in a.reinigung.iter().enumerate() {
            let t = m.t("Reinigungsöffnung", "Apertura di pulizia", "Cleaning access", "Trappe de ramonage");
            let ort = book.level_label(r.ebene, m.lang, false);
            zeile(format!("{k}-R{}", i + 1), format!("{t} · {ort}"), String::new(), "1".into(), stk, format!("{} × {} m", n(r.breite, 2), n(r.hoch, 2)));
        }
        for d in &z.decken {
            let t = m.t("Deckendurchbruch", "Foro nel solaio", "Slab opening", "Réservation dans le plancher");
            let ort = if d.ebene < s.fussboden.len() {
                book.level_label(d.ebene, m.lang, false)
            } else {
                m.t("Dachplatte", "solaio di copertura", "roof slab", "dalle de toiture").to_owned()
            };
            let rand = 2. * a.luft(d.holz);
            zeile(format!("{k}-D{}", d.ebene), format!("{t} · {ort}"), String::new(), n(d.flaeche, 4), "m²", kreuz(b + rand, t_mass(a, rand)));
        }
        for (i, d) in z.daecher.iter().enumerate() {
            let t = m.t("Dachöffnung", "Foro nel tetto", "Roof opening", "Réservation en toiture");
            let menge = if d.gruende.is_empty() { n(d.flaeche, 4) } else { offen.to_owned() };
            let in_ebene = m.t("in der Dachebene", "nel piano della falda", "in the roof plane", "dans le plan du toit");
            zeile(format!("{k}-DA{}", i + 1), format!("{t} · {}", d.dach), String::new(), menge, "m²", in_ebene.into());
        }
    }
    for o in &s.oefen {
        let (k, a) = (ofenkennung(o.id), &o.angabe);
        let t = m.t("Feuerstätte", "Apparecchio a fuoco", "Fireplace or stove", "Foyer");
        let name = if a.name.trim().is_empty() { a.art.titel() } else { a.name.trim() };
        let masse = format!("{} × {} × {} m", n(a.breite, 2), n(a.tiefe, 2), n(a.hoehe, 2));
        zeile(k.clone(), format!("{t} · {name}"), stoff(a.baustoff.as_ref()), "1".into(), stk, masse);
        if let Some(r) = &o.rohr {
            let t = m.t("Rauchrohr", "Condotto fumi", "Flue pipe", "Tuyau de raccordement");
            let masse = format!("d {} mm · {}", n(r.durchmesser * 1000., 0), zugkennung(r.zug));
            zeile(format!("{k}-R"), t.into(), offen.into(), n(r.laenge(), 2), "m", masse);
        }
    }
    if rows.is_empty() {
        return None;
    }
    let t = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(crate::mengen::Table {
        title: t("Schornsteine und Feuerstätten", "Canne fumarie e focolari", "Chimneys and fireplaces", "Conduits de fumée et foyers"),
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
            "Zuglänge vom Fuß bis zur Oberkante. Schalen als volle Ringe, Reinigungsöffnungen und Anschlüsse nicht abgezogen. Die Öffnungen in Decken und Dach sind dort bereits abgezogen. Rauchrohr entlang der Achse, Bögen nicht gesondert.",
            "Lunghezza dalla base alla sommità. Strati come anelli pieni, aperture e raccordi non detratti. I fori in solai e tetto sono già detratti. Condotto fumi lungo l'asse.",
            "Flue length from base to top. Shells as full rings, cleaning and connection openings not deducted. Openings in slabs and roof are already deducted there. Flue pipe along its axis.",
            "Longueur du pied au sommet. Couches en anneaux pleins, trappes et raccords non déduits. Les réservations des planchers et du toit y sont déjà déduites. Tuyau mesuré à l'axe.",
        ),
    })
}
/// Außenmaß der Tiefe samt Rand.
fn t_mass(a: &Zug, rand: f64) -> f64 {
    a.aussen().1 + rand
}
