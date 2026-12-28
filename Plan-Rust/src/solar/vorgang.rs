//! Gemeinsame Fachoperation für die Solaranlage. Bedienung und KI-Agent
//! übergeben denselben Vorgang, auch als JSON mit `"vorgang"`. Die Prüfung
//! liefert eine Vorschau. Übernommen wird sie als ein Schritt der
//! Projektgeschichte, Strg+Z nimmt ihn zurück.
use super::belegung::{auswerten, verlegen, Auswertung};
use super::*;
use crate::app::Plan;
use crate::detail::Book;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Neues Modul oder Ersatz des Moduls mit derselben Kennung.
    Modul { modul: Modul },
    ModulEntfernen { id: String },
    /// Neues Feld oder neue Angaben für das Feld mit derselben Kennung. Neu
    /// verlegt wird, wenn sich etwas an Lage, Maß oder Abstand ändert.
    Feld { id: String, name: String, angabe: Angabe },
    FeldEntfernen { id: String },
    /// Verlegt das Feld am aktuellen Dach neu.
    Belegen { id: String },
    /// Lässt einzelne Module weg.
    Weglassen { id: String, plaetze: Vec<[u32; 2]> },
    /// Entfernt nur die Module, die am aktuellen Dach nicht mehr passen.
    Bereinigen { id: String },
    /// Neuer Wechselrichter oder Ersatz mit derselben Kennung.
    Wechselrichter { wechselrichter: Wechselrichter },
    WechselrichterEntfernen { id: String },
    /// Neuer Strang oder Ersatz mit derselben Kennung.
    Strang { strang: Strang },
    StrangEntfernen { id: String },
    /// Zelltemperaturen für die Strangauslegung.
    Temperatur { temperatur: Temperatur },
}

/// Nur Angaben, die die Lage der Module bestimmen.
fn lagebestimmend(a: &Angabe) -> Angabe {
    let mut a = a.clone();
    a.unterbau = None;
    a.abstand.beleg = Beleg::default();
    a.brandschutz = a.brandschutz.filter(|b| b.abstand > 0.).map(|mut b| {
        b.beleg = Beleg::default();
        b.kanten.sort();
        b
    });
    a
}
fn stueck(n: usize) -> String {
    if n == 1 {
        "1 Modul".into()
    } else {
        format!("{n} Module")
    }
}
/// „mit 1 Modul“, „mit 12 Modulen“.
fn mit_modulen(n: usize) -> String {
    if n == 1 {
        "mit 1 Modul".into()
    } else {
        format!("mit {n} Modulen")
    }
}

impl Vorgang {
    pub fn aus_json(text: &str) -> R<Self> {
        serde_json::from_str(text).map_err(|e| format!("Solarvorgang unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, alt: &Book) -> R<(Book, String)> {
        let mut book = alt.clone();
        let s = &mut book.solar;
        let finden = |id: &str| -> R<usize> {
            let i = alt.solar.felder.iter().position(|f| f.id == *id);
            i.ok_or_else(|| "Das Modulfeld fehlt.".into())
        };
        let text = match self {
            Self::Modul { modul } => {
                modul.pruefe()?;
                match s.module.iter_mut().find(|m| m.id == modul.id) {
                    Some(m) => *m = modul.clone(),
                    None => s.module.push(modul.clone()),
                }
                format!("{} eingetragen", modul.name)
            }
            Self::ModulEntfernen { id } => {
                let i = s.module.iter().position(|m| m.id == *id).ok_or("Das Modul fehlt.")?;
                if let Some(f) = s.felder.iter().find(|f| f.angabe.modul == *id) {
                    return Err(format!("{} verwendet dieses Modul. Zuerst das Feld ändern oder entfernen.", f.name));
                }
                format!("{} entfernt", s.module.remove(i).name)
            }
            Self::Feld { id, name, angabe } => {
                angabe.pruefe(name.trim())?;
                let da = s.felder.iter().position(|f| f.id == *id);
                let bleibt = da.filter(|i| lagebestimmend(&s.felder[*i].angabe) == lagebestimmend(angabe));
                let (ursprung, plaetze) = match bleibt {
                    Some(i) => (s.felder[i].ursprung, s.felder[i].plaetze.clone()),
                    None => verlegen(alt, id, angabe)?,
                };
                let text = match bleibt {
                    Some(_) => format!("{name} geändert, Belegung unverändert"),
                    None => format!("{name} {} belegt", mit_modulen(plaetze.len())),
                };
                let neu = Feld { id: id.clone(), name: name.clone(), angabe: angabe.clone(), ursprung, plaetze };
                match da {
                    Some(i) => s.felder[i] = neu,
                    None => s.felder.push(neu),
                }
                text
            }
            Self::Wechselrichter { wechselrichter: w } => {
                w.pruefe()?;
                match s.wechselrichter.iter_mut().find(|x| x.id == w.id) {
                    Some(x) => *x = w.clone(),
                    None => s.wechselrichter.push(w.clone()),
                }
                format!("{} eingetragen", w.name)
            }
            Self::WechselrichterEntfernen { id } => {
                let i = s.wechselrichter.iter().position(|w| w.id == *id).ok_or("Der Wechselrichter fehlt.")?;
                if let Some(x) = s.straenge.iter().find(|x| x.wechselrichter == *id) {
                    return Err(format!("{} hängt an diesem Wechselrichter. Zuerst den Strang ändern oder entfernen.", x.name));
                }
                format!("{} entfernt", s.wechselrichter.remove(i).name)
            }
            Self::Strang { strang: x } => {
                match s.straenge.iter_mut().find(|y| y.id == x.id) {
                    Some(y) => *y = x.clone(),
                    None => s.straenge.push(x.clone()),
                }
                format!("{} mit {} in Reihe, {} parallel", x.name, stueck(x.module as usize), x.parallel)
            }
            Self::StrangEntfernen { id } => {
                let i = s.straenge.iter().position(|x| x.id == *id).ok_or("Der Strang fehlt.")?;
                format!("{} entfernt", s.straenge.remove(i).name)
            }
            Self::Temperatur { temperatur } => {
                s.temperatur = Some(temperatur.clone());
                format!("Zelltemperaturen {} bis {} °C eingetragen", komma(temperatur.min), komma(temperatur.max))
            }
            Self::FeldEntfernen { id } => {
                let i = finden(id)?;
                if let Some(x) = s.straenge.iter().find(|x| x.feld == *id) {
                    return Err(format!("{} gehört zu diesem Feld. Zuerst den Strang entfernen.", x.name));
                }
                format!("{} entfernt", s.felder.remove(i).name)
            }
            Self::Belegen { id } => {
                let f = &mut s.felder[finden(id)?];
                (f.ursprung, f.plaetze) = verlegen(alt, id, &f.angabe)?;
                format!("{} neu {} belegt", f.name, mit_modulen(f.plaetze.len()))
            }
            Self::Weglassen { id, plaetze } => {
                let f = &mut s.felder[finden(id)?];
                if plaetze.is_empty() || plaetze.iter().any(|p| !f.plaetze.contains(p)) {
                    return Err(format!("{} hat an dieser Stelle kein Modul.", f.name));
                }
                f.plaetze.retain(|p| !plaetze.contains(p));
                leer(f)?;
                format!("{}: {} weggelassen", f.name, stueck(plaetze.iter().collect::<BTreeSet<_>>().len()))
            }
            Self::Bereinigen { id } => {
                let i = finden(id)?;
                let stand = auswerten(alt).felder.swap_remove(i);
                if let Some(e) = stand.fehler {
                    return Err(format!("{}: {e}", stand.name));
                }
                let f = &mut s.felder[i];
                let n = stand.ungueltig();
                if n == 0 {
                    return Err(format!("{}: Alle Module passen.", f.name));
                }
                f.plaetze = stand.plaetze.iter().filter(|p| p.grund.is_none()).map(|p| p.platz).collect();
                leer(f)?;
                format!("{}: {} entfernt", f.name, stueck(n))
            }
        };
        if book.solar == alt.solar {
            return Err("Die Angaben zur Solaranlage sind unverändert.".into());
        }
        book.solar.revision = book.solar.revision.saturating_add(1);
        book.solar.pruefe()?;
        Ok((book, text))
    }
}
fn leer(f: &Feld) -> R<()> {
    if f.plaetze.is_empty() {
        return Err(format!("{} hätte kein Modul mehr. Das Feld entfernen oder neu belegen.", f.name));
    }
    Ok(())
}

/// Kennwerte eines Felds für die Spalte.
pub(crate) fn kennwerte(f: &Feldstand) -> Vec<(&'static str, String)> {
    let kn = |v: Option<f64>| v.map_or("offen".to_owned(), |v| format!("{} kN", zahl(v, 2)));
    let mut out = vec![
        ("Module", f.anzahl.to_string()),
        ("Modulfläche", format!("{} m²", zahl(f.modulflaeche, 2))),
        (
            if f.reihen.is_some() { "Belegt im Grundriss" } else { "Belegte Dachfläche" },
            format!("{} m²", zahl(f.belegt, 2)),
        ),
        ("Neigung", format!("{}°", zahl(f.neigung, 1))),
        ("Ausrichtung", f.richtung()),
    ];
    if let Some(r) = &f.reihen {
        let name = if f.doppelt() { "Abstand der Doppelreihen" } else { "Reihenabstand" };
        out.push((name, format!("{} m, davon {} m frei", zahl(r.abstand, 3), zahl(r.gasse, 3))));
    }
    if f.art == Art::Photovoltaik {
        let l = f.leistung.map_or("offen".to_owned(), |l| format!("{} kWp", zahl(l, 2)));
        out.push(("Installierte Leistung", l));
    }
    out.push(("Eigenlast der Module", kn(f.last_module)));
    out.push(("Eigenlast der Unterkonstruktion", kn(f.last_unterbau)));
    if let Some(l) = f.last().filter(|_| f.belegt > 0.) {
        out.push(("Eigenlast je belegter Fläche", format!("{} kN/m²", zahl(l / f.belegt, 3))));
    }
    out
}

/// Geprüfte, noch nicht übernommene Änderung.
pub(crate) struct Wechsel {
    pub book: Book,
    pub text: String,
    /// Alle Felder nach der Änderung.
    pub ergebnis: Auswertung,
    epoch: u64,
}

impl Plan {
    /// Prüft mehrere Vorgänge zusammen. Scheitert einer, bleibt alles.
    pub(crate) fn solar_pruefen(&self, liste: &[Vorgang]) -> R<Wechsel> {
        if liste.is_empty() {
            return Err("Kein Vorgang zur Solaranlage.".into());
        }
        let mut book = self.book.clone();
        let mut texte = Vec::new();
        for v in liste {
            let (neu, text) = v.anwenden(&book)?;
            book = neu;
            texte.push(text);
        }
        let ergebnis = auswerten(&book);
        Ok(Wechsel {
            ergebnis,
            book,
            text: texte.join(" · "),
            epoch: self.revision.epoch(),
        })
    }
    pub(crate) fn solar_uebernehmen(&mut self, w: Wechsel) -> R<String> {
        if w.epoch != self.revision.epoch() {
            return Err("Das Modell wurde inzwischen geändert. Solaranlage erneut prüfen.".into());
        }
        self.try_commit_all(self.doc.clone(), w.book, false)?;
        self.note(format!("{}. Strg+Z nimmt es zurück.", w.text), false);
        Ok(w.text)
    }
    /// Prüfen und Übernehmen in einem Schritt, für Bedienung und KI-Agent.
    pub(crate) fn solar_setzen(&mut self, liste: &[Vorgang]) -> R<String> {
        let w = self.solar_pruefen(liste)?;
        self.solar_uebernehmen(w)
    }
}
