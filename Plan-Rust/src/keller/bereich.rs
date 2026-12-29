//! Arbeitsbereich „Keller“: Übersicht, Masken und Klicks im Grundriss.
use super::stand::Erdlage;
use super::*;
use crate::app::Plan;
use crate::erschliessung::ansicht::Form;
use crate::werkbereich::maske::zahl;
use crate::werkbereich::{Befund, Bericht, Editor, Eintrag, Fach, Maske, Stufe};

/// Marke für den gemeinsamen Arbeitsbereich.
pub(crate) struct Bereich;

const VORSCHLAG: &str = "Startwerte sind Vorschläge zum Weiterarbeiten, keine Normwerte.";
const KEINE: &str = "";

fn liste(leer: &str, w: impl Iterator<Item = (&'static str, &'static str)>) -> Vec<(String, String)> {
    let offen = (!leer.is_empty()).then(|| (KEINE.to_owned(), leer.to_owned()));
    offen.into_iter().chain(w.map(|(a, b)| (a.to_owned(), b.to_owned()))).collect()
}

impl Fach for Bereich {
    type Auftrag = Vorgang;
    const ID: &'static str = "arbeitsbereich.keller";
    const TITEL: &'static str = "Keller";
    const HINWEIS: &'static str = "Fehlende Angaben bleiben offen. Keine Freigabe der Abdichtung.";

    fn leer(b: &Book) -> bool {
        b.keller.is_empty()
    }
    fn bericht(d: &Doc, b: &Book) -> Bericht<Vorgang> {
        match auswerten(d, b) {
            Ok(s) => bericht(&s, b),
            Err(e) => Bericht {
                befunde: vec![Befund::neu(
                    Stufe::Fehler,
                    "Keller",
                    e.trim_end_matches('.'),
                    "Der Keller folgt den Außenwänden des untersten Geschosses.",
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
    fn klick(m: &mut Maske, d: &Doc, b: &Book, ebene: usize, p: Pt) {
        if m.hat("fenster") {
            let Ok(s) = auswerten(d, b) else { return };
            let nah = s.oeffnungen.iter().filter(|o| o.ebene == ebene && o.fenster);
            if let Some(o) = nah.min_by(|x, y| x.ort.dist(p).total_cmp(&y.ort.dist(p))) {
                m.setzen("fenster", o.id.to_string());
            }
        } else {
            m.ort(p);
        }
    }
    fn editor(p: &mut Plan) -> &mut Editor<Self> {
        &mut p.keller
    }
    fn editor_ref(p: &Plan) -> &Editor<Self> {
        &p.keller
    }
}

fn abdichtungsmaske(a: Option<&Abdichtung>) -> Maske {
    let art = || liste("Keine", Art::ALLE.iter().map(|a| (a.kurz(), a.titel())));
    let schicht = |s: Option<&Schicht>| (s.map_or(KEINE, |s| s.art.kurz()), s.and_then(|s| s.dicke).map(|d| d * 1000.));
    let (boden, wand) = (schicht(a.and_then(|a| a.boden.as_ref())), schicht(a.and_then(|a| a.wand.as_ref())));
    let schutz = a.and_then(|a| a.schutz.as_ref());
    let eignung = a.and_then(|a| a.eignung.as_ref());
    let mut m = Maske::neu("abdichtung", "Bauwerksabdichtung", "Die Fläche folgt Bodenplatte, Außenwänden und Gelände.")
        .abschnitt("Bodenplatte")
        .wahl("boden", "Abdichtung", art(), boden.0)
        .zahl("boden_dicke", "Dicke in mm", boden.1)
        .wahl("lage", "Lage", liste("", Lage::ALLE.iter().map(|l| (l.kurz(), l.titel()))), a.map_or(Lage::Unter, |a| a.lage).kurz())
        .abschnitt("Erdberührte Wände")
        .wahl("wand", "Abdichtung", art(), wand.0)
        .zahl("wand_dicke", "Dicke in mm", wand.1)
        .belegt("sockel", "Höhe über dem Gelände in m", a.and_then(|a| a.sockel.as_ref()))
        .abschnitt("Anschluss Boden an Wand")
        .wahl(
            "anschluss",
            "Ausführung",
            liste("Noch offen", Anschluss::ALLE.iter().map(|x| (x.kurz(), x.titel()))),
            a.and_then(|a| a.anschluss).map_or(KEINE, Anschluss::kurz),
        )
        .abschnitt("Schutzschicht")
        .text("schutz", "Baustoff", schutz.map_or("", |s| &s.baustoff))
        .zahl("schutz_dicke", "Dicke in mm", schutz.and_then(|s| s.dicke).map(|d| d * 1000.))
        .abschnitt("Geeignet laut Hersteller für");
    for e in Einwirkung::ALLE {
        m = m.schalter(e.kurz(), e.titel(), eignung.is_some_and(|x| x.einwirkungen.contains(e)));
    }
    m = m.beleg("eignung", eignung.map(|e| &e.beleg));
    if a.is_some() {
        m = m.fuer(ABDICHTUNG);
    }
    m
}
fn gelaendemaske(g: Option<&Mindestabstand>) -> Maske {
    let m = Maske::neu("gelaende", "Geländehöhe", "Gilt rund ums Haus, solange keine Geländeaufnahme im Projekt ist.")
        .belegt("hoehe", "Höhe über Projekt-Null in m", g);
    if g.is_some() { m.fuer(GELAENDE) } else { m }
}
fn wassermaske(w: Option<&Wasser>) -> Maske {
    let m = Maske::neu("wasser", "Wassereinwirkung", "Angabe aus dem Baugrundgutachten oder dem Grundwassermodell.")
        .wahl(
            "einwirkung",
            "Einwirkung",
            liste("", Einwirkung::ALLE.iter().map(|e| (e.kurz(), e.titel()))),
            w.map_or(KEINE, |w| w.einwirkung.kurz()),
        )
        .beleg("einwirkung", w.map(|w| &w.beleg));
    if w.is_some() { m.fuer(WASSER) } else { m }
}
fn drainagemaske(d: Option<&Drainage>) -> Maske {
    let start = Drainage { abstand: 0.5, durchmesser: 0.1, tiefe: 0.2, gefaelle: 0.005, baustoff: None, ableitung: None };
    let x = d.unwrap_or(&start);
    let m = Maske::neu("drainage", "Drainage", VORSCHLAG)
        .zahl("abstand", "Abstand vor der Außenwand in m", Some(x.abstand))
        .zahl("durchmesser", "Rohrdurchmesser in mm", Some(x.durchmesser * 1000.))
        .zahl("tiefe", "Rohrsohle unter Oberkante Rohplatte in m", Some(x.tiefe))
        .zahl("gefaelle", "Gefälle in %", Some(x.gefaelle * 100.))
        .wahltext("baustoff", "Rohr und Filter", x.baustoff.as_ref())
        .wahltext("ableitung", "Ableitung am Tiefpunkt", x.ableitung.as_ref());
    if d.is_some() { m.fuer(DRAINAGE) } else { m }
}
fn schachtmaske(l: Option<(u32, &Lichtschacht)>, s: &Stand, b: &Book) -> Maske {
    let frei = s.oeffnungen.iter().filter(|o| o.fenster);
    let fenster: Vec<(String, String)> = frei
        .map(|o| (o.id.to_string(), format!("{} · {}", o.titel(), b.level_label(o.ebene, 0, false))))
        .collect();
    // Vorschlag: das erste Fenster ohne Lichtschacht, Oberkante über dem Gelände.
    let offen = s.oeffnungen.iter().filter(|o| o.fenster && !s.schaechte.iter().any(|x| x.angabe.fenster == o.id));
    let erstes = offen.min_by(|x, y| x.loch.z[0].total_cmp(&y.loch.z[0]));
    let gelaende = s.seiten.iter().filter_map(|x| x.gelaende.as_ref()).flatten().map(|p| p.1).fold(f64::MIN, f64::max);
    let start = Lichtschacht {
        name: String::new(),
        fenster: erstes.map_or(0, |o| o.id),
        breite: erstes.map_or(1.2, |o| ((o.loch.s[1] - o.loch.s[0] + 0.2) * 100.).round() / 100.),
        ausladung: 0.6,
        unter: 0.15,
        oberkante: if gelaende > f64::MIN { ((gelaende + 0.15) * 100.).round() / 100. } else { 0. },
        wand: 0.1,
        baustoff: None,
        rost: None,
        entwaesserung: None,
        anschluss: None,
    };
    let (id, x) = l.map_or((None, &start), |(id, x)| (Some(id), x));
    let titel = id.map_or("Neuer Lichtschacht".to_owned(), |id| x.titel(id));
    let m = Maske::neu("lichtschacht", titel, VORSCHLAG)
        .text("name", "Name, wahlweise", &x.name)
        .wahl("fenster", "Kellerfenster", fenster, &x.fenster.to_string())
        .abschnitt("Maße")
        .zahl("breite", "Lichte Breite in m", Some(x.breite))
        .zahl("ausladung", "Lichte Tiefe vor der Wand in m", Some(x.ausladung))
        .zahl("unter", "Sohle unter der Brüstung in m", Some(x.unter))
        .zahl("oberkante", "Oberkante über Projekt-Null in m", Some(x.oberkante))
        .zahl("wanddicke", "Wanddicke in m", Some(x.wand))
        .abschnitt("Ausführung")
        .wahltext("baustoff", "Baustoff", x.baustoff.as_ref())
        .wahltext("rost", "Rost", x.rost.as_ref())
        .wahltext("entwaesserung", "Entwässerung", x.entwaesserung.as_ref())
        .wahltext("anschluss", "Anschluss an Fenster und Abdichtung", x.anschluss.as_ref());
    match id {
        Some(id) => m.fuer(schachtkennung(id)),
        None => m,
    }
}
fn rohrmaske(r: Option<(u32, &Durchdringung)>) -> Maske {
    let x = r.map(|r| r.1);
    let wo = if x.is_some_and(|x| x.hoehe.is_none()) { "boden" } else { "wand" };
    let m = Maske::neu("durchdringung", "Durchdringung", "Ein Klick im Grundriss setzt die Lage.")
        .text("name", "Leitung", x.map_or("", |x| &x.name))
        .zahl("x", "Lage x in m", x.map(|x| x.ort.x))
        .zahl("y", "Lage y in m", x.map(|x| x.ort.y))
        .zahl("durchmesser", "Durchmesser in mm", x.map(|x| x.durchmesser * 1000.))
        .wahl("wo", "Führt durch", liste("", [("wand", "die Außenwand"), ("boden", "die Bodenplatte")].into_iter()), wo)
        .zahl("hoehe", "Achse über Projekt-Null in m", x.and_then(|x| x.hoehe))
        .wenn(1, "wo", &["wand"])
        .wahltext("abdichtung", "Abdichtung", x.and_then(|x| x.abdichtung.as_ref()));
    match r {
        Some((id, _)) => m.fuer(rohrkennung(id)),
        None => m,
    }
}
fn oeffnungsmaske(id: u32, titel: &str, anschluss: Option<&String>) -> Maske {
    Maske::neu("oeffnung", format!("Abdichtung an {titel}"), "Wie die Wandabdichtung an Rahmen und Schwelle anschließt.")
        .fuer(laibungskennung(id))
        .wahltext("anschluss", "Anschluss", anschluss)
}

/// Angaben der Maske als Auftrag.
fn lesen(m: &Maske) -> R<Vorgang> {
    let mm = |key: &str| m.z(key).map(|v| v / 1000.);
    let mmo = |key: &str| m.zo(key).map(|v| v.map(|v| v / 1000.));
    let schicht = |key: &str| -> R<Option<Schicht>> {
        let dicke = mmo(&format!("{key}_dicke"))?;
        Ok(Art::aus(m.roh(key)).map(|art| Schicht { art, dicke }))
    };
    Ok(match m.art {
        "abdichtung" => {
            let einwirkungen: Vec<_> = Einwirkung::ALLE.iter().copied().filter(|e| m.an(e.kurz())).collect();
            let beleg = m.beleg_lesen("eignung");
            let leer = einwirkungen.is_empty() && beleg.quelle.is_empty() && beleg.stand.is_empty();
            let schutz_dicke = mmo("schutz_dicke")?;
            Vorgang::Abdichtung {
                angabe: Abdichtung {
                    boden: schicht("boden")?,
                    wand: schicht("wand")?,
                    lage: Lage::aus(m.roh("lage")).ok_or("Die Lage der Bodenabdichtung wählen.")?,
                    anschluss: Anschluss::aus(m.roh("anschluss")),
                    sockel: m.belegt_lesen("sockel")?,
                    schutz: m.to("schutz").map(|baustoff| Schutz { baustoff, dicke: schutz_dicke }),
                    eignung: (!leer).then_some(Eignung { einwirkungen, beleg }),
                },
            }
        }
        "gelaende" => {
            Vorgang::Gelaende { angabe: m.belegt_lesen("hoehe")?.ok_or("Die Geländehöhe mit Quelle eingeben.")? }
        }
        "wasser" => Vorgang::Wasser {
            angabe: Wasser {
                einwirkung: Einwirkung::aus(m.roh("einwirkung")).ok_or("Die Wassereinwirkung wählen.")?,
                beleg: m.beleg_lesen("einwirkung"),
            },
        },
        "drainage" => Vorgang::Drainage {
            angabe: Drainage {
                abstand: m.z("abstand")?,
                durchmesser: mm("durchmesser")?,
                tiefe: m.z("tiefe")?,
                gefaelle: m.z("gefaelle")? / 100.,
                baustoff: m.to("baustoff"),
                ableitung: m.to("ableitung"),
            },
        },
        "lichtschacht" => Vorgang::Lichtschacht {
            bauteil: m.bauteil.clone(),
            angabe: Lichtschacht {
                name: m.roh("name").into(),
                fenster: m.n("fenster")? as u32,
                breite: m.z("breite")?,
                ausladung: m.z("ausladung")?,
                unter: m.z("unter")?,
                oberkante: m.z("oberkante")?,
                wand: m.z("wanddicke")?,
                baustoff: m.to("baustoff"),
                rost: m.to("rost"),
                entwaesserung: m.to("entwaesserung"),
                anschluss: m.to("anschluss"),
            },
        },
        "durchdringung" => Vorgang::Durchdringung {
            bauteil: m.bauteil.clone(),
            angabe: Durchdringung {
                name: m.roh("name").into(),
                ort: m.ort_lesen()?,
                hoehe: if m.roh("wo") == "wand" { Some(m.z("hoehe")?) } else { None },
                durchmesser: mm("durchmesser")?,
                abdichtung: m.to("abdichtung"),
            },
        },
        "oeffnung" => Vorgang::Oeffnung {
            oeffnung: m
                .bauteil
                .as_deref()
                .and_then(|t| t.strip_prefix("AO-"))
                .and_then(|t| t.parse().ok())
                .ok_or("Die Öffnung fehlt.")?,
            anschluss: m.to("anschluss").ok_or("Den Anschluss eingeben.")?,
        },
        _ => return Err("Diese Maske gehört nicht zum Keller.".into()),
    })
}

/// Übersicht mit Kennzahlen, Bauteilen und offenen Punkten.
fn bericht(s: &Stand, b: &Book) -> Bericht<Vorgang> {
    let k = &s.keller;
    let m2 = |v: Option<f64>| v.map_or("offen".to_owned(), |v| format!("{} m²", zahl(v, 2)));
    let m = |v: f64| format!("{} m", zahl(v, 2));
    let quelle = |b: &Beleg| format!("Quelle: {}", b.text());
    let mut out = Bericht { befunde: s.befunde.clone(), ..Bericht::default() };
    if !k.is_empty() {
        out.kopf = vec![
            format!("Abdichtung {}", m2(s.abdichtungsflaeche())),
            format!("Erdberührt {}", m2(s.erdflaeche())),
            match s.geeignet {
                Some(true) => "Für die Wassereinwirkung angegeben".into(),
                Some(false) => "Nicht für die Wassereinwirkung angegeben".into(),
                None => "Eignung offen".to_owned(),
            },
        ];
    }
    let mut neu = |kennung: String, titel: String, werte: Vec<String>, aendern: Maske| {
        let entfernen = Some(Vorgang::Entfernen { bauteil: kennung.clone() });
        out.bauteile.push(Eintrag { kennung, titel, werte, aendern: Some(aendern), entfernen });
    };
    if let Some(a) = &k.abdichtung {
        let schicht = |s: &Option<Schicht>| match s {
            Some(s) => match s.dicke {
                Some(d) => format!("{}, {} mm", s.art.titel(), zahl(d * 1000., 1)),
                None => format!("{}, Dicke offen", s.art.titel()),
            },
            None => "fehlt".into(),
        };
        let mut werte = vec![
            format!("Bodenplatte {} · {}", m2(Some(s.bodenflaeche())), schicht(&a.boden)),
            format!("Wände {} · {}", m2(s.wandflaeche()), schicht(&a.wand)),
            format!("Anschluss auf {} · {}", m(s.umfang()), a.anschluss.map_or("offen", Anschluss::titel)),
        ];
        werte.push(match &a.sockel {
            Some(x) => format!("Sockel {} über Gelände · {}", m(x.meter), quelle(&x.beleg)),
            None => "Sockelhöhe offen".into(),
        });
        if let Some(x) = &a.schutz {
            werte.push(format!("Schutzschicht {} · {}", m2(s.erdflaeche()), x.baustoff.trim()));
        }
        if let Some(e) = &a.eignung {
            let t: Vec<_> = e.einwirkungen.iter().map(|e| e.titel().split(" · ").next().unwrap_or_default()).collect();
            werte.push(format!("Geeignet für {} · {}", t.join(", "), quelle(&e.beleg)));
        }
        neu(ABDICHTUNG.into(), "Bauwerksabdichtung".into(), werte, abdichtungsmaske(Some(a)));
    }
    if let Some(w) = &k.wasser {
        let werte = vec![w.einwirkung.titel().into(), quelle(&w.beleg)];
        neu(WASSER.into(), "Wassereinwirkung".into(), werte, wassermaske(Some(w)));
    }
    if let Some(g) = &k.gelaende {
        let mut werte = vec![m(g.meter), quelle(&g.beleg)];
        if b.site.gelaende_geplant().is_some() {
            werte.push("Gilt nicht mehr, das Projekt hat jetzt ein Gelände.".into());
        }
        neu(GELAENDE.into(), "Geländehöhe".into(), werte, gelaendemaske(Some(g)));
    }
    if let Some(d) = &k.drainage {
        let mut werte = Vec::new();
        if let Some(r) = &s.ring {
            werte.push(format!("Länge {} · Rohrsohle {} bis {}", m(r.laenge), m(r.hoch), m(r.tief)));
        }
        werte.push(format!("DN {} · Gefälle {} %", zahl(d.durchmesser * 1000., 0), zahl(d.gefaelle * 100., 2)));
        neu(DRAINAGE.into(), "Drainage".into(), werte, drainagemaske(Some(d)));
    }
    for (id, l) in &k.lichtschaechte {
        let mut werte = Vec::new();
        if let Some(x) = s.schaechte.iter().find(|x| x.id == *id) {
            werte.push(format!("Lichte Maße {} × {} m · Tiefe {}", zahl(l.breite, 2), zahl(l.ausladung, 2), m(x.tiefe())));
            werte.push(format!("Sohle {} · Oberkante {} · Rost {}", m(x.sohle), m(l.oberkante), m2(Some(x.rost()))));
        }
        neu(schachtkennung(*id), l.titel(*id), werte, schachtmaske(Some((*id, l)), s, b));
    }
    for (id, r) in &k.durchdringungen {
        let ort = r.hoehe.map_or("Bodenplatte".to_owned(), |h| format!("Außenwand bei {}", m(h)));
        let werte = vec![
            format!("{ort} · d {} mm", zahl(r.durchmesser * 1000., 0)),
            format!("Abdichtung: {}", r.abdichtung.as_deref().unwrap_or("offen")),
        ];
        neu(rohrkennung(*id), format!("{} · {}", rohrkennung(*id), r.name.trim()), werte, rohrmaske(Some((*id, r))));
    }
    for (id, t) in &k.laibungen {
        let titel = s.oeffnungen.iter().find(|o| o.id == *id).map_or(format!("Öffnung {id}"), |o| o.titel());
        neu(laibungskennung(*id), format!("Abdichtung an {titel}"), vec![t.clone()], oeffnungsmaske(*id, &titel, Some(t)));
    }
    // Öffnungen mit offenem Anschluss sind sofort bearbeitbar.
    for o in &s.oeffnungen {
        let kennung = laibungskennung(o.id);
        let offen = s.befunde.iter().any(|x| x.bauteil == kennung && x.text.contains("der Anschluss"));
        if offen && !k.laibungen.contains_key(&o.id) {
            let aendern = Some(oeffnungsmaske(o.id, &o.titel(), None));
            let titel = format!("Abdichtung an {}", o.titel());
            out.bauteile.push(Eintrag { kennung, titel, werte: vec!["Anschluss offen".into()], aendern, entfernen: None });
        }
    }
    if s.gelaende.is_some() {
        let mut werte: Vec<String> = s.gelaende.iter().cloned().collect();
        for lage in [Erdlage::Ganz, Erdlage::Teilweise, Erdlage::Nicht] {
            let w: Vec<String> = s
                .waende
                .iter()
                .filter(|w| w.erde.is_some_and(|e| e.0 == lage) && (lage != Erdlage::Nicht || w.ebene == 0))
                .map(|w| format!("{} ({}, {})", w.wand, b.level_label(w.ebene, 0, false), m2(w.erde.map(|e| e.1))))
                .collect();
            if !w.is_empty() {
                werte.push(format!("Wand {}: {}", lage.titel(), w.join("; ")));
            }
        }
        out.bauteile.push(Eintrag { kennung: "ERDE".into(), titel: "Erdberührte Wände".into(), werte, aendern: None, entfernen: None });
    }
    if k.abdichtung.is_none() {
        out.neu.push(("Abdichtung …", abdichtungsmaske(None)));
    }
    if k.wasser.is_none() {
        out.neu.push(("Wassereinwirkung …", wassermaske(None)));
    }
    if s.oeffnungen.iter().any(|o| o.fenster) {
        out.neu.push(("Lichtschacht …", schachtmaske(None, s, b)));
    }
    if k.drainage.is_none() {
        out.neu.push(("Drainage …", drainagemaske(None)));
    }
    out.neu.push(("Durchdringung …", rohrmaske(None)));
    if k.gelaende.is_none() && b.site.gelaende_geplant().is_none() {
        out.neu.push(("Geländehöhe …", gelaendemaske(None)));
    }
    out
}
