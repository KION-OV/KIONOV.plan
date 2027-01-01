//! Abnahme am Referenzumbau. Sollwerte: Plan-Rust/Test/STR-09/Handrechnung.md,
//! vor dem ersten Lauf festgelegt.
use super::{auswertung::bemessungslast, *};
use crate::{
    agent::fachauftraege,
    kern::Kind,
    mitrechnung::{Abbruch, Rechner, Stand, Stufe},
    referenzgebaeude::{ausfuehren, geschoss, leer, wand, Achse},
    referenzumbau::{BESTAND, NAME},
};
use std::sync::atomic::AtomicBool;
use tragwerk::{
    ueberschlag::Speicher,
    umbau::{abfangung, auflagerkraefte, Zustand},
};

const fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}
const A: Achse = (pt(0., 5.), pt(12., 5.));
const NORD: Achse = (pt(0., 0.), pt(12., 0.));
const SUED: Achse = (pt(12., 10.), pt(0., 10.));

/// Referenzumbau im Bestand. Im Erdgeschoss entfällt Wand A von x 8,50 bis
/// 11,50 und wird durch einen HEB 300 ersetzt.
fn umbau() -> Box<Plan> {
    let mut p = leer(NAME);
    ausfuehren(&mut p, &BESTAND).unwrap();
    geschoss(&mut p, 0).unwrap();
    let a = wand(&p, A).unwrap();
    let tuer = p.doc.items.iter().find(|i| i.host == a && ((i.a + i.b) * 0.5).dist(pt(9.5, 5.)) < 1e-3);
    let id = tuer.unwrap().id;
    crate::oeffnung::Auftrag::Entfernen { id }.ausfuehren(&mut p).unwrap();
    p.umbau_teilabbruch(a, 8.5, 11.5).unwrap();
    let traeger = crate::stuetze::Auftrag::Traeger {
        ebene: 0,
        typ: "T-HEB300".into(),
        a: pt(8.5, 5.),
        b: pt(11.5, 5.),
        unter_decke: 0.,
    };
    traeger.ausfuehren(&mut p).unwrap();
    p
}
#[test]
fn str09_getrennte_standzeiten_und_eigenlast() {
    let mut a = angabe(2.);
    a.bautage = Some([2, 4]);
    a.eigengewicht = Some(Eigengewicht { kn_m: 0.7, beleg: String::new() });
    assert!(a.pruefe(1).is_err());
    a.eigengewicht.as_mut().unwrap().beleg = "Aufstellung AB-01".into();
    a.pruefe(1).unwrap();
    let mut b = angabe(3.);
    b.bautage = Some([6, 8]);
    let v = [Abfangung { id: 1, angabe: a }, Abfangung { id: 2, angabe: b }];
    assert_eq!(auswertung::abschnitte(&v, &Default::default()), vec![Some([2, 4]), Some([5, 5]), Some([6, 8])]);
}

#[test]
fn str09_abbruchtag_streng_an_bestandswand() {
    let mut p = umbau();
    let b = crate::phasen::lastabtrag::bestand(&p.doc, &p.book).unwrap().unwrap();
    let wand = b.reste.keys().next().unwrap().clone();
    assert!(Auftrag::Abbruchtag { wand: wand.clone(), tag: 0 }.ausfuehren(&mut p).is_err());
    assert!(Auftrag::Abbruchtag { wand: "fremd".into(), tag: 2 }.ausfuehren(&mut p).is_err());
    Auftrag::Abbruchtag { wand: wand.clone(), tag: 4 }.ausfuehren(&mut p).unwrap();
    assert_eq!(p.book.abfangungen.abbruch[&wand].tag, 4);
    let st = auswertung::auswerten(&p.umbaumodell(), None, &AtomicBool::new(false)).unwrap().unwrap();
    assert!(st.meldungen.iter().any(|m| m.text.contains("Bautage 4–4")));
    Auftrag::TerminLoeschen { wand }.ausfuehren(&mut p).unwrap();
    assert!(p.book.abfangungen.is_empty());
}

fn angabe(y: f64) -> Angabe {
    Angabe {
        ebene: 0,
        a: pt(8.5, y),
        b: pt(11.5, y),
        abstand: None,
        tragkraft: None,
        eigengewicht: None,
        bautage: None,
    }
}
fn abfangen(p: &mut Plan, y: f64) {
    Auftrag::Setzen { angabe: angabe(y) }.ausfuehren(p).unwrap();
}
fn rechnen(p: &Plan) -> Auswertung {
    auswerten(&p.umbaumodell(), Some(&Speicher::default()), &AtomicBool::new(false)).unwrap().unwrap()
}
fn stand(p: &Plan) -> Stand {
    let r = crate::mitrechnung::tragwerk::Tragwerk;
    r.rechne(&p.umbaumodell(), &Abbruch::default()).unwrap().unwrap()
}
#[track_caller]
fn nah(was: &str, ist: [f64; 2], soll: [f64; 2]) {
    for i in 0..2 {
        let tol = (0.005 * soll[i]).max(0.5);
        assert!((ist[i] - soll[i]).abs() <= tol, "{was}: {ist:?} statt {soll:?}");
    }
}
/// Kennung der Wand in einem Geschoss.
fn token(p: &Plan, ebene: usize, (a, b): Achse) -> String {
    let d = p.book.house.as_ref().unwrap().doc(&p.doc, ebene);
    let gleich = |u: Pt, v: Pt| u.dist(v) < 1e-6;
    let w = d.items.iter().find(|w| {
        w.kind == Kind::Wall && (gleich(w.a, a) && gleich(w.b, b) || gleich(w.a, b) && gleich(w.b, a))
    });
    crate::tragangaben::wand(&p.book, w.unwrap().id)
}
/// Kraft auf eine Wand ohne Kniestock und Dach, die senkrecht durchgehen.
fn ohne_dach(p: &Plan, a: &Auswertung, s: usize, achse: Achse) -> [f64; 2] {
    let e = &a.vergleich.staende[s].ergebnis;
    let f = auflagerkraefte(&e.decken[0])[&token(p, 0, achse)];
    let oben = token(p, 2, achse);
    let k = e.waende.iter().find(|w| w.token == oben).unwrap();
    [0, 1].map(|i| f[i] - k.fuss[i] * k.laenge)
}
#[track_caller]
fn gleichgewicht(p: &Plan, a: &Auswertung) {
    let mut summen = vec![];
    for (s, z) in a.vergleich.staende.iter().enumerate() {
        let d = &z.ergebnis.decken[0];
        assert!(d.holz && d.geschoss == 0 && d.lose.is_empty());
        let auflager = auflagerkraefte(d).values().fold([0.; 2], |s, f| [s[0] + f[0], s[1] + f[1]]);
        for i in 0..2 {
            assert!((d.last[i] - auflager[i]).abs() <= 1e-4 * d.last[i], "{:?}", z.zustand);
        }
        // Ohne die Last, die in West- und Ostwand und unter dem Dach durchgeht.
        let innen: [f64; 2] = {
            let west: Achse = (pt(0., 10.), pt(0., 0.));
            let ost: Achse = (pt(12., 0.), pt(12., 10.));
            let f = auflagerkraefte(d);
            let seite = |x| f.get(&token(p, 0, x)).copied().unwrap_or_default();
            let (w, o) = (seite(west), seite(ost));
            let dach = |x: Achse| {
                let g = f[&token(p, 0, x)];
                let r = ohne_dach(p, a, s, x);
                [g[0] - r[0], g[1] - r[1]]
            };
            let (n, u) = (dach(NORD), dach(SUED));
            [0, 1].map(|i| auflager[i] - w[i] - o[i] - n[i] - u[i])
        };
        summen.push(innen);
    }
    for s in summen {
        assert!((s[0] - 1337.13).abs() <= 1.4 && (s[1] - 348.417).abs() <= 0.4, "{s:?}");
    }
}

#[test]
fn auflagerkraefte_gegen_handrechnung() {
    let mut p = umbau();
    abfangen(&mut p, 4.4);
    abfangen(&mut p, 5.6);
    let a = rechnen(&p);
    assert!(a.vergleich.luecken.is_empty(), "{:?}", a.vergleich.luecken);
    let links = token(&p, 0, (pt(0., 5.), pt(8.5, 5.)));
    let rechts = token(&p, 0, (pt(11.5, 5.), pt(12., 5.)));
    let decke = |s: usize| auflagerkraefte(&a.vergleich.staende[s].ergebnis.decken[0]);

    nah("Nord vorher", ohne_dach(&p, &a, 0, NORD), [482.956, 103.163]);
    nah("Süd vorher", ohne_dach(&p, &a, 0, SUED), [409.056, 90.]);
    let vorher = decke(0);
    let stueck = |f: &std::collections::BTreeMap<String, [f64; 2]>, n: usize| f[&format!("{links}#{n}")];
    let wand_a = [1, 2, 3].map(|n| stueck(&vorher, n));
    let summe = [0, 1].map(|i| wand_a.iter().map(|f| f[i]).sum::<f64>());
    nah("Wand A vorher", summe, [445.118, 155.255]);
    nah("Abbruchstück", wand_a[1], [114.57, 41.907]);

    let bau = decke(1);
    nah("Nord während", ohne_dach(&p, &a, 1, NORD), [479.479, 101.813]);
    nah("Süd während", ohne_dach(&p, &a, 1, SUED), [407.095, 88.65]);
    nah("A links während", stueck(&bau, 1), [311.452, 106.363]);
    nah("A rechts während", stueck(&bau, 3), [19.095, 6.984]);
    let [oben, unten] = a.vergleich.abfangungen.as_slice() else { panic!("zwei Abfangungen") };
    nah("Abfangung y 4,40", oben.kraft.unwrap(), [66.323, 22.303]);
    nah("Abfangung y 5,60", unten.kraft.unwrap(), [53.686, 22.303]);
    assert!((bemessungslast(oben).unwrap() - 41.).abs() <= 0.25);

    let danach = decke(2);
    nah("Nord nachher", ohne_dach(&p, &a, 2, NORD), [482.956, 103.163]);
    nah("Süd nachher", ohne_dach(&p, &a, 2, SUED), [409.056, 90.]);
    nah("A links nachher", danach[&links], [311.452, 106.363]);
    nah("A rechts nachher", danach[&rechts], [19.095, 6.984]);
    let staebe = &a.vergleich.staende[2].ergebnis.staebe;
    let traeger = staebe.iter().find(|t| !t.stuetze).unwrap();
    nah("Träger", danach[&traeger.token], [114.57, 41.907]);
    assert!((traeger.last - 222.3).abs() <= 0.005 * 222.3, "{}", traeger.last);
    gleichgewicht(&p, &a);
}

#[test]
fn ohne_abfangung_warnt_der_ueberschlag() {
    let p = umbau();
    let a = rechnen(&p);
    let [l] = a.vergleich.luecken.as_slice() else { panic!("{:?}", a.vergleich.luecken) };
    assert!((l.laenge - 3.).abs() < 1e-6 && !l.einseitig && l.geschoss == 0);
    let last = l.last.unwrap();
    assert!(((last[0] + last[1]) / l.laenge - 52.2).abs() <= 0.3, "{last:?}");
    assert_eq!(a.vergleich.unguenstig, Zustand::Waehrend);
    assert!((a.vergleich.staende[1].spannweite - 10.).abs() < 0.01);
    nah("Nord ohne Abfangung", ohne_dach(&p, &a, 1, NORD), [540.242, 124.117]);
    gleichgewicht(&p, &a);

    let s = stand(&p);
    let warnung = s.meldungen.iter().find(|m| m.text.contains("eine Abfangung fehlt")).unwrap();
    assert_eq!(warnung.stufe, Stufe::Problem);
    assert!(warnung.text.contains("3,00 m") && warnung.text.contains("52 kN je Meter"), "{}", warnung.text);
    assert!(s.meldungen.iter().any(|m| m.text.contains("Am ungünstigsten ist der Zustand während des Umbaus")));
    assert!(s.offen.iter().any(|o| o.contains("Der Nachweis bleibt offen")));
    // Auch die schnelle erste Rückmeldung nennt die Stelle.
    let r = crate::mitrechnung::tragwerk::Tragwerk;
    let sofort = r.sofort(&p.umbaumodell(), &Abbruch::default()).unwrap().unwrap();
    assert!(sofort.meldungen.iter().any(|m| m.text.contains("eine Abfangung fehlt")));
}

#[test]
fn eine_abfangung_reicht_nicht_und_zaehlt_nur_im_bauzustand() {
    let mut p = umbau();
    let ohne = rechnen(&p);
    abfangen(&mut p, 4.4);
    let eine = rechnen(&p);
    assert!(eine.vergleich.luecken.iter().all(|l| l.einseitig) && eine.vergleich.luecken.len() == 1);
    let nachher = |a: &Auswertung| auflagerkraefte(&a.vergleich.staende[2].ergebnis.decken[0]);
    assert_eq!(nachher(&ohne), nachher(&eine));
    assert!(nachher(&eine).keys().all(|k| abfangung(k).is_none()));
}

#[test]
fn vorschlag_schliesst_die_luecke_in_einem_schritt() {
    let mut p = umbau();
    let schritte = p.back.len();
    Auftrag::Vorschlagen {}.ausfuehren(&mut p).unwrap();
    assert_eq!(p.back.len(), schritte + 1);
    let mut y: Vec<f64> = p.book.abfangungen.liste.iter().map(|a| a.angabe.a.y).collect();
    y.sort_by(f64::total_cmp);
    assert_eq!(y, [4.4, 5.6]);
    assert!(rechnen(&p).vergleich.luecken.is_empty());
    assert!(Auftrag::Vorschlagen {}.ausfuehren(&mut p).is_err());
}

#[test]
fn agent_nutzt_dieselbe_operation() {
    let mut p = umbau();
    let f = fachauftraege::finde("abfangung").unwrap();
    let auszug = (f.auszug)(&p).unwrap();
    assert_eq!(auszug["bestand_festgehalten"], true);
    let auftrag = r#"{"vorgang":"vorschlagen"}"#;
    let v = (f.vorschau)(&p, auftrag).unwrap();
    assert_eq!(v.aenderungen.len(), 2);
    assert!(p.book.abfangungen.is_empty());
    (f.ausfuehren)(&mut p, auftrag).unwrap();
    assert_eq!(p.book.abfangungen.liste.len(), 2);
    // Eine Tragkraft ohne Quelle wird abgelehnt.
    let ohne = r#"{"vorgang":"setzen","angabe":{"ebene":0,"a":{"x":1,"y":1},"b":{"x":2,"y":1},"tragkraft":{"kn":20,"beleg":" "}}}"#;
    assert!((f.vorschau)(&p, ohne).is_err());
}

#[test]
fn str09_agent_zeigt_abbruchtag_und_eigenlast_vor_der_annahme() {
    let mut p = umbau();
    let f = fachauftraege::finde("abfangung").unwrap();
    let b = crate::phasen::lastabtrag::bestand(&p.doc, &p.book).unwrap().unwrap();
    let wand = b.reste.keys().next().unwrap();
    let termin = serde_json::json!({"vorgang":"abbruchtag","wand":wand,"tag":3}).to_string();
    let v = (f.vorschau)(&p, &termin).unwrap();
    assert_eq!(v.aenderungen.len(), 1);
    assert!(p.book.abfangungen.is_empty());
    (f.ausfuehren)(&mut p, &termin).unwrap();
    assert_eq!(p.book.abfangungen.abbruch[wand].tag, 3);
    let mut a = angabe(4.4);
    a.eigengewicht = Some(Eigengewicht { kn_m: 1.25, beleg: "Montageblatt A".into() });
    a.bautage = Some([2, 4]);
    let x = serde_json::to_string(&Auftrag::Setzen { angabe: a.clone() }).unwrap();
    assert_eq!((f.vorschau)(&p, &x).unwrap().aenderungen.len(), 1);
    assert!(p.book.abfangungen.liste.is_empty());
    (f.ausfuehren)(&mut p, &x).unwrap();
    assert_eq!(p.book.abfangungen.liste[0].angabe, a);
    let dat = serde_json::to_vec(&p.book).unwrap();
    assert_eq!(serde_json::from_slice::<Book>(&dat).unwrap().abfangungen, p.book.abfangungen);
    let frei = serde_json::json!({"vorgang":"abbruchtag","wand":wand,"tag":3,"freigabe":true}).to_string();
    assert!((f.vorschau)(&p, &frei).is_err());
}
#[test]
fn zu_schwache_stuetzen_werden_genannt() {
    let mut p = umbau();
    abfangen(&mut p, 5.6);
    let mut x = angabe(4.4);
    x.abstand = Some(1.);
    x.tragkraft = Some(Tragkraft { kn: 20., beleg: "Datenblatt Beispielstütze".into() });
    Auftrag::Setzen { angabe: x.clone() }.ausfuehren(&mut p).unwrap();
    let zu_schwach = |p: &Plan| rechnen(p).meldungen.iter().any(|m| m.text.contains("angegeben sind"));
    assert!(zu_schwach(&p));
    x.tragkraft.as_mut().unwrap().kn = 45.;
    Auftrag::Aendern { abfangung: "AB-02".into(), angabe: x }.ausfuehren(&mut p).unwrap();
    assert!(!zu_schwach(&p));
}

/// Ohne Umbauakte sind nur Wände und Öffnungen des Bestands bekannt. Der neue
/// Träger darf die fehlende Abfangung trotzdem nicht verdecken.
#[test]
fn bestand_ohne_umbauakte_warnt_ebenfalls() {
    let mut p = umbau();
    p.book.renovation = None;
    let a = rechnen(&p);
    assert_eq!(a.vergleich.luecken.len(), 1);
    assert!(a.offen.iter().any(|o| o.contains("Umbauakte")));
}

#[test]
fn projektdateien_ohne_abfangung_bleiben_gleich() {
    let alt = serde_json::to_value(Book::default()).unwrap();
    assert!(alt.get("abfangungen").is_none());
    assert!(serde_json::from_value::<Book>(alt).unwrap().abfangungen.is_empty());
    let mut p = umbau();
    abfangen(&mut p, 4.4);
    let text = serde_json::to_string(&p.book).unwrap();
    assert_eq!(serde_json::from_str::<Book>(&text).unwrap().abfangungen, p.book.abfangungen);
}

#[test]
fn abfangung_folgt_dem_geschoss() {
    let mut b = Book::default();
    let mut a = angabe(1.);
    a.ebene = 1;
    b.abfangungen.liste.push(Abfangung { id: 1, angabe: a });
    assert!(Abfangungen::umordnen(&mut b, &[Some(0), Some(2)]).is_empty());
    assert_eq!(b.abfangungen.liste[0].angabe.ebene, 2);
    assert_eq!(Abfangungen::umordnen(&mut b, &[Some(0), Some(1), None]).len(), 1);
    assert!(b.abfangungen.is_empty());
}
