//! Ein Preisvorschlag ist kein bestätigter Betrag. Beide Modellstände
//! werden getrennt beurteilt, auch wenn nur einer eine Lücke hat.
use super::{Halt, R};
use crate::{
    detail::Book,
    kern::Doc,
    mitrechnung::{
        kosten::{self, Gebaeudekosten},
        mengenliste::Speicher,
        Guete,
    },
};

#[derive(Debug, PartialEq)]
pub(super) enum Grund {
    Leer,
    Preis(usize),
    Katalog(usize),
    Agent(usize),
    Schaetzung,
    Phase(usize),
    Annahme(String),
    OhneBetrag,
}
impl std::fmt::Display for Grund {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Leer => write!(f, "keine anrechenbaren Positionen"),
            Self::Preis(n) => write!(f, "{n} ohne vollständigen Preis"),
            Self::Katalog(n) => write!(f, "{n} unbestätigte Katalogvorschläge"),
            Self::Agent(n) => write!(f, "{n} unbestätigte Agentenpreise"),
            Self::Schaetzung => write!(f, "Schätzungen enthalten"),
            Self::Phase(n) => write!(f, "{n} ohne Zuordnung zu Bestand oder Neubau"),
            Self::Annahme(t) => write!(f, "{t}"),
            Self::OhneBetrag => write!(f, "keine bepreiste Position"),
        }
    }
}

pub(super) fn pruefen(k: &Gebaeudekosten) -> Vec<Grund> {
    let mut aus = Vec::new();
    if k.gezaehlt == 0 {
        aus.push(Grund::Leer)
    }
    if k.offen > 0 {
        aus.push(Grund::Preis(k.offen))
    }
    if k.vorschlaege > 0 {
        aus.push(Grund::Katalog(k.vorschlaege))
    }
    if k.agent > 0 {
        aus.push(Grund::Agent(k.agent))
    }
    if k.geschaetzt != 0 {
        aus.push(Grund::Schaetzung)
    }
    if k.ungeklaert > 0 {
        aus.push(Grund::Phase(k.ungeklaert))
    }
    if aus.is_empty() {
        let stand = kosten::stand(k);
        if stand.guete != Guete::Gerechnet {
            aus.push(Grund::OhneBetrag)
        } else if let Some(t) = stand.annahmen.into_iter().next() {
            aus.push(Grund::Annahme(t))
        }
    }
    aus
}
pub(super) fn vergleich(a: &Gebaeudekosten, b: &Gebaeudekosten) -> Result<(i64, i64), [Vec<Grund>; 2]> {
    let luecken = [pruefen(a), pruefen(b)];
    if luecken.iter().all(Vec::is_empty) {
        Ok((a.netto, b.netto))
    } else {
        Err(luecken)
    }
}

pub(super) fn folge(doc: &Doc, book: &Book, p: &crate::app::Plan, h: &Halt) -> R<String> {
    let katalog = kosten::katalog::fuer(book);
    let mut sp = Speicher::default();
    let mut preis = |d, b| {
        kosten::gebaeude(&mut sp, d, b, katalog.as_deref(), h.abbruch()).ok_or("Die Kostenprüfung wurde unterbrochen.")
    };
    let a = preis(doc, book)?;
    h.atempause()?;
    let b = preis(&p.doc, &p.book)?;
    Ok(match vergleich(&a, &b) {
        Ok((vor, nach)) => format!(
            "Baukosten netto · {} → {} ({})",
            kosten::geld(vor),
            kosten::geld(nach),
            b.quelle.as_deref().unwrap_or("Projektpreise")
        ),
        Err(luecken) => {
            let mut zeilen = vec!["Kostenvergleich offen".to_owned()];
            for (name, gruende) in ["Bestand", "Variante"].into_iter().zip(luecken) {
                if !gruende.is_empty() {
                    let text = gruende.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
                    zeilen.push(format!("{name} · {text}"));
                }
            }
            zeilen.join("\n")
        }
    })
}
