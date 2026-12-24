//! BRA-03 · Fluchtwege auf der gemeinsamen Wegsuche.
//!
//! Eingaben sind Ausgänge ins Freie, gesicherte Räume und gesperrte Türen.
//! Daraus folgen je Raum der kürzeste Weg vom entferntesten Punkt, die
//! engste Stelle und ein Weg zu einem anderen Ausgang. Grenzwerte trägt eine
//! Fachperson mit Fundstelle ein, gebunden an ein gewähltes Regelprofil
//! ([`Grenzwert`]). Fehlt etwas, bleibt der Vergleich offen.
use super::R;
use crate::detail::Book;
use crate::kern::{Doc, Pt};
use crate::wegsuche::ansicht::zahl;
use crate::wegsuche::grenzwert::{gueltig, Angabe, Grenzwert, Urteil, RUNDUNG};
use crate::wegsuche::{ebenenname, Engstelle, Feld, Fernpunkt, Netz, Ohne, Vorgaben, Weg, Ziel};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX: usize = 5000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Groesse {
    /// Größte Länge des kürzesten Wegs.
    #[default]
    Weglaenge,
    /// Größte Länge des Wegs zu einem anderen Ausgang.
    Zweitweg,
    /// Kleinste lichte Breite auf dem Weg.
    Breite,
}
impl Groesse {
    pub const ALLE: [Self; 3] = [Self::Weglaenge, Self::Zweitweg, Self::Breite];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Weglaenge => "Weglänge höchstens",
            Self::Zweitweg => "Zweiter Weg höchstens",
            Self::Breite => "Lichte Breite mindestens",
        }
    }
}

/// Angaben zu den Fluchtwegen des Projekts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Fluchtwege {
    /// Türen ins Freie, die als Ausgang gelten, mit ihrem Namen.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ausgaenge: BTreeMap<u32, String>,
    /// Räume, die als gesicherter Bereich gelten, mit letzter Bezeichnung.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub gesichert: BTreeMap<String, String>,
    /// Türen, die kein Weg benutzen darf, mit dem Grund.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub gesperrt: BTreeMap<u32, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub grenzwerte: BTreeMap<Groesse, Grenzwert>,
}
impl Fluchtwege {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn pruefe(&self) -> R<()> {
        if self.ausgaenge.len() + self.gesichert.len() + self.gesperrt.len() > MAX {
            return Err("Zu viele Angaben zu Fluchtwegen im Projekt.".into());
        }
        let texte = self
            .ausgaenge
            .values()
            .chain(self.gesperrt.values())
            .any(|t| t.chars().count() > 96 || t.chars().any(char::is_control));
        if texte || self.gesichert.keys().any(|k| k.is_empty()) {
            return Err(
                "Name eines Ausgangs oder Grund einer Sperre: höchstens 96 Zeichen.".into(),
            );
        }
        for (g, w) in &self.grenzwerte {
            w.pruefe().map_err(|e| format!("{}: {e}", g.titel()))?;
        }
        Ok(())
    }
}

/// Änderung an den Fluchtwegen, für Fenster und Agent gleich.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "art", deny_unknown_fields)]
pub(crate) enum Vorgang {
    AusgangSetzen {
        tuer: u32,
        #[serde(default)]
        name: String,
    },
    AusgangEntfernen {
        tuer: u32,
    },
    BereichSichern {
        raum: String,
    },
    BereichLoesen {
        raum: String,
    },
    TuerSperren {
        tuer: u32,
        #[serde(default)]
        grund: String,
    },
    TuerFreigeben {
        tuer: u32,
    },
    GrenzwertSetzen {
        groesse: Groesse,
        angabe: Angabe,
    },
    GrenzwertEntfernen {
        groesse: Groesse,
    },
}
impl Vorgang {
    pub(super) fn anwenden(&self, f: &mut Fluchtwege, doc: &Doc, book: &Book) -> R<String> {
        let netz = || Netz::neu(doc, book, &Vorgaben::default());
        Ok(match self {
            Self::AusgangSetzen { tuer, name } => {
                let n = netz()?;
                let t = n
                    .tuer(*tuer)
                    .ok_or_else(|| format!("Tür #{tuer} gibt es nicht."))?;
                if !t.nach_aussen() {
                    return Err(format!(
                        "Tür #{tuer} führt nicht ins Freie. Einen gesicherten Bereich über seinen Raum festlegen."
                    ));
                }
                f.ausgaenge.insert(*tuer, name.trim().into());
                format!("Tür #{tuer} ist Ausgang ins Freie")
            }
            Self::AusgangEntfernen { tuer } => {
                f.ausgaenge
                    .remove(tuer)
                    .ok_or_else(|| format!("Tür #{tuer} ist kein Ausgang."))?;
                format!("Tür #{tuer} ist kein Ausgang mehr")
            }
            Self::BereichSichern { raum } => {
                let label = super::raeume(doc, book)
                    .into_iter()
                    .find(|r| r.key == *raum)
                    .map(|r| r.label)
                    .ok_or("Der gewählte Raum ist nicht mehr vorhanden.")?;
                let text = format!("{label} gilt als gesicherter Bereich");
                f.gesichert.insert(raum.clone(), label);
                text
            }
            Self::BereichLoesen { raum } => {
                let label = f
                    .gesichert
                    .remove(raum)
                    .ok_or("Der Raum ist kein gesicherter Bereich.")?;
                format!("{label} gilt nicht mehr als gesicherter Bereich")
            }
            Self::TuerSperren { tuer, grund } => {
                if netz()?.tuer(*tuer).is_none() {
                    return Err(format!("Tür #{tuer} gibt es nicht."));
                }
                f.gesperrt.insert(*tuer, grund.trim().into());
                format!("Tür #{tuer} für Fluchtwege gesperrt")
            }
            Self::TuerFreigeben { tuer } => {
                f.gesperrt
                    .remove(tuer)
                    .ok_or_else(|| format!("Tür #{tuer} ist nicht gesperrt."))?;
                format!("Tür #{tuer} für Fluchtwege wieder offen")
            }
            Self::GrenzwertSetzen { groesse, angabe } => {
                let g = angabe.binden(&book.regelwerk)?;
                let text = format!("{} {}", groesse.titel(), g.anzeige());
                f.grenzwerte.insert(*groesse, g);
                text
            }
            Self::GrenzwertEntfernen { groesse } => {
                f.grenzwerte
                    .remove(groesse)
                    .ok_or("Dieser Grenzwert ist bereits offen.")?;
                format!("{} entfernt, der Vergleich ist offen", groesse.titel())
            }
        })
    }
}

/// Ziel eines Fluchtwegs: Ausgang ins Freie oder gesicherter Raum.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ausgang {
    pub titel: String,
    pub gesichert: bool,
    /// Eine Stelle je Tür.
    pub stellen: Vec<Ziel>,
}

/// Weg zu einem anderen Ausgang als dem nächsten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zweitweg {
    pub weg: Weg,
    /// Türen und Treppen, die auch der erste Weg benutzt.
    pub gemeinsam: Vec<String>,
}

/// Fluchtweg eines Raums.
#[derive(Clone, Debug)]
pub(crate) struct Wegbefund {
    pub key: String,
    pub label: String,
    pub ebene: usize,
    pub mitte: Pt,
    pub start: Option<Fernpunkt>,
    pub erster: Option<Weg>,
    pub zweiter: Option<Zweitweg>,
    /// Kein Weg erreicht die geforderte Breite. Gezeigt wird der kürzeste
    /// ohne diese Forderung und seine erste zu schmale Stelle.
    pub zu_schmal: Option<Engstelle>,
    /// Freie Stelle des Raums, von der kein Weg abgeht.
    pub abgeschnitten: Option<Pt>,
    pub laenge: Urteil,
    pub zweitlaenge: Urteil,
    pub breite: Urteil,
}
impl Wegbefund {
    pub fn urteile(&self) -> [(Groesse, &Urteil); 3] {
        [
            (Groesse::Weglaenge, &self.laenge),
            (Groesse::Zweitweg, &self.zweitlaenge),
            (Groesse::Breite, &self.breite),
        ]
    }
    pub fn schwerstes(&self) -> &Urteil {
        let [a, b, c] = self.urteile().map(|u| u.1);
        [b, c]
            .into_iter()
            .fold(a, |x, y| if y.rang() > x.rang() { y } else { x })
    }
}

/// Ausgewertete Fluchtwege zu einem Modellstand.
#[derive(Clone, Debug)]
pub(crate) struct Fluchtstand {
    /// Netz ohne Breitenforderung, für Anzeige und Türliste.
    pub netz: Netz,
    pub ausgaenge: Vec<Ausgang>,
    pub befunde: Vec<Wegbefund>,
    pub hinweise: Vec<String>,
    pub rechnung: crate::rechnung::Rechenstand,
}

fn ausgaenge(f: &Fluchtwege, netz: &Netz, book: &Book, hinweise: &mut Vec<String>) -> Vec<Ausgang> {
    let mut out: Vec<Ausgang> = Vec::new();
    for (id, name) in &f.ausgaenge {
        let titel = if name.is_empty() {
            format!("Ausgang Tür #{id}")
        } else {
            format!("Ausgang {name} (Tür #{id})")
        };
        match netz.ziel_an(out.len(), *id) {
            None => hinweise.push(format!("{titel}: Die Tür fehlt im Modell.")),
            Some(_) if f.gesperrt.contains_key(id) => {
                hinweise.push(format!("{titel} ist gesperrt und zählt nicht."));
            }
            Some(z) => {
                if netz.tuer(*id).is_some_and(|t| !t.nach_aussen()) {
                    hinweise.push(format!("{titel} führt im Modell nicht mehr ins Freie."));
                    continue;
                }
                out.push(Ausgang {
                    titel,
                    gesichert: false,
                    stellen: vec![z],
                });
            }
        }
    }
    let sicher: BTreeSet<usize> = f.gesichert.keys().filter_map(|k| netz.raum(k)).collect();
    for (key, label) in &f.gesichert {
        let Some(r) = netz.raum(key) else {
            hinweise.push(format!(
                "Gesicherter Bereich {label}: Der Raum fehlt im Modell."
            ));
            continue;
        };
        let nummer = out.len();
        let stellen: Vec<Ziel> = netz
            .raumtueren(r)
            .filter(|t| !f.gesperrt.contains_key(&t.id))
            .filter(|t| {
                t.raeume
                    .iter()
                    .flatten()
                    .any(|x| *x != r && !sicher.contains(x))
            })
            .filter_map(|t| netz.ziel_an(nummer, t.id))
            .collect();
        let raum = &netz.raeume[r];
        let titel = format!("{} in {}", raum.label, ebenenname(book, raum.ebene));
        if stellen.is_empty() {
            hinweise.push(format!(
                "Gesicherter Bereich {titel}: keine offene Tür zu einem anderen Raum."
            ));
        }
        out.push(Ausgang {
            titel,
            gesichert: true,
            stellen,
        });
    }
    out
}

/// Alle Wege des Projekts suchen und mit den Grenzwerten vergleichen.
pub(crate) fn fluchtstand(doc: &Doc, book: &Book) -> R<Fluchtstand> {
    let f = &book.brandschutz.fluchtwege;
    let grenze = |g: Groesse| gueltig(f.grenzwerte.get(&g), &book.regelwerk, g.titel());
    let vorgaben = |breite| Vorgaben {
        gesperrt: f.gesperrt.keys().copied().collect(),
        breite,
        treppen: true,
        ..Default::default()
    };
    let netz = Netz::neu(doc, book, &vorgaben(None))?;
    let mut hinweise = netz.hinweise.clone();
    for t in f.gesperrt.keys().filter(|t| netz.tuer(**t).is_none()) {
        hinweise.push(format!("Gesperrte Tür #{t} fehlt im Modell."));
    }
    let ausgaenge = ausgaenge(f, &netz, book, &mut hinweise);
    let ziele: Vec<Ziel> = ausgaenge.iter().flat_map(|a| a.stellen.clone()).collect();
    let mut befunde = Vec::new();
    if !ziele.is_empty() {
        let breite = grenze(Groesse::Breite).ok().map(|g| g.wert);
        let breit = match breite {
            Some(b) => Some(Netz::neu(doc, book, &vorgaben(Some(b)))?),
            None => None,
        };
        let suche = Suche {
            frei: (&netz, netz.feld(&ziele, &Ohne::default())),
            breit: breit
                .as_ref()
                .map(|n| (n, n.feld(&ziele, &Ohne::default()))),
            ziele: &ziele,
        };
        for (i, r) in netz.raeume.iter().enumerate() {
            if !r.boden || f.gesichert.contains_key(&r.key) {
                continue;
            }
            befunde.push(suche.raum(i, &grenze));
        }
        // Ein gesicherter Bereich braucht selbst einen Weg ins Freie.
        let freie: Vec<Ziel> = ausgaenge
            .iter()
            .filter(|a| !a.gesichert)
            .flat_map(|a| a.stellen.clone())
            .collect();
        let feld = netz.feld(&freie, &Ohne::default());
        for i in f.gesichert.keys().filter_map(|k| netz.raum(k)) {
            let r = &netz.raeume[i];
            if r.boden && netz.fernpunkt(&feld, i).0.is_none() {
                hinweise.push(format!(
                    "Gesicherter Bereich {} in {}: kein Weg zu einem Ausgang ins Freie.",
                    r.label,
                    ebenenname(book, r.ebene)
                ));
            }
        }
    }
    let rechnung = super::fluchtrechnung::rechnen(&netz, &befunde, book)?;
    Ok(Fluchtstand {
        netz,
        ausgaenge,
        befunde,
        hinweise,
        rechnung,
    })
}

struct Suche<'a> {
    frei: (&'a Netz, Feld),
    breit: Option<(&'a Netz, Feld)>,
    ziele: &'a [Ziel],
}
impl Suche<'_> {
    fn raum<'g>(&self, i: usize, grenze: &impl Fn(Groesse) -> R<&'g Grenzwert>) -> Wegbefund {
        let (frei, freifeld) = &self.frei;
        let r = &frei.raeume[i];
        let (start_frei, abgeschnitten) = frei.fernpunkt(freifeld, i);
        let mut b = Wegbefund {
            key: r.key.clone(),
            label: r.label.clone(),
            ebene: r.ebene,
            mitte: r.mitte,
            start: None,
            erster: None,
            zweiter: None,
            zu_schmal: None,
            abgeschnitten,
            laenge: Urteil::Abweichung("kein Weg zu einem Ausgang".into()),
            zweitlaenge: Urteil::Abweichung("kein Weg zu einem Ausgang".into()),
            breite: Urteil::Offen("kein Weg zu einem Ausgang".into()),
        };
        // Zuerst der Weg mit geforderter Breite, sonst der kürzeste.
        let mut netz = *frei;
        let mut feld = freifeld;
        b.start = start_frei;
        if let Some((n, fd)) = &self.breit {
            if let (Some(s), _) = n.fernpunkt(fd, i) {
                netz = *n;
                feld = fd;
                b.start = Some(s);
            }
        }
        let Some(weg) = b.start.and_then(|s| netz.weg(feld, r.ebene, s.ort)) else {
            return b;
        };
        b.breite = self.breite(&mut b.zu_schmal, netz, &weg, grenze(Groesse::Breite));
        b.laenge = laenge(weg.laenge, grenze(Groesse::Weglaenge));
        b.zweiter = b
            .start
            .and_then(|s| self.zweiter(netz, r.ebene, s.ort, &weg));
        b.zweitlaenge = match (&b.zweiter, grenze(Groesse::Zweitweg)) {
            (None, Ok(_)) => Urteil::Abweichung("kein Weg zu einem anderen Ausgang".into()),
            (None, Err(e)) => Urteil::Offen(format!("kein Weg zu einem anderen Ausgang, {e}")),
            (Some(z), g) => match laenge(z.weg.laenge, g) {
                Urteil::Eingehalten if !z.gemeinsam.is_empty() => Urteil::Offen(format!(
                    "Länge eingehalten, gemeinsame Strecke über {} fachlich bewerten",
                    z.gemeinsam.join(", ")
                )),
                u => u,
            },
        };
        b.erster = Some(weg);
        b
    }

    fn breite(
        &self,
        zu_schmal: &mut Option<Engstelle>,
        netz: &Netz,
        weg: &Weg,
        grenze: R<&Grenzwert>,
    ) -> Urteil {
        let g = match grenze {
            Ok(g) => g,
            Err(e) => return Urteil::Offen(e),
        };
        *zu_schmal = netz.engstellen(weg, g.wert - RUNDUNG).into_iter().next();
        if let Some(e) = zu_schmal {
            return Urteil::Abweichung(format!(
                "{} {} m statt {} m",
                e.name,
                zahl(e.breite, 2),
                zahl(g.wert, 2)
            ));
        }
        let ohne: Vec<String> = weg
            .tueren
            .iter()
            .filter(|t| netz.tuer(**t).is_some_and(|t| t.licht.is_none()))
            .map(|t| format!("Tür #{t}"))
            .collect();
        if ohne.is_empty() {
            Urteil::Eingehalten
        } else {
            Urteil::Offen(format!("lichte Breite fehlt an {}", ohne.join(", ")))
        }
    }

    /// Weg zu einem anderen Ausgang. Zuerst ganz ohne die Türen und Treppen
    /// des ersten Wegs, sonst mit gemeinsamer Strecke.
    fn zweiter(&self, netz: &Netz, ebene: usize, start: Pt, erster: &Weg) -> Option<Zweitweg> {
        let andere: Vec<Ziel> = self
            .ziele
            .iter()
            .filter(|z| z.nummer != erster.ziel)
            .copied()
            .collect();
        if andere.is_empty() {
            return None;
        }
        let ohne = Ohne {
            tueren: erster.tueren.iter().copied().collect(),
            verbindungen: erster.verbindungen().into_iter().collect(),
        };
        let suche = |ohne: &Ohne| netz.weg(&netz.feld(&andere, ohne), ebene, start);
        let weg = suche(&ohne).or_else(|| suche(&Ohne::default()))?;
        let mut gemeinsam: Vec<String> = weg
            .tueren
            .iter()
            .filter(|t| ohne.tueren.contains(t))
            .map(|t| format!("Tür #{t}"))
            .collect();
        for v in weg.verbindungen() {
            if ohne.verbindungen.contains(&v) {
                gemeinsam.push(netz.verbindungen[v].titel.clone());
            }
        }
        Some(Zweitweg { weg, gemeinsam })
    }
}

fn laenge(ist: f64, grenze: R<&Grenzwert>) -> Urteil {
    match grenze {
        Err(e) => Urteil::Offen(e),
        Ok(g) if ist > g.wert + RUNDUNG => Urteil::Abweichung(format!(
            "{} m, höchstens {} m",
            zahl(ist, 2),
            zahl(g.wert, 2)
        )),
        Ok(_) => Urteil::Eingehalten,
    }
}
