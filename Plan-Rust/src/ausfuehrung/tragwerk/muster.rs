//! Synthetische Prüfstände für Tests und Prüfbilder. Bewehrung und Beiwerte
//! sind frei gewählt und gelten für kein Bauwerk. Die Sollwerte stehen in
//! `Test/PLN-06/Handrechnung.md`.
use crate::{
    app::Plan,
    kern::Pt,
    platte::balken::Balkenlage,
    stuetze::{typ, Stuetze, Traeger},
};
use eframe::egui::Context;
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;

/// Decke 5,00 × 4,00 × 0,20 m mit Ø 10 unten und Ø 8 oben.
const PRUEFFELD: &str = r#"{
  "id": "", "land": "DE", "region": "", "grundlage": "Synthetische Prüfannahme",
  "dicke_mm": 200.0, "nullpunkt_m": [0.0, 0.0, 0.0],
  "achsen": [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
  "ringe_mm": [[[0.0, 0.0], [5000.0, 0.0], [5000.0, 4000.0], [0.0, 4000.0]]],
  "netz": [], "lasten": [], "winkel_grad": 0.0, "herkunft": null,
  "quelle": "Synthetische Prüfannahme", "stahl": "B500 Test", "dichte": 7850.0,
  "betrachter": "", "bestaetigt": "",
  "eingabe": {
    "wand": false, "rand_mm": 35.0, "stab_mm": [10.0, 10.0, 8.0, 8.0],
    "teilung_mm": [150.0, 150.0, 200.0, 200.0], "deckung_mm": [30.0, 30.0], "aussen_y": [false, false],
    "land": "DE", "region": "", "norm": "Synthetische Prüfannahme", "quelle": "Synthetische Prüfannahme",
    "nachweis": "Synthetische Prüfannahme", "synthetisch": true,
    "regeln": {
      "gamma_c": 1.5, "gamma_s": 1.15, "alpha_cc": 1.0, "nu_strut": 0.5, "crdc": 0.1, "schub_k1": 0.1,
      "v_600": 0.03, "v_800": 0.03, "c_char": 0.6, "c_qp": 0.5, "s_char": 0.8, "kt": 0.4, "riss_k3": 3.0,
      "riss_k14": 0.4, "licht_k1": 1.0, "licht_k2": 5.0, "max_bewehrung": 0.04, "platte_min": 0.001,
      "platte_fct": 0.2, "platte_quer": 0.2, "platte_s": 250.0, "platte_sh": 2.0, "wand_v": 0.002,
      "wand_v_n": 0.0, "wand_h": 0.001, "wand_h_v": 0.2, "wand_h_phi": 0.2, "wand_s_v": 300.0,
      "wand_ks_v": 3.0, "wand_s_h": 300.0, "wand_ks_h": 0.0
    },
    "fck": 30.0, "fctm": 2.9, "fct_eff": 2.9, "ecm": 33000.0, "fyk": 500.0, "eps_ud": 25.0,
    "korndurchmesser": 16.0, "c_soll": 30.0, "exposition": "XC1", "w_max": 0.3, "phi_eff": 1.5,
    "selten_riss": false, "haeufig_riss": false, "schlank": false, "durchlaufend": false,
    "mindestdicke": 120.0, "zusatzprofil": [0.0, 0.0, 0.0, 0.0], "zwang": "Synthetische Prüfannahme",
    "verankerung": "Synthetische Prüfannahme", "stand": ""
  }
}"#;

/// Sichert einen Tragwerksstand mit der Prüfdecke für das Bauteil `bauteil`.
/// `ecke` ist ihr Nullpunkt in der Mittelebene im Modell.
/// Ohne `bestaetigt` fehlt die Bestätigung des Gesamtsystems.
pub(crate) fn decke_bewehren(p: &mut Plan, bauteil: &str, ecke: [f64; 3], bestaetigt: bool) -> Result<(), String> {
    let bild = crate::modellkern::tragwerksabbild(&p.doc, &p.book)?;
    let a = ::tragwerk::Arbeitsplatz::neu(&Context::default(), &bild, &AtomicBool::new(false))?;
    let mut v: Value = serde_json::from_slice(&a.stand()?).map_err(|e| e.to_string())?;
    let mut feld: Value = serde_json::from_str(PRUEFFELD).map_err(|e| e.to_string())?;
    feld["id"] = json!(bauteil);
    feld["nullpunkt_m"] = json!(ecke);
    v["entwurf"]["bewehrung"] = json!({
        "quelle": v["quelle"],
        "daten": {
            "flaechen": [feld], "blatt": {}, "fach": { "feld": null }, "notiz": "",
            "markierung": null, "vorschlag": null
        }
    });
    v["entwurf"]["system"]["pruefer"] = json!("Mara Beispiel");
    let daten = |v: &Value| serde_json::to_vec(v).map_err(|e| e.to_string());
    if bestaetigt {
        let lauf = ::tragwerk::sicherung::auskunft(&daten(&v)?)?.lauf;
        v["entwurf"]["system"]["bestaetigt"] = json!(lauf);
    }
    p.tragwerksstand_sichern(daten(&v)?).map(|_| ())
}

/// Träger eines Typs aus der Typliste unter der Decke des Geschosses.
pub(crate) fn traeger(p: &mut Plan, id: u32, art: &str, ebene: usize, a: Pt, b: Pt) {
    let t = typ(art).expect("Trägertyp");
    let neu = Traeger {
        id,
        ebene,
        a,
        b,
        querschnitt: t.querschnitt.clone(),
        unter_decke: 0.,
        stoff: t.stoff.into(),
        typ: t.id.into(),
        von: None,
        bis: None,
    };
    p.book.tragwerk.traeger.insert(id, neu);
}
pub(crate) fn stuetze(p: &mut Plan, id: u32, art: &str, ebene: usize, fuss: Pt) {
    let t = typ(art).expect("Stützentyp");
    let neu = Stuetze {
        id,
        ebene,
        fuss,
        querschnitt: t.querschnitt.clone(),
        drehung: 0.,
        unten: crate::stuetze::Kante::GESCHOSS,
        oben: crate::stuetze::Kante::DECKE,
        stoff: t.stoff.into(),
        typ: t.id.into(),
    };
    p.book.tragwerk.stuetzen.insert(id, neu);
}
/// Macht die Platte über dem Geschoss zur Holzbalkendecke mit den üblichen
/// Maßen, Balken längs x. Mit `rand` bekommt sie auch einen neuen Umriss.
pub(crate) fn balkendecke(p: &mut Plan, ebene: usize, rand: Option<Vec<Pt>>) {
    let h = p.book.house.as_mut().expect("Geschosse");
    let platte = match h.levels.get_mut(ebene + 1) {
        Some(l) => &mut l.plate,
        None => &mut h.roof,
    };
    let lage = Balkenlage::default();
    platte.slab = lage.dicke();
    platte.holz = Some(lage);
    if let Some(r) = rand {
        platte.outline = r;
    }
}
