//! Sperrgründe eines Regelprofils. Jeder Grund nennt, was fehlt und was als
//! Nächstes zu tun ist.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Grund {
    KeinProfil,
    Quelle,
    Lizenz,
    Gebiet,
    Gueltigkeit,
    Pruefmethode,
    Ausnahme,
    Verantwortung,
    Pruefung,
    Beispiel,
}

/// Warum die fachliche Freigabe gesperrt ist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Sperre {
    /// Kennung und Fassung des Profils. Leer beim ganzen Stand.
    pub profil: String,
    pub grund: Grund,
    pub text: String,
    pub abhilfe: &'static str,
}
impl Sperre {
    pub fn zeile(&self) -> String {
        if self.profil.is_empty() {
            self.text.clone()
        } else {
            format!("{} · {}", self.profil, self.text)
        }
    }
}

fn fehlend(felder: &[(&'static str, &str)]) -> String {
    felder
        .iter()
        .filter(|(_, wert)| leer(wert))
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(", ")
}

type Befund = (Grund, String, &'static str);

impl RuleProfile {
    /// Alle Gründe, die eine fachliche Freigabe für diesen Projektbezug
    /// sperren. Leer heißt freigabefähig, nicht freigegeben.
    pub fn sperren(&self, bezug: &Projektbezug) -> Vec<Sperre> {
        let mut out: Vec<Befund> = Vec::new();
        out.extend(self.quelle_offen());
        out.extend(self.lizenz_offen());
        out.extend(self.gebiet_offen(bezug));
        out.extend(self.gueltigkeit_offen(bezug));
        if self
            .pruefmethode
            .as_ref()
            .is_none_or(|m| leer(&m.name) || m.version == 0)
        {
            out.push((
                Grund::Pruefmethode,
                "Prüfmethode mit Version fehlt.".into(),
                "Verfahren und Version im Profil nachtragen.",
            ));
        }
        for (i, a) in self.ausnahmen.iter().enumerate() {
            let f = fehlend(&[
                ("Gegenstand", a.gegenstand.as_str()),
                ("Begründung", a.begruendung.as_str()),
                ("Beleg", a.beleg.as_str()),
            ]);
            if !f.is_empty() {
                out.push((
                    Grund::Ausnahme,
                    format!("Ausnahme {} ist nicht belegt. Es fehlt: {f}.", i + 1),
                    "Ausnahme belegen oder entfernen.",
                ));
            }
        }
        let v = fehlend(&[
            ("Name", self.verantwortlich.name.as_str()),
            ("Rolle", self.verantwortlich.rolle.as_str()),
        ]);
        if !v.is_empty() {
            out.push((
                Grund::Verantwortung,
                format!("Verantwortliche Person unvollständig. Es fehlt: {v}."),
                "Zuständigkeit im Profil nachtragen.",
            ));
        }
        out.extend(self.pruefung_offen());
        if self.beispiel {
            out.push((
                Grund::Beispiel,
                "Synthetisches Beispiel ohne fachliche Geltung.".into(),
                "Durch ein belegtes Profil ersetzen.",
            ));
        }
        out.into_iter()
            .map(|(grund, text, abhilfe)| Sperre {
                profil: self.schluessel(),
                grund,
                text,
                abhilfe,
            })
            .collect()
    }

    fn quelle_offen(&self) -> Option<Befund> {
        let q = fehlend(&[
            ("Bezeichnung", self.quelle.bezeichnung.as_str()),
            ("herausgebende Stelle", self.quelle.stelle.as_str()),
            ("Fundstelle", self.quelle.fundstelle.as_str()),
        ]);
        (!q.is_empty()).then(|| {
            (
                Grund::Quelle,
                format!("Quelle unvollständig. Es fehlt: {q}."),
                "Quelle im Profil nachtragen.",
            )
        })
    }

    fn lizenz_offen(&self) -> Option<Befund> {
        match self.lizenz.status {
            Lizenzstatus::Ungeklaert => Some((
                Grund::Lizenz,
                "Lizenz ist ungeklärt.".into(),
                "Nutzungsrecht klären und mit Nachweis eintragen.",
            )),
            Lizenzstatus::Untersagt => Some((
                Grund::Lizenz,
                "Die Nutzung der Quelle ist untersagt.".into(),
                "Andere Quelle wählen oder Nutzungsrecht einholen.",
            )),
            Lizenzstatus::Frei | Lizenzstatus::Lizenziert | Lizenzstatus::NurVerweis => {
                leer(&self.lizenz.nachweis).then(|| {
                    (
                        Grund::Lizenz,
                        format!(
                            "Lizenzstatus „{}“ ist nicht belegt.",
                            self.lizenz.status.titel()
                        ),
                        "Nachweis zum Lizenzstatus eintragen.",
                    )
                })
            }
        }
    }

    fn gebiet_offen(&self, bezug: &Projektbezug) -> Option<Befund> {
        let (text, abhilfe) = if leer(&self.gebiet.land) {
            (
                "Das Profil nennt kein Gebiet.".to_string(),
                "Geltungsbereich im Profil nachtragen.",
            )
        } else if leer(&bezug.gebiet.land) {
            (
                "Das Projektgebiet ist offen.".to_string(),
                "Projektgebiet unter „Projektbezug“ festlegen.",
            )
        } else if !self.gebiet.umfasst(&bezug.gebiet) && !self.flurstueck_am_fall(bezug) {
            (
                format!(
                    "Gilt in {}, das Projekt liegt in {}.",
                    self.gebiet.text(),
                    bezug.gebiet.text()
                ),
                "Profil für das Projektgebiet wählen.",
            )
        } else {
            return None;
        };
        Some((Grund::Gebiet, text, abhilfe))
    }

    /// EUR-08: Eine Grundlage für ein einzelnes Flurstück passt zum Projekt,
    /// solange dessen Bezug kein Flurstück nennt. Ob sie dort gilt, wo das
    /// Haus steht, prüft die Auflage selbst mit [`RuleProfile::luecken`].
    fn flurstueck_am_fall(&self, bezug: &Projektbezug) -> bool {
        let mut ort = bezug.gebiet.clone();
        ort.grundstueck = self.gebiet.grundstueck.clone();
        self.art.is_some() && leer(&bezug.gebiet.grundstueck) && self.gebiet.umfasst(&ort)
    }

    /// ISO-Daten lassen sich als Text vergleichen. Beide Grenztage gelten mit.
    fn gueltigkeit_offen(&self, bezug: &Projektbezug) -> Option<Befund> {
        let (ab, bis, tag) = (&self.gueltig_ab, &self.gueltig_bis, &bezug.stichtag);
        let (text, abhilfe) = if ab.is_empty() {
            (
                "Der Beginn der Gültigkeit fehlt.".to_string(),
                "Gültigkeit im Profil nachtragen.",
            )
        } else if tag.is_empty() {
            (
                "Der Stichtag des Projekts ist offen.".to_string(),
                "Stichtag unter „Projektbezug“ festlegen.",
            )
        } else if tag < ab {
            (
                format!("Gilt erst ab {ab}, Stichtag ist {tag}."),
                "Fassung wählen, die am Stichtag gilt.",
            )
        } else if !bis.is_empty() && tag > bis {
            (
                format!("Galt bis {bis}, Stichtag ist {tag}."),
                "Fassung wählen, die am Stichtag gilt.",
            )
        } else {
            return None;
        };
        Some((Grund::Gueltigkeit, text, abhilfe))
    }

    fn pruefung_offen(&self) -> Option<Befund> {
        let (text, abhilfe) = match &self.pruefung {
            None => (
                "Die fachliche Prüfung fehlt.",
                "Profil prüfen lassen und die Prüfung vermerken.",
            ),
            Some(p) if leer(&p.person) || leer(&p.faelle) => (
                "Der Prüfvermerk nennt keine Person oder keine Prüffälle.",
                "Prüfung vollständig vermerken.",
            ),
            Some(p) if p.inhalt != self.inhalt() => (
                "Das Profil wurde nach der Prüfung geändert.",
                "Geänderten Inhalt erneut prüfen lassen.",
            ),
            Some(_) => return None,
        };
        Some((Grund::Pruefung, text.into(), abhilfe))
    }
}
