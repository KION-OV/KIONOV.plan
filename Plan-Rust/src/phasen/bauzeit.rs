use super::{
    staende::{Role, Snapshot, R},
    *,
};
use crate::baukoerper::gruendung::{Base, Footing, Form, Set, Tie};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Period {
    pub(super) first: u32,
    days: [u32; 3],
    door: u32,
    window: u32,
}
fn item(d: &Doc, id: u32, k: Kind) -> R<&Item> {
    d.items
        .iter()
        .find(|i| i.id == id && i.kind == k)
        .ok_or_else(|| format!("{} {id} im aktiven Geschoss prüfen.", name(k)))
}
impl Period {
    pub(super) fn note_for(&self, l: u32, r: u32) -> Option<String> {
        (l==self.first+2 && r==self.first+3).then(||format!("Ende des Provisoriums · Tür {} wiederhergestellt. Rot zeigt die Rückkehr gegenüber dem Zwischenstand.",self.door))
    }
    pub fn check(&self, a: &Register) -> R<()> {
        let [s, t, e] = self.days;
        if s == 0 || s >= t || t >= e || self.first == 0 || self.first as usize + 3 > a.states.len()
        {
            return Err("Baufolge und Tage prüfen.".into());
        }
        let mut docs = vec![];
        for i in 0..4 {
            docs.push(a.state(self.first + i)?.model()?.0)
        }
        let door = item(&docs[0], self.door, Kind::Door)?;
        let win = |n: usize| item(&docs[n], self.window, Kind::Window);
        if item(&docs[3], self.door, Kind::Door)? != door
            || docs[1..3]
                .iter()
                .any(|d| d.items.iter().any(|v| v.id == self.door))
            || win(0)? != win(1)?
            || win(1)? == win(2)?
            || win(2)? != win(3)?
        {
            return Err(
                "Türverschluss oder Fenstertausch widerspricht den gespeicherten Ständen.".into(),
            );
        }
        Ok(())
    }
    pub(super) fn labels(&self) -> [String; 4] {
        [
            format!("Vor Tag {} · Ausgangslage", self.days[0]),
            format!(
                "Tag {} · Tür {} provisorisch geschlossen",
                self.days[0], self.door
            ),
            format!(
                "Tag {} · Fenster {} ersetzt, Tür geschlossen",
                self.days[1], self.window
            ),
            format!("Tag {} · Tür {} wieder offen", self.days[2], self.door),
        ]
    }
    fn for_day(&self, day: u32) -> u32 {
        self.first + self.days.partition_point(|&v| v <= day) as u32
    }
}
pub(super) fn schedule(a: &Register) -> String {
    let mut csv = String::from("Bautag;Revision;Vorgang;Tür;Fenster\r\n");
    for p in &a.periods {
        for (i, s) in p.labels().iter().enumerate() {
            let _ = writeln!(
                csv,
                "{};R{};{};{};{}",
                if i == 0 { p.days[0] - 1 } else { p.days[i - 1] },
                p.first + i as u32,
                crate::kosten::quote(s),
                p.door,
                p.window
            );
        }
    }
    csv
}
#[derive(Clone, PartialEq)]
pub(super) struct Input {
    foundation: bool,
    width: f64,
    depth: f64,
    gap: f64,
    door: u32,
    window: u32,
    new_width: f64,
    days: [u32; 3],
}
impl Default for Input {
    fn default() -> Self {
        Self {
            foundation: true,
            width: 0.6,
            depth: 2.9,
            gap: 0.2,
            door: 11,
            window: 16,
            new_width: 1.25,
            days: [1, 3, 6],
        }
    }
}
fn found(d: &Doc, b: &mut Book, i: &Input) -> R<String> {
    let mut slabs = b.volumes.bodies.iter().filter(|v| {
        v.label == "Anbau · Bodenplatte"
            && v.ix(b) == Some(b.index())
            && v.kind == crate::baukoerper::Kind::Slab
    });
    let slab = slabs
        .next()
        .ok_or("Im EG zuerst den Ostanbau mit Bodenplatte erstellen.")?;
    let base = Base::body(&slab.id);
    if b.volumes.footings.is_base(&base) {
        return Err(
            "Bodenplatte ist bereits gegründet. Unter Gründung die Streifen bearbeiten.".into(),
        );
    }
    if slabs.next().is_some() || !slab.cuts.is_empty() {
        return Err("Platte nicht eindeutig, bereits gegründet oder mit Aussparungen.".into());
    }
    let [a, c, f, e] = slab.ring[..] else {
        return Err("Rechteckige Anbauplatte erforderlich.".into());
    };
    if a.y != c.y || c.x != f.x || e.y != f.y || e.x != a.x || c.x <= a.x || e.y <= a.y {
        return Err("Ausrichtung des Ostanbaus prüfen.".into());
    }
    let top = slab.z(b) - slab.depth;
    let w = i.width;
    let t = w / 2.;
    let host = d
        .items
        .iter()
        .find(|v| {
            v.kind == Kind::Wall && v.a.x == a.x && v.b.x == a.x && v.a.y <= a.y && v.b.y >= e.y
        })
        .ok_or("Bestandsanschluss fehlt.")?;
    if !(0.1..=2.).contains(&w)
        || !(0.1..=12.).contains(&i.depth)
        || !(host.thick / 2.0..=1.5).contains(&i.gap)
        || e.y - a.y <= w + 0.1
        || c.x - a.x <= i.gap + t + 0.1
    {
        return Err("Breite, Höhe und Abstand ab Bestandsachse prüfen.".into());
    }
    let mut feet = vec![];
    for (n, (u, v, start, end)) in [(a, c, i.gap, -t), (c, f, t, t), (f, e, -t, i.gap)]
        .into_iter()
        .enumerate()
    {
        let wall = d
            .items
            .iter()
            .find(|wall| wall.kind == Kind::Wall && wall.a.dist(u) < 1e-6 && wall.b.dist(v) < 1e-6)
            .ok_or("Plattenkante stimmt nicht mit der Wand überein.")?;
        if w < wall.thick {
            return Err("Streifen schmaler als die zugeordnete Wand.".into());
        }
        let mut foot = Footing::new(
            base.clone(),
            Form::Strip,
            u,
            v,
            format!("Anbau F{} · W{}", n + 1, wall.id),
        );
        let mut tie = Tie::new(b, wall.id);
        tie.start = start;
        tie.end = end;
        foot.width = w;
        foot.depth = i.depth;
        foot.tie = Some(tie);
        feet.push(foot);
    }
    let set = &mut b.volumes.footings;
    set.bases.push(base);
    set.section = Some([Pt::new(c.x - 0.8, a.y - 1.), Pt::new(c.x - 0.8, e.y + 1.)]);
    set.items.extend(feet);
    Set::bind(d, b)?;
    let set = &b.volumes.footings;
    set.validate(b)?;
    set.verify(d, b)?;
    let mut pts = vec![];
    let mut vol = 0.;
    for v in set.items.iter().rev().take(3) {
        let footprint = v.footprint();
        if !b.site.covers_roof(&footprint) {
            return Err("Fundament verlässt das Grundstück.".into());
        }
        pts.extend(footprint);
        pts.push(v.center());
        vol += v.volume();
    }
    let levels = b.site.stock_heights(&pts)?;
    let min = levels.into_iter().fold(f64::INFINITY, f64::min);
    if min < top - i.depth {
        return Err(format!(
            "Sohle liegt über dem Bestandsgelände. Tiefster Prüfpunkt {min:.3} m."
        ));
    }
    Ok(format!("3 gebundene Streifen · OK {top:.3} m · UK {:.3} m · {vol:.3} m³ · tiefster Geländeprüfpunkt {min:.3} m",top-i.depth))
}
struct Draft {
    d: Doc,
    b: Book,
    at: u64,
    note: String,
    left: u32,
    right: u32,
}
fn prepare(p: &Plan, i: &Input) -> R<Draft> {
    p.floor_change_ready()?;
    let mut b = p.book.clone();
    let mut d = p.doc.clone();
    let first = b
        .renovation
        .as_ref()
        .map_or(1, |a| a.states.len() as u32 + 1);
    let mut snaps = vec![];
    let (note, left, right) = if i.foundation {
        let old = Snapshot::capture(&d, &b, Role::Phase, "Vor Gründung", first)?;
        let msg = found(&d, &mut b, i)?;
        crate::identitaet::reconcile(&p.doc, &p.book, &d, &mut b);
        snaps.push(old);
        snaps.push(Snapshot::capture(
            &d,
            &b,
            Role::Variant,
            "Ostanbau mit Streifenfundamenten",
            first + 1,
        )?);
        (msg, first, first + 1)
    } else {
        let period = Period {
            first,
            days: i.days,
            door: i.door,
            window: i.window,
        };
        let door = item(&d, i.door, Kind::Door)?.clone();
        let win = item(&d, i.window, Kind::Window)?.clone();
        let old = width(&win);
        if !(0.25..=6.).contains(&i.new_width) || (old - i.new_width).abs() < 0.001 {
            return Err("Neue Fensterbreite prüfen.".into());
        }
        for (n, s) in period.labels().iter().enumerate() {
            let mut temp = p.doc.clone();
            let mut book = p.book.clone();
            if n == 1 || n == 2 {
                temp = kern::apply(&temp, &[kern::Op::Delete { id: door.id }])?;
            }
            if n >= 2 {
                let mut v = win.clone();
                let mid = (v.a + v.b) * 0.5;
                let half = (v.b - v.a) * (i.new_width / (2. * old));
                v.a = mid - half;
                v.b = mid + half;
                temp = kern::apply(&temp, &[kern::Op::Set { item: v }])?;
            }
            crate::identitaet::reconcile(&p.doc, &p.book, &temp, &mut book);
            book.sync(&temp);
            let snap = Snapshot::capture(
                &temp,
                &book,
                if n == 3 { Role::Variant } else { Role::Phase },
                s,
                first + n as u32,
            )?;
            snap.model()?;
            snaps.push(snap);
            if n == 3 {
                d = temp;
                b = book;
            }
        }
        b.renovation
            .get_or_insert_with(Default::default)
            .periods
            .push(period);
        (format!("Tür {} von Tag {} bis einschließlich {} geschlossen · Fenster {} ab Tag {} von {old:.3} auf {:.3} m · Tür ab Tag {} wieder offen",i.door,i.days[0],i.days[2].saturating_sub(1),i.window,i.days[1],i.new_width,i.days[2]),first,first+3)
    };
    let a = b.renovation.get_or_insert_with(Default::default);
    a.states.extend(snaps);
    a.validate()?;
    let b = Plan::checked_identified(&p.doc, &p.book, &d, b)?;
    crate::detail::validate_geometry_edit(&d, &b)?;
    Ok(Draft {
        d,
        b,
        at: p.revision.epoch(),
        note,
        left,
        right,
    })
}
impl Draft {
    fn apply(self, p: &mut Plan) -> R<()> {
        p.floor_change_ready()?;
        if self.at != p.revision.epoch() {
            return Err("Stand geändert. Erneut prüfen.".into());
        }
        p.commit_identified(self.d, self.b, false)
    }
}

#[test]
fn h1_bauzeit() -> R<()> {
    let Some(dir) = std::env::var_os("KIONOV_H1_AKTE") else {
        return Ok(());
    };
    let dir = std::path::PathBuf::from(dir);
    let (d, b, _) = crate::modellkern::load(&dir.join("KIONOV-Hanghaus-Umbauakte-H1.kplan"))?;
    let mut p = Plan::new(&Default::default());
    p.load_project(d, b, "H1");
    p.book.meta.project = "H1 · Wohnhaus am Hang".into();
    p.book.meta.date = "2026-12-14".into();
    p.book.meta.code = "H1-G01".into();
    let mut i = Input::default();
    let mut shallow = i.clone();
    shallow.depth = 0.11;
    assert!(prepare(&p, &shallow).is_err());
    shallow.width = 0.12;
    assert!(prepare(&p, &shallow).is_err());

    let f = prepare(&p, &i)?;
    println!("{}", f.note);
    f.apply(&mut p)?;
    assert_eq!(p.book.volumes.footings.items.len(), 3);
    assert!((p.book.volumes.footings.total() - 15.486).abs() < 1e-6);
    let mut thicker = p.book.clone();
    let slab = thicker
        .volumes
        .bodies
        .iter_mut()
        .find(|v| v.label == "Anbau · Bodenplatte")
        .unwrap();
    slab.depth += 0.05;
    assert!((thicker.volumes.footings.items[0].top(&thicker)? + 0.27).abs() < 1e-7);

    assert!(prepare(&p, &i).is_err());
    assert!(p.apply_step(false)?);
    assert!(p.book.volumes.footings.items.is_empty());
    assert!(p.apply_step(true)?);
    i.foundation = false;
    let mut bad = i.clone();
    bad.days = [1, 4, 3];
    assert!(prepare(&p, &bad).is_err());
    let t = prepare(&p, &i)?;
    println!("{}", t.note);
    t.apply(&mut p)?;
    assert!(p.apply_step(false)?);
    assert_eq!(p.book.renovation.as_ref().unwrap().states.len(), 7);
    assert!(p.apply_step(true)?);
    let mut file = dir.join("KIONOV-H1-Bauzeit.kplan");
    for n in 1..1000 {
        if !file.exists() {
            break;
        }
        file = dir.join(format!("KIONOV-H1-Bauzeit-{n}.kplan"))
    }
    assert!(!file.exists());
    crate::modellkern::save(&file, &p.doc, &p.book, None)?;
    let (d, b, _) = crate::modellkern::load(&file)?;
    assert_eq!(d, p.doc);
    assert_eq!(b.renovation, p.book.renovation);
    let a = b.renovation.as_ref().unwrap();
    let v = &a.periods[0];
    assert_eq!(
        [0, 1, 2, 3, 5, 6].map(|day| v.for_day(day)),
        [8, 9, 9, 10, 10, 11]
    );
    println!("{}", file.display());
    let mut loaded = Plan::new(&Default::default());
    loaded.load_project(d, b, "H1");
    let files = ausdruck::package(&loaded, 2, 11)?;
    assert!(loaded
        .book
        .volumes
        .footings
        .verify(&loaded.doc, &loaded.book)
        .is_ok());
    let out = ausgabe::save_folder(&dir, "H1-Bauzeit", files)?;
    println!("{}", out.display());
    Ok(())
}

#[derive(Default)]
pub(super) struct Panel {
    input: Input,
    draft: Option<Box<Draft>>,
    day: u32,
}
impl Panel {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        p: &mut Plan,
        l: &mut u32,
        r: &mut u32,
        tab: &mut usize,
        note: &mut String,
    ) -> R<()> {
        let old = self.input.clone();
        let i = &mut self.input;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut i.foundation, true, "Gründung Ostanbau");
            ui.selectable_value(&mut i.foundation, false, "Temporärer Türverschluss");
            ui.separator();
            ui.label(format!(
                "{} · aktueller Entwurf",
                p.book.level_name(p.book.index())
            ));
        });
        if i.foundation {
            ui.label(
                "Streifen unter drei Außenwänden · Bezug Unterkante Bodenplatte · Maße in Metern",
            );
            ui.horizontal_wrapped(|ui| {
                for (label, x) in [
                    ("Breite", &mut i.width),
                    ("Höhe", &mut i.depth),
                    ("Abstand ab Bestandsachse", &mut i.gap),
                ] {
                    ui.label(label);
                    ui.add(DragValue::new(x).speed(0.01).fixed_decimals(3));
                }
            });
            ui.label("Geometrieentwurf. Baugrund, Aushub, Bestandsanschluss, Lastabtrag und Bewehrung fachlich prüfen.");
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.add(DragValue::new(&mut i.door).prefix("Tür Nr. "));
                ui.add(DragValue::new(&mut i.window).prefix("Fenster Nr. "));
                ui.label("Neue Breite");
                ui.add(DragValue::new(&mut i.new_width).speed(0.01).suffix(" m"));
            });
            ui.horizontal_wrapped(|ui| {
                for (text, x) in ["Schließen", "Fenster tauschen", "Wieder öffnen"]
                    .into_iter()
                    .zip(&mut i.days)
                {
                    ui.label(text);
                    ui.add(DragValue::new(x).prefix("Tag "));
                }
            });
            ui.label("Provisorium als geschlossene Wandöffnung. Zugänge und Rettungswege separat prüfen.");
        }
        if *i != old {
            self.draft = None;
            note.clear()
        }
        if crate::detail_ui::button(ui, 200., "Vorschau prüfen", true).clicked() {
            self.draft = None;
            *note = String::new();
            self.draft = Some(Box::new(prepare(p, i)?));
        }
        if let Some(q) = &self.draft {
            ui.label(bold(&q.note, 15.));
            if i.foundation {
                for foot in q.b.volumes.footings.items.iter().rev().take(3).rev() {
                    ui.label(format!(
                        "{}   ·   {:.3} × {:.3} × {:.3} m   ·   {:.3} m³",
                        foot.label,
                        foot.length(),
                        foot.width,
                        foot.depth,
                        foot.volume()
                    ));
                }
            } else {
                let a = q.b.renovation.as_ref().unwrap();
                ui.columns(4, |cols| {
                    for (n, col) in cols.iter_mut().enumerate() {
                        if let Ok(s) = a.state(q.left + n as u32) {
                            col.label(&s.source);
                            if let Ok(base) = s.base() {
                                Report::compare(&Baseline::read(&p.doc, &p.book), &base).paint(
                                    col,
                                    &mut Editor {
                                        ix: p.book.index(),
                                        ..Default::default()
                                    },
                                    Compare,
                                    150.,
                                );
                            }
                        }
                    }
                });
            }
            if ui
                .button(format!(
                    "R{} bis R{} anlegen und Endstand übernehmen",
                    q.left, q.right
                ))
                .clicked()
            {
                let draft = self.draft.take().unwrap();
                let pair = (draft.left, draft.right);
                draft.apply(p)?;
                (*l, *r) = pair;
                *note = "Bauzustände angelegt. Projekt mit Strg+S sichern.".into();
            } else if ui.button("Verwerfen").clicked() {
                self.draft = None;
            }
        }
        if let Some(a) = p.book.renovation.as_ref() {
            for period in a.periods.iter().rev() {
                ui.separator();
                ui.push_id(period.first, |ui| {
                    ui.label(bold(
                        format!(
                            "Baufolge R{}–R{} · Tür {} und Fenster {}",
                            period.first,
                            period.first + 3,
                            period.door,
                            period.window
                        ),
                        16.,
                    ));
                    ui.horizontal_wrapped(|ui| {
                        ui.add(DragValue::new(&mut self.day).prefix("Bautag "));
                        let rev = period.for_day(self.day);
                        if ui.button(format!("R{rev} vergleichen")).clicked() {
                            *l = period.first;
                            *r = rev;
                            note.clear();
                            *tab = 0;
                        }
                    });
                    for (n, s) in period.labels().iter().enumerate() {
                        if ui
                            .button(format!("R{}   {s}", period.first + n as u32))
                            .clicked()
                        {
                            *r = period.first + n as u32;
                            *l = (*r).saturating_sub(1).max(period.first);
                            note.clear();
                            *tab = 0;
                        }
                    }
                });
            }
        }
        Ok(())
    }
}
