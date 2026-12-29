//! Der laufende Baupreis im Vergleich mit dem Budget und dem letzten
//! festgehaltenen Stand, in Sätzen ohne Fachwissen.
use super::angaben::{tag, Budget, Kostenkopf, WAEHRUNG};
use super::vergleich::{vergleichen, Vergleich};
use crate::{
    detail::Book,
    kern::Doc,
    leistungsverzeichnis::{angaben::Stand, ueberblick},
    mitrechnung::{
        self,
        kosten::{geld, katalog::Katalog, Gebaeudekosten},
        Abstand,
    },
};

/// Ganze Euro, ab 10.000 € auf 100 € gerundet wie in der Leiste.
pub(super) fn rund(cent: i64) -> String {
    let schritt = if cent.abs() >= 1_000_000 { 10_000 } else { 100 };
    let v = (cent as f64 / schritt as f64).round() as i64 * schritt;
    geld(v).replace(",00 EUR", " €")
}
fn bauteile(n: usize) -> String {
    if n == 1 {
        "einem Bauteil".into()
    } else {
        format!("{n} Bauteilen")
    }
}

/// Der jüngste Stand, der sich mit dem heutigen Entwurf vergleichen lässt.
/// Stände von Varianten und anderen Häusern zählen nicht.
pub(super) fn letzter(book: &Book) -> Option<&Stand> {
    let haus = Kostenkopf::haus(book).map(|h| h.kennung);
    book.costs.leistungen.staende.iter().rev().find(|s| {
        let betrag = || s.positionen.iter().flat_map(|p| p.teile.values()).any(|t| t.cent.is_some());
        s.kosten.as_ref().is_some_and(|k| {
            k.variante.is_none() && k.waehrung == WAEHRUNG && k.haus.as_ref().map(|h| h.kennung.clone()) == haus
        }) && betrag()
    })
}

/// Trägt den Abstand in das Ergebnis der Baukosten ein.
pub(crate) fn einordnen(s: &mut mitrechnung::Stand, doc: &Doc, book: &Book, g: &Gebaeudekosten, k: Option<&Katalog>) {
    if g.gezaehlt == 0 {
        return;
    }
    let v = letzter(book).and_then(|alt| {
        let heute = Stand::mit_kosten("Heute", &alt.datum, &ueberblick(doc, book, g, k), book, None);
        vergleichen(alt, &heute).ok()
    });
    s.abstand = abstand(book, g, v.as_ref());
}

pub(super) fn abstand(book: &Book, g: &Gebaeudekosten, v: Option<&Vergleich>) -> Option<Abstand> {
    let mut a = book.costs.fortschreibung.budget.map(|b| zum_budget(b, book, g)).unwrap_or_default();
    if let Some(v) = v {
        zum_stand(&mut a, v);
    }
    (!a.saetze.is_empty()).then_some(a)
}

fn zum_budget(b: Budget, book: &Book, g: &Gebaeudekosten) -> Abstand {
    let mut a = Abstand::default();
    let budget = rund(b.cent);
    if g.netto == 0 && g.offen > 0 {
        a.saetze.push(format!("Das Budget beträgt {budget}. Ein Abstand lässt sich erst nennen, wenn die ersten Preise da sind."));
        return a;
    }
    let frei = b.cent - if b.mit_aufschlaegen { g.gesamt() } else { g.netto };
    if frei < 0 {
        a.warnt = true;
        a.kurz = format!("{} über Budget", rund(-frei));
        a.saetze.push(format!("Das Budget von {budget} ist um {} überschritten.", rund(-frei)));
    } else {
        a.kurz = format!("{} unter Budget", rund(frei));
        a.saetze.push(format!("Bis zum Budget von {budget} sind es noch {}.", rund(frei)));
    }
    if g.offen > 0 {
        let folge = if frei < 0 { "Es wird also eher noch mehr." } else { "Der Abstand wird also eher kleiner." };
        a.saetze.push(format!("Bei {} fehlt noch ein Preis. {folge}", bauteile(g.offen)));
    }
    let c = &book.costs.gebaeude;
    let fehlt = |was: &str| format!("Das Budget gilt mit Nebenkosten und Mehrwertsteuer. {was} im Vergleich.");
    a.saetze.push(match (b.mit_aufschlaegen, c.nebenkosten, c.mwst) {
        (false, ..) => "Das Budget gilt ohne Nebenkosten und Mehrwertsteuer.".into(),
        (true, Some(_), Some(_)) => "Nebenkosten und Mehrwertsteuer sind eingerechnet.".into(),
        (true, None, None) => fehlt("Nebenkosten und Mehrwertsteuer sind noch nicht eingetragen und fehlen"),
        (true, None, _) => fehlt("Die Nebenkosten sind noch nicht eingetragen und fehlen"),
        (true, _, None) => fehlt("Die Mehrwertsteuer ist noch nicht eingetragen und fehlt"),
    });
    a
}

fn zum_stand(a: &mut Abstand, v: &Vergleich) {
    let t = v.anteile;
    let d = t.vergleichbar();
    let name = format!("Seit dem Stand „{}“ vom {}", v.von.name, tag(&v.von.datum));
    let richtung = |c: i64| if c < 0 { "weniger" } else { "mehr" };
    if d == 0 && t.luecke == 0 {
        a.saetze.push(format!("{name} sind die Baukosten gleich geblieben."));
    } else {
        a.saetze.push(format!("{name} sind es {} {}.", rund(d.abs()), richtung(d)));
    }
    if a.kurz.is_empty() && d != 0 {
        a.kurz = format!("{} {} als im letzten Stand", rund(d.abs()), richtung(d));
    }
    let teile = [
        (t.menge, "andere Mengen"),
        (t.preis, "andere Preise"),
        (t.kurs, "andere Wechselkurse"),
        (t.neu, "neue Positionen"),
        (t.entfallen, "entfallene Positionen"),
    ];
    let teile: Vec<String> =
        teile.iter().filter(|x| x.0 != 0).map(|(c, was)| format!("{was} {} {}", rund(c.abs()), richtung(*c))).collect();
    if teile.len() > 1 {
        a.saetze.push(format!("Davon: {}.", teile.join(", ")));
    } else if let Some(x) = teile.first() {
        a.saetze.push(format!("Grund: {x}."));
    }
    let luecke = |vorzeichen: i64| -> i64 {
        let alle = v.posten.iter().flat_map(|p| &p.teile);
        alle.map(|x| (x.anteile.luecke * vorzeichen).max(0)).sum()
    };
    let (dazu, weg) = (luecke(1), luecke(-1));
    if dazu > 0 {
        a.saetze.push(format!("Dazu kommen {} für Bauteile, deren Preis damals noch fehlte.", rund(dazu)));
    }
    if weg > 0 {
        a.saetze.push(format!("Für Bauteile mit damals {} fehlt heute der Preis.", rund(weg)));
    }
}
