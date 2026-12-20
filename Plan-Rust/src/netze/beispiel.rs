use super::*;
impl Network {
    /// Eigens erzeugte Übungswerte. Keine Geräteauslegung und keine
    /// Bemessung. Die Verbindung zu den Plansymbolen ist absichtlich echt.
    pub(crate) fn residence(d: &Doc, b: &Book) -> Result<Self, String> {
        let mut g = Self::default();
        g.migrate(d, b);
        let height = 2.28;
        for (service, group, x) in [
            (Power, 1, 6.12),
            (Supply, 1, 6.46),
            (Extract, 1, 6.85),
            (Heat, 2, 7.16),
            (Return, 2, 7.28),
            (Water, 3, 7.4),
            (Drain, 3, 7.64),
        ] {
            let from = g.add(
                service,
                group,
                Source,
                0,
                b,
                Pt::new(x, 2.50),
                if service == Drain { 0.1 } else { 1.6 },
            );
            g.points.get_mut(&from).unwrap().name = match service {
                Power => "Unterverteilung UG",
                Supply => "Lüftungsgerät · Zuluft",
                Extract => "Lüftungsgerät · Abluft",
                Heat => "Verteiler · Vorlauf",
                Return => "Verteiler · Rücklauf",
                Water => "Hausanschluss",
                _ => "Sammelanschluss",
            }
            .to_owned();
            let mut last = from;
            for ix in 0..3 {
                let z = if service == Drain {
                    0.24
                } else if matches!(service, Heat | Return | Water) {
                    0.30
                } else {
                    height
                };
                let branch = g.add(service, group, Riser, ix, b, Pt::new(x, 1.58), z);
                g.connect(last, branch, b)?;
                last = branch;
                let terminals: Vec<_> = g
                    .points
                    .iter()
                    .filter(|(_, n)| n.ix == ix && n.s == service && n.anchor.is_some())
                    .map(|(&id, _)| id)
                    .collect();
                for id in terminals {
                    let end = g.points.get_mut(&id).unwrap();
                    end.z = height;
                    if service == Supply {
                        end.target = end.load;
                    }
                    g.connect(branch, id, b)?;
                }
                let taps: &[(f64, f64, Role, f64, f64)] = match service {
                    Heat | Return => &[(2.92, 1.02, End, 0.12, 66.), (2.84, 7.17, End, 0.12, 54.)],
                    Extract => &[(6.29, 1.96, Terminal, 2.28, 70.)],
                    Water | Drain => &[(7.48, 0.72, Tap, 0.56, 180.)],
                    _ => &[],
                };
                for &(px, py, role, z, load) in taps {
                    let y = py
                        + if service == Return {
                            0.13
                        } else if service == Drain {
                            0.16
                        } else {
                            0.
                        };
                    let tap = g.add(service, group, role, ix, b, Pt::new(px, y), z);
                    let n = g.points.get_mut(&tap).unwrap();
                    n.load = Some(load);
                    if service == Extract {
                        n.target = Some(load);
                    }
                    g.connect(branch, tap, b)?;
                }
                if ix == 1 && matches!(service, Heat | Return) {
                    let end = g.add(
                        service,
                        group,
                        End,
                        ix,
                        b,
                        Pt::new(15.15, if service == Heat { 6.5 } else { 6.63 }),
                        0.12,
                    );
                    g.points.get_mut(&end).unwrap().load = Some(58.);
                    g.connect(branch, end, b)?;
                }
                if ix == 1 && service == Extract {
                    let end = g.add(service, group, Terminal, ix, b, Pt::new(13.45, 3.8), height);
                    let n = g.points.get_mut(&end).unwrap();
                    n.load = Some(25.);
                    n.target = Some(25.);
                    g.connect(branch, end, b)?;
                }
            }
        }
        g.validate()?;
        Ok(g)
    }
}

impl Editor {
    pub(super) fn sample(&mut self, b: &Book) {
        if !self.draft.points.is_empty() {
            self.info = "Das Beispiel benötigt einen leeren Netzentwurf.".into();
            return;
        }
        let up = usize::from(b.house.as_ref().is_some_and(|h| h.levels.len() > 1));
        let g = &mut self.draft;
        let mut node = |r, ix, x, y, z| g.add(Power, 1, r, ix, b, Pt::new(x, y), z);
        let source = node(Source, 0, 1.3, 4., 1.4);
        let first = node(Junction, 0, 3.8, 4., 2.4);
        let lamp = node(Light, 0, 3.8, 1.7, 2.4);
        let rise = node(Riser, 0, 6.6, 4., 2.4);
        let high = node(Riser, up, 6.6, 4., if up == 1 { 2.4 } else { 2.8 });
        let second = node(Junction, up, 8.6, 4., 2.4);
        let outlet = node(Socket, up, 8.6, 6.4, 0.35);
        let open = node(Open, up, 10.8, 4., 2.4);
        for (a, t) in [
            (source, first),
            (first, lamp),
            (first, rise),
            (rise, high),
            (high, second),
            (second, outlet),
            (second, open),
        ] {
            g.connect(a, t, b).unwrap();
        }
        g.points.get_mut(&lamp).unwrap().load = Some(24.);
        let o = g.points.get_mut(&outlet).unwrap();
        o.load = Some(600.);
        o.factor = 0.5;
        let air = g.add(Supply, 2, Source, 0, b, Pt::new(1.6, 6.), 2.5);
        let branch = g.add(Supply, 2, Junction, 0, b, Pt::new(5.5, 6.), 2.5);
        let a = g.add(Supply, 2, Terminal, 0, b, Pt::new(8.3, 6.), 2.5);
        let t = g.add(Supply, 2, Terminal, 0, b, Pt::new(10.6, 3.2), 2.5);
        for (id, v) in [(a, 35.), (t, 40.)] {
            let end = g.points.get_mut(&id).unwrap();
            end.load = Some(v);
            end.target = Some(40.);
        }
        for (a, t) in [(air, branch), (branch, a), (branch, t)] {
            g.connect(a, t, b).unwrap();
        }
        self.select(source);
        self.view = 1;
        self.drawing = false;
        self.info="Übung · Zwei Abzweige, eine Steigzone und ein offenes Ende. Das Schema zeigt den Weg bis zum Anschluss.".into();
    }
}
impl Plan {
    pub fn sample_network(&mut self) {
        self.sample_workshop();
        self.open_network();
        self.network.sample(&self.book);
    }
    pub fn sample_network_output(&self) -> ausgabe::Files {
        let d = &self.network.draft;
        let mut b = self.book.clone();
        b.network = d.clone();
        let mut files = ausgabe::package(&self.doc, &b).unwrap();
        files.push((
            "Modell.json".into(),
            crate::detail::encode(&self.doc, &b).into_bytes(),
        ));
        files
    }
}
