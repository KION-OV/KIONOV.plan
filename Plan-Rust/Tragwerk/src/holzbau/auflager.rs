//! STR-07: Schlägt die Kontakte eines Stabs aus dem Lauf vor. Übernommen
//! werden nur Station, Richtung, Kraftquelle und die Holzbreite als
//! Obergrenze. Auflagerlänge, Abstände und Beleg ergänzt der Mensch.
use super::*;

#[derive(Default)]
struct Ort {
    knoten: usize,
    station_m: f64,
    /// Größter Querkraftsprung mit Vorzeichen in y und z, kN.
    sprung: [f64; 2],
}

/// Neue Kontakte, die in der Eingabe noch fehlen. `besetzt` nennt Stationen
/// mit einem Holzanschluss. Dort gibt es keine Auflagerfläche.
pub(super) fn vorschlagen(
    v: &Eingabe,
    t: &Körper,
    m: &Netz,
    l: &Lauf,
    besetzt: &[f64],
) -> R<Vec<Kontakt>> {
    let elemente = m
        .staebe
        .iter()
        .enumerate()
        .filter_map(|(i, a)| (a.4 == t.id).then_some(i))
        .collect::<Vec<_>>();
    let reihe = stabschnitt::auswerten(t, m, l, &elemente)?;
    let mut orte = Vec::<Ort>::new();
    let mut groesste = 0_f64;
    for f in &reihe.cases {
        if !m
            .design
            .iter()
            .any(|d| d.kind == "ULS_STR" && d.case == f.case)
        {
            continue;
        }
        let seg = Segment::aus_fem(f)?;
        for pos in 0..=seg.len() {
            let links = pos.checked_sub(1).map(|i| seg[i].schnitt(1.));
            let rechts = seg.get(pos).map(|u| u.schnitt(0.));
            for p in [links, rechts].into_iter().flatten() {
                groesste = p[..3].iter().fold(groesste, |a, x| a.max(x.abs()));
            }
            if orte.len() == pos {
                orte.push(match seg.get(pos) {
                    Some(u) => Ort {
                        knoten: m.staebe[u.element].0,
                        station_m: u.a,
                        ..Default::default()
                    },
                    None => Ort {
                        knoten: m.staebe[seg[pos - 1].element].1,
                        station_m: seg[pos - 1].b,
                        ..Default::default()
                    },
                });
            }
            let [links, rechts] = [links, rechts].map(Option::unwrap_or_default);
            for (j, alt) in orte[pos].sprung.iter_mut().enumerate() {
                let neu = links[j + 1] - rechts[j + 1];
                if neu.abs() > alt.abs() {
                    *alt = neu;
                }
            }
        }
    }
    if orte.is_empty() {
        return Err("Für den Vorschlag fehlen klassifizierte STR-Kombinationen im Lauf.".into());
    }
    let ende = orte.last().map_or(0., |o| o.station_m);
    let mut neu = Vec::<Kontakt>::new();
    for o in &orte {
        if besetzt.iter().any(|x| (x - o.station_m).abs() < 1e-3) {
            continue;
        }
        let weitere = m
            .staebe
            .iter()
            .any(|a| a.4 != t.id && (a.0 == o.knoten || a.1 == o.knoten))
            || m.schalen.iter().any(|a| a.0.contains(&o.knoten))
            || m.arme
                .iter()
                .any(|a| a.bezug == o.knoten || a.ende == o.knoten);
        // Ohne Lager und ohne weiteres Bauteil ist es nur eine Last.
        let kraft = if weitere {
            Lagerart::Sprung
        } else if m.lager.contains(&o.knoten) {
            Lagerart::Direkt
        } else {
            continue;
        };
        for (j, sprung) in o.sprung.into_iter().enumerate() {
            // Trennt nur Rundungsreste der FEM-Rechnung ab.
            if sprung.abs() <= 1e-6 * (1. + groesste) {
                continue;
            }
            let richtung = match (j, sprung > 0.) {
                (0, true) => Achse::PlusY,
                (0, false) => Achse::MinusY,
                (_, true) => Achse::PlusZ,
                (_, false) => Achse::MinusZ,
            };
            if v.kontakte.iter().any(|k| {
                k.richtung.index() == richtung.index() && (k.station_m - o.station_m).abs() < 1e-3
            }) {
                continue;
            }
            let mut name = if o.station_m < 1e-8 {
                "A".to_string()
            } else if (o.station_m - ende).abs() < 1e-8 {
                "B".to_string()
            } else {
                format!("x = {:.3} m", o.station_m).replace('.', ",")
            };
            if j == 0 {
                name = format!("{name} · {}", richtung.text());
            }
            while v.kontakte.iter().chain(&neu).any(|k| k.name.trim() == name) {
                name.push_str(" neu");
            }
            neu.push(Kontakt {
                name,
                station_m: o.station_m,
                kraft,
                richtung,
                breite_mm: 1000. * if j == 0 { t.h } else { t.b },
                ..Default::default()
            });
        }
    }
    Ok(neu)
}

#[cfg(test)]
mod proben {
    use super::super::pruefung::beispiel;
    use super::*;
    use crate::system::Lager;

    #[test]
    fn auflager_aus_dem_lauf() {
        let (p, s, mut v) = beispiel(false);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let t = &s.teile[0];
        // Eingetragene Kontakte werden nicht doppelt vorgeschlagen.
        assert!(vorschlagen(&v, t, &m, &l, &[]).unwrap().is_empty());
        let alt = std::mem::take(&mut v.kontakte);
        let k = vorschlagen(&v, t, &m, &l, &[]).unwrap();
        assert_eq!(k.len(), 2);
        for (k, (name, x)) in k.iter().zip([("A", 0.), ("B", 6.)]) {
            assert_eq!(k.name, name);
            assert!((k.station_m - x).abs() < 1e-8);
            assert_eq!((k.kraft, k.richtung), (Lagerart::Direkt, Achse::PlusZ));
            assert!((k.breite_mm - 180.).abs() < 1e-9);
            // Diese Angaben trägt der Mensch ein.
            assert_eq!((k.laenge_mm, k.rand_mm, k.l1_mm), (0., [0.; 2], 0.));
            assert!(k.beleg.is_empty());
        }
        // Unvollständig ergänzt bleibt der Kontakt gesperrt.
        v.kontakte = k;
        assert!(v.pruefen(t, &s).err().unwrap().contains("Kontakt A"));
        // Ergänzt rechnet der vorhandene Nachweis, 21,6 kN je Auflager.
        for (k, alt) in v.kontakte.iter_mut().zip(&alt) {
            k.laenge_mm = alt.laenge_mm;
            k.beleg = alt.beleg.clone();
        }
        v.bestaetigt = v.schluessel(&s.bestaetigt, "H1");
        let e = rechnen(&v, t, &s.bestaetigt, &s, &m, &l).unwrap();
        let kraft = e
            .gzt
            .iter()
            .flat_map(|z| &z.querdruck)
            .fold(0_f64, |a, q| a.max(q.kraft_kn));
        assert!((kraft - 21.6).abs() < 1e-6);
    }

    #[test]
    fn kein_vorschlag_am_anschluss_und_ohne_querkraft() {
        let (p, mut s, mut v) = beispiel(false);
        v.kontakte.clear();
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let k = vorschlagen(&v, &s.teile[0], &m, &l, &[0.]).unwrap();
        assert_eq!(k.len(), 1);
        assert_eq!(k[0].name, "B");
        assert!(vorschlagen(&v, &s.teile[0], &m, &l, &[0., 6.])
            .unwrap()
            .is_empty());
        // Stütze nur mit Längskraft: Es gibt keine Kraft quer zur Faser.
        s.teile[0].punkte = Some([[0.; 3], [0., 0., 3.]]);
        s.lager[0].fix = [true, true, true, false, false, true];
        s.lager[1].ort = [0., 0., 3.];
        s.lager[1].fix = [true, true, false, false, false, false];
        for l in &mut s.lasten {
            l.punkt = Some([0., 0., 3.]);
            l.v = [0., 0., -10.];
        }
        s.bestaetigt = s.stand(&p);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        assert!(vorschlagen(&v, &s.teile[0], &m, &l, &[])
            .unwrap()
            .is_empty());
    }

    /// Am Knoten mit einem weiteren Stab ist die Lagerreaktion nicht
    /// eindeutig. Der Vorschlag nimmt dort den Querkraftsprung.
    #[test]
    fn stab_auf_stuetze_nimmt_den_querkraftsprung() {
        let (p, mut s, mut v) = beispiel(false);
        v.kontakte.clear();
        let mut stuetze = s.teile[0].clone();
        stuetze.id = "S1".into();
        stuetze.punkte = Some([[6., 0., -3.], [6., 0., 0.]]);
        s.teile.push(stuetze);
        s.lager[1] = Lager {
            ort: [6., 0., -3.],
            fix: [true; 6],
            ..Default::default()
        };
        s.bestaetigt = s.stand(&p);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let k = vorschlagen(&v, &s.teile[0], &m, &l, &[]).unwrap();
        let k = k
            .iter()
            .filter(|k| k.richtung.index() == 2)
            .collect::<Vec<_>>();
        assert_eq!(k.len(), 2);
        assert_eq!(
            (k[0].kraft, k[1].kraft),
            (Lagerart::Direkt, Lagerart::Sprung)
        );
        assert_eq!(k[1].richtung, Achse::PlusZ);
    }
}
