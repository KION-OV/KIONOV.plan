//! Lastbilder der Gebäudehülle auf die tragenden Flächen des Fachmodells
//! verteilen. Was keinen Empfänger hat, wird mit Fläche und Last genannt.
use super::*;
use crate::{
    lastmanager::feld::{Gebiet, Platte},
    lastmodelle::{
        wetter::gebaeude::{Flaeche, Lastbild},
        Ansatz, Schnee as Schneelast, Wind,
    },
    system::plus,
};

/// Größter Abstand zwischen der Dachfläche in PLAN und der Schalenmitte in m.
const ABSTAND: f64 = 0.6;

pub(crate) struct Ergebnis {
    pub bilder: Vec<Lastbild>,
    pub ausgabe: &'static str,
    pub beleg: String,
    /// Kennung und Text der Flächen ohne Empfänger.
    pub offen: Vec<(String, String)>,
}
struct Decke {
    id: String,
    platte: Platte,
    /// Umriss ohne Abzug der Öffnungen. Ihre Füllung trägt der Rand.
    umriss: Gebiet,
}
impl Decke {
    fn traegt(&self, ecken: &[Punkt; 4]) -> bool {
        let m = std::array::from_fn(|i| ecken.iter().map(|p| p[i]).sum::<f64>() / 4.);
        let ab = |p: Punkt| self.platte.heben([p[0], p[1]])[2] - p[2];
        let mitte = ab(m);
        self.umriss.enthaelt([m[0], m[1]])
            && mitte.abs() <= ABSTAND
            && ecken.iter().all(|&p| (ab(p) - mitte).abs() < 1e-4)
    }
}
impl Eingabe {
    /// Angaben, die der Lastansatz nur einmal führt.
    pub(crate) fn kopf(&mut self, land: &str, region: &str, datum: &str, rc: u8) {
        self.land = land.into();
        self.region = region.into();
        self.datum = datum.into();
        self.rc = rc;
    }
    pub(crate) fn seehoehe(&self) -> Option<f64> {
        self.hoehe
    }
    pub(crate) fn hat(&self, wind: bool) -> bool {
        if wind {
            self.wind.is_some()
        } else {
            self.schnee.is_some()
        }
    }
    pub(crate) fn hat_daecher(&self) -> bool {
        !self.daecher.is_empty()
    }
    /// Dächer aus PLAN lesen. Eigene Dächer mit der Kennung FREI- bleiben.
    pub(crate) fn aus_plan(&mut self, p: &Plan, s: &System) -> Vec<String> {
        let mut offen = vec![];
        self.daecher.retain(|d| d.id.starts_with("FREI-"));
        for d in geometrie::plan(p, s) {
            match d {
                Ok(d) => self.daecher.push(d),
                Err(e) => offen.push(e),
            }
        }
        offen
    }
    pub(crate) fn lastbilder(&self, wind: bool, s: &System, p: &Plan) -> R<Ergebnis> {
        fordern(
            !self.ort.trim().is_empty(),
            "Standort für Wind und Schnee angeben.",
        )?;
        let haus = Haus::neu(self, s, p)?;
        let (roh, beleg) = if wind {
            let w = self.wind.as_ref().ok_or("Windansatz fehlt.")?;
            (wind::bilder(self, &haus, w)?, &w.beleg)
        } else {
            let w = self.schnee.as_ref().ok_or("Schneeansatz fehlt.")?;
            fordern(
                !w.aussergewoehnlich,
                "Außergewöhnlicher Schnee ist noch nicht angeschlossen. Als eigene Einwirkung Ad erfassen.",
            )?;
            (schnee::bilder(self, &haus, w)?, &w.beleg)
        };
        let mut decken = vec![];
        for t in s.teile.iter().filter(|t| {
            t.flaeche
                && t.rolle == Rolle::Tragend
                && !t.gesperrt
                && geometrie::Wand::lesen(t).is_none()
        }) {
            let Ok(platte) = Platte::neu(t) else { continue };
            let umriss = Gebiet::neu(&platte.grundriss())?;
            decken.push(Decke {
                id: t.id.clone(),
                platte,
                umriss,
            });
        }
        let mut offen = BTreeMap::<(&str, &str), [f64; 2]>::new();
        let mut bilder = vec![];
        for b in &roh {
            for (dach, a) in b.luecken.iter().filter(|v| *v.1 > 1e-3) {
                let v = offen.entry(("fassade", dach)).or_default();
                v[0] = v[0].max(*a);
                v[1] = v[1].max(*a * b.druck_max);
            }
            let (ansatz, bezug, innen) = self.ansatz(b, wind)?;
            let null = innen / bezug;
            let mut flaechen = BTreeMap::<String, Flaeche>::new();
            let mut frei = BTreeMap::<&str, [f64; 2]>::new();
            for f in &b.zonen {
                let mut legen = |id: &str, ecken: [Punkt; 4], werte: [f64; 2]| {
                    let z = flaechen.entry(id.to_owned()).or_default();
                    if wind {
                        z.aussen = Some(f.richtung.map(|x| if x == 0. { 0. } else { -x }));
                    }
                    z.felder.push((ecken, werte.map(|w| (w + innen) / bezug)));
                };
                if let Kanal::Wand { id } = &f.transfer {
                    legen(id, f.ecken, f.werte);
                    continue;
                }
                for (ecken, werte, anteil) in teilen(f, &decken) {
                    let mut treffer = decken.iter().filter(|d| d.traegt(&ecken));
                    match (treffer.next(), treffer.next()) {
                        (Some(d), None) => {
                            let e = ecken.map(|q| d.platte.heben([q[0], q[1]]));
                            legen(&d.id, e, werte);
                        }
                        (Some(a), Some(c)) => {
                            return Err(format!(
                                "{} und {} liegen beide unter derselben Dachfläche. Tragende Fläche eindeutig wählen.",
                                a.id, c.id
                            ))
                        }
                        _ => {
                            let v = frei.entry(&f.dach).or_default();
                            v[0] += f.flaeche * anteil;
                            v[1] += f.flaeche * anteil * (werte[0] + werte[1]).abs() * 0.5;
                        }
                    }
                }
            }
            for (dach, [a, q]) in frei {
                let v = offen.entry(("dach", dach)).or_default();
                v[0] = v[0].max(a);
                v[1] = v[1].max(q);
            }
            fordern(
                !flaechen.is_empty(),
                "Keine tragende Dach- oder Wandfläche als Empfänger gefunden.",
            )?;
            bilder.push(Lastbild {
                fall: b.name.clone(),
                beleg: b.titel.clone(),
                ansatz,
                null,
                flaechen,
            });
        }
        let art = if wind { "Wind" } else { "Schnee" };
        let offen = offen
            .into_iter()
            .map(|((was, dach), [a, q])| {
                let text = if was == "fassade" {
                    format!("{art} · {a:.2} m² Fassade ohne tragende Wand (Dachrand, Giebel oder Sockel). Bis {q:.2} kN nicht angesetzt.")
                } else {
                    format!("{art} · {a:.2} m² Dach ohne tragende Fläche. Bis {q:.2} kN nicht angesetzt.")
                };
                (format!("{was}/{dach}/{}", art.to_lowercase()), text)
            })
            .collect();
        Ok(Ergebnis {
            bilder,
            ausgabe: quelle(&self.land, wind)?,
            beleg: beleg.clone(),
            offen,
        })
    }
    /// Kopf des Lastbilds, Bezugsdruck und Innendruckanteil in kN/m².
    fn ansatz(&self, b: &Bild, wind: bool) -> R<(Ansatz, f64, f64)> {
        if !wind {
            let w = self.schnee.as_ref().ok_or("Schneeansatz fehlt.")?;
            let (sk, ce, ct) = schnee::standort(self, w)?;
            let last = Schneelast {
                ort: self.ort.clone(),
                hoehe: self.hoehe,
                sk,
                ce,
                ct,
                dach: "Sonderform".into(),
                stellung: b.titel.clone(),
                ..Default::default()
            };
            return Ok((Ansatz::Schnee(last), sk * ce * ct, 0.));
        }
        let w = self.wind.as_ref().ok_or("Windansatz fehlt.")?;
        let d = b
            .zonen
            .iter()
            .filter_map(|f| f.aussen.as_ref())
            .find(|d| d.cpi.is_some())
            .ok_or("Lastbild ohne Innendruck.")?;
        let cpi = d.cpi.unwrap_or_default();
        let last = Wind {
            ort: self.ort.clone(),
            richtung: b.titel.clone(),
            gelaende: w.beleg.clone(),
            ze: d.ze,
            zi: d.zi,
            qp: [d.qp_e, d.qp_i],
            cpi: Some(cpi),
            ..Default::default()
        };
        Ok((Ansatz::Wind(last), d.qp_e, d.qp_i * cpi))
    }
}
/// Dachfeld an den Eckpunkten der tragenden Flächen schneiden. Der Anteil
/// bezieht sich auf die Fläche des ursprünglichen Felds.
fn teilen(f: &Feld, decken: &[Decke]) -> Vec<([Punkt; 4], [f64; 2], f64)> {
    let [a, b, _, d] = f.ecken;
    let (u, v) = (minus(b, a), minus(d, a));
    let k = usize::from(u[1].abs() > u[0].abs());
    let schnitte = |i: usize, start: f64, laenge: f64| {
        geometrie::teile(
            0.,
            1.,
            decken
                .iter()
                .flat_map(|d| d.platte.grundriss())
                .map(|q| (q[i] - start) / laenge),
        )
    };
    let (rs, ts) = (schnitte(k, a[k], u[k]), schnitte(1 - k, a[1 - k], v[1 - k]));
    let ort = |r: f64, t: f64| plus(a, plus(u.map(|x| x * r), v.map(|x| x * t)));
    let wert = |r: f64| f.werte[0] + (f.werte[1] - f.werte[0]) * r;
    let mut out = vec![];
    for r in &rs {
        for t in &ts {
            out.push((
                [
                    ort(r[0], t[0]),
                    ort(r[1], t[0]),
                    ort(r[1], t[1]),
                    ort(r[0], t[1]),
                ],
                [wert(r[0]), wert(r[1])],
                geometrie::laenge(*r) * geometrie::laenge(*t),
            ));
        }
    }
    out
}
