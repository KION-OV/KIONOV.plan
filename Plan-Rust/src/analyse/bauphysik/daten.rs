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
use std::{collections::BTreeSet, io::Read};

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
    pub(crate) italienisch: bool,
    #[serde(default)]
    blick: Option<(usize, String, Option<String>)>,
    stichtag: String,
    #[serde(default)]
    pub(super) schutz: [BTreeSet<String>; 2],
    #[serde(default)]
    namen: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    flaechen: std::collections::BTreeMap<String, f64>,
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
    #[serde(default, skip_serializing_if = "ohne_verknuepfung")]
    pub(super) plan_psi: [huelldaten::Bindungen; 2],
    #[serde(default)]
    zusatz: Vec<Paket>,
    #[serde(default)]
    pub(super) glaser: [Option<serde_json::Value>; 2],
    #[serde(default)]
    pub(super) gutachten: [Option<Value>; 2],
}

fn ohne_verknuepfung(links: &[huelldaten::Bindungen; 2]) -> bool {
    links.iter().all(|l| l.is_empty())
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
    #[serde(serialize_with = "text_schreiben", deserialize_with = "text_lesen")]
    daten: std::sync::Arc<str>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    felder: Vec<Paket>,
}
fn text_schreiben<S: serde::Serializer>(v: &str, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(v)
}
fn text_lesen<'de, D: serde::Deserializer<'de>>(d: D) -> Result<std::sync::Arc<str>, D::Error> {
    String::deserialize(d).map(Into::into)
}
impl Paket {
    pub(super) fn neu(wert: &impl Serialize) -> R<Self> {
        let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
        serde_json::to_writer(&mut z, wert).map_err(fehler)?;
        let bytes = z.finish().map_err(fehler)?;
        Ok(Self {
            sha256: crate::referenzen::sha256(&bytes),
            daten: STANDARD.encode(bytes).into(),
            felder: vec![],
        })
    }
    // Keep individual state fields in independently checked blocks. A clone
    // of the project history shares their compressed contents. Old monolithic
    // records remain readable. The enclosing manifest pins order and count.
    fn ergebnis(q: Option<&Herkunft>, r: &Record) -> R<Self> {
        if let bp::study::Output::Hygro(h) = &r.result {
            if h.result
                .frames
                .iter()
                .map(|f| f.fields.len())
                .sum::<usize>()
                > 8192
            {
                let mut kopf = r.clone();
                let bp::study::Output::Hygro(v) = &mut kopf.result else {
                    unreachable!()
                };
                let frames = std::mem::take(&mut v.result.frames);
                let felder = frames.iter().map(Self::neu).collect::<R<Vec<_>>>()?;
                let liste = felder.iter().map(|f| &f.sha256).collect::<Vec<_>>();
                let mut paket = Self::neu(&("HAM/1", q, kopf, liste))?;
                paket.felder = felder;
                return Ok(paket);
            }
        }
        if let Some(q) = q {
            Self::neu(&(q, r))
        } else {
            Self::neu(r)
        }
    }
    fn laden(&self, alt: bool) -> R<(Option<Herkunft>, Record)> {
        if self.felder.is_empty() {
            return if alt {
                self.lesen::<(Herkunft, Record)>()
                    .map(|(q, r)| (Some(q), r))
            } else {
                self.lesen::<Record>().map(|r| (None, r))
            };
        }
        let (version, q, mut r, liste): (String, Option<Herkunft>, Record, Vec<String>) =
            self.lesen()?;
        if version != "HAM/1"
            || q.is_some() != alt
            || liste.len() != self.felder.len()
            || liste.len() > 1001
        {
            return Err("Feldverzeichnis unvollständig".into());
        }
        let bp::study::Output::Hygro(h) = &mut r.result else {
            return Err("Unbekanntes Feld".into());
        };
        let n = h
            .result
            .shape()
            .into_iter()
            .try_fold(1usize, |x, y| x.checked_mul(y))
            .ok_or("Ungültiges Netz")?;
        if n == 0 || n > 120000 || n * liste.len() > 2_000_000 || !h.result.frames.is_empty() {
            return Err("Ungültiges Netz".into());
        }
        for (teil, hash) in self.felder.iter().zip(liste) {
            if teil.sha256 != hash || !teil.felder.is_empty() {
                return Err("Feldzuordnung beschädigt".into());
            }
            let f: bp::engine::hygro::Frame = teil.lesen()?;
            if f.fields.len() != n {
                return Err("Feldgröße stimmt nicht".into());
            }
            h.result.frames.push(f);
        }
        Ok((q, r))
    }
    pub(super) fn lesen<T: serde::de::DeserializeOwned>(&self) -> R<T> {
        let bytes = STANDARD.decode(self.daten.as_bytes()).map_err(fehler)?;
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
    "catalogue",
    "usage",
    "sound_paths",
    "bypasses",
    "scene",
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
        if let Some(mut cfg) = c.kh_static.take() {
            if !cfg.stock.items.is_empty() {
                *c = bp::klimahaus::static137::stock::prepare(c, &mut cfg).map_err(fehler)?;
            } else {
                c.kh_static = Some(cfg);
            }
        }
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
#[derive(Clone, Debug)]
pub(super) struct Konflikt {
    alt: Wert,
    neu: Option<Value>,
    fehlt: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Zusatz {
    pub i: usize,
    pub v: usize,
    pub raum: Option<String>,
    pub objekt: String,
    pub eingabe: u64,
    pub quelle: Herkunft,
    pub kennung: String,
    pub werte: Value,
}
impl Zusatz {
    pub fn bezug(&self, l: bp::model::Lang) -> String {
        if l == bp::model::Lang::It && matches!(self.v, 6 | 13) {
            if let Some(title) = self.objekt.strip_prefix("Referenzaufbau · ") {
                return format!("Stratigrafia di riferimento · {title}");
            }
        }
        self.objekt.clone()
    }

    pub fn passt(&self, d: &Daten, i: usize, v: usize) -> bool {
        if self.i != i || self.v != v {
            return false;
        }
        if let Some(raum) = &self.raum {
            if d.studie.project.cases[i]
                .model
                .zones
                .get(d.studie.zone)
                .is_none_or(|z| &z.id != raum)
            {
                return false;
            }
        }
        true
    }
}

#[derive(Clone, Debug)]
pub(super) struct Fensterfolge {
    pub titel: String,
    pub vorher: f64,
    pub nachher: f64,
    pub einheit: &'static str,
}
impl Fensterfolge {
    pub fn werte(&self, l: bp::model::Lang) -> (String, String) {
        let u = self.einheit;
        let delta = self.nachher - self.vorher;
        let vor = format!("{} {u}", l.num(self.vorher, 4));
        let mut nach = format!("{} {u}", l.num(self.nachher, 4));
        if delta.abs() > 1e-6 {
            nach.push_str(&format!(
                "   ({}{} {u})",
                if delta > 0. { "+" } else { "" },
                l.num(delta, 4)
            ));
        }
        (vor, nach)
    }
}
#[derive(Clone, Debug, Default)]
pub(super) struct Aenderung {
    pub bezug: String,
    pub token: String,
    pub folgen: Vec<Fensterfolge>,
}
#[derive(Clone)]
pub(super) struct Daten {
    pub planwerte: huelldaten::Planwerte,
    pub schaechte: Vec<huelle::Schachtabschnitt>,
    pub historisch: Vec<(Herkunft, Record)>,
    pub studie: Study,
    pub zonen: Option<Uebergabe>,
    pub hinweise: Vec<String>,
    pub energie_offen: Vec<String>,
    pub stand: Stand,
    pub zusatz: Vec<Zusatz>,
    pub pruefung: super::dateien::Stand,
    pub konflikte: Vec<Konflikt>,
    verwaist: std::collections::BTreeMap<(usize, String), Vec<Wert>>,
    ziele: std::collections::BTreeMap<(usize, String), BTreeSet<String>>,
    pub vorher: Aenderung,
    pub revision: u64,
    pub datei: Option<u64>,
    pub gespeichert: Option<String>,
    pub original: Vec<u8>,
    pub vorlage: Option<std::path::PathBuf>,
    basis: Value,
}
impl Daten {
    pub fn laden(p: &Plan) -> R<Self> {
        let sp = if p.book.bauphysik.as_ref().is_some_and(|s| s.italienisch) {
            bp::model::Lang::It
        } else {
            bp::model::Lang::De
        };
        let rev = p.files.revision();
        let aktuell = p.saved == p.doc && *p.saved_book == p.book;
        let (bytes, schaechte) = projektion_mit_schaechten(&p.doc, &p.book, rev.filter(|_| aktuell))?;
        let mut projekt = Project::from_plan(&bytes).map_err(|e| format!("{e:#}"))?;
        // Committing a file changes the CLI's source hash. The in-memory
        // physical model stays the same, including for the HAM solver.
        projekt.source = bp::store::fingerprint(&(&projekt.uid, &projekt.cases[0].model));
        let mut hinweise = projekt.cases[0].model.questions.clone();
        let mut energie_offen = Vec::new();
        let zonen = match auswerten(&p.doc, &p.book) {
            Ok(s) => {
                let u = Uebergabe::aus(&s);
                if let Err(e) = zonen_anwenden(sp, &mut projekt, &u) {
                    energie_offen.push(e)
                }
                if !u.bestaetigt {
                    energie_offen.push(
                        sp.t(
                            "Thermische Zonen zuerst übernehmen.",
                            "Applicare prima le zone termiche.",
                        )
                        .into(),
                    );
                }
                energie_offen.extend(u.inhalt.offen.clone());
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
        let planwerte = huelldaten::Planwerte::aus(&p.doc, &p.book, &projekt.cases[0]);
        let mut stand = p
            .book
            .bauphysik
            .as_deref()
            .cloned()
            .unwrap_or_else(|| Stand {
                schema: VERSION.into(),
                projekt: projekt.uid.clone(),
                blick: None,
                italienisch: false,
                stichtag: projekt.site.date.clone(),
                schutz: Default::default(),
                namen: Default::default(),
                flaechen: Default::default(),
                quelle: Default::default(),
                ausgabe: Default::default(),
                annahme: [true; 2],
                eingaben: Vec::new(),
                wetter: None,
                befunde: vec![],
                historisch: vec![],
                anschlussfeuchte: vec![],
                glaser: Default::default(),
                gutachten: Default::default(),
                klima: Default::default(),
                fem: Default::default(),
                linie: Default::default(),
                plan_psi: Default::default(),
                zusatz: vec![],
            });
        if stand.schema != VERSION || stand.projekt != projekt.uid {
            return Err(sp
                .t(
                    "Fachstand gehört zu einem anderen Projekt oder Format.",
                    "Lo studio appartiene a un altro progetto o formato.",
                )
                .into());
        }
        let mut v = basis.clone();
        let mut konflikte = vec![];
        let mut verwaist = std::collections::BTreeMap::<(usize, String), Vec<Wert>>::new();
        let raeume = &projekt.cases[0].model.zones;
        let neue_teilung = !stand.flaechen.is_empty()
            && (raeume.len() != stand.flaechen.len()
                || raeume.iter().any(|z| !stand.flaechen.contains_key(&z.id)));
        for w in &stand.eingaben {
            if let [var, gruppe, id, ..] = w.pfad.as_slice() {
                if gruppe == "per_zone"
                    && raeume.iter().find(|z| &z.id == id).is_none_or(|z| {
                        neue_teilung
                            && stand
                                .flaechen
                                .get(id)
                                .is_some_and(|a| (z.area - a).abs() > 1e-5)
                    })
                {
                    let i = var
                        .parse::<usize>()
                        .ok()
                        .filter(|i| *i < 2)
                        .ok_or(sp.t("Ungültige Variante", "Variante non valida"))?;
                    verwaist.entry((i, id.clone())).or_default().push(w.clone());
                    continue;
                }
            }
            let (k, weg) = w
                .pfad
                .split_last()
                .ok_or(sp.t("Ungültiger Eingabepfad", "Percorso di ingresso non valido"))?;
            let Some(map) = weg
                .iter()
                .try_fold(&mut v, |t, key| t.get_mut(key))
                .and_then(Value::as_object_mut)
            else {
                konflikte.push(Konflikt {
                    alt: w.clone(),
                    neu: None,
                    fehlt: true,
                });
                continue;
            };
            if map.get(k) != w.basis.as_ref() && map.get(k) != w.wert.as_ref() {
                konflikte.push(Konflikt {
                    alt: w.clone(),
                    neu: map.get(k).cloned(),
                    fehlt: false,
                });
            }
            if let Some(x) = &w.wert {
                map.insert(k.clone(), x.clone());
            } else {
                map.remove(k);
            }
        }
        einsetzen(&mut projekt, v)?;
        for (c, links) in projekt.cases.iter_mut().zip(&mut stand.plan_psi) {
            planwerte.abgleichen(c, links, &mut hinweise);
        }
        if let Some(w) = &stand.wetter {
            match w.lesen() {
                Ok((daten, ort)) => {
                    projekt.weather = daten;
                    projekt.weather_site = ort;
                }
                Err(e) => hinweise.push(fachtext!(
                    sp,
                    "Wetter neu einlesen · {e}",
                    "Reimportare il meteo · {e}"
                )),
            }
        }
        for c in &projekt.cases {
            for id in c.per_zone.keys() {
                if !c.model.zones.iter().any(|z| &z.id == id) {
                    energie_offen.push(fachtext!(
                        sp,
                        "Raum {id} neu zuordnen.",
                        "Riassegnare il locale {id}."
                    ));
                }
            }
        }
        let mut studie = Study::new(projekt);
        if stand.italienisch {
            studie.lang = bp::model::Lang::It;
        }
        for b in &stand.anschlussfeuchte {
            match b.lesen::<bp::engine::joint_hygro::Survey>() {
                Ok(q)
                    if q.case < 2
                        && bp::engine::joint_hygro::stamp(&studie.project, q.case) == q.stamp =>
                {
                    studie.joint_runs.push(q)
                }
                _ => hinweise.push(
                    sp.t(
                        "Anschlussfeuchte neu berechnen.",
                        "Ricalcolare l’umidità del nodo.",
                    )
                    .into(),
                ),
            }
        }
        for b in &stand.befunde {
            match b.laden(false) {
                Ok((None, r))
                    if r.case < 2
                        && r.zone < studie.case().model.zones.len()
                        && r.result.validate().is_ok() =>
                {
                    studie.records.push(r)
                }
                _ => hinweise.push(
                    sp.t(
                        "Ergebnis fehlt oder ist beschädigt. Bitte neu berechnen.",
                        "Risultato mancante o danneggiato. Ricalcolare.",
                    )
                    .into(),
                ),
            }
        }
        let mut historisch = vec![];
        for b in &stand.historisch {
            match b.laden(true) {
                Ok((Some(quelle), r)) if r.case < 2 && r.result.validate().is_ok() => {
                    historisch.push((quelle, r))
                }
                _ => hinweise.push(
                    sp.t(
                        "Historisches Ergebnis beschädigt.",
                        "Risultato storico danneggiato.",
                    )
                    .into(),
                ),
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
                    hinweise.push(
                        sp.t(
                            "Gespeicherte Öffnung fehlt. Zuordnung prüfen.",
                            "Manca l’apertura salvata. Verificare l’assegnazione.",
                        )
                        .into(),
                    );
                }
            } else {
                hinweise.push(fachtext!(
                    sp,
                    "Raum {raum} fehlt. Zuordnung prüfen.",
                    "Locale {raum} mancante. Verificare l’assegnazione."
                ));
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
        let mut zusatz = vec![];
        for paket in &stand.zusatz {
            let item: R<Zusatz> = paket.lesen::<Zusatz>().or_else(|_| {
                let ((i, v), (kennung, werte)) =
                    paket.lesen::<((usize, usize), (String, Value))>()?;
                if i >= 2 {
                    return Err("Variante".into());
                }
                Ok(Zusatz {
                    i,
                    v,
                    kennung,
                    werte,
                    quelle: stand.herkunft(i),
                    eingabe: 0,
                    raum: None,
                    objekt: sp
                        .t(
                            "Altstand · Bezug prüfen",
                            "Stato precedente · verificare il riferimento",
                        )
                        .into(),
                })
            });
            match item {
                Ok(q) if q.i < 2 && (6..14).contains(&q.v) && !q.kennung.is_empty() => {
                    zusatz.push(q)
                }
                _ => hinweise.push(
                    sp.t(
                        "Zusatzrechnung neu berechnen.",
                        "Ricalcolare il risultato aggiuntivo.",
                    )
                    .into(),
                ),
            }
        }
        Ok(Self {
            planwerte,
            schaechte,
            studie,
            pruefung: Default::default(),
            historisch,
            zusatz,
            zonen,
            stand,
            hinweise,
            energie_offen,
            konflikte,
            verwaist,
            ziele: Default::default(),
            basis,
            vorher: Default::default(),
            revision: p.revision.current(),
            datei: rev.map(|r| r.number),
            gespeichert: rev.map(|r| r.digest.clone()),
            original: bytes,
            vorlage: None,
        })
    }
    pub fn zusatz_abgeben(&mut self, v: usize, kennung: String, werte: Value) {
        let i = self.studie.selected;
        let c = self.studie.case();
        let raum = (v == 12).then(|| c.model.zones[self.studie.zone].id.clone());
        let objekt = match v {
            12 => c.model.zones[self.studie.zone].name.clone(),
            10 => werte["bezug"].as_str().unwrap_or("FEM-Schnitt").to_owned(),
            11 => self.stand.linie[i].clone().unwrap_or_default(),
            6 | 13 => format!(
                "{} · {}",
                c.section.as_deref().unwrap_or("Referenzaufbau"),
                self.stand.gutachten[i]
                    .as_ref()
                    .and_then(|v| v["title"].as_str())
                    .unwrap_or(&c.name)
            ),
            _ => self.studie.project.name.clone(),
        };
        self.zusatz
            .retain(|q| !(q.i == i && q.v == v && q.kennung == kennung && q.raum == raum));
        self.zusatz.push(Zusatz {
            i,
            v,
            raum,
            objekt,
            eingabe: self.revision,
            quelle: self.stand.herkunft(i),
            kennung,
            werte,
        });
    }
    pub fn konfliktwahl(&mut self, ui: &mut eframe::egui::Ui) {
        let sp = self.studie.lang;
        let mut bearbeitet = None;
        let mut aktuell = eingaben(&self.studie.project);
        let text = |v: Option<&Value>| match v {
            None => sp.t("Nicht zugeordnet", "Non assegnato").to_owned(),
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
        };
        for (i, k) in self.konflikte.iter().enumerate() {
            let w = &k.alt;
            let name = w
                .pfad
                .iter()
                .map(|feld| self.stand.namen.get(feld).unwrap_or(feld).as_str())
                .collect::<Vec<_>>()
                .join(" · ");
            ui.push_id(i, |ui| {
                ui.colored_label(
                    crate::app::RED,
                    fachtext!(sp, "Quelle geändert · {name}", "Fonte modificata · {name}"),
                );
                let eigen = w.pfad.iter().try_fold(&aktuell, |q, s| q.get(s));
                for (titel, wert) in [
                    (sp.t("Ursprünglich", "Originale"), w.basis.as_ref()),
                    (
                        sp.t("Jetzt im Modell", "Nel modello attuale"),
                        k.neu.as_ref(),
                    ),
                    (
                        sp.t("Eigener Wert", "Valore personalizzato"),
                        if k.fehlt { w.wert.as_ref() } else { eigen },
                    ),
                ] {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(titel);
                        ui.label(text(wert));
                    });
                }
                if !k.fehlt
                    && ui
                        .button(sp.t(
                            "Eigenen Wert als Abweichung behalten",
                            "Mantieni il valore personalizzato come eccezione",
                        ))
                        .clicked()
                {
                    bearbeitet = Some((i, false));
                }
                if ui
                    .button(if k.fehlt {
                        sp.t(
                            "Verwaisten Wert verwerfen",
                            "Scarta il valore senza riferimento",
                        )
                    } else {
                        sp.t(
                            "Aktuellen Modellwert übernehmen",
                            "Usa il valore attuale del modello",
                        )
                    })
                    .clicked()
                {
                    bearbeitet = Some((i, !k.fehlt));
                }
                ui.separator();
            });
        }
        if let Some((i, modell)) = bearbeitet {
            if modell {
                let k = &self.konflikte[i];
                let Some((feld, pfad)) = k.alt.pfad.split_last() else {
                    return;
                };
                let Some(o) = pfad
                    .iter()
                    .try_fold(&mut aktuell, |v, s| v.get_mut(s))
                    .and_then(Value::as_object_mut)
                else {
                    return;
                };
                if let Some(q) = &k.neu {
                    o.insert(feld.clone(), q.clone());
                } else {
                    o.remove(feld);
                }
                let mut neu = self.studie.project.clone();
                if let Err(e) = einsetzen(&mut neu, aktuell) {
                    ui.colored_label(crate::app::RED, e);
                    return;
                }
                self.studie.project = neu;
            }
            self.konflikte.remove(i);
        }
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
        let sp = self.studie.lang;
        use crate::mitrechnung::entscheidung::vorgang::Vorgang;
        let m = &self.studie.case().model;
        let (f, o) = m
            .opening(id)
            .ok_or(sp.t("Öffnung fehlt", "Manca l’apertura"))?;
        if !o.window() || !breite.is_finite() || breite <= 0. {
            return Err(sp
                .t(
                    "Fensterbreite prüfen.",
                    "Verificare la larghezza della finestra.",
                )
                .into());
        }
        let geschoss = m.zones[f.from].floor;
        let (d, b) = Vorgang::Fensterbreite {
            geschoss,
            fenster: id,
            breite,
        }
        .erproben(&p.doc, &p.book, p.linked)?;
        let (bytes, schaechte) = projektion_mit_schaechten(&d, &b, None)?;
        let mut neu = Project::from_plan(&bytes).map_err(|e| format!("{e:#}"))?;
        neu.source = bp::store::fingerprint(&(&neu.uid, &neu.cases[0].model));
        let zonen = Uebergabe::aus(&auswerten(&d, &b)?);
        zonen_anwenden(sp, &mut neu, &zonen)?;
        let alt = &self.studie.project;
        if !neu.cases[0]
            .model
            .zones
            .iter()
            .map(|z| &z.id)
            .eq(alt.cases[0].model.zones.iter().map(|z| &z.id))
        {
            return Err(sp
                .t(
                    "Raumzuordnung hat sich geändert. Vorschau abgebrochen.",
                    "Assegnazione del locale cambiata. Anteprima annullata.",
                )
                .into());
        }
        let (vor, fen) = alt.cases[0]
            .model
            .opening(id)
            .ok_or(sp.t("Ausgangsfenster fehlt", "Finestra iniziale mancante"))?;
        let (nach, neu_fen) = neu.cases[0]
            .model
            .opening(id)
            .ok_or(sp.t("Zielfenster fehlt", "Finestra di destinazione mancante"))?;
        if fen.token != neu_fen.token || vor.token != nach.token {
            return Err(sp
                .t("Objektbezug geändert.", "Riferimento all’oggetto cambiato.")
                .into());
        }
        let mut vorher = Aenderung {
            bezug: fachtext!(
                sp,
                "F{id} an W{} · {}",
                "F{id} su W{} · {}",
                vor.wall,
                m.zones[vor.from].name
            ),
            token: format!("{} · {}", fen.token, vor.token),
            folgen: vec![],
        };
        for (titel, a, b, einheit) in [
            (
                sp.t("Breite", "Larghezza"),
                fen.width(),
                neu_fen.width(),
                "m",
            ),
            (sp.t("Öffnung", "Apertura"), fen.area, neu_fen.area, "m²"),
            (
                sp.t("Wand opak", "Parete opaca"),
                vor.opaque,
                nach.opaque,
                "m²",
            ),
            (
                sp.t("Wand brutto", "Parete lorda"),
                vor.gross,
                nach.gross,
                "m²",
            ),
        ] {
            vorher.folgen.push(Fensterfolge {
                titel: titel.into(),
                vorher: a,
                nachher: b,
                einheit,
            });
        }
        let kanten = |c: &bp::model::Case| {
            let mut liste = std::collections::BTreeMap::<String, f64>::new();
            for l in &c.junctions().graph.lines {
                if l.floor == geschoss && l.zones.contains(&vor.from) {
                    *liste
                        .entry(format!(
                            "{} · {}",
                            l.kind.name(sp == bp::model::Lang::It),
                            l.label()
                        ))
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
                vorher.folgen.push(Fensterfolge {
                    titel: k.clone(),
                    vorher: a,
                    nachher: b,
                    einheit: "m",
                });
            }
        }
        let zielraum = nach.from;
        self.vorher = vorher;
        neu.site.date = self.stand.stichtag.clone();
        let basis = eingaben(&neu);
        let planwerte = huelldaten::Planwerte::aus(&d, &b, &neu.cases[0]);
        einsetzen(&mut neu, eingaben(alt))?;
        for (c, links) in neu.cases.iter_mut().zip(&mut self.stand.plan_psi) {
            planwerte.abgleichen(c, links, &mut self.hinweise);
        }
        self.planwerte = planwerte;
        self.schaechte = schaechte;
        neu.weather = alt.weather.clone();
        neu.weather_site = alt.weather_site.clone();
        self.studie.zone = zielraum;
        self.studie.opening = Some(id);
        self.studie.project = neu;
        self.original = bytes;
        self.basis = basis;
        self.energie_offen = zonen.inhalt.offen.clone();
        if !zonen.bestaetigt {
            self.energie_offen.push(
                sp.t(
                    "Thermische Zonen zuerst übernehmen.",
                    "Applicare prima le zone termiche.",
                )
                .into(),
            );
        }
        self.zonen = Some(zonen);
        Ok((d, b))
    }
    pub fn zuordnen(&mut self, ui: &mut eframe::egui::Ui) {
        let sp = self.studie.lang;
        for key in self.verwaist.keys().cloned().collect::<Vec<_>>() {
            let (i, id) = &key;
            let name = self.stand.namen.get(id).unwrap_or(id);
            let c = &mut self.studie.project.cases[*i];
            let schutz = &mut self.stand.schutz[*i];
            let ziel = self.ziele.entry(key.clone()).or_default();
            let mut erledigt = false;
            ui.push_id(&key,|ui|{
                ui.heading(fachtext!(sp,"{} · bisherigen Raum {} neu zuordnen","{} · riassegna il locale precedente {}",c.name,name));
                ui.label(sp.t("Die Auswahl überträgt nur die eigenen Abweichungen. Bei einer Teilung mehrere Nachfolger markieren. Geschützte Ausnahmen bleiben erhalten.","La selezione trasferisce solo i valori personalizzati. In caso di divisione selezionare più locali. Le eccezioni protette restano invariate."));
                let werte=&self.verwaist[&key];
                for w in werte{ui.label(format!("{} · {}",w.pfad[3..].join(" · "),w.wert.as_ref().unwrap_or(&Value::Null)));}
                eframe::egui::ScrollArea::vertical().max_height(155.).show(ui,|ui|{
                    for z in &c.model.zones{
                        let mut an=ziel.contains(&z.id);
                        if ui.add_enabled(&z.id==id || !schutz.contains(&z.id),eframe::egui::Checkbox::new(&mut an,&z.name)).changed(){
                            if an{ziel.insert(z.id.clone());}else{ziel.remove(&z.id);}
                        }
                    }
                });
                if !ziel.is_empty() && ui.button(sp.t("Auf ausgewählte Räume übertragen","Trasferisci ai locali selezionati")).clicked(){
                    erledigt=profile_zuordnen(c,schutz,id,ziel,werte).is_ok();
                    if !erledigt{ui.label(sp.t("Ziel oder Eingabewert prüfen.","Verificare destinazione o valore inserito."));}
                }
                if ui.button(sp.t("Bisherige Abweichungen ausdrücklich entfernen","Rimuovi espressamente le eccezioni precedenti")).clicked(){schutz.remove(id);erledigt=true;}
            });
            if erledigt {
                self.verwaist.remove(&key);
                self.ziele.remove(&key);
            }
        }
    }
    pub(super) fn zuordnung_offen(&self) -> bool {
        !self.verwaist.is_empty()
    }

    pub fn pruefen(&self, i: usize) -> R<()> {
        let sp = self.studie.lang;
        if !self.verwaist.is_empty() {
            return Err(sp
                .t(
                    "Unter Offene Punkte frühere Räume zuordnen.",
                    "Assegnare i locali precedenti in Questioni aperte.",
                )
                .into());
        }
        if self.stand.quelle[i].trim().is_empty() || self.stand.ausgabe[i].trim().is_empty() {
            return Err(sp
                .t(
                    "Quelle und Ausgabestand der Eingaben ergänzen.",
                    "Completare fonte ed edizione dei dati.",
                )
                .into());
        }
        if !self.konflikte.is_empty() {
            return Err(sp
                .t(
                    "Geänderte Quellen zuerst prüfen.",
                    "Controllare prima le fonti modificate.",
                )
                .into());
        }
        self.studie.project.validate().map_err(fehler)
    }

    pub fn speichern(&self, p: &mut Plan, entwurf: Option<(Doc, Book)>) -> R<()> {
        let sp = self.studie.lang;
        if p.revision.current() != self.revision || p.book.meta.uid != self.stand.projekt {
            return Err(sp
                .t(
                    "Plan hat sich geändert. Fachstand neu laden.",
                    "Piano modificato. Ricaricare lo studio.",
                )
                .into());
        }
        if !self.konflikte.is_empty() {
            return Err(sp
                .t(
                    "Geänderte Quellen zuerst prüfen.",
                    "Controllare prima le fonti modificate.",
                )
                .into());
        }
        let mut s = self.stand.clone();
        s.italienisch = self.studie.lang == bp::model::Lang::It;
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
        s.flaechen = m.zones.iter().map(|z| (z.id.clone(), z.area)).collect();
        s.namen = m
            .zones
            .iter()
            .map(|z| (z.id.clone(), z.name.clone()))
            .collect();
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
                || s.gutachten[i].is_some()
                || s.klima[i] != Default::default()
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
        s.zusatz = self.zusatz.iter().map(Paket::neu).collect::<R<_>>()?;
        s.anschlussfeuchte = self
            .studie
            .joint_runs
            .iter()
            .map(Paket::neu)
            .collect::<R<_>>()?;
        s.historisch = self
            .historisch
            .iter()
            .map(|(q, r)| Paket::ergebnis(Some(q), r))
            .collect::<R<_>>()?;
        s.befunde = self
            .studie
            .records
            .iter()
            .filter(|r| match &r.result {
                bp::study::Output::Energy(v) => v.zones.len() == q.cases[r.case].model.zones.len(),
                _ => true,
            })
            .map(|r| Paket::ergebnis(None, r))
            .collect::<R<_>>()?;
        let (doc, mut book) = entwurf.unwrap_or_else(|| (p.doc.clone(), p.book.clone()));
        book.bauphysik = Some(Box::new(s));
        p.try_commit_all(doc, book, false)
    }
}

fn profile_zuordnen(
    c: &mut bp::model::Case,
    schutz: &mut BTreeSet<String>,
    id: &str,
    ziel: &BTreeSet<String>,
    werte: &[Wert],
) -> R<()> {
    if ziel.is_empty() {
        return Err("Nachfolger wählen".into());
    }
    let mut neu = c.per_zone.clone();
    for k in ziel {
        if (k != id && schutz.contains(k)) || !c.model.zones.iter().any(|z| &z.id == k) {
            return Err("Raum fehlt oder ist geschützt".into());
        }
        let mut v = serde_json::json!(neu.get(k).unwrap_or(&c.usage));
        for w in werte {
            match &w.pfad[3..] {
                [] => v = w.wert.clone().unwrap_or(Value::Null),
                [pfad @ .., feld] => {
                    let obj = pfad
                        .iter()
                        .try_fold(&mut v, |a, s| a.get_mut(s))
                        .and_then(Value::as_object_mut)
                        .ok_or("Profilstruktur prüfen")?;
                    if let Some(q) = &w.wert {
                        obj.insert(feld.clone(), q.clone());
                    } else {
                        obj.remove(feld);
                    }
                }
            }
        }
        if v.is_null() {
            neu.remove(k);
        } else {
            neu.insert(k.clone(), serde_json::from_value(v).map_err(fehler)?);
        }
    }
    c.per_zone = neu;
    schutz.remove(id);
    schutz.extend(ziel.iter().cloned());
    Ok(())
}

impl Daten {
    pub(super) fn teilungsprobe() -> R<()> {
        use crate::kern::Pt;
        use crate::referenzgebaeude::{ausfuehren, leer, wand};
        let g = &crate::referenzwohnhaus::GEBAEUDE;
        let mut p = leer(g.name);
        ausfuehren(&mut p, g.neubau)?;
        let mut d = Self::laden(&p)?;
        let c = &mut d.studie.project.cases[0];
        let alt = c
            .model
            .zones
            .iter()
            .find(|z| z.floor == 2 && (z.area - 18.432).abs() < 0.001)
            .ok_or("OG vor Umbau fehlt")?;
        let id = alt.id.clone();
        let area = alt.area;
        c.per_zone
            .entry(id.clone())
            .or_insert_with(|| c.usage.clone())
            .start_hour = 3;
        d.stand.quelle[0] = "Wohnhaus".into();
        d.stand.ausgabe[0] = "Raumteilung".into();
        d.speichern(&mut p, None)?;
        ausfuehren(&mut p, g.umbau)?;
        crate::referenzgebaeude::geschoss(&mut p, 2)?;
        let wall = wand(&p, (Pt::new(3., 0.), Pt::new(3., 3.5)))?;
        let mut d = Self::laden(&p)?;
        let m = &d.studie.case().model;
        let f = m
            .faces
            .iter()
            .find(|f| f.wall == wall && f.to.is_some())
            .ok_or("Trennwand im OG fehlt")?;
        let j = f.to.ok_or("Nachbar fehlt")?;
        let ziel = BTreeSet::from([m.zones[f.from].id.clone(), m.zones[j].id.clone()]);
        let rest = area - m.zones[f.from].area - m.zones[j].area;
        if (rest - 0.12 * 3.2).abs() > 1e-5 {
            return Err(format!("Trennwandfläche {rest} m²"));
        }
        if d.pruefen(0).is_ok() {
            return Err("Teilung unbemerkt".into());
        }
        let werte = d
            .verwaist
            .remove(&(0, id.clone()))
            .ok_or("Raumprofil verloren")?;

        profile_zuordnen(
            &mut d.studie.project.cases[0],
            &mut d.stand.schutz[0],
            &id,
            &ziel,
            &werte,
        )?;
        d.speichern(&mut p, None)?;
        let d = Self::laden(&p)?;
        d.pruefen(0)?;
        for k in ziel {
            if !d.stand.schutz[0].contains(&k)
                || d.studie
                    .case()
                    .per_zone
                    .get(&k)
                    .is_none_or(|u| u.start_hour != 3)
            {
                return Err("Nachfolger nach Laden ohne Profil".into());
            }
        }
        println!("W{wall} · {area:.3} m² geteilt · {rest:.3} m² Wandfläche · beide Profile zugeordnet, geschützt und geladen");
        Ok(())
    }
}

/// Consume the same typed payload as "Übergabe kopieren". Only a complete
/// bijection can transfer profiles. Do not mix mechanical and outdoor flows.
fn zonen_anwenden(sp: bp::model::Lang, p: &mut Project, u: &Uebergabe) -> R<()> {
    let m = &p.cases[0].model;
    let e = &u.einheiten;
    if u.schema != crate::zonen::uebergabe::SCHEMA
        || u.projekt != p.uid
        || u.index != m.revision
        || u.pruefsumme != crate::rechnung::pruefsumme(&u.inhalt)
        || (e.flaeche, e.volumen, e.temperatur, e.last, e.luft) != ("m²", "m³", "°C", "W", "m³/h")
    {
        return Err(sp
            .t(
                "Zonenstand, Projekt oder Einheiten stimmen nicht überein.",
                "Zone, progetto o unità non corrispondono.",
            )
            .into());
    }
    let mut ids = BTreeSet::new();
    let mut profile = std::collections::BTreeMap::new();
    for r in &u.inhalt.raeume {
        let z = m
            .zones
            .iter()
            .find(|z| z.id == r.id)
            .ok_or_else(|| fachtext!(sp, "{} · Raum fehlt", "{} · locale mancante", r.name))?;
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
            return Err(fachtext!(
                sp,
                "{} · Raumbezug, Bodenfläche und Luftvolumen prüfen.",
                "{} · verificare il locale, la superficie del pavimento e il volume d’aria.",
                r.name
            ));
        }
        let gruppe = u
            .inhalt
            .zonen
            .iter()
            .find(|g| Some(&g.id) == r.zone.as_ref())
            .ok_or_else(|| {
                fachtext!(
                    sp,
                    "{} · Thermische Zone fehlt.",
                    "{} · zona termica mancante.",
                    r.name
                )
            })?;
        let mut nutzung = p.cases[0].usage.clone();
        nutzung.free_floating = gruppe.konditionierung == Konditionierung::Unbeheizt;
        if let Some(t) = &r.heizsoll {
            nutzung.heat = t.wert;
        }
        if gruppe.konditionierung == Konditionierung::Gekuehlt {
            nutzung.max_heat_w = Some(0.);
        }
        if gruppe.konditionierung.gekuehlt() {
            nutzung.cool = gruppe
                .kuehlsoll
                .as_ref()
                .ok_or_else(|| {
                    fachtext!(
                        sp,
                        "{} · Kühlsoll fehlt.",
                        "{} · manca la temperatura di raffrescamento.",
                        gruppe.name
                    )
                })?
                .wert;
            if gruppe.konditionierung == Konditionierung::Gekuehlt {
                nutzung.heat = nutzung.heat.min(nutzung.cool);
            }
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
        return Err(sp
            .t(
                "Unvollständige Raumzuordnung.",
                "Assegnazione dei locali incompleta.",
            )
            .into());
    }
    let mut flows = Vec::new();
    for weg in &u.inhalt.luftwege {
        let menge = weg
            .menge
            .filter(|q| q.is_finite() && *q >= 0.)
            .ok_or_else(|| {
                fachtext!(
                    sp,
                    "{} · Überströmmenge offen",
                    "{} · portata di trasferimento mancante",
                    weg.name
                )
            })?;
        if weg.von == weg.nach
            || !profile.contains_key(&weg.von)
            || !profile.contains_key(&weg.nach)
        {
            return Err(fachtext!(
                sp,
                "{} · Raumbezug prüfen",
                "{} · verificare il locale",
                weg.name
            ));
        }
        flows.push(bp::engine::energy::Transfer {
            from: weg.von.clone(),
            to: weg.nach.clone(),
            m3_h: menge,
            source: format!("{} · {}", weg.name, u.pruefsumme),
        });
    }
    for c in &mut p.cases {
        c.transfers = flows.clone();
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
        let fehler = zonen_anwenden(bp::model::Lang::De, &mut projekt, &u).unwrap_err();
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
        for (g, n, boden_mal_hoehe) in [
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
            let netto: f64 = model.zones.iter().filter(|z| z.floor == p.book.index())
                .map(|z| z.area * z.height).sum();
            assert!((netto - boden_mal_hoehe).abs() < 0.05, "{} · {netto}", g.name);
            if n == 68 {
                // BIM-30, EG. Drei Wohnungen, Treppenraum K8, Aufzug K9.
                // Öffnung T3 in der Decke über dem Keller. Die 2,73 m lichte
                // Höhe gilt auch dort, wo im Treppenraum der Boden fehlt.
                let grund = 91.0888 + 24.8504 + 75.2104 + 5.26 * 5.68 + 1.76 * 1.96;
                let treppe = 2.60 * 3.14;
                nah(netto, (grund - treppe) * 2.73);
                nah(sum, grund * 2.73);
                nah(sum - netto, treppe * 2.73);
            } else {
                // Kein Keller. Im Büro liegt der Aufzug mit eigenen Wänden
                // im Vorraum R10. BIM-29, E1 und G7, abzüglich der Aufzugtür.
                let massiv = if n == 80 {
                    (2.76 * 2.26 - 2.36 * 1.86) * 3.09 - 0.9 * 2.1 * 0.20
                } else { 0. };
                assert!((sum + massiv - boden_mal_hoehe).abs() < 0.05, "{} · {sum}", g.name);
                nah(sum + massiv, netto);
            }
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
                let schedule =
                    std::fs::read_to_string(dir.join("Bauteile-DE.csv")).map_err(fehler)?;
                assert!(schedule.lines().count() > 1);
                assert!(!dir.join("Bauteilbibliothek.json").exists());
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
                let schutz = &mut daten.stand.schutz[0];
                schutz.insert(ids[2].clone());
                assert!(super::super::eingabe::profil(
                    daten.studie.lang, c,
                    z,
                    &ids.iter().cloned().collect(),
                    schutz
                )
                .is_err());
                super::super::eingabe::profil(daten.studie.lang, c, z, &ids[..2].iter().cloned().collect(), schutz)?;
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
