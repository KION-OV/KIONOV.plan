//! Entwurfsrechnungen. Gemeinsamer Rechenstand für Hülle, Anschlüsse, Sonne und Strömung.
use crate::{
    app::Plan,
    detail::Book,
    kern::{Doc, Pt},
};
use serde::{Deserialize, Serialize};
pub(crate) mod bauphysik;
mod bauteile;
mod anschluesse;
mod dialog;
mod folgen;
mod huelle;
pub(crate) mod raumhuelle; // HEI-01
mod rechenstand;
pub(crate) use rechenstand::nachfuehren;
mod sonne;
mod stroemung;
#[cfg(test)]
mod tests;
pub use dialog::Editor;
pub(crate) use dialog::PROTOKOLL;

/// Reine Orientierung für den gespeicherten Arbeitsplatz. Eingaben, Ergebnisse
/// und nicht übernommene Vorschauen gehören ausschließlich zur Fachstudie.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Bauphysikansicht {
    projekt: String,
    modell: String,
    auswahl: (usize, Option<u32>),
    raum: String,
    oeffnung: Option<(u32, u32, String)>,
    variante: usize,
    verfahren: String,
    seite: usize,
    linie: Option<String>,
    grundriss: bool,
    solo: bool,
    anteil: Option<f32>,
    lage: Kartenlage,
}

#[derive(Clone, Serialize, Deserialize)]
enum Kartenlage {
    Geschoss,
    Raum,
    Frei { mitte: [f32; 2], zoom: f32 },
}
use huelle::Model;
use sonne::Sun;
use stroemung::Flows;
const SCHEMA: &str = "KIONOV.plan Studie 1";
fn hash(data: &impl Serialize) -> String {
    crate::referenzen::sha256(&serde_json::to_vec(data).expect("serialisierbare Modelldaten"))
}

// Name, Einheit, zulässiges Eingabefenster des Entwurfsmodells, expliziter Testwert.
type Field = (&'static str, &'static str, f64, f64, f64);
const DATA: [(&str, &[Field]); 5] = [
    (
        "Hülle",
        &[
            ("Dämmstoff λ", "W/(m·K)", 0.005, 3., 0.04),
            ("Restwiderstand inkl. Übergänge", "m²K/W", 0.01, 30., 0.6),
            ("Dämmung A", "mm", 0., 1000., 80.),
            ("Dämmung B", "mm", 0., 1000., 160.),
            ("U Fenster", "W/(m²K)", 0.05, 10., 1.2),
            ("U Tür", "W/(m²K)", 0.05, 10., 1.8),
            ("U Boden", "W/(m²K)", 0.05, 10., 0.35),
            ("U Dach", "W/(m²K)", 0.05, 10., 0.25),
        ],
    ),
    (
        "Nutzung",
        &[
            ("Raumtemperatur", "°C", 1., 45., 20.),
            ("Zeit pro Tag", "h/d", 0.01, 24., 10.),
        ],
    ),
    (
        "Klima",
        &[
            ("Außenmittel im Zeitfenster", "°C", -70., 60., 5.),
            ("Betrachtete Tage", "d", 1., 366., 150.),
        ],
    ),
    (
        "Sonnenstand",
        &[
            ("Breite N", "°", -90., 90., 46.5),
            ("Länge E", "°", -180., 180., 11.3),
            ("Nord ab Planoben rechtsherum", "°", -360., 360., 0.),
            ("Ortzeit inkl. Sommerzeit", "h", 0., 23., 14.),
            ("Minute", "min", 0., 59., 0.),
            ("Versatz zu UTC", "h", -12., 14., 2.),
            ("Höhe Vergleichsstab", "m", 0.01, 100., 3.),
        ],
    ),
    (
        "Netzannahmen",
        &[
            ("Luftdichte", "kg/m³", 0.3, 3., 1.2),
            ("Kinematische Viskosität Luft", "mm²/s", 1., 100., 15.),
            ("Flüssigkeitsdichte", "kg/m³", 600., 1500., 998.),
            ("Kinematische Viskosität Fluid", "mm²/s", 0.1, 100., 1.),
            ("Rauheit aller Stränge", "mm", 0., 2., 0.05),
            ("Einzelverlust ζ je Abschnitt", "1", 0., 100., 0.),
            ("Querschnitt B je Abmessung", "%", 25., 300., 120.),
        ],
    ),
];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Value {
    name: String,
    unit: String,
    number: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    source: String,
    version: String,
    values: Vec<Value>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    #[serde(default,skip_serializing_if="crate::library::joints::Boundaries::empty")]
    boundary:crate::library::joints::Boundaries,
    groups: [Group; 5],
    date: String,
    model_hash: String,
    inputs_hash: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    history: Vec<folgen::Record>,
}
impl Settings {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    // BIM-38: Randbedingung eines Wintergartens.
    pub(crate) fn unbeheizt(&self, raum: &str) -> bool {
        self.boundary.unheated.contains(raum)
    }
    pub(crate) fn unbeheizt_setzen(&mut self, raum: &str, kalt: bool) {
        if kalt {
            self.boundary.unheated.insert(raum.into());
        } else {
            self.boundary.unheated.remove(raum);
        }
    }
    pub(crate) fn example() -> Self {
        let mut s = Self {
            date: "2026-09-21".into(),
            ..Self::default()
        };
        for k in 0..DATA.len() {
            s.init(k, true);
        }
        s
    }
    fn init(&mut self, k: usize, sample: bool) {
        self.groups[k] = Group {
            source: if sample {
                format!("Synthetisch · {}", DATA[k].0)
            } else {
                String::new()
            },
            version: if sample { "1.0".into() } else { String::new() },
            values: DATA[k]
                .1
                .iter()
                .map(|&(n, u, _, _, v)| Value {
                    name: n.into(),
                    unit: u.into(),
                    number: sample.then_some(v),
                })
                .collect(),
        };
    }
    pub fn validate(&self) -> Result<(), String> {
        for key in [&self.model_hash, &self.inputs_hash] {
            if !key.is_empty() && (key.len() != 64 || !key.bytes().all(|v| v.is_ascii_hexdigit())) {
                return Err("Ungültige Prüfsumme im Analysemodell.".into());
            }
        }
        if !self.date.is_empty() && !crate::ausgabe::date_ok(&self.date) {
            return Err("Sonnendatum als JJJJ-MM-TT eingeben.".into());
        }
        for k in 0..DATA.len() {
            self.check(k, false)?;
        }
        if self.history.len() > 2
            || self
                .history
                .last()
                .is_some_and(|r| r.fingerprint != self.model_hash || r.inputs != self.inputs_hash)
        {
            return Err("Historie und Analysebezug stimmen nicht überein.".into());
        }
        for r in &self.history {
            r.validate()?;
        }
        Ok(())
    }
    fn check(&self, k: usize, required: bool) -> Result<(), String> {
        let (title, fields) = DATA[k];
        let g = &self.groups[k];
        if g == &Group::default() && !required {
            return Ok(());
        }
        if required && (g.source.trim().is_empty() || g.version.trim().is_empty()) {
            return Err(format!("{title} · Quelle und Version ergänzen."));
        }
        if [&g.source, &g.version]
            .iter()
            .any(|t| t.chars().count() > 90 || t.chars().any(char::is_control))
            || g.values.len() != fields.len()
        {
            return Err(format!("{title} · Datenformat prüfen."));
        }
        for (v, &(name, unit, min, max, _)) in g.values.iter().zip(fields) {
            if v.name != name || v.unit != unit {
                return Err(format!("{title} · {name} in {unit} erwartet."));
            }
            if let Some(n) = v.number {
                if !(min..=max).contains(&n)
                    || matches!(
                        name,
                        "Ortzeit inkl. Sommerzeit" | "Minute" | "Betrachtete Tage"
                    ) && n.fract() != 0.
                {
                    return Err(format!("{name} · Bereich {min} bis {max} {unit} prüfen."));
                }
            } else if required {
                return Err(format!("{name} in {unit} fehlt."));
            }
        }
        Ok(())
    }
    fn values<const N: usize>(&self, k: usize) -> Result<[f64; N], String> {
        self.check(k, true)?;
        self.groups[k]
            .values
            .iter()
            .map(|v| v.number.unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "Anzahl der Eingaben prüfen.".into())
    }
    /// BIM-22: Nord ab Planoben rechtsherum in Grad, nur mit Quelle.
    pub(crate) fn nordwinkel(&self) -> Option<f64> {
        self.values::<7>(3).ok().map(|v| v[2])
    }
    /// BIM-22: Breitengrad und Nordwinkel, nur mit Quelle.
    pub(crate) fn sonnenort(&self) -> Option<(f64, f64)> {
        self.values::<7>(3).ok().map(|v| (v[0], v[2]))
    }
    fn signature(&self) -> String {
        hash(&(SCHEMA, &self.groups, &self.date))
    }
    fn current(&self, m: &Model) -> bool {
        self.model_hash == m.fingerprint && self.inputs_hash == self.signature()
    }
    fn mark(&mut self, m: &Model) {
        self.model_hash = m.fingerprint.clone();
        self.inputs_hash = self.signature();
        let next = folgen::Record::capture(m, self);
        if self.history.last() != Some(&next) {
            self.history.push(next);
            if self.history.len() > 2 {
                self.history.remove(0);
            }
        }
    }
}
#[derive(Serialize, Debug)]
struct Variant {
    mm: f64,
    u_w_m2k: f64,
    h_w_k: f64,
    energy_kwh: f64,
}
#[derive(Serialize, Debug)]
struct Heat {
    bound:bool,
    assigned:usize,
    wall: f64,
    window: f64,
    door: f64,
    floor: f64,
    roof: f64,
    degree_hours: f64,
    variants: [Variant; 2],
}
fn thermal(m: &Model, s: &Settings) -> Result<Heat, String> {
    if !m.gaps.is_empty() || m.zones.is_empty() {
        return Err("Zuerst die offenen Stellen im Zonenmodell prüfen.".into());
    }
    let fixed = m.assigned_u()?;
    use crate::library::components::{wall as wall_key,window as window_key,deck as deck_key};
    let [room,hours]=s.values(1)?;
    let [outside,days]=s.values(2)?;
    if room<=outside{return Err("Für den Verlustfall muss es außen kühler sein.".into())}
    s.check(0,fixed.is_empty())?;
    let documented=|i:usize|->Result<f64,String>{
        let group=&s.groups[0];
        let field=DATA[0].1[i].0;
        if group.source.trim().is_empty()||group.version.trim().is_empty(){return Err(format!("Hülle · {field} · Quelle und Version ergänzen."))}
        group.values.get(i).and_then(|v|v.number).ok_or_else(||format!("Hülle · {field} ergänzen."))
    };
    let get=|key:String,i:usize|->Result<f64,String>{if let Some(&v)=fixed.get(&key){Ok(v)}else{documented(i)}};
    let degree_hours=(room-outside)*days*hours;
    let (mut wall,mut door,mut window,mut floor,mut roof)=(0.,0.,0.,0.,0.);
    let (mut linked_wall_h,mut fallback_wall,mut other_h)=(0.,0.,0.);
    let mut waende: Vec<_> = m.faces.iter().filter(|f| f.to.is_none()).collect();
    waende.sort_by_cached_key(|f| rechenstand::abschnitt(f));
    for f in waende {
        wall+=f.opaque;
        if let Some(u)=fixed.get(&wall_key(f.wall,true)){linked_wall_h+=f.opaque*u}else{fallback_wall+=f.opaque}
        let mut oeffnungen: Vec<_> = f.openings.iter().collect();
        oeffnungen.sort_by_cached_key(|o| hash(&o.token));
        for o in oeffnungen {
            if o.kind==crate::kern::Kind::Window{window+=o.area;other_h+=o.area*get(window_key(o.id),4)?;}
            else{door+=o.area;other_h+=o.area*get(crate::library::components::door(o.id),5)?;}
        }
    }
    let mut decken: Vec<_> = m.horizontal.iter().filter(|d|d.to.is_none()&&!d.junction).collect();
    decken.sort_by_cached_key(|d| rechenstand::decke(m,d));
    for f in decken {
        if f.top{roof+=f.area}else{floor+=f.area}
        other_h+=f.area*get(deck_key(&m.zones[f.from].id,None,f.top),if f.top{7}else{6})?;
    }
    let bound=fallback_wall<=1e-10&&wall>0.;
    let (lambda,res,a,b)=if bound{(1.,1.,0.,0.)}else{(documented(0)?,documented(1)?,documented(2)?,documented(3)?)};
    let variants=[a,b].map(|mm|{
        let wall_h=linked_wall_h+fallback_wall/(res+mm*0.001/lambda);
        let u_w_m2k=if wall>0.{wall_h/wall}else{0.};
        let h_w_k=wall_h+other_h;
        Variant{mm,u_w_m2k,h_w_k,energy_kwh:h_w_k*degree_hours*0.001}
    });
    Ok(Heat {
        bound,assigned:fixed.len(),
        wall,
        window,
        door,
        floor,
        roof,
        degree_hours,
        variants,
    })
}

#[derive(Serialize)]
struct Run {
    heat: Result<Heat, String>,
    sun: Result<Sun, String>,
    flow: Result<Flows, String>,
    /// RECH-01. Alle Entwurfsrechnungen mit Herkunft, Einheiten, Prüfsummen und Freigabe.
    rechenstand: Result<crate::rechnung::Rechenstand, String>,
}
impl Run {
    fn new(m: &Model, s: &Settings, d: &Doc, b: &Book) -> Self {
        let mut stand = crate::rechnung::Rechenstand::default();
        let ergebnis = rechenstand::berechnen(&mut stand,m,s,d,b).map(|_|stand);
        Self::mit_stand(m,s,d,b,ergebnis)
    }
    fn mit_stand(m:&Model,s:&Settings,d:&Doc,b:&Book,stand:Result<crate::rechnung::Rechenstand,String>) -> Self {
        Self {
            heat: match &stand {
                Ok(r) => rechenstand::heat(r).or_else(|_| thermal(m,s)),
                Err(_) => thermal(m,s),
            },
            sun: stand.as_ref().map_err(Clone::clone).and_then(|r| sonne::lesen(m,r)),
            flow: stand.as_ref().map_err(Clone::clone).and_then(|r| stroemung::lesen(d,b,r)),
            rechenstand: stand,
        }
    }
}
const LIMITS:&str="Entwurf ohne Nachweis. Alle Maße in m, m², m³. X rechts, Y unten, Z oben. from und to sind nullbasierte Zonenindizes. null bedeutet außen oder Wandanschluss bei junction=true. Wandflächen auf Achsen, horizontale Flächen zwischen Innenkanten. Gleiche Solltemperatur für alle Zonen. Außenmittel auch an Boden und Dach. Ohne Gewinne, Lüftung, Wärmebrücken, Speicher. Dachneigung nur bei ausgewählter Dachhülle. Direkte Sonne am Fenster über 3 × 3 Punkte. Keine Beleuchtungsstärke. Netz mit festen Flüssen und Darcy-Weisbach ohne Abgleich.";
fn report(m: &Model, s: &Settings, r: Option<&Run>) -> Result<String, String> {
    s.validate()?;
    let north = s.groups[3].values.get(2).and_then(|v| v.number);
    let angles: Vec<_> = m
        .faces
        .iter()
        .map(|f| north.map(|n| (f.plan_angle_deg - n).rem_euclid(360.)))
        .collect();
    let mut missing = Vec::new();
    for i in 0..DATA.len() {
        if let Err(e) = m.check_inputs(s,i) {
            missing.push(e);
        }
    }
    if s.date.is_empty() {
        missing.push("Sonnendatum fehlt.".into());
    }
    let mut out = serde_json::json!({"schema":SCHEMA,"method":LIMITS,"model":m,"face_azimuth_deg":angles,"inputs":s,"open_inputs":missing,
        "stale":!s.model_hash.is_empty()&&!s.current(m),"results":r.filter(|_|s.current(m)),
        "changes":folgen::delta(m,s)?,"review_status":"Prüfvorschlag ohne Fachfreigabe"});
    out["junctions"]=serde_json::json!(&m.joints);
    if m.explicit_parts || !m.parts.is_empty(){m.parts.check_geometry(&m.inventory())?;out["parts"]=serde_json::json!(m.parts);}
    serde_json::to_string_pretty(&out).map_err(|e| e.to_string())
}
impl Plan {
    pub fn sample_analysis(&mut self) {
        if self.book.network.is_empty() {
            self.book.network = crate::netze::analyse::example(&self.book);
        }
        let mut s = Settings::example();
        s.mark(&Model::from_plan(&self.doc, &self.book));
        self.book.analysis = s;
    }
}
