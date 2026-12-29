//! Lesbare Auswertung eines Strangs aus dem Rechenstand: Zeilen je
//! Teilstrecke und Auslass sowie Befunde mit Ort. Hier wird nichts gerechnet.
//! Ohne gültiges Ergebnis bleibt die Zeile offen und nennt den Grund.
use super::aufbau::{aufbau, fname, pname, sname};
use super::netz::Lage;
use super::rechnen::VERFAHREN;
use super::*;
use crate::lueftung::bilanz::{klartext, meldung, warnungen};
use crate::rechnung::Rechenstand;

pub(super) const VERLAUF: &str = "Verlauf im Leitungsnetz prüfen";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ort {
    Strang,
    Strecke(u32),
    Punkt(u32),
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Befund {
    pub ort: Ort,
    /// Sperrt ein Ergebnis. Sonst ein Hinweis.
    pub offen: bool,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Kanalzeile {
    pub id: u32,
    /// Punkte in Strömungsrichtung.
    pub enden: [u32; 2],
    pub namen: [String; 2],
    pub laenge: f64,
    pub form: Option<String>,
    /// Flächen in m²
    pub flaeche: Option<f64>,
    pub frei: Option<f64>,
    /// Luftmenge in m³/h
    pub menge: Option<f64>,
    /// Geschwindigkeit in m/s
    pub v: Option<f64>,
    /// Reynoldszahl und Reibungszahl, falls sie aus der Rauheit folgen.
    pub reynolds: Option<f64>,
    pub lambda: Option<f64>,
    /// Druckverluste in Pa
    pub reibung: Option<f64>,
    pub einzel: Option<f64>,
    pub gesamt: Option<f64>,
    pub offen: Option<String>,
    pub quellen: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Auslasszeile {
    pub id: u32,
    pub name: String,
    pub raum: Option<String>,
    pub geschoss: String,
    /// Strecken vom Gerät bis hierher.
    pub weg: Vec<u32>,
    pub menge: Option<f64>,
    /// Quelle einer eigenen Luftmenge.
    pub quelle: Option<String>,
    /// Druckverlust vom Gerät bis hierher in Pa.
    pub verlust: Option<f64>,
    pub offen: Option<String>,
}
/// LUE-05: Ergebnis über alle Wege des Strangs.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Netzwerte {
    /// Auslass am Ende des ungünstigsten Wegs.
    pub punkt: Option<u32>,
    /// Druckverlust dorthin in Pa
    pub druck: Option<f64>,
    /// Luftmenge am Gerät in m³/h
    pub menge: Option<f64>,
    pub befunde: Vec<Befund>,
}
/// LUE-06: Anforderung und Gerät.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Geraetewerte {
    /// Geforderte Luftmenge in m³/h und Druck in Pa
    pub menge: Option<f64>,
    pub druck: Option<f64>,
    /// Luft- und Druckleistung der Anforderung in W
    pub nutz: Option<f64>,
    /// Betriebspunkt in m³/h und Pa
    pub betrieb: Option<[f64; 2]>,
    /// Druck des Geräts bei der geforderten Luftmenge und Abstand dazu in Pa
    pub druck_bei_soll: Option<f64>,
    pub reserve: Option<f64>,
    pub erfuellt: Option<bool>,
    /// Leistungsaufnahme in W
    pub leistung: Option<f64>,
    /// Spezifische Ventilatorleistung in W/(m³/s)
    pub sfp: Option<f64>,
    /// in %
    pub wirkungsgrad: Option<f64>,
    pub befunde: Vec<Befund>,
}
/// LUE-07: Abgleich eines Auslasses. Drücke in Pa, Luftmenge in m³/h.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Abgleichzeile {
    pub id: u32,
    pub name: String,
    pub menge: Option<f64>,
    /// Druckverlust des Auslasses selbst.
    pub bauteil: Option<f64>,
    /// Weg ab Gerät mit Auslass und offenem Drosselorgan.
    pub weg: Option<f64>,
    /// Drosselorgan offen und ganz geschlossen.
    pub bereich: Option<[f64; 2]>,
    pub noetig: Option<f64>,
    pub eingestellt: Option<f64>,
    /// Über null fehlt Drosselung, unter null ist es zu viel.
    pub rest: Option<f64>,
    pub abgleichbar: Option<bool>,
    /// Nur mit zulässiger Abweichung bewertet.
    pub eingehalten: Option<bool>,
    pub offen: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Abgleichwerte {
    pub zeilen: Vec<Abgleichzeile>,
    pub befunde: Vec<Befund>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Auswertung {
    pub strang: String,
    pub name: String,
    pub zuluft: bool,
    pub strecken: Vec<Kanalzeile>,
    pub auslaesse: Vec<Auslasszeile>,
    pub befunde: Vec<Befund>,
    pub netz: Netzwerte,
    pub geraet: Geraetewerte,
    pub abgleich: Abgleichwerte,
    /// LUE-08: Nur mit Schallangaben zu diesem Strang.
    pub schall: Option<schall::Schallwerte>,
}

/// Anforderung, Betriebspunkt und Ventilator mit ihren Befunden.
fn geraet_lesen(
    anlage: Option<&Anlage>,
    stand: &Rechenstand,
    mut namen: BTreeMap<String, String>,
) -> Geraetewerte {
    for (nr, z) in anlage.into_iter().flat_map(|a| &a.zusatz) {
        namen.insert(super::geraet::zname(*nr), format!("„{}“", z.name));
    }
    let mut befunde = Vec::new();
    let mut befund = |offen: bool, text: String| {
        befunde.push(Befund {
            ort: Ort::Strang,
            offen,
            text,
        });
    };
    let hat_linie = anlage.is_some_and(|a| a.kennlinie.is_some());
    if stand.wert("unguenstig.druck").is_none() {
        befund(
            true,
            "Der ungünstigste Weg ist offen. Den Grund nennt die Ansicht „Druckverlust“.".into(),
        );
    }
    let erfuellt = stand.wert("betriebspunkt.erfuellt").map(|v| v == 1.);
    for schritt in ["anforderung", "betriebspunkt", "ventilator"] {
        if let Some((t, true)) = meldung(stand, schritt) {
            befund(true, klartext(&t, &namen));
        }
        for t in warnungen(stand, schritt) {
            let verfehlt = schritt == "betriebspunkt" && erfuellt == Some(false);
            befund(verfehlt, klartext(&t, &namen));
        }
    }
    if !hat_linie {
        befund(
            true,
            "Die Gerätekennlinie fehlt. Bis dahin steht nur die Anforderung fest.".into(),
        );
    }
    let punkt = stand
        .ergebnisse
        .get("betriebspunkt")
        .and_then(|e| e.gueltig());
    let zwischen = |n: &str| punkt.and_then(|l| l.zwischenwerte.get(n)).map(|v| v.0);
    Geraetewerte {
        menge: stand.wert("anforderung.menge"),
        druck: stand.wert("anforderung.druck"),
        nutz: stand.wert("anforderung.nutzleistung"),
        betrieb: stand
            .wert("betriebspunkt.menge")
            .zip(stand.wert("betriebspunkt.druck"))
            .map(|(q, p)| [q, p]),
        druck_bei_soll: zwischen("druck_bei_sollmenge"),
        reserve: zwischen("reserve"),
        erfuellt,
        leistung: stand.wert("ventilator.leistung"),
        sfp: stand.wert("ventilator.sfp"),
        wirkungsgrad: stand.wert("ventilator.wirkungsgrad"),
        befunde,
    }
}

impl Auswertung {
    /// Rechnet geänderte Schritte neu und liest das Ergebnis.
    pub fn neu(lage: &Lage, strang: &str, l: &Lueftung, stand: &mut Rechenstand) -> R<Self> {
        let netz = lage
            .netz(strang)
            .ok_or_else(|| format!("Den Strang {strang} gibt es nicht."))?;
        let k = &l.kanaele;
        let a = aufbau(lage, netz, l);
        stand.uebernehme(a.modell)?;
        stand.rechne(VERFAHREN)?;
        let stand = &*stand;

        let mut namen: BTreeMap<String, String> = BTreeMap::new();
        for r in &lage.modell.raeume {
            namen.insert(r.kurz.clone(), r.name.clone());
        }
        for (id, p) in lage.netze.iter().flat_map(|n| &n.punkte) {
            namen.insert(pname(*id), format!("{} (Punkt {id})", p.name));
        }
        namen.extend(netz.strecken.keys().map(|s| (sname(*s), s.to_string())));

        let mut out = Self {
            strang: netz.kennung.clone(),
            name: netz.name.clone(),
            zuluft: netz.zuluft,
            ..Default::default()
        };
        let mut befunde: Vec<Befund> = Vec::new();
        let mut befund = |ort: Ort, offen: bool, text: String| {
            befunde.push(Befund { ort, offen, text });
        };
        if let Err(e) = &a.baum {
            befund(Ort::Strang, true, format!("{} · {e}", netz.name));
        }

        let mut leer = Vec::new();
        for (id, s) in &netz.strecken {
            let n = sname(*id);
            let kanal = k.strecken.get(id);
            // Formteilnamen gelten nur innerhalb ihrer Strecke.
            let mut hier = namen.clone();
            for (nr, f) in kanal.into_iter().flat_map(|k| &k.formteile) {
                hier.insert(fname(*nr), format!("„{}“", f.name));
            }
            let klar = |t: &str| klartext(t, &hier);
            let mut offen: Option<String> = None;
            for art in [
                "querschnitt",
                "luft",
                "geschwindigkeit",
                "reibungszahl",
                "druck",
            ] {
                let schritt = format!("{art}_{n}");
                if let Some((t, eigen)) = meldung(stand, &schritt) {
                    let t = klar(&t);
                    if eigen && kanal.is_some() {
                        befund(Ort::Strecke(*id), true, format!("Strecke {id} · {t}"));
                    }
                    offen.get_or_insert(t);
                }
                for t in warnungen(stand, &schritt) {
                    let text = format!("Strecke {id} · {}", klar(&t));
                    befund(Ort::Strecke(*id), false, text);
                }
            }
            if kanal.is_none() {
                leer.push(*id);
            }
            let w = |name: &str| stand.wert(&name.replace('#', &n));
            let (von, nach) = if netz.zuluft {
                (s.von, s.nach)
            } else {
                (s.nach, s.von)
            };
            let pn = |p: u32| {
                netz.punkte
                    .get(&p)
                    .map_or("", |p| p.name.as_str())
                    .to_string()
            };
            let mut quellen = Vec::new();
            if let Some(kanal) = kanal {
                if let Some(i) = &kanal.innen {
                    quellen.push(format!("Innenmaß: {}", i.beleg.stand()));
                    let kleinste = s.aussen[0].min(s.aussen[1]);
                    let zu_gross = match i.form {
                        Querschnitt::Rund { d } => d > kleinste,
                        Querschnitt::Rechteck { b, h } => {
                            b.min(h) > kleinste || b.max(h) > s.aussen[0].max(s.aussen[1])
                        }
                    };
                    if zu_gross {
                        befund(
                            Ort::Strecke(*id),
                            false,
                            format!(
                                "Strecke {id} · Innen {} ist größer als der Platz im Leitungsnetz ({} × {} mm).",
                                i.form.titel(),
                                glatt(s.aussen[0]),
                                glatt(s.aussen[1])
                            ),
                        );
                    }
                }
                if let Some(r) = &kanal.reibung {
                    quellen.push(format!("{}: {}", r.angabe.titel(), r.beleg.stand()));
                }
                for f in kanal.formteile.values() {
                    quellen.push(format!("{}: {}", f.name, f.beleg.stand()));
                }
            }
            out.strecken.push(Kanalzeile {
                id: *id,
                enden: [von, nach],
                namen: [pn(von), pn(nach)],
                laenge: s.laenge,
                form: kanal.and_then(|k| k.innen.as_ref()).map(|i| i.form.titel()),
                flaeche: w("querschnitt_#.flaeche"),
                frei: w("querschnitt_#.frei"),
                menge: w("luft_#.menge"),
                v: w("geschwindigkeit_#.v"),
                reynolds: w("reibungszahl_#.reynolds"),
                lambda: w("reibungszahl_#.lambda"),
                reibung: w("druck_#.reibung"),
                einzel: w("druck_#.einzel"),
                gesamt: w("druck_#.gesamt"),
                offen: if kanal.is_none() {
                    Some("keine Angaben".into())
                } else if a.baum.is_err() {
                    Some(VERLAUF.into())
                } else {
                    offen
                },
                quellen,
            });
        }
        if !leer.is_empty() {
            let alle: Vec<String> = leer.iter().take(12).map(|i| i.to_string()).collect();
            let mehr = if leer.len() > 12 { " …" } else { "" };
            let text = format!("Noch ohne Angaben: Strecke {}{mehr}", alle.join(", "));
            befund(Ort::Strecke(leer[0]), true, text);
        }

        let mut gemeldet = std::collections::BTreeSet::new();
        for (id, p) in &netz.punkte {
            if p.art != Punktart::Auslass {
                continue;
            }
            let schritt = a.auslass.get(id);
            let menge = schritt.and_then(|s| stand.wert(&format!("{s}.{}", pname(*id))));
            let grund = schritt
                .and_then(|s| meldung(stand, s))
                .map(|(t, _)| klartext(&t, &namen));
            if let (Some(s), Some(t)) = (schritt, &grund) {
                // Ein Raum mit mehreren Auslässen erscheint nur einmal.
                if gemeldet.insert(s.clone()) {
                    befund(Ort::Punkt(*id), true, format!("{} · {t}", p.name));
                }
            }
            if let (Some(q), Some(alt)) = (menge, p.menge) {
                if (q - alt).abs() > GENAU {
                    let text = format!(
                        "{} · Das Leitungsnetz nennt {} m³/h, gerechnet wird mit {} m³/h aus den Luftmengen.",
                        p.name,
                        zahl(alt),
                        zahl(q)
                    );
                    befund(Ort::Punkt(*id), false, text);
                }
            }
            let teil = k.auslassteile.get(id);
            let am_auslass =
                teil.is_some_and(|t| t.bauteil.is_some()) || k.einzelwiderstand_an(*id);
            let teilgrund = ["bauteil", "drossel"].iter().find_map(|art| {
                let (t, eigen) = meldung(stand, &format!("{art}_{}", pname(*id)))?;
                eigen.then(|| klartext(&t, &namen))
            });
            if let Some(t) = &teilgrund {
                befund(Ort::Punkt(*id), true, format!("{} · {t}", p.name));
            }
            if !am_auslass && a.baum.is_ok() {
                let text = format!(
                    "{} · Kein Einzelwiderstand am Auslass erfasst. Der Druckverlust endet davor.",
                    p.name
                );
                befund(Ort::Punkt(*id), false, text);
            }
            let weg = format!("weg_{}", pname(*id));
            out.auslaesse.push(Auslasszeile {
                id: *id,
                name: p.name.clone(),
                raum: lage.raum(p).map(|r| r.name.clone()),
                geschoss: lage
                    .modell
                    .geschosse
                    .get(p.geschoss)
                    .map(|g| g.name.clone())
                    .unwrap_or_default(),
                weg: a
                    .baum
                    .as_ref()
                    .map(|b| netz.weg(b, *id))
                    .unwrap_or_default(),
                menge,
                quelle: k.auslaesse.get(id).map(|a| a.beleg.stand()),
                verlust: stand.wert(&format!("{weg}.gesamt")),
                offen: if a.baum.is_err() {
                    Some(VERLAUF.into())
                } else {
                    grund.or(teilgrund).or_else(|| {
                        meldung(stand, &weg).map(|_| "Druckverlust einer Strecke offen".into())
                    })
                },
            });
        }
        // Angaben, deren Bezug im Leitungsnetz fehlt.
        for id in k.strecken.keys().filter(|id| lage.strecke(**id).is_none()) {
            let text = format!("Strecke {id} fehlt im Leitungsnetz. Ihre Angaben bleiben erhalten, bis sie entfernt werden.");
            befund(Ort::Strecke(*id), true, text);
        }
        for id in k.auslaesse.keys().filter(|id| lage.auslass(**id).is_none()) {
            let text = format!("Auslass {id} fehlt im Leitungsnetz. Seine Luftmenge bleibt erhalten, bis sie entfernt wird.");
            befund(Ort::Punkt(*id), true, text);
        }
        for id in k
            .auslassteile
            .keys()
            .filter(|id| lage.auslass(**id).is_none())
        {
            let text = format!("Auslass {id} fehlt im Leitungsnetz. Druckverlust und Drosselorgan bleiben erhalten, bis sie in der Ansicht „Abgleich“ entfernt werden.");
            befund(Ort::Punkt(*id), true, text);
        }
        out.befunde = befunde;
        out.netz = out.netz_lesen(a.baum.as_ref().err(), stand, &namen);
        let anlage = k.anlagen.get(strang);
        out.abgleich =
            out.abgleich_lesen(anlage.is_some_and(|a| a.toleranz.is_some()), stand, &namen);
        out.schall = match a.schall {
            Some(s) => Some(schall::lesen(lage, netz, s, stand, &namen)),
            // Mit Angaben, aber ohne prüfbaren Verlauf bleibt der Schall offen.
            None => k.schall.betrifft(netz).then(|| schall::Schallwerte {
                befunde: vec![Befund {
                    ort: Ort::Strang,
                    offen: true,
                    text: format!("{} · {VERLAUF}", netz.name),
                }],
                ..Default::default()
            }),
        };
        out.geraet = geraet_lesen(anlage, stand, namen);
        Ok(out)
    }

    /// Drosselung je Auslass. Offene Wege nennt schon die Ansicht
    /// „Druckverlust“, hier genügt ein Verweis.
    fn abgleich_lesen(
        &self,
        bewertet: bool,
        stand: &Rechenstand,
        namen: &BTreeMap<String, String>,
    ) -> Abgleichwerte {
        let mut out = Abgleichwerte::default();
        let mut befund = |ort: Ort, offen: bool, text: String| {
            out.befunde.push(Befund { ort, offen, text });
        };
        if stand.wert("unguenstig.druck").is_none() {
            befund(
                Ort::Strang,
                true,
                "Der ungünstigste Weg ist offen. Den Grund nennt die Ansicht „Druckverlust“."
                    .into(),
            );
        }
        if !bewertet {
            befund(
                Ort::Strang,
                false,
                "Ohne zulässige Abweichung wird die Restabweichung gezeigt, aber nicht bewertet."
                    .into(),
            );
        }
        let mut zeilen = Vec::new();
        for a in &self.auslaesse {
            let p = pname(a.id);
            let w = |n: &str| stand.wert(&n.replace('#', &p));
            let ja = |n: &str| w(n).map(|v| v == 1.);
            let ohne_luft = a.menge.is_some_and(|q| q <= 0.);
            let schritt = format!("abgleich_{p}");
            let grund = meldung(stand, &schritt);
            // Ohne Luft gibt es nichts abzugleichen, das ist kein Mangel.
            if let Some((t, true)) = grund.as_ref().filter(|_| !ohne_luft) {
                let text = format!("{} · {}", a.name, klartext(t, namen));
                befund(Ort::Punkt(a.id), true, text);
            }
            let abgleichbar = ja("abgleich_#.abgleichbar");
            let eingehalten = ja("abgleich_#.eingehalten");
            let mangel = abgleichbar == Some(false) || eingehalten == Some(false);
            for art in ["bauteil", "drossel", "abgleich"] {
                for t in warnungen(stand, &format!("{art}_{p}")) {
                    let text = format!("{} · {}", a.name, klartext(&t, namen));
                    befund(Ort::Punkt(a.id), mangel && art == "abgleich", text);
                }
            }
            let offen = if ohne_luft {
                Some("ohne Luft".into())
            } else if abgleichbar == Some(false) {
                Some("nicht abgleichbar".into())
            } else if eingehalten == Some(false) {
                Some("Abweichung zu groß".into())
            } else {
                a.offen
                    .clone()
                    .or_else(|| grund.map(|(t, _)| klartext(&t, namen)))
            };
            zeilen.push(Abgleichzeile {
                id: a.id,
                name: a.name.clone(),
                menge: a.menge,
                bauteil: w("bauteil_#.druck"),
                weg: a.verlust,
                bereich: w("drossel_#.offen")
                    .zip(w("drossel_#.voll"))
                    .map(|(a, e)| [a, e]),
                noetig: w("abgleich_#.noetig"),
                eingestellt: w("abgleich_#.eingestellt"),
                rest: w("abgleich_#.rest"),
                abgleichbar,
                eingehalten,
                offen,
            });
        }
        out.zeilen = zeilen;
        out
    }

    /// Ungünstigster Weg oder der Grund, warum er offen ist.
    fn netz_lesen(
        &self,
        verlauf: Option<&String>,
        stand: &Rechenstand,
        namen: &BTreeMap<String, String>,
    ) -> Netzwerte {
        const SCHRITT: &str = "unguenstig";
        let mut befunde = Vec::new();
        let mut befund = |ort: Ort, offen: bool, text: String| {
            befunde.push(Befund { ort, offen, text });
        };
        if let Some(e) = verlauf {
            befund(Ort::Strang, true, format!("{} · {e}", self.name));
        }
        if let Some((t, eigen)) = meldung(stand, SCHRITT) {
            if eigen {
                befund(Ort::Strang, true, klartext(&t, namen));
            }
        }
        if verlauf.is_none() {
            // Jede offene Strecke nur einmal, mit dem ersten Auslass dahinter.
            let mut gemeldet = std::collections::BTreeSet::new();
            for a in self.auslaesse.iter().filter(|a| a.verlust.is_none()) {
                let strecke = a
                    .weg
                    .iter()
                    .filter_map(|id| self.strecke(*id))
                    .find(|z| z.gesamt.is_none());
                let (ort, grund) = match strecke {
                    Some(z) => (
                        Ort::Strecke(z.id),
                        format!(
                            "Strecke {}: {}",
                            z.id,
                            z.offen.as_deref().unwrap_or("offen")
                        ),
                    ),
                    None => (
                        Ort::Punkt(a.id),
                        a.offen.clone().unwrap_or_else(|| "offen".into()),
                    ),
                };
                if gemeldet.insert(grund.clone()) {
                    let text = format!("Weg zu {} ist offen. {grund}", a.name);
                    befund(ort, true, text);
                }
            }
        }
        for t in warnungen(stand, SCHRITT) {
            befund(Ort::Strang, false, klartext(&t, namen));
        }
        Netzwerte {
            punkt: stand.wert("unguenstig.punkt").map(|v| v as u32),
            druck: stand.wert("unguenstig.druck"),
            menge: stand.wert("unguenstig.menge"),
            befunde,
        }
    }

    pub fn strecke(&self, id: u32) -> Option<&Kanalzeile> {
        self.strecken.iter().find(|z| z.id == id)
    }
    pub fn auslass(&self, id: u32) -> Option<&Auslasszeile> {
        self.auslaesse.iter().find(|z| z.id == id)
    }

    /// Tabelle mit Tabulatoren für Tabellenkalkulationen.
    pub fn text(&self) -> String {
        let wert = |v: Option<f64>, n: usize| v.map_or_else(|| "offen".into(), |v| fest(v, n));
        let sauber = |t: &str| t.replace(['\t', '\n', '\r'], " ");
        let mut out = format!("Kanäle und Formteile\t{}\n", sauber(&self.name));
        out += "Strecke\tVon\tNach\tLänge m\tInnen\tFläche m²\tFrei m²\tLuftmenge m³/h\tGeschwindigkeit m/s\tReibung Pa\tEinzelwiderstände Pa\tDruckverlust Pa\tStatus\tQuellen\n";
        for z in &self.strecken {
            out += &format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                z.id,
                sauber(&z.namen[0]),
                sauber(&z.namen[1]),
                fest(z.laenge, 3),
                z.form.as_deref().unwrap_or("offen"),
                wert(z.flaeche, 4),
                wert(z.frei, 4),
                z.menge.map_or_else(|| "offen".to_string(), zahl),
                wert(z.v, 2),
                wert(z.reibung, 2),
                wert(z.einzel, 2),
                wert(z.gesamt, 2),
                sauber(z.offen.as_deref().unwrap_or("gerechnet")),
                sauber(&z.quellen.join("; "))
            );
        }
        out += "\nAuslass\tRaum\tLuftmenge m³/h\tDruckverlust ab Gerät Pa\tStatus\tQuelle\n";
        for z in &self.auslaesse {
            out += &format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                sauber(&z.name),
                sauber(z.raum.as_deref().unwrap_or("kein Raum")),
                z.menge.map_or_else(|| "offen".to_string(), zahl),
                wert(z.verlust, 2),
                sauber(z.offen.as_deref().unwrap_or("gerechnet")),
                sauber(z.quelle.as_deref().unwrap_or("aus dem Raum"))
            );
        }
        out += &format!(
            "\nUngünstigster Weg\t{}\t{} Pa\tLuftmenge am Gerät\t{} m³/h\n",
            self.netz
                .punkt
                .and_then(|p| self.auslass(p))
                .map_or_else(|| "offen".to_string(), |a| sauber(&a.name)),
            wert(self.netz.druck, 2),
            self.netz.menge.map_or_else(|| "offen".to_string(), zahl)
        );
        let g = &self.geraet;
        out += &format!(
            "Anforderung an das Gerät\t{} m³/h\t{} Pa\n",
            g.menge.map_or_else(|| "offen".to_string(), zahl),
            wert(g.druck, 2)
        );
        out += &format!(
            "Betriebspunkt\t{} m³/h\t{} Pa\tSpezifische Ventilatorleistung\t{} W/(m³/s)\n",
            g.betrieb
                .map_or_else(|| "offen".to_string(), |b| zahl(b[0])),
            wert(g.betrieb.map(|b| b[1]), 2),
            wert(g.sfp, 0)
        );
        out += "\nAbgleich\tLuftmenge m³/h\tAuslassverlust Pa\tNötige Drosselung Pa\tEingestellt Pa\tRestabweichung Pa\tStatus\n";
        for z in &self.abgleich.zeilen {
            out += &format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                sauber(&z.name),
                z.menge.map_or_else(|| "offen".to_string(), zahl),
                z.bauteil
                    .map_or_else(|| "nicht erfasst".to_string(), |v| fest(v, 2)),
                wert(z.noetig, 2),
                wert(z.eingestellt, 2),
                wert(z.rest, 2),
                sauber(z.offen.as_deref().unwrap_or("gerechnet"))
            );
        }
        if let Some(s) = &self.schall {
            out += &s.text();
        }
        let alle: Vec<&Befund> = self
            .befunde
            .iter()
            .chain(&self.netz.befunde)
            .chain(&self.geraet.befunde)
            .chain(&self.abgleich.befunde)
            .chain(self.schall.iter().flat_map(|s| &s.befunde))
            .collect();
        if !alle.is_empty() {
            out += "\nBefunde\n";
            for b in alle {
                out += &format!("{}\n", sauber(&b.text));
            }
        }
        out += &format!("\n{HINWEIS}\n");
        out
    }
}
