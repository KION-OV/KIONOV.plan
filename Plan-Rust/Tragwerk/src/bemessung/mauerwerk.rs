//! STR-07: Mauerwerkswände und Pfeiler.
//!
//! Gesucht wird die dünnste ausreichende Wand unter den Kombinationen aus
//! Dicke, Stein und Mörtel, die im Fachstand mit Beleg eingetragen sind. Eine
//! Druckfestigkeit wird weder umgerechnet noch angenommen. Für weitere
//! Kandidaten genügt eine weitere belegte Wand im Nachweis.
use super::{
    stahl::{angabe, kleinster, mm, probe_nennen, sperre},
    Auftrag, Vorschlag,
};
use crate::{
    bilanz::Rolle,
    mauerwerk::suche,
    system::{Körper, R},
};
use serde_json::json;

pub(crate) const MAUERWERK: usize = 13;

fn mauerwerk(t: &Körper) -> bool {
    let m = t.material.to_lowercase();
    ["mauerwerk", "ziegel", "kalksandstein"]
        .iter()
        .any(|x| m.contains(x))
}

pub(crate) fn suchen(a: &Auftrag, t: &Körper) -> R<Option<Vorschlag>> {
    let eintrag = a
        .stand
        .mauerwerk
        .as_ref()
        .is_some_and(|e| e.waende.iter().any(|w| w.objekt == t.id));
    if t.rolle != Rolle::Tragend || !eintrag && !mauerwerk(t) {
        return Ok(None);
    }
    if let Some(x) = sperre(a, t) {
        return Ok(Some(Vorschlag::offen(t, MAUERWERK, x)));
    }
    let mut v = wand(a, t).unwrap_or_else(|x| Vorschlag::offen(t, MAUERWERK, x));
    if a.stand
        .pruefplan
        .get(&t.id)
        .is_some_and(|p| [10, 12, 15].into_iter().any(|nr| p.verlangt(nr)))
    {
        v.offen.push("Der Nachweisplan verlangt Brand. Für diese Mauerwerkswand ist ein eigener Brandnachweis erforderlich.".into());
    }
    probe_nennen(&a.stand.system, &mut v);
    Ok(Some(v))
}

fn wand(a: &Auftrag, t: &Körper) -> R<Vorschlag> {
    if !t.flaeche {
        return Err("Mauerwerkspfeiler als ebene Wandfläche modellieren. Der Nachweis gilt ab einer Länge von vier Wanddicken.".into());
    }
    let fehlt = "Mauerwerksangaben fehlen. Stein, Mörtel, Druckfestigkeit, Halterung, Schubwerte und Belege ergänzen.";
    let e = a.stand.mauerwerk.as_ref().ok_or(fehlt)?;
    let vorlage = suche::vorlage(e, &a.stand.system, t, a.run, a.netz, a.lauf)?.ok_or(fehlt)?;
    let mut v = Vorschlag {
        bauteil: t.id.clone(),
        nachweis: MAUERWERK,
        quellen: vec![
            "Suchbereich · Im Mauerwerksnachweis belegte Kombinationen aus Dicke, Stein und Mörtel. Eine Lieferreihe ist nicht hinterlegt.".into(),
            "Grundlage · Schnittgrößen des bestätigten Laufs. Eine neue Wanddicke ändert Eigengewicht und Steifigkeit. Nach der Annahme das ganze Gebäude neu rechnen.".into(),
            "Nicht enthalten · Brand, Erdbeben und die örtliche Einleitung von Einzellasten außerhalb der eingetragenen Auflager.".into(),
        ],
        ..Default::default()
    };
    let auswahl = kleinster(vorlage.kandidaten(e), suche::Mauerwerk::name, |k| {
        vorlage.pruefen(k).map(|(e, b)| (json!(e), b))
    });
    let Some((k, eingabe)) = auswahl.eintragen(&mut v, "Mauerwerk") else {
        v.offen.push(
            "Weitere Kombination aus Dicke, Stein und Mörtel mit Beleg im Mauerwerksnachweis eintragen.".into(),
        );
        return Ok(v);
    };
    let jetzt = vorlage.jetzt();
    v.angaben = vec![
        angabe("Wanddicke", mm(t.b * 1000.), mm(k.t_mm()), "mm", true),
        angabe("Stein", jetzt.stein().into(), k.stein().into(), "", false),
        angabe(
            "Mörtel",
            jetzt.moertel().into(),
            k.moertel().into(),
            "",
            false,
        ),
        angabe(
            "Druckfestigkeit fk",
            mm(jetzt.fk()),
            mm(k.fk()),
            "MPa",
            false,
        ),
    ];
    if (k.t_mm() - t.b * 1000.).abs() > 1e-3 && !vorlage.massiv() && vorlage.rho() != 1. {
        v.angaben.push(angabe(
            "Knickbeiwert ρ",
            mm(vorlage.rho()),
            "1".into(),
            "",
            false,
        ));
    }
    v.quellen.push(format!("Kennwerte · {}", k.beleg()));
    v.eingabe = eingabe;
    Ok(v)
}

#[cfg(test)]
mod tests;
