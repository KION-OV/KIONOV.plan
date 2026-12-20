//! Die Nummern beziehen sich auf die mit der Serie gesicherten Spuren.
//! Bildpunkte mit möglichem Sprung oder nur zwei Sichten bleiben gesperrt.
use super::*;
use crate::{
    detail::Book,
    uebergaenge::{Binding, InputSet, Points},
};
pub(crate) fn attachments(book: &Book, out: &mut Vec<InputSet>) -> Result<()> {
    for (i, s) in book.images.0.iter().enumerate() {
        let Some(r) = &s.depth else { continue };
        let flags = r.model.visibility();
        let scale = r.metric(&flags)?.scale;
        let state =
            depot::digest(&serde_json::to_vec(&(&r.model, scale)).map_err(|e| e.to_string())?);
        let mut points = std::collections::BTreeMap::new();
        for (k, (track, vis)) in r.model.points.iter().zip(&flags).enumerate() {
            if vis.good() {
                points.insert((k + 1) as u32, track.xyz.map(|v| v * scale.unwrap_or(1.)));
            }
        }
        let unit = if scale.is_some() {
            "metrisch"
        } else {
            "relativ"
        };
        out.push(InputSet {
            binding: Binding::Photo {
                id: r.source.clone(),
                state,
            },
            title: format!("Bildfolge {} · {unit} · {} Punkte", i + 1, points.len()),
            relative: scale.is_none(),
            points: Points::Photo(Arc::new(points)),
        })
    }
    Ok(())
}
/// Für den lokalen Bericht alle Medien erneut gegen die Originale prüfen.
/// Die gesicherte Flächenkarte hat keinen Einfluss auf die Einpassung.
pub(crate) fn points_for_join(
    project: &std::path::Path,
    book: &Book,
    key: &str,
    pr: &Progress,
) -> Result<Vec<(usize, [f64; 3], [u8; 3])>> {
    let series = book
        .images
        .0
        .iter()
        .find(|s| s.depth.as_ref().is_some_and(|r| r.source == key))
        .ok_or("Die Bildfolge fehlt.")?;
    let b = Batch::reopen(project, &book.media, series, pr)?;
    let r = b.choice.depth.as_ref().ok_or("Die Kamerabahn fehlt.")?;
    let Some(record) = r.surface.as_ref().filter(|v| v.interior > 0) else {
        return Ok(vec![]);
    };
    let d = b.surface(record.settings(), true, None, pr)?;
    if d.record != *record {
        return Err("Die Flächenkarte stimmt nicht mehr mit den Aufnahmen überein.".into());
    }
    let scale = r.metric(&r.model.visibility())?.scale.unwrap_or(1.);
    let mut xyz = vec![];
    for (i, &inside) in d.interior.iter().enumerate() {
        if inside {
            let point = d.map.xyz(i).ok_or("Die Tiefe fehlt.")?;
            xyz.push((i + 1, point.map(|v| v * scale), d.sample(&b, i)));
        }
    }
    Ok(xyz)
}
