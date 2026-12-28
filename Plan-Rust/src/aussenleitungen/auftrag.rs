//! Gemeinsame Fachoperation. Formular, Ortungsliste und KI-Agent senden
//! denselben [`Vorgang`]. Jeder ist ein Schritt im Verlauf.
use super::*;
use crate::app::Plan;
use crate::gelaende::erdarbeit::hanghaus::formen::koordination::Oberflaeche;
use crate::kern::Doc;

/// Bis zu diesem Abstand gilt eine Ortung für den vorhandenen Punkt.
const NAH: f64 = 0.25;
/// Weiter daneben gehört die Ortung vermutlich zu einer anderen Leitung.
const WEIT: f64 = 5.;

/// Was die Ortung gemessen hat, in Metern.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Messung {
    /// Vom Bestandsgelände bis zum Scheitel.
    Ueberdeckung(f64),
    /// Absolute Höhe außen oben.
    Scheitel(f64),
    /// Absolute Höhe innen unten.
    Sohle(f64),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Neue Leitung oder neue Angaben für die vorhandene.
    LeitungSetzen {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        teil: Option<Teil>,
        angabe: Leitung,
    },
    SchachtSetzen {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        teil: Option<Teil>,
        angabe: Schacht,
    },
    Entfernen { teil: Teil },
    /// Hält fest, dass an dieser Stelle geortet werden soll.
    OrtungAnfordern { teil: Teil, ort: Pt, grund: String, datum: String },
    /// Übernimmt eine Messung als bestätigten Punkt der Leitung.
    OrtungEintragen {
        teil: Teil,
        ort: Pt,
        messung: Messung,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        genauigkeit: Option<f64>,
        quelle: Quelle,
    },
    /// Streicht eine Anforderung ohne Messung.
    OrtungStreichen { nummer: u32 },
}

/// Geprüfte, noch nicht übernommene Änderung.
#[derive(Clone, Debug)]
pub(crate) struct Neu {
    pub leitungen: Aussenleitungen,
    pub text: String,
    pub teil: Option<Teil>,
}

fn leitung(t: Teil) -> R<u32> {
    match t {
        Teil::Leitung(i) => Ok(i),
        _ => Err(format!("{} ist keine Leitung.", t.kennung())),
    }
}
fn schacht(t: Teil) -> R<u32> {
    match t {
        Teil::Schacht(i) => Ok(i),
        _ => Err(format!("{} ist kein Schacht.", t.kennung())),
    }
}
fn fehlt(t: Teil) -> String {
    format!("{} gibt es nicht.", t.kennung())
}
fn neue(vergeben: &mut u32) -> u32 {
    *vergeben += 1;
    *vergeben
}
fn getrimmt(texte: [&mut String; 3]) {
    for t in texte {
        *t = t.trim().into();
    }
}

impl Vorgang {
    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, d: &Doc, b: &Book) -> R<Neu> {
        self.rechnen(d, b).map_err(|e| format!("{}. Keine Änderung.", e.trim_end_matches('.')))
    }

    fn rechnen(&self, d: &Doc, b: &Book) -> R<Neu> {
        let mut neu = b.aussenleitungen.clone();
        let (text, teil) = match self {
            Self::LeitungSetzen { teil, angabe } => {
                let id = teil.map(leitung).transpose()?;
                let mut a = angabe.clone();
                getrimmt([&mut a.name, &mut a.betreiber, &mut a.baustoff]);
                a.trasse = a.trasse.trim().into();
                let alt = match id {
                    Some(i) => Some(neu.leitungen.get(&i).ok_or_else(|| fehlt(Teil::Leitung(i)))?),
                    None => None,
                };
                if alt == Some(&a) {
                    return Err("Die Angaben zur Leitung sind unverändert".into());
                }
                let haus = crate::netze::uebergabe::uebergaben(d, b);
                let da = |k: &str| haus.iter().any(|u| u.kennung == k);
                for (i, p) in a.punkte.iter().enumerate() {
                    if let Some(Anschluss::Haus(k)) = &p.an {
                        // Ein verlorener Anschluss darf stehen bleiben, ein
                        // neuer muss passen.
                        let vorher = alt.is_some_and(|l| l.punkte.iter().any(|q| q.an == p.an));
                        if !da(k) && !vorher {
                            return Err(format!("Punkt {} · Der Übergabepunkt „{k}“ fehlt im Haus", i + 1));
                        }
                    }
                }
                let neuer = id.is_none();
                let id = id.unwrap_or_else(|| neue(&mut neu.vergeben[0]));
                neu.leitungen.insert(id, a);
                (format!("Leitung {} {}", neu.titel(Teil::Leitung(id)), wort(neuer)), Some(Teil::Leitung(id)))
            }
            Self::SchachtSetzen { teil, angabe } => {
                let id = teil.map(schacht).transpose()?;
                let mut a = angabe.clone();
                getrimmt([&mut a.name, &mut a.betreiber, &mut a.baustoff]);
                match id.map(|i| neu.schaechte.get(&i).ok_or_else(|| fehlt(Teil::Schacht(i)))).transpose()? {
                    Some(alt) if *alt == a => return Err("Die Angaben zum Schacht sind unverändert".into()),
                    _ => {}
                }
                let neuer = id.is_none();
                let id = id.unwrap_or_else(|| neue(&mut neu.vergeben[1]));
                neu.schaechte.insert(id, a);
                (format!("Schacht {} {}", neu.titel(Teil::Schacht(id)), wort(neuer)), Some(Teil::Schacht(id)))
            }
            Self::Entfernen { teil } => {
                let titel = neu.titel(*teil);
                match teil {
                    Teil::Leitung(i) => {
                        neu.leitungen.remove(i).ok_or_else(|| fehlt(*teil))?;
                        neu.ortungen.retain(|_, o| o.leitung != *i);
                        (format!("Leitung {titel} entfernt"), None)
                    }
                    Teil::Schacht(i) => {
                        let s = neu.schaechte.remove(i).ok_or_else(|| fehlt(*teil))?;
                        // Angeschlossene Leitungen enden frei an derselben Stelle.
                        let mut n = 0;
                        for p in neu.leitungen.values_mut().flat_map(|l| &mut l.punkte) {
                            if p.an == Some(Anschluss::Schacht(*i)) {
                                (p.an, p.ort, p.lage) = (None, s.ort, Some(s.lage.clone()));
                                n += 1;
                            }
                        }
                        let frei = match n {
                            0 => String::new(),
                            1 => ", 1 Leitungsende liegt jetzt frei".into(),
                            n => format!(", {n} Leitungspunkte liegen jetzt frei"),
                        };
                        (format!("Schacht {titel} entfernt{frei}"), None)
                    }
                }
            }
            Self::OrtungAnfordern { teil, ort, grund, datum } => {
                let id = leitung(*teil)?;
                let l = neu.leitungen.get(&id).ok_or_else(|| fehlt(*teil))?;
                if !l.vorhanden() {
                    return Err(format!("{} ist geplant. Geortet werden nur vorhandene Leitungen", teil.kennung()));
                }
                ort_ok(*ort, "Ortung")?;
                if grund.trim().is_empty() {
                    return Err("Den Grund der Ortung angeben".into());
                }
                if neu.ortungen.values().any(|o| o.leitung == id && o.ort.dist(*ort) < NAH) {
                    return Err("An dieser Stelle ist schon eine Ortung angefordert".into());
                }
                let nr = neue(&mut neu.vergeben[2]);
                neu.ortungen.insert(nr, Ortung { leitung: id, ort: *ort, grund: grund.trim().into(), angefordert: datum.trim().into() });
                (format!("Ortung {nr} für {} bei {} | {} angefordert", teil.kennung(), zahl(ort.x, 2), zahl(ort.y, 2)), Some(*teil))
            }
            Self::OrtungEintragen { teil, ort, messung, genauigkeit, quelle } => {
                let id = leitung(*teil)?;
                let text = eintragen(&mut neu, d, b, id, *ort, *messung, *genauigkeit, quelle)?;
                (text, Some(*teil))
            }
            Self::OrtungStreichen { nummer } => {
                let o = neu.ortungen.remove(nummer).ok_or_else(|| format!("Ortung {nummer} gibt es nicht"))?;
                (format!("Ortung {nummer} gestrichen"), Some(Teil::Leitung(o.leitung)))
            }
        };
        neu.pruefe()?;
        let mut probe = b.clone();
        probe.aussenleitungen = neu;
        // Punkte am Schacht oder am Haus merken sich ihre aktuelle Lage.
        for l in laeufe(d, &probe) {
            for (i, w) in l.stellen.windows(2).enumerate() {
                if w[0].ort.dist(w[1].ort) < 0.01 && teil == Some(Teil::Leitung(l.id)) {
                    return Err(format!("Punkt {} und {} liegen aufeinander", i + 1, i + 2));
                }
            }
            if let Some(x) = probe.aussenleitungen.leitungen.get_mut(&l.id) {
                for (p, s) in x.punkte.iter_mut().zip(&l.stellen) {
                    p.ort = s.ort;
                }
            }
        }
        Ok(Neu { leitungen: probe.aussenleitungen, text, teil })
    }

    /// Übernimmt den Vorgang als einen zurücknehmbaren Schritt.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        if p.proposal.is_some() || p.job.is_some() {
            return Err("Laufende Änderung zuerst abschließen.".into());
        }
        let neu = self.anwenden(&p.doc, &p.book)?;
        let mut book = p.book.clone();
        book.aussenleitungen = neu.leitungen;
        p.try_commit_all(p.doc.clone(), book, false)?;
        p.note(format!("{}. Strg+Z nimmt es zurück.", neu.text), false);
        Ok(neu.text)
    }
}
fn wort(neu: bool) -> &'static str {
    if neu { "angelegt" } else { "geändert" }
}

/// Setzt die gemessene Stelle als Punkt der Leitung. Weicht die Lage ab, folgt
/// die Leitung der Messung.
#[allow(clippy::too_many_arguments)]
fn eintragen(
    neu: &mut Aussenleitungen,
    d: &Doc,
    b: &Book,
    id: u32,
    ort: Pt,
    messung: Messung,
    genauigkeit: Option<f64>,
    quelle: &Quelle,
) -> R<String> {
    let teil = Teil::Leitung(id);
    let kennung = teil.kennung();
    ort_ok(ort, "Ortung")?;
    if !neu.leitungen.get(&id).ok_or_else(|| fehlt(teil))?.vorhanden() {
        return Err(format!("{kennung} ist geplant. Geortet werden nur vorhandene Leitungen"));
    }
    let lauf = laeufe(d, b).into_iter().find(|l| l.id == id).ok_or_else(|| fehlt(teil))?;
    let (s, daneben) = lauf.naechste(ort);
    if daneben > WEIT {
        return Err(format!(
            "Die Ortung liegt {} m neben {kennung}. Gehört sie zu einer anderen Leitung, dort eintragen",
            zahl(daneben, 2)
        ));
    }
    let (z, bezug) = match messung {
        Messung::Scheitel(z) => (z, Bezug::Scheitel),
        Messung::Sohle(z) => (z, Bezug::Sohle),
        Messung::Ueberdeckung(u) => {
            if !(0. ..=50.).contains(&u) {
                return Err("Die gemessene Überdeckung zwischen 0 und 50 m angeben".into());
            }
            let k = b.site.koordination()?;
            let boden = k
                .hoehe(Oberflaeche::Bestand, ort)
                .ok_or("Dort ist kein Gelände aufgenommen. Statt der Überdeckung die absolute Höhe eintragen")?;
            (boden - u, Bezug::Scheitel)
        }
    };
    let beleg = Beleg { herkunft: Herkunft::Gemessen, genauigkeit, quelle: quelle.clone() };
    let hoehe = Some(Kote { z, bezug, beleg: beleg.clone() });
    let l = neu.leitungen.get_mut(&id).ok_or_else(|| fehlt(teil))?;
    let vorhanden = lauf.stellen.iter().position(|p| (p.station - s).abs() <= NAH);
    match vorhanden {
        Some(i) if l.punkte[i].an.is_some() => {
            if daneben > NAH {
                return Err("Dieser Punkt gehört zu einem Schacht oder zum Haus. Dessen Lage dort ändern".into());
            }
            l.punkte[i].hoehe = hoehe;
        }
        Some(i) => l.punkte[i] = Punkt { ort, hoehe, an: None, lage: Some(beleg) },
        None => {
            let i = lauf.stellen.iter().position(|p| p.station > s).unwrap_or(lauf.stellen.len() - 1);
            l.punkte.insert(i, Punkt { ort, hoehe, an: None, lage: Some(beleg) });
        }
    }
    neu.ortungen.retain(|_, o| o.leitung != id || (lauf.naechste(o.ort).0 - s).abs() > 1.);
    let was = ["Sohle", "Achse", "Scheitel"][bezug as usize];
    let versatz = if daneben > 0.01 { format!(", Lage um {} m berichtigt", zahl(daneben, 2)) } else { String::new() };
    Ok(format!("Ortung an {kennung} eingetragen · {was} auf {} m{versatz}", zahl(z, 2)))
}
