//! ELT-05 · Leitungslängen als Verbraucher des Rechenstands (RECH-01).
//!
//! Strecke        l = √(waagerecht² + Höhenunterschied²)
//! Stromkreis     L = Σ l aller Strecken seiner Wege, jede Strecke einmal
//! Längster Weg   Σ l vom Verteiler bis zum entferntesten Verbraucher
//!
//! Steigstrecken sind Strecken zwischen zwei Geschossen. Zuschläge für
//! Anschluss, Reserve und Verschnitt sind nicht enthalten. Die Werte haben
//! einen eigenen Rechenstand, damit Leistung und Geometrie getrennt veralten.
use super::wege::{Strecke, Verlegung};
use super::*;
use crate::rechnung::{
    pruefsumme, Art, Ausgabe, Eingabe, Herkunft, Rechenmodell, Rechenstand, Verfahren, Werte,
};

const M: &str = "m";
const MM2: &str = "mm²";
const REGEL: (&str, &str) = (
    "KIONOV.plan Leitungslängen aus dem Leitungsnetz ohne Bemessung",
    "Verlegeweg 1",
);
const LEITUNG: (&str, u32) = ("Leitungslänge je Stromkreis", 1);
const NETZ: (&str, u32) = ("Trassen des Leitungsnetzes", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: LEITUNG.0,
        version: LEITUNG.1,
        rechne: leitung,
    },
    Verfahren {
        name: NETZ.0,
        version: NETZ.1,
        rechne: netz,
    },
];

const ERGEBNISSE: &[(&str, &str)] = &[
    ("laenge", M),
    ("steigstrecke", M),
    ("im_geschoss", M),
    ("laengster_weg", M),
    ("strecken", "1"),
    ("verbraucher", "1"),
    ("ohne_weg", "1"),
    ("ohne_angabe", "1"),
];
pub(super) const NETZ_SCHRITT: &str = "leitungsnetz";

pub(super) fn leitung_schritt(nr: u16) -> String {
    format!("leitung_{nr:03}")
}

/// Zulässiger Herkunftstext. Namen aus dem Modell können beliebig lang sein.
fn kurz(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(180)
        .collect()
}

/// Maße einer Strecke eintragen. Der Schlüssel nennt die Vorgängerin, damit
/// eine geänderte Verbindung die Wege veralten lässt.
fn strecke(r: &mut Rechenmodell, basis: &str, id: u32, s: &Strecke) -> Vec<String> {
    let objekt = format!("Strecke {id}");
    let stand = format!("Geometrie {}", &pruefsumme(s)[..16]);
    [
        ("waagerecht", s.waagerecht, M),
        ("hoehe", s.hoehe, M),
        ("geschosse", s.geschosse as f64, "1"),
    ]
    .into_iter()
    .map(|(name, wert, einheit)| {
        let key = format!("{basis}/{name}");
        r.eingabe(
            key.clone(),
            Eingabe::neu(Art::Geometrie, wert, einheit, &objekt, &stand),
        );
        key
    })
    .collect()
}

/// Leitungstyp, Querschnitt und Verlegeart mit Quelle. Fehlendes bleibt als
/// eigene Eingabe sichtbar.
fn angaben(r: &mut Rechenmodell, nr: u16, l: &Leitung) -> Vec<String> {
    let text = |was: &str, a: &Option<Angabe>| {
        a.as_ref().map(|a| {
            Eingabe::neu(
                Art::Randbedingung,
                1.,
                "1",
                &format!("{was} {}", a.text.trim()),
                &a.herkunft(),
            )
        })
    };
    let querschnitt = l.querschnitt.as_ref().map(|b| {
        let objekt = format!("Querschnitt {}", kreisname(nr));
        Eingabe::neu(Art::Kennwert, b.wert, MM2, &objekt, &b.text())
    });
    [
        ("typ", text("Leitungstyp", &l.typ)),
        ("querschnitt", querschnitt),
        ("verlegeart", text("Verlegeart", &l.verlegeart)),
    ]
    .into_iter()
    .map(|(name, eingabe)| {
        let key = format!("leitung/{nr:03}/angabe/{name}");
        let (key, eingabe) = match eingabe {
            Some(e) => (key, e),
            None => (
                format!("{key}/fehlt"),
                Eingabe::neu(Art::Randbedingung, 1., "1", &kreisname(nr), OHNE_QUELLE),
            ),
        };
        r.eingabe(key.clone(), eingabe);
        key
    })
    .collect()
}

/// Eingaben und Rechenschritte aus Verlegewegen und Leitungsangaben.
pub(super) fn modell(e: &Elektro, m: &Modellstand, v: &Verlegung) -> R<Rechenmodell> {
    e.pruefe()?;
    let mut r = Rechenmodell {
        fachmodell: Some(Herkunft {
            objekt: format!("Projekt {}", kurz(&m.projekt)),
            stand: format!(
                "Planindex {} · Eingaben {}",
                m.planindex.chars().take(60).collect::<String>(),
                &pruefsumme(&(e, m))[..16]
            ),
        }),
        ..Default::default()
    };
    let mut je_strecke: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for (id, vor) in v.trassen() {
        let basis = format!("strecke/{id}/nach/{vor}");
        je_strecke.insert(id, strecke(&mut r, &basis, id, &m.netz.strecken[&id]));
    }
    for (&nr, k) in &e.kreise {
        let mut eingaben = angaben(&mut r, nr, &k.leitung);
        if let Some(w) = v.kreise.get(&nr) {
            for id in w.strecken.keys() {
                eingaben.extend(je_strecke[id].iter().cloned());
            }
            for (key, letzte) in &w.enden {
                let k = format!("leitung/{nr:03}/ende/{key}/{letzte}");
                let stand = format!("Strecke {letzte}");
                r.eingabe(
                    k.clone(),
                    Eingabe::neu(Art::Geometrie, 1., "1", key, &stand),
                );
                eingaben.push(k);
            }
            for (key, s) in &w.offen {
                let k = format!("leitung/{nr:03}/offen/{key}");
                r.eingabe(
                    k.clone(),
                    Eingabe::neu(Art::Randbedingung, 1., "1", key, &kurz(&s.grund)),
                );
                eingaben.push(k);
            }
        }
        r.schritt(&leitung_schritt(nr), LEITUNG, REGEL, eingaben, ERGEBNISSE);
    }
    let mut eingaben: Vec<String> = je_strecke.into_values().flatten().collect();
    for &id in &v.frei {
        let basis = format!("strecke/{id}/frei");
        eingaben.extend(strecke(&mut r, &basis, id, &m.netz.strecken[&id]));
    }
    if !eingaben.is_empty() {
        r.schritt(
            NETZ_SCHRITT,
            NETZ,
            REGEL,
            eingaben,
            &[
                ("belegt", M),
                ("frei", M),
                ("steigstrecke", M),
                ("anzahl_frei", "1"),
            ],
        );
    }
    Ok(r)
}

/// Wege übernehmen und nur die betroffenen Schritte neu rechnen.
pub(super) fn aktualisiere(
    s: &mut Rechenstand,
    e: &Elektro,
    m: &Modellstand,
    v: &Verlegung,
) -> R<Vec<String>> {
    s.uebernehme(modell(e, m, v)?)?;
    s.rechne(VERFAHREN)
}

fn nummer(text: &str, key: &str) -> R<u32> {
    text.parse()
        .map_err(|_| format!("{key} · Strecke ist nicht lesbar."))
}

/// Länge und Steiganteil einer Strecke mit Zwischenwert im Laufprotokoll.
fn messen(w: &Werte, basis: &str, id: u32, out: &mut Ausgabe) -> R<(f64, f64)> {
    let laenge = w
        .get(&format!("{basis}/waagerecht"), M)?
        .hypot(w.get(&format!("{basis}/hoehe"), M)?);
    let steigt = w.get(&format!("{basis}/geschosse"), "1")? > 0.;
    out.zwischenwert(&format!("strecke/{id}/laenge"), laenge, M);
    Ok((laenge, if steigt { laenge } else { 0. }))
}

fn leitung(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    let mut strecken: BTreeMap<u32, (u32, f64)> = BTreeMap::new();
    let mut enden: Vec<(&str, u32)> = Vec::new();
    let (mut laenge, mut steig, mut im_geschoss) = (0., 0., 0.);
    let (mut ohne_weg, mut ohne_angabe) = (0., 0.);
    for k in w.schluessel() {
        if let Some(basis) = k
            .strip_suffix("/waagerecht")
            .filter(|b| b.starts_with("strecke/"))
        {
            let mut teile = basis.split('/').skip(1);
            let id = nummer(teile.next().unwrap_or_default(), k)?;
            let vor = nummer(teile.nth(1).unwrap_or_default(), k)?;
            let (l, s) = messen(w, basis, id, &mut out)?;
            laenge += l;
            steig += s;
            im_geschoss += l - s;
            strecken.insert(id, (vor, l));
            continue;
        }
        let Some((_, rest)) = k
            .strip_prefix("leitung/")
            .and_then(|rest| rest.split_once('/'))
        else {
            continue;
        };
        if let Some((key, letzte)) = rest
            .strip_prefix("ende/")
            .and_then(|ende| ende.rsplit_once('/'))
        {
            enden.push((key, nummer(letzte, k)?));
        } else if rest.starts_with("offen/") {
            ohne_weg += 1.;
        } else if rest.starts_with("angabe/") && rest.ends_with("/fehlt") {
            ohne_angabe += 1.;
        } else if rest == "angabe/querschnitt" {
            out.zwischenwert("querschnitt", w.get(k, MM2)?, MM2);
        }
    }
    let mut laengster = 0_f64;
    for (key, letzte) in &enden {
        let (mut at, mut summe, mut schritte) = (*letzte, 0., 0);
        while at != 0 {
            let (vor, l) = strecken
                .get(&at)
                .ok_or_else(|| format!("Strecke {at} fehlt im Weg."))?;
            summe += *l;
            at = *vor;
            schritte += 1;
            if schritte > strecken.len() {
                return Err(format!("{key} · Der Weg bildet einen Ring."));
            }
        }
        out.zwischenwert(&format!("weg/{key}"), summe, M);
        laengster = laengster.max(summe);
    }
    out.wert("laenge", laenge)
        .wert("steigstrecke", steig)
        .wert("im_geschoss", im_geschoss)
        .wert("laengster_weg", laengster)
        .wert("strecken", strecken.len() as f64)
        .wert("verbraucher", enden.len() as f64)
        .wert("ohne_weg", ohne_weg)
        .wert("ohne_angabe", ohne_angabe);
    if ohne_weg > 0. {
        out.warnung(format!(
            "{ohne_weg:.0} Verbraucher ohne vollständigen Weg. Ihre Strecken fehlen in der Länge."
        ));
    }
    if ohne_angabe > 0. {
        out.warnung(format!(
            "{ohne_angabe:.0} von 3 Angaben zur Leitung fehlen."
        ));
    }
    Ok(out)
}

fn netz(w: &Werte) -> R<Ausgabe> {
    let mut out = Ausgabe::default();
    let (mut belegt, mut frei, mut steig, mut anzahl) = (0., 0., 0., 0.);
    for k in w.schluessel() {
        let Some(basis) = k.strip_suffix("/waagerecht") else {
            continue;
        };
        let id = nummer(basis.split('/').nth(1).unwrap_or_default(), k)?;
        let (l, s) = messen(w, basis, id, &mut out)?;
        steig += s;
        if basis.ends_with("/frei") {
            frei += l;
            anzahl += 1.;
        } else {
            belegt += l;
        }
    }
    out.wert("belegt", belegt)
        .wert("frei", frei)
        .wert("steigstrecke", steig)
        .wert("anzahl_frei", anzahl);
    if anzahl > 0. {
        out.warnung(format!(
            "{anzahl:.0} Strecken gehören zu keinem vollständigen Weg eines Stromkreises."
        ));
    }
    Ok(out)
}

/// Gültige Länge eines Stromkreises für die Anzeige.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Laenge {
    pub gesamt: f64,
    pub steigstrecke: f64,
    pub im_geschoss: f64,
    pub laengster_weg: f64,
    pub verbraucher: usize,
    pub ohne_weg: usize,
    pub ohne_angabe: usize,
    pub warnungen: Vec<String>,
    /// Kurzform der Eingabeprüfsumme dieses Laufs.
    pub eingaben: String,
}
impl Laenge {
    pub fn lies(s: &Rechenstand, nr: u16) -> Option<Self> {
        let lauf = s.ergebnisse.get(&leitung_schritt(nr))?.gueltig()?;
        let wert = |n: &str| lauf.wert(n).unwrap_or_default();
        Some(Self {
            gesamt: wert("laenge"),
            steigstrecke: wert("steigstrecke"),
            im_geschoss: wert("im_geschoss"),
            laengster_weg: wert("laengster_weg"),
            verbraucher: wert("verbraucher") as usize,
            ohne_weg: wert("ohne_weg") as usize,
            ohne_angabe: wert("ohne_angabe") as usize,
            warnungen: lauf.warnungen.clone(),
            eingaben: lauf.eingabe_hash.chars().take(12).collect(),
        })
    }
    /// Alle Verbraucher haben einen Weg und alle Angaben eine Quelle.
    pub fn geklaert(&self) -> bool {
        self.verbraucher > 0 && self.ohne_weg == 0 && self.ohne_angabe == 0
    }
}
