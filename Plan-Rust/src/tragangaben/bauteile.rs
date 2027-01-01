//! Bauteile, zu denen KIONOV.struct eine Tragangabe braucht. Nur eine Liste
//! des vorhandenen Modells, keine Aussage über das Tragwerk.
use super::{decke, stab, wand};
use crate::baukoerper::dach::auswechslung::{staebe, Stab as Dachstab};
use crate::baukoerper::dach::daecher;
use crate::baukoerper::Kind as Koerperart;
use crate::detail::Book;
use crate::kern::{Doc, Kind, Pt};
use crate::platte::boden::Foot;
use crate::stuetze::Teil as Stab;

/// Was der Sprung auswählt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ziel {
    Wand(u32),
    Stab(Stab),
    Decke(u32),
    /// Nur die Stelle, das Bauteil hat keine Auswahl im Grundriss.
    Ort,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bauteil {
    pub key: String,
    pub titel: String,
    pub ebene: usize,
    pub ort: Pt,
    pub ziel: Ziel,
    /// Am Wandfuß als tragend geplant. Ein Hinweis, keine belegte Angabe.
    pub geplant: bool,
    /// BIM-36: Lage und Maße eines Stabs der Sparrenlage, sonst leer.
    pub stab: Option<Dachstab>,
}

/// Mitte des umschließenden Rechtecks.
fn mitte(ring: &[Pt]) -> Pt {
    let Some(erster) = ring.first() else {
        return Pt::new(0., 0.);
    };
    let (mut a, mut b) = (*erster, *erster);
    for p in ring {
        a = Pt::new(a.x.min(p.x), a.y.min(p.y));
        b = Pt::new(b.x.max(p.x), b.y.max(p.y));
    }
    (a + b) * 0.5
}

/// Alle Wände, Decken, Stützen, Träger, Dächer und Stäbe der Sparrenlage, nach
/// Geschoss geordnet.
pub(crate) fn bauteile(doc: &Doc, book: &Book) -> Vec<Bauteil> {
    let mut out = Vec::new();
    let mut neu = |key: String, titel: String, ebene: usize, ort: Pt, ziel: Ziel| {
        let geplant =
            matches!(ziel, Ziel::Wand(id) if book.feet.get(&id) == Some(&Foot::Tragabsicht));
        out.push(Bauteil {
            key,
            titel,
            ebene,
            ort,
            ziel,
            geplant,
            stab: None,
        });
    };
    let ebenen = book.house.as_ref().map_or(1, |h| h.levels.len());
    for i in 0..ebenen {
        let plan = book.house.as_ref().map_or(doc, |h| h.doc(doc, i));
        for w in plan.items.iter().filter(|w| w.kind == Kind::Wall) {
            neu(
                wand(book, w.id),
                format!("Wand {}", w.id),
                i,
                (w.a + w.b) * 0.5,
                Ziel::Wand(w.id),
            );
        }
    }
    if let Some(h) = &book.house {
        for (i, stock) in h.levels.iter().enumerate() {
            let titel = match i {
                0 => "Unterste Platte".to_owned(),
                _ => format!("Decke über {}", book.level_name(i - 1)),
            };
            neu(
                book.identity.key(&format!("slab/{i}")),
                titel,
                i.saturating_sub(1),
                mitte(&stock.plate.outline),
                Ziel::Ort,
            );
        }
        neu(
            book.identity.key("roof-slab"),
            "Dachplatte".to_owned(),
            ebenen.saturating_sub(1),
            mitte(&h.roof.outline),
            Ziel::Ort,
        );
    }
    for d in book.decken.liste.values() {
        neu(
            decke(d.id),
            format!("Decke D-{:02}", d.id),
            d.ebene,
            mitte(&d.kontur),
            Ziel::Decke(d.id),
        );
    }
    for s in book.tragwerk.stuetzen.values() {
        let teil = Stab::Stuetze(s.id);
        neu(
            stab(teil),
            format!("Stütze {}", s.kennung()),
            s.ebene,
            s.fuss,
            Ziel::Stab(teil),
        );
    }
    for t in book.tragwerk.traeger.values() {
        let teil = Stab::Traeger(t.id);
        neu(
            stab(teil),
            format!("Träger {}", t.kennung()),
            t.ebene,
            (t.a + t.b) * 0.5,
            Ziel::Stab(teil),
        );
    }
    // BIM-32: Auskragung, Stützen oder Auflager klärt das Tragwerk.
    for b in book.balkone.liste.values() {
        let a = &b.angabe;
        neu(
            format!("balkon/{}", b.id),
            format!("{} {}", a.art.titel(), b.titel()),
            a.ebene,
            mitte(&a.umriss),
            Ziel::Ort,
        );
    }
    for d in daecher(book) {
        let ebene = (0..ebenen).find(|i| book.identity.part("storey", *i) == d.level);
        neu(
            format!("dach/{}", d.id),
            d.name.clone(),
            ebene.unwrap_or(0),
            mitte(&d.umriss),
            Ziel::Ort,
        );
    }
    // Die Flächen eines Dachs stehen schon oben als ein Bauteil.
    for k in &book.volumes.bodies {
        let frei = match k.kind {
            Koerperart::Slab => true,
            Koerperart::Roof => !daecher(book).iter().any(|d| d.flaechen.contains(&k.id)),
            Koerperart::Basement => true,
        };
        if frei {
            neu(
                format!("koerper/{}", k.id),
                k.label.clone(),
                k.ix(book).unwrap_or(0),
                mitte(&k.ring),
                Ziel::Ort,
            );
        }
    }
    for v in &book.volumes.footings.items {
        if let Ok(d) = v.base.resolve(book) {
            neu(
                format!("fundament/{}", v.id),
                format!("{} {}", v.form.name(), v.label),
                d.level,
                v.center(),
                Ziel::Ort,
            );
        }
    }
    // BIM-36: Mit einer Sparrenlage kommt jeder Stab einzeln dazu.
    for d in daecher(book) {
        let ebene = (0..ebenen).find(|i| book.identity.part("storey", *i) == d.level);
        out.extend(staebe(book, d).into_iter().map(|s| Bauteil {
            key: s.key.clone(),
            titel: s.name.clone(),
            ebene: ebene.unwrap_or(0),
            ort: Pt::new((s.von[0] + s.bis[0]) * 0.5, (s.von[1] + s.bis[1]) * 0.5),
            ziel: Ziel::Ort,
            geplant: false,
            stab: Some(s),
        }));
    }
    out.sort_by_key(|t| t.ebene);
    out
}
