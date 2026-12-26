//! DET-03, DET-04 · Lesbarkeit des Planblatts mit eigenen Angaben. Geprüft
//! werden Schrifthöhe und freie Flächen in jedem Maßstab, Schnitt und jeder
//! Sprache. Alle Angaben sind synthetisch.
use super::{
    anordnung::{bezugslinie, freier_platz, radius, schneiden, schriftfelder, um, umbrechen, Feld},
    stift::{DICK, E, P, TEXT},
    tests::{buch, raum},
    zusatz::FUND,
    *,
};
use crate::{
    anschlussdetail::{
        zusatz, Abdichtung, Angabe, Band, Befehl, Befestigung, Grundlage, Mittel, Sonnenschutz, Wartungsseite,
        ANSCHLUESSE,
    },
    detail::Book,
    kern::Doc,
    oeffnung::{Verschattung, Verschattungsart},
    planbuch::Sprache,
};

const Q: &str = "Synthetischer Prüfwert";
const SCHNITTE: [Cut; 3] = [Cut::Sill, Cut::Jamb, Cut::Head];
/// Länger als eine Textspalte und mit einem überlangen Wort.
const PRODUKT: &str = "Vlieskaschiertes Fensteranschlussband Fassadenlaibungsdichtungsbahnenverklebung innen";

/// Fenster mit Raffstore, langen Namen und vielen offenen Punkten.
fn projekt() -> (Doc, Book) {
    let doc = raum(1.2, 1.3, 0.9);
    let mut book = buch(&doc);
    let typ = book.oeffnungen.0.get_mut(&10).unwrap();
    typ.verschattung = Some(Verschattung::vorgabe(Verschattungsart::Raffstore));
    let band = Band { bezeichnung: PRODUKT.into(), breite: Some(92.5), quelle: Q.into(), ..Band::default() };
    let abdichtung = Abdichtung {
        innen: ANSCHLUESSE.into_iter().map(|a| (a, band.clone())).collect(),
        kasten: Angabe { text: "Dämmkeil".into(), quelle: String::new() },
        ..Abdichtung::default()
    };
    let mittel = Mittel {
        bezeichnung: PRODUKT.into(),
        achse: Some(20.),
        eckabstand: Some(150.),
        abstand: Some(500.),
        randabstand: Some(60.),
        verankerung: Some(60.),
        ..Mittel::default()
    };
    let befestigung = Befestigung {
        mittel: ANSCHLUESSE.into_iter().map(|a| (a, mittel.clone())).collect(),
        sonnenschutz: Sonnenschutz {
            einbau_tiefe: Some(400.),
            schiene_tiefe: Some(60.),
            wartung: Some(Wartungsseite::Aussen),
            // Weit mehr als der Raum neben der Zeichnung.
            wartung_raum: Some(1500.),
            ..Sonnenschutz::default()
        },
        ..Befestigung::default()
    };
    let stand = Grundlage::neu(&doc, &book, 10).unwrap().stand();
    let befehl = Befehl::Abdichtung { teil: 10, stand: stand.clone(), abdichtung };
    let book = befehl.anwenden(&doc, &book).unwrap().0;
    let book = Befehl::Befestigung { teil: 10, stand, befestigung }.anwenden(&doc, &book).unwrap().0;
    (doc, book)
}
/// Jede Zeichnung in jeder Sprache mit ihrer Bezeichnung.
fn zeichnungen() -> Vec<(String, u32, Bild, Zusatz)> {
    let (doc, book) = projekt();
    let g = Grundlage::neu(&doc, &book, 10).unwrap();
    let mut out = Vec::new();
    for lang in 0..4 {
        for cut in SCHNITTE {
            let z = zusatz(&doc, &book, 10, cut, Sprache::neu(lang)).unwrap();
            for m in MASSSTAEBE {
                let b = zeichne_mit(&g.daten, &g.spec, cut, Stufe(m), Some(&z)).unwrap();
                out.push((format!("{cut:?} 1:{m}, Sprache {lang}"), m, b, z.clone()));
            }
        }
    }
    out
}
fn texte(b: &Bild) -> Vec<&str> {
    b.marks.iter().filter_map(|m| if let Mark::Text(_, t, ..) = m { Some(t.as_str()) } else { None }).collect()
}
/// Kreise der Nummern, ohne die Punkte an ihrem Ort.
fn nummernkreise(b: &Bild) -> Vec<(P, f32)> {
    let kreis = |m: &Mark| match m {
        Mark::Circle(p, r, _, rand, w) if *rand == FUND && *w == DICK => Some((*p, *r)),
        _ => None,
    };
    b.marks.iter().filter_map(kreis).collect()
}
/// Etwas kleiner, damit sich berührende Flächen nicht zählen.
fn innen([x0, y0, x1, y1]: Feld) -> Feld {
    let rand = 0.02 * E;
    [x0 + rand, y0 + rand, x1 - rand, y1 - rand]
}

#[test]
fn schrift_ist_in_jedem_massstab_mindestens_2_2_mm_hoch() {
    for (name, _, b, _) in zeichnungen() {
        assert!(b.fest, "{name}: Das Planbuch darf die Schrift nicht verkleinern");
        for m in &b.marks {
            if let Mark::Text(_, t, groesse, ..) = m {
                assert!(*groesse / E >= 2.2 - 1e-4, "{name}: „{t}“ mit {} mm", groesse / E);
                assert!(!t.trim().is_empty(), "{name}: leerer Text");
            }
        }
    }
}

#[test]
fn texte_ueberdecken_sich_nicht() {
    for (name, _, b, _) in zeichnungen() {
        let (felder, t) = (schriftfelder(&b), texte(&b));
        assert_eq!(felder.len(), t.len());
        for i in 0..felder.len() {
            for k in 0..i {
                let frei = !schneiden(&innen(felder[i]), &innen(felder[k]));
                assert!(frei, "{name}: „{}“ über „{}“", t[i], t[k]);
            }
        }
    }
}

#[test]
fn nummern_liegen_frei_und_fassen_ihre_zahl() {
    for (name, m, b, _) in zeichnungen() {
        let (kreise, felder, t) = (nummernkreise(&b), schriftfelder(&b), texte(&b));
        assert_eq!(kreise.is_empty(), m > 20, "{name}");
        for (i, (p, r)) in kreise.iter().enumerate() {
            let feld = innen(um(*p, *r));
            let drin: Vec<usize> = (0..felder.len()).filter(|k| schneiden(&feld, &felder[*k])).collect();
            assert_eq!(drin.len(), 1, "{name}: {:?}", drin.iter().map(|k| t[*k]).collect::<Vec<_>>());
            let zahl = felder[drin[0]];
            assert!(zahl[0] >= p[0] - r && zahl[2] <= p[0] + r, "{name}: „{}“ ragt aus dem Kreis", t[drin[0]]);
            for (q, s) in &kreise[..i] {
                assert!(!schneiden(&feld, &innen(um(*q, *s))), "{name}: zwei Nummern übereinander");
            }
        }
    }
}

/// Bei 1:20 steht jede Nummer mit ihrer Bedeutung unter der Maßtafel, bei
/// 1:10 und feiner neben der Zeichnung.
#[test]
fn jede_nummer_hat_eine_erklaerung() {
    for (name, m, b, z) in zeichnungen() {
        let t = texte(&b);
        for f in z.funde.iter().filter(|_| m <= 20) {
            let anfang = if m == 20 { format!("{}: ", f.nr) } else { format!("{} · ", f.nr) };
            // Die Laibung zeigt im Knoten nur die linke Seite.
            let gezeigt = m == 20 || f.seite != Some(Seite::Rechts);
            assert_eq!(t.iter().any(|t| t.starts_with(&anfang)), gezeigt, "{name}: {anfang}");
        }
    }
}

/// Ein tiefer Wartungsraum darf die Zeichnung nicht über das Blatt hinaus
/// verbreitern.
#[test]
fn wartungsraum_bleibt_im_blatt() {
    for (name, m, b, _) in zeichnungen() {
        let g = stift::grenzen(&b);
        if (10..=20).contains(&m) {
            assert!((g[2] - g[0]) / E < 220., "{name}: {} mm breit", (g[2] - g[0]) / E);
        }
    }
}

#[test]
fn ohne_eigene_angaben_bleibt_die_zeichnung_unveraendert() {
    let doc = raum(1.2, 1.3, 0.9);
    let book = buch(&doc);
    let g = Grundlage::neu(&doc, &book, 10).unwrap();
    for cut in SCHNITTE {
        assert!(zusatz(&doc, &book, 10, cut, Sprache::neu(2)).is_none());
        for m in MASSSTAEBE {
            let b = zeichne_mit(&g.daten, &g.spec, cut, Stufe(m), None).unwrap();
            assert!(!b.fest, "Das Planbuch übersetzt dieses Blatt weiter selbst");
            assert!(texte(&b).contains(&"AUSSEN"));
        }
    }
}

#[test]
fn umbruch_haelt_die_breite_und_verliert_nichts() {
    let breite = 34. * E;
    let zeilen = umbrechen(PRODUKT, breite, true);
    assert!(zeilen.len() > 2, "{zeilen:?}");
    let ohne = |t: &str| t.replace(' ', "");
    assert_eq!(ohne(&zeilen.concat()), ohne(PRODUKT));
    for z in &zeilen {
        let mut b = Bild::default();
        b.text(0., 0., z.as_str(), TEXT, 0, true, -1);
        let f = schriftfelder(&b)[0];
        assert!(f[2] - f[0] <= breite + 0.01, "{z}");
    }
    assert_eq!(umbrechen("Kurz", breite, false), ["Kurz"]);
    assert!(umbrechen("  ", breite, false).is_empty());
}

#[test]
fn bezugslinie_laesst_schrift_frei() {
    let feld: Feld = [4. * E, -E, 6. * E, E];
    let mut b = Bild::default();
    bezugslinie(&mut b, [0., 0.], [10. * E, 0.], 0, &[feld]);
    let striche: Vec<[f32; 2]> = b
        .marks
        .iter()
        .filter_map(|m| if let Mark::Line(a, c, ..) = m { Some([a[0], c[0]]) } else { None })
        .collect();
    assert_eq!(striche.len(), 2, "{striche:?}");
    assert!(striche[0][1] < feld[0] && striche[1][0] > feld[2], "{striche:?}");
    // Ohne Hindernis bleibt es ein Strich.
    let mut b = Bild::default();
    bezugslinie(&mut b, [0., 0.], [10. * E, 0.], 0, &[]);
    assert_eq!(b.marks.len(), 1);
}

#[test]
fn nummer_weicht_auf_den_naechsten_freien_platz_aus() {
    let r = radius("1");
    assert_eq!(freier_platz([0., 0.], r, &[]), [0., 0.]);
    assert!(radius("B12") > r, "Eine längere Nummer bekommt einen größeren Kreis");
    let belegt = [um([0., 0.], 2. * E)];
    let p = freier_platz([0., 0.], r, &belegt);
    assert!(!schneiden(&um(p, r), &belegt[0]));
    assert!(p[0].hypot(p[1]) < 8. * E, "{p:?}");
}
