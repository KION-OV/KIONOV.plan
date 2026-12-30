//! Rolle Konstruktion: Wandaufbauten, Öffnungen, Anschlüsse, Detailaufträge,
//! Treppen und Teilgeschosse.
use super::*;
use crate::anschlussdetail::{self, anschlusslage, Freigabestand, Grundlage, Paket, ANSCHLUESSE};
use crate::ausfuehrung::oeffnung;
use crate::offenliste::{schluessel, Entscheidung, Rolle::*};
use crate::planbuch::blattarten;

pub(super) static WANDAUFBAU: Quelle = Quelle { name: "Wandaufbauten", liest_auch: &[], art: Art::Geschoss(wandaufbau) };
fn wandaufbau(k: &Kontext<'_>, ix: usize, out: &mut Vec<Angabe>) {
    for w in k.waende(ix).filter(|w| k.book.glaswaende.zu(w.id).is_none()) {
        let fehlt = match k.verzeichnis().wand(w.id) {
            None => Some("Aufbau festlegen.".to_owned()),
            Some(a) => {
                let fremd = a.schichten.iter().find(|s| s.stoff.is_none() && !s.hohl);
                fremd.map(|s| format!("Baustoff der Schicht „{}“ zuordnen.", s.name))
            }
        };
        let was = format!("Wand {:02}: {}", w.id, fehlt.as_deref().unwrap_or("Aufbau festgelegt."));
        out.push(Angabe::wenn(schluessel::wandaufbau(k.book, w.id), Konstruktion, bauteil(ix, w.id), was, fehlt.is_some()));
    }
}

pub(super) static OEFFNUNGSMASSE: Quelle = Quelle { name: "Maße der Öffnungen", liest_auch: &[], art: Art::Geschoss(masse) };
fn masse(k: &Kontext<'_>, ix: usize, out: &mut Vec<Angabe>) {
    for o in oeffnung::alle(k.plan(ix), k.book, ix) {
        let fehlt = o.breite <= 1e-6 || o.hoehe <= 1e-6;
        let was = format!("{}: Breite und Höhe festlegen.", o.nummer);
        out.push(Angabe::wenn(schluessel::oeffnungsmasse(k.book, o.id), Konstruktion, bauteil(ix, o.id), was, fehlt));
    }
}


pub(super) static FENSTERANSCHLUESSE: Quelle =
    Quelle { name: "Anschlüsse an Fenstern und Türen", liest_auch: &["anschlussdetails"], art: Art::Geschoss(anschluesse) };
fn anschluesse(k: &Kontext<'_>, ix: usize, out: &mut Vec<Angabe>) {
    for o in k.oeffnungen(ix) {
        let kennung = format!("oeffnung/{}", schluessel::bauteil(k.book, o.id));
        let g = match Grundlage::neu(k.doc, k.book, o.id) {
            Ok(g) => g,
            Err(e) if e == anschlussdetail::INNENWAND => continue,
            Err(e) => {
                let was = format!("Öffnung {:02}: Der Anschluss lässt sich nicht prüfen. {e}", o.id);
                out.push(Angabe::neu(format!("{kennung}/anschluss"), Konstruktion, bauteil(ix, o.id), was, Lage::NichtPruefbar));
                continue;
            }
        };
        for (paket, name, e) in [
            (Paket::Abdichtung, "abdichtung", Entscheidung::Abdichtung),
            (Paket::Befestigung, "befestigung", Entscheidung::Standsicherheit),
        ] {
            let mut einzeln = Vec::new();
            let mut frei = true;
            for a in ANSCHLUESSE {
                let (offen, stand) = anschlusslage(k.book, &g, o.id, paket, a);
                frei &= matches!(stand, Freigabestand::Gueltig(_));
                let key = format!("{kennung}/{name}/{}", a.schluessel());
                let was = format!("{} · {}: {}", g.kennung(), g.name(a), erster(&offen));
                let zuerst = [
                    schluessel::wandaufbau(k.book, o.host),
                    schluessel::oeffnungsmasse(k.book, o.id),
                    format!("detail/{}/{}", schluessel::bauteil(k.book, o.id), a.schluessel()),
                ];
                out.push(Angabe::wenn(&key, Konstruktion, bauteil(ix, o.id), was, !offen.is_empty()).braucht(zuerst));
                einzeln.push(key);
            }
            let was = format!("{}: {} prüfen und freigeben.", g.kennung(), paket.titel());
            let a = Angabe::wenn(format!("{kennung}/{name}/freigabe"), Konstruktion, bauteil(ix, o.id), was, !frei);
            out.push(a.braucht(einzeln).entscheidet(e));
        }
    }
}

pub(super) static DETAILAUFTRAEGE: Quelle =
    Quelle { name: "Detailaufträge nach Änderungen", liest_auch: &["detailauftraege"], art: Art::Projekt(detailauftraege) };
fn detailauftraege(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    let r = &k.book.detailauftraege;
    let offen = r.offen.iter().map(|a| (a.teil, a.anschluss, true));
    let fertig = r.erledigt.iter().map(|a| (a.teil, a.anschluss, false));
    for (teil, a, offen) in offen.chain(fertig) {
        let Some(ix) = k.ebene_von(teil) else { continue };
        let key = format!("detail/{}/{}", schluessel::bauteil(k.book, teil), a.schluessel());
        let was = format!("Bauteil {teil:02} · {}: Detail nach der Änderung überarbeiten.", a.name());
        let zuerst = [schluessel::wandaufbau(k.book, teil)];
        out.push(Angabe::wenn(key, Konstruktion, bauteil(ix, teil), was, offen).braucht(zuerst));
    }
}

pub(super) static TREPPEN: Quelle = Quelle { name: "Treppen und ihre Öffnungen", liest_auch: &[], art: Art::Projekt(treppen) };
fn treppen(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    for b in crate::treppe::oeffnung::befunde(k.book) {
        let treppe = k.book.house.as_ref().and_then(|h| h.stairs.iter().find(|s| s.lower == b.lower && s.nr == b.nr));
        let Some((lo, hi)) = treppe.map(|s| s.hole()) else { continue };
        let ziel = || Ziel::Stelle { ebene: b.lower, ort: (lo + hi) * 0.5 };
        let kennung = format!("treppe/{}/{}", k.book.identity.part("storey", b.lower), b.nr);
        let name = format!("Treppe {:02} ab {}", b.nr, k.book.level_name(b.lower));
        for (was, text, gut) in [
            ("kopfhoehe", "Kopfhöhe und Deckenöffnung klären.".to_owned(), b.ok()),
            ("auftritt", "Der Innenauftritt ist zu schmal.".to_owned(), b.auftritt_ok()),
            ("ziel", b.ziel.clone().unwrap_or_default(), b.ziel_ok()),
        ] {
            out.push(Angabe::wenn(format!("{kennung}/{was}"), Konstruktion, ziel(), format!("{name}: {text}"), !gut));
        }
    }
}

pub(super) static TEILGESCHOSSE: Quelle = Quelle { name: "Teilgeschosse", liest_auch: &[], art: Art::Projekt(teilgeschosse) };
fn teilgeschosse(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    for b in crate::teilgeschoss::kontrolle(k.book) {
        // Je Teil ein Eintrag, der erste offene Punkt nennt den Text.
        out.push(Angabe::wenn(format!("teilgeschoss/{:?}", b.ziel), Konstruktion, Ziel::Projekt, b.text, b.offen));
    }
}

pub(super) static GEWERKE: Quelle = Quelle { name: "Noch nicht begonnene Gewerke", liest_auch: &[], art: Art::Projekt(gewerke) };
/// Ohne Zeichnung im Angebot steht vom Gewerk nichts im Modell. Ob es nötig
/// ist, weiß das Programm nicht.
fn gewerke(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    if (0..k.ebenen()).all(|ix| k.waende(ix).next().is_none()) {
        return;
    }
    for (art, was, rolle) in [
        ("fundamentplan", "Gründung", Konstruktion),
        ("dachaufsicht", "Dach", Konstruktion),
        ("installation_elektro", "Elektroinstallation", Technik),
        ("installation_sanitaer", "Sanitärinstallation", Technik),
        ("installation_heizung", "Heizung", Technik),
        ("installation_lueftung", "Lüftung", Technik),
    ] {
        let Some(blattart) = blattarten::finden(art) else { continue };
        let fehlt = (blattart.angebot)(k.doc, k.book).is_empty();
        let lage = if fehlt { Lage::NichtPruefbar } else { Lage::Erledigt };
        let was = format!("{was}: Im Modell steht dazu noch nichts.");
        out.push(Angabe::neu(format!("gewerk/{art}"), rolle, Ziel::Projekt, was, lage));
    }
}
