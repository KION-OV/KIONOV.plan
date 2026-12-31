//! Gemeinsame Fachoperation für die Elektroverteilung. Oberfläche und Agent
//! übergeben denselben Vorgang, auch als JSON mit `"vorgang"`. Das Ergebnis
//! steht zuerst in der Vorschau und wird als ein Schritt übernommen.
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Vorgang {
    /// Zentralen und Gruppen des Modells als Verteiler und Stromkreise
    /// anlegen und noch freie Verbraucher zuordnen. Die Phase bleibt offen.
    AusModell {},
    /// Anlegen oder ändern. Die Gleichzeitigkeit bleibt erhalten.
    VerteilerSetzen {
        verteiler: u32,
        name: String,
        #[serde(default)]
        netzpunkt: Option<u32>,
        #[serde(default)]
        einspeisung: Option<u32>,
    },
    VerteilerEntfernen {
        verteiler: u32,
    },
    KreisSetzen {
        kreis: u16,
        name: String,
        verteiler: u32,
        #[serde(default)]
        phase: Option<Phase>,
    },
    KreisEntfernen {
        kreis: u16,
    },
    /// Verbraucher einem Stromkreis zuordnen. Eine eigene Phase gibt es nur
    /// im Drehstromkreis.
    Zuordnen {
        verbraucher: Vec<String>,
        kreis: u16,
        #[serde(default)]
        phase: Option<Phase>,
    },
    Loesen {
        verbraucher: Vec<String>,
    },
    /// Quelle zur Leistung im Modell. Der Wert selbst bleibt im Modell.
    LeistungBelegen {
        verbraucher: Vec<String>,
        quelle: String,
        stand: String,
    },
    /// Quelle zum Faktor des Verbrauchers im Leitungsnetz.
    FaktorBelegen {
        verbraucher: Vec<String>,
        quelle: String,
        stand: String,
    },
    /// Belegte Gleichzeitigkeit eines Stromkreises. `None` nimmt sie zurück.
    KreisGleichzeitigkeit {
        kreis: u16,
        #[serde(default)]
        beleg: Option<Beleg>,
    },
    VerteilerGleichzeitigkeit {
        verteiler: u32,
        #[serde(default)]
        beleg: Option<Beleg>,
    },
    /// ELT-05: Angaben zur Leitung eines Stromkreises. Ohne Angabe wird die
    /// bisherige zurückgenommen.
    LeitungstypSetzen {
        kreis: u16,
        #[serde(default)]
        angabe: Option<Angabe>,
    },
    /// Leiterquerschnitt in mm². Eingabe, keine Bemessung.
    QuerschnittSetzen {
        kreis: u16,
        #[serde(default)]
        beleg: Option<Beleg>,
    },
    VerlegeartSetzen {
        kreis: u16,
        #[serde(default)]
        angabe: Option<Angabe>,
    },
    /// ELT-06: Kennwert der Bemessung am Stromkreis. Er geht einer Vorgabe am
    /// Verteiler vor.
    KreisKennwert {
        kreis: u16,
        kennwert: Kennwert,
        #[serde(default)]
        beleg: Option<Beleg>,
    },
    /// Vorgabe für alle nachgeordneten Stromkreise.
    VerteilerKennwert {
        verteiler: u32,
        kennwert: Kennwert,
        #[serde(default)]
        beleg: Option<Beleg>,
    },
    /// Strombelastbarkeit in A für einen Querschnitt in mm², einschließlich
    /// aller Minderungen für die Verlegung dieses Stromkreises.
    BelastbarkeitSetzen {
        kreis: u16,
        querschnitt: f64,
        #[serde(default)]
        beleg: Option<Beleg>,
    },
    /// ELT-08: Schutzorgan. Ein Wechsel nimmt dessen Gerätedaten zurück.
    OrganSetzen {
        stelle: Stelle,
        #[serde(default)]
        angabe: Option<Angabe>,
    },
    /// Belegte Begründung für einen Stromkreis ohne Fehlerstromschutz.
    FehlerstromAusnahme {
        kreis: u16,
        #[serde(default)]
        angabe: Option<Angabe>,
    },
    /// Grenze in A zum vorgelagerten Organ. Sie gilt nur für dieses Paar.
    SelektivitaetSetzen {
        stelle: Stelle,
        #[serde(default)]
        beleg: Option<Beleg>,
    },
    /// ELT-09: Stromkreis an einen anderen Verteiler legen. Geräte und Klemmen
    /// des bisherigen Verteilers gelten dort nicht mehr.
    VerteilerWechseln {
        kreis: u16,
        verteiler: u32,
    },
    /// Fehlerstrom-Schutzgerät eines Verteilers. Ohne Angabe wird es entfernt.
    FehlerstromschutzSetzen {
        verteiler: u32,
        geraet: u16,
        #[serde(default)]
        angabe: Option<Angabe>,
    },
    /// Stromkreise an ein Gerät ihres Verteilers legen oder davon lösen.
    FehlerstromschutzZuordnen {
        kreise: Vec<u16>,
        #[serde(default)]
        geraet: Option<u16>,
    },
    /// Nächste freie Klemmen für alle Leiter ohne Klemme. Ob N und PE geklemmt
    /// werden, ist eine ausdrückliche Angabe.
    KlemmenVergeben {
        kreise: Vec<u16>,
        leiste: u16,
        neutralleiter: bool,
        schutzleiter: bool,
    },
    /// Klemmen von Hand. Ohne Nummern werden sie zurückgenommen.
    KlemmenSetzen {
        kreis: u16,
        leiste: u16,
        #[serde(default)]
        nummern: BTreeMap<Leiter, u16>,
    },
    /// Netzform an der Einspeisung. Ohne Angabe folgt sie aus dem
    /// vorgelagerten Verteiler oder bleibt offen.
    NetzformSetzen {
        verteiler: u32,
        #[serde(default)]
        netzform: Option<Netzangabe>,
    },
    ZaehlerSetzen {
        verteiler: u32,
        #[serde(default)]
        angabe: Option<Angabe>,
    },
    /// Gerät an den Sammelschienen oder belegte Begründung ohne Gerät.
    UeberspannungsschutzSetzen {
        verteiler: u32,
        #[serde(default)]
        schutz: Option<Ueberspannungsschutz>,
    },
    /// Leitungstyp, Querschnitt und Verlegeart der Zuleitung, zusammen ersetzt.
    ZuleitungSetzen {
        verteiler: u32,
        #[serde(default)]
        leitung: Leitung,
    },
    /// Nächste freie Klemmen für alle Leiter der Zuleitung an einem Ende.
    ZuleitungKlemmen {
        verteiler: u32,
        ende: Ende,
        leiste: u16,
    },
    /// Anschluss eines Endes von Hand, an Klemmen oder unmittelbar am Gerät.
    ZuleitungAnschliessen {
        verteiler: u32,
        ende: Ende,
        #[serde(default)]
        anschluss: Option<Anschluss>,
    },
    /// Prüfsummen des heutigen Stromlaufplans merken. Jede spätere Abweichung
    /// kennzeichnet ihn als veraltet. Keine Freigabe.
    PlanFesthalten {},
}

fn anteil(b: &Option<Beleg>) -> String {
    b.as_ref().map_or_else(
        || "Gleichzeitigkeit offen".into(),
        |b| format!("Gleichzeitigkeit {} aus {}", komma(b.wert, 2), b.text()),
    )
}
fn anzahl(liste: &[String]) -> String {
    match liste.len() {
        1 => "1 Verbraucher".into(),
        n => format!("{n} Verbraucher"),
    }
}
fn name_von<'a>(m: &'a Modellstand, key: &'a str) -> &'a str {
    m.verbraucher.get(key).map_or(key, |v| v.name.as_str())
}

impl Vorgang {
    /// Ein Vorgang oder eine Liste von Vorgängen.
    pub fn aus_json(text: &str) -> R<Vec<Self>> {
        serde_json::from_str::<Vec<Self>>(text)
            .or_else(|_| serde_json::from_str::<Self>(text).map(|v| vec![v]))
            .map_err(|e| format!("Vorgang der Elektroverteilung unlesbar: {e}"))
    }

    /// Reine Fachoperation ohne Seiteneffekt. Bei einem Fehler bleibt der
    /// bisherige Stand gültig.
    pub fn anwenden(&self, alt: &Elektro, m: &Modellstand) -> R<(Elektro, String)> {
        let mut neu = alt.clone();
        let text = match self {
            Self::AusModell {} => aus_modell(&mut neu, m),
            Self::VerteilerSetzen {
                verteiler,
                name,
                netzpunkt,
                einspeisung,
            } => {
                if let Some(n) = netzpunkt.filter(|n| !m.zentralen.contains_key(n)) {
                    return Err(format!("Zentrale {n} fehlt im Leitungsnetz."));
                }
                let bisher = alt.verteiler.get(verteiler);
                let v = neu
                    .verteiler
                    .entry(*verteiler)
                    .or_insert_with(|| Verteiler::neu(String::new(), None));
                v.name = name.trim().into();
                v.netzpunkt = *netzpunkt;
                v.einspeisung = *einspeisung;
                let vorher = bisher.map_or(*einspeisung, |v| v.einspeisung);
                let folge = neu.einspeisung_nachfuehren(*verteiler, vorher)?;
                format!("Verteiler {}{folge}", name.trim())
            }
            Self::VerteilerEntfernen { verteiler } => {
                if alt.kreise.values().any(|k| k.verteiler == *verteiler)
                    || alt
                        .verteiler
                        .values()
                        .any(|v| v.einspeisung == Some(*verteiler))
                {
                    return Err(
                        "Am Verteiler hängen noch Stromkreise oder weitere Verteiler.".into(),
                    );
                }
                let v = neu
                    .verteiler
                    .remove(verteiler)
                    .ok_or_else(|| format!("Verteiler {verteiler} gibt es nicht."))?;
                format!("Verteiler {} entfernt", v.name)
            }
            Self::KreisSetzen {
                kreis,
                name,
                verteiler,
                phase,
            } => {
                let bisher = alt.kreise.get(kreis);
                phase_wechseln(&mut neu, m, *kreis, bisher.and_then(|k| k.phase), *phase)?;
                neu.kreise.insert(
                    *kreis,
                    Stromkreis {
                        name: name.trim().into(),
                        verteiler: *verteiler,
                        phase: *phase,
                        gleichzeitigkeit: bisher.and_then(|k| k.gleichzeitigkeit.clone()),
                        leitung: bisher.map(|k| k.leitung.clone()).unwrap_or_default(),
                        bemessung: bisher.map(|k| k.bemessung.clone()).unwrap_or_default(),
                        fehlerstromgeraet: bisher.and_then(|k| k.fehlerstromgeraet),
                        klemmen: bisher.map(|k| k.klemmen.clone()).unwrap_or_default(),
                    },
                );
                let folge = match bisher {
                    Some(b) if alt.verteiler.contains_key(verteiler) => {
                        neu.kreis_nachfuehren(*kreis, b)?
                    }
                    _ => String::new(),
                };
                format!(
                    "{} {} · {}{folge}",
                    kreisname(*kreis),
                    name.trim(),
                    phase.map_or("Phase offen", Phase::titel)
                )
            }
            Self::KreisEntfernen { kreis } => {
                if alt.verbraucher.values().any(|z| z.kreis == *kreis) {
                    return Err(format!(
                        "{} hat noch zugeordnete Verbraucher.",
                        kreisname(*kreis)
                    ));
                }
                neu.kreise
                    .remove(kreis)
                    .ok_or_else(|| format!("{} gibt es nicht.", kreisname(*kreis)))?;
                format!("{} entfernt", kreisname(*kreis))
            }
            Self::Zuordnen {
                verbraucher,
                kreis,
                phase,
            } => {
                let k = alt
                    .kreise
                    .get(kreis)
                    .ok_or_else(|| format!("{} gibt es nicht.", kreisname(*kreis)))?;
                let eigene = eigene_phase(*kreis, k.phase, *phase)?;
                for key in nicht_leer(verbraucher)? {
                    if !m.verbraucher.contains_key(key) {
                        return Err(format!("Verbraucher {key} fehlt im Modell."));
                    }
                    let z = neu.verbraucher.entry(key.clone()).or_insert(Zuordnung {
                        kreis: *kreis,
                        phase: None,
                        leistung: None,
                        faktor: None,
                    });
                    z.kreis = *kreis;
                    z.phase = eigene;
                }
                format!("{} an {}", anzahl(verbraucher), kreisname(*kreis))
            }
            Self::Loesen { verbraucher } => {
                for key in nicht_leer(verbraucher)? {
                    neu.verbraucher
                        .remove(key)
                        .ok_or_else(|| format!("{} ist nicht zugeordnet.", name_von(m, key)))?;
                }
                format!("{} gelöst", anzahl(verbraucher))
            }
            Self::LeistungBelegen {
                verbraucher,
                quelle,
                stand,
            } => {
                for key in nicht_leer(verbraucher)? {
                    let wert = m
                        .verbraucher
                        .get(key)
                        .ok_or_else(|| format!("Verbraucher {key} fehlt im Modell."))?
                        .leistung
                        .ok_or_else(|| {
                            format!(
                                "{} · Zuerst die Leistung in der Technik eingeben.",
                                name_von(m, key)
                            )
                        })?;
                    zuordnung(&mut neu, m, key)?.leistung = Some(beleg(wert, quelle, stand));
                }
                format!("Leistung belegt für {}", anzahl(verbraucher))
            }
            Self::FaktorBelegen {
                verbraucher,
                quelle,
                stand,
            } => {
                for key in nicht_leer(verbraucher)? {
                    let wert = m
                        .verbraucher
                        .get(key)
                        .ok_or_else(|| format!("Verbraucher {key} fehlt im Modell."))?
                        .faktor;
                    zuordnung(&mut neu, m, key)?.faktor = Some(beleg(wert, quelle, stand));
                }
                format!("Faktor belegt für {}", anzahl(verbraucher))
            }
            Self::KreisGleichzeitigkeit { kreis, beleg } => {
                neu.kreise
                    .get_mut(kreis)
                    .ok_or_else(|| format!("{} gibt es nicht.", kreisname(*kreis)))?
                    .gleichzeitigkeit = beleg.clone();
                format!("{} · {}", kreisname(*kreis), anteil(beleg))
            }
            Self::VerteilerGleichzeitigkeit { verteiler, beleg } => {
                let v = neu
                    .verteiler
                    .get_mut(verteiler)
                    .ok_or_else(|| format!("Verteiler {verteiler} gibt es nicht."))?;
                v.gleichzeitigkeit = beleg.clone();
                format!("{} · {}", v.name, anteil(beleg))
            }
            Self::LeitungstypSetzen { kreis, angabe } => {
                let alt =
                    std::mem::replace(&mut leitung_von(&mut neu, *kreis)?.typ, angabe.clone());
                let folge = belastbarkeit_verwerfen(&mut neu, *kreis, &alt, angabe);
                format!(
                    "{} · Leitungstyp {}{folge}",
                    kreisname(*kreis),
                    benannt(angabe)
                )
            }
            Self::QuerschnittSetzen { kreis, beleg } => {
                leitung_von(&mut neu, *kreis)?.querschnitt = beleg.clone();
                let text = beleg.as_ref().map_or_else(
                    || "offen".to_string(),
                    |b| format!("{} mm² aus {}", komma(b.wert, 2), b.text()),
                );
                format!("{} · Querschnitt {text}", kreisname(*kreis))
            }
            Self::VerlegeartSetzen { kreis, angabe } => {
                let alt = std::mem::replace(
                    &mut leitung_von(&mut neu, *kreis)?.verlegeart,
                    angabe.clone(),
                );
                let folge = belastbarkeit_verwerfen(&mut neu, *kreis, &alt, angabe);
                format!(
                    "{} · Verlegeart {}{folge}",
                    kreisname(*kreis),
                    benannt(angabe)
                )
            }
            Self::KreisKennwert {
                kreis,
                kennwert,
                beleg,
            } => {
                let k = neu
                    .kreise
                    .get_mut(kreis)
                    .ok_or_else(|| format!("{} gibt es nicht.", kreisname(*kreis)))?;
                kennwert_setzen(&mut k.bemessung, *kennwert, beleg);
                format!("{} · {}", kreisname(*kreis), kennworte(*kennwert, beleg))
            }
            Self::VerteilerKennwert {
                verteiler,
                kennwert,
                beleg,
            } => {
                let v = neu
                    .verteiler
                    .get_mut(verteiler)
                    .ok_or_else(|| format!("Verteiler {verteiler} gibt es nicht."))?;
                kennwert_setzen(&mut v.bemessung, *kennwert, beleg);
                format!("{} · {}", v.name, kennworte(*kennwert, beleg))
            }
            Self::BelastbarkeitSetzen {
                kreis,
                querschnitt,
                beleg,
            } => {
                neu.kreise
                    .get_mut(kreis)
                    .ok_or_else(|| format!("{} gibt es nicht.", kreisname(*kreis)))?
                    .bemessung
                    .stufe_setzen(*querschnitt, beleg.clone());
                let text = beleg.as_ref().map_or_else(
                    || "offen".to_string(),
                    |b| format!("{} A aus {}", unveraendert(b.wert), b.text()),
                );
                format!(
                    "{} · Belastbarkeit bei {} mm² {text}",
                    kreisname(*kreis),
                    unveraendert(*querschnitt)
                )
            }
            Self::OrganSetzen { stelle, angabe } => {
                // Der Bemessungsfehlerstrom eines gemeinsamen Geräts gehört
                // nicht zu diesem Organ (ELT-09).
                let gemeinsam = match stelle {
                    Stelle::Kreis(nr) => alt.kreis(*nr)?.fehlerstromgeraet.is_some(),
                    Stelle::Verteiler(_) => false,
                };
                let (b, wo) = neu.bemessung_mut(*stelle)?;
                let fehlerstrom = gemeinsam
                    .then(|| b.kennwerte.remove(&Kennwert::Fehlerstrom))
                    .flatten();
                let verworfen = b.organ_setzen(angabe.clone());
                b.kennwerte
                    .extend(fehlerstrom.map(|f| (Kennwert::Fehlerstrom, f)));
                let folge = if verworfen {
                    ". Die Gerätedaten des bisherigen Organs wurden zurückgenommen"
                } else {
                    ""
                };
                format!("{wo} · Schutzorgan {}{folge}", benannt(angabe))
            }
            Self::FehlerstromAusnahme { kreis, angabe } => {
                let (b, wo) = neu.bemessung_mut(Stelle::Kreis(*kreis))?;
                b.ohne_fehlerstrom = angabe.clone();
                format!("{wo} · Ausnahme vom Fehlerstromschutz {}", benannt(angabe))
            }
            Self::SelektivitaetSetzen { stelle, beleg } => {
                let grenze = match beleg {
                    None => None,
                    Some(b) => {
                        let (vor, nach) = alt
                            .organpaar(*stelle)
                            .ok_or("Zuerst das Schutzorgan hier und in der Zuleitung eintragen.")?;
                        Some(Selektivitaet {
                            grenze: b.clone(),
                            vor,
                            nach,
                        })
                    }
                };
                let (b, wo) = neu.bemessung_mut(*stelle)?;
                b.selektivitaet = grenze;
                let text = beleg.as_ref().map_or_else(
                    || "offen".to_string(),
                    |b| format!("{} A aus {}", unveraendert(b.wert), b.text()),
                );
                format!("{wo} · Selektivitätsgrenze {text}")
            }
            Self::VerteilerWechseln { kreis, verteiler } => {
                let k = alt.kreis(*kreis)?;
                let v = alt
                    .verteiler
                    .get(verteiler)
                    .ok_or_else(|| format!("Verteiler {verteiler} gibt es nicht."))?;
                if k.verteiler == *verteiler {
                    return Err(format!(
                        "{} liegt bereits an „{}“.",
                        kreisname(*kreis),
                        v.name
                    ));
                }
                // Dieselbe Operation wie das Ändern des Stromkreises.
                let (stand, text) = Self::KreisSetzen {
                    kreis: *kreis,
                    name: k.name.clone(),
                    verteiler: *verteiler,
                    phase: k.phase,
                }
                .anwenden(alt, m)?;
                return Ok((stand, format!("An „{}“ gelegt: {text}", v.name)));
            }
            Self::FehlerstromschutzSetzen {
                verteiler,
                geraet,
                angabe,
            } => neu.fehlerstromschutz_setzen(*verteiler, *geraet, angabe)?,
            Self::FehlerstromschutzZuordnen { kreise, geraet } => {
                neu.fehlerstromschutz_zuordnen(kreise, *geraet)?
            }
            Self::KlemmenVergeben {
                kreise,
                leiste,
                neutralleiter,
                schutzleiter,
            } => neu.klemmen_vergeben(kreise, *leiste, *neutralleiter, *schutzleiter)?,
            Self::KlemmenSetzen {
                kreis,
                leiste,
                nummern,
            } => neu.klemmen_setzen(*kreis, *leiste, nummern)?,
            Self::NetzformSetzen {
                verteiler,
                netzform,
            } => {
                let (netz, wo) = neu.netz_mut(*verteiler)?;
                netz.netzform = netzform.clone();
                let text = netzform.as_ref().map_or_else(
                    || "ohne eigene Angabe".to_string(),
                    |n| {
                        let (quelle, stand) = (n.quelle.trim(), n.stand.trim());
                        format!("{} aus {quelle} · {stand}", n.form.titel())
                    },
                );
                format!("{wo} · Netzform {text}")
            }
            Self::ZaehlerSetzen { verteiler, angabe } => {
                let (netz, wo) = neu.netz_mut(*verteiler)?;
                netz.zaehler = angabe.clone();
                format!("{wo} · Zähler {}", benannt(angabe))
            }
            Self::UeberspannungsschutzSetzen { verteiler, schutz } => {
                let (netz, wo) = neu.netz_mut(*verteiler)?;
                netz.ueberspannung = schutz.clone();
                let text = match schutz {
                    None => "offen".into(),
                    Some(Ueberspannungsschutz::Ohne { angabe }) => {
                        format!("entfällt, {} aus {}", angabe.text.trim(), angabe.herkunft())
                    }
                    Some(Ueberspannungsschutz::Geraet { angabe, schaltung }) => format!(
                        "{} aus {}, Schaltung {}",
                        angabe.text.trim(),
                        angabe.herkunft(),
                        schaltung.map_or("offen", Schaltung::titel)
                    ),
                };
                format!("{wo} · Überspannungsschutz {text}")
            }
            Self::ZuleitungSetzen { verteiler, leitung } => {
                let (netz, wo) = neu.netz_mut(*verteiler)?;
                netz.zuleitung = leitung.clone();
                let flaeche = leitung.querschnitt.as_ref();
                format!(
                    "{wo} · Zuleitung Typ {}, Querschnitt {}",
                    benannt(&leitung.typ),
                    flaeche.map_or_else(
                        || "offen".to_string(),
                        |b| format!("{} aus {}", mit_einheit(b.wert, "mm²"), b.text())
                    )
                )
            }
            Self::ZuleitungKlemmen {
                verteiler,
                ende,
                leiste,
            } => neu.zuleitung_klemmen(*verteiler, *ende, *leiste)?,
            Self::ZuleitungAnschliessen {
                verteiler,
                ende,
                anschluss,
            } => neu.zuleitung_anschliessen(*verteiler, *ende, anschluss)?,
            Self::PlanFesthalten {} => {
                let plan = stromlauf::Stromlaufplan::neu(alt, m)?;
                if let Some(b) = plan.widersprueche().next() {
                    return Err(format!("Zuerst den Widerspruch klären: {}", b.text));
                }
                let stand = plan.stand(m);
                let text = format!(
                    "Stromlaufplan mit Stand {} festgehalten, {} offene Punkte",
                    stand.stand,
                    plan.befunde.len()
                );
                if alt.planstand.as_ref() == Some(&stand) {
                    return Err("Dieser Stand ist bereits festgehalten.".into());
                }
                neu.planstand = Some(stand);
                text
            }
        };
        if neu == *alt {
            return Err("Die Elektroverteilung ist unverändert.".into());
        }
        neu.pruefe()?;
        Ok((neu, text))
    }

    /// Mehrere Vorgänge nacheinander. Scheitert einer, gilt keiner.
    pub fn alle(liste: &[Self], alt: &Elektro, m: &Modellstand) -> R<(Elektro, String)> {
        if liste.is_empty() {
            return Err("Kein Vorgang der Elektroverteilung.".into());
        }
        let mut stand = alt.clone();
        let mut texte = Vec::new();
        for v in liste {
            let (neu, text) = v.anwenden(&stand, m)?;
            stand = neu;
            texte.push(text);
        }
        Ok((stand, texte.join(" · ")))
    }
}

fn benannt(a: &Option<Angabe>) -> String {
    a.as_ref().map_or_else(
        || "offen".into(),
        |a| format!("{} aus {}", a.text.trim(), a.herkunft()),
    )
}
fn kennwert_setzen(b: &mut Bemessung, kw: Kennwert, beleg: &Option<Beleg>) {
    match beleg {
        Some(neu) => b.kennwerte.insert(kw, neu.clone()),
        None => b.kennwerte.remove(&kw),
    };
}
fn kennworte(kw: Kennwert, beleg: &Option<Beleg>) -> String {
    let m = kw.merkmal();
    beleg.as_ref().map_or_else(
        || format!("{} zurückgenommen", m.titel),
        |b| {
            format!(
                "{} {} aus {}",
                m.titel,
                mit_einheit(b.wert, m.einheit),
                b.text()
            )
        },
    )
}
/// Die Belastbarkeit gilt nur für den Leitungstyp und die Verlegeart, zu
/// denen sie eingetragen wurde. Bei einem Wechsel wird sie zurückgenommen.
fn belastbarkeit_verwerfen(
    e: &mut Elektro,
    nr: u16,
    alt: &Option<Angabe>,
    neu: &Option<Angabe>,
) -> &'static str {
    let gewechselt = alt
        .as_ref()
        .is_some_and(|a| neu.as_ref().is_none_or(|n| n.text.trim() != a.text.trim()));
    match e.kreise.get_mut(&nr) {
        Some(k) if gewechselt && !k.bemessung.belastbarkeit.is_empty() => {
            k.bemessung.belastbarkeit.clear();
            ". Die bisherige Belastbarkeit gilt nicht mehr und wurde zurückgenommen"
        }
        _ => "",
    }
}
fn leitung_von(e: &mut Elektro, nr: u16) -> R<&mut Leitung> {
    e.kreise
        .get_mut(&nr)
        .map(|k| &mut k.leitung)
        .ok_or_else(|| format!("{} gibt es nicht.", kreisname(nr)))
}

fn beleg(wert: f64, quelle: &str, stand: &str) -> Beleg {
    Beleg {
        wert,
        quelle: quelle.trim().into(),
        stand: stand.trim().into(),
    }
}
fn nicht_leer(liste: &[String]) -> R<&[String]> {
    if liste.is_empty() {
        return Err("Mindestens einen Verbraucher wählen.".into());
    }
    Ok(liste)
}
fn zuordnung<'a>(e: &'a mut Elektro, m: &Modellstand, key: &str) -> R<&'a mut Zuordnung> {
    e.verbraucher
        .get_mut(key)
        .ok_or_else(|| format!("{} · Zuerst einem Stromkreis zuordnen.", name_von(m, key)))
}

/// Zulässige eigene Phase eines Verbrauchers im Stromkreis.
fn eigene_phase(nr: u16, kreis: Option<Phase>, wunsch: Option<Phase>) -> R<Option<Phase>> {
    match (kreis, wunsch) {
        (Some(Phase::Drehstrom), w) => Ok(w),
        (_, None) => Ok(None),
        (Some(p), Some(w)) if p == w => Ok(None),
        (Some(p), Some(Phase::Drehstrom)) => Err(format!(
            "{} liegt nur an {}. Ein Drehstromverbraucher braucht einen Drehstromkreis.",
            kreisname(nr),
            p.titel()
        )),
        (Some(p), Some(w)) => Err(format!(
            "{} liegt an {}, nicht an {}.",
            kreisname(nr),
            p.titel(),
            w.titel()
        )),
        (None, Some(_)) => Err(format!("Zuerst die Phase von {} festlegen.", kreisname(nr))),
    }
}

/// Eigene Phasen beim Wechsel der Kreisphase nachführen. Widersprüche werden
/// abgelehnt, damit keine Last stillschweigend die Phase wechselt.
fn phase_wechseln(
    e: &mut Elektro,
    m: &Modellstand,
    nr: u16,
    alt: Option<Phase>,
    neu: Option<Phase>,
) -> R<()> {
    if alt == neu {
        return Ok(());
    }
    let mut widerspruch = Vec::new();
    for (key, z) in e.verbraucher.iter_mut().filter(|(_, z)| z.kreis == nr) {
        if neu == Some(Phase::Drehstrom) {
            // Bisherige Kreisphase als eigene Phase erhalten.
            z.phase = alt;
        } else if z.phase.is_some() && z.phase != neu {
            widerspruch.push(name_von(m, key).to_string());
        } else {
            z.phase = None;
        }
    }
    if widerspruch.is_empty() {
        return Ok(());
    }
    let rest = widerspruch.len().saturating_sub(3);
    widerspruch.truncate(3);
    Err(format!(
        "{} · Zuerst die Phase ändern bei {}{}.",
        kreisname(nr),
        widerspruch.join(", "),
        if rest > 0 {
            format!(" und {rest} weiteren")
        } else {
            String::new()
        }
    ))
}

fn aus_modell(e: &mut Elektro, m: &Modellstand) -> String {
    let vorher = (e.verteiler.len(), e.kreise.len());
    let naechste = |e: &Elektro| e.verteiler.keys().next_back().map_or(1, |k| k + 1);
    for (&punkt, z) in &m.zentralen {
        if e.verteiler.values().any(|v| v.netzpunkt == Some(punkt)) {
            continue;
        }
        let id = naechste(e);
        let name = if text_ok(&z.name, 64) {
            z.name.trim().to_string()
        } else {
            format!("Verteiler {id}")
        };
        e.verteiler.insert(id, Verteiler::neu(name, Some(punkt)));
    }
    let mut neu = 0;
    let mut frei = 0;
    for (key, v) in &m.verbraucher {
        if e.verbraucher.contains_key(key) {
            continue;
        }
        let Some(nr) = v.strang.filter(|n| (1..=999).contains(n)) else {
            frei += 1;
            continue;
        };
        // Der Weg im Netz bestimmt den Verteiler. Ohne Weg ist er nur bei
        // einem einzigen Verteiler eindeutig.
        let am_weg = v.zentrale.and_then(|p| {
            e.verteiler
                .iter()
                .find(|(_, x)| x.netzpunkt == Some(p))
                .map(|(&id, _)| id)
        });
        if let Some(k) = e.kreise.get(&nr) {
            if am_weg.is_some_and(|id| id != k.verteiler) {
                frei += 1;
                continue;
            }
        } else {
            let verteiler = match am_weg {
                Some(id) => id,
                None if e.verteiler.is_empty() => {
                    e.verteiler
                        .insert(1, Verteiler::neu("Verteiler 1".into(), None));
                    1
                }
                None if e.verteiler.len() == 1 => *e.verteiler.keys().next().unwrap(),
                None => {
                    frei += 1;
                    continue;
                }
            };
            e.kreise.insert(
                nr,
                Stromkreis {
                    name: format!("Stromkreis {nr:02}"),
                    verteiler,
                    phase: None,
                    gleichzeitigkeit: None,
                    leitung: Leitung::default(),
                    bemessung: Bemessung::default(),
                    fehlerstromgeraet: None,
                    klemmen: Klemmen::default(),
                },
            );
        }
        e.verbraucher.insert(
            key.clone(),
            Zuordnung {
                kreis: nr,
                phase: None,
                leistung: None,
                faktor: None,
            },
        );
        neu += 1;
    }
    format!(
        "Aus dem Modell: {} Verteiler, {} Stromkreise und {neu} Verbraucher ergänzt, {frei} ohne eindeutigen Stromkreis",
        e.verteiler.len() - vorher.0,
        e.kreise.len() - vorher.1
    )
}
