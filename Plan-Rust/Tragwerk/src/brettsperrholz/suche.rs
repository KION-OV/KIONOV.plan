//! STR-07: Dünnster ausreichender Typ der hinterlegten KLH-Reihe. Die
//! Schichtsteifigkeit wirkt im Tragwerk, deshalb gehört zu jedem Typ ein
//! eigener Kontrolllauf.
use super::*;
use crate::{
    bemessung::holz::{erster, Urteil},
    fem,
};

const HINWEISE: &[&str] = &[
    "Synthetische Eingaben zur Softwareprüfung",
    "AT · Nationale Werte stammen",
    // Entscheidung vom 25.12.2026: Fehlt die Auflagerpressung, warnt der
    // Vorschlag nur. Abhebende Ecken betreffen das Lager, nicht den Typ.
    auflager::OFFEN,
    auflager::ZUG,
];
/// Jeder Versuch kostet eine Gesamtrechnung.
const WEITERE: usize = 2;

pub(crate) struct Loesung {
    /// Vorher und nachher.
    pub aufbau: [String; 2],
    pub dicke_mm: [f64; 2],
    pub urteil: Urteil,
    pub geprueft: usize,
    pub quellen: Vec<String>,
    pub eingabe: Value,
}
impl Eingabe {
    pub(crate) fn hat_brandvergleich(&self, id: &str) -> bool {
        self.platten
            .get(id)
            .and_then(|p| p.zusatz.as_ref())
            .is_some_and(|z| z.brand.is_some())
    }
    /// Bindet eine Arbeitskopie an den Lauf. `false`, wenn die Eingabe dafür
    /// nicht bestätigt war.
    pub(crate) fn zeichnen(&mut self, id: &str, run: &str) -> bool {
        let Some(neu) = self.platten.get(id).map(|p| p.key(id, self, run)) else {
            return true;
        };
        self.platten
            .get_mut(id)
            .is_none_or(|p| std::mem::replace(&mut p.stand, neu.clone()) == neu)
    }
}
fn lesen(p: &Platte, id: &str, v: &Eingabe, s: &System, run: &str, f: (&Netz, &Lauf)) -> R<Urteil> {
    let e = p.berechnen(id, v, s, run, Some(f))?;
    let mut u = Urteil::lesen(&e, HINWEISE)?;
    if u.traegt() && e["numericalCriteriaMet"] != true {
        u.offen.insert(
            "Die Durchbiegung ist nicht in beiden Richtungen auswertbar. Lagerlinien prüfen."
                .into(),
        );
    }
    Ok(u)
}
/// Platte mit neuem Katalogtyp. Winkel, Werk, Belege und eine bewusst
/// geringere Drillsteifigkeit bleiben erhalten.
fn typ(p: &Platte, slug: &str) -> Platte {
    let mut p = p.clone();
    let drill = p.aufbau.drillanteil;
    p.aufbau.typ(slug);
    p.aufbau.drillanteil = drill.min(p.aufbau.drillanteil);
    p
}
fn kandidat(
    p: &Platte,
    id: &str,
    v: &Eingabe,
    s: &System,
    run: &str,
    m: &Netz,
) -> R<(Platte, Urteil)> {
    let (mut p, mut s, mut m) = (p.clone(), s.clone(), m.clone());
    let t = s.teile.iter_mut().find(|t| t.id == id);
    let t = t.ok_or("Schale fehlt im Modell.")?;
    t.b = p.aufbau.hoehe() / 1000.;
    let name = t.material.trim();
    if laminat::TYPEN
        .iter()
        .any(|x| laminat::typname(x.0).eq_ignore_ascii_case(name))
    {
        let (slug, _) = p.aufbau.katalog().ok_or("Aufbau ohne Katalogtyp.")?;
        t.material = laminat::typname(slug);
    }
    p.aufbau.geometrie = p.aufbau.abgleich(t)?.2;
    for (_, dicke, _) in m.schalen.iter_mut().filter(|x| x.2 == id) {
        *dicke = t.b;
    }
    s.schichtplatten.insert(id.into(), p.aufbau.clone());
    einsetzen(&s, &mut m)?;
    p.stand = p.key(id, v, run);
    let l = fem::rechnen(&m, false)?;
    let u = lesen(&p, id, v, &s, run, (&m, &l))?;
    Ok((p, u))
}
pub(crate) fn suchen(
    id: &str,
    v: &Eingabe,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Loesung> {
    let p = v.platten.get(id).ok_or("Bemessungsdaten fehlen.")?;
    let vorhanden = lesen(p, id, v, s, run, (m, l))?;
    let bisher = p.aufbau.katalog().map(|x| x.0);
    let mut reihe = laminat::TYPEN
        .iter()
        .map(|x| (x.0, x.1.iter().map(|&d| u32::from(d)).sum::<u32>()))
        .collect::<Vec<_>>();
    reihe.sort_by_key(|x| x.1);
    if p.zusatz.is_some() {
        reihe.retain(|(slug, _)| bisher == Some(*slug));
    }
    let z = erster(reihe, WEITERE, |(slug, _)| {
        if bisher == Some(slug) {
            return Ok(vorhanden.clone());
        }
        kandidat(&typ(p, slug), id, v, s, run, m).map(|x| x.1)
    });
    let ((slug, dicke), urteil) = z
        .fund
        .ok_or_else(|| format!("Kein Typ der Produktreihe genügt. {}", z.grund))?;
    let mut neu = if bisher == Some(slug) {
        p.clone()
    } else {
        typ(p, slug)
    };
    neu.stand.clear();
    if bisher != Some(slug) {
        neu.aufbau.geometrie.clear();
    }
    let mut eingabe = v.clone();
    eingabe.platten.insert(id.into(), neu);
    let mut quellen = vec![
        format!("https://www.klhdesigner.at/de/dataplus/klh-{slug}"),
        ETA.to_string(),
        "Schwingung und Brand · Nur eingetragene Vergleiche aus der externen Fachrechnung. Keine eigene Modal- oder Abbrandrechnung.".to_string(),
    ];
    if let Some(z) = &p.zusatz {
        quellen.push(format!("{} · {} · {}", z.fall, z.quelle, z.norm));
    }
    if bisher != Some(slug) {
        quellen.push("Hinweis · Produktbeleg und Bezeichnung für den neuen Typ aktualisieren, Aufbau ins System übernehmen und bestätigen.".into());
    }
    Ok(Loesung {
        aufbau: [
            bisher.map_or("Eigener Aufbau".into(), laminat::typname),
            laminat::typname(slug),
        ],
        dicke_mm: [p.aufbau.hoehe(), f64::from(dicke)],
        urteil,
        geprueft: z.geprueft,
        quellen,
        eingabe: json!(eingabe),
    })
}

#[cfg(test)]
mod proben {
    use super::super::pruefung::{basis, beispiel};
    use super::*;
    use crate::bemessung::holz::vorschlag;

    const ID: &str = "CLT-01";

    #[test]
    fn duennster_ausreichender_typ() {
        let (_, p) = basis();
        let stand = beispiel(&p, false);
        let v = vorschlag(&stand, &p, ID);
        assert!(v.annehmbar(), "{v:?}");
        assert_eq!(v.nachweis, 31);
        assert_eq!(v.angaben[0].vorher, "KLH 5s 140 DL");
        assert_eq!(v.angaben[0].nachher, "KLH 3s 70 DL");
        assert_eq!(v.angaben[1].nachher, "70");
        assert!(v.angaben.iter().all(|a| a.im_modell));
        assert_eq!(v.geprueft, 2);
        // Ohne eingetragene Auflager steht nur eine Warnung am Vorschlag.
        assert!(v.quellen.iter().any(|q| q.contains(auflager::OFFEN)));
        // Navier-Reihe mit Querschub, 2,8 × 2,4 m, allseitig gelenkig. Mitten-
        // durchbiegung je 1 kN/m²: 2,5453 mm bei 3s 70, 4,0003 mm bei 3s 60.
        // G + Q = 0,7 + 2,0 kN/m², Grenze am Anfang 2400/300 = 8 mm.
        let eta = |w: f64| 2.7 * w / 8.;
        assert!(eta(4.0003) > 1.3);
        assert!((v.ausnutzung.unwrap() - eta(2.5453)).abs() < 0.08, "{v:?}");
        // Der nächstdünnere Typ fällt auch im vorhandenen Nachweis durch.
        let s = &stand.system;
        let e = stand.brettsperrholz.as_ref().unwrap();
        let m = s.netz(&p).unwrap();
        let duenn = typ(&e.platten[ID], "3s-60-tl");
        let (_, u) = kandidat(&duenn, ID, e, s, &s.bestaetigt, &m).unwrap();
        assert!(!u.traegt());
        assert!((u.eta - eta(4.0003)).abs() < 0.12, "{}", u.eta);
    }

    #[test]
    fn fehlende_angaben_sperren() {
        let (_, p) = basis();
        let mut stand = beispiel(&p, false);
        let run = stand.system.bestaetigt.clone();
        let mut e = stand.brettsperrholz.clone().unwrap();
        let mut platte = e.platten[ID].clone();
        platte.nk = 0;
        platte.stand = platte.key(ID, &e, &run);
        e.platten.insert(ID.into(), platte);
        stand.brettsperrholz = Some(e);
        let v = vorschlag(&stand, &p, ID);
        assert!(!v.annehmbar() && v.angaben.is_empty());
        assert!(v.offen[0].contains("Nutzungsklasse"), "{v:?}");
        // Aufbau im Modell, aber keine Bemessungsdaten.
        stand.brettsperrholz = None;
        let v = vorschlag(&stand, &p, ID);
        assert!(!v.annehmbar() && v.nachweis == 31);
    }
}
