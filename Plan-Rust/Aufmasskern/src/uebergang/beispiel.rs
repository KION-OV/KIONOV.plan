//! Synthetischer Gebäuderundgang. Das Projekt kennt nur die Marken außen.
//! Die übrigen Marken sind ausschließlich über benachbarte Aufnahmen verbunden.
use super::*;
pub fn locations() -> [Placement; 4] {
    let origin = Placement {
        pose: Rigid::default(),
        scale: 1.,
        fit_mm: 0.,
        via: None,
        steps: 0,
    };
    [
        origin,
        Placement {
            scale: 0.36,
            steps: 1,
            via: Some(0),
            pose: Rigid {
                offset: [8.4, -5.7, 1.52],
                rotation: [[0.8, 0., 0.6], [-0.6, 0., 0.8], [0., -1., 0.]],
            },
            ..origin
        },
        Placement {
            steps: 2,
            via: Some(1),
            pose: Rigid {
                offset: [5.6, 2.1, 1.65],
                rotation: [[0., -1., 0.], [1., 0., 0.], [0., 0., 1.]],
            },
            ..origin
        },
        Placement {
            steps: 3,
            via: Some(2),
            pose: Rigid {
                offset: [4.1, 4.2, -1.7],
                rotation: [[0.6, -0.8, 0.], [0.8, 0.6, 0.], [0., 0., 1.]],
            },
            ..origin
        },
    ]
}
pub fn tour() -> Vec<Station> {
    let poses = locations();
    let mut list: Vec<_> = [
        "Projektachsen",
        "Fassade · Bildserie",
        "Treppenhaus",
        "Keller",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, name)| Station {
        label: name.into(),
        relative: i == 1,
        ties: vec![],
    })
    .collect();
    for (n, (id, known)) in [
        (
            "F",
            [
                [0., 0., 0.],
                [12., 0., 0.],
                [10., 0., 3.],
                [1., 0., 2.8],
                [7., 0., 1.1],
                [4., 0., 2.3],
            ],
        ),
        (
            "T",
            [
                [4., 0., 0.],
                [6., 0., 0.],
                [6., 0., 2.3],
                [4., 0., 2.3],
                [5., 0.3, 1.1],
                [4.2, 0.25, 2.1],
            ],
        ),
        (
            "K",
            [
                [3.6, 3.8, -2.88],
                [5.3, 3.8, -2.88],
                [5.3, 3.8, -0.68],
                [3.6, 3.8, -0.68],
                [4.7, 4., -1.6],
                [3.8, 4., -2.1],
            ],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        for (k, p) in known.into_iter().enumerate() {
            let role = if k < 4 { Role::Anchor } else { Role::Check };
            for j in [n, n + 1] {
                let mut point = p;
                if j == n + 1 && k == 4 {
                    point[0] += 0.003 * (n + 1) as f64;
                    point[2] -= 0.004;
                }
                if j == n + 1 && k == 5 {
                    point[1] += 0.002 * (n + 1) as f64
                }
                list[j].ties.push(Tie {
                    code: format!("{id}{:02}", k + 1),
                    role,
                    at: poses[j].local(point),
                    point: None,
                });
            }
        }
    }
    list[3].ties.push(Tie {
        code: "K07".into(),
        role: Role::Anchor,
        at: poses[3].local([1.5, 6.8, -2.88]),
        point: None,
    });
    list
}
