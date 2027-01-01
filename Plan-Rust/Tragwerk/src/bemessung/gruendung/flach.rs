//! Einzel- und Streifenfundamente. Geotechnik mit `gruendung`, Bewehrung mit
//! der Fundamentbemessung aus `bewehrung`. Reihenfolge der Kandidaten nach
//! Betonvolumen. Der erste ausreichende gewinnt.
use super::{
    stelle::{gleich, Stelle},
    *,
};
use crate::{
    fem::Netz,
    gruendung::{self as ec7, ArtFall, Bezug, Boden, Eingabe, Fall, Fundament},
    system::hash,
};
use bewehrung::fundamentwahl::{Befund, Einwirkung, Mass, Vorlage};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Suchraster und Suchgrenzen in mm.
const RASTER_SEITE: u32 = 100;
const RASTER_STREIFEN: u32 = 50;
const RASTER_DICKE: u32 = 50;
const DICKE_AB: u32 = 200;
const SEITE_BIS: u32 = 6000;
const STREIFEN_BIS: u32 = 3000;
/// Überstände in x und y im Verhältnis 1:1, 3:2 und 2:3.
const FORMEN: [[f64; 2]; 3] = [[1., 1.], [1.5, 1.], [1., 1.5]];

/// Meldungen des geotechnischen Nachweises, die eine Angabe oder einen
/// gesonderten Nachweis verlangen. Alle übrigen verwerfen den Kandidaten.
const ANGABEN: [&str; 6] = [
    "Resttorsion",
    "δ und γRh",
    "Anhang D",
    "Fallbezogenen Bemessungswiderstand",
    "Erforderlichen Druckflächenanteil",
    "Bettungsmodul",
];
const PFLICHT: [ArtFall; 5] = [
    ArtFall::Geo,
    ArtFall::Equ,
    ArtFall::Str,
    ArtFall::Charakteristisch,
    ArtFall::Quasi,
];

struct Grundlage {
    /// Kopfdaten ohne Fundamente.
    kopf: Eingabe,
    f: Fundament,
    /// Eintrag dieses Bauteils, sonst eine Vorlage ohne Lagerknoten.
    eigen: bool,
}
fn gehoert(id: &str, teil: &str) -> bool {
    id == teil
        || id
            .strip_prefix(teil)
            .is_some_and(|rest| rest.starts_with(" · "))
}
fn grundlage(a: &Auftrag, teil: &Körper, st: &Stelle) -> R<Grundlage> {
    let e = a.stand.gruendung.as_ref().ok_or(
        "Baugrund · Keine Gründung mit Gutachten und Bodenkennwerten im Fachstand. Einen Eintrag ohne Lagerknoten als Vorlage anlegen.",
    )?;
    let kopf = Eingabe {
        fundamente: vec![],
        ..e.clone()
    };
    let teile = &a.stand.system.teile;
    let frei: Vec<_> = e
        .fundamente
        .iter()
        .filter(|f| f.knoten.is_empty() && !teile.iter().any(|t| gehoert(&f.id, &t.id)))
        .collect();
    if let Some(f) = e
        .fundamente
        .iter()
        .find(|f| st.trifft(&f.knoten) || gehoert(&f.id, &teil.id))
    {
        if f.knoten
            .values()
            .any(|p| !st.knoten.values().any(|q| gleich(*p, *q)))
        {
            return Err(format!(
                "{} · Der Eintrag fasst Lager mehrerer Bauteile zusammen. Gemeinsames Fundament von Hand bemessen.",
                f.id
            ));
        }
        // Der Bemessungslauf leert Zusagen einer Person in seiner Rechenkopie. Die
        // Abgrenzung der Lagerkräfte gilt für den ganzen Lauf und bleibt mit der
        // eindeutigen Vorlage belegt. Der Eintrag im Fachstand wird nicht bestätigt.
        let mut f = f.clone();
        if let [vorlage] = frei[..] {
            f.oberbau_allein |= vorlage.oberbau_allein;
        }
        return Ok(Grundlage {
            kopf,
            f,
            eigen: true,
        });
    }
    match frei[..] {
        [f] => Ok(Grundlage {
            kopf,
            f: f.clone(),
            eigen: false,
        }),
        [] => Err("Baugrund · Kein Eintrag für dieses Lager und keine Vorlage ohne Lagerknoten. Bodenkennwerte mit Gutachten zuordnen.".into()),
        _ => Err("Baugrund · Mehrere Vorlagen ohne Lagerknoten. Zuordnung zu diesem Bauteil eindeutig machen.".into()),
    }
}
fn da(x: f64) -> bool {
    x.is_finite() && x > 0.
}
/// Fehlende Angaben zum Baugrund, bevor ein Kandidat gerechnet wird.
fn fehlt(g: &Grundlage, st: &Stelle) -> Vec<String> {
    let f = &g.f;
    let leer = |s: &str| s.trim().is_empty();
    let mut v = vec![];
    for (name, ok) in [
        ("Baugrundgutachten", !leer(&f.gutachten)),
        ("Lastabgrenzung und Annahmen", !leer(&f.annahmen)),
        ("Wichte des Bodens", da(f.erde)),
        ("Wichte des Betons", da(f.beton)),
        ("Gründungstiefe", da(f.tiefe)),
        (
            "Bestätigung, dass die Lagerkräfte ohne Fundamentgewicht, Überdeckung und Sohlenwasser gelten,",
            f.oberbau_allein,
        ),
    ] {
        if !ok {
            v.push(format!("{} · {name} fehlt.", f.id));
        }
    }
    let luft = st.mitte[2] - f.ort[2];
    if da(f.tiefe) && luft < f64::from(DICKE_AB) / 1000. - 1e-9 {
        v.push(format!(
            "{} · Sohle auf {:.3} m liegt nicht ausreichend unter dem Lager auf {:.3} m. Sohlenhöhe angeben.",
            f.id, f.ort[2], st.mitte[2]
        ));
    }
    for art in PFLICHT {
        if !f.faelle.iter().any(|q| q.art == art) {
            v.push(format!(
                "{} · Bemessungssituation {} fehlt.",
                f.id,
                art.klasse()
            ));
        }
    }
    for q in &f.faelle {
        let mut nenne = |ok: bool, name: &str| {
            if !ok {
                v.push(format!("{} · {} · {name} fehlt.", f.id, q.name));
            }
        };
        nenne(
            !leer(&q.situation) && !leer(&q.quelle),
            "Situation oder Quelle",
        );
        nenne(
            q.trocken || q.gw.is_some(),
            "Grundwasserstand oder trockene Situation",
        );
        nenne(
            q.art.gzg() || da(q.g_beton) && da(q.g_erde),
            "Teilsicherheitsbeiwert für Beton oder Überdeckung",
        );
        match q.bezug {
            Bezug::Offen => nenne(false, "Lastbezug"),
            Bezug::Manuell if !g.eigen => nenne(
                false,
                "Bezug zum Gebäudelauf statt der Handeingabe der Vorlage",
            ),
            _ => {}
        }
        match q.art {
            ArtFall::Geo => {
                match q.boden {
                    Boden::Offen => nenne(false, "Widerstand des Baugrunds"),
                    Boden::Gutachten => {
                        nenne(da(q.rd), "Bemessungswiderstand aus dem Gutachten");
                        nenne(q.bereich.is_some(), "Geltungsbereich des Bodenwiderstands");
                    }
                    Boden::AnhangD => {
                        nenne(
                            da(q.phi) && da(q.wichte),
                            "Reibungswinkel oder wirksame Wichte",
                        );
                        nenne(da(q.rv), "Teilsicherheitsbeiwert γRv");
                    }
                }
                nenne(
                    da(q.delta) && da(q.rh),
                    "Sohlreibungswinkel oder Teilsicherheitsbeiwert γRh",
                );
            }
            ArtFall::Charakteristisch | ArtFall::Haeufig | ArtFall::Quasi => {
                nenne(
                    da(q.ks) && da(q.s_limit) && da(q.neigung_limit),
                    "Bettungsmodul, Setzungs- oder Verdrehungsgrenze",
                );
                nenne(da(q.kontakt_min), "Erforderlicher Druckflächenanteil");
            }
            _ => {}
        }
    }
    v
}
/// Situationen mit Bezug zum Lauf auf alle Kombinationen derselben Art
/// ausweiten. Gleiche Situationen zählen dabei nur einmal.
fn entfalten(f: &Fundament, m: &Netz) -> R<Vec<Fall>> {
    let mut gesehen = BTreeSet::new();
    let mut aus = vec![];
    for q in &f.faelle {
        if q.bezug != Bezug::Lauf {
            aus.push(q.clone());
            continue;
        }
        // Eine externe Setzung gehört genau zu ihrem Lastfall. Die
        // übrigen Fälle derselben Situation brauchen eigene Vergleichswerte.
        if q.umfeld.is_some() {
            let gleich = |p: &&Fall| {
                p.bezug == Bezug::Lauf
                    && p.art == q.art
                    && p.situation.trim() == q.situation.trim()
                    && p.umfeld.is_some()
            };
            let mut aktuell = false;
            for d in m.design.iter().filter(|d| d.kind == q.art.klasse()) {
                aktuell |= d.case == q.fall;
                if f.faelle
                    .iter()
                    .filter(gleich)
                    .filter(|p| p.fall == d.case)
                    .count()
                    != 1
                {
                    return Err(format!(
                        "{} · Nachbarsetzung für {} genau einmal zuordnen.",
                        q.situation, d.case
                    ));
                }
            }
            if !aktuell {
                return Err(format!(
                    "{} · Lastfall der Nachbarsetzung fehlt im Lauf.",
                    q.name
                ));
            }
            aus.push(q.clone());
            continue;
        }
        let kern = Fall {
            name: String::new(),
            fall: String::new(),
            ..q.clone()
        };
        if !gesehen.insert(hash(&kern)) {
            continue;
        }
        let klasse = q.art.klasse();
        let vorher = aus.len();
        for d in m.design.iter().filter(|d| d.kind == klasse) {
            aus.push(Fall {
                name: format!("{} · {}", q.situation.trim(), d.case),
                fall: d.case.clone(),
                ..q.clone()
            });
        }
        if aus.len() == vorher {
            return Err(format!(
                "{} · Der Gebäudelauf enthält keine Kombination der Art {klasse}.",
                q.name
            ));
        }
    }
    // Eindeutige Namen, auch wenn zwei Situationen gleich heißen.
    let mut zahl = BTreeMap::<String, usize>::new();
    for q in &mut aus {
        let n = zahl.entry(q.name.clone()).or_default();
        *n += 1;
        if *n > 1 {
            q.name = format!("{} ({n})", q.name);
        }
    }
    Ok(aus)
}

#[derive(Default)]
pub(super) struct Urteil {
    pub gruende: Vec<String>,
    offen: Vec<String>,
    pub eta: f64,
    massgebend: (String, String),
    pub faelle: Vec<Value>,
    /// Erster Fall, an dem der Kandidat scheitert.
    schlecht: Option<usize>,
    /// Fehler in den gemeinsamen Angaben. Andere Maße beheben ihn nicht.
    sperre: bool,
}
/// Vorhandenen Nachweis rechnen und dessen Urteil lesen.
pub(super) fn beurteilen(a: &Auftrag, e: &Eingabe) -> Urteil {
    let mut e = e.clone();
    e.fundamente[0].stand = e.fundamente[0].schluessel(&e, a.run);
    let v = ec7::ausgabe(&e, &a.stand.system, a.run, a.netz, a.lauf);
    let r = &v["foundations"][0];
    let mut u = Urteil::default();
    if let Some(b) = r["block"].as_str() {
        u.gruende.push(b.into());
        u.sperre = true;
        return u;
    }
    for (i, q) in r["cases"].as_array().into_iter().flatten().enumerate() {
        let name = q["name"].as_str().unwrap_or_default();
        let vorher = u.gruende.len();
        if let Some(b) = q["block"].as_str() {
            u.gruende.push(format!("{name} · {b}"));
        }
        for t in q["open"].as_array().into_iter().flatten() {
            let t = t.as_str().unwrap_or("Unlesbare Meldung");
            if ANGABEN.iter().any(|a| t.starts_with(a)) {
                anfuegen(&mut u.offen, [t.to_string()]);
            } else {
                u.gruende.push(format!("{name} · {t}"));
            }
        }
        if u.gruende.len() > vorher && u.schlecht.is_none() {
            u.schlecht = Some(i);
        }
        u.faelle.push(q.clone());
    }
    for (art, q) in r["maxima"].as_object().into_iter().flatten() {
        let eta = q[1].as_f64().unwrap_or(f64::INFINITY);
        if eta > u.eta {
            u.eta = eta;
            u.massgebend = (q[0].as_str().unwrap_or_default().into(), art.clone());
        }
    }
    if u.eta > 1. && u.gruende.is_empty() {
        u.gruende.push(format!(
            "{} · {} überschritten",
            u.massgebend.0, u.massgebend.1
        ));
    }
    if u.faelle.is_empty() {
        u.gruende.push("Kein auswertbarer Fall".into());
    }
    u
}

/// Seiten und Dicke in mm.
type Kandidat = [u32; 3];
fn rund(m: f64, raster: u32) -> u32 {
    ((m * 1000. / f64::from(raster) - 1e-6).ceil().max(1.) as u32) * raster
}
fn volumen(k: &Kandidat) -> u64 {
    k.iter().map(|x| u64::from(*x)).product()
}
/// Alle Kandidaten nach Betonvolumen. Bei Gleichstand zuerst der dünnere,
/// dann der gedrungenere Grundriss.
pub(super) fn kandidaten(st: &Stelle, tiefe: f64, luft: f64) -> Vec<Kandidat> {
    let bis = ((tiefe.min(luft) * 1000. + 1e-6) / f64::from(RASTER_DICKE)).floor() as u32;
    let mut grundrisse = BTreeSet::new();
    let [cx, cy] = st.fuss;
    if st.streifen {
        let laenge = (cx * 1000.).round() as u32;
        let ab = rund(
            cy + 2. * f64::from(RASTER_STREIFEN) / 1000.,
            RASTER_STREIFEN,
        );
        for b in (ab..=STREIFEN_BIS).step_by(RASTER_STREIFEN as usize) {
            grundrisse.insert([laenge, b]);
        }
    } else {
        for i in 1..=SEITE_BIS / RASTER_STREIFEN {
            let u = f64::from(i * RASTER_STREIFEN) / 1000.;
            for [fx, fy] in FORMEN {
                let k = [
                    rund(cx + 2. * u * fx, RASTER_SEITE),
                    rund(cy + 2. * u * fy, RASTER_SEITE),
                ];
                if k[0].max(k[1]) <= SEITE_BIS {
                    grundrisse.insert(k);
                }
            }
        }
    }
    let mut alle: Vec<Kandidat> = grundrisse
        .into_iter()
        // Anwendungsgrenze des vorhandenen Nachweises: Tiefe ≤ 3 × kleinere Seite.
        .filter(|k| tiefe * 1000. <= 3. * f64::from(k[0].min(k[1])))
        .flat_map(|[x, y]| (DICKE_AB / RASTER_DICKE..=bis).map(move |d| [x, y, d * RASTER_DICKE]))
        .collect();
    alle.sort_by_key(|k| (volumen(k), k[2], k[0].abs_diff(k[1]), k[0]));
    alle
}
/// Eingabe des geotechnischen Nachweises für einen Kandidaten.
fn eingabe(
    g: &Grundlage,
    st: &Stelle,
    faelle: &[Fall],
    id: &str,
    run: &str,
    k: &Kandidat,
) -> Eingabe {
    let m = |x: u32| f64::from(x) / 1000.;
    let mut ort = g.f.ort;
    if !g.eigen {
        ort = [st.mitte[0], st.mitte[1], g.f.ort[2]];
    }
    // Die Streifenlänge folgt der Wand, nicht dem Millimeterraster.
    let bx = if st.streifen { st.fuss[0] } else { m(k[0]) };
    Eingabe {
        fundamente: vec![Fundament {
            id: id.into(),
            ort,
            winkel: st.winkel,
            bx,
            by: m(k[1]),
            dicke: m(k[2]),
            knoten: st.knoten.clone(),
            bindung: run.into(),
            faelle: faelle.to_vec(),
            stand: String::new(),
            ..g.f.clone()
        }],
        ..g.kopf.clone()
    }
}
/// Übergabe an die Fundamentbewehrung, wie beim Einlesen eines Berichts.
pub(super) fn uebergabe(
    f: &Fundament,
    st: &Stelle,
    faelle: &[Value],
) -> R<(Mass, Vec<Einwirkung>)> {
    let lies = |v: &Value| -> R<Vec<f64>> {
        v.as_array()
            .map(|v| v.iter().filter_map(Value::as_f64).collect())
            .ok_or_else(|| "Unvollständige Einwirkung aus dem Nachweis der Gründung.".into())
    };
    let feld = |v: Vec<f64>| -> R<[f64; 3]> {
        v.try_into()
            .map_err(|_| "Gewichte oder Faktoren unvollständig.".to_string())
    };
    let mut l = vec![];
    for q in faelle {
        let art = q["kind"].as_str().unwrap_or_default();
        if !matches!(art, "ULS_STR" | "SLS_CHAR" | "SLS_FREQ" | "SLS_QP") {
            continue;
        }
        let name = q["name"].as_str().unwrap_or_default();
        let ein = f
            .faelle
            .iter()
            .find(|a| a.name == name)
            .ok_or("Fallangaben fehlen.")?;
        l.push(Einwirkung {
            name: name.into(),
            art: art.into(),
            beleg: format!("{} · {}", ein.situation, ein.quelle),
            aktion: lies(&q["atBaseLocal"])?
                .try_into()
                .map_err(|_| "Sechs Komponenten der Sohlenkraft erforderlich.")?,
            wasser_mm: if ein.trocken {
                0.
            } else {
                1000. * ein.gw.unwrap_or_default()
            },
            faktoren: feld(lies(&q["factors"])?)?,
            kombination: ein.fall.clone(),
            gewichte: feld(lies(&q["concreteCoverUpliftKN"])?)?,
            druck: q["netCompressionKN"]
                .as_f64()
                .ok_or("Sohldruckkraft fehlt.")?,
        });
    }
    let (s, c) = f.winkel.to_radians().sin_cos();
    let [dx, dy] = [st.mitte[0] - f.ort[0], st.mitte[1] - f.ort[1]].map(|x| 1000. * x);
    let mut fuss = st.fuss.map(|x| 1000. * x);
    if st.streifen {
        // Die Wand endet am Streifenrand. Die Rechnung verlangt einen positiven
        // Abstand, die beiden Stirnseiten gehen nicht in den Nachweis ein.
        fuss[0] -= 1.;
    }
    Ok((
        Mass {
            ort: f.ort,
            winkel: f.winkel,
            b: [1000. * f.bx, 1000. * f.by],
            h: 1000. * f.dicke,
            c: fuss,
            mitte: [c * dx + s * dy, c * dy - s * dx],
            tiefe: 1000. * f.tiefe,
            beton: f.beton,
            erde: f.erde,
            satt: f.satt,
            wasser: f.wasser,
            boden: format!("{} · {}", f.gutachten, f.annahmen),
            wand: st.streifen,
        },
        l,
    ))
}
fn bewehrungsvorlage(
    a: &Auftrag,
    g: &Grundlage,
    teil: &str,
    id: &str,
) -> Result<Vorlage, Vec<String>> {
    let akte = a.stand.bewehrung.as_ref().ok_or_else(|| {
        vec![
            "Fundamentbewehrung · Beton, Betonstahl, Betondeckung und Belege fehlen im Fachstand."
                .to_string(),
        ]
    })?;
    let v = akte
        .daten
        .fundamentvorlage(&[id, &g.f.id, teil])
        .map_err(|e| vec![e])?;
    let fehlt = v.fehlt(&g.kopf.land, &g.kopf.region);
    if fehlt.is_empty() {
        Ok(v)
    } else {
        Err(fehlt)
    }
}

pub(super) fn suchen(a: &Auftrag, teil: &Körper, st: &Stelle) -> Vorschlag {
    let ende = |offen: Vec<String>| Vorschlag {
        bauteil: teil.id.clone(),
        nachweis: FLACHGRUENDUNG,
        offen,
        ..Default::default()
    };
    let g = match grundlage(a, teil, st) {
        Ok(g) => g,
        Err(e) => return ende(vec![e]),
    };
    let mangel = fehlt(&g, st);
    if !mangel.is_empty() {
        return ende(mangel);
    }
    let faelle = match entfalten(&g.f, a.netz) {
        Ok(f) => f,
        Err(e) => return ende(vec![e]),
    };
    let id = if g.eigen {
        g.f.id.clone()
    } else {
        format!("{} · Fundament", teil.id)
    };
    let (vorlage, mut offen) = match bewehrungsvorlage(a, &g, &teil.id, &id) {
        Ok(v) => (Some(v), vec![]),
        Err(e) => (None, e),
    };
    anfuegen(&mut offen, st.offen.iter().cloned());
    // Etwa außergewöhnliche Kombinationen ohne Situation zum Baugrund. Der
    // häufige GZG ist für die Fundamentbemessung nicht zwingend.
    for d in a.netz.design.iter().filter(|d| d.kind != "SLS_FREQ") {
        if !faelle.iter().any(|q| q.art.klasse() == d.kind) {
            anfuegen(
                &mut offen,
                [format!(
                    "{} · Der Gebäudelauf enthält {}. Dafür fehlt eine Situation zum Baugrund.",
                    g.f.id, d.kind
                )],
            );
        }
    }

    let alle = kandidaten(st, g.f.tiefe, st.mitte[2] - g.f.ort[2]);
    let mut geprueft = 0;
    let mut heiss: Option<Fall> = None;
    let mut grund = "Kein Kandidat innerhalb der Suchgrenzen und der Anwendungsgrenze Tiefe ≤ 3 × kleinere Seite.".to_string();
    let mut treffer: Option<(Eingabe, Urteil, Option<Befund>)> = None;
    for k in &alle {
        geprueft += 1;
        // Der Fall, an dem der vorige Kandidat gescheitert ist, zuerst allein.
        // Scheitert er wieder, ist der Kandidat ohne die übrigen Fälle erledigt.
        if let Some(q) = &heiss {
            let u = beurteilen(a, &eingabe(&g, st, std::slice::from_ref(q), &id, a.run, k));
            if let Some(m) = u.gruende.into_iter().next() {
                grund = m;
                continue;
            }
        }
        let e = eingabe(&g, st, &faelle, &id, a.run, k);
        let u = beurteilen(a, &e);
        if u.sperre {
            offen.splice(0..0, u.gruende);
            let mut v = ende(offen);
            v.geprueft = geprueft;
            return v;
        }
        if let Some(m) = u.gruende.first() {
            grund = m.clone();
            heiss = u.schlecht.and_then(|i| faelle.get(i)).cloned();
            continue;
        }
        let Some(v) = &vorlage else {
            treffer = Some((e, u, None));
            break;
        };
        let b = match uebergabe(&e.fundamente[0], st, &u.faelle) {
            Ok((m, l)) => v.waehlen(&m, &l),
            Err(m) => Befund {
                gruende: vec![m],
                ..Default::default()
            },
        };
        if b.wahl.is_some() {
            treffer = Some((e, u, Some(b)));
            break;
        }
        if let Some(m) = b.gruende.into_iter().next() {
            grund = m;
        }
    }
    let Some((e, u, b)) = treffer else {
        let mut v = ende(vec![format!(
            "Kein ausreichendes Fundament unter {geprueft} Kandidaten. Größter Kandidat: {grund}"
        )]);
        anfuegen(&mut v.offen, offen);
        v.geprueft = geprueft;
        return v;
    };
    let f = &e.fundamente[0];
    let alt = g.eigen.then_some(&g.f);
    let vorher = |x: fn(&Fundament) -> String| alt.map(x);
    let meter = |x: f64| format!("{x:.3}").replace('.', ",");
    let art = if st.streifen {
        "Streifenfundament"
    } else {
        "Einzelfundament"
    };
    let mut v = Vorschlag {
        bauteil: teil.id.clone(),
        nachweis: FLACHGRUENDUNG,
        geprueft,
        ausnutzung: Some(u.eta),
        massgebend: Some(u.massgebend.clone()),
        // Kein Querschnitt des Bauteils selbst, deshalb ohne `im_modell`. Die Werte
        // für ein neues Fundament in PLAN stehen vollständig in den Angaben.
        angaben: vec![
            angabe(
                "Fundamentart",
                alt.map(|_| art.into()),
                art.into(),
                "",
                false,
            ),
            angabe(
                "Fundamentlänge",
                vorher(|f| mm(f.bx)),
                mm(f.bx),
                "mm",
                false,
            ),
            angabe(
                "Fundamentbreite",
                vorher(|f| mm(f.by)),
                mm(f.by),
                "mm",
                false,
            ),
            angabe(
                "Fundamentdicke",
                vorher(|f| mm(f.dicke)),
                mm(f.dicke),
                "mm",
                false,
            ),
        ],
        ..Default::default()
    };
    for (i, name) in ["Sohlenmitte X", "Sohlenmitte Y", "Sohle Z"]
        .into_iter()
        .enumerate()
    {
        v.angaben.push(angabe(
            name,
            alt.map(|f| meter(f.ort[i])),
            meter(f.ort[i]),
            "m",
            false,
        ));
    }
    v.angaben.push(angabe(
        "Drehwinkel",
        alt.map(|f| meter(f.winkel)),
        meter(f.winkel),
        "°",
        false,
    ));
    let mit_beton = b.is_some();
    if let Some(b) = b {
        anfuegen(&mut offen, b.offen);
        if let Some(w) = b.wahl {
            v.angaben.push(angabe(
                "Stabenden unten",
                None,
                if w.endhaken {
                    "Winkelhaken 90°"
                } else {
                    "Gerade"
                }
                .into(),
                "",
                false,
            ));
            for (name, phi, s) in w.lagen {
                v.angaben.push(angabe(
                    &format!("Bewehrung {}", name.to_lowercase()),
                    None,
                    format!("Ø {phi} / {s}"),
                    "mm",
                    false,
                ));
            }
            if w.ausnutzung > u.eta {
                v.ausnutzung = Some(w.ausnutzung);
                v.massgebend = Some(w.massgebend);
            }
        }
    }
    anfuegen(&mut offen, u.offen);
    if let Some(alle) = &a.stand.gruendung {
        anfuegen(
            &mut offen,
            lage::mit_bestand(f, alle, a.stand.pfahlgruppe.as_ref()),
        );
    }
    v.offen = offen;
    v.quellen = quellen(a, &g, st, f, &alle);
    if mit_beton {
        v.quellen.push("Querkraft im Abstand d vom Stützen- oder Wandrand nach EC2 6.2.1 (8), am Rand zusätzlich die Druckstrebe nach Gleichung 6.5. In der Fundamentbewehrung dieselbe Einstellung wählen".into());
    }
    v.eingabe = serde_json::to_value(&e).unwrap_or_default();
    v
}
fn quellen(
    a: &Auftrag,
    g: &Grundlage,
    st: &Stelle,
    f: &Fundament,
    alle: &[Kandidat],
) -> Vec<String> {
    let mut q = vec![
        format!("Baugrund · {} · {} · {}", g.kopf.ausgabe, g.f.id, g.f.gutachten),
        format!(
            "Suchraster ohne Normbezug · {} Kandidaten nach Betonvolumen, Dicke ab {DICKE_AB} mm in Schritten von {RASTER_DICKE} mm, Seiten in Schritten von {} mm bis {} mm",
            alle.len(),
            if st.streifen { RASTER_STREIFEN } else { RASTER_SEITE },
            if st.streifen { STREIFEN_BIS } else { SEITE_BIS },
        ),
        "Sohlenhöhe, Gründungstiefe, Grundwasser, Situationen und Beiwerte unverändert aus dem Eintrag zum Baugrund".into(),
        format!("Auflagerkräfte aus Lauf {} an {} Lagerknoten", a.run, st.knoten.len()),
        "Grundstücksgrenze und Nachbarfundamente prüft erst der Lagevergleich aller Vorschläge".into(),
    ];
    if f.faelle.iter().any(|f| f.boden == Boden::Gutachten) {
        q.push("Bruttowiderstand nur im eingegebenen Geltungsbereich des Gutachtens für Sohlenmaße, Einbindetiefe und Lastneigung".into());
    }
    if f.faelle.iter().any(|f| f.bezug == Bezug::Basis) {
        q.push(
            "GEO-Laststellungen wie im Eintrag zum Baugrund. Vollständigkeit fachlich prüfen"
                .into(),
        );
    }
    if st.vergeben > 0 {
        q.push(format!(
            "{} Lagerknoten am Fuß liegen auch an einem anderen Bauteil und zählen nur dort",
            st.vergeben
        ));
    }
    if st.streifen {
        q.push("Streifen als starres Rechteck unter der ganzen Wand. Längsbewehrung nur als Querbewehrungsanteil, Durchstanzen an Wandenden und Wandecken gesondert".into());
    }
    if a.stand.system.norm.as_ref().is_some_and(|n| n.probe) {
        q.push("Synthetische Einwirkungen im Gebäudelauf. Kein Projektlastnachweis".into());
    }
    q
}
