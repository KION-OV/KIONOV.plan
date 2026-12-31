//! Only used by the explicit synthetic window/CLI probes. Nothing from this
//! example is a fallback for an incomplete project.
use bp::klimahaus::static137::{self as kh, Input};
type R<T> = Result<T, String>;
pub(super) const OFFEN: [&str; 6] = [
    "drinking_water",
    "water_fraction",
    "water_gain",
    "water_impact",
    "water_reference",
    "gwp_lifecycle",
];
pub(super) fn vorbereiten(s: &mut bp::study::Study, t: &kh::Template) -> R<()> {
    let mut preset: kh::Preset = serde_json::from_slice(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/module/bauphysik/Buildingphysics-Rust/Beispiel/KlimaHaus-Grundstueck.json"
    )))
    .map_err(|e| e.to_string())?;
    if preset.version != kh::VERSION || preset.project != "DEMO-HUELLE-6" {
        return Err("Prüfmodell Grundstück".into());
    }
    let gemeinsam = preset.variants["A"].environment.clone();
    for i in 0..2 {
        let p = &s.project;
        let c = &p.cases[i];
        let mut cfg = kh::Settings::for_case(p, c);
        let sample = preset
            .variants
            .remove(&c.name)
            .ok_or("Prüfvariante fehlt")?;
        if !sample.example
            || cfg.example
            || !cfg.environment.is_empty()
            || cfg.parcel.is_some()
            || cfg.reference.is_some()
            || !cfg.audit.evidence.is_empty()
        {
            return Err("Separater Prüfstand erforderlich".into());
        }
        let mut plot = sample.parcel.ok_or("Musterparzelle fehlt")?;
        plot.name = format!("PLAN · Referenzwohnhaus · {}", c.name);
        // Translate the same 20 x 21 m test parcel to the PLAN origin. The
        // gross building projection is determined exclusively by the solver.
        for pt in plot
            .boundary
            .iter_mut()
            .chain(plot.areas.iter_mut().flat_map(|q| q.ring.iter_mut()))
        {
            pt.x += 1.;
            pt.y -= 9.5;
        }
        cfg.gauge = sample.gauge;
        cfg.parcel = Some(plot);
        cfg.audit.target = kh::review::Target::Nature;
        cfg.audit.water = sample.audit.water;
        cfg.audit.validate().map_err(|e| e.to_string())?;
        for (addr, v) in sample.fields {
            if addr.starts_with("Wkw-idrico!") || addr == format!("{}!J8", kh::OBJECT) {
                if cfg.fields.insert(addr.clone(), v).is_some() {
                    return Err(format!("Doppelte Angabe {addr}"));
                }
            }
        }
        let plan = kh::plan(t, p, c, &cfg).map_err(|e| format!("{e:#}"))?;
        let layout = plan.parcel.as_ref().ok_or("Dachprojektion fehlt")?;
        let rest = layout.allocated.get(&14).ok_or("Grünfläche fehlt")?;
        if (layout.area_m2 - 420.).abs() > 1e-6
            || (layout.projection_m2 + rest + 30. + 32. - 420.).abs() > 1e-6
            || cfg.audit.water.fixtures.len() != 5
            || cfg.fields.get("Wkw-idrico!I41").and_then(Input::number) != Some(350.)
        {
            return Err("Teilflächen, Betriebszeit oder Armaturen".into());
        }
        println!(
            "{} · Parzelle {} · Dach {} · Rest {} m² · 350 d · 5 Gruppen",
            c.name, layout.area_m2, layout.projection_m2, rest
        );
        for slot in &plan.products {
            let mut e = match sample
                .environment
                .get(&slot.key)
                .or_else(|| gemeinsam.get(&slot.key))
            {
                Some(original) => original.clone(),
                // AW04 is a different wall from the BP example. These four
                // hypothetical unit values apply to this test revision only.
                None => match slot.key.as_str() {
                    "AW04@1/material/P" | "AW04@1/material/K" | "AW04@1/material/C"
                    | "AW04@1/material/H" => {
                        let wood =
                            matches!(slot.key.as_str(), "AW04@1/material/C" | "AW04@1/material/H");
                        kh::environment::Declaration {
                            source: String::new(),
                            years: if wood { 50. } else { 25. },
                            gwp: if wood { -0.43 } else { 0.29 },
                            gwp_process: if wood { 0.36 } else { 0.29 },
                            ap: 0.0013,
                            penrt: 6.6,
                            moisture: Some(0.07),
                        }
                    }
                    _ => return Err(format!("Prüfannahme für {} fehlt", slot.key)),
                },
            };
            e.source = format!(
                "{} · {} · Prüfannahme ohne EPD",
                if slot.product == "AW04@1" {
                    "PLAN Prüfmodell 1"
                } else {
                    "KlimaHaus-Grundstueck 1.3.7"
                },
                slot.key
            );
            e.validate().map_err(|e| e.to_string())?;
            cfg.environment.insert(slot.key.clone(), e);
        }
        cfg.notes="Synthetische Prüfung · Grundstück und Armaturen aus dem Fachbeispiel, Faktoren je Produktrevision angenommen, keine EPD.".into();
        let full = kh::plan(t, p, c, &cfg).map_err(|e| format!("{e:#}"))?;
        if full.products.len() != 24
            || full
                .products
                .iter()
                .any(|slot| !slot.filled(&full.fields) || !cfg.environment.contains_key(&slot.key))
        {
            return Err("Produktrevisionen nicht vollständig".into());
        }
        s.project.cases[i].kh_static = Some(cfg);
    }
    Ok(())
}
pub(super) fn pruefen(r: &kh::ResultSet, nature: bool) -> R<()> {
    if nature {
        let w = r.review.water.as_ref().ok_or("Wasserprüfung fehlt")?;
        if !w.verified() || w.confirmed || w.rounded_limit() || !r.errors.is_empty() {
            return Err("Wasser und Nature · Prüfdaten".into());
        }
    }
    for id in OFFEN {
        if nature {
            if id == "water_gain" {
                let Some(Input::Text(v)) = r.values.get(id) else {
                    return Err("Textwert G83 fehlt".into());
                };
                if v.trim().is_empty() || r.errors.contains_key(id) {
                    return Err("WKW-Prüfung offen".into());
                }
                println!("{} · {id} · {v}", r.variant);
                continue;
            }
            let value = r
                .num(id)
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("{id} · {:?}", r.errors.get(id)))?;
            if r.errors.contains_key(id) {
                return Err(format!("{id} · Fehler"));
            }
            println!("{} · {id} · {value}", r.variant);
        } else if !r.errors.contains_key(id) || r.num(id).is_some() {
            return Err(format!("{id} · fehlende Eingaben wurden ersetzt"));
        }
    }
    Ok(())
}
