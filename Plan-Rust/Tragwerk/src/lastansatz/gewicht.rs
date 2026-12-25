//! Ständige Lasten. Jede Quelle liefert genau einen Anteil: Tragschicht,
//! Schichten der Wand oder des Dachs, Bodenaufbau, Trennwand.
use super::{ablauf::Lauf, *};
use crate::{lastmanager::Buch, lastmodelle, plan::Bauteil};
use serde_json::Value;

/// Schichten einer Wand aus dem Projektkopf von PLAN in mm.
struct Wandaufbau {
    schichten: Vec<Schicht>,
    kern: f64,
}
/// Der Wandaufbau steht in PLAN am Projekt, nicht an der Wandzeile.
fn wandaufbauten(p: &Plan) -> BTreeMap<String, Wandaufbau> {
    let mut out = BTreeMap::new();
    let Some(bild) = &p.bild else { return out };
    let Ok(kopf) = serde_json::from_slice::<Value>(&bild.project) else {
        return out;
    };
    for (token, zeile) in bild.rows.iter().filter(|(_, z)| z.class == "WALL") {
        let w = &kopf["book"]["walls"][zeile.local.to_string()];
        let mm = |k: &str| w[k].as_f64().filter(|x| x.is_finite() && *x >= 0.);
        let (Some(kern), Some(aussen), Some(daemmung), Some(innen)) =
            (mm("core"), mm("outside"), mm("insulation"), mm("inside"))
        else {
            continue;
        };
        let platte = if w["wood"] == true {
            "Holzfaser"
        } else {
            "Mineralwolle"
        };
        let schichten = [
            ("Außenputz", aussen),
            (platte, daemmung),
            ("Innenputz", innen),
        ]
        .into_iter()
        .filter(|(_, d)| *d > 0.)
        .map(|(stoff, dicke_mm)| Schicht {
            stoff: stoff.into(),
            dicke_mm,
        })
        .collect();
        out.insert(token.clone(), Wandaufbau { schichten, kern });
    }
    out
}
fn hoehe(t: &crate::system::Körper) -> f64 {
    let z = |f: fn(f64, f64) -> f64, a: f64| t.eckpunkte().iter().fold(a, |x, q| f(x, q[2]));
    z(f64::max, f64::NEG_INFINITY) - z(f64::min, f64::INFINITY)
}
impl Lauf<'_> {
    /// Eigengewicht der Tragschichten über den Lastmanager.
    pub(super) fn tragwerk(&mut self, buch: &mut Buch) {
        let mut offen = vec![];
        let mut quellen = BTreeSet::new();
        for t in &mut self.s.teile {
            if t.rolle == Rolle::Offen {
                offen.push(t.id.clone());
            }
            if t.rolle != Rolle::Tragend
                || self
                    .fremd
                    .iter()
                    .any(|l| l.id == t.id && (l.eigengewicht || l.manuelles_gewicht))
            {
                continue;
            }
            let kennung = format!("bauteil/{}", t.id);
            if t.wichte.is_none() {
                match self.e.wichte(&t.material) {
                    Ok(_) if t.gesperrt => {
                        self.offen.push(Offen {
                            kennung,
                            text: "Bauteil ist gesperrt und hat keine Wichte.".into(),
                            sperre: false,
                        });
                        continue;
                    }
                    Ok(g) => {
                        t.wichte = Some(g.wichte);
                        quellen.insert(format!("{} {} kN/m³ · {}", t.material, g.wichte, g.quelle));
                    }
                    Err(text) => {
                        self.offen.push(Offen {
                            kennung,
                            text,
                            sperre: false,
                        });
                        continue;
                    }
                }
            }
            if t.versatz.is_none() {
                self.offen.push(Offen {
                    kennung,
                    text: "Achsversatz festlegen, sonst bleibt das Eigengewicht offen.".into(),
                    sperre: false,
                });
                continue;
            }
            buch.eigen.insert(t.id.clone());
        }
        if !offen.is_empty() {
            let text = format!("Tragfunktion offen: {}", offen.join(", "));
            self.melden("tragfunktion", text, true);
        }
        buch.eigenfall = G.into();
        buch.eigenbeleg = format!("{} · {}", self.e.beleg, Vec::from_iter(quellen).join(" · "));
        buch.eigenbeleg.truncate(
            (0..=buch.eigenbeleg.len().min(4000))
                .rev()
                .find(|&i| buch.eigenbeleg.is_char_boundary(i))
                .unwrap_or_default(),
        );
    }
    /// Putz, Dämmung und Dachaufbau. Steckt eine Schicht bereits in der Dicke
    /// der Schale, wird sie nicht noch einmal angesetzt.
    pub(super) fn schichten(&mut self) {
        let mut plan = wandaufbauten(self.p);
        for t in self.s.teile.clone() {
            if t.rolle != Rolle::Tragend || !t.flaeche {
                continue;
            }
            let eigene = self.e.schichten.get(&t.id);
            let aus_plan = plan.remove(&t.id);
            let kennung = format!("schichten/{}", t.id);
            if let (Some(w), None) = (&aus_plan, eigene) {
                let summe: f64 = w.schichten.iter().map(|s| s.dicke_mm).sum();
                if summe > 0. && (t.b * 1000. - w.kern).abs() > 0.5 {
                    self.melden(
                        &kennung,
                        format!(
                            "Schale {:.0} mm enthält Schichten, Tragschicht in PLAN {:.0} mm. Angesetzt ist nur die volle Schalendicke. Dicke auf die Tragschicht setzen oder den Ansatz begründen.",
                            t.b * 1000.,
                            w.kern
                        ),
                        false,
                    );
                    continue;
                }
            }
            let Some(lagen) = eigene.or(aus_plan.as_ref().map(|w| &w.schichten)) else {
                continue;
            };
            if lagen.is_empty() {
                continue;
            }
            match self.schichtlast(&t, lagen) {
                Ok(l) => self.s.lasten.push(l),
                Err(e) => self.melden(&kennung, e, false),
            }
        }
    }
    fn schichtlast(&self, t: &crate::system::Körper, lagen: &[Schicht]) -> R<Last> {
        let mut out = vec![];
        let mut quellen = vec![];
        for l in lagen {
            let g = self.e.wichte(&l.stoff)?;
            quellen.push(g.quelle.as_str());
            out.push(lastmodelle::Schicht {
                name: l.stoff.clone(),
                dicke: l.dicke_mm / 1000.,
                wichte: g.wichte,
            });
        }
        let modell = lastmodelle::Modell {
            land: self.e.land.clone(),
            ausgabe: self.e.teil11().into(),
            fundstelle: quellen.join(" · "),
            ursprung: format!("Schichten · {}", t.id),
            ansatz: lastmodelle::Ansatz::Schichten {
                lagen: out,
                tragend: false,
            },
            ..Default::default()
        };
        lastmodelle::lastzeile(t, self.p, G, modell)
    }
    /// Nichttragende Wände. Liefert je Geschoss die maßgebende Wandlast in kN/m
    /// für den pauschalen Zuschlag. Schwerere Wände werden Linienlasten.
    pub(super) fn trennwaende(&mut self) -> BTreeMap<usize, f64> {
        let mut zuschlag = BTreeMap::<usize, f64>::new();
        let mut fuellungen = vec![];
        let p = self.p;
        for t in &p.teile {
            let nichttragend = self
                .s
                .teile
                .iter()
                .any(|k| k.id == t.token && k.rolle == Rolle::Nichttragend);
            if self.fremd.iter().any(|l| l.quelle == t.token) {
                continue;
            }
            match t.art.as_str() {
                "Wand" if nichttragend => match self.trennwand(t) {
                    Ok(Some(q)) => {
                        let v = zuschlag.entry(t.geschoss).or_default();
                        *v = v.max(q);
                    }
                    Ok(None) => {}
                    Err(e) => self.melden(&format!("trennwand/{}", t.token), e, false),
                },
                "Tür" | "Fenster" => fuellungen.push(t.token.as_str()),
                "Treppe" if nichttragend => self.melden(
                    &format!("treppe/{}", t.token),
                    "Gewicht und Nutzlast der Treppe an den Auflagern ansetzen.".into(),
                    false,
                ),
                _ => {}
            }
        }
        if !fuellungen.is_empty() {
            let text = format!(
                "Gewicht von Fenstern und Türen nicht angesetzt: {}",
                fuellungen.join(", ")
            );
            self.melden("fuellungen", text, false);
        }
        zuschlag
    }
    fn trennwand(&mut self, t: &Bauteil) -> R<Option<f64>> {
        let w = &self.e.trennwand;
        if w.art == Wandart::Offen {
            return Err("Trennwand als Zuschlag oder als Linienlast ansetzen.".into());
        }
        if !pos(w.wichte) || !beleg(&w.quelle) {
            return Err("Mittlere Wichte der Trennwände mit Quelle ergänzen.".into());
        }
        let q = t.dicke * t.hoehe * w.wichte;
        if w.art == Wandart::Zuschlag {
            if self.e.land != "DE" {
                return Err("Für AT ist kein Zuschlag hinterlegt. Linienlast wählen.".into());
            }
            if q <= 5. {
                return Ok(Some(q));
            }
            self.hinweise.push(format!(
                "{} · {q:.2} kN/m liegt über 5 kN/m und wird als Linienlast angesetzt.",
                t.token
            ));
        }
        let g = self
            .p
            .geschosse
            .get(t.geschoss)
            .ok_or("Höhenbezug der Trennwand fehlt.")?;
        if !self
            .s
            .teile
            .iter()
            .any(|k| k.id == g.platte && k.flaeche && k.rolle == Rolle::Tragend)
        {
            return Err(format!("Tragende Platte {} fehlt.", g.platte));
        }
        let zeilen = crate::gebaeude::trennwand(self.p, t, w.wichte, G, &g.platte, g.mitte)?;
        self.s.lasten.extend(zeilen);
        Ok(None)
    }
    /// Überdeckung von Wand und Platte. Die Schalen laufen bis zur Plattenmitte,
    /// das Volumen am Knoten zählt dadurch in beiden Bauteilen.
    pub(super) fn knoten(&mut self) {
        let mut summe = 0.;
        for t in self
            .s
            .teile
            .iter()
            .filter(|t| t.rolle == Rolle::Tragend && t.flaeche)
        {
            let Some(i) = self.p.index(&t.id) else {
                continue;
            };
            let w = &self.p.teile[i];
            if w.art != "Wand" || w.hoehe <= 0. {
                continue;
            }
            let mehr = (hoehe(t) - w.hoehe).max(0.);
            summe += mehr * w.laenge() * t.b * t.wichte.unwrap_or_default();
        }
        if summe > 1e-6 {
            self.hinweise.push(format!(
                "Knoten · Wandschalen reichen bis zur Plattenmitte. {summe:.2} kN Wandgewicht liegen über der Wandhöhe in PLAN und bleiben auf der sicheren Seite enthalten."
            ));
        }
    }
}
