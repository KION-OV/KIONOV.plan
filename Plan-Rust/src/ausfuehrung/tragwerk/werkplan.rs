//! Teile und Verbinder der Holzwerkplanung im Grundriss mit ihrer Holzliste.
//! Maße, Stückzahlen und Volumen stehen so in der Werkplanung des Tragwerks.
use super::fachstand::Lesung;
use super::tabelle::{tabelle, text, vermerk, zahl};
use super::{befunde, strichlegende};
use crate::{
    ausfuehrung::{
        mass::{benannt, klartext, mm},
        stift::{schrift, Stift, Strichart, ANGABE, TINTE},
        Stil,
    },
    planblatt::Drawing,
    planbuch::blattarten::{zahl as schreiben, Vorlage, Zeichnung},
};
use ::tragwerk::sicherung::Fachauszug;
use eframe::egui::{pos2, Pos2};
use std::collections::BTreeMap;

pub(super) fn vorhanden(a: &Fachauszug) -> bool {
    a.werkbild.as_ref().is_some_and(|w| w.teile().next().is_some())
}

pub(super) fn zeichnen(v: &Vorlage<'_>, l: &Lesung) -> Result<Zeichnung, String> {
    let a = l.auszug.as_ref();
    let grund = a.and_then(|a| a.veraltet.clone()).or_else(|| l.fehler.clone());
    let Some(w) = a.filter(|a| vorhanden(a)).and_then(|a| a.werkbild.as_ref()) else {
        return Err(grund.unwrap_or_else(|| "Es liegt keine Holzwerkplanung vor.".into()));
    };
    let stil = Stil::aus(v);
    let liste = w.holzliste();
    let mut nummern: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for p in &liste.positionen {
        nummern.extend(p.teile.iter().map(|(g, t)| ((g.as_str(), t.as_str()), p.nummer)));
    }
    let mut z = Zeichnung::default();
    let (d, a) = (&mut z.bild, &mut z.angaben);
    // Maße stehen in der Holzliste und in der Werkplanung.
    a.ohne_masse = true;
    a.legende = vec![strichlegende("werkteil", "Kante eines Werkteils", Stift::Ansicht.mm(stil.massstab), TINTE, Strichart::Voll)];
    // Alles in Projektmillimetern, der Nullpunkt liegt am ersten Teil.
    let null = w.teile().find_map(|t| t.lage.as_ref()).map(|l| l.ursprung);
    let papier = |p: [f64; 3]| -> Pos2 {
        let o = null.unwrap_or_default();
        pos2(stil.mm((p[0] - o[0]) / 1000.), -stil.mm((p[1] - o[1]) / 1000.))
    };
    let strich = Stift::Ansicht.mm(stil.massstab);
    for t in w.teile() {
        let Some(lage) = t.lage.as_ref().filter(|_| !t.kanten.is_empty()) else { continue };
        let kanten: Vec<[Pos2; 2]> = t.kanten.iter().map(|k| k.map(|p| papier(lage.ort(p)))).collect();
        for (i, k) in kanten.iter().enumerate() {
            let n = kanten[(i + 1) % kanten.len()];
            d.line(k[0], k[1], strich, TINTE);
            d.line(k[0], n[0], strich, TINTE);
            d.line(k[1], n[1], strich, TINTE);
        }
        let Some(nr) = nummern.get(&(t.gruppe.as_str(), t.id.as_str())) else { continue };
        let mitte = kanten.iter().flatten().fold(eframe::egui::Vec2::ZERO, |s, p| s + p.to_vec2());
        let mitte = (mitte / (2 * kanten.len()) as f32).to_pos2();
        let von = d.marks.len();
        schrift(d, mitte, format!("W{nr}"), ANGABE, true, 0.);
        benannt(d, von, format!("werk:{}:{}", t.gruppe, t.id), mitte);
    }
    let r = d.bounds();
    let mut ort = if r.is_finite() { pos2(r.right() + 14., r.top()) } else { Pos2::ZERO };

    let mut vorbehalt = Vec::new();
    let offen: Vec<&str> = w.teile().filter(|t| !t.bestaetigt).map(|t| t.id.as_str()).collect();
    if !offen.is_empty() {
        vorbehalt.push(format!("Nicht bestätigte Teile: {}", offen.join(", ")));
    }
    let alt: Vec<&str> = w.teile().filter(|t| t.veraltet).map(|t| t.id.as_str()).collect();
    if !alt.is_empty() {
        vorbehalt.push(format!("Bauteil im Modell geändert oder entfernt: {}", alt.join(", ")));
    }
    if !vorbehalt.is_empty() {
        befunde(a, &vorbehalt, ort);
        ort.y = vermerk(d, ort, 160., "Vorabzug, nicht für die Werkstatt", &vorbehalt).bottom() + 8.;
    }
    ort.y = holzliste(d, &stil, ort, &liste).bottom() + 8.;
    verbinder(d, &stil, ort, w);
    z.offen = liste.ohne_menge.iter().map(|o| format!("{} {}: {}", o.gruppe, o.teil, o.grund)).collect();
    z.offen.extend(w.gruppen.iter().flat_map(|g| g.offen.iter().map(|o| format!("{}: {o}", g.id))));
    Ok(z)
}

fn holzliste(
    d: &mut Drawing,
    stil: &Stil,
    ort: Pos2,
    liste: &::tragwerk::holzwerk::werkbild::Holzliste,
) -> eframe::egui::Rect {
    let spalten = [
        text("Pos.", 14.),
        zahl("Stück", 13.),
        text("Material", 34.),
        text("Rohmaß", 48.),
        zahl("Volumen m³", 19.),
        zahl("Bohrungen", 20.),
        zahl("Abträge", 16.),
    ];
    let mut zeilen: Vec<(Vec<String>, bool)> = liste
        .positionen
        .iter()
        .map(|p| {
            let rohmass = p.rohmass.map(|x| klartext(mm(x / 1000.), stil)).join(" × ");
            let zellen = vec![
                format!("W{}", p.nummer),
                p.anzahl.to_string(),
                p.material.clone(),
                rohmass,
                schreiben(p.rohvolumen_m3, 3, stil.zahlen),
                p.bohrungen.to_string(),
                p.abtraege.to_string(),
            ];
            (zellen, false)
        })
        .collect();
    let mut ende = vec![String::new(); 7];
    ende[0] = "Summe".into();
    ende[1] = liste.positionen.iter().map(|p| p.anzahl).sum::<usize>().to_string();
    ende[4] = schreiben(liste.positionen.iter().map(|p| p.rohvolumen_m3).sum(), 3, stil.zahlen);
    if !liste.ohne_menge.is_empty() {
        ende[2] = format!("ohne {} Teile", liste.ohne_menge.len());
    }
    zeilen.push((ende, true));
    tabelle(d, ort, "Holzliste der Werkplanung, Rohmaße ohne Verschnitt", &spalten, &zeilen)
}

fn verbinder(d: &mut Drawing, stil: &Stil, ort: Pos2, w: &::tragwerk::holzwerk::werkbild::Werkbild) {
    // Durchmesser in Hundertsteln, Schrauben haben oft halbe Millimeter.
    let mut gruppen: BTreeMap<(String, i64, i64), usize> = BTreeMap::new();
    for v in w.gruppen.iter().flat_map(|g| &g.verbinder) {
        *gruppen.entry((v.typ.clone(), (v.durchmesser * 100.).round() as i64, mm(v.laenge / 1000.))).or_default() += 1;
    }
    let spalten = [text("Verbindungsmittel", 60.), zahl("Ø mm", 20.), zahl("Länge", 24.), zahl("Stück", 20.)];
    if gruppen.is_empty() {
        vermerk(d, ort, 124., "Verbindungsmittel", &["In der Werkplanung sind keine Verbinder angelegt.".to_owned()]);
        return;
    }
    let zeilen: Vec<(Vec<String>, bool)> = gruppen
        .into_iter()
        .map(|((typ, hundertstel, l), n)| {
            let durchmesser = super::stahl::durchmesser(hundertstel as f64 / 100., stil.zahlen);
            (vec![typ, durchmesser.trim_start_matches("Ø ").to_owned(), klartext(l, stil), n.to_string()], false)
        })
        .collect();
    tabelle(d, ort, "Verbindungsmittel", &spalten, &zeilen);
}
