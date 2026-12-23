//! Leistungssummen als Verbraucher des gemeinsamen Rechenstands (RECH-01).
//!
//! Je Stromkreis und Verteiler entsteht ein Rechenschritt. Eine geänderte
//! Gleichzeitigkeit betrifft damit nur ihren Kreis und die Verteiler darüber.
//!
//! Stromkreis   P(L) = Σ P · f · g_Kreis        je Phase
//! Verteiler    P(L) = Σ P(L) der Abgänge · g_Verteiler
//!
//! P ist die Anschlussleistung, f der Faktor des Verbrauchers. Drehstrom
//! zählt zu je einem Drittel auf L1, L2 und L3. Alle Werte sind
//! Wirkleistungen in W. Leistungsfaktor, Ströme und Neutralleiter bleiben
//! außen vor.
use super::*;
use crate::rechnung::{
    pruefsumme, Art, Ausgabe, Eingabe, Herkunft, Rechenmodell, Rechenstand, Verfahren, Werte,
};

const W: &str = "W";
const REGEL: (&str, &str) = (
    "KIONOV.plan Leistungssummen ohne Bemessung",
    "Elektroverteilung 1",
);
const KREIS: (&str, u32) = ("Stromkreis je Phase", 1);
const VERTEILER: (&str, u32) = ("Verteiler je Phase", 1);
const FREI: (&str, u32) = ("Verbraucher ohne Stromkreis", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: KREIS.0,
        version: KREIS.1,
        rechne: kreis,
    },
    Verfahren {
        name: VERTEILER.0,
        version: VERTEILER.1,
        rechne: verteiler,
    },
    Verfahren {
        name: FREI.0,
        version: FREI.1,
        rechne: frei,
    },
];

/// Installierte Leistung je Phase, ohne Faktoren.
const INST: [&str; 4] = ["inst_l1", "inst_l2", "inst_l3", "inst_offen"];
/// Leistung je Phase mit Faktoren. „offen“ hat noch keine Phase.
const NACH: [&str; 4] = ["l1", "l2", "l3", "offen"];
/// Anzahl der Stellen, die das Ergebnis ungeklärt lassen.
const LUECKEN: [&str; 3] = ["ohne_leistung", "ohne_quelle", "ohne_phase"];

pub(super) fn kreis_schritt(nr: u16) -> String {
    format!("kreis_{nr:03}")
}
pub(super) fn verteiler_schritt(id: u32) -> String {
    format!("verteiler_{id}")
}
pub(super) const FREI_SCHRITT: &str = "ohne_stromkreis";

fn ergebnisse() -> Vec<(&'static str, &'static str)> {
    INST.iter()
        .chain(&NACH)
        .map(|n| (*n, W))
        .chain([("anschluss", W), ("summe", W), ("schieflast", W)])
        .chain(LUECKEN.iter().map(|n| (*n, "1")))
        .collect()
}

/// Kürzel der Phase im Eingabeschlüssel. Ein Phasenwechsel ändert so die
/// Eingaben und macht den Schritt ungültig.
fn kuerzel(p: Option<Phase>) -> &'static str {
    match p {
        Some(Phase::L1) => "l1",
        Some(Phase::L2) => "l2",
        Some(Phase::L3) => "l3",
        Some(Phase::Drehstrom) => "l123",
        None => "offen",
    }
}
/// Verteilung einer Leistung auf L1, L2, L3 und ohne Phase.
fn anteile(kuerzel: &str, p: f64) -> R<[f64; 4]> {
    Ok(match kuerzel {
        "l1" => [p, 0., 0., 0.],
        "l2" => [0., p, 0., 0.],
        "l3" => [0., 0., p, 0.],
        "l123" => [p / 3., p / 3., p / 3., 0.],
        "offen" => [0., 0., 0., p],
        k => return Err(format!("Phase {k} ist unbekannt.")),
    })
}

/// Stand der Herkunft: gültiger Beleg oder sichtbar ohne Quelle.
fn belegt(wert: f64, b: Option<&Beleg>, einheit: &str) -> String {
    match b {
        Some(b) if b.wert == wert => b.text(),
        Some(b) => format!(
            "{OHNE_QUELLE}, der Beleg nennt {}{einheit}",
            komma(b.wert, 2)
        ),
        None => OHNE_QUELLE.into(),
    }
}
fn gleichzeitigkeit(b: Option<&Beleg>, objekt: &str) -> Eingabe {
    // Ohne Beleg wird nichts abgemindert. Das Ergebnis bleibt ungeklärt.
    let wert = b.map_or(1., |b| b.wert);
    Eingabe::neu(Art::Annahme, wert, "1", objekt, &belegt(wert, b, ""))
}

/// Eingaben und Rechenschritte aus Zuordnung und Modell.
pub(super) fn modell(e: &Elektro, m: &Modellstand) -> R<Rechenmodell> {
    e.pruefe()?;
    let mut r = Rechenmodell {
        fachmodell: Some(Herkunft {
            objekt: format!(
                "Projekt {}",
                m.projekt.chars().take(120).collect::<String>()
            ),
            stand: format!(
                "Planindex {} · Eingaben {}",
                m.planindex.chars().take(60).collect::<String>(),
                &pruefsumme(&(e, m))[..16]
            ),
        }),
        ..Default::default()
    };
    let ergebnisse = ergebnisse();
    let mut je_kreis: BTreeMap<u16, Vec<String>> = BTreeMap::new();
    for (key, z) in &e.verbraucher {
        let liste = je_kreis.entry(z.kreis).or_default();
        let basis = format!("v/{key}/{}", kuerzel(e.phase(z)));
        let v = m.verbraucher.get(key);
        let Some((v, p)) = v.and_then(|v| v.leistung.map(|p| (v, p))) else {
            let grund = if v.is_some() {
                "Leistung fehlt"
            } else {
                "Objekt fehlt im Modell"
            };
            let k = format!("{basis}/fehlt");
            r.eingabe(
                k.clone(),
                Eingabe::neu(Art::Randbedingung, 1., "1", key, grund),
            );
            liste.push(k);
            continue;
        };
        let k = format!("{basis}/leistung");
        r.eingabe(
            k.clone(),
            Eingabe::neu(
                Art::Kennwert,
                p,
                W,
                key,
                &belegt(p, z.leistung.as_ref(), " W"),
            ),
        );
        liste.push(k);
        // Faktor 1 ist keine Abminderung und braucht keinen Beleg.
        if v.faktor != 1. || z.faktor.is_some() {
            let k = format!("{basis}/faktor");
            r.eingabe(
                k.clone(),
                Eingabe::neu(
                    Art::Annahme,
                    v.faktor,
                    "1",
                    key,
                    &belegt(v.faktor, z.faktor.as_ref(), ""),
                ),
            );
            liste.push(k);
        }
    }
    for (&nr, k) in &e.kreise {
        let g = format!("kreis/{nr:03}/gleichzeitigkeit");
        r.eingabe(
            g.clone(),
            gleichzeitigkeit(k.gleichzeitigkeit.as_ref(), &kreisname(nr)),
        );
        let mut eingaben = je_kreis.remove(&nr).unwrap_or_default();
        eingaben.push(g);
        r.schritt(&kreis_schritt(nr), KREIS, REGEL, eingaben, &ergebnisse);
    }
    for (&id, v) in &e.verteiler {
        let g = format!("verteiler/{id}/gleichzeitigkeit");
        r.eingabe(
            g.clone(),
            gleichzeitigkeit(v.gleichzeitigkeit.as_ref(), &format!("Verteiler {id}")),
        );
        let abgaenge = e
            .kreise
            .iter()
            .filter(|(_, k)| k.verteiler == id)
            .map(|(&nr, _)| kreis_schritt(nr))
            .chain(
                e.verteiler
                    .iter()
                    .filter(|(_, u)| u.einspeisung == Some(id))
                    .map(|(&u, _)| verteiler_schritt(u)),
            );
        let mut eingaben = vec![g];
        for schritt in abgaenge {
            eingaben.extend(
                ergebnisse
                    .iter()
                    .filter(|(n, _)| *n != "schieflast")
                    .map(|(n, _)| format!("{schritt}.{n}")),
            );
        }
        r.schritt(
            &verteiler_schritt(id),
            VERTEILER,
            REGEL,
            eingaben,
            &ergebnisse,
        );
    }
    let mut eingaben = Vec::new();
    for (key, v) in &m.verbraucher {
        if e.verbraucher.contains_key(key) {
            continue;
        }
        let (k, eingabe) = match v.leistung {
            Some(p) => (
                format!("v/{key}/frei/leistung"),
                Eingabe::neu(Art::Kennwert, p, W, key, OHNE_QUELLE),
            ),
            None => (
                format!("v/{key}/frei/fehlt"),
                Eingabe::neu(Art::Randbedingung, 1., "1", key, "Leistung fehlt"),
            ),
        };
        r.eingabe(k.clone(), eingabe);
        eingaben.push(k);
    }
    if !eingaben.is_empty() {
        r.schritt(
            FREI_SCHRITT,
            FREI,
            REGEL,
            eingaben,
            &[("anschluss", W), ("anzahl", "1"), ("ohne_leistung", "1")],
        );
    }
    Ok(r)
}

/// Eingaben übernehmen und nur die betroffenen Schritte neu rechnen.
pub(super) fn aktualisiere(s: &mut Rechenstand, e: &Elektro, m: &Modellstand) -> R<Vec<String>> {
    s.uebernehme(modell(e, m)?)?;
    s.rechne(VERFAHREN)
}

fn ohne_quelle(w: &Werte, key: &str) -> bool {
    w.0.get(key)
        .is_some_and(|e| e.herkunft.stand.starts_with(OHNE_QUELLE))
}
fn anteil(w: &Werte, key: &str) -> R<f64> {
    let v = w.get(key, "1")?;
    if !(0.0..=1.).contains(&v) {
        return Err(format!("{key} muss zwischen 0 und 1 liegen."));
    }
    Ok(v)
}
fn eigene_gleichzeitigkeit(w: &Werte) -> R<(String, f64)> {
    let key = w
        .schluessel()
        .find(|k| k.ends_with("/gleichzeitigkeit"))
        .ok_or("Gleichzeitigkeit fehlt.")?
        .to_string();
    let g = anteil(w, &key)?;
    Ok((key, g))
}

/// Gemeinsamer Abschluss für Stromkreis und Verteiler.
struct Summen {
    inst: [f64; 4],
    nach: [f64; 4],
    anschluss: f64,
    summe: f64,
    luecken: [f64; 3],
}
impl Summen {
    fn ausgeben(self, g: f64, out: &mut Ausgabe) {
        for i in 0..4 {
            out.wert(INST[i], self.inst[i]);
            out.wert(NACH[i], self.nach[i] * g);
            out.zwischenwert(
                &format!("vor_gleichzeitigkeit_{}", NACH[i]),
                self.nach[i],
                W,
            );
        }
        let [a, b, c, _] = self.nach.map(|v| v * g);
        out.wert("anschluss", self.anschluss)
            .wert("summe", self.summe * g)
            .wert("schieflast", a.max(b).max(c) - a.min(b).min(c));
        for (n, v) in LUECKEN.iter().zip(self.luecken) {
            out.wert(n, v);
        }
        for (v, text) in self.luecken.iter().zip([
            "Verbraucher ohne Leistung oder Objekt. Sie fehlen in der Summe.",
            "Werte ohne gültige Quelle.",
            "Verbraucher ohne Phase. Sie fehlen in den Phasensummen.",
        ]) {
            if *v > 0. {
                out.warnung(format!("{v:.0} {text}"));
            }
        }
    }
}

fn kreis(w: &Werte) -> R<Ausgabe> {
    let (key, g) = eigene_gleichzeitigkeit(w)?;
    let mut s = Summen {
        inst: [0.; 4],
        nach: [0.; 4],
        anschluss: 0.,
        summe: 0.,
        luecken: [0., f64::from(u8::from(ohne_quelle(w, &key))), 0.],
    };
    let mut out = Ausgabe::default();
    for k in w.schluessel() {
        if let Some(basis) = k.strip_suffix("/fehlt") {
            s.luecken[0] += 1.;
            if basis.ends_with("/offen") {
                s.luecken[2] += 1.;
            }
            continue;
        }
        let Some(basis) = k.strip_suffix("/leistung") else {
            continue;
        };
        let phase = basis.rsplit('/').next().unwrap_or_default();
        let p = w.get(k, W)?;
        let fk = format!("{basis}/faktor");
        let f = if w.0.contains_key(&fk) {
            anteil(w, &fk)?
        } else {
            1.
        };
        for (i, v) in anteile(phase, p)?.into_iter().enumerate() {
            s.inst[i] += v;
            s.nach[i] += v * f;
        }
        s.anschluss += p;
        s.summe += p * f;
        for q in [k, fk.as_str()] {
            if ohne_quelle(w, q) {
                s.luecken[1] += 1.;
            }
        }
        if phase == "offen" {
            s.luecken[2] += 1.;
        }
        out.zwischenwert(&format!("{basis}/wirksam"), p * f, W);
    }
    s.ausgeben(g, &mut out);
    Ok(out)
}

fn verteiler(w: &Werte) -> R<Ausgabe> {
    let (key, g) = eigene_gleichzeitigkeit(w)?;
    let summe = |name: &str, einheit: &str| -> R<f64> {
        let ende = format!(".{name}");
        let mut v = 0.;
        for k in w.schluessel().filter(|k| k.ends_with(&ende)) {
            v += w.get(k, einheit)?;
        }
        Ok(v)
    };
    let mut s = Summen {
        inst: [0.; 4],
        nach: [0.; 4],
        anschluss: summe("anschluss", W)?,
        summe: summe("summe", W)?,
        luecken: [0.; 3],
    };
    for i in 0..4 {
        s.inst[i] = summe(INST[i], W)?;
        s.nach[i] = summe(NACH[i], W)?;
    }
    for i in 0..3 {
        s.luecken[i] = summe(LUECKEN[i], "1")?;
    }
    if ohne_quelle(w, &key) {
        s.luecken[1] += 1.;
    }
    let mut out = Ausgabe::default();
    s.ausgeben(g, &mut out);
    Ok(out)
}

fn frei(w: &Werte) -> R<Ausgabe> {
    let (mut summe, mut anzahl, mut fehlt) = (0., 0., 0.);
    for k in w.schluessel() {
        anzahl += 1.;
        if k.ends_with("/fehlt") {
            fehlt += 1.;
        } else {
            summe += w.get(k, W)?;
        }
    }
    let mut out = Ausgabe::default();
    out.wert("anschluss", summe)
        .wert("anzahl", anzahl)
        .wert("ohne_leistung", fehlt)
        .warnung(format!(
            "{anzahl:.0} Verbraucher ohne Stromkreis. Sie fehlen in allen Verteilersummen."
        ));
    Ok(out)
}

/// Gültige Summen eines Schritts für die Anzeige.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Bilanz {
    pub inst: [f64; 4],
    pub nach: [f64; 4],
    pub anschluss: f64,
    pub summe: f64,
    pub schieflast: f64,
    pub luecken: [usize; 3],
    pub warnungen: Vec<String>,
    /// Kurzform der Eingabeprüfsumme dieses Laufs.
    pub eingaben: String,
}
impl Bilanz {
    pub fn lies(s: &Rechenstand, schritt: &str) -> Option<Self> {
        let lauf = s.ergebnisse.get(schritt)?.gueltig()?;
        let wert = |n: &str| lauf.wert(n).unwrap_or_default();
        Some(Self {
            inst: INST.map(wert),
            nach: NACH.map(wert),
            anschluss: wert("anschluss"),
            summe: wert("summe"),
            schieflast: wert("schieflast"),
            luecken: LUECKEN.map(|n| wert(n) as usize),
            warnungen: lauf.warnungen.clone(),
            eingaben: lauf.eingabe_hash.chars().take(12).collect(),
        })
    }
    /// Alle Eingaben belegt und jede Leistung einer Phase zugeordnet.
    pub fn geklaert(&self) -> bool {
        self.luecken.iter().all(|n| *n == 0)
    }
}
