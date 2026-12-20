//! Auftragszeile und lokaler Entwurfsagent. Der Agent ordnet die
//! mitgegebenen Maße zu. Die Geometrie entsteht ausschließlich im Rust-Kern.
use super::*;
use crate::lokal::Backend;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};
pub(super) const EXAMPLE: &str =
    "Rechteck 6000 x 5000 mm ab X 0 Y 0, Schacht 1300 mm bei X 2000 Y 2000";
pub(super) const LIVE:&str="Alle Maße in mm. Zeichne ein Rechteck mit 6000 Breite und 5000 Tiefe. Anfang bei X 0 Y 0. Der runde Schacht hat 1300 Durchmesser. Sein Mittelpunkt liegt bei X 2000 Y 2000.";
const HELP:&str="Rechteck, Breite, Tiefe und Anfang in mm angeben. Optional einen Schacht mit Durchmesser und Mittelpunkt ergänzen.";
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Recipe {
    pub breite: f64,
    pub tiefe: f64,
    pub start_x: f64,
    pub start_y: f64,
    pub durchmesser: f64,
    pub mitte_x: f64,
    pub mitte_y: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<mass::Placement>,
}
impl Recipe {
    fn dimensions(&self) -> Vec<f64> {
        let mut v = vec![self.breite, self.tiefe, self.start_x, self.start_y];
        if self.durchmesser != 0. {
            v.extend([self.durchmesser, self.mitte_x, self.mitte_y])
        }
        v
    }
    pub(super) fn profile(&self) -> R<Profile> {
        if self
            .dimensions()
            .iter()
            .any(|q| !q.is_finite() || q.abs() > geometriekern::LIMIT * 1000.)
            || self.breite <= 0.
            || self.tiefe <= 0.
            || self.durchmesser < 0.
            || self.durchmesser == 0. && (self.mitte_x != 0. || self.mitte_y != 0.)
        {
            return Err("Breite, Tiefe, Position oder Schachtmaß ungültig.".into());
        }
        let a = p(self.start_x, self.start_y) / 1000.;
        if let Some(pose) = self.placement {
            if self.durchmesser != 0. {
                return Err("Öffnung im geneigten Profil separat konstruieren.".into());
            }
            return mass::project(a, self.breite / 1000., self.tiefe / 1000., pose);
        }
        let b = a + p(self.breite, self.tiefe) / 1000.;
        let mut g = Profile::new(Path::polygon(&[a, p(b.x, a.y), b, p(a.x, b.y)]).map_err(cause)?);
        if self.durchmesser > 0. {
            g.holes.push(
                Path::circle(
                    p(self.mitte_x, self.mitte_y) / 1000.,
                    self.durchmesser / 2000.,
                )
                .map_err(cause)?,
            )
        }
        g.measure().map_err(cause)?;
        Ok(g)
    }
    pub(super) fn readable(&self) -> String {
        let d = |x| decimal(x, 3);
        if let Some(pose) = self.placement {
            return format!(
                "{} × {} mm ab X {} Y {} · {}° · UK {} mm",
                d(self.breite),
                d(self.tiefe),
                d(self.start_x),
                d(self.start_y),
                decimal(pose.radians.to_degrees(), 5),
                mm(pose.z)
            );
        }
        let mut text = format!(
            "{} × {} mm ab X {} Y {}",
            d(self.breite),
            d(self.tiefe),
            d(self.start_x),
            d(self.start_y)
        );
        if self.durchmesser > 0. {
            text += &format!(
                " · Ø {} mm bei X {} Y {}",
                d(self.durchmesser),
                d(self.mitte_x),
                d(self.mitte_y)
            )
        }
        text
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Origin {
    pub task: String,
    pub model: Option<String>,
    pub recipe: Recipe,
}
impl Origin {
    pub(super) fn validate(&self) -> R<()> {
        if self.task.len() > 2048
            || self.model.as_ref().is_some_and(|s| {
                s.trim().is_empty() || s.len() > 200 || s.chars().any(char::is_control)
            })
        {
            return Err("Ungültige Auftragsquelle.".into());
        }
        if self.recipe.placement.is_some() {
            if self.model.is_some() || mass::order(&self.task)? != self.recipe {
                return Err("Lage oder Winkel weichen vom Maßauftrag ab.".into());
            }
            self.recipe.profile()?;
            return Ok(());
        }
        let mut numbers = guard(&self.task)?;
        let mut target = self.recipe.dimensions();
        numbers.sort_by(f64::total_cmp);
        target.sort_by(f64::total_cmp);
        if numbers.len() != target.len()
            || numbers
                .iter()
                .zip(target)
                .any(|(a, b)| (a - b).abs() > 1e-6)
        {
            return Err(
                "Maße stimmen nicht mit dem Auftrag überein. Kein Entwurf übernommen.".into(),
            );
        }
        if self.model.is_none() && parse(&self.task)? != self.recipe {
            return Err("Maßfolge stimmt nicht mit dem Auftrag überein.".into());
        }
        self.recipe.profile()?;
        Ok(())
    }
}
pub(crate) fn recognizes(s: &str) -> bool {
    let t = s.trim().to_lowercase();
    mass::detected(s) && (t.contains(" ab x ") || t.contains(" da x "))
        || (t.starts_with("rechteck ") || t.starts_with("rettangolo "))
            && (t.contains(" ab x ") || t.contains(" da x "))
}
pub(super) fn tokens(text: &str) -> R<Vec<String>> {
    if text.trim().is_empty()
        || text.len() > 2048
        || text.chars().any(|c| c.is_control() && !c.is_whitespace())
    {
        return Err(HELP.into());
    }
    let s = text
        .trim()
        .to_lowercase()
        .replace('−', "-")
        .replace('×', "x");
    let mut list = vec![];
    let mut token = String::new();
    let mut it = s.chars().peekable();
    let emit = |t: &mut String, q: &mut Vec<String>| {
        if !t.is_empty() {
            q.push(std::mem::take(t))
        }
    };
    while let Some(c) = it.next() {
        if c.is_alphabetic() {
            if token.ends_with(|b: char| b.is_ascii_digit()) {
                emit(&mut token, &mut list)
            }
            token.push(c);
        } else if c.is_ascii_digit() {
            if token.ends_with(char::is_alphabetic) {
                emit(&mut token, &mut list)
            }
            token.push(c)
        } else if matches!(c, ',' | '.')
            && token.ends_with(|j: char| j.is_ascii_digit())
            && it.peek().is_some_and(|d| d.is_ascii_digit())
        {
            token.push('.')
        } else if matches!(c, '-' | '+') {
            if token.ends_with(|j: char| j.is_ascii_digit())
                || !it.peek().is_some_and(|d| d.is_ascii_digit())
            {
                return Err(HELP.into());
            }
            emit(&mut token, &mut list);
            token.push(c)
        } else if c.is_whitespace() || matches!(c, '.' | ',' | ':' | ';' | '=') {
            emit(&mut token, &mut list)
        } else {
            return Err(HELP.into());
        }
    }
    emit(&mut token, &mut list);
    Ok(list)
}
fn guard(text: &str) -> R<Vec<f64>> {
    let tokens = tokens(text)?;
    let any = |a: &[&str]| tokens.iter().any(|q| a.contains(&q.as_str()));
    if !any(&["rechteck", "rettangolo"])
        || !any(&["mm", "millimeter", "millimetri"])
        || any(&[
            "m",
            "cm",
            "meter",
            "zentimeter",
            "metri",
            "centimetri",
            "nicht",
            "ohne",
            "kein",
            "keine",
            "non",
            "senza",
            "anstatt",
            "außer",
            "rechteckig",
            "mehrere",
            "statt",
            "abgerundet",
            "schräg",
            "versetzt",
            "radius",
            "raggio",
            "gedreht",
        ])
    {
        return Err(HELP.into());
    }
    let shaft = any(&[
        "schacht",
        "öffnung",
        "kreis",
        "durchmesser",
        "foro",
        "diametro",
        "cerchio",
        "cavedio",
        "ø",
    ]);
    let mut n = vec![];
    for t in &tokens {
        if t.chars().any(|c| c.is_ascii_digit()) {
            let x = t.parse::<f64>().map_err(|_| HELP)?;
            if !x.is_finite() || x.abs() > 1e9 || (x * 1000. - (x * 1000.).round()).abs() > 1e-5 {
                return Err("Höchstens drei Nachkommastellen in mm verwenden.".into());
            }
            n.push(x)
        }
    }
    if n.len() != if shaft { 7 } else { 4 } {
        return Err(HELP.into());
    }
    Ok(n)
}
fn parse(s: &str) -> R<Recipe> {
    if mass::detected(s) {
        return mass::order(s);
    }
    let input = guard(s)?;
    let words = tokens(s)?;
    let mut structure = vec![];
    for w in &words {
        if w.parse::<f64>().is_ok() {
            structure.push("_");
            continue;
        }
        structure.push(match w.as_str() {
            "rechteck" | "rettangolo" => "rect",
            "mm" | "millimeter" | "millimetri" => "mm",
            "ab" | "da" => "from",
            "bei" | "a" => "at",
            "x" => "x",
            "y" => "y",
            "schacht" | "öffnung" | "foro" | "cavedio" => "hole",
            _ => return Err(HELP.into()),
        })
    }
    let mut want = vec!["rect", "_", "x", "_", "mm", "from", "x", "_", "y", "_"];
    if input.len() == 7 {
        want.extend(["hole", "_", "mm", "at", "x", "_", "y", "_"])
    }
    if structure != want {
        return Err(HELP.into());
    }
    let extra = |i: usize| input.get(i).copied().unwrap_or(0.);
    Ok(Recipe {
        breite: input[0],
        tiefe: input[1],
        start_x: input[2],
        start_y: input[3],
        durchmesser: extra(4),
        mitte_x: extra(5),
        mitte_y: extra(6),
        placement: None,
    })
}
pub(super) fn direct(s: &str) -> R<Origin> {
    let recipe = parse(s)?;
    let v = Origin {
        task: s.into(),
        model: None,
        recipe,
    };
    v.validate()?;
    Ok(v)
}
pub(super) fn request(s: &str, model: &str) -> R<Value> {
    guard(s)?;
    let fields = [
        "breite",
        "tiefe",
        "start_x",
        "start_y",
        "durchmesser",
        "mitte_x",
        "mitte_y",
    ];
    let mut props = serde_json::Map::new();
    for name in fields {
        props.insert(name.into(), json!({"type":"number"}));
    }
    let schema = json!({"name":"Grundprofil","strict":true,"schema":{"type":"object","properties":props,"additionalProperties":false,"required":fields}});
    let role="Ordne die gegebenen Millimetermaße einem achsparallelen Rechteck und optional einem runden Schacht zu. Breite entlang X und Tiefe entlang Y. Anfang und Mittelpunkt sind absolute Koordinaten. Alle angegebenen Zahlen mit Vorzeichen unverändert übernehmen. Ohne Schacht sind durchmesser, mitte_x und mitte_y null als Zahl 0. Bei unklaren oder weiteren Anforderungen alle Felder 0. Antworte nur im JSON-Schema.";
    Ok(
        json!({"model":model,"temperature":0.0,"max_tokens":340,"stream":false,
        "response_format":{"type":"json_schema","json_schema":schema},
        "messages":[{"role":"system","content":role},{"role":"user","content":s}]}),
    )
}
fn answer(text: &str, model: String, data: &Value) -> R<Origin> {
    let msg = &data["choices"][0];
    if msg["finish_reason"] != "stop" {
        return Err("Auftrag unvollständig. Kein Entwurf erzeugt.".into());
    }
    let raw = msg["message"]["content"]
        .as_str()
        .filter(|v| v.len() <= 4096)
        .ok_or("Ungültige Modellantwort.")?;
    let recipe = serde_json::from_str::<Recipe>(raw)
        .map_err(|_| "Antwort enthält kein vollständiges Maßschema.")?;
    let result = Origin {
        task: text.to_owned(),
        model: Some(model),
        recipe,
    };
    result.validate()?;
    if let Ok(explicit) = parse(text) {
        if explicit != result.recipe {
            return Err("Die Achszuordnung weicht vom eindeutigen Maßauftrag ab.".into());
        }
    }
    Ok(result)
}
pub(super) fn local(
    server: Option<Arc<Backend>>,
    text: String,
    stop: &std::sync::atomic::AtomicBool,
) -> R<(Arc<Backend>, Origin)> {
    guard(&text)?;
    let backend = if let Some(v) = server {
        v
    } else {
        Arc::new(Backend::launch()?)
    };
    let (port, mut model) = backend.connection();
    let deadline = Instant::now() + Duration::from_secs(360);
    let cancel = || {
        if stop.load(std::sync::atomic::Ordering::Acquire) {
            Err("Auftrag verworfen.".to_string())
        } else {
            Ok(())
        }
    };
    cancel()?;
    if model.is_empty() {
        let catalog = crate::agent::http(port, None, deadline)?;
        model = catalog["data"][0]["id"]
            .as_str()
            .ok_or("Kein lokales Modell.")?
            .to_owned()
    }
    let body = request(&text, &model)?;
    cancel()?;
    let response = crate::agent::http(port, Some(&body), deadline)?;
    cancel()?;
    Ok((backend, answer(&text, model, &response)?))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gleiche_masse_eventuell_falsche_zuordnung_bleibt_ein_vorschlag() {
        let r = direct(EXAMPLE).unwrap();
        let data = |v: &Recipe| json!({"choices":[{"finish_reason":"stop","message":{"content":serde_json::to_string(v).unwrap()}}]});
        let a = answer(LIVE, "Prüfmodell".into(), &data(&r.recipe)).unwrap();
        assert_eq!(a.recipe.profile().unwrap(), r.recipe.profile().unwrap());
        let mut b = a.recipe.clone();
        b.mitte_x += 250.;
        assert!(answer(LIVE, "Modell".into(), &data(&b)).is_err());
        let mut c = a.recipe.clone();
        std::mem::swap(&mut c.breite, &mut c.tiefe);
        assert!(answer(EXAMPLE, "Modell".into(), &data(&c)).is_err());
        assert!(answer(
            LIVE,
            "Modell".into(),
            &json!({"choices":[{"finish_reason":"length"}]})
        )
        .is_err());
        let q = request(LIVE, "local").unwrap();
        assert_eq!(q["messages"][1]["content"], LIVE);
        assert!(!q.to_string().contains("Wohnhaus"));
    }
}
