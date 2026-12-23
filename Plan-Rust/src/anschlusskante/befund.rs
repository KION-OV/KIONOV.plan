//! Befunde je Anschluss und die Merkmale für das Register aus DET-01.
use super::{
    aufweitung, bauteile, einbau, zahl, Befund, Befundart, Einbau, Fensteranschluss, Freiraum, Herkunft, Hoehenart,
    Kantenart, Schnitt, Wert,
};
use crate::{
    detail::{Basis, Book, Spec},
    detailauftrag::Anschluss,
    oeffnung::Wandseite,
};

/// Fuge und Anschlag eines Anschlusses mit dem Maß der Detailzeichnung.
fn eigene(a: Anschluss, e: &Einbau, s: &Spec) -> Vec<(&'static str, Wert, f64)> {
    let (fuge, anschlag) = (s.gap as f64, s.overlap as f64);
    match a {
        Anschluss::Fensterbank => vec![("Fuge unten", e.fuge_unten, fuge)],
        Anschluss::Laibung => {
            vec![("Fuge seitlich", e.fuge_seitlich, fuge), ("Anschlag seitlich", e.anschlag_seitlich, anschlag)]
        }
        Anschluss::Sturz => vec![("Fuge oben", e.fuge_oben, fuge), ("Anschlag oben", e.anschlag_oben, anschlag)],
        Anschluss::Sockel | Anschluss::Deckenrand => vec![],
    }
}

/// Die Ausstattung nennt die andere Wandseite außen als der Wandaufbau, der
/// immer links der Zeichenrichtung außen liegt.
fn aussenseite_widerspricht(b: &Basis, s: &Spec, book: &Book) -> bool {
    !s.partition() && book.oeffnungen.zu(b.id).is_some_and(|a| a.aussen != Wandseite::Minus)
}

/// Abweichung der Wand von einer geraden, lotrechten Wand gleicher Dicke.
fn wandform(b: &Basis, book: &Book) -> Option<String> {
    let p = book.volumes.forms.0.get(&b.wall)?;
    let mut t = Vec::new();
    if p.bow != 0. {
        t.push(format!("Stich {} mm", zahl(p.bow * 1000.)));
    }
    if p.lean != 0. {
        t.push(format!("Anlauf {} mm/m", zahl(p.lean * 1000.)));
    }
    if let Some(d) = p.end_depth {
        t.push(format!("Enddicke {} mm", zahl(d * 1000.)));
    }
    if let Some(h) = p.end_height {
        t.push(format!("Endhöhe {} mm", zahl(h * 1000.)));
    }
    if let Some(k) = &p.head {
        t.push(format!("Kopf {} mm unter Dach", zahl(k.gap * 1000.)));
    }
    (!t.is_empty()).then(|| t.join(", "))
}

/// Zusätzliche Merkmale für DET-01. Projekte ohne Ausstattung, Freiräume und
/// Wandform erhalten keine, ihre gespeicherten Stände bleiben gültig.
pub(crate) fn merkmale(a: Anschluss, b: &Basis, s: &Spec, book: &Book) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let Some((item, _)) = bauteile(b) else {
        return out;
    };
    let frei = book.freiraeume.zu(b.id);
    let typ = book.oeffnungen.zu(b.id);
    let e = einbau(b, s, book, frei);
    // Werte aus Detail und Wandaufbau stehen schon als eigene Merkmale fest.
    let zusatz = |w: Wert| matches!(w.herkunft, Herkunft::Eingabe | Herkunft::Fenstertyp);
    let mm = |w: Wert| format!("{} mm ({})", zahl(w.mm), w.herkunft.titel());
    let mut eingegeben = false;
    for (name, w, _) in eigene(a, &e, s) {
        eingegeben |= w.herkunft == Herkunft::Eingabe;
        if zusatz(w) {
            out.push((name, mm(w)));
        }
    }
    if let Some(f) = frei.filter(|_| eingegeben) {
        let quelle = if f.quelle.is_empty() { "fehlt" } else { f.quelle.as_str() };
        out.push(("Quelle der Freiräume", quelle.to_owned()));
    }
    if zusatz(e.rahmentiefe) {
        out.push(("Stocktiefe", mm(e.rahmentiefe)));
    }
    if aussenseite_widerspricht(b, s, book) {
        out.push(("Außenseite", "widerspricht dem Wandaufbau".into()));
    }
    if let Some(form) = wandform(b, book) {
        out.push(("Wandform", form));
    }
    // Die Ansichtsbreite begrenzt den Anschlag.
    if let Some(t) = typ.filter(|_| matches!(a, Anschluss::Laibung | Anschluss::Sturz)) {
        out.push(("Rahmenansicht", format!("{} mm", zahl(t.rahmen.ansicht * 1000.))));
    }
    if a == Anschluss::Laibung {
        let [links, rechts] = aufweitung(b, book);
        if links != 0. || rechts != 0. {
            out.push(("Aufweitung außen", format!("links {}, rechts {} mm", zahl(links), zahl(rechts))));
        }
    }
    if a == Anschluss::Sturz {
        if let Some([hoch, ueber]) = s.opening_lintel(item) {
            out.push(("Fenstersturz", format!("{hoch} mm hoch, {ueber} mm Überdeckung")));
        }
        if let Some(k) = typ.and_then(|t| t.verschattung).and_then(|v| v.kasten) {
            let (hoch, tief) = (zahl(k.hoehe * 1000.), zahl(k.tiefe * 1000.));
            out.push(("Verschattungskasten", format!("{} {hoch} × {tief} mm", k.lage.titel())));
        }
    }
    out
}

fn konflikt(text: String) -> Befund {
    Befund { art: Befundart::Konflikt, text }
}
fn offen(text: String) -> Befund {
    Befund { art: Befundart::Ungeklaert, text }
}
fn hinweis(text: String) -> Befund {
    Befund { art: Befundart::Hinweis, text }
}

/// Befunde, die für alle drei Anschlüsse gelten.
fn gemeinsam(d: &Fensteranschluss, b: &Basis, s: &Spec, book: &Book) -> Vec<Befund> {
    let e = &d.einbau;
    let mut out = Vec::new();
    let aufbau = s.total() as f64;
    if (aufbau - d.wanddicke).abs() > 0.05 {
        out.push(konflikt(format!(
            "Der Aufbau ergibt {} mm, die Wand ist {} mm dick.",
            zahl(aufbau),
            zahl(d.wanddicke)
        )));
    }
    if e.einbautiefe.mm + e.rahmentiefe.mm > d.wanddicke + 0.05 {
        out.push(konflikt("Der Rahmen ragt über die innere Wandfläche hinaus.".into()));
    }
    if aussenseite_widerspricht(b, s, book) {
        out.push(konflikt("Die Ausstattung des Fensters nennt die andere Wandseite außen als der Wandaufbau.".into()));
    }
    if let Some(form) = wandform(b, book) {
        out.push(offen(format!(
            "Die Wand hat eine eigene Form ({form}). Die Kanten gelten für eine gerade, lotrechte Wand."
        )));
    }
    if s.material().envelope() {
        out.push(offen(format!("{}: Lage der einzelnen Profile an der Öffnung offen.", s.core_name())));
    }
    let gezeichnet = s.frame as f64;
    if (e.rahmentiefe.mm - gezeichnet).abs() > 0.05 {
        out.push(hinweis(format!(
            "Rahmentiefe: Die Detailzeichnung zeigt noch {} statt {} mm.",
            zahl(gezeichnet),
            zahl(e.rahmentiefe.mm)
        )));
    }
    out
}

fn sohlbank(t: &Schnitt, e: &Einbau, s: &Spec, out: &mut Vec<Befund>) {
    let Some(bank) = t.kante(Kantenart::BankAussen, None) else {
        out.push(offen("Bodentiefes Fenster: Schwelle und Bodenanschluss sind nicht festgelegt.".into()));
        return;
    };
    out.push(offen("Die Aufbauhöhe der Fensterbänke ist eine Annahme der Detailzeichnung.".into()));
    // Höhe der Bank über der rohen Brüstung an der Außenfläche der Wand.
    let neigung = (s.slope as f64).to_radians().tan();
    let roh = t.hoehe(Hoehenart::BruestungRoh).unwrap_or_default();
    let luft = bank.bis[1] - e.einbautiefe.mm * neigung - roh;
    if luft < 0. {
        out.push(hinweis(format!(
            "Die Außenbank liegt an der Außenfläche {} mm unter der rohen Brüstung.",
            zahl(-luft)
        )));
    }
}

fn sturz(t: &Schnitt, wandhoehe: f64, out: &mut Vec<Befund>) {
    match t.hoehe(Hoehenart::SturzOben) {
        None => out.push(offen("Für dieses Fenster ist kein Sturzbauteil festgelegt.".into())),
        Some(oben) if oben > wandhoehe + 0.05 => {
            out.push(konflikt(format!("Der Sturz ragt {} mm über die Wand.", zahl(oben - wandhoehe))))
        }
        Some(_) => {}
    }
}

pub(super) fn ergaenzen(d: &mut Fensteranschluss, b: &Basis, s: &Spec, book: &Book, frei: Option<&Freiraum>) {
    let alle = gemeinsam(d, b, s, book);
    let e = d.einbau;
    let ansicht = book.oeffnungen.zu(b.id).map(|a| a.rahmen.ansicht * 1000.);
    let quelle = frei.is_some_and(|f| !f.quelle.trim().is_empty());
    for t in &mut d.schnitte {
        let mut liste = alle.clone();
        for (name, w, gezeichnet) in eigene(t.anschluss, &e, s) {
            let mass = zahl(w.mm);
            if name.starts_with("Anschlag") && ansicht.is_some_and(|a| w.mm > a - 0.05) {
                liste.push(konflikt(format!("{name} {mass} mm verdeckt den ganzen Rahmen.")));
            }
            if w.herkunft != Herkunft::Eingabe {
                liste.push(offen(format!("{name} {mass} mm ohne eigene Eingabe, aus: {}.", w.herkunft.titel())));
            } else if !quelle {
                liste.push(offen(format!("{name} {mass} mm ohne Quelle.")));
            }
            if (w.mm - gezeichnet).abs() > 0.05 {
                liste.push(hinweis(format!(
                    "{name}: Die Detailzeichnung zeigt noch {} statt {mass} mm.",
                    zahl(gezeichnet)
                )));
            }
        }
        match t.anschluss {
            Anschluss::Fensterbank => sohlbank(t, &e, s, &mut liste),
            Anschluss::Laibung => {
                if aufweitung(b, book) != [0., 0.] {
                    liste.push(offen("Schräge Laibung: Übergang der äußeren Laibung zum Rahmen prüfen.".into()));
                }
            }
            Anschluss::Sturz => sturz(t, b.wall_height as f64, &mut liste),
            Anschluss::Sockel | Anschluss::Deckenrand => {}
        }
        liste.sort_by_key(|f| f.art);
        t.befunde = liste;
    }
}
