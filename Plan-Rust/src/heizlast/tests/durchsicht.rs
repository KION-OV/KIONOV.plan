//! Handrechnung eines einfachen Raums und je ein Fall zu jedem Fehler aus der
//! Durchsicht: Dachschräge, Teilkeller, Untergeschosswand, Anbau, Treppe,
//! Luftraum und Wandform. Alle Werte sind frei gewählt.
use super::*;
use crate::baukoerper::{wandform::Profile, Body, Kind as Koerper};
use crate::gebaeude::House;
use crate::rechnung::Zustand;

fn gegenseite(bauteile: Vec<String>, wert: f64) -> Auftrag {
    Auftrag::Gegenseite {
        bauteile,
        wert,
        quelle: quelle(),
    }
}
fn rechteck(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
        .map(|(x, y)| Pt::new(x, y))
        .to_vec()
}
/// Dachkörper mit 28° Neigung. `z` zählt ab Projektnull.
fn dach(ring: Vec<Pt>, z: f64) -> Body {
    let mut v = Body::new(Koerper::Roof, ring, &Book::default());
    v.level = None;
    v.z = z;
    v
}
/// Behält nur den linken Raum. Die Innenwand wird zur Außenwand.
fn nur_links(d: &mut Doc) {
    d.items.retain(|i| i.a.x <= 3. || i.b.x <= 3.);
    for i in &mut d.items {
        i.a.x = i.a.x.min(3.);
        i.b.x = i.b.x.min(3.);
    }
}
fn haus() -> (Doc, House) {
    let d = zeichnung(3.);
    let mut h = House::new(&d).unwrap();
    h.add(&d, true).unwrap();
    (d, h)
}
fn buch(h: House) -> Book {
    Book {
        house: Some(h),
        ..Book::default()
    }
}
fn teile(m: &Raumhuelle, zone: usize, art: Art) -> Vec<(Nach, f64)> {
    let gleich = m.zonen[zone].teile.iter().filter(|t| t.art == art);
    gleich.map(|t| (t.nach, t.flaeche)).collect()
}
/// Räume einer Ebene von links nach rechts.
fn ebene(m: &Raumhuelle, ix: usize) -> Vec<usize> {
    let mut out: Vec<_> = (0..m.zonen.len())
        .filter(|i| m.zonen[*i].ix == ix)
        .collect();
    out.sort_by(|a, b| m.zonen[*a].mitte.x.total_cmp(&m.zonen[*b].mitte.x));
    out
}
fn eine(ist: Vec<(Nach, f64)>, nach: Nach, flaeche: f64) {
    assert_eq!(ist.len(), 1, "{ist:?}");
    assert_eq!(ist[0].0, nach);
    nah(Some(ist[0].1), flaeche);
}

/// Vollständige Handrechnung im Bericht: ein Raum, innen 5 × 4 m und 2,5 m
/// hoch, mit Fenster und Außentür. Hülle 536 W, Luft 204 W, Summe 740 W.
#[test]
fn handrechnung_einfacher_raum() {
    let mut d = Doc::default();
    let (x, y) = (5.2, 4.2);
    for (a, b, u, v) in [
        (0., 0., x, 0.),
        (x, 0., x, y),
        (x, y, 0., y),
        (0., y, 0., 0.),
    ] {
        d.items.push(Item {
            id: d.items.len() as u32 + 1,
            kind: Kind::Wall,
            a: Pt::new(a, b),
            b: Pt::new(u, v),
            height: 2.5,
            thick: 0.2,
            ..Default::default()
        });
    }
    let oeffnung = |id, kind, a: f64, b: f64, sill, height| Item {
        id,
        kind,
        a: Pt::new(a, 0.),
        b: Pt::new(b, 0.),
        host: 1,
        sill,
        height,
        thick: 0.2,
        ..Default::default()
    };
    d.items.push(oeffnung(5, Kind::Window, 1., 2.2, 0.9, 1.25));
    d.items.push(oeffnung(6, Kind::Door, 3., 4., 0., 2.));
    let m = Raumhuelle::lesen(&d, &Book::default());
    assert_eq!(m.zonen.len(), 1);
    let key = m.zonen[0].key.clone();
    nah(Some(m.zonen[0].flaeche), 20.);
    nah(Some(m.zonen[0].volumen), 50.);
    let liste = [
        projekt(Groesse::Aussentemperatur, -10.),
        projekt(Groesse::Erdreichtemperatur, 10.),
        projekt(Groesse::Luftwaerme, 0.34),
        temperatur(&key, 20.),
        wechsel(&key, 0.4),
        uwert(&m, Art::Aussenwand, 0.2),
        uwert(&m, Art::Fenster, 1.),
        uwert(&m, Art::Tuer, 1.5),
        uwert(&m, Art::Dach, 0.15),
        uwert(&m, Art::Boden, 0.25),
    ];
    let (h, _) = anwenden(&liste, &m, &Heizung::default()).unwrap();
    let mut stand = Rechenstand::default();
    let b = Bilanz::neu(&m, &Lueftung::default(), &h, &mut stand).unwrap();
    let z = b.raum(&key).unwrap();
    assert!(z.offen.is_empty(), "{:?}", z.offen);
    let waende: f64 = (z.teile.iter())
        .filter(|t| t.angaben.name.starts_with("Außenwand"))
        .map(|t| t.phi.unwrap())
        .sum();
    nah(Some(waende), 261.); // 43,5 · 0,20 · 30
    nah(strom(z, "Fenster"), 45.); // 1,5 · 1,0 · 30
    nah(strom(z, "Tür"), 90.); // 2,0 · 1,5 · 30
    nah(strom(z, "Dach"), 90.); // 20 · 0,15 · 30
    nah(strom(z, "Boden"), 50.); // 20 · 0,25 · 10
    nah(z.huelle, 536.);
    nah(z.stroeme[0].strom, 20.); // 0,4 · 50
    nah(z.luft, 204.); // 20 · 0,34 · 30
    nah(z.summe, 740.);
}

/// Fehler 1: Unter einem geneigten Dach galt still die Außentemperatur.
#[test]
fn geneigtes_dach_braucht_eine_temperatur_im_dachraum() {
    let mut book = Book::default();
    let ring = rechteck(-0.5, -0.5, 6.5, 4.5);
    book.volumes.bodies.push(dach(ring, 3.2));
    let mut f = Fall::neu(&zeichnung(3.), &book);
    f.mit(&f.referenzwerte());
    assert!(offen(f.links(), "Temperatur im Dachraum fehlt"));
    assert_eq!(f.links().summe, None);
    f.mit(&[gegenseite(bauteile(&f.m, Art::Dach), 2.)]);
    nah(strom(f.links(), "Dach"), 10.64 * 0.2 * 18.); // 38,304
    nah(f.links().summe, 594.56); // 624,352 − 68,096 + 38,304
    assert!(f.links().hinweise.iter().any(|t| t.contains("Dachschräge")));

    // Ein Flachdach mit 2 % Gefälle grenzt an Außenluft.
    book.volumes.bodies[0].pitch = 1.1457628381751035;
    let mut f = Fall::neu(&zeichnung(3.), &book);
    f.mit(&f.referenzwerte());
    nah(f.links().summe, 624.352);
}

/// Die Randbedingungen der Analyse sind außerhalb davon nur als Daten sichtbar.
fn randbedingungen(book: &mut Book, wert: serde_json::Value) {
    book.analysis = serde_json::from_value(serde_json::json!({ "boundary": wert })).unwrap();
}

/// Ist das Dach in der Analyse als gedämmt gewählt, reichen Dachfläche, Wände
/// und Volumen bis zur Schräge. Die Gegenseite ist dann wieder außen.
#[test]
fn gedaemmtes_dach_aus_der_analyse_ist_die_huelle() {
    let mut book = Book::default();
    let ring = rechteck(-0.5, -0.5, 6.5, 4.5);
    let v = Body::new(Koerper::Roof, ring, &book);
    assert_eq!((v.z, v.depth, v.pitch), (3.2 + 0.32, 0.24, 28.));
    let id = v.id.clone();
    book.volumes.bodies.push(v);
    randbedingungen(&mut book, serde_json::json!({ "insulated_roof": id }));
    let m = Raumhuelle::lesen(&zeichnung(3.), &book);
    let links = ebene(&m, 0)[0];
    let z = &m.zonen[links];
    assert!(z.unklar.is_empty(), "{:?}", z.unklar);

    // First bei y = 2, Unterseite an der Traufe bei y = −0,5.
    let (tan, cos) = (28_f64.to_radians().tan(), 28_f64.to_radians().cos());
    let first = 3.52 - 0.24 / cos + 2.5 * tan;
    eine(teile(&m, links, Art::Dach), Nach::Aussen, 10.64 / cos);
    // Mittlerer Abstand zum First: 1,9² / 3,8 = 0,95 m im Raum.
    nah(Some(z.volumen), 10.64 * (first - 0.95 * tan));
    // Giebelwand 4 × mittlere Höhe, Traufwände 3 m lang bei 2 m Abstand.
    let waende = 4. * (first - tan) + 2. * 3. * (first - 2. * tan) - 1.;
    let ist: f64 = teile(&m, links, Art::Aussenwand).iter().map(|t| t.1).sum();
    nah(Some(ist), waende);
}

/// Erdberührte Wände aus der Analyse gelten auch über dem Untergeschoss.
#[test]
fn erdberuehrte_wand_aus_der_analyse() {
    let mut book = Book::default();
    let rand = serde_json::json!({ "buried": [4] });
    randbedingungen(&mut book, rand);
    let mut f = Fall::neu(&zeichnung(3.), &book);
    f.mit(&f.referenzwerte());
    assert!(offen(
        f.links(),
        "Außenwand 4 · Temperatur der Gegenseite fehlt"
    ));
    f.mit(&[gegenseite(vec!["W-4".into()], 6.)]);
    nah(strom(f.links(), "Außenwand 4"), 12. * 0.25 * 14.); // 42
    nah(f.links().summe, 570.352); // 624,352 − 96 + 42
}

/// Der eingeschossige Anbau behält sein eigenes Dach. Das Dach des Haupthauses
/// ragt nur mit seinem Überstand darüber und macht ihn nicht zum Dachraum.
#[test]
fn anbau_neben_zweigeschossigem_haus() {
    let (d, mut h) = haus();
    nur_links(&mut h.levels[1].plan);
    let oben = h.z(1) + h.levels[1].clear;
    let mut book = buch(h);
    book.volumes
        .bodies
        .push(dach(rechteck(-0.5, -0.5, 3.6, 4.5), oben + 0.2));
    let m = Raumhuelle::lesen(&d, &book);
    let (&[links, anbau], &[og]) = (&ebene(&m, 0)[..], &ebene(&m, 1)[..]) else {
        panic!("Zwei Räume unten und einer oben erwartet");
    };
    for z in &m.zonen {
        assert!(z.unklar.is_empty(), "{:?}", z.unklar);
    }
    eine(teile(&m, links, Art::DeckeOben), Nach::Zone(og), 10.64);
    assert!(teile(&m, links, Art::Dach).is_empty());
    eine(teile(&m, anbau, Art::Dach), Nach::Aussen, 10.64);
    eine(teile(&m, og, Art::Dach), Nach::Dachraum, 10.64);
    // Die Wand über dem Anbaudach ist oben eine Außenwand, unten eine Innenwand.
    let oben: f64 = teile(&m, og, Art::Aussenwand).iter().map(|t| t.1).sum();
    nah(Some(oben), 9. + 8. + 12. + 12.);
    eine(teile(&m, links, Art::Innenwand), Nach::Zone(anbau), 12.);
}

/// Ein zurückspringendes Geschoss: Jeder Quadratmeter Decke zählt genau einmal,
/// der Streifen unter der Wand darüber wird genannt.
#[test]
fn decke_unter_zurueckspringendem_geschoss() {
    let (d, mut h) = haus();
    nur_links(&mut h.levels[1].plan);
    // Das Fenster säße sonst genau in der neuen Ecke.
    h.levels[1].plan.items.retain(|i| i.kind == Kind::Wall);
    for i in &mut h.levels[1].plan.items {
        for p in [&mut i.a, &mut i.b] {
            if p.x == 3. {
                p.x = 2.;
            }
        }
    }
    let m = Raumhuelle::lesen(&d, &buch(h));
    let (links, og) = (ebene(&m, 0)[0], ebene(&m, 1)[0]);
    eine(teile(&m, links, Art::DeckeOben), Nach::Zone(og), 1.8 * 3.8);
    eine(teile(&m, links, Art::Dach), Nach::Aussen, 0.9 * 3.8);
    // 0,1 · 3,8 m² unter der Innenhälfte der Wand.
    let hinweis = m.zonen[links].hinweise.iter();
    assert!(
        hinweis.clone().any(|t| t.starts_with("0,38 m²")),
        "{hinweis:?}"
    );
}

/// Fehler 2 und 3: Bei einem Teilkeller galt der Boden des Erdgeschosses als
/// Boden über Außenluft. Kellerwände rechneten still gegen Außenluft.
#[test]
fn teilkeller_und_untergeschosswand() {
    let (mut unten, mut h) = haus();
    nur_links(&mut unten);
    h.datum.ground = 1;
    let mut book = buch(h);
    let m = Raumhuelle::lesen(&unten, &book);
    let (&[keller], &[links, rechts]) = (&ebene(&m, 0)[..], &ebene(&m, 1)[..]) else {
        panic!("Ein Raum unten und zwei oben erwartet");
    };
    eine(teile(&m, rechts, Art::Boden), Nach::Erdreich, 10.64);
    eine(teile(&m, links, Art::DeckeUnten), Nach::Zone(keller), 10.64);
    eine(teile(&m, keller, Art::Boden), Nach::Erdreich, 10.64);
    let wand = teile(&m, keller, Art::Aussenwand);
    assert!(wand.iter().all(|t| t.0 == Nach::Untergeschoss), "{wand:?}");
    // Das Kellerfenster liegt an Außenluft.
    eine(teile(&m, keller, Art::Fenster), Nach::Aussen, 1.);
    assert!(teile(&m, links, Art::Aussenwand)
        .iter()
        .all(|t| t.0 == Nach::Aussen));

    // Der Projektwert für außen reicht der Kellerwand nicht.
    let key = m.zonen[keller].key.clone();
    let mut liste = vec![
        projekt(Groesse::Aussentemperatur, -12.),
        temperatur(&key, 10.),
        uwert(&m, Art::Aussenwand, 0.25),
    ];
    let bilanz = |liste: &[Auftrag]| {
        let (h, _) = anwenden(liste, &m, &Heizung::default()).unwrap();
        let mut stand = Rechenstand::default();
        Bilanz::neu(&m, &Lueftung::default(), &h, &mut stand).unwrap()
    };
    assert!(offen(
        bilanz(&liste).raum(&key).unwrap(),
        "Erdreich oder Außenluft"
    ));
    let waende = m.zonen[keller]
        .teile
        .iter()
        .filter(|t| t.art == Art::Aussenwand);
    liste.push(gegenseite(waende.map(|t| t.key.clone()).collect(), 6.));
    let b = bilanz(&liste);
    let z = b.raum(&key).unwrap();
    assert!(!offen(z, "Erdreich oder Außenluft"), "{:?}", z.offen);

    // Steht dasselbe Haus ganz über dem Gelände, kragt der Boden aus.
    book.house.as_mut().unwrap().datum.ground = 0;
    let m = Raumhuelle::lesen(&unten, &book);
    eine(teile(&m, rechts, Art::Boden), Nach::Aussen, 10.64);
}

/// Ein Untergeschoss als freier Baukörper hat keine Räume. Der Boden darüber
/// behält die eingegebene Temperatur, der Raum nennt den Baukörper.
#[test]
fn untergeschoss_als_baukoerper_wird_genannt() {
    let mut book = Book::default();
    let ring = rechteck(0., 0., 2., 4.);
    let keller = Body::new(Koerper::Basement, ring, &Book::default());
    book.volumes.bodies.push(keller);
    let mut f = Fall::neu(&zeichnung(3.), &book);
    f.mit(&f.referenzwerte());
    let nennt = |z: &Raumzeile| z.hinweise.iter().any(|t| t.contains("als Baukörper"));
    assert!(nennt(f.links()) && !nennt(f.rechts()));
    nah(f.links().summe, 624.352);
}

/// Eine Temperatur für alle gleichen Bauteile ohne eigene Angabe. Bereits
/// belegte Bauteile bleiben, wie sie sind.
#[test]
fn gegenseite_fuer_alle_gleichen_bauteile() {
    use crate::heizlast::eingabe::Felder;
    let mut book = Book::default();
    let ring = rechteck(-0.5, -0.5, 6.5, 4.5);
    book.volumes.bodies.push(dach(ring, 3.2));
    let mut f = Fenster::default();
    f.aktualisiere(&zeichnung(3.), &book, [0, 0]);
    let bild = f.bild.clone().unwrap();
    let decken = bauteile(&bild.modell, Art::Dach);
    assert_eq!(decken.len(), 2);
    let mut felder = Felder::default();
    felder.titel = "Beispielvorgabe".into();
    felder.stand = "Index A".into();
    felder.gegen.text = "2".into();
    let ziele = |felder: &Felder, bild: &crate::heizlast::fenster::Bild| match felder
        .gegen_auftrag(bild, &decken[0])
        .unwrap()
    {
        Auftrag::Gegenseite { bauteile, wert, .. } => {
            assert_eq!(wert, 2.);
            bauteile
        }
        a => panic!("Gegenseite erwartet statt {a:?}"),
    };
    assert_eq!(ziele(&felder, &bild), decken[..1]);
    felder.gleiche_seite = true;
    assert_eq!(ziele(&felder, &bild), decken);

    let belegt = gegenseite(vec![decken[1].clone()], 5.);
    book.heizung = anwenden(&[belegt], &bild.modell, &book.heizung).unwrap().0;
    f.aktualisiere(&zeichnung(3.), &book, [0, 0]);
    let bild = f.bild.clone().unwrap();
    assert_eq!(ziele(&felder, &bild), decken[..1]);
}

/// Fehler 4: Über der Treppenöffnung fehlte die Raumluft im oberen Geschoss.
#[test]
fn treppenoeffnung_nimmt_keine_raumluft_weg() {
    let (d, mut h) = haus();
    let s = crate::treppe::Stair {
        start: Pt::new(0.4, 2.),
        end: Pt::new(2.6, 2.),
        ..crate::treppe::Stair::sample()
    };
    let loch = s.area();
    assert!(loch > 0.5 && loch < 3., "{loch}");
    h.stairs.push(s);
    let m = Raumhuelle::lesen(&d, &buch(h));
    let (unten, oben) = (ebene(&m, 0)[0], ebene(&m, 1)[0]);
    nah(Some(m.zonen[oben].flaeche), 10.64 - loch);
    nah(Some(m.zonen[oben].volumen), 31.92);
    nah(Some(m.zonen[unten].volumen), 31.92);
    eine(
        teile(&m, unten, Art::DeckeOben),
        Nach::Zone(oben),
        10.64 - loch,
    );
    for (i, z) in m.zonen.iter().enumerate() {
        let hinweis = z.hinweise.iter().any(|t| t.contains("Offene Treppe"));
        assert_eq!(hinweis, i == unten || i == oben, "{}", z.name);
    }
}

#[test]
fn luftraum_bleibt_ungeklaert() {
    let (d, h) = haus();
    let mut book = buch(h);
    let luftraum = crate::teilgeschoss::Bereich {
        id: 1,
        art: crate::teilgeschoss::Art::Luftraum,
        ebene: 0,
        bis: 1,
        kontur: rechteck(0.5, 0.5, 1.5, 1.5),
    };
    book.teilebenen.bereiche.insert(1, luftraum);
    let m = Raumhuelle::lesen(&d, &book);
    for ix in 0..2 {
        let [links, rechts] = ebene(&m, ix)[..] else {
            panic!("Zwei Räume je Ebene erwartet");
        };
        assert!(m.zonen[links].unklar.iter().any(|t| t.contains("Luftraum")));
        assert!(m.zonen[rechts].unklar.is_empty());
    }
}

/// Fehler 5: Gebogene, geneigte und am Dach zugeschnittene Wände zählten als
/// gerades Rechteck.
#[test]
fn wand_mit_eigener_form_bleibt_ungeklaert() {
    let mut book = Book::default();
    let form = Profile {
        key: "wand-4".into(),
        ..Profile::default()
    };
    book.volumes.forms.0.insert(4, form.clone());
    let f = Fall::neu(&zeichnung(3.), &book);
    assert!(
        f.m.zone(&f.links).unwrap().unklar.is_empty(),
        "nur Oberfläche"
    );
    let geneigt = Profile { lean: 0.1, ..form };
    book.volumes.forms.0.insert(4, geneigt);
    let mut f = Fall::neu(&zeichnung(3.), &book);
    f.mit(&f.referenzwerte());
    assert!(offen(f.links(), "Wand 4 ist gebogen"));
    assert_eq!(f.links().summe, None);
    nah(f.rechts().summe, 379.528);
}

/// Fehler 6: Belegte Luftmengen blieben ohne Meldung unbeachtet, wenn der Raum
/// mit einem Luftwechsel rechnet.
#[test]
fn luftwechsel_nennt_vorhandene_luftmengen() {
    let mut f = Fall::referenz();
    let nennt = |f: &Fall| {
        let mut h = f.links().hinweise.iter();
        h.any(|t| t.contains("auch Luftmengen"))
    };
    assert!(!nennt(&f));
    f.luft = luftplan(&f, 40., soll(40.));
    f.rechne();
    assert!(nennt(&f));
    nah(f.links().luft, 178.752);
}

/// Eine neue Raumhöhe macht alle drei Schritte sofort ungültig. Erst der neue
/// Lauf liefert wieder Werte.
#[test]
fn geaenderte_hoehe_macht_das_ergebnis_veraltet() {
    let mut f = Fall::referenz();
    let mut d = zeichnung(3.);
    for w in d.items.iter_mut().filter(|w| w.kind == Kind::Wall) {
        w.height = 2.8;
    }
    f.m = Raumhuelle::lesen(&d, &Book::default());
    let kurz = f.links().kurz.clone();
    let modell = aufbau(&f.m, &f.luft, &f.h).modell;
    f.stand.uebernehme(modell).unwrap();
    for s in ["huelle", "luft", "raum"] {
        let schritt = format!("{s}_{kurz}");
        let zustand = f.stand.zustand(&schritt);
        assert!(
            matches!(zustand, Some(Zustand::Veraltet { .. })),
            "{schritt}"
        );
        assert_eq!(f.stand.wert(&format!("{schritt}.summe")), None);
    }
    f.rechne();
    // 27 · 0,25 · 32 + 35,2 + 68,096 + 38,304 + 11,2 · 1,5 · 4
    nah(f.links().huelle, 424.8);
    nah(f.links().luft, 0.5 * 10.64 * 2.8 * 0.35 * 32.); // 166,8352
}
