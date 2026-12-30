//! Nur bestätigte Netze aus dem Modell. Jede Systemgruppe wird vollständig oder gar nicht gerechnet.
use super::*;
#[derive(Serialize, Debug)]
pub(crate) struct Segment {
    pub id: u32,
    pub parent: u32,
    pub child: u32,
    pub air: bool,
    pub size_mm: [f64; 2],
    pub length_m: f64,
    pub load: f64,
    pub design: f64,
    pub unit: String,
}
pub(crate) type Branches = BTreeMap<String, Result<Vec<Segment>, String>>;

pub(crate) fn segments(d: &Doc, b: &Book) -> Branches {
    let g = &b.network;
    entwurf(g, &g.analyze(d, b), b)
}

pub(super) fn entwurf(g:&Network, q:&Analysis, b:&Book) -> Branches {
    let mut out = Branches::new();
    for n in g.points.values().filter(|n| !matches!(n.s, Power | Drain)) {
        let v = out.entry(n.group_name()).or_insert_with(|| Ok(Vec::new()));
        if let Some(reason) = q.errors.get(&n.id).and_then(|a| a.first()) {
            *v = Err(format!("Punkt {} · {reason}", n.id));
        }
    }
    for l in g.links.values() {
        let (parent, child) = g.ends(l);
        let n = &g.points[&child];
        let Some(list) = out.get_mut(&n.group_name()) else {
            continue;
        };
        let Ok(group) = list else {
            continue;
        };
        if let Some(reason) = q.errors.get(&l.id).and_then(|a| a.first()) {
            *list = Err(format!("Strecke {} · {reason}", l.id));
            continue;
        }
        let Some(v) = q
            .sums
            .get(&child)
            .filter(|v| v.missing == 0 && v.design > 0.)
        else {
            *list = Err(format!("Strecke {} · Volumenstrom fehlt.", l.id));
            continue;
        };
        group.push(Segment {
            id: l.id,
            parent,
            child,
            air: matches!(n.s, Supply | Extract | Transfer),
            size_mm: l.size,
            length_m: g.length(l, b),
            load: v.load,
            design: v.design,
            unit: n.s.unit().into(),
        });
    }
    out
}

/// Nur im explizit aufgerufenen, synthetischen Planbeispiel.
pub(crate) fn example(b: &Book) -> Network {
    let mut g = Network::default();
    for (service, role, y, z, a, bv) in [
        (Supply, Terminal, 6., 2.55, 70., 80.),
        (Water, Tap, 1.3, 1., 350., 450.),
    ] {
        let source = g.add(service, 1, Source, 0, b, Pt::new(1.3, y), z);
        let branch = g.add(service, 1, Junction, 0, b, Pt::new(2.6, y), z);
        let l = g.add(service, 1, role, 0, b, Pt::new(4.5, y), z);
        let r = g.add(service, 1, role, 0, b, Pt::new(6.6, y + 0.65), z);
        for (id, v) in [(l, a), (r, bv)] {
            g.points.get_mut(&id).unwrap().load = Some(v);
        }
        for (x, t) in [(source, branch), (branch, l), (branch, r)] {
            g.connect(x, t, b).expect("Synthetische Verzweigung");
        }
    }
    g
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unvollstaendige_abzweigung_sperrt_nur_betroffenes_netz() {
        let d = crate::beispiel::haus();
        let mut b = Book::default();
        b.network = example(&b);
        let v = segments(&d, &b);
        assert_eq!(v["Zuluft 01"].as_ref().unwrap()[0].design, 150.);
        assert_eq!(v["Trinkwasser 01"].as_ref().unwrap()[0].design, 800.);
        b.network
            .points
            .values_mut()
            .find(|p| p.role == Tap)
            .unwrap()
            .load = None;
        let v = segments(&d, &b);
        assert!(v["Trinkwasser 01"].is_err());
        assert!(v["Zuluft 01"].is_ok());
    }
}
