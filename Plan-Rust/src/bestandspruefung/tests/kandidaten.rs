//! Kandidaten aus dem Scan und Reihenfolge der Lücken.
use super::*;

#[test]
fn unbekannte_klassen_und_defekte_belege_bleiben_vertraeglich() {
    let p = plan();
    let b = bericht(&p, &scans(&p));
    let an = |b: &Bericht, n: &str| {
        b.vorschlaege
            .iter()
            .find(|v| v.stelle.nummer.as_deref() == Some(n))
            .unwrap()
            .clone()
    };
    assert_eq!(an(&b, "1.1.3").stand, Stand::Unklar);
    let unbekannt = an(&b, "1.1.4");
    assert_eq!(unbekannt.stand, Stand::Unklar);
    assert!(unbekannt.grund.contains("Revisionsklappe"));
    assert_eq!(
        vorschlag(&b, FENSTER, Merkmal::Breite).stand,
        Stand::Gestuetzt
    );

    // Von Hand eingezeichnet: Diese Lücke ist erledigt, die andere bleibt.
    let mut d = p.doc.clone();
    d.items.push(teil(
        203,
        Kind::Window,
        [4.2, 0.],
        [4.7, 0.],
        0.6,
        1.0,
        WAND,
    ));
    let b = abgleich::bericht(&d, &p.book, &scans(&p), &[]).unwrap();
    assert_eq!(an(&b, "1.1.3").stand, Stand::Gestuetzt);
    assert_eq!(an(&b, "1.1.4").stand, Stand::Unklar);

    for kaputt in [
        json!(null),
        json!([5, {"snapshot": null}, {"snapshot": {"items": [{"room": 0}, "x"]}}]),
    ] {
        assert!(aus_json(&p.doc, &p.book, &kaputt).teile.is_empty());
    }
    // Ein Ersatz mit derselben Nummer erbt den Scanbezug nicht.
    let mut fremd = beleg(&p);
    fremd[0]["snapshot"]["items"][0]["key"] = json!("item/999");
    assert!(!aus_json(&p.doc, &p.book, &fremd).teile.contains_key(&WAND));
}

#[test]
fn reihenfolge_folgt_den_entscheidungen_und_nennt_den_grund() {
    let mut p = plan();
    let s = scans(&p);
    let rang = |b: &Bericht, id: u32| {
        b.luecken
            .iter()
            .find(|l| l.stelle == Stelle::neu(id, Merkmal::Wandstaerke))
            .unwrap()
            .clone()
    };
    // Gleiche Entscheidungen: Die Wand mit zwei Laibungen klärt mehr.
    let b = bericht(&p, &s);
    let wand = rang(&b, WAND);
    assert!(wand.rang < rang(&b, NACHBAR).rang);
    assert_eq!(wand.klaert_mit.len(), 2);
    assert!(b.luecken.iter().enumerate().all(|(i, l)| l.rang == i + 1));
    // Ein beauftragter Schaden an der Nachbarwand geht allem vor.
    p.book.bestand.schaeden.insert(
        1,
        Schaden {
            id: 1,
            ort: Ort {
                bauteil: NACHBAR,
                ebene: 0,
                station: 1.,
                hoehe: 1.,
                seite: Seite::Links,
                punkt: Pt::new(6., 1.),
            },
            kategorie: Kategorie::Riss,
            quelle: quelle(),
            stand: crate::bestand::Stand::Beauftragt,
            notiz: String::new(),
            geaendert: "2026-12-01".into(),
        },
    );
    let b = bericht(&p, &s);
    let erste = &b.luecken[0];
    assert_eq!(erste.stelle, Stelle::neu(NACHBAR, Merkmal::Wandstaerke));
    assert!(erste.kritisch && erste.warum.contains("Fertigung und Umbau"));
    assert!(erste
        .entscheidungen
        .iter()
        .any(|e| e.text.contains("S1 · Riss")));
}

/// Eine einzige Entscheidung der früheren Stufe wiegt mehr als viele der
/// späteren. Danach zählen Stand, Mitklärung und Nummer.
#[test]
fn reihenfolge_ist_keine_summe() {
    let luecke = |id: u32, stufen: &[Stufe], stand: Stand, mit: usize| Luecke {
        rang: 0,
        stelle: Stelle::neu(id, Merkmal::Wandstaerke),
        titel: format!("Wand #{id}"),
        stand,
        kritisch: false,
        entscheidungen: stufen
            .iter()
            .enumerate()
            .map(|(i, s)| Entscheidung {
                stufe: *s,
                text: format!("Probe {i}"),
            })
            .collect(),
        klaert_mit: vec!["Probe".into(); mit],
        schritt: String::new(),
        warum: String::new(),
    };
    use Stufe::*;
    let folge = [
        luecke(9, &[Ausfuehrung], Stand::Angenommen, 0),
        luecke(8, &[Detail, Detail], Stand::Angenommen, 0),
        luecke(7, &[Detail, Unterlagen, Unterlagen], Stand::Angenommen, 5),
        luecke(6, &[Unterlagen], Stand::Widerspruch, 0),
        luecke(5, &[Unterlagen], Stand::Angenommen, 2),
        luecke(3, &[Unterlagen], Stand::Angenommen, 1),
        luecke(4, &[Unterlagen], Stand::Angenommen, 1),
    ];
    for (a, b) in folge.iter().zip(folge.iter().skip(1)) {
        assert_eq!(rangfolge::reihenfolge(a, b).0, std::cmp::Ordering::Less);
        assert_eq!(rangfolge::reihenfolge(b, a).0, std::cmp::Ordering::Greater);
    }
}

/// Musterhaus: Das Feldbuch führt die Ostwand mit 5973 ± 2 mm bei 6000 mm im
/// Plan. Geprüft wird nur dieses Maß. Ein Projekt ohne Aufmaß hat keine Lücken.
#[test]
fn feldbuch_und_projekt_ohne_aufmass() {
    let (d, b) = crate::wohnhaus::project().unwrap();
    let r = pruefen(&d, &b, &[]).unwrap();
    let v = vorschlag(&r, 122, Merkmal::Laenge);
    assert_eq!(
        (v.stand, v.plan_mm, v.ziel_mm),
        (Stand::Widerspruch, Some(6000.), Some(5973.))
    );
    assert!(!r
        .vorschlaege
        .iter()
        .any(|v| v.stelle == Stelle::neu(122, Merkmal::Wandstaerke)));

    let p = plan();
    let leer = pruefen(&p.doc, &p.book, &[]).unwrap();
    assert!(leer.vorschlaege.is_empty() && leer.luecken.is_empty() && leer.hinweise.is_empty());
}
