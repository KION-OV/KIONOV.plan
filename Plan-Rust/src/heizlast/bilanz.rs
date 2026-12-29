//! Lesbare Bilanz aus dem Rechenstand: je Raum die Wärmeströme nach Bauteil
//! und zuströmender Luft. Hier wird nichts gerechnet. Ohne gültiges Ergebnis
//! bleibt der Wert offen und nennt den Grund.
use super::aufbau::{aufbau, Raumaufbau, Teilaufbau};
use super::rechnen::VERFAHREN;
use super::*;
use crate::analyse::raumhuelle::Raumhuelle;
use crate::lueftung::Lueftung;
use crate::rechnung::{Lauf, Rechenstand, Zustand};

mod deckung; // HEI-02
pub(crate) use deckung::Deckung;

/// Fläche mit Rechenwerten. `None` heißt offen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Teilzeile {
    pub angaben: Teilaufbau,
    pub u: Option<f64>,
    pub dt: Option<f64>,
    pub phi: Option<f64>,
}
/// Zuströmende Luft.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Luftzeile {
    pub name: String,
    pub herkunft: String,
    pub strom: Option<f64>,
    pub dt: Option<f64>,
    pub phi: Option<f64>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raumzeile {
    pub key: String,
    pub kurz: String,
    pub ix: Option<usize>,
    pub name: String,
    pub da: bool,
    pub erfasst: bool,
    pub unbeheizt: bool,
    pub temperatur: Option<f64>,
    pub huelle: Option<f64>,
    pub luft: Option<f64>,
    pub summe: Option<f64>,
    pub ohne_gewinne: Option<f64>,
    pub teile: Vec<Teilzeile>,
    pub stroeme: Vec<Luftzeile>,
    /// Heizflächen und ihr Vergleich mit der Heizlast. Ohne Heizfläche `None`.
    pub deckung: Option<Deckung>,
    /// Gründe, warum ein Ergebnis fehlt.
    pub offen: Vec<String>,
    pub hinweise: Vec<String>,
}
impl Raumzeile {
    pub fn status(&self) -> String {
        if !self.da {
            "Raum fehlt im Modell".into()
        } else if self.unbeheizt {
            match self.temperatur {
                Some(_) => "unbeheizt, nur Gegenseite".into(),
                None => "unbeheizt, Temperatur fehlt".into(),
            }
        } else if !self.erfasst {
            "keine Angaben".into()
        } else if self.summe.is_some() {
            (self.deckung.as_ref()).map_or_else(|| "gerechnet".into(), Deckung::text)
        } else {
            match self.offen.as_slice() {
                [] => "ungeklärt".into(),
                [einer] => format!("ungeklärt · {einer}"),
                [erster, rest @ ..] => format!("ungeklärt · {erster} und {} weitere", rest.len()),
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Bilanz {
    pub raeume: Vec<Raumzeile>,
    /// Eingaben zu Bauteilen, die es im Modell nicht mehr gibt: Schlüssel und
    /// Name bei der Eingabe.
    pub verwaist: Vec<(String, String)>,
}

fn lauf<'a>(stand: &'a Rechenstand, schritt: &str) -> Option<&'a Lauf> {
    stand.ergebnisse.get(schritt)?.gueltig()
}
fn meldung(stand: &Rechenstand, schritt: &str) -> Option<String> {
    match stand.zustand(schritt) {
        Some(Zustand::Fehler { meldung }) => Some(meldung.clone()),
        _ => None,
    }
}

impl Bilanz {
    /// Rechnet geänderte Schritte neu und liest das Ergebnis.
    pub fn neu(m: &Raumhuelle, luft: &Lueftung, h: &Heizung, stand: &mut Rechenstand) -> R<Self> {
        let a = aufbau(m, luft, h);
        stand.uebernehme(a.modell)?;
        stand.rechne(VERFAHREN)?;
        let stand = &*stand;
        let mut raeume: Vec<Raumzeile> = a.raeume.into_iter().map(|r| zeile(stand, r)).collect();
        raeume.sort_by(|x, y| (x.ix, &x.name, &x.key).cmp(&(y.ix, &y.name, &y.key)));
        let verwaist = h
            .bauteile
            .iter()
            .filter(|(key, _)| m.teile(key).next().is_none())
            .map(|(key, b)| (key.clone(), b.name.clone()))
            .collect();
        Ok(Self { raeume, verwaist })
    }
    pub fn raum(&self, key: &str) -> Option<&Raumzeile> {
        self.raeume.iter().find(|z| z.key == key)
    }

    /// Tabelle mit Tabulatoren für Tabellenkalkulationen.
    pub fn text(&self) -> String {
        let sauber = |t: &str| t.replace(['\t', '\n', '\r'], " ");
        let wert = |v: Option<f64>, stellen: usize| {
            v.map_or_else(|| "offen".to_string(), |v| zahl(v, stellen))
        };
        let mut out = String::from("Heizlast je Raum, Wärmeströme in W, Verlust positiv\n");
        out += "Raum\tTemperatur °C\tHülle W\tLuft W\tSumme W\tOhne Gewinne W\tStatus\n";
        let erfasst = || self.raeume.iter().filter(|z| z.erfasst);
        for z in erfasst() {
            out += &format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                sauber(&z.name),
                wert(z.temperatur, 1),
                wert(z.huelle, 1),
                wert(z.luft, 1),
                wert(z.summe, 1),
                wert(z.ohne_gewinne, 1),
                sauber(&z.status())
            );
        }
        for z in erfasst().filter(|z| z.da && !z.unbeheizt) {
            out += &format!("\n{}\n", sauber(&z.name));
            out += "Bauteil\tGegenseite\tFläche m²\tU W/(m²K)\tΔT K\tWärmestrom W\tQuelle U-Wert\tQuelle Gegenseite\n";
            for t in &z.teile {
                let a = &t.angaben;
                out += &format!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                    sauber(&a.name),
                    sauber(&a.gegenseite),
                    zahl(a.flaeche, 2),
                    t.u.map_or_else(|| "–".to_string(), |u| zahl(u, 3)),
                    wert(t.dt, 1),
                    wert(t.phi, 1),
                    sauber(&a.u_herkunft),
                    sauber(&a.gegen_herkunft)
                );
            }
            for l in &z.stroeme {
                out += &format!(
                    "{}\t\t\t\t{}\t{}\t{}\t\n",
                    sauber(&l.name),
                    wert(l.dt, 1),
                    wert(l.phi, 1),
                    sauber(&l.herkunft)
                );
            }
            if let Some(d) = &z.deckung {
                out += &d.tabelle();
            }
            for t in &z.offen {
                out += &format!("Offen\t{}\n", sauber(t));
            }
            for t in &z.hinweise {
                out += &format!("Hinweis\t{}\n", sauber(t));
            }
        }
        out += &format!("\n{HINWEIS}\n");
        out
    }
}

fn zeile(stand: &Rechenstand, r: Raumaufbau) -> Raumzeile {
    let rechnet = r.rechnet();
    let [huelle, luft, summe] =
        ["huelle", "luft", "raum"].map(|s| lauf(stand, &format!("{s}_{}", r.kurz)));
    let zwischen = |l: Option<&Lauf>, name: String| Some(l?.zwischenwerte.get(&name)?.0);
    let mut offen = r.offen_huelle;
    for t in r.offen_luft {
        if !offen.contains(&t) {
            offen.push(t);
        }
    }
    // Der Rechenkern prüft selbst noch einmal. Nennt er einen Grund, den die
    // Vorprüfung nicht kennt, darf der nicht untergehen.
    if rechnet && offen.is_empty() && summe.is_none() {
        for s in ["huelle", "luft", "raum"] {
            offen.extend(meldung(stand, &format!("{s}_{}", r.kurz)));
        }
    }
    let mut hinweise = r.hinweise;
    hinweise.extend(summe.into_iter().flat_map(|l| l.warnungen.iter().cloned()));
    let last = summe.and_then(|l| l.wert("summe"));
    let deckung = Deckung::lesen(stand, &r.kurz, r.flaechen, last);
    Raumzeile {
        teile: r
            .teile
            .into_iter()
            .map(|t| Teilzeile {
                u: zwischen(huelle, format!("u_{}", t.kurz)),
                dt: zwischen(huelle, format!("dt_{}", t.kurz)),
                phi: zwischen(huelle, format!("phi_{}", t.kurz)),
                angaben: t,
            })
            .collect(),
        stroeme: r
            .luft
            .into_iter()
            .map(|l| Luftzeile {
                strom: zwischen(luft, format!("strom_{}", l.kurz)),
                dt: zwischen(luft, format!("dt_{}", l.kurz)),
                phi: zwischen(luft, format!("phi_{}", l.kurz)),
                name: l.name,
                herkunft: l.herkunft,
            })
            .collect(),
        huelle: huelle.and_then(|l| l.wert("summe")),
        luft: luft.and_then(|l| l.wert("summe")),
        summe: last,
        deckung,
        ohne_gewinne: summe.and_then(|l| l.wert("ohne_gewinne")),
        key: r.key,
        kurz: r.kurz,
        ix: r.ix,
        name: r.name,
        da: r.da,
        erfasst: r.erfasst,
        unbeheizt: r.unbeheizt,
        temperatur: r.temperatur,
        offen,
        hinweise,
    }
}
