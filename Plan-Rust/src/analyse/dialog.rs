use super::*;
mod anschluss;
mod auswahl;
mod fachbereich;
mod planbild;
mod protokoll;
pub(crate) const PROTOKOLL: usize = 7;
const BAUPHYSIK: usize = 6;
use crate::{
    app::{bold, sem, txt, EDGE, NAVY, PAPER, RED, SOFT, SUB, TEAL, WHITE},
    detail_ui::button,
    gebaeude::name,
};
use eframe::egui::*;
use std::io::Write;
const GOLD: Color32 = Color32::from_rgb(194, 118, 29);
#[derive(Default)]
pub struct Editor {
    pub open: bool,
    pub tab: usize,
    fach: Option<Box<super::bauphysik::Arbeitsplatz>>,
    fachansicht: fachbereich::Ansicht,
    base: Option<(Doc, Book)>,
    floor: usize,
    choice: usize,
    pub(crate) liste_frei: bool,
    eingaben_klein: bool,
    suche: String,
    sichtbar: Option<usize>,
    baumwahl: Option<(usize, usize)>,
    zeige: Option<(usize,u32)>,
    strecke: Option<u32>,
    netze: stroemung::Netze,
    joint: usize,
    pub(super) draft: Settings,
    model: Model,
    run: Option<Run>,
    /// RECH-01. Bleibt über mehrere Rechnungen erhalten, damit nur abhängige
    /// Ergebnisse neu entstehen und frühere Läufe im Archiv bleiben.
    stand: crate::rechnung::Rechenstand,
    berechnet: bool,
    gesperrt: Option<String>,
    protokoll: protokoll::Ansicht,
    review: folgen::Review,
    message: String,
    error: String,
}
impl Editor {
    pub fn pending(&self) -> bool {
        self.fach.is_some() || (self.open && self.anderungen())
    }
    fn anderungen(&self) -> bool {
        self
                .base
                .as_ref()
                .is_some_and(|(_, b)| self.berechnet || self.draft != b.analysis)
    }
    pub(super) fn start(d: &Doc, b: &Book) -> Self {
        let model = rechenstand::planmodell(d,b);
        let draft = b.analysis.clone();
        let geladen = crate::rechnung::Rechenstand::aus_projekt(b,rechenstand::FACH)
            .and_then(|mut stand| {
                rechenstand::abgleichen(&mut stand,&model,&draft,d,b)?;
                Ok(stand)
            });
        let gesperrt = geladen.as_ref().err().cloned();
        let stand = geladen.unwrap_or_default();
        let run = draft.current(&model).then(|| {
            if let Some(grund) = &gesperrt {
                Run::mit_stand(&model,&draft,d,b,Err(grund.clone()))
            } else if stand.ergebnisse.is_empty() {
                Run::new(&model,&draft,d,b)
            } else {
                Run::mit_stand(&model,&draft,d,b,Ok(stand.clone()))
            }
        });
        let floor = b.index();
        let choice = model
            .zones
            .iter()
            .position(|z| z.floor == floor)
            .unwrap_or(0);
        Self {
            open: true,
            base: Some((d.clone(), b.clone())),
            floor,
            choice,
            draft,
            stand,
            netze: stroemung::uebersicht(d,b),
            gesperrt,
            model,
            run,
            ..Self::default()
        }
    }
    fn current(&self) -> Option<&Run> {
        self.run
            .as_ref()
            .filter(|_| self.draft.current(&self.model))
    }
    pub(super) fn calculate(&mut self) -> Result<(), String> {
        self.draft.validate()?;
        let (d, b) = self.base.as_ref().ok_or("Kein Modell geladen.")?;
        if let Some(grund) = &self.gesperrt { return Err(grund.clone()); }
        let status = rechenstand::berechnen(&mut self.stand, &self.model, &self.draft, d, b);
        self.berechnet |= status.is_ok();
        let run = Run::mit_stand(&self.model, &self.draft, d, b,status.map(|_|self.stand.clone()));
        self.protokoll = Default::default();
        self.draft.history = b.analysis.history.clone();
        self.draft.mark(&self.model);
        self.run = Some(run);
        self.message.clear();
        self.error = self.run.as_ref().and_then(|r| r.rechenstand.as_ref().err()).cloned().unwrap_or_default();
        Ok(())
    }
    pub(super) fn apply(&self, p: &mut Plan) -> Result<(), String> {
        let (d, prior) = self.base.as_ref().ok_or("Kein Modell geladen.")?;
        if !prior.equivalent(d, &p.book, &p.doc) {
            return Err("Modell wurde geändert. Analyse neu öffnen.".into());
        }
        self.draft.validate()?;
        let mut b = p.book.clone();
        b.analysis = self.draft.clone();
        if self.berechnet {
            self.stand.ins_projekt(&mut b,rechenstand::FACH)?;
        }
        p.try_commit_all(p.doc.clone(), b, false)?;
        Ok(())
    }
    fn save(&self) -> Result<String, String> {
        let data = report(&self.model, &self.draft, self.current())?;
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("KIONOV-Analyse.json")
            .add_filter("JSON", &["json"])
            .save_file()
        else {
            return Ok(String::new());
        };
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    "Datei existiert. Bitte neuen Namen wählen.".to_string()
                } else {
                    e.to_string()
                }
            })?;
        f.write_all(data.as_bytes())
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?;
        Ok("Analysemodell lokal gespeichert.".into())
    }
    fn hint(&self) -> (&str, Color32) {
        if let Some(grund) = &self.gesperrt { return (grund,RED); }
        if !self.error.is_empty() {
            return (&self.error, RED);
        }
        if !self.message.is_empty() {
            return (&self.message, TEAL);
        }
        if !self.draft.model_hash.is_empty() && !self.draft.current(&self.model) {
            return (
                "Studie veraltet. Unter Rechenstand stehen die betroffenen Werte und Ursachen.",
                RED,
            );
        }
        if self
            .draft
            .groups
            .iter()
            .any(|g| g.source.starts_with("Synthetisch"))
        {
            return ("Synthetische Eingaben aktiv. Vor einer Projektentscheidung Quellen und Randbedingungen ersetzen.",SUB);
        }
        (
            "Entwurf ohne Nachweis. Eingaben gelten für alle Zonen. Fehlende Werte bleiben offen.",
            SUB,
        )
    }
}
fn dec(n: f64, d: usize) -> String {
    format!("{n:.d$}").replace('.', ",")
}
fn note(ui: &mut Ui, msg: &str) {
    ui.label(bold(msg, 13.).color(RED));
}
fn numbers(ui: &mut Ui, items: [(&str, String); 3]) {
    ui.columns(3, |cols| {
        for (u, (name, v)) in cols.iter_mut().zip(items) {
            u.label(txt(name));
            u.label(bold(v, 18.).color(TEAL));
        }
    });
}
fn group(ui: &mut Ui, s: &mut Settings, k: usize, needed: Option<[bool;8]>) {
    let (label, fields) = DATA[k];
    ui.horizontal(|ui| {
        ui.label(bold(label, 15.).color(NAVY));
        if s.groups[k].values.is_empty() {
            if ui.button("Eingeben").clicked() {
                s.init(k, false);
            }
        } else if ui.small_button("Leeren").clicked() {
            s.groups[k] = Group::default();
        }
    });
    let g = &mut s.groups[k];
    if g.values.is_empty() {
        ui.label(txt("Quelle und Werte offen."));
        ui.separator();
        return;
    }
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(&mut g.source)
                .hint_text("Quelle")
                .desired_width(214.)
                .char_limit(90),
        );
        ui.add(
            TextEdit::singleline(&mut g.version)
                .hint_text("Version")
                .desired_width(73.)
                .char_limit(90),
        );
    });
    if k == 3 {
        ui.horizontal(|ui| {
            ui.label(txt("Datum"));
            ui.add(
                TextEdit::singleline(&mut s.date)
                    .hint_text("JJJJ-MM-TT")
                    .desired_width(124.)
                    .char_limit(10),
            );
        });
    }
    for (i, (v, &(name, unit, min, max, _))) in g.values.iter_mut().zip(fields).enumerate() {
        if needed.is_some_and(|mask|!mask[i]){continue;}
        ui.push_id((k, i), |ui| {
            let mut antwort=None;
            ui.horizontal(|ui| {
                ui.add_sized(vec2(149., 22.), Label::new(txt(name)).wrap());
                if let Some(n) = &mut v.number {
                    let step = if matches!(
                        name,
                        "Ortzeit inkl. Sommerzeit" | "Minute" | "Betrachtete Tage"
                    ) {
                        1.
                    } else if max > 100. {
                        0.5
                    } else {
                        0.005
                    };
                    let r=ui.add_sized(
                        vec2(64., 22.),
                        DragValue::new(n)
                            .speed(step)
                            .range(min..=max)
                            .update_while_editing(false)
                            .custom_parser(|s| crate::inspektor::eingabewert(s,&(min..=max)))
                            .max_decimals(if step == 1. { 0 } else { 4 }),
                    );
                    ui.label(txt(unit));
                    antwort=Some(r);
                    if ui
                        .small_button("×")
                        .on_hover_text("Wert offen lassen")
                        .clicked()
                    {
                        v.number = None;
                    }
                } else {
                    if ui.small_button("Wert setzen").clicked() {
                        v.number = Some(0f64.clamp(min, max));
                    }
                    ui.label(txt(unit));
                }
            });
            if let Some(r)=antwort { crate::inspektor::feldhinweis(ui,&r,&(min..=max),unit); }
        });
    }
    ui.separator();
}
fn proof(ui: &mut Ui, e: &Editor) {
    let d = &e.review.list;
    ui.label(bold("Bezug und Prüfung", 16.));
    if !d.baseline.is_empty() {
        ui.label(txt(format!(
            "Ausgangslauf {} · Index {}",
            &d.baseline[..12],
            if d.revision.is_empty() {
                "offen"
            } else {
                &d.revision
            }
        )));
        ui.label(txt(format!(
            "Modell {} · Index {}",
            &d.model[..12],
            if e.model.revision.is_empty() {
                "offen"
            } else {
                &e.model.revision
            }
        )));
    }
    if e.pending() {
        ui.label(bold("Analyseentwurf unbestätigt", 13.).color(RED));
    }
    if !d.current && !d.baseline.is_empty() {
        ui.label(bold("Ergebnis veraltet", 13.).color(RED));
    }
    if d.historical {
        ui.label(txt("Vergleich der beiden letzten Rechenstände."));
    }
    ui.separator();
    ui.label(bold("Offene Prüfschritte", 15.));
    let mut seen = Vec::new();
    for rank in &e.review.order {
        let row = &d.rows[rank.id - 1];
        if seen.contains(&row.scope) {
            continue;
        }
        seen.push(row.scope);
        ui.label(bold(format!("{} · #{}", row.scope.title(), rank.id), 13.).color(TEAL));
        for i in [rank.first - 1, 2 - rank.first] {
            ui.label(txt(format!("• {}", row.checks[i])));
        }
    }
    ui.separator();
    ui.label(txt("Die Liste leitet Prüfvorschläge aus den gespeicherten Werten ab. Nur die zuständige Person kann fachlich freigeben."));
    if e.review.ranked {
        ui.label(txt("Der lokale Agent hat die Reihenfolge vorgeschlagen. Werte und Prüfschritte stammen aus dem Modellvergleich."));
    }
    if d.rows.len() > 24 {
        ui.label(txt(
            "Mehr als 24 Unterschiede. Nur die vollständige Regelliste ist verfügbar.",
        ));
    }
    if !e.review.error.is_empty() {
        note(ui, &e.review.error);
    }
}
fn differences(ui: &mut Ui, e: &Editor) {
    let d = &e.review.list;
    ui.label(bold("Folgen der Änderungen", 17.));
    if d.baseline.is_empty() {
        ui.label(txt("Zuerst Eingaben und Modell prüfen, berechnen und übernehmen. Der nächste Stand lässt sich danach mit diesem Lauf vergleichen."));
        return;
    }
    if d.rows.is_empty() {
        ui.label(txt("Keine Änderung gegenüber dem letzten Rechenlauf."));
        return;
    }
    ui.label(txt(format!(
        "{} Änderungen · {} · fachlich ungeprüft",
        d.rows.len(),
        if e.review.ranked {
            "Lokaler Vorschlag"
        } else {
            "Modellvergleich"
        }
    )));
    for rank in &e.review.order {
        let row = &d.rows[rank.id - 1];
        ui.add_space(6.);
        ui.label(bold(format!("#{}   {}", rank.id, row.object), 15.).color(NAVY));
        ui.label(txt(format!("{} · {}", row.reference, row.scope.title())).color(TEAL));
        for change in &row.changes {
            ui.label(RichText::new(change).size(13.));
        }
        ui.separator();
    }
}
fn inspector(ui: &mut Ui, e: &mut Editor, p: &Plan) {
    if e.tab==5{return junction_inputs(ui,e,p);}
    if e.tab == 4 {
        return proof(ui, e);
    }
    match e.tab {
        0 => {
            ui.label(bold("Zonengrenzen", 16.));
            let i=e.choice;
            if let Some(z)=e.model.zones.get(i).filter(|z|z.floor==e.floor) {
                ui.label(bold(&z.name,16.).color(TEAL));
                ui.label(txt(format!("{} · Planmodell", z.usage)));
                ui.label(txt(format!(
                    "Boden {} m² · Höhe {} m · Luft {} m³",
                    dec(z.area, 2),
                    dec(z.height, 2),
                    dec(z.volume, 2)
                )));
                if (z.volume - z.area * z.height).abs() > 1e-5 {
                    ui.label(txt("Treppenöffnungen mindern die Bodenfläche. Für das Luftvolumen zählen auch der Raum über der Treppe und die gewählte Dachform."));
                }
                for f in e.model.faces.iter().filter(|f| f.from == i) {
                    let to = f.to.map_or("außen", |j| e.model.zones[j].name.as_str());
                    if ui.link(format!("W{} · {to}",f.wall)).on_hover_text("Wand im Modell zeigen").clicked(){
                        e.zeige=Some((z.floor,f.wall));
                    }
                    ui.label(txt(format!(
                        "{} m² brutto · {} m² opak · {}°",
                        dec(f.gross, 2),
                        dec(f.opaque, 2),
                        dec(f.plan_angle_deg, 0)
                    )));
                    for o in &f.openings {
                        if ui.link(format!("{} {} · {} m²",crate::app::name(o.kind),o.id,dec(o.area,2))).on_hover_text("Öffnung im Modell zeigen").clicked(){
                            e.zeige=Some((z.floor,o.id));
                        }
                    }
                }
                for f in e.model.horizontal.iter().filter(|f| f.from == i) {
                    let to = f.to.map_or(
                        if f.junction {
                            "Wandanschluss"
                        } else {
                            "außen"
                        },
                        |j| e.model.zones[j].name.as_str(),
                    );
                    ui.label(txt(format!(
                        "{} · {to} · {} m²",
                        if f.top { "Decke" } else { "Boden" },
                        dec(f.area, 2)
                    )));
                }
                ui.separator();
            }
            ui.label(bold("Prüfung der Wandachsen", 14.));
            if e.model.gaps.is_empty() {
                ui.label(txt(
                    "Die Wandachsen schließen sich. Raum für Details auswählen.",
                ));
            }
            for q in &e.model.gaps {
                ui.label(
                    bold(
                        format!(
                            "{} · {} ({:.2} / {:.2}) m",
                            e.base.as_ref().map_or_else(||name(q.floor),|(_,b)|b.level_name(q.floor)),
                            q.wall.map_or("Raum".into(), |x| format!("W{x}")),
                            q.position.x,
                            q.position.y
                        ),
                        12.,
                    )
                    .color(RED),
                );
                ui.label(txt(&q.reason));
                if let Some(id)=q.wall {if ui.small_button(format!("W{id} im Modell zeigen")).clicked(){e.zeige=Some((q.floor,id));}}
            }
            ui.separator();
            ui.label(txt("Winkel ab Planoben im Uhrzeigersinn. Flächen auf Wandachsen, Böden und Decken auf Innenkanten. Die Höhen folgen dem Geschoss."));
        }
        1 => {
            let mask=(!e.model.parts.is_empty()).then(||e.model.thermal_inputs());
            if let Some(fields)=mask{
                ui.label(bold(format!("{} Bauteile zugeordnet",e.model.parts.assignments.len()),15.).color(TEAL));
                ui.label(txt(if fields.contains(&true){"Nur fehlende Hüllwerte ergänzen."}else{"Die Hüllwerte kommen aus der Bauteilbibliothek."}));
                ui.separator();
            }
            if mask.is_none_or(|fields|fields.contains(&true)){group(ui,&mut e.draft,0,mask);}
            for k in 1..3 {group(ui, &mut e.draft, k,None);}
        }
        2 => {
            group(ui, &mut e.draft, 3,None);
            ui.label(txt("Nord 0° liegt oben. Bei 90° liegt Norden rechts. Länge östlich von Greenwich positiv. UTC-Versatz einschließlich Sommerzeit eingeben."));
        }
        _ => {
            group(ui, &mut e.draft, 4,None);
            ui.label(txt("Nur bestätigte Systemgruppen. Luftkanäle rechteckig, Rohre rund. Für das Rohr zählt die erste Maßangabe als Innendurchmesser."));
        }
    }
}
fn diagram(ui: &mut Ui, e: &mut Editor, h: f32) {
    let m = &e.model;
    let fach = e.ist_bauphysik();
    let sinn = if fach { Sense::click_and_drag() } else { Sense::click() };
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), h), sinn);
    let p = ui.painter_at(r);
    p.rect_filled(r, 8., PAPER);
    let Some((d, b)) = &e.base else {
        return;
    };
    let d = b.house.as_ref().map_or(d, |x| x.doc(d, e.floor));
    let walls: Vec<_> = d
        .items
        .iter()
        .filter(|i| i.kind == crate::kern::Kind::Wall)
        .collect();
    if walls.is_empty() {
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            "Wände zu einer Zone schließen",
            sem(15.),
            SUB,
        );
        return;
    }
    let mut bounds = Rect::NOTHING;
    for w in &walls {
        for a in [w.a, w.b] {
            bounds.extend_with(pos2(a.x as f32, a.y as f32));
        }
    }
    let zone = m.zones.get(e.choice).filter(|z| z.floor == e.floor);
    let (mitte, scale) = if fach {
        let wahl = zone.filter(|z| !z.contour.is_empty()).map(|z| {
            let mut k = Rect::NOTHING;
            for a in &z.contour {
                k.extend_with(pos2(a.x as f32, a.y as f32));
            }
            (e.floor, e.choice, k)
        });
        e.fachansicht.karte.abbildung(&response, bounds, wahl)
    } else {
        let scale = ((r.width() - 84.) / bounds.width().max(0.1))
            .min((r.height() - 54.) / bounds.height().max(0.1));
        (bounds.center(), scale)
    };
    let tr = |a: Pt| r.center() + (pos2(a.x as f32, a.y as f32) - mitte) * scale;
    let mut gewaehlt = None;
    if let Some(pos) = response.interact_pointer_pos().filter(|_|scale>0. && response.clicked() && !response.double_clicked()) {
        let q=mitte+(pos-r.center())/scale;
        let punkt=Pt::new(q.x as f64,q.y as f64);
        if let Some(i)=m.zones.iter().position(|z|z.floor==e.floor && crate::gelaende::contains_path(&z.contour,&[punkt])){
            gewaehlt = Some(i);
        }
    }
    let sun = if e.tab == 2 {
        e.current().and_then(|r| r.sun.as_ref().ok())
    } else {
        None
    };
    for (i, z) in m
        .zones
        .iter()
        .enumerate()
        .filter(|(_, z)| z.floor == e.floor)
    {
        let color = if i == e.choice { SOFT } else { WHITE };
        for tri in crate::platte::dreiecke(&z.contour) {
            p.add(Shape::convex_polygon(
                tri.map(tr).to_vec(),
                color,
                Stroke::NONE,
            ));
        }
        let a = tr(z.center);
        // Kleine Zonen vollständig lesbar lassen. Das Raumverzeichnis enthält alle Maße.
        let platz = z.contour.iter().map(|q| tr(*q)).fold(Rect::NOTHING, |mut r, q| {r.extend_with(q); r});
        if fach && r.shrink(7.).contains(a) && ((platz.width() > 43. && platz.height() > 20.) || i == e.choice) {
            let kurz = z.name.split(" · ").nth(1).unwrap_or(&z.name);
            let font = sem(if scale < 33. { 11. } else { 13. });
            let farbe = if i == e.choice { TEAL } else { SUB };
            let name = p.layout_no_wrap(kurz.to_owned(), font, farbe);
            let zwei = platz.width() > 96. && platz.height() > 70.;
            if name.size().x + 8. <= platz.width() || i == e.choice {
                let oben = a - name.size() * 0.5 - vec2(0., if zwei { 8. } else { 0. });
                p.galley(oben, name, farbe);
                if zwei {
                    p.text(a + vec2(0., 8.), Align2::CENTER_CENTER,
                        format!("{} m²", dec(z.area, 2)), FontId::proportional(11.), farbe);
                }
            }
        } else if !fach && ((scale > 21. && platz.width() > 68. && platz.height() > 24.) || i==e.choice) {
            p.text(
                a,
                Align2::CENTER_CENTER,
                if i==e.choice {z.name.split(" · ").nth(1).unwrap_or(&z.name).to_owned()}else{format!("{} m³", dec(z.volume, 1))},
                sem(if scale < 33. { 11. } else { 13. }),
                if i == e.choice { TEAL } else { SUB },
            );
        }
    }
    if fach {
        if let Some(z) = zone {
            planbild::treppen(&p, r, &z.stair_openings, tr);
            for s in m.schaechte.iter().filter(|s| m.zones[s.raum].floor == e.floor) {
                if let Some(q) = b.erschliessung.schaechte.get(&s.schacht) {
                    planbild::schacht(&p, r, &q.angabe.kontur, tr, s.raum == e.choice);
                }
            }
        }
    }
    for w in &walls {
        p.line_segment(
            [tr(w.a), tr(w.b)],
            Stroke::new((w.thick as f32 * scale).clamp(2., 11.), NAVY),
        );
    }
    let aktiv = e.fach.as_ref().and_then(|a| a.oeffnung());
    let zeiger = response.hover_pos().filter(|_| fach && !response.dragged());
    let mut treffer = None;
    let mut mass = None;
    let mut abstand = 7.;
    // Eine Tür hat zwei Raumseiten. Die gewählte Seite wird zuletzt
    // gezeichnet, damit der Nachbar ihre Markierung nicht überdeckt.
    let ebene = m.faces.iter().filter(|f| m.zones[f.from].floor == e.floor);
    for f in ebene.clone().filter(|f| f.from != e.choice)
        .chain(ebene.filter(|f| f.from == e.choice)) {
        if f.from == e.choice && (e.tab <= 1 || e.ist_bauphysik()) {
            let offset = vec2(-f.outward.x as f32, -f.outward.y as f32)
                * (f.thickness as f32 * scale / 2. + 2.);
            p.line_segment(
                [tr(f.a) + offset, tr(f.b) + offset],
                Stroke::new(2f32, TEAL),
            );
        }
        for o in &f.openings {
            let a = tr(o.a);
            let b = tr(o.b);
            if fach && f.from == e.choice && aktiv == Some(o.id) {
                let typ = if o.kind == crate::kern::Kind::Window { "F" } else { "T" };
                let text = format!("{typ}{} · {} m", o.id, dec(o.a.dist(o.b), 3));
                let n = vec2(f.outward.x as f32, f.outward.y as f32);
                mass = Some((a, b, n, text));
            }
            if let Some(pos) = zeiger {
                let achse = b - a;
                let t = (pos - a).dot(achse) / achse.length_sq().max(0.01);
                let distanz = pos.distance(a + achse * t.clamp(0., 1.));
                if distanz < abstand || (distanz == abstand && f.from == e.choice) {
                    treffer = Some((f, o));
                    abstand = distanz;
                }
            }
            let col = match sun {
                Some(s) if s.windows.iter().any(|v| v.id == o.id && v.site_m2 > 0.) => GOLD,
                Some(_) => EDGE,
                None if f.from == e.choice && aktiv == Some(o.id) => GOLD,
                None => Color32::from_rgb(56, 180, 192),
            };
            p.line_segment(
                [a, b],
                Stroke::new((f.thickness as f32 * scale).clamp(3., 11.), col),
            );
        }
    }
    if fach {
        planbild::massleiste(&p, r, scale);
        if let Some((a, b, n, text)) = mass {
            planbild::oeffnung(&p, r, a, b, n, &text);
        }
    }
    for g in m.gaps.iter().filter(|g| g.floor == e.floor) {
        if fach && g.an_teilwand(&m.teilwaende, &m.zones) {
            continue;
        }
        p.circle_filled(tr(g.position), 6., RED);
        p.circle_filled(tr(g.position), 2.5, WHITE);
        if treffer.is_none() && zeiger.is_some_and(|pos| pos.distance(tr(g.position)) <= 8.) {
            let info = g.wall.map_or_else(|| g.reason.clone(), |wand| format!("W{wand} · {}", g.reason));
            response.clone().on_hover_text(info);
        }
    }
    if let Some(s) = sun {
        let at = r.right_top() + vec2(-35., 35.);
        let north = sonne::rotate(0., 1., s.north_deg);
        let n = vec2(north.x as f32, north.y as f32);
        p.arrow(at, n * 19., Stroke::new(2f32, NAVY));
        p.text(at + n * 28., Align2::CENTER_CENTER, "N", sem(11.), NAVY);
        let a = r.left_bottom() + vec2(43., -44.);
        let dir = vec2(s.shadow.x as f32, s.shadow.y as f32);
        if dir.length() > 1e-6 {
            p.arrow(a, dir.normalized() * 32., Stroke::new(3f32, GOLD));
        }
        p.circle_filled(a, 3., GOLD);
    }
    if let Some((f, o)) = treffer {
        let typ = if o.kind == crate::kern::Kind::Window { "F" } else { "T" };
        let titel = format!("{typ}{} · W{} · {} × {} m", o.id, f.wall, dec(o.a.dist(o.b), 2), dec(o.height, 2));
        if !response.double_clicked() && response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(titel).clicked() {
            if let Some(fach) = &mut e.fach {
                match fach.am_plan(&m.zones[f.from].id, f.wall, o.id, &o.token) {
                    Ok(()) => {
                        e.choice = f.from;
                        e.error.clear();
                        e.fachansicht.solo = false;
                    }
                    Err(grund) => e.error = grund,
                }
            }
        }
    } else if let Some(i) = gewaehlt {
        e.waehle_zone(i);
    }
}
// Ergebnisse
fn output(ui: &mut Ui, e: &mut Editor, h: f32) {
    if e.tab==5{return junction_list(ui,e);}
    if e.tab == 4 {
        return differences(ui, e);
    }
    let current = e.current();
    if e.tab == 0 {
        let m = &e.model;
        let rooms = m.zones.iter().filter(|z| z.floor == e.floor).count();
        let vol = m
            .zones
            .iter()
            .filter(|z| z.floor == e.floor)
            .map(|z| z.volume)
            .sum::<f64>();
        let surface = m
            .faces
            .iter()
            .filter(|f| f.to.is_none() && m.zones[f.from].floor == e.floor)
            .map(|f| f.gross)
            .sum::<f64>();
        numbers(
            ui,
            [
                ("Zonen", rooms.to_string()),
                ("Raumvolumen", format!("{} m³", dec(vol, 1))),
                ("Außenwand brutto", format!("{} m²", dec(surface, 1))),
            ],
        );
        ui.add_space(9.);
        let liste=if e.liste_frei{0.}else{(h*0.23).clamp(72.,300.)};
        diagram(ui,e,(h-liste-166.).max(154.));
        ui.label(txt("Petrol markiert die gewählte Zone. Rote Punkte zeigen offene Stellen. Hüllflächen aus dem Grundriss, freie Körper nur für Schatten."));
        if !e.liste_frei {auswahl::raumliste(ui,e,liste);}
        return;
    }
    let Some(run) = current else {
        let stale = !e.draft.model_hash.is_empty();
        ui.label(
            bold(
                if stale {
                    "Ergebnis veraltet"
                } else {
                    "Eingaben prüfen"
                },
                19.,
            )
            .color(if stale { RED } else { NAVY }),
        );
        ui.label(txt("Quelle, Version und Werte rechts eingeben. Alternativ die synthetischen Beispieldaten laden und danach berechnen."));
        if e.tab == 2 {
            diagram(ui, e, h - 102.);
        }
        return;
    };
    match e.tab {
        1 => match &run.heat {
            Err(msg) => note(ui, msg),
            Ok(q) => {
                let [a, b] = &q.variants;
                let delta = a.energy_kwh - b.energy_kwh;
                ui.label(bold("Transmission im Nutzungszeitraum", 17.));
                ui.label(txt("Gesamtes Gebäude · alle Geschosse"));
                ui.add_space(8.);
                if q.bound{
                    numbers(ui,[
                        ("Mittlerer U-Wert Wand",format!("{} W/(m²K)",dec(a.u_w_m2k,3))),
                        ("Hülle",format!("{} W/K",dec(a.h_w_k,2))),
                        ("Verlust",format!("{} kWh",dec(a.energy_kwh,1)))]);
                    ui.label(txt("Alle Außenwände sind zugeordnet. Die Dämmvarianten A und B sind hier inaktiv."));
                }else{
                numbers(
                    ui,
                    [
                        ("Variante A", format!("{} kWh", dec(a.energy_kwh, 2))),
                        ("Variante B", format!("{} kWh", dec(b.energy_kwh, 2))),
                        ("Differenz A − B", format!("{} kWh", dec(delta, 2))),
                    ],
                );
                ui.add_space(12.);
                ui.label(txt("Differenz aus ungerundeten Werten · alle Geschosse"));
                Grid::new("Variantenvergleich").striped(true).spacing([16.,5.]).show(ui,|ui|{
                    for s in ["Größe","A","B","A − B"]{ui.label(bold(s,13.));}
                    ui.end_row();
                    for (n,x,y,d) in [("Dämmung [mm]",a.mm,b.mm,1),("U [W/(m²K)]",a.u_w_m2k,b.u_w_m2k,3),("H [W/K]",a.h_w_k,b.h_w_k,2),("Verlust [kWh]",a.energy_kwh,b.energy_kwh,2)]{
                        ui.label(n);ui.label(dec(x,d));ui.label(dec(y,d));ui.label(bold(dec(x-y,d),13.).color(TEAL));ui.end_row();
                    }
                });
                ui.add_space(10.);
                let max = a.energy_kwh.max(b.energy_kwh).max(0.01);
                for (n, x, col) in [("A", a, SUB), ("B", b, TEAL)] {
                    ui.label(
                        bold(
                            format!(
                                "{n}   {} mm Dämmung   ·   U {} W/(m²K)   ·   {} W/K",
                                dec(x.mm, 1),
                                dec(x.u_w_m2k, 3),
                                dec(x.h_w_k, 1)
                            ),
                            13.,
                        )
                        .color(col),
                    );
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 17.), Sense::hover());
                    ui.painter().rect_filled(r, 4., PAPER);
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            r.min,
                            vec2(r.width() * (x.energy_kwh / max) as f32, r.height()),
                        ),
                        4.,
                        col,
                    );
                    ui.add_space(7.);
                }
                }
                if q.assigned>0{ui.label(txt(format!("{} Zuordnungen · Bauteilwerte haben Vorrang. Offene Werte kommen aus den Hülleneingaben.",q.assigned)));}
                ui.label(bold(
                    format!("{} Kelvin-Stunden · alle Geschosse", dec(q.degree_hours, 0)),
                    14.,
                ));
                ui.label(txt(format!(
                    "Wand netto {} m² · Fenster {} m² · Türen {} m²",
                    dec(q.wall, 2),
                    dec(q.window, 2),
                    dec(q.door, 2)
                )));
                ui.label(txt(format!(
                    "Boden {} m² · Dach {} m²",
                    dec(q.floor, 2),
                    dec(q.roof, 2)
                )));
                ui.separator();
                ui.label(txt("Verlust = Summe aus U × Fläche × Temperaturdifferenz × Stunden. Beide Fälle verwenden dasselbe Außenmittel, auch an Boden und Dach."));
                ui.label(txt("Dachflächen horizontal projiziert. Ohne Lüftung, Speicher, Wärmebrücken oder Gewinne. Kein Heizbedarfsnachweis."));
            }
        },
        2 => {
            match &run.sun {
                Err(msg) => {
                    if let Ok(stand) = &run.rechenstand {
                        if let Ok(l) = rechenstand::lauf(stand, "sonnenstand") {
                            ui.label(bold(format!("Sonnenhöhe {}° · Azimut ab Nord {}°",
                                dec(l.werte["hoehe"].0,1), dec(l.werte["azimut"].0,1)),15.));
                        }
                    }
                    note(ui, msg);
                    return;
                }
                Ok(s) => {
                    numbers(
                        ui,
                        [
                            ("Sonnenhöhe", format!("{}°", dec(s.altitude_deg, 1))),
                            ("Azimut ab Nord", format!("{}°", dec(s.azimuth_deg, 1))),
                            (
                                "Stabschatten",
                                format!("{} m", dec(s.shadow.dist(Pt::default()), 2)),
                            ),
                        ],
                    );
                    ui.label(
                        bold(
                            format!(
                                "Direkte Sonne am Fenster · {} m² ohne / {} m² mit Umgebung",
                                dec(s.clear_m2, 2),
                                dec(s.site_m2, 2)
                            ),
                            13.,
                        )
                        .color(TEAL),
                    );
                    if s.reference_triangles == 0 {
                        ui.label(txt(
                            "Keine sichtbare Standortreferenz. Beide Fälle sind identisch.",
                        ));
                    }
                    ui.label(txt("Alle Ebenen. Sonnenstand über Deklination und Zeitgleichung. Je Fensterfeld 3 × 3 Strahlen gegen opake Hüllkörper und sichtbare Standortflächen. Keine Lux-Berechnung."));
                }
            }
            diagram(ui, e, (h - 177.).max(184.));
            ui.label(txt("Gold markiert direkt besonnte Öffnungen. Der Pfeil links zeigt die Schattenrichtung."));
            if let Some(Ok(s)) = e.current().map(|r| &r.sun) {
                for v in s
                    .windows
                    .iter()
                    .filter(|v| e.model.zones[v.zone].floor == e.floor)
                {
                    ui.label(txt(format!(
                        "F{} · {} m² direkt von {} m²",
                        v.id,
                        dec(v.site_m2, 2),
                        dec(v.area_m2, 2)
                    )));
                }
            }
        }
        _ => {
            ui.label(bold("Druckverlust je Flussweg", 17.));
            ui.label(txt("A mit den gezeichneten Maßen, B mit geänderten Abmessungen. Die Entnahmen bleiben gleich. Wege ab Zentrale, Werte in Pa."));
            match &run.flow {
                Err(msg) => note(ui, msg),
                Ok(groups) => {
                    for (name, rows) in groups {
                        ui.add_space(8.);
                        ui.label(bold(name, 14.).color(TEAL));
                        match rows {
                            Err(msg) => {
                                // Eine Übergangsströmung kann nur eine der beiden
                                // Varianten oder einen einzelnen Abgang betreffen.
                                if let (Some(ids), Ok(stand)) = (e.netze.strecken.get(name), &run.rechenstand) {
                                    for &id in ids {
                                        for v in ["a","b"] {
                                            let titel = format!("#{} · {}", id, v.to_uppercase());
                                            match rechenstand::lauf(stand, &stroemung::kennung(id,v)) {
                                                Ok(l) => { ui.label(txt(format!("{titel} · Strecke {} Pa · Weg {} Pa",
                                                    dec(l.werte["strecke"].0,2), dec(l.werte["weg"].0,2)))); }
                                                Err(grund) => note(ui, &format!("{titel} · {grund}")),
                                            }
                                        }
                                    }
                                } else {
                                    note(ui,msg);
                                }
                            }
                            Ok(rows) => {
                                for row in rows {
                                    let x = &row.model;
                                    let [a, b] = &row.computed;
                                    ui.label(bold(
                                        format!(
                                            "#{}   {} m   ·   {} {}   ·   {} / {} m/s",
                                            x.id,
                                            dec(x.length_m, 2),
                                            dec(x.design, 1),
                                            x.unit,
                                            dec(a.velocity_m_s, 2),
                                            dec(b.velocity_m_s, 2)
                                        ),
                                        13.,
                                    ));
                                    ui.label(txt(format!(
                                        "Strecke {} / {} Pa    ·    Weg {} / {} Pa",
                                        dec(a.section_pa, 2),
                                        dec(b.section_pa, 2),
                                        dec(a.path_pa, 2),
                                        dec(b.path_pa, 2)
                                    )));
                                }
                            }
                        }
                    }
                }
            }
            ui.separator();
            ui.label(txt("Darcy-Weisbach mit hydraulischem Durchmesser. Re unter 2 300 mit 64/Re, ab 4 000 iterativ nach Colebrook. Übergangsbereich offen. Feste Entnahmen ohne Netzabgleich, geodätischen Druck oder Geräte. Gegenrechnung durch Fachplanung ausstehend."));
        }
    }
}
impl Plan {
    pub(crate) fn analyse_abgleichen(&mut self) {
        if self.analysis.open && !self.analysis.pending() {
            let tab = self.analysis.tab;
            let schritt = self.analysis.protokoll.schritt.clone();
            *self.analysis = Editor::start(&self.doc, &self.book);
            self.analysis.tab = tab;
            self.analysis.protokoll.schritt = schritt;
        }
    }

    pub fn open_analysis(&mut self) {
        if self.analysis.fach.is_some() {
            self.analysis.open=true;
            self.analysis.tab=BAUPHYSIK;
            self.analysis.fachansicht.im_plan = false;
        } else if !self.analysis.open {
            *self.analysis = Editor::start(&self.doc, &self.book);
            if let Some(id) = self.sel { self.analysis.am_objekt(id); }
        }
    }
    pub fn analysis_ui(&mut self, c: &Context) {
        if !self.analysis.open {
            return;
        }
        let mut e = std::mem::take(&mut self.analysis);
        if e.base.is_none() {
            *e = Editor::start(&self.doc, &self.book);
        }
        if e.fach.is_some() {
            e.tab = BAUPHYSIK;
        }
        let mut close = false;
        let mut parts = false;
        let mut discard = false;
        let mut apply = false;
        let mut im_plan = false;
        auswahl::extrafenster(c,&mut e,&self.title);
        let w = crate::bereich::arbeitsbreite(c, 626.);
        let h = crate::bereich::hoehe(c, eframe::egui::Id::new("lokale_studien"), 222., 208.);
        let modal=crate::bereich::show(c, eframe::egui::Id::new("lokale_studien"),|ui|{
            ui.set_width(w);
            let (kopf, zusatz) = if e.ist_bauphysik() {
                ("Bauphysik", "Planmodell und Entwurfsrechnung")
            } else {
                ("Analyse", "Energie · Planmodell und Entwurfsrechnung")
            };
            let zusatz = if e.ist_bauphysik() && w < 805. { "" } else { zusatz };
            crate::rahmen::arbeitsraum::leiste(ui,kopf,zusatz,|ui|{
                close=crate::bedienung::key(ui,30.,29.,"close","",false,false).clicked();
                if !c.embed_viewports() && (e.tab<=1 || e.ist_bauphysik()){
                    ui.toggle_value(&mut e.liste_frei,"Räume im Zweitfenster");
                }
                if e.ist_bauphysik() && e.fach.is_some() {
                    e.fachansicht.schalter(ui, w);
                    im_plan = e.modellknopf(self, ui);
                }
            });
            ui.horizontal_wrapped(|ui|{
                for (i,t) in ["Zonen","Hülle und Nutzung","Sonnenlicht","Luft und Wasser","Änderungen","Anschlüsse","Bauphysik","Rechenstand"].iter().enumerate(){
                    let tab = ui.add_enabled(e.fach.is_none() || i == BAUPHYSIK, SelectableLabel::new(e.tab == i, *t))
                        .on_disabled_hover_text("Zuerst die Bauphysik übernehmen oder verwerfen.");
                    if i == PROTOKOLL && crate::fensterprobe::size().is_some() {
                        c.data_mut(|d| d.insert_temp(Id::new("analyse.rechenstand"),tab.rect.center()));
                    }
                    if tab.clicked() {
                        e.error.clear();
                        e.message.clear();
                        if i == BAUPHYSIK {
                            e.fach_oeffnen(true, self.sel);
                        } else {
                            e.tab = i;
                        }
                    }
                }
            });
            ui.separator();
            if e.tab == BAUPHYSIK {
                if !e.error.is_empty(){note(ui,&e.error);}
                if e.anderungen() {
                    ui.label("Die Analyse enthält noch Änderungen. Zuerst übernehmen oder verwerfen.");
                    if ui.button("Zurück zu Hülle und Nutzung").clicked(){ e.tab=1; }
                } else {
                    discard = e.fach_zeigen(self,ui,w,h);
                }
                return;
            }
            if e.tab==4||e.review.busy(){e.review.refresh(c,&e.model,&e.draft);}
            ui.horizontal(|ui|{
                let count=self.book.house.as_ref().map_or(1,|b|b.levels.len());
                if e.tab<=2{
                    ComboBox::from_id_salt("analyse_geschoss").selected_text(self.book.level_name(e.floor)).width(75.).show_ui(ui,|ui|{
                        for ix in 0..count{if ui.selectable_value(&mut e.floor,ix,self.book.level_name(ix)).clicked(){e.choice=e.model.zones.iter().position(|v|v.floor==ix).unwrap_or(0);}}
                    });
                }
                if w>=850. {
                    ui.label(txt(format!("Modell {} · {} Zonen",&e.model.fingerprint[..8],e.model.zones.len())));
                }else{
                    ui.toggle_value(&mut e.eingaben_klein,if e.tab == PROTOKOLL { "Details" } else { "Eigenschaften" });
                }
                if !e.model.gaps.is_empty(){ui.label(bold(format!("{} offen",e.model.gaps.len()),12.).color(RED));}
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if ui.button("JSON exportieren").clicked(){match e.save(){Ok(m)=>{e.message=m;e.error.clear();},Err(msg)=>e.error=msg}}
                    if e.tab==4{
                        if e.review.busy(){
                            ui.spinner();
                            if ui.button("Vorschlag verwerfen").clicked(){e.review.cancel();}
                        }else if ui.add_enabled((1..=24).contains(&e.review.list.rows.len()),Button::new("Lokal priorisieren")).on_hover_text("Lokaler Agent ordnet bis zu 24 Änderungen. Keine Modelländerung.").clicked(){
                            e.review.start(c,self);
                        }
                    }else if e.tab!=PROTOKOLL && ui.button("Beispieldaten einsetzen").on_hover_text("Ersetzt alle Eingaben im Entwurf. Das Gebäudemodell bleibt unverändert.").clicked(){
                        let sample=Settings::example();e.draft.groups=sample.groups;e.draft.date=sample.date;e.error.clear();e.message.clear();if e.tab==0{e.tab=1;}
                    }
                    if ui.button("Zurücksetzen").on_hover_text("Eingaben auf den bestätigten Stand zurücksetzen").clicked(){*e=Editor::start(&self.doc,&self.book);}
                });
            });
            if e.tab == PROTOKOLL { e.vorschau(); }
            ui.add_space(6.);
            ui.horizontal_top(|ui|{
                for right in [false,true]{
                    let seite=crate::rahmen::arbeitsraum::breite(ui,2,(w*0.22).clamp(354.,460.),312.,w*0.49);
                    if right && w>=850.{crate::rahmen::arbeitsraum::griff(ui,2,h,seite,true);}
                    if w<850. && right!=e.eingaben_klein{continue}
                    let width=if w<850.{w}else if right{seite}else{w-seite-6.-2.*ui.spacing().item_spacing.x};
                    ui.allocate_ui_with_layout(vec2(width,h),Layout::top_down(Align::Min),|ui|{
                        ScrollArea::vertical().id_salt(("studie",e.tab,right,if e.tab==0 && right {Some(e.choice)}else{None})).max_height(h).auto_shrink([false,false]).show(ui,|ui|{
                            ui.set_width(width-20.);
                            if e.tab == PROTOKOLL {
                                if right { e.details(ui,self); } else { e.protokoll_liste(ui,w); }
                            } else if right{
                                if e.tab==1{
                                    ui.label(bold("Eingaben · gesamtes Gebäude",15.).color(TEAL));
                                    ui.label(txt("Werte und Quelle eintragen, dann berechnen. Übernehmen schreibt den Entwurf ins Projekt."));
                                    ui.separator();
                                }
                                inspector(ui,&mut e,self);
                            }else if e.tab==1 {
                                let modell=|ui:&mut Ui,e:&mut Editor,hoch:f32|{
                                    if let Some(z)=e.model.zones.get(e.choice).filter(|z|z.floor==e.floor) {
                                        ui.label(bold(format!("{} · {} m² · {} m³",z.name,dec(z.area,2),dec(z.volume,2)),14.).color(TEAL));
                                    }
                                    diagram(ui,e,hoch);
                                };
                                if width>1000. {
                                    ui.columns(2,|sp|{
                                        let liste = if e.liste_frei{0.}else{(h * 0.30).clamp(120., 360.)};
                                        modell(&mut sp[0], &mut e, (h - liste - 130.).max(184.));
                                        if !e.liste_frei{auswahl::raumliste(&mut sp[0], &mut e, liste);}
                                        output(&mut sp[1], &mut e, h);auswahl::raumbezug(&mut sp[1],&mut e);
                                    });
                                }else{
                                    modell(ui,&mut e,(h*0.42).max(145.));
                                    output(ui,&mut e,h);auswahl::raumbezug(ui,&mut e);
                                    if !e.liste_frei{auswahl::raumliste(ui,&mut e,180.);}
                                }
                            }else{output(ui,&mut e,h);}
                        });
                    });
                }
            });
            if e.tab == BAUPHYSIK { c.request_repaint(); return; }
            ui.separator();
            let (msg,color)=e.hint();
            ui.label(txt(msg).color(color));
            ui.horizontal(|ui|{
                if e.tab==1{
                    if ui.add_enabled(!e.pending(),Button::new("Bauteilbibliothek")).on_disabled_hover_text("Zuerst die Eingaben übernehmen oder verwerfen.").clicked(){parts=true;}
                }else if w>=850.{ui.label(txt("Entwurfsrechnung · kein Nachweis"));}
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    apply=ui.add_enabled_ui(e.pending(),|ui|button(ui,134.,"Übernehmen",true)).inner.clicked();
                    if button(ui,125.,"Berechnen",false).clicked(){if let Err(msg)=e.calculate(){e.error=msg;}}
                    discard=button(ui,119.,if e.pending(){"Verwerfen"}else{"Schließen"},false).clicked();
                });
            });
        });
        if let Some(id) = e.strecke.take() {
            if e.pending() {
                e.error = "Bitte offene Eingaben vor dem Wechsel übernehmen oder verwerfen.".into();
            } else if let Err(grund) = self.netzstrecke_zeigen(id) {
                e.error = grund;
            } else {
                return;
            }
        }
        if let Some((geschoss,id))=e.zeige.take(){
            if e.pending() {
                e.error="Bitte offene Eingaben vor dem Wechsel übernehmen oder verwerfen.".into();
            } else if self.objekt_zeigen(geschoss,Some(id),true){
                return;
            } else {
                e.error="Das Bauteil kann gerade nicht gezeigt werden. Bearbeitung oder Objektbezug prüfen.".into();
            }
        }
        if parts{self.open_parts();return}
        if discard {
            return;
        }
        if close || modal.should_close() {
            if !e.pending() {
                return;
            }
            e.error = if e.fach.is_some() {
                "Vor dem Wechsel die Bauphysik übernehmen oder ausdrücklich verwerfen."
            } else {
                "Bitte die Vorschau übernehmen oder verwerfen."
            }.into();
        } else if apply {
            match e.apply(self) {
                Ok(()) => return,
                Err(msg) => e.error = msg,
            }
        }
        self.analysis = e;
        if im_plan && !self.bauphysik_im_modell() {
            self.analysis.error = "Modell und Fachauswahl prüfen. Die Eingaben bleiben erhalten.".into();
        }
    }
}


fn junction_list(ui:&mut Ui,e:&mut Editor){
    let g=&e.model.joints;
    numbers(ui,[("Anschlüsse",g.lines.len().to_string()),("Länge",format!("{} m",dec(g.length(),2))),("Prüfen",(g.issues.len()+e.model.gaps.len()).to_string())]);
    note(ui,"Wandachsen und lichte Höhen · Für Kennwerte die gewählte Linie in der Bauphysik öffnen.");
    for q in &g.issues{ui.colored_label(RED,q);}
    for q in &e.model.gaps{ui.colored_label(RED,&q.reason);}
    ui.separator();
    for (i,l) in g.lines.iter().enumerate(){
        ui.horizontal(|ui|{
            if ui.selectable_label(i==e.joint,format!("{:03}   {}   ·   {}",i+1,l.kind.name(false),l.label())).clicked(){e.joint=i;}
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                ui.label(bold(format!("{} m",dec(l.metres,2)),13.).color(TEAL));
                if let Some(s)=e.model.shell.levels.get(l.floor){ui.label(txt(&s.name));}
            });
        });
    }
}
fn junction_inputs(ui:&mut Ui,e:&mut Editor,p:&Plan){
    let m=&e.model;
    if let Some(l)=m.joints.lines.get(e.joint){
        ui.label(bold(format!("{} · {} m",l.kind.name(false),dec(l.metres,2)),16.).color(NAVY));
        ui.label(&l.label());
        for p in [l.a,l.b]{ui.monospace(format!("X {:.2}   Y {:.2}   Z {:.2}",p[0],p[1],p[2]));}
        for &i in &l.zones{ui.label(&m.zones[i].name);}
        for k in &l.parts{if let Some(v)=m.parts.assignments.get(k){ui.label(txt(v));}}
        if ui.add_enabled(!e.anderungen(), Button::new("In der Bauphysik öffnen"))
            .on_disabled_hover_text("Die Randbedingungen zuerst übernehmen oder verwerfen.")
            .on_hover_text("Raum, Bauteile und Lage der Linie im aktuellen Modell prüfen")
            .clicked()
        {
            if let Err(grund) = e.fach_am_anschluss(p) { e.error = grund; }
            return;
        }
    }
    ui.separator();
    ui.label(bold("Thermische Hülle",15.).color(NAVY));
    let old=e.draft.boundary.clone();let b=&mut e.draft.boundary;
    ui.radio_value(&mut b.insulated_roof,None,"Horizontale Decke");
    for r in m.shell.bodies.iter().filter(|v|v.kind=="roof"){
        ui.radio_value(&mut b.insulated_roof,Some(r.id.clone()),format!("{} · {:.1}°",r.name,r.pitch));
    }
    note(ui,"Geneigtes Dach nur bei vollständig überdeckten Räumen ohne Durchbrüche. Weitere Volumenkörper bleiben Referenzgeometrie.");
    ui.collapsing("Unbeheizte Räume",|ui|{
        for z in &m.zones{
            let mut active=b.unheated.contains(&z.id);
            if ui.checkbox(&mut active,&z.name).changed(){if active{b.unheated.insert(z.id.clone());}else{b.unheated.remove(&z.id);}}
        }
    });
    ui.collapsing("Erdberührte Außenwände",|ui|{
        let mut seen=std::collections::BTreeSet::new();
        for f in m.faces.iter().filter(|f|f.to.is_none()&&seen.insert(f.wall)){
            let mut active=b.buried.contains(&f.wall);
            if ui.checkbox(&mut active,format!("W-{:02} · {}",f.wall,m.zones[f.from].name)).changed(){if active{b.buried.insert(f.wall);}else{b.buried.remove(&f.wall);}}
        }
    });
    note(ui,"Raumtemperaturen und Erdkontakt wirken in der dynamischen Energiebilanz der Bauphysik.");
    if !b.empty()&&ui.button("Randbedingungen löschen").clicked(){*b=Default::default();}
    if *b!=old{
        if let Some((d,prior))=&e.base{
            let mut book=prior.clone();book.analysis=e.draft.clone();
            e.model=rechenstand::planmodell(d,&book);e.run=None;e.error.clear();e.message.clear();
        }
    }
}
