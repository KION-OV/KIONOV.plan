//! BIM-20 · Referenzgebäude. Gemeinsamer Teil aller erfundenen Beispiele, die
//! aus dem leeren Blatt über die Fachoperationen entstehen: Ablauf, kleine
//! Helfer und Liste für das Startfenster. Entwurf und Maße eines Gebäudes
//! stehen in dessen eigenem Modul, die Sollwerte unter `Test`.
use crate::{
    app::Plan,
    detail::{material::System, Spec},
    kern::{Doc, Item, Kind, Op, Pt},
    oeffnung,
};
use eframe::egui::Context;

#[cfg(test)]
pub(crate) mod pruefung;

pub(crate) type R<T> = Result<T, String>;
/// Wandachse von Anfang bis Ende.
pub(crate) type Achse = (Pt, Pt);

/// Ein Bauabschnitt. Er besteht aus einer oder mehreren Fachoperationen, von
/// denen jede ein eigener Schritt im Verlauf ist.
pub(crate) struct Abschnitt {
    pub titel: &'static str,
    pub tun: fn(&mut Plan) -> R<()>,
}
pub(crate) const fn ab(titel: &'static str, tun: fn(&mut Plan) -> R<()>) -> Abschnitt {
    Abschnitt { titel, tun }
}

/// Ein Gebäude der Serie. `umbau` darf leer sein.
pub(crate) struct Gebaeude {
    pub name: &'static str,
    /// Zeile unter dem Namen in der Auswahl.
    pub hinweis: &'static str,
    pub neubau: &'static [Abschnitt],
    pub umbau: &'static [Abschnitt],
    /// Geschoss, das nach dem Öffnen aktiv ist.
    pub start: usize,
}
/// Alle Gebäude in der Reihenfolge der Auswahl „Referenzgebäude“ am Einstieg.
/// Vorgesehen sind 0 Wohnhaus, 1 Umbau, 2 Hotel, 3 Büro, 4 Mehrfamilienhaus.
/// Jedes braucht außerdem einen Eintrag `Action::Reference(Nummer)` in der
/// Befehlsliste.
pub(crate) const LISTE: &[Gebaeude] = &[crate::referenzwohnhaus::GEBAEUDE, crate::referenzumbau::GEBAEUDE, crate::referenzhotel::GEBAEUDE, crate::referenzbuero::GEBAEUDE, crate::referenzmehrfamilienhaus::GEBAEUDE];

/// Führt Bauabschnitte aus. Bei einem Fehler nennt die Meldung den Abschnitt.
pub(crate) fn ausfuehren(p: &mut Plan, abschnitte: &[Abschnitt]) -> R<()> {
    for a in abschnitte {
        (a.tun)(p).map_err(|e| format!("{}: {e}", a.titel))?;
    }
    Ok(())
}
/// Leeres Blatt mit den üblichen Grundtypen, unabhängig von der offenen Datei.
pub(crate) fn leer(name: &str) -> Box<Plan> {
    let mut p = Box::new(Plan::new(&Context::default()));
    p.entry.open = false;
    p.replace(Doc::default(), name);
    p.leer_typen();
    p
}
/// Baut ein Gebäude auf einem eigenen Blatt auf. Die offene Datei bleibt
/// dabei unberührt.
pub(crate) fn bauen(g: &Gebaeude) -> R<Box<Plan>> {
    let mut p = leer(g.name);
    ausfuehren(&mut p, g.neubau)
        .and_then(|_| ausfuehren(&mut p, g.umbau))
        .and_then(|_| geschoss(&mut p, g.start))
        .map_err(|e| format!("{} · {e}", g.name))?;
    Ok(p)
}
impl Plan {
    /// Zeigt ein Referenzgebäude mit seinem Verlauf.
    pub(crate) fn show_reference(&mut self, g: &Gebaeude, mut q: Box<Plan>) {
        self.load_project(std::mem::take(&mut q.doc), std::mem::take(&mut q.book), g.name);
        self.back = std::mem::take(&mut q.back);
        self.revision = std::mem::take(&mut q.revision);
        self.perspective = true;
        self.bau.gap = 0.;
        self.bau.cap = true;
        self.ng.stamps = true;
        self.ng.agenda = false;
        self.view.pitch = 0.42;
        self.view.yaw = 0.65;
        // Der Verlauf behält 100 Schritte. Nur darunter reicht er sicher bis
        // zum leeren Blatt.
        let verlauf = if self.back.len() < 100 {
            "Strg+Z geht Schritt für Schritt bis zum leeren Blatt zurück."
        } else {
            "Strg+Z nimmt die letzten 100 Schritte zurück."
        };
        self.note(format!("{} · erfundenes Beispiel. {verlauf}", g.name), false);
    }
}

// ---- Kleine Helfer über den Fachoperationen ----

pub(crate) fn wand(p: &Plan, (a, b): Achse) -> R<u32> {
    let gleich = |u: Pt, v: Pt| u.dist(v) < 1e-6;
    p.doc
        .items
        .iter()
        .find(|w| w.kind == Kind::Wall && (gleich(w.a, a) && gleich(w.b, b) || gleich(w.a, b) && gleich(w.b, a)))
        .map(|w| w.id)
        .ok_or_else(|| format!("Wand von {:.2} | {:.2} nach {:.2} | {:.2} fehlt.", a.x, a.y, b.x, b.y))
}
pub(crate) fn alle(p: &Plan, achsen: &[Achse]) -> R<Vec<u32>> {
    achsen.iter().map(|w| wand(p, *w)).collect()
}
pub(crate) fn geschoss(p: &mut Plan, ix: usize) -> R<()> {
    if p.switch_floor(ix) {
        Ok(())
    } else {
        Err(p.notice.as_ref().map_or_else(|| "Geschoss fehlt.".into(), |n| n.0.clone()))
    }
}
/// Zeichnet Wände wie das Wandwerkzeug, alle in einem Schritt.
pub(crate) fn zeichnen(p: &mut Plan, hoehe: f64, waende: &[(Achse, f64)]) -> R<()> {
    let ops: Vec<Op> = waende
        .iter()
        .map(|&((a, b), thick)| Op::Add {
            item: Item { id: 0, kind: Kind::Wall, a, b, thick, height: hoehe, ..Item::default() },
        })
        .collect();
    let d = crate::anschluss::apply(&p.doc, &ops, p.linked)?;
    p.commit_drawing(d)
}
/// Setzt eine Öffnung mit der Mitte beim Punkt `ort` auf der Wandachse.
pub(crate) fn oeffnen(p: &mut Plan, achse: Achse, ort: Pt, bauart: &str) -> R<()> {
    let id = wand(p, achse)?;
    oeffnen_in(p, id, ort, bauart)
}
pub(crate) fn oeffnen_in(p: &mut Plan, id: u32, ort: Pt, bauart: &str) -> R<()> {
    let w = p.doc.items.iter().find(|w| w.id == id).ok_or("Wand fehlt.")?;
    oeffnung::Auftrag::Setzen {
        wand: id,
        mitte: w.a.dist(ort),
        bauart: bauart.into(),
        breite: None,
        hoehe: None,
        bruestung: None,
        band: None,
        richtung: None,
        verschattung: None,
    }
    .ausfuehren(p)
    .map(|_| ())
}
/// Tauscht die Öffnung bei `ort` gegen eine andere Bauart mit deren Maßen.
pub(crate) fn ersetzen(p: &mut Plan, achse: Achse, ort: Pt, bauart: &str) -> R<()> {
    let host = wand(p, achse)?;
    let id = p
        .doc
        .items
        .iter()
        .find(|i| i.host == host && i.kind.is_opening() && ((i.a + i.b) * 0.5).dist(ort) < 1e-3)
        .map(|i| i.id)
        .ok_or("Die Öffnung fehlt.")?;
    oeffnung::Auftrag::Entfernen { id }.ausfuehren(p)?;
    oeffnen(p, achse, ort, bauart)
}

// ---- Wandaufbauten in Millimetern von außen nach innen. ----

pub(crate) fn aussenwand(schichten: [f32; 4], stoff: System) -> Spec {
    let [aussen, daemmung, kern, innen] = schichten;
    let mut s = Spec::for_wall(schichten.iter().sum());
    (s.outside, s.insulation, s.core, s.inside) = (aussen, daemmung, kern, innen);
    // Fensterrahmen in der Dämmebene, 15 mm vor der Tragschicht.
    s.recess = (aussen + daemmung - 15.).min(s.total() - s.frame - 10.);
    s.wood = stoff == System::Clt;
    s.assign_material(stoff);
    s
}
pub(crate) fn innenwand(putz: f32, kern: f32) -> Spec {
    let mut s = Spec::default();
    s.set_partition(true);
    (s.outside, s.inside, s.core) = (putz, putz, kern);
    s
}
