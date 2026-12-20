use super::*;
use egui::{pos2, Align2, FontId, Pos2, Rect, Sense, Stroke};
const NAVY: Color32 = Color32::from_rgb(16, 27, 44);
const LINE: Color32 = Color32::from_rgb(43, 63, 81);
const PASS: Color32 = Color32::from_rgb(81, 226, 223);
const CHECK: Color32 = Color32::from_rgb(255, 195, 100);
const DIM: Color32 = Color32::from_rgb(173, 193, 206);
fn pos_label(k: usize) -> String {
    if k == 0 {
        "P".into()
    } else {
        format!("{k:02}")
    }
}
fn title(ui: &mut Ui, a: &Atlas, k: usize) {
    let label = format!("{}   {}", pos_label(k), a.nodes[k].label);
    ui.add(Label::new(bold(&label, 14.)).truncate())
        .on_hover_text(label);
}
fn profile(ui: &mut Ui, a: &Atlas, q: &Network, side: bool, w: f32, h: f32) {
    let (at, res) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter_at(at);
    p.rect_filled(at, 6., NAVY);
    let ortho = |v: Xyz| [v[0], if side { v[2] } else { v[1] }];
    let mut list = vec![];
    for (k, station) in a.nodes.iter().enumerate() {
        for t in &station.ties {
            if let Some(v) = q.map(k, t.at) {
                list.push((ortho(v), t, k, v));
            }
        }
    }
    let text = |pt: Pos2, align: Align2, label: &str, size: f32, color: Color32| {
        p.text(pt, align, label, FontId::proportional(size), color);
    };
    text(
        at.left_top() + vec2(12., 9.),
        Align2::LEFT_TOP,
        if side {
            "Schnitt   X / Z"
        } else {
            "Grundriss   X / Y"
        },
        13.,
        Color32::WHITE,
    );
    text(
        at.right_top() + vec2(-11., 9.),
        Align2::RIGHT_TOP,
        "m",
        12.,
        DIM,
    );
    if list.is_empty() {
        text(
            at.center(),
            Align2::CENTER_CENTER,
            "Noch keine Projektpunkte",
            14.,
            DIM,
        );
        return;
    }
    let mut min = list[0].0;
    let mut max = min;
    for (v, _, _, _) in &list {
        for i in 0..2 {
            min[i] = min[i].min(v[i]);
            max[i] = max[i].max(v[i]);
        }
    }
    let inner = Rect::from_min_max(
        at.left_top() + vec2(49., 49.),
        at.right_bottom() - vec2(37., 52.),
    );
    let center = inner.center();
    let scale = (inner.width() as f64 / (max[0] - min[0]).max(0.5))
        .min(inner.height() as f64 / (max[1] - min[1]).max(0.5));
    let mid: [f64; 2] = std::array::from_fn(|i| min[i] + 0.5 * (max[i] - min[i]));
    let project = |v: [f64; 2]| {
        center
            + vec2(
                ((v[0] - mid[0]) * scale) as f32,
                ((mid[1] - v[1]) * scale) as f32,
            )
    };
    let step = 10f64.powf((30. / scale).log10().floor());
    let gap = if step * scale < 10. {
        5. * step
    } else if step * scale < 25. {
        2. * step
    } else {
        step
    };
    let label = |n: f64| {
        de(
            n,
            if gap >= 1. {
                0
            } else if gap >= 0.1 {
                1
            } else {
                3
            },
        )
    };
    for i in 0..2 {
        let d = (if i == 0 {
            inner.width()
        } else {
            inner.height()
        }) as f64
            / (2. * scale);
        let lower = ((mid[i] - d) / gap).floor() as i64;
        let upper = ((mid[i] + d) / gap).ceil() as i64;
        for n in lower..=upper {
            let value = n as f64 * gap;
            let mut here = mid;
            here[i] = value;
            let pt = project(here);
            let col = if n == 0 { DIM } else { LINE };
            if i == 0 {
                if pt.x < inner.left() - 8. || pt.x > inner.right() + 8. {
                    continue;
                }
                p.line_segment(
                    [
                        pos2(pt.x, inner.top() - 10.),
                        pos2(pt.x, inner.bottom() + 7.),
                    ],
                    Stroke::new(0.8f32, col),
                );
                if gap * scale >= 40. || n % 2 == 0 {
                    text(
                        pos2(pt.x, inner.bottom() + 10.),
                        Align2::CENTER_TOP,
                        &label(value),
                        10.,
                        DIM,
                    )
                }
            } else {
                if pt.y < inner.top() - 8. || pt.y > inner.bottom() + 8. {
                    continue;
                }
                p.line_segment(
                    [
                        pos2(inner.left() - 9., pt.y),
                        pos2(inner.right() + 9., pt.y),
                    ],
                    Stroke::new(0.8f32, col),
                );
                text(
                    pos2(inner.left() - 14., pt.y),
                    Align2::RIGHT_CENTER,
                    &label(value),
                    10.,
                    DIM,
                );
            }
        }
    }
    let mut labels = Vec::<Rect>::new();
    let marks: Vec<_> = list.iter().map(|(v, _, _, _)| project(*v)).collect();
    let mut tip = vec![];
    let mut shown = BTreeSet::new();
    for (loc, t, k, [x, y, z]) in list {
        let pt = project(loc);
        if res
            .hover_pos()
            .is_some_and(|mouse| mouse.distance(pt) < 10.)
            && tip.len() < 6
        {
            tip.push(format!(
                "{} · {}\nX {}   Y {}   Z {} m",
                t.code,
                a.nodes[k].label,
                de(x, 3),
                de(y, 3),
                de(z, 3)
            ))
        }
        let color = if t.role == Role::Anchor { PASS } else { CHECK };
        if t.role == Role::Anchor {
            p.circle_filled(pt, 3.8, color);
        } else {
            p.rect_filled(Rect::from_center_size(pt, vec2(7., 7.)), 1., color);
        }
        if !shown.insert(t.code.to_ascii_lowercase()) || labels.len() >= 120 {
            continue;
        }
        let galley = p.layout_no_wrap(t.code.clone(), FontId::proportional(11.), color);
        for at_label in [
            pt + vec2(7., -18.),
            pt + vec2(7., 4.),
            pt - vec2(galley.size().x + 7., 17.),
            pt + vec2(-galley.size().x - 7., 5.),
            pt - vec2(galley.size().x * 0.5, 23.),
            pt + vec2(-galley.size().x * 0.5, 10.),
        ] {
            let region = Rect::from_min_size(at_label, galley.size()).expand(1.5);
            if region.right() < at.right() - 4.
                && region.left() > inner.left() - 5.
                && region.bottom() < inner.bottom() + 8.
                && region.top() > inner.top() - 18.
                && labels.iter().all(|other| !region.intersects(*other))
                && !marks.iter().any(|pt| region.expand(3.8).contains(*pt))
            {
                labels.push(region);
                p.galley(at_label, galley.clone(), color);
                break;
            }
        }
    }
    if !tip.is_empty() {
        res.on_hover_text_at_pointer(tip.join("\n"));
    }
    text(
        at.left_bottom() + vec2(12., -8.),
        Align2::LEFT_BOTTOM,
        "●   Passpunkte",
        12.,
        PASS,
    );
    text(
        at.left_bottom() + vec2(120., -8.),
        Align2::LEFT_BOTTOM,
        "■   Kontrollen",
        12.,
        CHECK,
    );
}
fn links(ui: &mut Ui, a: &Atlas, n: &Network) {
    if n.links.is_empty() {
        note(ui,"Gleiche Markennummern in zwei Bereichen verbinden. Je Übergang drei verteilte Passpunkte und getrennte Kontrollen aufnehmen.");
    }
    for l in &n.links {
        ui.separator();
        let link = format!(
            "{} → {}   {}",
            pos_label(l.left),
            pos_label(l.right),
            if l.used { "Übergang" } else { "Vergleich" }
        );
        ui.label(bold(link, 13.).color(if l.warning.is_some() { RED } else { TEAL }));
        let pass = l
            .deltas
            .iter()
            .filter(|v| v.role == Role::Anchor)
            .map(|d| d.mm)
            .fold(0., f64::max);
        let control = l
            .deltas
            .iter()
            .filter(|v| v.role == Role::Check)
            .map(|d| d.mm)
            .fold(0., f64::max);
        note(
            ui,
            format!("{} Passpunkte · {} Kontrollen", l.anchors, l.controls),
        );
        if !l.deltas.is_empty() {
            let fmt = |n, x| if n > 0 { de(x, 1) } else { "–".into() };
            note(
                ui,
                format!(
                    "Max. {} / {} mm",
                    fmt(l.anchors, pass),
                    fmt(l.controls, control)
                ),
            );
        }
        if let Some(msg) = &l.warning {
            ui.label(txt(msg).size(12.).color(RED));
        }
        if !l.deltas.is_empty() {
            ui.push_id((l.left, l.right), |ui| {
                ui.collapsing("Restfehler je Marke", |ui| {
                    note(
                        ui,
                        format!("{} → {}", a.nodes[l.left].label, a.nodes[l.right].label),
                    );
                    for d in &l.deltas {
                        ui.label(
                            txt(format!(
                                "{} · {} · {} mm",
                                d.code,
                                liste::role(d.role),
                                de(d.mm, 2)
                            ))
                            .size(12.)
                            .color(if d.mm > 20. { RED } else { INK }),
                        );
                    }
                })
            });
        }
    }
}
impl Editor {
    pub(super) fn summary(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let Some(n) = self.solution.as_ref() else {
            return;
        };
        if self.draft.nodes.len() < 2 {
            ScrollArea::vertical().max_height(h).show(ui,|ui|{
                ui.add_space(12.);
                ui.label(bold("Vom Grundstück bis in den Keller",20.));
                ui.label(txt("Verknüpfe Aufnahmen über Marken, die du an beiden Standorten wiedererkennst."));
                ui.add_space(12.);
                ui.label(bold("1   Projektpunkte angeben",15.));
                note(ui,"Drei verteilte Punkte am Gebäude und mindestens eine gesonderte Kontrolle in Projektkoordinaten erfassen.");
                ui.label(bold("2   Den nächsten Bereich anlegen",15.));
                note(ui,"Eine gespeicherte Bildserie, einen Laserscan oder lokale Messungen wählen. Die gleichen Markennummern zuordnen.");
                ui.label(bold("3   Verbindung prüfen",15.));
                note(ui,"Unter Bezug stehen die Passfehler und die unabhängigen Kontrollen. Ohne Verbindung bleibt die Lage offen.");
                ui.add_space(10.);
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Projektpunkte eingeben").clicked(){self.page=Page::Ties}
                    if ui.button("Bereich hinzufügen").clicked(){self.page=Page::NewRoom}
                });
            });
            return;
        }
        let narrow = w < 740.;
        let side = if narrow {
            w * 0.42
        } else {
            (0.34 * w).clamp(258., 362.)
        };
        let m = w - side - ui.spacing().item_spacing.x;
        ui.horizontal(|ui| {
            ui.label(
                bold(
                    format!("{} von {} Bereichen", n.located, self.draft.nodes.len()),
                    15.,
                )
                .color(if n.open.is_empty() { TEAL } else { RED }),
            );
            if !narrow {
                ui.label(
                    txt(format!(
                        "{} von {} Kontrollen bis 20 mm",
                        n.within, n.controls
                    ))
                    .size(13.),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.selectable_value(&mut self.side, false, "Grundriss");
                ui.selectable_value(&mut self.side, true, "Schnitt");
            });
        });
        let body = (h - 34.).max(142.);
        ui.horizontal_top(|ui| {
            profile(ui, &self.draft, n, self.side, m, body);
            ui.allocate_ui_with_layout(vec2(side, body), Layout::top_down(Align::Min), |ui| {
                ui.set_width(side);
                ScrollArea::vertical()
                    .id_salt("NetzUebergang")
                    .max_height(body)
                    .show(ui, |ui| {
                        ui.label(bold(
                            if n.complete() {
                                "Alle Übergänge belegt"
                            } else {
                                "Verbindungen prüfen"
                            },
                            15.,
                        ));
                        for (k, v) in n.locations.iter().enumerate() {
                            let name = format!("{}  {}", pos_label(k), self.draft.nodes[k].label);
                            if ui
                                .link(txt(&name).size(13.).color(if v.is_some() {
                                    INK
                                } else {
                                    RED
                                }))
                                .clicked()
                            {
                                self.current = k;
                                self.page = Page::Ties;
                            }
                            let label = match v {
                                None => "Ohne Lage im Projekt".into(),
                                Some(location) => {
                                    if let Some(j) = location.via {
                                        format!(
                                            "Über {} · {} m / Einheit",
                                            pos_label(j),
                                            de(location.scale, 4)
                                        )
                                    } else {
                                        "Metrischer Ursprung".into()
                                    }
                                }
                            };
                            note(ui, label);
                        }
                        links(ui, &self.draft, n);
                    });
            });
        });
    }
    pub(super) fn review(&mut self, ui: &mut Ui, h: f32) {
        let Some(q) = &self.solution else { return };
        ScrollArea::vertical().max_height(h).show(ui,|ui|{
            let sum=|a:&Atlas|a.nodes.iter().map(|n|n.ties.len()).sum::<usize>();
            ui.label(bold(format!("{} → {} Bereiche   ·   {} → {} Beobachtungen",self.start.nodes.len(),self.draft.nodes.len(),sum(&self.start),sum(&self.draft)),17.));
            if !q.complete(){ui.label(bold("Arbeitsstand mit Lücken oder Prüfhinweisen. Keine gemeinsame Punktwolke.",13.).color(RED));}
            note(ui,"Die Übernahme ändert die Zuordnungen. CAD-Bauteile und die Originalaufnahmen bleiben unverändert.");
            let point=|v:&Tie|format!("{}   {}   {} / {} / {}",v.code,liste::role(v.role),de(v.at[0],5),de(v.at[1],5),de(v.at[2],5));
            for (i,s)in self.draft.nodes.iter().enumerate(){
                title(ui,&self.draft,i);
                let old=self.start.nodes.iter().position(|v|v.label==s.label);
                let mut binding=self.draft.bindings[i].display();
                if let Some(k)=old{if self.start.bindings[k]!=self.draft.bindings[i]{binding=format!("{} → {binding}",self.start.bindings[k].display())}}
                note(ui,format!("{} · {}",binding,if s.relative{"relativ"}else{"m"}));
                let prior=old.map(|k|&self.start.nodes[k]);
                for p in &s.ties{
                    if let Some(prev)=prior.and_then(|a|a.ties.iter().find(|t|t.code==p.code)){
                        if p!=prev{note(ui,format!("{} → {}",point(prev),point(p)))}
                    }else{note(ui,format!("+  {}",point(p)))}
                }
                if let Some(old)=prior{
                    for t in &old.ties{if !s.ties.iter().any(|v|v.code==t.code){ui.label(txt(format!("Entfällt   {}",point(t))).size(12.).color(RED));}}
                }
            }
            for old in &self.start.nodes{
                if !self.draft.nodes.iter().any(|v|v.label==old.label){ui.colored_label(RED,format!("Entfällt   {} · {} Beobachtungen",old.label,old.ties.len()));}
            }
            links(ui,&self.draft,q);
        });
    }
}
