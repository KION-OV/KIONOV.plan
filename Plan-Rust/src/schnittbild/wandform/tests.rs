//! BIM-46 · Schnittkanten und Flächen gegen Plan-Rust/Test/BIM-46/Handrechnung.md.
use super::*;
use crate::fensterprobe::wandformbild::{geformt, modell, GEBOGEN, GENEIGT, GERADE};
use crate::papier::Mark;

#[track_caller]
fn nah(a: f64, b: f64, e: f64) {
    assert!((a - b).abs() <= e, "Soll {b}, ist {a}");
}
/// Alle Schichten einer Wand auf der Schnittlinie, ohne ihre Laibungen.
fn schnitt(id: u32, a: Pt, b: Pt) -> Vec<Trapez> {
    let (doc, book) = geformt();
    let items = Elements::new(&doc);
    let formen = Formen::neu(&book, &items);
    let (form, w) = (formen.get(id).unwrap(), items.get(&id).unwrap());
    let holes: Vec<_> = items.children(id).collect();
    let mut teile = crate::schichten::einzelwand(&doc, &book, w, &holes).unwrap().teile;
    // Die Laibungsstreifen liegen in der Öffnung.
    teile.retain(|t| !t.laibung);
    let koerper = crate::baukoerper::wandform::schichtung::Schichtung::neu(form, w, &teile, [0.; 2]).alle(&teile, TOL);
    koerper.iter().flat_map(|k| im_schnitt(&schneiden(&k.dreiecke(), a, b), a.dist(b))).collect()
}
fn flaeche(t: &[Trapez]) -> f64 {
    t.iter().map(Trapez::flaeche).sum()
}
fn spanne(t: &[Trapez]) -> [f64; 2] {
    t.iter().fold([f64::MAX, f64::MIN], |[a, b], t| [a.min(t.t[0]), b.max(t.t[1])])
}

#[test]
fn geneigte_wand_durch_und_neben_dem_fenster() {
    let t = schnitt(GENEIGT, Pt::new(2., -1.), Pt::new(2., 1.));
    nah(flaeche(&t), 0.36, 1e-6);
    let [a, b] = spanne(&t);
    nah(a, 0.85, 1e-6);
    nah(b, 1.40, 1e-6);
    let t = schnitt(GENEIGT, Pt::new(0.5, -1.), Pt::new(0.5, 1.));
    nah(flaeche(&t), 0.75, 1e-6);
}

#[test]
fn gebogene_wand_im_scheitel_und_daneben() {
    let t = schnitt(GEBOGEN, Pt::new(3., 3.), Pt::new(3., 6.));
    nah(flaeche(&t), 0.36, 1e-3);
    let [a, b] = spanne(&t);
    nah(a, 1.85, 4e-4);
    nah(b, 2.15, 4e-4);
    let t = schnitt(GEBOGEN, Pt::new(1., 3.), Pt::new(1., 6.));
    nah(flaeche(&t), 0.818401, 2e-3);
    let [a, b] = spanne(&t);
    nah(a, 1.418427, 5e-4);
    nah(b, 1.745788, 5e-4);
}

#[test]
fn schnittprofil_folgt_dem_wandfuss() {
    let (doc, book) = geformt();
    let formen = Formen::neu(&book, &Elements::new(&doc));
    let p = crate::schnitt::berechne(&doc, Pt::new(2., -1.), Pt::new(2., 1.));
    let teile = formen.profil(&p, || crate::raeume::im_modell(&doc, &book).into()).unwrap().parts;
    let t: Vec<_> = teile.iter().filter(|t| t.wall == GENEIGT).collect();
    assert_eq!(t.len(), 1, "{teile:?}");
    assert_eq!((t[0].opening, t[0].outside_left), (Some(GENEIGT + 10), true));
    nah(t[0].x0, 0.85, 1e-9);
    nah(t[0].x1, 1.15, 1e-9);
}

fn zeichen(doc: &Doc, book: &Book, a: Pt, b: Pt) -> Vec<String> {
    let (bild, _) = canvas(doc, book, &crate::schnitt::berechne(doc, a, b), None);
    let text = |m: &Mark| match m {
        Mark::Line(a, b, w, c) => format!("L {a:?} {b:?} {w} {c}"),
        Mark::Poly(p, f, s, w) => format!("P {p:?} {f} {s} {w}"),
        Mark::Circle(p, r, f, s, w) => format!("K {p:?} {r} {f} {s} {w}"),
        Mark::Text(p, t, g, c, k, a) => format!("T {p:?} {t} {g} {c} {k} {a}"),
    };
    bild.marks.iter().map(text).collect()
}

/// Das Schnittbild der geraden Wand ändert sich nicht, die geneigte steht
/// anders im Bild als ihre lotrechte Fassung.
#[test]
fn schnittbild_nur_bei_eigener_form_anders() {
    let ((doc, gerade), (_, eigen)) = (modell(), geformt());
    let (a, b) = (Pt::new(2., 9.), Pt::new(2., 11.));
    assert!(doc.items.iter().any(|w| w.id == GERADE));
    let vorher = zeichen(&doc, &gerade, a, b);
    assert!(!vorher.is_empty());
    assert!(vorher == zeichen(&doc, &eigen, a, b));
    let (a, b) = (Pt::new(2., -1.), Pt::new(2., 1.));
    assert!(zeichen(&doc, &gerade, a, b) != zeichen(&doc, &eigen, a, b));
}

/// BIM-48 · Der Raum im Schnitt reicht von Wandseite zu Wandseite.
#[test]
fn raum_im_schnitt_folgt_den_wandseiten() {
    let (doc, book) = crate::fensterprobe::wandformbild::raum_geformt();
    let formen = Formen::neu(&book, &Elements::new(&doc));
    // Beide geformten Wände und ihre geraden Nachbarn mit schräger Stirn.
    assert_eq!(formen.0.len(), 4);
    let p = crate::schnitt::berechne(&doc, Pt::new(3., -3.), Pt::new(3., 8.));
    let p = formen.profil(&p, || crate::raeume::im_modell(&doc, &book).into()).unwrap();
    assert_eq!(p.rooms.len(), 1);
    nah(p.rooms[0].x0, 2.15, 1e-3);
    nah(p.rooms[0].x1, 7.85, 1e-6);
    nah(p.rooms[0].area, 30.804284, 1e-6);
}

/// BIM-48 · Außen Blech mit Tropfkante, innen die Fensterbank mit 2 cm Überstand
/// vor der geneigten Wandseite: 1,00 + 0,15 + 0,02 + 0,1 · z.
#[test]
fn blech_und_fensterbank_folgen_der_neigung() {
    let (doc, book) = geformt();
    let items = Elements::new(&doc);
    let (w, o) = (items.get(&GENEIGT).unwrap(), items.get(&(GENEIGT + 10)).unwrap());
    let formen = Formen::neu(&book, &items);
    let wand = crate::schichten::einzelwand(&doc, &book, w, &[*o]).unwrap();
    let v = Page { left: 0., k: 100., ff: 0., top: 0. };
    let p = crate::schnitt::berechne(&doc, Pt::new(2., -1.), Pt::new(2., 1.5));
    let mut b = Bild::default();
    baenke(&mut b, &v, &p, formen.get(GENEIGT).unwrap(), w, o, &wand.rahmen[&o.id], &Spec::for_wall(300.), false);
    let linien: Vec<_> = b
        .marks
        .iter()
        .map(|m| match m {
            Mark::Line(a, b, s, _) => (*a, *b, *s),
            _ => panic!("Nur Linien erwartet"),
        })
        .collect();
    assert_eq!(linien.iter().map(|l| l.2).collect::<Vec<_>>(), [0.8, 0.8, 0.9]);
    let (a, e, _) = linien[2];
    let innen = if a[0] > e[0] { a } else { e };
    let z = -innen[1] as f64 / 100.;
    assert!(z > 0.9 && z < 1.1, "{z}");
    nah((innen[0] as f64 - 500.) / 100., 1.17 + 0.1 * z, 1e-3);
}
