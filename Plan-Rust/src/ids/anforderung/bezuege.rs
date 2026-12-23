//! Klassifikation, Material und `partOf` aus der IDS-Datei.
use super::{als_name, fremde_angaben, fremde_teile, klasse, text_vorgabe, Forderung};
use crate::ids::{kurz, leser::Knoten, modell::Weg};

/// `uri` dient in IDS 1.0 nur als Hinweis und wird nicht geprüft.
fn angaben(regel: bool) -> &'static [&'static str] {
    if regel {
        &["uri", "cardinality", "instructions"]
    } else {
        &[]
    }
}
pub(super) fn material(k: &Knoten, regel: bool) -> Result<Forderung, String> {
    fremde_angaben(k, angaben(regel))?;
    fremde_teile(k, &["value"])?;
    Ok(Forderung::Material {
        wert: k.einziges("value")?.map(text_vorgabe).transpose()?,
    })
}
pub(super) fn einordnung(k: &Knoten, regel: bool) -> Result<Forderung, String> {
    fremde_angaben(k, angaben(regel))?;
    fremde_teile(k, &["system", "value"])?;
    Ok(Forderung::Einordnung {
        system: als_name(k, "system")?,
        wert: k.einziges("value")?.map(text_vorgabe).transpose()?,
    })
}
pub(super) fn teil_von(k: &Knoten, regel: bool) -> Result<Forderung, String> {
    let bekannt: &[&str] = if regel {
        &["relation", "cardinality", "instructions"]
    } else {
        &["relation"]
    };
    fremde_angaben(k, bekannt)?;
    fremde_teile(k, &["entity"])?;
    let weg = match k.attribut("relation") {
        None => None,
        Some(s) => Some(Weg::lesen(s).ok_or_else(|| {
            format!("Die Beziehung {} ist in IDS 1.0 nicht vorgesehen.", kurz(s))
        })?),
    };
    let ganzes = k.einziges("entity")?.ok_or("Die Angabe entity fehlt.")?;
    match klasse(ganzes, false)? {
        Forderung::Klasse { name, typ } => Ok(Forderung::TeilVon {
            klasse: name,
            typ,
            weg,
        }),
        _ => Err("Die Klasse des Ganzen ist nicht lesbar.".into()),
    }
}
