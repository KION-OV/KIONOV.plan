use super::*;
use crate::kern::{self, Item, Kind, Pt};
use std::collections::BTreeSet;
#[derive(Clone, Debug)]
pub(super) struct Choice {
    pub guid: String,
    pub slot: usize,
    pub keep: bool,
}
pub(super) struct Transfer {
    pub d: Doc,
    pub links: Vec<Imported>,
    pub id: u32,
    pub local: bool,
    pub lines: Vec<String>,
}
fn axis(i: &Item) -> Pt {
    (i.b - i.a) * (1. / i.a.dist(i.b))
}
fn parallel(d: &Doc, candidate: &Item) -> bool {
    let t = axis(candidate);
    d.items
        .iter()
        .filter(|w| w.kind == Kind::Wall && w.id != candidate.id)
        .any(|w| {
            let u = w.a - candidate.a;
            let v = w.b - candidate.a;
            let lateral = |q: Pt| t.x * q.y - t.y * q.x;
            let along = |q: Pt| t.x * q.x + t.y * q.y;
            if (lateral(u) - lateral(v)).abs() > 0.0005
                || lateral(u).abs() >= (candidate.thick + w.thick) * 0.5 - 0.0001
            {
                return false;
            }
            let (a, b) = (along(u), along(v));
            a.max(b).min(candidate.a.dist(candidate.b)) - a.min(b).max(0.) > 0.0005
        })
}
fn same(a: &Item, b: &Item) -> bool {
    a.kind == b.kind
        && a.host == b.host
        && a.a.dist(b.a) < 1e-6
        && a.b.dist(b.b) < 1e-6
        && (a.sill - b.sill).abs() < 1e-6
        && (a.height - b.height).abs() < 1e-6
        && (a.thick - b.thick).abs() < 1e-6
}
fn label(i: &Item) -> String {
    let width = i.a.dist(i.b) * 1000.;
    if i.kind == Kind::Wall {
        format!(
            "{width:.0} × {:.0} × {:.0} mm",
            i.thick * 1000.,
            i.height * 1000.
        )
    } else {
        format!(
            "{width:.0} × {:.0} mm · UK {:.0}",
            i.height * 1000.,
            i.sill * 1000.
        )
    }
}
fn xy(p: V) -> Pt {
    Pt::new(p[0], -p[1])
}
fn coord(v: Pt, t: Pt) -> f64 {
    v.x * t.x + v.y * t.y
}
fn wall(o: &modell::Element) -> bool {
    matches!(
        o.class.as_str(),
        "IFCWALL" | "IFCWALLSTANDARDCASE" | "IFCWALLELEMENTEDCASE"
    )
}
fn project(e: &modell::Element, align: &Alignment) -> Result<(V, Pt, f64, f64, f64), String> {
    let block = e
        .block
        .ok_or("Kein eindeutig rechteckiger, senkrechter Extrusionskörper. Bleibt Referenz.")?;
    let pose = block.pose.mapped(align);
    let [x, y, h] = block.size;
    let (u, w, t) = if x > y {
        (pose.axes[0], x, y)
    } else {
        (pose.axes[1], y, x)
    };
    if t < 0.01 || t > 2. || w < 1.1 * t {
        return Err("Länge und Stärke sind nicht eindeutig.".into());
    }
    Ok((pose.origin, xy(u), w, t, h))
}
impl Editor {
    pub(super) fn proposed(&self, c: &Choice) -> Result<Transfer, String> {
        let (doc, book) = self.base.as_ref().ok_or("Das eigene Modell fehlt.")?;
        let model = self.models[c.slot]
            .as_ref()
            .ok_or("Eine lokale IFC-Datei laden.")?;
        let src = self.settings.sources[c.slot]
            .as_ref()
            .ok_or("Das eigene Modell ist keine externe Quelle.")?;
        if model.fingerprint != src.fingerprint
            || model.warnings.iter().any(|s| s.contains("Maßstab prüfen"))
        {
            return Err("Maßstab oder Dateistand prüfen. Die Übernahme ist gesperrt.".into());
        }
        if book.fachbauteile.kennungen().any(|g| *g == c.guid) {
            return Err("Die Wand ist bereits unter „Bauteile“ übernommen.".into()); // IFC-10
        }
        let obj = model
            .records
            .get(&c.guid)
            .filter(|o| wall(o))
            .ok_or("Eine IFC-Wand auswählen.")?;
        let [level] = obj.storeys.as_slice() else {
            return Err("Keine eindeutige Geschosszuordnung. Bleibt Referenz.".into());
        };
        let floor = model
            .records
            .get(level)
            .filter(|q| q.class == "IFCBUILDINGSTOREY")
            .ok_or("IFC-Geschoss fehlt.")?;
        let at = &src.alignment;
        let (p, u, w, t, h) = project(obj, at)?;
        let z = book
            .house
            .as_ref()
            .map_or(0., |house| house.z(house.active));
        if (p[2] - z).abs() > 0.001
            || floor
                .pose
                .is_none_or(|pose| (at.map(pose.origin)[2] - z).abs() > 0.001)
        {
            return Err(format!(
                "Höhenbezug {:.3} m passt nicht zur aktiven Ebene bei {:.3} m.",
                p[2], z
            ));
        }
        let old = self.settings.links.iter().find(|q| q.wall == c.guid);
        if old.is_some_and(|q| q.members.len() != obj.related.len() + 1 || &q.level != level) {
            return Err(
                "Anzahl der Öffnungen oder Quellgeschoss geändert. Zuordnung einzeln prüfen."
                    .into(),
            );
        }
        let mut used = doc
            .items
            .iter()
            .chain(
                book.house
                    .iter()
                    .flat_map(|house| house.levels.iter().flat_map(|l| l.plan.items.iter())),
            )
            .map(|i| i.id)
            .collect::<BTreeSet<_>>();
        let mut last = used.last().copied().unwrap_or(0);
        let mut choose = |guid: &str,
                          opening: Option<String>,
                          mut item: Item|
         -> Result<Assignment, String> {
            let mut token = String::new();
            if let Some(group) = old {
                let prev = group
                    .members
                    .iter()
                    .find(|r| r.guid == guid && r.opening == opening && r.initial.kind == item.kind)
                    .ok_or("Zuordnung der Öffnungen nicht eindeutig. Bleibt Referenz.")?;
                item.id = prev.initial.id;
                let local =
                    find(doc, item.id).filter(|v| v.kind == item.kind && v.host == item.host);
                if local.is_none() || prev.token != book.identity.part("item", item.id) {
                    return Err(
                        "Lokales Objekt fehlt, wurde ersetzt oder gehört zu einer anderen Ebene."
                            .into(),
                    );
                }
                token = prev.token.clone();
            } else {
                loop {
                    last = last.wrapping_add(1);
                    if last != 0 && used.insert(last) {
                        break;
                    }
                }
                item.id = last;
            }
            Ok(Assignment {
                guid: guid.into(),
                opening,
                initial: item,
                token,
            })
        };
        let member = choose(
            &c.guid,
            None,
            Item {
                a: xy(p) - u * (w / 2.),
                b: xy(p) + u * (w / 2.),
                thick: t,
                height: h,
                ..Default::default()
            },
        )?;
        let id = member.initial.id;
        let mut members = vec![member];
        let mut net = w * t * h;
        for hole in &obj.related {
            let cut = model
                .records
                .get(hole)
                .filter(|e| e.class == "IFCOPENINGELEMENT")
                .ok_or("Öffnungsbezug fehlt.")?;
            let [guid] = cut.related.as_slice() else {
                return Err("Keine eindeutige Tür oder Fensterfüllung. Bleibt Referenz.".into());
            };
            let fill = model.records.get(guid).ok_or("Füllung fehlt.")?;
            let kind = match fill.class.as_str() {
                "IFCDOOR" | "IFCDOORSTANDARDCASE" => Kind::Door,
                "IFCWINDOW" | "IFCWINDOWSTANDARDCASE" => Kind::Window,
                _ => return Err("Nur Fenster und Türen sind als Füllung unterstützt.".into()),
            };
            let (q, v, len, depth, height) = project(cut, at)?;
            let n = Pt::new(-u.y, u.x);
            if coord(u, v).abs() < 1. - 1e-7
                || depth < t - 0.0001
                || coord(xy(q) - xy(p), n).abs() > (depth - t) / 2. + 0.0001
            {
                return Err(
                    "Der Durchbruch liegt nicht gerade und vollständig in der Wand.".into(),
                );
            }
            let center = xy(p) + u * coord(xy(q) - xy(p), u);
            let mut low = [f64::INFINITY; 3];
            let mut high = [f64::NEG_INFINITY; 3];
            for &point in fill.tri.iter().flatten() {
                let point = at.map(point);
                let delta = xy(point) - center;
                let loc = [coord(delta, u), coord(delta, n), point[2] - q[2]];
                for j in 0..3 {
                    low[j] = low[j].min(loc[j]);
                    high[j] = high[j].max(loc[j]);
                }
            }
            if fill.tri.is_empty()
                || (low[0] + len / 2.).abs() > 0.002
                || (high[0] - len / 2.).abs() > 0.002
                || low[2].abs() > 0.002
                || (high[2] - height).abs() > 0.002
                || high[1] < -t / 2.
                || low[1] > t / 2.
            {
                return Err("Füllung und Öffnung stimmen geometrisch nicht überein.".into());
            }
            let sill = q[2] - p[2];
            let item = Item {
                kind,
                a: center - u * (len / 2.),
                b: center + u * (len / 2.),
                sill: if sill.abs() < 1e-6 { 0. } else { sill },
                height,
                thick: t,
                host: id,
                ..Default::default()
            };
            members.push(choose(guid, Some(hole.clone()), item)?);
            net -= len * height * t;
        }
        if obj.tri.is_empty() || (obj.volume - net).abs() > 0.0002 * net.max(1.) {
            return Err(
                "Das Netz bestätigt die rekonstruierte Wand nicht. Bleibt Referenz.".into(),
            );
        }
        let mut d = doc.clone();
        let mut lines = vec![format!(
            "{} → {}   ·   {} Öffnungen",
            floor.name,
            book.level_name(book.index()),
            obj.related.len()
        )];
        let mut local = false;
        for m in &members {
            let item = &m.initial;
            lines.push(format!("{}   ·   Quelle {}", name(item.kind), label(item)));
            if let Some(current) = d.items.iter_mut().find(|i| i.id == item.id) {
                if !same(current, item) {
                    lines.push(format!(
                        "Lokal   {}   ·   Δ Lage {:.1} mm",
                        label(current),
                        current.a.dist(item.a) * 1000.
                    ));
                    local = true;
                }
                if !c.keep {
                    *current = item.clone();
                }
            } else {
                if c.keep {
                    return Err("Noch keine lokale Zuordnung vorhanden.".into());
                }
                d.items.push(item.clone());
            }
        }
        if !c.keep {
            if parallel(doc, &members[0].initial) {
                return Err("Eine parallele Bestandswand liegt bereits an dieser Stelle.".into());
            }
            kern::validate(&d)?;
            for o in d.items.iter().filter(|i| i.kind.is_opening()) {
                if let Err(why) = crate::serie::check_one(&d, book, o) {
                    if o.host == id
                        || !find(doc, o.id).is_some_and(|i| {
                            crate::serie::check_one(doc, book, i).is_err_and(|old| old == why)
                        })
                    {
                        return Err(why);
                    }
                }
            }
            if let Some(h) = &book.house {
                h.check(&d)?
            }
            let proposal = d.clone();
            crate::bindungen::check_active(doc, book, &mut d)?;
            if d != proposal {
                return Err(
                    "Bestehende Maßbindungen erfordern weitere Änderungen. Zuerst diese prüfen."
                        .into(),
                );
            }
        }
        let mut links = self.settings.links.clone();
        links.retain(|q| q.wall != c.guid);
        links.push(Imported {
            wall: c.guid.clone(),
            level: level.clone(),
            slot: c.slot,
            fingerprint: model.fingerprint.clone(),
            keep: c.keep,
            members,
        });
        Ok(Transfer {
            d,
            links,
            id,
            local,
            lines,
        })
    }
    pub(super) fn transfer_ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (slot, title) in [(0, "Quelle A"), (1, "Quelle B")] {
                if ui.selectable_value(&mut self.slot, slot, title).changed() {
                    self.transfer = None;
                }
            }
        });
        if self.settings.sources[self.slot].is_none() || self.models[self.slot].is_none() {
            ui.label(txt("Eine externe IFC-Quelle unter Verorten laden."));
            return;
        }
        let model = self.models[self.slot].as_ref().unwrap();
        if model.records.get(&self.selection).is_none_or(|o| !wall(o)) {
            self.selection = model
                .records
                .iter()
                .find(|(_, o)| wall(o))
                .map_or_else(String::new, |(key, _)| key.clone());
        }
        let title = model
            .records
            .get(&self.selection)
            .map_or("Wand wählen", |e| e.name.as_str());
        ComboBox::from_id_salt("Wandwahl")
            .selected_text(title)
            .width(ui.available_width() - 5.)
            .show_ui(ui, |ui| {
                for (guid, obj) in model.records.iter().filter(|(_, o)| wall(o)) {
                    if ui
                        .selectable_value(&mut self.selection, guid.clone(), &obj.name)
                        .changed()
                    {
                        self.transfer = None;
                    }
                }
            });
        ui.label(
            RichText::new(&self.selection)
                .monospace()
                .size(12.)
                .color(SUB),
        );
        let choice = Choice {
            guid: self.selection.clone(),
            slot: self.slot,
            keep: false,
        };
        let known = self
            .settings
            .links
            .iter()
            .find(|q| q.wall == self.selection);
        if let Some(link) = known {
            ui.label(
                bold(
                    format!(
                        "Lokale Wand #{}{}",
                        link.members[0].initial.id,
                        if link.keep { " · Ausnahme" } else { "" }
                    ),
                    12.5,
                )
                .color(TEAL),
            );
            if !self.demo
                && ui
                    .small_button("Zuordnung lösen, Bauteile behalten")
                    .clicked()
            {
                self.settings.links.retain(|q| q.wall != self.selection);
                self.transfer = None;
                return;
            }
        }
        match self.proposed(&choice) {
            Ok(v) => {
                for line in v.lines {
                    ui.label(txt(line));
                }
                if known.is_some() && !v.local {
                    ui.label(bold("Bereits übernommen · keine Duplikate", 13.).color(TEAL));
                    return;
                }
                if self.demo {
                    ui.label(txt("Beispiel bleibt im Vergleich. Für Änderungen am Projekt eine lokale Datei wählen."));
                    return;
                }
                if ui
                    .button(if v.local {
                        "Durch Quelle ersetzen …"
                    } else {
                        "Wand mit Öffnungen vormerken"
                    })
                    .clicked()
                {
                    self.transfer = Some(choice.clone());
                }
                if v.local && ui.button("Lokale Variante behalten …").clicked() {
                    self.transfer = Some(Choice {
                        keep: true,
                        ..choice
                    });
                }
            }
            Err(why) => {
                ui.label(txt(why).color(RED));
            }
        }
        if self.transfer.is_some() && ui.button("Vormerkung entfernen").clicked() {
            self.transfer = None;
        }
    }
}
