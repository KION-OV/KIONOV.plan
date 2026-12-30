//! KI-08 · Baut einen [`Entwurf`] auf einem eigenen Blatt. Jeder Schritt ist eine
//! Fachoperation, die auch Zeichenwerkzeuge und KI-Agent senden. Damit laufen
//! die Varianten durch dieselben Prüfungen wie eine Zeichnung von Hand.
use super::{
    bilanz::Bilanz,
    grundriss::{entwerfen, Entwurf, Geschoss, Loch, Typ, Wandart, AUSSEN},
    Bauweise, Gelaende, Umfang, Verstaendnis, R,
};
use crate::{
    app::Plan,
    balkon::{self, Entwaesserung, Gefaelle, Gelaender, Lage, Lagerung, Wasserweg},
    barrierefrei,
    baukoerper::{
        dach::{self, vorgabe},
        gruendung::serie::Streifen,
    },
    detail::{material::System, Book, Spec},
    ebenen,
    einheiten::{self, Raumbezug},
    erschliessung::{self, Aufzug, Schachtangabe},
    kern::{Doc, Kind, Pt},
    oeffnung::reihe::{Abschnitt, Reihe},
    platte::balken::Balkenlage,
    raumdaten::auftrag::{Angabe, Auftrag as Raumauftrag, Bezug},
    referenzgebaeude::{alle, aussenwand, geschoss, innenwand, leer, wand, zeichnen, Achse},
    stapel::{self, Mode, Request},
    treppe::{self, form, Stair},
};

/// Lichte Höhe aller Geschosse.
pub(super) const LICHT: f64 = 2.73;

/// Fertige Variante mit ihrer Bilanz.
#[derive(Clone)]
pub(crate) struct Fertig {
    pub entwurf: Entwurf,
    pub doc: Doc,
    pub book: Book,
    pub bilanz: Bilanz,
}

/// Baut beide Gebäudearten. Scheitert eine, entsteht keine.
pub(crate) fn varianten(v: &Verstaendnis) -> R<Vec<Fertig>> {
    Typ::ALLE.into_iter().map(|t| variante(t, v)).collect()
}
pub(crate) fn variante(typ: Typ, v: &Verstaendnis) -> R<Fertig> {
    let entwurf = entwerfen(typ, v).map_err(|e| format!("{}: {e}", typ.titel()))?;
    let mut p = leer(&entwurf.name);
    haus(&mut p, &entwurf, &Umfang::default()).map_err(|e| format!("{}: {e}", typ.titel()))?;
    let bilanz = Bilanz::neu(&entwurf, &p.doc, &p.book);
    let (doc, book) = (std::mem::take(&mut p.doc), std::mem::take(&mut p.book));
    Ok(Fertig { entwurf, doc, book, bilanz })
}

/// Tragende Innenwand der Bauweise.
pub(super) fn tragende_wand(b: Bauweise) -> Spec {
    let (mut s, stoff) = match b {
        Bauweise::Holz => (innenwand(20., 100.), System::Clt),
        Bauweise::Mauerwerk => (innenwand(12.5, 150.), System::Masonry),
        Bauweise::Stahlbeton => (innenwand(10., 160.), System::Reinforced),
    };
    s.assign_material(stoff);
    s
}

/// Wandtyp je Wandart. Unten im Gelände trägt immer Stahlbeton. Die Dicken
/// bleiben dabei gleich, damit alle Geschosse übereinanderstehen.
fn wandtyp(art: Wandart, b: Bauweise, unten: bool) -> (&'static str, Spec) {
    let beton = |putz, kern| {
        let mut s = innenwand(putz, kern);
        s.assign_material(System::Reinforced);
        s
    };
    match (art, b, unten) {
        (Wandart::Aussen, _, true) => {
            ("Außenwand im Gelände Stahlbeton 40", aussenwand([10., 140., 240., 10.], System::Reinforced))
        }
        (Wandart::Aussen, Bauweise::Holz, _) => {
            ("Außenwand Brettsperrholz 40", aussenwand([20., 240., 120., 20.], System::Clt))
        }
        (Wandart::Aussen, Bauweise::Mauerwerk, _) => {
            ("Außenwand Mauerwerk 40", aussenwand([15., 130., 240., 15.], System::Masonry))
        }
        (Wandart::Aussen, Bauweise::Stahlbeton, _) => {
            ("Außenwand Stahlbeton 40", aussenwand([15., 160., 210., 15.], System::Reinforced))
        }
        (Wandart::Kern, ..) => ("Treppenraum und Schacht Stahlbeton 24", beton(15., 210.)),
        (Wandart::Trenn, Bauweise::Holz, false) => {
            let mut s = innenwand(35., 170.);
            s.assign_material(System::Clt);
            ("Wohnungstrennwand Brettsperrholz 24", s)
        }
        (Wandart::Trenn, Bauweise::Mauerwerk, false) => ("Wohnungstrennwand Mauerwerk 24", innenwand(15., 210.)),
        (Wandart::Trenn, ..) => ("Trennwand Stahlbeton 24", beton(15., 210.)),
        (Wandart::Tragend, _, true) => {
            ("Tragende Wand im Untergeschoss", beton(10., tragende_wand(b).total() - 20.))
        }
        (Wandart::Tragend, _, _) => {
            let name = match b {
                Bauweise::Holz => "Tragende Wand Brettsperrholz 14",
                Bauweise::Mauerwerk => "Tragende Wand Mauerwerk 17,5",
                Bauweise::Stahlbeton => "Tragende Wand Stahlbeton 18",
            };
            (name, tragende_wand(b))
        }
        // „Innenwand 12“ heißt schon der Grundtyp des leeren Blatts.
        (Wandart::Leicht, ..) => ("Innenwand leicht 12", innenwand(10., 100.)),
    }
}

/// Baut das Haus auf einem leeren Blatt. Die Hülle entsteht immer.
pub(super) fn haus(p: &mut Plan, e: &Entwurf, u: &Umfang) -> R<()> {
    let n = e.geschosse.len();
    let mit = |ix: usize| move |f: String| format!("{}: {f}", e.geschossname(ix));
    // Zuerst das Eingangsgeschoss, damit es auf ±0,00 liegt.
    waende(p, e, e.eingang, u.ausbau).map_err(mit(e.eingang))?;
    if n == 1 {
        p.create_building(None)?;
    }
    for ix in e.eingang + 1..n {
        p.create_building(Some(false))?;
        waende(p, e, ix, u.ausbau).map_err(mit(ix))?;
    }
    if e.eingang > 0 {
        if n == e.eingang + 1 {
            p.create_building(None)?;
        }
        let r = Request { mode: Mode::Insert, source: 0, destination: 0, name: "Untergeschoss".into(), clear: LICHT };
        let v = stapel::prepare(p.doc.clone(), p.book.clone(), &r)?;
        p.finish_stack(v)?;
        geschoss(p, 0)?;
        waende(p, e, 0, u.ausbau).map_err(mit(0))?;
    }
    for ix in 0..n {
        geschoss(p, ix)?;
        loecher(p, &e.geschosse[ix], u.ausbau).map_err(mit(ix))?;
    }
    if e.werte.bauweise == Bauweise::Holz {
        for ix in e.eingang.max(1)..n {
            // Über dem Untergeschoss bleibt die Decke aus Stahlbeton.
            if ix > e.eingang {
                holzdecke(p, ix).map_err(mit(ix))?;
            }
        }
    }
    if u.erschliessung {
        erschliessen(p, e)?;
    }
    if u.freiflaechen {
        freiflaechen(p, e)?;
    }
    if u.dach {
        bedachen(p, e)?;
    }
    if u.gruendung {
        geschoss(p, 0)?;
        let streifen = e
            .streifen
            .iter()
            .map(|&(achse, anfang, ende)| Ok(Streifen { wand: wand(p, achse)?, anfang, ende }))
            .collect::<R<Vec<_>>>()?;
        p.gruendung_anlegen(0, None, &streifen).map_err(|f| format!("Gründung: {f}"))?;
    }
    if u.gelaende && e.werte.gelaende == Gelaende::Hang {
        gelaende(p, e)?;
    }
    raeume(p, e, &(0..n).collect::<Vec<_>>(), u.ausbau)?;
    geschoss(p, e.eingang)
}

fn waende(p: &mut Plan, e: &Entwurf, ix: usize, ausbau: bool) -> R<()> {
    let g = &e.geschosse[ix];
    let b = e.werte.bauweise;
    let gewaehlt = |art: Wandart| ausbau || art != Wandart::Leicht;
    let liste: Vec<(Achse, f64)> = g
        .waende
        .iter()
        .filter(|w| gewaehlt(w.1))
        .map(|&(a, art)| (a, wandtyp(art, b, g.unten).1.total() as f64 / 1000.))
        .collect();
    zeichnen(p, LICHT, &liste)?;
    typen(p, g, b, ausbau)
}
/// Ordnet jeder Wand des Geschosses ihren Wandtyp zu.
pub(super) fn typen(p: &mut Plan, g: &Geschoss, b: Bauweise, ausbau: bool) -> R<()> {
    use Wandart::*;
    for art in [Aussen, Kern, Trenn, Tragend, Leicht] {
        if art == Leicht && !ausbau {
            continue;
        }
        let achsen: Vec<Achse> = g.waende.iter().filter(|w| w.1 == art).map(|w| w.0).collect();
        if achsen.is_empty() {
            continue;
        }
        let (name, spec) = wandtyp(art, b, g.unten);
        let ids = alle(p, &achsen)?;
        p.wandtyp_zuweisen(name, &spec, &ids)?;
    }
    Ok(())
}

/// Öffnungen gleicher Bauart in einem Schritt.
pub(super) fn loecher(p: &mut Plan, g: &Geschoss, ausbau: bool) -> R<()> {
    let mut gruppen: Vec<Vec<&Loch>> = Vec::new();
    for l in g.loecher.iter().filter(|l| ausbau || !l.ausbau) {
        match gruppen.iter_mut().find(|q| q[0].bauart == l.bauart && q[0].mass == l.mass) {
            Some(q) => q.push(l),
            None => gruppen.push(vec![l]),
        }
    }
    for q in gruppen {
        let abschnitte = q
            .iter()
            .map(|l| {
                let wand = wand(p, l.achse)?;
                let a = p.doc.items.iter().find(|i| i.id == wand).ok_or("Die Wand fehlt.")?.a;
                Ok(Abschnitt { wand, erste: a.dist(l.ort), abstand: 0., anzahl: 1 })
            })
            .collect::<R<Vec<_>>>()?;
        Reihe {
            bauart: Some(q[0].bauart.into()),
            breite: q[0].mass.map(|m| m.0),
            hoehe: q[0].mass.map(|m| m.1),
            abschnitte,
            ..Default::default()
        }
        .ausfuehren(p)
        .map_err(|f| format!("{} bei {:.2} | {:.2}: {f}", q[0].bauart, q[0].ort.x, q[0].ort.y))?;
    }
    Ok(())
}

/// Holzbalkendecke unter dem Geschoss. Sie spannt von Norden nach Süden, im
/// Treppenraum über 6,00 m. Die Höhe folgt aus `Test/KI-08/Handrechnung.md`.
fn holzdecke(p: &mut Plan, ix: usize) -> R<()> {
    geschoss(p, ix)?;
    let lage = Balkenlage { breite: 0.12, hoehe: 0.28, richtung: 90., ..Default::default() };
    let h = p.book.house.as_ref().ok_or("Das Gebäude fehlt.")?;
    if h.levels[ix].plate.holz == Some(lage) {
        return Ok(());
    }
    let mut e = ebenen::Edit::from(h);
    e.thick = lage.dicke();
    e.holz = Some(lage);
    let r = ebenen::revise(&p.doc, &p.book, &e)?;
    p.try_commit_all(r.doc, r.book, true)
}

/// Podesttreppe an der Westseite des Treppenraums `x`.
fn podesttreppe(lower: usize, x: f64, rises: usize) -> R<Stair> {
    // Abstand auch zur dickeren Außenwand des Riegels.
    let start = Pt::new(x + 0.9, 3.66);
    let entwurf = form::Entwurf {
        start,
        richtung: Pt::new(0., -1.),
        breite: 1.2,
        treads: rises - 1,
        auftritt: 0.27,
        nach_links: true,
        erster: Some(8),
        auge: 0.1,
    };
    let (knicke, end) = entwurf.anlegen(form::Form::UPodest)?;
    Ok(Stair {
        lower,
        nr: 0,
        start,
        end,
        width: 1.2,
        rises,
        covered: 1,
        margin: 0.05,
        art: form::Art { form: form::Form::UPodest, knicke, nutzung: form::Nutzung::Sonstige, ..Default::default() },
    })
}
fn erschliessen(p: &mut Plan, e: &Entwurf) -> R<()> {
    let n = e.geschosse.len();
    let h = p.book.house.as_ref().ok_or("Das Gebäude fehlt.")?;
    // Übereinanderliegende Läufe brauchen denselben An- und Austritt. Deshalb
    // gibt das höchste Geschoss die Zahl der Steigungen für das ganze Haus vor:
    // rund 18 cm Steigung bei 27 cm Auftritt.
    let hoechste = (1..n).map(|ix| h.z(ix) - h.z(ix - 1)).fold(0., f64::max);
    let steigungen = if hoechste / 17. > 0.186 { 18 } else { 17 };
    for lower in 0..n - 1 {
        for (nr, &x) in e.treppen.iter().enumerate() {
            let treppe = Stair { nr: nr as _, ..podesttreppe(lower, x, steigungen)? };
            treppe::auftrag::Auftrag::Setzen { treppe }
                .ausfuehren(p)
                .map_err(|f| format!("Treppe ab {}: {f}", e.geschossname(lower)))?;
        }
    }
    if n < 2 {
        return Ok(());
    }
    for (i, a) in e.aufzuege.iter().enumerate() {
        let [x0, y0, x1, y1] = a.licht;
        let angabe = Schachtangabe {
            name: if e.aufzuege.len() == 1 { "Aufzug".into() } else { format!("Aufzug {}", i + 1) },
            von: 0,
            bis: n - 1,
            kontur: rechteck(x0, y0, x1, y1),
            // Den Schacht umschließen die Wände des Grundrisses.
            wand: 0.,
            aufzug: Some(Aufzug {
                kabine_breite: 1.1,
                kabine_tiefe: 1.4,
                tuerseite: a.tuerseite,
                tuer_breite: 0.9,
                tuer_hoehe: 2.1,
                halte: (0..n).collect(),
                grube: 1.1,
                sohle: Some(0.25),
                grubenwand: Some(0.25),
                kopf: 3.4,
                vorplatz: 1.5,
            }),
        };
        erschliessung::Auftrag::Schacht { bauteil: None, angabe }.ausfuehren(p).map_err(|f| format!("Aufzug: {f}"))?;
    }
    Ok(())
}
pub(super) fn rechteck(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
    vec![Pt::new(x0, y0), Pt::new(x1, y0), Pt::new(x1, y1), Pt::new(x0, y1)]
}

/// Balkone kragen aus, Terrassen liegen auf dem Gelände. Lasten bleiben offen,
/// weil der Text dazu nichts sagt.
fn freiflaechen(p: &mut Plan, e: &Entwurf) -> R<()> {
    let schicht = |stoff: &str, dicke| Some(Lage::Schicht { stoff: stoff.into(), dicke: Some(dicke) });
    let y = e.tiefe + AUSSEN;
    let balkone: Vec<balkon::Angabe> = e
        .frei
        .iter()
        .map(|f| {
            let t = f.terrasse;
            let (art, tiefe, dicke) = if t { (balkon::Art::Terrasse, 3., 0.15) } else { (balkon::Art::Balkon, 1.8, 0.20) };
            balkon::Angabe {
                name: format!("Wohnung {}", e.wohnungen[f.wohnung].nummer),
                art,
                ebene: f.geschoss,
                umriss: rechteck(f.x0, y, f.x1, y + tiefe),
                oberkante: -0.02,
                dicke,
                // Vom Haus weg nach Süden.
                gefaelle: Some(Gefaelle { prozent: 2., nach: 2 }),
                abdichtung: if t { Some(Lage::Keine) } else { schicht("Abdichtungsbahn", 0.005) },
                belag: schicht("Betonwerkstein", 0.04),
                gelaender: Some(if t { Gelaender::Keins } else { Gelaender::Gelaender { hoehe: 1., ohne: vec![] } }),
                lagerung: Some(if t { Lagerung::Erdreich } else { Lagerung::Auskragend }),
                trennung: (!t).then_some(0.08),
                entwaesserung: Some(Entwaesserung {
                    weg: if t { Wasserweg::Kante } else { Wasserweg::Rinne },
                    ziel: String::new(),
                }),
                lasten: None,
            }
        })
        .collect();
    if balkone.is_empty() {
        return Ok(());
    }
    balkon::Auftrag::Mehrere { balkone }.ausfuehren(p).map(|_| ()).map_err(|f| format!("Balkone: {f}"))
}

pub(super) fn bedachen(p: &mut Plan, e: &Entwurf) -> R<()> {
    geschoss(p, e.geschosse.len() - 1)?;
    let v = vorgabe(p, e.dach.form());
    p.dach_aus_gebaeude(Pt::new(e.breite * 0.5, e.tiefe * 0.5), &v).map_err(|f| format!("{}: {f}", e.dach.titel()))?;
    dach::daecher(&p.book).first().map(|_| ()).ok_or_else(|| "Das Dach fehlt.".into())
}

/// Angenommenes Gelände: im Norden eben auf Höhe des Eingangs, entlang des
/// Hauses fällt es um ein Geschoss, danach ist es wieder eben.
fn gelaende(p: &mut Plan, e: &Entwurf) -> R<()> {
    const RAND: f64 = 15.;
    let stufe = p.book.house.as_ref().filter(|h| h.levels.len() > 1).map_or(LICHT + 0.4, |h| h.z(1) - h.z(0));
    let (oben, unten) = (-0.15, -0.15 - stufe);
    let (b, t) = (e.breite, e.tiefe);
    let rand = [
        (Pt::new(-RAND, -RAND), oben),
        (Pt::new(b + RAND, -RAND), oben),
        (Pt::new(b + RAND, 0.), oben),
        (Pt::new(b + RAND, t), unten),
        (Pt::new(b + RAND, t + RAND), unten),
        (Pt::new(-RAND, t + RAND), unten),
        (Pt::new(-RAND, t), unten),
        (Pt::new(-RAND, 0.), oben),
    ];
    let mut book = p.book.clone();
    book.site = crate::gelaende::Site::beispielstudie("Annahme aus Text, ohne Vermessung", &rand, vec![])
        .map_err(|f| format!("Gelände: {f}"))?;
    p.try_commit_all(p.doc.clone(), book, false)
}

/// Raumnamen, Nutzungseinheiten und Bewegungsflächen der genannten Geschosse.
pub(super) fn raeume(p: &mut Plan, e: &Entwurf, ebenen: &[usize], ausbau: bool) -> R<()> {
    let mut liste = Vec::new();
    for &ix in ebenen {
        for r in e.geschosse[ix].raeume.iter().filter(|r| ausbau || !r.ausbau) {
            let mut a = Angabe::neu(ix, Bezug::Punkt(r.punkt));
            (a.nummer, a.name, a.nutzung) = (Some(r.nummer.clone()), Some(r.name.clone()), Some(r.nutzung.into()));
            liste.push(a);
        }
    }
    if !liste.is_empty() {
        Raumauftrag::Benennen { raeume: liste }.ausfuehren(p).map_err(|f| format!("Räume: {f}"))?;
    }
    if !ausbau {
        return Ok(());
    }
    for (nr, w) in e.wohnungen.iter().enumerate().filter(|(_, w)| ebenen.contains(&w.geschoss)) {
        let raeume = e.geschosse[w.geschoss]
            .raeume
            .iter()
            .filter(|r| r.wohnung == Some(nr))
            .map(|r| Raumbezug { geschoss: w.geschoss, raum: Bezug::Punkt(r.punkt) })
            .collect();
        einheiten::Auftrag::Anlegen {
            nummer: w.nummer.clone(),
            name: format!("Wohnung {}", w.nummer),
            nutzung: einheiten::Nutzung::Wohnen,
            lage: e.geschossname(w.geschoss),
            raeume,
        }
        .ausfuehren(p)
        .map_err(|f| format!("Wohnung {}: {f}", w.nummer))?;
        for (name, mitte) in &w.bewegung {
            // Ohne Quelle, damit das Maß als unbelegt erkennbar bleibt.
            let angaben = barrierefrei::Angaben {
                name: format!("{name} Wohnung {}", w.nummer),
                form: barrierefrei::Form::Rechteck { breite: 1.5, tiefe: 1.5 },
                bezug: barrierefrei::Bezug::Frei { mitte: *mitte },
                drehung: 0.,
                quelle: Default::default(),
            };
            barrierefrei::Auftrag::Anlegen { ebene: w.geschoss, angaben }
                .ausfuehren(p)
                .map_err(|f| format!("Bewegungsfläche {name}: {f}"))?;
        }
    }
    Ok(())
}

/// Steht auf dem Blatt noch nichts, das ein neues Haus verdrängen würde?
pub(super) fn leeres_projekt(p: &Plan) -> bool {
    let zeichnung = |d: &Doc| d.items.iter().any(|i| i.kind == Kind::Wall || i.kind.is_opening());
    !zeichnung(&p.doc)
        && p.book.house.as_ref().is_none_or(|h| !h.levels.iter().any(|l| zeichnung(&l.plan)))
        && dach::daecher(&p.book).is_empty()
}
