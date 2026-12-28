//! Mengen, Stückliste und Mengenpositionen von Hallen und Tiefgaragen. Alle
//! Werte folgen aus der Plattenteilung und dem Tragwerk. Offene Angaben stehen
//! als „offen“ in der Tabelle, nie als 0.
use super::huelle::{Form, Stoffmenge, Stueck};
use super::*;
use crate::ausgabe::Meta;
use crate::mengen::Table;

/// Menge eines Bauteils, an die später ein Preis anschließen kann. Die
/// Kennung bleibt gleich, solange es das Bauteil gibt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Position {
    /// Etwa „HA-01/dach/flaeche“.
    pub kennung: String,
    pub bauteil: Bauteil,
    pub titel: String,
    /// Schlüssel der Bauteilbibliothek, leer ohne eigenen Baustoff.
    pub stoff: String,
    pub einheit: &'static str,
    /// `None`, solange eine Angabe fehlt.
    pub menge: Option<f64>,
}

/// Summe, solange jeder Teil bekannt ist.
fn masse(s: &[Stoffmenge]) -> Option<f64> {
    s.iter().map(|x| x.masse).sum()
}
fn betonvolumen(a: &Aufbau, s: &[Stoffmenge]) -> Option<Option<f64>> {
    a.beton().then(|| s.iter().map(|x| x.volumen).sum())
}

/// Alle Mengen je Bauteil. Stützen und Binder führt das Tragwerk mit eigenen
/// Kennungen, sie kommen hier nicht noch einmal vor.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn positionen(book: &Book) -> Vec<Position> {
    let mut out = Vec::new();
    for h in book.hallenbau.hallen.values() {
        let Ok(flaechen) = huelle::flaechen(&h.angabe) else { continue };
        for dach in [false, true] {
            let teile: Vec<&Bauflaeche> = flaechen.iter().filter(|f| f.dach() == dach).collect();
            let Some(erste) = teile.first() else { continue };
            let aufbau = &erste.huelle.aufbau;
            let (kurz, wo) = if dach { ("dach", "Dach") } else { ("wand", "Wand") };
            let mut neu = |was: &str, titel: String, stoff: &str, einheit, menge| {
                out.push(Position {
                    kennung: format!("{}/{kurz}/{was}", h.bauteil().kennung()),
                    bauteil: h.bauteil(),
                    titel: format!("{wo} · {titel}"),
                    stoff: stoff.into(),
                    einheit,
                    menge,
                });
            };
            let summe = |f: &dyn Fn(&Bauflaeche) -> f64| teile.iter().map(|t| f(t)).sum::<f64>();
            let hauptstoff = aufbau.stoffe(0., 0.).first().map_or(String::new(), |s| s.stoff.clone());
            neu("flaeche", aufbau.name().into(), &hauptstoff, "m²", Some(summe(&|t| t.flaeche())));
            neu("stueck", format!("{} liefern", aufbau.name()), &hauptstoff, "Stück", Some(summe(&|t| t.stuecke.len() as f64)));
            neu("laengsfugen", "Längsfugen".into(), "", "m", Some(summe(&|t| t.laengsfugen)));
            neu("stoesse", "Stöße".into(), "", "m", Some(summe(&|t| t.stoesse)));
            for s in aufbau.stoffe(summe(&|t| t.flaeche()), summe(&|t| t.ueberdeckt())) {
                let (einheit, menge) = if s.stoff == "B" { ("m³", s.volumen) } else { ("t", s.masse) };
                let was = format!("stoff-{}", s.stoff);
                neu(&was, stoffname(&s.stoff), &s.stoff, einheit, menge);
            }
        }
    }
    for g in book.hallenbau.garagen.values() {
        let a = &g.angabe;
        let k = g.bauteil().kennung();
        let mut neu = |was: &str, titel: &str, einheit, menge| {
            out.push(Position {
                kennung: format!("{k}/{was}"),
                bauteil: g.bauteil(),
                titel: titel.into(),
                stoff: String::new(),
                einheit,
                menge: Some(menge),
            });
        };
        let p = a.plaetze();
        neu("stellplaetze", "Stellplätze", "Stück", p.len() as f64);
        neu("stellplatzflaeche", "Fläche der Stellplätze", "m²", p.iter().map(|p| p.feld.flaeche()).sum());
        neu("fahrgassen", "Fläche der Fahrgassen", "m²", a.gassen.iter().map(|g| g.feld().flaeche()).sum());
    }
    out
}

/// Zeile der Stückliste.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Teil {
    pub bauteil: Bauteil,
    pub art: Art,
    /// Aufbau oder Querschnitt.
    pub aufbau: String,
    /// Lieferlänge einschließlich Überdeckung.
    pub laenge: f64,
    /// Breite der Platte, bei Stützen und Bindern nicht belegt.
    pub breite: Option<f64>,
    pub stueck: usize,
    pub flaeche: Option<f64>,
    /// Nur bei Beton. `Some(None)` steht für eine offene Angabe.
    pub volumen: Option<Option<f64>>,
    pub masse: Option<f64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Art {
    Stuetze,
    Giebelstuetze,
    Binder,
    Wand(Form),
    Dach(Form),
}

fn plusse(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    a.zip(b).map(|(a, b)| a + b)
}

/// Stückliste der Halle oder Tiefgarage. Gleiche Teile stehen in einer Zeile.
pub(crate) fn stueckliste(book: &Book, b: Bauteil) -> Vec<Teil> {
    let mut out: Vec<Teil> = Vec::new();
    let mut dazu = |t: Teil| {
        let gleich = |x: &&mut Teil| {
            let breite = match (x.breite, t.breite) {
                (Some(a), Some(b)) => (a - b).abs() < 5e-4,
                (a, b) => a == b,
            };
            // Teile mit Ausschnitt bleiben einzeln, ihre Form unterscheidet sich.
            x.art == t.art
                && x.aufbau == t.aufbau
                && (x.laenge - t.laenge).abs() < 5e-4
                && breite
                && !matches!(t.art, Art::Wand(Form::Ausschnitt) | Art::Dach(Form::Ausschnitt))
        };
        match out.iter_mut().find(gleich) {
            Some(x) => {
                x.stueck += t.stueck;
                x.flaeche = plusse(x.flaeche, t.flaeche);
                x.volumen = x.volumen.zip(t.volumen).map(|(a, b)| plusse(a, b));
                x.masse = plusse(x.masse, t.masse);
            }
            None => out.push(t),
        }
    };
    let h = Hoehen::aus(book);
    let teile = match b {
        Bauteil::Halle(id) => book.hallenbau.hallen.get(&id).map(|x| &x.teile),
        Bauteil::Garage(id) => book.hallenbau.garagen.get(&id).map(|x| &x.teile),
    };
    for (stelle, id) in teile.into_iter().flatten() {
        let t = &book.tragwerk;
        let binder = t.traeger.get(id).filter(|_| stelle.starts_with('B'));
        let stuetze = t.stuetzen.get(id).filter(|_| !stelle.starts_with('B'));
        let (q, stoff, laenge, volumen, art) = if let Some(x) = binder {
            (&x.querschnitt, &x.stoff, x.laenge(), x.volumen(), Art::Binder)
        } else if let Some(x) = stuetze {
            let art = if stelle.starts_with('G') { Art::Giebelstuetze } else { Art::Stuetze };
            (&x.querschnitt, &x.stoff, x.laenge(&h), x.volumen(&h), art)
        } else {
            continue;
        };
        dazu(Teil {
            bauteil: b,
            art,
            aufbau: format!("{} · {}", q.text(), stoffname(stoff)),
            laenge,
            breite: None,
            stueck: 1,
            flaeche: None,
            volumen: (stoff == "B").then_some(Some(volumen)),
            masse: crate::stuetze::stoff(stoff).map(|s| s.rho * volumen / 1000.),
        });
    }
    if let Bauteil::Halle(id) = b {
        let flaechen = book.hallenbau.hallen.get(&id).and_then(|x| huelle::flaechen(&x.angabe).ok());
        for f in flaechen.iter().flat_map(|f| f.iter()) {
            for s in &f.stuecke {
                dazu(plattenteil(b, f, s));
            }
        }
    }
    let ordnung = |t: &Teil| (t.art, -(t.laenge * 1e3).round() as i64, -(t.breite.unwrap_or(0.) * 1e3).round() as i64);
    out.sort_by_key(ordnung);
    out
}
fn plattenteil(b: Bauteil, f: &Bauflaeche, s: &Stueck) -> Teil {
    let a = &f.huelle.aufbau;
    let stoffe = a.stoffe(s.flaeche, s.ueberdeckt);
    // Am Stoß kommt die Überdeckung zur sichtbaren Länge dazu.
    let laenge = s.laenge + if s.ueberdeckt > 0. { a.ueberdeckung() } else { 0. };
    Teil {
        bauteil: b,
        art: if f.dach() { Art::Dach(s.form) } else { Art::Wand(s.form) },
        aufbau: aufbau_text(a),
        laenge,
        breite: Some(s.breite),
        stueck: 1,
        flaeche: Some(s.flaeche + s.ueberdeckt),
        volumen: betonvolumen(a, &stoffe),
        masse: masse(&stoffe),
    }
}
pub(super) fn aufbau_text(a: &Aufbau) -> String {
    let mm = |v: f64| zahl(v, 2).trim_end_matches('0').trim_end_matches(',').to_owned();
    let cm = |v: f64| mm(v * 100.);
    match a {
        Aufbau::Sandwich { dicke, blech_aussen_mm, blech_innen_mm, kern } => {
            format!("Sandwichpaneel {} cm · {} / {} mm · {}", cm(*dicke), mm(*blech_aussen_mm), mm(*blech_innen_mm), stoffname(kern))
        }
        Aufbau::Trapezblech { profilhoehe, blech_mm, .. } => {
            format!("Trapezblech {} mm · {} mm", mm(*profilhoehe * 1000.), mm(*blech_mm))
        }
        Aufbau::Wandtafel { dicke } => format!("Wandtafel {} cm · Stahlbeton", cm(*dicke)),
        Aufbau::Hohldiele { dicke, .. } => format!("Hohldiele {} cm · Stahlbeton", cm(*dicke)),
    }
}

fn art_name(m: &Meta, a: Art) -> String {
    let form = |f: Form| match f {
        Form::Regel => m.t("Regelplatte", "pannello intero", "standard panel", "panneau courant"),
        Form::Passstueck => m.t("Passstück", "pezzo speciale", "cut panel", "pièce d'ajustement"),
        Form::Ausschnitt => m.t("mit Ausschnitt", "con intaglio", "with cut-out", "avec découpe"),
    };
    match a {
        Art::Stuetze => m.t("Stütze", "Pilastro", "Column", "Poteau").into(),
        Art::Giebelstuetze => m.t("Giebelstütze", "Pilastro di testata", "Gable column", "Poteau de pignon").into(),
        Art::Binder => m.t("Binder", "Capriata", "Rafter", "Poutre de portique").into(),
        Art::Wand(f) => format!("{} · {}", m.t("Wand", "Parete", "Wall", "Mur"), form(f)),
        Art::Dach(f) => format!("{} · {}", m.t("Dach", "Copertura", "Roof", "Toiture"), form(f)),
    }
}
fn flaeche_name(m: &Meta, f: Flaeche) -> &'static str {
    match f {
        Flaeche::Wand(Seite::Laengs1) => m.t("Längswand 1", "Parete lunga 1", "Side wall 1", "Long pan 1"),
        Flaeche::Wand(Seite::Laengs2) => m.t("Längswand 2", "Parete lunga 2", "Side wall 2", "Long pan 2"),
        Flaeche::Wand(Seite::Giebel1) => m.t("Giebel 1", "Testata 1", "Gable 1", "Pignon 1"),
        Flaeche::Wand(Seite::Giebel2) => m.t("Giebel 2", "Testata 2", "Gable 2", "Pignon 2"),
        Flaeche::Dach => m.t("Dach", "Copertura", "Roof", "Toiture"),
    }
}

/// Mengentabelle und Stückliste. Leer ohne Hallen und Tiefgaragen.
pub(crate) fn tabellen(book: &Book, m: &Meta) -> Vec<Table> {
    if book.hallenbau.is_empty() {
        return Vec::new();
    }
    let n = |v: f64, stellen: usize| {
        if m.lang == 2 {
            format!("{v:.stellen$}")
        } else {
            zahl(v, stellen)
        }
    };
    let offen = m.t("offen", "da definire", "open", "à définir");
    let oder = |v: Option<f64>, stellen: usize| v.map_or(offen.to_owned(), |v| n(v, stellen));
    let ort = |i: usize| book.level_label(i, m.lang, false);
    let leer = String::new;
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    let mut rows = Vec::new();
    for h in book.hallenbau.hallen.values() {
        let a = &h.angabe;
        let ebene = ort(a.ebene);
        rows.push(vec![
            ebene.clone(),
            format!("{} {}", m.t("Halle", "Capannone", "Hall", "Halle"), h.titel()),
            format!(
                "{} × {} m · {} {} m",
                n(a.laenge(), 2),
                n(a.breite, 2),
                m.t("Oberkante Binder", "Estradosso capriate", "Top of rafters", "Arase des poutres"),
                n(a.oberkante(), 2)
            ),
            a.achsen.lagen().len().to_string(),
            leer(),
            leer(),
            leer(),
            leer(),
        ]);
        let Ok(flaechen) = huelle::flaechen(a) else { continue };
        for f in flaechen.iter() {
            let stoffe = f.stoffe();
            rows.push(vec![
                ebene.clone(),
                format!("{} {}", flaeche_name(m, f.art), h.bauteil().kennung()),
                aufbau_text(&f.huelle.aufbau),
                f.stuecke.len().to_string(),
                leer(),
                n(f.flaeche(), 2),
                betonvolumen(&f.huelle.aufbau, &stoffe).map_or_else(leer, |v| oder(v, 3)),
                oder(masse(&stoffe), 3),
            ]);
        }
        for dach in [false, true] {
            let teile = || flaechen.iter().filter(|f| f.dach() == dach);
            let wo = if dach { m.t("Dach", "Copertura", "Roof", "Toiture") } else { m.t("Wand", "Parete", "Wall", "Mur") };
            let laengen = [
                (m.t("Längsfugen", "Giunti longitudinali", "Longitudinal joints", "Joints longitudinaux"), teile().map(|f| f.laengsfugen).sum::<f64>()),
                (m.t("Stöße", "Giunti di testa", "End joints", "Joints d'about"), teile().map(|f| f.stoesse).sum()),
            ];
            for (was, l) in laengen.into_iter().filter(|x| x.1 > EPS) {
                rows.push(vec![
                    ebene.clone(),
                    format!("{wo} · {was}"),
                    h.bauteil().kennung(),
                    leer(),
                    n(l, 2),
                    leer(),
                    leer(),
                    leer(),
                ]);
            }
        }
    }
    for g in book.hallenbau.garagen.values() {
        let a = &g.angabe;
        let ebene = ort(a.ebene);
        let hoehe = lichte_hoehe(book, a);
        rows.push(vec![
            ebene.clone(),
            format!("{} {}", m.t("Tiefgarage", "Autorimessa", "Underground car park", "Parking souterrain"), g.titel()),
            format!("{} {} m", m.t("Lichte Höhe", "Altezza libera", "Clear height", "Hauteur libre"), n(hoehe.licht, 2)),
            leer(),
            leer(),
            leer(),
            leer(),
            leer(),
        ]);
        for r in &a.reihen {
            rows.push(vec![
                ebene.clone(),
                format!("{} {}", m.t("Stellplätze", "Posti auto", "Parking spaces", "Places"), g.bauteil().kennung()),
                format!("{} × {} m", n(r.breite, 2), n(r.laenge, 2)),
                r.anzahl.to_string(),
                leer(),
                n(r.anzahl as f64 * r.breite * r.laenge, 2),
                leer(),
                leer(),
            ]);
        }
        for (i, w) in a.gassen.iter().enumerate() {
            rows.push(vec![
                ebene.clone(),
                format!("{} {}", m.t("Fahrgasse", "Corsia", "Driving lane", "Voie de circulation"), i + 1),
                format!("{} {} m", m.t("Breite", "Larghezza", "Width", "Largeur"), n(w.breite, 2)),
                leer(),
                n(w.laenge(), 2),
                n(w.feld().flaeche(), 2),
                leer(),
                leer(),
            ]);
        }
    }
    let mut out = vec![Table {
        title: s("Hallen und Tiefgaragen", "Capannoni e autorimesse", "Halls and underground car parks", "Halles et parkings souterrains"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Bauteil", "Elemento", "Element", "Élément"),
            s("Aufbau · Maße", "Stratigrafia · Misure", "Build-up · Dimensions", "Composition · Dimensions"),
            s("Stück", "Pezzi", "Pieces", "Pièces"),
            s("Länge m", "Lunghezza m", "Length m", "Longueur m"),
            s("Fläche m²", "Superficie m²", "Area m²", "Surface m²"),
            s("Beton m³", "Calcestruzzo m³", "Concrete m³", "Béton m³"),
            s("Masse t", "Massa t", "Mass t", "Masse t"),
        ],
        rows,
        info: s(
            "Sichtbare Plattenfläche ohne Öffnungen und offene Fugen, Dach bis zur Außenkante. Die Masse von Trapezblech enthält die Überdeckung. Bei der Halle zählt „Stück“ die Rahmen. Offene Angaben des Herstellers stehen als „offen“.",
            "Superficie visibile dei pannelli senza aperture e giunti aperti, copertura fino al filo esterno. La massa della lamiera comprende la sovrapposizione. Per il capannone i pezzi sono i telai. I dati mancanti del produttore sono indicati come «da definire».",
            "Visible panel area without openings and open joints, roof up to the outer edge. The mass of profiled sheeting includes overlaps. For the hall, pieces are frames. Missing manufacturer data is shown as open.",
            "Surface visible des panneaux sans ouvertures ni joints ouverts, toiture jusqu'au bord extérieur. La masse des tôles comprend les recouvrements. Pour la halle, les pièces sont les portiques. Les données manquantes du fabricant sont indiquées « à définir ».",
        ),
    }];

    let mut rows = Vec::new();
    for (b, _) in book.hallenbau.liste() {
        for t in stueckliste(book, b) {
            rows.push(vec![
                b.kennung(),
                art_name(m, t.art),
                t.aufbau,
                match t.breite {
                    Some(b) => format!("{} × {}", n(t.laenge, 3), n(b, 3)),
                    None => n(t.laenge, 3),
                },
                t.stueck.to_string(),
                t.flaeche.map_or_else(leer, |v| n(v, 2)),
                t.volumen.map_or_else(leer, |v| oder(v, 3)),
                oder(t.masse, 3),
            ]);
        }
    }
    if !rows.is_empty() {
        out.push(Table {
            title: s("Stückliste Hallen und Tiefgaragen", "Distinta capannoni e autorimesse", "Parts list halls and car parks", "Nomenclature halles et parkings"),
            columns: vec![
                s("Bauteil", "Elemento", "Element", "Élément"),
                s("Teil", "Parte", "Part", "Pièce"),
                s("Aufbau", "Stratigrafia", "Build-up", "Composition"),
                s("Maße m", "Misure m", "Dimensions m", "Dimensions m"),
                s("Stück", "Pezzi", "Pieces", "Pièces"),
                s("Fläche m²", "Superficie m²", "Area m²", "Surface m²"),
                s("Beton m³", "Calcestruzzo m³", "Concrete m³", "Béton m³"),
                s("Masse t", "Massa t", "Mass t", "Masse t"),
            ],
            rows,
            info: s(
                "Lieferlänge × Breite, bei Trapezblech mit Überdeckung am Stoß. Platten mit Ausschnitt stehen einzeln mit ihren Außenmaßen. Stützen und Binder stehen auch in der Tabelle „Stützen und Träger“ und sind dort dieselben Teile.",
                "Lunghezza di fornitura × larghezza, per la lamiera con sovrapposizione. I pannelli con intaglio sono elencati singolarmente con le misure esterne. Pilastri e capriate sono gli stessi elementi della tabella «Pilastri e travi».",
                "Delivery length × width, sheeting including overlap. Panels with cut-outs are listed individually with outer dimensions. Columns and rafters are the same parts as in the table “Columns and beams”.",
                "Longueur de livraison × largeur, tôles avec recouvrement. Les panneaux découpés figurent séparément avec leurs dimensions extérieures. Poteaux et poutres sont les mêmes pièces que dans le tableau « Poteaux et poutres ».",
            ),
        });
    }
    out
}
