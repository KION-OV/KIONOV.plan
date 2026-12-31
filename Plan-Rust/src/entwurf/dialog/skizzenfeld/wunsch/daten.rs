//! KI-Vorschläge füllen ausschließlich die normalen Eingabefelder der
//! Handskizze. Das Sprachmodell liefert weder Achsen noch Projektbefehle.
use super::*;
use crate::ebenen::aufbau::Settings;
use crate::entwurf::skizze::Profil;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raum {
    name: String,
    m2: Option<f64>,
    nr: Option<usize>,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Dach {
    Flach,
    Sattel,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Haus {
    keller: Option<bool>,
    obergeschosse: Option<usize>,
    dach: Option<Dach>,
    neigung_grad: Option<f64>,
    ueberstand_m: Option<f64>,
    hoehe_og_m: Option<f64>,
    hoehe_ug_m: Option<f64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Art {
    Fenster,
    Tuer,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Oeffnung {
    art: Art,
    nummer: Option<usize>,
    breite_m: Option<f64>,
    hoehe_m: Option<f64>,
    bruestung_m: Option<f64>,
    mitte_m: Option<f64>,
    band_wechseln: Option<bool>,
    richtung_wechseln: Option<bool>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raumwahl {
    raum: String,
    moebel: Option<Vec<String>>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Einrichten {
    Alle(bool),
    Wahl(Vec<Raumwahl>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Antwort {
    frage: Option<String>,
    einrichten: Option<Einrichten>,
    raeume: Option<Vec<Raum>>,
    aendern: Option<Vec<Raum>>,
    verbinden: Option<bool>,
    tuerbreite_m: Option<f64>,
    haus: Option<Haus>,
    oeffnung: Option<Oeffnung>,
}

impl Haus {
    fn setzen(self, s: &mut Sketch, p: &Plan) -> R<String> {
        if !s.neues_haus(p) {
            return Err(
                "Geschosse und Dach aus einer Gebäudeskizze auf einem leeren Blatt ableiten."
                    .into(),
            );
        }
        let mut h = s.hausaufbau.unwrap_or(Settings {
            keller: false,
            oben: 0,
            sattel: false,
            ..Default::default()
        });
        if self.keller.is_none()
            && self.obergeschosse.is_none()
            && self.dach.is_none()
            && self.neigung_grad.is_none()
            && self.ueberstand_m.is_none()
            && self.hoehe_ug_m.is_none()
            && self.hoehe_og_m.is_none()
        {
            return Err("Angaben zu Geschossen oder Dach ergänzen.".into());
        }
        h.keller = self.keller.unwrap_or(h.keller);
        h.oben = self.obergeschosse.unwrap_or(h.oben);
        h.sattel = self.dach.map_or(h.sattel, |d| matches!(d, Dach::Sattel));
        if !h.sattel && (self.neigung_grad.is_some() || self.ueberstand_m.is_some()) {
            return Err("Soll das Haus ein Satteldach erhalten? Die Neigung und der Überstand gehören zum Satteldach.".into());
        }
        if !h.keller && self.hoehe_ug_m.is_some() || h.oben == 0 && self.hoehe_og_m.is_some() {
            return Err("Die angegebene Höhe gehört zu keinem der gewählten Geschosse.".into());
        }
        h.pitch = self.neigung_grad.unwrap_or(h.pitch);
        h.edge = self.ueberstand_m.unwrap_or(h.edge);
        h.og = self.hoehe_og_m.unwrap_or(h.og);
        h.ug = self.hoehe_ug_m.unwrap_or(h.ug);
        h.anzahl()?;
        s.hausaufbau = Some(h);
        let mut teile = vec![
            if h.keller {
                format!("Keller mit {} m", h.ug)
            } else {
                "Ohne Keller".to_owned()
            },
            "Erdgeschoss aus der Skizze".to_owned(),
        ];
        if h.oben > 0 {
            teile.push(format!("{} OG mit je {} m", h.oben, h.og));
        }
        teile.push(if h.sattel {
            format!("Satteldach mit {}° und {} m Überstand", h.pitch, h.edge)
        } else {
            "Flachdach".into()
        });
        Ok(teile.join(" · ").replace('.', ","))
    }
}
impl Oeffnung {
    fn setzen(self, s: &mut Sketch) -> R<String> {
        let fenster = matches!(self.art, Art::Fenster);
        let art = if fenster { "Fenster" } else { "Tür" };
        let nummer = if let Some(n) = self.nummer {
            n.checked_sub(1).ok_or("Öffnungsnummer ab 1 angeben.")?
        } else {
            let mut passend = s
                .lines
                .cuts
                .iter()
                .enumerate()
                .filter(|(_, l)| l.3 == fenster);
            let j = passend
                .next()
                .ok_or("Keine passende Öffnung in der Skizze.")?
                .0;
            if passend.next().is_some() {
                return Err(format!(
                    "Welche Öffnung ist gemeint? Nummer aus der Zeichnung für „{art}“ angeben."
                ));
            }
            j
        };
        let &(wand, t, breite, typ) = s.lines.cuts.get(nummer).ok_or("Öffnungsnummer prüfen.")?;
        if typ != fenster {
            return Err("Die Nummer gehört zu einer anderen Öffnungsart.".into());
        }
        if s.locked && wand < s.lines.ring.len() {
            return Err(
                "Diese Fassadenöffnung ist fixiert. Zum Bearbeiten die Fixierung selbst lösen."
                    .into(),
            );
        }
        if fenster && (self.band_wechseln.is_some() || self.richtung_wechseln.is_some())
            || !fenster && self.bruestung_m.is_some()
        {
            return Err("Für Fenster die Brüstung und für Türen die Anschlagseite angeben.".into());
        }
        let e = s
            .lines
            .edges()
            .nth(wand)
            .ok_or("Öffnung einer Wand zuordnen.")?;
        let mass = s.wandmass(e)?;
        let laenge = mass * dist(e[0], e[1]);
        let b = self.breite_m.unwrap_or(breite * mass);
        let pos = self.mitte_m.unwrap_or(t * laenge);
        if !(0.3..=8.).contains(&b)
            || !(0.0..=laenge).contains(&pos)
            || pos.min(laenge - pos) < b * 0.5 - 1e-8
        {
            return Err("Lage und Breite der Öffnung an der gewählten Wand prüfen.".into());
        }
        let mut werte = Vec::new();
        if self.breite_m.is_some() {
            werte.push(format!("Breite {b} m"));
        }
        if self.mitte_m.is_some() {
            werte.push(format!("Mitte {pos} m ab Wandanfang"));
        }
        if self.hoehe_m.is_some()
            || self.bruestung_m.is_some()
            || self.band_wechseln == Some(true)
            || self.richtung_wechseln == Some(true)
        {
            let mut z = s
                .profile
                .get(&nummer)
                .copied()
                .unwrap_or_else(|| Profil::standard(fenster));
            if let Some(h) = self.hoehe_m {
                z.hoehe = h;
                werte.push(format!("Höhe {h} m"));
            }
            if let Some(x) = self.bruestung_m {
                z.bruestung = x;
                werte.push(format!("Brüstung {x} m"));
            }
            if self.band_wechseln == Some(true) {
                z.band_wechseln ^= true;
                werte.push("Band wechseln".into());
            }
            if self.richtung_wechseln == Some(true) {
                z.richtung_wechseln ^= true;
                werte.push("Aufschlag wechseln".into());
            }
            z.pruefen(fenster)?;
            s.profile.insert(nummer, z);
        }
        if werte.is_empty() {
            return Err("Welche Änderung ist an der Öffnung gewünscht?".into());
        }
        s.lines.cuts[nummer] = (
            wand,
            if self.mitte_m.is_some() {
                pos / laenge
            } else {
                t
            },
            if self.breite_m.is_some() {
                b / mass
            } else {
                breite
            },
            typ,
        );
        Ok(format!(
            "{art} · Öffnung {} an Wand {} · {}",
            nummer + 1,
            wand + 1,
            werte.join(" · ")
        )
        .replace('.', ","))
    }
}

fn neu(raeume: Vec<Raum>) -> R<raumliste::Liste> {
    raeume
        .into_iter()
        .map(|r| {
            if r.nr.is_some() {
                return Err("Bei einem neuen Raumprogramm jeden Raum einzeln nennen.".into());
            }
            Ok((
                raumliste::nutzung(&r.name)?.to_owned(),
                raumliste::ziel(r.m2)?,
            ))
        })
        .collect()
}
/// Änderungen beziehen sich auf die angezeigte Liste oder die bereits
/// gesetzten Raumstempel. Gleichartige Räume werden nie zufällig gewählt.
fn anpassen(s: &Sketch, e: &raumplan::Eingabe, patch: Vec<Raum>) -> R<raumliste::Liste> {
    if patch.is_empty() || patch.len() > 8 {
        return Err("Mindestens einen Raum und seine gewünschte Fläche nennen.".into());
    }
    let mut l = if !s.labels.is_empty() {
        s.labels
            .iter()
            .enumerate()
            .map(|(i, (_, name))| (name.clone(), s.soll.get(i).copied().filter(|v| *v > 0.)))
            .collect()
    } else if !s.room && !e.auftrag.trim().is_empty() {
        raumliste::lesen(&e.auftrag)?
    } else {
        return Err("Welche Räume sind vorgesehen? Zuerst eine vollständige Raumliste oder einen Raumnamen angeben.".into());
    };
    let mut verwendet = std::collections::BTreeSet::new();
    for r in patch {
        let name = raumliste::nutzung(&r.name)?;
        let treffer = l
            .iter()
            .enumerate()
            .filter(|(_, (n, _))| {
                n.eq_ignore_ascii_case(name)
                    || n.strip_prefix(name)
                        .and_then(|a| a.strip_prefix(' '))
                        .is_some_and(|a| a.parse::<usize>().is_ok())
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let j = match (r.nr, treffer.as_slice()) {
            (_, []) => {
                return Err(format!(
                    "„{name}“ fehlt in der Raumliste. Welche Räume sollen enthalten sein?"
                ))
            }
            (None, [i]) => *i,
            (None, _) => {
                return Err(format!(
                    "Welcher Raum ist gemeint? „{name}“ mit seiner Nummer nennen."
                ))
            }
            (Some(n), _) => *n
                .checked_sub(1)
                .and_then(|n| treffer.get(n))
                .ok_or("Raumnummer prüfen.")?,
        };
        if !verwendet.insert(j) {
            return Err("Je Raum nur eine Sollfläche angeben.".into());
        }
        l[j].1 = Some(raumliste::ziel(r.m2)?.ok_or("Gewünschte Fläche ergänzen.")?);
    }
    Ok(l)
}

pub(super) enum Ergebnis {
    Frage(String),
    Eingabe(Box<Vorgabe>),
}
pub(super) struct Vorgabe {
    pub(super) s: Sketch,
    pub(super) e: raumplan::Eingabe,
    pub(super) details: Vec<String>,
    pub(super) aufteilen: bool,
}
impl Vorgabe {
    pub(super) fn lesen(
        text: &str,
        s: &Sketch,
        e: &raumplan::Eingabe,
        p: &Plan,
        plot: Option<&Plot>,
    ) -> R<Ergebnis> {
        if text.len() > 8000 {
            return Err("Antwort zu umfangreich.".into());
        }
        let a:Antwort=serde_json::from_str(text).map_err(|_|"Der Auftrag konnte nicht eindeutig gelesen werden. Angaben präzisieren oder selbst eintragen.")?;
        let liste = a.raeume.is_some() || a.aendern.is_some();
        let tuer = a.verbinden.is_some() || a.tuerbreite_m.is_some();
        if let Some(frage) = a.frage {
            if liste
                || tuer
                || a.haus.is_some()
                || a.oeffnung.is_some()
                || a.einrichten.is_some()
                || frage.trim().is_empty()
                || frage.chars().count() > 220
                || frage.chars().any(char::is_control)
            {
                return Err("Rückfrage und Entwurfsangaben getrennt halten.".into());
            }
            return Ok(Ergebnis::Frage(frage));
        }
        let mut v = Self {
            s: s.clone(),
            e: e.clone(),
            details: vec![],
            aufteilen: false,
        };
        v.e.ersetzen = false;
        if let Some(o) = a.oeffnung {
            if liste || tuer || a.haus.is_some() || a.einrichten.is_some() {
                return Err("Änderung einer Öffnung als eigenen Schritt angeben.".into());
            }
            v.details.push(o.setzen(&mut v.s)?);
        }
        if let Some(h) = a.haus {
            v.details.push(h.setzen(&mut v.s, p)?);
        }
        if liste || tuer {
            if a.verbinden == Some(false) && a.tuerbreite_m.is_some() {
                return Err("Sollen Innentüren angelegt werden?".into());
            }
            let l = match (a.raeume, a.aendern) {
                (Some(_), Some(_)) => {
                    return Err(
                        "Neue Raumliste oder Änderungen an der vorhandenen Liste wählen.".into(),
                    )
                }
                (Some(l), None) => {
                    let mut l = neu(l)?;
                    if !s.room {
                        raumliste::benennen(&mut l)?;
                    }
                    l
                }
                (None, Some(l)) => anpassen(s, e, l)?,
                (None, None) => raumliste::lesen(&e.auftrag)?,
            };
            if s.room {
                let [(name, ziel)] = l.as_slice() else {
                    return Err("Für einen Einzelraum nur eine Nutzung angeben.".into());
                };
                if tuer {
                    return Err("Innentüren einer Aufteilung gehören zur Gebäudeskizze.".into());
                }
                let ziel = ziel.or_else(|| s.soll.first().copied().filter(|x| *x > 0.));
                v.s.einzelraum_beschriften(name, ziel)?;
                v.details.push(format!(
                    "Einzelraum · {name}{}",
                    ziel.map_or(String::new(), |x| format!(" · Ziel {x} m²")
                        .replace('.', ","))
                ));
            } else {
                if !s.locked {
                    return Err(
                        "Zuerst die gewünschte Außenkontur und ihre Öffnungen fixieren.".into(),
                    );
                }
                v.e.auftrag = raumliste::kurz(&l);
                if raumliste::lesen(&v.e.auftrag)? != l {
                    return Err("Die vorhandenen Raumnamen sind nicht eindeutig. Betroffene Räume einzeln prüfen.".into());
                }
                v.e.form = raumplan::Form::Frei;
                v.aufteilen = true;
                if let Some(b) = a.tuerbreite_m {
                    if !(0.3..=8.).contains(&b) {
                        return Err("Innentürbreite in Metern prüfen.".into());
                    }
                    v.e.innentuer = Some(b);
                } else if let Some(mit) = a.verbinden {
                    v.e.innentuer = mit.then_some(e.innentuer.unwrap_or(0.9));
                }
                v.details.push(v.e.auftrag.clone());
                v.details.push(match v.e.innentuer {
                    Some(b) => {
                        format!("Frei anordnen · Innentüren mit {b} m Breite").replace('.', ",")
                    }
                    None => "Frei anordnen · ohne neue Innentüren".into(),
                });
            }
        }
        if let Some(einrichten) = a.einrichten {
            let namen = if v.aufteilen {
                raumliste::lesen(&v.e.auftrag)?
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>()
            } else {
                v.s.labels
                    .iter()
                    .map(|(_, n)| n.clone())
                    .collect::<Vec<_>>()
            };
            use moebelauswahl::Auswahl;
            v.e.moebel=match einrichten{
                Einrichten::Alle(false)=>Auswahl::Ohne,
                _ if namen.is_empty()=>return Err("Welche Räume sollen eingerichtet werden? Erst die Nutzung der Räume bestimmen.".into()),
                Einrichten::Alle(true)=>Auswahl::Alle,
                Einrichten::Wahl(raumwahl)=>{
                    let mut angaben=Vec::new();
                    for raum in raumwahl{
                        let name=if namen.iter().any(|n|n.to_lowercase()==raum.raum.to_lowercase()){
                            raum.raum
                        }else{
                            raumliste::nutzung(&raum.raum)?.to_string()
                        };
                        if raum.moebel.as_ref().is_some_and(|l|l.is_empty()){
                            return Err("Konkrete Möbel angeben oder nach Raumnutzung einrichten.".into());
                        }
                        angaben.push((name,raum.moebel.unwrap_or_default()));
                    }
                    Auswahl::gezielt(&namen,angaben)?
                }
            };
            v.details.push(v.e.moebel.text());
        }
        if v.details.is_empty() {
            return Err("Welche Räume, Flächen, Öffnungen oder Geschosse sollen entstehen?".into());
        }
        if v.s != *s && v.s.hausaufbau.is_none() {
            v.s.prepare(p, None, plot)?;
        }
        Ok(Ergebnis::Eingabe(Box::new(v)))
    }
}
