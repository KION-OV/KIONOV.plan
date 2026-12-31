//! Externe Blätter bleiben im lokalen Prüfverzeichnis.
//! Ein Klick muss auch bei mehreren Zeichnungen genau einen Raum liefern.
use super::*;

#[test]
#[ignore = "Erfordert die separat gerenderten Zeichnungen aus Croydon. Siehe ENT-03."]
fn ausgewaehlter_raum_mit_erker_und_einbauten() {
    let ort = std::env::var_os("PLAN_TEST_SKIZZEN").expect("Eingangsordner fehlt");
    let mut bilder = Vec::new();
    for (i, hash) in [
        "f7179b088ab43872ab8e8b188d5f69664dabe91e88166917fb765e6817a33238",
        "c6ca77eda8523622926b49f255813cf3408438a029b860ac6c28fcfce2a0f43a",
        "781380b19d520db94fb98d50b1ea9c0ab5277c25dfb807de6ca091a0c344ee2a",
        "4f42571b11ea7be47790d6a05d8d171f1e0a9ba39872730920da5fe46ff919be",
        "5f694e856366b85edfe57f94d7acb9e97c3ad50fe41191fe896cbbde674a7122",
    ]
    .iter()
    .enumerate()
    {
        let pfad = Path::new(&ort).join(format!("Croydon-120-{}.png", i + 2));
        let bytes = std::fs::read(pfad).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&bytes)), *hash);
        bilder.push(Arc::new(Photo::load(&bytes).unwrap()));
    }
    // Linker Blattrand, reines Raster, Symbol im Zimmer und leeres Feld.
    for (n, p) in [
        (2usize, [19., 450.]),
        (4, [372., 190.]),
        (6, [277., 631.]),
        (6, [857., 1029.]),
    ] {
        assert!(linien::waehlen(&bilder[n - 2].gray, p, true).is_err());
    }
    let mut grenzen: Vec<Vec<XY>> = Vec::new();
    for (n, p, ecken, anzahl) in [
        (3usize, [849., 954.], 4, 1),
        (3, [829., 1091.], 4, 2),
        (3, [771., 1189.], 8, 1),
        (3, [771., 1289.], 12, 1),
        (4, [254., 180.], 4, 1),
        (4, [243., 317.], 4, 2),
        (4, [177., 460.], 8, 1),
        (4, [194., 603.], 12, 1),
        (4, [509., 317.], 4, 1),
        (4, [429., 469.], 8, 1),
        (4, [477., 609.], 12, 1),
        (4, [246., 977.], 4, 2),
        (4, [169., 1109.], 8, 1),
        (4, [194., 1249.], 12, 1),
        (4, [429., 1109.], 8, 1),
        (4, [477., 1257.], 12, 1),
        (5, [280., 694.], 4, 2),
        (5, [177., 826.], 8, 1),
        (5, [211., 997.], 12, 1),
    ] {
        let photo = &bilder[n - 2];
        let mut pad = Pad::default();
        pad.state.1 = Some(photo.clone());
        pad.state.0.room = true;
        pad.state.0.innen = true;
        pad.reset_tool(Tool::Teil);
        pad.gefunden(linien::waehlen(&photo.gray, p, true).unwrap());
        let s = &mut pad.state.0;
        assert_eq!(
            (
                s.lines.ring.len(),
                s.lines.inside.len(),
                s.lines.cuts.len(),
                s.lines.luecken.len()
            ),
            (ecken, 0, 0, anzahl),
            "Blatt {n}, Klick {p:?}"
        );
        // Drei Zeichnungen auf derselben Seite. Die Küchenschränke
        // verschieben keine Wände. Der Erker bleibt auch im zweiten Stand.
        if n == 4 {
            let mut r = s.lines.ring.clone();
            let x = r.iter().map(|p| p[0]).reduce(f64::min).unwrap();
            let y = r.iter().map(|p| p[1]).reduce(f64::min).unwrap();
            for v in &mut r {
                v[0] -= x;
                v[1] -= y;
            }
            grenzen.push(r);
        }
        // Für alle Einzelfälle eine gemeinsame Maßannahme verwenden.
        // Auf den verschiedenen Blättern gilt kein einheitlicher Maßstab.
        s.reference = vec![[0., 0.], [100., 0.]];
        s.length = 2.5;
        s.assumed = true;
        let mut plan = Box::new(Plan::new(&Default::default()));
        plan.replace(Doc::default(), "Einzelraum");
        assert!(s.prepare(&plan, Some(photo.as_ref()), None).is_err());
        for _ in 0..anzahl {
            s.zuordnen(Some(false)).unwrap();
        }
        uebernehmen(&mut plan, &mut pad).unwrap();
        let raeume = crate::raeume::erkennen(&plan.doc);
        assert_eq!(raeume.len(), 1);
        assert_eq!(plan.doc.items.len(), ecken + anzahl);
        assert_eq!(
            plan.doc
                .items
                .iter()
                .filter(|x| x.kind == Kind::Door)
                .count(),
            anzahl
        );
        assert!(plan.book.skizzen[0].assumed && plan.book.skizzen[0].innen);
        println!(
            "Seite {n} · {p:?} · {ecken} Wände · bestätigte Türen · {anzahl} · {:.2} m²",
            raeume[0].flaeche
        );
    }
    assert_eq!(grenzen.len(), 12);
    // Fünf Paare in der Reihenfolge der Klicks auf Blatt 4. Beide Richtungen
    // prüfen, damit jede Ecke im anderen Stand ein Gegenstück haben muss.
    for (i, j) in [(1usize, 7usize), (2, 8), (3, 9), (5, 10), (6, 11)] {
        assert_eq!(grenzen[i].len(), grenzen[j].len());
        let mut versatz = 0_f64;
        for (von, nach) in [(i, j), (j, i)] {
            for &a in &grenzen[von] {
                let d = grenzen[nach]
                    .iter()
                    .map(|&b| dist(a, b))
                    .reduce(f64::min)
                    .unwrap();
                assert!(
                    d < 4.,
                    "Versatz {d:.3} px an {a:?} zwischen {von} und {nach}"
                );
                versatz = versatz.max(d);
            }
        }
        println!("Blatt 4 · {i} ↔ {j} · größter Versatz {versatz:.3} px");
    }
}
