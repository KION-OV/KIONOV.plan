//! Lesbare Bilanz der angesetzten Lasten. Sie zählt die wirklichen Lastzeilen
//! des Fachmodells, nicht die Eingaben.
use super::{klima::WARTUNG, *};
use crate::{
    fem::norm as laenge,
    lastmodelle::{self, wetter::gebaeude::vorlage},
    norm::{Art, Muster},
    polygon::{ringe, Rand},
    system::{minus, Körper},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) enum Herkunft {
    Eigengewicht,
    Schichten,
    Aufbau,
    Trennwand,
    Solaranlage,
    Nutzung,
    Wartung,
    Schnee,
    Wind,
    Eigene,
}
impl Herkunft {
    pub fn name(self) -> &'static str {
        match self {
            Self::Eigengewicht => "Eigengewicht",
            Self::Schichten => "Wand- und Dachschichten",
            Self::Aufbau => "Bodenaufbau",
            Self::Trennwand => "Trennwand",
            Self::Solaranlage => "Solaranlage",
            Self::Nutzung => "Nutzlast",
            Self::Wartung => "Wartung",
            Self::Schnee => "Schnee",
            Self::Wind => "Wind",
            Self::Eigene => "Eigene Last",
        }
    }
}
/// Eine Lastzeile mit Bezugsgröße, Wert und Kraft in globalen Achsen.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Zeile {
    pub fall: String,
    pub herkunft: Herkunft,
    /// Bauteil oder Raum, aus dem die Last stammt.
    pub quelle: String,
    pub empfaenger: String,
    pub bezug: f64,
    pub einheit: &'static str,
    pub wert: f64,
    pub kraft: Punkt,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Fallbild {
    pub fall: String,
    pub art: Art,
    pub kategorie: String,
    /// Fälle, die nie gemeinsam mit diesem wirken.
    pub getrennt: BTreeSet<String>,
    pub flaeche: f64,
    pub kraft: Punkt,
    /// Erste Station des Lastabtrags: Bauteil und Kraft in kN.
    pub empfaenger: BTreeMap<String, Punkt>,
}
pub(crate) struct Vorschau {
    pub system: System,
    pub zeilen: Vec<Zeile>,
    pub faelle: Vec<Fallbild>,
    /// Ständige Last je Bauteil und Herkunft in kN.
    pub bilanz: BTreeMap<String, BTreeMap<Herkunft, f64>>,
    pub kombinationen: usize,
}
fn netto(t: &Körper) -> R<f64> {
    Ok(Rand::neu(&ringe(t)?, &[], &[])?.netto)
}
fn wirkung(l: &Last, t: &Körper, p: &Plan) -> R<(f64, &'static str, Punkt)> {
    if let Some(r) = &l.raum {
        let k = [0., 0., -r.gesamt_kn];
        return Ok(if l.eigengewicht {
            let g = t.wichte.filter(|g| *g > 0.).ok_or("Wichte fehlt")?;
            (r.gesamt_kn / g, "m³", k)
        } else if l.punkt.is_some() {
            (1., "Stück", k)
        } else {
            (r.lage.flaeche, "m²", k)
        });
    }
    if l.modell.is_some() {
        let (_, e) = lastmodelle::erwartung(l, t, p)?;
        return Ok((e.bezug, if t.flaeche { "m²" } else { "m" }, e.summe_kn));
    }
    if l.lokal || l.gewichtshoehe.is_some() || l.thermisch {
        return Err("Summe in globalen Achsen nicht gebildet".into());
    }
    let mal = |f: f64| l.v.map(|x| x * f);
    if let Some(z) = &l.linie {
        return Ok((z.laenge(), "m", mal(z.betrag())));
    }
    if l.punkt.is_some() {
        return Ok((1., "Stück", l.v));
    }
    if t.flaeche {
        let a = netto(t)?;
        if l.eigengewicht {
            let g = t.wichte.ok_or("Wichte fehlt")?;
            return Ok((a * t.b, "m³", [0., 0., -a * t.b * g]));
        }
        return Ok((a, "m²", mal(a)));
    }
    let [a, b] = t.punkte.ok_or("Stabachse fehlt")?;
    let laenge = laenge(minus(b, a));
    if l.eigengewicht {
        let v = laenge * t.stabwerte()?[0];
        return Ok((v, "m³", [0., 0., -v * t.wichte.ok_or("Wichte fehlt")?]));
    }
    Ok((laenge, "m", mal(laenge)))
}
fn herkunft(l: &Last, s: &System, p: &Plan) -> Herkunft {
    let gruppe = s
        .norm
        .as_ref()
        .and_then(|n| n.aktionen.get(&l.fall))
        .map_or("", |a| a.gruppe.as_str());
    if l.eigengewicht || l.manuelles_gewicht {
        Herkunft::Eigengewicht
    } else if let Some(r) = &l.raum {
        if r.art == Art::G {
            Herkunft::Aufbau
        } else {
            Herkunft::Nutzung
        }
    } else if gruppe == vorlage(true) {
        Herkunft::Wind
    } else if gruppe == vorlage(false) {
        Herkunft::Schnee
    } else if gruppe == WARTUNG {
        Herkunft::Wartung
    } else if l
        .modell
        .as_ref()
        .is_some_and(|m| matches!(m.ansatz, lastmodelle::Ansatz::Schichten { .. }))
    {
        Herkunft::Schichten
    } else if l.linie.is_some() && p.index(&l.quelle).is_some_and(|i| p.teile[i].art == "Wand") {
        Herkunft::Trennwand
    } else if dachlast(l, s).is_some() {
        Herkunft::Solaranlage
    } else {
        Herkunft::Eigene
    }
}
/// Modulreihe, aus der diese Zeile stammt.
fn dachlast<'a>(l: &Last, s: &'a System) -> Option<&'a String> {
    let d = &s.lastansatz.as_ref()?.dachlasten;
    l.linie.as_ref().filter(|_| !d.is_empty())?;
    d.get(&hash(l))
}
/// Alle Lastzeilen des Fachmodells. Nicht auswertbare Zeilen tragen NaN, damit
/// eine Summe nie unvollständig und trotzdem plausibel aussieht.
pub(super) fn zeilen(s: &System, p: &Plan) -> Vec<Zeile> {
    let teile: BTreeMap<_, _> = s.teile.iter().map(|t| (t.id.as_str(), t)).collect();
    s.lasten
        .iter()
        .map(|l| {
            let h = herkunft(l, s, p);
            let mut quelle = match (&l.raum, &l.modell) {
                (Some(r), _) if !l.eigengewicht => format!("{} · {}", r.raum, r.herkunft),
                (_, Some(m)) => m.ursprung.clone(),
                _ if l.quelle.is_empty() => dachlast(l, s).unwrap_or(&l.id).clone(),
                _ => l.quelle.clone(),
            };
            let werte = teile
                .get(l.id.as_str())
                .ok_or_else(|| "Lastempfänger fehlt".to_string())
                .and_then(|t| wirkung(l, t, p));
            let (bezug, einheit, kraft) = werte.unwrap_or_else(|e| {
                quelle += &format!(" · {e}");
                (f64::NAN, "", [f64::NAN; 3])
            });
            Zeile {
                fall: l.fall.clone(),
                herkunft: h,
                quelle,
                empfaenger: l.id.clone(),
                bezug,
                einheit,
                wert: laenge(kraft) / bezug,
                kraft,
            }
        })
        .collect()
}
/// Dieselbe körperliche Quelle darf nur auf einem Weg in die ständigen Lasten.
pub(super) fn doppelt(s: &System, p: &Plan) -> Vec<(String, String)> {
    let mut wege = BTreeMap::<&str, BTreeSet<Herkunft>>::new();
    for l in &s.lasten {
        let h = herkunft(l, s, p);
        if matches!(
            h,
            Herkunft::Nutzung | Herkunft::Wartung | Herkunft::Schnee | Herkunft::Wind
        ) {
            continue;
        }
        let quelle = if h == Herkunft::Eigengewicht {
            l.id.as_str()
        } else {
            l.quelle.as_str()
        };
        if !quelle.is_empty() {
            wege.entry(quelle).or_default().insert(h);
        }
    }
    wege.into_iter()
        .filter(|(_, h)| h.len() > 1)
        .map(|(q, h)| {
            let namen: Vec<_> = h.iter().map(|h| h.name()).collect();
            (
                format!("doppelt/{q}"),
                format!(
                    "{q} · Gewicht ist mehrfach angesetzt: {}.",
                    namen.join(", ")
                ),
            )
        })
        .collect()
}
impl Vorschau {
    pub(super) fn neu(system: System, p: &Plan, kombinationen: usize) -> Self {
        let zeilen = zeilen(&system, p);
        let aktionen = system.norm.as_ref().map(|n| &n.aktionen);
        let mut faelle = BTreeMap::<String, Fallbild>::new();
        let mut bilanz = BTreeMap::<String, BTreeMap<Herkunft, f64>>::new();
        for z in &zeilen {
            let a = aktionen.and_then(|a| a.get(&z.fall));
            let f = faelle.entry(z.fall.clone()).or_insert_with(|| Fallbild {
                fall: z.fall.clone(),
                art: a.map_or(Art::Offen, |a| a.art),
                kategorie: a.map(|a| a.kategorie.clone()).unwrap_or_default(),
                getrennt: Default::default(),
                flaeche: 0.,
                kraft: [0.; 3],
                empfaenger: BTreeMap::new(),
            });
            if z.einheit == "m²" {
                f.flaeche += z.bezug;
            }
            let e = f.empfaenger.entry(z.empfaenger.clone()).or_default();
            for i in 0..3 {
                f.kraft[i] += z.kraft[i];
                e[i] += z.kraft[i];
            }
            if f.art == Art::G {
                *bilanz
                    .entry(z.empfaenger.clone())
                    .or_default()
                    .entry(z.herkunft)
                    .or_default() -= z.kraft[2];
            }
        }
        if let Some(a) = aktionen {
            for f in faelle.values_mut() {
                let Some(x) = a.get(&f.fall) else { continue };
                f.getrennt = a
                    .iter()
                    .filter(|(k, y)| {
                        **k != f.fall
                            && (x.ausschluss.contains(*k)
                                || y.ausschluss.contains(&f.fall)
                                || x.muster == Muster::Alternativ
                                    && !x.gruppe.is_empty()
                                    && x.gruppe == y.gruppe)
                    })
                    .map(|(k, _)| k.clone())
                    .collect();
            }
        }
        Self {
            system,
            zeilen,
            faelle: faelle.into_values().collect(),
            bilanz,
            kombinationen,
        }
    }
    pub(crate) fn stand(&self) -> &Stand {
        self.system
            .lastansatz
            .as_deref()
            .expect("Vorschau ohne Lastansatz")
    }
}
