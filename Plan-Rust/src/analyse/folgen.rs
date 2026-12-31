//! Der lokale Agent darf ausschließlich auf belegte Änderungen und passende
//! Prüfschritte verweisen. Die Werte kommen aus zwei validierten Ständen.
use super::*;
use crate::{
    gebaeude::name,
    kern::{Item, Kind},
};
use eframe::egui::Context;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{
    mpsc::{self, Receiver},
    Arc,
};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    floor: usize,
    item: Item,
    detail_hash: String,
    outer: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Trace {
    parts: BTreeMap<String, Part>,
    site: String,
    volumes: String,
    network: String,
    rooms: String,
    slabs: String,
}
impl Trace {
    pub(super) fn bauteil(&self, token: &str) -> Option<(usize, &Item)> {
        self.parts.get(token).map(|p| (p.floor, &p.item))
    }
    pub(super) fn kennungen(&self) -> BTreeMap<u32, &str> {
        self.parts.iter().map(|(k,p)| (p.item.id,k.as_str())).collect()
    }
    pub fn from_plan(doc: &Doc, b: &Book, m: &Model) -> Self {
        let mut parts = BTreeMap::new();
        let outside: BTreeSet<_> = m
            .faces
            .iter()
            .filter(|f| f.to.is_none())
            .map(|f| f.wall)
            .collect();
        for floor in 0..b.house.as_ref().map_or(1, |h| h.levels.len()) {
            let d = b.house.as_ref().map_or(doc, |h| h.doc(doc, floor));
            for i in d
                .items
                .iter()
                .filter(|i| i.kind.is_opening() || i.kind == Kind::Wall)
            {
                let token = b.identity.key(&format!("item/{}", i.id));
                let spec = if i.kind == Kind::Wall {
                    b.walls.get(&i.id)
                } else {
                    b.windows.get(&i.id)
                };
                let outer = outside.contains(&if i.kind == Kind::Wall { i.id } else { i.host });
                parts.insert(
                    token,
                    Part {
                        floor,
                        item: i.clone(),
                        detail_hash: hash(&spec),
                        outer,
                    },
                );
            }
        }
        let slabs = hash(&b.house.as_ref().map(|h| {
            (
                h.levels
                    .iter()
                    .map(|l| (&l.plate, l.clear))
                    .collect::<Vec<_>>(),
                &h.roof,
                &h.stairs,
            )
        }));
        let slabs = if let Some(h) = b.house.as_ref().filter(|h| !h.datum.is_default()) {
            hash(&(&slabs, &h.datum))
        } else {
            slabs
        };
        Self {
            parts,
            site: hash(&b.site),
            volumes: hash(&b.volumes),
            network: hash(&b.network),
            rooms: hash(&b.rooms),
            slabs,
        }
    }
    fn check(&self) -> Result<(), String> {
        if self.parts.len() > crate::gebaeude::MAX_ELEMENTS
            || [
                &self.site,
                &self.volumes,
                &self.network,
                &self.rooms,
                &self.slabs,
            ]
            .into_iter()
            .any(|v| !digest(v))
        {
            return Err("Quellen im Rechenlauf prüfen.".into());
        }
        let mut floors = std::collections::BTreeMap::<usize, Doc>::new();
        let mut ids = BTreeSet::new();
        for (k, v) in &self.parts {
            if k.is_empty()
                || k.len() > 192
                || k.chars().any(char::is_control)
                || v.floor >= crate::gebaeude::MAX_LEVELS
                || !digest(&v.detail_hash)
                || !(v.item.kind == Kind::Wall || v.item.kind.is_opening())
                || !ids.insert(v.item.id)
            {
                return Err("Objektbezug im Rechenlauf ungültig.".into());
            }
            floors
                .entry(v.floor)
                .or_default()
                .items
                .push(v.item.clone());
        }
        for d in floors.values() {
            crate::kern::validate(d)?;
        }
        Ok(())
    }
}
fn digest(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    pub id: String,
    pub fingerprint: String,
    revision: String,
    pub inputs: String,
    groups: [Group; 5],
    date: String,
    trace: Trace,
}
impl Record {
    pub fn capture(m: &Model, s: &Settings) -> Self {
        let mut rec = Self {
            id: String::new(),
            fingerprint: m.fingerprint.clone(),
            revision: m.revision.clone(),
            inputs: s.signature(),
            groups: s.groups.clone(),
            date: s.date.clone(),
            trace: m.trace.clone(),
        };
        rec.id = rec.checksum();
        rec
    }
    fn checksum(&self) -> String {
        hash(&(&self.fingerprint, &self.revision, &self.inputs, &self.trace))
    }
    pub fn validate(&self) -> Result<(), String> {
        let s = Settings {
            groups: self.groups.clone(),
            date: self.date.clone(),
            ..Settings::default()
        };
        s.validate()?;
        if self.revision.len() > 128
            || self.revision.chars().any(char::is_control)
            || !digest(&self.fingerprint)
            || self.inputs != s.signature()
            || self.id != self.checksum()
        {
            return Err("Eingaben und gespeicherter Rechenlauf stimmen nicht überein.".into());
        }
        self.trace.check()
    }
}
#[derive(Clone, Copy, Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Scope {
    Exterior,
    Partition,
    Window,
    Door,
    Detail,
    Heat,
    Light,
    Flow,
    Zone,
    Revision,
}
impl Scope {
    pub fn checks(self) -> [&'static str; 2] {
        match self {
            Self::Window=>["Öffnungsliste, Sturz, Sohle und Laibung am Fenster abgleichen.","Außenwandabzug, Transmission und direkte Sonne erneut prüfen."],
            Self::Door=>["Rohöffnung, Türliste und Wandabzug prüfen.","Anschluss und Wärmeverlust der Außentür nachrechnen."],
            Self::Exterior=>["Zonenschluss, Flächen und Öffnungen an der Außenwand prüfen.","Transmission und Eigenverschattung neu berechnen."],
            Self::Partition=>["Innenflächen und beidseitige Zonenzuordnung prüfen.","Öffnungen, Raumvolumen und Materialmengen abgleichen."],
            Self::Detail=>["Wand- und Fensterdetail am Anschluss vergleichen.","Übertragbarkeit der pauschalen Stoffwerte prüfen. Detailwerte werden nicht automatisch angesetzt."],
            Self::Heat=>["Einheiten, Stoffwerte und Zeitraum prüfen.","Beide Transmissionsvarianten unter denselben Randbedingungen wiederholen."],
            Self::Light=>["Nordrichtung, Datum, Ortszeit und sichtbare Umgebung prüfen.","Direkte Sonne am Fensterraster erneut berechnen."],
            Self::Flow=>["Entnahmen, Querschnitte und Teilstränge prüfen.","Druckverluste bis zur Zentrale gegenrechnen lassen."],
            Self::Zone=>["Raumzuordnung, Höhe, Boden und Decke abgleichen.","Hüllflächen und Randbedingungen erneut prüfen."],
            Self::Revision=>["Planstand und Modellkennung vergleichen.","Rechenlauf vor Verwendung aktualisieren."],
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Window => "Fenster und Hülle",
            Self::Door => "Tür und Hülle",
            Self::Exterior => "Außenwand",
            Self::Partition => "Raumgrenze",
            Self::Detail => "Anschlussdetails",
            Self::Heat => "Transmission",
            Self::Light => "Sonnenlicht",
            Self::Flow => "Netzverluste",
            Self::Zone => "Zonen und Hülle",
            Self::Revision => "Modellrevision",
        }
    }
}
#[derive(Debug, Serialize)]
pub(super) struct Diff {
    pub reference: String,
    pub object: String,
    pub scope: Scope,
    pub changes: Vec<String>,
    pub checks: [&'static str; 2],
}
#[derive(Default, Debug, Serialize)]
pub(super) struct Delta {
    pub baseline: String,
    pub revision: String,
    pub model: String,
    pub current: bool,
    pub historical: bool,
    pub rows: Vec<Diff>,
}
impl Delta {
    fn add(&mut self, reference: &str, object: String, scope: Scope, changes: Vec<String>) {
        if !changes.is_empty() {
            self.rows.push(Diff {
                reference: reference.into(),
                object,
                scope,
                changes,
                checks: scope.checks(),
            });
        }
    }
}
fn number(v: f64) -> String {
    let mut s = format!("{v:.5}");
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s.replace('.', ",")
}
fn dist(v: f64) -> String {
    format!("{} m", number(v))
}
fn loc(p: Pt) -> String {
    format!("({} / {}) m", number(p.x), number(p.y))
}
fn changed(out: &mut Vec<String>, name: &str, a: String, b: String) {
    if a != b {
        out.push(format!("{name} · {a} → {b}"));
    }
}
fn item_diff(old: Option<&Part>, new: Option<&Part>) -> Vec<String> {
    let mut out = Vec::new();
    if let (Some(a), Some(b)) = (old, new) {
        let (x, y) = (&a.item, &b.item);
        changed(&mut out, "Ebene", name(a.floor), name(b.floor));
        changed(
            &mut out,
            "Art",
            crate::app::name(x.kind).into(),
            crate::app::name(y.kind).into(),
        );
        let l = x.a.dist(x.b);
        let r = y.a.dist(y.b);
        changed(
            &mut out,
            if y.kind.is_opening() {
                "Breite"
            } else {
                "Länge"
            },
            dist(l),
            dist(r),
        );
        changed(&mut out, "Höhe", dist(x.height), dist(y.height));
        changed(
            &mut out,
            "Fläche",
            format!("{} m²", number(l * x.height)),
            format!("{} m²", number(r * y.height)),
        );
        changed(&mut out, "Brüstung", dist(x.sill), dist(y.sill));
        changed(&mut out, "Stärke", dist(x.thick), dist(y.thick));
        changed(&mut out, "Anfang", loc(x.a), loc(y.a));
        changed(&mut out, "Ende", loc(x.b), loc(y.b));
        changed(
            &mut out,
            "Bezugswand",
            format!("W{}", x.host),
            format!("W{}", y.host),
        );
        if a.outer != b.outer {
            out.push(
                if b.outer {
                    "Jetzt an der Außenhülle."
                } else {
                    "Nicht mehr als Außenseite erkannt."
                }
                .into(),
            );
        }
        if out.is_empty() && x != y {
            out.push("Geometrie oder lokale Nummer geändert. Exakte Werte im JSON prüfen.".into());
        }
    } else if let Some(p) = new.or(old) {
        let x = &p.item;
        out.push(format!(
            "{} · {} × {}",
            if new.is_some() {
                "Hinzugefügt"
            } else {
                "Entfernt"
            },
            dist(x.a.dist(x.b)),
            dist(x.height)
        ));
    }
    out
}
pub(super) fn delta(m: &Model, s: &Settings) -> Result<Delta, String> {
    s.validate()?;
    let mut out = Delta {
        model: m.fingerprint.clone(),
        current: s.current(m),
        ..Delta::default()
    };
    let Some(last) = s.history.last() else {
        return Ok(out);
    };
    let prior = if out.current && s.history.len() == 2 {
        out.historical = true;
        &s.history[0]
    } else {
        last
    };
    out.baseline = prior.id.clone();
    out.revision = prior.revision.clone();
    let old = &prior.trace;
    let new = &m.trace;
    for key in old
        .parts
        .keys()
        .chain(new.parts.keys())
        .collect::<BTreeSet<_>>()
    {
        let a = old.parts.get(key);
        let b = new.parts.get(key);
        if a == b {
            continue;
        }
        let v = b.or(a).unwrap();
        let i = &v.item;
        let object = format!("{} · {} {}", name(v.floor), crate::app::name(i.kind), i.id);
        let scope = if !v.outer && !a.is_some_and(|p| p.outer) {
            Scope::Partition
        } else {
            match i.kind {
                Kind::Window => Scope::Window,
                Kind::Door => Scope::Door,
                _ => Scope::Exterior,
            }
        };
        out.add(key, object.clone(), scope, item_diff(a, b));
        if let (Some(x), Some(y)) = (a, b) {
            if x.detail_hash != y.detail_hash {
                out.add(
                    key,
                    object,
                    Scope::Detail,
                    vec![format!(
                        "Detailstand {} → {}",
                        &x.detail_hash[..10],
                        &y.detail_hash[..10]
                    )],
                );
            }
        }
    }
    for (k, ((a, b), &(title, fields))) in prior
        .groups
        .iter()
        .zip(&s.groups)
        .zip(DATA.iter())
        .enumerate()
    {
        let mut changes = Vec::new();
        let text = |t: &str| {
            if t.is_empty() {
                "offen".into()
            } else {
                t.to_owned()
            }
        };
        changed(&mut changes, "Quelle", text(&a.source), text(&b.source));
        changed(&mut changes, "Version", text(&a.version), text(&b.version));
        for (i, &(label, unit, _, _, _)) in fields.iter().enumerate() {
            let value = |g: &Group| {
                g.values
                    .get(i)
                    .and_then(|v| v.number)
                    .map_or_else(|| "offen".into(), |n| format!("{} {unit}", number(n)))
            };
            changed(&mut changes, label, value(a), value(b));
        }
        if k == 3 {
            changed(&mut changes, "Datum", text(&prior.date), text(&s.date));
        }
        out.add(
            &format!("inputs/{k}"),
            title.into(),
            match k {
                3 => Scope::Light,
                4 => Scope::Flow,
                _ => Scope::Heat,
            },
            changes,
        );
    }
    for (id, label, a, b, scope) in [
        (
            "network",
            "Netzmodell",
            &old.network,
            &new.network,
            Scope::Flow,
        ),
        ("site", "Standort", &old.site, &new.site, Scope::Light),
        (
            "volumes",
            "Freie Körper",
            &old.volumes,
            &new.volumes,
            Scope::Light,
        ),
        ("rooms", "Raumbuch", &old.rooms, &new.rooms, Scope::Zone),
        (
            "slabs",
            "Geschosse und Platten",
            &old.slabs,
            &new.slabs,
            Scope::Zone,
        ),
    ] {
        if a != b {
            out.add(
                id,
                label.into(),
                scope,
                vec![format!("Datenstand {} → {}", &a[..10], &b[..10])],
            );
        }
    }
    if prior.revision != m.revision {
        out.add(
            "revision",
            "Planindex".into(),
            Scope::Revision,
            vec![format!("{} → {}", prior.revision, m.revision)],
        );
    }
    if out.rows.is_empty() && prior.fingerprint != m.fingerprint {
        out.add(
            "model",
            "Geänderter Modellstand".into(),
            Scope::Revision,
            vec![format!(
                "Modell {} → {}. Keine weitere fachliche Änderung zugeordnet.",
                &prior.fingerprint[..10],
                &m.fingerprint[..10]
            )],
        );
    }
    Ok(out)
}
// Agentenschnittstelle
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rating {
    priority: u8,
    first: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pick {
    pub id: usize,
    pub first: usize,
}
// Das Modell bewertet jeden fest zugeordneten Eintrag. Gleiche Prioritäten
// behalten die Reihenfolge des Modellvergleichs. Doppelte Schlüssel verwerfen,
// bevor ein JSON-Objekt sie stillschweigend überschreiben könnte.
struct Ratings(usize);
impl<'de> serde::de::Visitor<'de> for Ratings {
    type Value = Vec<Pick>;
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} eindeutige Bewertungen", self.0)
    }
    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        use serde::de::Error;
        let mut scores = BTreeMap::new();
        while let Some((key, rating)) = map.next_entry::<String, Rating>()? {
            if !(1..=3).contains(&rating.priority)
                || !(1..=2).contains(&rating.first)
                || scores.insert(key, rating).is_some()
                || scores.len() > self.0
            {
                return Err(A::Error::custom("Ungültige Bewertung"));
            }
        }
        let mut entries = Vec::new();
        for id in 1..=self.0 {
            let r = scores
                .remove(&format!("p{id:02}"))
                .ok_or_else(|| A::Error::custom("Bewertung fehlt"))?;
            entries.push((r.priority, Pick { id, first: r.first }));
        }
        entries.sort_by_key(|(score, _)| *score);
        Ok(entries.into_iter().map(|(_, pick)| pick).collect())
    }
}
pub(super) fn parse(text: &str, count: usize) -> Result<Vec<Pick>, String> {
    use serde::Deserializer;
    let mut de = serde_json::Deserializer::from_str(text);
    de.deserialize_map(Ratings(count))
        .and_then(|list| de.end().map(|_| list))
        .map_err(|_| {
            "Prüfliste unvollständig oder ungültig. Die belegte Liste bleibt erhalten.".into()
        })
}
pub(super) fn schema(count: usize) -> serde_json::Value {
    use serde_json::json;
    let names = (1..=count)
        .map(|id| format!("p{id:02}"))
        .collect::<Vec<_>>();
    let rating = json!({"type":"object","properties":{
        "priority":{"type":"integer","enum":[1,2,3]},
        "first":{"type":"integer","enum":[1,2]}},
        "required":["priority","first"],"additionalProperties":false});
    let properties = names
        .iter()
        .map(|name| (name.clone(), rating.clone()))
        .collect::<serde_json::Map<_, _>>();
    json!({"type":"object","properties":properties,"required":names,"additionalProperties":false})
}
fn ask(
    backend: &crate::lokal::Backend,
    payload: serde_json::Value,
    count: usize,
) -> Result<Vec<Pick>, String> {
    use serde_json::json;
    let (port, mut model) = backend.connection();
    let deadline = Instant::now() + Duration::from_secs(180);
    if model.trim().is_empty() {
        model = crate::agent::http(port, None, deadline)?["data"][0]["id"]
            .as_str()
            .ok_or("Kein lokales Modell geladen.")?
            .to_owned();
    }
    let schema = schema(count);
    let body = json!({"model":model,"temperature":0.0,"max_tokens":900,"stream":false,
        "response_format":{"type":"json_schema","json_schema":{"name":"Prueffolge","strict":true,"schema":schema}},
        "messages":[{"role":"system","content":"Bewerte jede Änderung des Gebäudeentwurfs unter ihrer festen Kennung. Setze priority auf 1 für Eingaben und Abmessungen, 2 für abhängige Bauteile, 3 für abgeleitete Größen. Setze first auf die Nummer des Prüfschritts, der zuerst erfolgen soll (1 oder 2). Prüfe Modell und Quellen vor Rechenergebnissen. Nur JSON. Keine Freigaben."},{"role":"user","content":payload.to_string()}]});
    let r = crate::agent::http(port, Some(&body), deadline)?;
    let text = r["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("Antwort fehlt.")?;
    parse(text, count)
}
#[derive(Default)]
pub(super) struct Review {
    key: String,
    pub list: Delta,
    pub order: Vec<Pick>,
    pub error: String,
    pub ranked: bool,
    job: Option<Receiver<Result<Vec<Pick>, String>>>,
}
impl Review {
    pub fn refresh(&mut self, c: &Context, m: &Model, s: &Settings) {
        let key = hash(&(
            &m.fingerprint,
            s.signature(),
            &s.inputs_hash,
            &s.model_hash,
            s.history.iter().map(|r| &r.id).collect::<Vec<_>>(),
        ));
        if self.key != key {
            *self = Self {
                key,
                ..Self::default()
            };
            match delta(m, s) {
                Ok(d) => {
                    self.order = (1..=d.rows.len()).map(|id| Pick { id, first: 1 }).collect();
                    self.list = d;
                }
                Err(msg) => self.error = msg,
            }
        }
        if let Some(job) = &self.job {
            c.request_repaint_after(Duration::from_millis(300));
            match job.try_recv() {
                Ok(Ok(order)) => {
                    self.order = order;
                    self.ranked = true;
                    self.job = None;
                }
                Ok(Err(msg)) => {
                    self.error = msg;
                    self.job = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = "Lokaler Auftrag beendet.".into();
                    self.job = None;
                }
                Err(_) => {}
            }
        }
    }
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn cancel(&mut self) {
        self.job = None;
    }
    pub fn start(&mut self, c: &Context, p: &Plan) {
        let count = self.list.rows.len();
        if self.busy() || count == 0 || count > 24 {
            return;
        }
        if p.job.is_some()
            || p.ng.busy.is_some()
            || p.st.job.is_some()
            || p.out.job.is_some()
            || p.loading.is_some()
        {
            self.error = "Der lokale Agent ist beschäftigt.".into();
            return;
        }
        self.error.clear();
        // Kein Projektname, kein freier Quelltext und keine Ausgabe des Modells im UI.
        let payload=serde_json::Value::Array(self.list.rows.iter().enumerate().map(|(i,row)|{
            let fields:Vec<_>=row.changes.iter().map(|s|s.split_once(" · ").map_or("Stand",|v|v.0)).collect();
            serde_json::json!({"id":format!("p{:02}",i+1),"bereich":row.scope.title(),"felder":fields,"pruefschritte":row.checks})
        }).collect());
        let c = c.clone();
        let server = p.server.clone();
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        std::thread::spawn(move || {
            let result = (|| {
                let b = if let Some(v) = server {
                    v
                } else {
                    Arc::new(crate::lokal::Backend::launch()?)
                };
                ask(&b, payload, count)
            })();
            let _ = tx.send(result);
            c.request_repaint();
        });
    }
}
