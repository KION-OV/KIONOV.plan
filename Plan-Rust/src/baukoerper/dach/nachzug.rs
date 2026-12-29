//! BIM-33 · Ein Dach über den Außenwänden folgt ihnen, wenn eine Achse rückt.
//! Kantenrollen, Neigungen, Gauben und Überstand bleiben. Passt der neue
//! Umriss nicht zum bisherigen Dach, bleibt es mit einem Hinweis stehen.
use super::{daecher, flaechen, giebel, neu_erzeugen, umriss, wand, werkzeug, Dach, Teil};
use crate::detail::Book;
use crate::kern::{Doc, Pt};

type R<T> = Result<T, String>;

/// Bis zu diesem Abstand gilt der Umriss als Flucht der Außenwände.
const FLUCHT: f64 = 1e-4;
/// Ein Ablauf bis zu diesem Abstand vom Rand rückt mit dem Rand.
const AM_RAND: f64 = 1.;

/// Zieht alle Dächer nach. Liefert ihre Anzahl und Hinweise.
pub(crate) fn nachfuehren(alt_doc: &Doc, alt: &Book, doc: &Doc, book: &mut Book) -> (usize, Vec<String>) {
    let (mut n, mut hinweise) = (0, Vec::new());
    for d in daecher(alt) {
        let Some(ix) = wand::ebene_von(alt, d) else { continue };
        let vor = alt.house.as_ref().map_or(alt_doc, |h| h.doc(alt_doc, ix));
        let nach = book.house.as_ref().map_or(doc, |h| h.doc(doc, ix));
        if vor == nach {
            continue;
        }
        let glatt = |u: Vec<Pt>| flaechen::bereinigen(flaechen::ccw(u), 1e-6);
        let mut flucht = (umriss::hausflucht(vor, alt).map(glatt), umriss::hausflucht(nach, book).map(glatt));
        // BIM-47: Ältere Dächer können einen Wintergarten mit überdecken. Sie
        // folgen weiter allen Wänden.
        let ganz = umriss::aus_waenden(vor).map(glatt);
        if !flucht.0.as_ref().is_ok_and(|a| gleich(a, &d.umriss)) && ganz.as_ref().is_ok_and(|a| gleich(a, &d.umriss)) {
            flucht = (ganz, umriss::aus_waenden(nach).map(glatt));
        }
        let (Ok(a), Ok(b)) = flucht else {
            hinweise.push(format!("{} bleibt stehen, weil die Außenwände keinen geschlossenen Umriss bilden.", d.name));
            continue;
        };
        if gleich(&a, &b) {
            continue;
        }
        if !gleich(&a, &d.umriss) {
            hinweise.push(format!(
                "{} lag nicht genau auf den Außenwänden und behält seinen Umriss. Lage und Überstand prüfen.",
                d.name
            ));
            continue;
        }
        match umziehen(d, &b, doc, book) {
            Ok(neu) => {
                *book = neu;
                n += 1;
            }
            Err(e) => hinweise.push(format!("{} behält seinen Umriss. {e}", d.name)),
        }
    }
    if n > 0 {
        let mut t = crate::solar::pruefhinweis(alt, book);
        t += &crate::dacheinbau::pruefhinweis(alt, book);
        t += &crate::dachsicherheit::nachfuehren(doc, alt, book);
        t += &crate::flachdach::pruefhinweis(alt, book);
        let t = t.trim_start_matches([' ', '·']);
        if !t.is_empty() {
            hinweise.push(t.to_owned());
        }
    }
    (n, hinweise)
}

/// Dieselben Ecken, gleich in welcher Reihenfolge.
fn gleich(a: &[Pt], b: &[Pt]) -> bool {
    a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| p.dist(*q) < FLUCHT))
}

fn umziehen(d: &Dach, neu: &[Pt], doc: &Doc, book: &Book) -> R<Book> {
    let n = d.umriss.len();
    if neu.len() != n {
        return Err("Die Außenwände haben jetzt andere Ecken. Das Dach neu anlegen.".into());
    }
    // Gleiche Anfangsecke, damit jede Kante ihre Rolle behält.
    let weg = |k: usize| (0..n).map(|i| d.umriss[i].dist(neu[(i + k) % n])).sum::<f64>();
    let k = (0..n).min_by(|a, b| weg(*a).total_cmp(&weg(*b))).unwrap_or(0);
    let u: Vec<Pt> = (0..n).map(|i| neu[(i + k) % n]).collect();
    let weit = d.umriss.iter().zip(&u).map(|(a, b)| a.dist(*b)).fold(0., f64::max);
    let roh = umriss::teile(&u, d.form, d.neigung())?;
    let passt = roh.len() == d.teile.len()
        && roh.iter().zip(&d.teile).all(|(x, y)| {
            x.ring.len() == y.ring.len() && x.ring.iter().zip(&y.ring).all(|(p, q)| p.dist(*q) <= 2. * weit + FLUCHT)
        });
    if !passt {
        return Err("Die Dachteile würden sich anders aufteilen. Das Dach neu anlegen.".into());
    }
    let mut b = book.clone();
    let x = b
        .volumes
        .fit
        .as_mut()
        .and_then(|f| f.daecher.iter_mut().find(|x| x.id == d.id))
        .ok_or("Das Dach fehlt.")?;
    x.teile = roh
        .into_iter()
        .zip(&d.teile)
        .map(|(t, alt)| Teil { ring: t.ring, kanten: alt.kanten.clone(), neigung: alt.neigung, profil: alt.profil })
        .collect();
    for a in &mut x.ablaeufe {
        a.ort = mit_rand(a.ort, &d.umriss, &u);
    }
    x.umriss = u;
    neu_erzeugen(&mut b, &d.id)?;
    b.volumes.forms.verify(doc, &b)?;
    giebel::pruefen(doc, &b)?;
    Ok(b)
}

/// Punkt am Rand: Er behält den Abstand zu den nahen Kanten. Bewegt sich das
/// ganze Dach unverformt, geht jeder Punkt mit.
fn mit_rand(p: Pt, alt: &[Pt], neu: &[Pt]) -> Pt {
    let n = alt.len();
    let kante = |r: &[Pt], i: usize| {
        let (a, b) = (r[i], r[(i + 1) % n]);
        let l = a.dist(b).max(1e-12);
        (a, (b - a) * (1. / l), l)
    };
    let punkt = |a: Pt, b: Pt| a.x * b.x + a.y * b.y;
    let quer = |u: Pt| Pt::new(-u.y, u.x);
    if (0..n).all(|i| (kante(alt, i).2 - kante(neu, i).2).abs() < FLUCHT) {
        let ((a, u, _), (b, v, _)) = (kante(alt, 0), kante(neu, 0));
        return b + v * punkt(p - a, u) + quer(v) * punkt(p - a, quer(u));
    }
    let mut q = p;
    let mut richtungen: Vec<Pt> = Vec::new();
    for i in 0..n {
        let ((a, u, _), (b, _, _)) = (kante(alt, i), kante(neu, i));
        let m = quer(u);
        let schon = richtungen.iter().any(|r| punkt(*r, m).abs() > 0.999);
        if !schon && werkzeug::abstand(p, a, alt[(i + 1) % n]) <= AM_RAND {
            q = q + m * punkt(b - a, m);
            richtungen.push(m);
        }
    }
    q
}

#[cfg(test)]
mod tests {
    use super::super::vorgang::Vorgabe;
    use super::super::{Ablauf, Aenderung, Form};
    use super::*;
    use crate::achsen::Auftrag;
    use crate::app::Plan;
    use crate::fensterprobe::achsenbild as probe;

    fn haus(form: Form, neigung: f64, ueberstand: f64) -> Box<Plan> {
        let mut p = Box::new(Plan::new(&Default::default()));
        probe::laden(&mut p);
        assert!(p.switch_floor(2));
        let v = Vorgabe { form, neigung, ueberstand, ..Default::default() };
        p.dach_aus_gebaeude(Pt::new(8., 7.), &v).unwrap();
        p
    }
    fn schieben(p: &mut Plan, achse: &str, um: f64) -> String {
        Auftrag::Verschieben { achse: achse.into(), um, folgende: false }.ausfuehren(p).unwrap()
    }
    /// Kleinstes und größtes x, kleinstes und größtes y.
    fn grenzen(d: &Dach) -> [f64; 4] {
        let (x, y): (Vec<f64>, Vec<f64>) = d.umriss.iter().map(|p| (p.x, p.y)).unzip();
        let klein = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
        let gross = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        [klein(&x), gross(&x), klein(&y), gross(&y)]
    }
    fn nah(a: &[f64], b: &[f64]) {
        assert!(a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6), "{a:?} != {b:?}");
    }

    /// Sollwerte aus Test/BIM-33/Achsraster.md, „Dach über dem Gebäude“.
    #[test]
    fn flachdach_folgt_achse_5_mit_ablauf_am_rand() {
        let mut p = haus(Form::Flach, 2., 0.);
        let id = daecher(&p.book)[0].id.clone();
        for (name, x) in [("Rand", 22.), ("Mitte", 10.)] {
            let ablauf = Ablauf { id: String::new(), name: name.into(), ort: Pt::new(x, 7.5), durchmesser: None };
            p.dach_setzen(Aenderung::Ablauf { dach: id.clone(), ablauf }).unwrap();
        }
        let vor = daecher(&p.book)[0].clone();
        nah(&grenzen(&vor), &[-0.15, 22.65, -0.15, 15.15]);
        nah(&[vor.mengen().unwrap().grund], &[348.84]);
        let schritte = p.back.len();
        let text = schieben(&mut p, "5", 0.6);
        assert!(text.contains("1 Dach"), "{text}");
        assert_eq!(p.back.len(), schritte + 1);
        let d = daecher(&p.book)[0].clone();
        nah(&grenzen(&d), &[-0.15, 23.25, -0.15, 15.15]);
        nah(&[d.mengen().unwrap().grund], &[358.02]);
        let orte: Vec<f64> = d.ablaeufe.iter().flat_map(|a| [a.ort.x, a.ort.y]).collect();
        nah(&orte, &[22.6, 7.5, 10., 7.5]);
        p.history(false);
        assert_eq!(daecher(&p.book)[0], vor);
    }

    #[test]
    fn satteldach_behaelt_rollen_und_neigung() {
        let mut p = haus(Form::Sattel, 30., 0.5);
        let vor = daecher(&p.book)[0].clone();
        schieben(&mut p, "5", 0.6);
        let d = daecher(&p.book)[0].clone();
        nah(&grenzen(&d), &[-0.15, 23.25, -0.15, 15.15]);
        assert_eq!(d.teile[0].kanten, vor.teile[0].kanten);
        assert_eq!((d.teile[0].neigung, d.ueberstand, d.traufe), (30., 0.5, vor.traufe));
        // Eine innere Achse ohne Außenwand lässt das Dach in Ruhe.
        schieben(&mut p, "3", 0.6);
        assert_eq!(daecher(&p.book)[0], d);
    }

    /// Das ganze Raster rückt und dreht sich: Alle Abläufe gehen mit.
    #[test]
    fn unverformtes_dach_nimmt_alle_ablaeufe_mit() {
        let alt = [Pt::new(0., 0.), Pt::new(10., 0.), Pt::new(10., 6.), Pt::new(0., 6.)];
        // 90° um den Ursprung: (x | y) wird (−y | x).
        let neu = alt.map(|p| Pt::new(-p.y, p.x));
        let q = mit_rand(Pt::new(4., 3.), &alt, &neu);
        nah(&[q.x, q.y], &[-3., 4.]);
    }

    /// Ein eigener Umriss gehört nicht zu den Außenwänden.
    #[test]
    fn freies_dach_bleibt_mit_hinweis() {
        let mut p = Box::new(Plan::new(&Default::default()));
        probe::laden(&mut p);
        let frei = [(2., 2.), (9., 2.), (9., 8.), (2., 8.)].map(|(x, y)| Pt::new(x, y)).to_vec();
        p.dach_aus_umriss(frei, &Vorgabe { form: Form::Flach, ..Default::default() }).unwrap();
        let vor = daecher(&p.book)[0].clone();
        let a = Auftrag::Verschieben { achse: "5".into(), um: 0.6, folgende: false };
        let x = a.anwenden(&p.doc, &p.book).unwrap();
        assert_eq!(daecher(&x.book)[0], vor);
        assert!(x.folgen.hinweise.iter().any(|h| h.contains("behält seinen Umriss")), "{:?}", x.folgen.hinweise);
    }
}
