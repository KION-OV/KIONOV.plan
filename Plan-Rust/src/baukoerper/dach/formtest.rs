//! BIM-36 · Abnahme der Dachformen über 10 × 8 m. Die Sollwerte sind von Hand
//! gerechnet und stehen im Prüfblatt Plan-Rust/Test/BIM-36/Dachformen.md, die
//! unabhängige Gegenrechnung in Gegenpruefung.py. Alle Maße sind frei gewählte
//! Prüfwerte.
use super::flaechen::{hoehe, linien, Art};
use super::formauftrag::FACHAUFTRAG;
use super::wand::koepfe;
use super::wandtest::{geschlossen, near, plan, rechteck};
use super::*;
use crate::agent::fachauftraege::probe::{ablauf, operation, Fall};
use crate::app::Plan;
use crate::dacheinbau::{Art as Einbauart, Bezug, Einbau, Vorgang};
use serde_json::json;

pub(super) const T: f64 = 3.;
const NEU: [Form; 5] = [Form::Zelt, Form::Krueppelwalm, Form::Mansard, Form::Shed, Form::Tonne];

pub(super) fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}
fn grad(tan: f64) -> f64 {
    tan.atan().to_degrees()
}
fn zehn_mal_acht() -> Vec<Pt> {
    vec![pt(0., 0.), pt(10., 0.), pt(10., 8.), pt(0., 8.)]
}
fn l_umriss() -> Vec<Pt> {
    vec![pt(0., 0.), pt(8., 0.), pt(8., 2.), pt(12., 2.), pt(12., 8.), pt(0., 8.)]
}
/// Dach ohne Überstand, damit Dachrand und Hausflucht zusammenfallen.
pub(super) fn form(form: Form, neigung: f64, masse: Formmasse) -> Dach {
    let umriss = zehn_mal_acht();
    Dach {
        id: "dach-form".into(),
        name: "Dach 1".into(),
        level: "0".into(),
        traufe: T,
        ueberstand: 0.,
        typ: typ_fuer(form, false).into(),
        form,
        teile: umriss::teile_mit(&umriss, form, neigung, &masse).unwrap(),
        umriss,
        gauben: Vec::new(),
        ablaeufe: Vec::new(),
        flaechen: Vec::new(),
        waende: false,
        attika: None,
        traufholz: Default::default(),
    }
}
fn mansard(giebel: bool) -> Dach {
    let masse = Formmasse { hoehe: Some(2.), oben: Some(grad(2. / 3.)), giebel: Some(giebel), ..Default::default() };
    form(Form::Mansard, grad(2.), masse)
}
pub(super) fn tonnendach() -> Dach {
    form(Form::Tonne, 0.8f64.asin().to_degrees(), Formmasse::default())
}
fn sheds() -> Dach {
    form(Form::Shed, grad(0.4), Formmasse { sheds: Some(4), ..Default::default() })
}
/// Schleppgaube 1,60 × 1,00 m, 20 cm hinter dem Beginn der Fläche, 1 : 4.
fn gaube(kante: usize) -> Gaube {
    Gaube {
        id: String::new(),
        art: Gaubenart::Schlepp,
        teil: 0,
        kante,
        mitte: 5.,
        abstand: 0.2,
        breite: 1.6,
        hoehe: 1.,
        neigung: grad(0.25),
    }
}
fn laenge(d: &Dach, art: Art) -> f64 {
    linien(&d.flaechen().unwrap()).iter().filter(|l| l.art == art).map(|l| l.laenge()).sum()
}
/// Projekt mit genau diesem Dach.
pub(super) fn projekt(d: Dach) -> Plan {
    let mut p = plan(crate::beispiel::haus(), false);
    let level = p.book.identity.part("storey", 0);
    p.dach_setzen(Aenderung::Neu(Dach { level, ..d })).unwrap();
    p
}
pub(super) fn erstes(p: &Plan) -> &Dach {
    &daecher(&p.book)[0]
}
pub(super) fn wieder_geoeffnet(b: &Book) -> Book {
    serde_json::from_str(&serde_json::to_string(b).unwrap()).unwrap()
}

/// Fläche, First, Inhalt und jede Linienart gegen das Prüfblatt.
#[test]
fn jede_form_trifft_die_handrechnung() {
    let zelt = form(Form::Zelt, grad(0.75), Formmasse::default());
    let krueppel = form(Form::Krueppelwalm, 45., Formmasse { hoehe: Some(2.), ..Default::default() });
    let w2 = 2f64.sqrt();
    let w5 = 5f64.sqrt();
    // (Dach, Fläche, First über Traufe, Inhalt, Linien).
    let faelle: Vec<(Dach, f64, f64, f64, Vec<(Art, f64)>)> = vec![
        (zelt, 96.647_616, 3., 80., vec![(Art::Grat, 20. * w2), (Art::Traufe, 36.)]),
        (
            krueppel,
            80. * w2,
            4.,
            154.666_667,
            // First 6 m, Traufen zweimal 10 m und am Walm zweimal 4 m.
            vec![(Art::Grat, 13.856_406), (Art::First, 6.), (Art::Ortgang, 8. * w2), (Art::Traufe, 28.)],
        ),
        (
            mansard(true),
            116.832_422,
            4.,
            200.,
            vec![(Art::Grat, 0.), (Art::First, 10.), (Art::Knick, 20.), (Art::Traufe, 20.), (Art::Ortgang, 4. * (w5 + 13f64.sqrt()))],
        ),
        (
            mansard(false),
            129.243_033,
            4.,
            162.666_667,
            vec![(Art::Grat, 28.559_622), (Art::First, 2.), (Art::Knick, 28.), (Art::Traufe, 36.), (Art::Ortgang, 0.)],
        ),
        (
            sheds(),
            86.162_636,
            1.,
            40.,
            vec![(Art::Grat, 0.), (Art::First, 8.), (Art::Versatz, 24.), (Art::Traufe, 8.), (Art::Ortgang, 8. * 2.692_582)],
        ),
        // Aus dem Kreisbogen: 5 · 2 · arcsin 0,8 · 10 und 12,5 · (1,85459 − 0,96) · 10.
        // Bis zum Bogen als eigener Geometrie galten die 16 ebenen Streifen
        // mit 92,678 m² und 111,305 m³.
        (tonnendach(), 92.729_522, 2., 111.823_805, vec![(Art::Grat, 0.), (Art::Knick, 0.), (Art::First, 10.), (Art::Traufe, 20.)]),
    ];
    for (d, flaeche, first, inhalt, soll) in faelle {
        d.pruefen().unwrap();
        let m = d.mengen().unwrap();
        println!("{} · {} m² · First {} m · {} m³", d.form.titel(), m.dach, m.first, m.inhalt);
        near(m.grund, 80., 1e-6);
        near(m.dach, flaeche, 1e-4);
        near(m.first, first, 1e-6);
        near(m.inhalt, inhalt, 1e-4);
        for (art, l) in soll {
            println!("  {}", art.titel());
            near(laenge(&d, art), l, 1e-4);
        }
        // Der Dachkörper hat die Fläche der Mengen mal Dachdicke.
        // Am Tonnendach zählt je Körper der Bogen über seinem Streifen.
        let k = d.koerper().unwrap();
        let f = d.flaechen().unwrap();
        let netto = |(k, f): (&Body, &Flaeche)| if d.form == Form::Tonne { d.dachflaeche(f) } else { k.net() };
        let koerper: f64 = k.iter().zip(&f).map(|(k, f)| netto((k, f)) * k.depth).sum();
        near(koerper, m.dach * d.dachtyp().dicke(), 1e-6);
        assert!(k.iter().all(|k| (k.pitch - 90.).abs() > 14.), "{:?}", d.form);
    }
}

/// Mit Überstand bleibt die Traufe am Zeltdach ringsum gleich hoch und jeder
/// Grat läuft durch seine Hausecke.
#[test]
fn zeltdach_haelt_die_traufe_ringsum_auf_einer_hoehe() {
    let mut d = form(Form::Zelt, grad(0.75), Formmasse::default());
    d.ueberstand = 0.5;
    let f = d.flaechen().unwrap();
    // 0,50 m vor den langen Seiten, 0,625 m vor den kurzen.
    near(f.iter().map(Flaeche::grundflaeche).sum::<f64>(), 11.25 * 9., 1e-6);
    let l = linien(&f);
    let traufen: Vec<_> = l.iter().filter(|l| l.art == Art::Traufe).collect();
    assert_eq!(traufen.len(), 4);
    for t in traufen {
        near(t.za, T - 0.375, 1e-9);
        near(t.zb, T - 0.375, 1e-9);
    }
    let grate: Vec<_> = l.iter().filter(|l| l.art == Art::Grat).collect();
    assert_eq!(grate.len(), 4);
    for e in zehn_mal_acht() {
        assert!(grate.iter().any(|g| werkzeug::abstand(e, g.a, g.b) < 1e-9), "{e:?}");
        near(hoehe(&f, e * 0.999_999 + pt(5., 4.) * 0.000_001).unwrap(), T, 1e-4);
    }
}

/// Auch die Knicklinie am Mansarddach und die Trauflinie der Tonne liegen
/// genau in der Wandflucht.
#[test]
fn hoehen_an_ausgewaehlten_stellen() {
    let f = mansard(true).flaechen().unwrap();
    for (y, z) in [(0.5, 1.), (1., 2.), (2.5, 3.), (4., 4.), (7.5, 1.)] {
        near(hoehe(&f, pt(5., y)).unwrap(), T + z, 1e-9);
    }
    // Rund um Knick und First gibt es keine Lücke, auch nicht durch Rundung.
    for y in [1., 4., 7.] {
        for d in [-1e-12, -1e-15, 0., 1e-15, 1e-12] {
            assert!(hoehe(&f, pt(5., y + d)).is_some(), "Lücke bei y = {y} + {d:e}");
        }
    }
    // Die Ecken der Streifen liegen auf dem Kreis um (4 | −3) mit 5 m Radius.
    let f = tonnendach().flaechen().unwrap();
    assert_eq!(f.len(), 16);
    for p in f.iter().flat_map(|x| x.ring.iter().map(move |p| (x, *p))).map(|(x, p)| pt(p.y - 4., x.ebene.at(p) - T + 3.)) {
        near(p.dist(Pt::default()), 5., 1e-9);
    }
    let f = sheds().flaechen().unwrap();
    // Ohne Eingabe zeigt das Glas nach links, das Dach fällt nach rechts.
    near(hoehe(&f, pt(2.4, 3.)).unwrap(), T + 0.04, 1e-9);
    near(hoehe(&f, pt(2.6, 3.)).unwrap(), T + 0.96, 1e-9);
}

/// Was eine Form nicht kann, steht mit Abhilfe in der Meldung.
#[test]
fn unpassende_angaben_werden_erklaert() {
    let teile = |u: &[Pt], f: Form, n: f64, m: Formmasse| umriss::teile_mit(u, f, n, &m);
    let ohne = Formmasse::default();
    for (f, soll) in [(Form::Zelt, "Walmdach wählen"), (Form::Tonne, "Walmdach wählen"), (Form::Shed, "rechteckigen Umriss")] {
        let e = teile(&l_umriss(), f, 35., ohne).unwrap_err();
        assert!(e.contains(soll), "{e}");
    }
    let e = teile(&zehn_mal_acht(), Form::Shed, 30., Formmasse { sheds: Some(1), ..ohne }).unwrap_err();
    assert!(e.contains("Pultdach"), "{e}");
    let pruefen = |f: Form, n: f64, m: Formmasse, soll: &str| {
        let e = form(f, n, m).pruefen().unwrap_err();
        assert!(e.contains(soll), "{f:?}: {e}");
    };
    let hoehe = |h: f64| Formmasse { hoehe: Some(h), ..ohne };
    pruefen(Form::Krueppelwalm, 45., hoehe(4.2), "First liegt aber nur 4,00 m");
    pruefen(Form::Mansard, 45., hoehe(4.2), "schon bei 4,00 m");
    pruefen(Form::Mansard, 45., Formmasse { oben: Some(40.), ..hoehe(1.) }, "10° steiler");
    pruefen(Form::Tonne, 15., ohne, "20° bis 75°");
    // 1,25 m tiefe Streifen mit 20° lassen unter der Dachdicke kein Glas frei.
    pruefen(Form::Shed, 20., Formmasse { sheds: Some(8), ..ohne }, "weniger Sheds");

    let mut p = projekt(tonnendach());
    let id = erstes(&p).id.clone();
    let vorher = p.book.clone();
    let e = p.dach_setzen(Aenderung::Gaube { dach: id.clone(), gaube: gaube(0) }).unwrap_err();
    assert!(e.contains("Tonnendach") && e.contains("Dachfenster"), "{e}");
    let e = p.dach_setzen(Aenderung::Kante { dach: id.clone(), teil: 0, kante: 0, rolle: Kante::Giebel }).unwrap_err();
    assert!(e.contains("zwei parallelen Traufen"), "{e}");
    let e = p.dach_setzen(Aenderung::Sparren { dach: id.clone(), abstand: Some(0.7) }).unwrap_err();
    assert!(e.contains("Binder"), "{e}");
    let e = p.dach_setzen(Aenderung::Formmasse { dach: id.clone(), masse: hoehe(1.) }).unwrap_err();
    assert!(e.contains("Tonnendach"), "{e}");
    assert_eq!(p.book, vorher, "Eine abgelehnte Änderung lässt das Projekt, wie es ist");
    // Ziegel bleiben möglich, PLAN weist aber darauf hin.
    let m = p.dach_setzen(Aenderung::Typ { dach: id, typ: TYPEN[0].key.into() }).unwrap();
    assert!(m.contains("Dachtyp mit Blech"), "{m}");
}

/// Jede Form: Dach anlegen, Neigung ändern, zurücknehmen, erneut öffnen. Die
/// Außenwände schließen bis zur Dachunterseite.
#[test]
fn jede_form_laeuft_durch_das_projekt() {
    for f in NEU {
        let mut p = plan(rechteck(), false);
        let leer = p.book.clone();
        let v = vorgabe(&p, f);
        p.dach_aus_gebaeude(pt(5., 3.), &v).unwrap_or_else(|e| panic!("{f:?}: {e}"));
        let d = erstes(&p).clone();
        assert_eq!(d.form, f);
        assert!(p.dach_luft(&d).unwrap().abs() < 1e-3, "{f:?} liegt auf");
        waende_pruefen(&p, f);
        assert_eq!(wieder_geoeffnet(&p.book), p.book, "{f:?}");

        let vorher = p.book.clone();
        let vorher_first = d.mengen().unwrap().first;
        let ziel = v.neigung - 5.;
        p.dach_setzen(Aenderung::Neigung { dach: d.id.clone(), grad: ziel }).unwrap_or_else(|e| panic!("{f:?}: {e}"));
        let neu = erstes(&p);
        near(neu.neigung(), ziel, 1e-9);
        assert!(neu.mengen().unwrap().first < vorher_first - 0.01, "{f:?}: Der First sinkt mit der Neigung");
        assert!(p.dach_luft(neu).unwrap().abs() < 1e-3, "{f:?} liegt nach der Änderung wieder auf");
        waende_pruefen(&p, f);
        let geaendert = p.book.clone();
        p.history(false);
        assert_eq!(p.book, vorher, "{f:?}");
        p.history(true);
        assert_eq!(p.book, geaendert, "{f:?}");
        assert_eq!(wieder_geoeffnet(&p.book), geaendert, "{f:?}");
        p.history(false);
        p.history(false);
        assert_eq!(p.book, leer, "{f:?}");
    }
}
/// Wandköpfe gegen ein 2-cm-Raster unter der Dachunterseite.
fn waende_pruefen(p: &Plan, form: Form) {
    let d = erstes(p);
    let k = koepfe(&p.doc, &p.book);
    assert_eq!(k.len(), 4, "{form:?}");
    let aussen = umriss::aus_waenden(&p.doc).unwrap();
    let kern = umriss::versatz(&aussen, &vec![-0.36; aussen.len()]).unwrap();
    let f = d.flaechen().unwrap();
    let start = wand::auflager(&p.doc, &p.book, 0);
    let dicke = d.dachtyp().dicke();
    // Unterseite des Tonnendachs aus dem Kreis, der Scheitel läuft in x.
    let (lo, hi) = aussen.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
    let bogen = |q: Pt| {
        let (halb, w) = ((hi - lo) * 0.5, d.neigung().to_radians());
        let r = halb / w.sin();
        let h = (r * r - (q.y - lo - halb).powi(2)).sqrt();
        d.traufe + h - r * w.cos() - dicke * r / h
    };
    let mut soll = 0.;
    for i in 0..518 {
        for j in 0..318 {
            let q = pt(-0.17 + i as f64 * 0.02, -0.1737 + j as f64 * 0.02);
            if innen(&aussen, q) && !innen(&kern, q) {
                let x = f.iter().find(|x| innen(&x.ring, q)).unwrap_or_else(|| panic!("{form:?}: Lücke bei {q:?}"));
                let h = if form == Form::Tonne { bogen(q) } else { x.ebene.at(q) - dicke / x.neigung.to_radians().cos() };
                soll += (h - start).max(0.) * 0.02 * 0.02;
            }
        }
    }
    let ist: f64 = k.iter().map(|k| k.volumen()).sum();
    println!("{form:?}: {ist} m³ Wand, Raster {soll} m³");
    near(ist, soll, 0.015 * soll.max(0.5));
    for k in &k {
        assert!(geschlossen(k), "{form:?} Wand {}", k.wand);
    }
}

#[test]
fn mansarddach_mit_gaube() {
    let mut p = projekt(mansard(true));
    let id = erstes(&p).id.clone();
    let ohne = p.book.clone();
    p.dach_setzen(Aenderung::Gaube { dach: id.clone(), gaube: gaube(0) }).unwrap();
    let m = erstes(&p).mengen().unwrap();
    // Tiefe 1 / (2 − 0,25) = 0,571429 m, Abzug 0,914286 · √5.
    near(m.abzug, 2.044_405, 1e-6);
    near(m.dach, 116.832_422 - 2.044_405, 1e-4);
    let (_, dach, front, wangen) = m.gauben[0].clone();
    near(dach, 0.942_424, 1e-6);
    near(front, 1.6, 1e-9);
    near(wangen, 0.571_429, 1e-6);
    assert_eq!(wieder_geoeffnet(&p.book), p.book);

    // Mit dem Knick auf 1,50 m ist die untere Fläche nur noch 0,75 m tief. Die
    // Gaube reicht bis 0,771429 m und passt nicht mehr darunter.
    let mit = p.book.clone();
    let masse = Formmasse { hoehe: Some(1.5), ..Default::default() };
    let e = p.dach_setzen(Aenderung::Formmasse { dach: id.clone(), masse }).unwrap_err();
    assert!(e.contains("nicht ganz in einer Dachfläche"), "{e}");
    assert_eq!(p.book, mit);
    // Flacher wird die Gaube tiefer, die Fläche unter dem Knick aber auch: Bei
    // 45° reicht die Gaube bis 1,533333 m und der Knick liegt 2 m hinter der
    // Traufe. Abzug 1,6 · 1,333333 · √2.
    p.dach_setzen(Aenderung::Neigung { dach: id.clone(), grad: 45. }).unwrap();
    let m = erstes(&p).mengen().unwrap();
    near(m.abzug, 3.016_989, 1e-6);
    near(m.dach, 101.625_571, 1e-4);
    p.history(false);
    assert_eq!(p.book, mit);
    p.dach_setzen(Aenderung::Neigung { dach: id.clone(), grad: 65. }).unwrap();
    assert_eq!(erstes(&p).gauben.len(), 1);
    p.history(false);
    assert_eq!(p.book, mit);
    p.history(false);
    assert_eq!(p.book, ohne);

    // Über dem Knick zählt der Abstand ab der Knicklinie.
    let oben = Gaube { hoehe: 0.8, neigung: grad(0.1), ..gaube(4) };
    p.dach_setzen(Aenderung::Gaube { dach: id, gaube: oben }).unwrap();
    let d = erstes(&p);
    let r = d.gauben[0].rahmen(d).unwrap();
    near(r.punkt(0., 0.2).y, 1.2, 1e-9);
    near(r.dach(0.2), T + 2. + 0.2 * 2. / 3., 1e-9);
    near(erstes(&p).mengen().unwrap().abzug, 1.6 * 0.8 / (2. / 3. - 0.1) * 13f64.sqrt() / 3., 1e-6);
}

pub(super) fn fenster(dach: &str) -> Einbau {
    Einbau {
        id: "fenster-a".into(),
        name: "Dachfenster a".into(),
        art: Einbauart::Dachfenster,
        dach: dach.into(),
        flaeche: Bezug::default(),
        ort: pt(5., 2.030_041),
        breite: 0.78,
        laenge: 1.4,
        rund: false,
        hoehe: 0.1,
        oeffnung: None,
        abstand: None,
        produkt: None,
        verglasung: None,
    }
}
/// Dachfenster 780 × 1400 mm über drei Streifen des Bogens. Es liegt in der
/// Ebene, die den Bogen in seiner Mitte berührt.
#[test]
fn tonnendach_mit_dachfenster() {
    let mut p = projekt(tonnendach());
    let id = erstes(&p).id.clone();
    let ohne = p.book.clone();
    let einbau = fenster(&id);
    p.dacheinbau_setzen(&[Vorgang::Setzen { einbau: einbau.clone() }]).unwrap();
    let s = &crate::dacheinbau::auswerten(&p.book)[0];
    assert!(s.gueltig(), "{:?}", s.gruende);
    near(s.neigung, 23.203_11, 1e-4);
    near(s.flaeche, 1.097_638, 1e-5);
    near(erstes(&p).mengen_im(&p.book).unwrap().dach, 92.729_522 - 1.097_638, 1e-4);
    // Jeder getroffene Streifen hat seinen Anteil, zusammen dieselbe Öffnung.
    let koerper = |p: &Plan| -> Vec<Body> {
        p.book.volumes.bodies.iter().filter(|b| erstes(p).flaechen.contains(&b.id)).cloned().collect()
    };
    let offen: Vec<Body> = koerper(&p).into_iter().filter(|b| !b.cuts.is_empty()).collect();
    let mut anteile: Vec<f64> = offen.iter().map(|b| abzug(&p.book, b)).collect();
    anteile.sort_by(f64::total_cmp);
    assert_eq!(anteile.len(), 3);
    for (ist, soll) in anteile.iter().zip([0.308_896, 0.336_685, 0.452_056]) {
        near(*ist, soll, 1e-5);
    }
    for b in koerper(&p) {
        near(netzinhalt(&b).abs(), b.net() * b.depth, 1e-6);
    }
    // Ein Fenster und eine Öffnung in der IFC-Datei, geprüft gegen das Schema.
    let schreiben = |b: &Book| crate::ifc_check::checked_schema(&p.doc, b, &b.meta, crate::ifc_schema::Schema::Ifc4).unwrap().0;
    let (vor, nach) = (schreiben(&ohne), schreiben(&p.book));
    for klasse in ["IFCWINDOW(", "IFCOPENINGELEMENT(", "IFCRELVOIDSELEMENT("] {
        assert_eq!(nach.matches(klasse).count() - vor.matches(klasse).count(), 1, "{klasse}");
    }

    let mit = p.book.clone();
    assert_eq!(wieder_geoeffnet(&mit), mit);
    p.dach_setzen(Aenderung::Neigung { dach: id, grad: 45. }).unwrap();
    assert!(crate::dacheinbau::auswerten(&p.book)[0].gueltig());
    p.history(false);
    assert_eq!(p.book, mit);
    p.history(false);
    assert_eq!(p.book, ohne);
    // Über den Dachrand hinaus geht es auch hier nicht.
    let e = p.dacheinbau_setzen(&[Vorgang::Setzen { einbau: Einbau { ort: pt(0.3, 2.), ..einbau } }]).unwrap_err();
    assert!(e.contains("Dachfenster a"), "{e}");
}
/// Rauminhalt eines geschlossenen Netzes nach dem Satz von Gauß.
fn netzinhalt(b: &Body) -> f64 {
    b.mesh(0.)
        .iter()
        .map(|f| {
            let [a, b, c] = f.points.map(|(p, z)| [p.x, p.y, z]);
            (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.
        })
        .sum()
}

#[test]
fn wasser_sammelt_sich_je_traufe() {
    let grund = |d: &Dach| -> Vec<f64> {
        let f = d.flaechen().unwrap();
        d.wasserflaechen(&f).iter().map(|(_, ix)| ix.iter().map(|i| f[*i].grundflaeche()).sum()).collect()
    };
    let zelt = form(Form::Zelt, grad(0.75), Formmasse::default());
    for (d, zahl, soll) in [(zelt, 4, 20.), (mansard(true), 2, 40.), (tonnendach(), 2, 40.), (sheds(), 4, 20.)] {
        let g = grund(&d);
        assert_eq!(g.len(), zahl, "{:?}", d.form);
        g.iter().for_each(|g| near(*g, soll, 1e-6));
    }
    // Zwischen den Sheds liegt eine Rinne im Dach, außen hängt eine davor.
    let mut p = projekt(sheds());
    let id = erstes(&p).id.clone();
    let rinne = |teil: usize| Aenderung::Rinne { dach: id.clone(), teil, kante: 2, masse: Default::default() };
    let e = p.dach_setzen(rinne(0)).unwrap_err();
    assert!(e.contains("Shedrinne") && e.contains("Abläufe"), "{e}");
    p.dach_setzen(rinne(3)).unwrap();
}

#[test]
fn shedverglasung_ist_ein_eigenes_bauteil() {
    let mut p = projekt(sheds());
    let d = erstes(&p).clone();
    let g = d.glasbaender();
    // Unter der hohen Kante bleiben 1 − 0,415 · √1,16 = 0,553031 m.
    assert_eq!(g.iter().map(|g| g.id.clone()).collect::<Vec<_>>(), [1, 2, 3].map(|n| format!("{}-g{n}", d.id)));
    near(g.iter().map(|g| g.flaeche).sum(), 13.272_75, 1e-4);
    let tabelle = sparren::tabelle(&p.book, &p.book.meta).unwrap();
    assert_eq!(tabelle.rows.len(), 3);
    assert!(tabelle.rows.iter().all(|r| r.len() == tabelle.columns.len()));
    // Drehen ändert die Richtung, nicht die Zahl.
    let masse = Formmasse { richtung: Some(Richtung::Oben), ..Default::default() };
    p.dach_setzen(Aenderung::Formmasse { dach: d.id.clone(), masse }).unwrap();
    let m = erstes(&p).formmasse();
    assert_eq!((m.sheds, m.richtung), (Some(4), Some(Richtung::Oben)));
    let masse = Formmasse { sheds: Some(2), ..Default::default() };
    p.dach_setzen(Aenderung::Formmasse { dach: d.id, masse }).unwrap();
    let m = erstes(&p).formmasse();
    assert_eq!((m.sheds, m.richtung), (Some(2), Some(Richtung::Oben)));
}

#[test]
fn sparrenlage_folgt_der_dachform() {
    // Größter Achsabstand 0,70 m auf 10 m: 15 Felder, 16 Sparren je Seite und
    // Stufe mit √5 und √13 m.
    let d = mansard(true);
    let l = sparren::legen(&d, &d.flaechen().unwrap(), 0.7);
    assert_eq!(l.len(), 64);
    near(l.iter().map(|s| s.laenge).sum(), 186.931_82, 1e-3);
    // Zeltdach mit 1,00 m: 9 und 7 Schifter je Seite, dazu vier Gratsparren.
    let d = form(Form::Zelt, grad(0.75), Formmasse::default());
    let l = sparren::legen(&d, &d.flaechen().unwrap(), 1.);
    assert_eq!(l.len(), 32);
    near(l.iter().map(|s| s.laenge).sum(), 96.647_616, 1e-3);

    let mut p = projekt(d);
    let id = erstes(&p).id.clone();
    let ohne = p.book.clone();
    assert!(!serde_json::to_string(&ohne).unwrap().contains("sparrenlagen"));
    let e = p.dach_setzen(Aenderung::Sparren { dach: id.clone(), abstand: Some(2.) }).unwrap_err();
    assert!(e.contains("0,30 und 1,50"), "{e}");
    p.dach_setzen(Aenderung::Sparren { dach: id.clone(), abstand: Some(1.) }).unwrap();
    assert_eq!(wieder_geoeffnet(&p.book), p.book);
    let t = sparren::tabelle(&p.book, &p.book.meta).unwrap();
    assert_eq!(&t.rows[0][3..7], ["Sparren", "Holz", "32", "96,65"]);
    assert_eq!(&t.rows[1][3..7], ["Gratsparren", "Holz", "4", "28,28"]);
    p.history(false);
    assert_eq!(p.book, ohne);
    // Mit dem Dach geht auch seine Sparrenlage.
    p.dach_setzen(Aenderung::Sparren { dach: id.clone(), abstand: Some(1.) }).unwrap();
    p.dach_setzen(Aenderung::Loeschen { dach: id }).unwrap();
    assert!(p.book.volumes.fit.as_ref().is_none_or(|f| f.sparrenlagen.is_empty()));
}

/// Ein Krüppelwalm entsteht auch aus der Kantenrolle am Satteldach.
#[test]
fn krueppelwalm_aus_dem_kantenmenue() {
    let mut p = projekt(form(Form::Sattel, 45., Formmasse::default()));
    let id = erstes(&p).id.clone();
    p.dach_setzen(Aenderung::Kante { dach: id.clone(), teil: 0, kante: 1, rolle: Kante::Krueppelwalm }).unwrap();
    let d = erstes(&p);
    assert_eq!((d.form, d.formmasse().hoehe), (Form::Krueppelwalm, Some(2.)));
    // Nur ein Giebel ist abgewalmt, die Handrechnung halbiert sich.
    near(laenge(d, Art::Grat), 6.928_203, 1e-5);
    near(d.mengen().unwrap().inhalt, 160. - 8. / 3., 1e-6);
    // Ein Maß ändern lässt den anderen Giebel stehen.
    let masse = Formmasse { hoehe: Some(3.), ..Default::default() };
    p.dach_setzen(Aenderung::Formmasse { dach: id, masse }).unwrap();
    let d = erstes(&p);
    assert_eq!(d.teile[0].kanten.iter().filter(|k| **k == Kante::Giebel).count(), 1);
    near(laenge(d, Art::Grat), 2. * 3f64.sqrt(), 1e-6);
}

/// Bisherige Dächer speichern kein Profil. Alte Dateien bleiben gleich.
#[test]
fn bisherige_dachformen_bleiben_in_der_datei_unveraendert() {
    for f in [Form::Flach, Form::Pult, Form::Sattel, Form::Walm] {
        let d = form(f, 35., Formmasse::default());
        let text = serde_json::to_string(&d).unwrap();
        assert!(!text.contains("profil"), "{text}");
        assert_eq!(serde_json::from_str::<Dach>(&text).unwrap(), d);
        assert_eq!(d.glasbaender().len(), 0);
    }
}

#[test]
fn ifc_nennt_die_neuen_dachformen() {
    let faelle = [
        (form(Form::Zelt, 35., Formmasse::default()), "PAVILION_ROOF"),
        (form(Form::Krueppelwalm, 45., Formmasse::default()), "HIPPED_GABLE_ROOF"),
        (mansard(true), "GAMBREL_ROOF"),
        (mansard(false), "MANSARD_ROOF"),
        (tonnendach(), "BARREL_ROOF"),
        (sheds(), "USERDEFINED"),
    ];
    for (d, soll) in faelle {
        let shed = d.form == Form::Shed;
        let leer = plan(crate::beispiel::haus(), false);
        let p = projekt(d);
        for s in crate::ifc_schema::Schema::ALLE {
            let schreiben = |p: &Plan| crate::ifc_check::checked_schema(&p.doc, &p.book, &p.book.meta, s).unwrap().0;
            let (vor, nach) = (schreiben(&leer), schreiben(&p));
            let mehr = |t: &str| nach.matches(t).count() - vor.matches(t).count();
            // Das Tonnendach ist ein Bauteil, die anderen Formen eines je Ebene.
            let zahl = if soll == "BARREL_ROOF" { 1 } else { erstes(&p).flaechen.len() };
            assert_eq!(mehr(&format!(".{soll}.")), zahl, "{soll}");
            assert_eq!(mehr("IFCWINDOW("), if shed { 3 } else { 0 }, "{soll}");
            assert_eq!(mehr("'Sheddach'"), if shed { 4 } else { 0 }, "{soll}");
        }
    }
}

/// Hand und KI-Agent verwenden dieselbe Fachoperation.
#[test]
fn fachauftrag_dachform() {
    let stand = |p: &Plan| p.book.volumes.clone();
    let mut p = projekt(mansard(true));
    let id = erstes(&p).id.clone();
    let knick = |dach: &str| json!({"vorgang": "formmasse", "dach": dach, "hoehe": 1.5});
    let v = ablauf(&mut p, &Fall { fach: &FACHAUFTRAG, gut: knick(&id), unbekannt: knick("fehlt"), stand });
    assert_eq!(v.betroffen, ["Dach 1"]);
    assert!(v.aenderungen.iter().any(|z| z.titel == "Maße der Form" && z.nachher.as_ref().is_some_and(|t| t.contains("1,50 m"))), "{v:?}");

    let sparren = json!({"vorgang": "sparrenlage", "dach": id, "abstand": 0.7});
    let luecke = json!({"vorgang": "sparrenlage", "dach": id});
    let v = operation(&mut p, &FACHAUFTRAG, &sparren, Some((luecke, "Achsabstand")), stand);
    assert!(v.aenderungen.iter().any(|z| z.titel == "Sparrenlage" && z.vorher.is_none()), "{v:?}");
    operation(&mut p, &FACHAUFTRAG, &json!({"vorgang": "neigung", "dach": id, "grad": 60}), None, stand);
    let v = operation(&mut p, &FACHAUFTRAG, &json!({"vorgang": "dachform", "dach": id, "form": "zelt"}), None, stand);
    assert!(v.aenderungen.iter().any(|z| z.titel == "Dachform" && z.nachher.as_deref() == Some("Zeltdach")), "{v:?}");

    // Hand und Agent kommen zum selben Stand.
    let vorher = p.book.clone();
    p.dach_setzen(Aenderung::Sparren { dach: id.clone(), abstand: Some(0.7) }).unwrap();
    let hand = p.book.volumes.clone();
    p.history(false);
    assert_eq!(p.book, vorher);
    (FACHAUFTRAG.ausfuehren)(&mut p, &sparren.to_string()).unwrap();
    assert_eq!(p.book.volumes, hand);
    operation(&mut p, &FACHAUFTRAG, &json!({"vorgang": "sparrenlage_entfernen", "dach": id}), None, stand);
    let auszug = (FACHAUFTRAG.auszug)(&p).unwrap().to_string();
    assert!(auszug.contains(&id) && auszug.contains("mansard"), "{auszug}");

    // Neues Dach über dem Gebäude, ohne dass es schon eines gibt.
    let mut p = plan(rechteck(), false);
    for f in ["zelt", "krueppelwalm", "mansard", "shed", "tonne"] {
        let v = operation(&mut p, &FACHAUFTRAG, &json!({"vorgang": "neues_dach", "form": f}), None, stand);
        assert!(v.aenderungen.iter().all(|z| z.vorher.is_none()), "{v:?}");
    }
}

/// KOS-02: Was die Baukosten vom Zeltdach und vom Sheddach übernehmen. Die
/// Sparren selbst stecken in der Sparrenschicht des Dachtyps.
#[test]
fn baukosten_zaehlen_gratsparren_und_shedglas() {
    let summe = |p: &Plan, art: &str| -> f64 {
        let l = crate::mitrechnung::mengenliste::Speicher::default().liste(&p.doc, &p.book, &Default::default()).unwrap();
        l.iter().filter(|p| p.art == art).map(|p| p.menge).sum()
    };
    let mut p = projekt(form(Form::Zelt, grad(0.75), Formmasse::default()));
    let dach = erstes(&p).id.clone();
    p.dach_setzen(Aenderung::Sparren { dach, abstand: Some(1.) }).unwrap();
    near(summe(&p, "dach/sparrenholz"), 28.284_271, 1e-4);
    near(summe(&p, "dach/sparren"), 96.647_616, 1e-3);
    let p = projekt(sheds());
    near(summe(&p, "dach/shedverglasung"), 13.272_752, 1e-4);
}
