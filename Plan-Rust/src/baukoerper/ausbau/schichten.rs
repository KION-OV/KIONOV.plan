use super::*;
use crate::{detail::Spec, ebenen::aufbau::boundary};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Layers {
    pub wand: u16,
    pub tritt: u16,
    pub dach: u16,
}
impl Default for Layers {
    fn default() -> Self {
        Self {
            wand: 120,
            tritt: 40,
            dach: 180,
        }
    }
}
impl Layers {
    fn bounds(&self) -> R<()> {
        if !(40..=260).contains(&self.wand)
            || !(10..=100).contains(&self.tritt)
            || !(40..=300).contains(&self.dach)
        {
            return Err("Schichtdicken außerhalb des Modellbereichs.".into());
        }
        Ok(())
    }
    pub(super) fn check(&self, b: &Book) -> R<()> {
        self.bounds()?;
        let Some(v) = b.volumes.bodies.first().filter(|_| {
            b.volumes
                .bodies
                .iter()
                .filter(|v| v.kind == Kind::Roof)
                .count()
                == 1
        }) else {
            return Err("Schichten brauchen ein eindeutiges Dach.".into());
        };
        if v.kind != Kind::Roof || v.depth * 1000. - (self.dach as f64) < 35. {
            return Err("Dachpaket braucht 15 mm Bekleidung und mindestens 20 mm Deckung.".into());
        }
        Ok(())
    }
    pub(super) fn build(self, d: &Doc, b: &mut Book) -> R<Vec<String>> {
        self.check(b)?;
        let mut notes = vec![];
        let h = b.house.as_mut().ok_or("Das Haus fehlt.")?;
        for i in 0..h.levels.len() {
            let p = &mut h.levels[i].plate;
            let old = p.screed;
            p.screed = p.finish - p.top - self.tritt as f64 / 1000.;
            let mut ids = vec![];
            let mut changes = vec![];
            for w in h
                .doc(d, i)
                .items
                .iter()
                .filter(|w| w.kind == ItemKind::Wall && boundary(w, &h.levels[i].plate.outline))
            {
                let thick = (w.thick * 1000.).round() as f32;
                let s = b.walls.entry(w.id).or_insert_with(|| Spec::for_wall(thick));
                if s.catalogue.is_some() {
                    return Err(format!("Wand {} ist an einen Katalog gebunden.", w.id));
                }
                let before = (s.insulation, s.core);
                s.insulation = self.wand as f32;
                s.core = thick - s.inside - s.outside - s.insulation;
                h.levels[i].plate.spec(s);
                s.range()?;
                let line = format!(
                    "{:.0}/{:.0} → {:.0}/{:.0}",
                    before.0, before.1, s.insulation, s.core
                );
                if !changes.contains(&line) {
                    changes.push(line)
                }
                ids.push(w.id.to_string());
            }
            if ids.is_empty() {
                return Err("Außenwand am Plattenrand fehlt.".into());
            }
            notes.push(format!("{} · Wände {} · Dämmung/Kern {} mm · Estrich {:.0} → {:.0} mm bei {} mm Trittschall",h.name(i),ids.join(", "),changes.join(", "),old*1000.,h.levels[i].plate.screed*1000.,self.tritt));
        }
        h.check(d)?;
        let cover = b.volumes.bodies[0].depth * 1000. - 15. - self.dach as f64;
        notes.push(format!(
            "Dach innen → außen · Bekleidung 15 / Dämmung {} / Deckung {:.0} mm",
            self.dach, cover
        ));
        b.volumes.fit.get_or_insert_with(Default::default).layers = Some(self);
        Ok(notes)
    }
}
// Direkt zugeordnete Maße sind verbindlich, auch wenn das Sprachmodell rundet.
fn measured(brief: &str, mut l: Layers) -> R<Layers> {
    let text = brief.to_lowercase().replace(',', ".");
    for (name, target) in [
        ("wanddämmung", &mut l.wand),
        ("trittschall", &mut l.tritt),
        ("dachdämmung", &mut l.dach),
    ] {
        let mut fixed = None;
        for (_, tail) in text
            .match_indices(name)
            .map(|(i, k)| (k, &text[i + k.len()..]))
        {
            let s = tail.trim_start_matches([' ', ':', '=']);
            let n = s.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
            if n.len() == s.len() {
                continue;
            }
            let unit = n.trim_start();
            let factor = if unit.starts_with("cm") {
                10.
            } else if unit.starts_with("mm") {
                1.
            } else {
                continue;
            };
            let mm = s[..s.len() - n.len()]
                .parse::<f64>()
                .map_err(|_| "Maß prüfen.")?
                * factor;
            if (mm - mm.round()).abs() > 1e-6 || mm > 1000. {
                return Err("Ganze Millimeter eingeben.".into());
            }
            let v = mm.round() as u16;
            if fixed.is_some_and(|x| x != v) {
                return Err(format!("Widersprüchliche Vorgaben für {name}."));
            }
            fixed = Some(v);
            *target = v;
        }
    }
    l.bounds()?;
    Ok(l)
}
pub(super) fn infer(
    server: Option<Arc<crate::lokal::Backend>>,
    brief: &str,
    stop: &AtomicBool,
) -> R<(Layers, Layers)> {
    if brief.trim().is_empty() || brief.chars().count() > 900 {
        return Err("Auftrag mit 1–900 Zeichen eingeben.".into());
    }
    let server = match server {
        Some(v) => v,
        None => Arc::new(crate::lokal::Backend::launch_while(|| {
            !stop.load(Ordering::Acquire)
        })?),
    };
    let (port, model) = server.connection();
    let body = serde_json::json!({"model":model,"temperature":0.0,"stream":false,"max_tokens":480,"response_format":{"type":"json_object"},"messages":[{"role":"system","content":"Du planst einen Vorentwurf ohne statische Freigabe. Antworte nur als JSON-Objekt mit genau drei ganzzahligen mm-Werten. wand = Außenwanddämmung, tritt = Trittschalldämmung, dach = Dachdämmung. Ausdrückliche Vorgaben exakt übernehmen, 1 cm entspricht 10 mm. Ergänze fehlende Werte innerhalb der Bereiche. Keine weiteren Felder."},{"role":"user","content":brief}]});
    let reply = crate::agent::http_abortable(
        port,
        Some(&body),
        Instant::now() + Duration::from_secs(180),
        Some(stop),
    )?;
    let proposal: Layers = serde_json::from_str(
        reply["choices"][0]["message"]["content"]
            .as_str()
            .ok_or("Keine Modellantwort.")?,
    )
    .map_err(|_| "Antwort enthält keine eindeutigen drei Schichtdicken.")?;
    #[cfg(test)]
    println!("Rohvorschlag {proposal:?}");
    Ok((proposal, measured(brief, proposal)?))
}
#[test]
fn h1_ausbau_agent() {
    assert!(
        serde_json::from_str::<Layers>(r#"{"wand":100,"tritt":30,"dach":160,"delete":true}"#)
            .is_err()
    );
    assert_eq!(
        measured(
            "Wanddämmung 12 cm",
            Layers {
                wand: 125,
                ..Default::default()
            }
        )
        .unwrap()
        .wand,
        120
    );
    assert!(measured(
        "Wanddämmung 12 cm oder Wanddämmung 90 mm",
        Layers::default()
    )
    .is_err());
    if std::env::var_os("KIONOV_AUSBAU_LIVE").is_some() {
        let (_,l)=infer(None,"Zulässige Bereiche in mm: wand 40 bis 175, tritt 10 bis 60, dach 40 bis 205. Auftrag: Wanddämmung 12 cm, Trittschall 4 cm und Dachdämmung 18 cm.",&AtomicBool::new(false)).unwrap();
        println!("Lokales Modell {l:?}");
        assert_eq!(l, Layers::default());
    }
}
