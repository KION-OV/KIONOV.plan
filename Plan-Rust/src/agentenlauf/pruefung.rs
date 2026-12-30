//! Prüfschritt. Jeder Vorschlag wird auf einer Kopie des Projekts angewendet
//! und wieder zurückgenommen, bevor ihn jemand zu sehen bekommt.
use super::{Halt, Lage, Rolle, Schritt, Vorschlag, R};
use crate::{
    agent::fachauftraege::{finde, Ruecknahme},
    app::Plan,
    journal::geaenderte_felder,
    rahmen::agent::Zeile,
};

/// Führt alle Teile nacheinander über ihre Fachoperationen aus.
pub(super) fn anwenden(p: &mut Plan, schritte: &[Schritt]) -> R<()> {
    for s in schritte {
        match s {
            Schritt::Fachauftrag { name, json } => {
                let f = finde(name).ok_or_else(|| format!("Den Fachauftrag „{name}“ gibt es nicht."))?;
                (f.ausfuehren)(p, json)?;
            }
            Schritt::Operation(f) => {
                f(p)?;
            }
        }
    }
    Ok(())
}

/// Vorschlag mit den Zeilen für die Mappe oder der Grund, warum er nicht passt.
pub(super) fn pruefen(l: &Lage, rolle: &Rolle, mut v: Vorschlag, h: &Halt) -> R<Vorschlag> {
    if v.schritte.is_empty() {
        return Err("Der Vorschlag enthält keine Änderung.".into());
    }
    // Eigener Programmzustand ohne Oberfläche. Er teilt nichts mit dem Projekt.
    let mut p = Box::new(Plan::new(&eframe::egui::Context::default()));
    (p.doc, p.book) = (l.stand.doc.clone(), l.stand.book.clone());
    (p.sel, p.edit) = (None, None);
    h.atempause()?;
    let mut zeilen: Vec<Zeile> = std::mem::take(&mut v.zeilen);
    p.gemeinsam("Prüfung", |p| {
        for s in &v.schritte {
            if let Schritt::Fachauftrag { name, json } = s {
                if !rolle.fachauftraege.contains(name) {
                    return Err(format!("Der Fachauftrag „{name}“ gehört nicht zur Rolle {}.", rolle.titel));
                }
                let f = finde(name).ok_or_else(|| format!("Den Fachauftrag „{name}“ gibt es nicht."))?;
                if !matches!(f.ruecknahme, Ruecknahme::Verlauf) {
                    return Err(format!("„{}“ lässt sich nicht zusammen zurücknehmen.", f.titel));
                }
                let vorschau = (f.vorschau)(p, json)?;
                zeilen.extend(vorschau.aenderungen);
            }
            anwenden(p, std::slice::from_ref(s))?;
        }
        Ok(())
    })?;
    h.atempause()?;
    if p.doc != l.stand.doc && !rolle.zeichnung {
        return Err(format!("Der Vorschlag ändert die Zeichnung. Das gehört nicht zur Rolle {}.", rolle.titel));
    }
    let fremd: Vec<_> = geaenderte_felder(&l.stand.book, &p.book)
        .into_iter()
        .filter(|f| !rolle.felder.contains(f))
        .collect();
    if !fremd.is_empty() {
        return Err(format!("Der Vorschlag ändert auch „{}“. Das gehört nicht zur Rolle {}.", fremd.join("“, „"), rolle.titel));
    }
    h.atempause()?;
    if !p.apply_step(false)? || p.doc != l.stand.doc || p.book != l.stand.book {
        return Err("Der Vorschlag lässt sich nicht vollständig zurücknehmen.".into());
    }
    v.zeilen = zeilen;
    Ok(v)
}
