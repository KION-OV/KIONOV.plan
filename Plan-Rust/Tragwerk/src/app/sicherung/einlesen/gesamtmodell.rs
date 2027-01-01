//! Übergabe des gerechneten Mischmodells in den Facharbeitsplatz.
//! Das System durchläuft dieselbe Sicherung wie eine Eingabe in STR-13.
use super::*;

/// Nur eine Vorschau. Die Anwendung prüft vor dem Einsetzen erneut, ob
/// Ausgangslauf, Projekt und bisheriger Fachstand noch zur Vorschau gehören.
pub fn aus_gesamtmodell(
    p: &Plan,
    mut system: System,
    stand: &str,
    lauf: Planlauf,
    vorhanden: Option<&[u8]>,
    mut hinweise: Vec<String>,
) -> R<Import> {
    if !p.aus_plan()
        || p.bild.is_none()
        || [&lauf.id, &lauf.eingaben]
            .iter()
            .any(|key| key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()))
        || system.teile.is_empty()
        || system.bestaetigt != stand
        || system.stand(p) != stand
    {
        return Err("Der Rechenlauf passt nicht zum übergebenen Gesamtmodell.".into());
    }
    // Der Probelauf setzt diese beiden Felder intern für den Löser.
    // Über die Bestätigung im Arbeitsplatz entscheidet nur die Person dort.
    system.bestaetigt.clear();
    system.pruefer.clear();
    let (alt, vorher, mut nachher, ersetzt) = match vorhanden {
        None => {
            let leer = Stand::neu(p);
            (p.clone(), leer.clone(), leer, vec![])
        }
        Some(daten) => {
            let (alt, vorher) = lesen(daten)?;
            zugehoerig(&alt, p)?;
            if vorher.aus_plan_lauf.as_ref() == Some(&lauf) {
                return Err("Dieser Lauf ist bereits die Grundlage im Tragwerk. Die dortigen Eingaben bleiben erhalten.".into());
            }
            let (neu, abgleich) = fortschreiben(&alt, &vorher, &mut p.clone())?;
            if !abgleich.modell_gleich {
                hinweise.extend(abgleich.hinweise);
            }
            // Ein eigener Stab oder eine manuell eingefügte Schale darf
            // nie beim Tausch der Systemgrundlage unbemerkt verschwinden.
            if let Some(t) =
                vorher.system.teile.iter().find(|t| {
                    alt.index(&t.id).is_none() && !system.teile.iter().any(|k| k.id == t.id)
                })
            {
                return Err(format!("{} ist nur im Tragwerk vorhanden. Zuerst dieses Bauteil im PLAN-Modell zuordnen. Der Fachstand bleibt erhalten.", t.id));
            }
            let ersetzt = vec![format!(
                "Gesamtsystem mit {} Teilen, {} Lasten und {} Lagern einschließlich eigener Systemeingaben",
                vorher.system.teile.len(), vorher.system.lasten.len(), vorher.system.lager.len()
            )];
            (alt, vorher, neu, ersetzt)
        }
    };
    nachher.system = system;
    nachher.aus_plan_lauf = Some(lauf);
    // Die Fachakten bleiben im Stand. Ihre bisherige Zuordnung hängt an
    // der alten Laufkennung und wird erst nach neuer Prüfung wieder benutzt.
    let abgleich = bericht(
        &alt,
        &vorher,
        p,
        &nachher,
        false,
        [alt.bezug.revision.clone(), p.bezug.revision.clone()],
        hinweise,
    );
    let daten = schreiben(p, &nachher)?;
    let (kontrolle, gelesen) = lesen(&daten)?;
    if gelesen != nachher
        || Umfang::aus(&gelesen, &kontrolle).wert(&kontrolle) != Umfang::aus(&nachher, p).wert(p)
    {
        return Err(
            "Der Tragwerksstand ist nach dem Einlesen nicht identisch. Bitte die Übergabe prüfen."
                .into(),
        );
    }
    Ok(Import {
        art: "Gesamtmodell",
        revision: p.bezug.revision.clone(),
        ersetzt,
        abgleich,
        daten,
    })
}
