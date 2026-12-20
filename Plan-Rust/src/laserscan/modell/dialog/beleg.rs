use super::super::vergleich::Line;
use super::zeichnung::Box2;
use super::*;
fn label(i: &Item) -> String {
    format!(
        "{} #{}",
        match i.kind {
            Kind::Window => "Fenster",
            Kind::Door => "Tür",
            _ => "Wand",
        },
        i.id
    )
}
fn size(i: &Item) -> String {
    if i.kind == Kind::Wall {
        format!(
            "{:.0} × {:.0} × {:.0} mm",
            mm(i.a.dist(i.b)),
            mm(i.height),
            mm(i.thick)
        )
    } else {
        format!(
            "{:.0} × {:.0} mm   ·   Brüstung {:.0}",
            mm(i.a.dist(i.b)),
            mm(i.height),
            mm(i.sill)
        )
    }
}
fn spread(v: &Line) -> String {
    match v.delta_mm {
        Some([l, r, b, t]) => format!(
            "Kantenversatz in mm    L {}   R {}   U {}   O {}",
            delta(l),
            delta(r),
            delta(b),
            delta(t)
        ),
        None if v.cut.is_some() => "Manuell gesetzt. Keine abgeleiteten Flanken.".into(),
        None => format!(
            "Einseitiger Wandabstand    P95 {}   ·   Max. {}",
            measure(v.p95_mm),
            measure(v.max_mm)
        ),
    }
}
pub(super) fn summary(
    ui: &mut Ui,
    v: &Preview,
    c: &Comparison,
    p: &Plan,
    w: f32,
    h: f32,
    accepted: &mut bool,
) {
    let s = &v.receipt.snapshot;
    let t = &s.recipe.transform;
    ui.label(bold(
        format!(
            "Bestand übernehmen   ·   {}",
            p.book.level_name(p.book.index())
        ),
        19.,
    ));
    short(ui, v.counts(), INK);
    ui.separator();
    ScrollArea::vertical().id_salt("Bestandsänderungen").max_height(h-8.).auto_shrink([false,false]).show(ui,|ui|{
        ui.set_width(w-14.);
        let count=s.items.len()+s.plates.len();
        ui.label(bold(format!("{count} Bauteile hinzufügen. Bestehende Objekte bleiben unverändert."),15.));
        ui.label(txt(format!("Maßanpassungen    {}    ·    Ungeklärt    {}    ·    Verdeckt    {}",v.changed,v.held,v.blocked)).size(13.));
        ui.label(txt(format!("Projektlage X {} m  /  Y {} m    ·    Drehung {}°    ·    {}",dist(t.at.x),dist(t.at.y),dist(t.angle),if t.aligned{"Scanbezug"}else{"frei gesetzt"})).size(13.));
        ui.label(txt(format!("{} von {} Punkten. Der Scan wird im lokalen Medienverzeichnis gesichert. Die Zuordnung ist kein unabhängiger Maßnachweis.",c.count,s.basis.scan.info.points)).size(13.).color(SUB));
        let conflicts=c.lines.iter().map(|q|q.blocking).sum::<usize>();
        if conflicts>0{ui.label(bold(format!("Messpunkte in geplanten Öffnungen    {conflicts}    ·    Kanten noch einmal prüfen."),14.).color(RED));}
        ui.label(txt("Wand- und Plattenstärken sowie Baustoffe sind Annahmen. Die Wände werden lotrecht gezeichnet. Verdeckungen und offene Lücken erzeugen keine Öffnung.").color(RED).size(13.5));
        for (i,q) in s.recipe.rooms.iter().enumerate().filter(|(_,r)|r.keep){
            let r=&s.basis.rooms[i];
            ui.separator();
            ui.label(bold(format!("{}    ·    {} m lichte Höhe",q.name,dist(q.height)),16.));
            if r.base.is_none()||r.ceiling.is_none(){ui.label(txt("Raumhöhe oder Fußpunkt nur aus dem Wandfeld abgeleitet. Nachmessen.").color(RED));}
            for (j,w) in q.walls.iter().enumerate().filter(|(_,w)|w.create){
                for (n,v) in w.cuts.iter().enumerate(){
                    if let Some(a)=v.picture.as_ref(){
                        ui.label(bold(format!("Wand {}   ·   Lücke {}   ·   {}",j+1,n+1,a.note(v)),13.).color(TEAL));
                        ui.label(txt(a.description()).size(12.5));ui.label(txt(a.crop()).size(12.5).color(SUB));
                    }
                }
            }
            for line in c.lines.iter().filter(|l|l.area==i){
                let a=&line.installed;
                ui.label(bold(format!("+ {}    ·    {}",label(a),size(a)),14.));
                ui.label(txt(format!("Fläche {}   ·   {} Messpunkte   ·   {}",line.face,line.points,spread(line))).size(12.5).color(if line.blocking>0||line.p95_mm.is_some_and(|x|x>20.){RED}else{SUB}));
                if let Some(k)=line.cut{
                    let cut=&q.walls[line.wall].cuts[k];
                    if let Some(source)=cut.source{
                        let g=&r.walls[line.wall].gaps[source];
                        ui.label(txt(format!("Vorschlag {:.0} × {:.0} mm    →    Modell {:.0} × {:.0} mm    ·    {} Punkte im Ausschnitt",mm(g.width()*t.scale),mm(g.height()),mm(cut.width),mm(cut.height),line.blocking)).size(12.5));
                    }
                }
            }
            for plate in c.plates.iter().filter(|l|l.area==i){
                if let Some((_,_,body))=s.plates.iter().find(|q|q.2.id==plate.id){
                    ui.label(bold(format!("+ {}    ·    {:.2} m²    ·    {:.0} mm",body.label,body.net(),mm(body.depth)).replace('.',","),14.));
                    ui.label(txt(format!("{} Stützpunkte   ·   {} außerhalb   ·   P95 {}",plate.points,plate.outside,measure(plate.p95_mm))).size(12.5).color(SUB));
                }
            }
        }
        ui.label(txt(format!("SHA-256 Original    {}",s.basis.scan.hash)).size(12.).color(SUB));
    });
    ui.checkbox(
        accepted,
        "Ich habe Lage, Innenseite, Öffnungen und Annahmen geprüft.",
    );
}
pub(super) struct View {
    pub receipt: Arc<Receipt>,
    pub proof: Option<Proof>,
    pub result: Option<Comparison>,
    pub index: usize,
    pub details: bool,
    pub message: String,
    picture: bild::ansicht::ProofView,
}
impl View {
    pub fn new(receipt: Arc<Receipt>, from: Option<u32>) -> Self {
        let index = receipt
            .snapshot
            .items
            .iter()
            .position(|q| Some(q.item.id) == from)
            .unwrap_or_default();
        Self {
            index,
            receipt,
            proof: None,
            result: None,
            details: false,
            message: String::new(),
            picture: Default::default(),
        }
    }
    fn metrics(
        picture: &mut bild::ansicht::ProofView,
        ui: &mut Ui,
        receipt: &Receipt,
        c: &Comparison,
        line: &Line,
    ) {
        ui.label(
            bold(
                format!("{}   ·   {}", label(&line.installed), line.state()),
                16.,
            )
            .color(if line.modified { RED } else { TEAL }),
        );
        ui.label(txt(format!("Übernommen    {}", size(&line.installed))).size(13.));
        if let Some(i) = &line.now {
            ui.label(txt(format!("Jetzt    {}", size(i))).size(13.));
        }
        if line.exists {
            ui.label(bold(spread(line), 13.).color(
                if line.blocking > 0 || line.p95_mm.is_some_and(|v| v > 20.) {
                    RED
                } else {
                    INK
                },
            ));
            if line.cut.is_some() {
                ui.label(
                    bold(
                        format!("Messpunkte in der Öffnung    {}", line.blocking),
                        14.,
                    )
                    .color(if line.blocking > 0 { RED } else { TEAL }),
                );
            }
        }
        ui.separator();
        let k = &receipt.snapshot;
        let r = &k.basis.rooms[line.area];
        let f = &r.walls[line.wall];
        let cuts = &k.recipe.rooms[line.area].walls[line.wall].cuts;
        for (i, c) in cuts
            .iter()
            .enumerate()
            .filter(|(i, _)| line.cut.is_none_or(|j| j == *i))
        {
            if let Some(q) = c.picture.as_ref() {
                ui.label(bold(format!("Lücke {}    ·    {}", i + 1, q.note(c)), 13.).color(TEAL));
                ui.label(txt(q.description()).size(12.5));
                picture.show(ui, q);
            }
        }
        ui.label(bold(
            format!(
                "{}    ·    Fläche {}",
                k.recipe.rooms[line.area].name, line.face
            ),
            14.,
        ));
        ui.label(
            txt(format!(
                "{} Punkte   ·   mittlerer Rasterabstand {:.0} mm",
                line.points,
                mm(f.spacing)
            ))
            .size(13.),
        );
        let id = line
            .edge_rows
            .map(|id| id.map(|n| n.to_string()).unwrap_or("–".into()));
        ui.label(
            txt(format!(
                "Quellnummern\nL {}    R {}    U {}    O {}",
                id[0], id[1], id[2], id[3]
            ))
            .size(13.),
        );
        ui.label(txt("Die Stärke bleibt eine Annahme. Der Messvergleich ist keine unabhängige Kontrolle.").size(13.).color(SUB));
        if !c.frame_current {
            ui.colored_label(
                RED,
                "Der aktuelle Vermessungsbezug weicht vom damaligen Stand ab.",
            );
        }
        ui.separator();
        for v in c.plates.iter().filter(|v| v.area == line.area) {
            let msg = if !v.exists {
                "fehlt"
            } else if v.modified {
                "geändert"
            } else {
                "unverändert"
            };
            ui.label(
                txt(format!(
                    "{}   ·   {}\n{} Punkte   ·   {} außerhalb   ·   P95 {}",
                    if v.top { "Decke" } else { "Boden" },
                    msg,
                    v.points,
                    v.outside,
                    measure(v.p95_mm)
                ))
                .size(13.),
            );
        }
        ui.label(
            txt(format!(
                "SHA-256 Original\n{}\nEinbau\n{}",
                c.original, c.receipt
            ))
            .size(11.5)
            .color(SUB),
        );
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        w: f32,
        h: f32,
        p: &Plan,
        error: &mut String,
        from: Option<u32>,
    ) -> (bool, Route) {
        self.picture.poll(ui.ctx());
        let s = &self.receipt.snapshot;
        let narrow = w < 874.;
        let mut refresh = false;
        let mut next = Route::Stay;
        ui.horizontal(|ui| {
            ui.label(bold("Scanvergleich", 19.));
            egui::ComboBox::from_id_salt("Eingebaute Teile")
                .width(151.)
                .selected_text(label(&s.items[self.index].item))
                .show_ui(ui, |ui| {
                    for (k, v) in s.items.iter().enumerate() {
                        ui.selectable_value(&mut self.index, k, label(&v.item));
                    }
                });
            if narrow {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.selectable_value(&mut self.details, true, "Maße");
                    ui.selectable_value(&mut self.details, false, "Bild");
                });
            }
        });
        ui.separator();
        let mut at = None;
        if let (Some(proof), Some(c)) = (&self.proof, &self.result) {
            let line = &c.lines[self.index];
            let room = &s.basis.rooms[line.area];
            let t = &s.recipe.transform;
            let name = lokal::find(&p.book.media, &c.original).map_or("Aufnahme", |f| &f.name);
            short(
                ui,
                format!(
                    "Original geprüft    ·    {name}    ·    {} Messpunkte    ·    {}",
                    c.count,
                    line.state()
                ),
                if line.modified { RED } else { TEAL },
            );
            ui.horizontal_top(|ui| {
                if !narrow || !self.details {
                    let children = c
                        .lines
                        .iter()
                        .enumerate()
                        .filter(|(_, z)| {
                            z.area == line.area
                                && z.wall == line.wall
                                && z.cut.is_some()
                                && z.exists
                        })
                        .collect::<Vec<_>>();
                    let cuts = children
                        .iter()
                        .map(|(index, a)| {
                            let i = a.now.as_ref().unwrap();
                            let bounds = vergleich::project(
                                &room.walls[a.wall],
                                room,
                                t,
                                i,
                                a.floor.unwrap(),
                            );
                            Box2 {
                                bounds,
                                class: if i.kind == Kind::Door {
                                    Class::Door
                                } else {
                                    Class::Window
                                },
                                active: *index == self.index,
                            }
                        })
                        .collect::<Vec<_>>();
                    let high = c
                        .lines
                        .iter()
                        .find(|l| l.area == line.area && l.wall == line.wall && l.cut.is_none())
                        .and_then(|v| v.now.as_ref())
                        .map_or(room.height, |v| v.height);
                    let width = if narrow {
                        w
                    } else {
                        w - (w * 0.36).clamp(345., 409.)
                    };
                    ui.allocate_ui_with_layout(
                        vec2(width, h),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(width);
                            ui.set_height(h);
                            if let Some([x, z]) = side(
                                ui,
                                width,
                                h,
                                room,
                                line.wall,
                                proof.face(line.face),
                                t,
                                &cuts,
                                high,
                                None,
                                false,
                            ) {
                                if let Some(j) = cuts.iter().position(|v| {
                                    x >= v.bounds[0] - 0.03
                                        && x <= v.bounds[1] + 0.03
                                        && z >= v.bounds[2] - 0.03
                                        && z <= v.bounds[3] + 0.03
                                }) {
                                    self.index = children[j].0;
                                    if narrow {
                                        self.details = true
                                    }
                                }
                            }
                        },
                    );
                }
                if !narrow || self.details {
                    let wi = ui.available_width();
                    ui.allocate_ui_with_layout(vec2(wi, h), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(wi);
                        ui.set_height(h);
                        ScrollArea::vertical()
                            .id_salt(("Kontrolle des Bestands", self.index))
                            .max_height(h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_width(wi - 14.);
                                Self::metrics(
                                    &mut self.picture,
                                    ui,
                                    &self.receipt,
                                    c,
                                    &c.lines[self.index],
                                )
                            });
                    });
                }
            });
            if line.exists {
                at = Some(line.item)
            }
        } else {
            ui.label(bold("Original nicht bestätigt", 16.).color(RED));
            ui.label(txt("Die gespeicherte Zuordnung bleibt erhalten. Für die geometrische Gegenprobe muss das Original vollständig und unverändert im Medienordner liegen."));
            ui.label(
                txt(format!("SHA-256    {}", s.basis.scan.hash))
                    .color(SUB)
                    .size(12.),
            );
        }
        ui.separator();
        if error.is_empty() {
            if self.message.is_empty() {
                short(
                    ui,
                    "Die Anzeige vergleicht den heutigen Modellstand mit denselben Quellpunkten.",
                    SUB,
                )
            } else {
                short(ui, &self.message, TEAL)
            }
        } else {
            ui.colored_label(RED, error.as_str());
        }
        ui.horizontal(|ui| {
            if button(ui, 121., "Zurück", false).clicked() {
                next = from.map_or(Route::Back, Route::BackTo)
            }
            if ui.button("Erneut prüfen").clicked() {
                refresh = true;
                self.message.clear();
            }
            if let Some(c) = &self.result {
                if ui.button("Bericht …").clicked() {
                    if let Some(dir) = rfd::FileDialog::new()
                        .set_title("Lokaler Scanvergleich")
                        .pick_folder()
                    {
                        match c
                            .files(&self.receipt)
                            .and_then(|f| crate::ausgabe::save_folder(&dir, "Scanvergleich", f))
                        {
                            Ok(path) => {
                                error.clear();
                                self.message = format!("Gesichert in {}", path.display());
                            }
                            Err(e) => *error = e,
                        }
                    }
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(id) = at {
                    if button(ui, 145., &format!("Zeigen #{id}"), true).clicked() {
                        next = Route::Show(id)
                    }
                }
            });
        });
        (refresh, next)
    }
}
