//! Rechenmodell eines Strangs aus Leitungsnetz, Luftmengen und Kanalangaben.
//! Jede Eingabe trägt Art, Einheit und Herkunft. Hier wird nichts gerechnet,
//! siehe `rechnen`.
use super::netz::{Baum, Lage};
use super::rechnen::{AUSLASS, DRUCK, GESCHWINDIGKEIT, LUFT, MENGE, QUERSCHNITT, WEG};
use super::*;
use crate::rechnung::{pruefsumme, Art, Eingabe, Herkunft, Rechenmodell};

const DICHTE: &str = "strang/dichte";
const REGEL: (&str, &str) = (
    "KIONOV.plan Kanalrechnung aus belegten Eingaben ohne Bemessung und Nachweis",
    "LUE-04 v1",
);

pub(super) struct Aufbau {
    pub modell: Rechenmodell,
    /// Ohne prüfbaren Verlauf entstehen nur die Querschnitte.
    pub baum: R<Baum>,
    /// Schritt, der die Luftmenge eines Auslasses liefert.
    pub auslass: BTreeMap<u32, String>,
    /// LUE-08: Nur mit Schallangaben zu diesem Strang.
    pub schall: Option<schall::Schallaufbau>,
}

pub(super) fn sname(id: u32) -> String {
    format!("s{id}")
}
pub(super) fn pname(id: u32) -> String {
    format!("p{id}")
}
pub(super) fn fname(nr: u32) -> String {
    format!("f{nr}")
}

/// Ohne Quelle wird die Eingabe zur Annahme und sperrt das Ergebnis.
pub(super) fn eingabe(art: Art, wert: f64, einheit: &str, objekt: &str, b: &Beleg) -> Eingabe {
    let art = if b.quelle.is_some() {
        art
    } else {
        Art::Annahme
    };
    Eingabe::neu(art, wert, einheit, objekt, &b.stand())
}
fn ja(v: bool) -> f64 {
    if v {
        1.
    } else {
        0.
    }
}

/// Angaben einer Strecke eintragen. Liefert die Schlüssel für Querschnitt und
/// für den Druckverlust.
fn strecke_eintragen(
    r: &mut Rechenmodell,
    id: u32,
    s: &Strecke,
    kanal: Option<&Kanal>,
) -> (Vec<String>, Vec<String>) {
    let pfad = format!("strecke/{}", sname(id));
    let obj = format!("Leitungsnetz Strecke {id}");
    let passt = kanal.is_none_or(|k| k.enden == s.enden());
    let passt_key = format!("{pfad}/passt");
    r.eingabe(
        &passt_key,
        Eingabe::neu(
            Art::Geometrie,
            ja(passt),
            "1",
            &obj,
            &format!("Punkte {} und {}", s.von, s.nach),
        ),
    );
    let (mut quer, mut druck) = (vec![passt_key.clone()], vec![passt_key]);
    let laenge = format!("{pfad}/laenge");
    let stand = pruefsumme(&(s.enden(), s.laenge))[..16].to_string();
    r.eingabe(
        &laenge,
        Eingabe::neu(Art::Geometrie, s.laenge, "m", &obj, &stand),
    );
    druck.push(laenge);
    let Some(k) = kanal else {
        return (quer, druck);
    };
    let mut setze = |liste: &mut Vec<String>, name: &str, art, wert, einheit: &str, b: &Beleg| {
        let key = format!("{pfad}/{name}");
        r.eingabe(&key, eingabe(art, wert, einheit, &obj, b));
        liste.push(key);
    };
    if let Some(i) = &k.innen {
        match i.form {
            Querschnitt::Rund { d } => {
                setze(&mut quer, "d", Art::Geometrie, d, "mm", &i.beleg);
            }
            Querschnitt::Rechteck { b, h } => {
                setze(&mut quer, "b", Art::Geometrie, b, "mm", &i.beleg);
                setze(&mut quer, "h", Art::Geometrie, h, "mm", &i.beleg);
            }
        }
        if let Some(f) = i.frei {
            setze(&mut quer, "frei", Art::Kennwert, f, "m²", &i.beleg);
        }
    }
    if let Some(x) = &k.reibung {
        let (b, art) = (&x.beleg, Art::Kennwert);
        match x.angabe {
            Reibwert::Druckgefaelle { wert, menge } => {
                setze(&mut druck, "druckgefaelle", art, wert, "Pa/m", b);
                setze(&mut druck, "gefaelle_bei", art, menge, LUFT, b);
            }
            Reibwert::Reibungszahl { wert } => {
                setze(&mut druck, "reibungszahl", art, wert, "1", b);
            }
            // Gehört zum Schritt der Reibungszahl, siehe `verlust`.
            Reibwert::Rauheit { wert } => {
                setze(&mut Vec::new(), "rauheit", art, wert, "mm", b);
            }
        }
    }
    for (nr, f) in &k.formteile {
        let (n, b, art) = (fname(*nr), &f.beleg, Art::Kennwert);
        let anzahl = f64::from(f.anzahl);
        setze(&mut druck, &format!("{n}/anzahl"), art, anzahl, "1", b);
        setze(&mut druck, &format!("{n}/beiwert"), art, f.beiwert, "1", b);
        if let Some(a) = f.bezug {
            setze(&mut druck, &format!("{n}/bezug"), art, a, "m²", b);
        }
    }
    (quer, druck)
}

/// Auslässe derselben Luftart je Raum, über alle Stränge hinweg. Ein Auslass
/// ohne Raum bleibt für sich und wird im Schritt gemeldet.
fn auslaesse_eintragen(
    r: &mut Rechenmodell,
    lage: &Lage,
    netz: &Kanalnetz,
    l: &Lueftung,
) -> BTreeMap<u32, String> {
    let mut gruppen: BTreeMap<String, (Option<String>, Vec<u32>)> = BTreeMap::new();
    for n in lage.netze.iter().filter(|n| n.zuluft == netz.zuluft) {
        for (id, p) in &n.punkte {
            if p.art != Punktart::Auslass {
                continue;
            }
            let raum = lage.raum(p);
            let name = raum.map_or_else(|| pname(*id), |r| r.kurz.clone());
            let e = gruppen
                .entry(name)
                .or_insert_with(|| (raum.map(|r| r.key.clone()), Vec::new()));
            e.1.push(*id);
        }
    }
    let mut out = BTreeMap::new();
    for (name, (raum, ids)) in gruppen {
        // Räume ohne Auslass dieses Strangs gehören nicht zur Rechnung.
        if !ids.iter().any(|id| netz.punkte.contains_key(id)) {
            continue;
        }
        let schritt = format!("auslass_{name}");
        let mut eingaben = Vec::new();
        let soll = raum.as_ref().and_then(|k| l.raeume.get(k)).and_then(|e| {
            if netz.zuluft {
                e.zuluft.as_ref()
            } else {
                e.abluft.as_ref()
            }
        });
        if let Some(s) = soll {
            let key = format!("raum/{name}/{}", if netz.zuluft { "zu" } else { "ab" });
            let obj = format!("Luftmengen Raum {name}");
            r.eingabe(
                &key,
                Eingabe::neu(Art::Randbedingung, s.wert, LUFT, &obj, &s.stand()),
            );
            eingaben.push(key);
        }
        for id in &ids {
            let p = pname(*id);
            let obj = format!("Leitungsnetz Punkt {id}");
            let key = format!("auslass/{p}/raum");
            let ort: &str = if raum.is_some() { &name } else { "kein Raum" };
            r.eingabe(
                &key,
                Eingabe::neu(Art::Geometrie, ja(raum.is_some()), "1", &obj, ort),
            );
            eingaben.push(key);
            if let Some(a) = l.kanaele.auslaesse.get(id) {
                let key = format!("auslass/{p}/menge");
                r.eingabe(
                    &key,
                    eingabe(Art::Randbedingung, a.wert, LUFT, &obj, &a.beleg),
                );
                eingaben.push(key);
            }
            out.insert(*id, schritt.clone());
        }
        let namen: Vec<String> = ids.iter().map(|id| pname(*id)).collect();
        let ergebnisse: Vec<(&str, &str)> = namen.iter().map(|n| (n.as_str(), LUFT)).collect();
        r.schritt(&schritt, AUSLASS, REGEL, eingaben, &ergebnisse);
    }
    out
}

pub(super) fn aufbau(lage: &Lage, netz: &Kanalnetz, l: &Lueftung) -> Aufbau {
    let m = &lage.modell;
    let mut r = Rechenmodell {
        fachmodell: (!m.kennung.is_empty()).then(|| Herkunft {
            objekt: m.kennung.chars().take(192).collect(),
            stand: if m.index.trim().is_empty() {
                "ohne Planindex".into()
            } else {
                m.index.chars().take(192).collect()
            },
        }),
        ..Default::default()
    };
    let k = &l.kanaele;
    let mut druckeingaben = BTreeMap::new();
    for (id, s) in &netz.strecken {
        let (quer, druck) = strecke_eintragen(&mut r, *id, s, k.strecken.get(id));
        r.schritt(
            &format!("querschnitt_{}", sname(*id)),
            QUERSCHNITT,
            REGEL,
            quer,
            &[("flaeche", "m²"), ("frei", "m²"), ("durchmesser", "m")],
        );
        druckeingaben.insert(*id, druck);
    }
    let baum = match netz.baum() {
        Ok(b) => b,
        Err(e) => {
            return Aufbau {
                modell: r,
                baum: Err(e),
                auslass: BTreeMap::new(),
                schall: None,
            };
        }
    };
    if let Some(a) = k.dichten.get(&netz.kennung) {
        r.eingabe(
            DICHTE,
            eingabe(Art::Randbedingung, a.wert, "kg/m³", &netz.name, &a.beleg),
        );
    }
    if let Some(a) = k.zaehigkeiten.get(&netz.kennung) {
        r.eingabe(
            "strang/zaehigkeit",
            eingabe(Art::Randbedingung, a.wert, "mm²/s", &netz.name, &a.beleg),
        );
    }
    let auslass = auslaesse_eintragen(&mut r, lage, netz, l);

    // Luft jedes Endpunkts auf alle Strecken bis zum Gerät legen.
    let mut luft: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for (id, p) in &netz.punkte {
        let endet = !baum.ab.contains_key(id) && p.art != Punktart::Geraet;
        let bezug = match auslass.get(id) {
            Some(schritt) => format!("{schritt}.{}", pname(*id)),
            None if endet => {
                let key = format!("punkt/{}/offen", pname(*id));
                let obj = format!("Leitungsnetz Punkt {id}");
                r.eingabe(
                    &key,
                    Eingabe::neu(Art::Geometrie, 1., "1", &obj, "ohne Auslass"),
                );
                key
            }
            None => continue,
        };
        for s in netz.weg(&baum, *id) {
            luft.entry(s).or_default().push(bezug.clone());
        }
    }
    for (id, mut druck) in druckeingaben {
        let n = sname(id);
        r.schritt(
            &format!("luft_{n}"),
            MENGE,
            REGEL,
            luft.remove(&id).unwrap_or_default(),
            &[("menge", LUFT)],
        );
        r.schritt(
            &format!("geschwindigkeit_{n}"),
            GESCHWINDIGKEIT,
            REGEL,
            vec![format!("luft_{n}.menge"), format!("querschnitt_{n}.frei")],
            &[("v", "m/s")],
        );
        if let Some(p) = netz.formteilstelle(&baum, id) {
            let key = format!("strecke/{n}/stelle/{}", pname(p));
            let da = netz.erfasst(&baum, k, id, p);
            let stand = if da {
                "Einzelwiderstand erfasst"
            } else {
                "Einzelwiderstand fehlt"
            };
            let obj = format!("Leitungsnetz Punkt {p}");
            r.eingabe(&key, Eingabe::neu(Art::Geometrie, ja(da), "1", &obj, stand));
            druck.push(key);
        }
        if r.eingaben.contains_key(DICHTE) {
            druck.push(DICHTE.into());
        }
        verlust::reibung_eintragen(&mut r, id, &mut druck);
        druck.push(format!("luft_{n}.menge"));
        druck.push(format!("geschwindigkeit_{n}.v"));
        for t in ["flaeche", "frei", "durchmesser"] {
            druck.push(format!("querschnitt_{n}.{t}"));
        }
        r.schritt(
            &format!("druck_{n}"),
            DRUCK,
            REGEL,
            druck,
            &[("reibung", "Pa"), ("einzel", "Pa"), ("gesamt", "Pa")],
        );
    }
    for (id, _) in netz
        .punkte
        .iter()
        .filter(|(_, p)| p.art == Punktart::Auslass)
    {
        let mut teile: Vec<String> = netz
            .weg(&baum, *id)
            .iter()
            .map(|s| format!("druck_{}.gesamt", sname(*s)))
            .collect();
        if let Some(schritt) = auslass.get(id) {
            abgleich::teile_eintragen(&mut r, k, *id, schritt, &mut teile);
        }
        r.schritt(
            &format!("weg_{}", pname(*id)),
            WEG,
            REGEL,
            teile,
            &[("gesamt", "Pa")],
        );
    }
    verlust::unguenstig_eintragen(&mut r, netz, &baum, &auslass);
    super::geraet::eintragen(&mut r, netz, k);
    abgleich::eintragen(&mut r, netz, k, &auslass);
    let schall = schall::eintragen(&mut r, lage, netz, &baum, k, &auslass);
    Aufbau {
        modell: r,
        baum: Ok(baum),
        auslass,
        schall,
    }
}
