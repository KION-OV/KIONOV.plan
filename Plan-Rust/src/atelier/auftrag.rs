//! Der Agent stellt Bildparameter zusammen. Nur der Rust-Kern verändert
//! die Vorschau. Die Kontur des Bauwerks ist kein Feld im Antwortformat.
use super::*;
use crate::lokal::Backend;
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;

pub(super) const EXAMPLE:&str="Zeige mir das Haus in der blauen Stunde. Ich hätte gern eine Fassade aus Lärchenholz, fast schwarze Fensterrahmen und warm beleuchtete Innenräume. Dach, Standort und Blick bitte so lassen.";
pub(super) const LIVE:&str="Die Sonne ist schon untergegangen, der Himmel tiefblau. Mach aus den hellen Außenwänden senkrechte Holzschalung. Die Fensterrahmen sollen sehr dunkel sein. Hinter dem Glas soll warmes Licht leuchten. Der Bildausschnitt und das Dach bleiben wie sie sind.";
pub(crate) fn recognizes(s: &str) -> bool {
    let l = s.to_lowercase();
    [
        "rendern",
        "renderbild",
        "rendering",
        "visualisiere",
        "architekturbild",
        "fotorealistisch",
    ]
    .iter()
    .any(|k| l.contains(k))
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Offer {
    pub task: String,
    pub by: String,
    pub before: Recipe,
    pub after: Recipe,
    pub fixed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub band: Option<bildkern::fassade::Band>,
}
pub(super) fn same_camera(a: &Recipe, b: &Recipe) -> bool {
    a.camera == b.camera
        && a.grade == b.grade
        && a.ratio == b.ratio
        && (a.paint.site == bildkern::licht::Site::None)
            == (b.paint.site == bildkern::licht::Site::None)
}
impl Offer {
    pub fn validate(&self) -> R<()> {
        self.before.validate()?;
        self.after.validate()?;
        if self.before == self.after {
            return Err("Die Antwort enthält keine neue Bildeinstellung.".into());
        }
        if !self.contains(&self.after)
            || self.before.ratio != self.after.ratio
            || self.before.grade != self.after.grade
            || self.fixed && !same_camera(&self.before, &self.after)
            || self.before.camera.foot != self.after.camera.foot
            || self.before.camera.foot.is_some() && !self.fixed
            || self.before.camera.pan != self.after.camera.pan
            || self.before.camera.zoom != self.after.camera.zoom
        {
            return Err("Diese Bildänderung überschreitet die freigegebenen Einstellungen.".into());
        }
        check_task(&self.task)?;
        if self.by.is_empty() || self.by.len() > 250 || self.by.chars().any(|c| c.is_control()) {
            return Err("Modellkennung ungültig.".into());
        }
        Ok(())
    }
}
pub(super) fn check_task(t: &str) -> R<()> {
    if t.trim().is_empty()
        || t.len() > 1600
        || t.chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        Err("Beschreibe Beleuchtung, Oberflächen oder Perspektive in wenigen Sätzen.".into())
    } else {
        Ok(())
    }
}
const KEEP: i32 = 999;
const OPTICS: [&str; 5] = [
    "projektion",
    "blick_grad",
    "brennweite_mm",
    "augenhoehe_cm",
    "neigung_grad",
];
fn request(t: &str, prior: Recipe, locked: bool, model: &str) -> R<Value> {
    check_task(t)?;
    prior.validate()?;
    if prior.camera.foot.is_some() && !locked {
        return Err("Standpunkt vor dem Auftrag fixieren.".into());
    }
    let choices = |opts: &[&str]| json!({"type":"string","enum":opts});
    let number = |a: i32, b: i32| json!({"type":"integer","anyOf":[{"type":"integer","minimum":a,"maximum":b},{"type":"integer","enum":[KEEP]}]});
    let mut keys = json!({
        "fassade":choices(&["lassen","kalkweiss","sand","tonrot","holz","salbei","beton"]),
        "dach":choices(&["lassen","zink","schiefer","ziegel","kupfer"]),
        "rahmen":choices(&["lassen","anthrazit","eiche","weiss","bronze"]),
        "umgebung":choices(&["lassen","voralpen","wiese","kies","studio","frei"]),
        "himmel":choices(&["lassen","tag","bedeckt","abendsonne","blaue_stunde"]),
        "fensterlicht_prozent":number(0,100),
        "sonne_grad":number(-180,180),"hoehenwinkel_grad":number(1,89),
        "belichtung_zehntel_ev":number(-30,30),
        "projektion":choices(&["lassen","lotrecht","luftbild","parallel"]),
        "blick_grad":number(-180,180),"brennweite_mm":number(18,140),
        "augenhoehe_cm":number(15,800),"neigung_grad":number(0,89)
    });
    if locked {
        for name in OPTICS {
            keys.as_object_mut().unwrap().remove(name);
        }
    }
    let required = keys
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    let schema = json!({"name":"Architekturbild","strict":true,"schema":{
        "type":"object","properties":keys,"required":required,"additionalProperties":false
    }});
    let lock = if locked {
        "Die Kamera bleibt fest. Keine Kamerafelder ausgeben."
    } else {
        "Kamera nur bei ausdrücklichem Wunsch ändern. lotrecht für gerade Vertikalen, luftbild für schrägen Blick von oben, parallel für Orthogonalprojektion."
    };
    let guide = format!(
        r#"Du überträgst die Wünsche aus einem Bildauftrag einzeln in die vorgesehenen Felder. Entscheidend ist das gewünschte Ergebnis. Gib nur ein JSON-Objekt aus. Verändere alle ausdrücklich gewünschten Merkmale. Verwende für jedes andere Merkmal lassen oder bei Zahlen 999.
Die Auswahl je Merkmal lautet
• fassade für Außenwände und Verkleidung. kalkweiss, sand, tonrot, holz (auch Bretter oder Holzschalung), salbei, beton
• rahmen für die Fensterprofile. anthrazit (sehr dunkel), eiche (helles Holz), weiss, bronze
• dach für die Deckung. zink, schiefer, ziegel, kupfer
• umgebung für die Bildkulisse. voralpen (Berge und Bäume), wiese, kies, studio, frei
• himmel für die Stimmung. tag, bedeckt, abendsonne (tief stehende Sonne), blaue_stunde (nach Sonnenuntergang)
• fensterlicht_prozent als ganze Zahl. Warm beleuchtete Innenräume etwa 70, ausgeschaltet 0
• sonne_grad, hoehenwinkel_grad, belichtung_zehntel_ev nur bei konkreten Vorgaben ändern. Sonst jeweils 999.
{lock}"#
    );
    let payload=format!("Ausgangsbild · Fassade {}, Dach {}, Fensterrahmen {}, Umgebung {}, Licht {}, Fensterlicht {:.0} %. Kamera {}.\n\nAuftrag\n{}",prior.paint.plaster.label(),prior.paint.roof.label(),prior.paint.trim.label(),prior.paint.site.label(),prior.sky.label(),prior.paint.window_warmth*100.,if locked{"gesperrt"}else{"zur Gestaltung freigegeben"},t.trim());
    Ok(
        json!({"model":model,"temperature":0.0,"max_tokens":540,"stream":false,
       "response_format":{"type":"json_schema","json_schema":schema},
       "messages":[{"role":"system","content":guide},{"role":"user","content":payload}]}),
    )
}
fn answer(t: &str, before: Recipe, locked: bool, model: String, data: &Value) -> R<Offer> {
    // Derive meldet doppelte Schlüssel. Ein explizites null ist keine
    // fehlende Kamerafreigabe und darf nicht als solche durchgehen.
    fn provided<'de, T: serde::Deserialize<'de>, D: serde::Deserializer<'de>>(
        d: D,
    ) -> Result<Option<T>, D::Error> {
        T::deserialize(d).map(Some)
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fields {
        fassade: String,
        dach: String,
        rahmen: String,
        umgebung: String,
        himmel: String,
        fensterlicht_prozent: i32,
        sonne_grad: i32,
        hoehenwinkel_grad: i32,
        belichtung_zehntel_ev: i32,
        #[serde(default, deserialize_with = "provided")]
        projektion: Option<String>,
        #[serde(default, deserialize_with = "provided")]
        blick_grad: Option<i32>,
        #[serde(default, deserialize_with = "provided")]
        brennweite_mm: Option<i32>,
        #[serde(default, deserialize_with = "provided")]
        augenhoehe_cm: Option<i32>,
        #[serde(default, deserialize_with = "provided")]
        neigung_grad: Option<i32>,
    }
    let item = &data["choices"][0];
    if item["finish_reason"] != "stop" {
        return Err("Das Modell hat den Auftrag nicht abgeschlossen.".into());
    }
    let s = item["message"]["content"]
        .as_str()
        .filter(|s| s.len() <= 2500)
        .ok_or("Keine eindeutige Bildantwort.")?;
    let malformed = "Die Antwort muss genau die vorgesehenen Bildeinstellungen enthalten.";
    let f: Fields = serde_json::from_str(s).map_err(|_| malformed)?;
    let (projektion, blick_grad, brennweite_mm, augenhoehe_cm, neigung_grad) = match (
        locked,
        f.projektion,
        f.blick_grad,
        f.brennweite_mm,
        f.augenhoehe_cm,
        f.neigung_grad,
    ) {
        (true, None, None, None, None, None) => ("lassen".to_string(), KEEP, KEEP, KEEP, KEEP),
        (true, ..) => return Err("Die Antwort enthielt gesperrte Kamerafelder.".into()),
        (false, Some(a), Some(b), Some(c), Some(d), Some(e)) => (a, b, c, d, e),
        _ => return Err(malformed.into()),
    };
    let mut r = before;
    macro_rules! choose {
        ($slot:expr,$v:expr, $($k:literal=>$w:expr),+)=>{match $v.as_str(){
            "lassen"=>{},$($k=>$slot=$w,)+_=>return Err("Eine Material- oder Lichtangabe ist nicht verfügbar.".into())
        }}
    }
    use bildkern::licht::{Plaster, Roof, Site, Trim};
    choose!(r.paint.plaster,f.fassade,"kalkweiss"=>Plaster::Chalk,"sand"=>Plaster::Sand,"tonrot"=>Plaster::Clay,"holz"=>Plaster::Wood,"salbei"=>Plaster::Sage,"beton"=>Plaster::Cement);
    choose!(r.paint.roof,f.dach,"zink"=>Roof::Zinc,"schiefer"=>Roof::Slate,"ziegel"=>Roof::Tile,"kupfer"=>Roof::Copper);
    choose!(r.paint.trim,f.rahmen,"anthrazit"=>Trim::Dark,"eiche"=>Trim::Oak,"weiss"=>Trim::White,"bronze"=>Trim::Bronze);
    choose!(r.paint.site,f.umgebung,"voralpen"=>Site::Park,"wiese"=>Site::Grass,"kies"=>Site::Gravel,"studio"=>Site::Studio,"frei"=>Site::None);
    let mut light = before.sky;
    choose!(light,f.himmel,"tag"=>Light::Day,"bedeckt"=>Light::Soft,"abendsonne"=>Light::Sunset,"blaue_stunde"=>Light::Blue);
    if light != before.sky {
        r.mood(light);
        r.paint.window_warmth = before.paint.window_warmth;
    }
    choose!(r.camera.lens,projektion,"lotrecht"=>Lens::Straight,"luftbild"=>Lens::Aerial,"parallel"=>Lens::Parallel);
    for (field, val, lo, hi, scale) in [
        (
            &mut r.paint.window_warmth,
            f.fensterlicht_prozent,
            0,
            100,
            100.,
        ),
        (&mut r.sun, f.sonne_grad, -180, 180, 1.),
        (&mut r.elevation, f.hoehenwinkel_grad, 1, 89, 1.),
        (&mut r.ev, f.belichtung_zehntel_ev, -30, 30, 10.),
        (&mut r.camera.yaw, blick_grad, -180, 180, 1.),
        (&mut r.camera.mm, brennweite_mm, 18, 140, 1.),
        (&mut r.camera.eye, augenhoehe_cm, 15, 800, 100.),
        (&mut r.camera.pitch, neigung_grad, 0, 89, 1.),
    ] {
        if val != KEEP {
            if !(lo..=hi).contains(&val) {
                return Err("Ein Bildparameter ist außerhalb der zulässigen Werte.".into());
            }
            *field = val as f32 / scale;
        }
    }
    let o = Offer {
        task: t.into(),
        by: model,
        before,
        after: r,
        fixed: locked,
        field: None,
        band: None,
    };
    o.validate()?;
    Ok(o)
}
pub(super) const PANEL_EXAMPLE:&str="Nur die gewählte Wand am Anbau soll eine senkrechte Schalung aus Lärche bekommen. Der übrige Putz, die Fenster, der Himmel und der Blick bleiben wie sie sind.";
fn patch_request(
    t: &str,
    prior: Recipe,
    locked: bool,
    field: Option<u32>,
    model: &str,
) -> R<Value> {
    use bildkern::licht::Plaster;
    let Some(k) = field else {
        return request(t, prior, locked, model);
    };
    check_task(t)?;
    prior.validate()?;
    if !locked || k == 0 {
        return Err("Die Flächenwahl braucht einen festen Blick.".into());
    }
    let current = prior.paint.surfaces.get(k).unwrap_or(prior.paint.plaster);
    let list = Plaster::ALL
        .map(|c| c.code())
        .into_iter()
        .chain(["keep".into()])
        .collect::<Vec<_>>();
    let schema = json!({"name":"Fassade","strict":true,"schema":{"type":"object","properties":{
        "anstrich":{"type":"string","enum":list}},"required":["anstrich"],"additionalProperties":false}});
    let guide="Übertrage nur den ausdrücklich gewünschten Belag der bereits ausgewählten Wand in ein JSON-Objekt. Mögliche Werte für anstrich sind chalk (Kalkweiß), sand (Sandstein), clay (Tonrot), wood (Lärche, Holzschalung), sage (Salbeigrün), cement (Sichtbeton) und keep (beibehalten). Bei fehlendem oder widersprüchlichem Wunsch keep wählen. Sonst nichts am Bild ändern.";
    let payload = format!(
        "Ausgewählte Wand · derzeit {}\nAuftrag\n{}",
        current.label(),
        t.trim()
    );
    Ok(
        json!({"model":model,"temperature":0.0,"max_tokens":130,"stream":false,
       "response_format":{"type":"json_schema","json_schema":schema},
       "messages":[{"role":"system","content":guide},{"role":"user","content":payload}]}),
    )
}
fn patch_answer(
    task: &str,
    before: Recipe,
    locked: bool,
    field: Option<u32>,
    band: Option<bildkern::fassade::Band>,
    model: String,
    data: &Value,
) -> R<Offer> {
    use bildkern::licht::Plaster;
    let Some(k) = field else {
        return answer(task, before, locked, model, data);
    };
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Pick {
        anstrich: String,
    }
    let row = &data["choices"][0];
    if row["finish_reason"] != "stop" {
        return Err("Die Materialwahl wurde unterbrochen.".into());
    }
    let raw = row["message"]["content"]
        .as_str()
        .filter(|v| v.len() <= 256)
        .ok_or("Ungültige Materialantwort.")?;
    let selected: Pick =
        serde_json::from_str(raw).map_err(|_| "Genau ein Oberflächenmaterial erwartet.")?;
    if selected.anstrich == "keep" {
        return Err("Der Auftrag führte zu keinem eindeutigen Materialwechsel.".into());
    }
    let target = Plaster::ALL
        .into_iter()
        .find(|q| q.code() == selected.anstrich)
        .ok_or("Unbekanntes Fassadenmaterial.")?;
    if before.paint.surfaces.get(k).unwrap_or(before.paint.plaster) == target {
        return Err("Die gewählte Fläche hat dieses Material bereits.".into());
    }
    let mut after = before;
    after.paint.surfaces.assign_clipped(k, Some(target), band)?;
    let q = Offer {
        fixed: locked,
        by: model,
        before,
        after,
        task: task.to_owned(),
        field,
        band,
    };
    q.validate()?;
    Ok(q)
}
impl Offer {
    pub(super) fn contains(&self, changed: &Recipe) -> bool {
        if let Some(k) = self.field {
            let mut r = self.before;
            self.fixed
                && self.band.is_none_or(|b| b.valid())
                && r.paint
                    .surfaces
                    .assign_clipped(k, changed.paint.surfaces.get(k), self.band)
                    .is_ok()
                && r == *changed
        } else {
            self.band.is_none() && changed.paint.surfaces == self.before.paint.surfaces
        }
    }
}
pub(super) fn field_fixture(
    t: &str,
    before: Recipe,
    field: u32,
    band: Option<bildkern::fassade::Band>,
) -> R<Offer> {
    patch_answer(
        t,
        before,
        true,
        Some(field),
        band,
        "Beispiel · ohne Modell".into(),
        &json!({"choices":[{"finish_reason":"stop","message":{"content":"{\"anstrich\":\"wood\"}"}}]}),
    )
}

#[cfg(test)]
mod flaechenprobe {
    use super::*;
    use bildkern::{fassade::Band, licht::Plaster};
    #[test]
    fn teilauftrag_verraet_keine_flaechenkennung_und_sperrt_die_grenze() {
        let mut r = Recipe::default();
        r.paint.surfaces.assign(8467, Some(Plaster::Sage)).unwrap();
        let k = 713542;
        let b = Band {
            axis: [1., 0.],
            span: [12.18, 16.18],
            level: [-0.18, 3.],
        };
        let raw = patch_request(PANEL_EXAMPLE, r, true, Some(k), "lokal")
            .unwrap()
            .to_string();
        for v in [
            "713542",
            "8467",
            "12.18",
            "16.18",
            "kplan",
            "surfaces",
            "camera",
            "model_uid",
            "data:image",
        ] {
            assert!(!raw.contains(v), "{v}")
        }
        let offer = field_fixture(PANEL_EXAMPLE, r, k, Some(b)).unwrap();
        let next = offer.after.paint.surfaces;
        assert_eq!(next.band(k), Some(b));
        assert_eq!(next.get(k), Some(Plaster::Wood));
        assert_eq!(next.get(8467), Some(Plaster::Sage));
        let mut wrong = offer.clone();
        wrong
            .after
            .paint
            .surfaces
            .assign(k, Some(Plaster::Wood))
            .unwrap();
        assert!(wrong.validate().is_err());
        let mut wrong = offer.clone();
        wrong.after.paint.surfaces.assign(8467, None).unwrap();
        assert!(wrong.validate().is_err());
        let mut wrong = offer.clone();
        wrong.after.camera.yaw += 12.;
        assert!(wrong.validate().is_err());
        let mut wrong = offer.clone();
        wrong.after.sun += 4.;
        assert!(wrong.validate().is_err());
        let mut wrong = offer.clone();
        wrong.fixed = false;
        assert!(wrong.validate().is_err());
        let mut manual = offer.after;
        manual
            .paint
            .surfaces
            .assign_clipped(k, Some(Plaster::Clay), Some(b))
            .unwrap();
        assert!(offer.contains(&manual));
    }
    #[test]
    fn genau_ein_material_oder_abbruch() {
        let before = Recipe::default();
        for v in [
            json!({"anstrich":"wood","flaeche":4}),
            json!({"anstrich":"keep"}),
            json!({"anstrich":"glass"}),
            json!({"anstrich":2}),
            json!({"anstrich":"chalk"}),
        ] {
            let data =
                json!({"choices":[{"finish_reason":"stop","message":{"content":v.to_string()}}]});
            assert!(patch_answer(
                PANEL_EXAMPLE,
                before,
                true,
                Some(3),
                None,
                "lokal".into(),
                &data
            )
            .is_err())
        }
        let data = json!({"choices":[{"finish_reason":"length","message":{"content":json!({"anstrich":"wood"}).to_string()}}]});
        assert!(patch_answer(
            PANEL_EXAMPLE,
            before,
            true,
            Some(3),
            None,
            "lokal".into(),
            &data
        )
        .is_err());
    }
}
pub(super) fn local(
    server: Option<Arc<Backend>>,
    t: String,
    r: Recipe,
    fixed: bool,
    stop: &AtomicBool,
) -> R<(Arc<Backend>, Offer)> {
    local_at(server, t, r, fixed, None, None, stop)
}
pub(super) fn local_at(
    server: Option<Arc<Backend>>,
    t: String,
    r: Recipe,
    fixed: bool,
    field: Option<u32>,
    band: Option<bildkern::fassade::Band>,
    stop: &AtomicBool,
) -> R<(Arc<Backend>, Offer)> {
    check_task(&t)?;
    bildkern::active(stop)?;
    let server = if let Some(s) = server {
        s
    } else {
        Arc::new(Backend::launch_while(|| {
            !stop.load(std::sync::atomic::Ordering::Acquire)
        })?)
    };
    let (port, mut model) = server.connection();
    let deadline = Instant::now() + Duration::from_secs(360);
    if model.is_empty() {
        let catalog = crate::agent::http_abortable(port, None, deadline, Some(stop))?;
        model = catalog["data"][0]["id"]
            .as_str()
            .ok_or("Kein lokales Modell.")?
            .to_owned()
    }
    let body = patch_request(&t, r, fixed, field, &model)?;
    bildkern::active(stop)?;
    let data = crate::agent::http_abortable(port, Some(&body), deadline, Some(stop))?;
    bildkern::active(stop)?;
    Ok((
        server,
        patch_answer(&t, r, fixed, field, band, model, &data)?,
    ))
}
pub(super) fn simulated() -> Value {
    let b = json!({"fassade":"holz","dach":"lassen","rahmen":"anthrazit","umgebung":"lassen",
        "himmel":"blaue_stunde","fensterlicht_prozent":70,"sonne_grad":999,"hoehenwinkel_grad":999,
        "belichtung_zehntel_ev":999});
    json!({"choices":[{"finish_reason":"stop","message":{"content":b.to_string()}}]})
}
pub(super) fn fixture(t: &str, before: Recipe) -> R<Offer> {
    answer(
        t,
        before,
        true,
        "Beispiel · ohne Modell".into(),
        &simulated(),
    )
}
impl Session {
    pub fn packet(&self) -> R<crate::konto::massauftrag::Packet> {
        if self.voice || self.order.is_some() || self.offer.is_some() || self.stale {
            return Err("Aktuellen Bildauftrag verwenden.".into());
        }
        if let Some(n) = self.finish.field {
            let s = self.ready()?;
            if let Some(b) = self.finish.band {
                s.tree.check_band(n, b)?
            } else {
                s.tree.region(n)?;
            }
        }
        let local = serde_json::to_string(&(
            &self.anchor,
            self.scope,
            self.recipe,
            self.fixed,
            self.task.as_str(),
            self.finish.field,
            self.finish.band,
        ))
        .map_err(|e| e.to_string())?;
        crate::konto::massauftrag::Packet::from_numbers(
            &patch_request(
                &self.task,
                self.recipe,
                self.fixed,
                self.finish.field,
                "auswahl",
            )?,
            local,
        )
    }
    pub fn assign(&mut self, c: &Context, p: &Plan) -> R<()> {
        if self.remote.open() {
            return Err("Vorher die ChatGPT-Freigabe schließen.".into());
        }
        self.packet()?;
        let (task, r, fix, server) = (self.task.clone(), self.recipe, self.fixed, p.server.clone());
        let field = self.finish.field;
        let band = self.finish.band;
        self.order = Some(Job::spawn(c, move |stop, _| {
            local_at(server, task, r, fix, field, band, stop)
        })?);
        self.error.clear();
        self.info = "Lokale KI bereitet eine Variante vor.".into();
        Ok(())
    }
    pub fn receive(&mut self, q: Offer) -> R<()> {
        q.validate()?;
        if self.finish.field != q.field
            || self.finish.band != q.band
            || self.stale
            || self.task != q.task
            || self.recipe != q.before
            || self.fixed != q.fixed
        {
            return Err("Bildstand oder Auftrag geändert. Die Antwort wurde verworfen.".into());
        }
        if q.field.is_some() {
            q.after.paint.surfaces.verify(&self.ready()?.tree)?;
        }
        self.keep_before();
        self.recipe = q.after;
        self.touch(false);
        self.offer = Some(q);
        self.panel = Panel::Agent;
        self.final_mode = false;
        self.compare = if self.preview.pinned.is_some() {
            Compare::Split
        } else {
            Compare::After
        };
        self.info = "Bildvorschlag prüfen oder direkt korrigieren.".into();
        self.error.clear();
        Ok(())
    }
    pub fn poll_agent(&mut self, p: &mut Plan, c: &Context) {
        if let Some(q) = jobs::poll(&mut self.order, c) {
            let done = q.and_then(|(server, offer)| {
                p.server = Some(server);
                self.receive(offer)
            });
            if let Err(e) = done {
                self.error = e;
                self.info.clear();
            }
        }
        if self.remote.open() {
            let pkt = self.packet();
            if let Some(result) = self.remote.poll(&p.konto, pkt, c) {
                let o = result.and_then(|(model, v)| {
                    patch_answer(
                        &self.task,
                        self.recipe,
                        self.fixed,
                        self.finish.field,
                        self.finish.band,
                        model,
                        &v,
                    )
                });
                if let Err(e) = o.and_then(|o| self.receive(o)) {
                    self.error = e
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn doppelte_und_versteckte_felder_sperren() {
        let r = Recipe::default();
        let reply = |fields: &str, locked| {
            let mut u = simulated();
            let raw = u["choices"][0]["message"]["content"].as_str().unwrap();
            u["choices"][0]["message"]["content"] =
                json!(raw.replacen('{', &format!("{{{fields}"), 1));
            answer(LIVE, r, locked, "Test".into(), &u)
        };
        for x in [
            r#""fassade":"sand","#,
            r#""dach":"ziegel","#,
            r#""d\u0061ch":"ziegel","#,
            r#""blick_grad":null,"#,
            r#""projektion":"lassen","#,
        ] {
            assert!(reply(x, true).is_err());
        }
        assert!(reply("", false).is_err());
        let camera = r#""projektion":"lotrecht","blick_grad":29,"brennweite_mm":28,"augenhoehe_cm":172,"neigung_grad":999,"#;
        assert!(reply(camera, true).is_err());
        let q = reply(camera, false).unwrap();
        assert_eq!(q.after.camera.yaw, 29.);
        assert_eq!(q.after.camera.mm, 28.);
    }
    #[test]
    fn ausgabe_streng_geprueft() {
        let r = Recipe::default();
        let v = fixture(LIVE, r).unwrap();
        assert_eq!(v.after.sky, Light::Blue);
        assert_eq!(v.after.camera, r.camera);
        assert_eq!(v.after.paint.roof, r.paint.roof);
        let mut bad = simulated();
        for (wanted, val) in [
            ("blick_grad", json!(20)),
            ("sonne_grad", json!(360)),
            ("ausfuehren", json!(true)),
            ("fassade", json!("unknown")),
        ] {
            let mut fields: Value = serde_json::from_str(
                simulated()["choices"][0]["message"]["content"]
                    .as_str()
                    .unwrap(),
            )
            .unwrap();
            fields[wanted] = val;
            bad["choices"][0]["message"]["content"] = json!(fields.to_string());
            assert!(answer(LIVE, r, true, "Test".into(), &bad).is_err());
        }
        let payload = request(EXAMPLE, r, true, "local").unwrap();
        assert_eq!(payload["messages"].as_array().unwrap().len(), 2);
        let raw = payload.to_string();
        for w in [
            "geometry_sha256",
            "window_122",
            "kplan",
            "model_uid",
            "data:image",
            "files",
        ] {
            assert!(!raw.contains(w))
        }
        assert!(crate::konto::massauftrag::Packet::from_numbers(&payload, "local".into()).is_ok())
    }
}
