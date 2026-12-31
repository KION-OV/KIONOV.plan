//! Rechenstand mit Abhängigkeitsgraph, Laufprotokoll und Freigabe.
use super::*;

/// Obergrenze des Laufarchivs. Projektläufe und Freigaben bleiben erhalten.
const ARCHIV: usize = 400;

/// Ein abgeschlossener Lauf eines Rechenschritts. Er enthält alles, was für
/// eine Wiederholung nötig ist, auch die Werte vorgelagerter Ergebnisse.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lauf {
    pub id: String,
    pub schritt: String,
    pub methode: Methode,
    pub regel: Regelversion,
    /// Fachmodell zum Zeitpunkt des Laufs. Nur Nachweis, nicht Teil der Prüfsumme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fachmodell: Option<Herkunft>,
    pub eingaben: BTreeMap<String, Eingabe>,
    pub eingabe_hash: String,
    pub programmversion: String,
    pub werte: BTreeMap<String, (f64, String)>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub zwischenwerte: BTreeMap<String, (f64, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnungen: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freigabe: Option<Freigabe>,
}
impl Lauf {
    pub(crate) fn hash_eingaben(
        m: &Methode,
        r: &Regelversion,
        e: &BTreeMap<String, Eingabe>,
    ) -> String {
        pruefsumme(&(m, r, e))
    }
    pub(crate) fn kennung(&self) -> String {
        pruefsumme(&(
            &self.schritt,
            &self.eingabe_hash,
            &self.programmversion,
            &self.werte,
            &self.zwischenwerte,
            &self.warnungen,
        ))
    }
    /// Der erste Beleg behält Revision und Freigabe. Die Projektkennung
    /// dagegen gehört zum Vergleich, auch wenn sie nicht in die Lauf-ID eingeht.
    pub(crate) fn gleiche_rechnung(&self, neu: &Self) -> bool {
        self.id == neu.id
            && self.fachmodell.as_ref().map(|h| &h.objekt)
                == neu.fachmodell.as_ref().map(|h| &h.objekt)
            && self.schritt == neu.schritt
            && self.methode == neu.methode
            && self.regel == neu.regel
            && self.eingaben == neu.eingaben
            && self.eingabe_hash == neu.eingabe_hash
            && self.programmversion == neu.programmversion
            && self.werte == neu.werte
            && self.zwischenwerte == neu.zwischenwerte
            && self.warnungen == neu.warnungen
    }
    /// Unverändertes Protokoll? Prüft Eingaben, Prüfsumme und Kennung.
    pub fn pruefe(&self) -> R<()> {
        for (k, e) in &self.eingaben {
            e.pruefe(k)?;
        }
        for (k, (v, u)) in self.werte.iter().chain(&self.zwischenwerte) {
            if !v.is_finite() || !EINHEITEN.contains(&u.as_str()) {
                return Err(format!("{} · {k} ist ungültig.", self.schritt));
            }
        }
        if self.eingabe_hash != Self::hash_eingaben(&self.methode, &self.regel, &self.eingaben)
            || self.id != self.kennung()
        {
            return Err(format!(
                "{} · Laufprotokoll und Prüfsumme stimmen nicht überein.",
                self.schritt
            ));
        }
        Ok(())
    }
    pub fn wert(&self, name: &str) -> Option<f64> {
        self.werte.get(name).map(|v| v.0)
    }
}

/// Unterschied zweier Läufe oder einer Wiederholung.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Abweichung {
    pub feld: String,
    pub vorher: String,
    pub nachher: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Zustand {
    /// Noch nie gerechnet.
    Offen,
    Gueltig,
    /// Eine Eingabe oder ein vorgelagerter Schritt hat sich geändert.
    Veraltet {
        ursachen: Vec<String>,
    },
    Fehler {
        meldung: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ergebnis {
    pub zustand: Zustand,
    /// Letzter erfolgreicher Lauf. Bei veraltetem Ergebnis nur zum Vergleich.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lauf: Option<Lauf>,
}
impl Ergebnis {
    pub fn gueltig(&self) -> Option<&Lauf> {
        (self.zustand == Zustand::Gueltig)
            .then_some(self.lauf.as_ref())
            .flatten()
    }
    /// Eine Freigabe gilt nur, solange das Ergebnis gültig ist.
    pub fn freigegeben(&self) -> bool {
        self.gueltig().is_some_and(|l| l.freigabe.is_some())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rechenstand {
    pub modell: Rechenmodell,
    pub ergebnisse: BTreeMap<String, Ergebnis>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub archiv: Vec<Lauf>,
}

fn zahl(v: f64) -> String {
    format!("{v:?}")
}

impl Rechenstand {
    /// Neues Rechenmodell übernehmen. Liefert alle Schritte, deren Ergebnis
    /// dadurch veraltet oder neu zu rechnen ist. Es wird nichts gerechnet.
    pub fn uebernehme(&mut self, neu: Rechenmodell) -> R<BTreeSet<String>> {
        neu.pruefe()?;
        let alt = std::mem::take(&mut self.modell);
        let mut geaendert = BTreeSet::new();
        for k in alt.eingaben.keys().chain(neu.eingaben.keys()) {
            if alt.eingaben.get(k) != neu.eingaben.get(k) {
                geaendert.insert(k.clone());
            }
        }
        for k in alt.schritte.keys().chain(neu.schritte.keys()) {
            if alt.schritte.get(k) != neu.schritte.get(k) {
                geaendert.insert(k.clone());
            }
        }
        let betroffen = neu.abhaengige(&geaendert);
        self.ergebnisse.retain(|k, _| neu.schritte.contains_key(k));
        for (k, s) in &neu.schritte {
            let e = self.ergebnisse.entry(k.clone()).or_insert(Ergebnis {
                zustand: Zustand::Offen,
                lauf: None,
            });
            if !betroffen.contains(k) {
                continue;
            }
            let mut ursachen: Vec<String> = s
                .eingaben
                .iter()
                .filter_map(|i| {
                    if geaendert.contains(i) {
                        Some(i.clone())
                    } else {
                        let (step, _) = i.rsplit_once('.')?;
                        (!neu.eingaben.contains_key(i) && betroffen.contains(step))
                            .then(|| step.to_string())
                    }
                })
                .collect();
            if geaendert.contains(k) {
                ursachen.insert(0, format!("Schritt {k}"));
            }
            for i in alt.schritte.get(k).into_iter().flat_map(|s| &s.eingaben) {
                if !s.eingaben.contains(i) {
                    ursachen.push(format!("{i} entfernt"));
                }
            }
            if let Zustand::Veraltet { ursachen: bisher } = &e.zustand {
                for grund in bisher {
                    if !ursachen.contains(grund) {
                        ursachen.push(grund.clone());
                    }
                }
            }
            ursachen.dedup();
            e.zustand = match &e.zustand {
                Zustand::Gueltig | Zustand::Veraltet { .. } => Zustand::Veraltet { ursachen },
                _ => Zustand::Offen,
            };
        }
        self.modell = neu;
        Ok(betroffen)
    }

    /// Alle nicht gültigen Schritte in Abhängigkeitsreihenfolge rechnen.
    /// Liefert die neu gerechneten Schritte. Fehler bleiben je Schritt stehen.
    pub fn rechne(&mut self, verfahren: &[Verfahren]) -> R<Vec<String>> {
        self.berechne(verfahren, false)
    }
    /// Historische Laufbezüge aus dem Projektjournal müssen auflösbar bleiben.
    pub(crate) fn rechne_im_projekt(&mut self, verfahren: &[Verfahren]) -> R<Vec<String>> {
        self.berechne(verfahren, true)
    }
    fn berechne(&mut self, verfahren: &[Verfahren], projekt: bool) -> R<Vec<String>> {
        let ordnung = self.modell.pruefe()?;
        let mut neu = Vec::new();
        for k in ordnung {
            let Some(e) = self.ergebnisse.get(&k) else {
                continue;
            };
            if e.zustand == Zustand::Gueltig {
                continue;
            }
            let s = &self.modell.schritte[&k];
            let lauf = self.eingaben_fuer(s).and_then(|eingaben| {
                fuehre_aus(
                    &k,
                    s,
                    self.modell.fachmodell.clone(),
                    eingaben,
                    &s.ergebnisse,
                    verfahren,
                )
            });
            let e = self.ergebnisse.get_mut(&k).unwrap();
            match lauf {
                Ok(mut l) => {
                    // Gleicher Lauf wie früher, etwa nach einer Rücknahme:
                    // Protokoll und Freigabe des Archivs gelten weiter.
                    if let Some(alt) = self.archiv.iter().find(|a| a.id == l.id) {
                        if !alt.gleiche_rechnung(&l) {
                            return Err(
                                "Die Laufkennung gehört zu einem anderen Projekt oder Ergebnis."
                                    .into(),
                            );
                        }
                        l = alt.clone();
                    } else {
                        self.archiv.push(l.clone());
                    }
                    e.zustand = Zustand::Gueltig;
                    e.lauf = Some(l);
                    neu.push(k);
                }
                Err(meldung) => e.zustand = Zustand::Fehler { meldung },
            }
        }
        if !projekt {
            self.kuerze();
        }
        Ok(neu)
    }
    fn eingaben_fuer(&self, s: &Schritt) -> R<BTreeMap<String, Eingabe>> {
        let mut out = BTreeMap::new();
        for i in &s.eingaben {
            if let Some(e) = self.modell.eingaben.get(i) {
                out.insert(i.clone(), e.clone());
                continue;
            }
            let (step, name) = i
                .rsplit_once('.')
                .ok_or_else(|| format!("Bezug {i} fehlt."))?;
            let lauf = self
                .ergebnisse
                .get(step)
                .and_then(Ergebnis::gueltig)
                .ok_or_else(|| format!("Vorstufe {step} ohne gültiges Ergebnis."))?;
            let (wert, einheit) = lauf
                .werte
                .get(name)
                .ok_or_else(|| format!("Bezug {i} fehlt."))?;
            out.insert(
                i.clone(),
                Eingabe {
                    art: Art::Zwischenergebnis,
                    wert: *wert,
                    einheit: einheit.clone(),
                    herkunft: Herkunft {
                        objekt: format!("ergebnis/{step}"),
                        stand: lauf.id.clone(),
                    },
                    material: None,
                    dreiecke_m: Vec::new(),
                },
            );
        }
        Ok(out)
    }
    fn kuerze(&mut self) {
        while self.archiv.len() > ARCHIV {
            let aktiv: BTreeSet<_> = self
                .ergebnisse
                .values()
                .filter_map(|e| e.lauf.as_ref().map(|l| l.id.clone()))
                .collect();
            let pos = self
                .archiv
                .iter()
                .position(|l| l.freigabe.is_none() && !aktiv.contains(&l.id));
            let Some(pos) = pos else { break };
            self.archiv.remove(pos);
        }
    }

    /// Gültiger Wert über den Bezug `<schritt>.<ergebnis>`.
    pub fn wert(&self, bezug: &str) -> Option<f64> {
        let (s, n) = bezug.rsplit_once('.')?;
        self.ergebnisse.get(s)?.gueltig()?.wert(n)
    }
    pub fn zustand(&self, schritt: &str) -> Option<&Zustand> {
        self.ergebnisse.get(schritt).map(|e| &e.zustand)
    }

    /// Freigabe eines gültigen Ergebnisses. Nur eine Person kann freigeben,
    /// ein Agent nie. Die Freigabe wird auch im Archiv vermerkt.
    pub fn freigeben(&mut self, schritt: &str, wer: &Akteur, datum: &str, vermerk: &str) -> R<()> {
        let person = match wer {
            Akteur::Person { name } if text_ok(name, 96) => name.clone(),
            Akteur::Person { .. } => return Err("Name der freigebenden Person fehlt.".into()),
            Akteur::Agent { .. } => {
                return Err("Ergebnisse gibt nur eine Person frei, kein Agent.".into())
            }
        };
        if !crate::ausgabe::date_ok(datum) {
            return Err("Freigabedatum als JJJJ-MM-TT eingeben.".into());
        }
        if vermerk.chars().count() > 240 || vermerk.chars().any(char::is_control) {
            return Err("Vermerk kürzen.".into());
        }
        let e = self
            .ergebnisse
            .get_mut(schritt)
            .ok_or_else(|| format!("Schritt {schritt} fehlt."))?;
        if e.zustand != Zustand::Gueltig {
            return Err(format!(
                "{schritt} ist nicht gültig und kann nicht freigegeben werden."
            ));
        }
        let lauf = e.lauf.as_mut().ok_or("Kein Lauf vorhanden.")?;
        let f = Freigabe {
            person,
            datum: datum.into(),
            vermerk: vermerk.into(),
        };
        lauf.freigabe = Some(f.clone());
        let id = lauf.id.clone();
        for a in self.archiv.iter_mut().filter(|a| a.id == id) {
            a.freigabe = Some(f.clone());
        }
        Ok(())
    }

    /// Gespeicherten Stand prüfen, etwa nach dem Laden.
    pub fn pruefe(&self) -> R<()> {
        self.modell.pruefe()?;
        for (k, e) in &self.ergebnisse {
            if !self.modell.schritte.contains_key(k) {
                return Err(format!("Ergebnis {k} ohne Schritt."));
            }
            if let Some(l) = &e.lauf {
                if &l.schritt != k {
                    return Err(format!("Ergebnis {k} trägt einen fremden Lauf."));
                }
                l.pruefe()?;
            }
            if e.zustand == Zustand::Gueltig {
                let l = e
                    .lauf
                    .as_ref()
                    .ok_or_else(|| format!("Gültiges Ergebnis {k} ohne Lauf."))?;
                let s = &self.modell.schritte[k];
                if l.methode != s.methode
                    || l.regel != s.regel
                    || l.eingaben != self.eingaben_fuer(s)?
                    || l.werte.len() != s.ergebnisse.len()
                    || s.ergebnisse
                        .iter()
                        .any(|(n, u)| l.werte.get(n).is_none_or(|v| &v.1 != u))
                {
                    return Err(format!(
                        "{k} passt nicht zu Eingaben, Vorstufen oder Verfahren."
                    ));
                }
            }
        }
        for l in &self.archiv {
            l.pruefe()?;
        }
        Ok(())
    }
}

fn fuehre_aus(
    schritt: &str,
    s: &Schritt,
    fachmodell: Option<Herkunft>,
    eingaben: BTreeMap<String, Eingabe>,
    erwartet: &[(String, String)],
    verfahren: &[Verfahren],
) -> R<Lauf> {
    let v = finde(verfahren, &s.methode)?;
    let aus = (v.rechne)(&Werte(&eingaben))?;
    let mut werte = BTreeMap::new();
    for (n, u) in erwartet {
        let w = *aus
            .werte
            .get(n)
            .ok_or_else(|| format!("{schritt} · Ergebnis {n} fehlt."))?;
        if !w.is_finite() {
            return Err(format!("{schritt} · Ergebnis {n} ist keine endliche Zahl."));
        }
        werte.insert(n.clone(), (w, u.clone()));
    }
    if aus.werte.len() != erwartet.len() {
        return Err(format!("{schritt} · Unerwartete Ergebnisse."));
    }
    for (n, (w, u)) in &aus.zwischenwerte {
        if !w.is_finite() || !EINHEITEN.contains(&u.as_str()) {
            return Err(format!("{schritt} · Zwischenwert {n} ist ungültig."));
        }
    }
    let mut l = Lauf {
        id: String::new(),
        schritt: schritt.into(),
        methode: s.methode.clone(),
        regel: s.regel.clone(),
        fachmodell,
        eingabe_hash: Lauf::hash_eingaben(&s.methode, &s.regel, &eingaben),
        eingaben,
        programmversion: PROGRAMMVERSION.into(),
        werte,
        zwischenwerte: aus.zwischenwerte,
        warnungen: aus.warnungen,
        freigabe: None,
    };
    l.id = l.kennung();
    Ok(l)
}

/// Einen gespeicherten Lauf mit seinen eigenen Eingaben wiederholen. Leer,
/// wenn Prüfsumme und alle Werte bitgleich übereinstimmen. Eine andere
/// Programmversion wird als Abweichung genannt, auch bei gleichen Werten.
pub(crate) fn reproduziere(l: &Lauf, verfahren: &[Verfahren]) -> R<Vec<Abweichung>> {
    l.pruefe()?;
    let s = Schritt {
        methode: l.methode.clone(),
        regel: l.regel.clone(),
        eingaben: l.eingaben.keys().cloned().collect(),
        ergebnisse: l
            .werte
            .iter()
            .map(|(n, (_, u))| (n.clone(), u.clone()))
            .collect(),
    };
    let erwartet = s.ergebnisse.clone();
    let neu = fuehre_aus(
        &l.schritt,
        &s,
        l.fachmodell.clone(),
        l.eingaben.clone(),
        &erwartet,
        verfahren,
    )?;
    Ok(vergleiche(l, &neu))
}

/// Eingaben, Verfahren, Programmversion und Ergebnisse zweier Läufe vergleichen.
pub(crate) fn vergleiche(a: &Lauf, b: &Lauf) -> Vec<Abweichung> {
    let mut out = Vec::new();
    let mut add = |feld: String, vorher: String, nachher: String| {
        if vorher != nachher {
            out.push(Abweichung {
                feld,
                vorher,
                nachher,
            })
        }
    };
    add(
        "Methode".into(),
        format!("{} v{}", a.methode.name, a.methode.version),
        format!("{} v{}", b.methode.name, b.methode.version),
    );
    add(
        "Regelversion".into(),
        format!("{} {}", a.regel.regelwerk, a.regel.stand),
        format!("{} {}", b.regel.regelwerk, b.regel.stand),
    );
    add(
        "Programmversion".into(),
        a.programmversion.clone(),
        b.programmversion.clone(),
    );
    let text = |e: Option<&Eingabe>| {
        e.map_or_else(
            || "fehlt".into(),
            |e| {
                format!(
                    "{} {} · {}@{}",
                    zahl(e.wert),
                    e.einheit,
                    e.herkunft.objekt,
                    e.herkunft.stand
                )
            },
        )
    };
    let keys: BTreeSet<_> = a.eingaben.keys().chain(b.eingaben.keys()).collect();
    for k in keys {
        add(
            format!("Eingabe {k}"),
            text(a.eingaben.get(k)),
            text(b.eingaben.get(k)),
        );
    }
    let wert = |m: &BTreeMap<String, (f64, String)>, k: &str| {
        m.get(k).map_or_else(
            || "fehlt".into(),
            |(v, u)| format!("{} {u} [{:016x}]", zahl(*v), v.to_bits()),
        )
    };
    for (titel, x, y) in [
        ("Ergebnis", &a.werte, &b.werte),
        ("Zwischenwert", &a.zwischenwerte, &b.zwischenwerte),
    ] {
        let keys: BTreeSet<_> = x.keys().chain(y.keys()).collect();
        for k in keys {
            add(format!("{titel} {k}"), wert(x, k), wert(y, k));
        }
    }
    add(
        "Warnungen".into(),
        a.warnungen.join(" | "),
        b.warnungen.join(" | "),
    );
    out
}
