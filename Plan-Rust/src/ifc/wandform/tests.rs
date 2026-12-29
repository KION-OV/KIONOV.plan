//! BIM-46 · Körper und Mengen der IFC-Datei gegen
//! Plan-Rust/Test/BIM-46/Handrechnung.md.
use super::*;
use crate::fensterprobe::wandformbild::{geformt, modell, raum, raum_geformt};

#[track_caller]
fn nah(a: f64, b: f64, e: f64) {
    assert!((a - b).abs() <= e, "Soll {b}, ist {a}");
}
fn datei((doc, book): &(Doc, Book), schema: Schema) -> String {
    crate::ifc_check::checked_schema(doc, book, &book.meta, schema).unwrap().0
}
/// Alle Zahlen eines Eintrags in ihrer Reihenfolge.
fn zahlen(t: &str) -> Vec<f64> {
    t.split(|c: char| !(c.is_ascii_digit() || "+-.E".contains(c))).filter_map(|x| x.parse().ok()).collect()
}
/// Zeilennummer und Inhalt je Eintrag dieser Klasse.
fn eintraege<'a>(t: &'a str, klasse: &str) -> Vec<(usize, &'a str)> {
    let marke = format!("={klasse}(");
    let zeile = |l: &'a str| {
        let (id, rest) = l.split_once(marke.as_str())?;
        Some((id.trim().strip_prefix('#')?.parse().ok()?, rest))
    };
    t.lines().filter_map(zeile).collect()
}
/// Volumen aller Flächenmodelle.
fn volumen(t: &str) -> Vec<f64> {
    let punkte: HashMap<usize, Vec<f64>> =
        eintraege(t, "IFCCARTESIANPOINTLIST3D").into_iter().map(|(id, r)| (id, zahlen(r))).collect();
    let koerper = |(_, r): (usize, &str)| {
        let (liste, rest) = r.split_once(',').unwrap();
        let p = &punkte[&liste.trim_start_matches('#').parse::<usize>().unwrap()];
        let ecke = |i: f64| {
            let i = 3 * (i as usize - 1);
            [p[i], p[i + 1], p[i + 2]]
        };
        let ecken: Vec<_> = zahlen(rest).into_iter().map(ecke).collect();
        assert_eq!(ecken.len() % 3, 0);
        let spat = |t: &[[f64; 3]]| {
            let [a, b, c] = [t[0], t[1], t[2]];
            a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
        };
        ecken.chunks(3).map(spat).sum::<f64>() / 6.
    };
    eintraege(t, "IFCTRIANGULATEDFACESET").into_iter().map(koerper).collect()
}
fn mengen(t: &str, name: &str) -> Vec<f64> {
    let marke = format!("('{name}',$,");
    t.lines().filter_map(|l| l.split_once(marke.as_str())).map(|(_, r)| zahlen(r)[0]).collect()
}

#[test]
fn koerper_und_mengen_wie_von_hand() {
    for schema in Schema::ALLE {
        let t = datei(&geformt(), schema);
        let v = volumen(&t);
        assert!(v.iter().all(|v| *v > 0.), "Eine Hülle zeigt nach innen: {v:?}");
        let anzahl = |soll: f64, e: f64| v.iter().filter(|v| (*v - soll).abs() < e).count();
        assert_eq!(anzahl(3., 1e-7), 1, "{v:?}");
        assert_eq!(anzahl(4.826258, 1e-4), 1, "{v:?}");
        assert_eq!(anzahl(0.4836, 1e-4), 2, "{v:?}");
        let mut netto = mengen(&t, "NetVolume");
        netto.retain(|v| [2.532, 4.358258].iter().any(|s| (v - s).abs() < 1e-6));
        // Die geneigte und die gerade Wand haben dasselbe Volumen.
        assert_eq!(netto.len(), 3, "{schema:?}");
        nah(mengen(&t, "CurveRadius")[0].abs(), 5., 1e-9);
        nah(mengen(&t, "LeanPerMetre")[0], 0.1, 1e-12);
        let klasse = |k: &str| eintraege(&t, k).len();
        assert_eq!(
            [klasse("IFCWALL"), klasse("IFCWINDOW"), klasse("IFCRELVOIDSELEMENT"), klasse("IFCRELFILLSELEMENT")],
            [3; 4]
        );
        // Nur die gerade Wand hat Schichten mit Lage zur Achse.
        assert_eq!(klasse("IFCMATERIALLAYERSETUSAGE"), 1);
    }
}

#[test]
fn gerade_waende_bleiben_einfache_koerper() {
    for schema in Schema::ALLE {
        let t = datei(&modell(), schema);
        assert!(eintraege(&t, "IFCTRIANGULATEDFACESET").is_empty());
        assert_eq!(eintraege(&t, "IFCMATERIALLAYERSETUSAGE").len(), 3);
    }
}

/// BIM-48 · Raum und Schichten gegen Plan-Rust/Test/BIM-48/Handrechnung.md.
#[test]
fn raum_und_schichtmengen_wie_im_raumbuch() {
    let stand = raum_geformt();
    let (doc, book) = &stand;
    let liste = crate::schichten::mengen(doc, book);
    for schema in Schema::ALLE {
        let t = datei(&stand, schema);
        let hat = |name: &str, soll: f64, e: f64| mengen(&t, name).iter().any(|v| (v - soll).abs() < e);
        assert!(hat("NetFloorArea", 30.804284, 1e-5), "{schema:?}");
        assert!(hat("Volume", 75.229459, 1e-5), "{schema:?}");
        // Der Körper des Raums steht nach der Sehnenteilung mit demselben Inhalt da.
        let koerper = volumen(&t);
        assert!(koerper.iter().all(|v| *v > 0.), "Eine Hülle zeigt nach innen: {koerper:?}");
        assert_eq!(koerper.iter().filter(|v| (*v - 75.229459).abs() < 1e-3).count(), 1, "{koerper:?}");
        for (name, mm, nr) in [
            ("ExteriorFinishVolume", 15., 0),
            ("InsulationVolume", 100., 1),
            ("CoreVolume", 170., 2),
            ("InteriorFinishVolume", 15., 3),
        ] {
            let ist = mengen(&t, name);
            assert_eq!(ist.len(), 4, "{name}");
            for wand in 1..=4 {
                let m = liste.iter().filter(|m| m.wall == wand && !m.edge_band).nth(nr).unwrap();
                nah(m.mm, mm, 1e-3);
                assert!(ist.iter().any(|v| (v - m.volume).abs() < 1e-6), "{name} Wand {wand}: {ist:?}");
            }
        }
    }
}

/// Ohne Wandform stehen Raum und Wände wie bisher in der Datei.
#[test]
fn gerader_raum_bleibt_ein_einfacher_koerper() {
    let t = datei(&raum(), Schema::ALLE[0]);
    assert!(mengen(&t, "CoreVolume").is_empty());
    assert!(eintraege(&t, "IFCTRIANGULATEDFACESET").is_empty());
    assert!(mengen(&t, "Volume").iter().any(|v| (v - 66.975).abs() < 1e-6));
}
