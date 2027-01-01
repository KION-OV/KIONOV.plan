//! Achsen und Anschlüsse des räumlichen Stabwerks im selben Netz wie die Schalen.
use super::{flaechen::lot, Plan, Punkt, Rechnung, System, R};
use crate::{
    anschluss::{Anschluss, Stelle},
    bilanz::Rolle,
    fem::norm,
    gebaeude::{Ansatz, Art, Stab},
    plan::Bauteil,
    system::{minus, plus, Last},
    Lager,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    pub dachquerschnitt: [f64; 2],
    pub quelle: String,
    pub material: String,
    pub e_gpa: f64,
    pub nu: f64,
    pub wichte: f64,
    pub versatz: Punkt,
    pub gelenke: [bool; 2],
    /// Globale zusätzliche Streckenlasten in kN/m, ohne Eigengewicht.
    pub g: Punkt,
    pub q: Punkt,
    pub enden: [Ende; 2],
    /// Diskrete starre Verbinder an festen relativen Positionen.
    pub verbund: Vec<(f64, String)>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub durchgehend: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sohle: Option<super::streifen::Ansatz>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Ende {
    #[default]
    Offen,
    Frei,
    Knoten(String),
    Arm(String),
    Lager([bool; 6]),
}
impl Eingabe {
    pub fn ansatz(&self, t: &Bauteil) -> R<Ansatz> {
        if t.art == super::streifen::ART {
            self.sohle
                .as_ref()
                .ok_or("Bettung und Verbund mit der Bezugsplatte angeben.")?
                .pruefen()?;
            if self.enden != [Ende::Offen, Ende::Offen]
                || self.durchgehend
                || !self.verbund.is_empty()
                || self.gelenke.contains(&true)
                || self.versatz != [0.; 3]
                || self.quelle.trim().len() < 8
            {
                return Err("Streifen mit Beleg, Originalachse und genau einem Verbund zur Bezugsplatte angeben.".into());
            }
        } else if self.sohle.is_some()
            || self.enden.contains(&Ende::Offen)
            || self.quelle.trim().len() < 8
        {
            return Err("Begründung und beide Stabenden festlegen.".into());
        }
        if t.fach.linie.is_none() || !t.fach.annahmen.is_empty() {
            return Err(format!(
                "Achse und Querschnitt prüfen. {}",
                t.fach.annahmen.join(" · ")
            ));
        }
        if self
            .g
            .iter()
            .chain(&self.q)
            .any(|x| !x.is_finite() || x.abs() > 1e5)
        {
            return Err("Streckenlasten prüfen.".into());
        }
        if self.enden.iter().any(|e| match e {
            Ende::Knoten(z) | Ende::Arm(z) => z.is_empty() || z == &t.token,
            Ende::Lager(fix) => !fix.contains(&true),
            _ => false,
        }) || self
            .verbund
            .iter()
            .any(|(x, z)| !(*x > 0. && *x < 1.) || z.is_empty() || *z == t.token)
        {
            return Err("Ziel, Lagerung und Lage der Verbinder prüfen.".into());
        }
        let a = Ansatz {
            art: Art::Stab,
            beleg: self.quelle.clone(),
            material: self.material.clone(),
            e_gpa: self.e_gpa,
            nu: self.nu,
            wichte: self.wichte,
            stab: Some(Stab {
                hoehe_m: if t.art == "Dachstab" {
                    self.dachquerschnitt[1]
                } else {
                    t.hoehe
                },
                gelenke: self.gelenke,
                versatz: self.versatz,
            }),
            ..Default::default()
        };
        let mut teil = t.clone();
        if t.art == "Dachstab" {
            [teil.dicke, teil.hoehe] = self.dachquerschnitt;
        }
        a.pruefen(&teil)?;
        Ok(a)
    }
}
pub fn koppeln(s: &mut System, p: &Plan, daten: &BTreeMap<String, Eingabe>) -> R<()> {
    for (id, d) in daten {
        let t = &p.teile[p.index(id).ok_or_else(|| format!("{id} · Stab fehlt."))?];
        let [a, b] = t
            .fach
            .linie
            .ok_or("Stabachse fehlt.")?
            .map(|x| plus(x, d.versatz));
        if let Some(q) = &d.sohle {
            q.koppeln(s, t).map_err(|e| format!("{id} · {e}"))?;
        }
        let arm = |ort: Punkt, ziel: &str| -> R<Anschluss> {
            let k = s
                .teile
                .iter()
                .find(|k| k.id == ziel && k.rolle == Rolle::Tragend && k.flaeche)
                .ok_or_else(|| format!("{id} · Anschlussfläche {ziel} fehlt."))?;
            let fuss = lot(k, [ort[0], ort[1]])?;
            Ok(Anschluss {
                id: id.clone(),
                ziel: ziel.into(),
                stelle: Stelle::Global(ort),
                bezug: Stelle::Global(fuss),
            })
        };
        for (e, ort) in d.enden.iter().zip([a, b]).filter(|_| d.sohle.is_none()) {
            match e {
                Ende::Arm(ziel) => s.arme.push(arm(ort, ziel)?),
                Ende::Lager(fix) if fix.contains(&true) => s.lager.push(Lager {
                    ort,
                    fix: *fix,
                    ..Default::default()
                }),
                Ende::Knoten(ziel) if ziel != id && !ziel.is_empty() => (),
                Ende::Frei => (),
                _ => return Err(format!("{id} · Anschluss oder Lager bei {ort:?} m fehlt.")),
            }
        }
        if d.durchgehend {
            let [Ende::Arm(x), Ende::Arm(y)] = &d.enden else {
                return Err(format!(
                    "{id} · Für durchgehenden Verbund beide Enden über Arme anschließen."
                ));
            };
            if x != y || !d.verbund.is_empty() || d.gelenke.contains(&true) {
                return Err(format!("{id} · Durchgehender Verbund braucht dieselbe Fläche an beiden Enden ohne zusätzliches Gelenk oder Einzelverbinder."));
            }
            let t = s
                .teile
                .iter()
                .find(|t| t.id == *x)
                .ok_or("Verbundfläche fehlt.")?;
            s.verbund.push(crate::anschluss::linie::Linie {
                nur_enden: false,
                id: id.clone(),
                ziel: x.clone(),
                oben: [a, b],
                unten: [lot(t, [a[0], a[1]])?, lot(t, [b[0], b[1]])?],
            });
        }
        for (u, ziel) in &d.verbund {
            if !(*u > 0. && *u < 1.) {
                return Err(format!("{id} · Verbinder zwischen den Enden anordnen."));
            }
            s.arme.push(arm(plus(a, minus(b, a).map(|x| x * u)), ziel)?);
        }
        for (fall, v) in [("G", d.g), ("Q", d.q)] {
            if norm(v) > 0. {
                s.lasten.push(Last {
                    fall: fall.into(),
                    id: id.clone(),
                    quelle: id.clone(),
                    v,
                    ..Default::default()
                })
            }
        }
    }
    Ok(())
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Schnitt {
    pub ort: Punkt,
    /// Schnitt am positiven Ufer, lokale N, Qy, Qz, T, My, Mz in kN und kNm.
    pub wert: [f64; 6],
}
impl Rechnung {
    pub fn anschluesse(&self, daten: &BTreeMap<String, Eingabe>) -> R<()> {
        let m = self.netz();
        for (id, d) in daten {
            let mut elemente = m.staebe.iter().filter(|t| &t.4 == id);
            let erster = elemente
                .next()
                .ok_or_else(|| format!("{id} · Stab fehlt im Netz."))?;
            let letzter = elemente.last().unwrap_or(erster);
            if d.sohle.is_some() {
                if !m.sohlen.contains_key(id) || m.arme.iter().filter(|v| &v.id == id).count() < 2 {
                    return Err(format!("{id} · Bettung oder Verbund fehlt im Netz."));
                }
                continue;
            }
            for (e, i) in d.enden.iter().zip([erster.0, letzter.1]) {
                let verbunden = |ziel: &str| {
                    m.schalen
                        .iter()
                        .any(|(q, _, k)| k == ziel && q.contains(&i))
                        || m.staebe
                            .iter()
                            .any(|(a, b, _, _, k)| k == ziel && (*a == i || *b == i))
                };
                let ok = match e {
                    Ende::Knoten(ziel) => verbunden(ziel),
                    Ende::Arm(ziel) => m.arme.iter().any(|a| a.ende == i && &a.ziel == ziel),
                    Ende::Lager(_) => m.lager.contains(&i),
                    Ende::Frei => {
                        !m.lager.contains(&i)
                            && !m.schalen.iter().any(|(q, ..)| q.contains(&i))
                            && !m
                                .staebe
                                .iter()
                                .any(|(a, b, _, _, k)| k != id && (*a == i || *b == i))
                    }
                    Ende::Offen => false,
                };
                if !ok {
                    return Err(format!(
                        "{id} · Anschluss {e:?} bei {:.4?} m stimmt nicht mit dem Netz überein.",
                        m.punkte[i]
                    ));
                }
            }
        }
        Ok(())
    }
    pub fn schnittgroessen(&self, i: usize) -> BTreeMap<String, Vec<[Schnitt; 2]>> {
        let m = self.netz();
        let mut aus = BTreeMap::<String, Vec<_>>::new();
        for ((a, b, _, _, id), v) in m.staebe.iter().zip(&self.lauf().faelle[i].enden) {
            aus.entry(id.clone()).or_default().push([
                Schnitt {
                    ort: m.punkte[*a],
                    wert: std::array::from_fn(|j| -v[j]),
                },
                Schnitt {
                    ort: m.punkte[*b],
                    wert: std::array::from_fn(|j| v[j + 6]),
                },
            ]);
        }
        aus
    }
    pub fn auflager(&self, i: usize) -> Vec<(Punkt, [f64; 6])> {
        self.netz()
            .lager
            .iter()
            .map(|&k| self.netz().punkte[k])
            .zip(self.lauf().faelle[i].lager.iter().copied())
            .collect()
    }
}

impl Plan {
    pub fn dachstab(
        &mut self,
        token: String,
        titel: String,
        geschoss: usize,
        linie: [Punkt; 2],
        dicke: f64,
        hoehe: f64,
        beleg: Option<(bool, String, String)>,
    ) -> R<()> {
        if self.index(&token).is_some()
            || !token.starts_with("dach/")
            || geschoss >= self.geschosse.len()
        {
            return Err(format!("{token} · Ungültige Dachstabkennung oder Ebene."));
        }
        let tragangabe = beleg.map(|(tragend, quelle, stand)| crate::bilanz::Tragangabe {
            tragend,
            quelle,
            stand,
        });
        let rolle = if let Some(b) = &tragangabe {
            if b.quelle.trim().is_empty() || b.stand.trim().is_empty() {
                return Err(format!("{token} · Quelle und Stand der Tragangabe fehlen."));
            }
            // Die vorherige Zuordnung lief vor der Übernahme der PLAN-Sparren.
            self.meldungen.retain(|m| {
                m.kennung != token
                    || !m
                        .grund
                        .starts_with("Kein Bauteil mit dieser Kennung im Tragwerk.")
            });
            if b.tragend {
                Rolle::Tragend
            } else {
                Rolle::Nichttragend
            }
        } else {
            Rolle::Offen
        };
        let [a, b] = linie.map(|[x, y, _]| crate::plan::Pt { x, y });
        self.teile.push(Bauteil {
            token,
            art: "Dachstab".into(),
            geschoss,
            a,
            b,
            dicke,
            hoehe,
            bezug: None,
            fach: crate::bilanz::Quelle {
                linie: Some(linie),
                rolle,
                tragangabe,
                titel: Some(titel),
                ..Default::default()
            },
        });
        Ok(())
    }
}
