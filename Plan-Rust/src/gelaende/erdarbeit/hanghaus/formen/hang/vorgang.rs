//! LAND-05 · Gemeinsame Fachoperation für die Hand und den KI-Agenten.
use super::*;

/// Vorhandener Geländepunkt oder ein Ort, an dem einer entsteht.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub(in super::super) enum Ecke {
    Punkt(String),
    Ort([f64; 2]),
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(in super::super) enum Vorgang {
    /// Legt einen Anschluss an oder ersetzt den gleichnamigen.
    AnschlussSetzen {
        name: String,
        anschluss: Art,
        punkte: Vec<Ecke>,
        /// Höhe des Bauteils über dem EG.
        #[serde(default)]
        bauteil: Option<f64>,
        /// Ohne Angabe behält das Gelände seine Höhe und folgt ab jetzt dem EG.
        #[serde(default)]
        kopplung: Option<Kopplung>,
        #[serde(default)]
        gefaelle: Option<f64>,
    },
    AnschlussEntfernen {
        name: String,
    },
    LageAendern {
        #[serde(default)]
        variante: Option<String>,
        anschluss: String,
        #[serde(default)]
        kopplung: Option<Kopplung>,
        #[serde(default)]
        gefaelle: Option<f64>,
        /// Meter zur bisherigen Höhe.
        #[serde(default)]
        dz: Option<f64>,
    },
    UebergangSetzen {
        von: String,
        nach: String,
        #[serde(default)]
        hoechstens: Option<f64>,
    },
    UebergangEntfernen {
        von: String,
        nach: String,
    },
    PunkteSperren {
        punkte: Vec<String>,
    },
    PunkteFreigeben {
        punkte: Vec<String>,
    },
    VarianteAnlegen {
        name: String,
        #[serde(default)]
        vorlage: Option<String>,
    },
    VarianteWaehlen {
        name: String,
    },
    VarianteUmbenennen {
        name: String,
        neu: String,
    },
    VarianteEntfernen {
        name: String,
    },
    /// Hebt das EG. Anschlüsse am Haus folgen, soweit `folgen` nichts anderes
    /// sagt. Die übrigen behalten ihre Höhe im Gelände.
    EgHeben {
        #[serde(default)]
        variante: Option<String>,
        dz: f64,
        #[serde(default)]
        folgen: Option<Vec<String>>,
    },
    /// Löst alle Kopplungen. Die Höhen bleiben als Versatz der Punkte stehen.
    AnschluesseAufheben {},
}

fn liste(v: &[String]) -> String {
    if v.is_empty() {
        "keiner".into()
    } else {
        v.join(", ")
    }
}
fn vorzeichen(x: f64) -> String {
    let s = netz::meter(x);
    if x > 0.005 {
        format!("+{s}")
    } else {
        s
    }
}
impl Hang {
    fn welche(&self, name: &Option<String>) -> R<usize> {
        name.as_ref().map_or(Ok(self.aktiv), |n| self.variante_mit(n))
    }
}
impl Kopplung {
    pub(in super::super) fn text(self) -> String {
        match self {
            Self::Haus { versatz } => format!("EG {} m", vorzeichen(versatz)),
            Self::Fest { hoehe } => format!("fest auf {} m", netz::meter(hoehe)),
            Self::Unveraendert {} => "bleibt".into(),
        }
    }
}
impl Forms {
    fn ecken(&mut self, s: &Study, ecken: &[Ecke]) -> R<Vec<usize>> {
        ecken
            .iter()
            .map(|e| match e {
                Ecke::Punkt(c) => Self::finde(s, c),
                Ecke::Ort(o) => {
                    let p = netz::punkte(&[*o])?[0];
                    match self.fang(s, p) {
                        Some(k) => Ok(k),
                        None => self.neuer_punkt(s, "AN", p, None),
                    }
                }
            })
            .collect()
    }
    /// Seiten eines Anschlusses, die noch keine Bruchkante haben, erzwingen.
    /// Sonst könnte ein Dreieck die Ecke abschneiden.
    fn seiten_sichern(&mut self, s: &Study, a: &Anschluss) -> R<()> {
        if a.punkte.len() < 2 {
            return Ok(());
        }
        let t = &s.surface;
        let zwang = t.zwangskanten();
        for e in a.kanten() {
            let da = e.iter().all(|&k| k < s.ansprechbar)
                && t.elementar(&[e], t.points.len())
                    .iter()
                    .all(|&[a, b]| zwang.contains(&(a.min(b), a.max(b))));
            let schon = self.edges.iter().any(|q| *q == e || *q == [e[1], e[0]]);
            if !da && !schon {
                self.kante(s, e, |_| false)
                    .map_err(|m| format!("{} · {m}", a.name))?;
            }
        }
        Ok(())
    }
    fn vorgang(&self, s: &Study, v: &Vorgang) -> R<(Self, String)> {
        let mut f = self.clone();
        let mut h = *f.hang.take().ok_or("Es gibt noch keine Anschlüsse.")?;
        let text = match v {
            Vorgang::AnschlussSetzen {
                name,
                anschluss: art,
                punkte,
                bauteil,
                kopplung,
                gefaelle,
            } => {
                let ids = f.ecken(s, punkte)?;
                if ids.is_empty() {
                    return Err("Mindestens einen Geländepunkt angeben.".into());
                }
                let a = Anschluss {
                    name: name.trim().into(),
                    art: *art,
                    punkte: ids,
                    bauteil: *bauteil,
                };
                f.seiten_sichern(s, &a)?;
                let v = h.variante().clone();
                let kante = a.kante();
                let z = kante.map(|k| f.hoehe(s, k));
                let z = (z[0] + z[1]) / 2.;
                let fest = kante
                    .iter()
                    .any(|&k| k < s.ansprechbar && !movable(&s.surface, k));
                let alt = h.anschluss(&a.name).ok();
                let bisher = alt.map(|i| v.lagen[i]);
                let kopplung = match (kopplung, bisher) {
                    (Some(k), _) => *k,
                    (None, Some(l)) => l.kopplung,
                    (None, None) if fest || *art == Art::Strasse => Kopplung::Unveraendert {},
                    (None, None) => Kopplung::Haus {
                        versatz: mm(z - v.eg),
                    },
                };
                let gefaelle = match (gefaelle, bisher) {
                    (Some(g), _) => *g,
                    (None, Some(l)) => l.gefaelle,
                    (None, None) => f.vorhandenes_gefaelle(s, &a, z),
                };
                let lage = Lage { kopplung, gefaelle };
                let text = format!(
                    "{} „{}“ mit {} {} · {}",
                    art.titel(),
                    a.name,
                    a.punkte.len(),
                    if a.punkte.len() == 1 {
                        "Punkt"
                    } else {
                        "Punkten"
                    },
                    kopplung.text()
                );
                match alt {
                    Some(i) => {
                        h.anschluesse[i] = a;
                        let k = h.aktiv;
                        h.varianten[k].lagen[i] = lage;
                    }
                    None => {
                        h.anschluesse.push(a);
                        for v in &mut h.varianten {
                            v.lagen.push(lage);
                        }
                    }
                }
                text
            }
            Vorgang::AnschlussEntfernen { name } => {
                let i = h.anschluss(name)?;
                h.anschluesse.remove(i);
                for v in &mut h.varianten {
                    v.lagen.remove(i);
                }
                h.uebergaenge.retain(|u| u.von != i && u.nach != i);
                for k in h
                    .uebergaenge
                    .iter_mut()
                    .flat_map(|u| [&mut u.von, &mut u.nach])
                {
                    if *k > i {
                        *k -= 1;
                    }
                }
                format!("Anschluss „{name}“ entfernt")
            }
            Vorgang::LageAendern {
                variante,
                anschluss,
                kopplung,
                gefaelle,
                dz,
            } => {
                let (i, j) = (h.welche(variante)?, h.anschluss(anschluss)?);
                if kopplung.is_none() && gefaelle.is_none() && dz.is_none() {
                    return Err("Kopplung, Gefälle oder Höhenänderung angeben.".into());
                }
                let l = &mut h.varianten[i].lagen[j];
                if let Some(k) = kopplung {
                    l.kopplung = *k;
                }
                if let Some(g) = gefaelle {
                    l.gefaelle = *g;
                }
                if let Some(dz) = dz {
                    match &mut l.kopplung {
                        Kopplung::Haus { versatz: z } | Kopplung::Fest { hoehe: z } => {
                            *z = mm(*z + dz)
                        }
                        Kopplung::Unveraendert {} => {
                            return Err(format!("„{anschluss}“ bleibt auf seiner Höhe. Zuerst an das Haus koppeln oder eine feste Höhe angeben."))
                        }
                    }
                }
                let l = *l;
                format!(
                    "„{anschluss}“ in „{}“ · {} · Gefälle {} %",
                    h.varianten[i].name,
                    l.kopplung.text(),
                    netz::meter(l.gefaelle)
                )
            }
            Vorgang::UebergangSetzen {
                von,
                nach,
                hoechstens,
            } => {
                let u = Uebergang {
                    von: h.anschluss(von)?,
                    nach: h.anschluss(nach)?,
                    hoechstens: *hoechstens,
                };
                h.uebergaenge
                    .retain(|q| [q.von, q.nach] != [u.von, u.nach] && [q.nach, q.von] != [u.von, u.nach]);
                h.uebergaenge.push(u);
                format!("Übergang „{von}“ → „{nach}“ mit gleichmäßigem Gefälle")
            }
            Vorgang::UebergangEntfernen { von, nach } => {
                let (a, b) = (h.anschluss(von)?, h.anschluss(nach)?);
                let n = h.uebergaenge.len();
                h.uebergaenge
                    .retain(|q| [q.von, q.nach] != [a, b] && [q.nach, q.von] != [a, b]);
                if n == h.uebergaenge.len() {
                    return Err(format!("Zwischen „{von}“ und „{nach}“ gibt es keinen Übergang."));
                }
                format!("Übergang „{von}“ → „{nach}“ entfernt")
            }
            Vorgang::PunkteSperren { punkte } => {
                if punkte.is_empty() {
                    return Err("Mindestens einen Geländepunkt angeben.".into());
                }
                for c in punkte {
                    let k = Self::finde(s, c)?;
                    if !movable(&s.surface, k) {
                        return Err(format!(
                            "{c} liegt auf der Grundstücksgrenze und bleibt ohnehin fest."
                        ));
                    }
                    h.gesperrt.insert(k, s.surface.points[k].z);
                }
                format!("Höhe gesperrt: {}", liste(punkte))
            }
            Vorgang::PunkteFreigeben { punkte } => {
                for c in punkte {
                    if h.gesperrt.remove(&Self::finde(s, c)?).is_none() {
                        return Err(format!("{c} ist nicht gesperrt."));
                    }
                }
                if punkte.is_empty() {
                    return Err("Mindestens einen Geländepunkt angeben.".into());
                }
                format!("Höhe freigegeben: {}", liste(punkte))
            }
            Vorgang::VarianteAnlegen { name, vorlage } => {
                let i = h.welche(vorlage)?;
                let v = Variante {
                    name: name.trim().into(),
                    ..h.varianten[i].clone()
                };
                let aus = h.varianten[i].name.clone();
                h.varianten.push(v);
                h.aktiv = h.varianten.len() - 1;
                format!("Variante „{name}“ aus „{aus}“ angelegt und gewählt")
            }
            Vorgang::VarianteWaehlen { name } => {
                h.aktiv = h.variante_mit(name)?;
                format!("Variante „{name}“ gewählt")
            }
            Vorgang::VarianteUmbenennen { name, neu } => {
                let i = h.variante_mit(name)?;
                h.varianten[i].name = neu.trim().into();
                format!("Variante „{name}“ heißt jetzt „{neu}“")
            }
            Vorgang::VarianteEntfernen { name } => {
                let i = h.variante_mit(name)?;
                if h.varianten.len() == 1 {
                    return Err("Eine Variante muss bleiben.".into());
                }
                h.varianten.remove(i);
                if h.aktiv == i {
                    h.aktiv = 0;
                } else if h.aktiv > i {
                    h.aktiv -= 1;
                }
                format!("Variante „{name}“ entfernt")
            }
            Vorgang::EgHeben {
                variante,
                dz,
                folgen,
            } => {
                if !dz.is_finite() || dz.abs() > 10. || dz.abs() < GLEICH {
                    return Err("Höhenänderung des EG bis ±10 m angeben.".into());
                }
                let i = h.welche(variante)?;
                let folgen = folgen
                    .as_ref()
                    .map(|v| v.iter().map(|n| h.anschluss(n)).collect::<R<HashSet<_>>>())
                    .transpose()?;
                let namen = h
                    .anschluesse
                    .iter()
                    .map(|a| a.name.clone())
                    .collect::<Vec<_>>();
                let v = &mut h.varianten[i];
                let alt = v.eg;
                v.eg = mm(v.eg + dz);
                let (mut mit, mut stehen) = (vec![], vec![]);
                for (j, l) in v.lagen.iter_mut().enumerate() {
                    let folgt = folgen.as_ref().is_none_or(|f| f.contains(&j));
                    match &mut l.kopplung {
                        Kopplung::Haus { .. } if folgt => mit.push(namen[j].clone()),
                        Kopplung::Haus { versatz } => {
                            *versatz = mm(*versatz - (v.eg - alt));
                            stehen.push(namen[j].clone());
                        }
                        _ if folgt && folgen.is_some() => {
                            return Err(format!(
                                "„{}“ ist nicht an das Haus gekoppelt und kann nicht folgen.",
                                namen[j]
                            ))
                        }
                        _ => stehen.push(namen[j].clone()),
                    }
                }
                format!(
                    "EG in „{}“ von {} auf {} m · es folgen: {} · Höhe behalten: {}",
                    v.name,
                    netz::meter(alt),
                    netz::meter(v.eg),
                    liste(&mit),
                    liste(&stehen)
                )
            }
            Vorgang::AnschluesseAufheben {} => {
                let ohne = f.alter(s.grund.clone(), false)?;
                for k in 0..s.ansprechbar {
                    let dz = s.surface.points[k].z - ohne.points[k].z;
                    if dz.abs() >= GLEICH {
                        f.hebe(k, (dz * 1000.).round() as i32)?;
                    }
                }
                return Ok((
                    f,
                    "Kopplungen aufgehoben, die Höhen bleiben stehen".to_owned(),
                ));
            }
        };
        f.hang = Some(Box::new(h));
        Ok((f, text))
    }
    /// Gefälle, das eine Fläche bereits hat, am entferntesten Punkt gemessen.
    fn vorhandenes_gefaelle(&self, s: &Study, a: &Anschluss, z: f64) -> f64 {
        let kante = a.kante().map(|k| self.stelle(s, k));
        a.punkte
            .iter()
            .map(|&k| (lot(self.stelle(s, k), kante), self.hoehe(s, k)))
            .max_by(|x, y| x.0.total_cmp(&y.0))
            .filter(|(d, _)| *d > 0.05)
            .map_or(0., |(d, tief)| (((z - tief) / d * 1e4).round() / 100.).clamp(-50., 50.))
    }
}
impl Study {
    /// Führt einen Vorgang mit Netz, Bearbeitungsgrenze und Folgen aus.
    /// Gemeinsamer Weg von Hand und Agent.
    pub(in super::super) fn koppeln(
        &self,
        base: &Site,
        forms: &Forms,
        v: &Vorgang,
    ) -> R<(Forms, Self, String, netz::Wirkung)> {
        let aufheben = matches!(v, Vorgang::AnschluesseAufheben {});
        if aufheben && (self.site.datum - base.datum).abs() > 1e-9 {
            return Err("Die neue EG-Höhe zuerst übernehmen. Danach lassen sich die Kopplungen aufheben.".into());
        }
        let mut anfang = None;
        if forms.hang.is_none() && !aufheben {
            let mut f = forms.clone();
            let ohne_raster = self.hill && forms.raster_geloest();
            f.hang = Some(Box::new(Hang::neu(self.site.datum, ohne_raster)));
            let s = Self::prepare(base, &f)?;
            anfang = Some((f, s));
        }
        let (f, s) = anfang.as_ref().map_or((forms, self), |(f, s)| (f, s));
        let (neu, text) = f.vorgang(s, v)?;
        let studie = Self::prepare(base, &neu)?;
        let wirkung = netz::bewacht(self, &studie)?;
        Ok((neu, studie, text, wirkung))
    }
    /// Mehrere Vorgänge nacheinander. Schlägt einer fehl, gilt keiner.
    pub(in super::super) fn koppeln_alle(
        &self,
        base: &Site,
        forms: &Forms,
        alle: &[Vorgang],
    ) -> R<(Forms, Self, Vec<String>)> {
        let mut texte = vec![];
        let mut stand: Option<(Forms, Self)> = None;
        for (i, v) in alle.iter().enumerate() {
            let (f, s) = stand.as_ref().map_or((forms, self), |(f, s)| (f, s));
            let (f, s, text, _) = s.koppeln(base, f, v).map_err(|e| {
                if alle.len() > 1 {
                    format!("Schritt {} · {e}", i + 1)
                } else {
                    e
                }
            })?;
            texte.push(text);
            stand = Some((f, s));
        }
        let (f, s) = stand.ok_or("Mindestens einen Vorgang angeben.")?;
        Ok((f, s, texte))
    }
}
