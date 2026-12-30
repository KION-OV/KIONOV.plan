use super::*;
pub(super) fn csv_text(s: &str) -> String {
    let prefix = if s.trim_start().starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{prefix}{}\"", s.replace('"', "\"\""))
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
#[test]
fn air_transfer_debits_source_and_credits_destination_once() {
    let c = Context::default();
    let mut p = Plan::new(&c);
    p.sample_workshop();
    let mut g = Network::default();
    let b = &p.book;
    let inlet = g.add(Supply, 2, Source, 0, b, Pt::new(1.0, 1.0), 2.5);
    let split = g.add(Supply, 2, Junction, 0, b, Pt::new(1.2, 1.5), 2.5);
    g.connect(inlet, split, b).unwrap();
    let mut last = 0;
    for (x, v) in [(2., 35.), (4., 40.)] {
        last = g.add(Supply, 2, Terminal, 0, b, Pt::new(x, 2.), 2.5);
        g.connect(split, last, b).unwrap();
        g.points.get_mut(&last).unwrap().load = Some(v);
    }
    let a = g.add(Transfer, 3, Source, 0, b, Pt::new(4.5, 2.), 2.);
    let t = g.add(Transfer, 3, Terminal, 0, b, Pt::new(6.6, 2.), 2.);
    g.connect(a, t, b).unwrap();
    g.points.get_mut(&t).unwrap().load = Some(19.);
    let q = g.analyze(&p.doc, b);
    let rows = g.room_balance(&q, b);
    let s = rows
        .iter()
        .find(|(k, _)| k.contains("Arbeitszimmer"))
        .unwrap()
        .1;
    assert_eq!(s[0] - s[3], 56.);
    assert_eq!(
        rows.iter().find(|(k, _)| k.contains("Bad")).unwrap().1[2],
        19.
    );
    g.points.get_mut(&last).unwrap().load = Some(44.);
    let q = g.analyze(&p.doc, b);
    assert_eq!((q.sums[&inlet].load, q.sums[&split].load), (79., 79.));
}
fn number(v: f64) -> String {
    format!("{v:.4}").replace('.', ",")
}
impl Analysis {
    pub(super) fn status(&self, id: Id) -> String {
        self.errors
            .get(&id)
            .map_or_else(|| "Entwurf".into(), |v| v.join(" "))
    }
    pub(super) fn order(&self, net: &Network) -> Vec<(Id, usize)> {
        let mut rows = Vec::new();
        let mut seen = BTreeSet::new();
        for id in self.roots.iter().chain(net.points.keys()) {
            let mut work = vec![(*id, 0)];
            while let Some((id, level)) = work.pop() {
                if !seen.insert(id) {
                    continue;
                }
                rows.push((id, level));
                if let Some(children) = self.children.get(&id) {
                    work.extend(children.iter().rev().map(|&v| (v, level + 1)))
                }
            }
        }
        rows
    }
}
impl Network {
    // Zu, Ab, Überstrom ein/aus, fehlende Eingaben, Ziel Zu/Ab, fehlende Zielwerte.
    fn room_balance(&self, q: &Analysis, b: &Book) -> BTreeMap<String, [f64; 8]> {
        let mut balances = BTreeMap::<String, [f64; 8]>::new();
        let label = |n: &Node| {
            format!(
                "{} · {}",
                b.level_name(n.ix),
                q.rooms.get(&n.id).map_or("offen", String::as_str)
            )
        };
        for n in self
            .points
            .values()
            .filter(|n| n.role == Terminal && matches!(n.s, Supply | Extract | Transfer))
        {
            let dest = label(n);
            let row = balances.entry(dest.clone()).or_default();
            if n.s != Transfer {
                let pos = usize::from(n.s == Extract);
                if let Some(v) = n.load {
                    row[pos] += v
                } else {
                    row[4] += 1.;
                }
                if let Some(t) = n.target {
                    row[pos + 5] += t
                } else {
                    row[7] += 1.;
                }
                continue;
            }
            // Überströmen gehört mit unterschiedlichen Vorzeichen zu zwei Räumen.
            let mut k = n.id;
            let mut seen = BTreeSet::new();
            while let Some(&j) = q.parent.get(&k) {
                if !seen.insert(k) {
                    break;
                }
                k = j;
            }
            let origin = &self.points[&k];
            let source = label(origin);
            if origin.role != Source
                || !q.rooms.contains_key(&n.id)
                || !q.rooms.contains_key(&k)
                || source == dest
            {
                row[4] += 1.;
                continue;
            }
            if let Some(v) = n.load {
                row[2] += v;
                balances.entry(source).or_default()[3] += v;
            } else {
                row[4] += 1.;
                balances.entry(source).or_default()[4] += 1.;
            }
        }
        balances
    }
    fn air_csv(&self, q: &Analysis, b: &Book) -> String {
        let mut csv=String::from("\u{feff}Raum;Zuluft;Abluft;Über_ein;Über_aus;Saldo;Eingaben_offen;Soll_Zu;Soll_Ab;Ziele_offen;Einheit\r\n");
        for (room, v) in self.room_balance(q, b) {
            let mut fields = vec![csv_text(&room)];
            for x in &v[..4] {
                fields.push(number(*x));
            }
            fields.push(if v[4] == 0. {
                number(v[0] - v[1] + v[2] - v[3])
            } else {
                "offen".into()
            });
            for x in &v[4..] {
                fields.push(number(*x));
            }
            fields.push("m³/h".into());
            csv.push_str(&fields.join(";"));
            csv.push_str("\r\n");
        }
        csv
    }
    pub(super) fn files(&self, q: &Analysis, b: &Book) -> ausgabe::Files {
        let mut nodes=String::from("\u{feff}Strang;Nr.;Bezeichnung;Typ;Ebene;Raum;X_m;Y_m;Montage_m;Projektkote_m;Wert;Einheit;Ziel;Faktor;Strangsumme;Projektiert;Unbekannt;Vorgänger;Status;Quelle\r\n");
        let mut links=String::from("\u{feff}Strang;Strecke;Von;Nach;Breite_mm;Höhe_mm;Länge_3D_m;Höhe_von_m;Höhe_nach_m;Gefälle_Prozent;Last;Einheit;Unbekannt;Status\r\n");
        let order = q.order(self);
        let mut diagram = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1250" height="{}"><rect width="100%" height="100%" fill="white"/><g font-family="sans-serif" font-size="14" fill="#112033"><text x="34" y="34" font-weight="bold">KIONOV  /  Netzschema   ·   Entwurf   ·   {} ungeklärte Positionen</text><text x="34" y="60">Anschlüsse ab Zentrale    /    Zähler und Schutzorgane sind nicht dimensioniert</text>"##,
            100 + order.len() * 36,
            q.errors.len()
        );
        let mut pos = BTreeMap::new();
        for (i, (id, level)) in order.into_iter().enumerate() {
            let n = &self.points[&id];
            let sum = q.sums.get(&id);
            let room = q.rooms.get(&id).cloned().unwrap_or_default();
            let x = 40 + level.min(15) * 25;
            let y = 98 + i * 36;
            if let Some((px, py)) = q.parent.get(&id).and_then(|k| pos.get(k)) {
                let _ = write!(
                    diagram,
                    r##"<path d="M {px} {py} V {y} H {x}" stroke="#8195a3" fill="none"/>"##
                );
            }
            pos.insert(id, (x, y));
            let color = if q.errors.contains_key(&id) {
                "#ae3622"
            } else {
                "#007489"
            };
            let _ = write!(
                diagram,
                r#"<circle cx="{x}" cy="{y}" r="5" fill="{color}"/><text x="{}" y="{}">{} · {} · {} · {} · {}</text><text x="935" y="{}" fill="{color}">{}</text>"#,
                x + 13,
                y + 4,
                n.group_name(),
                id,
                esc(&n.name),
                esc(&b.level_name(n.ix)),
                esc(&room),
                y + 4,
                if q.errors.contains_key(&id) {
                    "Prüfen".into()
                } else {
                    sum.map_or("offen".into(), |s| s.label(n.s.unit()))
                }
            );
            let fields = [
                n.group_name(),
                id.to_string(),
                csv_text(&n.name),
                n.role.label().into(),
                csv_text(&b.level_name(n.ix)),
                csv_text(&room),
                number(n.p.x),
                number(n.p.y),
                number(n.z),
                if n.level_ok(b) {
                    number(n.height(b))
                } else {
                    String::new()
                },
                n.load.map(number).unwrap_or_default(),
                n.s.unit().into(),
                n.target.map(number).unwrap_or_default(),
                number(n.factor),
                sum.map(|s| number(s.load)).unwrap_or_default(),
                sum.map(|s| number(s.design)).unwrap_or_default(),
                sum.map(|s| s.missing.to_string()).unwrap_or_default(),
                q.parent
                    .get(&id)
                    .map(ToString::to_string)
                    .unwrap_or_default(),
                csv_text(&q.status(id)),
                n.anchor
                    .as_ref()
                    .map(|(i, _)| i.to_string())
                    .unwrap_or_default(),
            ];
            nodes.push_str(&fields.join(";"));
            nodes.push_str("\r\n");
        }
        diagram.push_str("</g></svg>");
        for l in self.links.values() {
            let (a, t) = (&self.points[&l.a], &self.points[&l.b]);
            let (za, zt) = (a.height(b), t.height(b));
            let h = a.p.dist(t.p);
            let ok = a.level_ok(b) && t.level_ok(b);
            let sum = q.sums.get(&self.ends(l).1);
            let values = [
                a.group_name(),
                l.id.to_string(),
                a.id.to_string(),
                t.id.to_string(),
                number(l.size[0]),
                number(l.size[1]),
                if ok {
                    number(self.length(l, b))
                } else {
                    String::new()
                },
                if ok { number(za) } else { String::new() },
                if ok { number(zt) } else { String::new() },
                if ok && h > 1e-6 {
                    number(100. * (za - zt) / h)
                } else {
                    String::new()
                },
                sum.map(|s| number(s.load)).unwrap_or_default(),
                a.s.unit().into(),
                sum.map(|s| s.missing.to_string()).unwrap_or_default(),
                csv_text(&q.status(l.id)),
            ];
            links.push_str(&values.join(";"));
            links.push_str("\r\n");
        }
        let mut files: ausgabe::Files = vec![("Raumluft.csv".into(),self.air_csv(q,b).into_bytes()),("Anschluesse.csv".into(),nodes.into_bytes()),("Strecken.csv".into(),links.into_bytes()),("Schema.svg".into(),diagram.into_bytes()),("Status.txt".into(),format!("Entwurf mit {} Prüfpositionen. Die Werte der Verbraucher sind Eingaben. Projektiert = Summe der mit ihrem jeweiligen Faktor multiplizierten Anschlusswerte. Fehlende Werte bleiben offen. Netzwege verlaufen als direkte 3D-Strecken zwischen eingezeichneten Knoten. Querschnitte sind Entwurfsangaben. Keine technische Auslegung oder Freigabe.\n{}",q.errors.len(),q.errors.iter().map(|(id,v)|format!("{id} · {}",v.join(" "))).collect::<Vec<_>>().join("\n")).into_bytes())];
        if !self.betrieb.leer() {
            if !self.betrieb.regeln_leer() {
                files.push(("Datenpunkte.csv".into(),self.datenpunkte_csv(q,b).into_bytes()));
            }
            files.extend(self.betrieb_csv(q,b));
        }
        files
    }
}
impl Editor {
    pub(super) fn schema(&mut self, ui: &mut Ui, q: &Analysis, h: f32, b: &Book) {
        let mut picked = None;
        let by_room = self.draft.room_balance(q, b);
        ScrollArea::both()
            .id_salt("network.tree")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(bold("Netzschema nach Strang", 16.));
                ui.label(txt(
                    "Wähle eine Zeile für den zugehörigen Punkt im Grundriss.",
                ));
                for (id, depth) in q.order(&self.draft) {
                    let n = &self.draft.points[&id];
                    let sum = q.sums.get(&id);
                    ui.horizontal(|ui| {
                        ui.add_space(depth.min(12) as f32 * 14.);
                        let caption = format!("{}  ·  {}  ·  {}", n.group_name(), id, n.name);
                        if ui
                            .selectable_label(
                                self.selected == Some(id),
                                txt(caption).color(if q.errors.contains_key(&id) {
                                    RED
                                } else {
                                    n.s.color()
                                }),
                            )
                            .clicked()
                        {
                            picked = Some(id);
                        }
                        if let Some(v) = sum {
                            ui.label(bold(v.label(n.s.unit()), 13.));
                            if n.s == Power {
                                ui.label(txt(format!("proj. {:.1} W", v.design)));
                            }
                        }
                        if let Some(room) = q.rooms.get(&id) {
                            ui.label(txt(room));
                        }
                    });
                }
                if !by_room.is_empty() {
                    ui.separator();
                    ui.label(bold("Raumbilanz · m³/h", 16.));
                    for (room, v) in by_room {
                        ui.label(txt(format!(
                            "{room}   ·   Zu {:.1}   Ab {:.1}   Über +{:.1} / −{:.1}   ·   Saldo {}   ·   Ziele Zu {:.1}   Ab {:.1} ({} offen)",
                            v[0], v[1], v[2], v[3],if v[4]==0.{format!("{:+.1}",v[0]-v[1]+v[2]-v[3])}else{"offen".into()},v[5],v[6],v[7]
                        )));
                    }
                }
                ui.separator();
                ui.label(bold("Teilstränge", 16.));
                for l in self.draft.links.values() {
                    let qty = q
                        .sums
                        .get(&self.draft.ends(l).1)
                        .map_or("offen".into(), |s| {
                            s.label(self.draft.points[&l.a].s.unit())
                        });
                    if ui
                        .selectable_label(
                            self.selected == Some(l.id),
                            txt(format!(
                                "{}    {} → {}    {} × {} mm    ·    {qty}",
                                l.id, l.a, l.b, l.size[0], l.size[1]
                            )),
                        )
                        .clicked()
                    {
                        picked = Some(l.id);
                    }
                }
            });
        if let Some(id) = picked {
            self.select(id);
            self.view = 0;
        }
    }
}
