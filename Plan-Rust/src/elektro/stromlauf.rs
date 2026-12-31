//! ELT-09 · Stromlaufplan aus Verteilern, Stromkreisen, Leitungen und
//! Schutzgeräten. Der Plan ist eine reine Ableitung und wird nie gespeichert.
//! Fehlende Angaben bleiben offen, Widersprüche stehen als Befund im Plan.
//!
//! Kennzeichen folgen einer festen Regel aus Einbauort und Nummer. Sie hängen
//! nicht von der Reihenfolge ab, deshalb ändert ein Verteilerwechsel nur die
//! Kennzeichen des betroffenen Stromkreises.
//!
//! `+V2`          Verteiler 2, `+NA` Netzanschluss
//! `-FC03`        Überstromschutz von Stromkreis E-03
//! `-FC1002`      Schutzorgan der Zuleitung zu Verteiler 2
//! `-FB1`         Fehlerstrom-Schutzgerät 1
//! `-XD1:4`       Klemme 4 der Leiste 1
//! `-WD03`        Leitung von Stromkreis E-03, `-WD1002` Zuleitung zu Verteiler 2
//! `-PG1001`      Zähler in der Zuleitung zu Verteiler 1
//! `-FA1`         Überspannungsschutz an den Sammelschienen
//!
//! Die Kennbuchstaben entsprechen IEC 81346-2. Geprüft ist das an öffentlichen
//! Auszügen, siehe `Test/ELT-09/Stromlaufplan.md`.
use super::klemmen::aussenleiter;
use super::netz::{Netzform, Schaltung, Ueberspannungsschutz};
use super::rechnung::{aktualisiere, kreis_schritt, Bilanz};
use super::*;
use crate::rechnung::{pruefsumme, Rechenstand};

/// Abstand der Zuleitungen zu den Nummern der Stromkreise (höchstens 999).
const ZULEITUNG: u64 = 1000;

pub(super) fn ortskennzeichen(id: u32) -> String {
    format!("+V{id}")
}
pub(super) fn zuleitungsnummer(id: u32) -> u64 {
    ZULEITUNG + u64::from(id)
}

/// Angabe mit Quelle. Ohne Text ist sie offen.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(super) struct Wert {
    pub text: Option<String>,
    pub quelle: String,
}
impl Wert {
    fn angabe(a: Option<&Angabe>) -> Self {
        a.map_or_else(Self::default, |a| Self {
            text: Some(a.text.trim().into()),
            quelle: a.herkunft(),
        })
    }
    fn zahl(b: Option<&Beleg>, einheit: &str) -> Self {
        b.map_or_else(Self::default, |b| Self {
            text: Some(mit_einheit(b.wert, einheit)),
            quelle: b.text(),
        })
    }
    pub fn offen(&self) -> bool {
        self.text.is_none()
    }
    pub fn anzeige(&self) -> &str {
        self.text.as_deref().unwrap_or("offen")
    }
}

/// Schutzgerät mit Kennzeichen und kennzeichnendem Strom.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Geraet {
    /// Einbauort und Produkt, etwa `+V1-FC03`.
    pub kennzeichen: String,
    pub typ: Wert,
    /// Nennstrom, beim Fehlerstrom-Schutzgerät der Bemessungsfehlerstrom.
    pub strom: Wert,
}
impl Geraet {
    /// Kennzeichen ohne Einbauort, für die Zeichnung im selben Verteiler.
    pub fn kurz(&self) -> &str {
        kurz(&self.kennzeichen)
    }
}
pub(super) fn kurz(kennzeichen: &str) -> &str {
    kennzeichen
        .find('-')
        .map_or(kennzeichen, |i| &kennzeichen[i..])
}

/// Fehlerstromschutz eines Stromkreises.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) enum Fehlerstromweg {
    /// Nummer des Geräts im selben Verteiler.
    Geraet(u16),
    /// Belegte Ausnahme.
    Ausnahme(Wert),
    /// Bemessungsfehlerstrom eingetragen, aber keinem Gerät zugeordnet.
    OhneGeraet(Wert),
    Offen,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Klemme {
    pub leiter: Leiter,
    /// Leiste und Nummer. `None` heißt noch nicht vergeben.
    pub ort: Option<(u16, u16)>,
}
impl Klemme {
    pub fn kennzeichen(&self, verteiler: &str) -> String {
        match self.ort {
            Some((l, n)) => format!("{verteiler}-XD{l}:{n}"),
            None => "offen".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Abgang {
    pub nr: u16,
    pub name: String,
    pub phase: Option<Phase>,
    pub schutz: Geraet,
    pub fehlerstrom: Fehlerstromweg,
    /// Kennzeichen der abgehenden Leitung.
    pub leitung: String,
    pub typ: Wert,
    pub querschnitt: Wert,
    pub klemmen: Vec<Klemme>,
    /// Bezeichnung mit Ort, in der Reihenfolge des Modells.
    pub verbraucher: Vec<String>,
    /// Anschlussleistung in W aus dem Rechenschritt des Stromkreises. Ohne
    /// Verbraucher ist sie offen und nicht null.
    pub leistung: Option<f64>,
    /// Verbraucher ohne Leistung. Sie fehlen in der Summe.
    pub ohne_leistung: usize,
}

/// Wie ein Ende der Zuleitung angeschlossen ist.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) enum Anschlussstelle {
    /// Unmittelbar am Gerät oder an der Schiene.
    Geraet,
    Klemmen(Vec<Klemme>),
    Offen,
    /// Am Netzanschluss. Diese Klemmen führt das Modell nicht.
    Netz,
}
impl Anschlussstelle {
    pub fn klemmen(&self) -> &[Klemme] {
        match self {
            Self::Klemmen(k) => k,
            _ => &[],
        }
    }
}
/// Leitung zwischen Netzanschluss oder vorgelagertem Verteiler und Verteiler.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Kabel {
    pub typ: Wert,
    pub querschnitt: Wert,
    /// `None`, solange die Netzform offen ist.
    pub leiter: Option<Vec<Leiter>>,
    pub abgang: Anschlussstelle,
    pub eingang: Anschlussstelle,
}

/// Abgang zu einem nachgeordneten Verteiler.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Zuleitung {
    pub id: u32,
    pub name: String,
    pub schutz: Geraet,
    pub leitung: String,
    pub kabel: Kabel,
}

/// Überspannungsschutz an den Sammelschienen eines Verteilers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) enum Ableiter {
    Geraet(Wert, Option<Schaltung>),
    /// Belegte Begründung, warum er entfällt.
    Ohne(Wert),
    /// Am Netzanschluss verlangt der Plan eine Angabe.
    Offen,
    /// Nachgeordneter Verteiler ohne Angabe.
    Keiner,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Schutzgruppe {
    pub nr: u16,
    pub geraet: Geraet,
    pub kreise: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Feld {
    pub id: u32,
    pub kennzeichen: String,
    pub name: String,
    pub ort: String,
    /// Netzanschluss oder vorgelagerter Verteiler.
    pub quelle: String,
    pub einspeisung: Geraet,
    pub zuleitung: String,
    pub spannung: Wert,
    pub netzform: Option<Netzform>,
    pub netzquelle: String,
    /// Kennzeichen und Bezeichnung. `None` nur in nachgeordneten Verteilern.
    pub zaehler: Option<(String, Wert)>,
    pub ableiter: Ableiter,
    pub kabel: Kabel,
    pub gruppen: Vec<Schutzgruppe>,
    pub zuleitungen: Vec<Zuleitung>,
    /// Zuerst nach Fehlerstrom-Schutzgerät, danach nach Nummer.
    pub abgaenge: Vec<Abgang>,
}

/// Wozu eine Klemme im Verteiler gehört.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pfad {
    Kreis(u16),
    /// Eigene Zuleitung.
    Eingang,
    /// Abgang zu diesem Verteiler.
    Abgang(u32),
}
impl Pfad {
    fn titel(self) -> String {
        match self {
            Self::Kreis(nr) => kreisname(nr),
            Self::Eingang => "Zuleitung".into(),
            Self::Abgang(id) => format!("Abgang {}", ortskennzeichen(id)),
        }
    }
}
impl Feld {
    /// Alle Klemmen in diesem Verteiler, auch die der Zuleitungen.
    pub fn klemmen(&self) -> impl Iterator<Item = (Pfad, &Klemme)> {
        let eingang = self.kabel.eingang.klemmen().iter();
        let kreise = self.abgaenge.iter();
        let kreise = kreise.flat_map(|a| a.klemmen.iter().map(|k| (Pfad::Kreis(a.nr), k)));
        let abgaenge = self.zuleitungen.iter().flat_map(|z| {
            let klemmen = z.kabel.abgang.klemmen().iter();
            klemmen.map(|k| (Pfad::Abgang(z.id), k))
        });
        eingang
            .map(|k| (Pfad::Eingang, k))
            .chain(kreise)
            .chain(abgaenge)
    }
    pub fn ableiterkennzeichen(&self) -> String {
        format!("{}-FA1", self.kennzeichen)
    }
    /// Der Verteiler hängt unmittelbar am Netzanschluss.
    pub fn am_netz(&self) -> bool {
        self.kabel.abgang == Anschlussstelle::Netz
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(super) enum Art {
    /// Angaben widersprechen sich. Der Plan lässt sich nicht festhalten.
    Widerspruch,
    Offen,
}
impl Art {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Widerspruch => "Widerspruch",
            Self::Offen => "offen",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Planbefund {
    pub art: Art,
    /// `None` bei Verbrauchern ohne Stromkreis.
    pub verteiler: Option<u32>,
    pub kreis: Option<u16>,
    /// Stromkreise, zwischen denen ein Widerspruch des Verteilers besteht.
    pub beteiligt: Vec<u16>,
    pub text: String,
}
impl Planbefund {
    pub fn betrifft(&self, nr: u16) -> bool {
        self.kreis == Some(nr) || self.beteiligt.contains(&nr)
    }
}

/// Prüfsummen eines Stromlaufplans, insgesamt und je Teil. Weicht der heutige
/// Plan davon ab, ist die festgehaltene Fassung veraltet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Planstand {
    pub stand: String,
    pub planindex: String,
    pub teile: BTreeMap<String, String>,
}
impl Planstand {
    pub(super) fn pruefe(&self) -> R<()> {
        let kurz = |t: &str| text_ok(t, 64);
        if !kurz(&self.stand)
            || self.planindex.chars().count() > 200
            || self.teile.len() > 1600
            || self.teile.iter().any(|(k, v)| !kurz(k) || !kurz(v))
        {
            return Err("Festgehaltener Stromlaufplan unlesbar.".into());
        }
        Ok(())
    }
}

fn summe(teil: &impl Serialize) -> String {
    pruefsumme(teil).chars().take(16).collect()
}

/// Verhältnis des heutigen Plans zur festgehaltenen Fassung.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Aktualitaet {
    #[default]
    NieFestgehalten,
    Aktuell,
    /// Geänderte Teile im Klartext.
    Veraltet(Vec<String>),
}
impl Aktualitaet {
    pub fn text(&self) -> String {
        match self {
            Self::NieFestgehalten => "nicht festgehalten".into(),
            Self::Aktuell => "festgehalten und aktuell".into(),
            Self::Veraltet(t) => format!("veraltet · {}", aufzaehlung(t, 4)),
        }
    }
}
/// Die ersten Einträge und die Zahl der übrigen.
pub(super) fn aufzaehlung(t: &[String], max: usize) -> String {
    let rest = t.len().saturating_sub(max);
    let anfang = t.iter().take(max).cloned().collect::<Vec<_>>().join(", ");
    if rest > 0 {
        format!("{anfang} und {rest} weitere")
    } else {
        anfang
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(super) struct Stromlaufplan {
    pub felder: Vec<Feld>,
    pub befunde: Vec<Planbefund>,
}

impl Stromlaufplan {
    /// Mit eigener Leistungsrechnung.
    pub fn neu(e: &Elektro, m: &Modellstand) -> R<Self> {
        let mut leistung = Rechenstand::default();
        aktualisiere(&mut leistung, e, m)?;
        Ok(Self::ableiten(e, m, &leistung))
    }
    pub fn ableiten(e: &Elektro, m: &Modellstand, leistung: &Rechenstand) -> Self {
        let mut out = Self::default();
        for &id in e.verteiler.keys() {
            let feld = Leser { e, m, leistung }.feld(id);
            feld_pruefen(&mut out.befunde, e, m, &feld);
            out.felder.push(feld);
        }
        let frei = m
            .verbraucher
            .keys()
            .filter(|k| !e.verbraucher.contains_key(*k))
            .count();
        if frei > 0 {
            out.befunde.push(Planbefund {
                art: Art::Offen,
                verteiler: None,
                kreis: None,
                beteiligt: Vec::new(),
                text: format!("{frei} Verbraucher des Modells ohne Stromkreis"),
            });
        }
        out.befunde.sort_by_key(|b| b.art);
        out
    }
    pub fn widersprueche(&self) -> impl Iterator<Item = &Planbefund> {
        self.befunde.iter().filter(|b| b.art == Art::Widerspruch)
    }
    pub fn feld(&self, id: u32) -> Option<&Feld> {
        self.felder.iter().find(|f| f.id == id)
    }
    pub fn abgang(&self, nr: u16) -> Option<(&Feld, &Abgang)> {
        self.felder
            .iter()
            .find_map(|f| f.abgaenge.iter().find(|a| a.nr == nr).map(|a| (f, a)))
    }

    /// Prüfsummen aller Teile. Der Kopf eines Verteilers enthält Einspeisung,
    /// Schutzgeräte und Zuleitungen, jeder Stromkreis seinen ganzen Strompfad.
    pub fn stand(&self, m: &Modellstand) -> Planstand {
        let mut teile = BTreeMap::new();
        for f in &self.felder {
            let mut kopf = f.clone();
            kopf.abgaenge.clear();
            teile.insert(f.kennzeichen.clone(), summe(&kopf));
            for a in &f.abgaenge {
                teile.insert(kreisname(a.nr), summe(&(&f.kennzeichen, a)));
            }
        }
        // Verbraucher ohne Stromkreis stehen nur in den Befunden.
        teile.insert("Offene Punkte".into(), summe(&self.befunde));
        Planstand {
            stand: summe(&teile),
            planindex: m.planindex.chars().take(200).collect(),
            teile,
        }
    }
    pub fn aktualitaet(&self, e: &Elektro, m: &Modellstand) -> Aktualitaet {
        let Some(alt) = &e.planstand else {
            return Aktualitaet::NieFestgehalten;
        };
        let neu = self.stand(m);
        if neu.stand == alt.stand {
            return Aktualitaet::Aktuell;
        }
        let mut teile: Vec<String> = Vec::new();
        for k in alt.teile.keys().chain(neu.teile.keys()) {
            let text = match (alt.teile.get(k), neu.teile.get(k)) {
                (Some(a), Some(b)) if a == b => continue,
                (Some(_), None) => format!("{k} entfernt"),
                (None, _) => format!("{k} neu"),
                _ => format!("{k} geändert"),
            };
            if !teile.contains(&text) {
                teile.push(text);
            }
        }
        // Offene Punkte folgen meist aus einer schon genannten Änderung.
        if teile.len() > 1 {
            teile.retain(|t| !t.starts_with("Offene Punkte"));
        }
        Aktualitaet::Veraltet(teile)
    }
}

struct Leser<'a> {
    e: &'a Elektro,
    m: &'a Modellstand,
    leistung: &'a Rechenstand,
}
impl Leser<'_> {
    fn schutz(&self, stelle: Stelle, kennzeichen: String) -> Geraet {
        let b = self.e.bemessung(stelle);
        Geraet {
            kennzeichen,
            typ: Wert::angabe(b.and_then(|b| b.organ.as_ref())),
            strom: Wert::zahl(b.and_then(|b| b.kennwerte.get(&Kennwert::Nennstrom)), "A"),
        }
    }
    /// Schutzorgan und Leitung vor einem Verteiler. Beide sitzen am Abgang des
    /// vorgelagerten Verteilers oder am Netzanschluss.
    fn zuleitung(&self, id: u32) -> (Geraet, String) {
        let vor = self.e.vorgelagert(Stelle::Verteiler(id));
        let ort = vor.map_or_else(|| "+NA".to_string(), ortskennzeichen);
        let nr = zuleitungsnummer(id);
        (
            self.schutz(Stelle::Verteiler(id), format!("{ort}-FC{nr}")),
            format!("{ort}-WD{nr}"),
        )
    }
    fn kabel(&self, id: u32) -> Kabel {
        let v = &self.e.verteiler[&id];
        let leiter = self.e.zuleiter(id);
        let stelle = |ende: Ende| match v.netz.ende(ende) {
            _ if ende == Ende::Abgang && v.einspeisung.is_none() => Anschlussstelle::Netz,
            None => Anschlussstelle::Offen,
            Some(Anschluss::Geraet) => Anschlussstelle::Geraet,
            Some(Anschluss::Klemmen(k)) => {
                let mut alle: BTreeSet<Leiter> = leiter.iter().flatten().copied().collect();
                alle.extend(k.nummern.keys());
                let ort = |l: &Leiter| k.nummern.get(l).map(|&n| (k.leiste, n));
                let klemmen = alle.into_iter().map(|leiter| Klemme {
                    leiter,
                    ort: ort(&leiter),
                });
                Anschlussstelle::Klemmen(klemmen.collect())
            }
        };
        Kabel {
            typ: Wert::angabe(v.netz.zuleitung.typ.as_ref()),
            querschnitt: Wert::zahl(v.netz.zuleitung.querschnitt.as_ref(), "mm²"),
            abgang: stelle(Ende::Abgang),
            eingang: stelle(Ende::Eingang),
            leiter,
        }
    }
    fn feld(&self, id: u32) -> Feld {
        let v = &self.e.verteiler[&id];
        let kennzeichen = ortskennzeichen(id);
        let (einspeisung, zuleitung) = self.zuleitung(id);
        let mut abgaenge: Vec<Abgang> = self
            .e
            .kreise
            .iter()
            .filter(|(_, k)| k.verteiler == id)
            .map(|(&nr, k)| self.abgang(nr, k, &kennzeichen))
            .collect();
        abgaenge.sort_by_key(|a| match a.fehlerstrom {
            Fehlerstromweg::Geraet(g) => (0, g, a.nr),
            _ => (1, 0, a.nr),
        });
        let gruppen = v
            .fehlerstromschutz
            .iter()
            .map(|(&nr, a)| self.gruppe(nr, a, &kennzeichen, &abgaenge))
            .collect();
        let nachgeordnet = self.e.verteiler.iter();
        let zuleitungen = nachgeordnet
            .filter(|(_, u)| u.einspeisung == Some(id))
            .map(|(&u, x)| {
                let (schutz, leitung) = self.zuleitung(u);
                Zuleitung {
                    id: u,
                    name: x.name.trim().into(),
                    schutz,
                    leitung,
                    kabel: self.kabel(u),
                }
            })
            .collect();
        let am_netz = v.einspeisung.is_none();
        let zaehler = (am_netz || v.netz.zaehler.is_some()).then(|| {
            let ort = v.einspeisung.map_or_else(|| "+NA".into(), ortskennzeichen);
            let kennzeichen = format!("{ort}-PG{}", zuleitungsnummer(id));
            (kennzeichen, Wert::angabe(v.netz.zaehler.as_ref()))
        });
        let ableiter = match &v.netz.ueberspannung {
            Some(Ueberspannungsschutz::Geraet { angabe, schaltung }) => {
                Ableiter::Geraet(Wert::angabe(Some(angabe)), *schaltung)
            }
            Some(Ueberspannungsschutz::Ohne { angabe }) => {
                Ableiter::Ohne(Wert::angabe(Some(angabe)))
            }
            None if am_netz => Ableiter::Offen,
            None => Ableiter::Keiner,
        };
        let (netzform, netzquelle) = self
            .e
            .netzform(id)
            .map_or_else(Default::default, |(n, q)| (Some(n), q));
        let vor = v.einspeisung.map(|x| (x, &self.e.verteiler[&x]));
        Feld {
            id,
            kennzeichen,
            name: v.name.trim().into(),
            ort: v
                .netzpunkt
                .and_then(|p| self.m.zentralen.get(&p))
                .map_or_else(|| "Ort offen".into(), |z| z.ebenenname.clone()),
            quelle: vor.map_or_else(
                || "Netzanschluss".into(),
                |(x, v)| format!("{} {}", ortskennzeichen(x), v.name.trim()),
            ),
            einspeisung,
            zuleitung,
            spannung: Wert::zahl(
                self.e
                    .kennwert_am_verteiler(id, Kennwert::Leiterspannung)
                    .map(|b| b.0),
                "V",
            ),
            netzform,
            netzquelle,
            zaehler,
            ableiter,
            kabel: self.kabel(id),
            gruppen,
            zuleitungen,
            abgaenge,
        }
    }
    fn gruppe(&self, nr: u16, a: &Angabe, ort: &str, abgaenge: &[Abgang]) -> Schutzgruppe {
        let kreise: Vec<u16> = abgaenge
            .iter()
            .filter(|a| a.fehlerstrom == Fehlerstromweg::Geraet(nr))
            .map(|a| a.nr)
            .collect();
        // Der Wert steht am Stromkreis (ELT-08). Für das Gerät gilt er nur,
        // wenn alle Stromkreise denselben nennen.
        let mut werte = kreise.iter().map(|&nr| self.fehlerstrom(nr));
        let erster = werte.next().flatten();
        let einig = werte.all(|w| w.map(|b| b.wert) == erster.map(|b| b.wert));
        Schutzgruppe {
            nr,
            geraet: Geraet {
                kennzeichen: format!("{ort}-FB{nr}"),
                typ: Wert::angabe(Some(a)),
                strom: Wert::zahl(erster.filter(|_| einig), "mA"),
            },
            kreise,
        }
    }
    fn fehlerstrom(&self, nr: u16) -> Option<&Beleg> {
        let b = self.e.bemessung(Stelle::Kreis(nr))?;
        b.kennwerte.get(&Kennwert::Fehlerstrom)
    }
    fn abgang(&self, nr: u16, k: &Stromkreis, ort: &str) -> Abgang {
        let fehlerstrom = match (
            k.fehlerstromgeraet,
            self.fehlerstrom(nr),
            &k.bemessung.ohne_fehlerstrom,
        ) {
            (Some(g), ..) => Fehlerstromweg::Geraet(g),
            (None, Some(b), _) => Fehlerstromweg::OhneGeraet(Wert::zahl(Some(b), "mA")),
            (None, None, Some(a)) => Fehlerstromweg::Ausnahme(Wert::angabe(Some(a))),
            (None, None, None) => Fehlerstromweg::Offen,
        };
        let zugeordnet = || self.e.verbraucher.iter().filter(|(_, z)| z.kreis == nr);
        let mut verbraucher: Vec<String> = zugeordnet()
            .map(|(key, z)| {
                let Some(v) = self.m.verbraucher.get(key) else {
                    return "Objekt fehlt im Modell".into();
                };
                let text = format!("{} · {}", v.name, v.ort());
                match (k.phase, z.phase) {
                    (Some(Phase::Drehstrom), Some(p)) => format!("{text} · {}", p.titel()),
                    (Some(Phase::Drehstrom), None) => format!("{text} · Phase offen"),
                    _ => text,
                }
            })
            .collect();
        verbraucher.sort();
        let mut leiter: BTreeSet<Leiter> = aussenleiter(k.phase).iter().copied().collect();
        leiter.extend(k.klemmen.nummern.keys());
        leiter.insert(Leiter::Pe);
        // Ein einphasiger Verbraucher braucht den Neutralleiter. Bei reinem
        // Drehstrom ist er nur bekannt, wenn eine Klemme dafür vergeben ist.
        let einphasig = |p: Option<Phase>| p.is_some_and(|p| p != Phase::Drehstrom);
        if einphasig(k.phase) || zugeordnet().any(|(_, z)| einphasig(z.phase)) {
            leiter.insert(Leiter::N);
        }
        let bilanz = Bilanz::lies(self.leistung, &kreis_schritt(nr));
        let belastet = !verbraucher.is_empty();
        Abgang {
            nr,
            name: k.name.trim().into(),
            phase: k.phase,
            schutz: self.schutz(Stelle::Kreis(nr), format!("{ort}-FC{nr:02}")),
            fehlerstrom,
            leitung: format!("{ort}-WD{nr:02}"),
            typ: Wert::angabe(k.leitung.typ.as_ref()),
            querschnitt: Wert::zahl(k.leitung.querschnitt.as_ref(), "mm²"),
            klemmen: leiter
                .into_iter()
                .map(|l| Klemme {
                    leiter: l,
                    ort: k.klemmen.nummern.get(&l).map(|&n| (k.klemmen.leiste, n)),
                })
                .collect(),
            verbraucher,
            leistung: bilanz.as_ref().filter(|_| belastet).map(|b| b.anschluss),
            ohne_leistung: bilanz.map_or(0, |b| b.luecken[0]),
        }
    }
}

/// Offene Angaben und Widersprüche eines Verteilers.
fn feld_pruefen(out: &mut Vec<Planbefund>, e: &Elektro, m: &Modellstand, f: &Feld) {
    let mut melde = |art: Art, kreis: Option<u16>, beteiligt: Vec<u16>, text: String| {
        let wo = kreis.map_or_else(|| f.kennzeichen.clone(), kreisname);
        out.push(Planbefund {
            art,
            verteiler: Some(f.id),
            kreis,
            beteiligt,
            text: format!("{wo} · {text}"),
        });
    };
    use Art::{Offen, Widerspruch};
    match e.verteiler[&f.id].netzpunkt {
        None => melde(Offen, None, vec![], "Ort im Leitungsnetz offen".into()),
        Some(p) if !m.zentralen.contains_key(&p) => melde(
            Widerspruch,
            None,
            vec![],
            format!("Zentrale {p} fehlt im Leitungsnetz"),
        ),
        Some(_) => {}
    }
    let fehlt = |liste: &[(&str, &Wert)]| -> Option<String> {
        let namen: Vec<&str> = liste.iter().filter(|w| w.1.offen()).map(|w| w.0).collect();
        (!namen.is_empty()).then(|| format!("offen: {}", namen.join(", ")))
    };
    let zaehler = f.zaehler.as_ref().map(|z| ("Zähler", &z.1));
    let mut angaben = vec![
        ("Schutzorgan der Zuleitung", &f.einspeisung.typ),
        ("Nennstrom der Zuleitung", &f.einspeisung.strom),
        ("Leiterspannung", &f.spannung),
        ("Leitungstyp der Zuleitung", &f.kabel.typ),
        ("Querschnitt der Zuleitung", &f.kabel.querschnitt),
    ];
    angaben.extend(zaehler);
    if let Some(t) = fehlt(&angaben) {
        melde(Offen, None, vec![], t);
    }
    for (art, text) in netz_pruefen(e, f) {
        melde(art, None, vec![], text);
    }
    for g in &f.gruppen {
        let name = g.geraet.kurz();
        let eigene: Vec<Option<f64>> = g
            .kreise
            .iter()
            .map(|nr| {
                let b = &e.kreise[nr].bemessung;
                b.kennwerte.get(&Kennwert::Fehlerstrom).map(|b| b.wert)
            })
            .collect();
        let werte: Vec<f64> = eigene.iter().copied().flatten().collect();
        if g.kreise.is_empty() {
            melde(Offen, None, vec![], format!("{name} ohne Stromkreis"));
        } else if werte.iter().any(|w| *w != werte[0]) {
            let liste: Vec<String> = g
                .kreise
                .iter()
                .zip(&eigene)
                .filter_map(|(&nr, w)| {
                    w.map(|w| format!("{} {}", kreisname(nr), mit_einheit(w, "mA")))
                })
                .collect();
            melde(
                Widerspruch,
                None,
                g.kreise.clone(),
                format!(
                    "{name} hat verschiedene Bemessungsfehlerströme: {}",
                    liste.join(", ")
                ),
            );
        } else if eigene.contains(&None) {
            let ohne: Vec<String> = g
                .kreise
                .iter()
                .zip(&eigene)
                .filter(|(_, w)| w.is_none())
                .map(|(&nr, _)| kreisname(nr))
                .collect();
            melde(
                Offen,
                None,
                vec![],
                format!(
                    "{name}: Bemessungsfehlerstrom offen bei {}",
                    ohne.join(", ")
                ),
            );
        }
    }
    let mut belegt: BTreeMap<(u16, u16), Vec<(Pfad, Leiter)>> = BTreeMap::new();
    for (pfad, k) in f.klemmen() {
        if let Some(ort) = k.ort {
            belegt.entry(ort).or_default().push((pfad, k.leiter));
        }
    }
    for ((leiste, nr), wer) in belegt.iter().filter(|(_, w)| w.len() > 1) {
        let namen: Vec<String> = wer
            .iter()
            .map(|(p, l)| format!("{} {}", p.titel(), l.titel()))
            .collect();
        melde(
            Widerspruch,
            None,
            wer.iter()
                .filter_map(|w| match w.0 {
                    Pfad::Kreis(nr) => Some(nr),
                    _ => None,
                })
                .collect(),
            format!(
                "Klemme XD{leiste}:{nr} mehrfach belegt: {}",
                namen.join(", ")
            ),
        );
    }
    for a in &f.abgaenge {
        for (art, text) in abgang_pruefen(e, m, a) {
            melde(art, Some(a.nr), vec![], text);
        }
    }
}

/// Netzform, Überspannungsschutz und Enden der Zuleitung.
fn netz_pruefen(e: &Elektro, f: &Feld) -> Vec<(Art, String)> {
    use Art::{Offen, Widerspruch};
    let mut out = Vec::new();
    let vor = e.verteiler[&f.id].einspeisung;
    let davor = vor.and_then(|v| Some((v, e.netzform(v)?.0)));
    match (f.netzform, davor) {
        (None, Some((v, Netzform::TnC))) => out.push((
            Offen,
            format!(
                "Netzform offen. {} führt einen PEN, die Stelle der Aufteilung festlegen",
                ortskennzeichen(v)
            ),
        )),
        (None, _) => out.push((Offen, "Netzform offen".into())),
        (Some(n), Some((v, davor))) if !n.passt_hinter(davor) => out.push((
            Widerspruch,
            format!(
                "Netzform {} passt nicht hinter {} mit {}{}",
                n.titel(),
                ortskennzeichen(v),
                davor.titel(),
                if matches!(n, Netzform::TnC | Netzform::TnCS)
                    && matches!(davor, Netzform::TnCS | Netzform::TnS)
                {
                    ". N und PE sind dort schon getrennt"
                } else {
                    ""
                }
            ),
        )),
        _ => {}
    }
    if f.netzform == Some(Netzform::TnC) {
        for g in &f.gruppen {
            out.push((
                Widerspruch,
                format!(
                    "{} im TN-C-System. Vor dem Fehlerstrom-Schutzgerät muss der PEN aufgeteilt sein",
                    g.geraet.kurz()
                ),
            ));
        }
    }
    let hat_n = |k: &[Klemme]| k.iter().any(|k| k.leiter == Leiter::N);
    if f.netzform == Some(Netzform::It)
        && f.abgaenge.iter().any(|a| hat_n(&a.klemmen))
        && !hat_n(f.kabel.eingang.klemmen())
    {
        let text = "IT-System: Stromkreise brauchen N, die Zuleitung führt ihn nicht nachweislich";
        out.push((Offen, text.into()));
    }
    match (&f.ableiter, f.netzform) {
        (Ableiter::Offen, _) => out.push((Offen, "Überspannungsschutz offen".into())),
        (Ableiter::Geraet(_, None), _) => {
            out.push((Offen, "Schaltung des Überspannungsschutzes offen".into()));
        }
        (Ableiter::Geraet(_, Some(s)), Some(n)) if s.passt_zu(n) == Some(false) => out.push((
            Widerspruch,
            format!(
                "Überspannungsschutz in Schaltung {} passt nicht zu {}",
                s.titel(),
                n.titel()
            ),
        )),
        _ => {}
    }
    for (ende, stelle) in [
        (Ende::Abgang, &f.kabel.abgang),
        (Ende::Eingang, &f.kabel.eingang),
    ] {
        let ende = format!("{} der Zuleitung", ende.titel());
        match stelle {
            Anschlussstelle::Offen => out.push((Offen, format!("{ende}: Anschluss offen"))),
            Anschlussstelle::Klemmen(k) => {
                let titel = |passt: &dyn Fn(&Klemme) -> bool| -> String {
                    let liste = k.iter().filter(|k| passt(k)).map(|k| k.leiter.titel());
                    liste.collect::<Vec<_>>().join(", ")
                };
                let ohne = titel(&|k| k.ort.is_none());
                if !ohne.is_empty() {
                    out.push((Offen, format!("{ende}: Klemme offen für {ohne}")));
                }
                let (Some(leiter), Some(n)) = (&f.kabel.leiter, f.netzform) else {
                    continue;
                };
                // Im IT-System darf N mitgeführt sein.
                let fremd = titel(&|k| {
                    !leiter.contains(&k.leiter) && !(n == Netzform::It && k.leiter == Leiter::N)
                });
                if !fremd.is_empty() {
                    let text = format!("{ende}: Klemme für {fremd} passt nicht zu {}", n.titel());
                    out.push((Widerspruch, text));
                }
            }
            Anschlussstelle::Geraet | Anschlussstelle::Netz => {}
        }
    }
    out
}

fn abgang_pruefen(e: &Elektro, m: &Modellstand, a: &Abgang) -> Vec<(Art, String)> {
    use Art::{Offen, Widerspruch};
    let mut out = Vec::new();
    let mut offen: Vec<&str> = Vec::new();
    let mut fehlt = |name: &'static str, ist: bool| {
        if ist {
            offen.push(name);
        }
    };
    fehlt("Phase", a.phase.is_none());
    fehlt("Schutzorgan", a.schutz.typ.offen());
    fehlt("Nennstrom", a.schutz.strom.offen());
    fehlt("Fehlerstromschutz", a.fehlerstrom == Fehlerstromweg::Offen);
    fehlt("Leitungstyp", a.typ.offen());
    fehlt("Querschnitt", a.querschnitt.offen());
    if !offen.is_empty() {
        out.push((Offen, format!("offen: {}", offen.join(", "))));
    }
    let k = &e.kreise[&a.nr];
    match &a.fehlerstrom {
        Fehlerstromweg::OhneGeraet(w) => out.push((
            Offen,
            format!(
                "Bemessungsfehlerstrom {} ohne zugeordnetes Fehlerstrom-Schutzgerät",
                w.anzeige()
            ),
        )),
        Fehlerstromweg::Geraet(g) if k.bemessung.ohne_fehlerstrom.is_some() => out.push((
            Widerspruch,
            format!("an FB{g}, zugleich ist eine Ausnahme vom Fehlerstromschutz eingetragen"),
        )),
        _ => {}
    }
    if a.phase.is_some() {
        let soll = aussenleiter(a.phase);
        let fremd: Vec<&str> = a
            .klemmen
            .iter()
            .filter(|k| k.leiter.aussen() && !soll.contains(&k.leiter))
            .map(|k| k.leiter.titel())
            .collect();
        if !fremd.is_empty() {
            out.push((
                Widerspruch,
                format!(
                    "Klemme für {} passt nicht zur Phase {}",
                    fremd.join(", "),
                    a.phase.map_or("offen", Phase::titel)
                ),
            ));
        }
    }
    let ohne: Vec<&str> = a
        .klemmen
        .iter()
        .filter(|k| k.ort.is_none())
        .map(|k| k.leiter.titel())
        .collect();
    if !ohne.is_empty() {
        out.push((Offen, format!("Klemme offen für {}", ohne.join(", "))));
    }
    if a.verbraucher.is_empty() {
        out.push((Offen, "kein Verbraucher zugeordnet".into()));
    }
    if a.ohne_leistung > 0 {
        out.push((
            Offen,
            format!("{} Verbraucher ohne Leistung", a.ohne_leistung),
        ));
    }
    let (mut weg, mut fehlend) = (0, 0);
    let zentrale = e.verteiler[&k.verteiler].netzpunkt;
    for key in e
        .verbraucher
        .iter()
        .filter(|(_, z)| z.kreis == a.nr)
        .map(|z| z.0)
    {
        match m.verbraucher.get(key) {
            None => fehlend += 1,
            Some(v) if v.zentrale.is_some() && zentrale.is_some() && v.zentrale != zentrale => {
                weg += 1;
            }
            Some(_) => {}
        }
    }
    if fehlend > 0 {
        out.push((
            Widerspruch,
            format!("{fehlend} zugeordnete Verbraucher fehlen im Modell"),
        ));
    }
    if weg > 0 {
        out.push((
            Offen,
            format!("Verlegeweg von {weg} Verbrauchern endet an einem anderen Verteiler"),
        ));
    }
    out
}
