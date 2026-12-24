//! Bezug zu den Wandformen aus BIM-10: schräge Laibung, geneigter Wandkopf,
//! Bogenwand und Anlauf. Die Wandform bleibt bei der Wand gespeichert, hier
//! wird sie nur gelesen.
use super::{kennung, komma, masse_mit, Ausstattung, Kastenlage, Lage, Masse, Wandseite, R};
use crate::baukoerper::wandform::Wall;
use crate::detail::Book;
use crate::kern::{Doc, Item};

/// Wandkörper für Bogen, Anlauf und veränderliche Dicke. `None` bei einer
/// geraden, lotrechten Wand gleicher Dicke.
fn koerper(book: &Book, wand: &Item) -> Option<Wall> {
    let p = book.volumes.forms.0.get(&wand.id)?;
    if p.bow == 0. && p.lean == 0. && p.end_depth.is_none() {
        return None;
    }
    // Für die Achse zählen nur Bogen, Anlauf und Dicke.
    let mut p = p.clone();
    p.openings.clear();
    p.head = None;
    p.change = None;
    Wall::build(wand, &[], &p, None).ok()
}

/// Lage der Öffnung in der Wand: bei einer Bogenwand auf dem Bogen und
/// senkrecht zu ihm, mit der Wanddicke an dieser Stelle und dem Anlauf als
/// waagrechtem Versatz je Meter Höhe.
pub(crate) fn lage(book: &Book, item: &Item, wand: &Item, seite: Wandseite) -> Lage {
    let mut lage = Lage::neu(item, wand, seite);
    let Some(form) = koerper(book, wand) else {
        return lage;
    };
    let s = (form.axis.fraction((item.a + item.b) * 0.5) * form.length()).clamp(0., form.length());
    // `n` zeigt wie bei der geraden Wand nach links von der Wandrichtung.
    let (mitte, n) = form.axis.station(s);
    lage.mitte = mitte;
    lage.aussen = n * seite.vorzeichen();
    lage.rechts = crate::kern::Pt::new(-lage.aussen.y, lage.aussen.x);
    lage.dicke = form.thickness(s);
    lage.schub = n * form.profile.lean;
    lage
}

/// Aufweitung der Laibung außen gegenüber der Rohbauöffnung, links und
/// rechts in der Ansicht von innen. Negativ verengt die Öffnung außen.
pub(crate) fn laibung(book: &Book, item: &Item, wand: &Item, a: &Ausstattung) -> [f64; 2] {
    let Some(s) = book.volumes.forms.0.get(&wand.id).and_then(|p| p.openings.get(&item.id)) else {
        return [0., 0.];
    };
    // `start` liegt zum Wandanfang hin.
    let lage = Lage::neu(item, wand, a.aussen);
    let u = wand.b - wand.a;
    if u.x * lage.rechts.x + u.y * lage.rechts.y > 0. {
        [s.start, s.end]
    } else {
        [s.end, s.start]
    }
}

/// Maße wie `masse`, zusätzlich mit den Freiräumen am Stock und der Laibung
/// der Wandform: Fensterläden schlagen an der äußeren Laibungskante an und
/// teilen sich die äußere Öffnungsbreite.
pub(crate) fn masse_an(book: &Book, item: &Item, wand: &Item, a: &Ausstattung) -> Masse {
    // DET-05: Eingegebene Freiräume gehen vor die Fugen des Rahmenprofils.
    let typ = [a.rahmen.fuge, a.rahmen.fuge, a.rahmen.fuge_unten];
    let mut m = masse_mit(item, a, crate::anschlusskante::fugen(book, item.id, typ));
    m.laibung = laibung(book, item, wand, a);
    if let Some((anzahl, mass)) = &mut m.laden {
        let breite = m.rohbau[0] + m.laibung[0] + m.laibung[1];
        *anzahl = if breite > 0.9 { 2 } else { 1 };
        mass[0] = breite / *anzahl as f64;
    }
    m
}

/// Niedrigste Oberkante der Wand über der Öffnung. Ohne Wandform die
/// Wandhöhe der Zeichnung.
pub(crate) fn wandkopf(doc: &Doc, book: &Book, item: &Item, wand: &Item) -> f64 {
    let Some(profil) = book.volumes.forms.0.get(&wand.id) else {
        return wand.height;
    };
    let Ok(form) = profil.from_plan(doc, book, wand.id) else {
        return wand.height;
    };
    let Some(loch) = form.holes.iter().find(|h| h.id == item.id) else {
        return wand.height;
    };
    let mut kopf = f64::MAX;
    for q in [0., 1.] {
        for s in loch.interval(q) {
            kopf = kopf.min(form.top(s.clamp(0., form.length()), q));
        }
    }
    kopf
}

/// Prüfung gegen die Wandform: Öffnung und Sturzkasten bleiben unter dem
/// Wandkopf, mit schräger Laibung bleibt außen Platz für den Behang.
pub(crate) fn pruefe(doc: &Doc, book: &Book, item: &Item, wand: &Item, a: &Ausstattung) -> R<()> {
    if !book.volumes.forms.0.contains_key(&wand.id) {
        return Ok(());
    }
    let wer = kennung(item);
    let m = masse_an(book, item, wand, a);
    let kopf = wandkopf(doc, book, item, wand);
    let sturzkasten = a.verschattung.and_then(|v| v.kasten).is_some_and(|k| k.lage == Kastenlage::Sturz);
    let oben = if sturzkasten { m.kasten_z[1] } else { m.sturz };
    if oben > kopf + 1e-9 {
        return Err(format!(
            "{wer}: {} reicht bis {} m, der Wandkopf der Wand {} liegt hier bei {} m.",
            if sturzkasten { "Der Sturzkasten" } else { "Die Öffnung" },
            komma(oben, 3),
            wand.id,
            komma(kopf, 3)
        ));
    }
    // Bogenwand: Ein gerades Element weicht in der Mitte um den Stich vom
    // Bogen ab. Er muss neben dem Rahmen in der Wand Platz haben.
    if let Some(r) = koerper(book, wand).and_then(|f| f.axis.radius()) {
        let breite = m.stock[0];
        let stich = breite * breite / (8. * r);
        let luft = (lage(book, item, wand, a.aussen).dicke - a.rahmen.tiefe) / 2.;
        if stich > luft + 1e-9 {
            return Err(format!(
                "{wer}: Die Wand {} ist hier zu stark gekrümmt. Ein gerades Element von {} m Breite weicht {} m vom Bogen ab, Platz sind {} m.",
                wand.id,
                komma(breite, 3),
                komma(stich, 3),
                komma(luft.max(0.), 3)
            ));
        }
    }
    if m.kasten.is_some() && m.laibung.iter().any(|l| *l < -1e-9) {
        return Err(format!(
            "{wer}: Die Laibung verengt die Öffnung außen. Kasten und Führungsschienen passen dort nicht."
        ));
    }
    Ok(())
}
