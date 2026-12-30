//! PLN-13 bis PLN-19 · Lesbarkeit der Ausführungspläne. Jedes Blatt der fünf
//! Referenzgebäude und des Prüfhauses für den Rohbau wird gezählt: Text auf
//! Text, Text auf Maßlinie und Text, durch den eine sichtbare Linie läuft. Der
//! Prüfer liest nur die fertigen Marken und kennt die Anordnung nicht.
use super::*;
use crate::text::plantests::{koerper, ueberdeckt};
use crate::{ausfuehrung::rohbauplan, referenzgebaeude as referenz};

const PAPIER: u32 = 0xffffff;
/// Kürzere Berührungen am Rand der Schrift stören beim Lesen nicht.
const KURZ: f32 = 0.35;

/// Teil der Strecke im Vieleck mit Ecken im Uhrzeigersinn oder dagegen.
fn darin([a, b]: [Pos2; 2], ring: &[Pos2]) -> Option<[f32; 2]> {
    let kreuz = |u: Vec2, v: Vec2| u.x * v.y - u.y * v.x;
    let n = ring.len();
    let sinn = (0..n).map(|i| kreuz(ring[i].to_vec2(), ring[(i + 1) % n].to_vec2())).sum::<f32>().signum();
    let (mut von, mut bis) = (0f32, 1f32);
    for i in 0..n {
        let e = ring[(i + 1) % n] - ring[i];
        let (p, q) = (sinn * kreuz(e, a - ring[i]), sinn * kreuz(e, b - ring[i]));
        if p < 0. && q < 0. {
            return None;
        }
        if p < 0. {
            von = von.max(p / (p - q));
        } else if q < 0. {
            bis = bis.min(p / (p - q));
        }
    }
    (bis > von).then_some([von, bis])
}
/// Länge der Strecke im Vieleck.
fn laenge(s: [Pos2; 2], ring: &[Pos2]) -> f32 {
    darin(s, ring).map_or(0., |[u, v]| (v - u) * s[0].distance(s[1]))
}

#[derive(Default)]
struct Befund {
    text: Vec<String>,
    masslinie: Vec<String>,
    durchgestrichen: Vec<String>,
}
fn pruefen(d: &Drawing) -> Befund {
    let mut out = Befund { text: ueberdeckt(d), ..Default::default() };
    // Rahmen und Farbe jeder Linie und Fläche, damit nur nahe geprüft werden.
    let pfade: Vec<(usize, Rect, &[Pos2], u32, f32)> = d
        .marks
        .iter()
        .enumerate()
        .filter_map(|(i, m)| match m {
            Mark::Path(p, c, w) if p.len() > 1 => Some((i, Rect::from_points(p), p.as_slice(), *c, *w)),
            _ => None,
        })
        .collect();
    for (i, m) in d.marks.iter().enumerate() {
        let Some((t, k)) = koerper(m) else { continue };
        let r = Rect::from_points(&k);
        let wo = |l: f32| format!("„{t}“ bei {:.0}/{:.0} auf {l:.1} mm", r.center().x, r.center().y);
        let l = d.masslinien.iter().map(|s| laenge(*s, &k)).fold(0., f32::max);
        if l > KURZ {
            out.masslinie.push(wo(l));
        }
        let nah: Vec<_> = pfade.iter().filter(|p| p.1.expand(0.01).intersects(r)).collect();
        let l = nah.iter().filter(|p| p.4 > 0. && p.3 != PAPIER).flat_map(|p| p.2.windows(2).map(move |s| (p.0, [s[0], s[1]]))).map(|(nr, s)| {
            let Some([u, v]) = darin(s, &k) else { return 0. };
            let teil = [s[0] + (s[1] - s[0]) * u, s[0] + (s[1] - s[0]) * v];
            // Heller Grund zwischen Linie und Text.
            let grund = nah.iter().filter(|g| g.4 == 0. && g.3 == PAPIER && g.0 > nr && g.0 < i);
            teil[0].distance(teil[1]) - grund.map(|g| laenge(teil, g.2)).fold(0., f32::max)
        });
        let l = l.fold(0., f32::max);
        if l > KURZ {
            out.durchgestrichen.push(wo(l));
        }
    }
    out
}

/// Zählt jedes Blatt. Liefert die Summe des Satzes und das Meiste auf einem Blatt.
fn zaehlen(mut p: Box<Plan>, name: &str) -> [[usize; 3]; 2] {
    Auftrag::Ausfuehrungssatz.ausfuehren(&mut p).unwrap();
    let [mut summe, mut blatt] = [[0; 3]; 2];
    for (i, s) in p.book.sheets.pages.iter().enumerate().filter(|(_, s)| s.ausfuehrung.is_some()) {
        let l = layout::compose(&p.doc, &p.book, &p.book.sheets, i).unwrap();
        let b = pruefen(&l.page.d);
        for (n, (was, liste)) in [("Text", &b.text), ("Maßlinie", &b.masslinie), ("Linie", &b.durchgestrichen)].into_iter().enumerate() {
            summe[n] += liste.len();
            blatt[n] = blatt[n].max(liste.len());
            for t in liste {
                println!("{name} {} · {was}: {t}", s.nr);
            }
        }
    }
    println!("{name}: {summe:?}, je Blatt {blatt:?}");
    [summe, blatt]
}
/// Obergrenzen für Text, Maßlinie und Linie: im ganzen Satz und je Blatt.
fn hoechstens(p: Box<Plan>, name: &str, satz: [usize; 3], blatt: [usize; 3]) {
    let ist = zaehlen(p, name);
    let grenze = [satz, blatt];
    let gut = ist.iter().flatten().zip(grenze.iter().flatten()).all(|(i, g)| i <= g);
    assert!(gut, "{name}: {ist:?}, erlaubt sind {grenze:?} (Satz und Blatt, je Text, Maßlinie, Linie)");
}

/// Text „Bad“, 2,5 mm groß. Der Schriftkörper reicht 0,42 · 2,5 = 1,05 mm nach
/// oben und unten. Eine senkrechte Linie läuft 2,1 mm weit durch, eine
/// waagrechte bei y = 1,2 vorbei. Weißer Grund davor macht den Text lesbar,
/// eine Maßlinie bleibt trotzdem gezählt.
#[test]
fn pruefer_zaehlt_linien_im_text() {
    let mut d = Drawing::default();
    d.line(pos2(0., -5.), pos2(0., 5.), 0.13, 0);
    d.line(pos2(-5., 1.2), pos2(5., 1.2), 0.13, 0);
    d.marks.push(Mark::Text(Pos2::ZERO, "Bad".into(), 2.5, 0, false, 0.));
    let b = pruefen(&d);
    assert_eq!((b.text.len(), b.masslinie.len()), (0, 0));
    assert_eq!(b.durchgestrichen, ["„Bad“ bei 0/0 auf 2.1 mm"]);
    let grund = vec![pos2(-3., -1.1), pos2(3., -1.1), pos2(3., 1.1), pos2(-3., 1.1)];
    d.marks.insert(2, Mark::Path(grund, PAPIER, 0.));
    assert!(pruefen(&d).durchgestrichen.is_empty());
    d.masslinien.push([pos2(-5., 0.), pos2(5., 0.)]);
    assert_eq!(pruefen(&d).masslinie.len(), 1);
}

#[test]
fn wohnhaus_ist_lesbar() {
    hoechstens(referenz::bauen(&referenz::LISTE[0]).unwrap(), "Wohnhaus", [0, 1, 0], [0, 1, 0]);
}
#[test]
fn umbau_ist_lesbar() {
    hoechstens(referenz::bauen(&referenz::LISTE[1]).unwrap(), "Umbau", [0, 3, 2], [0, 3, 1]);
}
#[test]
fn hotel_ist_lesbar() {
    hoechstens(referenz::bauen(&referenz::LISTE[2]).unwrap(), "Hotel", [0, 22, 6], [0, 6, 2]);
}
#[test]
fn buero_ist_lesbar() {
    hoechstens(referenz::bauen(&referenz::LISTE[3]).unwrap(), "Büro", [0, 10, 1], [0, 3, 1]);
}
#[test]
fn mehrfamilienhaus_ist_lesbar() {
    hoechstens(referenz::bauen(&referenz::LISTE[4]).unwrap(), "Mehrfamilienhaus", [0, 24, 0], [0, 6, 0]);
}
#[test]
fn rohbau_ist_lesbar() {
    let mut p = referenz::leer("Rohbau");
    rohbauplan::beispiel::laden(&mut p, true);
    hoechstens(p, "Rohbau", [0, 0, 0], [0, 0, 0]);
}
