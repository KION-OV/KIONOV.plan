//! Mengen der Fassaden: Anzahl und Maße der Zuschnitte und Profile je Geschoss
//! sowie die Kennwerte für das Fenster.
use super::ansicht::{alle, komma};
use super::raster::{Form, Lage, Stueck};
use super::staebe::{Rolle, Stab};
use super::*;
use crate::detail::Book;
use crate::kern::Doc;

/// Gleiche Stücke oder Profile eines Geschosses.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub ebene: usize,
    pub fassade: String,
    pub teil: String,
    /// Maße in Millimetern.
    pub mass: String,
    pub anzahl: usize,
    pub flaeche: Option<f64>,
    pub laenge: Option<f64>,
    pub hinweis: String,
}

fn zehntel(v: f64) -> i64 {
    (v * 10_000.).round() as i64
}
fn mm(z: i64) -> String {
    let t = komma(z as f64 / 10., 1);
    t.strip_suffix(",0").map(str::to_owned).unwrap_or(t)
}

/// Stückliste einer Fassade, auf 0,1 mm zusammengefasst.
pub(crate) fn stueckliste(f: &Fassade, l: &Lage) -> Vec<Zeile> {
    let titel = format!("{} · {}", f.name(), f.typ.titel());
    let mut platten: BTreeMap<(usize, Form, i64, i64, i64), (usize, f64)> = BTreeMap::new();
    for s in &l.stuecke {
        let [b, h] = s.mass();
        // Zuschnitte mit gleichem Rechteck und anderer Fläche getrennt führen.
        let q = (s.inhalt * 10_000.).round() as i64;
        let e = platten.entry((s.ebene, s.form, zehntel(b), zehntel(h), q)).or_default();
        e.0 += 1;
        e.1 += s.inhalt;
    }
    let mut profile: BTreeMap<(usize, Rolle, i64), (usize, f64)> = BTreeMap::new();
    for s in &l.staebe {
        let e = profile.entry((s.ebene, s.rolle, zehntel(s.laenge()))).or_default();
        e.0 += 1;
        e.1 += s.laenge();
    }
    let art = f.typ.stoff.label();
    let mut out: Vec<Zeile> = platten
        .into_iter()
        .map(|((ebene, form, b, h, _), (anzahl, flaeche))| Zeile {
            ebene,
            fassade: titel.clone(),
            teil: format!(
                "{art} · {}",
                if f.typ.aufbau.pfosten_riegel() && form == Form::Ganz { "Regelfeld" } else { form.label() }
            ),
            mass: format!("{} × {}", mm(b), mm(h)),
            anzahl,
            flaeche: Some(flaeche),
            laenge: None,
            hinweis: if matches!(form, Form::Ausgeklinkt | Form::Schraeg) {
                "Umschließendes Rechteck, Fläche netto".into()
            } else {
                String::new()
            },
        })
        .collect();
    out.extend(profile.into_iter().map(|((ebene, rolle, l), (anzahl, laenge))| Zeile {
        ebene,
        fassade: titel.clone(),
        teil: rolle.label().into(),
        mass: mm(l),
        anzahl,
        flaeche: None,
        laenge: Some(laenge),
        hinweis: String::new(),
    }));
    out.sort_by_key(|z| z.ebene);
    if let Some(z) = out.first_mut() {
        z.hinweis = l
            .lauf
            .hinweise
            .iter()
            .cloned()
            .chain((!z.hinweis.is_empty()).then(|| z.hinweis.clone()))
            .collect::<Vec<_>>()
            .join(" ");
    }
    out
}

/// KOS-02 · Bekleidung und Profile einer Fassade in einem Geschoss.
pub(crate) struct Fassadenmenge {
    pub id: u32,
    pub wand: u32,
    pub ebene: usize,
    pub titel: String,
    pub stoff: &'static str,
    pub dicke: f64,
    pub pfosten_riegel: bool,
    /// Fläche in m² ohne Ausschnitte und Länge aller Profile in m. Der
    /// Fehlertext steht, wenn sich die Fassade nicht auswerten lässt.
    pub werte: Result<(f64, f64), String>,
}
pub(crate) fn je_geschoss(doc: &Doc, book: &Book) -> Vec<Fassadenmenge> {
    let mut out = Vec::new();
    for (f, l) in alle(doc, book) {
        let zeile = |ebene, werte| Fassadenmenge {
            id: f.id,
            wand: f.wand,
            ebene,
            titel: format!("{} · {}", f.name(), f.typ.titel()),
            stoff: f.typ.stoff.label(),
            dicke: f.typ.dicke,
            pfosten_riegel: f.typ.aufbau.pfosten_riegel(),
            werte,
        };
        match &*l {
            Ok(l) => {
                let mut je: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
                for s in &l.stuecke {
                    je.entry(s.ebene).or_default().0 += s.inhalt;
                }
                for s in &l.staebe {
                    je.entry(s.ebene).or_default().1 += s.laenge();
                }
                out.extend(je.into_iter().map(|(ebene, w)| zeile(ebene, Ok(w))));
            }
            Err(e) => out.push(zeile(book.level(f.wand), Err(e.clone()))),
        }
    }
    out
}

pub(crate) fn mengenzeilen(doc: &Doc, book: &Book) -> Vec<Zeile> {
    alle(doc, book)
        .into_iter()
        .flat_map(|(f, l)| match &*l {
            Ok(l) => stueckliste(f, l),
            Err(e) => vec![Zeile {
                ebene: book.level(f.wand),
                fassade: format!("{} · {}", f.name(), f.typ.titel()),
                teil: "ohne Auswertung".into(),
                mass: String::new(),
                anzahl: 0,
                flaeche: None,
                laenge: None,
                hinweis: e.clone(),
            }],
        })
        .collect()
}

pub(crate) fn tabelle(doc: &Doc, book: &Book, m: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    if book.fassaden.is_empty() {
        return None;
    }
    let zahl = |v: Option<f64>| {
        let Some(v) = v else { return "–".to_owned() };
        if m.lang == 2 {
            format!("{v:.2}")
        } else {
            komma(v, 2)
        }
    };
    let rows = mengenzeilen(doc, book)
        .into_iter()
        .map(|z| {
            vec![
                book.level_label(z.ebene, m.lang, false),
                z.fassade,
                z.teil,
                if m.lang == 2 { z.mass.replace(',', ".") } else { z.mass },
                z.anzahl.to_string(),
                zahl(z.flaeche),
                zahl(z.laenge),
                z.hinweis,
            ]
        })
        .collect();
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(crate::mengen::Table {
        title: s("Fassaden", "Facciate", "Facades", "Façades"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Fassade", "Facciata", "Facade", "Façade"),
            s("Teil", "Elemento", "Part", "Élément"),
            s("Maß mm", "Misura mm", "Size mm", "Dimension mm"),
            s("Anzahl", "Quantità", "Count", "Nombre"),
            s("Fläche m²", "Superficie m²", "Area m²", "Surface m²"),
            s("Länge m", "Lunghezza m", "Length m", "Longueur m"),
            s("Hinweis", "Nota", "Note", "Remarque"),
        ],
        rows,
        info: s(
            "Zuschnitte aus dem aktuellen Raster ohne Verschnitt. Fläche ohne Fugen und Öffnungen. Profile sind je Geschoss gestoßen und nicht bemessen.",
            "Tagli dalla griglia attuale senza sfrido. Superficie senza fughe e aperture. Profili interrotti a ogni piano e non dimensionati.",
            "Cut sizes from the current grid without waste. Area excludes joints and openings. Profiles are spliced at each level and not structurally designed.",
            "Découpes selon la trame actuelle, sans chutes. Surface hors joints et ouvertures. Profilés aboutés à chaque niveau et non dimensionnés.",
        ),
    })
}

/// Kurze Auswertung für das Fenster.
pub(crate) fn kurz(l: &Lage) -> Vec<String> {
    let teile = [Form::Ganz, Form::Passstueck, Form::Ausgeklinkt, Form::Schraeg]
        .into_iter()
        .map(|f| (l.anzahl(f), f.label()))
        .filter(|(n, _)| *n > 0)
        .map(|(n, t)| format!("{n} × {t}"))
        .collect::<Vec<_>>()
        .join(", ");
    let mass = |x: &[f64; 2]| zehntel(x[1] - x[0]);
    let hoch = l.lauf.felder.iter().map(|f| f.oben).fold(f64::MIN, f64::max) - l.lauf.felder[0].unten;
    let mut out = vec![
        format!(
            "Feld {} × {} m, {} Spalten, {} Reihen",
            komma(l.lauf.laenge(), 3),
            komma(hoch, 3),
            l.spalten.len(),
            l.reihen.len()
        ),
        format!("{} Stück, {} m²: {teile}", l.stuecke.len(), komma(l.flaeche(), 2)),
    ];
    if let Some(s) = l.spalten.iter().max_by_key(|x| mass(*x)) {
        let r = l.reihen.iter().map(|r| mass(&r.z)).max().unwrap_or(0);
        out.push(format!("Größtes Regelfeld {} × {} mm", mm(mass(s)), mm(r)));
    }
    if !l.staebe.is_empty() {
        out.push(format!("{} Profile, zusammen {} m", l.staebe.len(), komma(l.staebe.iter().map(Stab::laenge).sum::<f64>(), 2)));
    }
    out
}

fn kante(s: &Stueck) -> f64 {
    let [b, h] = s.mass();
    b.min(h)
}

/// Zuschnitt mit der kürzesten Kante, für den Hinweis auf schmale Reste.
pub(crate) fn schmalstes(l: &Lage) -> Option<(&Stueck, f64)> {
    l.stuecke.iter().map(|s| (s, kante(s))).min_by(|a, b| a.1.total_cmp(&b.1))
}
