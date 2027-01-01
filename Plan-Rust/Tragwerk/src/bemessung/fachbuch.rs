//! STR-18 · Geprüfte Eingaben in den Fachstand eintragen. Jeder Vorschlag
//! ersetzt nur die Einträge seines Bauteils. Bestätigungen und Zusagen einer
//! Person entstehen hier nie.
use super::{beton::FLAECHE, Vorschlag};
use crate::{entwurf::Stand, system::R};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Wo die Eingaben eines Nachweises liegen.
#[derive(Clone, Copy)]
enum Form {
    /// Karte im Fachstand, Schlüssel ist das Bauteil.
    Stab,
    /// Karte mit eigenem Namen, das Feld nennt das Bauteil.
    Karte(&'static str),
    /// Kopfdaten mit einer Liste, das Feld in der Zeile nennt das Bauteil.
    Liste(&'static str, &'static str),
    /// Kopfdaten mit einer Karte, Schlüssel ist das Bauteil.
    Kopfkarte(&'static str),
}

macro_rules! felder {
    ($($nr:literal => $feld:ident, $form:expr;)*) => {
        fn form(nr: usize) -> Option<Form> {
            match nr { $($nr => Some($form),)* _ => None }
        }
        fn lesen(s: &Stand, nr: usize) -> R<Value> {
            match nr {
                $($nr => serde_json::to_value(&s.$feld).map_err(|e| e.to_string()),)*
                _ => Err(format!("Nachweis {nr} hat keinen Platz im Fachstand.")),
            }
        }
        fn schreiben(s: &mut Stand, nr: usize, v: Value) -> R<()> {
            match nr {
                $($nr => s.$feld = serde_json::from_value(v).map_err(|e| e.to_string())?,)*
                _ => return Err(format!("Nachweis {nr} hat keinen Platz im Fachstand.")),
            }
            Ok(())
        }
    };
}
felder! {
    5 => stuetzen, Form::Stab;
    6 => stahlbau, Form::Stab;
    7 => holzbau, Form::Stab;
    9 => gruendung, Form::Liste("fundamente", "id");
    11 => holzanschluss, Form::Karte("bauteil");
    13 => mauerwerk, Form::Liste("waende", "objekt");
    14 => verbund, Form::Liste("traeger", "id");
    16 => stahlanschluss, Form::Karte("memberId");
    17 => aluminium, Form::Liste("staebe", "id");
    19 => betonwand, Form::Liste("waende", "id");
    26 => stuetzenfuss, Form::Kopfkarte("stuetzen");
    27 => holztafel, Form::Liste("waende", "id");
    28 => pfahlgruppe, Form::Liste("gruppen", "id");
    30 => kaltprofil, Form::Kopfkarte("staebe");
    31 => brettsperrholz, Form::Kopfkarte("platten");
    33 => betontraeger, Form::Liste("traeger", "id");
}

/// An den Lauf gebundene Bestätigungen.
const BINDUNG: [&str; 3] = ["stand", "bestaetigt", "bindung"];
/// Zusagen einer Person als Ja oder Nein. Texte gleichen Namens sind Belege
/// und bleiben erhalten.
const ZUSAGEN: [&str; 40] = [
    "bestaetigt",
    "regeln",
    "regelabgleich",
    "ungeschwaecht",
    "ausgesteift",
    "voraussetzungen",
    "randbedingungen",
    "grenzen",
    "fachlich",
    "material_ok",
    "schnitte_ok",
    "lagerfrei",
    "national",
    "temperatur_ok",
    "details",
    "stabil",
    "gehalten",
    "braced",
    "unverstaerkt",
    "ohne_loch",
    "geprueft",
    "bolzen_geeignet",
    "gleiches_kriechen",
    "nutzung",
    "verfahren_a",
    "aehnlich",
    "steifer_kopf",
    "steifer_fuss",
    "modell",
    "oberbau_allein",
    "symmetrisch",
    "vollstein",
    "eta_anwendbar",
    "hauptachsen",
    "schwache_achse",
    "gegenverformung",
    "entkoppelt",
    "steifer_steg",
    "steif_bestaetigt",
    "direkt",
];

pub(crate) fn titel(nr: usize) -> &'static str {
    static NAMEN: std::sync::OnceLock<BTreeMap<usize, &'static str>> = std::sync::OnceLock::new();
    NAMEN
        .get_or_init(|| {
            crate::nachweise::liste(&Stand::default())
                .into_iter()
                .map(|b| (b.id, b.name))
                .collect()
        })
        .get(&nr)
        .copied()
        .unwrap_or("Ohne Nachweis")
}
/// Lässt sich die Eingabe dieses Nachweises hier übernehmen?
pub(crate) fn bekannt(nr: usize) -> bool {
    nr == FLAECHE || form(nr).is_some()
}
/// Tritt der neue Vorschlag ganz an die Stelle des alten? Bei Anschlüssen nur,
/// wenn er alle alten nennt, denn die Annahme ergänzt sie einzeln.
pub(super) fn ersetzt(neu: &Vorschlag, alt: &Vorschlag) -> bool {
    if neu.nachweis != alt.nachweis {
        return false;
    }
    match form(alt.nachweis) {
        Some(Form::Karte(_)) => alt.eingabe.as_object().is_none_or(|a| {
            a.keys()
                .all(|k| k == "koerper" || neu.eingabe.get(k).is_some())
        }),
        Some(_) => true,
        None => alt
            .angaben
            .iter()
            .filter(|a| !a.im_modell)
            .all(|a| neu.angaben.iter().any(|n| n.name == a.name)),
    }
}
fn gehoert(wert: &Value, id: &str) -> bool {
    wert.as_str().is_some_and(|w| besitzt(w, id))
}
fn besitzt(kennung: &str, id: &str) -> bool {
    kennung
        .strip_prefix(id)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(" · "))
}
/// Fundamente dieses Bauteils in der Gründung.
pub(super) fn fundamente<'a>(
    e: &'a crate::gruendung::Eingabe,
    id: &'a str,
) -> impl Iterator<Item = &'a crate::gruendung::Fundament> {
    e.fundamente.iter().filter(move |f| besitzt(&f.id, id))
}
/// Leert Bestätigungen. Zusagen gelten nur weiter, wenn sie schon da waren.
fn bereinigen(neu: &mut Value, alt: Option<&Value>) {
    match neu {
        Value::Object(o) => {
            for (k, v) in o {
                let vorher = alt.and_then(|a| a.get(k));
                match v {
                    Value::String(t) if BINDUNG.contains(&k.as_str()) => t.clear(),
                    Value::Bool(b) if ZUSAGEN.contains(&k.as_str()) => {
                        *b = *b && vorher == Some(&Value::Bool(true));
                    }
                    _ => bereinigen(v, vorher),
                }
            }
        }
        Value::Array(a) => {
            for (i, v) in a.iter_mut().enumerate() {
                bereinigen(v, alt.and_then(|a| a.get(i)));
            }
        }
        _ => {}
    }
}
fn ohne_bindung(mut v: Value) -> Value {
    let alt = v.clone();
    bereinigen(&mut v, Some(&alt));
    v
}
fn manuell(v: &Value) -> bool {
    match v {
        Value::Object(o) => o.get("manuell") == Some(&Value::Bool(true)) || o.values().any(manuell),
        Value::Array(a) => a.iter().any(manuell),
        _ => false,
    }
}
/// Einträge eines Bauteils mit ihrem Namen in der Karte oder Liste.
fn eigene(form: Form, v: &Value, id: &str) -> Vec<(String, Value)> {
    let eintrag = |v: &Value| {
        v.get(id)
            .map(|e| (id.to_owned(), e.clone()))
            .into_iter()
            .collect()
    };
    match form {
        Form::Stab => eintrag(v),
        Form::Kopfkarte(feld) => eintrag(&v[feld]),
        Form::Karte(besitzer) => v
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, e)| e[besitzer] == id)
            .map(|(k, e)| (k.clone(), e.clone()))
            .collect(),
        Form::Liste(feld, besitzer) => v[feld]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| gehoert(&e[besitzer], id))
            .map(|e| (e["id"].as_str().unwrap_or_default().to_owned(), e.clone()))
            .collect(),
    }
}
/// Eingabe in der Schreibweise des Fachstands. Unbekannte oder fehlende
/// Felder fallen hier auf.
fn normal(form: Form, v: &Vorschlag) -> R<Value> {
    let mut roh = v.eingabe.clone();
    if let Some(o) = roh.as_object_mut() {
        o.remove("koerper");
    }
    if matches!(form, Form::Stab) {
        roh = Value::Object(Map::from_iter([(v.bauteil.clone(), roh)]));
    }
    let mut leer = Stand::default();
    schreiben(&mut leer, v.nachweis, roh)
        .map_err(|e| format!("{} · Eingabe nicht lesbar. {e}", titel(v.nachweis)))?;
    let neu = lesen(&leer, v.nachweis)?;
    if manuell(&neu) {
        return Err(format!(
            "{} · Schnittgrößen von Hand sind im Bemessungslauf nicht zulässig.",
            titel(v.nachweis)
        ));
    }
    Ok(neu)
}

/// Sammelt mehrere Vorschläge. Der Fachstand ändert sich erst mit
/// [`Fachbuch::schreiben`].
#[derive(Default)]
pub(super) struct Fachbuch {
    felder: BTreeMap<usize, Value>,
    flaechen: BTreeMap<String, Value>,
}
fn flaechen(s: &Stand) -> R<&bewehrung::Stand> {
    s.bewehrung
        .as_ref()
        .map(|a| &a.daten)
        .ok_or_else(|| "Bewehrungsakte fehlt.".into())
}
impl Fachbuch {
    fn feld(&mut self, s: &Stand, nr: usize) -> R<&mut Value> {
        use std::collections::btree_map::Entry;
        Ok(match self.felder.entry(nr) {
            Entry::Vacant(e) => e.insert(lesen(s, nr)?),
            Entry::Occupied(e) => e.into_mut(),
        })
    }
    /// Steht genau diese Eingabe schon im Fachstand?
    pub fn enthaelt(&mut self, s: &Stand, v: &Vorschlag) -> R<bool> {
        if v.nachweis == FLAECHE {
            return Ok(flaechen(s)?.lagenauftrag(&v.bauteil, &v.eingabe, None)?
                && !super::beton::deckenbrand::geaendert(s, &v.bauteil, &v.eingabe)?);
        }
        let Some(form) = form(v.nachweis) else {
            return Ok(false);
        };
        let alt = eigene(form, self.feld(s, v.nachweis)?, &v.bauteil);
        let mut neu = eigene(form, &normal(form, v)?, &v.bauteil);
        for (k, n) in &mut neu {
            bereinigen(n, alt.iter().find(|(a, _)| a == k).map(|(_, e)| e));
        }
        let alt: Vec<_> = alt.into_iter().map(|(k, e)| (k, ohne_bindung(e))).collect();
        // Weitere Anschlüsse desselben Bauteils bleiben bei der Annahme stehen.
        let gleich = match form {
            Form::Karte(_) => neu.iter().all(|e| alt.contains(e)),
            _ => neu == alt,
        };
        Ok(!neu.is_empty() && gleich)
    }
    /// Lässt sich die Eingabe übernehmen? Der gesammelte Stand bleibt gleich.
    pub fn pruefen(&mut self, s: &Stand, v: &Vorschlag) -> R<()> {
        if v.nachweis == FLAECHE {
            if !v.annehmbar() {
                return Err("Flächenvorschlag ist offen oder überschritten.".into());
            }
            flaechen(s)?.lagenauftrag(&v.bauteil, &v.eingabe, Some(&s.system.bestaetigt))?;
        }
        if let Some(form) = form(v.nachweis) {
            neue(form, self.feld(s, v.nachweis)?, v)?;
        }
        Ok(())
    }
    /// `false`, wenn der Nachweis hier keinen Platz hat. Dann bleiben seine
    /// Angaben Handarbeit. Bei einem Fehler ändert sich nichts.
    pub fn eintragen(&mut self, s: &Stand, v: &Vorschlag) -> R<bool> {
        if v.nachweis == FLAECHE {
            if !v.annehmbar() || self.flaechen.contains_key(&v.bauteil) {
                return Err("Flächenvorschlag offen oder doppelt.".into());
            }
            flaechen(s)?.lagenauftrag(&v.bauteil, &v.eingabe, None)?;
            self.flaechen.insert(v.bauteil.clone(), v.eingabe.clone());
            return Ok(true);
        }
        const KAPUTT: &str = "Fachstand nicht lesbar.";
        let Some(form) = form(v.nachweis) else {
            return Ok(false);
        };
        let id = v.bauteil.as_str();
        let ziel = self.feld(s, v.nachweis)?;
        let (eintraege, kopf) = neue(form, ziel, v)?;
        if let Some(k) = kopf {
            *ziel = k;
        }
        match form {
            Form::Stab | Form::Karte(_) => ziel.as_object_mut().ok_or(KAPUTT)?.extend(eintraege),
            Form::Kopfkarte(feld) => ziel[feld].as_object_mut().ok_or(KAPUTT)?.extend(eintraege),
            Form::Liste(feld, besitzer) => {
                let liste = ziel[feld].as_array_mut().ok_or(KAPUTT)?;
                let platz = liste
                    .iter()
                    .position(|e| gehoert(&e[besitzer], id))
                    .unwrap_or(liste.len());
                liste.retain(|e| !gehoert(&e[besitzer], id));
                liste.splice(platz..platz, eintraege.into_iter().map(|(_, e)| e));
            }
        }
        Ok(true)
    }
    pub fn schreiben(self, s: &mut Stand) -> R<()> {
        if !self.flaechen.is_empty() {
            let akte =
                std::sync::Arc::make_mut(s.bewehrung.as_mut().ok_or("Bewehrungsakte fehlt.")?);
            for (id, v) in self.flaechen {
                akte.daten.lagen_eintragen(&id, &v)?;
                super::beton::deckenbrand::uebernehmen(&mut s.betonbrand, &id, &v)?;
            }
        }
        for (nr, v) in self.felder {
            schreiben(s, nr, v).map_err(|e| format!("{} · {e}", titel(nr)))?;
        }
        Ok(())
    }
}
/// Geprüfte Einträge und, falls das Fach noch leer ist, neue Kopfdaten.
type Neu = (Vec<(String, Value)>, Option<Value>);
fn neue(form: Form, ziel: &Value, v: &Vorschlag) -> R<Neu> {
    let neu = normal(form, v)?;
    let (id, name) = (v.bauteil.as_str(), titel(v.nachweis));
    let mut eintraege = eigene(form, &neu, id);
    if eintraege.is_empty() {
        return Err(format!("{name} · Eingabe ohne Eintrag für {id}."));
    }
    let alt = eigene(form, ziel, id);
    for (k, n) in &mut eintraege {
        bereinigen(n, alt.iter().find(|(a, _)| a == k).map(|(_, e)| e));
    }
    let kopf = match form {
        Form::Stab => None,
        Form::Karte(besitzer) => {
            if let Some((k, _)) = eintraege
                .iter()
                .find(|(k, _)| ziel.get(k).is_some_and(|e| e[besitzer] != id))
            {
                return Err(format!(
                    "{name} · „{k}“ gehört schon zu einem anderen Bauteil."
                ));
            }
            None
        }
        Form::Kopfkarte(feld) => kopf(ziel, &neu, feld, json!({}), &name)?,
        Form::Liste(feld, _) => kopf(ziel, &neu, feld, json!([]), &name)?,
    };
    Ok((eintraege, kopf))
}
/// Regelwerk und Quellen gelten für alle Einträge eines Fachs. Vorhandene
/// Kopfdaten ändert ein einzelnes Bauteil nicht.
fn kopf(ziel: &Value, neu: &Value, feld: &str, leer: Value, name: &str) -> R<Option<Value>> {
    let ohne = |v: &Value| {
        let mut o = Map::new();
        for (k, w) in v.as_object().into_iter().flatten() {
            if k != feld {
                o.insert(k.clone(), w.clone());
            }
        }
        Value::Object(o)
    };
    let besetzt = match ziel.get(feld) {
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
        _ => false,
    };
    let alt = ohne(ziel);
    let mut k = ohne(neu);
    bereinigen(&mut k, Some(&alt));
    if !besetzt {
        k[feld] = leer;
        return Ok(Some(k));
    }
    if k != ohne_bindung(alt) {
        return Err(format!(
            "{name} · Regelwerk, Geltung oder Quelle weichen von den vorhandenen Eingaben ab."
        ));
    }
    Ok(None)
}

#[test]
#[ignore = "Erst schale_mit_oeffnung und plan_struct_rebar im selben Ordner ausführen"]
fn str18_platte_am_ecklager_bis_ins_fachbuch() {
    use crate::{entwurf, module::Eisen, plan::Plan};
    use std::{
        path::Path,
        sync::{atomic::AtomicBool, Arc},
    };
    let root = std::env::var_os("REBAR_PLATTE_ORDNER").unwrap();
    for land in ["DE", "AT"] {
        let dir = Path::new(&root).join(land);
        let p = Plan::oeffnen(&dir.join("Platte.kplan"), &AtomicBool::new(false)).unwrap();
        let mut s = entwurf::lesen(&dir.join("Tragwerk.json"), &p).unwrap();
        let akte = Eisen::anlegen(&p, &s, Some(&dir.join("Bewehrung.json"))).unwrap();
        assert_eq!(
            akte.daten.flaechenlauf("P-01"),
            Some(s.system.bestaetigt.as_str())
        );
        s.bewehrung = Some(Arc::new(akte));
        let e = crate::arbeit::vollstaendig(&p, &s).unwrap();
        let a = super::Auftrag {
            stand: &s,
            run: &s.system.bestaetigt,
            netz: &e.m,
            lauf: &e.l,
        };
        let t = s.system.teile.iter().find(|t| t.id == "P-01").unwrap();
        let v = super::beton::suchen(&a, t).unwrap().expect("Betonplatte");
        println!(
            "{land} · {} · {:?} · {:?} · {:?}",
            v.bauteil, v.ausnutzung, v.quellen, v.offen
        );
        assert_eq!(v.nachweis, FLAECHE);
        assert_eq!(v.bauteil, "P-01");
        assert!(v.quellen.iter().any(|q| q.contains("Ausgangslage")
            && q.contains("Dreiecksecke")
            && q.contains("Querkraft")));
        assert!(!v.annehmbar() && !v.offen.is_empty());
        let mut buch = Fachbuch::default();
        assert!(buch.pruefen(&s, &v).is_err());
        assert!(buch.eintragen(&s, &v).is_err());
        let mut kopie = s.clone();
        buch.schreiben(&mut kopie).unwrap();
        assert_eq!(s, kopie);
    }
}
