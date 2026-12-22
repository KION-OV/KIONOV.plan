//! BIM-18 · Abnahme Bestand und Schäden. Nur synthetische Werte.
//! Bericht: Plan-Rust/Test/BIM-18/Bestand.md
use super::*;
use crate::{app::Plan, detail::Book, kern::Doc, kern::Op};
use eframe::egui::Context;

const WAND: u32 = 101;
const TUER: u32 = 201;
const NEIGUNG: f64 = 0.012;
const VERSATZ: f64 = 0.008;
const DICKE: f64 = 0.30;

fn wand() -> Item {
    Item {
        id: WAND,
        kind: Kind::Wall,
        a: Pt::new(0., 0.),
        b: Pt::new(5., 0.),
        thick: DICKE,
        height: 2.8,
        sill: 0.,
        host: 0,
        back_swing: false,
    }
}
fn tuer() -> Item {
    Item {
        id: TUER,
        kind: Kind::Door,
        a: Pt::new(0.8, 0.),
        b: Pt::new(1.7, 0.),
        thick: 0.08,
        height: 2.1,
        sill: 0.,
        host: WAND,
        back_swing: false,
    }
}
fn plan() -> Box<Plan> {
    plan_in(&Context::default())
}
fn plan_in(ctx: &Context) -> Box<Plan> {
    let mut p = Box::new(Plan::new(ctx));
    p.load_project(Doc { items: vec![wand(), tuer()] }, Book::default(), "BIM-18 Bestand");
    p
}
fn quelle(datum: &str) -> Quelle {
    Quelle {
        art: Herkunft::Aufmass,
        beleg: "Blatt 3".into(),
        datum: datum.into(),
    }
}
/// Wahre Fläche plus ein fest vorgegebenes Rauschen von höchstens 0,8 mm.
fn messung() -> Vec<Messpunkt> {
    let rauschen = [0.0006, -0.0008, 0.0003, -0.0002, 0.0008, -0.0005];
    let mut out = Vec::new();
    let mut i = 0;
    for station in [0.4, 2.5, 4.6] {
        for hoehe in [0.2, 1.4, 2.6] {
            for seite in Seite::ALLE {
                let wahr = VERSATZ + (seite.q() - 0.5) * DICKE + NEIGUNG * hoehe;
                out.push(Messpunkt {
                    station,
                    hoehe,
                    seite,
                    lage: wahr + rauschen[i % rauschen.len()],
                });
                i += 1;
            }
        }
    }
    out
}
fn nische() -> Nische {
    Nische {
        mitte: 3.5,
        breite: 0.8,
        bruestung: 0.6,
        hoehe: 1.2,
        tiefe: 0.12,
        seite: Seite::Links,
    }
}
fn aufnahme() -> Vorgang {
    Vorgang::Aufnehmen {
        wand: WAND,
        messpunkte: messung(),
        nischen: vec![nische()],
        quelle: quelle("2026-12-14"),
    }
}
fn schaden() -> Vorgang {
    Vorgang::SchadenErfassen {
        wand: WAND,
        station: 3.5,
        hoehe: 0.4,
        seite: Seite::Links,
        kategorie: Kategorie::Feuchte,
        quelle: Quelle {
            art: Herkunft::Foto,
            beleg: "IMG-0042".into(),
            datum: "2026-12-14".into(),
        },
        notiz: "Feuchterand unter der Nische".into(),
    }
}
fn near(ist: f64, soll: f64, e: f64, was: &str) {
    assert!((ist - soll).abs() <= e, "{was}: Soll {soll:.6}, ist {ist:.6}");
}

/// Abnahme 1: Der Bestandsschnitt hält die Messwerte.
#[test]
fn abnahme_1_bestandsschnitt_haelt_messwerte() {
    let mut p = plan();
    p.bestand_ausfuehren(&[aufnahme(), schaden()]).unwrap();
    let b = p.book.bestand.befund(WAND).unwrap().clone();
    near(b.neigung, NEIGUNG, 0.0005, "Neigung");
    near(b.versatz, VERSATZ, 0.001, "Versatz");
    assert!(b.ausgleich().rest <= 0.001);
    // Schiefstellung bleibt im Modell und wird nicht begradigt.
    near(p.book.volumes.forms.0[&WAND].lean, b.neigung, 1e-12, "Modellneigung");
    let s = b.schnitt().unwrap();
    // Jeder Messpunkt liegt auf dem Rand der gezeichneten Schnittflächen.
    for m in &b.messpunkte {
        let u = s.rand(m.station, m.seite, m.hoehe).unwrap();
        near(u, m.lage, 0.002, &format!("Messpunkt {m:?}"));
    }
    // Nische: Rückwand parallel zur geneigten Fläche, 120 mm tief.
    for z in [0.7, 1.2, 1.7] {
        let flaeche = s.flaeche(3.5, Seite::Links, z);
        near(s.rand(3.5, Seite::Links, z).unwrap(), flaeche - 0.12, 1e-9, "Nischenrückwand");
        near(s.rand(3.5, Seite::Rechts, z).unwrap(), s.flaeche(3.5, Seite::Rechts, z), 1e-9, "Gegenseite");
    }
    near(s.rand(3.5, Seite::Links, 0.3).unwrap(), s.flaeche(3.5, Seite::Links, 0.3), 1e-9, "unter der Nische");
    // Fläche des Schnitts: ohne Nische Dicke × Höhe, mit Nische weniger Tiefe × Höhe.
    near(s.schnitt(3.0).area(), DICKE * 2.8, 1e-9, "volle Wand");
    near(s.schnitt(3.5).area(), DICKE * 2.8 - 0.12 * 1.2, 1e-9, "Wand mit Nische");
    // Durch die Tür bleibt nur der Sturz.
    near(s.schnitt(1.2).area(), DICKE * 0.7, 1e-9, "Sturz");
    // Schaden sitzt auf der Bestandsfläche und erscheint im Schnitt der Nische.
    let d = &p.book.bestand.schaeden[&1];
    let soll = s.punkt(3.5, s.flaeche(3.5, Seite::Links, 0.4));
    near(d.ort.punkt.dist(soll), 0., 1e-12, "Schadensort");
    assert_eq!(ansicht::schaeden_im_schnitt(&p.book.bestand, WAND, 3.5), vec![1]);
    // Speichern und Laden halten den Befund unverändert.
    let json = serde_json::to_string(&p.book.bestand).unwrap();
    let neu: Bestand = serde_json::from_str(&json).unwrap();
    assert_eq!(neu, p.book.bestand);
}

/// Abnahme 2: Eine begradigte Neubauvariante verändert den Befund nicht.
#[test]
fn abnahme_2_begradigte_neubauvariante_aendert_befund_nicht() {
    let mut p = plan();
    p.bestand_ausfuehren(&[aufnahme(), schaden()]).unwrap();
    let befund = p.book.bestand.clone();
    let schnitt = |b: &Bestand| {
        let s = b.befund(WAND).unwrap().schnitt().unwrap();
        [0.4, 2.5, 3.5, 4.6]
            .iter()
            .flat_map(|&st| {
                let s = &s;
                [0.2, 1.2, 2.6].iter().flat_map(move |&z| {
                    Seite::ALLE.map(|seite| s.rand(st, seite, z).unwrap())
                })
            })
            .collect::<Vec<_>>()
    };
    let vorher = schnitt(&befund);
    let mit_bestand = p.book.clone();
    // Neubauvariante: Wand lotrecht stellen ...
    p.bestand_ausfuehren(&[Vorgang::Begradigen { wand: WAND }]).unwrap();
    assert!(!p.book.volumes.forms.0.contains_key(&WAND));
    assert_eq!(p.book.bestand, befund);
    // ... dann verschieben und verstärken wie im Entwurf.
    let mut neu = wand();
    neu.a = Pt::new(0., 0.05);
    neu.b = Pt::new(5., 0.05);
    neu.thick = 0.365;
    assert!(p.execute(&[Op::Set { item: neu }]));
    assert_eq!(p.book.bestand, befund);
    assert_eq!(schnitt(&p.book.bestand), vorher);
    // Auch die BIM-10-Fachoperation am Modell lässt den Befund stehen.
    let form = crate::baukoerper::wandform::Profile {
        lean: 0.02,
        ..Default::default()
    };
    p.wandform_setzen(WAND, Some(form), false).unwrap();
    p.wandform_setzen(WAND, None, false).unwrap();
    assert_eq!(p.book.bestand, befund);
    // Selbst der Abbruch der Wand im Entwurf lässt Befund und Schäden stehen.
    assert!(p.execute(&[Op::Delete { id: WAND }]));
    assert_eq!(p.book.bestand, befund);
    // Die Neubauwand ist weg, der Bestand ist noch nachvollziehbar.
    assert!(p.bestand_ausfuehren(&[Vorgang::InsModell { wand: WAND }]).is_err());
    // Rücknahme bis zum Bestand im Modell.
    for _ in 0..5 {
        p.history(false);
    }
    assert_eq!(p.book, mit_bestand);
    near(p.book.volumes.forms.0[&WAND].lean, befund.waende[&WAND].neigung, 1e-12, "Modellneigung");
}

/// Bedienung und Agent nutzen dieselbe Fachoperation mit demselben Ergebnis.
#[test]
fn json_und_bedienung_ergeben_denselben_stand() {
    let mut a = plan();
    let mut b = plan();
    a.bestand_ausfuehren(&[aufnahme()]).unwrap();
    b.bestand_json(&serde_json::to_string(&aufnahme()).unwrap()).unwrap();
    a.bestand_ausfuehren(&[schaden()]).unwrap();
    b.bestand_json(
        r#"{"vorgang":"schaden_erfassen","wand":101,"station":3.5,"hoehe":0.4,"seite":"links",
            "kategorie":"feuchte","quelle":{"art":"foto","beleg":"IMG-0042","datum":"2026-12-14"},
            "notiz":"Feuchterand unter der Nische"}"#,
    )
    .unwrap();
    assert_eq!(a.book, b.book);
    assert!(b.bestand_json(r#"{"vorgang":"schaden_erfassen","wand":101}"#).is_err());
    assert!(b.bestand_json(r#"{"vorgang":"loeschen_alles"}"#).is_err());
    assert_eq!(a.book, b.book);
}

/// Schadensstand mit Datum, Kategorie, Entfernen und Rücknahme.
#[test]
fn schadensstand_und_ruecknahme() {
    let mut p = plan();
    p.bestand_ausfuehren(&[aufnahme(), schaden(), schaden()]).unwrap();
    assert_eq!(p.book.bestand.schaeden.len(), 2);
    let vorher = p.book.clone();
    p.bestand_ausfuehren(&[Vorgang::SchadenStand {
        schaden: 2,
        stand: Stand::Beauftragt,
        datum: "2026-12-18".into(),
    }])
    .unwrap();
    let s = &p.book.bestand.schaeden[&2];
    assert_eq!((s.stand, s.geaendert.as_str()), (Stand::Beauftragt, "2026-12-18"));
    assert_eq!(s.quelle.datum, "2026-12-14");
    // Ungültiges Datum, gleicher Stand und unbekannte Nummer ändern nichts.
    let stand = p.book.clone();
    for v in [
        Vorgang::SchadenStand { schaden: 2, stand: Stand::Behoben, datum: "18.12.2026".into() },
        Vorgang::SchadenStand { schaden: 2, stand: Stand::Beauftragt, datum: "2026-12-19".into() },
        Vorgang::SchadenStand { schaden: 9, stand: Stand::Behoben, datum: "2026-12-19".into() },
    ] {
        assert!(p.bestand_ausfuehren(&[v]).is_err());
    }
    assert_eq!(p.book, stand);
    p.bestand_ausfuehren(&[
        Vorgang::SchadenKategorie { schaden: 1, kategorie: Kategorie::Schimmel },
        Vorgang::SchadenEntfernen { schaden: 2 },
    ])
    .unwrap();
    assert_eq!(p.book.bestand.schaeden.len(), 1);
    assert_eq!(p.book.bestand.schaeden[&1].kategorie, Kategorie::Schimmel);
    p.history(false);
    p.history(false);
    assert_eq!(p.book, vorher);
}

/// Unplausible Messung, zu tiefe Nische und Nische in der Tür werden
/// abgewiesen, ohne den Stand zu ändern.
#[test]
fn ungueltige_angaben_aendern_nichts() {
    let mut p = plan();
    let leer = p.book.clone();
    let mut krumm = messung();
    krumm[4].lage += 0.06;
    let mut tief = nische();
    tief.tiefe = 0.29;
    let mut tuer_nische = nische();
    tuer_nische.mitte = 1.2;
    for v in [
        Vorgang::Aufnehmen { wand: WAND, messpunkte: krumm, nischen: vec![], quelle: quelle("2026-12-14") },
        Vorgang::Aufnehmen { wand: WAND, messpunkte: messung(), nischen: vec![tief], quelle: quelle("2026-12-14") },
        Vorgang::Aufnehmen { wand: WAND, messpunkte: messung(), nischen: vec![tuer_nische], quelle: quelle("2026-12-14") },
        Vorgang::Aufnehmen { wand: WAND, messpunkte: messung(), nischen: vec![], quelle: quelle("2026-13-01") },
        Vorgang::Aufnehmen { wand: 999, messpunkte: messung(), nischen: vec![], quelle: quelle("2026-12-14") },
        Vorgang::Messpunkt { wand: WAND, punkt: messung()[0] },
    ] {
        assert!(p.bestand_ausfuehren(&[v]).is_err());
    }
    assert_eq!(p.book, leer);
    // Ein später Fehler in einer Liste verwirft auch die gültigen Vorgänge davor.
    let fehler = Vorgang::SchadenStand { schaden: 7, stand: Stand::Behoben, datum: "2026-12-14".into() };
    assert!(p.bestand_ausfuehren(&[aufnahme(), fehler]).is_err());
    assert_eq!(p.book, leer);
    // Schaden außerhalb der Wand.
    p.bestand_ausfuehren(&[aufnahme()]).unwrap();
    let stand = p.book.clone();
    let mut weit = schaden();
    if let Vorgang::SchadenErfassen { station, .. } = &mut weit {
        *station = 7.;
    }
    assert!(p.bestand_ausfuehren(&[weit]).is_err());
    assert_eq!(p.book, stand);
}

/// Weitere Messpunkte und Nischen ändern den Ausgleich nachvollziehbar.
#[test]
fn messpunkt_und_nische_ergaenzen() {
    let mut p = plan();
    p.bestand_ausfuehren(&[Vorgang::Aufnehmen {
        wand: WAND,
        messpunkte: vec![],
        nischen: vec![],
        quelle: quelle("2026-12-14"),
    }])
    .unwrap();
    assert_eq!(p.book.bestand.waende[&WAND].neigung, 0.);
    assert!(!p.book.volumes.forms.0.contains_key(&WAND));
    for m in messung() {
        p.bestand_ausfuehren(&[Vorgang::Messpunkt { wand: WAND, punkt: m }]).unwrap();
    }
    let b = &p.book.bestand.waende[&WAND];
    near(b.neigung, NEIGUNG, 0.0005, "Neigung");
    // Messpunkte ändern den Befund, nicht das Modell. Übernahme ausdrücklich.
    assert!(!p.book.volumes.forms.0.contains_key(&WAND));
    p.bestand_ausfuehren(&[Vorgang::InsModell { wand: WAND }]).unwrap();
    near(p.book.volumes.forms.0[&WAND].lean, p.book.bestand.waende[&WAND].neigung, 1e-12, "Modell");
    p.bestand_ausfuehren(&[Vorgang::Nische { wand: WAND, nische: nische() }]).unwrap();
    p.bestand_ausfuehren(&[Vorgang::NischeEntfernen { wand: WAND, nummer: 0 }]).unwrap();
    assert!(p.book.bestand.waende[&WAND].nischen.is_empty());
    assert!(p.bestand_ausfuehren(&[Vorgang::NischeEntfernen { wand: WAND, nummer: 0 }]).is_err());
}

/// Grundriss, Inspektor und Bestandsschnitt laufen ohne Fehler durch.
#[test]
fn darstellung_grundriss_und_inspektor() {
    use eframe::egui::*;
    let ctx = Context::default();
    let mut p = plan_in(&ctx);
    p.bestand_ausfuehren(&[aufnahme(), schaden()]).unwrap();
    let mut formen = 0;
    let eingabe = || RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
        ..Default::default()
    };
    for _ in 0..2 {
        let _ = ctx.run(eingabe(), |c| {
            CentralPanel::default().show(c, |ui| p.bestand_eigenschaften(ui, WAND));
        });
    }
    let out = ctx.run(eingabe(), |c| {
        CentralPanel::default().show(c, |ui| {
            let r = Rect::from_min_size(pos2(0., 0.), vec2(800., 600.));
            let painter = ui.painter_at(r);
            p.bestand_zeichnen(&painter, pos2(100., 300.), 100.);
            p.bestand_eigenschaften(ui, WAND);
        });
    });
    for s in &out.shapes {
        if matches!(s.shape, epaint::Shape::Vec(_) | epaint::Shape::Path(_) | epaint::Shape::Circle(_)) {
            formen += 1;
        }
    }
    assert!(formen > 3, "Zu wenige Formen: {formen}");
    assert_eq!(p.book.bestand.schaeden.len(), 1);
    // Ohne Befund zeigt der Inspektor die Aufnahme an.
    let mut q = plan_in(&ctx);
    let _ = ctx.run(eingabe(), |c| {
        CentralPanel::default().show(c, |ui| q.bestand_eigenschaften(ui, WAND));
    });
    assert!(q.book.bestand.is_empty());
    assert_eq!(datum("2026-12-14"), Ok(()));
    assert!(datum("26-12-14").is_err());
    assert_eq!(ansicht::heute().len(), 10);
}

/// Mit `BIM18_BILDER=<Ordner>` schreibt der Test die Bilder des Berichts als
/// SVG: Grundriss mit Bestandsumriss, Nische und Schaden sowie den
/// Bestandsschnitt durch die Nische mit Messpunkten. Beide aus denselben
/// Funktionen wie Grundriss und Inspektor.
#[test]
fn bilder_fuer_bericht() {
    let Ok(ordner) = std::env::var("BIM18_BILDER") else { return };
    let mut p = plan();
    p.bestand_ausfuehren(&[aufnahme(), schaden()]).unwrap();
    p.bestand_ausfuehren(&[Vorgang::Begradigen { wand: WAND }]).unwrap();
    let b = p.book.bestand.befund(WAND).unwrap().clone();
    let s = b.schnitt().unwrap();
    let pfad = |v: &[(f64, f64)]| {
        v.iter()
            .enumerate()
            .map(|(i, (x, y))| format!("{}{x:.2},{y:.2}", if i == 0 { "M" } else { " L" }))
            .collect::<String>()
            + " Z"
    };
    // Grundriss, 160 px je Meter, Ursprung links oben mit Rand.
    let k = 160.;
    let g = |q: Pt| (60. + q.x * k, 140. - q.y * k);
    let w = wand();
    let h = w.thick / 2.;
    let modell = [Pt::new(0., -h), Pt::new(5., -h), Pt::new(5., h), Pt::new(0., h)].map(g);
    let kopf: Vec<_> = s.umriss(b.wand.height).into_iter().map(g).collect();
    let fuss: Vec<_> = s.umriss(0.).into_iter().map(g).collect();
    let n = s.nische_umriss(&b.nischen[0], 1.2).map(g);
    let d = &p.book.bestand.schaeden[&1];
    let (dx, dy) = g(d.ort.punkt);
    let (tx, ty) = (g(Pt::new(0.8, 0.)), g(Pt::new(1.7, 0.)));
    let grund = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="920" height="300" viewBox="0 0 920 300" font-family="Segoe UI, Arial" font-size="13">
<rect width="920" height="300" fill="#F7F8FA"/>
<path d="{m}" fill="#FFFFFF" stroke="#111827" stroke-width="2"/>
<rect x="{tx:.1}" y="{ty0:.1}" width="{tw:.1}" height="{th:.1}" fill="#F7F8FA" stroke="#111827"/>
<path d="{fu}" fill="none" stroke="#785630" stroke-width="1.2"/>
<path d="{ko}" fill="none" stroke="#785630" stroke-width="1.2" stroke-dasharray="6 4"/>
<path d="{ni}" fill="#ECE2D2" stroke="#785630" stroke-width="1.4"/>
<circle cx="{dx:.1}" cy="{dy:.1}" r="9" fill="#FFFFFF" stroke="#B42318" stroke-width="2"/>
<text x="{dx:.1}" y="{dyt:.1}" text-anchor="middle" fill="#B42318" font-size="11">F</text>
<text x="{dxs:.1}" y="{dys:.1}" fill="#B42318">S1</text>
<text x="60" y="30" fill="#111827" font-size="15" font-weight="600">Wand #101 · Grundriss · begradigte Neubauvariante mit Befund</text>
<text x="60" y="230" fill="#526278">Weiß: Neubauvariante lotrecht · Braun: Bestand am Wandfuß · gestrichelt: Bestand am Wandkopf ({ne} mm/m)</text>
<text x="60" y="252" fill="#526278">Nische links 0,80 × 1,20 m, 120 mm tief · S1 Feuchte, Foto IMG-0042, 2026-12-14, Erfasst</text>
</svg>"##,
        m = pfad(&modell),
        tx = tx.0,
        ty0 = tx.1 - h * k - 2.,
        tw = ty.0 - tx.0,
        th = w.thick * k + 4.,
        fu = pfad(&fuss),
        ko = pfad(&kopf),
        ni = pfad(&n),
        dyt = dy + 4.,
        dxs = dx + 12.,
        dys = dy - 10.,
        ne = format!("{:+.1}", b.neigung * 1000.).replace(".", ","),
    );
    let _ = ty;
    // Bestandsschnitt durch die Nische, 180 px je Meter.
    let k = 180.;
    let station = 3.5;
    let sec = s.schnitt(station);
    let z = |u: f64, h: f64| (320. - u * k, 570. - h * k);
    let mut teile = String::new();
    for part in &sec.parts {
        let v: Vec<_> = part.iter().map(|q| z(q[0], q[1])).collect();
        teile += &format!(r##"<path d="{}" fill="#D6CDC0" stroke="#111827" stroke-width="2"/>"##, pfad(&v));
    }
    let mut lote = String::new();
    for seite in Seite::ALLE {
        let u = s.flaeche(station, seite, 0.);
        let (a, b0) = (z(u, 0.), z(u, 2.8));
        lote += &format!(r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#526278" stroke-dasharray="5 4"/>"##, a.0, a.1, b0.0, b0.1);
    }
    let mut punkte = String::new();
    for m in b.messpunkte.iter().filter(|m| m.station == 2.5) {
        let (x, y) = z(m.lage, m.hoehe);
        let ist = s.rand(m.station, m.seite, m.hoehe).unwrap();
        let (tx, anchor) = if m.seite == Seite::Links { (x - 10., "end") } else { (x + 10., "start") };
        punkte += &format!(
            r##"<path d="M{:.1},{:.1} L{:.1},{:.1} M{:.1},{:.1} L{:.1},{:.1}" stroke="#00788C" stroke-width="2"/><text x="{tx:.1}" y="{:.1}" text-anchor="{anchor}" fill="#00788C" font-size="11">{} mm</text>"##,
            x - 5., y - 5., x + 5., y + 5., x - 5., y + 5., x + 5., y - 5., y + 4., format!("{:+.1}", (ist - m.lage) * 1000.).replace(".", ",")
        );
    }
    let (sx, sy) = z(s.rand(station, Seite::Links, 0.4).unwrap(), 0.4);
    let schnitt = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="640" height="640" viewBox="0 0 640 640" font-family="Segoe UI, Arial" font-size="13">
<rect width="640" height="640" fill="#F7F8FA"/>
<text x="20" y="28" fill="#111827" font-size="15" font-weight="600">Bestandsschnitt Wand #101 · Station 3,50 m</text>
<text x="20" y="48" fill="#526278">Blick A → B · links im Bild ist die linke Wandseite</text>
{lote}{teile}
<circle cx="{sx:.1}" cy="{sy:.1}" r="9" fill="#FFFFFF" stroke="#B42318" stroke-width="2"/>
<text x="{sx:.1}" y="{syt:.1}" text-anchor="middle" fill="#B42318" font-size="11">F</text>
<text x="{sxs:.1}" y="{sys:.1}" fill="#B42318">S1</text>
{punkte}
<text x="20" y="600" fill="#526278">Kreuze: Messpunkte bei Station 2,50 m mit Abstand zum Schnittrand.</text>
<text x="20" y="620" fill="#526278">Gestrichelt: lotrechte Neubauvariante. Nische links 120 mm, Rückwand parallel.</text>
</svg>"##,
        syt = sy + 4.,
        sxs = sx - 34.,
        sys = sy - 10.,
    );
    let dir = std::path::Path::new(&ordner);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("Grundriss.svg"), grund).unwrap();
    std::fs::write(dir.join("Schnitt.svg"), schnitt).unwrap();
}
