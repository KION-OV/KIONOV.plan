//! Eine gespeicherte Schnittebene im EG. Geometrie und Planausgabe folgen dem Modell.
use crate::{
    app::*,
    detail::*,
    kern::*,
    papier::{escape, Bild},
    schnitt::{berechne, Profil},
    schnittbild::zeichne,
};
use eframe::egui::{Context, Vec2};
use serde::{Deserialize, Serialize};
use std::fmt::Write;
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Axis {
    pub a: Pt,
    pub b: Pt,
}
impl Axis {
    pub fn valid(self) -> bool {
        [self.a, self.b]
            .iter()
            .all(|p| p.x.abs() <= 300_005. && p.y.abs() <= 300_005.)
            && self.a.dist(self.b) >= 0.05
    }
    pub fn middle(d: &Doc, vertical: bool) -> Self {
        let mut min = Pt::new(f64::INFINITY, f64::INFINITY);
        let mut max = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in d
            .items
            .iter()
            .filter(|i| i.kind == Kind::Wall)
            .flat_map(|i| [i.a, i.b])
        {
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
        }
        if !min.x.is_finite() {
            min = Pt::default();
            max = Pt::new(12., 8.)
        }
        let mid = (min + max) * 0.5;
        let delta = if vertical {
            Pt::new(0., max.y - mid.y + 1.)
        } else {
            Pt::new(max.x - mid.x + 1., 0.)
        };
        Self {
            a: mid - delta,
            b: mid + delta,
        }
    }
}
pub(crate) type Drawing = std::sync::Arc<(Bild, Vec<crate::schnittbild::Treffer>, crate::schnittbild::ModelView)>;
type ViewKey = (u64, usize, Axis, Option<u32>, bool);
mod bezug;
pub(crate) use bezug::{check_links, follow_links, Link};
mod linien;
pub(crate) use linien::{validate_lines,Comparison};
pub struct Section {
    pub(crate) compare: Option<linien::Comparison>,
    line_name: String,
    pub(crate) panes: crate::flaeche::teilung::Panes,
    drawing: Option<(ViewKey, Drawing)>,
    pub(crate) prepared: crate::schnittbild::Prepared,
    pub lifting: Option<(Item, Cut, f32, f32)>,
    pub show_line: bool,
    pub open: bool,
    pub large: bool,
    pub draw: bool,
    pub first: Option<Pt>,
    pub moving: Option<Axis>,
    pub zoom: f32,
    pub pan: Vec2,
    pub request: String,
    pub voice: bool,
    pub only_one: bool,
    pub cache: Option<(Axis, u64, usize, std::sync::Arc<Profil>)>,
}
impl Default for Section {
    fn default() -> Self {
        Self {
            compare: None,
            line_name: String::new(),
            panes: Default::default(),
            drawing: None,
            prepared: Default::default(),
            lifting: None,
            show_line: true,
            open: false,
            large: false,
            draw: false,
            first: None,
            moving: None,
            zoom: 1.,
            pan: Vec2::ZERO,
            request: String::new(),
            voice: false,
            only_one: false,
            cache: None,
        }
    }
}
impl Section {
    pub fn close(&mut self) {
        self.open = false;
        self.stop_drawing()
    }
    pub fn stop_drawing(&mut self) {
        self.large = false;
        self.draw = false;
        self.first = None;
        self.moving = None;
        self.lifting = None;
    }
    pub fn fit(&mut self) {
        self.zoom = 1.;
        self.pan = Vec2::ZERO
    }
}
pub fn rows(p: &Profil) -> Vec<u32> {
    let mut ids = Vec::new();
    for t in &p.parts {
        let id = t.opening.unwrap_or(t.wall);
        if !ids.contains(&id) {
            ids.push(id)
        }
    }
    ids
}
pub fn basis(d: &Doc, book: &Book, id: u32) -> Option<Basis> {
    let b = Basis::read(d, id)?;
    let s = book.spec(&b);
    (s.validate(&b).is_ok() && (s.total() - b.thickness).abs() < 0.05).then_some(b)
}
/// Ein Fenster enthält bereits den Wandanschluss. Ein zweiter Auftrag für
/// dieselbe Wand würde dessen Aufbau überschreiben.
pub fn targets(d: &Doc, book: &Book, p: &Profil, only: Option<u32>) -> Vec<Basis> {
    let mut list = rows(p)
        .into_iter()
        .filter(|id| only.is_none_or(|x| x == *id))
        .filter_map(|id| basis(d, book, id))
        .collect::<Vec<_>>();
    let hosts = list
        .iter()
        .filter(|b| b.window())
        .map(|b| b.wall)
        .collect::<Vec<_>>();
    list.retain(|b| b.window() || !hosts.contains(&b.wall));
    list
}
pub const BRIEF:&str="Plane 60 mm Überstand und 6° Gefälle an den Fensterbänken. Bei Wänden ohne Fenster 160 mm Perimeterdämmung. Wanddicke beibehalten.";
impl Plan {
    pub fn axis(&self) -> Axis {
        self.section
            .moving
            .or(self.book.section)
            .unwrap_or_else(|| Axis::middle(&self.doc, false))
    }
    pub fn set_axis(&mut self, axis: Axis) {
        self.set_linked_axis(axis, None);
    }
    pub(crate) fn set_linked_axis(&mut self, axis: Axis, link: Option<Link>) {
        self.section.stop_drawing();
        if self.proposal.is_some() || !axis.valid() {
            self.note("Zwei Punkte mit mindestens 5 cm Abstand setzen.", true);
            return;
        }
        let mut book = self.book.clone();
        book.section = Some(axis);
        book.section_links.remove("");
        if let Some(link) = link {
            book.section_links.insert(String::new(), link);
        }
        if let Err(e) = self.try_commit_all(self.doc.clone(), book, false) {
            self.note(e, true);
            return;
        }
        self.section.fit();
        self.section_select();
    }
    pub(crate) fn section_drawing(&mut self,p:&Profil)->Drawing {
        let compact = !self.section.open && self.book.house.is_some();
        let selection = if compact { None } else { self.sel };
        let key = (self.revision.epoch(),self.book.index(),Axis{a:p.a,b:p.b},selection,compact);
        if let Some((old, drawing))=&self.section.drawing {
            if *old==key {return drawing.clone()}
        }
        let result=std::sync::Arc::new(crate::schnittbild::working(&self.doc,&self.book,p,selection,compact,Some(&mut self.section.prepared)));
        self.section.drawing=Some((key,result.clone()));
        result
    }
    pub fn profile(&mut self) -> Profil {
        self.shared_profile().as_ref().clone()
    }
    pub(crate) fn shared_profile(&mut self) -> std::sync::Arc<Profil> {
        self.profile_at(self.axis())
    }
    fn profile_at(&mut self, axis: Axis) -> std::sync::Arc<Profil> {
        let epoch = self.revision.epoch();
        let floor = self.book.index();
        if let Some((a, e, i, p)) = &self.section.cache {
            if (*a, *e, *i) == (axis, epoch, floor) {
                return p.clone();
            }
        }
        let p = std::sync::Arc::new(match &self.book.house {
            Some(h) if !self.section.open && floor < h.levels.len() => {
                self.section.prepared.profile(&self.doc, h, floor, axis.a, axis.b)
            }
            _ => berechne(&self.doc, axis.a, axis.b),
        });
        self.section.drawing = None;
        self.section.cache = Some((axis, epoch, floor, p.clone()));
        p
    }
    pub fn section_select(&mut self) {
        let p = self.profile();
        let list = rows(&p);
        let id = self
            .sel
            .filter(|id| list.contains(id))
            .or_else(|| {
                list.iter()
                    .copied()
                    .find(|id| find(&self.doc, *id).is_some_and(|i| i.kind == Kind::Window))
            })
            .or_else(|| list.first().copied());
        self.select(id);
    }
    pub fn open_section(&mut self) {
        if self.proposal.is_some() || self.job.is_some() {
            self.note("Zuerst den Grundrissauftrag abschließen.", false);
            return;
        }
        self.tool(Tool::Select);
        self.ng.agenda = false;
        self.section.open = true;
        self.section_select();
    }
    pub fn section_detail(&mut self) {
        if let Some(id) = self.sel.filter(|&id| Basis::read(&self.doc, id).is_some()) {
            self.open_detail(id)
        } else {
            self.note("Im Schnitt eine Wand oder ein Fenster auswählen.", false)
        }
    }
    pub fn section_targets(&self, p: &Profil) -> Vec<Basis> {
        if self.section.only_one && self.sel.is_none() {
            return vec![];
        }
        targets(
            &self.doc,
            &self.book,
            p,
            if self.section.only_one {
                self.sel
            } else {
                None
            },
        )
    }
    pub fn schedule_section(&mut self, ctx: &Context, p: &Profil) -> usize {
        if self.proposal.is_some()
            || self.job.is_some()
            || self.section.moving.is_some()
            || self.section.draw
        {
            return 0;
        }
        let targets = self.section_targets(p);
        let mut count = 0;
        let a = self.axis();
        let user = self.section.request.trim();
        for b in targets {
            let id = b.id;
            if self.ng.drafts.contains_key(&id)
                || self.ng.busy.as_ref().is_some_and(|w| w.id == id)
                || self.ng.queue.contains(&id)
            {
                continue;
            }
            let mut d = Draft::new(&self.book, b);
            d.ai = true;
            let instruction = if user.is_empty() {
                if d.base.window() {
                    "Entwickle eine Variante der Fensterbank und ihres Rahmenanschlusses. Wähle Überstand und Gefälle passend zur Einbaulage. Lass den Wandaufbau unverändert."
                } else {
                    crate::assistenz::WALL
                }
            } else {
                user
            };
            d.request = format!(
                "Schnitt A–A ({:.2}, {:.2}) bis ({:.2}, {:.2}) m · nur {} an Wand {:02}. {}",
                a.a.x,
                a.a.y,
                a.b.x,
                a.b.y,
                d.base.title(),
                d.base.wall,
                instruction.chars().take(1400).collect::<String>()
            );
            self.ng.briefs.insert(id, d);
            self.ng.queue.push_back(id);
            count += 1;
        }
        if count > 0 {
            let ids: Vec<_> = self
                .ng
                .queue
                .iter()
                .skip(self.ng.queue.len() - count)
                .copied()
                .collect();
            self.ng.assign_groups(&ids, false);
            self.ng.last = Instant::now() - Duration::from_secs(3);
            self.note(
                format!("Im Schnitt beauftragt · {count} Bauteile. Du kannst weiterzeichnen."),
                false,
            );
            ctx.request_repaint();
        } else {
            self.note(
                "Kein freier Anschluss. Prüfe Auswahl, Warteliste und offene Entwürfe.",
                false,
            )
        }
        count
    }
    pub fn section_svg(&self) -> Result<String, String> {
        let axis = self
            .book
            .section
            .unwrap_or_else(|| Axis::middle(&self.doc, false));
        let p = berechne(&self.doc, axis.a, axis.b);
        if p.parts.is_empty()
            && !self.book.house.as_ref().is_some_and(|h| {
                (0..h.levels.len()).any(|ix| {
                    !berechne(h.doc(&self.doc, ix), axis.a, axis.b)
                        .parts
                        .is_empty()
                })
            })
        {
            return Err("Die Schnittlinie trifft keine Wand.".into());
        }
        let (img, hits) = zeichne(&self.doc, &self.book, &p, None);
        let mut sub = vec![];
        for h in hits {
            if !sub.contains(&(h.id, h.cut)) && basis(&self.doc, &self.book, h.id).is_some() {
                sub.push((h.id, h.cut))
            }
        }
        for b in targets(&self.doc, &self.book, &p, None) {
            if !sub.iter().any(|(id, _)| *id == b.id) {
                sub.push((
                    b.id,
                    if b.window() {
                        Cut::Sill
                    } else if self.book.index() > 0 {
                        Cut::Slab
                    } else {
                        Cut::Base
                    },
                ))
            }
        }
        if sub.len() > 60 {
            return Err("Bitte für die Ausgabe einen kürzeren Schnitt mit maximal 60 Detailverweisen wählen.".into());
        }
        let h = 675 + sub.len().div_ceil(2) * 395;
        let mut s = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="{}" viewBox="0 0 1060 {h}" font-family="Inter,Segoe UI,sans-serif" fill="#132336"><rect width="100%" height="100%" fill="white"/><text x="30" y="34" font-weight="600" font-size="17">KIONOV   /   CAD NG     ·     Schnitt A–A     /     EG</text><text x="1030" y="34" text-anchor="end" font-size="15">{}</text><path d="M30 50H1030M30 590H1030" stroke="#bfd3da"/><g transform="translate(30 60)">{}</g><text x="30" y="614" font-size="13">A ({:.2} / {:.2})  →  A ({:.2} / {:.2}) m    ·    Modellstand und Vorlagen</text><text x="1030" y="614" text-anchor="end" font-size="13">Boden und Decke schematisch    ·    Entwurf ohne festen Maßstab</text>"##,
            h * 1600 / 1060,
            escape(&self.title.chars().take(40).collect::<String>()),
            img.svg_body(),
            axis.a.x,
            axis.a.y,
            axis.b.x,
            axis.b.y
        );
        if let Some(h) = &self.book.house {
            s = s
                .replacen(
                    "A–A     /     EG",
                    &format!("A–A     /     Details {}", h.name(h.active)),
                    1,
                )
                .replacen(
                    "Boden und Decke schematisch",
                    &format!("{} Geschosse mit Platten", h.levels.len()),
                    1,
                );
        }
        for (i, (id, cut)) in sub.iter().enumerate() {
            let mut b = basis(&self.doc, &self.book, *id).unwrap();
            self.book.locate(&mut b);
            let spec = self.book.spec(&b);
            let custom = self.book.walls.contains_key(&b.wall)
                && (!cut.opening() || self.book.windows.contains_key(id));
            let _ = write!(
                s,
                r##"<g transform="translate({} {})"><path d="M0 0H490" stroke="#bfd3da"/><text x="0" y="24" font-size="13" fill="#00788c" font-weight="600">{}    /    D {}    {}     ·     {}</text><g transform="translate(0 40) scale(0.49)">{}</g></g>"##,
                30 + (i % 2) * 510,
                646 + (i / 2) * 395,
                b.code(),
                cut.code(),
                cut.name(),
                if custom { "Modellstand" } else { "Vorlage" },
                crate::anschlusskante::bild(*cut, &spec, &b, &self.book).svg_body()
            );
        }
        s.push_str("</svg>");
        Ok(s)
    }
    pub fn export_section(&mut self) {
        let data = match self.section_svg() {
            Ok(s) => s,
            Err(e) => {
                self.note(e, true);
                return;
            }
        };
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Gebäudeschnitt", &["svg"])
            .set_file_name(format!("{} - Schnitt A-A.svg", self.title))
            .save_file()
        {
            match crate::dateien::publish(&path, data.as_bytes(), |_| Ok(())) {
                Ok(()) => self.note("Schnitt und verknüpfte Details gespeichert.", false),
                Err(e) => self.note(e.to_string(), true),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> (Context, Plan) {
        let c = Context::default();
        let mut a = Plan::new(&c);
        a.open_section();
        (c, a)
    }
    #[test]
    fn separate_elevations_and_approved_export() {
        let (_, mut p) = sample();
        p.title = "A <B> & C".into();
        let before = p.section_svg().unwrap();
        assert!(before.contains("A &lt;B&gt; &amp; C"));
        let mut item = p.edit.clone().unwrap();
        item.sill = 1.05;
        assert!(p.execute(&[Op::Set { item }]));
        let after = p.section_svg().unwrap();
        for s in [
            "F 19   ·   +1,050 m",
            "F 19   ·   +2,550 m",
            "F 24   ·   +0,900 m",
            "F 24   ·   +2,400 m",
        ] {
            assert!(after.contains(s), "{s}")
        }
        assert!(!after.contains("NaN"));
        assert_ne!(before, after);
        let b = Basis::read(&p.doc, 19).unwrap();
        let mut spec = p.book.spec(&b);
        spec.slope = 8.;
        p.edit_spec(&b, spec);
        assert_eq!(p.section_svg().unwrap(), after);
        assert!(p.approve_detail(19));
        assert_ne!(p.section_svg().unwrap(), after);
        p.history(false);
        assert_eq!(p.section_svg().unwrap(), after);
    }
    #[test]
    fn section_queue_separates_targets_and_refuses_stale_work() {
        let (c, mut p) = sample();
        let profile = p.profile();
        p.section.request = BRIEF.into();
        assert_eq!(p.schedule_section(&c, &profile), 2);
        assert_eq!(p.schedule_section(&c, &profile), 0);
        assert_eq!(p.ng.queue, [19, 24]);
        assert!(p.ng.briefs[&24].request.contains("Fenster 24"));
        let mut item = p.edit.clone().unwrap();
        item.sill = 1.1;
        p.execute(&[Op::Set { item }]);
        p.ng.last = Instant::now() - Duration::from_secs(3);
        p.watch_details(&c);
        assert!(p.ng.busy.is_none());
        assert!(!p.ng.drafts[&19].error.is_empty());
        assert!(!p.approve_detail(19));
        assert_eq!(p.ng.queue, [24]);
        assert!(p.ng.briefs[&24].fresh(&p.doc, &p.book));
        p.ng.clear_queue();
        assert!(p.ng.briefs.is_empty());
    }
    #[test]
    fn only_selected_and_persisted_axis() {
        let (c, mut p) = sample();
        let a = p.axis();
        p.set_axis(Axis { a: a.b, b: a.a });
        let profile = p.profile();
        assert_eq!(rows(&profile), vec![24, 19]);
        p.select(Some(24));
        p.section.only_one = true;
        assert_eq!(p.schedule_section(&c, &profile), 1);
        assert_eq!(p.ng.queue, [24]);
        let persisted = encode(&p.doc, &p.book);
        let (d, b) = decode(persisted.as_bytes()).unwrap();
        assert_eq!((d, b), (p.doc.clone(), p.book.clone()));
        p.book.section = Some(Axis::default());
        assert!(decode(encode(&p.doc, &p.book).as_bytes()).is_err());
    }
}
