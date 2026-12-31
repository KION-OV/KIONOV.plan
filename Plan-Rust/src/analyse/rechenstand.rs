//! RECH-01 · Gemeinsamer Projektstand für die Entwurfsrechnungen.
//!
//! Das Rechenmodell zerlegt die bisherige Transmissionsrechnung `thermal` in
//! Rechenschritte mit eigenen Eingaben. Beide Wege summieren nach stabilen
//! Bauteilschlüsseln. Eine geänderte Dämmstärke
//! betrifft nur ihre Variante, eine geänderte Raumtemperatur nur Gradstunden
//! und Energie, ein geändertes Fenster auch das Besonnungsraster.
use super::*;
use crate::rechnung::{
    Art, Ausgabe, Eingabe, Herkunft, Rechenmodell, Rechenstand, Verfahren, Werte, Zustand,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const REGEL: (&str, &str) = ("KIONOV.plan Entwurfsrechnung ohne Nachweis", SCHEMA);
const TRANSMISSION: (&str, u32) = ("Hüllflächen und Leitwerte", 2);
const VARIANTE: (&str, u32) = ("Außenwand mit Dämmvariante", 1);
const GRADSTUNDEN: (&str, u32) = ("Gradstunden im Zeitfenster", 1);
const ENERGIE: (&str, u32) = ("Transmissionsenergie", 1);
const ANSCHLUSS: (&str, u32) = ("Anschlusslängen", 2);
const ANSCHLUSS_SUMME: (&str, u32) = ("Summe der Anschlusslängen", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    sonne::VERFAHREN[0],
    sonne::VERFAHREN[1],
    sonne::VERFAHREN[2],
    stroemung::VERFAHREN,
    stroemung::VERFAHREN_B,
    // V1 aus früheren Studien verwendet nummerierte Eingaben. Die
    // Summenfunktionen können auch diese archivierten Schlüssel lesen.
    Verfahren {
        name: TRANSMISSION.0,
        version: 1,
        rechne: transmission,
    },
    Verfahren {
        name: ANSCHLUSS.0,
        version: 1,
        rechne: anschluesse,
    },
    Verfahren {
        name: TRANSMISSION.0,
        version: TRANSMISSION.1,
        rechne: transmission,
    },
    Verfahren {
        name: VARIANTE.0,
        version: VARIANTE.1,
        rechne: variante,
    },
    Verfahren {
        name: GRADSTUNDEN.0,
        version: GRADSTUNDEN.1,
        rechne: gradstunden,
    },
    Verfahren {
        name: ENERGIE.0,
        version: ENERGIE.1,
        rechne: energie,
    },
    Verfahren {
        name: ANSCHLUSS.0,
        version: ANSCHLUSS.1,
        rechne: anschluesse,
    },
    Verfahren {
        name: ANSCHLUSS_SUMME.0,
        version: ANSCHLUSS_SUMME.1,
        rechne: anschluss_summe,
    },
];

fn stand(data: &impl Serialize) -> String {
    hash(data)[..16].to_string()
}
// Dieselbe feste Summenfolge auch für die Gegenrechnung. Wände können
// mehrere Abschnitte haben, eine Öffnung mehrere Teilflächen.
pub(super) fn abschnitt(f: &huelle::Face) -> String {
    hash(&(&f.token, f.a, f.b))
}
pub(super) fn decke(m: &Model, d: &huelle::Deck) -> String {
    hash(&(&m.zones[d.from].id, d.top))
}

pub(super) const FACH: &str = "analyse";

pub(super) fn planmodell(d: &Doc, b: &Book) -> Model {
    let mut m = Model::from_plan(d, b);
    m.teilwaende_zuordnen();
    m
}

/// Bei einer unvollständigen Gruppe nur die tatsächlich belegten
/// Parameter eintragen. Das jeweilige Verfahren benennt fehlende Werte.
pub(super) fn parameter(
    r: &mut Rechenmodell,
    keys: &mut Vec<String>,
    s: &Settings,
    gruppe: usize,
    index: usize,
    key: &str,
) {
    let g = &s.groups[gruppe];
    if g.source.trim().is_empty() || g.version.trim().is_empty() || s.check(gruppe, false).is_err()
    {
        return;
    }
    if let Some(v) = g.values.get(index).and_then(|v| v.number) {
        let quelle = format!("{} · {}", g.source.trim(), g.version.trim());
        r.eingabe(
            key,
            Eingabe::neu(Art::Randbedingung, v, DATA[gruppe].1[index].1, key, &quelle),
        );
        keys.push(key.into());
    }
}

pub(super) fn lauf<'a>(r: &'a Rechenstand, key: &str) -> Result<&'a crate::rechnung::Lauf, String> {
    match r.zustand(key) {
        Some(Zustand::Fehler { meldung }) => Err(meldung.clone()),
        _ => r
            .ergebnisse
            .get(key)
            .and_then(|e| e.gueltig())
            .ok_or_else(|| format!("{key} · Bitte neu berechnen.")),
    }
}

fn projekt(m: &Model, s: &Settings, d: &Doc, b: &Book) -> Rechenmodell {
    // Fehlende oder fehlerhafte Hüllgrundlagen dürfen weder ein altes
    // Hüllergebnis aktiv halten noch ein bestätigtes Netz sperren.
    let mut r = modell(m, s).unwrap_or_else(|_| {
        let mut r = grundlage(m);
        nutzung(&mut r, s);
        r
    });
    sonne::ergaenzen(&mut r, m, s, d, b);
    stroemung::ergaenzen(&mut r, s, d, b);
    r
}

pub(super) fn berechnen(
    stand: &mut Rechenstand,
    m: &Model,
    s: &Settings,
    d: &Doc,
    b: &Book,
) -> Result<(), String> {
    stand.uebernehme(projekt(m, s, d, b))?;
    stand.rechne_im_projekt(VERFAHREN)?;
    Ok(())
}

/// Beim Bearbeiten und Öffnen nur die Eingaben vergleichen, nie rechnen.
pub(super) fn abgleichen(
    stand: &mut Rechenstand,
    m: &Model,
    s: &Settings,
    d: &Doc,
    b: &Book,
) -> Result<(), String> {
    if !stand.modell.schritte.is_empty() {
        stand.uebernehme(projekt(m, s, d, b))?;
    }
    Ok(())
}

pub(crate) fn nachfuehren(d: &Doc, b: &mut Book) {
    if !b.rechenstaende.enthaelt(FACH) {
        return;
    }
    // Unbekannte Fassungen weder ersetzen noch als gültig ausgeben.
    let Ok(mut stand) = Rechenstand::aus_projekt(b, FACH) else {
        return;
    };
    let m = planmodell(d, b);
    if abgleichen(&mut stand, &m, &b.analysis, d, b).is_ok() {
        let _ = stand.auswahl_sichern(b, FACH);
    }
}

fn grundlage(m: &Model) -> Rechenmodell {
    Rechenmodell {
        fachmodell: Some(Herkunft {
            objekt: m.projekt.clone(),
            stand: format!("{} · {}", m.revision.trim(), m.fingerprint),
        }),
        ..Default::default()
    }
}

/// Fachmodell und Analyseeingaben als Rechenmodell.
pub(super) fn modell(m: &Model, s: &Settings) -> Result<Rechenmodell, String> {
    if !m.gaps.is_empty() || m.zones.is_empty() {
        return Err("Zuerst die offenen Stellen im Zonenmodell prüfen.".into());
    }
    let fixed = m.assigned_u()?;
    let mut r = grundlage(m);
    // Dokumentierte Werte nur mit Quelle und Version, wie in `thermal`.
    let quelle = |k: usize| {
        let g = &s.groups[k];
        let t = format!("{} · {}", g.source.trim(), g.version.trim());
        t.chars().take(192).collect::<String>()
    };
    let doc_ok = |k: usize| {
        let g = &s.groups[k];
        !g.source.trim().is_empty() && !g.version.trim().is_empty()
    };
    let wert = |k: usize, i: usize| s.groups[k].values.get(i).and_then(|v| v.number);
    let gruppe0 = !(fixed.is_empty() && s.check(0, true).is_err()) && doc_ok(0);
    let dokumentiert = |i: usize, art: Art| -> Option<Eingabe> {
        let (_, unit, ..) = DATA[0].1[i];
        let feld = [
            "lambda",
            "restwiderstand",
            "daemmung_a",
            "daemmung_b",
            "u_fenster",
            "u_tuer",
            "u_boden",
            "u_dach",
        ][i];
        let v = wert(0, i).filter(|_| gruppe0)?;
        Some(Eingabe::neu(
            art,
            v,
            unit,
            &format!("huelle/{feld}"),
            &quelle(0),
        ))
    };
    let gebunden = |key: &str, objekt: &str| -> Option<Eingabe> {
        let u = *fixed.get(key)?;
        let spec = m.parts.get(key)?;
        Some(
            Eingabe::neu(Art::Kennwert, u, "W/(m²K)", objekt, &stand(spec)).mit_material(
                &spec.part.id,
                &format!("{} · {}", spec.part.revision, stand(spec)),
            ),
        )
    };
    use crate::library::components::{deck, door, wall, window};
    let tokens = m.trace.kennungen();
    let token = |id: u32| {
        tokens
            .get(&id)
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("item/{id}"))
    };
    let mut pauschal = 0.;
    let mut wand = 0.;
    for f in m.faces.iter().filter(|f| f.to.is_none()) {
        let teil = abschnitt(f);
        let k = format!("e{teil}-aussenwand");
        if r.eingaben.contains_key(&format!("{k}/wand")) {
            return Err("Wandabschnitt nicht eindeutig. Zonen prüfen.".into());
        }
        let quelle_f = token(f.wall);
        let geo = stand(&(f.a, f.b, f.gross, f.opaque));
        r.eingabe(
            format!("{k}/wand"),
            Eingabe::neu(Art::Geometrie, f.opaque, "m²", &quelle_f, &geo),
        );
        wand += f.opaque;
        match gebunden(&wall(f.wall, true), &quelle_f) {
            Some(u) => r.eingabe(format!("{k}/u"), u),
            None => pauschal += f.opaque,
        }
        for o in &f.openings {
            let quelle_o = token(o.id);
            let k = format!("e{teil}-fenster_tuer-{}", hash(&o.token));
            if r.eingaben.contains_key(&format!("{k}/breite")) {
                return Err("Öffnungsabschnitt nicht eindeutig. Zuordnung prüfen.".into());
            }
            let glas = o.kind == crate::kern::Kind::Window;
            let geo = stand(&(o.a, o.b, o.sill, o.height));
            r.eingabe(
                format!("{k}/{}", if glas { "fenster" } else { "tuer" }),
                Eingabe::neu(Art::Geometrie, o.area, "m²", &quelle_o, &geo),
            );
            if let Some((_, item)) = m.trace.bauteil(&quelle_o) {
                let breite = item.a.dist(item.b);
                r.eingabe(
                    format!("{k}/breite"),
                    Eingabe::neu(Art::Geometrie, breite, "m", &quelle_o, &stand(&breite)),
                );
            }
            let key = if glas { window(o.id) } else { door(o.id) };
            if let Some(u) = gebunden(&key, &quelle_o)
                .or_else(|| dokumentiert(if glas { 4 } else { 5 }, Art::Kennwert))
            {
                r.eingabe(format!("{k}/u"), u);
            }
        }
    }
    for d in m
        .horizontal
        .iter()
        .filter(|d| d.to.is_none() && !d.junction)
    {
        let k = format!("ez{}", decke(m, d));
        let z = &m.zones[d.from].id;
        if r.eingaben.contains_key(&format!("{k}/boden"))
            || r.eingaben.contains_key(&format!("{k}/dach"))
        {
            return Err("Deckenabschnitt nicht eindeutig. Raumzuordnung prüfen.".into());
        }
        let seite = if d.top { "oben" } else { "unten" };
        let objekt = if d.top && m.zones[d.from].floor + 1 == m.shell.levels.len() {
            m.shell
                .boundary
                .insulated_roof
                .as_ref()
                .map(|id| format!("koerper/{id}"))
        } else {
            None
        }
        // Die Raumkennung kann alle Wandtoken der Kontur enthalten.
        // Vollständig prüfen, ohne die Herkunft am Feldlimit abzuschneiden.
        .unwrap_or_else(|| format!("zone/{}/{seite}", hash(z)));
        r.eingabe(
            format!("{k}/{}", if d.top { "dach" } else { "boden" }),
            Eingabe::neu(Art::Geometrie, d.area, "m²", &objekt, &stand(&d.area)),
        );
        if let Some(u) = gebunden(&deck(z, None, d.top), &objekt)
            .or_else(|| dokumentiert(if d.top { 7 } else { 6 }, Art::Kennwert))
        {
            r.eingabe(format!("{k}/u"), u);
        }
    }
    r.eingabe(
        "bauteile/zugeordnet",
        Eingabe::neu(
            Art::Kennwert,
            fixed.len() as f64,
            "1",
            "bibliothek/zuordnungen",
            &stand(&fixed.len()),
        ),
    );
    let mut flaechen: Vec<String> = r.eingaben.keys().cloned().collect();
    flaechen.sort();
    r.schritt(
        "transmission",
        TRANSMISSION,
        REGEL,
        flaechen,
        &[
            ("wand", "m²"),
            ("fenster", "m²"),
            ("tuer", "m²"),
            ("boden", "m²"),
            ("dach", "m²"),
            ("h_wand_gebunden", "W/K"),
            ("wand_pauschal", "m²"),
            ("h_sonst", "W/K"),
            ("gebunden", "1"),
            ("zugeordnet", "1"),
        ],
    );
    // Dämmvarianten. Bei vollständig zugeordneten Außenwänden ohne Stoffwerte.
    let bound = pauschal <= 1e-10 && wand > 0.;
    if !bound {
        for (i, key) in [(0usize, "huelle/lambda"), (1, "huelle/restwiderstand")] {
            if let Some(e) = dokumentiert(i, Art::Kennwert) {
                r.eingabe(key, e);
            }
        }
    }
    for (variante, i) in [("a", 2usize), ("b", 3)] {
        let key = format!("huelle/daemmung_{variante}");
        let mut eingaben: Vec<String> = [
            "h_wand_gebunden",
            "wand_pauschal",
            "h_sonst",
            "wand",
            "gebunden",
        ]
        .iter()
        .map(|n| format!("transmission.{n}"))
        .collect();
        if !bound {
            if let Some(e) = dokumentiert(i, Art::Annahme) {
                r.eingabe(key.clone(), e);
            }
            // Fehlende Stoffwerte meldet das Verfahren beim Rechnen.
            for k in [
                "huelle/lambda".to_string(),
                "huelle/restwiderstand".into(),
                key,
            ] {
                if r.eingaben.contains_key(&k) {
                    eingaben.push(k);
                }
            }
        }
        r.schritt(
            &format!("variante_{variante}"),
            VARIANTE,
            REGEL,
            eingaben,
            &[("mm", "mm"), ("u_wand", "W/(m²K)"), ("h", "W/K")],
        );
    }
    nutzung(&mut r, s);
    for v in ["a", "b"] {
        r.schritt(
            &format!("energie_{v}"),
            ENERGIE,
            REGEL,
            vec![format!("variante_{v}.h"), "gradstunden.kh".into()],
            &[("kwh", "kWh")],
        );
    }
    // Anschlüsse aus der gemeinsamen Bibliothek, getrennt nach Gruppe.

    let mut gruppen: [Vec<String>; 3] = Default::default();
    for l in &m.joints.lines {
        let g = l.kind.group().clamp(1, 3) - 1;

        let art = serde_json::to_value(l.kind)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_else(|| "linie".into());
        // Bauteilschlüssel der Bibliothek auf die PLAN-Identität abbilden.
        let teile: Vec<_> = l
            .parts
            .iter()
            .map(|p| match p.split_once('-') {
                Some(("W" | "I" | "F" | "T", id)) => {
                    id.parse().map(&token).unwrap_or_else(|_| p.clone())
                }
                Some(("D" | "B" | "R", _)) => format!("decke/{}", hash(p)),
                _ => p.clone(),
            })
            .collect();
        let quelle = if g == 2 { teile.last() } else { teile.first() }
            .cloned()
            .unwrap_or_else(|| format!("storey/{}", m.shell.levels[l.floor].id));
        let lage = (l.a, l.b);
        let abschnitt = match l.kind {
            crate::library::joints::Kind::Head
            | crate::library::joints::Kind::DoorHead
            | crate::library::joints::Kind::Sill
            | crate::library::joints::Kind::Threshold => None,
            _ => Some(lage),
        };
        let key = format!("anschluss{}/{}/{art}", g + 1, hash(&(&teile, abschnitt)));
        r.eingabe(
            key.clone(),
            Eingabe::neu(
                Art::Geometrie,
                l.metres,
                "m",
                &quelle,
                &stand(&(&teile, lage, l.angle)),
            ),
        );
        gruppen[g].push(key);
    }
    for (g, mut keys) in gruppen.into_iter().enumerate() {
        keys.sort();
        r.schritt(
            &format!("anschluesse_{}", g + 1),
            ANSCHLUSS,
            REGEL,
            keys,
            &[("laenge", "m"), ("anzahl", "1")],
        );
    }
    r.schritt(
        "anschluesse",
        ANSCHLUSS_SUMME,
        REGEL,
        (1..=3).map(|g| format!("anschluesse_{g}.laenge")).collect(),
        &[("laenge", "m")],
    );
    Ok(r)
}

fn nutzung(r: &mut Rechenmodell, s: &Settings) {
    // Nutzung und Klima.
    for (k, i, key, art) in [
        (1usize, 0usize, "nutzung/raumtemperatur", Art::Randbedingung),
        (1, 1, "nutzung/stunden", Art::Annahme),
        (2, 0, "klima/aussen", Art::Randbedingung),
        (2, 1, "klima/tage", Art::Annahme),
    ] {
        if s.check(k, true).is_ok() {
            if let Some(v) = s.groups[k].values.get(i).and_then(|v| v.number) {
                let (_, unit, ..) = DATA[k].1[i];
                r.eingabe(
                    key,
                    Eingabe::neu(
                        art,
                        v,
                        unit,
                        key,
                        &format!(
                            "{} · {}",
                            s.groups[k].source.trim(),
                            s.groups[k].version.trim()
                        ),
                    ),
                );
            }
        }
    }
    let gs: Vec<String> = [
        "nutzung/raumtemperatur",
        "nutzung/stunden",
        "klima/aussen",
        "klima/tage",
    ]
    .into_iter()
    .filter(|k| r.eingaben.contains_key(*k))
    .map(String::from)
    .collect();
    r.schritt("gradstunden", GRADSTUNDEN, REGEL, gs, &[("kh", "Kh")]);
}

fn transmission(w: &Werte) -> Result<Ausgabe, String> {
    let (mut wand, mut tuer, mut fenster, mut boden, mut dach) = (0., 0., 0., 0., 0.);
    let (mut gebunden, mut pauschal, mut sonst) = (0., 0., 0.);
    let mut elemente = BTreeSet::new();
    for k in w.schluessel() {
        if let Some((e, art)) = k.split_once('/') {
            if e.starts_with('e') && !matches!(art, "u" | "breite") {
                elemente.insert((e.to_string(), art.to_string()));
            }
        }
    }
    for (e, art) in elemente {
        let a = w.get(&format!("{e}/{art}"), "m²")?;
        let u = w.optional(&format!("{e}/u"), "W/(m²K)")?;
        match art.as_str() {
            "wand" => {
                wand += a;
                match u {
                    Some(u) => gebunden += a * u,
                    None => pauschal += a,
                }
            }
            _ => {
                let u =
                    u.ok_or_else(|| format!("{e}/u · U-Wert fehlt. Quelle und Version ergänzen."))?;
                match art.as_str() {
                    "fenster" => fenster += a,
                    "tuer" => tuer += a,
                    "dach" => dach += a,
                    "boden" => boden += a,
                    _ => return Err(format!("{e}/{art} · unbekannte Fläche.")),
                }
                sonst += a * u;
            }
        }
    }
    let bound = pauschal <= 1e-10 && wand > 0.;
    let mut out = Ausgabe::default();
    out.wert("wand", wand)
        .wert("fenster", fenster)
        .wert("tuer", tuer)
        .wert("boden", boden)
        .wert("dach", dach)
        .wert("h_wand_gebunden", gebunden)
        .wert("wand_pauschal", pauschal)
        .wert("h_sonst", sonst)
        .wert("gebunden", if bound { 1. } else { 0. })
        .wert("zugeordnet", w.get("bauteile/zugeordnet", "1")?);
    if wand <= 0. {
        out.warnung("Keine Außenwandfläche erkannt.");
    }
    Ok(out)
}

fn variante(w: &Werte) -> Result<Ausgabe, String> {
    let bound = w.get("transmission.gebunden", "1")? == 1.;
    let mut mm = 0.;
    let (lambda, res) = if bound {
        (1., 1.)
    } else {
        let key = w
            .schluessel()
            .find(|k| k.starts_with("huelle/daemmung_"))
            .ok_or("Dämmstärke mit Quelle und Version ergänzen.")?
            .to_string();
        mm = w.get(&key, "mm")?;
        (
            w.get("huelle/lambda", "W/(m·K)")?,
            w.get("huelle/restwiderstand", "m²K/W")?,
        )
    };
    let linked = w.get("transmission.h_wand_gebunden", "W/K")?;
    let fallback = w.get("transmission.wand_pauschal", "m²")?;
    let wand = w.get("transmission.wand", "m²")?;
    let sonst = w.get("transmission.h_sonst", "W/K")?;
    let wall_h = linked + fallback / (res + mm * 0.001 / lambda);
    let u = if wand > 0. { wall_h / wand } else { 0. };
    let mut out = Ausgabe::default();
    out.wert("mm", mm)
        .wert("u_wand", u)
        .wert("h", wall_h + sonst)
        .zwischenwert("h_wand", wall_h, "W/K");
    Ok(out)
}

fn gradstunden(w: &Werte) -> Result<Ausgabe, String> {
    let room = w.get("nutzung/raumtemperatur", "°C")?;
    let hours = w.get("nutzung/stunden", "h/d")?;
    let outside = w.get("klima/aussen", "°C")?;
    let days = w.get("klima/tage", "d")?;
    if room <= outside {
        return Err("Für den Verlustfall muss es außen kühler sein.".into());
    }
    let mut out = Ausgabe::default();
    out.wert("kh", (room - outside) * days * hours)
        .zwischenwert("delta", room - outside, "K");
    Ok(out)
}

fn energie(w: &Werte) -> Result<Ausgabe, String> {
    let h = w
        .schluessel()
        .find(|k| k.starts_with("variante_"))
        .ok_or("Variante fehlt.")?
        .to_string();
    let mut out = Ausgabe::default();
    out.wert(
        "kwh",
        w.get(&h, "W/K")? * w.get("gradstunden.kh", "Kh")? * 0.001,
    );
    Ok(out)
}

fn anschluesse(w: &Werte) -> Result<Ausgabe, String> {
    let mut summe = 0.;
    let mut anzahl = 0.;
    let mut arten: BTreeMap<&str, f64> = BTreeMap::new();
    for k in w.schluessel() {
        let m = w.get(k, "m")?;
        summe += m;
        anzahl += 1.;
        *arten.entry(k.rsplit('/').next().unwrap_or(k)).or_default() += m;
    }
    let mut out = Ausgabe::default();
    out.wert("laenge", summe).wert("anzahl", anzahl);
    for (art, m) in arten {
        out.zwischenwert(art, m, "m");
    }
    Ok(out)
}

fn anschluss_summe(w: &Werte) -> Result<Ausgabe, String> {
    let mut summe = 0.;
    for k in w.schluessel() {
        summe += w.get(k, "m")?;
    }
    let mut out = Ausgabe::default();
    out.wert("laenge", summe);
    Ok(out)
}

/// Rechenstand auf den aktuellen Modellstand fortschreiben und nur die
/// veralteten Schritte rechnen. Liefert die ungültig gewordenen Schritte.
#[cfg(test)]
fn fortschreiben(
    stand: &mut Rechenstand,
    m: &Model,
    s: &Settings,
) -> Result<BTreeSet<String>, String> {
    let betroffen = stand.uebernehme(modell(m, s)?)?;
    stand.rechne_im_projekt(VERFAHREN)?;
    Ok(betroffen)
}
#[cfg(test)]
fn frisch(m: &Model, s: &Settings) -> Result<Rechenstand, String> {
    let mut stand = Rechenstand::default();
    fortschreiben(&mut stand, m, s)?;
    Ok(stand)
}

/// Bisherige Ergebnisstruktur aus dem Rechenstand. Dient dem Nachweis, dass
/// der Rechenstand das fachliche Ergebnis von `thermal` nicht verändert.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn heat(stand: &Rechenstand) -> Result<Heat, String> {
    for k in [
        "transmission",
        "gradstunden",
        "variante_a",
        "variante_b",
        "energie_a",
        "energie_b",
    ] {
        match stand.zustand(k) {
            Some(Zustand::Gueltig) => {}
            Some(Zustand::Fehler { meldung }) => return Err(meldung.clone()),
            _ => return Err(format!("{k} ist nicht gültig.")),
        }
    }
    let v = |b: &str| stand.wert(b).ok_or_else(|| format!("{b} fehlt."));
    let variant = |x: &str| -> Result<Variant, String> {
        Ok(Variant {
            mm: v(&format!("variante_{x}.mm"))?,
            u_w_m2k: v(&format!("variante_{x}.u_wand"))?,
            h_w_k: v(&format!("variante_{x}.h"))?,
            energy_kwh: v(&format!("energie_{x}.kwh"))?,
        })
    };
    Ok(Heat {
        bound: v("transmission.gebunden")? == 1.,
        assigned: v("transmission.zugeordnet")? as usize,
        wall: v("transmission.wand")?,
        window: v("transmission.fenster")?,
        door: v("transmission.tuer")?,
        floor: v("transmission.boden")?,
        roof: v("transmission.dach")?,
        degree_hours: v("gradstunden.kh")?,
        variants: [variant("a")?, variant("b")?],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kern::{Item, Kind, Pt};

    fn two() -> Doc {
        let mut d = Doc::default();
        for (x, y, u, v) in [
            (0., 0., 6., 0.),
            (6., 0., 6., 4.),
            (6., 4., 0., 4.),
            (0., 4., 0., 0.),
            (3., 4., 3., 0.),
        ] {
            d.items.push(Item {
                id: d.items.len() as u32 + 1,
                kind: Kind::Wall,
                a: Pt::new(x, y),
                b: Pt::new(u, v),
                height: 3.,
                thick: 0.2,
                ..Default::default()
            });
        }
        d.items.push(Item {
            id: 6,
            kind: Kind::Window,
            a: Pt::new(2., 4.),
            b: Pt::new(1., 4.),
            host: 3,
            sill: 1.,
            height: 1.,
            thick: 0.2,
            ..Default::default()
        });
        d
    }
    fn gleich(m: &Model, s: &Settings) {
        let alt = serde_json::to_value(thermal(m, s).unwrap()).unwrap();
        let neu = serde_json::to_value(heat(&frisch(m, s).unwrap()).unwrap()).unwrap();
        assert_eq!(alt, neu);
    }
    fn menge(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn rechenstand_liefert_bitgleich_das_bisherige_huellergebnis() {
        let b = Book::default();
        gleich(&Model::from_plan(&two(), &b), &Settings::example());
        let mut p = Plan::new(&Default::default());
        p.sample_house();
        p.sample_rooms();
        p.sample_analysis();
        let m = Model::from_plan(&p.doc, &p.book);
        gleich(&m, &p.book.analysis);
        // Zugeordnete Außenwände aus der Bibliothek: gebundener Pfad ohne Stoffwerte.
        let entry = crate::library::Library::examples().remove(0);
        for f in m.faces.iter().filter(|f| f.to.is_none()) {
            let mut spec = crate::detail::Spec::default();
            spec.catalogue = Some(Box::new(entry.clone()));
            p.book.walls.insert(f.wall, spec);
        }
        let m = Model::from_plan(&p.doc, &p.book);
        let h = thermal(&m, &p.book.analysis).unwrap();
        assert!(h.bound && h.assigned > 0);
        gleich(&m, &p.book.analysis);
        let stand = frisch(&m, &p.book.analysis).unwrap();
        let l = stand.ergebnisse["transmission"].lauf.as_ref().unwrap();
        assert!(l.eingaben.values().any(|e| e.material.is_some()));
        let va = stand.ergebnisse["variante_a"].lauf.as_ref().unwrap();
        assert!(!va.eingaben.contains_key("huelle/lambda"));
        // Gleiche Fehlermeldung bei offenem Zonenmodell.
        let mut d = two();
        d.items[0].b.x = 5.8;
        let m = Model::from_plan(&d, &Book::default());
        assert_eq!(
            frisch(&m, &Settings::example()).err(),
            thermal(&m, &Settings::example()).err()
        );
    }

    #[test]
    fn eingabe_aendern_invalidiert_nur_abhaengige_huellergebnisse() {
        let b = Book::default();
        let m = Model::from_plan(&two(), &b);
        let mut s = Settings::example();
        let mut stand = frisch(&m, &s).unwrap();
        assert!(stand
            .ergebnisse
            .values()
            .all(|e| e.zustand == Zustand::Gueltig));
        // Raumtemperatur: nur Gradstunden und beide Energiewerte.
        s.groups[1].values[0].number = Some(22.);
        let vorher = stand.clone();
        let betroffen = stand.uebernehme(modell(&m, &s).unwrap()).unwrap();
        assert_eq!(betroffen, menge(&["energie_a", "energie_b", "gradstunden"]));
        assert_eq!(stand.zustand("transmission"), Some(&Zustand::Gueltig));
        assert_eq!(stand.zustand("anschluesse"), Some(&Zustand::Gueltig));
        assert_eq!(
            stand.zustand("gradstunden"),
            Some(&Zustand::Veraltet {
                ursachen: vec!["nutzung/raumtemperatur".into()]
            })
        );
        assert_eq!(
            stand.rechne(VERFAHREN).unwrap(),
            ["gradstunden", "energie_a", "energie_b"]
        );
        for k in ["transmission", "variante_a", "variante_b", "anschluesse_1"] {
            assert_eq!(stand.ergebnisse[k].lauf, vorher.ergebnisse[k].lauf, "{k}");
        }
        assert_eq!(
            serde_json::to_value(heat(&stand).unwrap()).unwrap(),
            serde_json::to_value(thermal(&m, &s).unwrap()).unwrap()
        );
        // Dämmung A: nur Variante A und ihre Energie.
        s.groups[0].values[2].number = Some(120.);
        assert_eq!(
            fortschreiben(&mut stand, &m, &s).unwrap(),
            menge(&["energie_a", "variante_a"])
        );
        // U-Wert Fenster: Transmission mit beiden Varianten, nicht Gradstunden oder Anschlüsse.
        s.groups[0].values[4].number = Some(1.0);
        assert_eq!(
            fortschreiben(&mut stand, &m, &s).unwrap(),
            menge(&[
                "energie_a",
                "energie_b",
                "transmission",
                "variante_a",
                "variante_b"
            ])
        );
        // Geometrie: breiteres Fenster. Gradstunden bleiben gültig.
        let mut d = two();
        d.items[5].a.x = 2.5;
        let m2 = Model::from_plan(&d, &b);
        let betroffen = fortschreiben(&mut stand, &m2, &s).unwrap();
        assert!(betroffen.contains("transmission"));
        assert!(!betroffen.contains("gradstunden"));
        assert!(!betroffen.contains("anschluesse_1"));
        if m2.joints.lines.iter().any(|l| l.kind.group() == 3) {
            assert!(betroffen.contains("anschluesse_3"));
        }
        assert_eq!(
            serde_json::to_value(heat(&stand).unwrap()).unwrap(),
            serde_json::to_value(thermal(&m2, &s).unwrap()).unwrap()
        );
        assert!((stand.wert("anschluesse.laenge").unwrap() - m2.joints.length()).abs() < 1e-9);
    }

    #[test]
    fn historischer_huelllauf_ist_reproduzierbar_und_freigabe_bleibt_personen_vorbehalten() {
        let m = Model::from_plan(&two(), &Book::default());
        let mut s = Settings::example();
        let mut stand = frisch(&m, &s).unwrap();
        let alt = stand.ergebnisse["energie_a"].lauf.clone().unwrap();
        let alt_heat = serde_json::to_value(thermal(&m, &s).unwrap()).unwrap();
        assert!(stand
            .freigeben(
                "energie_a",
                &crate::rechnung::Akteur::Agent {
                    name: "Lokaler Agent".into()
                },
                "2026-12-17",
                ""
            )
            .is_err());
        stand
            .freigeben(
                "energie_a",
                &crate::rechnung::Akteur::Person {
                    name: "Prüfperson".into(),
                },
                "2026-12-17",
                "",
            )
            .unwrap();
        s.groups[2].values[0].number = Some(0.);
        fortschreiben(&mut stand, &m, &s).unwrap();
        assert!(!stand.ergebnisse["energie_a"].freigegeben());
        let text = serde_json::to_string(&stand).unwrap();
        let geladen: Rechenstand = serde_json::from_str(&text).unwrap();
        geladen.pruefe().unwrap();
        let archiviert = geladen.archiv.iter().find(|l| l.id == alt.id).unwrap();
        assert!(archiviert.freigabe.is_some());
        assert!(crate::rechnung::reproduziere(archiviert, VERFAHREN)
            .unwrap()
            .is_empty());
        assert_eq!(
            archiviert.wert("kwh"),
            alt_heat["variants"][0]["energy_kwh"].as_f64()
        );
        // Der Bericht führt den Rechenstand mit.
        s.mark(&m);
        let run = Run::new(&m, &s, &two(), &Book::default());
        let v: serde_json::Value =
            serde_json::from_str(&report(&m, &s, Some(&run)).unwrap()).unwrap();
        assert_eq!(
            v["results"]["rechenstand"]["Ok"]["ergebnisse"]["transmission"]["zustand"],
            "gueltig"
        );
    }
}
