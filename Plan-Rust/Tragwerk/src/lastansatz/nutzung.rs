//! Nutzlasten aus dem Raumbuch. Nur eindeutige Nutzungen erhalten einen
//! Vorschlag aus dem Katalog, alle anderen Räume bleiben mit Kennung offen.
use super::{ablauf::Lauf, *};
use crate::{
    einwirkung::{
        katalog::{liste, Zeile},
        vorgabe::{self, Vorgabe},
    },
    lastmanager::{self, Buch},
    plan::raumdaten::Raum as Planraum,
};

/// Angaben für die Einwirkung eines Nutzlastfalls.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fallansatz {
    pub code: String,
    pub klasse: String,
    pub wert: Option<f64>,
    pub hoehe: Option<f64>,
    pub flaeche: Option<f64>,
    pub wand: Option<f64>,
    pub punkt: bool,
    pub beleg: String,
}
impl Fallansatz {
    pub fn vorgabe<'a>(&'a self, e: &'a Eingabe) -> Vorgabe<'a> {
        Vorgabe {
            code: &self.code,
            klasse: &self.klasse,
            punkt: self.punkt,
            wert: self.wert,
            hoehe: self.hoehe,
            flaeche: self.flaeche,
            wand: self.wand,
            einheit: "",
            beleg: &self.beleg,
            faktor: e.faktoren.get(&self.code),
        }
    }
}
/// Zuordnung für DE nach den Kurzbezeichnungen des Katalogs. Bäder, Flure,
/// Technik, Treppen und Garagen hängen vom Gebäude ab und bleiben offen.
fn vorschlag(nutzung: &str, quer: Option<bool>) -> R<&'static str> {
    match nutzung.trim().to_lowercase().as_str() {
        "wohnen" | "wohnraum" | "wohnzimmer" | "schlafen" | "schlafzimmer" | "kinderzimmer"
        | "hotelzimmer" | "bettenzimmer" => match quer {
            Some(true) => Ok("A2"),
            Some(false) => Ok("A3"),
            None => Err("Querverteilung der Decke angeben, davon hängt A2 oder A3 ab".into()),
        },
        "büro" | "büroraum" | "einzelbüro" | "praxis" => Ok("B1"),
        "unterricht" | "unterrichtsraum" | "klassenzimmer" | "kita" => Ok("C1"),
        "hörsaal" | "kino" => Ok("C2"),
        "museum" | "ausstellung" | "foyer" => Ok("C3"),
        "lager" | "lagerraum" | "bibliothek" => Ok("E1.2"),
        "" => Err("Nutzung im Raumbuch fehlt".into()),
        _ => Err(format!(
            "Nutzung „{}“ ist keiner Kategorie eindeutig zugeordnet",
            nutzung.trim()
        )),
    }
}
/// LIVE-02 · Katalogwert zur Nutzung im Raumbuch. Stahlbetondecken verteilen
/// quer, deshalb gilt beim Wohnen A2.
pub(crate) fn raumlast(nutzung: &str) -> R<(&'static str, f64)> {
    kategorielast(vorschlag(nutzung, Some(true))?)
}
pub(crate) fn kategorielast(code: &str) -> R<(&'static str, f64)> {
    let z = katalogzeile("DE", code)?;
    let q = z.q.ok_or_else(|| format!("Kategorie „{code}“ hat keinen festen Katalogwert"))?;
    Ok((z.code, q))
}
fn katalogzeile(land: &str, code: &str) -> R<Zeile> {
    let raum = if land == "DE" {
        code.starts_with(['A', 'B', 'C', 'D', 'T', 'Z']) || matches!(code, "E1.1" | "E1.2" | "E2.1")
    } else {
        matches!(code, "A" | "B" | "C" | "D" | "E" | "AT")
    };
    liste(land == "DE")
        .into_iter()
        .find(|z| raum && z.code == code)
        .ok_or_else(|| format!("Kategorie „{code}“ ist keine Raumnutzung des Katalogs"))
}
impl Eingabe {
    fn regel_fuer(&self, q: &Planraum, geschoss: &str) -> R<Nutzung> {
        let passend: Vec<_> = self
            .nutzungen
            .iter()
            .filter(|n| {
                n.nutzung.trim().to_lowercase() == q.nutzung.trim().to_lowercase()
                    && (n.geschoss.is_empty() || n.geschoss == geschoss)
            })
            .collect();
        let genau: Vec<_> = passend.iter().filter(|n| !n.geschoss.is_empty()).collect();
        let wahl = match (genau.as_slice(), passend.as_slice()) {
            ([n], _) => Some(**n),
            ([], [n]) => Some(*n),
            ([], []) => None,
            _ => return Err("Mehrere Regeln für dieselbe Nutzung".into()),
        };
        if let Some(n) = wahl {
            return Ok(n.clone());
        }
        if self.land != "DE" {
            return Err(format!(
                "Nutzung „{}“ braucht eine belegte Regel nach ÖNORM",
                q.nutzung.trim()
            ));
        }
        Ok(Nutzung {
            nutzung: q.nutzung.clone(),
            code: vorschlag(&q.nutzung, self.querverteilung)?.into(),
            ..Default::default()
        })
    }
    /// Klasse für den Lastmanager und die zugehörige Einwirkung.
    fn klasse(
        &self,
        basis: &str,
        n: &Nutzung,
        wand: Option<f64>,
    ) -> R<(lastmanager::Nutzung, Fallansatz)> {
        let z = katalogzeile(&self.land, &n.code)?;
        let quelle = if beleg(&n.beleg) {
            &n.beleg
        } else {
            &self.beleg
        };
        let mut name = n.code.clone();
        if !n.klasse.is_empty() {
            name += &format!(" {}", n.klasse);
        }
        if let Some(w) = wand {
            name += &format!(" mit Trennwänden bis {w} kN/m");
        }
        let a = Fallansatz {
            code: n.code.clone(),
            klasse: n.klasse.clone(),
            wert: n.qk,
            hoehe: n.grenze.filter(|_| n.code == "A1"),
            flaeche: n.grenze.filter(|_| n.code == "D1"),
            wand,
            punkt: false,
            beleg: quelle.clone(),
        };
        let fall = format!("Q {name}");
        let x = vorgabe::ansetzen(
            &fall,
            &self.rahmen(basis),
            &a.vorgabe(self),
            &Aktion::default(),
        )?;
        let k = lastmanager::Nutzung {
            name,
            fall,
            kategorie: if self.land == "DE" {
                n.code.clone()
            } else {
                n.klasse.clone()
            },
            herkunft: z.quelle.into(),
            qk: Some(x.wert),
            einzelkn: n.einzelkn.or(z.punkt),
            beleg: quelle.clone(),
            bedingungen: z.hinweis.into(),
            tabelle: n.code.clone(),
            grenze: n.grenze,
        };
        Ok((k, a))
    }
}
impl Lauf<'_> {
    /// Bodenaufbauten aus PLAN mit belegten Wichten füllen.
    fn aufbauten(&mut self, buch: &mut Buch) {
        let mut entfallen = BTreeSet::new();
        for a in &mut buch.aufbauten {
            let mut quellen = vec![];
            let mut fehlt = None;
            for l in &mut a.lagen {
                match self.e.wichte(&l.material) {
                    Ok(g) => {
                        l.wichte = g.wichte;
                        l.beleg = g.quelle.clone();
                        quellen.push(g.quelle.clone());
                    }
                    Err(e) => fehlt = Some(e),
                }
            }
            a.fall = G.into();
            a.beleg = quellen.join(" · ");
            if let Some(e) = fehlt {
                entfallen.insert(a.name.clone());
                self.offen.push(Offen {
                    kennung: format!("aufbau/{}", a.plan.as_ref().map_or("", |v| &v.platte)),
                    text: format!("{} · {e}", a.name),
                    sperre: false,
                });
            }
        }
        buch.aufbauten.retain(|a| !entfallen.contains(&a.name));
        for r in &mut buch.raeume {
            if entfallen.contains(&r.aufbau) {
                r.aufbau.clear();
            }
        }
    }
    pub(super) fn raeume(
        &mut self,
        buch: &mut Buch,
        zuschlag: &BTreeMap<usize, f64>,
    ) -> BTreeMap<String, Fallansatz> {
        self.aufbauten(buch);
        let mut faelle = BTreeMap::new();
        let mut klassen = BTreeMap::new();
        // Geschosse, in denen der Zuschlag wirkt oder in einem Raum fehlt.
        let mut wirkt = BTreeSet::new();
        let mut fehlt = BTreeSet::new();
        let p = self.p;
        for q in &p.raeume {
            let da = |r: &lastmanager::Raum| r.plan.as_ref().is_some_and(|u| u.key == q.key);
            if !buch.raeume.iter().any(da) {
                let grund = if q.offen.is_empty() {
                    "Raumnummer im Geschoss doppelt vergeben"
                } else {
                    &q.offen
                };
                self.melden(
                    &format!("raum/{}", q.key),
                    format!("{} · {grund}.", q.titel()),
                    false,
                );
            }
        }
        let mut raeume = std::mem::take(&mut buch.raeume);
        raeume.retain_mut(|r| {
            let Some(q) = r
                .plan
                .as_ref()
                .and_then(|u| p.raeume.iter().find(|q| q.key == u.key))
            else {
                return false;
            };
            let kennung = format!("raum/{}", q.key);
            let titel = r.titel();
            let mut offen = |text: String| {
                self.offen.push(Offen {
                    kennung: kennung.clone(),
                    text: format!("{titel} · {text}."),
                    sperre: false,
                })
            };
            if !q.offen.is_empty() {
                offen(format!("Kontur offen: {}", q.offen));
                return false;
            }
            if r.traeger.is_empty() {
                offen("Keine eindeutige tragende Platte unter dem Raum".into());
                return false;
            }
            let wand = zuschlag.get(&q.geschoss).copied();
            let ergebnis = self.e.regel_fuer(q, &r.geschoss).and_then(|n| {
                if n.code == "A1"
                    && p.geschosse
                        .get(q.geschoss)
                        .is_some_and(|g| g.licht > 1.8 + 1e-8)
                {
                    return Err("A1 gilt nur bis 1,80 m lichter Höhe".into());
                }
                if n.code == "D1" && q.flaeche > n.grenze.unwrap_or(50.) {
                    return Err("D1 gilt nur bis zur angegebenen Verkaufsfläche".into());
                }
                let mit = wand.filter(|_| n.code.starts_with(['A', 'B', 'C', 'D']));
                if wand.is_some() {
                    if mit.is_some() {
                        wirkt.insert(q.geschoss);
                    } else {
                        fehlt.insert(q.geschoss);
                    }
                }
                // Der Zuschlag kennt nur zwei Stufen, 3 und 5 kN/m.
                let stufe = mit.map(|w| if w <= 3. { 3. } else { 5. });
                self.e.klasse(&self.basis, &n, stufe)
            });
            r.begruendung = "Umfang und offene Punkte stehen im Lastansatz.".into();
            match ergebnis {
                Ok((k, a)) => {
                    r.klasse = k.name.clone();
                    faelle.insert(k.fall.clone(), a);
                    klassen.insert(k.name.clone(), k);
                    true
                }
                Err(e) => {
                    offen(e);
                    !r.aufbau.is_empty()
                }
            }
        });
        buch.raeume = raeume;
        buch.klassen = klassen.into_values().collect();
        for g in zuschlag.keys() {
            if !wirkt.contains(g) || fehlt.contains(g) {
                let name = p.ebenen.get(*g).cloned().unwrap_or_default();
                self.melden(
                    &format!("trennwand/{name}"),
                    format!("{name} · Der Zuschlag gilt nur in Räumen der Kategorien A bis D. Trennwände in den übrigen Räumen als Linienlast ansetzen."),
                    false,
                );
            }
        }
        faelle
    }
}
#[cfg(test)]
pub(super) fn vorschlag_test(nutzung: &str, quer: Option<bool>) -> R<&'static str> {
    vorschlag(nutzung, quer)
}
