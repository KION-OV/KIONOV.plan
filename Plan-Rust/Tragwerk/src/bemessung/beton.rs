//! STR-07: Wände, Decken, Träger und Stützen aus Stahlbeton.
//!
//! Die vorhandene Fachangabe des Bauteils ist die Vorlage. Sie enthält
//! Material, Regelwerte und Belege. Gesucht werden nur Maße und Bewehrung,
//! und jeder Kandidat läuft durch den vorhandenen Nachweis.
//!
//! Die Suchdateien `wand.rs`, `traeger.rs` und `stuetze.rs` sind in den
//! jeweiligen Nachweis eingebunden, weil dessen Eingaben gekapselt sind.
//! Für Flächen sucht das Bewehrungsmodul.
use super::{Angabe, Auftrag, Vorschlag};
use crate::{
    betonbrand::{self, Reihe, Typ},
    bilanz::Rolle,
    fem::Netz,
    system::{Körper, System, R},
};
use std::collections::BTreeSet;

pub(crate) const STUETZE: usize = 5;
pub(crate) const BRAND: usize = 10;
pub(crate) const WAND: usize = 19;
pub(crate) const TRAEGER: usize = 33;
pub(crate) const FLAECHE: usize = 34;

/// Nenndurchmesser von Betonstabstahl nach DIN 488-2, hier ab 8 mm.
pub(crate) const STAEBE: [f64; 9] = [8., 10., 12., 14., 16., 20., 25., 28., 32.];
pub(crate) const REIHE: &str =
    "Stabdurchmesser · Nenndurchmesser nach DIN 488-2. Lieferbarkeit im Projekt klären.";
pub(crate) const RASTER: &str =
    "Maß-, Stückzahl- und Abstandsraster · Suchbereich von KIONOV.plan, keine Normvorgabe.";
pub(crate) const NEULAUF: &str = "Neue Betonmaße ändern Eigengewicht und Steifigkeit. Nach der Annahme das ganze Gebäude neu rechnen.";
/// Höchstzahl vollständiger Nachweise je Bauteil. Danach endet die Suche offen.
pub(crate) const LAEUFE: usize = 80;

/// Hinweise, die zum Verfahren gehören und bei jedem Ergebnis stehen. Sie
/// sind keine fehlenden Angaben und bleiben am Vorschlag sichtbar.
pub(crate) fn grenze(text: &str) -> String {
    format!("Grenze des Nachweises · {text}")
}
pub(crate) fn mm(x: f64) -> String {
    let s = format!("{x:.1}").replace('.', ",");
    s.strip_suffix(",0").map(str::to_owned).unwrap_or(s)
}
pub(crate) fn angabe(
    name: &str,
    vorher: String,
    nachher: String,
    einheit: &str,
    im_modell: bool,
) -> Angabe {
    Angabe {
        name: name.into(),
        vorher,
        nachher,
        einheit: einheit.into(),
        im_modell,
    }
}
/// Suche ohne Ergebnis. Der beste geprüfte Kandidat bleibt zur Einordnung
/// als Ausnutzung stehen, ist aber nie annehmbar.
pub(crate) fn erfolglos(
    t: &Körper,
    nachweis: usize,
    geprueft: usize,
    beste: Option<(f64, (String, String))>,
    gruende: BTreeSet<String>,
) -> Vorschlag {
    let mut v = Vorschlag {
        geprueft,
        quellen: vec![REIHE.into(), RASTER.into()],
        ..Vorschlag::offen(
            t,
            nachweis,
            "Kein Kandidat im Suchbereich erfüllt den Nachweis.",
        )
    };
    if let Some((eta, ort)) = beste {
        v.ausnutzung = Some(eta);
        v.massgebend = Some(ort);
    }
    // Ohne einen einzigen Rechenwert fehlt meist eine Angabe der Vorlage.
    v.offen.extend(gruende.into_iter().take(12));
    v
}

fn stahlbeton(t: &Körper) -> bool {
    let text = t.material.to_lowercase();
    let klasse = text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '/'))
        .filter_map(|w| w.strip_prefix('c')?.split_once('/'))
        .any(|(a, b)| a.parse::<u32>().is_ok() && b.parse::<u32>().is_ok());
    klasse || text.contains("stahlbeton") || text.contains("ortbeton")
}

pub(crate) fn suchen(a: &Auftrag, t: &Körper) -> R<Option<Vorschlag>> {
    if t.rolle != Rolle::Tragend
        || !stahlbeton(t)
        || t.stahlprofil.is_some()
        || t.kaltprofil.is_some()
        || a.stand.system.schichtplatten.contains_key(&t.id)
    {
        return Ok(None);
    }
    let [dx, dy, dz] = match t.punkte {
        Some([p, q]) if !t.flaeche => std::array::from_fn(|i| (q[i] - p[i]).abs()),
        _ => [0.; 3],
    };
    let waagerecht = dz < 1e-7 && dx.max(dy) > 0.;
    let nr = match (t.flaeche, waagerecht) {
        (true, _) if lotrecht(a.netz, t) => WAND,
        (true, _) => FLAECHE,
        (_, true) => TRAEGER,
        _ => STUETZE,
    };
    if a.run.trim().is_empty() || a.run != a.stand.system.bestaetigt {
        return Ok(Some(Vorschlag::offen(
            t,
            nr,
            "Der Lauf ist nicht bestätigt. Gebäude rechnen und Stand bestätigen.",
        )));
    }
    if t.gesperrt {
        return Ok(Some(Vorschlag::offen(
            t,
            nr,
            "Das Bauteil ist gesperrt. Offene Modellangaben klären.",
        )));
    }
    let wandangabe = a
        .stand
        .betonwand
        .as_ref()
        .is_some_and(|e| e.waende.iter().any(|w| w.id == t.id));
    Ok(Some(match nr {
        TRAEGER => crate::betontraeger::suche::suchen(a, t)?,
        STUETZE => crate::druckglied::suche::suchen(a, t)?,
        WAND if wandangabe => crate::betonwand::suche::suchen(a, t)?,
        _ => flaeche(a, t, nr)?,
    }))
}

fn lotrecht(m: &Netz, t: &Körper) -> bool {
    m.rahmen.get(&t.id).is_some_and(|x| x[2][2].abs() < 1e-8)
}

/// Decken, und Wände mit Flächenbewehrung statt Wandangabe.
fn flaeche(a: &Auftrag, t: &Körper, nr: usize) -> R<Vorschlag> {
    let mut brandbericht = Brand::default();
    let feld = a.stand.bewehrung.as_ref().and_then(|b| {
        b.daten.flaeche_mit_brand(&t.id, a.run, |lage| {
            brandbericht = deckenbrand::berechnen(a, t, lage)?;
            match brandbericht.fehler.first() {
                Some(x) => Err(x.clone()),
                None => Ok(()),
            }
        })
    });
    let Some(feld) = feld else {
        return Ok(Vorschlag::offen(
            t,
            nr,
            if nr == WAND {
                "Wandangaben fehlen. Material, Deckung, Knicklänge, Kriechen und Belege unter Betonwand ergänzen."
            } else {
                "Flächenangaben fehlen. Fläche in der Bewehrung aus dem Lauf übernehmen und Material, Deckung und Belege ergänzen."
            },
        ));
    };
    let w = match feld {
        Ok(w) => w,
        Err(x) => return Ok(Vorschlag::offen(t, FLAECHE, x)),
    };
    if (w.vorher.dicke_mm - 1000. * t.b).abs() > 1e-6 {
        return Ok(Vorschlag::offen(
            t,
            FLAECHE,
            "Dicke der Bewehrungsfläche und des Modells weichen ab. Fläche neu übernehmen.",
        ));
    }
    let Some(n) = &w.nachher else {
        let beste = w.ausnutzung.zip(w.massgebend);
        let mut v = erfolglos(t, FLAECHE, w.geprueft, beste, w.gruende);
        v.quellen.extend(w.quellen);
        v.quellen.extend(brandbericht.grenzen);
        v.offen.extend(brandbericht.offen);
        v.offen.extend(w.offen);
        return Ok(v);
    };
    let mut angaben = vec![angabe(
        "Dicke",
        mm(w.vorher.dicke_mm),
        mm(n.dicke_mm),
        "mm",
        true,
    )];
    for (i, name) in w.lagen.iter().enumerate() {
        let text = |s: &bewehrung::Flaechensatz| {
            format!("Ø {} / {}", mm(s.stab_mm[i]), mm(s.teilung_mm[i]))
        };
        angaben.push(angabe(name, text(&w.vorher), text(n), "mm", false));
    }
    let neu = (n.dicke_mm - w.vorher.dicke_mm).abs() > 1e-9;
    let mut quellen = vec![REIHE.into(), RASTER.into()];
    quellen.extend(w.quellen);
    quellen.extend(w.grenzen.iter().map(|x| grenze(x)));
    if neu {
        quellen.push(NEULAUF.into());
    }
    let mut offen = w.offen;
    offen.extend(brandbericht.offen);
    quellen.extend(brandbericht.grenzen);
    Ok(Vorschlag {
        bauteil: t.id.clone(),
        nachweis: FLAECHE,
        angaben,
        ausnutzung: w.ausnutzung,
        massgebend: w.massgebend,
        geprueft: w.geprueft,
        quellen,
        offen,
        eingabe: w.eingabe,
    })
}

pub(super) mod deckenbrand;
const OHNE_BRAND: &str =
    "Brand ist nicht geprüft. Für dieses Bauteil liegt weder eine Brandangabe noch eine Prüfpflicht vor.";

fn brandpflicht(a: &Auftrag, t: &Körper) -> bool {
    a.stand
        .pruefplan
        .get(&t.id)
        .is_some_and(|v| v.verlangt(BRAND))
}

/// Bewehrung des Kandidaten in der Form des Brandnachweises.
pub(crate) struct Brandstahl {
    pub deckung: f64,
    pub buegel: f64,
    pub stahl: Vec<Reihe>,
    /// Querschnitt oder Bewehrung weichen von der Vorlage ab.
    pub geaendert: bool,
}
#[derive(Default)]
pub(crate) struct Brand {
    /// Nicht erfüllte Kriterien. Der Kandidat scheidet aus.
    pub fehler: Vec<String>,
    pub offen: Vec<String>,
    pub grenzen: Vec<String>,
    pub eingabe: Option<betonbrand::Eingabe>,
}
// Kriterien, die von Maß oder Bewehrung abhängen. Alles andere sind fehlende
// Bestätigungen oder Lastwerte und bleibt offen.
const BAULICH: [&str; 9] = [
    "Querschnitt unter Mindestmaß",
    "Vierseitig sind",
    "Mindeststabzahl",
    "Achsabstand einzeln",
    "Seitlicher Eckachsabstand",
    "Ab 70 mm Oberflächenbewehrung",
    "Stahlspannung über",
    "Erforderliche Zugbewehrung",
    "As muss unter 4 %",
];
/// Vorhandene Brandangaben mit dem Kandidaten nachrechnen.
pub(crate) fn brand(a: &Auftrag, s: &System, m: &Netz, t: &Körper, neu: &Brandstahl) -> R<Brand> {
    let mut z = Brand::default();
    let Some(e) = a
        .stand
        .betonbrand
        .as_ref()
        .filter(|e| e.teile.iter().any(|n| n.objekt == t.id))
    else {
        if brandpflicht(a, t) {
            z.offen
                .push("Der Brandnachweis ist vorgeschrieben. Brandangaben ergänzen.".into());
        } else {
            z.grenzen.push(OHNE_BRAND.into());
        }
        return Ok(z);
    };
    let mut kopie = e.clone();
    kopie.teile.retain(|n| n.objekt == t.id);
    for n in &mut kopie.teile {
        n.stand.clear();
        if !matches!(
            n.typ,
            Typ::Balken | Typ::Durchlaufbalken | Typ::Stuetze | Typ::Wand
        ) {
            z.offen.push(format!(
                "Brand · {} · Für diese Bauart ist der Nachweis von Hand zu führen.",
                n.id
            ));
            continue;
        }
        n.b = 1000. * t.b;
        if n.typ != Typ::Wand {
            n.h = 1000. * t.h;
        }
        n.deckung = neu.deckung;
        n.buegel = neu.buegel;
        n.stahl = neu.stahl.clone();
        if neu.geaendert && matches!(n.typ, Typ::Stuetze | Typ::Wand) {
            z.offen.push(format!(
                "Brand · {} · NRd gehört zur bisherigen Ausführung. Für den Vorschlag neu belegen.",
                n.id
            ));
        }
    }
    let r = betonbrand::ausgabe(&kopie, s, a.run, m, a.lauf);
    for (n, c) in kopie
        .teile
        .iter()
        .zip(r["checks"].as_array().into_iter().flatten())
    {
        if let Some(x) = c["blocked"].as_str() {
            z.offen.push(format!("Brand · {} · {x}", n.id));
        }
        for x in c["issues"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str())
        {
            let text = format!("Brand · {} · {x}", n.id);
            if BAULICH.iter().any(|b| x.starts_with(b)) {
                z.fehler.push(text);
            } else {
                z.offen.push(text);
            }
        }
    }
    z.eingabe = Some(kopie);
    Ok(z)
}

/// Querschnitt in Modell- und Netzkopie. Die Schnittgrößen stammen weiter
/// unverändert aus dem bestätigten Lauf.
pub(crate) fn stabmass(s: &mut System, m: &mut Netz, id: &str, b: f64, h: f64) {
    for t in s.teile.iter_mut().filter(|t| t.id == id) {
        t.b = b;
        t.h = h;
    }
    for x in m.staebe.iter_mut().filter(|x| x.4 == id) {
        x.2 = b;
        x.3 = h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_beton_mit_klasse_oder_klarem_namen() {
        let t = |x: &str| Körper {
            material: x.into(),
            ..Default::default()
        };
        for ja in ["C30/37", "C30/37 · Test", "Stahlbeton", "Ortbeton C25/30"] {
            assert!(stahlbeton(&t(ja)), "{ja}");
        }
        // C24 ist Nadelholz, Porenbeton gehört zum Mauerwerk.
        for nein in ["C24", "GL24h", "Porenbeton PP4", "S235", ""] {
            assert!(!stahlbeton(&t(nein)), "{nein}");
        }
    }
    #[test]
    fn zahlen_ohne_unnoetige_stellen() {
        assert_eq!(mm(240.), "240");
        assert_eq!(mm(12.5), "12,5");
    }
}
