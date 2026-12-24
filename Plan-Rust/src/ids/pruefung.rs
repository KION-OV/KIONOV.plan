//! Vergleich der IDS-Anforderungen mit einer IFC-Datei.
//!
//! Fünf Zustände bleiben getrennt: erfüllt, verletzt, fehlend, nicht unterstützt
//! und ungeklärt. Eine Spezifikation gilt nur dann als erfüllt, wenn keine Regel
//! nicht unterstützt oder ungeklärt blieb.
use super::{
    anforderung::{Anzahl, Forderung, Ids, Spezifikation},
    kurz,
    modell::{Modell, Objekt},
    vergleich,
    wert::Vorgabe,
};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};

const MAX_SCHRITTE: usize = 5_000_000;
const MAX_OFFEN: usize = 20_000;
const MAX_ERFUELLT: usize = 5_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stand {
    Erfuellt,
    Verletzt,
    Fehlt,
    NichtUnterstuetzt,
    Ungeklaert,
}
impl Stand {
    pub const ALLE: [Self; 5] = [
        Self::Verletzt,
        Self::Fehlt,
        Self::Ungeklaert,
        Self::NichtUnterstuetzt,
        Self::Erfuellt,
    ];
    pub fn text(self) -> &'static str {
        match self {
            Self::Erfuellt => "Erfüllt",
            Self::Verletzt => "Verletzt",
            Self::Fehlt => "Fehlt",
            Self::NichtUnterstuetzt => "Nicht unterstützt",
            Self::Ungeklaert => "Ungeklärt",
        }
    }
}
pub(super) type Befund = (Stand, String);

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Zeile {
    pub spec: usize,
    /// Ohne Regel betrifft die Zeile Geltungsbereich oder Anzahl.
    pub regel: Option<usize>,
    /// Leer, wenn kein einzelnes Bauteil gemeint ist.
    pub guid: String,
    pub name: String,
    pub klasse: String,
    pub stand: Stand,
    pub text: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gesamt {
    Erfuellt,
    NichtErfuellt,
    Unvollstaendig,
    KeinBauteil,
}
impl Gesamt {
    pub fn text(self) -> &'static str {
        match self {
            Self::Erfuellt => "erfüllt",
            Self::NichtErfuellt => "nicht erfüllt",
            Self::Unvollstaendig => "nicht vollständig prüfbar",
            Self::KeinBauteil => "kein Bauteil betroffen",
        }
    }
}
#[derive(Clone, Debug)]
pub(super) struct SpecErgebnis {
    pub betroffen: usize,
    /// Anzahl je [`Stand`], unabhängig von der Länge der Liste.
    zaehler: [usize; 5],
    pub gesamt: Gesamt,
    pub hinweise: Vec<String>,
}
impl SpecErgebnis {
    pub fn anzahl(&self, s: Stand) -> usize {
        self.zaehler[s as usize]
    }
}
#[derive(Clone, Debug)]
pub(super) struct Ergebnis {
    pub specs: Vec<SpecErgebnis>,
    pub zeilen: Vec<Zeile>,
    /// Die Zähler stimmen, die Liste ist aber gekürzt.
    pub gekuerzt: bool,
    pub hinweise: Vec<String>,
}
impl Ergebnis {
    pub fn anzahl(&self, s: Stand) -> usize {
        self.specs.iter().map(|e| e.anzahl(s)).sum()
    }
}

struct Lauf<'a> {
    modell: &'a Modell,
    zeilen: Vec<Zeile>,
    offen: usize,
    erfuellt: usize,
    schritte: usize,
    gekuerzt: bool,
}
impl Lauf<'_> {
    fn melden(
        &mut self,
        ziel: &mut SpecErgebnis,
        (spec, regel): (usize, Option<usize>),
        o: Option<&Objekt>,
        (stand, text): Befund,
    ) {
        ziel.zaehler[stand as usize] += 1;
        let (zahl, grenze) = if stand == Stand::Erfuellt {
            (&mut self.erfuellt, MAX_ERFUELLT)
        } else {
            (&mut self.offen, MAX_OFFEN)
        };
        if *zahl >= grenze {
            self.gekuerzt = true;
            return;
        }
        *zahl += 1;
        self.zeilen.push(Zeile {
            spec,
            regel,
            guid: o.map_or_else(String::new, |o| o.guid.clone()),
            name: o.map_or_else(String::new, |o| kurz(&o.name)),
            klasse: o.map_or_else(String::new, |o| o.klasse.clone()),
            stand,
            text,
        });
    }
}

/// `None` nach einem Abbruch.
pub(super) fn pruefen(ids: &Ids, modell: &Modell, stop: &AtomicBool) -> Option<Ergebnis> {
    let mut nach_klasse = BTreeMap::<&str, Vec<&Objekt>>::new();
    for o in &modell.objekte {
        nach_klasse.entry(&o.klasse).or_default().push(o);
    }
    let mut lauf = Lauf {
        modell,
        zeilen: Vec::new(),
        offen: 0,
        erfuellt: 0,
        schritte: 0,
        gekuerzt: false,
    };
    let mut specs = Vec::with_capacity(ids.specs.len());
    for (i, spec) in ids.specs.iter().enumerate() {
        specs.push(spezifikation(&mut lauf, i, spec, &nach_klasse, stop)?);
    }
    Some(Ergebnis {
        specs,
        zeilen: lauf.zeilen,
        gekuerzt: lauf.gekuerzt,
        hinweise: modell.hinweise.clone(),
    })
}

fn spezifikation(
    lauf: &mut Lauf,
    nr: usize,
    spec: &Spezifikation,
    nach_klasse: &BTreeMap<&str, Vec<&Objekt>>,
    stop: &AtomicBool,
) -> Option<SpecErgebnis> {
    let mut e = SpecErgebnis {
        betroffen: 0,
        zaehler: [0; 5],
        gesamt: Gesamt::Unvollstaendig,
        hinweise: spec.hinweise.clone(),
    };
    if !spec.versionen.is_empty()
        && !spec
            .versionen
            .iter()
            .any(|v| version(v, &lauf.modell.schema))
    {
        e.hinweise.push(format!(
            "Die IDS nennt {}. Die Datei hat das Schema {}. Geprüft wird trotzdem.",
            kurz(&spec.versionen.join(", ")),
            kurz(&lauf.modell.schema)
        ));
    }
    // Was für alle Bauteile offen bleibt, steht einmal in der Liste.
    let mut geltung_offen = false;
    for f in &spec.geltung {
        for grund in nicht_pruefbar(lauf.modell, f, &mut e.hinweise) {
            geltung_offen = true;
            lauf.melden(
                &mut e,
                (nr, None),
                None,
                (Stand::NichtUnterstuetzt, format!("{} · {grund}", f.text())),
            );
        }
    }
    let mut regeln = Vec::new();
    for (i, r) in spec.regeln.iter().enumerate() {
        let grund = match &r.forderung {
            Forderung::NichtUnterstuetzt { grund, .. } => Some(grund.clone()),
            Forderung::TeilVon { klasse, .. } => unbrauchbar(lauf.modell, klasse, &mut e.hinweise),
            _ => None,
        };
        if let Some(grund) = grund {
            lauf.melden(
                &mut e,
                (nr, Some(i)),
                None,
                (Stand::NichtUnterstuetzt, grund),
            );
        } else {
            regeln.push((i, r));
        }
    }
    if geltung_offen {
        e.gesamt = Gesamt::Unvollstaendig;
        return Some(e);
    }
    let mut unklar = 0usize;
    let klassen = nach_klasse.iter().filter(|(klasse, _)| {
        spec.geltung.iter().all(|f| match f {
            Forderung::Klasse { name, .. } => name.trifft(klasse),
            _ => true,
        })
    });
    for o in klassen.flat_map(|(_, liste)| liste.iter().copied()) {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        lauf.schritte += spec.geltung.len() + regeln.len();
        if lauf.schritte > MAX_SCHRITTE {
            e.hinweise.push(
                "Die Prüfung ist nach fünf Millionen Vergleichen angehalten. Bitte die IDS aufteilen."
                    .into(),
            );
            e.gesamt = Gesamt::Unvollstaendig;
            lauf.melden(
                &mut e,
                (nr, None),
                None,
                (
                    Stand::Ungeklaert,
                    "Nicht alle Bauteile sind geprüft.".into(),
                ),
            );
            return Some(e);
        }
        match gilt(lauf.modell, o, &spec.geltung) {
            Gilt::Nein => continue,
            Gilt::Offen(grund) => {
                unklar += 1;
                lauf.melden(
                    &mut e,
                    (nr, None),
                    Some(o),
                    (
                        Stand::Ungeklaert,
                        format!("Ob die Spezifikation für dieses Bauteil gilt, ist offen. {grund}"),
                    ),
                );
                continue;
            }
            Gilt::Ja => e.betroffen += 1,
        }
        if spec.anzahl == Anzahl::Verboten {
            let text = "Dieses Bauteil ist laut Spezifikation nicht erlaubt.";
            lauf.melden(&mut e, (nr, None), Some(o), (Stand::Verletzt, text.into()));
        } else if spec.regeln.is_empty() {
            let text = "Das geforderte Bauteil ist vorhanden.";
            lauf.melden(&mut e, (nr, None), Some(o), (Stand::Erfuellt, text.into()));
        }
        for &(i, r) in &regeln {
            let befund = vergleich::regel(lauf.modell, o, r);
            lauf.melden(&mut e, (nr, Some(i)), Some(o), befund);
        }
    }
    if e.betroffen == 0 && unklar == 0 && spec.anzahl == Anzahl::Pflicht {
        let text = "Mindestens ein passendes Bauteil ist gefordert. Die Datei enthält keines.";
        lauf.melden(&mut e, (nr, None), None, (Stand::Fehlt, text.into()));
    }
    e.gesamt = if e.anzahl(Stand::Verletzt) + e.anzahl(Stand::Fehlt) > 0 {
        Gesamt::NichtErfuellt
    } else if e.anzahl(Stand::NichtUnterstuetzt) + e.anzahl(Stand::Ungeklaert) > 0 {
        Gesamt::Unvollstaendig
    } else if e.betroffen == 0 && spec.anzahl == Anzahl::Optional {
        Gesamt::KeinBauteil
    } else {
        Gesamt::Erfuellt
    };
    Some(e)
}
fn version(ids: &str, datei: &str) -> bool {
    let datei = datei.to_ascii_uppercase();
    ids == datei || ids.starts_with("IFC4X3") && datei.starts_with("IFC4X3")
}

/// Gründe, aus denen ein Teil des Geltungsbereichs für diese Datei ausfällt.
fn nicht_pruefbar(modell: &Modell, f: &Forderung, hinweise: &mut Vec<String>) -> Vec<String> {
    let name = match f {
        Forderung::NichtUnterstuetzt { grund, .. } => return vec![grund.clone()],
        Forderung::Klasse { name, .. } => name,
        Forderung::TeilVon { klasse, .. } => {
            return unbrauchbar(modell, klasse, hinweise).into_iter().collect()
        }
        _ => return Vec::new(),
    };
    let mut gruende = Vec::new();
    if let Some(k) = modell.andere.iter().find(|k| name.trifft(k)) {
        gruende.push(format!(
            "Die Klasse {} beschreibt weder Bauteil noch Raum oder Typ und wird nicht geprüft.",
            kurz(k)
        ));
    }
    gruende.extend(unbrauchbar(modell, name, hinweise));
    gruende
}
/// Grund, falls keine der genannten Klassen im Schema der Datei vorkommen kann.
/// Trifft das nur auf einen Teil zu, steht es in den Hinweisen.
fn unbrauchbar(modell: &Modell, name: &Vorgabe, hinweise: &mut Vec<String>) -> Option<String> {
    let mut brauchbar = false;
    let mut unbekannt = Vec::new();
    for w in name.einzelwerte()? {
        match modell.abstrakt(w) {
            Some(false) => brauchbar = true,
            Some(true) => unbekannt.push(format!(
                "{} ist nur ein Oberbegriff. IDS verlangt die genaue Klasse.",
                kurz(w)
            )),
            None => unbekannt.push(format!(
                "Die Klasse {} gibt es im Schema {} nicht.",
                kurz(w),
                kurz(&modell.schema)
            )),
        }
    }
    if brauchbar {
        hinweise.extend(unbekannt.into_iter().take(4));
        return None;
    }
    unbekannt.into_iter().next()
}

enum Gilt {
    Ja,
    Nein,
    Offen(String),
}
/// Ein sicheres Nein geht vor. Offen bleibt nur, was wirklich davon abhängt.
fn gilt(modell: &Modell, o: &Objekt, geltung: &[Forderung]) -> Gilt {
    let mut offen = None;
    for f in geltung {
        let (stand, text) = vergleich::forderung(modell, o, f, Anzahl::Pflicht);
        match stand {
            Stand::Erfuellt => {}
            Stand::Verletzt | Stand::Fehlt => return Gilt::Nein,
            Stand::NichtUnterstuetzt | Stand::Ungeklaert => offen = Some(text),
        }
    }
    offen.map_or(Gilt::Ja, Gilt::Offen)
}
