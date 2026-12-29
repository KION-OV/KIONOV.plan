//! BIM-46 · Form einer Wand von Hand und durch den KI-Agenten eingeben.
//! Beide Wege führen über `vorgang::wechsel` und ergeben einen Schritt.
//! Oberfläche und Materialwechsel einer Wandform bleiben unverändert.
use super::{schichtung, vorgang::wechsel, *};
use crate::app::Plan;
use crate::erschliessung::ansicht::Form;
use crate::werkbereich::maske::zahl;
use crate::werkbereich::{Befund, Bericht, Editor, Eintrag, Fach, Maske, Stufe};

/// Aufweitung der Außenöffnung gegenüber der Innenöffnung in Metern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Laibung {
    pub oeffnung: u32,
    #[serde(default)]
    pub anfang: f64,
    #[serde(default)]
    pub ende: f64,
}
/// Oberkante unter einer Dachfläche.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Dachbezug {
    pub flaeche: String,
    /// Senkrechter Abstand zur Unterseite der Dachfläche.
    #[serde(default)]
    pub abstand: f64,
}
/// Alle Angaben zur Gestalt einer Wand. Leer heißt gerade und lotrecht.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Angabe {
    /// Pfeilhöhe des Bogens in Metern, nach innen positiv.
    pub stich: f64,
    /// Waagrechter Versatz je Meter Höhe, nach innen positiv.
    pub neigung: f64,
    pub enddicke: Option<f64>,
    pub endhoehe: Option<f64>,
    pub dach: Option<Dachbezug>,
    pub laibungen: Vec<Laibung>,
}
impl Angabe {
    pub fn aus(p: &Profile) -> Self {
        let laibungen = p.openings.iter();
        Self {
            stich: p.bow,
            neigung: p.lean,
            enddicke: p.end_depth,
            endhoehe: p.end_height,
            dach: p.head.as_ref().map(|h| Dachbezug { flaeche: h.roof.clone(), abstand: h.gap }),
            laibungen: laibungen.map(|(id, s)| Laibung { oeffnung: *id, anfang: s.start, ende: s.end }).collect(),
        }
    }
    fn profil(&self, alt: Option<&Profile>) -> R<Profile> {
        if self.endhoehe.is_some() && self.dach.is_some() {
            return Err("Die Oberkante folgt entweder der Dachfläche oder einer eigenen Höhe am Ende.".into());
        }
        let mut openings = BTreeMap::new();
        for l in self.laibungen.iter().filter(|l| l.anfang != 0. || l.ende != 0.) {
            if openings.insert(l.oeffnung, Splay { start: l.anfang, end: l.ende }).is_some() {
                return Err(format!("Öffnung #{} ist doppelt genannt.", l.oeffnung));
            }
        }
        Ok(Profile {
            bow: self.stich,
            lean: self.neigung,
            end_depth: self.enddicke,
            end_height: self.endhoehe,
            head: self.dach.as_ref().map(|d| Head { roof: d.flaeche.clone(), gap: d.abstand }),
            openings,
            ..alt.cloned().unwrap_or_default()
        })
    }
}

/// Eine Änderung an der Form einer Wand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "vorgang", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Auftrag {
    Form {
        wand: u32,
        angabe: Angabe,
        /// Neu überdeckte Stellplätze sind gesehen und gewollt.
        #[serde(default)]
        stellplaetze_bestaetigt: bool,
    },
    /// Die Wand steht wieder gerade und lotrecht.
    Gerade { wand: u32 },
}
impl Auftrag {
    pub fn anwenden(&self, d: &Doc, b: &Book) -> R<(Book, String)> {
        let leer = Angabe::default();
        let (wand, angabe, bestaetigt) = match self {
            Self::Form { wand, angabe, stellplaetze_bestaetigt } => (*wand, angabe, *stellplaetze_bestaetigt),
            Self::Gerade { wand } => (*wand, &leer, true),
        };
        let profil = angabe.profil(b.volumes.forms.0.get(&wand))?;
        if b.glaswaende.zu(wand).is_some() && !profil.schlicht() {
            return Err(format!("Wand #{wand} ist eine Glastrennwand und bleibt gerade."));
        }
        // BIM-48: Dieselbe Form noch einmal zieht eine alte, gerade Plattenkante nach.
        let gleich = b.volumes.forms.0.get(&wand).is_some_and(|q| Profile { key: q.key.clone(), ..profil.clone() } == *q);
        if gleich {
            let mut book = b.clone();
            if rand::nachziehen(d, b, &mut book, wand) {
                return Ok((book, format!("Wand {wand} · Plattenkante folgt dem Bogen")));
            }
        }
        let w = wechsel(d, b, wand, Some(profil), 0)?;
        w.stellplaetze(bestaetigt)?;
        let m3 = |m: &Measure| zahl(m.volume, 3);
        let was = if *angabe == leer { "wieder gerade" } else { "neue Form" };
        let text = format!("Wand {wand} · {was}, netto {} statt {} m³", m3(&w.nachher), m3(&w.vorher));
        Ok((w.book, text))
    }
}

/// Eine Wand mit ihrem Geschoss und ihrem Körper.
struct Wandstand {
    ebene: usize,
    item: Item,
    oeffnungen: Vec<Item>,
    form: Wall,
    eigen: bool,
}
fn geschosse<'a>(d: &'a Doc, b: &'a Book) -> impl Iterator<Item = (usize, &'a Doc)> {
    let n = b.house.as_ref().map_or(1, |h| h.levels.len());
    (0..n).map(move |i| (i, b.house.as_ref().map_or(d, |h| h.doc(d, i))))
}
/// Alle Wände des aktiven Geschosses und jede Wand mit eigener Form.
fn waende(d: &Doc, b: &Book) -> Vec<Wandstand> {
    let mut out = Vec::new();
    for (ebene, doc) in geschosse(d, b) {
        for w in doc.items.iter().filter(|w| w.kind == Kind::Wall) {
            let profil = b.volumes.forms.0.get(&w.id);
            if profil.is_none() && ebene != b.index() {
                continue;
            }
            let holes: Vec<&Item> = doc.items.iter().filter(|o| o.host == w.id && o.kind.is_opening()).collect();
            let gerade = Profile::from_wall(w, b);
            let Ok(form) = profil.unwrap_or(&gerade).am_dach(b, w, &holes) else { continue };
            let oeffnungen = holes.into_iter().cloned().collect();
            out.push(Wandstand { ebene, item: w.clone(), oeffnungen, form, eigen: profil.is_some() });
        }
    }
    // Wände mit eigener Form stehen in der Liste oben.
    out.sort_by_key(|w| (!w.eigen, w.ebene, w.item.id));
    out
}
fn oeffnungsname(o: &Item) -> String {
    format!("{} {}", if o.kind == Kind::Door { "Tür" } else { "Fenster" }, o.id)
}
fn wohin(v: f64) -> &'static str {
    if v > 0. {
        "nach innen"
    } else {
        "nach außen"
    }
}
fn dachflaechen(b: &Book) -> Vec<(String, String)> {
    let daecher = b.volumes.bodies.iter().filter(|f| f.kind == BodyKind::Roof);
    daecher.map(|f| (f.id.clone(), f.label.clone())).collect()
}

fn werte(w: &Wandstand, b: &Book) -> Vec<String> {
    let (f, p, m) = (&w.form, &w.form.profile, w.form.quantify());
    let cm = |v: f64| zahl(v * 100., 1);
    let mut out = Vec::new();
    let ort = b.level_label(w.ebene, 0, true);
    let masse = format!("{ort} · {} m lang, {} cm dick, {} m hoch", zahl(f.length(), 3), cm(f.depths[0]), zahl(f.heights[0], 3));
    out.push(masse);
    if !w.eigen {
        out.push("Gerade und lotrecht".into());
        return out;
    }
    if let Some(r) = f.axis.radius() {
        out.push(format!("Bogen {} m {} · Radius {} m", zahl(p.bow.abs(), 3), wohin(p.bow), zahl(r.abs(), 3)));
    }
    if p.lean != 0. {
        let grad = zahl(p.lean.abs().atan().to_degrees(), 1);
        out.push(format!("{} cm je m Höhe {} geneigt · {grad}°", cm(p.lean.abs()), wohin(p.lean)));
    }
    if p.end_depth.is_some() {
        out.push(format!("Am Ende {} cm dick", cm(f.depths[1])));
    }
    if let Some(h) = p.end_height {
        out.push(format!("Am Ende {} m hoch", zahl(h, 3)));
    }
    if let Some(h) = &p.head {
        let name = dachflaechen(b).into_iter().find(|d| d.0 == h.roof).map_or_else(|| h.roof.clone(), |d| d.1);
        out.push(format!("Oberkante {} cm unter „{name}“", cm(h.gap)));
    }
    for o in &w.oeffnungen {
        if let Some(s) = p.openings.get(&o.id) {
            out.push(format!("{} · außen {} cm am Anfang, {} cm am Ende breiter", oeffnungsname(o), cm(s.start), cm(s.end)));
        }
    }
    out.push(format!("Netto {} m³ · außen {} m², innen {} m²", zahl(m.volume, 3), zahl(m.net[0], 3), zahl(m.net[1], 3)));
    out
}

const HINWEIS: &str = "Im Plan steht A am Anfang der Wand, der Pfeil zeigt nach innen. Leere Felder heißen gerade, lotrecht und gleich dick.";

fn maske(w: &Wandstand, b: &Book) -> Maske {
    let a = Angabe::aus(&w.form.profile);
    let cm = |v: f64| v * 100.;
    let nicht_null = |v: f64| (v != 0.).then_some(v);
    let daecher = dachflaechen(b);
    let mut oben = vec![("wand".to_owned(), "Wandhöhe".to_owned()), ("ende".into(), "Andere Höhe am Ende".into())];
    if !daecher.is_empty() {
        oben.push(("dach".into(), "Unter einer Dachfläche".into()));
    }
    let art = match (&a.dach, a.endhoehe) {
        (Some(_), _) => "dach",
        (_, Some(_)) => "ende",
        _ => "wand",
    };
    let dach = a.dach.as_ref().map(|d| d.flaeche.clone()).or_else(|| daecher.first().map(|d| d.0.clone())).unwrap_or_default();
    let mut m = Maske::neu("wandform", format!("Form der Wand {}", w.item.id), HINWEIS)
        .abschnitt("Verlauf")
        .zahl("stich", "Stich des Bogens in m, nach innen positiv", nicht_null(a.stich))
        .zahl("neigung", "Neigung in cm je m Höhe, nach innen positiv", nicht_null(cm(a.neigung)))
        .zahl("enddicke", "Dicke am Ende in cm", a.enddicke.map(cm))
        .abschnitt("Oberkante")
        .wahl("oberkante", "Verlauf der Oberkante", oben, art)
        .zahl("endhoehe", "Höhe am Ende in m", a.endhoehe)
        .wenn(1, "oberkante", &["ende"])
        .wahl("dach", "Dachfläche", daecher, &dach)
        .zahl("abstand", "Abstand zur Dachunterseite in cm", a.dach.as_ref().map(|d| cm(d.abstand)))
        .wenn(2, "oberkante", &["dach"]);
    if !w.oeffnungen.is_empty() {
        m = m.abschnitt("Schräge Laibungen, außen breiter in cm");
    }
    for o in &w.oeffnungen {
        let s = w.form.profile.openings.get(&o.id).copied().unwrap_or_default();
        let name = oeffnungsname(o);
        m = m
            .zahl(&format!("l{}_anfang", o.id), &format!("{name} am Anfang"), nicht_null(cm(s.start)))
            .zahl(&format!("l{}_ende", o.id), &format!("{name} am Ende"), nicht_null(cm(s.end)));
    }
    m.abschnitt("Möbel")
        .schalter("bestaetigt", "Neu überdeckte Stellplätze zulassen", false)
        .fuer(w.item.id.to_string())
}
/// Hundertstel ohne Rundungsreste aus der Umrechnung.
fn meter(cm: f64) -> f64 {
    (cm * 1e4).round() / 1e6
}
fn lesen(m: &Maske, d: &Doc, b: &Book) -> R<Auftrag> {
    let wand: u32 = m.bauteil.as_deref().and_then(|t| t.parse().ok()).ok_or("Eine Wand wählen.")?;
    let null = |key: &str| m.zo(key).map(|v| v.unwrap_or(0.));
    let mut a = Angabe {
        stich: null("stich")?,
        neigung: meter(null("neigung")?),
        enddicke: m.zo("enddicke")?.map(meter),
        ..Default::default()
    };
    match m.roh("oberkante") {
        "ende" => a.endhoehe = Some(m.z("endhoehe")?),
        "dach" => a.dach = Some(Dachbezug { flaeche: m.roh("dach").to_owned(), abstand: meter(null("abstand")?) }),
        _ => {}
    }
    let doc = b.plan(d, wand);
    for o in doc.items.iter().filter(|o| o.host == wand && o.kind.is_opening()) {
        let anfang = meter(null(&format!("l{}_anfang", o.id))?);
        let ende = meter(null(&format!("l{}_ende", o.id))?);
        if anfang != 0. || ende != 0. {
            a.laibungen.push(Laibung { oeffnung: o.id, anfang, ende });
        }
    }
    Ok(Auftrag::Form { wand, angabe: a, stellplaetze_bestaetigt: m.an("bestaetigt") })
}

/// Marke für den gemeinsamen Arbeitsbereich.
pub(crate) struct Bereich;
impl Fach for Bereich {
    type Auftrag = Auftrag;
    const ID: &'static str = "arbeitsbereich.wandform";
    const TITEL: &'static str = "Wandformen";
    const HINWEIS: &'static str = "Bogen, Neigung, Dicke, Oberkante und Laibungen je Wand.";

    fn leer(b: &Book) -> bool {
        b.volumes.forms.is_empty()
    }
    fn bericht(d: &Doc, b: &Book) -> Bericht<Auftrag> {
        let alle = waende(d, b);
        let mut out = Bericht { befunde: stoesse(d, b, &alle), ..Bericht::default() };
        for w in alle.iter().filter(|w| rand::veraltet(d, b, w.item.id)) {
            let hilfe = "Wandform öffnen und unverändert übernehmen. Dann folgt die Kante dem Bogen.".to_owned();
            let text = "Die Plattenkante läuft noch gerade".to_owned();
            out.befunde.push(Befund::neu(Stufe::Hinweis, w.item.id.to_string(), text, hilfe).bei(w.item.a));
        }
        let eigene = alle.iter().filter(|w| w.eigen);
        out.kopf.push(match eigene.clone().count() {
            0 => "Alle Wände gerade".into(),
            1 => "1 Wand mit eigener Form".into(),
            n => format!("{n} Wände mit eigener Form"),
        });
        if !b.volumes.forms.is_empty() {
            let netto: f64 = eigene.map(|w| w.form.quantify().volume).sum();
            out.kopf.push(format!("Zusammen netto {} m³", zahl(netto, 3)));
        }
        for w in &alle {
            let id = w.item.id;
            let loesbar = w.eigen && Angabe::aus(&w.form.profile) != Angabe::default();
            out.bauteile.push(Eintrag {
                kennung: id.to_string(),
                titel: format!("Form der Wand {id}"),
                werte: werte(w, b),
                aendern: b.glaswaende.zu(id).is_none().then(|| maske(w, b)),
                entfernen: loesbar.then_some(Auftrag::Gerade { wand: id }),
            });
        }
        out
    }
    fn lesen(m: &Maske, d: &Doc, b: &Book) -> R<Auftrag> {
        lesen(m, d, b)
    }
    fn anwenden(a: &Auftrag, d: &Doc, b: &Book) -> R<(Book, String)> {
        a.anwenden(d, b)
    }
    fn formen(d: &Doc, b: &Book, ebene: usize) -> Vec<Form> {
        waende(d, b).iter().filter(|w| w.ebene == ebene).flat_map(planbild).collect()
    }
    fn klick(_: &mut Maske, _: &Doc, _: &Book, _: usize, _: Pt) {}
    fn editor(p: &mut Plan) -> &mut Editor<Self> {
        &mut p.wandformen
    }
    fn editor_ref(p: &Plan) -> &Editor<Self> {
        &p.wandformen
    }
}

/// Fuß als Fläche, bei einer Neigung dazu die Oberkante gestrichelt.
fn planbild(w: &Wandstand) -> Vec<Form> {
    const FARBE: u32 = 0x00788c;
    let (f, l) = (&w.form, w.form.length());
    let mut out = Vec::new();
    if w.eigen {
        let n = f.count(l, schichtung::BILD);
        let ort = |i: usize, q: f64, oben: bool| {
            let s = l * i as f64 / n as f64;
            f.at(s, q, if oben { f.top(s, q) } else { 0. }).0
        };
        let ring = |oben: bool| -> Vec<Pt> {
            let hin = (0..=n).map(|i| ort(i, 0., oben));
            hin.chain((0..=n).rev().map(|i| ort(i, 1., oben))).chain([ort(0, 0., oben)]).collect()
        };
        out.extend((0..n).map(|i| {
            Form::Flaeche(vec![ort(i, 0., false), ort(i + 1, 0., false), ort(i + 1, 1., false), ort(i, 1., false)], 0xcfe5e9)
        }));
        for h in &f.holes {
            for [s0, s1] in [h.left, h.right] {
                let punkte = vec![f.at(s0, 0., 0.).0, f.at(s1, 1., 0.).0];
                out.push(Form::Linie { punkte, farbe: FARBE, kraeftig: false, gestrichelt: false });
            }
        }
        out.push(Form::Linie { punkte: ring(false), farbe: FARBE, kraeftig: true, gestrichelt: false });
        if f.profile.lean != 0. {
            out.push(Form::Linie { punkte: ring(true), farbe: FARBE, kraeftig: false, gestrichelt: true });
        }
    }
    let (mitte, v) = f.axis.station(0.5 * l);
    let halb = 0.5 * f.thickness(0.5 * l);
    out.push(Form::Pfeil { ort: mitte + v * (halb + 0.35), von: mitte + v * (halb + 0.05), breite: 0.4 });
    let (anfang, v) = f.axis.station(0.);
    out.push(Form::Text { ort: anfang + v * (0.5 * f.depths[0] + 0.2) + Pt::new(v.y, -v.x) * 0.2, text: "A".into(), platz: 0.4 });
    out
}

/// Seit BIM-48 liegen im Winkel anschließende Wände an der Neigung an. Offen bleibt
/// der Stoß fluchtender Wände und von Wänden, deren Achsen sich nicht treffen.
fn stoesse(d: &Doc, b: &Book, alle: &[Wandstand]) -> Vec<Befund> {
    let mut out = Vec::new();
    for w in alle.iter().filter(|w| w.form.profile.lean != 0.) {
        let doc = b.plan(d, w.item.id);
        for (p, stelle) in [(w.item.a, "am Anfang"), (w.item.b, "am Ende")] {
            let nah = |n: &&Item| {
                n.kind == Kind::Wall && n.id != w.item.id && crate::kern::Pt::dist(p, naechster(n, p)) < 0.5 * n.thick + 0.02
            };
            let neigung = |n: &Item| b.volumes.forms.0.get(&n.id).map_or(0., |f| f.lean);
            let Some(n) = doc.items.iter().filter(nah).find(|n| {
                let trifft = crate::kern::Pt::dist(p, naechster(n, p)) < 1e-6;
                if winkel(n, &w.item) { !trifft } else { neigung(n) != w.form.profile.lean }
            }) else {
                continue;
            };
            let versatz = zahl(100. * (w.form.profile.lean * w.form.heights[0]).abs(), 1);
            let text = format!("Stoß mit Wand {} {stelle} wird nicht verschnitten", n.id);
            let grund = if winkel(n, &w.item) { "Die Wandachsen treffen sich nicht." } else { "Beide Wände laufen in einer Flucht." };
            let hilfe = format!("{grund} Die Wand steht oben {versatz} cm neben ihrem Fuß. Die Mengen zählen jede Wand für sich.");
            out.push(Befund::neu(Stufe::Hinweis, w.item.id.to_string(), text, hilfe).bei(p));
        }
    }
    out
}
fn winkel(a: &Item, b: &Item) -> bool {
    let (u, v) = (a.b - a.a, b.b - b.a);
    (u.x * v.y - u.y * v.x).abs() > 1e-6 * a.a.dist(a.b) * b.a.dist(b.b)
}
fn naechster(w: &Item, p: Pt) -> Pt {
    let d = w.b - w.a;
    let t = dot(p - w.a, d) / dot(d, d).max(EPS);
    w.a + d * t.clamp(0., 1.)
}

impl Plan {
    /// Öffnet die Eingabe für eine Wand aus dem Kontextmenü.
    pub(crate) fn wandform_oeffnen(&mut self, wand: u32) {
        crate::werkbereich::bearbeiten::<Bereich>(self, &wand.to_string());
    }
    /// Punkt auf einer gezeichneten Bogenwand an der Stelle ihrer Achse, an der
    /// Auswahl und Bearbeitung messen.
    pub(crate) fn auf_wandachse(&self, p: Pt) -> Pt {
        schichtung::auf_achse(&self.book, &self.doc, p)
    }
}

/// Wände und Dachflächen für den Auszug des KI-Agenten.
pub(super) fn auszug(d: &Doc, b: &Book) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
    use crate::agent::fachauftraege::rund;
    use serde_json::json;
    let ort = |p: Pt| json!([rund(p.x), rund(p.y)]);
    let waende = waende(d, b).into_iter().map(|w| {
        let innen = w.form.axis.station(0.5 * w.form.length()).1;
        let oeffnungen: Vec<_> = w.oeffnungen.iter().map(|o| json!({"oeffnung": o.id, "name": oeffnungsname(o)})).collect();
        json!({
            "wand": w.item.id, "geschoss": b.level_label(w.ebene, 0, true), "a": ort(w.item.a), "b": ort(w.item.b),
            "dicke": rund(w.item.thick), "hoehe": rund(w.item.height), "innen": ort(innen), "oeffnungen": oeffnungen,
            "angabe": if w.eigen { json!(Angabe::aus(&w.form.profile)) } else { serde_json::Value::Null },
        })
    });
    let daecher = dachflaechen(b).into_iter().map(|(id, name)| json!({"flaeche": id, "name": name}));
    (waende.collect(), daecher.collect())
}
/// Nettovolumen und Nettoflächen beider Seiten einer Wand.
pub(super) fn summen(d: &Doc, b: &Book, wand: u32) -> Option<[f64; 3]> {
    let w = waende(d, b).into_iter().find(|w| w.item.id == wand)?;
    let m = w.form.quantify();
    Some([m.volume, m.net[0], m.net[1]])
}
#[cfg(test)]
mod tests;
