//! Beispielnetz im Erdgeschoss des Referenzwohnhauses für Prüffälle und
//! Prüfbilder. Lagen, Höhen und Maße stehen in `Test/PLN-19/Handrechnung.md`.
//! Punkte tragen die Nummern 1 bis 46 ihrer Reihenfolge, Strecken folgen ab 47.
use super::*;

type Zeile = (Service, Role, &'static str, usize, f64, f64, f64, Option<f64>);

const PUNKTE: [Zeile; 46] = [
    // Elektro im Raum Südwest, Verteiler im Flur.
    (Power, Source, "Unterverteiler EG", 1, 3.2, 3.62, 1.4, None),
    (Power, Junction, "Abzweigdose", 1, 2.8, 5.96, 2.4, None),
    (Power, Switch, "Schalter Tür", 1, 2.7, 5.96, 1.05, None),
    (Power, Light, "Deckenleuchte", 1, 2., 7.4, 2.73, Some(18.)),
    (Power, Socket, "Steckdose Tür", 1, 2.7, 5.96, 0.3, Some(200.)),
    (Power, Socket, "Steckdose Ost", 1, 3.94, 7., 0.3, Some(200.)),
    (Power, Socket, "Steckdose Süd 1", 1, 3.3, 8.82, 0.3, Some(200.)),
    (Power, Socket, "Steckdose Süd 2", 1, 0.7, 8.82, 0.3, Some(200.)),
    // Abwasser im Bad Nordost.
    (Drain, Source, "Kanal", 0, 6.25, 1.25, -0.3, None),
    (Drain, Riser, "Fuß Fallstrang", 0, 6.25, 3.25, -0.25, None),
    (Drain, Riser, "Fallstrang", 1, 6.25, 3.25, -0.14, None),
    (Drain, Junction, "Zusammenfluss", 1, 7.25, 3.25, -0.12, None),
    (Drain, Elbow, "Bogen Dusche", 1, 9.25, 3.25, -0.08, None),
    (Drain, Tap, "Dusche", 1, 9.25, 1.25, -0.04, None),
    (Drain, Elbow, "Bogen Waschtisch", 1, 6.25, 1.4, -0.103, None),
    (Drain, Tap, "Waschtisch", 1, 6.06, 1.4, 0.55, None),
    (Drain, Tap, "WC", 1, 7.25, 3.38, 0.18, None),
    // Trinkwasser kalt.
    (Water, Source, "Hausanschluss", 0, 6.45, 1.25, 1.6, None),
    (Water, Riser, "Fuß Steigstrang", 0, 6.45, 3.25, 1.6, None),
    (Water, Riser, "Steigstrang", 1, 6.45, 3.25, -0.06, None),
    (Water, Elbow, "Bogen Waschtisch", 1, 6.45, 1.3, -0.06, None),
    (Water, Tap, "Waschtisch", 1, 6.06, 1.3, 0.55, Some(250.)),
    (Water, Junction, "Abzweig WC", 1, 7.05, 3.25, -0.06, None),
    (Water, Tap, "WC", 1, 7.05, 3.38, 0.9, Some(400.)),
    (Water, Elbow, "Bogen Dusche 1", 1, 9.65, 3.25, -0.06, None),
    (Water, Elbow, "Bogen Dusche 2", 1, 9.65, 0.8, -0.06, None),
    (Water, Tap, "Dusche", 1, 9.82, 0.8, 1.1, Some(500.)),
    // Zuluft im Raum Nordwest.
    (Supply, Source, "Lüftungsgerät", 1, 0.8, 2.6, 2.45, None),
    (Supply, Junction, "Abzweig", 1, 3., 2.6, 2.45, None),
    (Supply, Elbow, "Bogen", 1, 5.2, 2.6, 2.45, None),
    (Supply, Terminal, "Auslass 1", 1, 3., 1., 2.45, Some(60.)),
    (Supply, Terminal, "Auslass 2", 1, 5.2, 1., 2.45, Some(45.)),
    // Heizung vom Flur in den Raum Südwest.
    (Heat, Source, "Heizkreisverteiler VL", 1, 2.6, 3.62, 0.6, None),
    (Heat, Elbow, "Bogen VL 1", 1, 2.6, 3.9, -0.05, None),
    (Heat, Elbow, "Bogen VL 2", 1, 1.9, 3.9, -0.05, None),
    (Heat, Elbow, "Bogen VL 3", 1, 1.9, 8.6, -0.05, None),
    (Heat, End, "Heizkörper Süd VL", 1, 1.9, 8.82, 0.15, Some(80.)),
    (Return, Source, "Heizkreisverteiler RL", 1, 2.75, 3.62, 0.6, None),
    (Return, Elbow, "Bogen RL 1", 1, 2.75, 4.05, -0.05, None),
    (Return, Elbow, "Bogen RL 2", 1, 2.1, 4.05, -0.05, None),
    (Return, Elbow, "Bogen RL 3", 1, 2.1, 8.6, -0.05, None),
    (Return, End, "Heizkörper Süd RL", 1, 2.1, 8.82, 0.15, Some(80.)),
    // Abluft im Bad. Die Luftmenge der Überströmung bleibt offen.
    (Extract, Source, "Abluftgerät", 1, 9.3, 2.6, 2.45, None),
    (Extract, Elbow, "Bogen", 1, 7., 2.6, 2.45, None),
    (Extract, Terminal, "Abluftventil", 1, 7., 1., 2.45, Some(40.)),
    (Transfer, Terminal, "Überströmung Bad", 1, 8., 3.38, 0.05, None),
];
/// Von der Zentrale zum Anschluss, mit Außenmaß in mm.
const WEGE: [(u32, u32, [f64; 2]); 38] = [
    (1, 2, [60., 40.]),
    (2, 3, [60., 40.]),
    (3, 4, [60., 40.]),
    (2, 5, [60., 40.]),
    (5, 6, [60., 40.]),
    (6, 7, [60., 40.]),
    (7, 8, [60., 40.]),
    (9, 10, [110., 110.]),
    (10, 11, [110., 110.]),
    (11, 12, [110., 110.]),
    (12, 13, [50., 50.]),
    (13, 14, [50., 50.]),
    (11, 15, [50., 50.]),
    (15, 16, [50., 50.]),
    (12, 17, [110., 110.]),
    (18, 19, [32., 32.]),
    (19, 20, [32., 32.]),
    (20, 21, [20., 20.]),
    (21, 22, [20., 20.]),
    (20, 23, [25., 25.]),
    (23, 24, [20., 20.]),
    (23, 25, [20., 20.]),
    (25, 26, [20., 20.]),
    (26, 27, [20., 20.]),
    (28, 29, [250., 150.]),
    (29, 30, [160., 100.]),
    (29, 31, [160., 100.]),
    (30, 32, [160., 100.]),
    (33, 34, [16., 16.]),
    (34, 35, [16., 16.]),
    (35, 36, [16., 16.]),
    (36, 37, [16., 16.]),
    (38, 39, [16., 16.]),
    (39, 40, [16., 16.]),
    (40, 41, [16., 16.]),
    (41, 42, [16., 16.]),
    (43, 44, [125., 125.]),
    (44, 45, [125., 125.]),
];

pub(crate) fn beispiel(d: &Doc, b: &Book) -> Result<Network, String> {
    let mut g = Network::default();
    for (s, rolle, name, ix, x, y, z, wert) in PUNKTE {
        let id = g.add(s, 1, rolle, ix, b, Pt::new(x, y), z);
        let n = g.points.get_mut(&id).ok_or("Punkt fehlt.")?;
        n.name = name.into();
        n.load = wert;
        // Dosen und Entnahmestellen hängen an ihrer Wand. Alles andere ist frei.
        if matches!(rolle, Socket | Switch | Tap) {
            n.wall = wand::Mount::nearest(n, d, b).ok();
        }
    }
    for (von, nach, mass) in WEGE {
        let id = g.connect(von, nach, b)?;
        g.links.get_mut(&id).ok_or("Strecke fehlt.")?.size = mass;
    }
    g.validate()?;
    Ok(g)
}
