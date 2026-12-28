//! BIM-23 · Übergabe des Gründachs an die Dachentwässerung und Rückhaltung.
//!
//! Der Anteil einer Dachfläche an einem Ablauf teilt sich in begrünte Felder,
//! Kiesstreifen und übrige Dachfläche. Jeder Teil geht mit seinem eigenen
//! belegten Beiwert in denselben Rechenschritt ein. Hier entstehen nur
//! Eingaben, gerechnet wird im Rechenstand.
//!
//! | Eingabe | Inhalt |
//! |---|---|
//! | `gruen/{dach}/{fläche}/{ablauf}/{feld}` | begrünte Grundfläche in m² |
//! | `kies/{dach}/{fläche}/{ablauf}` | Kiesstreifen in m² |
//! | `gruenwert/{dach}/{feld}`, `kieswert/{dach}` | Abflussbeiwerte |
//! | `rueck/gruendach/{dach}/{feld}` | Speicher eines Retentionsdachs in m³ |
use super::flaechen::Teilflaeche;
use super::netz::{Anteil, Netz};
use super::*;
use crate::baukoerper::dach::daecher;
use crate::detail::Book;
use crate::gruendach::{aufteilen, finden, Art as Begruenung, Aufteilung, Bereich, Gruendach, SPEICHER, SPEICHERWAHL};
use crate::rechnung::{pruefsumme, Art, Eingabe, Rechenmodell, Werte};
use crate::trinkwasser::block::{Meldung, Stufe};
use crate::trinkwasser::Angabe;

/// Kleinere Flächen in m² sind Rechenreste der Zerlegung.
const REST: f64 = 1e-5;

/// Begrünte Dächer mit ihrer Flächenteilung.
pub(super) struct Daecher<'a>(BTreeMap<&'a str, (&'a Gruendach, Aufteilung)>);

impl<'a> Daecher<'a> {
    pub fn neu(b: &'a Book) -> R<Self> {
        let mut out = BTreeMap::new();
        for d in daecher(b) {
            if let Some(g) = finden(b, &d.id).filter(|g| !g.felder.is_empty()) {
                out.insert(d.id.as_str(), (g, aufteilen(b, d, g)?));
            }
        }
        Ok(Self(out))
    }
    /// Begrünte Fläche und Kies eines Anteils in m².
    fn teile(&self, t: &Teilflaeche, x: &Anteil) -> Vec<(Bereich, f64)> {
        let Some((_, a)) = self.0.get(t.dach.as_str()) else {
            return Vec::new();
        };
        let mut v = a.anteil((t.traufe.teil, t.traufe.kante), &x.stuecke);
        v.retain(|(b, f)| *f > REST && matches!(b, Bereich::Feld(_) | Bereich::Kies));
        v
    }
    /// Eingaben zu einem Anteil. `rest` ist sein Schlüssel ohne `flaeche/`.
    pub fn eingaben(&self, r: &mut Rechenmodell, rest: &str, t: &Teilflaeche, x: &Anteil) -> Vec<String> {
        let mut ein = Vec::new();
        for (bereich, flaeche) in self.teile(t, x) {
            let g = self.0[t.dach.as_str()].0;
            let (key, wertkey, name, angabe) = match bereich {
                Bereich::Feld(i) => {
                    let f = &g.felder[i];
                    (
                        format!("gruen/{rest}/{}", f.id),
                        format!("gruenwert/{}/{}", t.dach, f.id),
                        f.name.as_str(),
                        f.angaben.angaben.get("beiwert"),
                    )
                }
                _ => (
                    format!("kies/{rest}"),
                    format!("kieswert/{}", t.dach),
                    "Kiesstreifen",
                    g.angaben.angaben.get("kies_beiwert"),
                ),
            };
            let stand = pruefsumme(&flaeche);
            let objekt = format!("{} · {name}", t.name());
            r.eingabe(key.clone(), Eingabe::neu(Art::Geometrie, flaeche, "m²", &objekt, &stand[..16]));
            ein.push(key);
            if let Some(a) = angabe {
                let objekt = format!("{name} · Abflussbeiwert");
                r.eingabe(wertkey.clone(), Eingabe::neu(Art::Kennwert, a.wert, "1", &objekt, &a.quelle.kurz()));
                ein.push(wertkey);
            }
        }
        ein.sort();
        ein.dedup();
        ein
    }
}

/// Abflusswirksamer Teil von Begrünung und Kies eines Anteils und die Fläche,
/// für die der Beiwert des Dachs gilt.
pub(super) fn wirksam(w: &Werte, rest: &str, gesamt: f64) -> R<(f64, f64)> {
    let dach = rest.split('/').next().unwrap_or_default();
    let (gruen, kies) = (format!("gruen/{rest}/"), format!("kies/{rest}"));
    let (mut summe, mut belegt) = (0., 0.);
    for k in w.schluessel() {
        let (wert, was) = if let Some(feld) = k.strip_prefix(&gruen) {
            (format!("gruenwert/{dach}/{feld}"), "der Begrünung")
        } else if *k == kies {
            (format!("kieswert/{dach}"), "des Kiesstreifens")
        } else {
            continue;
        };
        let c = w.optional(&wert, "1")?;
        let c = c.ok_or_else(|| format!("Der Abflussbeiwert {was} fehlt. Wert mit Quelle beim Gründach eintragen."))?;
        let a = w.get(k, "m²")?;
        summe += a * c;
        belegt += a;
    }
    let frei = gesamt - belegt;
    Ok((summe, if belegt > 0. && frei.abs() <= 10. * REST { 0. } else { frei }))
}

/// Braucht das Dach einen eigenen Beiwert? Nein, wenn Begrünung und Kies es
/// ganz bedecken.
pub(crate) fn dachbeiwert_noetig(b: &Book, dach: &str) -> bool {
    let d = daecher(b).iter().find(|d| d.id == dach);
    let (Some(d), Some(g)) = (d, finden(b, dach)) else {
        return true;
    };
    aufteilen(b, d, g).map_or(true, |a| {
        let uebrig = [Bereich::Rest, Bereich::Durchdringung, Bereich::Gaube, Bereich::Weg];
        g.felder.is_empty() || uebrig.map(|b| a.grund(b)).iter().sum::<f64>() > 10. * REST
    })
}

/// Rückhaltung eines Retentionsdachs, die ein Fallrohr erreicht.
pub(super) struct Speicher {
    pub key: String,
    pub name: String,
    pub volumen: f64,
    pub angabe: Angabe,
}
/// Speicher aller Retentionsflächen, deren Wasser über diese Fallrohre läuft,
/// auch über höhere Dächer. Was nicht als Speicher zählt, steht mit seinem
/// Grund im zweiten Teil.
pub(super) fn speicher(b: &Book, n: &Netz, rohre: &BTreeSet<String>) -> R<(Vec<Speicher>, Vec<Meldung>)> {
    let e = &b.regenwasser;
    let mut offen: Vec<usize> = (0..e.fallrohre.len()).filter(|&i| rohre.contains(&e.fallrohre[i].id)).collect();
    let (mut da, mut ablaeufe) = (BTreeSet::new(), BTreeSet::new());
    while let Some(i) = offen.pop() {
        if !da.insert(i) {
            continue;
        }
        for &a in n.fallrohre.get(i).into_iter().flatten() {
            ablaeufe.insert(a);
            offen.extend(n.weiter.iter().filter(|w| w.ablauf == a).map(|w| w.fallrohr));
        }
    }
    let gruen = Daecher::neu(b)?;
    let mut flaechen: BTreeMap<(String, usize), f64> = BTreeMap::new();
    for x in n.anteile.iter().filter(|x| ablaeufe.contains(&x.ablauf)) {
        let t = &n.teilflaechen[x.flaeche];
        for (bereich, a) in gruen.teile(t, x) {
            if let Bereich::Feld(i) = bereich {
                *flaechen.entry((t.dach.clone(), i)).or_default() += a;
            }
        }
    }
    let (mut out, mut sonst) = (Vec::new(), Vec::new());
    for ((dach, i), flaeche) in flaechen {
        let f = &gruen.0[dach.as_str()].0.felder[i];
        if f.art != Begruenung::Retention {
            continue;
        }
        // Ob der Beiwert die Rückhaltung schon enthält, ist eine Angabe am
        // Gründach. Ohne sie könnte dieselbe Wirkung doppelt zählen.
        match f.angaben.text(SPEICHERWAHL.0) {
            Some(t) if t == SPEICHER[0].0 => {}
            Some(_) => {
                let text = format!("{} · Der Abflussbeiwert enthält die Rückhaltung des Dachs schon. Sie zählt nicht noch einmal als Speicher.", f.name);
                sonst.push(Meldung::neu(Stufe::Hinweis, None, text));
                continue;
            }
            None => {
                let text = format!("{} · Beim Gründach fehlt, ob der Abflussbeiwert die Rückhaltung schon enthält. Sie zählt noch nicht als Speicher.", f.name);
                sonst.push(Meldung::neu(Stufe::Offen, None, text));
                continue;
            }
        }
        match f.angaben.angaben.get("rueckhaltung") {
            // 1 l/m² sind 0,001 m³ je m² Grundfläche.
            Some(a) => out.push(Speicher {
                key: format!("rueck/gruendach/{dach}/{}", f.id),
                name: f.name.clone(),
                volumen: a.wert * flaeche / 1000.,
                angabe: a.clone(),
            }),
            None => {
                let text = format!("{} · Die Rückhaltung des Retentionsdachs fehlt und zählt nicht als Speicher.", f.name);
                sonst.push(Meldung::neu(Stufe::Offen, None, text));
            }
        }
    }
    Ok((out, sonst))
}
