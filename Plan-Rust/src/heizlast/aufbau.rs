//! Rechenmodell aus Raumhülle, Luftmengen und Eingaben. Jeder Wert trägt Art,
//! Einheit und Herkunft. Hier wird nichts gerechnet, siehe `rechnen`. Was für
//! ein Ergebnis fehlt, steht je Raum lesbar in `offen_huelle` und `offen_luft`.
use super::rechnen::{GLEICH, HUELLE, RAUM};
use super::*;
use crate::analyse::raumhuelle::{Aufbau as Waermeschutz, Nach, Raumhuelle, Teil, Zone};
use crate::lueftung::Lueftung;
use crate::rechnung::{pruefsumme, Art, Eingabe, Herkunft, Rechenmodell};
use heizflaeche::heizflaechen;
pub(super) use heizflaeche::Flaechenaufbau;
use luft::{luftmengen, luftwechsel};

mod heizflaeche; // HEI-02
mod luft;

const REGEL: (&str, &str) = (
    "KIONOV.plan stationäre Wärmebilanz aus belegten Eingaben ohne Nachweis",
    "HEI-01 v1",
);

/// Fläche eines Raums mit den Angaben, die in die Rechnung gehen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Teilaufbau {
    /// Name im Rechenstand, etwa `phi_<kurz>`.
    pub kurz: String,
    pub key: String,
    pub name: String,
    pub gegenseite: String,
    pub flaeche: f64,
    pub u_herkunft: String,
    pub gegen: Option<f64>,
    pub gegen_herkunft: String,
    pub offen: Vec<String>,
}
/// Zuströmende Luft eines Raums.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Luftaufbau {
    pub kurz: String,
    pub name: String,
    pub herkunft: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Raumaufbau {
    pub key: String,
    pub kurz: String,
    pub name: String,
    pub ix: Option<usize>,
    /// Im Modell vorhanden.
    pub da: bool,
    /// Hat eigene Eingaben.
    pub erfasst: bool,
    pub unbeheizt: bool,
    pub temperatur: Option<f64>,
    pub teile: Vec<Teilaufbau>,
    pub luft: Vec<Luftaufbau>,
    pub flaechen: Vec<Flaechenaufbau>,
    pub offen_huelle: Vec<String>,
    pub offen_luft: Vec<String>,
    pub hinweise: Vec<String>,
}
impl Raumaufbau {
    pub fn rechnet(&self) -> bool {
        self.da && self.erfasst && !self.unbeheizt
    }
}
pub(super) struct Aufbau {
    pub modell: Rechenmodell,
    pub raeume: Vec<Raumaufbau>,
}

/// Raumschlüssel nennen alle Wände und können sehr lang sein. Im Rechenstand
/// steht deshalb eine Prüfsumme als kurzer, stabiler Name.
pub(super) fn kurz(key: &str) -> String {
    format!("r{}", &pruefsumme(&key)[..12])
}
pub(super) fn teilname(h: &Raumhuelle, t: &Teil) -> String {
    let nach = match t.nach {
        Nach::Aussen => "aussen",
        Nach::Erdreich => "erdreich",
        Nach::Untergeschoss => "untergeschoss",
        Nach::Dachraum => "dachraum",
        Nach::Nachbarhaus => "nachbarhaus", // BIM-40
        Nach::Zone(i) => h.zonen[i].key.as_str(),
    };
    format!("b{}", &pruefsumme(&(&t.key, nach, t.art.name()))[..12])
}
fn wegname(id: u32) -> String {
    format!("w{id:05}")
}
fn begrenzt(t: &str, ersatz: &str) -> String {
    if t.trim().is_empty() {
        ersatz.into()
    } else {
        t.chars().take(192).collect()
    }
}
fn raumobjekt(key: &str) -> String {
    if key.chars().count() <= 192 {
        key.to_owned()
    } else {
        format!("raum/{}", kurz(key))
    }
}
fn eingabe(g: Groesse, art: Art, k: &Kennwert, objekt: &str) -> Eingabe {
    Eingabe::neu(
        art,
        k.wert,
        g.einheit(),
        &begrenzt(objekt, g.name()),
        &begrenzt(&k.stand(), "ohne Stand"),
    )
}

/// Sammelt die Eingaben eines Schritts und legt sie im Rechenmodell ab.
struct Schrittbau<'a> {
    modell: &'a mut Rechenmodell,
    keys: Vec<String>,
}
impl Schrittbau<'_> {
    fn dazu(&mut self, key: String, e: Eingabe) {
        self.modell.eingabe(key.clone(), e);
        if !self.keys.contains(&key) {
            self.keys.push(key);
        }
    }
    fn projekt(&mut self, h: &Heizung, g: Groesse) -> bool {
        let Some(k) = h.projekt.get(&g) else {
            return false;
        };
        let (name, art) = match g {
            Groesse::Aussentemperatur => ("aussen", Art::Randbedingung),
            Groesse::Erdreichtemperatur => ("erdreich", Art::Randbedingung),
            Groesse::Luftwaerme => ("luftwaerme", Art::Kennwert),
            _ => ("uebergang", Art::Kennwert),
        };
        let objekt = format!("Heizlast/{}", g.name());
        self.dazu(format!("projekt/{name}"), eingabe(g, art, k, &objekt));
        true
    }
}

pub(super) fn aufbau(m: &Raumhuelle, luft: &Lueftung, h: &Heizung) -> Aufbau {
    let mut modell = Rechenmodell {
        fachmodell: Some(Herkunft {
            objekt: begrenzt(&m.kennung, "Plan ohne Kennung"),
            stand: begrenzt(&m.index, "ohne Planindex"),
        }),
        ..Default::default()
    };
    let mut raeume: Vec<Raumaufbau> = Vec::with_capacity(m.zonen.len());
    for z in &m.zonen {
        raeume.push(raum(m, z, luft, h, &mut modell));
    }
    for (key, e) in &h.raeume {
        if m.zone(key).is_none() {
            raeume.push(Raumaufbau {
                key: key.clone(),
                kurz: kurz(key),
                name: e.name.clone(),
                erfasst: true,
                unbeheizt: e.unbeheizt,
                temperatur: e.temperatur.as_ref().map(|k| k.wert),
                ..Default::default()
            });
        }
    }
    Aufbau { modell, raeume }
}

fn raum(
    m: &Raumhuelle,
    z: &Zone,
    luft: &Lueftung,
    h: &Heizung,
    modell: &mut Rechenmodell,
) -> Raumaufbau {
    let werte = h.raeume.get(&z.key);
    let mut r = Raumaufbau {
        key: z.key.clone(),
        kurz: kurz(&z.key),
        name: z.name.clone(),
        ix: Some(z.ix),
        da: true,
        erfasst: werte.is_some(),
        unbeheizt: werte.is_some_and(|w| w.unbeheizt),
        temperatur: werte.and_then(|w| w.temperatur.as_ref()).map(|k| k.wert),
        hinweise: z.hinweise.clone(),
        ..Default::default()
    };
    r.teile = z
        .teile
        .iter()
        .map(|t| teil(m, t, h, r.temperatur, &mut r.hinweise))
        .collect();
    if werte.is_some_and(|w| w.unbeheizt && !w.heizflaechen.is_empty()) {
        r.hinweise
            .push("Der Raum gilt als unbeheizt. Seine Heizflächen zählen nicht.".into());
    }
    let Some(werte) = werte.filter(|w| !w.unbeheizt) else {
        return r;
    };
    huelle(m, z, h, werte, modell, &mut r);
    match &werte.luft {
        None => r
            .offen_luft
            .push("Luftwechsel oder Luftmengen fehlen".into()),
        Some(Luft::Luftwechsel { wert }) => {
            let auch_mengen = luft.raeume.contains_key(&z.key)
                || luft
                    .wege
                    .values()
                    .any(|w| w.von == z.key || w.nach == z.key);
            if auch_mengen {
                r.hinweise.push(
                    "Für diesen Raum gibt es auch Luftmengen. Gerechnet wird nur mit dem Luftwechsel, Zuluft und Überströmung zählen nicht."
                        .into(),
                );
            }
            luftwechsel(z, h, werte, wert, modell, &mut r);
        }
        Some(Luft::Luftmengen {
            zulufttemperatur,
            aussenluft,
        }) => {
            let angaben = (zulufttemperatur.as_ref(), aussenluft.as_ref());
            luftmengen(m, z, luft, h, werte, angaben, modell, &mut r);
        }
    }
    let ergebnis = |s: &str| {
        ["verlust", "gewinn"]
            .map(|n| format!("{s}_{}.{n}", r.kurz))
            .to_vec()
    };
    // Ohne Luftschritt gibt es keinen Bezug. Die Summe bleibt dann offen.
    if werte.luft.is_some() {
        modell.schritt(
            &format!("raum_{}", r.kurz),
            RAUM,
            REGEL,
            [ergebnis("huelle"), ergebnis("luft")].concat(),
            &[
                ("huelle", "W"),
                ("luft", "W"),
                ("summe", "W"),
                ("ohne_gewinne", "W"),
            ],
        );
    }
    heizflaechen(z, h, werte, modell, &mut r);
    r
}

/// Temperatur der Gegenseite mit Größe und Bezugsobjekt. Zwischen Räumen gilt
/// die Raumtemperatur des Nachbarn, sonst die eigene Angabe am Bauteil vor dem
/// Projektwert. Dachraum und Untergeschosswand haben keinen Projektwert. Eine
/// stille Annahme gibt es dafür nicht.
fn gegenwert<'a>(
    m: &Raumhuelle,
    t: &Teil,
    h: &'a Heizung,
) -> Option<(Groesse, &'a Kennwert, String)> {
    if let Nach::Zone(i) = t.nach {
        let key = &m.zonen[i].key;
        let k = h.raeume.get(key)?.temperatur.as_ref()?;
        return Some((Groesse::Raumtemperatur, k, raumobjekt(key)));
    }
    // BIM-40: Grenzt nur ein Teil der Wand an ein Nachbarhaus, gilt die eigene
    // Temperatur der Gegenseite nur für diesen Teil.
    let geteilt = t.nach != Nach::Nachbarhaus && m.teile(&t.key).any(|x| x.nach == Nach::Nachbarhaus);
    let rand = h.bauteile.get(&t.key).and_then(|e| e.rand.as_ref()).filter(|_| !geteilt);
    if let Some(k) = rand {
        return Some((Groesse::Randtemperatur, k, t.objekt.clone()));
    }
    let g = match t.nach {
        Nach::Aussen => Groesse::Aussentemperatur,
        Nach::Erdreich => Groesse::Erdreichtemperatur,
        Nach::Untergeschoss | Nach::Dachraum | Nach::Nachbarhaus | Nach::Zone(_) => return None,
    };
    let k = h.projekt.get(&g)?;
    Some((g, k, format!("Heizlast/{}", g.name())))
}

/// Angaben einer Fläche für Anzeige und Rechnung.
fn teil(
    m: &Raumhuelle,
    t: &Teil,
    h: &Heizung,
    innen: Option<f64>,
    hinweise: &mut Vec<String>,
) -> Teilaufbau {
    let name = t.name();
    let e = h.bauteile.get(&t.key);
    let mut offen = vec![];
    let gegen = gegenwert(m, t, h).map(|(_, k, _)| k);
    let gegenseite = match t.nach {
        Nach::Aussen => "außen".to_string(),
        Nach::Erdreich => "unter dem Boden".to_string(),
        Nach::Untergeschoss => "Erdreich oder Außenluft".to_string(),
        Nach::Dachraum => "Dachraum".to_string(),
        Nach::Nachbarhaus => "beheiztes Nachbarhaus".to_string(), // BIM-40
        Nach::Zone(i) => m.zonen[i].name.clone(),
    };
    if matches!(t.nach, Nach::Zone(_)) && e.is_some_and(|e| e.rand.is_some()) {
        hinweise.push(format!(
            "{name} · Eigene Temperatur der Gegenseite gilt nicht. Es zählt die Temperatur von {gegenseite}."
        ));
    }
    if t.nach == Nach::Dachraum {
        hinweise.push(
            "Über dem Raum liegt ein geneigtes Dach. Gerechnet wird eine waagerechte oberste Decke in lichter Geschosshöhe. Reicht der Raum bis unter die Dachschräge, das Dach in der Analyse unter „Anschlüsse“ als thermische Hülle wählen."
                .into(),
        );
    }
    if gegen.is_none() {
        offen.push(match t.nach {
            Nach::Aussen => format!("{} fehlt", Groesse::Aussentemperatur.name()),
            Nach::Erdreich => format!("{} fehlt", Groesse::Erdreichtemperatur.name()),
            Nach::Untergeschoss => {
                format!("{name} · Temperatur der Gegenseite fehlt, Erdreich oder Außenluft")
            }
            Nach::Dachraum => format!("{name} · Temperatur im Dachraum fehlt"),
            Nach::Nachbarhaus => format!("{name} · Temperatur im Nachbarhaus fehlt, als eigene Temperatur der Gegenseite eingeben"),
            Nach::Zone(_) => format!("{} von {gegenseite} fehlt", Groesse::Raumtemperatur.name()),
        });
    }
    let eingegeben = e.and_then(|e| e.u.as_ref());
    let frei = !matches!(
        t.aufbau,
        Some(Waermeschutz::U { .. } | Waermeschutz::Schichten { .. })
    );
    if let Some(Waermeschutz::Unpassend(grund)) = &t.aufbau {
        hinweise.push(format!("{name} · Zugeordneter Aufbau passt nicht. {grund}"));
    }
    if !frei && eingegeben.is_some() {
        hinweise.push(format!(
            "{name} · Der eingegebene U-Wert gilt nicht, weil im Modell ein Aufbau hinterlegt ist."
        ));
    }
    let gleich = innen
        .zip(gegen)
        .is_some_and(|(i, k)| (i - k.wert).abs() < GLEICH);
    let u_herkunft = match (&t.aufbau, eingegeben) {
        (
            Some(Waermeschutz::U {
                kennung, quelle, ..
            }),
            _,
        ) => format!("{kennung} · {quelle}"),
        (Some(Waermeschutz::Schichten { kennung, .. }), _) => {
            if !h.projekt.contains_key(&Groesse::Uebergang) && !gleich {
                offen.push(format!("{} fehlt", Groesse::Uebergang.name()));
            }
            format!("Wandaufbau {kennung}")
        }
        (_, Some(k)) => k.stand(),
        (_, None) if gleich => "nicht nötig, beide Seiten sind gleich warm".into(),
        (_, None) => {
            offen.push(format!("U-Wert von {name} fehlt"));
            String::new()
        }
    };
    Teilaufbau {
        kurz: teilname(m, t),
        key: t.key.clone(),
        name,
        gegenseite,
        flaeche: t.flaeche,
        u_herkunft,
        gegen: gegen.map(|k| k.wert),
        gegen_herkunft: gegen.map_or_else(|| "offen".into(), Kennwert::stand),
        offen,
    }
}

/// Raumtemperatur als Eingabe eines Schritts. Meldet, wenn sie fehlt.
fn temperatur(s: &mut Schrittbau, z: &Zone, werte: &Raumwerte, r: &str, offen: &mut Vec<String>) {
    match &werte.temperatur {
        Some(k) => s.dazu(
            format!("{r}/temperatur"),
            eingabe(
                Groesse::Raumtemperatur,
                Art::Randbedingung,
                k,
                &raumobjekt(&z.key),
            ),
        ),
        None => offen.push("Raumtemperatur fehlt".into()),
    }
}
fn geschlossen(s: &mut Schrittbau, z: &Zone, r: &str, offen: &mut Vec<String>) {
    let zu = if z.unklar.is_empty() { 1. } else { 0. };
    s.dazu(
        format!("{r}/geschlossen"),
        Eingabe::neu(
            Art::Geometrie,
            zu,
            "1",
            &raumobjekt(&z.key),
            &pruefsumme(&z.unklar)[..16],
        ),
    );
    offen.extend(z.unklar.iter().cloned());
}

fn huelle(
    m: &Raumhuelle,
    z: &Zone,
    h: &Heizung,
    werte: &Raumwerte,
    modell: &mut Rechenmodell,
    r: &mut Raumaufbau,
) {
    let kurzname = r.kurz.clone();
    let mut offen = vec![];
    let mut s = Schrittbau {
        modell: &mut *modell,
        keys: vec![],
    };
    temperatur(&mut s, z, werte, &kurzname, &mut offen);
    geschlossen(&mut s, z, &kurzname, &mut offen);
    for t in &z.teile {
        let key = format!("{kurzname}/teil/{}", teilname(m, t));
        s.dazu(
            format!("{key}/flaeche"),
            Eingabe::neu(
                Art::Geometrie,
                t.flaeche,
                "m²",
                &begrenzt(&t.objekt, "Bauteil"),
                &t.geometrie,
            ),
        );
        let e = h.bauteile.get(&t.key);
        if let Some((g, k, objekt)) = gegenwert(m, t, h) {
            s.dazu(
                format!("{key}/gegen"),
                eingabe(g, Art::Randbedingung, k, &objekt),
            );
        }
        let aus_modell = |wert: f64, einheit: &str, quelle: &str, id: &str, v: &str| {
            Eingabe::neu(
                Art::Kennwert,
                wert,
                einheit,
                &begrenzt(&t.objekt, "Bauteil"),
                &begrenzt(quelle, "Wandaufbau"),
            )
            .mit_material(id, v)
        };
        match (&t.aufbau, e.and_then(|e| e.u.as_ref())) {
            (
                Some(Waermeschutz::U {
                    wert,
                    kennung,
                    version,
                    quelle,
                }),
                _,
            ) => s.dazu(
                format!("{key}/u"),
                aus_modell(*wert, "W/(m²K)", quelle, kennung, version),
            ),
            (
                Some(Waermeschutz::Schichten {
                    r,
                    kennung,
                    version,
                    quelle,
                }),
                _,
            ) => {
                s.dazu(
                    format!("{key}/schichten"),
                    aus_modell(*r, "m²K/W", quelle, kennung, version),
                );
                s.projekt(h, Groesse::Uebergang);
            }
            (_, Some(k)) => s.dazu(
                format!("{key}/u"),
                eingabe(Groesse::UWert, Art::Kennwert, k, &t.objekt),
            ),
            (_, None) => {}
        }
    }
    let keys = s.keys;
    for t in &r.teile {
        for o in &t.offen {
            if !offen.contains(o) {
                offen.push(o.clone());
            }
        }
    }
    r.offen_huelle = offen;
    modell.schritt(
        &format!("huelle_{kurzname}"),
        HUELLE,
        REGEL,
        keys,
        &[("verlust", "W"), ("gewinn", "W"), ("summe", "W")],
    );
}
