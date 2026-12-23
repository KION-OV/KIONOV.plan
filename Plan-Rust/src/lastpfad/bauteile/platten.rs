//! Geschossplatten, Holzbalkendecken, mehrschichtige Decken und freie Platten
//! als Tragteile und Zwischenlagen.
use super::super::geometrie::{schwerpunkt, streifen, RAND};
use super::{schlicht, Art, Bauteil, Form, Modell, Platte, Plattenteil, Ziel};
use crate::baukoerper::dach::daecher;
use crate::baukoerper::gruendung::Base;
use crate::baukoerper::Kind as Koerperart;
use crate::detail::Book;
use crate::gebaeude::Plate;
use crate::kern::Pt;
use crate::platte::balken;
use crate::platte::decke::Rolle;
use crate::stuetze::Hoehen;
use crate::teilgeschoss::platte::{dreiecke, ringe};

/// Lage und Höhe einer Platte vor der Zerlegung in Teile.
struct Lage {
    key: String,
    titel: String,
    /// Geschoss, in dem Befunde zur Platte erscheinen.
    ebene: usize,
    unten: f64,
    oben: f64,
    gruendung: bool,
}

fn platte(l: Lage, teile: Vec<Vec<Vec<Pt>>>, massiv: bool, m: &mut Modell) -> usize {
    let nr = m.platten.len();
    let mehrere = teile.len() > 1;
    let mut stuecke = Vec::new();
    for (i, ringe) in teile.into_iter().enumerate() {
        let Some(aussen) = ringe.first().filter(|r| r.len() >= 3) else {
            continue;
        };
        let bauteil = massiv.then(|| {
            let (mitte, inhalt) = schwerpunkt(&dreiecke(std::slice::from_ref(&ringe)));
            let titel = if mehrere {
                format!("{} · Teil {}", l.titel, i + 1)
            } else {
                l.titel.clone()
            };
            m.teile.push(Bauteil {
                kontur: aussen.clone(),
                unten: l.unten,
                oben: l.oben,
                fuss: (l.unten, l.unten),
                platte: Some(nr),
                ..schlicht(
                    format!("{}/{i}", l.key),
                    titel,
                    if l.gruendung {
                        Art::Bodenplatte
                    } else {
                        Art::Decke
                    },
                    l.ebene,
                    Form::Flaeche { mitte, inhalt },
                )
            });
            m.teile.len() - 1
        });
        stuecke.push(Plattenteil { ringe, bauteil });
    }
    m.platten.push(Platte {
        titel: l.titel,
        unten: l.unten,
        oben: l.oben,
        gruendung: l.gruendung,
        teile: stuecke,
    });
    nr
}

pub(super) fn geschossplatten(book: &Book, h: &Hoehen, m: &mut Modell) {
    let Some(haus) = &book.house else {
        return;
    };
    let n = haus.levels.len();
    let dach: &Plate = &haus.roof;
    let unten = h.decke_unten(n - 1);
    platte(
        Lage {
            key: "dachplatte".into(),
            titel: "Dachplatte".into(),
            ebene: n - 1,
            unten,
            oben: unten + dach.depth(),
            gruendung: false,
        },
        vec![vec![dach.outline.clone()]],
        true,
        m,
    );
    for (i, stock) in haus.levels.iter().enumerate().rev() {
        let p = &stock.plate;
        let base = Base::floor(book, i);
        let gruendung = book.volumes.footings.is_base(&base);
        let loecher = balken::im_geschoss(haus, book, i);
        let titel = match i {
            _ if gruendung => format!("Bodenplatte {}", book.level_name(i)),
            0 => format!("Unterste Platte {}", book.level_name(0)),
            _ => format!("Decke über {}", book.level_name(i - 1)),
        };
        let lage = Lage {
            key: format!("platte/{}", book.identity.part("slab", i)),
            titel: titel.clone(),
            ebene: if gruendung { i } else { i.saturating_sub(1) },
            unten: haus.z(i) - p.depth(),
            oben: haus.z(i),
            gruendung,
        };
        let holz = p.holz.filter(|_| !gruendung);
        let (key, ebene, uk, ok) = (lage.key.clone(), lage.ebene, lage.unten, lage.oben);
        let nr = platte(lage, ringe(&p.outline, None, &loecher), holz.is_none(), m);
        let Some(b) = holz else {
            continue;
        };
        let v = b.verlegen(&p.outline, &loecher);
        for (art, name, liste) in [
            (Art::Balken, "Balken", &v.balken),
            (Art::Wechsel, "Wechsel", &v.wechsel),
        ] {
            for (k, &(a, e)) in liste.iter().enumerate() {
                m.teile.push(Bauteil {
                    kontur: streifen(a, e, b.breite, RAND),
                    unten: uk,
                    oben: ok,
                    fuss: (uk, ok),
                    platte: Some(nr),
                    ..schlicht(
                        format!("{key}/{}/{k}", name.to_lowercase()),
                        format!("{titel} · {name} {}", k + 1),
                        art,
                        ebene,
                        Form::Linie {
                            a,
                            b: e,
                            breite: b.breite,
                        },
                    )
                });
            }
        }
    }
}

/// Mehrschichtige Decken und freie Platten.
pub(super) fn freie_platten(book: &Book, h: &Hoehen, m: &mut Modell) {
    for d in book.decken.liste.values() {
        let z = h.z(d.ebene);
        let traegt = d
            .typ
            .schichten
            .iter()
            .position(|s| s.rolle == Rolle::Tragschicht)
            .unwrap_or(0);
        let loecher: Vec<Vec<Pt>> = d
            .oeffnungen
            .iter()
            .filter(|o| o.wirkt(traegt))
            .map(|o| o.kontur.clone())
            .collect();
        let unten = d
            .kontur
            .iter()
            .map(|p| d.z_unten(traegt, *p))
            .fold(f64::INFINITY, f64::min);
        platte(
            Lage {
                key: format!("decke/{}", d.id),
                titel: format!("Decke D-{:02}", d.id),
                ebene: d.ebene,
                unten: z + unten,
                oben: z + d.z_oben_max(),
                gruendung: false,
            },
            ringe(&d.kontur, None, &loecher),
            true,
            m,
        );
    }
    let eigene: Vec<&String> = daecher(book).iter().flat_map(|d| &d.flaechen).collect();
    for k in &book.volumes.bodies {
        let ebene = k.ix(book).unwrap_or(0);
        match k.kind {
            Koerperart::Slab => {
                let loecher: Vec<Vec<Pt>> = k.cuts.iter().map(|c| c.ring().to_vec()).collect();
                let oben = k.z(book);
                platte(
                    Lage {
                        key: format!("koerper/{}", k.id),
                        titel: k.label.clone(),
                        ebene,
                        unten: oben - k.depth,
                        oben,
                        gruendung: book.volumes.footings.is_base(&Base::body(&k.id)),
                    },
                    ringe(&k.ring, None, &loecher),
                    true,
                    m,
                );
            }
            Koerperart::Basement => m.hinweis(
                format!(
                    "{} ist ein freier Körper ohne einzelne Wände und wird nicht verfolgt.",
                    k.label
                ),
                ebene,
                k.ring.first().copied(),
                Ziel::Ort,
            ),
            Koerperart::Roof if !eigene.contains(&&k.id) => m.hinweis(
                format!(
                    "{} ist ein freier Dachkörper ohne Traufkanten und wird nicht verfolgt.",
                    k.label
                ),
                ebene,
                k.ring.first().copied(),
                Ziel::Ort,
            ),
            Koerperart::Roof => {}
        }
    }
}
