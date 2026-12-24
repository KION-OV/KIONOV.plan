//! Bodenplatte, Pfahlgruppe und Stützwand. Ihre Steifigkeit steckt im
//! Gebäudelauf. Geprüft wird deshalb der Stand dieses Laufs. Neue Dicken
//! brauchen einen neuen Lauf und werden hier nicht als ausreichend bezeichnet.
use super::{stelle::gleich, *};
use crate::{bettung, pfahlgruppe, stuetzwand as wand};
use serde_json::Value;

fn liste<'a>(v: &'a Value) -> impl Iterator<Item = &'a Value> {
    v.as_array().into_iter().flatten()
}
fn texte(v: &Value) -> Vec<String> {
    liste(v)
        .filter_map(|t| t.as_str().map(String::from))
        .collect()
}
/// Größter Wert mit Lastfall und Nachweis.
#[derive(Default)]
struct Spitze(Option<(f64, String, String)>);
impl Spitze {
    fn wert(&mut self, x: Option<f64>, fall: &str, nachweis: &str) {
        if let Some(x) = x {
            if self.0.as_ref().is_none_or(|(y, ..)| x > *y) {
                self.0 = Some((x, fall.into(), nachweis.into()));
            }
        }
    }
    fn setzen(self, v: &mut Vorschlag) {
        if let Some((x, fall, nachweis)) = self.0 {
            v.ausnutzung = Some(x);
            v.massgebend = Some((fall, nachweis));
            if x > 1. {
                anfuegen(
                    &mut v.offen,
                    ["Der vorhandene Stand reicht nicht aus. Maße ändern und das Gebäude neu rechnen.".into()],
                );
            }
        }
    }
}
fn dicke(teil: &Körper) -> Angabe {
    angabe("Dicke", Some(mm(teil.b)), mm(teil.b), "mm", true)
}

pub(super) fn bodenplatte(a: &Auftrag, teil: &Körper) -> R<Vorschlag> {
    let r = bettung::ausgabe(&a.stand.system, a.netz, a.lauf, a.run)?;
    let Some(p) = liste(&r["plates"]).find(|p| p["memberId"] == teil.id.as_str()) else {
        return Ok(Vorschlag::offen(
            teil,
            BETTUNG,
            "Bodenplatte · Keine Bettung im Gebäudelauf.",
        ));
    };
    let mut v = Vorschlag {
        bauteil: teil.id.clone(),
        nachweis: BETTUNG,
        angaben: vec![dicke(teil)],
        geprueft: 1,
        offen: texte(&p["open"]),
        eingabe: p["input"].clone(),
        ..Default::default()
    };
    if let Some(b) = &teil.bettung {
        v.quellen
            .push(format!("Bettungsmodul und Grenzwerte · {}", b.quelle));
    }
    v.quellen.push(
        "Sohldruck und Setzung aus dem Bettungsmodell des Gebäudelaufs mit der vorhandenen Dicke"
            .into(),
    );
    let mut s = Spitze::default();
    for q in liste(&p["cases"]) {
        let fall = q["case"].as_str().unwrap_or_default();
        s.wert(q["pressureRatio"].as_f64(), fall, "Sohldruck");
        s.wert(q["settlementRatio"].as_f64(), fall, "Setzung");
    }
    let wahl = a
        .stand
        .bewehrung
        .as_ref()
        .and_then(|b| b.daten.lagen_waehlen(&teil.id, a.run));
    match wahl {
        None => v.offen.push(
            "Bodenplatte · Flächenbewehrung mit Beton, Betonstahl und Deckung ist nicht angelegt."
                .into(),
        ),
        Some(Err(e)) => v.offen.push(format!("Bodenplatte · Bewehrung · {e}")),
        Some(Ok(w)) => {
            for (name, d, t) in w.lagen {
                v.angaben.push(angabe(
                    &format!("Bewehrung {}", name.to_lowercase()),
                    None,
                    format!("Ø {d} / {t}"),
                    "mm",
                    false,
                ));
            }
            v.geprueft += w.versuche;
            if mm(teil.b) != format!("{:.0}", w.dicke_mm) {
                v.offen.push(
                    "Bodenplatte · Dicke der Flächenbewehrung weicht vom Tragwerk ab.".into(),
                );
            }
            anfuegen(&mut v.offen, w.offen);
            s.wert(Some(w.ausnutzung), &w.massgebend, "Flächenbewehrung");
            v.quellen
                .push("Bewehrung aus der vorhandenen Lagenwahl der Flächenbewehrung".into());
        }
    }
    s.setzen(&mut v);
    Ok(v)
}

/// Dokumentierte Pfahltypen nach Betonvolumen, je Kandidat für alle Pfähle.
pub(super) fn pfaehle(
    a: &Auftrag,
    teil: &Körper,
    e: &pfahlgruppe::Eingabe,
    g: &pfahlgruppe::Gruppe,
) -> Vorschlag {
    let mut v = Vorschlag {
        bauteil: teil.id.clone(),
        nachweis: PFAHLGRUPPE,
        ..Default::default()
    };
    if g.gutachten.trim().is_empty() || g.typen.is_empty() {
        v.offen.push(format!(
            "{} · Baugrundgutachten oder Pfahltypen mit belegten Widerständen fehlen.",
            g.id
        ));
        return v;
    }
    let mut typen: Vec<_> = g.typen.iter().collect();
    typen.sort_by(|x, y| (x.d * x.d * x.l).total_cmp(&(y.d * y.d * y.l)));
    // Die Knotennummern gelten nur für ein Netz, die Lage der Lager bleibt.
    let knoten = a
        .netz
        .lager
        .iter()
        .map(|&i| (i, a.netz.punkte[i]))
        .filter(|(_, p)| g.knoten.values().any(|q| gleich(*p, *q)))
        .collect();
    let mut basis = g.clone();
    basis.knoten = knoten;
    basis.bindung = a.run.into();
    let mut grund = String::new();
    for t in typen {
        v.geprueft += 1;
        let mut neu = pfahlgruppe::Eingabe {
            gruppen: vec![basis.clone()],
            ..e.clone()
        };
        for p in &mut neu.gruppen[0].pfaehle {
            p.typ = t.name.clone();
        }
        neu.gruppen[0].stand = neu.gruppen[0].key(&neu, a.run);
        let r = pfahlgruppe::ausgabe(&neu, &a.stand.system, a.run, a.netz, a.lauf);
        let q = &r["foundations"][0];
        let mut maengel = texte(&q["missing"]);
        maengel.extend(q["block"].as_str().map(String::from));
        for c in liste(&q["cases"]) {
            if let Some(b) = c["block"].as_str() {
                maengel.push(format!("{} · {b}", c["name"].as_str().unwrap_or_default()));
            }
        }
        if q["exceeded"] != false {
            maengel.push("Ausnutzung über 1".into());
        }
        if let Some(m) = maengel.first() {
            grund = format!("{} · {m}", t.name);
            continue;
        }
        let mut s = Spitze::default();
        for (art, x) in q["maxima"].as_object().into_iter().flatten() {
            s.wert(x[1].as_f64(), x[0].as_str().unwrap_or_default(), art);
        }
        let vorher: Vec<&str> = g.pfaehle.iter().map(|p| p.typ.as_str()).collect();
        let gleich = vorher.iter().all(|x| *x == t.name);
        let mut namen = vorher;
        namen.sort_unstable();
        namen.dedup();
        let [x, y, h] = g.platte;
        v.angaben = vec![
            angabe("Pfahltyp", Some(namen.join(", ")), t.name.clone(), "", true),
            angabe("Pfahldurchmesser", None, mm(t.d), "mm", true),
            angabe("Pfahllänge", None, mm(t.l), "mm", true),
            angabe(
                "Pfahlzahl",
                Some(g.pfaehle.len().to_string()),
                g.pfaehle.len().to_string(),
                "",
                true,
            ),
            angabe("Kopfplattenlänge", Some(mm(x)), mm(x), "mm", true),
            angabe("Kopfplattenbreite", Some(mm(y)), mm(y), "mm", true),
            angabe("Kopfplattendicke", Some(mm(h)), mm(h), "mm", true),
        ];
        if !gleich {
            v.offen.push(format!(
                "{} · Paarfaktoren, Blockwiderstand und Abminderungen gelten für die bisherige Belegung. Für Typ {} belegen.",
                g.id, t.name
            ));
        }
        anfuegen(&mut v.offen, texte(&q["open"]));
        v.quellen = vec![
            format!("Baugrund · {} · {}", e.norm, g.gutachten),
            "Nur dokumentierte Pfahltypen in der vorhandenen Anordnung, geordnet nach Betonvolumen"
                .into(),
        ];
        neu.gruppen[0].stand.clear();
        v.eingabe = serde_json::to_value(&neu).unwrap_or_default();
        s.setzen(&mut v);
        return v;
    }
    v.offen.push(format!(
        "{} · Kein dokumentierter Pfahltyp reicht aus. Größter Typ: {grund}",
        g.id
    ));
    v
}

pub(super) fn stuetzwand(a: &Auftrag, teil: &Körper, e: &wand::Eingabe) -> Vorschlag {
    let r = wand::ausgabe(e, &a.stand.system, a.run, a.netz, a.lauf);
    let q = &r["walls"][0];
    if let Some(b) = q["block"].as_str() {
        return Vorschlag::offen(teil, STUETZWAND, format!("Stützwand · {b}"));
    }
    // Reihenfolge der Schnitte und Stahlflächen: Wand, Sohle.
    let i = usize::from(teil.id != e.kennungen().0);
    let mut v = Vorschlag {
        bauteil: teil.id.clone(),
        nachweis: STUETZWAND,
        angaben: vec![dicke(teil)],
        geprueft: 1,
        offen: texte(&q["missing"]),
        quellen: vec![format!(
            "Baugrund · {} · {}",
            q["input"]["regel"].as_str().unwrap_or_default(),
            q["input"]["gutachten"].as_str().unwrap_or_default()
        )],
        eingabe: q["input"].clone(),
        ..Default::default()
    };
    for (j, seite) in ["Seite 1", "Seite 2"].into_iter().enumerate() {
        if let Some(x) = q["input"]["stahl"][i][j].as_f64() {
            let x = format!("{x:.0}");
            v.angaben.push(angabe(
                &format!("Bewehrung {seite}"),
                Some(x.clone()),
                x,
                "mm²/m",
                false,
            ));
        }
    }
    let mut s = Spitze::default();
    for c in liste(&q["cases"]) {
        let fall = c["case"].as_str().unwrap_or_default();
        s.wert(c["geo"]["slidingRatio"].as_f64(), fall, "Gleiten");
        s.wert(c["geo"]["bearingRatio"].as_f64(), fall, "Grundbruch");
        s.wert(
            c["sections"][i]["ratio"].as_f64(),
            fall,
            "Biegung und Querkraft",
        );
        for t in texte(&c["issues"]) {
            anfuegen(&mut v.offen, [format!("{fall} · {t}")]);
        }
    }
    for h in liste(&q["hyd"]) {
        s.wert(h["ratio"].as_f64(), "HYD", "Hydraulischer Grundbruch");
    }
    anfuegen(&mut v.offen, texte(&q["open"]));
    s.setzen(&mut v);
    v
}
