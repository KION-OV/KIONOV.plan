//! KI-15 · Rolle Kosten im Verzeichnis der Agenten.
//!
//! Sucht Bauteile ohne Preis und arbeitet mit den Regeln aus KOS-05. Der Agent
//! wählt nur aus amtlichen Positionen, die die App vorgelegt hat, oder
//! kennzeichnet seinen Preis als Schätzung. Übernommen wird über
//! [`Auftrag::Fuellen`].
use super::{
    auftrag::{typen, Auftrag},
    gebaeude,
    katalog::{self, Katalog},
    luecken::{auftrag, lesen, luecken, pakete, Luecke, Wahl, SCHAETZUNG},
    Gebaeudekosten, Speicher,
};
use crate::{
    agentenlauf::{
        Anfrage, Arbeit, Arbeitsquelle, Aufgabe, Beleg, Fachrolle, Gelesen, Halt, Lage, Rolle, Schritt, Vorschlag,
    },
    app::Plan,
    mitrechnung::{Abbruch, Modellstand},
    rahmen::agent::Zeile,
};
use std::{collections::BTreeSet, sync::Arc};

type R<T> = Result<T, String>;

pub(crate) struct Kosten;
static ROLLE: Rolle = Rolle {
    name: "kosten",
    titel: "Kosten",
    zustaendig: "Bauteile ohne Preis in den Baukosten",
    regeln: "Wählt aus amtlichen Positionen mit Preis. Eine Schätzung bleibt als solche gekennzeichnet. Eigene Preise bleiben unberührt.",
    fachauftraege: &["baukosten"],
    felder: &["costs"],
    zeichnung: false,
    antwortform: "Je Lücke eine vorgelegte Position oder eine Schätzung, mit einem Satz zum Grund",
};

/// Baukosten und Lücken zu einem Projektstand.
pub(crate) struct Preislage {
    kosten: Gebaeudekosten,
    /// Lücken mit einem gemeinsamen Bauteiltyp. Sie lassen sich nur zusammen füllen.
    gruppen: Vec<(String, Vec<Luecke>)>,
}
impl Preislage {
    pub(crate) fn rechnen(s: &Modellstand, k: Option<&Katalog>, halt: &Abbruch) -> R<Self> {
        let kosten = gebaeude(&mut Speicher::default(), &s.doc, &s.book, k, halt).ok_or("Der Lauf wurde beendet.")?;
        // Ohne Verzeichnis gibt es keine Position zur Auswahl.
        let mut offen = k.map_or_else(Vec::new, |k| luecken(&kosten, &s.book.costs, k));
        let mut gruppen = Vec::new();
        while !offen.is_empty() {
            let mut gruppe = vec![offen.remove(0)];
            let mut dabei: BTreeSet<String> = namen(&gruppe[0]).collect();
            while let Some(i) = offen.iter().position(|l| namen(l).any(|t| dabei.contains(&t))) {
                let l = offen.remove(i);
                dabei.extend(namen(&l));
                gruppe.push(l);
            }
            let erster = dabei.first().cloned().unwrap_or_default();
            gruppen.push((format!("kosten/{erster}"), gruppe));
        }
        Ok(Self { kosten, gruppen })
    }
    pub(crate) fn schluessel(&self) -> impl Iterator<Item = (String, String)> + '_ {
        self.gruppen.iter().flat_map(|(key, gruppe)| {
            gruppe.iter().flat_map(namen).map(move |t| (format!("kosten/{t}"), key.clone()))
        })
    }
    fn gruppe(&self, a: &Aufgabe) -> Option<&[Luecke]> {
        self.gruppen.iter().find(|(s, _)| *s == a.schluessel).map(|(_, g)| g.as_slice())
    }
}
fn namen(l: &Luecke) -> impl Iterator<Item = String> + '_ {
    l.typen.iter().map(|(t, _)| t.clone())
}
fn euro(v: f64) -> String {
    format!("{v:.2} €").replace('.', ",")
}

impl Arbeitsquelle for Kosten {
    fn aufgaben(&self, l: &Lage, h: &Halt) -> R<Vec<Aufgabe>> {
        let p = l.preise(h.abbruch())?;
        let aus = p.gruppen.iter().map(|(schluessel, g)| {
            let typen: BTreeSet<String> = g.iter().flat_map(namen).collect();
            let weitere = match g.len() - 1 {
                0 => String::new(),
                1 => " und eine weitere Leistung".into(),
                n => format!(" und {n} weitere Leistungen"),
            };
            Aufgabe {
                schluessel: schluessel.clone(),
                rolle: ROLLE.name.into(),
                ziel: p.kosten.bauteile.iter().filter(|b| typen.contains(&b.typ)).find_map(|b| b.ort()),
                was: format!("Preis fehlt · {}{weitere}", g[0].titel),
                abhaengig_von: Vec::new(),
                sperrt_blatt: false,
            }
        });
        Ok(aus.collect())
    }
}
impl Fachrolle for Kosten {
    fn rolle(&self) -> &'static Rolle {
        &ROLLE
    }
    fn gelesen(&self, l: &Lage, a: &Aufgabe, _: Option<u32>) -> R<Option<Gelesen>> {
        let Some(g) = l.preise(&Abbruch::default())?.gruppe(a) else { return Ok(None) };
        let mut aus = Gelesen::new();
        for (i, x) in g.iter().enumerate() {
            let nr = if g.len() > 1 { format!(" {}", i + 1) } else { String::new() };
            aus.insert(format!("Bauteil{nr}"), x.titel.clone());
            aus.insert(format!("Bauteiltypen{nr}"), namen(x).collect::<Vec<_>>().join("; "));
            aus.insert(format!("Leistung{nr}"), format!("{} [{}]", x.gesucht, x.einheit.kurz()));
            let preise: Vec<_> =
                x.kandidaten.iter().map(|k| format!("{} {} [{}]", k.kodex, euro(k.euro), k.einheit.kurz())).collect();
            aus.insert(format!("Vergleichspreise{nr}"), preise.join("; "));
        }
        Ok(Some(aus))
    }
    fn arbeiten(&self, l: &Lage, a: &Aufgabe, hinweis: Option<&str>, h: &Halt) -> R<Arbeit> {
        let g = l.preise(h.abbruch())?.gruppe(a).ok_or("Der Preis fehlt nicht mehr.")?;
        let anfragen = pakete(g).into_iter().map(|mut p| {
            if let Some(t) = hinweis {
                // Die Anfrage muss in die Freigabe passen.
                p.nutzer.push_str("\nKorrektur nötig. ");
                p.nutzer.extend(t.chars().take(250));
            }
            Anfrage(p.json("auswahl"))
        });
        Ok(Arbeit::Anfragen(anfragen.collect()))
    }
    fn auswerten(&self, l: &Lage, a: &Aufgabe, antworten: &[String], h: &Halt) -> R<Vorschlag> {
        let lage = l.preise(h.abbruch())?;
        let g = lage.gruppe(a).ok_or("Der Preis fehlt nicht mehr.")?;
        let mut funde = Vec::new();
        for (p, text) in pakete(g).iter().zip(antworten) {
            funde.extend(lesen(g, p, text)?);
        }
        let befehl = auftrag(&lage.kosten, g, &funde, &crate::bestand::ansicht::heute())
            .ok_or("Die Antwort nennt keine der vorgelegten Positionen und keine Schätzung.")?;
        let (mut belege, mut zeilen, mut gruende) = (Vec::new(), Vec::new(), Vec::new());
        for f in &funde {
            let x = &g[f.luecke];
            let nachher = match &f.wahl {
                Wahl::Position(k) => {
                    let kurz = k.text.split(" – ").next().unwrap_or_default();
                    belege.push(Beleg::Quelle(format!("Richtpreisverzeichnis {} · {kurz}", k.kodex)));
                    format!("{} je {} · {kurz}", euro(k.euro), k.einheit.kurz())
                }
                Wahl::Schaetzung(v) => {
                    belege.push(Beleg::Annahme(SCHAETZUNG.into()));
                    format!("{} je {} · geschätzt", euro(*v), x.einheit.kurz())
                }
            };
            zeilen.push(Zeile { titel: x.titel.clone(), vorher: Some("ohne Preis".into()), nachher: Some(nachher) });
            gruende.push(f.grund.clone());
        }
        let fragen = (0..g.len())
            .filter(|i| !funde.iter().any(|f| f.luecke == *i))
            .map(|i| format!("Kein passender Preis für {} ({})", g[i].titel, g[i].gesucht))
            .collect();
        let befehl = Arc::new(befehl);
        let entwurf = befehl.clone();
        Ok(Vorschlag {
            bilder: Vec::new(),
            titel: a.was.replacen("Preis fehlt", "Preis", 1),
            gruppe: "Fehlende Preise".into(),
            grund: gruende.join(" "),
            belege,
            fragen,
            zeilen,
            schritte: vec![Schritt::Operation(Arc::new(move |p: &mut Plan| p.baukosten_aendern(&befehl)))],
            bezug: None,
            aendern: Some(Arc::new(move |p: &mut Plan| oeffnen(p, &entwurf))),
        })
    }
}
/// Baukosten mit dem Vorschlag als Entwurf.
fn oeffnen(p: &mut Plan, a: &Auftrag) -> R<()> {
    let (alle, k) = (typen(p), katalog::fuer(&p.book));
    p.kosten_entwurf(|c| a.anwenden(c, &alle, k.as_deref()))
}
