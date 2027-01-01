//! STR-07: Dicke und Flächenbewehrung für ein Bauteil suchen. Wie in der
//! Lagenwahl zählt für jeden Kandidaten der vollständige Feldlauf mit Platten-
//! schub, Verformung, Durchstanzen, Deckung und tatsächlichen Staborten.
use super::*;

const STAEBE: [f64; 7] = [8., 10., 12., 14., 16., 20., 25.];
const ABSTAND: [f64; 5] = [200., 175., 150., 125., 100.];
/// Schritt und Zahl der Dicken ab dem Modellmaß.
const SCHRITT_MM: f64 = 20.;
const DICKEN: usize = 10;
/// Höchstzahl vollständiger Feldläufe je Bauteil.
const LAEUFE: usize = 80;

/// Hinweise, die der Flächennachweis bei jedem Ergebnis ausgibt. Fehlende
/// Angaben und nicht geführte Nachweise gehören nicht dazu.
const FEST: [&str; 10] = [
    "Synthetische Einwirkungen",
    "Synthetische Eingaben",
    "Dreiecksverlauf aus STRUCT",
    "Verankerung, Rand- und Anschlussbewehrung",
    "Auflager und Randstreifen, Eckverankerung",
    "Globalen Verformungsnachweis",
    "Die Rechnung gilt für orthogonale",
    "Die Streifen gelten für die gewählten Achsen",
    "Versatzmaß, Druckstrebenobergrenze",
    "Aussteifung, Imperfektionen, Schlankheit",
];

/// Dicke und vier Lagen in der Reihenfolge von [`Flaechenwahl::lagen`].
#[derive(Clone, Debug, PartialEq)]
pub struct Flaechensatz {
    pub dicke_mm: f64,
    pub stab_mm: [f64; 4],
    pub teilung_mm: [f64; 4],
}
/// Geometrie und Stahlbedarf des gerechneten Kandidaten je Meter.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brandlage {
    pub dicke_mm: f64,
    pub deckung_mm: f64,
    pub lagen: [[f64; 3]; 4],
    pub bedarf: [f64; 4],
    pub fck: f64,
    pub gamma_s: f64,
    pub land: String,
    pub region: String,
}
impl Feld {
    fn brandlage(&self, e: &Ergebnis) -> Option<Brandlage> {
        if self.eingabe.wand || self.achsen[2][2] < 1. - 1e-8 || self.winkel_grad != 0. {
            return None;
        }
        let mut lagen = ec2::lagen(&self.eingabe, self.dicke_mm).ok()?;
        for (i, l) in lagen.iter_mut().enumerate() {
            l[1] = e.plan.abstand_mm[i]?;
        }
        let [fck, _, _, gamma_s, _] = self.eingabe.material();
        Some(Brandlage {
            dicke_mm: self.dicke_mm,
            deckung_mm: self.eingabe.deckung_mm[0],
            lagen,
            bedarf: e.nachweis.maxima,
            fck,
            gamma_s,
            land: self.land.clone(),
            region: self.region.clone(),
        })
    }
}
/// Ergebnis der Suche. Der Entwurf selbst bleibt unverändert.
#[derive(Clone, Debug)]
pub struct Flaechenwahl {
    pub lagen: [&'static str; 4],
    pub vorher: Flaechensatz,
    pub nachher: Option<Flaechensatz>,
    /// Ohne Treffer der Wert des besten vollständig gerechneten Kandidaten.
    pub ausnutzung: Option<f64>,
    /// Lastfall und Einzelnachweis im Wortlaut.
    pub massgebend: Option<(String, String)>,
    pub geprueft: usize,
    pub quellen: Vec<String>,
    /// Hinweise, die zum Verfahren gehören.
    pub grenzen: Vec<String>,
    /// Fehlende Angaben und nicht geführte Nachweise.
    pub offen: Vec<String>,
    /// Ausscheidungsgründe, wenn kein Kandidat genügt.
    pub gruende: BTreeSet<String>,
    /// Nur Lagen und Herkunft. Netz, Lasten und Bestätigungen bleiben in der Fachakte.
    pub eingabe: serde_json::Value,
}

#[derive(Clone, Copy)]
struct Matte {
    d: f64,
    s: f64,
}
impl Matte {
    fn stahl(self) -> f64 {
        250. * std::f64::consts::PI * self.d * self.d / self.s
    }
}
/// Je Seite dieselbe Matte in beiden Richtungen, Wände auf beiden Seiten gleich.
fn kandidaten(wand: bool) -> Vec<[Matte; 2]> {
    let alle: Vec<_> = STAEBE
        .iter()
        .flat_map(|&d| ABSTAND.iter().map(move |&s| Matte { d, s }))
        .collect();
    let mut v: Vec<[Matte; 2]> = if wand {
        alle.iter().map(|&m| [m; 2]).collect()
    } else {
        alle.iter()
            .flat_map(|&u| alle.iter().map(move |&o| [u, o]))
            .collect()
    };
    let menge = |m: &[Matte; 2]| m[0].stahl() + m[1].stahl();
    let stueck = |m: &[Matte; 2]| 1. / m[0].s + 1. / m[1].s;
    v.sort_by(|a, b| {
        menge(a)
            .total_cmp(&menge(b))
            .then(stueck(a).total_cmp(&stueck(b)))
    });
    v
}
fn einsetzen(f: &mut Feld, dicke: f64, m: [Matte; 2]) {
    f.dicke_mm = dicke;
    f.eingabe = f.eingabe.vorlage();
    f.eingabe.stab_mm = std::array::from_fn(|i| m[i / 2].d);
    f.eingabe.teilung_mm = std::array::from_fn(|i| m[i / 2].s);
    f.rastergrenze = None;
    f.bestaetigt.clear();
}
fn erfuellt(n: &ec2::Ergebnis) -> R<()> {
    if let Some(x) = n.fehler.first() {
        return Err(x.clone());
    }
    if let Some((name, eta, _)) = n.massgebend().find(|x| x.1 > 1.) {
        return Err(format!("{name} überschritten, Ausnutzung {eta:.2}"));
    }
    if n.schub_ueber {
        return Err("Querkraft ohne Schubbewehrung überschritten".into());
    }
    if n.rechnung_offen || !n.ohne_bedarf.is_empty() || n.vorhanden.contains(&None) {
        return Err(n
            .offen
            .iter()
            .find(|x| !FEST.iter().any(|f| x.starts_with(f)))
            .cloned()
            .unwrap_or_else(|| "Flächennachweis unvollständig".into()));
    }
    Ok(())
}
impl Feld {
    /// Dieselbe Flächenbemessung nur an ausgewählten Elementen. Sie enthält
    /// alle Kombinationen dieser Elemente und sortiert Kandidaten aus.
    fn ausschnitt(&self, elemente: &BTreeSet<usize>) -> Self {
        let mut f = self.clone();
        f.netz = self
            .netz
            .iter()
            .filter(|e| elemente.contains(&e.id))
            .cloned()
            .collect::<Vec<_>>()
            .into();
        f.lasten = self
            .lasten
            .iter()
            .filter(|l| elemente.contains(&l.element))
            .cloned()
            .collect::<Vec<_>>()
            .into();
        f
    }
    fn vorpruefung(&self, schub: Option<[f64; 8]>) -> R<()> {
        let (plan, lasten) = self.vorbereiten()?;
        if schub.is_some_and(|k| {
            ec2::schub_am_raster(
                &self.eingabe,
                self.dicke_mm,
                &self.land,
                &self.region,
                k,
                plan.abstand_mm,
            )
        }) {
            return Err(
                "Querkraft am maßgebenden Schnitt mit ausgeführter Teilung überschritten.".into(),
            );
        }
        erfuellt(&ec2::vorbemessen(
            &self.eingabe,
            self.dicke_mm,
            &self.land,
            &self.region,
            &lasten,
            plan.abstand_mm,
        )?)
    }
    fn satz(&self) -> Flaechensatz {
        Flaechensatz {
            dicke_mm: self.dicke_mm,
            stab_mm: self.eingabe.stab_mm,
            teilung_mm: self.eingabe.teilung_mm,
        }
    }
    fn dicke_suchen(&self, mut brand: impl FnMut(Option<&Brandlage>) -> R<()>) -> Flaechenwahl {
        let mut z = Flaechenwahl {
            lagen: self.lagnamen(),
            vorher: self.satz(),
            nachher: None,
            ausnutzung: None,
            massgebend: None,
            geprueft: 0,
            quellen: vec![format!(
                "Regelwerte, Deckung und Mindestdicke aus der Flächenangabe · {} · {}",
                self.grundlage,
                self.eingabe.bezuege()
            )],
            grenzen: vec![],
            offen: vec![],
            gruende: BTreeSet::new(),
            eingabe: serde_json::Value::Null,
        };
        if let Some(Ok(a)) = self.ohne_durchstanzen() {
            z.quellen.push(format!(
                "Durchstanzen nicht erforderlich · {} · Beleg: {}",
                a.grund.trim(),
                a.beleg.trim()
            ));
        }
        let mut laeufe = 0;
        let mut schubsatz = None;
        // Bei veränderlichen Schalenkräften den Istzustand getrennt
        // von der Suche ausweisen. Die Mitte ersetzt keinen Eckwert.
        if self.lasten.iter().any(|l| l.feld.is_some()) {
            let ist = self.vorbereiten().and_then(|(plan, lasten)| {
                let mitte = lasten
                    .iter()
                    .filter(|l| l.art == "ULS_STR")
                    .map(|l| l.werte[6].hypot(l.werte[7]))
                    .fold(0., f64::max);
                let n = ec2::vorbemessen(
                    &self.eingabe.vorlage(),
                    self.dicke_mm,
                    &self.land,
                    &self.region,
                    &lasten,
                    plan.abstand_mm,
                )?;
                schubsatz = n.schubsatz();
                Ok((mitte, n.schubspitze()))
            });
            match ist {
                Ok((mitte, Some((eta, text)))) => {
                    z.quellen.push(format!("Ausgangslage · {:.1} mm · {text} · größter Betrag in den Elementmitten {mitte:.3} kN/m",self.dicke_mm));
                    if eta > 1. {
                        z.quellen.push("Örtliche Querkraftspitze im Schalenfeld. Auflagerfläche und Netzabhängigkeit prüfen. Die Elementmitte ersetzt keinen Nachweis.".into());
                    }
                }
                Err(x) => z
                    .quellen
                    .push(format!("Ausgangslage nicht auswertbar · {x}")),
                _ => (),
            }
        }
        let mut kritisch = BTreeSet::new();
        // Durchstanzbelege und die Stützenkräfte gelten nur für das
        // bestätigte Detail. Keine Suche mit fingierter Bestätigung.
        let gebunden = self.durchstanzen.is_some();
        if gebunden {
            z.grenzen.push("Durchstanzen · Nur die eingegebene Dicke und Verlegung mit den bestätigten Stützdetails geprüft.".into());
        }
        for stufe in 0..=if gebunden { 0 } else { DICKEN } {
            let dicke = if stufe == 0 {
                self.dicke_mm
            } else {
                ((self.dicke_mm / SCHRITT_MM + 1e-6).floor() + stufe as f64) * SCHRITT_MM
            };
            let mut probe = self.ausschnitt(&kritisch);
            let reihe = if gebunden {
                vec![[0, 2].map(|i| Matte {
                    d: self.eingabe.stab_mm[i],
                    s: self.eingabe.teilung_mm[i],
                })]
            } else {
                kandidaten(self.eingabe.wand)
            };
            for m in reihe {
                z.geprueft += 1;
                if !kritisch.is_empty() {
                    einsetzen(&mut probe, dicke, m);
                    if schubsatz.is_some_and(|k| {
                        ec2::schub_nicht_erreichbar(
                            &probe.eingabe,
                            dicke,
                            &self.land,
                            &self.region,
                            k,
                        )
                    }) {
                        z.gruende.insert("Querkraft an einer geprüften Station selbst bei der Obergrenze für ρl überschritten.".into());
                        continue;
                    }
                    if let Err(x) = probe.vorpruefung(schubsatz) {
                        z.gruende.insert(x);
                        continue;
                    }
                }
                if laeufe >= LAEUFE {
                    z.gruende.insert(format!("Suche nach {LAEUFE} vollständigen Feldläufen beendet. Dicke oder Bewehrung von Hand eingrenzen."));
                    return z;
                }
                let mut f = self.clone();
                if gebunden {
                    f.eingabe = f.eingabe.vorlage();
                    f.bestaetigt.clear();
                } else {
                    einsetzen(&mut f, dicke, m);
                }
                laeufe += 1;
                let e = match f.details(None) {
                    Ok(e) => e,
                    Err(x) => {
                        z.gruende.insert(x);
                        continue;
                    }
                };
                let mut spitze = e
                    .nachweis
                    .massgebend()
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(name, eta, l)| {
                        (
                            eta,
                            (l.fall.clone(), format!("{name} · Element {}", l.element)),
                        )
                    });
                if let Some(d) = &e.durchstanzen {
                    if let Some((eta, fall, grund)) = &d.spitze {
                        if spitze.as_ref().is_none_or(|x| *eta > x.0) {
                            spitze = Some((*eta, (fall.clone(), grund.clone())));
                        }
                    }
                    z.quellen.extend(d.zeilen.iter().cloned());
                    z.offen.extend(d.offen.iter().cloned());
                }
                if let Some((eta, ort)) = &spitze {
                    if z.ausnutzung.is_none_or(|x| *eta < x) {
                        z.ausnutzung = Some(*eta);
                        z.massgebend = Some(ort.clone());
                    }
                }
                let ergebnis = erfuellt(&e.nachweis)
                    .and_then(|_| e.weitere_fehler().map_or(Ok(()), |x| Err(x.to_owned())));
                if let Err(x) = ergebnis {
                    z.gruende.insert(x);
                    let vorher = kritisch.len();
                    kritisch.extend(
                        e.nachweis
                            .massgebend()
                            .filter(|x| x.1 > 1.)
                            .map(|(_, _, l)| l.element)
                            .chain(e.nachweis.ohne_bedarf.iter().copied().take(4)),
                    );
                    // Auch reine Konstruktionsregeln an einem Element prüfen.
                    if kritisch.is_empty() {
                        kritisch.extend(self.lasten.first().map(|l| l.element));
                    }
                    if kritisch.len() != vorher {
                        probe = self.ausschnitt(&kritisch);
                    }
                    continue;
                }
                let Some((eta, ort)) = spitze else {
                    z.gruende.insert("Keine auswertbare Ausnutzung".into());
                    continue;
                };
                let lage = f.brandlage(&e);
                if let Err(x) = brand(lage.as_ref()) {
                    z.gruende.insert(x);
                    continue;
                }
                z.ausnutzung = Some(eta);
                z.massgebend = Some(ort);
                z.gruende.clear();
                for x in &e.offen {
                    let ziel = if FEST.iter().any(|f| x.starts_with(f)) {
                        &mut z.grenzen
                    } else {
                        &mut z.offen
                    };
                    if !ziel.contains(x) {
                        ziel.push(x.clone());
                    }
                }
                z.nachher = Some(f.satz());
                match serde_json::to_value(Auftrag::neu(self, &f, lage)) {
                    Ok(x) => z.eingabe = x,
                    Err(x) => z.offen.push(x.to_string()),
                }
                return z;
            }
        }
        z
    }
}
impl Ergebnis {
    /// Erster Fehler der Teilnachweise neben der Flächenbemessung.
    fn weitere_fehler(&self) -> Option<&str> {
        let listen = [
            self.plattenschub.as_ref().map(|v| &v.fehler),
            self.durchstanzen.as_ref().map(|v| &v.fehler),
            self.deckung.as_ref().map(|v| &v.fehler),
            self.randstahl.as_ref().map(|v| &v.fehler),
            self.verformung.as_ref().map(|v| &v.fehler),
            self.wandabgleich.as_ref().map(|v| &v.fehler),
            self.wandanschluss.as_ref().map(|v| &v.fehler),
        ];
        listen
            .into_iter()
            .flatten()
            .flat_map(|l| l.iter())
            .map(|x| x.as_str())
            .next()
    }
}

impl crate::Stand {
    /// Suche für das Bauteil `id` des Tragwerks. `None`, wenn dazu keine Fläche
    /// angelegt ist. `run` ist der bestätigte Lauf, aus dem die Schnittgrößen
    /// stammen müssen.
    pub fn flaeche_suchen(&self, id: &str, run: &str) -> Option<Result<Flaechenwahl, String>> {
        self.flaeche_mit_brand(id, run, |_| Ok(()))
    }
    pub fn flaeche_mit_brand(
        &self,
        id: &str,
        run: &str,
        brand: impl FnMut(Option<&Brandlage>) -> R<()>,
    ) -> Option<R<Flaechenwahl>> {
        let mut treffer = self
            .flaechen
            .iter()
            .filter(|f| f.id == id || f.herkunft.as_ref().is_some_and(|h| h.id == id));
        let f = treffer.next()?;
        if treffer.next().is_some() || f.id != id || f.herkunft.as_ref().is_none_or(|h| h.id != id)
        {
            return Some(Err(format!(
                "{id} · Fläche und Herkunft müssen eindeutig übereinstimmen."
            )));
        }
        let aktuell = f
            .herkunft
            .as_ref()
            .is_some_and(|h| !run.is_empty() && h.lauf == run && h.stand == f.quelle_hash());
        Some(if aktuell {
            Ok(f.dicke_suchen(brand))
        } else {
            Err("Die Schnittgrößen der Fläche gehören nicht zu diesem Lauf. Nach dem Gebäudelauf in der Bewehrung neu übernehmen.".into())
        })
    }

    /// STR-18: Bringt in einer Kopie des Fachstands alle Flächen auf den Lauf
    /// `run`. `bericht` liefert zum Bauteil den Flächenauszug des Tragwerks.
    /// Es gilt derselbe Abgleich wie nach einer neuen Revision: Netz, Dicke und
    /// Schnittgrößen kommen aus dem Auszug, Bewehrung und Belege bleiben, die
    /// Bestätigung entfällt. Gelingt das für eine Fläche nicht, bleibt sie beim
    /// alten Lauf und die Suche damit offen. Zurück kommen die Kennungen der
    /// erneuerten Flächen und die Gründe für den Rest.
    pub fn flaechen_erneuern(
        &mut self,
        p: &crate::Plan,
        run: &str,
        mut bericht: impl FnMut(&str) -> Result<Vec<u8>, String>,
    ) -> (Vec<String>, Vec<String>) {
        let (mut erneuert, mut offen) = (vec![], vec![]);
        for f in &mut self.flaechen {
            let Some(h) = f.herkunft.as_ref().filter(|h| h.lauf != run) else {
                continue;
            };
            let id = h.id.clone();
            let neu = bericht(&id)
                .and_then(|b| uebertrag(std::slice::from_ref(&*f), p, &b))
                .and_then(|v| {
                    v.into_iter()
                        .find(|n| n.laufkennung() == Some(run))
                        .ok_or_else(|| "Fläche fehlt im Auszug dieses Laufs.".into())
                });
            match neu {
                Ok(n) => {
                    *f = n;
                    erneuert.push(id);
                }
                Err(x) => offen.push(format!("{id} · {x}")),
            }
        }
        (erneuert, offen)
    }
}

/// Ein Auftrag enthält absichtlich keine editierbaren Schnittgrößen oder Zusagen.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Auftrag {
    bauteil: String,
    quelle: String,
    modell: String,
    land: String,
    region: String,
    regel: String,
    wand: bool,
    lauf: String,
    ausgang: String,
    brand: Option<Brandlage>,
    dicke_mm: f64,
    stab_mm: [f64; 4],
    teilung_mm: [f64; 4],
}
impl Auftrag {
    fn neu(alt: &Feld, neu: &Feld, brand: Option<Brandlage>) -> Self {
        Self {
            bauteil: alt.id.clone(),
            quelle: alt.plankennung().into(),
            modell: alt
                .herkunft
                .as_ref()
                .map(|h| h.modell.clone())
                .unwrap_or_default(),
            land: alt.land.clone(),
            region: alt.region.clone(),
            regel: alt.grundlage.clone(),
            wand: alt.eingabe.wand,
            lauf: alt.laufkennung().unwrap_or_default().into(),
            ausgang: alt.stand(),
            brand,
            dicke_mm: neu.dicke_mm,
            stab_mm: neu.eingabe.stab_mm,
            teilung_mm: neu.eingabe.teilung_mm,
        }
    }
}

impl crate::Stand {
    /// Prüfen im Suchlauf mit exaktem Ausgangsstand. Bei der Rückführung
    /// auf das Original sichert der Aufrufer den gesamten Stand über die
    /// Berichtsbasis. Ein Zwischenlauf darf nur die vier Lagen liefern.
    pub fn lagenauftrag(&self, id: &str, wert: &serde_json::Value, lauf: Option<&str>) -> R<bool> {
        let v: Auftrag = serde_json::from_value(wert.clone())
            .map_err(|e| format!("Flächenvorschlag unlesbar. {e}"))?;
        let mut alle = self
            .flaechen
            .iter()
            .filter(|f| f.id == id || f.herkunft.as_ref().is_some_and(|h| h.id == id));
        let f = alle.next().ok_or("Fläche fehlt in der Bewehrung.")?;
        let h = f.herkunft.as_ref().ok_or("Fläche ohne Gebäudebezug.")?;
        if alle.next().is_some()
            || v.bauteil != id
            || f.id != id
            || h.id != id
            || h.quelle != v.quelle
            || h.modell != v.modell
            || f.land != v.land
            || f.region != v.region
            || f.grundlage != v.regel
            || f.eingabe.wand != v.wand
            || h.stand != f.quelle_hash()
            || v.lauf.is_empty()
            || lauf.is_some_and(|r| r != v.lauf || r != h.lauf || f.stand() != v.ausgang)
        {
            return Err(format!(
                "{id} · Zuordnung, Quelle, Lauf oder Flächeneingabe hat sich geändert."
            ));
        }
        let mut e = f.eingabe.vorlage();
        e.stab_mm = v.stab_mm;
        e.teilung_mm = v.teilung_mm;
        ec2::lagen(&e, v.dicke_mm)?;
        if f.durchstanzen.is_some() {
            if f.eingabe.stab_mm != v.stab_mm
                || f.eingabe.teilung_mm != v.teilung_mm
                || f.dicke_mm != v.dicke_mm
            {
                return Err("Stützdetails sind an die bestätigte Verlegung gebunden.".into());
            }
            return Ok(true);
        }
        if !v.stab_mm.iter().all(|d| STAEBE.contains(d))
            || !v.teilung_mm.iter().all(|s| ABSTAND.contains(s))
        {
            return Err("Bewehrung außerhalb des Suchrasters.".into());
        }
        Ok(f.eingabe.stab_mm == v.stab_mm
            && f.eingabe.teilung_mm == v.teilung_mm
            && f.rastergrenze.is_none())
    }
    pub fn lagen_eintragen(&mut self, id: &str, wert: &serde_json::Value) -> R<()> {
        self.lagenauftrag(id, wert, None)?;
        let v: Auftrag = serde_json::from_value(wert.clone()).map_err(|e| e.to_string())?;
        let f = self
            .flaechen
            .iter_mut()
            .find(|f| f.id == id)
            .ok_or("Fläche fehlt.")?;
        f.eingabe = f.eingabe.vorlage();
        f.eingabe.stab_mm = v.stab_mm;
        f.eingabe.teilung_mm = v.teilung_mm;
        f.rastergrenze = None;
        f.bestaetigt.clear();
        Ok(())
    }
}

#[cfg(test)]
#[path = "bauteilsuche_tests.rs"]
mod tests;
