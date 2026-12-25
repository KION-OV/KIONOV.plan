//! SAN-02 · Warmwasser eines Strangs. Die Übergabe ist der Anschluss am
//! Erwärmer. Zapfungen stehen je Nutzungseinheit mit Quelle.
//!
//! | Schritt | Rechnung |
//! |---|---|
//! | `bedarf-<nn>` | Wärme und größte gleichzeitige Zapfung einer Einheit |
//! | `erzeugung-<nn>` | Leistung im Durchfluss oder Speicher nach Summenlinie |
//! | `bedarf-alle`, `erzeugung-alle` | dasselbe für einen gemeinsamen Erwärmer |
//! | `inhalt_<Punkt>` | Wasserinhalt der Leitung bis zur Entnahme |
//! | `grenze_<Punkt>` | Vergleich mit der eingetragenen Grenze |
use super::block::{
    feld, meldungen, merke_angaben, merke_mass, merke_posten, ordne, rechne, Block, Form, Kennfeld,
    Meldung, Stufe,
};
use super::{netz::Ordnung, text_ok, Kennwerte, Netz, Punktart, R};
use crate::rechnung::{Art, Eingabe, Herkunft, Rechenmodell, Rechenstand, Verfahren};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod fachauftrag; // KI-10
mod verfahren;
pub(crate) use fachauftrag::FACHAUFTRAG;

/// Auswahl zwischen Speicher und Durchfluss.
pub(super) const ARTEN: [(&str, &str); 2] =
    [("speicher", "Speicher"), ("durchfluss", "Durchfluss")];

const LEISTUNG: Kennfeld = feld("leistung", "Heizleistung", "W", 1., 1e7);
const NUTZBAR: Kennfeld = feld("nutzbar", "Nutzbarer Anteil des Speichers", "1", 0.01, 1.);
const VERLUST: Kennfeld = feld(
    "verlust",
    "Bereitschaftsverlust des Speichers",
    "W",
    0.,
    1e6,
);

/// Angaben für den ganzen Strang.
pub(super) const WASSER: Form = Form {
    titel: "Wasser und gemeinsamer Erwärmer",
    felder: &[
        feld("kalt", "Kaltwassertemperatur", "°C", 0., 60.),
        feld("heiss", "Temperatur am Erwärmer", "°C", 1., 100.),
        feld("dichte", "Dichte", "kg/m³", 900., 1100.),
        feld("waerme", "Spezifische Wärmekapazität", "kJ/(kg·K)", 1., 10.),
        feld(
            "grenze",
            "Zulässiger Wasserinhalt bis zur Entnahme",
            "l",
            0.,
            1000.,
        ),
        LEISTUNG,
        NUTZBAR,
        VERLUST,
    ],
    liste: "",
    spalten: &[],
    wahl: &[("art", "Gemeinsamer Erwärmer")],
    bezug: "",
};
/// Angaben einer Nutzungseinheit.
pub(super) const EINHEIT: Form = Form {
    titel: "Nutzungseinheit",
    felder: &[LEISTUNG, NUTZBAR, VERLUST],
    liste: "Zapfungen eines Tages",
    spalten: &[
        feld("menge", "Menge", "l", 0.01, 1e5),
        feld("temperatur", "Nutztemperatur", "°C", 0., 100.),
        feld("beginn", "Beginn", "h", 0., 24.),
        feld("dauer", "Dauer", "min", 0.1, 1440.),
    ],
    wahl: &[("art", "Eigener Erwärmer")],
    bezug: "Zugeordnete Entnahmestellen",
};

/// Warmwasserangaben eines Strangs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Warm {
    #[serde(skip_serializing_if = "Block::is_empty")]
    pub wasser: Block,
    /// Schlüssel ist der Name der Nutzungseinheit.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub einheiten: BTreeMap<String, Block>,
    /// SAN-03: Zirkulation. Die Bezüge nennen die Strecken mit Rücklauf.
    #[serde(skip_serializing_if = "Block::is_empty")]
    pub kreis: Block,
    /// SAN-03: Abweichungen einzelner Strecken.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub strecken: BTreeMap<u32, Block>,
}
impl Warm {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn pruefe(&self, strang: u16, rohre: &BTreeMap<String, super::Rohr>) -> R<()> {
        let was = format!("Warmwasser {strang:02}");
        if self.einheiten.len() > 500 {
            return Err(format!("{was} · Zu viele Nutzungseinheiten."));
        }
        self.wasser.pruefe(&WASSER, &was)?;
        art_pruefen(&self.wasser, &was)?;
        super::kreis::pruefe(self, &was, rohre)?;
        for (name, e) in &self.einheiten {
            if !text_ok(name, 60) {
                return Err(format!("{was} · Name der Nutzungseinheit prüfen."));
            }
            let was = format!("{was} · {name}");
            e.pruefe(&EINHEIT, &was)?;
            art_pruefen(e, &was)?;
            if e.bezug.iter().any(|b| b.parse::<u32>().is_err()) {
                return Err(format!("{was} · Entnahmestelle prüfen."));
            }
        }
        Ok(())
    }
}
fn art_pruefen(b: &Block, was: &str) -> R<()> {
    match b.text("art") {
        Some(a) if !ARTEN.iter().any(|x| x.0 == a) => {
            Err(format!("{was} · Speicher oder Durchfluss wählen."))
        }
        _ => Ok(()),
    }
}

const REGEL: (&str, &str) = (
    "KIONOV.plan Warmwasser · Zapfplan mit Quelle, täglich wiederholt · Wärmebilanz und Summenlinie",
    "kionov.warmwasser.v1",
);
const BEDARF: (&str, u32) = ("Warmwasserbedarf", 1);
const DURCHFLUSS: (&str, u32) = ("Durchflusserwärmung", 1);
const SPEICHER: (&str, u32) = ("Speicher nach Summenlinie", 1);
const UNGEWAEHLT: (&str, u32) = ("Erwärmung nicht gewählt", 1);
const INHALT: (&str, u32) = ("Wasserinhalt bis zur Entnahme", 1);
const GRENZE: (&str, u32) = ("Vergleich mit zulässigem Wasserinhalt", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: BEDARF.0,
        version: BEDARF.1,
        rechne: verfahren::bedarf,
    },
    Verfahren {
        name: DURCHFLUSS.0,
        version: DURCHFLUSS.1,
        rechne: verfahren::durchfluss,
    },
    Verfahren {
        name: SPEICHER.0,
        version: SPEICHER.1,
        rechne: verfahren::speicher,
    },
    Verfahren {
        name: UNGEWAEHLT.0,
        version: UNGEWAEHLT.1,
        rechne: verfahren::ungewaehlt,
    },
    Verfahren {
        name: INHALT.0,
        version: INHALT.1,
        rechne: verfahren::inhalt,
    },
    Verfahren {
        name: GRENZE.0,
        version: GRENZE.1,
        rechne: verfahren::grenze,
    },
];

/// Ergebnis eines Warmwasserstrangs. Ohne Rechenstand sperrt ein Netzbefund.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ergebnis {
    pub stand: Option<Rechenstand>,
    pub meldungen: Vec<Meldung>,
    /// Namen der Nutzungseinheiten in der Reihenfolge der Schritte.
    pub namen: Vec<String>,
}
impl Ergebnis {
    pub fn wert(&self, bezug: &str) -> Option<f64> {
        self.stand.as_ref()?.wert(bezug)
    }
    /// Lesbarer Name eines Schritts.
    pub fn titel(&self, schritt: &str) -> Option<String> {
        if let Some((art, nr)) = schritt.split_once('-') {
            let wer = match nr.parse::<usize>() {
                Ok(n) => self.namen.get(n)?.clone(),
                Err(_) => "Alle Nutzungseinheiten".to_string(),
            };
            let was = if art == "bedarf" {
                "Bedarf"
            } else {
                "Erwärmung"
            };
            return Some(format!("{was} · {wer}"));
        }
        let (art, nr) = schritt.split_once('_')?;
        match art {
            "inhalt" => Some(format!("Wasserinhalt bis Entnahmestelle {nr}")),
            "grenze" => Some(format!("Grenze an Entnahmestelle {nr}")),
            _ => None,
        }
    }
}

/// Kennung des Fachmodells im Rechenstand.
pub(super) fn herkunft(name: &str, netz: &Netz, k: &Kennwerte, index: &str) -> Herkunft {
    let index = index.trim();
    let index = if index.is_empty() { "offen" } else { index };
    Herkunft {
        objekt: format!("{name} · {}", netz.name),
        stand: format!("Planindex {index} · Eingaben r{}", k.revision),
    }
}

/// Länge und Innendurchmesser einer Strecke. Ein fehlendes Rohr meldet das
/// Verfahren.
pub(super) fn strecke_eingaben(
    r: &mut Rechenmodell,
    ein: &mut Vec<String>,
    netz: &Netz,
    k: &Kennwerte,
    id: u32,
) {
    let laenge = netz.strecken[&id].laenge;
    let objekt = format!("Netzstrecke {id}/Länge");
    merke_mass(
        r,
        ein,
        format!("strecke/{id}/laenge"),
        (laenge, "m"),
        &objekt,
    );
    let rohr = k
        .straenge
        .get(&netz.strang)
        .and_then(|s| s.strecken.get(&id))
        .and_then(|a| a.rohr.as_ref())
        .and_then(|n| k.rohre.get_key_value(n));
    if let Some((kennung, rohr)) = rohr {
        let objekt = format!("Rohr {kennung}/Innendurchmesser");
        let e = Eingabe::neu(
            Art::Kennwert,
            rohr.innen,
            "mm",
            &objekt,
            &rohr.quelle.kurz(),
        );
        super::block::merke(r, ein, format!("strecke/{id}/innen"), e);
    }
}

const STOFF: [&str; 4] = ["kalt", "heiss", "dichte", "waerme"];
const ERWAERMER: [&str; 3] = ["leistung", "nutzbar", "verlust"];

/// Rechenmodell eines Strangs. `zirkuliert` nennt Strecken, in denen das
/// Wasser umläuft. Sie zählen nicht zum Wasserinhalt bis zur Entnahme.
pub(super) fn modell(
    netz: &Netz,
    o: &Ordnung,
    k: &Kennwerte,
    warm: &Warm,
    zirkuliert: &BTreeSet<u32>,
    index: &str,
) -> Rechenmodell {
    let mut r = Rechenmodell {
        fachmodell: Some(herkunft("Warmwasser", netz, k, index)),
        ..Default::default()
    };
    let gemeinsam = warm.wasser.text("art");
    let einheiten: Vec<(String, &String, &Block)> = warm
        .einheiten
        .iter()
        .enumerate()
        .map(|(i, (name, b))| (format!("{i:02}"), name, b))
        .collect();
    let mut alle = Vec::new();
    for (nr, name, b) in &einheiten {
        let mut ein = Vec::new();
        let wasser = ("Warmwasser", Some(&warm.wasser), &WASSER);
        merke_angaben(&mut r, &mut ein, "wasser", wasser, &STOFF);
        let mut zapfungen = Vec::new();
        let basis = format!("einheit/{nr}");
        merke_posten(
            &mut r,
            &mut zapfungen,
            &basis,
            (name.as_str(), *b, &EINHEIT),
        );
        alle.extend(zapfungen.iter().cloned());
        ein.extend(zapfungen);
        bedarf(&mut r, nr, ein.clone());
        // Ein gemeinsamer Erwärmer ersetzt die offene Wahl je Einheit.
        if b.text("art").is_none() && gemeinsam.is_some() {
            continue;
        }
        merke_angaben(
            &mut r,
            &mut ein,
            &basis,
            (name.as_str(), Some(*b), &EINHEIT),
            &ERWAERMER,
        );
        erzeugung(&mut r, nr, b.text("art"), ein);
    }
    if !einheiten.is_empty() {
        let mut ein = Vec::new();
        let wasser = ("Warmwasser", Some(&warm.wasser), &WASSER);
        merke_angaben(&mut r, &mut ein, "wasser", wasser, &STOFF);
        ein.extend(alle);
        bedarf(&mut r, "alle", ein.clone());
        if gemeinsam.is_some() {
            merke_angaben(&mut r, &mut ein, "erwaermer", wasser, &ERWAERMER);
            erzeugung(&mut r, "alle", gemeinsam, ein);
        }
    }
    for (id, p) in netz.entnahmen() {
        let mut ein = Vec::new();
        for s in o.weg(netz, id) {
            if !zirkuliert.contains(&s) {
                strecke_eingaben(&mut r, &mut ein, netz, k, s);
            }
        }
        // Der volle Durchfluss der Entnahmestelle, ohne Gleichzeitigkeit.
        if let Some(m) = p.menge {
            let objekt = format!("Entnahmestelle {id}/Durchfluss");
            let e = Eingabe::neu(Art::Annahme, m * 0.001, "m³/h", &objekt, "Leitungsnetz");
            super::block::merke(&mut r, &mut ein, format!("entnahme/{id}/durchfluss"), e);
        }
        r.schritt(
            &format!("inhalt_{id}"),
            INHALT,
            REGEL,
            ein,
            &[("inhalt", "l"), ("leitungsweg", "m")],
        );
        let mut ein = vec![format!("inhalt_{id}.inhalt")];
        let wasser = ("Warmwasser", Some(&warm.wasser), &WASSER);
        merke_angaben(&mut r, &mut ein, "wasser", wasser, &["grenze"]);
        r.schritt(
            &format!("grenze_{id}"),
            GRENZE,
            REGEL,
            ein,
            &[("reserve", "l")],
        );
    }
    r
}
fn bedarf(r: &mut Rechenmodell, nr: &str, ein: Vec<String>) {
    r.schritt(
        &format!("bedarf-{nr}"),
        BEDARF,
        REGEL,
        ein,
        &[
            ("tagesbedarf", "kWh"),
            ("volumen", "l"),
            ("spitzenleistung", "W"),
            ("spitzendurchfluss", "m³/h"),
        ],
    );
}
fn erzeugung(r: &mut Rechenmodell, nr: &str, art: Option<&str>, ein: Vec<String>) {
    let methode = match art {
        Some("speicher") => SPEICHER,
        Some("durchfluss") => DURCHFLUSS,
        _ => UNGEWAEHLT,
    };
    r.schritt(
        &format!("erzeugung-{nr}"),
        methode,
        REGEL,
        ein,
        &[("leistung", "W"), ("speicher", "l")],
    );
}

/// Strang auswerten. `None`, solange er kein Warmwasser führt.
pub(super) fn auswerten(netz: &Netz, o: &Ordnung, k: &Kennwerte, index: &str) -> Option<Ergebnis> {
    let warm = k.warm.get(&netz.strang)?;
    let mut out = Ergebnis {
        namen: warm.einheiten.keys().cloned().collect(),
        ..Default::default()
    };
    zuordnung(netz, warm, &mut out.meldungen);
    if o.gesperrt() {
        let text = "Zuerst die Befunde im Leitungsnetz klären.";
        out.meldungen.push(Meldung::neu(Stufe::Offen, None, text));
        return Some(out);
    }
    if warm.einheiten.is_empty() {
        let text = "Nutzungseinheit mit Zapfungen eintragen.";
        out.meldungen.push(Meldung::neu(Stufe::Offen, None, text));
    }
    let zirkuliert = super::kreis::zirkuliert(netz, o, warm);
    let m = modell(netz, o, k, warm, &zirkuliert, index);
    match rechne(m, VERFAHREN) {
        Ok(s) => {
            out.meldungen.extend(meldungen(&s));
            out.stand = Some(s);
        }
        Err(e) => out.meldungen.push(Meldung::neu(Stufe::Offen, None, e)),
    }
    ordne(&mut out.meldungen);
    Some(out)
}

/// Bezüge auf entfernte Entnahmestellen und Strecken löschen. Liefert deren
/// Anzahl.
pub(super) fn aufraeumen(w: &mut Warm, netz: &Netz) -> usize {
    let entnahme = |t: &String| {
        t.parse::<u32>()
            .ok()
            .and_then(|id| netz.punkte.get(&id))
            .is_some_and(|p| p.art == Punktart::Entnahme)
    };
    let strecke = |t: &String| {
        t.parse::<u32>()
            .is_ok_and(|id| netz.strecken.contains_key(&id))
    };
    let mut weg = w.kreis.bezug.len() + w.strecken.len();
    w.kreis.bezug.retain(strecke);
    w.strecken.retain(|id, _| netz.strecken.contains_key(id));
    weg -= w.kreis.bezug.len() + w.strecken.len();
    for e in w.einheiten.values_mut() {
        let vorher = e.bezug.len();
        e.bezug.retain(entnahme);
        weg += vorher - e.bezug.len();
    }
    weg
}

/// Jede Entnahmestelle gehört zu genau einer Nutzungseinheit.
fn zuordnung(netz: &Netz, warm: &Warm, out: &mut Vec<Meldung>) {
    for (id, _) in netz.entnahmen() {
        let key = id.to_string();
        let namen: Vec<&str> = warm
            .einheiten
            .iter()
            .filter(|(_, b)| b.bezug.contains(&key))
            .map(|(n, _)| n.as_str())
            .collect();
        if namen.is_empty() {
            let text = format!("Entnahmestelle {id} gehört noch zu keiner Nutzungseinheit.");
            out.push(Meldung::neu(Stufe::Hinweis, Some(id), text));
        } else if namen.len() > 1 {
            let text = format!(
                "Entnahmestelle {id} steht in mehreren Nutzungseinheiten: {}.",
                namen.join(", ")
            );
            out.push(Meldung::neu(Stufe::Warnung, Some(id), text));
        }
    }
    for (name, b) in &warm.einheiten {
        for key in &b.bezug {
            let da = key
                .parse::<u32>()
                .ok()
                .and_then(|id| netz.punkte.get(&id))
                .is_some_and(|p| p.art == Punktart::Entnahme);
            if !da {
                let text = format!("{name} · Entnahmestelle {key} fehlt im Leitungsnetz.");
                out.push(Meldung::neu(Stufe::Warnung, None, text));
            }
        }
    }
}
