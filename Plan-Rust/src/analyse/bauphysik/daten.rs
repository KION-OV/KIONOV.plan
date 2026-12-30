//! Fachwerte sind Abweichungen vom PLAN-Modell. Räume, Geometrie und
//! Bauteilkatalog bleiben beim Plan, auch nach Rücknahme oder erneutem Öffnen.
use super::*;
use crate::zonen::{stand::auswerten, uebergabe::Uebergabe, Konditionierung};
use base64::{engine::general_purpose::STANDARD, Engine};
use bp::{
    model::Project,
    study::{Record, Study},
};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    io::Read,
};

const VERSION: &str = "kionov.plan-bauphysik/1";
type R<T> = Result<T, String>;
fn fehler(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct Stand {
    schema: String,
    pub(super) projekt: String,
    #[serde(default)]
    blick: Option<(usize, String, Option<String>)>,
    stichtag: String,
    pub(super) quelle: [String; 2],
    pub(super) ausgabe: [String; 2],
    pub(super) annahme: [bool; 2],
    eingaben: Vec<Wert>,
    wetter: Option<Paket>,
    befunde: Vec<Paket>,
    #[serde(default)]
    historisch: Vec<Paket>,
    #[serde(default)]
    anschlussfeuchte: Vec<Paket>,
    #[serde(default)]
    pub(super) klima: [super::bauteil::Klima; 2],
    #[serde(default)]
    pub(super) fem: [Option<Value>; 2],
    #[serde(default)]
    pub(super) linie: [Option<String>; 2],
    #[serde(default)]
    zusatz: Vec<Paket>,
    #[serde(default)]
    pub(super) glaser: [Option<serde_json::Value>; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Wert {
    pfad: Vec<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "vorhanden"
    )]
    basis: Option<Value>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "vorhanden"
    )]
    wert: Option<Value>,
}

// Explicit null (an optional parameter was cleared) differs from an absent key.
fn vorhanden<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

// Independent, checksummed streams travel with the project and its journal.
// An unreadable result must not prevent reopening the editable inputs.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(super) struct Paket {
    pub(super) sha256: String,
    daten: String,
}
impl Paket {
    pub(super) fn neu(wert: &impl Serialize) -> R<Self> {
        let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
        serde_json::to_writer(&mut z, wert).map_err(fehler)?;
        let bytes = z.finish().map_err(fehler)?;
        Ok(Self {
            sha256: crate::referenzen::sha256(&bytes),
            daten: STANDARD.encode(bytes),
        })
    }
    pub(super) fn lesen<T: serde::de::DeserializeOwned>(&self) -> R<T> {
        let bytes = STANDARD.decode(&self.daten).map_err(fehler)?;
        if crate::referenzen::sha256(&bytes) != self.sha256 {
            return Err("Prüfsumme stimmt nicht.".into());
        }
        let mut raw = Vec::new();
        ZlibDecoder::new(bytes.as_slice())
            .take(256 * 1024 * 1024 + 1)
            .read_to_end(&mut raw)
            .map_err(fehler)?;
        if raw.len() > 256 * 1024 * 1024 {
            return Err("Ergebnis zu groß.".into());
        }
        serde_json::from_slice(&raw).map_err(fehler)
    }
}

fn unterschied(pfad: &[String], alt: &Value, neu: &Value, ziel: &mut Vec<Wert>) {
    if alt == neu {
        return;
    }
    if let (Value::Object(a), Value::Object(b)) = (alt, neu) {
        for k in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
            let mut weg = pfad.to_vec();
            weg.push(k.clone());
            match (a.get(k), b.get(k)) {
                (Some(x), Some(y)) => unterschied(&weg, x, y, ziel),
                (x, y) => ziel.push(Wert {
                    pfad: weg,
                    basis: x.cloned(),
                    wert: y.cloned(),
                }),
            }
        }
    } else {
        ziel.push(Wert {
            pfad: pfad.to_vec(),
            basis: Some(alt.clone()),
            wert: Some(neu.clone()),
        });
    }
}

// Whitelist of editable groups. There is deliberately no path to a model,
// identity, result, binding or external file through a stored deviation.
const GRUPPEN: &[&str] = &[
    "name",
    "fabric",
    "usage",
    "per_zone",
    "energy_steps",
    "detail",
    "optics",
    "sound",
    "moisture",
    "bridges",
    "kh",
    "kh_static",
    "ham_details",
];
fn eingaben(p: &Project) -> Value {
    let mut out = serde_json::json!({"site":p.site,"notes":p.notes});
    for (i, c) in p.cases.iter().enumerate() {
        let mut v = serde_json::to_value(c).expect("Fachwerte");
        v.as_object_mut()
            .unwrap()
            .retain(|k, _| GRUPPEN.contains(&k.as_str()));
        out[i.to_string()] = v;
    }
    out
}
fn einsetzen(p: &mut Project, v: Value) -> R<()> {
    p.notes = serde_json::from_value(v["notes"].clone()).map_err(fehler)?;
    p.site = serde_json::from_value(v["site"].clone()).map_err(fehler)?;
    for (i, c) in p.cases.iter_mut().enumerate() {
        let mut basis = serde_json::to_value(&*c).map_err(fehler)?;
        let quelle = &v[i.to_string()];
        for &k in GRUPPEN {
            if let Some(w) = quelle.get(k) {
                basis[k] = w.clone();
            } else {
                basis.as_object_mut().unwrap().remove(k);
            }
        }
        *c = serde_json::from_value(basis).map_err(fehler)?;
    }
    Ok(())
}

type Herkunft = (String, String, bool);
impl Stand {
    pub fn herkunft(&self, i: usize) -> Herkunft {
        (
            self.quelle[i].clone(),
            self.ausgabe[i].clone(),
            self.annahme[i],
        )
    }
}
pub(super) struct Daten {
    pub historisch: Vec<(Herkunft, Record)>,
    pub studie: Study,
    pub zonen: Option<Uebergabe>,
    pub hinweise: Vec<String>,
    pub energie_offen: Vec<String>,
    pub stand: Stand,
    pub zusatz: std::collections::BTreeMap<(usize, usize), (String, Value)>,
    pub konflikte: Vec<String>,
    pub vorher: Vec<String>,
    pub revision: u64,
    pub datei: Option<u64>,
    pub gespeichert: Option<String>,
    pub original: Vec<u8>,
    basis: Value,
}
impl Daten {
    pub fn laden(p: &Plan) -> R<Self> {
        let rev = p.files.revision();
        let aktuell = p.saved == p.doc && *p.saved_book == p.book;
        let bytes = projection(&p.doc, &p.book, rev.filter(|_| aktuell))?;
        let mut projekt = Project::from_plan(&bytes).map_err(|e| format!("{e:#}"))?;
        // Committing a file changes the CLI's source hash. The in-memory
        // physical model stays the same, including for the HAM solver.
        projekt.source = bp::store::fingerprint(&(&projekt.uid, &projekt.cases[0].model));
        let mut hinweise = projekt.cases[0].model.questions.clone();
        let mut energie_offen = Vec::new();
        let zonen = match auswerten(&p.doc, &p.book) {
            Ok(s) => {
                let u = Uebergabe::aus(&s);
                if let Err(e) = zonen_anwenden(&mut projekt, &u) {
                    energie_offen.push(e)
                }
                if !u.bestaetigt {
                    energie_offen.push("Thermische Zonen zuerst übernehmen.".into());
                }
                energie_offen.extend(u.inhalt.offen.clone());
                if !u.inhalt.luftwege.is_empty() {
                    energie_offen
                        .push("Überströmung ist im Stundenverfahren noch nicht abgebildet.".into());
                }
                Some(u)
            }
            Err(e) => {
                energie_offen.push(e);
                None
            }
        };
        if let Some(stand) = &p.book.bauphysik {
            projekt.site.date = stand.stichtag.clone();
        }
        let basis = eingaben(&projekt);
        let stand = p
            .book
            .bauphysik
            .as_deref()
            .cloned()
            .unwrap_or_else(|| Stand {
                schema: VERSION.into(),
                projekt: projekt.uid.clone(),
                blick: None,
                stichtag: projekt.site.date.clone(),
                quelle: Default::default(),
                ausgabe: Default::default(),
                annahme: [true; 2],
                eingaben: Vec::new(),
                wetter: None,
                befunde: vec![],
                historisch: vec![],
                anschlussfeuchte: vec![],
                glaser: Default::default(),
                klima: Default::default(),
                fem: Default::default(),
                linie: Default::default(),
                zusatz: vec![],
            });
        if stand.schema != VERSION || stand.projekt != projekt.uid {
            return Err("Fachstand gehört zu einem anderen Projekt oder Format.".into());
        }
        let mut v = basis.clone();
        let mut konflikte = vec![];
        for w in &stand.eingaben {
            let (k, weg) = w.pfad.split_last().ok_or("Ungültiger Eingabepfad")?;
            let Some(map) = weg
                .iter()
                .try_fold(&mut v, |t, key| t.get_mut(key))
                .and_then(Value::as_object_mut)
            else {
                konflikte.push(format!(
                    "{} · Zuordnung fehlt, bisheriger Wert {}",
                    w.pfad.join(" · "),
                    w.wert.as_ref().unwrap_or(&Value::Null)
                ));
                continue;
            };
            if map.get(k) != w.basis.as_ref() && map.get(k) != w.wert.as_ref() {
                konflikte.push(w.pfad.join(" · "));
            }
            if let Some(x) = &w.wert {
                map.insert(k.clone(), x.clone());
            } else {
                map.remove(k);
            }
        }
        einsetzen(&mut projekt, v)?;
        if let Some(w) = &stand.wetter {
            match w.lesen() {
                Ok((daten, ort)) => {
                    projekt.weather = daten;
                    projekt.weather_site = ort;
                }
                Err(e) => hinweise.push(format!("Wetter neu einlesen · {e}")),
            }
        }
        for c in &projekt.cases {
            for id in c.per_zone.keys() {
                if !c.model.zones.iter().any(|z| &z.id == id) {
                    energie_offen.push(format!("Raum {id} neu zuordnen."));
                }
            }
        }
        let mut studie = Study::new(projekt);
        for b in &stand.anschlussfeuchte {
            match b.lesen::<bp::engine::joint_hygro::Survey>() {
                Ok(q)
                    if q.case < 2
                        && bp::engine::joint_hygro::stamp(&studie.project, q.case) == q.stamp =>
                {
                    studie.joint_runs.push(q)
                }
                _ => hinweise.push("Anschlussfeuchte neu berechnen.".into()),
            }
        }
        for b in &stand.befunde {
            match b.lesen::<Record>() {
                Ok(r)
                    if r.case < 2
                        && r.zone < studie.case().model.zones.len()
                        && r.result.validate().is_ok() =>
                {
                    studie.records.push(r)
                }
                _ => {
                    hinweise.push("Ergebnis fehlt oder ist beschädigt. Bitte neu berechnen.".into())
                }
            }
        }
        let mut historisch = vec![];
        for b in &stand.historisch {
            match b.lesen::<(Herkunft, Record)>() {
                Ok((quelle, r)) if r.case < 2 && r.result.validate().is_ok() => {
                    historisch.push((quelle, r))
                }
                _ => hinweise.push("Historisches Ergebnis beschädigt.".into()),
            }
        }
        studie.opening = None;
        if let Some((i, raum, token)) = &stand.blick {
            if *i < 2 {
                studie.selected = *i;
            }
            if let Some(z) = studie.case().model.zones.iter().position(|a| &a.id == raum) {
                studie.zone = z;
                let id = studie
                    .case()
                    .model
                    .openings()
                    .find(|(f, o)| f.from == z && token.as_ref() == Some(&o.token))
                    .map(|(_, o)| o.id);
                studie.opening = id;
                if token.is_some() && id.is_none() {
                    hinweise.push("Gespeicherte Öffnung fehlt. Zuordnung prüfen.".into());
                }
            } else {
                hinweise.push(format!("Raum {raum} fehlt. Zuordnung prüfen."));
            }
        }
        if let Some(id) = p.sel {
            // Innentüren gehören zu zwei Raumseiten. Bei derselben Öffnung
            // bleibt die gespeicherte Seite vor der Reihenfolge der Flächen.
            let token = p.book.identity.part("item", id);
            let ziel = studie.case().model.openings()
                .filter(|(_, o)| o.id == id && o.token == token)
                .min_by_key(|(f, _)| studie.opening != Some(id) || f.from != studie.zone)
                .map(|(f, _)| f.from);
            if let Some(zone) = ziel {
                studie.zone = zone;
                studie.opening = Some(id);
            }
        }
        let mut zusatz = std::collections::BTreeMap::new();
        for paket in &stand.zusatz {
            match paket.lesen::<((usize, usize), (String, Value))>() {
                Ok((key, value)) if key.0 < 2 => {
                    zusatz.insert(key, value);
                }
                _ => hinweise.push("Zusatzrechnung neu berechnen.".into()),
            }
        }
        Ok(Self {
            studie,
            historisch,
            zusatz,
            zonen,
            stand,
            hinweise,
            energie_offen,
            konflikte,
            basis,
            vorher: vec![],
            revision: p.revision.current(),
            datei: rev.map(|r| r.number),
            gespeichert: rev.map(|r| r.digest.clone()),
            original: bytes,
        })
    }
    pub fn quellwechsel(&mut self, i: usize, bisher: Herkunft) {
        if bisher == self.stand.herkunft(i) {
            return;
        }
        let mut aktuell = Vec::new();
        for r in self.studie.records.drain(..) {
            if r.case == i {
                self.historisch.push((bisher.clone(), r));
            } else {
                aktuell.push(r)
            }
        }
        self.studie.records = aktuell;
        self.studie.joint_runs.retain(|q| q.case != i);
    }
    /// Rebuild the proposed geometry through PLAN's normal opening command.
    /// Both variants refer to the same proposed model. Old records retain
    /// their original dependency stamp until they are explicitly replaced.
    pub fn fenster(&mut self, p: &Plan, id: u32, breite: f64) -> R<(Doc, Book)> {
        use crate::mitrechnung::entscheidung::vorgang::Vorgang;
        let m = &self.studie.case().model;
        let (f, o) = m.opening(id).ok_or("Öffnung fehlt")?;
        if !o.window() || !breite.is_finite() || breite <= 0. {
            return Err("Fensterbreite prüfen.".into());
        }
        let geschoss = m.zones[f.from].floor;
        let (d, b) = Vorgang::Fensterbreite {
            geschoss,
            fenster: id,
            breite,
        }
        .erproben(&p.doc, &p.book, p.linked)?;
        let bytes = projection(&d, &b, None)?;
        let mut neu = Project::from_plan(&bytes).map_err(|e| format!("{e:#}"))?;
        neu.source = bp::store::fingerprint(&(&neu.uid, &neu.cases[0].model));
        let zonen = Uebergabe::aus(&auswerten(&d, &b)?);
        zonen_anwenden(&mut neu, &zonen)?;
        let alt = &self.studie.project;
        if !neu.cases[0]
            .model
            .zones
            .iter()
            .map(|z| &z.id)
            .eq(alt.cases[0].model.zones.iter().map(|z| &z.id))
        {
            return Err("Raumzuordnung hat sich geändert. Vorschau abgebrochen.".into());
        }
        let (vor, fen) = alt.cases[0]
            .model
            .opening(id)
            .ok_or("Ausgangsfenster fehlt")?;
        let (nach, neu_fen) = neu.cases[0].model.opening(id).ok_or("Zielfenster fehlt")?;
        if fen.token != neu_fen.token || vor.token != nach.token {
            return Err("Objektbezug geändert.".into());
        }
        let mut vorher = vec![format!(
            "F{id} · W{} · {} · {}",
            vor.wall, fen.token, vor.token
        )];
        for (titel, a, b, einheit) in [
            ("Breite", fen.width(), neu_fen.width(), "m"),
            ("Öffnung", fen.area, neu_fen.area, "m²"),
            ("Wand opak", vor.opaque, nach.opaque, "m²"),
            ("Wand brutto", vor.gross, nach.gross, "m²"),
        ] {
            vorher.push(format!(
                "{titel}   {a:.4} → {b:.4} {einheit}   ({:+.4} {einheit})",
                b - a
            ));
        }
        let kanten = |c: &bp::model::Case| {
            let mut liste = std::collections::BTreeMap::<String, f64>::new();
            for l in &c.junctions().graph.lines {
                if l.floor == geschoss && l.zones.contains(&vor.from) {
                    *liste
                        .entry(format!("{} · {}", l.kind.name(false), l.label()))
                        .or_default() += l.metres;
                }
            }
            liste
        };
        let vorher_l = kanten(&alt.cases[0]);
        let nachher_l = kanten(&neu.cases[0]);
        for k in vorher_l
            .keys()
            .chain(nachher_l.keys())
            .collect::<BTreeSet<_>>()
        {
            let a = vorher_l.get(k).copied().unwrap_or_default();
            let b = nachher_l.get(k).copied().unwrap_or_default();
            if (a - b).abs() > 1e-6 {
                vorher.push(format!("{k}   {a:.4} → {b:.4} m"));
            }
        }
        let zielraum=nach.from;
        self.vorher = vorher;
        neu.site.date = self.stand.stichtag.clone();
        let basis = eingaben(&neu);
        einsetzen(&mut neu, eingaben(alt))?;
        neu.weather = alt.weather.clone();
        neu.weather_site = alt.weather_site.clone();
        self.studie.zone = zielraum;
        self.studie.opening = Some(id);
        self.studie.project = neu;
        self.original = bytes;
        self.basis = basis;
        self.energie_offen = zonen.inhalt.offen.clone();
        if !zonen.bestaetigt {
            self.energie_offen
                .push("Thermische Zonen zuerst übernehmen.".into());
        }
        if !zonen.inhalt.luftwege.is_empty() {
            self.energie_offen.push("Überströmung prüfen.".into());
        }
        self.zonen = Some(zonen);
        Ok((d, b))
    }
    pub fn pruefen(&self, i: usize) -> R<()> {
        if self.stand.quelle[i].trim().is_empty() || self.stand.ausgabe[i].trim().is_empty() {
            return Err("Quelle und Ausgabestand der Eingaben ergänzen.".into());
        }
        if !self.konflikte.is_empty() {
            return Err("Geänderte Quellen zuerst prüfen.".into());
        }
        self.studie.project.validate().map_err(fehler)
    }

    pub fn speichern(&self, p: &mut Plan, entwurf: Option<(Doc, Book)>) -> R<()> {
        if p.revision.current() != self.revision || p.book.meta.uid != self.stand.projekt {
            return Err("Plan hat sich geändert. Fachstand neu laden.".into());
        }
        if !self.konflikte.is_empty() {
            return Err("Geänderte Quellen zuerst prüfen.".into());
        }
        let mut s = self.stand.clone();
        self.pruefen(self.studie.selected)?;
        s.stichtag = self.studie.project.site.date.clone();
        let m = &self.studie.case().model;
        let token = self
            .studie
            .opening
            .and_then(|id| m.openings().find(|(f, o)| f.from == self.studie.zone && o.id == id))
            .map(|(_, o)| o.token.clone());
        s.blick = Some((
            self.studie.selected,
            m.zones[self.studie.zone].id.clone(),
            token,
        ));
        s.eingaben.clear();
        unterschied(
            &[],
            &self.basis,
            &eingaben(&self.studie.project),
            &mut s.eingaben,
        );
        for i in 0..2 {
            if s.eingaben
                .iter()
                .any(|w| w.pfad.first() == Some(&i.to_string()))
                || s.fem[i].is_some()
                || s.glaser[i].is_some()
                || s.linie[i].is_some()
            {
                self.pruefen(i)?;
            }
        }
        let q = &self.studie.project;
        s.wetter = if q.weather.hours.is_empty() {
            None
        } else {
            Some(Paket::neu(&(&q.weather, &q.weather_site))?)
        };
        s.zusatz = self
            .zusatz
            .iter()
            .map(|eintrag| Paket::neu(&eintrag))
            .collect::<R<_>>()?;
        s.anschlussfeuchte = self
            .studie
            .joint_runs
            .iter()
            .map(Paket::neu)
            .collect::<R<_>>()?;
        s.historisch = self.historisch.iter().map(Paket::neu).collect::<R<_>>()?;
        s.befunde = self
            .studie
            .records
            .iter()
            .filter(|r| match &r.result {
                bp::study::Output::Energy(v) => v.zones.len() == q.cases[r.case].model.zones.len(),
                _ => true,
            })
            .map(Paket::neu)
            .collect::<R<_>>()?;
        let (doc, mut book) = entwurf.unwrap_or_else(|| (p.doc.clone(), p.book.clone()));
        book.bauphysik = Some(Box::new(s));
        p.try_commit_all(doc, book, false)
    }
}

/// Consume the same typed payload as "Übergabe kopieren". Only a complete
/// bijection can transfer profiles. Do not mix mechanical and outdoor flows.
fn zonen_anwenden(p: &mut Project, u: &Uebergabe) -> R<()> {
    let m = &p.cases[0].model;
    let e = &u.einheiten;
    if u.schema != crate::zonen::uebergabe::SCHEMA
        || u.projekt != p.uid
        || u.index != m.revision
        || u.pruefsumme != crate::rechnung::pruefsumme(&u.inhalt)
        || (e.flaeche, e.volumen, e.temperatur, e.last, e.luft) != ("m²", "m³", "°C", "W", "m³/h")
    {
        return Err("Zonenstand, Projekt oder Einheiten stimmen nicht überein.".into());
    }
    let mut ids = BTreeSet::new();
    let mut profile = std::collections::BTreeMap::new();
    for r in &u.inhalt.raeume {
        let z = m
            .zones
            .iter()
            .find(|z| z.id == r.id)
            .ok_or_else(|| format!("{} · Raum fehlt", r.name))?;
        if !ids.insert(&r.id)
            || z.floor != r.geschoss
            || !z.area.is_finite()
            || z.area <= 0.
            || !z.volume.is_finite()
            || z.volume <= 0.
            || !r.volumen.is_finite()
            || !r.flaeche.is_finite()
            || (z.volume - r.volumen).abs() > 1e-5
            || (z.area - r.flaeche).abs() > 1e-5
        {
            return Err(format!("{} · Raumbezug, Bodenfläche und Luftvolumen prüfen.", r.name));
        }
        let gruppe = u
            .inhalt
            .zonen
            .iter()
            .find(|g| Some(&g.id) == r.zone.as_ref())
            .ok_or_else(|| format!("{} · Thermische Zone fehlt.", r.name))?;
        let mut nutzung = p.cases[0].usage.clone();
        nutzung.free_floating = gruppe.konditionierung == Konditionierung::Unbeheizt;
        if let Some(t) = &r.heizsoll {
            nutzung.heat = t.wert;
        }
        if gruppe.konditionierung == Konditionierung::BeheiztGekuehlt {
            nutzung.cool = gruppe
                .kuehlsoll
                .as_ref()
                .ok_or_else(|| format!("{} · Kühlsoll fehlt.", gruppe.name))?
                .wert;
        } else {
            nutzung.max_cool_w = Some(0.);
        }
        if let Some(last) = &r.innere_last {
            // The PLAN value already includes people. Never add the default person a second time.
            nutzung.occupancy = 0.;
            nutzung.watt_per_m2 = last.wert / z.area;
        }
        if let Some(q) = &r.aussenluft {
            nutzung.air_change = q.wert / z.volume;
        }
        profile.insert(r.id.clone(), nutzung);
    }
    if ids.len() != m.zones.len() {
        return Err("Unvollständige Raumzuordnung.".into());
    }
    for c in &mut p.cases {
        c.per_zone = profile.clone();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::referenzgebaeude::bauen;
    use bp::{
        engine::Cancel,
        study::{calculate, Method, Output},
    };
    fn werte(s: &Study) -> (f64, f64, f64) {
        let m = &s.case().model;
        let (f, o) = m.opening(13).expect("F13");
        assert_eq!(f.wall, 3);
        (f.gross, f.opaque, o.area)
    }
    fn nah(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-5, "{a} statt {b}");
    }

    #[test]
    fn luft_ueber_treppe_bleibt_ohne_zusaetzliche_bodenflaeche() -> R<()> {
        let p = bauen(&crate::referenzwohnhaus::GEBAEUDE)?;
        let d = Daten::laden(&p)?;
        let m = &d.studie.case().model;
        let (f, _) = m.opening(13).expect("F13 im Wohnhaus");
        let z = &m.zones[f.from];
        assert!(z.name.ends_with("R 04"), "{}", z.name);
        // 2,73 m lichte Höhe. Das Raumbuch schneidet die Treppenöffnung
        // heraus, das Luftvolumen reicht über die gesamte Raumkontur.
        nah(z.height, 2.73);
        assert!((z.area * z.height - 93.8394).abs() < 0.0001);
        assert!((z.volume - 104.3799).abs() < 0.0001);
        let mut u = d.zonen.ok_or("Zonen fehlen")?;
        let r = u.inhalt.raeume.iter_mut().find(|r| r.id == z.id).unwrap();
        nah(r.flaeche, z.area);
        nah(r.volumen, z.volume);
        // Ein neuer Prüfwert für einen abweichenden Raum darf die
        // fachliche Zuordnung nicht erzwingen.
        let netto = z.area * z.height;
        let raum = f.from;
        r.volumen = netto;
        u.pruefsumme = crate::rechnung::pruefsumme(&u.inhalt);
        let variante = d.studie.selected;
        let mut projekt = d.studie.project;
        let fehler = zonen_anwenden(&mut projekt, &u).unwrap_err();
        assert!(fehler.contains("Luftvolumen"), "{fehler}");
        let energie = Method::Energy.stamp(&projekt, variante, 0);
        let schall = Method::Sound.stamp(&projekt, variante, raum);
        let anschluss = Method::Bridge.stamp(&projekt, variante, 0);
        projekt.cases[variante].model.zones[raum].volume = netto;
        // Auch bei gleichem Projekt und derselben Raumkennung dürfen die
        // alten Energie- und Schallwerte nicht als aktuell erscheinen.
        assert_ne!(energie, Method::Energy.stamp(&projekt, variante, 0));
        assert_ne!(schall, Method::Sound.stamp(&projekt, variante, raum));
        assert_eq!(anschluss, Method::Bridge.stamp(&projekt, variante, 0));
        Ok(())
    }

    #[test]
    fn innentuer_behaelt_die_raumseite() -> R<()> {
        let mut p = bauen(&crate::referenzhotel::GEBAEUDE)?;
        let mut d = Daten::laden(&p)?;
        let m = &d.studie.case().model;
        let (f, o) = m.openings()
            .find(|(f, o)| !o.window() && m.opening(o.id).is_some_and(|(a, _)| a.from != f.from))
            .expect("Hotel mit Tür zwischen zwei Räumen");
        let (id, raum) = (o.id, m.zones[f.from].id.clone());
        d.studie.zone = f.from;
        d.studie.opening = Some(id);
        d.stand.quelle[0] = "Referenzhotel".into();
        d.stand.ausgabe[0] = "Seitenbezug".into();
        d.speichern(&mut p, None)?;
        for wahl in [None, Some(id)] {
            p.sel = wahl;
            let s = Daten::laden(&p)?.studie;
            assert_eq!(s.opening, Some(id));
            assert_eq!(s.case().model.zones[s.zone].id, raum);
        }
        Ok(())
    }

    #[test]
    fn fenster_mit_fachwert_als_ein_schritt() -> R<()> {
        let mut p = bauen(&crate::referenzwohnhaus::GEBAEUDE)?;
        let mut d = Daten::laden(&p)?;
        let (brutto, wand, glas) = werte(&d.studie);
        nah(brutto, 16.38);
        nah(wand, 10.7074);
        nah(glas, 5.6726);
        let pfad = std::env::temp_dir().join(format!("Studie-{}.kionovbp", bp::store::unique()));
        d.studie.save(&pfad).map_err(fehler)?;
        let bytes = std::fs::read(&pfad).map_err(fehler)?;
        std::fs::remove_file(pfad).map_err(fehler)?;
        let s = Study::preview_import(&bytes, &d.studie.project).map_err(fehler)?;
        let mut fremd = s.project.clone();
        fremd.uid.push('x');
        assert!(Study::preview_import(&bytes, &fremd).is_err());
        let v = d.fenster(&p, 13, 3.)?;
        assert!(Study::preview_import(&bytes, &d.studie.project).is_err());
        println!("{:?}", d.vorher);
        let (neu, opak, fenster) = werte(&d.studie);
        nah(neu, brutto);
        nah(opak, 9.60);
        nah(fenster, 6.78);
        nah(glas + wand, neu);
        d.stand.quelle[0] = "Handfall".into();
        d.stand.ausgabe[0] = "1".into();
        d.studie.project.cases[0].fabric.uw = 1.07;
        d.speichern(&mut p, Some(v))?;
        let path = std::env::temp_dir().join(format!("Bauphysik-{}.kplan", bp::store::unique()));
        crate::modellkern::save(&path, &p.doc, &p.book, None)?;
        let (doc, book, _) = crate::modellkern::load(&path)?;
        std::fs::remove_file(path).map_err(fehler)?;
        let mut neu = Plan::new(&Default::default());
        neu.load_project(doc, book, "Prüfung");
        let s = Daten::laden(&neu)?.studie;
        assert_eq!(s.opening, Some(13));
        nah(werte(&s).2, 6.78);
        nah(s.case().fabric.uw, 1.07);
        p.history(false);
        assert!(p.book.bauphysik.is_none());
        nah(werte(&Daten::laden(&p)?.studie).2, 5.6726);
        p.history(true);
        nah(werte(&Daten::laden(&p)?.studie).2, 6.78);
        Ok(())
    }

    fn vergleich_transmission(p: &Plan, fall: &bp::model::Case, referenz: f64) -> R<()> {
        // Hand comparison at the same U-values, without line or point losses.
        let mut s = crate::analyse::Settings::example();
        let m = crate::analyse::huelle::Model::from_plan(&p.doc, &p.book);
        let alt = crate::analyse::thermal(&m, &s)?;
        nah(alt.degree_hours, 22500.);
        let delta = alt.variants[0].energy_kwh - alt.variants[1].energy_kwh;
        assert!((delta - referenz).abs() < 0.1, "Differenz {delta} kWh");
        for v in &alt.variants {
            let mut c = fall.clone();
            let f = &mut c.fabric;
            f.layers.truncate(1);
            f.layers[0].mm = v.mm;
            f.layers[0].conductivity = 0.04;
            f.layers[0].material = None;
            f.rsi = 0.3;
            f.rse = 0.3;
            f.strip = None;
            f.extra_strips.clear();
            f.uw = 1.2;
            f.door_u = 1.8;
            f.floor_u = 0.35;
            f.roof_u = 0.25;
            f.psi = 0.;
            f.chi = 0.;
            c.bridges.active = false;
            let h = bp::engine::thermal::heat(&c).map_err(fehler)?;
            nah(h.h, v.h_w_k);
            nah(h.h * alt.degree_hours / 1000., v.energy_kwh);
        }
        s.groups[0].values[3].number = Some(80.);
        let gleich = crate::analyse::thermal(&m, &s)?;
        nah(gleich.variants[0].energy_kwh, gleich.variants[1].energy_kwh);
        println!("80/160 mm · {delta:.4} kWh · 80/80 mm · 0 kWh");
        Ok(())
    }
    #[test]
    fn gebaeude_und_fachanwendung() -> R<()> {
        for (g, n, volumen) in [
            (&crate::referenzbuero::GEBAEUDE, 80, 1855.6958),
            (&crate::referenzmehrfamilienhaus::GEBAEUDE, 68, 590.5318),
            (&crate::referenzhotel::GEBAEUDE, 121, 1441.8301),
        ] {
            let mut p = bauen(g)?;
            let mut d = Daten::laden(&p)?;
            let model = &d.studie.case().model;
            assert_eq!(model.zones.len(), n);
            let sum: f64 = model
                .zones
                .iter()
                .filter(|z| z.floor == p.book.index())
                .map(|z| z.volume)
                .sum();
            assert!((sum - volumen).abs() < 0.05, "{} · {sum}", g.name);
            let z = d.zonen.as_ref().ok_or("Zonen fehlen")?;
            assert_eq!(z.inhalt.raeume.len(), n);
            assert_eq!(d.studie.case().per_zone.len(), n, "{:?}", d.energie_offen);
            if n == 68 {
                let eg = model
                    .zones
                    .iter()
                    .position(|a| a.name.contains("0.1.03"))
                    .ok_or("0.1.03 fehlt")?;
                let nachbarn = model
                    .horizontal
                    .iter()
                    .filter_map(|f| {
                        let to = f.to?;
                        if f.from == eg {
                            Some(&model.zones[to].name)
                        } else if to == eg {
                            Some(&model.zones[f.from].name)
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>();
                assert!(
                    nachbarn.iter().any(|n| n.contains("Fahrrad"))
                        && nachbarn.iter().any(|n| n.contains("Schlaf")),
                    "{nachbarn:?}"
                );
            }
            let externes =
                Project::from_plan(&projection(&p.doc, &p.book, None)?).map_err(fehler)?;
            let externes = &externes.cases[0];
            vergleich_transmission(
                &p,
                externes,
                match n {
                    80 => 3754.490,
                    68 => 2312.082,
                    _ => 3660.953,
                },
            )?;
            let j = externes.junctions();
            assert_eq!(d.studie.case().junctions().graph, j.graph);
            for f in &model.faces {
                nah(
                    f.opaque + f.openings.iter().map(|o| o.area).sum::<f64>(),
                    f.gross,
                );
            }
            let vergleich = bp::engine::thermal::heat(externes).map_err(fehler)?;
            let r = calculate(
                &d.studie.project,
                0,
                0,
                Method::Heat,
                Path::new("."),
                &Cancel::default(),
            )
            .map_err(fehler)?;
            let Output::Heat(h) = &r.result else {
                unreachable!()
            };
            nah(vergleich.h, h.h);
            println!(
                "{} · {sum:.4} m³ · {} Linien · {:.4} m · {:.4} W/K",
                g.name,
                j.graph.lines.len(),
                j.graph.length(),
                h.h
            );
            assert!(d.studie.insert(r));
            d.stand.quelle[0] = "Synthetische Vorgaben".into();
            d.stand.ausgabe[0] = "1".into();
            d.speichern(&mut p, None)?;
            let mut daten = Daten::laden(&p)?;
            if n == 80 {
                let dir =
                    std::env::temp_dir().join(format!("Bauphysik-Bericht-{}", bp::store::unique()));
                super::super::ergebnis::bericht(&daten, &dir)?;
                let angebot: Value =
                    serde_json::from_slice(&std::fs::read(dir.join("PLAN.json")).map_err(fehler)?)
                        .map_err(fehler)?;
                assert_eq!(angebot["freigabe"], false);
                assert_eq!(angebot["ergebnisse"][0]["aktuell"], true);
                assert_eq!(angebot["projekt"], daten.studie.project.uid);
                std::fs::remove_dir_all(&dir).map_err(fehler)?;
            }
            if n == 121 {
                let c = &mut daten.studie.project.cases[0];
                let z = c
                    .model
                    .zones
                    .iter()
                    .position(|a| a.name.contains("E.19"))
                    .ok_or("E.19 fehlt")?;
                let ids = c
                    .model
                    .zones
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != z)
                    .take(3)
                    .map(|(_, a)| a.id.clone())
                    .collect::<Vec<_>>();
                let vorher = c.per_zone[&ids[2]].start_hour;
                c.per_zone.get_mut(&c.model.zones[z].id).unwrap().start_hour = 9;
                super::super::eingabe::profil(c, z, &ids[..2].iter().cloned().collect())?;
                assert_eq!(c.per_zone[&ids[0]].start_hour, 9);
                assert_eq!(c.per_zone[&ids[1]].start_hour, 9);
                assert_eq!(c.per_zone[&ids[2]].start_hour, vorher);
                daten.speichern(&mut p, None)?;
                p.history(false);
                assert_eq!(
                    Daten::laden(&p)?.studie.case().per_zone[&ids[0]].start_hour,
                    d.studie.case().per_zone[&ids[0]].start_hour
                );
            }
            let mut s = daten.studie;
            assert!(s.active(Method::Heat, 0, 0).is_some());
            s.project.cases[0].optics.day = 70;
            assert!(s.active(Method::Heat, 0, 0).is_some());
            s.project.cases[0].fabric.uw += 0.1;
            assert!(s.active(Method::Heat, 0, 0).is_none());
        }
        Ok(())
    }
}
