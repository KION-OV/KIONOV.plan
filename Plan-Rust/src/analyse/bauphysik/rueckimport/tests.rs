//! Use only locally authorised workbooks. A genuine import can contain losses.
use super::*;

fn pfad(name: &str) -> R<PathBuf> {
    let path = std::env::var_os(name)
        .map(PathBuf::from)
        .ok_or_else(|| format!("{name} fehlt"))?;
    if !path.is_absolute() || path.is_symlink() || path.to_string_lossy().starts_with(r"\\") {
        return Err(format!("{name} · Lokalen Pfad prüfen"));
    }
    Ok(path)
}

#[test]
#[ignore = "Lokale Vorlage, Original, XLSX, unveränderte Rückgabe und Vergleichsbericht erforderlich"]
fn belegter_ruecklauf_137() -> R<()> {
    let vorlage = pfad("KIONOV_KH_TEMPLATE")?;
    let original = pfad("KIONOV_KH_ORIGINAL")?;
    let export = pfad("KIONOV_KH_EXPORT")?;
    let rueckgabe = pfad("KIONOV_KH_RUECKGABE")?;
    let referenz = pfad("KIONOV_KH_VERGLEICH")?;
    let root = pfad("KIONOV_BP_HOME")?;
    let bytes = bp::store::read(&referenz, 32).map_err(|e| e.to_string())?;
    let alt: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let sprache = match std::env::var("KIONOV_KH_SPRACHE").as_deref() {
        Ok("it") => Lang::It,
        Ok("de") | Err(_) => Lang::De,
        _ => return Err("KIONOV_KH_SPRACHE · de oder it".into()),
    };
    let pruefsummen = || -> R<()> {
        for (p, ext, erwartet) in [
            (&vorlage, "xlsm", &alt["template_sha256"]),
            (&original, "xlsm", &alt["roundtrip"]["original_sha256"]),
            (&export, "xlsx", &alt["export_sha256"]),
            (&rueckgabe, "xlsm", &alt["import_sha256"]),
        ] {
            let hash = lokal(sprache, p, ext)?;
            if erwartet.as_str() != Some(hash.as_str()) {
                return Err("Prüfsumme weicht vom früheren Bericht ab".into());
            }
        }
        Ok(())
    };
    pruefsummen()?;
    let t = kh::Template::load(Some(&vorlage)).map_err(|e| format!("{e:#}"))?;
    // The independent XML checker uses fixed A/B names inside a fresh directory.
    let kennung = match alt["project"]
        .as_str()
        .and_then(|v| v.split_whitespace().last())
    {
        Some("A") => "Rueckimport-A",
        Some("B") => "Rueckimport-B",
        _ => "Rueckimport",
    };
    let ziel = root.join(kennung);
    let dateien = [
        Some(original.clone()),
        Some(export.clone()),
        Some(rueckgabe.clone()),
    ];
    let (r, ordner) = pruefen(&t, &vorlage, &dateien, sprache, Some(ziel.clone()))?;
    pruefsummen()?;
    if ordner.as_ref() != Some(&ziel) || r.rows.is_empty() || r.roundtrip.is_none() {
        return Err("Vergleich der Eingaben fehlt".into());
    }
    let gespeichert =
        bp::store::read(&ziel.join("Importvergleich.json"), 32).map_err(|e| e.to_string())?;
    let neu: serde_json::Value = serde_json::from_slice(&gespeichert).map_err(|e| e.to_string())?;
    if neu["rows"].as_array().map(Vec::len) != Some(r.rows.len())
        || neu["equal"].as_u64() != Some(r.equal as u64)
        || neu["differences"].as_u64() != Some(r.differences as u64)
    {
        return Err("Vergleich nach dem Speichern unvollständig".into());
    }
    for key in [
        "/layout",
        "/template_sha256",
        "/export_sha256",
        "/import_sha256",
        "/roundtrip/original_sha256",
        "/roundtrip/changed",
        "/roundtrip/cells/received/total/changed",
        "/roundtrip/cells/import_cache/total/changed",
    ] {
        let vorher = alt
            .pointer(key)
            .filter(|v| !v.is_null())
            .ok_or_else(|| format!("Referenz fehlt · {key}"))?;
        if neu.pointer(key) != Some(vorher) {
            return Err(format!(
                "Vergleich mit Referenz · {key} · vorher {vorher} · jetzt {:?}",
                neu.pointer(key)
            ));
        }
    }
    for name in [
        "Importvergleich.csv",
        "Eingabekontrolle.csv",
        "Importpruefung.pdf",
    ] {
        let daten = bp::store::read(&ziel.join(name), 32).map_err(|e| e.to_string())?;
        if daten.is_empty() || (name.ends_with(".pdf") && !daten.starts_with(b"%PDF-")) {
            return Err(format!("Datei prüfen · {name}"));
        }
    }
    println!(
        "{} Zeilen · {} gleich · {} direkte Abweichungen · {} geänderte Eingaben · {} geänderte Formelwerte",
        r.rows.len(), r.equal, r.differences, neu["roundtrip"]["changed"],
        neu["roundtrip"]["cells"]["received"]["total"]["changed"]
    );
    println!("Vorlage und alle drei Dateien unverändert · Bericht nachgelesen");
    Ok(())
}
