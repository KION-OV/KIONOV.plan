//! Texteingaben des Fensters und ihr Weg zum [`Vorgang`]. Drücke stehen im
//! Fenster in kPa, gespeichert wird in Pa. Ohne Quelle entsteht kein Vorgang.
use super::*;

/// Zahl mit Komma. Ein Punkt wird abgelehnt, weil „1.200“ sonst als 1,2
/// gelesen würde.
pub(super) fn lesen(t: &str, was: &str) -> R<f64> {
    let t = t.trim();
    if t.is_empty() {
        return Err(format!("{was} eingeben."));
    }
    if t.contains('.') {
        return Err(format!(
            "{was} mit Komma und ohne Tausenderpunkt eingeben, etwa 1200 oder 42,5."
        ));
    }
    t.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("{was} als Zahl eingeben."))
}
/// Ungerundet, damit ein erneutes Lesen denselben Wert ergibt.
pub(super) fn eingabetext(v: f64) -> String {
    v.to_string().replace('.', ",")
}
/// kPa in Pa ohne Rest aus der Binärdarstellung.
fn kpa_lesen(t: &str, was: &str) -> R<f64> {
    Ok((lesen(t, was)? * 1e9).round() / 1e6)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Quellfelder {
    pub titel: String,
    pub stand: String,
    pub fundstelle: String,
}
impl Quellfelder {
    pub fn von(q: &Quelle) -> Self {
        Self {
            titel: q.titel.clone(),
            stand: q.stand.clone(),
            fundstelle: q.fundstelle.clone(),
        }
    }
    pub fn leer(&self) -> bool {
        *self == Self::default()
    }
    pub(super) fn quelle(&self, was: &str) -> R<Quelle> {
        let q = Quelle {
            titel: self.titel.trim().into(),
            stand: self.stand.trim().into(),
            fundstelle: self.fundstelle.trim().into(),
        };
        q.pruefe(was)?;
        Ok(q)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Wertfeld {
    pub wert: String,
    pub quelle: Quellfelder,
}
impl Wertfeld {
    fn von(a: Option<&Angabe>, teiler: f64) -> Self {
        a.map(|a| Self {
            wert: eingabetext(a.wert / teiler),
            quelle: Quellfelder::von(&a.quelle),
        })
        .unwrap_or_default()
    }
    fn kpa(&self, was: &str) -> R<Angabe> {
        Ok(Angabe {
            wert: kpa_lesen(&self.wert, &format!("{was} in kPa"))?,
            quelle: self.quelle.quelle(was)?,
        })
    }
}

/// Einzelwiderstand (Beiwert, Anzahl) oder Gerät (l/h, kPa).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Teil {
    pub bezeichnung: String,
    pub werte: [String; 2],
    pub quelle: Quellfelder,
}

/// Was gerade bearbeitet wird.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Ziel {
    Versorgung(u16),
    Strecke(u16, u32),
    Entnahme(u16, u32),
    /// Ohne Kennung ein neues Rohr.
    Rohr(Option<String>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Inhalt {
    /// Versorgungsdruck oder Mindestfließdruck in kPa.
    pub druck: Wertfeld,
    pub dichte: Wertfeld,
    /// Durchfluss in l/h.
    pub menge: Wertfeld,
    pub gleichzeitigkeit: String,
    pub objekt: Option<String>,
    /// Rohr einer Strecke.
    pub rohr: Option<String>,
    pub widerstaende: Vec<Teil>,
    pub geraete: Vec<Teil>,
    pub kennung: String,
    pub bezeichnung: String,
    pub innen: String,
    /// Durchfluss in l/h und Druckverlust in Pa/m.
    pub linie: Vec<[String; 2]>,
    /// Quelle der Kennlinie.
    pub quelle: Quellfelder,
}

#[derive(Default)]
pub(super) struct Felder {
    ziel: Option<Ziel>,
    pub inhalt: Inhalt,
    /// Texte nach dem Laden. Daran ist eine Änderung erkennbar.
    geladen: Inhalt,
    pub letzte: Option<Quelle>,
    pub fehler: Option<String>,
}

impl Felder {
    pub fn geaendert(&self) -> bool {
        self.inhalt != self.geladen
    }
    /// Aus dem aktuellen Stand füllen, sofern nichts eingetippt ist.
    pub fn nachladen(&mut self) {
        if !self.geaendert() {
            self.ziel = None;
        }
    }
    pub fn zuruecksetzen(&mut self) {
        self.inhalt = self.geladen.clone();
        self.fehler = None;
        self.ziel = None;
    }
    pub fn laden(&mut self, ziel: &Ziel, k: &Kennwerte, netz: &Netz) {
        if self.ziel.as_ref() == Some(ziel) {
            return;
        }
        self.ziel = Some(ziel.clone());
        self.inhalt = Inhalt::von(ziel, k, netz);
        self.geladen = self.inhalt.clone();
        self.fehler = None;
    }

    /// Geänderte Angaben als Vorgänge. Unveränderte bleiben außen vor.
    pub fn vorgaenge(&self, k: &Kennwerte, netz: &Netz) -> R<Vec<Vorgang>> {
        let (i, alt) = (&self.inhalt, &self.geladen);
        let Some(ziel) = self.ziel.as_ref().filter(|_| self.geaendert()) else {
            return Err("Keine geänderte Angabe.".into());
        };
        Ok(match ziel {
            Ziel::Versorgung(strang) => vec![Vorgang::Versorgung {
                strang: *strang,
                druck: i.druck.kpa("Versorgungsdruck")?,
                dichte: Angabe {
                    wert: lesen(&i.dichte.wert, "Dichte in kg/m³")?,
                    quelle: i.dichte.quelle.quelle("Dichte")?,
                },
            }],
            Ziel::Strecke(strang, strecke) => vec![Vorgang::Strecke {
                strang: *strang,
                strecke: *strecke,
                angabe: i.strecke()?,
            }],
            Ziel::Rohr(alt) => {
                let kennung = alt.clone().unwrap_or_else(|| i.kennung.trim().to_string());
                if alt.is_none() && k.rohre.contains_key(&kennung) {
                    return Err(format!("Rohr {kennung} ist bereits angelegt."));
                }
                vec![Vorgang::Rohr {
                    kennung,
                    rohr: i.rohrdaten()?,
                }]
            }
            Ziel::Entnahme(strang, id) => {
                let (strang, entnahme) = (*strang, *id);
                let p = netz
                    .punkte
                    .get(id)
                    .ok_or_else(|| format!("Entnahmestelle {id} fehlt."))?;
                let mut v = Vec::new();
                if i.menge != alt.menge || i.gleichzeitigkeit != alt.gleichzeitigkeit {
                    let menge = lesen(&i.menge.wert, "Durchfluss in l/h")?;
                    let gleichzeitigkeit = lesen(&i.gleichzeitigkeit, "Gleichzeitigkeit")?;
                    let quelle = i.menge.quelle.quelle("Durchfluss")?;
                    // Nur die Quelle ist neu: Das Leitungsnetz bleibt, wie es ist.
                    v.push(
                        if p.menge == Some(menge) && p.gleichzeitigkeit == gleichzeitigkeit {
                            Vorgang::DurchflussBelegen {
                                strang,
                                entnahme,
                                quelle,
                            }
                        } else {
                            Vorgang::Durchfluss {
                                strang,
                                entnahme,
                                menge,
                                gleichzeitigkeit,
                                quelle,
                            }
                        },
                    );
                }
                if i.druck != alt.druck {
                    v.push(Vorgang::Mindestdruck {
                        strang,
                        entnahme,
                        druck: i.druck.kpa("Mindestfließdruck")?,
                    });
                }
                if i.objekt != alt.objekt {
                    v.push(Vorgang::ObjektZuordnen {
                        strang,
                        entnahme,
                        objekt: i.objekt.clone(),
                    });
                }
                v
            }
        })
    }
    /// Nach dem Vormerken gilt der neue Stand als geladen.
    pub fn abschliessen(&mut self, liste: &[Vorgang]) {
        if let Some(q) = liste.iter().rev().find_map(quelle_aus) {
            self.letzte = Some(q);
        }
        self.geladen = self.inhalt.clone();
        self.ziel = None;
        self.fehler = None;
    }
}

fn quelle_aus(v: &Vorgang) -> Option<Quelle> {
    match v {
        Vorgang::Versorgung { druck, .. } | Vorgang::Mindestdruck { druck, .. } => {
            Some(druck.quelle.clone())
        }
        Vorgang::Rohr { rohr, .. } => Some(rohr.quelle.clone()),
        Vorgang::Durchfluss { quelle, .. } | Vorgang::DurchflussBelegen { quelle, .. } => {
            Some(quelle.clone())
        }
        Vorgang::Strecke { angabe, .. } => angabe
            .geraete
            .last()
            .map(|g| g.quelle.clone())
            .or_else(|| angabe.widerstaende.last().map(|z| z.quelle.clone())),
        _ => None,
    }
}

impl Inhalt {
    fn von(ziel: &Ziel, k: &Kennwerte, netz: &Netz) -> Self {
        let mut i = Self::default();
        match ziel {
            Ziel::Versorgung(nr) => {
                if let Some(s) = k.straenge.get(nr) {
                    i.druck = Wertfeld::von(s.druck.as_ref(), 1000.);
                    i.dichte = Wertfeld::von(s.dichte.as_ref(), 1.);
                }
            }
            Ziel::Strecke(nr, id) => {
                let Some(a) = k.straenge.get(nr).and_then(|s| s.strecken.get(id)) else {
                    return i;
                };
                i.rohr = a.rohr.clone();
                i.widerstaende = a
                    .widerstaende
                    .iter()
                    .map(|z| Teil {
                        bezeichnung: z.bezeichnung.clone(),
                        werte: [eingabetext(z.zeta), z.anzahl.to_string()],
                        quelle: Quellfelder::von(&z.quelle),
                    })
                    .collect();
                i.geraete = a
                    .geraete
                    .iter()
                    .map(|g| Teil {
                        bezeichnung: g.bezeichnung.clone(),
                        werte: [eingabetext(g.menge), eingabetext(g.druck / 1000.)],
                        quelle: Quellfelder::von(&g.quelle),
                    })
                    .collect();
            }
            Ziel::Entnahme(nr, id) => {
                let Some(p) = netz.punkte.get(id) else {
                    return i;
                };
                i.menge.wert = p.menge.map(eingabetext).unwrap_or_default();
                i.gleichzeitigkeit = eingabetext(p.gleichzeitigkeit);
                let Some(a) = k.straenge.get(nr).and_then(|s| s.entnahmen.get(id)) else {
                    return i;
                };
                // Eine Quelle für andere Werte gilt hier nicht als Beleg.
                if let Some(b) = a.durchfluss.as_ref().filter(|b| b.passt(p)) {
                    i.menge.quelle = Quellfelder::von(&b.quelle);
                }
                i.druck = Wertfeld::von(a.mindestdruck.as_ref(), 1000.);
                i.objekt = a.objekt.clone();
            }
            Ziel::Rohr(kennung) => {
                let Some((kennung, r)) = kennung.as_ref().and_then(|x| k.rohre.get_key_value(x))
                else {
                    i.linie = vec![Default::default(); 2];
                    return i;
                };
                i.kennung = kennung.clone();
                i.bezeichnung = r.bezeichnung.clone();
                i.innen = eingabetext(r.innen);
                i.linie = r
                    .kennlinie
                    .iter()
                    .map(|p| [eingabetext(p.menge), eingabetext(p.gefaelle)])
                    .collect();
                i.quelle = Quellfelder::von(&r.quelle);
            }
        }
        i
    }

    fn strecke(&self) -> R<Streckenangabe> {
        let mut out = Streckenangabe {
            rohr: self.rohr.clone(),
            ..Default::default()
        };
        for t in &self.widerstaende {
            let was = t.name("Einzelwiderstand")?;
            out.widerstaende.push(Einzelwiderstand {
                bezeichnung: was.clone(),
                zeta: lesen(&t.werte[0], &format!("{was} · Widerstandsbeiwert"))?,
                anzahl: t.werte[1]
                    .trim()
                    .parse()
                    .map_err(|_| format!("{was} · Anzahl als ganze Zahl eingeben."))?,
                quelle: t.quelle.quelle(&was)?,
            });
        }
        for t in &self.geraete {
            let was = t.name("Gerät")?;
            out.geraete.push(Geraet {
                bezeichnung: was.clone(),
                menge: lesen(&t.werte[0], &format!("{was} · Bezugsdurchfluss in l/h"))?,
                druck: kpa_lesen(&t.werte[1], &format!("{was} · Druckverlust in kPa"))?,
                quelle: t.quelle.quelle(&was)?,
            });
        }
        Ok(out)
    }

    fn rohrdaten(&self) -> R<Rohr> {
        let mut kennlinie = Vec::new();
        for p in &self.linie {
            // Leere Zeilen sind noch keine Angabe.
            if p.iter().all(|t| t.trim().is_empty()) {
                continue;
            }
            kennlinie.push(Stuetzpunkt {
                menge: lesen(&p[0], "Kennlinie · Durchfluss in l/h")?,
                gefaelle: lesen(&p[1], "Kennlinie · Druckverlust in Pa/m")?,
            });
        }
        Ok(Rohr {
            bezeichnung: self.bezeichnung.trim().into(),
            innen: lesen(&self.innen, "Innendurchmesser in mm")?,
            kennlinie,
            quelle: self.quelle.quelle("Kennlinie")?,
        })
    }
}
impl Teil {
    fn name(&self, art: &str) -> R<String> {
        let t = self.bezeichnung.trim();
        if t.is_empty() {
            return Err(format!("{art} · Bezeichnung eingeben."));
        }
        Ok(t.into())
    }
}
