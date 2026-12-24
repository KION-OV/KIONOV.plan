//! ELT-06 bis ELT-08 · Gemeinsames Gerüst der Bemessung im Rechenstand
//! (RECH-01): Eingaben sammeln, Prüfungen bewerten und Läufe lesen.
//!
//! Jede Prüfung ist offen, erfüllt oder nicht erfüllt. Fehlt eine belegte
//! Angabe, bleibt sie offen und nennt, was fehlt. Ergebnisse, die sich noch
//! nicht bilden lassen, stehen gar nicht im Lauf und nie als null.
use super::kennwert::Kennwert;
use super::*;
use crate::rechnung::{
    pruefsumme, Akteur, Art, Ausgabe, Eingabe, Herkunft, Lauf, Rechenmodell, Rechenstand, Rechnung,
    Werte,
};

pub(super) const A: &str = "A";
pub(super) const V: &str = "V";
pub(super) const MM2: &str = "mm²";

/// Ergebnis oder Prüfung mit Bezeichnung für die Anzeige.
pub(super) struct Groesse {
    pub name: &'static str,
    pub titel: &'static str,
    pub einheit: &'static str,
}
pub(super) const fn groesse(
    name: &'static str,
    titel: &'static str,
    einheit: &'static str,
) -> Groesse {
    Groesse {
        name,
        titel,
        einheit,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pruefung {
    Offen,
    Erfuellt,
    NichtErfuellt,
}
impl Pruefung {
    fn code(self) -> f64 {
        match self {
            Self::Offen => 0.,
            Self::Erfuellt => 1.,
            Self::NichtErfuellt => 2.,
        }
    }
    fn aus(code: f64) -> Self {
        if code == 1. {
            Self::Erfuellt
        } else if code == 2. {
            Self::NichtErfuellt
        } else {
            Self::Offen
        }
    }
    pub fn titel(self) -> &'static str {
        match self {
            Self::Offen => "offen",
            Self::Erfuellt => "erfüllt",
            Self::NichtErfuellt => "nicht erfüllt",
        }
    }
}

/// Eingaben eines Rechenschritts. Fehlendes bleibt als eigene Eingabe sichtbar.
pub(super) struct Sammler<'a> {
    r: &'a mut Rechenmodell,
    basis: String,
    keys: Vec<String>,
}
impl<'a> Sammler<'a> {
    pub fn neu(r: &'a mut Rechenmodell, basis: String) -> Self {
        Self {
            r,
            basis,
            keys: Vec::new(),
        }
    }
    pub fn setze(&mut self, name: &str, e: Eingabe) {
        let key = format!("{}/{name}", self.basis);
        self.r.eingabe(key.clone(), e);
        self.keys.push(key);
    }
    /// `titel` nennt in Befunden, was fehlt.
    pub fn fehlt(&mut self, name: &str, titel: &str) {
        self.setze(
            &format!("fehlt/{name}"),
            Eingabe::neu(Art::Randbedingung, 1., "1", titel, OHNE_QUELLE),
        );
    }
    pub fn beleg(&mut self, name: &str, titel: &str, einheit: &str, b: Option<&Beleg>, wo: &str) {
        match b {
            Some(b) => self.setze(
                name,
                Eingabe::neu(
                    Art::Kennwert,
                    b.wert,
                    einheit,
                    &format!("{titel} · {wo}"),
                    &b.text(),
                ),
            ),
            None => self.fehlt(name, titel),
        }
    }
    pub fn kennwert(&mut self, kw: Kennwert, wert: Option<(&Beleg, String)>) {
        let m = kw.merkmal();
        match wert {
            Some((b, wo)) => self.beleg(m.name, m.titel, m.einheit, Some(b), &wo),
            None => self.fehlt(m.name, m.titel),
        }
    }
    /// Ergebnis eines anderen Rechenstands. Ein neuer Lauf dort ändert die
    /// Herkunft und macht diesen Schritt ungültig.
    pub fn vorstufe(&mut self, name: &str, titel: &str, einheit: &str, wert: f64, lauf: &Lauf) {
        self.setze(
            name,
            Eingabe::neu(Art::Kennwert, wert, einheit, titel, &herkunft(lauf)),
        );
    }
    /// Offene Stellen einer Vorstufe. Der Wert bleibt sichtbar, Prüfungen damit
    /// bleiben offen.
    pub fn ungeklaert(&mut self, name: &str, titel: &str, anzahl: usize, lauf: &Lauf) {
        if anzahl > 0 {
            self.setze(
                &format!("ungeklaert/{name}"),
                Eingabe::neu(
                    Art::Randbedingung,
                    anzahl as f64,
                    "1",
                    titel,
                    &herkunft(lauf),
                ),
            );
        }
    }
    /// Schritt eintragen. Welche Ergebnisse entstehen, hängt von den
    /// vorhandenen Eingaben ab. Ein Probelauf legt deshalb die Liste fest.
    pub fn schritt(
        self,
        key: &str,
        methode: (&str, u32),
        regel: (&str, &str),
        rechne: Rechnung,
        groessen: &[Groesse],
    ) {
        let eingaben: BTreeMap<String, Eingabe> = self
            .keys
            .iter()
            .filter_map(|k| self.r.eingaben.get(k).map(|e| (k.clone(), e.clone())))
            .collect();
        let werte = rechne(&Werte(&eingaben))
            .map(|a| a.werte)
            .unwrap_or_default();
        let mut ergebnisse: Vec<(&str, &str)> = groessen
            .iter()
            .filter(|g| werte.contains_key(g.name))
            .map(|g| (g.name, g.einheit))
            .collect();
        if ergebnisse.is_empty() {
            // Der eigentliche Lauf meldet den Fehler am Schritt.
            ergebnisse.extend(groessen.first().map(|g| (g.name, g.einheit)));
        }
        self.r.schritt(key, methode, regel, self.keys, &ergebnisse);
    }
}
fn herkunft(lauf: &Lauf) -> String {
    format!("Lauf {}", lauf.id.chars().take(16).collect::<String>())
}

/// Leeres Rechenmodell mit Projekt und Planindex.
pub(super) fn rechenmodell(e: &Elektro, m: &Modellstand) -> Rechenmodell {
    Rechenmodell {
        fachmodell: Some(Herkunft {
            objekt: format!(
                "Projekt {}",
                m.projekt.chars().take(120).collect::<String>()
            ),
            stand: format!(
                "Planindex {} · Eingaben {}",
                m.planindex.chars().take(60).collect::<String>(),
                &pruefsumme(&(e, m))[..16]
            ),
        }),
        ..Default::default()
    }
}

fn finde<'a>(w: &'a Werte<'_>, name: &str) -> Option<&'a str> {
    w.schluessel().find(|k| {
        !k.contains("/fehlt/") && !k.contains("/ungeklaert/") && k.rsplit('/').next() == Some(name)
    })
}
/// Eingabe nach ihrem Namen. `None` heißt nicht belegt.
pub(super) fn zahl(w: &Werte, name: &str, einheit: &str) -> R<Option<f64>> {
    finde(w, name).map(|k| w.get(k, einheit)).transpose()
}
/// Was von den nötigen Angaben fehlt oder in der Vorstufe ungeklärt ist.
pub(super) fn fehlend(w: &Werte, noetig: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in noetig {
        for art in ["fehlt", "ungeklaert"] {
            let ende = format!("/{art}/{name}");
            for k in w.schluessel().filter(|k| k.ends_with(&ende)) {
                let titel = &w.0[k].herkunft.objekt;
                if !out.contains(titel) {
                    out.push(titel.clone());
                }
            }
        }
    }
    out
}

/// Eine Prüfung mit Grund festhalten. Ein Verstoß bleibt auch dann sichtbar,
/// wenn noch Angaben fehlen.
pub(super) fn bewerte(
    out: &mut Ausgabe,
    (name, titel): (&str, &str),
    fehlt: Vec<String>,
    ok: Option<bool>,
    verstoss: impl FnOnce() -> String,
) {
    let p = match ok {
        Some(false) => Pruefung::NichtErfuellt,
        Some(true) if fehlt.is_empty() => Pruefung::Erfuellt,
        _ => Pruefung::Offen,
    };
    match p {
        Pruefung::NichtErfuellt => {
            out.warnung(format!("{titel} · {}", verstoss()));
        }
        Pruefung::Offen => {
            out.warnung(if fehlt.is_empty() {
                format!("{titel} · Noch nicht prüfbar.")
            } else {
                format!("{titel} · Es fehlt: {}.", fehlt.join(", "))
            });
        }
        Pruefung::Erfuellt => {}
    }
    out.wert(name, p.code());
}
/// Vergleich mit Spielraum für die Rundung der Zahlendarstellung.
pub(super) fn hoechstens(ist: f64, grenze: f64) -> bool {
    ist <= grenze * (1. + 1e-9)
}

/// Gültiger Lauf eines Nachweises für Anzeige und Ausgabe.
#[derive(Clone, Copy)]
pub(super) struct Nachweis<'a> {
    pub lauf: &'a Lauf,
    pub groessen: &'static [Groesse],
}
impl<'a> Nachweis<'a> {
    pub fn lies(s: &'a Rechenstand, schritt: &str, groessen: &'static [Groesse]) -> Option<Self> {
        let lauf = s.ergebnisse.get(schritt)?.gueltig()?;
        Some(Self { lauf, groessen })
    }
    pub fn wert(&self, name: &str) -> Option<f64> {
        self.lauf.wert(name)
    }
    pub fn pruefung(&self, name: &str) -> Pruefung {
        self.wert(name).map_or(Pruefung::Offen, Pruefung::aus)
    }
    /// Titel, Zustand und Grund aller Prüfungen dieses Laufs.
    pub fn pruefungen(&self) -> Vec<(&'static str, Pruefung, String)> {
        self.groessen
            .iter()
            .filter(|g| g.name.starts_with("pruef_") && self.lauf.werte.contains_key(g.name))
            .map(|g| {
                let anfang = format!("{} · ", g.titel);
                let grund = self
                    .lauf
                    .warnungen
                    .iter()
                    .find_map(|w| w.strip_prefix(anfang.as_str()))
                    .unwrap_or_default();
                (g.titel, self.pruefung(g.name), grund.to_string())
            })
            .collect()
    }
    /// Kurzform der Eingabeprüfsumme dieses Laufs.
    pub fn eingaben(&self) -> String {
        self.lauf.eingabe_hash.chars().take(12).collect()
    }
}

/// Offene und verletzte Prüfungen eines Nachweises im Klartext.
fn unerfuellt(n: Option<Nachweis>) -> Vec<String> {
    let Some(n) = n else {
        return vec!["Ein Rechenschritt hat kein gültiges Ergebnis.".into()];
    };
    n.pruefungen()
        .into_iter()
        .filter(|p| p.1 != Pruefung::Erfuellt)
        .map(|(titel, p, grund)| format!("{titel} {} · {grund}", p.titel()))
        .collect()
}

/// Rechenstände der Bemessung. Jeder veraltet für sich.
#[derive(Default)]
pub(super) struct Nachweise {
    pub bemessung: Rechenstand,
    pub kurzschluss: Rechenstand,
    pub schutz: Rechenstand,
}
impl Nachweise {
    /// Ergebnisse je Nachweis, in der Reihenfolge von [`Self::kreis`].
    pub const KREIS: &'static [&'static [Groesse]] = &[
        super::spannungsfall::GROESSEN,
        super::kurzschluss::GROESSEN,
        super::schutz::GROESSEN,
    ];

    /// Nach den Leistungen (ELT-04) und Längen (ELT-05) aufrufen.
    pub fn rechne(
        &mut self,
        e: &Elektro,
        m: &Modellstand,
        leistung: &Rechenstand,
        wege: &Rechenstand,
    ) -> R<()> {
        super::spannungsfall::aktualisiere(&mut self.bemessung, e, m, leistung, wege)?;
        super::kurzschluss::aktualisiere(&mut self.kurzschluss, e, m, wege)?;
        super::schutz::aktualisiere(&mut self.schutz, e, m, &self.bemessung, &self.kurzschluss)?;
        Ok(())
    }
    /// Alle Nachweise eines Stromkreises. `None` heißt kein gültiger Lauf.
    pub fn kreis(&self, nr: u16) -> Vec<Option<Nachweis<'_>>> {
        vec![
            super::spannungsfall::lies(&self.bemessung, nr),
            super::kurzschluss::lies(&self.kurzschluss, nr),
            super::schutz::lies(&self.schutz, nr),
        ]
    }
    /// Nachweis der Zuleitung. Nur mit vorgelagertem Verteiler vorhanden.
    pub fn verteiler(&self, id: u32) -> Option<Nachweis<'_>> {
        super::schutz::lies_verteiler(&self.schutz, id)
    }

    /// Offene und verletzte Prüfungen der Zuleitungen vor einem Stromkreis.
    pub fn zuleitungspunkte(&self, e: &Elektro, nr: u16) -> Vec<String> {
        let mut out = Vec::new();
        let mut at = e.vorgelagert(Stelle::Kreis(nr));
        // `pruefe` schließt Ringe aus. Die Zahl der Verteiler begrenzt den Weg.
        for _ in 0..e.verteiler.len() {
            let Some((id, v)) = at.and_then(|id| e.verteiler.get(&id).map(|v| (id, v))) else {
                break;
            };
            if v.einspeisung.is_some() {
                out.extend(
                    unerfuellt(self.verteiler(id))
                        .into_iter()
                        .map(|t| format!("{} · {t}", v.name)),
                );
            }
            at = v.einspeisung;
        }
        out
    }
    /// Alles, was die Fachfreigabe eines Stromkreises verhindert.
    pub fn sperren(&self, e: &Elektro, nr: u16) -> Vec<String> {
        let mut out: Vec<String> = self.kreis(nr).into_iter().flat_map(unerfuellt).collect();
        out.extend(self.zuleitungspunkte(e, nr));
        out
    }
    /// Alle Nachweise eines Stromkreises gemeinsam freigeben. Gesperrt, solange
    /// eine Prüfung offen oder verletzt ist. Person und Datum prüft der
    /// Rechenstand. Die Oberfläche bietet die Freigabe noch nicht an.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn freigeben(
        &mut self,
        e: &Elektro,
        nr: u16,
        wer: &Akteur,
        datum: &str,
        vermerk: &str,
    ) -> R<()> {
        let sperren = self.sperren(e, nr);
        if !sperren.is_empty() {
            return Err(sperren.join(" "));
        }
        self.bemessung
            .freigeben(&super::spannungsfall::schritt(nr), wer, datum, vermerk)?;
        self.kurzschluss
            .freigeben(&super::kurzschluss::schritt(nr), wer, datum, vermerk)?;
        self.schutz
            .freigeben(&super::schutz::schritt(nr), wer, datum, vermerk)
    }
}
