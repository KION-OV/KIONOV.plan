use super::*;
use std::io::Read;

pub(super) fn local(p: &Path) -> Result<(), String> {
    let s = p.to_string_lossy();
    if s.starts_with("\\\\") || s.starts_with("//") || !p.is_absolute() {
        return Err("Einen lokalen Ordner oder eine lokale Datei wählen.".into());
    }
    Ok(())
}
pub(super) fn limited(p: &Path, limit: usize) -> Result<Vec<u8>, String> {
    local(p)?;
    let m = p.symlink_metadata().map_err(|e| e.to_string())?;
    if !m.file_type().is_file() || m.len() > limit as u64 {
        return Err("Datei zu groß oder kein reguläres Dokument.".into());
    }
    let mut raw = Vec::new();
    std::fs::File::open(p)
        .and_then(|f| f.take(limit as u64 + 1).read_to_end(&mut raw))
        .map_err(|e| e.to_string())?;
    if raw.len() > limit {
        return Err("Datei während des Lesens geändert.".into());
    }
    Ok(raw)
}
pub(super) fn reply(bytes: &[u8]) -> Result<Reply, String> {
    if bytes.len() > 64 * 1024 {
        return Err("Rückmeldung größer als 64 KiB.".into());
    }
    serde_json::from_slice(bytes).map_err(|e| format!("Keine gültige Rückmeldung. {e}"))
}
/// Dieselbe GlobalId wie im IFC-Export. Nur damit finden BCF-Themen ihr Blatt.
pub(super) fn bauteil_id(b: &Book, id: u32, kind: &str) -> String {
    crate::ifc::global_id(&b.meta.uid, kind, &b.identity.key(&format!("item/{id}")))
}
/// Ältere Pakete nennen zu BCF-Themen kein Blatt. Eine bereits übergebene
/// Fassung bleibt unverändert, weil sich Rückmeldungen auf sie beziehen.
fn uebergeben(index: Index, b: &Book) -> Index {
    let alt = b
        .field
        .deliveries
        .iter()
        .find(|i| i.manifest == index.manifest);
    let Some(alt) = alt else { return index };
    let mut ohne = index.clone();
    for (p, q) in ohne.points.iter_mut().zip(&alt.points) {
        if q.page.is_none() && p.key.starts_with("BCF/") {
            p.page = None;
        }
    }
    if ohne == *alt {
        ohne
    } else {
        index
    }
}
fn points(d: &Doc, b: &Book) -> Result<(Vec<Point>, Option<Vec<u8>>), String> {
    let (topics, bcf) = b.references.site_bcf()?;
    let mut lookup = std::collections::BTreeMap::new();
    for ix in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
        let floor = b.house.as_ref().map_or(d, |h| h.doc(d, ix));
        for w in &floor.items {
            let kind = match w.kind {
                crate::kern::Kind::Wall => "WALL",
                crate::kern::Kind::Door => "DOOR",
                crate::kern::Kind::Window => "WINDOW",
                _ => continue,
            };
            lookup.insert(bauteil_id(b, w.id, kind), (ix, w.id));
        }
    }
    let mut pts = vec![];
    for (id, title, note, objects) in topics {
        let page = objects
            .iter()
            .find_map(|k| lookup.get(k))
            .and_then(|&(ix, i)| b.sheets.site_page_for(ix, i));
        pts.push(Point {
            key: format!("BCF/{id}"),
            title: title.split_whitespace().collect::<Vec<_>>().join(" "),
            note,
            page,
            objects,
        });
    }
    for i in crate::prueflauf::issues(d, b, &b.meta) {
        let page = b.sheets.site_page_for(i.ix, i.id);
        let token = b.identity.part("item", i.id);
        let label = format!("{} · {}", b.level_name(i.ix), i.title);
        pts.push(Point {
            key: format!("Ziel/{token}"),
            title: label,
            note: format!("Ist {}   ·   Ziel {}. {}", i.actual, i.target, i.why),
            page,
            objects: vec![token],
        });
    }
    Ok((pts, bcf))
}
pub(super) fn embed(index: &Index) -> Result<Vec<u8>, String> {
    let data = serde_json::to_string(&serde_json::json!({"index":index,"key":digest(index)}))
        .map_err(|e| e.to_string())?
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    Ok(include_str!("start.html")
        .replacen("/*KIONOV_DATA*/null", &data, 1)
        .into_bytes())
}
impl Prepared {
    pub(super) fn build(source: &Files, d: &Doc, b: &Book) -> Result<Self, String> {
        b.sheets.site_verify(source)?;
        let (number, date, manifest) = b
            .sheets
            .site_last()
            .ok_or("Im Planbuch zuerst eine Ausgabe sichern.")?;
        let get = |name: &str| {
            source
                .iter()
                .find(|f| f.0 == name)
                .map(|p| &p.1)
                .ok_or_else(|| format!("{name} fehlt."))
        };
        let pdf = get("Planbuch.pdf")?;
        let (doc, book) = crate::detail::decode(get("Projekt.kionov.json")?)?;
        let (points, bcf) = points(&doc, &book)?;
        let pages = book
            .sheets
            .site_pages()
            .into_iter()
            .map(|(nr, name, index)| Page { nr, name, index })
            .collect();
        let index = Index {
            schema: 1,
            project: book.meta.uid.clone(),
            label: book.meta.project.clone(),
            code: book.meta.code.clone(),
            number,
            date: date.into(),
            manifest: manifest.into(),
            model: model(&doc, &book),
            pdf: sha256(pdf),
            bcf: bcf.as_ref().map(|v| sha256(v)),
            pages,
            points,
        };
        let index = uebergeben(index, b);
        index.validate()?;
        if let Some(reason) = index.stale(d, b) {
            return Err(format!(
                "{reason}. Bitte im Planbuch eine neue Ausgabe erstellen."
            ));
        }
        let mut files = vec![
            ("Start.html".into(), embed(&index)?),
            ("Planbuch.pdf".into(), pdf.clone()),
            (
                "Planindex.json".into(),
                serde_json::to_vec_pretty(&index).map_err(|e| e.to_string())?,
            ),
            ("Inter-Lizenz.txt".into(), get("Inter-Lizenz.txt")?.clone()),
        ];
        if let Some(bcf) = bcf {
            files.push(("Pruefpunkte.bcfzip".into(), bcf));
        }
        let manifest = serde_json::json!({"schema":1,"package":digest(&index),"plan_manifest":index.manifest,
            "files":files.iter().map(|(n,v)|serde_json::json!({"name":n,"bytes":v.len(),"sha256":sha256(v)})).collect::<Vec<_>>()});
        files.push((
            "Manifest.json".into(),
            serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
        ));
        Ok(Self { index, files })
    }
    pub(super) fn read(dir: &Path, d: &Doc, b: &Book) -> Result<Self, String> {
        local(dir)?;
        let files = b.sheets.site_export(dir)?;
        Self::build(&files, d, b)
    }
    pub(super) fn save(&self, p: &mut Plan, parent: &Path) -> Result<String, String> {
        local(parent)?;
        if let Some(reason) = self.index.stale(&p.doc, &p.book) {
            return Err(format!("{reason}. Entwurf neu prüfen."));
        }
        let mut next = p.book.clone();
        next.field.register(&self.index)?;
        next.field.validate()?;
        if crate::detail::encode(&p.doc, &next).len() > 64 * 1024 * 1024 {
            return Err("Projekt mit Übergaberegister größer als 64 MiB.".into());
        }
        let name = format!("Baustelle-{}-{:02}", next.meta.stem(), self.index.number);
        let path = ausgabe::save_folder(parent, &name, self.files.clone())?;
        for (n, data) in &self.files {
            if limited(&path.join(n), data.len())? != *data {
                return Err(format!(
                    "Datei {n} nach dem Schreiben verändert. Übergabe anhalten."
                ));
            }
        }
        p.try_commit_all(p.doc.clone(), next, false).map_err(|e| {
            format!(
                "Paket unter {} geschrieben, Eintrag noch offen. {e}",
                path.display()
            )
        })?;
        Ok(format!(
            "Paket geprüft. Projekt mit Register speichern. Einstieg über {}",
            path.join("Start.html").display()
        ))
    }
}
pub(super) fn demo_reply(i: &Index) -> Reply {
    let issue = &i.points[0];
    let page = issue
        .page
        .as_ref()
        .and_then(|nr| i.pages.iter().find(|p| p.nr == *nr))
        .unwrap_or(&i.pages[0]);
    Reply{schema:1,id:"DEMO-BAU-0001".into(),project:i.project.clone(),number:i.number,manifest:i.manifest.clone(),
        pdf:i.pdf.clone(),package:digest(i),page:page.nr.clone(),index:page.index.clone(),point:Some(issue.key.clone()),object:issue.objects.first().cloned(),
        category:Category::Mangel,date:"2026-12-12".into(),author:"Bauleitung · Musterbüro".into(),place:"EG · Eingang zum Hof".into(),
        title:"Türanschlag weicht vom Plan ab".into(),text:"Am Hof ist der Türanschlag links markiert. Bitte mit dem freigegebenen Türblatt abgleichen und vor der Montage klären.".into(),
        owner:"Objektplanung".into(),due:"2026-12-15".into()}
}
impl Plan {
    pub fn sample_field(&mut self) {
        if let Err(e) = self.field_demo() {
            self.open_field();
            self.field.error = e;
        }
    }
    pub(super) fn field_demo(&mut self) -> Result<(), String> {
        self.sample_sheets();
        self.sheets = Default::default();
        self.book.meta.door_mm = 950;
        self.book.meta.date = "2026-12-10".into();
        let object = bauteil_id(&self.book, 13, "DOOR");
        self.book.references.site_sample(object);
        let (base, files) = self.book.sheets.site_frozen(&self.doc, &self.book, "Mara Beispiel")?;
        self.book.sheets = base;
        let old = Prepared::build(&files, &self.doc, &self.book)?;
        let reply = demo_reply(&old.index);
        self.book.field.register(&old.index)?;
        let door = self
            .doc
            .items
            .iter_mut()
            .find(|i| i.id == 13)
            .ok_or("Mustertür fehlt.")?;
        door.a.x += 0.1;
        door.b.x += 0.1;
        let (next, files) = self.book.sheets.site_frozen(&self.doc, &self.book, "Mara Beispiel")?;
        self.book.sheets = next;
        let current = Prepared::build(&files, &self.doc, &self.book)?;
        self.open_field();
        self.field.prepared = Some(current);
        self.field.incoming = Some(reply);
        self.field.tab = 1;
        self.field.message="Übung · Tür 13 ist um 10 cm verschoben. Die Rückmeldung gilt für die frühere Zeichnung.".into();
        Ok(())
    }
}
