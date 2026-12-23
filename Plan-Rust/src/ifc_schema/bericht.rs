//! IFC-09 · Berichte aus den Abdeckungstabellen. Derselbe Text steht in
//! Test/IFC-09/Schemata.md und in der Datei, die zum Export gespeichert wird.
use super::{
    inhalt::{auslassungen, INHALTE},
    tabelle::{Umfang, ABDECKUNG},
    Schema,
};
use crate::{ausgabe::Meta, detail::Book, kern::Doc};
use std::fmt::Write;

/// Abdeckung je Klasse als Markdown, nach Gruppen getrennt.
pub fn klassen() -> String {
    let mut out = String::new();
    let mut gruppe = "";
    for z in ABDECKUNG {
        if z.gruppe != gruppe {
            gruppe = z.gruppe;
            let _ = write!(
                out,
                "\n### {gruppe}\n\n| Klasse | IFC4 schreiben | IFC4 lesen | IFC4.3 schreiben | IFC4.3 lesen | Hinweis |\n|---|---|---|---|---|---|\n"
            );
        }
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} |",
            z.klasse,
            z.schreiben[0].text(),
            z.lesen[0].text(),
            z.schreiben[1].text(),
            z.lesen[1].text(),
            z.hinweis
        );
    }
    out
}

/// Modellinhalte, die der Export vereinfacht oder auslässt.
pub fn inhalte() -> String {
    let mut out = String::from("\n| Modellinhalt | IFC4 | IFC4.3 | Folge |\n|---|---|---|---|\n");
    for i in INHALTE {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} |",
            i.titel,
            i.stand[0].text(),
            i.stand[1].text(),
            i.hinweis
        );
    }
    out
}

/// Summen je Schema, erste Zeile des Berichts.
pub fn summen() -> String {
    let mut out = String::from(
        "\n| Schema | Richtung | vollständig | teilweise | nicht | nicht im Schema |\n|---|---|---|---|---|---|\n",
    );
    for s in Schema::ALLE {
        for (richtung, lesen) in [("Schreiben", false), ("Lesen", true)] {
            let n = |u: Umfang| {
                ABDECKUNG
                    .iter()
                    .filter(|z| (if lesen { z.lesen } else { z.schreiben })[s.spalte()] == u)
                    .count()
            };
            let _ = writeln!(
                out,
                "| {} | {richtung} | {} | {} | {} | {} |",
                s.titel(),
                n(Umfang::Voll),
                n(Umfang::Teil),
                n(Umfang::Nein),
                n(Umfang::Fehlt)
            );
        }
    }
    out
}

/// Begleitbericht zum aktuellen Modell für beide Schemata.
pub fn export(doc: &Doc, book: &Book, meta: &Meta) -> String {
    let mut out = format!(
        "# IFC-Austausch · {} {}\n\nPlanstand {} vom {}. Die Liste nennt, was die IFC-Datei gegenüber dem Modell vereinfacht oder auslässt. Sie ersetzt keine Prüfung in einem zweiten Programm.\n",
        meta.code, meta.project, meta.revision, meta.date
    );
    for s in Schema::ALLE {
        let _ = write!(out, "\n## {} ({})\n\n", s.titel(), s.kennung());
        let liste = auslassungen(doc, book, s);
        if liste.is_empty() {
            out.push_str("Keine bekannte Auslassung.\n");
        }
        for a in liste {
            let _ = writeln!(out, "- {}", a.text());
        }
    }
    let _ = write!(
        out,
        "\n## Abdeckung je Schema\n{}\n## Modellinhalte\n{}\n## Klassen\n{}",
        summen(),
        inhalte(),
        klassen()
    );
    out
}
