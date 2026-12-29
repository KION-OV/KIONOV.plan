//! Einzelner Anschluss für 1:10, 1:5 und 1:1. Die Rohbaukante liegt im
//! Ursprung der Zeichnung.
use super::{
    hoehe, schnitt,
    stift::{kette, Marke, E, P},
    Inhalt, Stufe,
};
use crate::{
    anschlusskante::{eigene, fensteranschluss, zahl, Fensteranschluss, Kantenart, Wert},
    blatt::{koerper, Ausschnitt, Tiefe},
    detail::{Cut, Spec},
    oeffnung::Seite,
    papier::Bild,
};

/// Kleinster Ausschnitt ab Stock, der das Rahmenprofil ganz zeigt.
const PROFIL: f64 = 112.;
/// Kennzeichnet Bänder ohne eigene Festlegung.
pub(super) const SCHEMATISCH: &str = "Verlauf schematisch";

/// Gezeigte Wand neben der Öffnung und gezeigtes Fenster ab Stock in mm.
pub(super) fn ausschnitt(stufe: Stufe) -> (f64, f64) {
    match stufe.0 {
        10 => (400., 300.),
        5 => (200., 190.),
        _ => (120., 125.),
    }
}

fn herkunft(w: Wert) -> String {
    format!("{} mm · {}", zahl(w.mm), w.herkunft.titel())
}

pub(super) fn zeichne(
    b: &mut Bild,
    d: &Fensteranschluss,
    s: &Spec,
    cut: Cut,
    stufe: Stufe,
    k: f32,
) -> Result<Vec<Marke>, String> {
    let a = fensteranschluss(cut).ok_or("Detailstufen gibt es für Sohlbank, Laibung und Sturz.")?;
    let t = d.schnitt(a).ok_or("Der Anschluss hat keine Fachdaten.")?;
    let laibung = cut == Cut::Jamb;
    let seite = laibung.then_some(Seite::Links);
    let kante = |art: Kantenart| t.kante(art, seite).ok_or_else(|| format!("{} fehlt im Anschluss.", art.titel()));

    let rohbau = *kante(Kantenart::Rohbau)?;
    let stock = *kante(Kantenart::Stock)?;
    let fuge = *kante(Kantenart::FugeAussen)?;
    let dir = if cut == Cut::Head { -1. } else { 1. };
    // Abstand von der Rohbaukante in die Öffnung.
    let ab = |quer: f64| (quer - rohbau.bis[1]) * dir;
    let punkt = |x: f64, z: f64| -> P {
        let (u, v) = match cut {
            Cut::Head => (x, z),
            Cut::Jamb => (z, x),
            _ => (x, -z),
        };
        [u as f32 * k, v as f32 * k]
    };
    let quer = |[x, q]: [f64; 2]| punkt(x, ab(q));
    let [r, f] = [stock.von[0], stock.bis[0]];
    let (spalt, ansatz) = (ab(fuge.bis[1]), ab(stock.von[1]));
    let kasten = (ansatz - spalt).max(0.);

    // Bei kleinen Fenstern endet der Ausschnitt in der Mitte der Öffnung.
    let (wand, sicht) = ausschnitt(stufe);
    let mitte = 0.5 * d.rohbau[if laibung { 0 } else { 1 }];
    let ende = (sicht + ansatz).min(mitte).max(ansatz + PROFIL);
    let feld = Ausschnitt { k, wand: wand as f32, ende: ende as f32, kasten: kasten as f32 };

    // Ein bodentiefes Fenster hat keine Fensterbank und kein Gefälle.
    let bodentief = cut == Cut::Sill && t.kante(Kantenart::BankAussen, None).is_none();
    let mut s = s.clone();
    if bodentief {
        s.slope = 0.;
        s.projection = 0.;
    }
    let rand = schnitt::Rand { t, seite, dir, bild: &quer };
    let baender = stufe.zeigt(Inhalt::Baender);
    let kammern = stufe.zeigt(Inhalt::Kammern);
    match (baender, bodentief) {
        (true, false) => koerper(b, cut, &s, &feld, Tiefe::Anschluss { kammern }),
        (true, true) => {
            koerper(b, cut, &s, &feld, Tiefe::Profil { kammern });
            rand.fuge(b)?;
        }
        (false, _) => {
            koerper(b, cut, &s, &feld, Tiefe::Schichten);
            schnitt::glas(b, &s, &|[x, z]: [f64; 2]| punkt(x, z), ansatz + 88., ende);
            rand.einbau(b, &s, stufe, f64::INFINITY)?;
        }
    }
    if baender {
        rand.kasten(b)?;
    }

    let mut marken = Vec::new();
    let mut marke = |links: bool, name: &str, zusatz: String, x: f64, z: f64| {
        marken.push(Marke { links, name: name.into(), zusatz, ziel: punkt(x, z), schluessel: name.into() });
    };
    // Aufriss: außen links, innen rechts. Laibung: Wand links, Fenster rechts.
    let ist_links = |x: f64| !laibung && x < d.wanddicke * 0.5;
    for (i, l) in d.schichten.iter().enumerate() {
        let x = (l.von + l.bis) * 0.5;
        let z = -wand * (0.35 + 0.15 * i as f64);
        marke(laibung || ist_links(x), l.name, format!("{} mm", zahl(l.bis - l.von)), x, z);
    }
    let bezug = match cut {
        Cut::Sill => format!("Brüstung {}", hoehe(rohbau.bis[1])),
        Cut::Head => format!("UK Sturz {}", hoehe(rohbau.bis[1])),
        _ => "Bezug für Fuge und Laibung".into(),
    };
    let x = f + (d.wanddicke - f).max(0.) * 0.6;
    marke(ist_links(x), "Rohbaukante", bezug, x, 0.);
    for (i, (name, w)) in eigene(a, &d.einbau).into_iter().enumerate() {
        let (x, z) = if i == 0 { ((r + f) * 0.5, spalt * 0.5) } else { (r * 0.4, spalt + w.mm * 0.5) };
        marke(ist_links(x), name, herkunft(w), x, z);
    }
    let x = r + (f - r) * 0.7;
    marke(ist_links(x), "Rahmentiefe", herkunft(d.einbau.rahmentiefe), x, ansatz + 21.);
    if kasten > 0.05 {
        marke(ist_links(x), "Aufsatzkasten", format!("Höhe {} mm", zahl(kasten)), x, spalt + kasten * 0.5);
    }
    if baender && !bodentief {
        marke(ist_links(r), "Schlagregendichtes Band", SCHEMATISCH.into(), r - 5., 3.);
        marke(ist_links(f), "Luftdichtes Band", SCHEMATISCH.into(), f + 3., 2.);
    }
    for (art, name) in [(Kantenart::BankAussen, "Außenfensterbank"), (Kantenart::BankInnen, "Innenfensterbank")] {
        if let Some(q) = t.kante(art, None) {
            let am_rahmen = if art == Kantenart::BankAussen { q.bis } else { q.von };
            let x = (q.von[0] + q.bis[0]) * 0.5;
            let z = (ab(q.von[1]) + ab(q.bis[1])) * 0.5;
            marke(ist_links(x), name, format!("OK {} (Annahme)", hoehe(am_rahmen[1])), x, z);
        }
    }
    let weit = (rohbau.bis[1] - rohbau.von[1]).abs();
    if laibung && weit > 0.05 {
        let text = format!("{} mm, nicht dargestellt", zahl(weit));
        marke(false, "Rohbau außen aufgeweitet", text, 0., 0.);
    }

    let abstand = (5. * E / k) as f64;
    let mut tiefen = vec![0.];
    tiefen.extend(d.schichten.iter().map(|l| l.bis));
    let punkte = |z: f64, tiefen: &[f64]| tiefen.iter().map(|x| (punkt(*x, z), *x)).collect::<Vec<_>>();
    kette(b, "schichten", &punkte(-wand - abstand, &tiefen));
    let mut lage = vec![0., r, f];
    if d.wanddicke > f {
        lage.push(d.wanddicke);
    }
    kette(b, "einbau", &punkte(ende + abstand, &lage));
    Ok(marken)
}
