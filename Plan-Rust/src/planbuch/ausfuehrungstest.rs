//! PLN-18 · Abnahme mit den Sollwerten aus `Test/PLN-18/Handrechnung.md`.
//! Die Blattart [`PROBE`] zeichnet ein vollständiges Blatt aus dem Modell. Ihr
//! Gegenstand nennt, was sie absichtlich weglässt oder falsch schreibt.
use super::ausfuehrungsblatt::{Ausfuehrung, Kopfangaben, Status};
use super::blattangaben::*;
use super::blattarten::{Angebot, Blattart, Verweis, Vorlage, Zeichnung};
use super::fassung::Freigabe;
use super::format::{einpassen, verteilen, Papier, FORMATE};
use super::planliste::Freigabestand;
use super::revision::{abgleichen, prepare, prepare_mit, Folge};
use super::vorpruefung::{self, Punkt};
use super::*;
use crate::ausfuehrung::{oeffnung, rohbau::Rohbau};
use crate::kern::Item;
use crate::text::schild::Abbildung;

const PROJEKT: &str = "Probehaus PLN-18";
/// Fenster 1 der Handrechnung.
const FENSTER: u32 = 11;

pub(crate) static PROBE: Blattart = Blattart {
    name: "pln18-probe",
    kuerzel: "X",
    massstaebe: &[50, 100],
    titel: |_, _, o| format!("Probe {o}").trim().into(),
    // Nur im eigenen Musterprojekt, damit andere Tests nichts davon sehen.
    angebot: |_, b| if b.meta.project == PROJEKT { vec![Angebot { objekt: String::new(), massstab: 50, im_satz: true }] } else { Vec::new() },
    zeichnen: probe,
    ausfuehrung: true,
};
fn probe(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let ohne = |t: &str| v.objekt.split(',').any(|x| x == t);
    let ab = Abbildung { null: Pos2::ZERO, je_m: vec2(v.mm(1.), v.mm(1.)) };
    let roh = Rohbau::lesen(v.doc, v.book);
    let mut z = Zeichnung::default();
    let a = &mut z.angaben;
    a.grundriss = Some(Grundriss { ebene: 0, abbildung: ab, raeume: !ohne("rohbau") });
    if ohne("rohbau") {
        // Wie ein Fundamentplan: eine eigene Kante, keine Fenster.
        a.ohne_masse = true;
        z.bild.line(Pos2::ZERO, pos2(100., 0.), 0.5, 0);
        return Ok(z);
    }
    let lage = |p: Pt, r: Pt| p.x * r.x + p.y * r.y;
    for w in &roh.waende {
        z.bild.line(ab.bild(w.a), ab.bild(w.b), 0.5, 0);
        let s = w.quer.map(|q| lage(w.ort(0., q), w.v));
        a.ketten.push(Kette {
            name: format!("Wand {}", w.id),
            richtung: w.v,
            stationen: s.iter().map(|&bei| Station { bei, teile: vec![w.id] }).collect(),
            masse: vec![Some(Mass { wert: s[1] - s[0], ort: ab.bild(w.a) })],
            gesamt: None,
        });
    }
    for o in oeffnung::alle(v.doc, v.book, 0) {
        let u = (o.b - o.a) * o.a.dist(o.b).recip();
        let kante = |p: Pt| Station { bei: lage(p, u), teile: vec![o.id] };
        let eins = o.id == FENSTER;
        let mut stationen = vec![kante(o.a), kante(o.b)];
        if eins && ohne("kante") {
            stationen[0].teile.clear();
        }
        let ort = ab.bild(o.mitte());
        a.ketten.push(Kette {
            name: format!("Öffnung {}", o.nummer),
            richtung: u,
            stationen,
            masse: vec![(!eins || !ohne("mass")).then_some(Mass { wert: o.breite, ort })],
            gesamt: None,
        });
        a.oeffnungen.push(Oeffnungsangabe {
            id: o.id,
            ort,
            breite: Some(o.breite),
            hoehe: Some(o.hoehe),
            bruestung: match eins {
                true if ohne("bruestung") => None,
                true if ohne("bruestung-genau") => Some(o.bruestung + 0.025),
                _ => Some(o.bruestung),
            },
        });
        // Breite und Höhe stehen am Fenster, damit ein neues Maß das Blatt ändert.
        let text = format!("{} · {:.3}/{:.3}", o.nummer, o.breite, o.hoehe);
        z.bild.text(ort.x, ort.y, &text, if eins && ohne("schrift") { 1.8 } else { 2.5 }, 0, false, 0);
    }
    let raeume = crate::raeume::im_projekt(v.doc, v.book, 0);
    for (r, s) in raeume.iter().zip(crate::raumdaten::stamps(v.book, 0, &raeume)) {
        a.raeume.push(Raumangabe {
            schluessel: s.key,
            name: s.info.name,
            ort: ab.bild(r.mitte),
            boden: (!ohne("boden")).then(|| "BO 01".into()),
            wand: Some("WB 01".into()),
            decke: Some("DB 01".into()),
        });
    }
    let schicht = |name: &str, mm: f64| Schicht { name: name.into(), dicke: Some(mm / 1000.) };
    let innen = if ohne("stoff") { "Sonderstein" } else { "Kalkgipsputz" };
    a.aufbauten.push(Aufbau { kuerzel: "AW 01".into(), name: "Mauerwerk 175".into(), schichten: vec![schicht("Mauerwerk", 175.), schicht(innen, 15.)] });
    a.legende.push(Legende::kuerzel("BRH", "Brüstungshöhe"));
    if ohne("verweis") {
        z.verweise.push(Verweis { ort: Pos2::ZERO, ziel: Source::Section(0), marke: Some("A".into()) });
    }
    Ok(z)
}

fn wand(id: u32, a: [f64; 2], b: [f64; 2]) -> Item {
    Item { id, kind: Kind::Wall, a: Pt::new(a[0], a[1]), b: Pt::new(b[0], b[1]), thick: 0.36, ..Default::default() }
}
fn offen(id: u32, kind: Kind, host: u32, a: [f64; 2], b: [f64; 2]) -> Item {
    let (height, sill) = if kind == Kind::Window { (1.26, 0.875) } else { (2.1, 0.) };
    Item { id, kind, host, height, sill, a: Pt::new(a[0], a[1]), b: Pt::new(b[0], b[1]), ..Default::default() }
}
/// Ein Raum, zwei Fenster und eine Tür. Alle Angaben im Plankopf sind da.
pub(super) fn haus() -> Plan {
    let mut p = Plan::new(&Context::default());
    p.doc = Doc {
        items: vec![
            wand(1, [0., 6.], [8.24, 6.]),
            wand(2, [8.24, 6.], [8.24, 0.]),
            wand(3, [8.24, 0.], [0., 0.]),
            wand(4, [0., 0.], [0., 6.]),
            offen(FENSTER, Kind::Window, 1, [1.135, 6.], [2.145, 6.]),
            offen(12, Kind::Window, 1, [4.885, 6.], [6.895, 6.]),
            offen(13, Kind::Door, 3, [3., 0.], [2., 0.]),
        ],
    };
    p.book = Book::default();
    for id in 1..=4 {
        p.book.walls.insert(id, Default::default());
    }
    p.book.meta.project = PROJEKT.into();
    p.book.meta.date = "2026-12-29".into();
    p.book.meta.revision = "A".into();
    p.book.meta.lang = 0;
    p.book.analysis = crate::analyse::Settings::example();
    let mut site = serde_json::to_value(crate::gelaende::Site::default()).unwrap();
    site["datum"] = 262.5.into();
    p.book.site = serde_json::from_value(site).unwrap();
    p.book.sheets.kopf = Kopfangaben { bauherrschaft: "Familie Beispiel".into(), gezeichnet: "M. Beispiel".into(), hinweise: Vec::new() };
    p.sheets = Default::default();
    p
}
/// Ein Blatt A1 mit der Probe.
pub(super) fn blatt(objekt: &str) -> Sheet {
    let views = vec![View::new(Source::Fach(PROBE.name.into(), objekt.into()), &Book::default(), 100., 100., 50)];
    let papier = Papier { format: 2, laenger: 0 };
    Sheet { nr: "X-01".into(), name: "Probe".into(), index: "A".into(), views, ausfuehrung: Some(Ausfuehrung { papier, freigabe: None }), ..Default::default() }
}
fn mit(objekt: &str) -> (Plan, layout::Layout) {
    let mut p = haus();
    p.book.sheets.pages = vec![blatt(objekt)];
    p.book.sheets.validate().unwrap();
    let l = layout::compose(&p.doc, &p.book, &p.book.sheets, 0).unwrap();
    assert!(l.errors.is_empty(), "{:?}", l.errors);
    (p, l)
}
fn hat(l: &layout::Layout, text: &str) -> bool {
    l.page.d.marks.iter().any(|m| matches!(m, Mark::Text(_, t, ..) if t.contains(text)))
}
fn arten(o: &[Punkt]) -> Vec<Befundart> {
    o.iter().map(|x| x.befund.art).collect()
}
fn person() -> Freigabe {
    Freigabe::neu("Mara Beispiel").unwrap()
}
fn nah(ist: &[f32], soll: &[f32]) {
    assert!(ist.len() == soll.len() && ist.iter().zip(soll).all(|(a, b)| (a - b).abs() < 0.01), "{ist:?} statt {soll:?}");
}
fn papier(name: &str, laenger: u32) -> Papier {
    Papier { format: FORMATE.iter().position(|f| f.0 == name).unwrap(), laenger }
}

#[test]
fn blattmasse_plankopf_und_faltung_wie_von_hand_gerechnet() {
    let kanten = |r: Rect| [r.left(), r.right(), r.top(), r.bottom()];
    for (name, groesse, kopf, flaeche, x, y) in [
        ("A3", [420., 297.], [230., 410., 182., 287.], [25., 225., 15., 282.], &[125., 230.][..], &[][..]),
        ("A2", [594., 420.], [404., 584., 305., 410.], [25., 399., 15., 405.], &[210., 402.], &[123.]),
        ("A1", [841., 594.], [651., 831., 479., 584.], [25., 646., 15., 579.], &[210., 335.5, 461., 651.], &[297.]),
        ("A0", [1189., 841.], [999., 1179., 726., 831.], [25., 994., 15., 826.], &[210., 319.5, 429., 619., 809., 999.], &[544., 247.]),
    ] {
        let p = papier(name, 0);
        nah(&[p.groesse().x, p.groesse().y], &groesse);
        nah(&kanten(p.plankopf()), &kopf);
        nah(&kanten(p.zeichenflaeche()), &flaeche);
        nah(&p.falten_x(), x);
        nah(&p.falten_y(), y);
    }
}
#[test]
fn verlaengerte_blaetter_enden_gefaltet_auf_a4() {
    let b = 110.25;
    for (name, n, felder) in [
        ("A2", 1, &[210., 97., 97., 190., 190.][..]),
        ("A1", 1, &[210., b, b, b, b, 190., 190.]),
        ("A1", 2, &[210., 125.5, 125.5, 190., 190., 190., 190.]),
        ("A2", 2, &[210., 96., 96., 96., 96., 190., 190.]),
    ] {
        nah(&papier(name, n).felder(), felder);
    }
    for format in 0..FORMATE.len() {
        for laenger in 0..=5 {
            let p = Papier { format, laenger };
            if !p.gueltig() {
                continue;
            }
            let f = p.felder();
            let gefaltet: f32 = f.iter().enumerate().map(|(i, b)| if i % 2 == 0 { *b } else { -b }).sum();
            nah(&[f.iter().sum(), gefaltet], &[p.groesse().x, 210.]);
            // Der Plankopf liegt ungefaltet im letzten Feld.
            assert!(p.falten_x().last().unwrap() <= &(p.plankopf().left() + 0.01), "{}", p.name());
        }
    }
    assert!(!papier("A3", 1).gueltig() && !papier("A1", 6).gueltig());
}
#[test]
fn zeichnung_waehlt_das_kleinste_blatt_und_steht_in_der_mitte() {
    for (g, name, laenger, ort) in [
        ([300., 250.], "A2", 0, [62., 85.]),
        ([600., 500.], "A1", 0, [35.5, 47.]),
        ([700., 500.], "A1", 1, [80.5, 47.]),
        ([900., 700.], "A0", 0, [59.5, 70.5]),
    ] {
        let (p, orte) = einpassen(&[vec2(g[0], g[1])], |_| true).unwrap();
        assert_eq!(p, papier(name, laenger), "{g:?}");
        nah(&[orte[0].x, orte[0].y], &ort);
    }
    let (p, orte) = einpassen(&[vec2(280., 200.), vec2(280., 220.)], |_| true).unwrap();
    assert_eq!(p, papier("A1", 0));
    nah(&[orte[0].x, orte[0].y, orte[1].x, orte[1].y], &[52.5, 187., 338.5, 187.]);
    assert!(einpassen(&[vec2(100., 900.)], |_| true).is_none());
    assert!(verteilen(&[vec2(201., 100.)], papier("A3", 0).zeichenflaeche()).is_none());
    // Reicht die rechte Spalte nicht, folgt das nächste Blatt.
    let (p, _) = einpassen(&[vec2(300., 250.)], |p| p.format >= 2).unwrap();
    assert_eq!(p, papier("A1", 0));
}

/// Außenwand Süd aus der Handrechnung. `felder` sind die geschriebenen Maße.
fn sued(stationen: &[(f64, u32)], felder: &[Option<f64>]) -> Blattangaben {
    let mass = |wert| Mass { wert, ort: pos2(1., 2.) };
    let k = Kette {
        name: "Süd".into(),
        richtung: Pt::new(1., 0.),
        stationen: stationen.iter().map(|&(bei, id)| Station { bei, teile: vec![id] }).collect(),
        masse: felder.iter().map(|f| f.map(mass)).collect(),
        gesamt: Some(mass(8.24)),
    };
    let zu_messen = [(11, 1.135), (11, 2.145), (12, 4.885), (12, 6.895)]
        .map(|(teil, bei)| Messstelle { was: format!("Fenster {teil} bei {bei}"), richtung: Pt::new(1., 0.), bei, teil, ort: Pos2::ZERO, ziel: None });
    Blattangaben { ketten: vec![k], zu_messen: zu_messen.into(), ..Default::default() }
}
fn befunde(a: &Blattangaben) -> Vec<(Befundart, String)> {
    let q = Source::Fach(PROBE.name.into(), String::new());
    vorpruefung::ansicht(&Doc::default(), &Book::default(), &q, &Drawing::default(), a).into_iter().map(|b| (b.art, b.text)).collect()
}
#[test]
fn masskette_meldet_jede_luecke_und_jede_falsche_zahl() {
    use Befundart::{Kette, Mass};
    const S: [(f64, u32); 6] = [(0., 1), (1.135, 11), (2.145, 11), (4.885, 12), (6.895, 12), (8.24, 1)];
    let m = [1.135, 1.01, 2.74, 2.01, 1.345].map(Some);
    assert_eq!(befunde(&sued(&S, &m)), []);

    let mut ohne = m;
    ohne[2] = None;
    assert_eq!(befunde(&sued(&S, &ohne)), [(Mass, "Süd: Im 3. Feld fehlt das Maß 2,740 m.".to_owned())]);

    let mut falsch = m;
    falsch[2] = Some(2.75);
    assert_eq!(
        befunde(&sued(&S, &falsch)),
        [
            (Kette, "Süd: Im 3. Feld steht 2,750 m statt 2,740 m.".to_owned()),
            (Kette, "Süd: Die Kette ergibt 8,250 m statt 8,240 m.".to_owned()),
        ]
    );

    // Die Kante bei 4,885 ist nicht mehr bemaßt, die Kette schließt trotzdem.
    let kurz = [S[0], S[1], S[2], S[4], S[5]];
    let felder = [1.135, 1.01, 4.75, 1.345].map(Some);
    assert_eq!(befunde(&sued(&kurz, &felder)), [(Mass, "Fenster 12 bei 4.885 steht in keiner Maßkette.".to_owned())]);

    // Eine Rundung auf 1 mm ist kein Fehler, 2 mm schon.
    let mut rund = m;
    rund[0] = Some(1.136);
    assert_eq!(befunde(&sued(&S, &rund)), []);
    rund[0] = Some(1.137);
    assert_eq!(befunde(&sued(&S, &rund)).len(), 2);
}

#[test]
fn vollstaendiges_blatt_hat_keinen_offenen_punkt() {
    let (_, l) = mit("");
    let texte: Vec<_> = l.offen.iter().map(|x| &x.befund.text).collect();
    assert!(texte.is_empty(), "{texte:?}");
    assert_eq!(l.status, Some(Status::ZurPruefung));
    assert!(hat(&l, "ZUR PRÜFUNG") && !hat(&l, "VORABZUG"));
    for t in ["Familie Beispiel", "M. Beispiel", "X-01", "1:50", "Ausführungsplan", "Übersicht", "Legende", "BRH", "AW 01", "262,50"] {
        assert!(hat(&l, t), "{t} fehlt auf dem Blatt");
    }
}
/// Die Abnahme: entferntes Maß, fehlende Brüstung, unbekannter Baustoff.
#[test]
fn jeder_eingriff_wird_vor_der_ausgabe_gemeldet() {
    use Befundart::*;
    let fenster = Some(Ziel::Bauteil { ebene: 0, id: FENSTER });
    for (eingriff, art, text, ziel) in [
        ("mass", Mass, "Im 1. Feld fehlt das Maß 1,010 m.", fenster.clone()),
        ("kante", Mass, "Eine Kante steht in keiner Maßkette.", fenster.clone()),
        ("bruestung", Oeffnung, "Brüstung fehlt.", fenster.clone()),
        ("bruestung-genau", Oeffnung, "Brüstung 900 mm weicht um 25 mm vom Modell ab.", fenster),
        ("stoff", Baustoff, "Der Baustoff „Sonderstein“ ist unbekannt", None),
        ("verweis", Verweis, "Verweis A:", None),
        ("schrift", Schrift, "1 Text ist kleiner als 2 mm.", None),
    ] {
        let (p, l) = mit(eingriff);
        assert_eq!(arten(&l.offen), [art], "{eingriff}: {:?}", l.offen);
        let b = &l.offen[0].befund;
        assert!(b.text.contains(text), "{eingriff}: {}", b.text);
        assert_eq!(b.ziel, ziel, "{eingriff}");
        assert_eq!(l.offen[0].ansicht, Some(0));
        assert_eq!(l.status, Some(Status::Vorabzug(1)));
        assert!(hat(&l, "VORABZUG"), "{eingriff}");
        // Die Stelle liegt auf der Zeichnung.
        if let Some(ort) = b.ort {
            assert!(l.windows[0].rect.contains(ort), "{eingriff}: {ort:?}");
        }
        // Freigeben lässt sich das Blatt so nicht.
        let e = prepare_mit(&p.doc, &p.book, &p.book.sheets, &person(), &["X-01".to_owned()].into()).err().unwrap();
        assert!(e.contains("offenen Punkten"), "{e}");
    }
    let (_, l) = mit("boden");
    assert_eq!(arten(&l.offen), [Aufbau]);
    assert!(l.offen[0].befund.text.ends_with("Aufbau offen für Boden."));
    assert!(matches!(&l.offen[0].befund.ziel, Some(Ziel::Raum { ebene: 0, .. })));
    assert_eq!(mit("mass,bruestung,stoff").1.status, Some(Status::Vorabzug(3)));
}
#[test]
fn oeffnung_ohne_hoehe_wand_ohne_aufbau_und_leerer_plankopf() {
    let mut p = haus();
    p.book.sheets.pages = vec![blatt("")];
    p.book.walls.remove(&2);
    p.book.sheets.kopf = Default::default();
    p.book.meta.author = "–".into();
    p.book.site = Default::default();
    p.book.analysis = Default::default();
    let l = layout::compose(&p.doc, &p.book, &p.book.sheets, 0).unwrap();
    let hat = |t: &str| l.offen.iter().any(|x| x.befund.text.contains(t));
    for t in ["Wand 02: Der Aufbau ist nicht festgelegt.", "Die Bauherrschaft fehlt.", "„Gezeichnet“ fehlt.", "Die Nordrichtung fehlt.", "absolute Höhe"] {
        assert!(hat(t), "{t}: {:?}", l.offen);
    }
    p.doc.items[4].height = 0.;
    let l = layout::compose(&p.doc, &p.book, &p.book.sheets, 0).unwrap();
    assert!(l.offen.iter().any(|x| x.befund.text.ends_with("Höhe ist im Modell offen.")), "{:?}", l.offen);
}
/// PLN-15: Fundament- und Schalplan bemaßen keine Fenster.
#[test]
fn rohbaublatt_meldet_keine_fehlenden_fenster() {
    let (_, l) = mit("rohbau");
    assert!(l.offen.is_empty(), "{:?}", l.offen);
    assert_eq!(l.status, Some(Status::ZurPruefung));
}
/// Eine Entwurfszeichnung bringt keine prüfbaren Maße mit.
#[test]
fn entwurf_auf_einem_ausfuehrungsblatt_bleibt_vorabzug() {
    let mut p = haus();
    let mut s = blatt("");
    s.views[0] = View::new(Source::Plan(0), &p.book, 100., 100., 50);
    p.book.sheets.pages = vec![s];
    let l = layout::compose(&p.doc, &p.book, &p.book.sheets, 0).unwrap();
    assert!(l.offen.iter().any(|x| x.befund.text.starts_with("Entwurfszeichnung")));
    assert!(matches!(l.status, Some(Status::Vorabzug(_))));
}

#[test]
fn freigeben_kann_nur_eine_person_und_nur_diesen_inhalt() {
    let (mut p, _) = mit("");
    let frei: BTreeSet<String> = ["X-01".to_owned()].into();
    // Eine gewöhnliche Ausgabe gibt nichts zur Ausführung frei.
    let r = prepare(&p.doc, &p.book, &p.book.sheets, &person()).unwrap();
    assert!(r.sheets.pages[0].ausfuehrung.as_ref().unwrap().freigabe.is_none());
    p.book.sheets = r.sheets;
    let status = |p: &Plan| layout::compose(&p.doc, &p.book, &p.book.sheets, 0).unwrap().status.unwrap();
    assert_eq!(status(&p), Status::ZurPruefung);

    let r = prepare_mit(&p.doc, &p.book, &p.book.sheets, &person(), &frei).unwrap();
    assert!(r.notes.iter().any(|n| n == "X-01 · Index A · Zur Ausführung freigegeben"), "{:?}", r.notes);
    p.book.sheets = r.sheets;
    p.book.sheets.validate().unwrap();
    let soll = Status::Freigegeben { person: "Mara Beispiel".into(), datum: "2026-12-29".into() };
    assert_eq!(status(&p), soll);

    // Eine andere Zeichnung, ein anderer Platz oder ein anderer Plankopf hat
    // diese Person nicht gesehen.
    let gut = p.book.sheets.clone();
    p.book.sheets.pages[0].views[0].x += 5.;
    assert_eq!(status(&p), Status::ZurPruefung);
    p.book.sheets = gut.clone();
    p.book.sheets.kopf.bauherrschaft = "Familie Muster".into();
    assert_eq!(status(&p), Status::ZurPruefung);
    p.book.sheets = gut.clone();
    p.doc.items[4].height = 1.385;
    assert_eq!(status(&p), Status::ZurPruefung);
    let a = abgleichen(&p.doc, &p.book, &p.book.sheets).unwrap();
    assert_eq!((a[0].folge, a[0].index.as_str()), (Folge::Inhalt, "B"));
    let r = prepare(&p.doc, &p.book, &p.book.sheets, &person()).unwrap();
    assert!(r.sheets.pages[0].ausfuehrung.as_ref().unwrap().freigabe.is_none());
    assert!(r.notes.iter().any(|n| n.ends_with("Die frühere Freigabe gilt nicht mehr")));

    // Für den Agenten gibt es keinen Auftrag zur Freigabe.
    assert!(Auftrag::aus_json(r#"{"auftrag":"freigeben","blatt":"X-01"}"#).is_err());
}

#[test]
fn ausfuehrungssatz_mit_planliste_in_einem_schritt() {
    let mut p = haus();
    let vorher = p.book.sheets.clone();
    let a = Auftrag::aus_json(r#"{"auftrag":"ausfuehrungssatz"}"#).unwrap();
    assert_eq!(a, Auftrag::Ausfuehrungssatz);
    let text = a.ausfuehren(&mut p).unwrap();
    let s = &p.book.sheets;
    // Neben der Probe zeichnen auch die übrigen Blattarten das Haus. Die
    // Planliste steht vorn, die Probe als letzte Blattart hinten.
    let nummern: Vec<_> = s.pages.iter().map(|p| p.nr.as_str()).collect();
    assert_eq!(text, format!("{} Ausführungspläne angelegt · {}.", nummern.len(), nummern.join(", ")));
    assert_eq!((nummern[0], *nummern.last().unwrap()), ("P-01", "X-01"));
    for nr in ["AG-01", "FE-01", "FE-02", "TU-01"] {
        assert!(nummern.contains(&nr), "{nr} fehlt: {text}");
    }
    // Das Haus ist bei 1:50 rund 165 × 120 mm groß und füllt ein A3.
    assert_eq!(s.pages.last().unwrap().formatname(), "A3");
    let z = planliste::zeilen(s);
    assert_eq!(z.len(), s.pages.len());
    let x = z.last().unwrap();
    assert_eq!((x.nr.as_str(), x.massstab.as_str(), x.index.as_str(), x.datum.as_deref()), ("X-01", "1:50", "A", None));
    assert_eq!(x.freigabe, Freigabestand::NichtAusgegeben);
    let l = layout::compose(&p.doc, &p.book, s, 0).unwrap();
    assert!(l.errors.is_empty() && l.offen.is_empty(), "{:?} {:?}", l.errors, l.offen);
    assert!(hat(&l, "X-01") && hat(&l, "nicht ausgegeben"));

    assert!(Auftrag::Ausfuehrungssatz.ausfuehren(&mut p).unwrap_err().contains("keine weiteren"));
    p.history(false);
    assert_eq!(p.book.sheets, vorher);
}
#[test]
fn einzelner_ausfuehrungsplan_von_hand_und_vom_agenten() {
    let mut p = haus();
    let a = Auftrag::aus_json(r#"{"auftrag":"ausfuehrungsblatt","zeichnung":"pln18-probe","gegenstand":""}"#).unwrap();
    let von_hand = Auftrag::Ausfuehrungsblatt { zeichnung: PROBE.name.into(), gegenstand: String::new() };
    assert_eq!(a, von_hand);
    a.ausfuehren(&mut p).unwrap();
    assert!(p.book.sheets.pages.iter().any(|p| p.nr == "X-01"));
    assert!(a.ausfuehren(&mut p).unwrap_err().contains("schon auf einem Blatt"));
    for (zeichnung, gegenstand) in [("lageplan", ""), ("gibt-es-nicht", ""), (PROBE.name, "fremd")] {
        assert!(Auftrag::Ausfuehrungsblatt { zeichnung: zeichnung.into(), gegenstand: gegenstand.into() }.ausfuehren(&mut p).is_err());
    }
}
#[test]
fn planliste_folgt_jedem_neuen_index() {
    let mut p = haus();
    Auftrag::Ausfuehrungsblatt { zeichnung: PROBE.name.into(), gegenstand: String::new() }.ausfuehren(&mut p).unwrap();
    p.book.sheets = prepare(&p.doc, &p.book, &p.book.sheets, &person()).unwrap().sheets;
    let z = planliste::zeilen(&p.book.sheets);
    assert_eq!((z[1].datum.as_deref(), &z[1].freigabe), (Some("2026-12-29"), &Freigabestand::Offen));
    let indizes = |p: &Plan| abgleichen(&p.doc, &p.book, &p.book.sheets).unwrap().into_iter().map(|a| a.index).collect::<Vec<_>>();
    assert_eq!(indizes(&p), ["A", "A"]);
    // Das Modell allein ändert die Planliste nicht. Erst das nachgeführte
    // Blatt bekommt einen neuen Index und mit ihm die Liste.
    p.doc.items[4].height = 1.385;
    Auftrag::Nachfuehren { blaetter: vec!["X-01".into()] }.ausfuehren(&mut p).unwrap();
    assert_eq!(indizes(&p), ["B", "B"]);
}
#[test]
fn papier_und_plankopf_von_hand_und_vom_agenten() {
    let mut p = haus();
    Auftrag::Ausfuehrungsblatt { zeichnung: PROBE.name.into(), gegenstand: String::new() }.ausfuehren(&mut p).unwrap();
    let a = r#"{"auftrag":"blattformat","blatt":"X-01","format":"A1","laenger":1}"#;
    assert_eq!(Auftrag::aus_json(a).unwrap().ausfuehren(&mut p).unwrap(), "X-01 liegt auf A1 + 190.");
    let v = &p.book.sheets.pages[1].views[0];
    let g = layout::groesse(&p.doc, &p.book, v, &p.book.sheets).unwrap();
    // Zeichenfläche 25 bis 836 und 15 bis 579, die Zeichnung in der Mitte.
    nah(&[v.x + g.x * 0.5, v.y + g.y * 0.5], &[430.5, 297.]);
    Auftrag::Blattformat { blatt: "X-01".into(), format: None, laenger: 0 }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.sheets.pages[1].formatname(), "A3");
    for (format, laenger) in [("A3", 1), ("A5", 0), ("A1", 6)] {
        assert!(Auftrag::Blattformat { blatt: "X-01".into(), format: Some(format.into()), laenger }.ausfuehren(&mut p).is_err());
    }
    let a = r#"{"auftrag":"plankopf","hinweise":["Höhen vor Ort prüfen.",""]}"#;
    Auftrag::aus_json(a).unwrap().ausfuehren(&mut p).unwrap();
    let k = &p.book.sheets.kopf;
    assert_eq!((k.bauherrschaft.as_str(), k.hinweise.len()), ("Familie Beispiel", 1));
    p.history(false);
    assert!(p.book.sheets.kopf.hinweise.is_empty());
}

/// Ältere Dateien kennen weder Papier noch Plankopf. Entwürfe bleiben gleich.
#[test]
fn bestehende_entwurfsblaetter_bleiben_unveraendert() {
    let mut p = Plan::new(&Context::default());
    p.sample_sheets();
    let v = serde_json::to_value(&p.book.sheets).unwrap();
    assert!(v.get("kopf").is_none());
    assert!(v["pages"].as_array().unwrap().iter().all(|p| p.get("ausfuehrung").is_none()));
    let alt: Sheets = serde_json::from_value(v).unwrap();
    assert_eq!(alt, p.book.sheets);
    let bild = |p: &Plan, ix| {
        let l = layout::compose(&p.doc, &p.book, &p.book.sheets, ix).unwrap();
        assert!(l.offen.is_empty() && l.status.is_none());
        (l.page.w, l.page.h, super::revision::digest(&format!("{:?}", l.page.d.marks)))
    };
    let vorher: Vec<_> = (0..4).map(|ix| bild(&p, ix)).collect();
    // Der Plankopf der Ausführungspläne gilt nicht für Entwürfe.
    p.book.sheets.kopf.bauherrschaft = "Familie Beispiel".into();
    assert_eq!((0..4).map(|ix| bild(&p, ix)).collect::<Vec<_>>(), vorher);
    // Der bisherige Plansatz nimmt keine Ausführungspläne auf.
    let mut p = haus();
    Auftrag::Ableiten { raum: None }.ausfuehren(&mut p).unwrap();
    assert!(p.book.sheets.pages.iter().all(|p| p.ausfuehrung.is_none()));
}
#[test]
fn ausgegebene_ausfuehrungsblaetter_bleiben_lesbar() {
    let (mut p, vorher) = mit("");
    p.book.sheets = prepare_mit(&p.doc, &p.book, &p.book.sheets, &person(), &["X-01".to_owned()].into()).unwrap().sheets;
    p.book.sheets.kopf.bauherrschaft = "Familie Muster".into();
    p.doc.items[4].height = 1.385;
    let f = super::fassung::Geoeffnet::aus_projekt(&p.book.sheets, 1).unwrap();
    let l = f.blatt(0).unwrap();
    assert_eq!((l.page.w, l.page.h), (vorher.page.w, vorher.page.h));
    assert!(hat(&l, "Familie Beispiel") && hat(&l, "FREIGEGEBEN") && !hat(&l, "Familie Muster"));
    // Die absolute Höhe bleibt auch ohne Gelände im gespeicherten Projekt.
    let (_, b) = crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert!((b.site.projektnull() - 262.5).abs() < 1e-9);
    // Gespeichert und wieder geöffnet ist es dasselbe Planbuch.
    let t = serde_json::to_string(&p.book.sheets).unwrap();
    assert_eq!(serde_json::from_str::<Sheets>(&t).unwrap(), p.book.sheets);
}
#[test]
fn ungueltige_angaben_kommen_nicht_ins_projekt() {
    let mut s = Sheets { pages: vec![blatt("")], ..Default::default() };
    s.validate().unwrap();
    s.kopf.hinweise = vec!["x".into(); 9];
    assert!(s.validate().is_err());
    s.kopf = Default::default();
    s.pages[0].ausfuehrung.as_mut().unwrap().papier = Papier { format: 0, laenger: 2 };
    assert!(s.validate().is_err());
}

/// Schreibt den ganzen Baustellensatz eines Gebäudes als PDF, damit man die
/// Blätter in Druckqualität ansehen kann. `KIONOV_AUSGABE` nennt den Ordner,
/// `KIONOV_HAUS` die Stelle in der Liste der Referenzgebäude. Danach kommen das
/// Prüfhaus für den Rohbau und die Fußbodenheizung.
#[test]
#[ignore = "schreibt Dateien, nur von Hand"]
fn baustellensatz_als_pdf() {
    use crate::{ausfuehrung::rohbauplan, fensterprobe::fussbodenbild, referenzgebaeude as referenz};
    let ordner = std::path::PathBuf::from(std::env::var_os("KIONOV_AUSGABE").expect("KIONOV_AUSGABE"));
    let nr: usize = std::env::var("KIONOV_HAUS").expect("KIONOV_HAUS").parse().unwrap();
    let mut p = match nr.checked_sub(referenz::LISTE.len()) {
        None => referenz::bauen(&referenz::LISTE[nr]).unwrap(),
        Some(0) => {
            let mut p = referenz::leer("Rohbau");
            rohbauplan::beispiel::laden(&mut p, true);
            p
        }
        _ => {
            let mut p = referenz::leer("Heizung");
            fussbodenbild::grundlage(&mut p, "Fußbodenheizung");
            fussbodenbild::alles(&mut p);
            p
        }
    };
    if nr == 0 {
        p.book = crate::ausfuehrung::installation::beispiel::angaben(&p.doc, &p.book).unwrap();
    }
    let start = std::time::Instant::now();
    let text = Auftrag::Ausfuehrungssatz.ausfuehren(&mut p).unwrap();
    println!("{nr}: {text} · {:.1} s", start.elapsed().as_secs_f64());
    // Nur die Ausführungspläne, die Entwurfsblätter bleiben weg.
    p.book.sheets.pages.retain(|s| s.ausfuehrung.is_some());
    p.book.sheets.ui = 0;
    for (i, s) in p.book.sheets.pages.iter().enumerate() {
        match layout::compose(&p.doc, &p.book, &p.book.sheets, i) {
            Ok(l) => println!("{nr}: {} {} · 1:{} · {} offen", s.nr, s.name, s.views[0].scale, l.offen.len()),
            Err(e) => println!("{nr}: {} {} · FEHLER {e}", s.nr, s.name),
        }
    }
    std::fs::write(ordner.join(format!("Satz-{nr}.pdf")), pdf(&p.doc, &p.book).unwrap()).unwrap();
    println!("{nr}: fertig nach {:.1} s", start.elapsed().as_secs_f64());
}

/// Linien und Blätter entstehen in einem Schritt und gehen gemeinsam
/// zurück.
#[test]
fn ausfuehrungssatz_legt_linien_und_blaetter_an() {
    use crate::referenzgebaeude as referenz;
    let mut p = referenz::bauen(&referenz::LISTE[0]).unwrap();
    let vorher = p.book.section_lines.clone();
    let text = Auftrag::Ausfuehrungssatz.ausfuehren(&mut p).unwrap();
    let neu: Vec<String> = p.book.section_lines.keys().filter(|k| !vorher.contains_key(*k)).cloned().collect();
    assert!(!neu.is_empty());
    for n in &neu {
        assert!(text.contains(n.as_str()), "{text}");
        let name = format!("Ausführungsschnitt  ·  {n}");
        assert!(p.book.sheets.pages.iter().any(|s| s.name == name), "{name} fehlt");
    }
    assert!(Auftrag::Ausfuehrungssatz.anwenden(&p.doc, &p.book).is_err(), "Der Satz ist vollständig");
    p.history(false);
    assert_eq!(p.book.section_lines, vorher);
    assert!(p.book.sheets.pages.iter().all(|s| s.ausfuehrung.is_none()));
}
