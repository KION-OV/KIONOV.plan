//! Arbeitsbereich „Schornstein“: Übersicht, Masken und Klicks im Grundriss.
use super::stand::Zugstand;
use super::*;
use crate::app::Plan;
use crate::erschliessung::ansicht::Form;
use crate::werkbereich::maske::zahl;
use crate::werkbereich::{Befund, Bericht, Editor, Eintrag, Fach, Maske, Stufe};

/// Marke für den gemeinsamen Arbeitsbereich.
pub(crate) struct Bereich;

const VORSCHLAG: &str = "Startwerte sind Vorschläge zum Weiterarbeiten, keine Normwerte. Ein Klick im Grundriss setzt die Mitte.";
const SEITEN: [&str; 4] = ["Unten im Plan", "Rechts im Plan", "Oben im Plan", "Links im Plan"];

impl Fach for Bereich {
    type Auftrag = Vorgang;
    const ID: &'static str = "arbeitsbereich.schornstein";
    const TITEL: &'static str = "Schornstein";
    const HINWEIS: &'static str = "Abstände zu Holz sind Angaben mit Quelle. Kein Nachweis der Abgasanlage.";

    fn leer(b: &Book) -> bool {
        b.schornsteine.is_empty()
    }
    fn bericht(d: &Doc, b: &Book) -> Bericht<Vorgang> {
        match auswerten(d, b) {
            Ok(s) => bericht(&s, b),
            Err(e) => Bericht {
                befunde: vec![Befund::neu(
                    Stufe::Fehler,
                    "Schornstein",
                    e.trim_end_matches('.'),
                    "Der Zug führt durch die Geschosse des Gebäudes.",
                )],
                ..Bericht::default()
            },
        }
    }
    fn lesen(m: &Maske, _: &Doc, _: &Book) -> R<Vorgang> {
        lesen(m)
    }
    fn anwenden(a: &Vorgang, d: &Doc, b: &Book) -> R<(Book, String)> {
        a.anwenden(d, b)
    }
    fn formen(d: &Doc, b: &Book, ebene: usize) -> Vec<Form> {
        auswerten(d, b).map_or(Vec::new(), |s| ansicht::formen(&s, ebene))
    }
    fn klick(m: &mut Maske, _: &Doc, _: &Book, ebene: usize, p: Pt) {
        m.ort(p);
        // Eine neue Feuerstätte steht auf dem gezeigten Geschoss.
        if m.art == "feuerstaette" && m.bauteil.is_none() {
            m.setzen("ebene", ebene.to_string());
        }
    }
    fn editor(p: &mut Plan) -> &mut Editor<Self> {
        &mut p.schornstein
    }
    fn editor_ref(p: &Plan) -> &Editor<Self> {
        &p.schornstein
    }
}

fn geschosse(b: &Book) -> Vec<(String, String)> {
    let n = b.house.as_ref().map_or(0, |h| h.levels.len());
    (0..n).map(|i| (i.to_string(), b.level_label(i, 0, true))).collect()
}
fn mit_leer(leer: &str, liste: Vec<(String, String)>) -> Vec<(String, String)> {
    std::iter::once((String::new(), leer.to_owned())).chain(liste).collect()
}

/// Startwerte eines neuen Zugs.
fn vorschlag() -> Zug {
    let schale = |art, dicke| Schale { art, dicke, baustoff: None };
    Zug {
        name: String::new(),
        von: 0,
        fuss: 0.,
        ort: Pt::default(),
        drehung: 0.,
        breite: 0.2,
        tiefe: 0.2,
        rund: false,
        schalen: vec![
            schale(Schalenart::Innenrohr, 0.02),
            schale(Schalenart::Daemmung, 0.04),
            schale(Schalenart::Mantel, 0.06),
        ],
        fuge: 0.02,
        abstand: None,
        ueber_dach: 1.,
        reinigung: Vec::new(),
        kamin: None,
    }
}
/// `ort` fehlt bei einem neuen Zug, bis er gesetzt ist.
fn zugmaske(id: Option<u32>, z: &Zug, ort: Option<Pt>, b: &Book) -> Maske {
    let titel = id.map_or("Neuer Schornstein".to_owned(), |id| z.titel(id));
    let mut m = Maske::neu("zug", titel, VORSCHLAG)
        .text("name", "Name, wahlweise", &z.name)
        .abschnitt("Lage")
        .zahl("x", "Mitte x in m", ort.map(|p| p.x))
        .zahl("y", "Mitte y in m", ort.map(|p| p.y))
        .zahl("drehung", "Drehung in Grad", Some(z.drehung))
        .wahl("von", "Steht im Geschoss", geschosse(b), &z.von.to_string())
        .zahl("fuss", "Fuß über dem Fußboden in m", Some(z.fuss))
        .zahl("ueber_dach", "Oberkante über der Dachfläche in m", Some(z.ueber_dach))
        .abschnitt("Lichter Querschnitt")
        .schalter("rund", "Rund", z.rund)
        .zahl("breite", "Breite oder Durchmesser in cm", Some(z.breite * 100.))
        .zahl("tiefe", "Tiefe in cm", Some(z.tiefe * 100.))
        .wenn(1, "rund", &[""])
        .abschnitt("Schalen von innen nach außen");
    let arten: Vec<_> = Schalenart::ALLE.iter().map(|a| (a.kurz().to_owned(), a.titel().to_owned())).collect();
    for i in 0..(z.schalen.len() + 1).clamp(4, 8) {
        let s = z.schalen.get(i);
        let art = format!("schale{i}");
        m = m
            .wahl(&art, &format!("Schale {}", i + 1), mit_leer("Keine", arten.clone()), s.map_or("", |s| s.art.kurz()))
            .zahl(&format!("{art}_dicke"), "Dicke in mm", s.map(|s| s.dicke * 1000.))
            .wahltext(&format!("{art}_stoff"), "Baustoff", s.and_then(|s| s.baustoff.as_ref()))
            .wenn(2, &art, &Schalenart::ALLE.iter().map(|a| a.kurz()).collect::<Vec<_>>());
    }
    m = m
        .abschnitt("Abstände")
        .zahl("fuge", "Spalt zu Decken aus Beton in cm", Some(z.fuge * 100.))
        .belegt("abstand", "Abstand zu Holz in m", z.abstand.as_ref())
        .abschnitt("Reinigungsöffnungen");
    let ebenen = geschosse(b);
    let werte: Vec<&str> = ebenen.iter().map(|e| e.0.as_str()).collect();
    for i in 0..(z.reinigung.len() + 1).clamp(2, 8) {
        let r = z.reinigung.get(i);
        let k = format!("rein{i}");
        let seiten = SEITEN.iter().enumerate().map(|(i, s)| (i.to_string(), (*s).to_owned())).collect();
        m = m
            .wahl(&k, &format!("Öffnung {}", i + 1), mit_leer("Keine", ebenen.clone()), &r.map_or(String::new(), |r| r.ebene.to_string()))
            .zahl(&format!("{k}_hoehe"), "Unterkante über dem Fußboden in m", r.map(|r| r.hoehe))
            .zahl(&format!("{k}_breite"), "Breite in cm", r.map(|r| r.breite * 100.))
            .zahl(&format!("{k}_hoch"), "Höhe in cm", r.map(|r| r.hoch * 100.))
            .wahl(&format!("{k}_seite"), "Seite ohne Drehung", seiten, &r.map_or(0, |r| r.seite).to_string())
            .wenn(4, &k, &werte);
    }
    match id {
        Some(id) => m.fuer(zugkennung(id)),
        None => m,
    }
}
fn ofenmaske(f: Option<(u32, &Feuerstaette)>, b: &Book) -> Maske {
    let start = Feuerstaette {
        name: String::new(),
        art: Ofenart::Ofen,
        ebene: b.index(),
        ort: Pt::default(),
        drehung: 0.,
        breite: 0.5,
        tiefe: 0.45,
        hoehe: 1.1,
        baustoff: None,
        anschluss: None,
    };
    let (id, x) = f.map_or((None, &start), |(id, x)| (Some(id), x));
    let zuege: Vec<_> = b.schornsteine.zuege.iter().map(|(id, z)| (id.to_string(), z.titel(*id))).collect();
    // Bei nur einem Zug ist er vorgewählt.
    let zug = match (&x.anschluss, id, zuege.as_slice()) {
        (Some(a), ..) => a.zug.to_string(),
        (None, None, [z]) => z.0.clone(),
        _ => String::new(),
    };
    let werte: Vec<String> = zuege.iter().map(|z| z.0.clone()).collect();
    let werte: Vec<&str> = werte.iter().map(String::as_str).collect();
    let a = x.anschluss.as_ref();
    let m = Maske::neu("feuerstaette", id.map_or("Neue Feuerstätte".to_owned(), |id| x.titel(id)), VORSCHLAG)
        .text("name", "Name, wahlweise", &x.name)
        .wahl("art", "Art", Ofenart::ALLE.iter().map(|a| (a.kurz().to_owned(), a.titel().to_owned())).collect(), x.art.kurz())
        .wahl("ebene", "Geschoss", geschosse(b), &x.ebene.to_string())
        .zahl("x", "Mitte x in m", id.map(|_| x.ort.x))
        .zahl("y", "Mitte y in m", id.map(|_| x.ort.y))
        .zahl("drehung", "Drehung in Grad", Some(x.drehung))
        .abschnitt("Maße")
        .zahl("breite", "Breite in cm", Some(x.breite * 100.))
        .zahl("tiefe", "Tiefe in cm", Some(x.tiefe * 100.))
        .zahl("hoehe", "Höhe in cm", Some(x.hoehe * 100.))
        .wahltext("baustoff", "Baustoff", x.baustoff.as_ref())
        .abschnitt("Anschluss")
        .wahl("zug", "Schornstein", mit_leer("Noch offen", zuege), &zug)
        .zahl("anschluss_hoehe", "Rohrachse am Zug über dem Fußboden in m", a.map(|a| a.hoehe))
        .zahl("durchmesser", "Durchmesser des Rauchrohrs in mm", a.map(|a| a.durchmesser * 1000.))
        .wenn(2, "zug", &werte);
    match id {
        Some(id) => m.fuer(ofenkennung(id)),
        None => m,
    }
}

/// Angaben der Maske als Auftrag.
fn lesen(m: &Maske) -> R<Vorgang> {
    let cm = |key: &str| m.z(key).map(|v| v / 100.);
    let mm = |key: &str| m.z(key).map(|v| v / 1000.);
    let name = m.roh("name").to_owned();
    match m.art {
        "zug" => {
            let rund = m.an("rund");
            let mut schalen = Vec::new();
            for k in (0..8).map(|i| format!("schale{i}")) {
                let Some(art) = Schalenart::aus(m.roh(&k)) else { continue };
                schalen.push(Schale { art, dicke: mm(&format!("{k}_dicke"))?, baustoff: m.to(&format!("{k}_stoff")) });
            }
            let mut reinigung = Vec::new();
            for k in (0..8).map(|i| format!("rein{i}")).filter(|k| m.an(k)) {
                reinigung.push(Reinigung {
                    ebene: m.n(&k)?,
                    hoehe: m.z(&format!("{k}_hoehe"))?,
                    breite: cm(&format!("{k}_breite"))?,
                    hoch: cm(&format!("{k}_hoch"))?,
                    seite: m.n(&format!("{k}_seite"))?,
                });
            }
            let breite = cm("breite")?;
            let angabe = Zug {
                name,
                von: m.n("von")?,
                fuss: m.z("fuss")?,
                ort: m.ort_lesen()?,
                drehung: m.z("drehung")?,
                breite,
                tiefe: if rund { breite } else { cm("tiefe")? },
                rund,
                schalen,
                fuge: cm("fuge")?,
                abstand: m.belegt_lesen("abstand")?,
                ueber_dach: m.z("ueber_dach")?,
                reinigung,
                kamin: None,
            };
            Ok(Vorgang::Zug { bauteil: m.bauteil.clone(), angabe })
        }
        "feuerstaette" => {
            let anschluss = if m.an("zug") {
                Some(Anschluss {
                    zug: m.n("zug")? as u32,
                    hoehe: m.z("anschluss_hoehe")?,
                    durchmesser: mm("durchmesser")?,
                })
            } else {
                None
            };
            let angabe = Feuerstaette {
                name,
                art: Ofenart::aus(m.roh("art")).ok_or("Die Art der Feuerstätte wählen.")?,
                ebene: m.n("ebene")?,
                ort: m.ort_lesen()?,
                drehung: m.z("drehung")?,
                breite: cm("breite")?,
                tiefe: cm("tiefe")?,
                hoehe: cm("hoehe")?,
                baustoff: m.to("baustoff"),
                anschluss,
            };
            Ok(Vorgang::Feuerstaette { bauteil: m.bauteil.clone(), angabe })
        }
        _ => Err("Diese Maske gehört nicht zum Schornstein.".into()),
    }
}

fn zugwerte(s: &Stand, z: &Zugstand, b: &Book) -> Vec<String> {
    let a = &z.angabe;
    let cm = |v: f64| zahl(v * 100., 1);
    let kreuz = |b: f64, t: f64| if a.rund { format!("d {} cm", cm(b)) } else { format!("{} × {} cm", cm(b), cm(t)) };
    let (breite, tiefe) = a.aussen();
    let mut out = vec![
        format!("Zuglänge {} m · von {} bis {} m", zahl(z.laenge(), 3), zahl(z.unten, 3), zahl(z.oben, 3)),
        format!("Licht {} · außen {} · {} m³", kreuz(a.breite, a.tiefe), kreuz(breite, tiefe), zahl(z.volumen(), 3)),
    ];
    let schale = |x: &Schale| format!("{} {} mm", x.art.titel(), zahl(x.dicke * 1000., 0));
    out.push(a.schalen.iter().map(schale).collect::<Vec<_>>().join(" · "));
    if let (Some(d), Some(f)) = (&z.dach, z.ueber_first()) {
        let lage = if f < 0. { "unter" } else { "über" };
        let first = zahl(f.abs(), 2);
        out.push(format!("{} m über der Dachfläche von {} · {first} m {lage} dem höchsten Punkt", zahl(a.ueber_dach, 2), d.name));
    }
    for d in &z.decken {
        let ort = if d.ebene < s.fussboden.len() {
            format!("Decke unter {}", b.level_label(d.ebene, 0, false))
        } else {
            "Dachplatte".into()
        };
        out.push(format!("Öffnung {ort}: {} m²", zahl(d.flaeche, 4)));
    }
    for d in z.daecher.iter().filter(|d| d.gruende.is_empty()) {
        out.push(format!("Öffnung {}: {} m² in der Dachebene", d.dach, zahl(d.flaeche, 4)));
    }
    if z.dach.is_some() || z.decken.iter().any(|d| d.holz) {
        out.push(match &a.abstand {
            Some(x) => format!("Abstand zu Holz {} cm · Quelle: {}", cm(x.meter), x.beleg.text()),
            None => "Abstand zu Holz offen".into(),
        });
    }
    for r in &a.reinigung {
        let masse = format!("{} × {} cm", cm(r.breite), cm(r.hoch));
        out.push(format!("Reinigungsöffnung {}: {masse}, {} m über dem Fußboden", b.level_label(r.ebene, 0, false), zahl(r.hoehe, 2)));
    }
    if let Some(k) = &a.kamin {
        out.push(format!("Führt die Dachdurchdringung „{}“", k.name.trim()));
    }
    out
}

/// Übersicht mit Kennzahlen, Bauteilen und offenen Punkten.
fn bericht(s: &Stand, b: &Book) -> Bericht<Vorgang> {
    let mut out = Bericht { befunde: s.befunde.clone(), ..Bericht::default() };
    if !s.zuege.is_empty() {
        let laenge: f64 = s.zuege.iter().map(Zugstand::laenge).sum();
        out.kopf.push(match s.zuege.len() {
            1 => "1 Zug".into(),
            n => format!("{n} Züge"),
        });
        out.kopf.push(format!("Zuglänge {} m", zahl(laenge, 3)));
    }
    let mut neu = |kennung: String, titel: String, werte: Vec<String>, aendern: Maske| {
        let entfernen = Some(Vorgang::Entfernen { bauteil: kennung.clone() });
        out.bauteile.push(Eintrag { kennung, titel, werte, aendern: Some(aendern), entfernen });
    };
    for z in &s.zuege {
        let a = &z.angabe;
        neu(zugkennung(z.id), a.titel(z.id), zugwerte(s, z, b), zugmaske(Some(z.id), a, Some(a.ort), b));
    }
    for f in &s.oefen {
        let a = &f.angabe;
        let mut werte = vec![format!(
            "{} · {} × {} × {} cm",
            b.level_label(a.ebene, 0, false),
            zahl(a.breite * 100., 1),
            zahl(a.tiefe * 100., 1),
            zahl(a.hoehe * 100., 1)
        )];
        werte.push(match (&a.anschluss, &f.rohr) {
            (Some(x), Some(r)) => format!(
                "Rauchrohr {} m an {} · d {} mm, {} m über dem Fußboden",
                zahl(r.laenge(), 2),
                zugkennung(x.zug),
                zahl(x.durchmesser * 1000., 0),
                zahl(x.hoehe, 2)
            ),
            (Some(x), None) => format!("Anschluss an {} nicht möglich", zugkennung(x.zug)),
            _ => "Anschluss offen".into(),
        });
        neu(ofenkennung(f.id), a.titel(f.id), werte, ofenmaske(Some((f.id, a)), b));
    }
    out.neu.push(("Neuer Schornstein …", zugmaske(None, &vorschlag(), None, b)));
    out.neu.push(("Neue Feuerstätte …", ofenmaske(None, b)));
    // Ein Kamin am Dach ohne Zug darunter lässt sich bis zum Fuß verlängern.
    if let Some(k) = b.dacheinbauten.liste.iter().find(|e| e.art == Einbauart::Kamin) {
        let mut z = vorschlag();
        z.name = k.name.chars().take(60).collect();
        z.ueber_dach = k.hoehe;
        out.neu.push(("Zug zum Kamin am Dach …", zugmaske(None, &z, Some(k.ort), b)));
    }
    out
}
