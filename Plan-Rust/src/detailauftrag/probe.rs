//! DET-01 · Bilder aus dem echten Fenster: Liste der offenen Detailaufträge,
//! geöffnetes Detail mit seinen Aufträgen und ein veralteter Agentenvorschlag.
//! Die Schritte schließen an die Bedienbilder an, hängen aber nicht von ihnen
//! ab: Jeder Schritt räumt offene Agentenarbeit weg und stellt seine
//! Voraussetzungen selbst her, auch wenn die Probe mitten darin beginnt.
use super::{Anschluss, Befehl};
use crate::app::Plan;
use crate::kern::{Kind, Op};

pub(crate) const NAMEN: [&str; 4] = [
    "Detailauftrag-Liste",
    "Detailauftrag-Detail",
    "Detailauftrag-Vorschlag",
    "Detailauftrag-Veraltet",
];

/// Erstes Fenster in einer Außenwand des Wohnhauses.
fn fenster(p: &Plan) -> u32 {
    p.doc
        .items
        .iter()
        .find(|i| i.kind == Kind::Window && i.a.dist(i.b) < 1.6)
        .expect("Fenster im Wohnhaus")
        .id
}
fn breite(p: &mut Plan, id: u32, plus: f64) {
    let mut f = crate::app::find(&p.doc, id).expect("Fenster").clone();
    let u = (f.b - f.a) * f.a.dist(f.b).recip();
    f.a = f.a - u * (plus / 2.);
    f.b = f.b + u * (plus / 2.);
    assert!(p.execute(&[Op::Set { item: f }]), "{:?}", p.notice);
}

/// Offene Vorschläge, laufende Aufträge und Eingaben früherer Bilder
/// sperren sonst das Laden und jede Änderung.
fn ruhe(p: &mut Plan) {
    p.proposal = None;
    p.job = None;
    p.prompt.clear();
    p.rahmen.agent.offen = false;
    p.cancel_detail();
    p.ng.auto = false;
    p.ng.clear_queue();
}
/// Wohnhaus mit zweimal verbreitertem Fenster und offenem Sturzauftrag.
fn vorbereiten(p: &mut Plan) -> u32 {
    let bereit = p.doc.items.iter().any(|i| i.kind == Kind::Window && i.a.dist(i.b) < 1.6)
        && p.book.detailauftraege.finde(fenster(p), Anschluss::Sturz).is_some();
    if !bereit {
        screen(p, 0);
    }
    fenster(p)
}

pub(crate) fn screen(p: &mut Plan, ix: usize) {
    ruhe(p);
    match ix {
        0 => {
            p.rahmen.agent.offen = false;
            // UX-06: Der Vorschlag aus dem Bild „Agent-Schnitt“ würde das Laden sperren.
            p.proposal = None;
            let (d, b) = crate::wohnhaus::project().expect("Wohnhaus");
            p.show_residence(d, b);
            p.tool(crate::app::Tool::Select);
            p.linked = false;
            let id = fenster(p);
            breite(p, id, 0.2);
            breite(p, id, 0.2);
            p.select(None);
            p.ng.open = false;
            p.ng.agenda = true;
            p.fit = true;
        }
        1 => {
            let id = vorbereiten(p);
            p.open_detail(id);
            p.ng.view(Anschluss::Sturz.cut());
            p.ng.agenda = false;
        }
        2 => {
            let id = vorbereiten(p);
            let stand = p.book.detailauftraege.finde(id, Anschluss::Sturz).expect("Auftrag").stand();
            let json = format!(
                r#"{{"befehl":"vorschlag","teil":{id},"anschluss":"sturz","stand":"{stand}","text":"Sturz auf neue Spannweite verlängern, Auflager je 17,5 cm","durch":"agent"}}"#
            );
            p.detailauftrag(&Befehl::aus_json(&json).expect("Befehl")).expect("Vorschlag");
            p.ng.open = false;
            p.ng.agenda = true;
        }
        3 => {
            let id = vorbereiten(p);
            let o = p.book.detailauftraege.finde(id, Anschluss::Sturz).expect("Auftrag");
            if o.vorschlag.is_none() && o.veraltet == 0 {
                screen(p, 2);
            }
            breite(p, id, -0.1);
            p.ng.open = false;
            p.ng.agenda = true;
        }
        _ => (),
    }
}
