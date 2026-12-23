//! Lokaler Austausch eines eingeschränkten BCF-2.1-Profils. Ein orthogonaler
//! Blickpunkt und eine PNG-Ansicht pro Thema, Zuordnung über die Topic-GUID.
use super::{
    austausch::{escape as esc, parse, unzip, zip, Node},
    *,
};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Note {
    id: String,
    date: String,
    author: String,
    text: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Camera {
    pos: V,
    direction: V,
    up: V,
    scale: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Issue {
    id: String,
    view: String,
    title: String,
    description: String,
    status: String,
    author: String,
    date: String,
    ids: Vec<String>,
    notes: Vec<Note>,
    camera: Option<Camera>,
    png: String,
}
#[derive(Default)]
pub(super) struct Form {
    title: String,
    description: String,
    feedback: String,
    index: usize,
    snapshot: Option<(String, TextureHandle)>,
}
impl Form {
    pub fn pending(&self) -> bool {
        !self.title.trim().is_empty()
            || !self.description.trim().is_empty()
            || !self.feedback.trim().is_empty()
    }
}
fn valid_guid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drei_pruefpunkte_mit_bild_rueckmeldung_status_und_fehlendem_objekt() {
        let mut e = Editor::default();
        e.sample().unwrap();
        e.view.solo = true;
        let mut topics = vec![];
        for id in [37, 47, 157] {
            e.selection = format!("{id:022}");
            e.issue.title = format!("Prüfpunkt {id}");
            e.issue.description = "Höhe < 3 m & Abstand prüfen".into();
            topics.push(e.capture().unwrap());
        }
        let bytes = package(&topics).unwrap();
        let files = unzip(&bytes).unwrap();
        assert_eq!(files.len(), 10);
        for t in &topics {
            let png = &files[&format!("{}/snapshot.png", t.id)];
            let img = eframe::icon_data::from_png_bytes(png).unwrap();
            assert_eq!(img.width as usize, W);
            assert_eq!(img.height as usize, H);
        }
        let mut back = read(&bytes).unwrap();
        assert_eq!(back.len(), 3);
        for t in &topics {
            assert_eq!(back.iter().find(|q| q.id == t.id), Some(t));
        }
        let id = back[1].id.clone();
        back[1].status = "Closed".into();
        back[1].notes.push(Note {
            id: guid(),
            date: utc(),
            author: "Büro".into(),
            text: "Bestätigt und dokumentiert.".into(),
        });
        let missing = format!("{:022}", 9876);
        back[1].ids.push(missing.clone());
        let response = package(&back).unwrap();
        let reply = read(&response).unwrap();
        merge(&mut topics, reply.clone()).unwrap();
        merge(&mut topics, reply).unwrap();
        let item = topics.iter().find(|q| q.id == id).unwrap();
        assert_eq!(topics.len(), 3);
        assert_eq!(item.notes.len(), 1);
        assert_eq!(item.status, "Closed");
        assert!(item.ids.contains(&missing));
        if std::env::var_os("KIONOV_IFC_BELEGE").is_some() {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Test/Koordination");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("Pruefpunkte.bcfzip"), bytes).unwrap();
            std::fs::write(dir.join("Rueckmeldung.bcfzip"), response).unwrap();
        }
        assert!(!e
            .models
            .iter()
            .flatten()
            .any(|m| m.records.contains_key(&missing)));
    }
    #[test]
    fn ungueltiges_bcf_veraendert_nichts() {
        assert!(unzip(&zip(vec![("../markup.bcf".into(), vec![1, 2, 3])]).unwrap()).is_err());
        let mut bytes = zip(vec![("a".into(), vec![1, 2, 3])]).unwrap();
        bytes[31] ^= 4;
        assert!(unzip(&bytes).is_err());
        assert!(parse(b"<!DOCTYPE bad><x/>").is_err());
        assert!(read(
            &zip(vec![(
                "bcf.version".into(),
                br#"<Version VersionId="3.0"/>"#.to_vec()
            )])
            .unwrap()
        )
        .is_err());
    }
}
pub(super) fn check(all: &[Issue]) -> Result<(), String> {
    if all.len() > 100 || all.iter().map(|t| t.png.len()).sum::<usize>() > 24 * 1024 * 1024 {
        return Err("Höchstens 100 Prüfpunkte und 12 MiB Bilder.".into());
    }
    let mut ids = BTreeSet::new();
    for t in all {
        if !valid_guid(&t.id)
            || !valid_guid(&t.view)
            || !ids.insert(&t.id)
            || t.title.trim().is_empty()
            || t.title.len() > 1024
            || t.description.len() > 32768
            || t.author.len() > 1024
            || t.status.len() > 256
            || t.date.len() > 128
            || t.notes.len() > 256
            || t.ids.len() > 256
            || t.ids.iter().any(|id| {
                id.len() != 22
                    || !id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_$".contains(&c))
            })
            || t.png.len() > 2 * 1024 * 1024
            || !t.png.bytes().all(|c| c.is_ascii_hexdigit())
            || t.png.len() % 2 != 0
            || t.camera.as_ref().is_some_and(|c| {
                !(0.00001..=1e10).contains(&c.scale)
                    || [c.pos, c.direction, c.up]
                        .iter()
                        .flatten()
                        .any(|v| !v.is_finite())
            })
            || t.notes.iter().any(|n| {
                !valid_guid(&n.id)
                    || n.text.len() > 32768
                    || n.author.len() > 1024
                    || n.date.len() > 128
            })
        {
            return Err("Ungültiges oder zu umfangreiches BCF-Thema.".into());
        }
    }
    Ok(())
}
pub(crate) fn guid() -> String {
    static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seed = format!(
        "{:?}:{}:{}",
        std::time::SystemTime::now(),
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    );
    let raw = fingerabdruck::sha256(seed.as_bytes());
    format!(
        "{}-{}-4{}-8{}-{}",
        &raw[..8],
        &raw[8..12],
        &raw[13..16],
        &raw[17..20],
        &raw[20..32]
    )
}
pub(crate) fn utc() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut days = seconds / 86400;
    let mut year = 1970;
    let leap = |n: u64| u64::from(n % 4 == 0 && (n % 100 != 0 || n % 400 == 0));
    while days >= 365 + leap(year) {
        days -= 365 + leap(year);
        year += 1
    }
    let mut month = 1;
    for n in [31, 28 + leap(year), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if days < n {
            break;
        }
        days -= n;
        month += 1;
    }
    format!(
        "{year:04}-{month:02}-{:02}T{:02}:{:02}:{:02}Z",
        days + 1,
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60
    )
}
fn hex(data: &[u8]) -> String {
    data.iter().map(|n| format!("{n:02x}")).collect()
}
fn bytes(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|k| u8::from_str_radix(&s[k..k + 2], 16).unwrap())
        .collect()
}
fn vector(key: &str, v: V) -> String {
    format!(
        "<{key}><X>{}</X><Y>{}</Y><Z>{}</Z></{key}>",
        v[0], v[1], v[2]
    )
}
fn coords(node: &Node) -> Result<V, String> {
    let number = |key| {
        node.field(key)
            .parse::<f64>()
            .map_err(|_| "Ungültige BCF-Koordinate.")
    };
    Ok([number("X")?, number("Y")?, number("Z")?])
}
pub(super) fn package(issues: &[Issue]) -> Result<Vec<u8>, String> {
    check(issues)?;
    if issues.is_empty() {
        return Err("Zuerst einen Prüfpunkt anlegen.".into());
    }
    let mut files=vec![("bcf.version".into(),br#"<?xml version="1.0" encoding="UTF-8"?><Version VersionId="2.1"><DetailedVersion>2.1</DetailedVersion></Version>"#.to_vec())];
    for t in issues {
        let add = |list: &mut Vec<(String, Vec<u8>)>, key: &str, data: Vec<u8>| {
            list.push((format!("{}/{key}", t.id), data))
        };
        let mut markup = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><Markup><Topic Guid="{}" TopicType="Issue" TopicStatus="{}"><Title>{}</Title><CreationDate>{}</CreationDate><CreationAuthor>{}</CreationAuthor><Description>{}</Description></Topic>"#,
            t.id,
            esc(&t.status),
            esc(&t.title),
            esc(&t.date),
            esc(&t.author),
            esc(&t.description)
        );
        for n in &t.notes {
            markup.push_str(&format!(r#"<Comment Guid="{}"><Date>{}</Date><Author>{}</Author><Comment>{}</Comment></Comment>"#,n.id,esc(&n.date),esc(&n.author),esc(&n.text)));
        }
        if let Some(cam) = &t.camera {
            let components = t
                .ids
                .iter()
                .map(|id| format!(r#"<Component IfcGuid="{id}"/>"#))
                .collect::<String>();
            let selection = if components.is_empty() {
                String::new()
            } else {
                format!("<Selection>{components}</Selection>")
            };
            let xml = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?><VisualizationInfo Guid="{}"><Components>{selection}<Visibility DefaultVisibility="true"/></Components><OrthogonalCamera>{}{}{}<ViewToWorldScale>{}</ViewToWorldScale></OrthogonalCamera></VisualizationInfo>"#,
                t.view,
                vector("CameraViewPoint", cam.pos),
                vector("CameraDirection", cam.direction),
                vector("CameraUpVector", cam.up),
                cam.scale
            );
            add(&mut files, "viewpoint.bcfv", xml.into_bytes());
            let snapshot = if t.png.is_empty() {
                ""
            } else {
                add(&mut files, "snapshot.png", bytes(&t.png));
                "<Snapshot>snapshot.png</Snapshot>"
            };
            markup.push_str(&format!(r#"<Viewpoints Guid="{}"><Viewpoint>viewpoint.bcfv</Viewpoint>{snapshot}</Viewpoints>"#,t.view));
        }
        markup.push_str("</Markup>");
        add(&mut files, "markup.bcf", markup.into_bytes());
    }
    zip(files)
}
pub(super) fn read(data: &[u8]) -> Result<Vec<Issue>, String> {
    let files = unzip(data)?;
    let version = parse(files.get("bcf.version").ok_or("bcf.version fehlt.")?)?;
    if version.name != "Version" || version.attr("VersionId") != "2.1" {
        return Err("Unterstützt wird BCF 2.1.".into());
    }
    let mut list = vec![];
    for (name, data) in &files {
        let Some(folder) = name.strip_suffix("/markup.bcf") else {
            continue;
        };
        let root = parse(data)?;
        let topic = root.required("Topic")?;
        let mut t = Issue {
            id: topic.attr("Guid").to_lowercase(),
            view: guid(),
            title: topic.field("Title"),
            description: topic.field("Description"),
            status: topic.attr("TopicStatus"),
            author: topic.field("CreationAuthor"),
            date: topic.field("CreationDate"),
            ids: vec![],
            notes: vec![],
            camera: None,
            png: String::new(),
        };
        if !folder.eq_ignore_ascii_case(&t.id) {
            return Err("BCF-Verzeichnis und Thema stimmen nicht überein.".into());
        }
        for n in &root.children {
            if n.name == "Comment" {
                t.notes.push(Note {
                    id: n.attr("Guid").to_lowercase(),
                    date: n.field("Date"),
                    author: n.field("Author"),
                    text: n.field("Comment"),
                });
            }
        }
        if let Some(v) = root.first("Viewpoints") {
            if root
                .children
                .iter()
                .filter(|n| n.name == "Viewpoints")
                .count()
                > 1
            {
                return Err("Mehr als ein Blickpunkt je Thema wird noch nicht unterstützt.".into());
            }
            let view = v.field("Viewpoint");
            let frame = parse(
                files
                    .get(&format!("{folder}/{view}"))
                    .ok_or("Blickpunktdatei fehlt.")?,
            )?;
            t.view = v.attr("Guid").to_lowercase();
            if let Some(selection) = frame.first("Components").and_then(|n| n.first("Selection")) {
                t.ids = selection
                    .children
                    .iter()
                    .filter(|n| n.name == "Component")
                    .map(|n| n.attr("IfcGuid"))
                    .filter(|v| !v.is_empty())
                    .collect();
            }
            let camera = frame
                .first("OrthogonalCamera")
                .ok_or("Nur orthogonale BCF-Kameras unterstützt.")?;
            t.camera = Some(Camera {
                pos: coords(camera.required("CameraViewPoint")?)?,
                direction: coords(camera.required("CameraDirection")?)?,
                up: coords(camera.required("CameraUpVector")?)?,
                scale: camera
                    .field("ViewToWorldScale")
                    .parse()
                    .map_err(|_| "Ungültiges BCF-Sichtfeld.")?,
            });
            let image = v.field("Snapshot");
            if !image.is_empty() {
                let raw = files
                    .get(&format!("{folder}/{image}"))
                    .ok_or("BCF-Momentaufnahme fehlt.")?;
                if !raw.starts_with(b"\x89PNG\r\n\x1a\n") || raw.len() > 1024 * 1024 {
                    return Err("PNG-Momentaufnahme bis 1 MiB erforderlich.".into());
                }
                t.png = hex(raw)
            }
        }
        list.push(t);
    }
    if list.is_empty() {
        return Err("Kein BCF-Thema gefunden.".into());
    }
    check(&list)?;
    Ok(list)
}
pub(super) fn merge(issues: &mut Vec<Issue>, incoming: Vec<Issue>) -> Result<(), String> {
    let mut proposed = issues.clone();
    for t in incoming {
        if let Some(old) = proposed.iter_mut().find(|q| q.id == t.id) {
            if !t.status.is_empty() {
                old.status = t.status;
            }
            for n in t.notes {
                if let Some(prev) = old.notes.iter_mut().find(|q| q.id == n.id) {
                    *prev = n
                } else {
                    old.notes.push(n)
                }
            }
            for id in t.ids {
                if !old.ids.contains(&id) {
                    old.ids.push(id)
                }
            }
        } else {
            proposed.push(t)
        }
    }
    check(&proposed)?;
    *issues = proposed;
    Ok(())
}

type SiteIssue = (String, String, String, Vec<String>);
impl References {
    /// Nur offene Themen aus dem geprüften Ausgabestand, ohne Quellpfade.
    pub(crate) fn site_bcf(&self) -> Result<(Vec<SiteIssue>, Option<Vec<u8>>), String> {
        let open = self
            .issues
            .iter()
            .filter(|t| !t.status.trim().eq_ignore_ascii_case("closed"))
            .cloned()
            .collect::<Vec<_>>();
        let data = if open.is_empty() {
            None
        } else {
            Some(package(&open)?)
        };
        let issues = open
            .into_iter()
            .map(|t| (t.id, t.title, t.description, t.ids))
            .collect();
        Ok((issues, data))
    }
    pub(crate) fn site_sample(&mut self, object: String) {
        self.issues.push(Issue {
            id: guid(),
            view: guid(),
            title: "Tür am Hof · Anschlag klären".into(),
            description: "Öffnungsrichtung vor Ort mit dem Möblierungsplan abgleichen.".into(),
            status: "Open".into(),
            author: "Musterbüro".into(),
            date: utc(),
            ids: vec![object],
            notes: vec![],
            camera: Some(Camera {
                pos: [6., -4., 12.],
                direction: [0., 0., -1.],
                up: [0., 1., 0.],
                scale: 10.,
            }),
            png: String::new(),
        });
    }
}
const W: usize = 640;
const H: usize = 400;
fn author(e: &Editor) -> String {
    let s = e.base.as_ref().map_or("", |(_, b)| b.meta.author.trim());
    if s.is_empty() {
        "KIONOV CAD".into()
    } else {
        s.into()
    }
}
impl Editor {
    fn capture(&self) -> Result<Issue, String> {
        let (layers, ids) = self.layers();
        if self.selection.is_empty() || !ids.contains(&self.selection) {
            return Err("Ein sichtbares Objekt im Plan oder in 3D wählen.".into());
        }
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for (mesh, _) in &layers {
            for v in mesh.iter().flatten() {
                for i in 0..3 {
                    lo[i] = lo[i].min(v[i]);
                    hi[i] = hi[i].max(v[i]);
                }
            }
        }
        let center = add(lo, hi).map(|x| x * 0.5);
        let span = sub(hi, lo);
        let (yaw, pitch) = if self.view.flat {
            (0., std::f64::consts::FRAC_PI_2)
        } else {
            (self.view.yaw, self.view.pitch)
        };
        let (a, b) = yaw.sin_cos();
        let (s, c) = pitch.sin_cos();
        let right = [b, a, 0.];
        let up = [-a * s, b * s, c];
        let eye = [a * c, -b * c, s];
        let extent = |v: V| {
            v.iter()
                .zip(span)
                .map(|(x, n)| x.abs() * n)
                .sum::<f64>()
                .max(0.001)
        };
        let factor = (W as f64 / extent(right)).min(H as f64 / extent(up)) * 0.84 * self.view.zoom;
        let pan = self.view.pan;
        let camera = Camera {
            pos: std::array::from_fn(|i| {
                center[i] + eye[i] * norm(span) * 2. - right[i] * pan.x as f64 * W as f64 / factor
                    + up[i] * pan.y as f64 * H as f64 / factor
            }),
            direction: eye.map(|v| -v),
            up,
            scale: H as f64 / factor,
        };
        let (mut color, pixels) =
            crate::ifc_modell::reference_image(layers, [yaw, pitch, self.view.zoom], pan, W, H);
        let mut seen = false;
        for (px, &slot) in color.pixels.iter_mut().zip(&pixels) {
            if ids.get(slot as usize) == Some(&self.selection) {
                seen = true;
                *px = Color32::from_rgb(
                    px.r() / 4,
                    (px.g() as u16 / 2 + 68) as u8,
                    (px.b() as u16 / 2 + 90) as u8,
                );
            }
        }
        if !seen {
            return Err(
                "Das Bezugsobjekt ist verdeckt. Zuerst isolieren oder den Blick drehen.".into(),
            );
        }
        let mut data = vec![];
        {
            let mut writer = png::Encoder::new(&mut data, W as u32, H as u32);
            writer.set_color(png::ColorType::Rgb);
            writer.set_depth(png::BitDepth::Eight);
            let raw = color
                .pixels
                .iter()
                .flat_map(|p| [p.r(), p.g(), p.b()])
                .collect::<Vec<_>>();
            writer
                .write_header()
                .map_err(|e| e.to_string())?
                .write_image_data(&raw)
                .map_err(|e| e.to_string())?;
        }
        let title = self.issue.title.trim();
        let description = self.issue.description.trim();
        if title.is_empty() || description.is_empty() {
            return Err("Titel und Beschreibung ergänzen.".into());
        }
        Ok(Issue {
            id: guid(),
            view: guid(),
            title: title.into(),
            description: description.into(),
            status: "Open".into(),
            author: author(self),
            date: utc(),
            ids: vec![self.selection.clone()],
            notes: vec![],
            camera: Some(camera),
            png: hex(&data),
        })
    }
    fn save_bcf(&self, path: &Path) -> Result<(), String> {
        if path.to_string_lossy().starts_with("\\\\") {
            return Err("Einen lokalen Zielordner wählen.".into());
        }
        let data = package(&self.settings.issues)?;
        crate::dateien::publish(path, &data, |raw| {
            let back = read(raw)?;
            if back.len() != self.settings.issues.len()
                || self.settings.issues.iter().any(|q| {
                    !back
                        .iter()
                        .any(|r| q.id == r.id && q.ids == r.ids && q.status == r.status)
                })
            {
                return Err("BCF-Rückprüfung fehlgeschlagen.".into());
            }
            Ok(())
        })
    }
    fn import_bcf(&mut self, path: &Path) -> Result<(), String> {
        if path.to_string_lossy().starts_with("\\\\") {
            return Err("Eine lokale BCF-Datei wählen.".into());
        }
        let mut raw = vec![];
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut raw)
            .map_err(|e| e.to_string())?;
        let incoming = read(&raw)?;
        let first = incoming[0].id.clone();
        merge(&mut self.settings.issues, incoming)?;
        self.issue.index = self
            .settings
            .issues
            .iter()
            .position(|t| t.id == first)
            .unwrap_or(0);
        self.issue.snapshot = None;
        Ok(())
    }
    pub(super) fn bcf_ui(&mut self, ui: &mut Ui) {
        ui.label(bold("Prüfpunkte · BCF 2.1", 14.));
        ui.horizontal(|ui| {
            if ui.button("Rückmeldung …").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("BCF", &["bcfzip", "bcf"])
                    .pick_file()
                {
                    match self.import_bcf(&path) {
                        Ok(()) => {
                            self.error.clear();
                            self.hint =
                                "BCF-Themen zugeordnet. Änderungen zur Übernahme bereit.".into();
                        }
                        Err(e) => self.error = e,
                    }
                }
            }
            if ui
                .add_enabled(
                    !self.settings.issues.is_empty(),
                    Button::new("BCF sichern …"),
                )
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("BCF", &["bcfzip"])
                    .set_file_name("Pruefpunkte.bcfzip")
                    .save_file()
                {
                    match self.save_bcf(&path) {
                        Ok(()) => {
                            self.error.clear();
                            self.hint = "BCF lokal gespeichert und zurückgelesen.".into();
                        }
                        Err(e) => self.error = e,
                    }
                }
            }
        });
        if !self.selection.is_empty() {
            ui.horizontal(|ui| {
                ui.label(txt(&self.selection));
                ui.checkbox(&mut self.view.solo, "Isolieren");
            });
        }
        ui.add(
            TextEdit::singleline(&mut self.issue.title)
                .hint_text("Titel des Prüfpunkts")
                .char_limit(180),
        );
        ui.add(
            TextEdit::multiline(&mut self.issue.description)
                .desired_rows(2)
                .hint_text("Was soll geprüft werden?")
                .char_limit(4096),
        );
        if ui.button("Mit aktueller Ansicht anlegen").clicked() {
            match self
                .capture()
                .and_then(|t| merge(&mut self.settings.issues, vec![t]))
            {
                Ok(()) => {
                    self.issue.index = self.settings.issues.len() - 1;
                    self.issue.title.clear();
                    self.issue.description.clear();
                    self.error.clear();
                }
                Err(e) => self.error = e,
            }
        }
        if self.issue.pending() && ui.small_button("Texteingabe verwerfen").clicked() {
            self.issue.title.clear();
            self.issue.description.clear();
            self.issue.feedback.clear();
        }
        if self.settings.issues.is_empty() {
            ui.label(txt(
                "Pro Thema ein orthogonaler Blickpunkt, IFC-Objektbezug und PNG-Bild.",
            ));
            return;
        }
        ui.separator();
        self.issue.index = self.issue.index.min(self.settings.issues.len() - 1);
        ComboBox::from_id_salt("bcf_titel")
            .selected_text(&self.settings.issues[self.issue.index].title)
            .width(ui.available_width() - 4.)
            .show_ui(ui, |ui| {
                for (ix, t) in self.settings.issues.iter().enumerate() {
                    ui.selectable_value(&mut self.issue.index, ix, &t.title);
                }
            });
        let author = author(self);
        let issue = &mut self.settings.issues[self.issue.index];
        ui.label(txt(&issue.description));
        ui.label(txt(format!("{}   ·   {}", issue.author, issue.date)))
            .on_hover_text(&issue.id);
        ui.horizontal(|ui| {
            for (status, label) in [
                ("Open", "Offen"),
                ("In Progress", "In Arbeit"),
                ("Closed", "Erledigt"),
            ] {
                ui.selectable_value(&mut issue.status, status.into(), label);
            }
        });
        if !["Open", "In Progress", "Closed"].contains(&issue.status.as_str()) {
            ui.label(txt(format!("Status  {}", issue.status)));
        }
        if issue.ids.is_empty() {
            ui.label(txt("Kein Objektbezug angegeben.").color(RED));
        }
        for id in &issue.ids {
            if self
                .models
                .iter()
                .flatten()
                .any(|m| m.records.contains_key(id))
            {
                if ui
                    .small_button(format!("Im Modell zeigen   {id}"))
                    .clicked()
                {
                    self.selection = id.clone();
                    self.view = View {
                        solo: true,
                        ..View::default()
                    };
                    if let Some(cam) = &issue.camera {
                        self.view.pitch = (-cam.direction[2]).clamp(0., 1.).asin();
                        self.view.yaw = (-cam.direction[0]).atan2(cam.direction[1]);
                        self.view.flat = self.view.pitch > 1.56;
                    }
                }
            } else {
                ui.label(txt(format!("Objekt fehlt   {id}")).color(RED));
            }
        }
        if !issue.png.is_empty() {
            if self
                .issue
                .snapshot
                .as_ref()
                .is_none_or(|(id, _)| id != &issue.id)
            {
                let raw = bytes(&issue.png);
                if raw.len() >= 24
                    && raw.starts_with(b"\x89PNG\r\n\x1a\n")
                    && [16, 20]
                        .into_iter()
                        .all(|i| u32::from_be_bytes(raw[i..i + 4].try_into().unwrap()) <= 2048)
                {
                    if let Ok(png) = eframe::icon_data::from_png_bytes(&raw) {
                        let img = ColorImage::from_rgba_unmultiplied(
                            [png.width as usize, png.height as usize],
                            &png.rgba,
                        );
                        self.issue.snapshot = Some((
                            issue.id.clone(),
                            ui.ctx()
                                .load_texture("BCF Bild", img, TextureOptions::LINEAR),
                        ));
                    }
                }
            }
            if let Some((_, t)) = self
                .issue
                .snapshot
                .as_ref()
                .filter(|(id, _)| id == &issue.id)
            {
                ui.add(Image::new(t).max_size(vec2(288., 166.)));
            }
        }
        for n in &issue.notes {
            ui.label(txt(format!("{}   ·   {}", n.author, n.date)));
            ui.label(&n.text);
        }
        ui.add(
            TextEdit::singleline(&mut self.issue.feedback)
                .hint_text("Rückmeldung")
                .char_limit(4096),
        );
        if ui
            .add_enabled(
                !self.issue.feedback.trim().is_empty(),
                Button::new("Kommentar hinzufügen"),
            )
            .clicked()
        {
            issue.notes.push(Note {
                id: guid(),
                date: utc(),
                author,
                text: std::mem::take(&mut self.issue.feedback),
            });
        }
    }
}
