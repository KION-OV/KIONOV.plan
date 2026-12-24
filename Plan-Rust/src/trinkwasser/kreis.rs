//! SAN-03 · Zirkulation eines Warmwasserstrangs. Jede gewählte Strecke hat
//! neben dem Vorlauf einen Rücklauf zum Erwärmer. Gerechnet wird der Zustand
//! ohne Zapfung.
//!
//! | Schritt | Rechnung |
//! |---|---|
//! | `last_<Strecke>` | Wärmeverlust für die Auslegung, auch dahinter |
//! | `umlauf` | nötiger Volumenstrom aus Verlust und Temperaturabfall |
//! | `strom_<Strecke>` | Aufteilung nach den Verlusten hinter dem Abzweig |
//! | `vorlauf_<Strecke>`, `ruecklauf_<Strecke>` | Temperatur am Leitungsende |
//! | `bilanz` | Rücklauftemperatur und Verlustleistung |
//! | `druck_<Strecke>`, `strang_<Punkt>` | Druckverlust hin und zurück |
//! | `pumpe` | Förderdruck und Drosselung je Strang |
use super::block::{
    feld, meldungen, merke, merke_angaben, ordne, rechne, Block, Form, Kennfeld, Meldung, Stufe,
};
use super::warmwasser::{herkunft, strecke_eingaben, Warm, WASSER};
use super::{netz::Ordnung, Kennwerte, Netz, Rohr, R};
use crate::rechnung::{Art, Eingabe, Rechenmodell, Rechenstand, Verfahren};
use std::collections::{BTreeMap, BTreeSet};

mod verfahren;

const UMGEBUNG: Kennfeld = feld("umgebung", "Umgebungstemperatur", "°C", -30., 80.);
const U_VOR: Kennfeld = feld(
    "u_vor",
    "Wärmedurchgang je Meter Vorlauf",
    "W/(m·K)",
    0.001,
    50.,
);
const U_RUECK: Kennfeld = feld(
    "u_rueck",
    "Wärmedurchgang je Meter Rücklauf",
    "W/(m·K)",
    0.001,
    50.,
);

/// Angaben für den ganzen Kreis.
pub(super) const KREIS: Form = Form {
    titel: "Zirkulation im ganzen Strang",
    felder: &[
        feld("abfall", "Zulässiger Temperaturabfall", "K", 0.1, 50.),
        feld("mindest", "Mindesttemperatur im Rücklauf", "°C", 0., 100.),
        UMGEBUNG,
        U_VOR,
        U_RUECK,
        feld(
            "geraete",
            "Druckverlust von Erwärmer, Rückflussverhinderer und Ventilen",
            "Pa",
            0.,
            1e6,
        ),
        feld("pumpe", "Vorhandener Förderdruck der Pumpe", "Pa", 0., 1e6),
    ],
    liste: "",
    spalten: &[],
    wahl: &[("rohr", "Rohr des Rücklaufs")],
    bezug: "Strecken mit Rücklauf",
};
/// Abweichungen einer Strecke. Was offen bleibt, gilt aus dem ganzen Strang.
pub(super) const STRECKE: Form = Form {
    titel: "Abweichung an dieser Strecke",
    felder: &[
        UMGEBUNG,
        U_VOR,
        U_RUECK,
        feld("laenge_rueck", "Länge des Rücklaufs", "m", 0.01, 10_000.),
        feld("zeta", "Summe ζ im Rücklauf", "1", 0., 10_000.),
    ],
    liste: "",
    spalten: &[],
    wahl: &[("rohr", "Rohr des Rücklaufs")],
    bezug: "",
};

pub(super) fn pruefe(w: &Warm, was: &str, rohre: &BTreeMap<String, Rohr>) -> R<()> {
    let rohr_da = |b: &Block| match b.text("rohr") {
        Some(r) if !rohre.contains_key(r) => Err(format!("{was} · Rohr {r} ist nicht angelegt.")),
        _ => Ok(()),
    };
    w.kreis.pruefe(&KREIS, was)?;
    rohr_da(&w.kreis)?;
    if w.kreis.bezug.iter().any(|b| b.parse::<u32>().is_err()) {
        return Err(format!("{was} · Strecke mit Rücklauf prüfen."));
    }
    if w.strecken.len() > 100_000 {
        return Err(format!("{was} · Zu viele Angaben."));
    }
    for (id, b) in &w.strecken {
        b.pruefe(&STRECKE, &format!("{was} · Strecke {id}"))?;
        rohr_da(b)?;
    }
    Ok(())
}

const REGEL: (&str, &str) = (
    "KIONOV.plan Zirkulation · Zustand ohne Zapfung · stationäre Abkühlung, Aufteilung nach Wärmeverlust",
    "kionov.zirkulation.v1",
);
const LAST: (&str, u32) = ("Wärmeverlust je Strecke", 1);
const UMLAUF: (&str, u32) = ("Volumenstrom der Zirkulation", 1);
const STROM: (&str, u32) = ("Aufteilung am Abzweig", 1);
const VORLAUF: (&str, u32) = ("Abkühlung im Vorlauf", 1);
const RUECKLAUF: (&str, u32) = ("Abkühlung im Rücklauf", 1);
const BILANZ: (&str, u32) = ("Wärmebilanz der Zirkulation", 1);
const DRUCK: (&str, u32) = ("Druckverlust hin und zurück", 1);
const STRANG: (&str, u32) = ("Druckverlust je Strang", 1);
const PUMPE: (&str, u32) = ("Förderdruck der Pumpe", 1);

const fn eintrag(m: (&'static str, u32), rechne: crate::rechnung::Rechnung) -> Verfahren {
    Verfahren {
        name: m.0,
        version: m.1,
        rechne,
    }
}
pub(super) const VERFAHREN: &[Verfahren] = &[
    eintrag(LAST, verfahren::last),
    eintrag(UMLAUF, verfahren::umlauf),
    eintrag(STROM, verfahren::strom),
    eintrag(VORLAUF, verfahren::vorlauf),
    eintrag(RUECKLAUF, verfahren::ruecklauf),
    eintrag(BILANZ, verfahren::bilanz),
    eintrag(DRUCK, verfahren::druck),
    eintrag(STRANG, verfahren::strang),
    eintrag(PUMPE, verfahren::pumpe),
];

/// Zirkulierte Strecken als Baum ab dem Erwärmer.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Baum {
    pub strecken: BTreeSet<u32>,
    /// Vorgelagerte Strecke. Fehlt sie, beginnt die Strecke am Erwärmer.
    pub vor: BTreeMap<u32, u32>,
    pub danach: BTreeMap<u32, Vec<u32>>,
    /// Strangende: Punkt und seine letzte zirkulierte Strecke.
    pub enden: BTreeMap<u32, u32>,
}
impl Baum {
    /// Jede Strecke braucht den Rücklauf aller Strecken davor.
    fn neu(netz: &Netz, o: &Ordnung, wahl: &BTreeSet<u32>) -> Result<Self, Vec<Meldung>> {
        let mut out = Self::default();
        let mut fehler = Vec::new();
        for id in wahl {
            if !netz.strecken.contains_key(id) {
                let text = format!("Zirkulation · Strecke {id} fehlt im Leitungsnetz.");
                fehler.push(Meldung::neu(Stufe::Offen, None, text));
                continue;
            }
            let Some((&punkt, _)) = o.zulauf.iter().find(|(_, s)| *s == id) else {
                continue;
            };
            let weg = o.weg(netz, punkt);
            if let Some(luecke) = weg.iter().find(|s| !wahl.contains(*s)) {
                let text = format!(
                    "Strecke {id} · Rücklauf ohne Verbindung zum Erwärmer. Auch Strecke {luecke} auswählen."
                );
                fehler.push(Meldung::neu(Stufe::Offen, Some(*id), text));
                continue;
            }
            out.strecken.insert(*id);
            if weg.len() > 1 {
                let davor = weg[weg.len() - 2];
                out.vor.insert(*id, davor);
                out.danach.entry(davor).or_default().push(*id);
            }
            let weiter = o
                .abgang
                .get(&punkt)
                .is_some_and(|v| v.iter().any(|s| wahl.contains(s)));
            if !weiter {
                out.enden.insert(punkt, *id);
            }
        }
        if fehler.is_empty() {
            Ok(out)
        } else {
            Err(fehler)
        }
    }
    fn anfang(&self) -> Vec<u32> {
        self.strecken
            .iter()
            .filter(|s| !self.vor.contains_key(*s))
            .copied()
            .collect()
    }
    /// Strecken, die am selben Abzweig beginnen, die eigene eingeschlossen.
    fn nachbarn(&self, id: u32) -> Vec<u32> {
        match self.vor.get(&id) {
            Some(v) => self.danach[v].clone(),
            None => self.anfang(),
        }
    }
    fn weg(&self, id: u32) -> Vec<u32> {
        let mut out = vec![id];
        let mut s = id;
        while let Some(&v) = self.vor.get(&s) {
            out.push(v);
            s = v;
        }
        out.reverse();
        out
    }
}

/// Gewählte Strecken ohne unlesbare Bezüge.
pub(super) fn wahl(w: &Warm) -> BTreeSet<u32> {
    w.kreis
        .bezug
        .iter()
        .filter_map(|b| b.parse().ok())
        .collect()
}

/// Strecken, in denen das Wasser umläuft. Leer, solange der Kreis eine Lücke
/// hat.
pub(super) fn zirkuliert(netz: &Netz, o: &Ordnung, w: &Warm) -> BTreeSet<u32> {
    match Baum::neu(netz, o, &wahl(w)) {
        Ok(b) => b.strecken,
        Err(_) => BTreeSet::new(),
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Ergebnis {
    pub baum: Baum,
    pub stand: Option<Rechenstand>,
    pub meldungen: Vec<Meldung>,
}
impl Ergebnis {
    pub fn wert(&self, bezug: &str) -> Option<f64> {
        self.stand.as_ref()?.wert(bezug)
    }
    pub fn zwischenwert(&self, schritt: &str, name: &str) -> Option<f64> {
        let l = self.stand.as_ref()?.ergebnisse.get(schritt)?.gueltig()?;
        l.zwischenwerte.get(name).map(|v| v.0)
    }
}
/// Lesbarer Name eines Schritts.
pub(super) fn titel(schritt: &str) -> Option<String> {
    match schritt {
        "umlauf" => return Some("Volumenstrom der Pumpe".into()),
        "bilanz" => return Some("Wärmebilanz am Erwärmer".into()),
        "pumpe" => return Some("Förderdruck der Pumpe".into()),
        _ => {}
    }
    let (art, nr) = schritt.split_once('_')?;
    let was = match art {
        "last" => "Wärmeverlust",
        "strom" => "Volumenstrom",
        "vorlauf" => "Vorlauf",
        "ruecklauf" => "Rücklauf",
        "druck" => "Druckverlust",
        "strang" => return Some(format!("Strang bis Punkt {nr}")),
        _ => return None,
    };
    Some(format!("Strecke {nr} · {was}"))
}

const STOFF: [&str; 2] = ["dichte", "waerme"];

/// Alles, was ein Schritt über Netz und Angaben wissen muss.
struct Bau<'a> {
    netz: &'a Netz,
    k: &'a Kennwerte,
    warm: &'a Warm,
}
impl Bau<'_> {
    fn wasser(&self, r: &mut Rechenmodell, ein: &mut Vec<String>, keys: &[&str]) {
        let q = ("Warmwasser", Some(&self.warm.wasser), &WASSER);
        merke_angaben(r, ein, "wasser", q, keys);
    }
    fn kreis(&self, r: &mut Rechenmodell, ein: &mut Vec<String>, keys: &[&str]) {
        let q = ("Zirkulation", Some(&self.warm.kreis), &KREIS);
        merke_angaben(r, ein, "kreis", q, keys);
    }
    fn laenge(&self, r: &mut Rechenmodell, ein: &mut Vec<String>, id: u32) {
        let mut alle = Vec::new();
        strecke_eingaben(r, &mut alle, self.netz, self.k, id);
        ein.extend(alle.into_iter().filter(|k| k.ends_with("/laenge")));
    }
    /// Kennwerte der Strecke. Eine Abweichung geht vor.
    fn strecke(&self, r: &mut Rechenmodell, ein: &mut Vec<String>, id: u32, keys: &[&str]) {
        let eigen = self.warm.strecken.get(&id);
        for key in keys {
            let abweichend = eigen.is_some_and(|b| b.angaben.contains_key(*key));
            let was = format!("Zirkulation Strecke {id}");
            let q = if abweichend {
                (was.as_str(), eigen, &STRECKE)
            } else {
                ("Zirkulation", Some(&self.warm.kreis), &KREIS)
            };
            merke_angaben(r, ein, &format!("kreis/{id}"), q, &[*key]);
        }
    }
    fn rohr(
        &self,
        r: &mut Rechenmodell,
        ein: &mut Vec<String>,
        basis: &str,
        kennung: Option<&str>,
    ) {
        let Some((kennung, rohr)) = kennung.and_then(|n| self.k.rohre.get_key_value(n)) else {
            return;
        };
        let stand = rohr.quelle.kurz();
        let mut nimm = |key: String, wert: f64, einheit: &str, was: &str| {
            let objekt = format!("Rohr {kennung}/{was}");
            let e = Eingabe::neu(Art::Kennwert, wert, einheit, &objekt, &stand);
            merke(r, ein, key, e);
        };
        nimm(
            format!("{basis}/innen"),
            rohr.innen,
            "mm",
            "Innendurchmesser",
        );
        for (i, p) in rohr.kennlinie.iter().enumerate() {
            nimm(
                format!("{basis}/p{i:02}/durchfluss"),
                p.menge * 0.001,
                "m³/h",
                "Kennlinie Durchfluss",
            );
            nimm(
                format!("{basis}/p{i:02}/druckgefaelle"),
                p.gefaelle,
                "Pa/m",
                "Kennlinie Druckgefälle",
            );
        }
    }
    /// Rohr, Einzelwiderstände und Geräte des Vorlaufs aus SAN-01.
    fn vorrohr(&self, r: &mut Rechenmodell, ein: &mut Vec<String>, id: u32) {
        let angabe = self
            .k
            .straenge
            .get(&self.netz.strang)
            .and_then(|s| s.strecken.get(&id));
        let Some(a) = angabe else {
            return;
        };
        let basis = format!("vorrohr/{id}");
        self.rohr(r, ein, &basis, a.rohr.as_deref());
        if let Some(z) = a.widerstaende.last() {
            let summe = a
                .widerstaende
                .iter()
                .map(|z| z.zeta * f64::from(z.anzahl))
                .sum();
            let objekt = format!("Strecke {id}/Summe ζ");
            let e = Eingabe::neu(Art::Kennwert, summe, "1", &objekt, &z.quelle.kurz());
            merke(r, ein, format!("{basis}/zeta"), e);
        }
        if let Some(g) = a.geraete.last() {
            let summe = a.geraete.iter().map(|g| g.druck).sum();
            let objekt = format!("Strecke {id}/Geräte bei vollem Durchfluss");
            let e = Eingabe::neu(Art::Kennwert, summe, "Pa", &objekt, &g.quelle.kurz());
            merke(r, ein, format!("{basis}/geraete"), e);
        }
    }
    fn rueckrohr(&self, r: &mut Rechenmodell, ein: &mut Vec<String>, id: u32) {
        let eigen = self.warm.strecken.get(&id);
        let kennung = eigen
            .and_then(|b| b.text("rohr"))
            .or_else(|| self.warm.kreis.text("rohr"));
        let basis = format!("rueckrohr/{id}");
        self.rohr(r, ein, &basis, kennung);
        let was = format!("Zirkulation Strecke {id}");
        merke_angaben(r, ein, &basis, (was.as_str(), eigen, &STRECKE), &["zeta"]);
    }
}

pub(super) fn modell(
    netz: &Netz,
    k: &Kennwerte,
    warm: &Warm,
    baum: &Baum,
    index: &str,
) -> Rechenmodell {
    let b = Bau { netz, k, warm };
    let mut r = Rechenmodell {
        fachmodell: Some(herkunft("Zirkulation", netz, k, index)),
        ..Default::default()
    };
    let leer = Vec::new();
    let danach = |id: u32| baum.danach.get(&id).unwrap_or(&leer);
    for &id in &baum.strecken {
        let mut ein = Vec::new();
        b.wasser(&mut r, &mut ein, &["heiss"]);
        b.laenge(&mut r, &mut ein, id);
        let keys = ["umgebung", "u_vor", "u_rueck", "laenge_rueck"];
        b.strecke(&mut r, &mut ein, id, &keys);
        ein.extend(danach(id).iter().map(|s| format!("last_{s}.nachgelagert")));
        r.schritt(
            &format!("last_{id}"),
            LAST,
            REGEL,
            ein,
            &[("last", "W"), ("nachgelagert", "W")],
        );

        let mut ein = Vec::new();
        b.laenge(&mut r, &mut ein, id);
        ein.push(match baum.vor.get(&id) {
            Some(v) => format!("strom_{v}.volumenstrom"),
            None => "umlauf.volumenstrom".to_string(),
        });
        let nachbarn = baum.nachbarn(id);
        ein.extend(nachbarn.iter().map(|s| format!("last_{s}.nachgelagert")));
        r.schritt(
            &format!("strom_{id}"),
            STROM,
            REGEL,
            ein,
            &[("volumenstrom", "m³/h")],
        );

        let mut ein = Vec::new();
        b.wasser(&mut r, &mut ein, &STOFF);
        match baum.vor.get(&id) {
            Some(v) => ein.push(format!("vorlauf_{v}.temperatur")),
            None => b.wasser(&mut r, &mut ein, &["heiss"]),
        }
        b.laenge(&mut r, &mut ein, id);
        b.strecke(&mut r, &mut ein, id, &["umgebung", "u_vor"]);
        ein.push(format!("strom_{id}.volumenstrom"));
        let ergebnisse = [("temperatur", "°C"), ("waerme", "W")];
        r.schritt(&format!("vorlauf_{id}"), VORLAUF, REGEL, ein, &ergebnisse);

        let mut ein = Vec::new();
        b.wasser(&mut r, &mut ein, &STOFF);
        b.laenge(&mut r, &mut ein, id);
        b.strecke(
            &mut r,
            &mut ein,
            id,
            &["umgebung", "u_rueck", "laenge_rueck"],
        );
        ein.push(format!("strom_{id}.volumenstrom"));
        for s in danach(id) {
            ein.push(format!("ruecklauf_{s}.temperatur"));
            ein.push(format!("strom_{s}.volumenstrom"));
        }
        if danach(id).is_empty() {
            ein.push(format!("vorlauf_{id}.temperatur"));
        }
        r.schritt(
            &format!("ruecklauf_{id}"),
            RUECKLAUF,
            REGEL,
            ein,
            &ergebnisse,
        );

        let mut ein = Vec::new();
        b.wasser(&mut r, &mut ein, &["dichte"]);
        b.laenge(&mut r, &mut ein, id);
        b.strecke(&mut r, &mut ein, id, &["laenge_rueck"]);
        b.vorrohr(&mut r, &mut ein, id);
        b.rueckrohr(&mut r, &mut ein, id);
        ein.push(format!("strom_{id}.volumenstrom"));
        r.schritt(
            &format!("druck_{id}"),
            DRUCK,
            REGEL,
            ein,
            &[("verlust", "Pa")],
        );
    }

    let mut ein = Vec::new();
    b.wasser(&mut r, &mut ein, &STOFF);
    b.kreis(&mut r, &mut ein, &["abfall"]);
    for s in baum.anfang() {
        ein.push(format!("last_{s}.nachgelagert"));
    }
    r.schritt(
        "umlauf",
        UMLAUF,
        REGEL,
        ein,
        &[("last", "W"), ("volumenstrom", "m³/h")],
    );

    let mut ein = Vec::new();
    b.wasser(&mut r, &mut ein, &STOFF);
    b.wasser(&mut r, &mut ein, &["heiss"]);
    b.kreis(&mut r, &mut ein, &["mindest"]);
    for s in &baum.strecken {
        ein.push(format!("vorlauf_{s}.waerme"));
        ein.push(format!("ruecklauf_{s}.waerme"));
        ein.push(format!("ruecklauf_{s}.temperatur"));
    }
    for s in baum.anfang() {
        ein.push(format!("strom_{s}.volumenstrom"));
    }
    r.schritt(
        "bilanz",
        BILANZ,
        REGEL,
        ein,
        &[
            ("ruecklauftemperatur", "°C"),
            ("verlustleistung", "W"),
            ("kleinste_temperatur", "°C"),
        ],
    );

    let mut ein = Vec::new();
    b.kreis(&mut r, &mut ein, &["geraete", "pumpe"]);
    for (punkt, s) in &baum.enden {
        let weg = baum.weg(*s);
        let teile = weg.iter().map(|s| format!("druck_{s}.verlust")).collect();
        let name = format!("strang_{punkt}");
        r.schritt(&name, STRANG, REGEL, teile, &[("verlust", "Pa")]);
        ein.push(format!("{name}.verlust"));
    }
    r.schritt(
        "pumpe",
        PUMPE,
        REGEL,
        ein,
        &[("foerderdruck", "Pa"), ("ungleichgewicht", "Pa")],
    );
    r
}

/// Zirkulation auswerten. `None`, solange keine Strecke einen Rücklauf hat.
pub(super) fn auswerten(netz: &Netz, o: &Ordnung, k: &Kennwerte, index: &str) -> Option<Ergebnis> {
    let warm = k.warm.get(&netz.strang)?;
    let wahl = wahl(warm);
    if wahl.is_empty() {
        return None;
    }
    let mut out = Ergebnis::default();
    if o.gesperrt() {
        let text = "Zuerst die Befunde im Leitungsnetz klären.";
        out.meldungen.push(Meldung::neu(Stufe::Offen, None, text));
        return Some(out);
    }
    match Baum::neu(netz, o, &wahl) {
        Ok(b) => out.baum = b,
        Err(e) => {
            out.meldungen = e;
            return Some(out);
        }
    }
    match rechne(modell(netz, k, warm, &out.baum, index), VERFAHREN) {
        Ok(s) => {
            out.meldungen.extend(meldungen(&s));
            out.stand = Some(s);
        }
        Err(e) => out.meldungen.push(Meldung::neu(Stufe::Offen, None, e)),
    }
    for id in warm.strecken.keys().filter(|id| !wahl.contains(*id)) {
        let text =
            format!("Strecke {id} · Abweichung ohne Wirkung, die Strecke hat keinen Rücklauf.");
        out.meldungen
            .push(Meldung::neu(Stufe::Hinweis, Some(*id), text));
    }
    ordne(&mut out.meldungen);
    Some(out)
}
