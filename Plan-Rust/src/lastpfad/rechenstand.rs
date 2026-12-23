//! Lastpfade als Verbraucher des Rechenstands aus RECH-01.
//!
//! Je Geschoss vier Schritte: Linien (Wände, Dachkanten), Stäbe (Träger,
//! Balken), Punkte (Stützen) und Flächen (Decken). Dazu Tragachsen und Summe.
//! Jede Eingabe nennt Bauteil und Stand seiner Geometrie. Die Aussage, ob
//! eine Wand trägt, steht als Randbedingung mit ihrer Quelle dabei. Die
//! Schritte rechnen aus den Stationen selbst nach, ob ein Auflager fehlt.
use super::achsen::{self, Tragachse};
use super::auflager::{schwerpunktlage, verfolgen, Befundart, Lastbild, LUECKE};
use super::bauteile::{ableiten, Art as Teilart, Bauteil, Form};
use super::{kurz, R};
use crate::detail::Book;
use crate::kern::Doc;
use crate::rechnung::{pruefsumme, Art, Eingabe, Herkunft, Rechenmodell, Rechenstand, Verfahren};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

mod verfahren;
use verfahren::{achsabstaende, flaechen, gesamt, linien, punkte, staebe};

const REGEL: (&str, &str) = (
    "KIONOV.plan Lagevergleich der Auflager ohne Bemessung und ohne Standsicherheitsnachweis",
    "STR-01/1",
);
const LINIEN: (&str, u32) = ("Auflager von Wänden und Dachkanten", 1);
const STAEBE: (&str, u32) = ("Auflager von Trägern und Balken", 1);
const PUNKTE: (&str, u32) = ("Auflager von Stützen", 1);
const FLAECHEN: (&str, u32) = ("Auflager von Decken", 1);
const ACHSEN: (&str, u32) = ("Abstände der Tragachsen", 1);
const GESAMT: (&str, u32) = ("Summe der Lastpfade", 1);

pub(super) const VERFAHREN: &[Verfahren] = &[
    Verfahren {
        name: LINIEN.0,
        version: LINIEN.1,
        rechne: linien,
    },
    Verfahren {
        name: STAEBE.0,
        version: STAEBE.1,
        rechne: staebe,
    },
    Verfahren {
        name: PUNKTE.0,
        version: PUNKTE.1,
        rechne: punkte,
    },
    Verfahren {
        name: FLAECHEN.0,
        version: FLAECHEN.1,
        rechne: flaechen,
    },
    Verfahren {
        name: ACHSEN.0,
        version: ACHSEN.1,
        rechne: achsabstaende,
    },
    Verfahren {
        name: GESAMT.0,
        version: GESAMT.1,
        rechne: gesamt,
    },
];

/// Diese drei Ergebnisse liefert jeder Schritt mit Bauteilen.
const ZAEHLER: [(&str, &str); 3] = [
    ("bauteile", "1"),
    ("unterbrochen", "1"),
    ("ungeklaert", "1"),
];
const FESTLEGUNG: &str = "Festlegung des Programms";
const LUECKENMASS: &str = "festlegung/luecke";
const WEITE: &str = "festlegung/suchweite";

fn stand(daten: &impl Serialize) -> String {
    pruefsumme(daten)[..16].to_string()
}
/// Stand eines Bauteils: Prüfsumme von Lage und Höhe.
fn formstand(t: &Bauteil) -> String {
    stand(&(&t.kontur, t.unten, t.oben))
}

/// Sammelt die Eingaben eines Schritts.
struct Sammler<'a> {
    m: &'a mut Rechenmodell,
    eingaben: Vec<String>,
}
impl Sammler<'_> {
    fn dazu(&mut self, key: String, e: Eingabe) {
        self.m.eingabe(key.clone(), e);
        self.eingaben.push(key);
    }
}

fn gruppe(t: &Bauteil) -> Option<&'static str> {
    if t.art.gruendung() || !t.geklaert {
        return None;
    }
    Some(match t.form {
        Form::Punkt(_) => "punkte",
        Form::Flaeche { .. } => "flaechen",
        Form::Linie { .. } if t.art.stab() => "staebe",
        Form::Linie { .. } => "linien",
    })
}

pub(super) fn modell(bild: &Lastbild, achsen: &[Tragachse], weite: f64) -> Rechenmodell {
    let mut m = Rechenmodell::default();
    m.eingabe(
        LUECKENMASS,
        Eingabe::neu(Art::Annahme, LUECKE, "m", "Lastpfade", FESTLEGUNG),
    );
    m.eingabe(
        WEITE,
        Eingabe::neu(
            Art::Annahme,
            weite,
            "m",
            "Lastpfade",
            if weite == super::SUCHWEITE {
                FESTLEGUNG
            } else {
                "Eingabe im Projekt"
            },
        ),
    );
    let mut gruppen: BTreeMap<(&'static str, usize), Vec<usize>> = BTreeMap::new();
    for (i, t) in bild.modell.teile.iter().enumerate() {
        if let Some(g) = gruppe(t) {
            gruppen.entry((g, t.ebene)).or_default().push(i);
        }
    }
    let mut zusammen = Vec::new();
    for ((art, ebene), teile) in gruppen {
        let festlegung = if art == "punkte" { WEITE } else { LUECKENMASS };
        let mut s = Sammler {
            m: &mut m,
            eingaben: vec![festlegung.to_string()],
        };
        for i in teile {
            teileingaben(bild, i, &format!("{art}/{ebene}"), &mut s);
        }
        let eingaben = s.eingaben;
        let name = format!("{art}_{ebene}");
        let mut ergebnisse = ZAEHLER.to_vec();
        let methode = match art {
            "linien" => {
                ergebnisse.extend([
                    ("laenge", "m"),
                    ("aufgelagert", "m"),
                    ("laenge_ungeklaert", "m"),
                    ("laenge_offen", "m"),
                ]);
                LINIEN
            }
            "staebe" => STAEBE,
            "punkte" => PUNKTE,
            _ => {
                ergebnisse.push(("flaeche", "m²"));
                FLAECHEN
            }
        };
        m.schritt(&name, methode, REGEL, eingaben, &ergebnisse);
        zusammen.extend(ZAEHLER.map(|(n, _)| format!("{name}.{n}")));
    }
    achsschritt(bild, achsen, &mut m);
    zusammen.push("achsen.anzahl".into());
    summenschritt(bild, zusammen, &mut m);
    m
}

fn teileingaben(bild: &Lastbild, i: usize, vor: &str, s: &mut Sammler) {
    let t = &bild.modell.teile[i];
    let zustand = &bild.staende[i];
    let id = format!("{vor}/{}", kurz(&t.key));
    let form = formstand(t);
    let geometrie =
        |wert: f64, einheit: &str| Eingabe::neu(Art::Geometrie, wert, einheit, &t.key, &form);
    if let Some(q) = &t.quelle {
        s.dazu(
            format!("{id}/tragend"),
            Eingabe::neu(Art::Randbedingung, 1., "1", &t.key, q),
        );
    }
    match t.form {
        Form::Linie { .. } => s.dazu(format!("{id}/laenge"), geometrie(t.laenge(), "m")),
        Form::Punkt(_) => {
            s.dazu(format!("{id}/hoehe"), geometrie(t.oben - t.unten, "m"));
            if let Some(d) = zustand.naechstes {
                s.dazu(format!("{id}/naechstes"), geometrie(d, "m"));
            }
        }
        Form::Flaeche { mitte, inhalt } => {
            s.dazu(format!("{id}/flaeche"), geometrie(inhalt, "m²"));
            let belegt = zustand
                .auflager
                .iter()
                .filter(|a| bild.modell.teile[a.teil].geklaert);
            for (name, lage) in [
                ("belegt", schwerpunktlage(mitte, belegt)),
                ("alle", schwerpunktlage(mitte, zustand.auflager.iter())),
            ] {
                if let Some(d) = lage {
                    s.dazu(format!("{id}/schwerpunkt_{name}"), geometrie(d, "m"));
                }
            }
        }
    }
    for (n, a) in zustand.auflager.iter().enumerate() {
        let u = &bild.modell.teile[a.teil];
        let unten = formstand(u);
        let id = format!("{id}/auflager/{n:03}");
        let lage =
            |wert: f64, einheit: &str| Eingabe::neu(Art::Geometrie, wert, einheit, &u.key, &unten);
        // Bei Wänden sagt die Angabe, ob das Auflager belegt ist.
        if u.art == Teilart::Wand {
            let (wert, quelle) = match &u.quelle {
                Some(q) => (1., q.as_str()),
                None => (0., "ohne Angabe"),
            };
            s.dazu(
                format!("{id}/tragend"),
                Eingabe::neu(Art::Randbedingung, wert, "1", &u.key, quelle),
            );
        }
        for (k, (von, bis)) in a.strecken.iter().enumerate() {
            s.dazu(format!("{id}/{k:03}/von"), lage(*von, "m"));
            s.dazu(format!("{id}/{k:03}/bis"), lage(*bis, "m"));
        }
        if let Form::Punkt(_) = t.form {
            s.dazu(format!("{id}/ausmitte"), lage(a.ausmitte, "m"));
        }
    }
}

fn achsschritt(bild: &Lastbild, achsen: &[Tragachse], m: &mut Rechenmodell) {
    let mut s = Sammler {
        m: &mut *m,
        eingaben: Vec::new(),
    };
    for (i, a) in achsen.iter().enumerate() {
        let teile: Vec<&str> = a
            .teile
            .iter()
            .map(|t| bild.modell.teile[*t].key.as_str())
            .collect();
        let objekt = format!("achse/{}", a.name);
        let form = stand(&(teile, a.winkel, a.abstand));
        for (name, wert, einheit) in [("abstand", a.abstand, "m"), ("winkel", a.winkel, "°")] {
            s.dazu(
                format!("achse/{i:04}/{name}"),
                Eingabe::neu(Art::Geometrie, wert, einheit, &objekt, &form),
            );
        }
    }
    let eingaben = s.eingaben;
    m.schritt("achsen", ACHSEN, REGEL, eingaben, &[("anzahl", "1")]);
}

fn summenschritt(bild: &Lastbild, mut eingaben: Vec<String>, m: &mut Rechenmodell) {
    let verfolgt = |t: &Bauteil| t.geklaert && !t.art.gruendung();
    let zahlen = [
        (
            "pfade/angeschlossen",
            bild.modell
                .teile
                .iter()
                .zip(&bild.staende)
                .filter(|(t, s)| verfolgt(t) && s.gegruendet)
                .count(),
        ),
        (
            "pfade/kreise",
            bild.befunde
                .iter()
                .filter(|b| b.art == Befundart::Kreis)
                .count(),
        ),
        (
            "waende/ohne_angabe",
            bild.modell
                .waende
                .iter()
                .filter(|w| w.angabe.is_none())
                .count(),
        ),
    ];
    for (key, n) in zahlen {
        m.eingabe(
            key,
            Eingabe::neu(Art::Geometrie, n as f64, "1", "Lastpfade", "abgeleitet"),
        );
        eingaben.push(key.into());
    }
    m.schritt(
        "gesamt",
        GESAMT,
        REGEL,
        eingaben,
        &[
            ("bauteile", "1"),
            ("angeschlossen", "1"),
            ("ohne_gruendung", "1"),
            ("unterbrochen", "1"),
            ("ungeklaert", "1"),
            ("waende_ohne_angabe", "1"),
            ("achsen", "1"),
        ],
    );
}

/// Lastpfade, Tragachsen und gerechneter Stand zu einem Modellstand.
#[derive(Clone, Debug)]
pub(crate) struct Auswertung {
    pub bild: Lastbild,
    pub achsen: Vec<Tragachse>,
    pub rechenstand: Rechenstand,
    /// Prüfsumme aller Eingaben. Gleiche Eingaben, gleiche Revision.
    pub eingaberevision: String,
    /// Schritte, die bei dieser Auswertung neu gerechnet wurden.
    #[cfg_attr(not(test), allow(dead_code))]
    pub neu: BTreeSet<String>,
}
impl Auswertung {
    pub fn wert(&self, bezug: &str) -> f64 {
        self.rechenstand.wert(bezug).unwrap_or(0.)
    }
}

/// Leitet die Lastpfade ab und rechnet nur, was sich gegenüber `vorher`
/// geändert hat.
pub(crate) fn auswerten(doc: &Doc, book: &Book, vorher: Option<Rechenstand>) -> R<Auswertung> {
    let weite = book.lastpfade.weite();
    let bild = verfolgen(ableiten(doc, book), weite);
    let achsen = achsen::ableiten(&bild.modell.teile);
    let mut m = modell(&bild, &achsen, weite);
    let eingaberevision = stand(&m.eingaben);
    let index = book.meta.revision.trim();
    m.fachmodell = Some(Herkunft {
        objekt: format!("Lastpfade {eingaberevision}"),
        stand: if index.is_empty() {
            "ohne Planindex".into()
        } else {
            index.chars().take(192).collect()
        },
    });
    let mut rechenstand = vorher.unwrap_or_default();
    rechenstand.uebernehme(m)?;
    let neu = rechenstand.rechne(VERFAHREN)?.into_iter().collect();
    Ok(Auswertung {
        bild,
        achsen,
        rechenstand,
        eingaberevision,
        neu,
    })
}
