//! Isolated July case for the actual PLAN window. The two calculations
//! use the same weather, building, room, set points and radiation. Only the
//! shading fraction of the room at F13 changes.
use super::*;

pub(super) fn vorbereiten(d: &mut Daten, a: &mut Arbeitsplatz) -> R<()> {
    if !d.energie_offen.is_empty() {
        return Err(d.energie_offen.join(" · "));
    }
    let mut wetter = String::from(
        "time_utc,temperature_c,rh_pct,rain_mm,wind_ms,wind_from_deg,ghi_wm2,dni_wm2,dhi_wm2\n",
    );
    // All radiation is diffuse in this synthetic input. UTC end stamps.
    for h in 1..=24 {
        let v = ((h as f64 - 6.5) * std::f64::consts::PI / 12.)
            .sin()
            .max(0.);
        let strahlung = 350. * v;
        let t = 29. + 6. * v;
        let zeit = if h == 24 {
            "2026-07-11T00:00:00Z".into()
        } else {
            format!("2026-07-10T{h:02}:00:00Z")
        };
        wetter.push_str(&format!(
            "{zeit},{t:.4},50,0,1,180,{strahlung:.4},0,{strahlung:.4}\n"
        ));
    }
    let z = d.studie.case().model.opening(13).ok_or("F13 fehlt")?.0.from;
    d.studie.zone = z;
    let p = &mut d.studie.project;
    p.site = bp::model::Site::preset("IT");
    p.site.oriented = true;
    p.weather = bp::weather::Weather::from_csv("Juli · synthetischer Prüftag", wetter.as_bytes())
        .map_err(|e| e.to_string())?;
    p.weather_site = p.weather_key();
    let mut summen = [[0.; 2]; 2];
    let mut solar = Vec::<f64>::new();
    for (i, summen_i) in summen.iter_mut().enumerate() {
        d.studie.selected = i;
        d.stand.quelle[i] = d
            .studie
            .lang
            .t("Synthetischer Julitag", "Giornata sintetica di luglio")
            .into();
        d.stand.ausgabe[i] = "10.07.2026".into();
        let k = &mut d.studie.project.cases[i];
        let id = k.model.zones[z].id.clone();
        let profil = k.per_zone.get_mut(&id).ok_or("Zonenprofil fehlt")?;
        profil.heat = 20.;
        profil.cool = 25.;
        profil.start_t = 25.;
        profil.free_floating = false;
        profil.start_hour = 0;
        profil.end_hour = 24;
        profil.max_cool_w = None;
        profil.shade = i as f64 * 0.5;
        profil.summer_shade = true;
        k.scene.geometric = false;
        let lauf = starten(d, 2, egui::Context::default())?;
        let ausgang = lauf
            .post
            .recv_timeout(Duration::from_secs(90))
            .map_err(|e| e.to_string())??;
        let Ausgang::Rechnung(r) = ausgang else {
            return Err("Raumbilanz fehlt".into());
        };
        let Output::Energy(e) = &r.result else {
            return Err("Stundenwerte fehlen".into());
        };
        let h = e.zones.get(z).ok_or("Raum fehlt")?;
        if h.len() != 24 || !e.solar_available {
            return Err("Stunden oder Strahlung fehlen".into());
        }
        *summen_i = [
            h.iter().map(|q| q.solar).sum(),
            h.iter().map(|q| q.cool).sum(),
        ];
        if i == 0 {
            solar.extend(h.iter().map(|q| q.solar));
        } else if !h
            .iter()
            .zip(&solar)
            .all(|(q, a)| (q.solar - 0.5 * a).abs() < 1e-8)
        {
            return Err("Faktor der Verschattung weicht ab".into());
        }
        println!(
            "R04 · {} · Solar {:.6} kWh · Kühlen {:.6} kWh",
            ["A", "B"][i],
            summen_i[0],
            summen_i[1]
        );
        if !super::super::super::auswertung::eintragen(d, r) {
            return Err("Rechenstand".into());
        }
    }
    if !(summen[0][0] > 0. && summen[0][1] > summen[1][1] && summen[1][1] > 0.) {
        return Err("Kühlenergie im Juli prüfen".into());
    }
    d.studie.selected = 0;
    a.verfahren = 2;
    a.seite = 3;
    Ok(())
}

pub(super) fn aktiv() -> bool {
    std::env::args_os().any(|a| a == "--zeitverlauf")
}
fn kennung() -> egui::Id {
    egui::Id::new("plan-gepruefter-zeitverlauf")
}
pub(super) fn marker(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(kennung(), true));
}
pub(super) fn wechsel(ctx: &egui::Context, i: usize) -> bool {
    let key = kennung().with([0usize, 4, 2][i]);
    let Some(pos) = ctx.data(|d| d.get_temp::<egui::Pos2>(key)) else {
        return false;
    };
    crate::fensterprobe::bedienbild::zeiger(ctx, pos, Some(egui::PointerButton::Primary));
    true
}
pub(super) fn bereit(ctx: &egui::Context, i: usize) -> bool {
    let key = kennung().with("sichtbar");
    ctx.data(|d| d.get_temp::<(usize, usize, usize, bool)>(key))
        == Some(([0usize, 4, 2][i], 1, 24, true))
}
