//! Rollen Tragwerk, Technik und Koordination: Tragfunktion, Durchbrüche,
//! Kollisionen und Brandschutz.
use super::*;
use crate::durchbruch::{self, Stand};
use crate::kollision::{self, Umfang, Zustand};
use crate::offenliste::{schluessel, Entscheidung, Rolle::*};
use crate::tragangaben;
use std::collections::BTreeMap;

pub(super) static TRAGANGABEN: Quelle = Quelle { name: "Tragfunktion der Bauteile", liest_auch: &[], art: Art::Projekt(tragfunktion) };
fn tragfunktion(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    let ebenen = k.ebenen();
    // Die Stäbe einer Sparrenlage stehen je Dach und Stabart zusammen.
    let mut staebe: BTreeMap<String, (usize, usize, usize, crate::kern::Pt)> = BTreeMap::new();
    for t in tragangaben::bauteile(k.doc, k.book) {
        let fehlt = k.book.tragangaben.zu(&t.key).is_none();
        let ebene = t.ebene.min(ebenen.saturating_sub(1));
        if t.stab.is_some() {
            let gruppe = t.key.rsplit_once('/').map_or(t.key.as_str(), |x| x.0).to_owned();
            let g = staebe.entry(gruppe).or_insert((0, 0, ebene, t.ort));
            g.0 += 1;
            g.1 += usize::from(fehlt);
            continue;
        }
        let ziel = match t.ziel {
            tragangaben::Ziel::Wand(id) => bauteil(ebene, id),
            _ => Ziel::Stelle { ebene, ort: t.ort },
        };
        let was = format!("{}: Tragend oder nicht tragend, mit Quelle festlegen.", t.titel);
        let a = Angabe::wenn(format!("tragfunktion/{}", t.key), Tragwerk, ziel, was, fehlt);
        out.push(a.entscheidet(Entscheidung::Standsicherheit));
    }
    for (gruppe, (alle, offen, ebene, ort)) in staebe {
        let was = format!("Sparrenlage über {}: Tragfunktion für {offen} von {alle} Stäben festlegen.", k.book.level_name(ebene));
        let a = Angabe::wenn(format!("tragfunktion/{gruppe}"), Tragwerk, Ziel::Stelle { ebene, ort }, was, offen > 0);
        out.push(a.entscheidet(Entscheidung::Standsicherheit));
    }
}

pub(super) static DURCHBRUECHE: Quelle =
    Quelle { name: "Durchbruchsanfragen", liest_auch: &["durchbruchsanfragen"], art: Art::Projekt(durchbrueche) };
fn durchbrueche(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    for (id, a) in &k.book.durchbruchsanfragen.liste {
        let Some(stand) = durchbruch::stand(*id, k.doc, k.book) else { continue };
        let ziel = match &a.bauteil {
            durchbruch::Bauteil::Wand(w) => k.ebene_von(*w).map_or(Ziel::Projekt, |ix| bauteil(ix, *w)),
            _ => Ziel::Projekt,
        };
        let rolle = match stand {
            Stand::Angefragt | Stand::NeuPruefen(_) => Tragwerk,
            Stand::Zugestimmt => Konstruktion,
            Stand::Abgelehnt | Stand::Hergestellt => Technik,
        };
        let dann = stand.naechster().map(|t| format!(" {t}.")).unwrap_or_default();
        let was = format!("{} · {} durch {}: {}.{dann}", durchbruch::kennung(*id), a.namen[0], a.namen[1], stand.titel());
        let e = Angabe::wenn(format!("durchbruch/{id}"), rolle, ziel, was, stand != Stand::Hergestellt);
        out.push(if rolle == Tragwerk { e.entscheidet(Entscheidung::Standsicherheit) } else { e });
    }
}

pub(super) static KOLLISIONEN: Quelle = Quelle {
    name: "Kollisionen und Wartungsräume",
    liest_auch: &["kollisionen", "durchbruchsanfragen"],
    art: Art::Projekt(kollisionen),
};
fn kollisionen(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    let Some(e) = kollision::pruefen(k.doc, k.book, Umfang::Alles, k.abbruch.zeichen()) else { return };
    for b in e.befunde {
        // Eine Anfrage führt die Quelle „Durchbruchsanfragen“ weiter.
        if matches!(b.zustand, Zustand::Durchbruch(..)) {
            continue;
        }
        let was = format!("{}: {} {}.", b.titel, b.text, b.zustand.titel());
        let ziel = Ziel::Stelle { ebene: b.ix, ort: b.p };
        let fehlt = b.zustand != Zustand::Ausnahme;
        out.push(Angabe::wenn(format!("kollision/{}", b.schluessel), Koordination, ziel, was, fehlt));
    }
    // Ohne Leitungsnetz gibt es nichts zu prüfen. Das meldet das Gewerk selbst.
    if e.strecken > 0 || e.bereiche > 0 {
        for t in e.luecken {
            let key = format!("kollision/luecke/{}", schluessel::satz(&t));
            out.push(Angabe::neu(key, Koordination, Ziel::Projekt, t, Lage::NichtPruefbar));
        }
    }
}

pub(super) static BRANDSCHUTZ: Quelle = Quelle { name: "Brandschutz", liest_auch: &[], art: Art::Projekt(brandschutz) };
fn brandschutz(k: &Kontext<'_>, out: &mut Vec<Angabe>) {
    let b = Entscheidung::Brandschutz;
    if (0..k.ebenen()).all(|ix| k.waende(ix).next().is_none()) {
        return;
    }
    if k.book.brandschutz.abschnitte.is_empty() {
        let was = "Klären, ob das Vorhaben Brandabschnitte braucht.";
        out.push(Angabe::neu("brandschutz/abschnitte", Koordination, Ziel::Projekt, was, Lage::NichtPruefbar).entscheidet(b));
        return;
    }
    out.push(Angabe::wenn("brandschutz/abschnitte", Koordination, Ziel::Projekt, "Brandabschnitte festlegen.", false).entscheidet(b));
    let r = match crate::brandschutz::auswerten(k.doc, k.book, None) {
        Ok(r) => r,
        Err(e) => {
            let was = format!("Die Brandschutzprüfung ist nicht möglich. {e}");
            out.push(Angabe::neu("brandschutz/pruefung", Koordination, Ziel::Projekt, was, Lage::NichtPruefbar).entscheidet(b));
            return;
        }
    };
    for l in &r.grenzen.luecken {
        let key = format!("brandschutz/luecke/{}", schluessel::text(&format!("{:?}|{}|{:?}", l.art, l.bauteil, l.paar)));
        out.push(Angabe::wenn(key, Koordination, Ziel::Stelle { ebene: l.ebene, ort: l.ort }, l.anzeige(), true).entscheidet(b));
    }
    for x in &r.befunde {
        let fehlt = x.offen() > 0 || x.abweichend() > 0;
        let was = format!("{}: Eigenschaften im Brandschutz {}.", x.bauteil.titel, x.status());
        let key = format!("brandschutz/eigenschaften/{}", schluessel::text(&format!("{}|{:?}", x.bauteil.key, x.bauteil.paar)));
        out.push(Angabe::wenn(key, Koordination, Ziel::Stelle { ebene: x.ebene, ort: x.ort }, was, fehlt).entscheidet(b));
    }
    for s in &r.stellen {
        let was = format!("{}: Abschottung {}.", s.durchgang.titel, s.status());
        let ziel = Ziel::Stelle { ebene: s.durchgang.ebene, ort: s.durchgang.ort };
        let key = format!("brandschutz/abschottung/{}", s.durchgang.key);
        out.push(Angabe::wenn(key, Technik, ziel, was, !s.maengel.is_empty()).entscheidet(b));
    }
}
