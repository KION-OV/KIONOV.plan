//! Wartung, Schnee und Wind. Rechenwerte kommen aus den Gebäudelasten,
//! Stellungen und Ausschlüsse führt das Wetterbuch.
use super::{ablauf::Lauf, nutzung::Fallansatz, *};
use crate::{
    einwirkung::vorgabe::{self, Vorgabe},
    lastmanager::feld::Platte,
    lastmodelle::{
        wetter::{
            gebaeude::{vorlage, Grundlage, Lastbild, Vorgabe as Huelle},
            Buch,
        },
        Ansatz,
    },
};

pub(super) const WARTUNG: &str = "Dach · Wartung";

/// Bezugsdruck des Lastbilds für den Beleg der Einwirkung.
fn bezug(b: &Lastbild) -> f64 {
    match &b.ansatz {
        Ansatz::Wind(w) => w.qp[0],
        Ansatz::Schnee(s) => s.sk * s.ce * s.ct,
        _ => 0.,
    }
}
impl Lauf<'_> {
    pub(super) fn wartung(&mut self) -> BTreeMap<String, Fallansatz> {
        let mut faelle = BTreeMap::new();
        let e = self.e;
        for (i, w) in e.wartung.iter().enumerate() {
            let fall = format!("H-{}", i + 1);
            let wert = w.wert.or_else(|| {
                let katalog = crate::einwirkung::katalog::liste(e.land == "DE");
                katalog.iter().find(|z| z.code == "H")?.punkt
            });
            let last = || -> R<Last> {
                let q = wert
                    .filter(|q| pos(*q))
                    .ok_or("Mannlast mit Quelle angeben.")?;
                let t = self
                    .s
                    .teile
                    .iter()
                    .find(|t| t.id == w.bauteil)
                    .ok_or("Dachfläche fehlt.")?;
                let platte = Platte::neu(t)?;
                if !platte.punkt(w.ort) {
                    return Err("Die Stelle liegt nicht auf der tragenden Dachfläche.".into());
                }
                Ok(Last {
                    fall: fall.clone(),
                    id: t.id.clone(),
                    v: [0., 0., -q],
                    punkt: Some(platte.heben(w.ort)),
                    ..Default::default()
                })
            };
            match last() {
                Ok(l) => {
                    self.s.lasten.push(l);
                    let quelle = if beleg(&w.beleg) { &w.beleg } else { &e.beleg };
                    faelle.insert(
                        fall,
                        Fallansatz {
                            code: "H".into(),
                            klasse: String::new(),
                            wert,
                            hoehe: None,
                            flaeche: None,
                            wand: None,
                            punkt: true,
                            beleg: quelle.clone(),
                        },
                    );
                }
                Err(x) => self.melden(&format!("wartung/{}", i + 1), x, false),
            }
        }
        if e.wartung.is_empty() && e.klima.as_ref().is_some_and(|k| k.hat_daecher()) {
            self.melden(
                "dach/wartung",
                "Mannlast für Wartung des Dachs an den maßgebenden Stellen ansetzen.".into(),
                false,
            );
        }
        faelle
    }
    pub(super) fn klima(&mut self) {
        let e = self.e;
        let mut k = match &e.klima {
            Some(k) => k.clone(),
            None => Default::default(),
        };
        k.kopf(&e.land, &e.region, &e.datum, e.rc);
        let mut huelle = Huelle {
            land: e.land.clone(),
            region: e.region.clone(),
            umfang: format!("Dach und Fassade aus dem PLAN-Modell · {}", e.beleg),
            ..Default::default()
        };
        let mut alle = vec![];
        for wind in [true, false] {
            let (kennung, code, name) = if wind {
                ("klima/wind", "W", "Wind")
            } else {
                ("klima/schnee", "S", "Schnee")
            };
            if !k.hat(wind) {
                self.melden(
                    kennung,
                    format!("{name} · Standort, Höhe, Zone und Gebäudeangaben fehlen."),
                    false,
                );
                continue;
            }
            let ergebnis = k.lastbilder(wind, &self.s, self.p).and_then(|r| {
                let druck = r.bilder.iter().map(bezug).fold(0., f64::max);
                let quelle = format!("{} · {}", r.ausgabe, r.beleg);
                let v = Vorgabe {
                    code,
                    wert: Some(druck),
                    hoehe: k.seehoehe(),
                    beleg: &quelle,
                    faktor: e.faktoren.get(code),
                    ..Default::default()
                };
                let a = vorgabe::ansetzen(
                    vorlage(wind),
                    &e.rahmen(&self.basis),
                    &v,
                    &Aktion::default(),
                )?;
                let g = Grundlage {
                    ausgabe: r.ausgabe.into(),
                    abschnitt: "Zonen und Beiwerte der Gebäudehülle".into(),
                    quelle: r.beleg.clone(),
                    aktion: a.aktion,
                };
                let mut probe = huelle.clone();
                *(if wind {
                    &mut probe.wind
                } else {
                    &mut probe.schnee
                }) = Some(g);
                // Jede Einwirkung einzeln prüfen, damit der Fehler zuordenbar bleibt.
                Buch::aus_gebaeude(&self.s, self.p, &probe, &r.bilder)?;
                Ok((r, probe))
            });
            match ergebnis {
                Ok((r, probe)) => {
                    huelle = probe;
                    alle.extend(r.bilder);
                    for (kennung, text) in r.offen {
                        self.melden(&kennung, text, false);
                    }
                }
                Err(x) => self.melden(kennung, format!("{name} · {x}"), false),
            }
        }
        if alle.is_empty() {
            return;
        }
        match Buch::aus_gebaeude(&self.s, self.p, &huelle, &alle) {
            Ok(s) => self.s = s,
            Err(x) => self.melden("klima", x, false),
        }
    }
}
