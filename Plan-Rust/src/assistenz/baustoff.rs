//! Explizite Materialaufträge müssen auch im lokalen Entwurf erkennbar sein.
//! Wörter für Tragschicht und Dämmstoff sind getrennte Angaben.
use super::*;
use material::System;

#[derive(Default, Debug)]
struct Goal {
    systems: Vec<System>,
    insulation: Vec<bool>,
    forbidden: bool,
    certain: bool,
    keep: bool,
}
fn parse_goal(d: &Draft) -> Goal {
    let text = d.request.to_lowercase();
    let request = text
        .replace("ohne den putz zu ändern", "")
        .replace("sonst nichts ändern", "")
        .replace("ohne sonstige änderungen", "");
    let words = request
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    let has = |terms: &[&str]| terms.iter().any(|key| words.contains(key));
    let mut systems = vec![];
    for (m, known) in [
        (System::Masonry, has(&["mauerwerk", "muratura", "masonry"])),
        (
            System::Reinforced,
            has(&["stahlbeton", "betonarmato"])
                || request.contains("cemento armato")
                || request.contains("calcestruzzo armato")
                || request.contains("reinforced concrete"),
        ),
        (
            System::Clt,
            has(&["brettsperrholz", "kreuzlagenholz", "clt", "xlam", "bsp"])
                || request.contains("legno a strati incrociati")
                || request.contains("cross-laminated timber"),
        ),
        (
            System::SteelFrame,
            has(&[
                "stahlständer",
                "stahlstaender",
                "stahlständerwand",
                "metallständer",
            ]) || request.contains("steel stud")
                || request.contains("montanti in acciaio"),
        ),
        (
            System::TimberComposite,
            has(&["holzbetonverbund", "hbv"])
                || request.contains("holz-beton-verbund")
                || request.contains("legno-calcestruzzo")
                || request.contains("timber-concrete"),
        ),
    ] {
        if known {
            systems.push(m)
        }
    }
    let mut insulation = vec![];
    if has(&[
        "holzfaser",
        "holzfaserdämmung",
        "holzfaserdammung",
        "holzfaserplatten",
        "holzfaserdämmstoff",
    ]) || request.contains("fibra di legno")
        || request.contains("wood fibre")
        || request.contains("wood fiber")
    {
        insulation.push(true)
    }
    if has(&["mineralwolle", "mineralwolldämmung"])
        || request.contains("lana minerale")
        || request.contains("mineral wool")
    {
        insulation.push(false)
    }
    let forbidden = has(&[
        "kein",
        "keine",
        "keinen",
        "keinem",
        "keiner",
        "keines",
        "ohne",
        "nicht",
        "non",
        "senza",
        "no",
        "without",
        "not",
        "vermeide",
        "verzichte",
    ]);
    let certain = has(&[
        "verwende",
        "wähle",
        "waehle",
        "ersetze",
        "nutze",
        "nimm",
        "setze",
        "ändere",
        "aendere",
        "wechsle",
        "plane",
        "umstellen",
        "ersetzen",
        "verwenden",
        "einsetzen",
        "mit",
        "usa",
        "scegli",
        "modifica",
        "sostituisci",
        "imposta",
        "use",
        "set",
        "replace",
        "choose",
        "change",
    ]) && !has(&[
        "wahlweise",
        "oder",
        "alternativ",
        "eventuell",
        "falls",
        "wenn",
        "oppure",
        "or",
        "if",
    ]) && !request.contains('?');
    let keep = [
        "baustoffe beibehalten",
        "materialien beibehalten",
        "material unverändert",
        "baustoffe unverändert",
        "material nicht ändern",
        "material beibehalten",
        "materialien unverändert",
        "materiali invariati",
        "keep materials",
    ]
    .iter()
    .any(|v| request.contains(v));
    Goal {
        systems,
        insulation,
        forbidden,
        certain,
        keep,
    }
}
pub(super) fn check(d: &Draft, proposed: &Spec) -> Result<(), String> {
    let target = parse_goal(d);
    let primary = proposed.material() != d.spec.material();
    let secondary = proposed.wood != d.spec.wood;
    if target.keep && (primary || secondary) {
        return Err("Material und Dämmstoff des Bestands unverändert lassen.".into());
    }
    if target.forbidden {
        if (primary && target.systems.contains(&proposed.material()))
            || (secondary && target.insulation.contains(&proposed.wood))
        {
            return Err("Verneinung im Baustoffauftrag. Material und Dämmstoff einzeln angeben und gesondert prüfen.".into());
        }
        return Ok(());
    }
    if target.certain {
        if let [v] = target.systems.as_slice() {
            if *v != proposed.material() {
                return Err(format!(
                    "Tragschicht {} fehlt. In set den Schlüssel material mit dem Wert {} angeben.",
                    v.name(),
                    v.code()
                ));
            }
        }
        if let [v] = target.insulation.as_slice() {
            if *v != proposed.wood {
                return Err(format!("Dämmstoff {} fehlt. In set den Schlüssel wood mit dem booleschen Wert {} angeben.",if *v{"Holzfaser"}else{"Mineralwolle"},v));
            }
        }
    }
    Ok(())
}
pub(super) fn taxonomy() -> Value {
    json!({"material":{"art":"Tragschicht","werte":System::ALL.map(|s|(s.code(),s.name()))},
        "wood":{"art":"Dämmstoff unabhängig von der Tragschicht","werte":[[true,"Holzfaser"],[false,"Mineralwolle"]]},
        "core":"Dicke der Tragschicht in mm","insulation":"Dicke des Dämmstoffs in mm","outside":"Außenputz in mm","inside":"Innenputz in mm"})
}
#[cfg(test)]
mod tests {
    use super::*;
    fn draft(text: &str) -> Draft {
        let d = crate::beispiel::haus();
        let mut b = Draft::new(&Book::default(), Basis::read(&d, 1).unwrap());
        b.request = text.into();
        b
    }
    #[test]
    fn getrennte_baustoffe_und_schichtstaerken() {
        for txt in [
            "Wähle Brettsperrholz mit Holzfaser.",
            "Usa CLT e fibra di legno.",
            "Use CLT and wood fibre.",
        ] {
            let d = draft(txt);
            let mut s = d.spec.clone();
            s.assign_material(System::Clt);
            s.insulation = 195.;
            assert!(check(&d, &s).is_err());
            s.wood = true;
            check(&d, &s).unwrap();
            s.assign_material(System::SteelFrame);
            assert!(check(&d, &s).is_err());
        }
    }
    #[test]
    fn ausschluss_wird_nie_zu_einem_zielwert() {
        for text in [
            "Verwende keine Holzfaser.",
            "Material beibehalten",
            "Stahlbeton ohne Holzfaser",
        ] {
            let d = draft(text);
            let mut s = d.spec.clone();
            s.wood = true;
            assert!(check(&d, &s).is_err());
            check(&d, &d.spec).unwrap();
        }
        let d = draft("Welcher der beiden Baustoffe wäre geeignet, Mauerwerk oder CLT?");
        check(&d, &d.spec).unwrap();
    }
}
