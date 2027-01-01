//! Prüfschritt. Jeder Vorschlag wird auf einer Kopie des Projekts angewendet
//! und wieder zurückgenommen, bevor ihn jemand zu sehen bekommt.
use std::sync::Arc;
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
            Schritt::Trasse(t) => t.anwenden(p)?,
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
                v.fragen.extend(vorschau.unsicher);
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
    if rolle.name == "plaene" {
        let stand = Arc::new(crate::mitrechnung::Modellstand {
            doc: p.doc.clone(), book: p.book.clone(), revision: [0; 2],
        });
        let nach = crate::offenliste::rechnen::Speicher::default().liste(&stand, h.abbruch())
            .ok_or("Die Blattprüfung wurde unterbrochen.")?;
        let offen = nach.eintraege.iter().filter(|e| e.schluessel.ends_with("/anlegen")).count();
        let vorher = l.offen.eintraege.iter().filter(|e| e.schluessel.ends_with("/anlegen")).count();
        if vorher > 0 && offen >= vorher && !v.schritte.iter().any(|s| matches!(s, Schritt::Fachauftrag {json,..} if json.contains("nachfuehren"))) {
            return Err("Es ließ sich kein fehlendes Blatt anlegen.".into());
        }
        let bereit = nach.blaetter.iter().filter(|b| b.angelegt && !nach.eintraege.iter().any(|e|e.sperrt_blatt.contains(&b.nr))).count();
        v.grund.push_str(&format!(" PLN-18 · {bereit} von {} Blättern ohne offene Angaben. {offen} fehlen noch.",nach.blaetter.len()));
        v.fragen.extend(nach.eintraege.iter().filter(|e| !e.sperrt_blatt.is_empty()).take(4).map(|e|e.was.clone()));
    }
    v.bilder = super::bilder::vorbereiten(l, &p, rolle, h)?;
    if !p.apply_step(false)? || p.doc != l.stand.doc || p.book != l.stand.book {
        return Err("Der Vorschlag lässt sich nicht vollständig zurücknehmen.".into());
    }
    v.zeilen = zeilen;
    Ok(v)
}
