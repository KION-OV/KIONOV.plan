//! ELT-05 · Verlegewege aus dem Leitungsnetz. Jeder Weg folgt den gezeichneten
//! Strecken vom Verbraucher zurück zur Zentrale des Verteilers. Fehlt eine
//! Verbindung, nennt die Störung den Punkt, an dem der Weg abbricht.
use super::*;
use crate::kern::Pt;

/// Punkt des Leitungsnetzes, Gewerk Elektro.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Netzpunkt {
    pub name: String,
    pub ebenenname: String,
    pub raum: Option<String>,
    pub ort: Pt,
    /// Höhe über dem Fertigfußboden des Geschosses in m.
    pub hoehe: f64,
    pub zentrale: bool,
    pub offenes_ende: bool,
    /// Ungültiger Bezug. Der Punkt hat dann keine verlässliche Lage.
    pub fehler: Option<String>,
}
impl Netzpunkt {
    pub fn lage(&self) -> String {
        format!(
            "{} · {} · X {} m, Y {} m, Höhe {} m",
            self.ebenenname,
            self.raum.as_deref().unwrap_or("Raum offen"),
            komma(self.ort.x, 2),
            komma(self.ort.y, 2),
            komma(self.hoehe, 2)
        )
    }
}

/// Gerade Strecke in Fließrichtung, also von der Zentrale weg.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Strecke {
    pub von: u32,
    pub nach: u32,
    /// Länge in der Grundrissebene in m.
    pub waagerecht: f64,
    /// Höhenunterschied von Anfang zu Ende in m, über Geschosse hinweg.
    pub hoehe: f64,
    /// Zahl der überbrückten Geschosse. Null heißt keine Steigstrecke.
    pub geschosse: usize,
}
impl Strecke {
    pub fn laenge(&self) -> f64 {
        self.waagerecht.hypot(self.hoehe)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Leitungsnetz {
    pub punkte: BTreeMap<u32, Netzpunkt>,
    pub strecken: BTreeMap<u32, Strecke>,
}
impl Leitungsnetz {
    pub(super) fn punktname(&self, id: u32) -> String {
        self.punkte
            .get(&id)
            .map_or_else(|| format!("Netzpunkt {id}"), |p| p.name.clone())
    }
    /// Beide Enden haben einen gültigen Höhenbezug.
    fn messbar(&self, s: &Strecke) -> bool {
        [s.von, s.nach]
            .iter()
            .all(|p| self.punkte.get(p).is_some_and(|p| p.fehler.is_none()))
    }
}

/// Warum ein Verbraucher keinen vollständigen Weg hat.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Stoerung {
    pub punkt: Option<u32>,
    pub grund: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Kreisweg {
    /// Strecke und ihre Vorgängerin. Null steht für den Anfang am Verteiler.
    pub strecken: BTreeMap<u32, u32>,
    /// Verbraucher und die Strecke, an der er hängt.
    pub enden: BTreeMap<String, u32>,
    pub offen: BTreeMap<String, Stoerung>,
}

/// Offene Stelle mit Ort und Sprungziel.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Befund {
    pub kreis: Option<u16>,
    pub text: String,
    pub ort: String,
    pub ziel: Option<Ziel>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Verlegung {
    pub kreise: BTreeMap<u16, Kreisweg>,
    /// Messbare Strecken ohne Stromkreis.
    pub frei: BTreeSet<u32>,
    pub befunde: Vec<Befund>,
}
impl Verlegung {
    /// Alle belegten Strecken, jede einmal. Der Vorgänger ist im ganzen Netz
    /// derselbe, weil jeder Punkt eines gültigen Wegs genau eine Zuleitung hat.
    pub fn trassen(&self) -> BTreeMap<u32, u32> {
        self.kreise
            .values()
            .flat_map(|k| k.strecken.iter().map(|(&s, &v)| (s, v)))
            .collect()
    }
}

/// Weg vom Punkt zur Zentrale. Die Strecken beginnen beim Verbraucher und
/// reichen bei einer Störung bis zur Abbruchstelle.
fn weg(
    netz: &Leitungsnetz,
    zuleitung: &BTreeMap<u32, Vec<u32>>,
    start: u32,
) -> (Vec<u32>, Result<u32, Stoerung>) {
    let mut strecken = Vec::new();
    let mut gesehen = BTreeSet::new();
    let mut at = start;
    let grund: String = loop {
        let Some(p) = netz.punkte.get(&at) else {
            break "Der Netzpunkt fehlt.".into();
        };
        if let Some(f) = &p.fehler {
            break f.clone();
        }
        if p.zentrale {
            return (strecken, Ok(at));
        }
        if !gesehen.insert(at) {
            break "Die Strecken bilden einen Ring.".into();
        }
        match zuleitung.get(&at).map(Vec::as_slice) {
            None | Some([]) => {
                break "Hier fehlt die Zuleitung. Verbindung oder Zeichenrichtung prüfen.".into()
            }
            Some([s]) => {
                strecken.push(*s);
                at = netz.strecken[s].von;
            }
            Some(_) => break "Mehrere Zuleitungen. Der Weg ist nicht eindeutig.".into(),
        }
    };
    let punkt = Some(at);
    (strecken, Err(Stoerung { punkt, grund }))
}

/// Wege aller Stromkreise, freie Strecken und offene Stellen.
pub(super) fn verlege(e: &Elektro, m: &Modellstand) -> Verlegung {
    let mut out = Verlegung::default();
    let mut zuleitung: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (&id, s) in &m.netz.strecken {
        zuleitung.entry(s.nach).or_default().push(id);
    }
    let ohne_ort = |grund: &str| Stoerung {
        punkt: None,
        grund: grund.into(),
    };
    let mut unterbrochen = BTreeSet::new();
    for (key, z) in &e.verbraucher {
        let Some(verteiler) = e
            .kreise
            .get(&z.kreis)
            .and_then(|k| e.verteiler.get(&k.verteiler))
        else {
            continue;
        };
        let kreis = out.kreise.entry(z.kreis).or_default();
        let Some(v) = m.verbraucher.get(key) else {
            let s = ohne_ort("Das Objekt fehlt im Modell.");
            kreis.offen.insert(key.clone(), s);
            continue;
        };
        let Some(punkt) = v.netzpunkt else {
            let s = ohne_ort("Kein Punkt im Leitungsnetz.");
            kreis.offen.insert(key.clone(), s);
            continue;
        };
        let (strecken, ende) = weg(&m.netz, &zuleitung, punkt);
        let stoerung = match (ende, verteiler.netzpunkt) {
            (Err(s), _) => s,
            (Ok(_), None) => ohne_ort("Der Verteiler hat keine Zentrale im Leitungsnetz."),
            (Ok(ist), Some(soll)) if ist == soll => {
                for (i, &s) in strecken.iter().enumerate() {
                    let vor = strecken.get(i + 1).copied().unwrap_or(0);
                    kreis.strecken.insert(s, vor);
                }
                if let Some(&letzte) = strecken.first() {
                    kreis.enden.insert(key.clone(), letzte);
                }
                continue;
            }
            (Ok(ist), Some(_)) => Stoerung {
                punkt: Some(ist),
                grund: format!(
                    "Der Weg endet an „{}“, der Stromkreis gehört zu „{}“.",
                    m.netz.punktname(ist),
                    verteiler.name.trim()
                ),
            },
        };
        unterbrochen.extend(strecken);
        kreis.offen.insert(key.clone(), stoerung);
    }
    offene_wege(&mut out, m);
    freie_strecken(&mut out, e, m, &unterbrochen);
    out
}

/// Verbraucher mit derselben Störung bilden einen Befund.
fn offene_wege(out: &mut Verlegung, m: &Modellstand) {
    for (&nr, k) in &out.kreise {
        let mut gruppen: BTreeMap<&Stoerung, Vec<&String>> = BTreeMap::new();
        for (key, s) in &k.offen {
            gruppen.entry(s).or_default().push(key);
        }
        for (s, keys) in gruppen {
            let erster = keys.first().and_then(|k| m.verbraucher.get(*k));
            let wer = match (keys.len(), erster) {
                (1, Some(v)) => v.name.clone(),
                (n, _) => format!("{n} Verbraucher"),
            };
            let punkt = s.punkt.and_then(|p| m.netz.punkte.get(&p).map(|n| (p, n)));
            out.befunde.push(Befund {
                kreis: Some(nr),
                text: format!("{} · {wer} · {}", kreisname(nr), s.grund),
                ort: match (punkt, erster) {
                    (Some((_, n)), _) => format!("{} · {}", n.name, n.lage()),
                    (None, Some(v)) => v.ort(),
                    (None, None) => "Ort unbekannt".into(),
                },
                ziel: punkt
                    .map(|(p, _)| Ziel::Netzpunkt(p))
                    .or(erster.map(|v| v.ziel)),
            });
        }
    }
}

fn freie_strecken(out: &mut Verlegung, e: &Elektro, m: &Modellstand, unterbrochen: &BTreeSet<u32>) {
    let belegt = out.trassen();
    let ohne_kreis: BTreeSet<u32> = m
        .verbraucher
        .iter()
        .filter(|(k, _)| !e.verbraucher.contains_key(*k))
        .filter_map(|(_, v)| v.netzpunkt)
        .collect();
    for (&id, s) in &m.netz.strecken {
        if belegt.contains_key(&id) {
            continue;
        }
        let messbar = m.netz.messbar(s);
        if messbar {
            out.frei.insert(id);
        }
        let ende = m.netz.punkte.get(&s.nach);
        let grund = if !messbar {
            "Höhenbezug fehlt. Die Länge ist unbekannt."
        } else if unterbrochen.contains(&id) {
            "Gehört zu einem unterbrochenen Weg."
        } else if ende.is_some_and(|p| p.offenes_ende) {
            "Offenes Ende."
        } else if ohne_kreis.contains(&s.nach) {
            "Führt zu einem Verbraucher ohne Stromkreis."
        } else {
            "Keinem Stromkreis zugeordnet."
        };
        let laenge = if messbar {
            format!("{} m", komma(s.laenge(), 2))
        } else {
            "Länge offen".into()
        };
        out.befunde.push(Befund {
            kreis: None,
            text: format!("Strecke {id} · {laenge} · {grund}"),
            ort: format!(
                "{} bis {} · {}",
                m.netz.punktname(s.von),
                m.netz.punktname(s.nach),
                ende.map_or_else(|| "Ort unbekannt".into(), Netzpunkt::lage)
            ),
            ziel: Some(Ziel::Strecke(id)),
        });
    }
}
