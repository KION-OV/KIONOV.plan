//! STR-13 · Eingaben je Fach, ihre Bauteile und ihr Prüfwert.
use super::*;
use crate::{
    bilanz::Rolle,
    nachweise::{self, BEREICHE},
};
use serde_json::Value;

/// Modell, Lasten und Lager. Eigener Eintrag ohne Fachseite in `nachweise`.
pub(super) const SYSTEM: usize = 0;

/// Ein Fach mit eigenen Eingaben. Der Prüfwert umfasst alles, was in seine
/// Nachweise eingeht, also auch Modellstand, Lasten und vorgelagerte Fächer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fachstand {
    /// Dauerhafte Kennung, etwa `massivbau`.
    pub kennung: String,
    pub titel: String,
    pub bereiche: Vec<String>,
    pub bauteile: usize,
    pub pruefwert: String,
    /// Gründe, die einer Freigabe entgegenstehen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offen: Vec<String>,
}

fn json(v: &impl Serialize) -> Value {
    serde_json::to_value(v).unwrap_or_default()
}
/// Eingaben je Fachseite. Die Zerlegung ist absichtlich vollständig: Ein
/// neues Feld im Stand muss hier einem Fach zugeordnet werden.
pub(super) fn eingaben(s: &Stand) -> BTreeMap<usize, Value> {
    #[rustfmt::skip]
    let Stand {
        bewehrung, holzwerk, felder, sohllinien, pruefplan, stuetzen, ruecklaeufe, stahlbau,
        holzbau, erdbeben, bebenraum, knicklast, gruendung, baugrund, pfahlgruppe,
        stahlermuedung, aluminium, stahlanschluss, holzbrand, verbund, mauerwerk, stahlbrand,
        holzanschluss, betonbrand, betontraeger, kaltprofil, betonwand, stabwerk, vorspannung,
        stuetzenfuss, blech, holzdetails, holzdecke, holztafel, brettsperrholz, system,
        // Über den Prüfwert des Gesamtsystems in jedem Fach enthalten.
        gebaeude: _, auftrag: _, aus_plan_lauf: _,
        // Annahmen, Archiv, Ansichten, Vergleichswerte und Texte ohne Einfluss auf Nachweise.
        bemessung: _,
        facharchiv: _, raumansichten: _, ansichtsplaene: _, referenzen: _, vorfassungen: _,
        fach: _, gespraech: _, notiz: _, markierung: _, vorschlag: _,
    } = s;
    BTreeMap::from([
        (5, json(&(stuetzen, ruecklaeufe))),
        (6, json(stahlbau)),
        (7, json(holzbau)),
        (8, json(&(erdbeben, bebenraum))),
        (9, json(gruendung)),
        (10, json(betonbrand)),
        (11, json(holzanschluss)),
        (12, json(stahlbrand)),
        (13, json(mauerwerk)),
        (14, json(verbund)),
        (15, json(holzbrand)),
        (16, json(stahlanschluss)),
        (17, json(aluminium)),
        (18, json(knicklast)),
        (19, json(betonwand)),
        (20, json(holzdetails)),
        (21, json(stabwerk)),
        (22, json(blech)),
        (23, json(holzdecke)),
        (24, json(baugrund)),
        (25, json(vorspannung)),
        (26, json(stuetzenfuss)),
        (27, json(holztafel)),
        (28, json(pfahlgruppe)),
        (29, json(stahlermuedung)),
        (30, json(kaltprofil)),
        (31, json(&(brettsperrholz, &system.schichtplatten))),
        (32, json(&system.stuetzwand)),
        (33, json(betontraeger)),
        (34, json(bewehrung)),
        (35, json(holzwerk)),
        (38, json(felder)),
        (39, json(pruefplan)),
        (40, json(sohllinien)),
    ])
}
fn sammeln(v: &Value, bekannt: &BTreeSet<&str>, out: &mut BTreeSet<String>) {
    let mut nimm = |s: &str| {
        if bekannt.contains(s) && !out.contains(s) {
            out.insert(s.to_owned());
        }
    };
    match v {
        Value::String(s) => nimm(s),
        Value::Array(a) => a.iter().for_each(|v| sammeln(v, bekannt, out)),
        Value::Object(o) => {
            o.keys().for_each(|k| nimm(k));
            o.values().for_each(|v| sammeln(v, bekannt, out));
        }
        _ => {}
    }
}
/// Alle bekannten Bauteilkennungen, die in den Eingaben vorkommen.
pub(super) fn kennungen(
    daten: &impl Serialize,
    bekannt: &BTreeSet<&str>,
    out: &mut BTreeSet<String>,
) {
    sammeln(&json(daten), bekannt, out);
}

pub(super) struct Eintrag {
    pub id: usize,
    pub gruppe: &'static str,
    pub name: &'static str,
    pub bauteile: BTreeSet<String>,
}
/// Fächer mit Eingaben und ihre Bauteile. Das System steht voran.
pub(super) fn aktive(s: &Stand, eingaben: &BTreeMap<usize, Value>) -> Vec<Eintrag> {
    let bekannt: BTreeSet<&str> = s
        .system
        .teile
        .iter()
        .map(|t| t.id.as_str())
        .chain(s.vorfassungen.iter().map(|v| v.koerper.id.as_str()))
        .collect();
    let tragend: BTreeSet<String> = s
        .system
        .teile
        .iter()
        .filter(|t| t.rolle == Rolle::Tragend)
        .map(|t| t.id.clone())
        .chain(s.system.lasten.iter().map(|l| l.id.clone()))
        .collect();
    let mut out = Vec::new();
    if !tragend.is_empty() {
        out.push(Eintrag {
            id: SYSTEM,
            gruppe: BEREICHE[0].0,
            name: "Modell, Lasten und Lager",
            bauteile: tragend,
        });
    }
    for b in nachweise::liste(s).into_iter().filter(|b| b.aktiv) {
        let mut bauteile = BTreeSet::new();
        if let Some(v) = eingaben.get(&b.id) {
            sammeln(v, &bekannt, &mut bauteile);
        }
        if b.id == 30 {
            // Profile stehen am Bauteil und gelten auch ohne eigene Vorgabe.
            let profile = s.system.teile.iter().filter(|t| t.kaltprofil.is_some());
            bauteile.extend(profile.map(|t| t.id.clone()));
        }
        out.push(Eintrag {
            id: b.id,
            gruppe: b.gruppe,
            name: b.name,
            bauteile,
        });
    }
    out
}
/// Vorgelagerte Fächer, deren Eingaben in die Nachweise eingehen.
fn vorher(gruppe: &str) -> &'static [&'static str] {
    match gruppe {
        "Bewehrung" => &["Massivbau", "Geotechnik"],
        // Ausklinkungen, Decken und Blechträger lesen die Stabnachweise der
        // eigenen Gruppe. Setzungen lesen die Gründung, ebenfalls dort.
        _ => &[],
    }
}
pub(super) fn staende(s: &Stand, p: &Plan) -> Vec<Fachstand> {
    let daten = eingaben(s);
    let aktiv = aktive(s, &daten);
    let run = s.system.stand(p);
    let vorhanden: BTreeSet<&str> = p.teile.iter().map(|t| t.token.as_str()).collect();
    let entfallen: BTreeSet<&str> = s
        .vorfassungen
        .iter()
        .filter(|v| v.entfallen && !vorhanden.contains(v.koerper.id.as_str()))
        .map(|v| v.koerper.id.as_str())
        .collect();
    let mut out = Vec::new();
    for (titel, _, kennung, _) in BEREICHE {
        let bereiche: Vec<_> = aktiv.iter().filter(|e| e.gruppe == *titel).collect();
        if bereiche.is_empty() {
            continue;
        }
        let teil: Vec<_> = daten
            .iter()
            .filter(|(id, _)| {
                let g = nachweise::gruppe(**id);
                g == *titel || vorher(titel).contains(&g)
            })
            .collect();
        let bauteile: BTreeSet<&str> = bereiche
            .iter()
            .flat_map(|e| e.bauteile.iter().map(String::as_str))
            .collect();
        let mut offen = Vec::new();
        if s.system.bestaetigt != run {
            offen.push("Das Gesamtsystem ist für diesen Stand nicht bestätigt.".to_owned());
        }
        let fehlt: Vec<_> = bauteile.intersection(&entfallen).copied().collect();
        if !fehlt.is_empty() {
            offen.push(format!(
                "{} Bauteile mit Eingaben fehlen im Modell · {}",
                fehlt.len(),
                kurz(&fehlt)
            ));
        }
        if bereiche.iter().any(|e| e.id == crate::module::WERK) {
            let k = s.holzwerk.as_ref().map(|h| h.konflikte(&s.system));
            offen.extend(k.into_iter().flatten().take(20));
        }
        if bereiche.iter().any(|e| e.id == crate::module::BEWEHRUNG) {
            if let Some(b) = &s.bewehrung {
                for z in bewehrung::Bereich::ALLE {
                    if !b.passt_zu(s, p, z) {
                        offen.push(format!(
                            "Bewehrung · {} gehört zu einem anderen Rechenstand.",
                            z.titel()
                        ));
                    }
                }
            }
        }
        out.push(Fachstand {
            kennung: (*kennung).into(),
            titel: (*titel).into(),
            bereiche: bereiche.iter().map(|e| e.name.to_owned()).collect(),
            bauteile: bauteile.len(),
            pruefwert: hash(&("fachstand-1", kennung, &run, &s.gebaeude, &s.auftrag, teil)),
            offen,
        });
    }
    out
}
pub(super) fn kurz(ids: &[&str]) -> String {
    let mut t = ids.iter().take(8).copied().collect::<Vec<_>>().join(", ");
    if ids.len() > 8 {
        t.push_str(&format!(" und {} weitere", ids.len() - 8));
    }
    t
}
