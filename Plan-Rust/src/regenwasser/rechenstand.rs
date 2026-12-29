//! Dachentwässerung als Verbraucher des gemeinsamen Rechenstands (RECH-01).
//!
//! Schritte: Grundfläche je Ablauf und Fallrohr, abflusswirksame Fläche,
//! Abfluss je Fallrohr, dazu eine Bilanz je Dach und für das Projekt.
//! Flächensummen stehen auch ohne Regenspende und Beiwerte. Die abhängigen
//! Schritte bleiben dann mit einer Meldung im Fehlerzustand.
//!
//! Die Regenspende geht in l/(s·ha) ein, der Abfluss steht in l/s. Die
//! Dauerstufe beeinflusst die Rechnung nicht und steht in der Herkunft.
use super::netz::{ermitteln, Netz};
use super::*;
use crate::baukoerper::dach::daecher;
use crate::detail::Book;
use crate::rechnung::{
    pruefsumme, Art, Ausgabe, Eingabe, Herkunft, Rechenmodell, Rechenstand, Verfahren, Werte,
    Zustand,
};

const REGEL: (&str, &str) = (
    "KIONOV.plan Dachentwässerung im Entwurf, ohne Nachweis und Rohrbemessung",
    "REG-01/1",
);
const GRUND: (&str, u32) = ("Angeschlossene Grundfläche", 1);
const WIRKSAM: (&str, u32) = ("Abflusswirksame Fläche je Ablauf", 1);
const WIRKSAM_SUMME: (&str, u32) = ("Abflusswirksame Fläche je Fallrohr", 1);
const ABFLUSS: (&str, u32) = ("Abfluss je Fallrohr", 1);
const BILANZ: (&str, u32) = ("Flächenbilanz", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: GRUND.0,
        version: GRUND.1,
        rechne: grundflaeche,
    },
    Verfahren {
        name: WIRKSAM.0,
        version: WIRKSAM.1,
        rechne: wirksam,
    },
    Verfahren {
        name: WIRKSAM_SUMME.0,
        version: WIRKSAM_SUMME.1,
        rechne: wirksam_summe,
    },
    Verfahren {
        name: ABFLUSS.0,
        version: ABFLUSS.1,
        rechne: abfluss,
    },
    Verfahren {
        name: BILANZ.0,
        version: BILANZ.1,
        rechne: bilanz,
    },
];

fn stand(daten: &impl Serialize) -> String {
    pruefsumme(daten)[..16].to_string()
}

/// Prüfsumme der Dächer, mit Begrünung auch über deren Angaben.
fn dachstand(b: &Book) -> String {
    match crate::gruendach::alle(b) {
        [] => stand(&daecher(b)),
        gruen => stand(&(daecher(b), gruen)),
    }
}

fn regeneingabe(g: &Regen, wert: f64, einheit: &str) -> Eingabe {
    let quelle = format!(
        "{} · {} l/(s·ha) über {} min",
        g.beleg.quelle, g.spende, g.dauer
    );
    Eingabe::neu(Art::Randbedingung, wert, einheit, &quelle, &g.beleg.stand)
}
/// REG-04: Regenspende und Regendauer für Mengen auf dem Grundstück, auch ohne
/// Dach.
pub(super) fn regenspende(r: &mut Rechenmodell, e: &Entwaesserung) {
    if let Some(g) = &e.regen {
        r.eingabe("regen/spende", regeneingabe(g, g.spende, "l/(s·ha)"));
        r.eingabe("regen/dauer", regeneingabe(g, g.dauer, "min"));
    }
}

/// Rechenmodell aus dem ermittelten Netz und den belegten Eingaben.
pub(super) fn modell(b: &Book, n: &Netz) -> R<Rechenmodell> {
    if n.teilflaechen.is_empty() {
        return Err("Es gibt noch kein Dach. Zuerst ein Dach anlegen.".into());
    }
    let e = &b.regenwasser;
    let index = b.meta.revision.trim();
    let mut r = Rechenmodell {
        fachmodell: Some(Herkunft {
            objekt: format!("Dachmodell {}", dachstand(b)),
            stand: format!(
                "Planindex {} · Eingaberevision {}",
                if index.is_empty() { "offen" } else { index },
                e.revision
            ),
        }),
        ..Default::default()
    };
    if let Some(g) = &e.regen {
        r.eingabe("regen/spende", regeneingabe(g, g.spende, "l/(s·ha)"));
    }
    for (dach, w) in &e.beiwerte {
        r.eingabe(
            format!("beiwert/{dach}"),
            Eingabe::neu(Art::Kennwert, w.wert, "1", &w.beleg.quelle, &w.beleg.stand)
                .mit_material(&w.typ, &w.beleg.stand),
        );
    }
    // Teilflächen und ihre Anteile je Ablauf.
    let mut je_dach: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut projekt: Vec<String> = Vec::new();
    for (i, t) in n.teilflaechen.iter().enumerate() {
        let teil = format!("{}/{}-{}", t.dach, t.traufe.teil + 1, t.traufe.kante + 1);
        let geo = stand(&(&t.stuecke, t.neigung));
        let dach = je_dach.entry(t.dach.clone()).or_default();
        let key = format!("grund/{teil}");
        r.eingabe(
            key.clone(),
            Eingabe::neu(Art::Geometrie, t.grund, "m²", &t.name(), &geo),
        );
        dach.push(key.clone());
        projekt.push(key);
        if n.offen.contains(&i) {
            let key = format!("offen/{teil}");
            r.eingabe(
                key.clone(),
                Eingabe::neu(Art::Geometrie, t.grund, "m²", &t.name(), &geo),
            );
            dach.push(key.clone());
            projekt.push(key);
        }
    }
    let mut je_ablauf: Vec<Vec<String>> = vec![Vec::new(); n.ablaeufe.len()];
    // BIM-23: Begrünung und Kies je Anteil, mit eigenen Beiwerten.
    let gruen = begruenung::Daecher::neu(b)?;
    let mut gruen_je_ablauf = je_ablauf.clone();
    for x in &n.anteile {
        let t = &n.teilflaechen[x.flaeche];
        let a = &n.ablaeufe[x.ablauf];
        let key = format!(
            "flaeche/{}/{}-{}/{}",
            t.dach,
            t.traufe.teil + 1,
            t.traufe.kante + 1,
            a.id
        );
        r.eingabe(
            key.clone(),
            Eingabe::neu(
                Art::Geometrie,
                x.grund,
                "m²",
                &format!("{} → {}", t.name(), a.name),
                &stand(&(&x.stuecke, t.neigung)),
            ),
        );
        je_dach.entry(t.dach.clone()).or_default().push(key.clone());
        let rest = key.trim_start_matches("flaeche/");
        gruen_je_ablauf[x.ablauf].extend(gruen.eingaben(&mut r, rest, t, x));
        je_ablauf[x.ablauf].push(key);
    }
    for (dach, eingaben) in je_dach {
        r.schritt(
            &format!("dach/{dach}"),
            BILANZ,
            REGEL,
            eingaben,
            BILANZWERTE,
        );
    }
    // Abläufe mit eigenen Flächen und Wasser höherer Dächer.
    for (i, a) in n.ablaeufe.iter().enumerate() {
        let oben: Vec<&str> = n
            .weiter
            .iter()
            .filter(|w| w.ablauf == i)
            .map(|w| e.fallrohre[w.fallrohr].id.as_str())
            .collect();
        let mut grund = je_ablauf[i].clone();
        grund.extend(oben.iter().map(|f| format!("fallrohr/{f}.grund")));
        r.schritt(
            &format!("ablauf/{}", a.id),
            GRUND,
            REGEL,
            grund,
            &[("grund", "m²")],
        );
        let mut eingaben = je_ablauf[i].clone();
        let eigene = &mut gruen_je_ablauf[i];
        eigene.sort();
        eigene.dedup();
        eingaben.append(eigene);
        eingaben.extend(oben.iter().map(|f| format!("wirksam-fallrohr/{f}.wirksam")));
        let beiwert = format!("beiwert/{}", a.dach);
        if !je_ablauf[i].is_empty() && r.eingaben.contains_key(&beiwert) {
            eingaben.push(beiwert);
        }
        r.schritt(
            &format!("wirksam-ablauf/{}", a.id),
            WIRKSAM,
            REGEL,
            eingaben,
            &[("wirksam", "m²")],
        );
    }
    for (i, f) in e.fallrohre.iter().enumerate() {
        let von = |schritt: &str, wert: &str| -> Vec<String> {
            n.fallrohre[i]
                .iter()
                .map(|&a| format!("{schritt}/{}.{wert}", n.ablaeufe[a].id))
                .collect()
        };
        r.schritt(
            &format!("fallrohr/{}", f.id),
            GRUND,
            REGEL,
            von("ablauf", "grund"),
            &[("grund", "m²")],
        );
        r.schritt(
            &format!("wirksam-fallrohr/{}", f.id),
            WIRKSAM_SUMME,
            REGEL,
            von("wirksam-ablauf", "wirksam"),
            &[("wirksam", "m²")],
        );
        let mut eingaben = vec![format!("wirksam-fallrohr/{}.wirksam", f.id)];
        if e.regen.is_some() {
            eingaben.push("regen/spende".to_string());
        }
        r.schritt(
            &format!("abfluss/{}", f.id),
            ABFLUSS,
            REGEL,
            eingaben,
            &[("abfluss", "l/s")],
        );
        // Enden des Netzes. Weitergeleitetes Wasser zählt erst am letzten Rohr.
        if !n.weiter.iter().any(|w| w.fallrohr == i) {
            projekt.push(format!("fallrohr/{}.grund", f.id));
        }
    }
    for (i, a) in n.ablaeufe.iter().enumerate() {
        if !n.fallrohre.iter().any(|f| f.contains(&i)) {
            projekt.push(format!("ablauf/{}.grund", a.id));
        }
    }
    r.schritt("bilanz", BILANZ, REGEL, projekt, BILANZWERTE);
    Ok(r)
}

const BILANZWERTE: &[(&str, &str)] = &[("grund", "m²"), ("zugeordnet", "m²"), ("offen", "m²")];

fn grundflaeche(w: &Werte) -> R<Ausgabe> {
    let (mut eigen, mut oben) = (0., 0.);
    for k in w.schluessel() {
        let a = w.get(k, "m²")?;
        if k.starts_with("fallrohr/") {
            oben += a;
        } else {
            eigen += a;
        }
    }
    let mut out = Ausgabe::default();
    out.wert("grund", eigen + oben)
        .zwischenwert("direkt", eigen, "m²")
        .zwischenwert("von höheren Dächern", oben, "m²");
    if eigen + oben <= 0. {
        out.warnung("Keine Dachfläche angeschlossen.");
    }
    Ok(out)
}

fn wirksam(w: &Werte) -> R<Ausgabe> {
    let mut summe = 0.;
    let mut out = Ausgabe::default();
    for k in w.schluessel() {
        if let Some(rest) = k.strip_prefix("flaeche/") {
            let dach = rest.split('/').next().unwrap_or_default();
            let gesamt = w.get(k, "m²")?;
            // BIM-23: Begrünung und Kies bringen eigene Beiwerte mit. Der
            // Beiwert des Dachs gilt für die übrige Fläche.
            let (belegt, frei) = begruenung::wirksam(w, rest, gesamt)?;
            let mut a = belegt;
            if frei != 0. || gesamt == 0. {
                let c = w
                    .optional(&format!("beiwert/{dach}"), "1")?
                    .ok_or("Der Abflussbeiwert des Dachs fehlt. Wert mit Quelle eintragen.")?;
                a += frei * c;
            }
            out.zwischenwert(k, a, "m²");
            summe += a;
        } else if k.starts_with("wirksam-fallrohr/") {
            // Der Beiwert des höheren Dachs ist hier schon enthalten.
            summe += w.get(k, "m²")?;
        }
    }
    out.wert("wirksam", summe);
    Ok(out)
}

fn wirksam_summe(w: &Werte) -> R<Ausgabe> {
    let mut summe = 0.;
    for k in w.schluessel() {
        summe += w.get(k, "m²")?;
    }
    let mut out = Ausgabe::default();
    out.wert("wirksam", summe);
    Ok(out)
}

/// 1 ha sind 10 000 m².
fn abfluss(w: &Werte) -> R<Ausgabe> {
    let k = w
        .schluessel()
        .find(|k| k.starts_with("wirksam-fallrohr/"))
        .ok_or("Die abflusswirksame Fläche fehlt.")?
        .to_string();
    let a = w.get(&k, "m²")?;
    let spende = w
        .optional("regen/spende", "l/(s·ha)")?
        .ok_or("Die Regenspende fehlt. Wert mit Dauer und Quelle eintragen.")?;
    let mut out = Ausgabe::default();
    out.wert("abfluss", a * spende / 10_000.)
        .zwischenwert("abflusswirksame Fläche", a, "m²")
        .zwischenwert("Regenspende", spende, "l/(s·ha)");
    Ok(out)
}

/// Jede Dachfläche ist genau einmal zugeordnet oder offen.
fn bilanz(w: &Werte) -> R<Ausgabe> {
    let (mut grund, mut zugeordnet, mut offen) = (0f64, 0f64, 0f64);
    for k in w.schluessel() {
        let a = w.get(k, "m²")?;
        if k.starts_with("grund/") {
            grund += a;
        } else if k.starts_with("offen/") {
            offen += a;
        } else {
            zugeordnet += a;
        }
    }
    let rest: f64 = grund - zugeordnet - offen;
    if rest.abs() > 1e-6 * grund.max(1.) {
        return Err(format!(
            "Die Teilflächen ergeben nicht die Dachfläche. Differenz {} m².",
            zahl(rest, 6)
        ));
    }
    let mut out = Ausgabe::default();
    out.wert("grund", grund)
        .wert("zugeordnet", zugeordnet)
        .wert("offen", offen)
        .zwischenwert("Differenz", rest, "m²");
    if offen > 0. {
        out.warnung(format!(
            "{} m² Dachfläche haben keinen Ablauf.",
            zahl(offen, 2)
        ));
    }
    Ok(out)
}

/// Summen eines Fallrohrs. Ein fehlender Wert ist ungeklärt, nicht null.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Summe {
    pub id: String,
    pub name: String,
    /// Angeschlossene Grundfläche in m², samt höherer Dächer.
    pub grund: Option<f64>,
    /// Abflusswirksame Fläche in m².
    pub wirksam: Option<f64>,
    /// Abfluss in l/s.
    pub abfluss: Option<f64>,
    /// Ablauf auf dem tieferen Dach, in den das Fallrohr entwässert.
    pub weiter: Option<String>,
    /// Grund, warum ein Wert fehlt.
    pub meldung: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Auswertung {
    pub netz: Netz,
    pub fallrohre: Vec<Summe>,
    /// Neu gerechnete Schritte dieses Aufrufs.
    pub gerechnet: Vec<String>,
}

/// Schreibt den Rechenstand auf das aktuelle Projekt fort. Gerechnet werden
/// nur Schritte mit geänderten Eingaben.
pub(crate) fn auswerten(b: &Book, s: &mut Rechenstand) -> R<Auswertung> {
    let netz = ermitteln(b)?;
    s.uebernehme(modell(b, &netz)?)?;
    let gerechnet = s.rechne(VERFAHREN)?;
    let e = &b.regenwasser;
    let fallrohre = e
        .fallrohre
        .iter()
        .enumerate()
        .map(|(i, f)| Summe {
            id: f.id.clone(),
            name: f.name.clone(),
            grund: s.wert(&format!("fallrohr/{}.grund", f.id)),
            wirksam: s.wert(&format!("wirksam-fallrohr/{}.wirksam", f.id)),
            abfluss: s.wert(&format!("abfluss/{}.abfluss", f.id)),
            weiter: netz
                .weiter
                .iter()
                .find(|w| w.fallrohr == i)
                .map(|w| netz.ablaeufe[w.ablauf].name.clone()),
            meldung: meldung(s, &netz, i, &f.id),
        })
        .collect();
    Ok(Auswertung {
        netz,
        fallrohre,
        gerechnet,
    })
}

/// Erste Ursache eines fehlenden Werts, vom Ablauf bis zum Abfluss.
pub(super) fn meldung(s: &Rechenstand, n: &Netz, i: usize, id: &str) -> Option<String> {
    let fehler = |k: String| match s.zustand(&k) {
        Some(Zustand::Fehler { meldung }) if meldung.starts_with("Vorstufe") => {
            Some("Der Abfluss eines höheren Dachs ist ungeklärt.".to_string())
        }
        Some(Zustand::Fehler { meldung }) => Some(meldung.clone()),
        _ => None,
    };
    n.fallrohre[i]
        .iter()
        .find_map(|&a| fehler(format!("wirksam-ablauf/{}", n.ablaeufe[a].id)))
        .or_else(|| fehler(format!("abfluss/{id}")))
}
