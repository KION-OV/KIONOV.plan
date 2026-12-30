//! HEI-04 bis HEI-06 und AUT-01 bis AUT-03 im editierbaren Netz.
//! Nur Eingaben werden gespeichert. Ansicht und Export rechnen aus demselben
//! aktuellen Entwurf, auch nach Rücknahme oder Wechsel eines Geräts.
use super::*;
mod formular;
mod pumpe;
mod rechnung;
use rechnung::{Betrieb, Verbraucher};

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Daten {
    quelle: String,
    erzeuger: BTreeMap<u16, Erzeuger>,
    regeln: Vec<Regel>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Erzeuger {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pumpe: String,
    kw: f64,
    minuten: u32,
    paare: BTreeMap<Id, Paar>,
    /// Widerstand pro Meter in Pa/(m³/h)²/m einschließlich anteiliger Formstücke.
    rohr: BTreeMap<Id, f64>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Paar {
    ruecklauf: Id,
    gang: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    ventil: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Geraet {
    id: Id,
    name: String,
    raum: String,
    ebene: String,
    medium: Service,
    rolle: Role,
}
impl Geraet {
    fn lesen(n: &Node, q: &Analysis) -> Option<Self> {
        Some(Self {
            id: n.id,
            name: n.name.clone(),
            raum: q.raum_id.get(&n.id)?.clone(),
            ebene: n.level.clone(),
            medium: n.s,
            rolle: n.role,
        })
    }
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Regel {
    zone: String,
    sensor: Option<Geraet>,
    aktor: Option<Geraet>,
    groesse: String,
    einheit: String,
    ist: String,
    soll: String,
    oberhalb: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vorher: Option<Box<Zuordnung>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Zuordnung {
    sensor: Geraet,
    aktor: Geraet,
    zone: String,
    groesse: String,
    einheit: String,
}

impl Regel {
    fn zuordnung(&self) -> Option<Box<Zuordnung>> {
        let sensor = self.sensor.as_ref()?;
        let aktor = self.aktor.as_ref()?;
        if sensor.id == aktor.id
            || [&self.zone, &self.groesse, &self.einheit]
                .iter()
                .any(|t| t.trim().is_empty())
        {
            return None;
        }
        Some(Box::new(Zuordnung {
            sensor: sensor.clone(),
            aktor: aktor.clone(),
            zone: self.zone.clone(),
            groesse: self.groesse.clone(),
            einheit: self.einheit.clone(),
        }))
    }

    fn vergleich(&self) -> Option<String> {
        let alt = self.vorher.as_ref()?;
        let mut aenderungen = Vec::new();
        if self.sensor.as_ref() != Some(&alt.sensor) {
            aenderungen.push("Sensor oder Raum");
        }
        if self.aktor.as_ref() != Some(&alt.aktor) {
            aenderungen.push("Aktor oder Raum");
        }
        if self.zone != alt.zone {
            aenderungen.push("Zone");
        }
        if self.groesse != alt.groesse {
            aenderungen.push("Messgröße");
        }
        if self.einheit != alt.einheit {
            aenderungen.push("Einheit");
        }
        Some(if aenderungen.is_empty() {
            "Zuordnung unverändert".into()
        } else {
            format!("Geändert · {}", aenderungen.join(", "))
        })
    }
}
impl Daten {
    pub(super) fn regeln_leer(&self) -> bool {
        self.regeln.is_empty()
    }
    pub(super) fn leer(&self) -> bool {
        self.quelle.is_empty() && self.erzeuger.is_empty() && self.regeln.is_empty()
    }
    pub(super) fn pruefen(&self) -> Result<(), String> {
        if self.quelle.len() > 512
            || self.regeln.len() > 2000
            || self.erzeuger.len() > 999
            || self.regeln.iter().any(|r| {
                [&r.zone, &r.groesse, &r.einheit, &r.ist, &r.soll]
                    .iter()
                    .any(|t| t.len() > 128)
                    || r.vorher.as_ref().is_some_and(|v| {
                        [&v.zone, &v.groesse, &v.einheit]
                            .iter()
                            .any(|t| t.len() > 128)
                    })
                    || [&r.sensor, &r.aktor]
                        .into_iter()
                        .flatten()
                        .chain(r.vorher.iter().flat_map(|alt| [&alt.sensor, &alt.aktor]))
                        .any(|g| {
                            g.name.len() > 256
                                || g.raum.len() > 512
                                || g.ebene.len() > 128
                                || g.id == 0
                        })
            })
            || self.erzeuger.iter().any(|(nr, e)| {
                !(1..=999).contains(nr)
                    || !e.kw.is_finite()
                    || e.paare.len() > 50000
                    || e.rohr.len() > 100000
                    || e.rohr.values().any(|r| !r.is_finite())
                    || e.pumpe.len() > 4096
                    || e.paare
                        .values()
                        .any(|p| p.gang.len() > 500000 || p.ventil.len() > 96)
            })
        {
            return Err("Angaben für Heizung und Automation prüfen.".into());
        }
        Ok(())
    }
}
fn zahl(s: &str) -> Result<f64, String> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| "Zahl fehlt oder ist ungültig.".into())
}
impl Network {
    fn heizung(
        &self,
        nr: u16,
        e: &Erzeuger,
        gruppen: &analyse::Branches,
    ) -> Result<Betrieb, String> {
        if self.betrieb.quelle.trim().is_empty() {
            return Err("Quelle der Anlagenangaben fehlt.".into());
        }
        let mut eingang = BTreeMap::new();
        let mut verlust = BTreeMap::new();
        let mut soll = BTreeMap::new();
        for medium in [Heat, Return] {
            let mut quellen = self
                .points
                .values()
                .filter(|n| n.s == medium && n.group == nr && n.role == Source);
            let z = quellen
                .next()
                .ok_or_else(|| format!("{} · Zentrale fehlt.", medium.title()))?;
            if quellen.next().is_some() {
                return Err(format!("{} · Mehrere Zentralen im Strang.", medium.title()));
            }
            let strecken = gruppen
                .get(&z.group_name())
                .ok_or("Strang fehlt.")?
                .as_ref()
                .map_err(Clone::clone)?;
            for l in strecken {
                if eingang
                    .insert(l.child, (l.parent, l.id, l.design))
                    .is_some()
                {
                    return Err("Mehrdeutige Zuleitung.".into());
                }
                let r = e
                    .rohr
                    .get(&l.id)
                    .ok_or_else(|| format!("Strecke {} · Rohrwiderstand fehlt.", l.id))?;
                verlust.insert(l.id, l.length_m * r);
                soll.insert(l.id, l.design);
            }
        }
        let mut lasten = vec![];
        let mut retour = BTreeSet::new();
        for n in self
            .points
            .values()
            .filter(|n| n.s == Heat && n.role == End && n.group == nr)
        {
            let p = e
                .paare
                .get(&n.id)
                .ok_or_else(|| format!("Anschluss {} · Lastgang fehlt.", n.id))?;
            let partner = self
                .points
                .get(&p.ruecklauf)
                .filter(|r| {
                    r.s == Return
                        && r.role == End
                        && r.group == nr
                        && r.ix == n.ix
                        && retour.insert(r.id)
                })
                .ok_or_else(|| {
                    format!(
                        "Anschluss {} · Rücklauf fehlt oder ist mehrfach zugeordnet.",
                        n.id
                    )
                })?;
            let mut weg = vec![];
            let mut menge = None;
            for k in [n, partner] {
                let mut id = k.id;
                let q = eingang.get(&id).ok_or("Anschluss ohne Leitung.")?.2;
                if menge.is_some_and(|x: f64| (x - q).abs() > 1e-6) {
                    return Err(format!(
                        "Anschluss {} · Mengen von Vor- und Rücklauf unterscheiden sich.",
                        n.id
                    ));
                }
                menge = Some(q);
                while let Some(&(parent, linie, _)) = eingang.get(&id) {
                    if weg.len() >= eingang.len() {
                        return Err("Ring im Heizungsnetz.".into());
                    }
                    weg.push(linie);
                    id = parent;
                }
                if k.s == Heat {
                    weg.reverse();
                }
            }
            lasten.push(Verbraucher {
                punkt: n.id,
                weg,
                liter_h: menge.unwrap(),
                leistung_kw: p
                    .gang
                    .split_whitespace()
                    .map(zahl)
                    .collect::<Result<_, _>>()?,
            });
        }
        if lasten.len() != e.paare.len()
            || verlust.len() != e.rohr.len()
            || self
                .points
                .values()
                .any(|n| n.s == Return && n.role == End && n.group == nr && !retour.contains(&n.id))
        {
            return Err("Zuordnung nach Netzänderung prüfen. Verwaiste Eingaben entfernen.".into());
        }
        let mut b = rechnung::rechnen(e.kw, e.minuten, &lasten, &verlust)?;
        if soll
            .iter()
            .any(|(id, v)| b.strecken.get(id).is_none_or(|s| (s[0] - v).abs() > 1e-6))
        {
            return Err("Mengenbilanz im Netz stimmt nicht.".into());
        }
        b.ventilprobe = e.probe(&lasten, &b);
        Ok(b)
    }

    fn funktionen(&self, q: &Analysis) -> Vec<String> {
        let mut befehle = BTreeMap::<Id, Vec<(usize, bool)>>::new();
        let mut messungen = BTreeMap::<Id, Vec<(usize, &str, &str, f64)>>::new();
        let mut zeilen = Vec::new();
        for (i, r) in self.betrieb.regeln.iter().enumerate() {
            let geraet = |g: &Option<Geraet>| -> Result<String, String> {
                let g = g.as_ref().ok_or("Gerät fehlt.")?;
                let jetzt = self.points.get(&g.id).and_then(|n| Geraet::lesen(n, q));
                if jetzt.as_ref() != Some(g) {
                    return Err(format!(
                        "Punkt {} · Gerät oder Raum geändert. Neu zuordnen.",
                        g.id
                    ));
                }
                Ok(format!("{} · {} · {}", g.id, g.name, q.rooms[&g.id]))
            };
            let zeile = (|| -> Result<String, String> {
                if self.betrieb.quelle.trim().is_empty()
                    || [&r.zone, &r.groesse, &r.einheit]
                        .iter()
                        .any(|s| s.trim().is_empty())
                {
                    return Err("Quelle, Zone, Messgröße oder Einheit fehlt.".into());
                }
                let s = geraet(&r.sensor)?;
                // Eine gültige Messung bleibt auch bei gewechseltem Aktor vergleichbar.
                let sensor = r.sensor.as_ref().unwrap().id;
                let ist = zahl(&r.ist)?;
                messungen
                    .entry(sensor)
                    .or_default()
                    .push((i, r.groesse.trim(), r.einheit.trim(), ist));
                let a = geraet(&r.aktor)?;
                let aktor = r.aktor.as_ref().unwrap().id;
                if sensor == aktor {
                    return Err("Sensor und Aktor getrennt zuordnen.".into());
                }
                let soll = zahl(&r.soll)?;
                let ein = if r.oberhalb { ist > soll } else { ist < soll };
                befehle.entry(aktor).or_default().push((i, ein));
                Ok(format!("{} · S{sensor} ({s}) · {} {ist} {} · Ein bei {} {soll} {} · A{aktor} ({a}) · {}",r.zone,r.groesse,r.einheit,if r.oberhalb{">"}else{"<"},r.einheit,if ein{"Ein"}else{"Aus"}))
            })();
            zeilen.push(zeile.unwrap_or_else(|e| format!("Offen · {e}")));
        }
        for (id, gruppe) in messungen {
            if gruppe
                .iter()
                .any(|t| (t.1, t.2, t.3) != (gruppe[0].1, gruppe[0].2, gruppe[0].3))
            {
                for (i, ..) in gruppe {
                    zeilen[i] = format!(
                        "Konflikt · S{id} mit unterschiedlichen Messangaben · {}",
                        zeilen[i]
                    );
                }
            }
        }
        for (id, gruppe) in befehle {
            if gruppe.len() < 2 {
                continue;
            }
            let status = if gruppe.iter().all(|t| t.1 == gruppe[0].1) {
                "Gemeinsamer Aktor"
            } else {
                "Konflikt · widersprüchliche Befehle"
            };
            for (i, _) in gruppe {
                zeilen[i] = format!("{status} A{id} · {}", zeilen[i]);
            }
        }
        zeilen
    }

    fn auswertung(
        &self,
        q: &Analysis,
        b: &Book,
        schritte: usize,
        mut ausgabe: impl FnMut(u16, &Erzeuger, &Betrieb),
    ) -> Vec<String> {
        let mut zeilen = vec![format!("Quelle · {}", self.betrieb.quelle)];
        zeilen.extend(self.funktionen(q));
        let gruppen = analyse::entwurf(self, q, b);
        for (&nr, e) in &self.betrieb.erzeuger {
            zeilen.push(format!(
                "Heizung {nr} · Grenze {} kW · Schritt {} min",
                e.kw, e.minuten
            ));
            match self.heizung(nr, e, &gruppen) {
                Err(t) => zeilen.push(format!("Offen · {t}")),
                Ok(r) => {
                    ausgabe(nr, e, &r);
                    let [s, g, f] = r.energie;
                    zeilen.push(format!(
                        "Bedarf {s:.3} kWh · geliefert {g:.3} kWh · offen {f:.3} kWh"
                    ));
                    zeilen.push(format!(
                        "Auslegung · {:.2} l/h · {:.2} Pa ohne Pumpenreserve",
                        r.summe_l_h, r.foerderdruck_pa
                    ));
                    match &r.ventilprobe {
                        Ok(None) => {}
                        Err(t) => zeilen.push(format!("Pumpenprüfung offen · {t}")),
                        Ok(Some(p)) => {
                            zeilen.push(format!(
                                "Kennlinie bei Sollmenge · {:.2} Pa · Wasser mit 1000 kg/m³",
                                p.druck_pa
                            ));
                            for (id, v) in &p.ventile {
                                let kv = v.kv.map_or("offen".into(), |k| format!("{k:.4} m³/h"));
                                zeilen.push(format!(
                                    "Anschluss {id} · Druck für Ventil {:+.2} Pa · Kv {kv} · {}",
                                    v.rest_pa, v.status
                                ));
                            }
                        }
                    }
                    for (id, [q, dp]) in r.strecken {
                        zeilen.push(format!(
                            "Strecke {id} · {:.3} m · {:.3} Pa/(m³/h)²/m · {q:.2} l/h · {dp:.2} Pa",
                            self.length(&self.links[&id], b),
                            e.rohr[&id]
                        ));
                    }
                    for (id, [dp, abgleich]) in r.zweige {
                        zeilen.push(format!("Vorlauf {id} → Rücklauf {} · Weg {dp:.2} Pa · zusätzlich drosseln {abgleich:.2} Pa",e.paare[&id].ruecklauf));
                    }
                    for (i, [s, g, f]) in r.gang.into_iter().take(schritte).enumerate() {
                        zeilen.push(format!(
                            "Ab {} min · Bedarf {s:.3} kW · geliefert {g:.3} kW · offen {f:.3} kW",
                            i * e.minuten as usize
                        ));
                    }
                }
            }
        }
        zeilen
    }

    pub(super) fn betrieb_csv(&self, q: &Analysis, b: &Book) -> ausgabe::Files {
        let mut csv = String::from("\u{feff}Stand;Quelle;Position;Ergebnis\r\n");
        let text = listen::csv_text;
        let stand = self.betriebsstand(q, b);
        let mut last = String::new();
        let mut hydraulik = String::new();
        let quelle = text(&self.betrieb.quelle);
        let zeilen = self.auswertung(q,b,usize::MAX,|nr,e,r| {
            if last.is_empty() {
                last.push_str("\u{feff}Stand;Quelle;Strang;Beginn_min;Dauer_min;Grenze_kW;Bedarf_kW;Geliefert_kW;Ungedeckt_kW\r\n");
                hydraulik.push_str("\u{feff}Stand;Quelle;Strang;Vorlauf;Rücklauf;Strecken;Menge_l_h;Wegdruck_Pa;Drosseldruck_Pa;Förderdruck_Pa;Kennlinie_l_h_Pa;Pumpe_Pa;Rest_Pa;Kv_m3_h;Kv_Bereich;Ventilprüfung\r\n");
            }
            for (i,[s,g,f]) in r.gang.iter().enumerate() {
                let _ = write!(last,"{stand};{quelle};{nr};{};{};{};{s};{g};{f}\r\n", i*e.minuten as usize,e.minuten,e.kw);
            }
            for (id,[dp,drossel]) in &r.zweige {
                let rueck = e.paare[id].ruecklauf;
                let weg = r.wege[id].iter().map(u32::to_string).collect::<Vec<_>>().join(" ");
                let probe = match &r.ventilprobe {
                    Ok(Some(p)) => {
                        let v = &p.ventile[id];
                        let kv = v.kv.map_or_else(String::new,|x|x.to_string());
                        format!("{};{};{kv};{};{}",p.druck_pa,v.rest_pa,text(&e.paare[id].ventil),text(v.status))
                    }
                    Ok(None) => ";;;;".into(),
                    Err(t) => format!(";;;{};{}",text(&e.paare[id].ventil),text(t)),
                };
                let _ = write!(hydraulik,"{stand};{quelle};{nr};{id};{rueck};{};{};{dp};{drossel};{};{};{probe}\r\n",text(&weg),q.sums[id].design,r.foerderdruck_pa,text(&e.pumpe));
            }
        });
        for (i, t) in zeilen.into_iter().enumerate() {
            let _ = write!(
                csv,
                "{};{};{};{}\r\n",
                stand,
                text(&self.betrieb.quelle),
                i + 1,
                text(&t)
            );
        }
        let mut files: ausgabe::Files = vec![("Anlagen.csv".into(), csv.into_bytes())];
        if !last.is_empty() {
            files.push(("Lastgang.csv".into(), last.into_bytes()));
            files.push(("Abgleich.csv".into(), hydraulik.into_bytes()));
        }
        files
    }
    pub(super) fn datenpunkte_csv(&self, q: &Analysis, b: &Book) -> String {
        let mut csv = String::from("\u{feff}Stand;Quelle;Zone;Sensor;Gerät;Raum-ID;Messgröße;Einheit;Ist;Bedingung;Soll;Aktor;Gerät;Raum-ID;Prüfung;Zone_alt;Sensor_alt;Gerät_alt;Sensorraum_alt;Aktor_alt;Gerät_alt;Aktorraum_alt;Messgröße_alt;Einheit_alt;Änderung\r\n");
        let text = listen::csv_text;
        let stand = self.betriebsstand(q, b);
        let geraet = |g: &Option<Geraet>| {
            g.as_ref().map_or_else(
                || ";;".to_owned(),
                |g| format!("{};{};{}", g.id, text(&g.name), text(&g.raum)),
            )
        };
        for (r, status) in self.betrieb.regeln.iter().zip(self.funktionen(q)) {
            let vorher = match &r.vorher {
                None => ";;;;;;;;;".to_owned(),
                Some(v) => format!(
                    "{};{};{};{};{};{};{};{};{};{}",
                    text(&v.zone),
                    v.sensor.id,
                    text(&v.sensor.name),
                    text(&v.sensor.raum),
                    v.aktor.id,
                    text(&v.aktor.name),
                    text(&v.aktor.raum),
                    text(&v.groesse),
                    text(&v.einheit),
                    text(&r.vergleich().unwrap_or_default())
                ),
            };
            let _ = write!(
                csv,
                "{};{};{};{};{};{};{};{};{};{};{};{vorher}\r\n",
                stand,
                text(&self.betrieb.quelle),
                text(&r.zone),
                geraet(&r.sensor),
                text(&r.groesse),
                text(&r.einheit),
                text(&r.ist),
                if r.oberhalb { ">" } else { "<" },
                text(&r.soll),
                geraet(&r.aktor),
                text(&status)
            );
        }
        csv
    }
    fn betriebsstand(&self, q: &Analysis, b: &Book) -> String {
        let laengen = self
            .links
            .values()
            .map(|l| self.length(l, b))
            .collect::<Vec<_>>();
        let daten = serde_json::to_vec(&(self, laengen, &q.raum_id, &q.rooms, &q.errors))
            .unwrap_or_default();
        format!("{:08X}", crc32fast::hash(&daten))
    }
}

#[test]
fn vor_und_ruecklauf_als_gemeinsamer_weg() {
    let b = Book::default();
    let d = crate::beispiel::haus();
    let mut g = Network::default();
    let mut e = Erzeuger {
        kw: 5.,
        minuten: 30,
        ..Default::default()
    };
    let mut enden = vec![];
    for medium in [Heat, Return] {
        let start = g.add(medium, 1, Source, 0, &b, Pt::new(1., 1.), 1.);
        let ende = g.add(medium, 1, End, 0, &b, Pt::new(3., 1.), 1.);
        g.points.get_mut(&ende).unwrap().load = Some(500.);
        enden.push(ende);
        let id = g.connect(start, ende, &b).unwrap();
        e.rohr.insert(id, 1000.);
    }
    g.betrieb.quelle = "Synthetische Leitungsprobe".into();
    e.paare.insert(
        enden[0],
        Paar {
            ruecklauf: enden[1],
            gang: "7 3".into(),
            ventil: "1 2".into(),
        },
    );
    e.pumpe = "0:13000 1000:9000".into();
    let pruefen = |g: &Network| g.heizung(1, &e, &analyse::entwurf(g, &g.analyze(&d, &b), &b));
    let r = pruefen(&g).unwrap();
    assert_eq!(r.foerderdruck_pa, 1000.);
    let mut entwurf = g.clone();
    entwurf.betrieb.erzeuger.insert(1, e.clone());
    let roundtrip: Network = serde_json::from_slice(&serde_json::to_vec(&entwurf).unwrap()).unwrap();
    assert_eq!(roundtrip.betrieb, entwurf.betrieb);
    let dateien = roundtrip.betrieb_csv(&entwurf.analyze(&d, &b), &b);
    let datei = |name: &str| {
        std::str::from_utf8(&dateien.iter().find(|(n, _)| n == name).unwrap().1).unwrap()
    };
    assert!(datei("Lastgang.csv").contains(";0;30;5;7;5;2"));
    assert!(datei("Abgleich.csv").contains(";500;1000;0;1000"));
    assert!(datei("Abgleich.csv").contains(";11000;10000;"));
    let v = &r.ventilprobe.as_ref().unwrap().as_ref().unwrap().ventile[&enden[0]];
    assert!((v.kv.unwrap() - 0.5 * 10_f64.sqrt()).abs() < 1e-10);
    assert_eq!(v.status, "Im angegebenen Kv-Bereich");
    let mut schwach = e.clone();
    schwach.pumpe = "0:1000 1000:800".into();
    let gruppen = analyse::entwurf(&g, &g.analyze(&d, &b), &b);
    let probe = g
        .heizung(1, &schwach, &gruppen)
        .unwrap()
        .ventilprobe
        .unwrap()
        .unwrap();
    assert!(probe.ventile[&enden[0]].kv.is_none());
    assert_eq!(probe.ventile[&enden[0]].rest_pa, -100.);
    assert_eq!(r.energie, [5., 4., 1.]);
    g.points.get_mut(&enden[1]).unwrap().load = Some(499.);
    assert!(pruefen(&g).is_err());
}

#[test]
fn anlagen_zuordnung_und_konflikt() {
    let b = Book::default();
    let d = crate::beispiel::haus();
    let mut g = Network::default();
    let s = g.add(Power, 1, Switch, 0, &b, Pt::new(1., 1.), 1.);
    let a = g.add(Power, 1, Light, 0, &b, Pt::new(2., 2.), 2.);
    let q = g.analyze(&d, &b);
    let regel = Regel {
        zone: "Wohnen".into(),
        sensor: Geraet::lesen(&g.points[&s], &q),
        aktor: Geraet::lesen(&g.points[&a], &q),
        groesse: "Helligkeit".into(),
        einheit: "lx".into(),
        ist: "200".into(),
        soll: "300".into(),
        oberhalb: false,
        vorher: None,
    };
    g.betrieb.quelle = "Synthetische Schaltprobe".into();
    g.betrieb.regeln = vec![
        regel.clone(),
        Regel {
            zone: "Flur".into(),
            soll: "100".into(),
            ..regel
        },
    ];
    assert!(g.funktionen(&q).iter().all(|t| t.starts_with("Konflikt")));
    for r in &mut g.betrieb.regeln {
        r.vorher = r.zuordnung();
    }
    let csv = g.datenpunkte_csv(&q, &b);
    assert!(csv.contains("lx") && csv.contains("Konflikt"));
    let mut p = Box::new(Plan::new(&Context::default()));
    p.load_project(d.clone(), b.clone(), "Schaltprobe");
    let editor = Editor {
        base: Some((p.doc.clone(), p.book.clone())),
        draft: g.clone(),
        ..Default::default()
    };
    p.finish_network(&editor).unwrap();
    let (_, neu) =
        crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
    assert_eq!(g, neu.network);
    p.history(false);
    assert!(p.book.network.betrieb.leer());
    g.points.get_mut(&a).unwrap().name = "Ersatzgerät".into();
    let neu = g.datenpunkte_csv(&g.analyze(&d, &b), &b);
    assert!(neu.contains("lx") && neu.contains("Neu zuordnen") && !neu.contains("Ersatzgerät"));
    assert!(g
        .funktionen(&g.analyze(&d, &b))
        .iter()
        .all(|t| t.starts_with("Offen")));
    let q = g.analyze(&d, &b);
    let r = &mut g.betrieb.regeln[0];
    r.aktor = Geraet::lesen(&g.points[&a], &q);
    r.einheit = "klx".into();
    let zeile = g.datenpunkte_csv(&q, &b);
    assert!(zeile.contains("Ersatzgerät") && zeile.contains("klx"));
    assert!(zeile.contains("Geändert · Aktor oder Raum, Einheit"));
    assert_eq!(zeile.matches("unterschiedlichen Messangaben").count(), 2);
    assert_eq!(zeile.matches("Neu zuordnen").count(), 1);
    assert!(!zeile.contains("Gemeinsamer Aktor"));
}
