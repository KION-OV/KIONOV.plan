//! Türen und Fenster. Heutige Öffnungen kommen aus der Türliste (BIM-39),
//! entfallene aus dem Vergleich mit dem Bestand.
use super::grundlage::Stand;
use super::{Art, Bezug, Menge, Spalte, Vorgang, Zeile};
use crate::kern::{Item, Kind};
use crate::mitrechnung::mengenliste::{zahl, Einheit, Zustand};
use crate::oeffnung::{kennung, mm};
use crate::phasen::vergleich::Wechsel;
use crate::tuer::{liste, Angabenart};

pub(super) fn zeilen(s: &Stand, art: Art) -> Vec<Zeile> {
    let kind = if art == Art::Fenster { Kind::Window } else { Kind::Door };
    let mut out = Vec::new();
    for t in liste::zeilen(s.doc, s.book).into_iter().filter(|t| t.kind == kind) {
        let plan = super::grundlage::plan(s.doc, s.book, t.ebene);
        let Some(item) = plan.items.iter().find(|i| i.id == t.id) else { continue };
        // Derselbe Schlüssel wie in Mengenliste und Phasenvergleich.
        let mut z = grund(s, art, Some(t.ebene), s.book.identity.key(&format!("item/{}", t.id)), item, true);
        z.objekt = Some(t.id);
        z.titel = t.bauart.clone();
        z.setzen(Spalte::Bauart, &t.bauart);
        z.setzen(Spalte::WandNr, format!("W-{:02}", t.wand));
        if let Some([b, h]) = t.licht {
            z.setzen(Spalte::Licht, format!("{} × {}", mm(b), mm(h)));
        }
        let gesetzt = |x: &str| if x == liste::OFFEN { String::new() } else { x.to_owned() };
        z.setzen(Spalte::Anschlag, gesetzt(&t.anschlag));
        z.setzen(Spalte::Beschlag, gesetzt(t.angabe(Angabenart::Beschlag)));
        z.setzen(Spalte::Schliessung, gesetzt(t.angabe(Angabenart::Schliessung)));
        let mut schutz = Vec::new();
        for (a, wert, _) in &t.angaben {
            if !matches!(a, Angabenart::Beschlag | Angabenart::Schliessung) {
                schutz.push(format!("{} {wert}", a.titel()));
            }
        }
        z.setzen(Spalte::Schutz, schutz.join(" · "));
        z.hinweise.extend(t.hinweise);
        let mut quellen: Vec<String> = t.angaben.into_iter().map(|a| a.2).filter(|q| !q.is_empty()).collect();
        quellen.sort();
        quellen.dedup();
        if !quellen.is_empty() {
            z.hinweise.push(format!("Quelle: {}", quellen.join(", ")));
        }
        if let Some(v) = &s.vergleich {
            let w = v.neue(&z.schluessel).map_or(Wechsel::Einzeln, |o| o.wechsel.clone());
            wechsel(&mut z, w, true);
        }
        out.push(z);
    }
    let alte = s.vergleich.iter().flat_map(|v| &v.alt);
    for o in alte.filter(|o| o.item.kind == kind && o.wechsel != Wechsel::Bleibt) {
        let mut z = grund(s, art, o.ix, o.kennung.clone(), &o.item, false);
        z.titel = if kind == Kind::Door { "Tür im Bestand" } else { "Fenster im Bestand" }.into();
        wechsel(&mut z, o.wechsel.clone(), false);
        out.push(z);
    }
    out
}

fn grund(s: &Stand, art: Art, ix: Option<usize>, schluessel: String, i: &Item, neu: bool) -> Zeile {
    let (b, h) = (i.a.dist(i.b), i.height);
    let bezug = s.raumbezug(neu, &schluessel);
    let mut z = Zeile::neu(art, ix, schluessel);
    z.nummer = kennung(i);
    z.bezug = Bezug::Strecke(i.a, i.b);
    z.setzen(Spalte::Raumbezug, bezug);
    z.setzen(Spalte::Rohbau, format!("{} × {}", mm(b), mm(h)));
    if art == Art::Fenster {
        z.setzen(Spalte::Bruestung, mm(i.sill));
    }
    z.mengen.insert(
        Spalte::Flaeche,
        Menge::neu(b * h, Einheit::Quadratmeter, format!("Rohbaumaß {} × {} m", zahl(b, 3), zahl(h, 3))),
    );
    z
}

fn wechsel(z: &mut Zeile, w: Wechsel, neu: bool) {
    z.zustand = match (&w, neu) {
        (Wechsel::Bleibt, _) => Zustand::Bestand,
        (_, true) => Zustand::Neubau,
        (_, false) => Zustand::Rueckbau,
    };
    (z.vorgang, z.gegenstueck) = match w {
        Wechsel::Bleibt => (Vorgang::Bleibt, None),
        Wechsel::Geaendert => (Vorgang::Geaendert, Some(z.schluessel.clone())),
        Wechsel::Ersetzt(k) => (Vorgang::Ersetzt, Some(k)),
        Wechsel::Umgebaut(k) => (Vorgang::Umgebaut, Some(k)),
        Wechsel::Einzeln if neu => (Vorgang::Neu, None),
        Wechsel::Einzeln => (Vorgang::Entfaellt, None),
    };
}
