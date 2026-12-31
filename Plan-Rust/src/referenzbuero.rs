//! BIM-29 · Referenzbüro. Ein erfundenes Bürogebäude mit vier Geschossen,
//! aussteifendem Kern, zwei Treppenhäusern und Technik auf dem Flachdach. Es
//! entsteht aus dem leeren Blatt nur über die Fachoperationen, die auch
//! Zeichenwerkzeuge und Agent senden. Entwurf und Sollmaße stehen unter
//! `Test/BIM-29`. Das Tragwerk ist Geometrie ohne Bemessung.
use crate::{
    app::Plan,
    baukoerper::{
        dach::{daecher, vorgabe, Ablauf, Aenderung, Dach, Form, Kante},
        gruendung::{
            self,
            serie::Streifen,
            tragwerk::{pruefen, Vorgabe},
            Base,
        },
    },
    dacheinbau::{self, Einbau},
    detail::material::System,
    ebenen,
    erschliessung::{self, Aufzug, Schachtangabe},
    flachdach::{self, Notweg, Wegart},
    kern::Pt,
    oeffnung::reihe::{Abschnitt as Reihenstueck, Reihe},
    raumdaten::auftrag::{Angabe, Auftrag as Raumauftrag, Bezug},
    referenzgebaeude::*,
    solar::{self, Abstand, Aufstellung, Beleg, Format, Modul},
    stuetze,
    treppe::{
        self,
        form::{Art, Entwurf, Form as Treppenform, Gelaender, Nutzung, Seiten},
        Stair,
    },
};

#[cfg(test)]
mod tests;

pub(crate) const NAME: &str = "Referenzbüro";
pub(crate) const GEBAEUDE: Gebaeude = Gebaeude {
    name: NAME,
    hinweis: "Bürogebäude mit Kern und vier Geschossen · mit Strg+Z bis zum leeren Blatt",
    neubau: &NEUBAU,
    umbau: &[],
    start: EG,
};

const EG: usize = 0;
const OG3: usize = 3;
const GESCHOSSE: usize = 4;

/// Lichte Höhe aller Geschosse und Dicke von Geschossdecke und Dachplatte.
const LICHT: f64 = 3.09;
const DECKE: f64 = 0.30;
const AUSSENDICKE: f64 = 0.40;
const KERNDICKE: f64 = 0.24;
const LEICHT: f64 = 0.12;

const fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}
const fn quer(y: f64, von: f64, bis: f64) -> Achse {
    (pt(von, y), pt(bis, y))
}
const fn laengs(x: f64, von: f64, bis: f64) -> Achse {
    (pt(x, von), pt(x, bis))
}

/// Achsen im Uhrzeigersinn: Nord, Ost, Süd, West.
const AUSSEN: [Achse; 4] = [quer(0., 0., 36.), laengs(36., 0., 18.), quer(18., 36., 0.), laengs(0., 18., 0.)];
const NORD: Achse = AUSSEN[0];
const OST: Achse = AUSSEN[1];
const SUED: Achse = AUSSEN[2];
const WEST: Achse = AUSSEN[3];

const FLUR_NORD: Achse = quer(5., 0., 36.);
const FLUR_WEST: Achse = quer(7., 0., 6.);
const FLUR_OST: Achse = quer(7., 18., 33.);
/// Umriss des Kerns im Uhrzeigersinn ab Nordwest.
const KERN_NORD: Achse = quer(7., 6., 18.);
const KERN_SUED: Achse = quer(12.5, 18., 6.);
const KERNRING: [Achse; 4] = [KERN_NORD, laengs(18., 7., 12.5), KERN_SUED, laengs(6., 12.5, 7.)];
const KERN_INNEN: [Achse; 2] = [laengs(9., 7., 12.5), laengs(12., 7., 12.5)];
/// Treppenhaus 2 an der Ostwand: West, Nord, Süd.
const TREPPE2_NORD: Achse = quer(7., 33., 36.);
const TREPPENHAUS2: [Achse; 3] = [laengs(33., 7., 12.5), TREPPE2_NORD, quer(12.5, 33., 36.)];
/// Leichte Wände, die jedes Geschoss hat.
const LEICHT_ALLE: [Achse; 12] = [
    FLUR_NORD,
    FLUR_WEST,
    FLUR_OST,
    laengs(6., 0., 5.),
    laengs(12., 0., 5.),
    laengs(18., 0., 5.),
    laengs(24., 0., 5.),
    laengs(30., 0., 5.),
    laengs(15., 7., 12.5),
    quer(10., 12., 15.),
    quer(10., 15., 18.),
    laengs(13., 10., 12.5),
];
/// Zusätzliche Trennwände der Zellenbüros in den Obergeschossen.
const ZELLEN: [Achse; 5] =
    [laengs(3., 0., 5.), laengs(9., 0., 5.), laengs(15., 0., 5.), laengs(27., 0., 5.), laengs(33., 0., 5.)];
/// Trennwand zwischen Foyer und Konferenz im Erdgeschoss.
const KONFERENZWAND: Achse = laengs(21., 7., 18.);

const NEUBAU: [Abschnitt; 13] = [
    ab("Wände aller Geschosse", waende_aller_geschosse),
    ab("Öffnungen aller Geschosse", oeffnungen_aller_geschosse),
    ab("Geschosshöhe und Decken", gebaeude),
    ab("Erstes Obergeschoss", obergeschoss),
    ab("Weitere Obergeschosse", weitere_geschosse),
    ab("Ausbau im Erdgeschoss", erdgeschoss),
    ab("Treppen", treppen),
    ab("Aufzug und Schacht", schaechte),
    ab("Stützen", stuetzen),
    ab("Gründung", gruendung),
    ab("Räume", raeume),
    ab("Dach", dach),
    ab("Pläne", plaene),
];

// ---- Zusätzliche Helfer über den Fachoperationen ----

/// Ändert Geschosshöhe und Decken wie das Fenster „Gebäude“, in einem Schritt.
fn geschoss_aendern(p: &mut Plan, aendern: impl FnOnce(&mut ebenen::Edit)) -> R<()> {
    let mut e = ebenen::Edit::from(p.book.house.as_ref().ok_or("Das Gebäude fehlt.")?);
    aendern(&mut e);
    let v = ebenen::revise(&p.doc, &p.book, &e)?;
    p.try_commit_all(v.doc, v.book, false)?;
    p.height = p.current_height();
    Ok(())
}
fn typ_zuweisen(p: &mut Plan, name: &str, aufbau: &crate::detail::Spec, achsen: &[Achse]) -> R<()> {
    let ids = alle(p, achsen)?;
    p.wandtyp_zuweisen(name, aufbau, &ids)
}
fn leichte_waende(p: &mut Plan, achsen: &[Achse]) -> R<()> {
    typ_zuweisen(p, "Innenwand leicht 12", &innenwand(10., 100.), achsen)
}
/// Gleiche Öffnungen in einer Wand: Achse, erste Mitte ab Wandanfang, Abstand
/// und Anzahl.
type Stueck = (Achse, f64, f64, usize);
/// Setzt gleiche Öffnungen in mehreren Wänden in einem Schritt.
fn reihe(p: &mut Plan, bauart: &str, stuecke: &[Stueck]) -> R<()> {
    let abschnitte = stuecke
        .iter()
        .map(|&(achse, erste, abstand, anzahl)| {
            let wand = wand(p, achse)?;
            Ok(Reihenstueck { wand, erste, abstand, anzahl })
        })
        .collect::<R<Vec<_>>>()?;
    Reihe { bauart: Some(bauart.into()), abschnitte, ..Default::default() }.ausfuehren(p).map(|_| ())
}

// ---- Rohbau ----

fn waende_aller_geschosse(p: &mut Plan) -> R<()> {
    let kern: Vec<Achse> = KERNRING.iter().chain(&KERN_INNEN).chain(&TREPPENHAUS2).copied().collect();
    let mut waende: Vec<(Achse, f64)> = AUSSEN.map(|w| (w, AUSSENDICKE)).to_vec();
    waende.extend(kern.iter().map(|w| (*w, KERNDICKE)));
    waende.extend(LEICHT_ALLE.map(|w| (w, LEICHT)));
    zeichnen(p, LICHT, &waende)?;
    let aussen = aussenwand([20., 160., 200., 20.], System::Reinforced);
    typ_zuweisen(p, "Außenwand Stahlbeton 40", &aussen, &AUSSEN)?;
    let mut beton = innenwand(10., 220.);
    beton.assign_material(System::Reinforced);
    typ_zuweisen(p, "Kernwand Stahlbeton 24", &beton, &kern)?;
    leichte_waende(p, &LEICHT_ALLE)
}
fn oeffnungen_aller_geschosse(p: &mut Plan) -> R<()> {
    // Süd- und Westwand laufen gegen die Achsrichtung. An der Südwand bleibt
    // x 13,50 frei, dort folgt im Erdgeschoss der Eingang.
    reihe(p, "fenster_2", &[(NORD, 1.5, 3., 12), (WEST, 3., 3., 5), (OST, 3., 3., 2), (OST, 15., 0., 1)])?;
    reihe(p, "fenster_3", &[(SUED, 1.5, 3., 7), (SUED, 25.5, 3., 4)])?;
    reihe(
        p,
        "tuer_innen",
        &[
            (FLUR_NORD, 4.5, 6., 6),
            (KERN_NORD, 1.5, 3., 4),
            (TREPPE2_NORD, 1.5, 0., 1),
            // Teeküche bei x 16,50 und Putzmittel bei x 14,00.
            (KERN_SUED, 1.5, 2.5, 2),
        ],
    )?;
    reihe(p, "tuer_2", &[(FLUR_WEST, 3., 0., 1), (FLUR_OST, 7.5, 0., 1)])
}
fn gebaeude(p: &mut Plan) -> R<()> {
    p.create_building(None)?;
    geschoss_aendern(p, |e| {
        e.height = LICHT;
        e.thick = DECKE;
        e.roof = DECKE;
    })
}
fn obergeschoss(p: &mut Plan) -> R<()> {
    p.create_building(Some(true))?;
    zeichnen(p, LICHT, &ZELLEN.map(|w| (w, LEICHT)))?;
    leichte_waende(p, &ZELLEN)?;
    reihe(p, "fenster_3", &[(SUED, 22.5, 0., 1)])?;
    reihe(p, "tuer_innen", &[(FLUR_NORD, 1.5, 6., 3), (FLUR_NORD, 25.5, 6., 2)])
}
fn weitere_geschosse(p: &mut Plan) -> R<()> {
    p.create_building(Some(true))?;
    p.create_building(Some(true))
}
fn erdgeschoss(p: &mut Plan) -> R<()> {
    geschoss(p, EG)?;
    zeichnen(p, LICHT, &[(KONFERENZWAND, LEICHT)])?;
    leichte_waende(p, &[KONFERENZWAND])?;
    reihe(p, "tuer_2", &[(SUED, 22.5, 0., 1)])?;
    reihe(p, "tuer_haus", &[(OST, 7.85, 0., 1)])
}

// ---- Erschließung und Tragstruktur ----

/// Antritt der beiden Treppenhäuser. Beide Läufe drehen nach Osten.
const ANTRITTE: [Pt; 2] = [pt(6.85, 8.58), pt(33.81, 8.58)];
const STEIGUNGEN: usize = 20;

fn treppen(p: &mut Plan) -> R<()> {
    for start in ANTRITTE {
        for lower in EG..OG3 {
            let entwurf = Entwurf {
                start,
                richtung: pt(0., 1.),
                breite: 1.2,
                treads: STEIGUNGEN - 1,
                auftritt: 0.28,
                nach_links: false,
                erster: Some(9),
                auge: 0.1,
            };
            let (knicke, end) = entwurf.anlegen(Treppenform::UPodest)?;
            let nr = p.book.house.as_ref().ok_or("Das Gebäude fehlt.")?.freie_nr(lower);
            let art = Art {
                form: Treppenform::UPodest,
                knicke,
                gelaender: Gelaender { seiten: Seiten::Rechts, ..Default::default() },
                nutzung: Nutzung::Sonstige,
                ..Default::default()
            };
            let treppe =
                Stair { lower, nr, start, end, width: 1.2, rises: STEIGUNGEN, covered: 0, margin: 0.05, art };
            treppe::auftrag::Auftrag::Setzen { treppe }.ausfuehren(p)?;
        }
    }
    Ok(())
}
fn rechteck(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
    vec![pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)]
}
fn schaechte(p: &mut Plan) -> R<()> {
    let aufzug = Aufzug {
        kabine_breite: 1.1,
        kabine_tiefe: 1.4,
        // Nordseite der Kontur.
        tuerseite: 0,
        tuer_breite: 0.9,
        tuer_hoehe: 2.1,
        halte: (0..GESCHOSSE).collect(),
        // Angenommene reduzierte Ausführung, Herstellerangabe offen.
        grube: 0.3,
        // Die Grube endet in der Bodenplatte, darunter bleiben 11 cm.
        sohle: None,
        grubenwand: None,
        kopf: 3.,
        vorplatz: 1.5,
        vorplatzhoehe: None,
    };
    for angabe in [
        Schachtangabe {
            name: "Aufzug Kern".into(),
            von: EG,
            bis: OG3,
            kontur: rechteck(9.32, 10.32, 11.68, 12.18),
            wand: 0.2,
            aufzug: Some(aufzug),
        },
        Schachtangabe {
            name: "Installation Kern".into(),
            von: EG,
            bis: OG3,
            // Lichter Raum zwischen den Wänden des Grundrisses.
            kontur: rechteck(12.12, 10.06, 12.94, 12.38),
            wand: 0.,
            aufzug: None,
        },
    ] {
        erschliessung::Auftrag::Schacht { bauteil: None, angabe }.ausfuehren(p)?;
    }
    Ok(())
}
/// Fußpunkte des Stützenrasters: Ursprung, Anzahl und Abstand in x und y.
const RASTER: (Pt, u32, u32, f64, f64) = (pt(24., 7.5), 2, 2, 6., 5.);

fn stuetzen(p: &mut Plan) -> R<()> {
    let (ursprung, nx, ny, dx, dy) = RASTER;
    for ebene in 0..GESCHOSSE {
        let typ = "S-STB30".into();
        stuetze::Auftrag::Raster { ebene, typ, ursprung, nx, ny, dx, dy, drehung: 0. }.ausfuehren(p)?;
    }
    Ok(())
}
/// Halbe Breite eines Streifenfundaments. Die Streifen stoßen stumpf an.
const STREIFEN: f64 = 0.325;
/// Unterkante der Bodenplatte unter dem Fertigfußboden.
const PLATTE_UNTEN: f64 = -0.41;

fn gruendung(p: &mut Plan) -> R<()> {
    geschoss(p, EG)?;
    let mut streifen = Vec::new();
    // An den Ecken eines Rings läuft jede zweite Seite durch.
    for ring in [&AUSSEN, &KERNRING] {
        for (i, wand) in alle(p, ring)?.into_iter().enumerate() {
            let s = if i % 2 == 0 { -STREIFEN } else { STREIFEN };
            streifen.push(Streifen { wand, anfang: s, ende: s });
        }
    }
    // Treppenhaus 2: Nord und Süd laufen im Westen durch und enden im Osten
    // am Streifen der Außenwand.
    let ids = alle(p, &TREPPENHAUS2)?;
    streifen.push(Streifen { wand: ids[0], anfang: STREIFEN, ende: STREIFEN });
    streifen.extend(ids[1..].iter().map(|&wand| Streifen { wand, anfang: -STREIFEN, ende: STREIFEN }));
    p.gruendung_anlegen(EG, None, &streifen)?;

    let mut book = p.book.clone();
    let basis = Base::floor(&book, EG);
    let (ursprung, nx, ny, dx, dy) = RASTER;
    for q in stuetze::auftrag::raster(ursprung, nx, ny, dx, dy, 0.) {
        let masse = [1.8, 1.8, 0.5];
        let sohle = [q.x, q.y, PLATTE_UNTEN - masse[2]];
        Vorgabe { form: gruendung::Form::Pad, masse, sohle, grad: 0., bisher: None }.einsetzen(&mut book, &basis)?;
    }
    pruefen(&p.doc, &book)?;
    p.try_commit_all(p.doc.clone(), book, true)
}

// ---- Räume ----

/// Raum mit Punkt, Name, Nutzung und Bodenbelag.
type Raumzeile = (f64, f64, &'static str, &'static str, &'static str);
const KERNRAEUME: [Raumzeile; 9] = [
    (18., 6., "Flur", "Verkehrsfläche", "Teppichfliesen"),
    (7.5, 7.8, "Treppenhaus 1", "Verkehrsfläche", "Betonwerkstein"),
    (10.5, 8.5, "Aufzugsvorraum", "Verkehrsfläche", "Betonwerkstein"),
    (13.5, 8.5, "WC Damen", "Sanitär", "Fliesen"),
    (16.5, 8.5, "WC Herren", "Sanitär", "Fliesen"),
    (12.5, 11.2, "Installationsschacht", "Technik", ""),
    (14., 11.2, "Putzmittel", "Nebenraum", "Fliesen"),
    (16.5, 11.2, "Teeküche", "Aufenthalt", "Fliesen"),
    (34.5, 7.8, "Treppenhaus 2", "Verkehrsfläche", "Betonwerkstein"),
];
const ERDGESCHOSS: [Raumzeile; 8] = [
    (3., 2.5, "Technik", "Hausanschluss und Technik", "Estrich beschichtet"),
    (9., 2.5, "Lager", "Lager", "Estrich beschichtet"),
    (15., 2.5, "Besprechung 1", "Besprechung", "Teppichfliesen"),
    (21., 2.5, "Besprechung 2", "Besprechung", "Teppichfliesen"),
    (27., 2.5, "Besprechung 3", "Besprechung", "Teppichfliesen"),
    (33., 2.5, "Poststelle", "Verwaltung", "Teppichfliesen"),
    (3., 15., "Foyer", "Eingang und Empfang", "Betonwerkstein"),
    (28., 15., "Konferenz", "Besprechung und Schulung", "Teppichfliesen"),
];
/// Mitten der zehn Zellenbüros in x.
const ZELLENMITTEN: [f64; 10] = [1.5, 4.5, 7.5, 10.5, 13.5, 16.5, 25.5, 28.5, 31.5, 34.5];

fn raeume(p: &mut Plan) -> R<()> {
    let mut angaben = Vec::new();
    for ix in 0..GESCHOSSE {
        let mut zeilen: Vec<(Pt, String, &str, &str)> = Vec::new();
        let fest = |z: &Raumzeile| (pt(z.0, z.1), z.2.to_owned(), z.3, z.4);
        if ix == EG {
            zeilen.extend(ERDGESCHOSS.iter().map(fest));
        } else {
            for (i, x) in ZELLENMITTEN.into_iter().enumerate() {
                zeilen.push((pt(x, 2.5), format!("Büro {}", i + 1), "Zellenbüro", "Teppichfliesen"));
            }
            zeilen.push((pt(21., 2.5), "Besprechung".into(), "Besprechung", "Teppichfliesen"));
            zeilen.push((pt(3., 15.), "Großraumbüro".into(), "Großraumbüro", "Teppichfliesen"));
        }
        zeilen.extend(KERNRAEUME.iter().map(fest));
        for (i, (ort, name, nutzung, belag)) in zeilen.into_iter().enumerate() {
            let mut a = Angabe::neu(ix, Bezug::Punkt(ort));
            a.nummer = Some(format!("{ix}.{:02}", i + 1));
            a.name = Some(name);
            a.nutzung = Some(nutzung.into());
            a.bodenbelag = Some(belag.into());
            angaben.push(a);
        }
    }
    Raumauftrag::Benennen { raeume: angaben }.ausfuehren(p).map(|_| ())
}

// ---- Dach ----

const ABLAEUFE: [Pt; 2] = [pt(5.3, 9.), pt(30.7, 9.)];
const LUEFTER: Pt = pt(12.53, 10.7);
const AUSSTIEG: Pt = pt(34.46, 7.9);

fn erstes_dach(p: &Plan) -> R<&Dach> {
    daecher(&p.book).first().ok_or_else(|| "Das Dach fehlt.".into())
}
fn beleg() -> Beleg {
    Beleg { quelle: "Erfundene Angabe zum Referenzbüro".into(), stand: "BIM-29".into() }
}
fn dach(p: &mut Plan) -> R<()> {
    geschoss(p, OG3)?;
    let mut v = vorgabe(p, Form::Flach);
    v.ueberstand = 0.;
    p.dach_aus_gebaeude(pt(18., 9.), &v)?;
    let id = erstes_dach(p)?.id.clone();
    p.dach_attika(&id, Some(0.6))?;
    for ort in ABLAEUFE {
        let ablauf = Ablauf { id: String::new(), name: String::new(), ort, durchmesser: None };
        p.dach_setzen(Aenderung::Ablauf { dach: id.clone(), ablauf })?;
    }
    gefaelle(p, &id)?;
    dachtechnik(p, &id)
}
fn gefaelle(p: &mut Plan, dach: &str) -> R<()> {
    use flachdach::Vorgang;
    let angaben = Default::default();
    p.flachdach_setzen(&Vorgang::Gefaelle { dach: dach.into(), gefaelle: 2., mindestdicke: 120., angaben })?;
    for ort in ABLAEUFE {
        let notweg = Notweg {
            id: String::new(),
            name: String::new(),
            art: Wegart::Ablauf,
            ort: pt(ort.x, ort.y + 1.),
            breite: 100.,
            hoehe: 0.,
            ueber: 30.,
            angaben: Default::default(),
        };
        p.flachdach_setzen(&Vorgang::Notweg { dach: dach.into(), notweg })?;
    }
    Ok(())
}
fn dachtechnik(p: &mut Plan, dach: &str) -> R<()> {
    let ausstieg = Einbau {
        id: "buero-dachausstieg".into(),
        name: "Dachausstieg Treppenhaus 2".into(),
        art: dacheinbau::Art::Dachausstieg,
        dach: dach.into(),
        flaeche: Default::default(),
        ort: AUSSTIEG,
        breite: 1.,
        laenge: 1.2,
        rund: false,
        hoehe: 0.3,
        oeffnung: Some(dacheinbau::Oeffnung::Klapp),
        abstand: None,
        produkt: None,
        verglasung: None,
    };
    let luefter = Einbau {
        id: "buero-luefter".into(),
        name: "Lüfter Installationsschacht".into(),
        art: dacheinbau::Art::Luefter,
        ort: LUEFTER,
        breite: 0.4,
        laenge: 0.4,
        rund: true,
        hoehe: 0.6,
        oeffnung: None,
        ..ausstieg.clone()
    };
    p.dacheinbau_setzen(&[ausstieg, luefter].map(|einbau| dacheinbau::Vorgang::Setzen { einbau }))?;

    let teil = erstes_dach(p)?.teile.first().ok_or("Das Dach hat keine Fläche.")?;
    let kante = teil.kanten.iter().position(|k| *k == Kante::Traufe).ok_or("Dem Dach fehlt die Traufe.")?;
    let modul = Modul {
        id: "buero-modul".into(),
        name: "Mustermodul 400 W".into(),
        art: solar::Art::Photovoltaik,
        breite: 1000.,
        laenge: 1700.,
        dicke: Some(35.),
        leistung: Some(400.),
        masse: Some(22.),
        apertur: None,
        strom: None,
        beleg: beleg(),
    };
    let angabe = solar::Angabe {
        dach: dach.into(),
        teil: 0,
        kante,
        modul: modul.id.clone(),
        format: Format::Quer,
        fuge: 20.,
        aufstellung: Aufstellung::OstWest { neigung: 10., ausrichtung: 90., spalt: 50., gasse: 0.8 },
        abstand: Abstand { rand: 2.5, hindernis: 0.3, beleg: beleg() },
        brandschutz: None,
        unterbau: None,
    };
    let feld = solar::Vorgang::Feld { id: "buero-solarfeld".into(), name: "Solarfeld Ost-West".into(), angabe };
    p.solar_setzen(&[solar::Vorgang::Modul { modul }, feld]).map(|_| ())
}

// ---- Pläne ----

/// Plankopf für alle Grundrisse auf A2 im Maßstab 1:100.
fn plaene(p: &mut Plan) -> R<()> {
    geschoss(p, EG)?;
    let mut meta = p.book.meta.clone();
    (meta.format, meta.scale) = (1, 100);
    p.out.preview = Some(meta);
    p.approve_output()
}
