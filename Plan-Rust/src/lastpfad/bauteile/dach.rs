//! Traufen und Pultfirste als oberster Anfang der Lastpfade.
use super::super::geometrie::vereint;
use super::{schlicht, Art, Bauteil, Form, Modell, Ziel, DACHZONE};
use crate::baukoerper::dach::{daecher, Dach, Kante};
use crate::detail::Book;
use crate::platte::strecken;
use crate::stuetze::Hoehen;

pub(super) fn dachkanten(book: &Book, h: &Hoehen, m: &mut Modell) {
    for d in daecher(book) {
        let Some(ebene) = (0..h.anzahl()).find(|i| book.identity.part("storey", *i) == d.level)
        else {
            continue;
        };
        let ort = d.umriss.first().copied();
        match dachkanten_eines(d, ebene, h.z(ebene)) {
            Ok(k) => m.teile.extend(k),
            Err(e) => m.hinweis(format!("{}: {e}", d.name), ebene, ort, Ziel::Ort),
        }
        m.hinweis(
            format!(
                "{}: Geprüft sind Traufen und Pultfirste. Pfetten, Sparrenlage, First und Gauben sind nicht als Tragteile im Modell.",
                d.name
            ),
            ebene,
            ort,
            Ziel::Ort,
        );
    }
}

/// Sichtbare Stücke der Traufen und Pultfirste. Wo ein Anbau im Hauptdach
/// verschwindet, endet seine Kante.
fn dachkanten_eines(d: &Dach, ebene: usize, z: f64) -> Result<Vec<Bauteil>, String> {
    let flaechen = d.flaechen()?;
    let mut out = Vec::new();
    for (t, teil) in d.teile.iter().enumerate() {
        let Some(traufe) = teil.kanten.iter().position(|k| *k == Kante::Traufe) else {
            continue;
        };
        let dicke = d.dachtyp().dicke() / teil.neigung.to_radians().cos();
        for (k, rolle) in teil.kanten.iter().enumerate() {
            if !matches!(rolle, Kante::Traufe | Kante::Pultfirst) {
                continue;
            }
            let (a, b) = (teil.ring[k], teil.ring[(k + 1) % teil.ring.len()]);
            let ober = teil.ebene(if *rolle == Kante::Traufe { k } else { traufe }, d.traufe);
            let sichtbar = flaechen
                .iter()
                .filter(|f| f.teil == t && (*rolle == Kante::Pultfirst || f.kante == k))
                .flat_map(|f| strecken(&f.ring, a, b))
                .collect();
            let (_, laengs, innen) = teil.innen_normale(k);
            for (n, (von, bis)) in vereint(sichtbar, 1e-6).into_iter().enumerate() {
                if bis - von <= 0.01 {
                    continue;
                }
                let (p, q) = (a + laengs * von, a + laengs * bis);
                let (zp, zq) = (z + ober.at(p), z + ober.at(q));
                let titel = format!("{} · {} {}", d.name, rolle.titel(), k + 1);
                out.push(Bauteil {
                    kontur: vec![p, q, q + innen * DACHZONE, p + innen * DACHZONE],
                    unten: zp.min(zq) - dicke,
                    oben: zp.max(zq),
                    fuss: (zp.min(zq) - dicke, zp.max(zq)),
                    dachkoerper: d.flaechen.clone(),
                    ..schlicht(
                        format!("dach/{}/{t}/{k}/{n}", d.id),
                        titel,
                        Art::Dachkante,
                        ebene,
                        Form::Linie {
                            a: p,
                            b: q,
                            breite: 0.,
                        },
                    )
                });
            }
        }
    }
    Ok(out)
}
