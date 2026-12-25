use super::super::{
    Drill, Einleitung, Grenzwerte, Halt, Halter, National, Profil, Stab, Wölbung,
};
use super::*;
use crate::{
    bemessung::{
        stahl::{suchen, KALT},
        Auftrag, Vorschlag,
    },
    bilanz::Rolle,
    entwurf::Stand,
    fem,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    system::{Lager, Last},
};
use std::collections::BTreeMap;

const INFO: &str = "Synthetische Rechenkontrolle. Keine Projektgeltung.";
/// Drei C-Profile 200 × 70 × 20 als Einfeldträger über 4 m mit 2,5, 1,2 und
/// 1,5 mm Dicke. Belastet ist nur das erste.
fn beispiel() -> (Plan, Stand) {
    let p = Plan::neu();
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    s.name = "C-Profil · synthetischer Softwaretest".into();
    s.revision = "KP".into();
    s.teilung = 4;
    s.annahmen = "Synthetische Gleichlast 1,5 kN/m einschließlich Eigengewicht.".into();
    let mut staebe = BTreeMap::new();
    for (i, t_nom_mm) in [2.5, 1.2, 1.5].into_iter().enumerate() {
        let id = format!("KP-0{}", i + 1);
        let y = i as f64;
        s.teile.push(Körper {
            id: id.clone(),
            rolle: Rolle::Tragend,
            punkte: Some([[0., y, 0.], [4., y, 0.]]),
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            b: 0.07,
            h: 0.2,
            kaltprofil: Some(Profil {
                t_nom_mm,
                lippe_mm: 20.,
                quelle: INFO.into(),
                ..Default::default()
            }),
            material: "S350GD · Test".into(),
            e_gpa: 210.,
            nu: Some(0.3),
            ..Default::default()
        });
        for b in [false, true] {
            s.lager.push(Lager {
                ort: [if b { 4. } else { 0. }, y, 0.],
                fix: [!b, true, true, true, false, false],
                ..Default::default()
            });
        }
        staebe.insert(id, stab());
    }
    s.lasten.push(Last {
        id: "KP-01".into(),
        fall: "G".into(),
        v: [0., 0., -1.5],
        manuelles_gewicht: true,
        ..Default::default()
    });
    s.norm = Some(Ansatz {
        country: "DE".into(),
        region: "Bayern".into(),
        basis: "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05".into(),
        generation: 1,
        geltung: INFO.into(),
        probe: true,
        aktionen: BTreeMap::from([(
            "G".into(),
            Aktion {
                art: Art::G,
                kategorie: "ständig".into(),
                quelle: INFO.into(),
                gamma: [1., 1.35],
                ..Default::default()
            },
        )]),
        ..Default::default()
    });
    s.pruefer = "Softwaretest".into();
    s.bestaetigt = s.stand(&p);
    stand.kaltprofil = Some(Eingabe {
        national: National {
            geltung: INFO.into(),
            fundstelle: INFO.into(),
            regelabgleich: true,
            ..National::land("DE")
        },
        staebe,
    });
    (p, stand)
}
fn stab() -> Stab {
    let info = || INFO.to_owned();
    Stab {
        stahl: "S350GD".into(),
        fy_mpa: 350.,
        fu_mpa: 420.,
        werkstoff: info(),
        unverstaerkt: true,
        ausfuehrung: info(),
        ohne_loch: true,
        lastweg: info(),
        schnittstelle: info(),
        halt: Halt {
            ly_m: 4.,
            lz_m: 4.,
            lt_m: 4.,
            kippen: Kippen::Gehalten,
            beleg: info(),
            gegenverformung: true,
            knicken: info(),
            ..Default::default()
        },
        torsion: Wölbung {
            angriff: Angriff::Schubmittelpunkt,
            drill: Drill::Beide,
            beleg: info(),
            entkoppelt: true,
            ..Default::default()
        },
        lager: [0., 4.]
            .map(|x_m| Einleitung {
                x_m,
                art: Halter::Steife,
                ss_mm: 50.,
                beleg: info(),
                kraft_kn: 20.,
                ..Default::default()
            })
            .into(),
        gzg: std::array::from_fn(|_| Grenzwerte {
            aktiv: true,
            relativ: true,
            y: 500.,
            z: 500.,
            drill_mrad: 50.,
        }),
        nutzung: info(),
        ..Default::default()
    }
}
fn vorschlag(p: &Plan, stand: &Stand) -> Vorschlag {
    let s = &stand.system;
    let netz = s.netz(p).unwrap();
    let lauf = fem::rechnen(&netz, false).unwrap();
    let a = Auftrag {
        stand,
        run: &s.bestaetigt,
        netz: &netz,
        lauf: &lauf,
    };
    suchen(&a, &s.teile[0]).unwrap().unwrap()
}
#[test]
fn duennstes_blech_nach_handrechnung() {
    // w = 5 q L⁴ / (384 E I) mit dem Bruttowert I der Mittellinie:
    // 1,2 mm: I = 273,98 cm⁴, w = 8,690 mm, mehr als L/500 = 8 mm.
    // 1,5 mm: I = 339,72 cm⁴, w = 7,009 mm, brutto 0,8761.
    // Die wirksame Breite vergrößert den Weg nach Gleichung (7.1) bei 88 MPa
    // um höchstens 8,2 %, solange Ieff ≥ 0,7 I ist.
    let (p, mut stand) = beispiel();
    let v = vorschlag(&p, &stand);
    assert_eq!(v.nachweis, KALT);
    assert_eq!(v.geprueft, 2, "{v:?}");
    assert!(v.angaben[0].nachher.ends_with("× 1,5"), "{v:?}");
    let eta = v.ausnutzung.unwrap();
    assert!((0.8755..0.8761 * 1.082).contains(&eta), "{eta}");
    assert!(v
        .massgebend
        .as_ref()
        .unwrap()
        .1
        .contains("Durchbiegung z"));
    assert!(v.offen.iter().all(|x| x.starts_with("Synthetische")));
    assert!(v.eingabe["koerper"]["kaltprofil"].is_object());

    // Fünffache Last: Auch 2,5 mm Dicke hat brutto schon 21,6 mm.
    stand.system.lasten[0].v[2] *= 5.;
    stand.system.bestaetigt = stand.system.stand(&p);
    let v = vorschlag(&p, &stand);
    assert!(v.angaben.is_empty() && !v.annehmbar());

    stand.kaltprofil = None;
    assert!(vorschlag(&p, &stand).offen[0].contains("Kaltprofil-Angaben fehlen"));
}
