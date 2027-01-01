//! Zugang für den Bemessungslauf in STRUCT. Ein Kandidat für Maße und Lagen
//! wird mit der vorhandenen Fundamentbemessung geprüft. Hier entstehen keine
//! eigenen Rechenverfahren, keine Bestätigung und keine Freigabe.
use super::*;
use std::cell::Cell;

/// Stabdurchmesser wie in der Lagenwahl der Flächenbewehrung.
const DURCHMESSER: [f64; 7] = [8., 10., 12., 14., 16., 20., 25.];
/// Suchraster der Teilung in mm. Zulässig ist nur, was der Nachweis bestätigt.
const TEILUNG: [f64; 7] = [100., 125., 150., 175., 200., 225., 250.];
/// Einträge zu Angaben oder gesonderten Nachweisen. Ein größeres Fundament
/// behebt sie nicht. Jeder andere offene Punkt verwirft den Kandidaten.
const ANGABEN: [&str; 6] = [
    "Deckung, Dauerhaftigkeit",
    "Verbundbedingungen, Querzug",
    "Rissgrenze und Mindeststahl",
    "SLS_CHAR für",
    "SLS_QP für",
    "Horizontaler Lastabtrag",
];
const LAENGLICH: &str = "Große oder längliche Stütze";
const BESTAETIGUNG: &str = "Quellen, Betonspezifikation und Zuordnung";

/// Kandidat. Längen in mm, Sohlenmittelpunkt in m, Wichten in kN/m³.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mass {
    pub ort: Ort,
    pub winkel: f64,
    pub b: P,
    pub h: f64,
    /// Lasteinleitungsfläche und ihre Lage zum Sohlenmittelpunkt.
    pub c: P,
    pub mitte: P,
    pub tiefe: f64,
    pub beton: f64,
    pub erde: f64,
    pub satt: f64,
    pub wasser: f64,
    pub boden: String,
    /// Streifen unter einer Wand in x. Nur die Kragarme in y tragen.
    pub wand: bool,
}
/// Einwirkung aus dem geotechnischen Nachweis desselben Kandidaten.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Einwirkung {
    pub name: String,
    pub art: String,
    pub beleg: String,
    pub aktion: [f64; 6],
    pub wasser_mm: f64,
    pub faktoren: Ort,
    pub kombination: String,
    /// Zur Kontrolle der Übergabe. Abweichungen brechen die Rechnung ab.
    pub gewichte: Ort,
    pub druck: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Wahl {
    /// Durchmesser und Teilung in mm je Lage.
    pub lagen: [(&'static str, f64, f64); 4],
    pub ausnutzung: f64,
    /// Lastfall und Einzelnachweis.
    pub massgebend: (String, String),
    pub masse_kg: f64,
    /// Winkelhaken an beiden Enden der unteren Stäbe.
    pub endhaken: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Befund {
    pub wahl: Option<Wahl>,
    /// Fehlende Angaben oder gesonderte Nachweise.
    pub offen: Vec<String>,
    /// Warum keine Bewehrung ausreicht.
    pub gruende: Vec<String>,
    pub laeufe: usize,
}
/// Beton, Stahl, Deckung und Belege aus dem gespeicherten Fundamententwurf.
#[derive(Clone, Debug)]
pub struct Vorlage {
    f: Fundament,
    deckung_bestaetigt: bool,
}
impl crate::Stand {
    /// Eintrag mit einer der Kennungen, sonst der einzige vorhandene Eintrag.
    pub fn fundamentvorlage(&self, ids: &[&str]) -> Result<Vorlage, String> {
        let alle = self.fundament.as_ref().map_or(&[][..], |e| &e.fundamente);
        let einziger = if alle.len() == 1 { alle.first() } else { None };
        let f = ids
            .iter()
            .find_map(|id| alle.iter().find(|f| f.id == *id))
            .or(einziger)
            .ok_or(if alle.is_empty() {
                "Fundamentbewehrung · Kein Eintrag mit Beton, Betonstahl, Betondeckung und Belegen vorhanden."
            } else {
                "Fundamentbewehrung · Mehrere Einträge, keiner gehört zu diesem Bauteil. Vorlage eindeutig zuordnen."
            })?;
        let deckung_bestaetigt = f.deckung.as_ref().is_some_and(|v| {
            f.verlegen()
                .and_then(|p| p.deckung(f))
                .and_then(|g| g.pruefen(v, &f.land, &f.region, &f.id, f.fck, Some(f.dg)))
                .is_ok_and(|e| !e.offen.iter().any(|m| m.starts_with(BESTAETIGUNG)))
        });
        // Der Anschluss gehört zu einer bestimmten Stütze oder Wand. Für andere
        // Bauteile bleibt der horizontale Lastabtrag offen.
        let mut f = f.clone();
        if !f.anschluss.as_ref().is_some_and(|a| a.gilt(&f.id, ids)) {
            f.anschluss = None;
        }
        Ok(Vorlage {
            f,
            deckung_bestaetigt,
        })
    }
}
struct Probe {
    fehler: Vec<String>,
    angaben: Vec<String>,
    eta: f64,
    fall: String,
    nachweis: String,
    kg: f64,
    d: f64,
    stanzen: f64,
}
impl Probe {
    fn wert(&mut self, fall: &str, eta: f64, name: String) {
        // Ein nicht auswertbarer Wert darf nie als erfüllt gelten.
        if !eta.is_finite() {
            self.fehler
                .push(format!("{fall} · {name} ohne Zahlenwert."));
        } else if eta > self.eta {
            self.eta = eta;
            self.fall = fall.into();
            self.nachweis = name;
        }
    }
    fn grund(&self) -> Option<String> {
        if let Some(m) = self.fehler.first() {
            return Some(m.clone());
        }
        (self.eta > 1. + 1e-8)
            .then(|| format!("{} · {} (η = {})", self.fall, self.nachweis, z(self.eta)))
    }
}
fn setzen(f: &mut Fundament, lagen: std::ops::Range<usize>, (phi, teilung): (f64, f64)) {
    for l in &mut f.lagen[lagen] {
        *l = Lage { phi, teilung };
    }
}
impl Vorlage {
    /// Fehlende Werte, bevor ein Kandidat gerechnet wird.
    pub fn fehlt(&self, land: &str, region: &str) -> Vec<String> {
        let f = &self.f;
        let mut v = vec![];
        if f.land != land || f.region != region {
            v.push("Fundamentbewehrung · Land oder Bundesland weicht von der Gründung ab.".into());
        }
        for (name, ok) in [
            ("EC2-Ausgabe", beleg(&f.norm)),
            ("Beleg zur Geltung der EC2-Ausgabe", beleg(&f.normbeleg)),
            ("Beleg zum Berechnungsmodell", beleg(&f.verfahren)),
            ("Betonfestigkeit fck", f.fck > 0.),
            ("Streckgrenze fyk", f.fyk > 0.),
            ("Größtkorn", f.dg > 0.),
            ("Stahldichte", f.dichte > 0.),
            (
                "Betondeckung aller sechs Seiten",
                f.deck.iter().all(|c| *c > 0.),
            ),
            ("Rissbreitengrenze", f.wlim > 0.),
            (
                "Österreichischer Satz der Projektwerte zum NA",
                f.de() || f.at.is_some(),
            ),
        ] {
            if !ok {
                v.push(format!("Fundamentbewehrung · {name} fehlt."));
            }
        }
        v
    }
    fn kandidat(&self, m: &Mass, l: &[Einwirkung]) -> Fundament {
        // Die Kennung bleibt die der Vorlage, weil die Deckung daran gebunden
        // ist. Der Prüfername gilt nur für die Proberechnung.
        let mut f = Fundament {
            herkunft: None,
            vorlage: None,
            stand: String::new(),
            pruefer: "Kandidat".into(),
            ort: m.ort,
            winkel: m.winkel,
            b: m.b,
            h: m.h,
            c: m.c,
            mitte: m.mitte,
            tiefe: m.tiefe,
            beton: m.beton,
            erde: m.erde,
            satt: m.satt,
            wasser: m.wasser,
            boden: m.boden.clone(),
            ohne_gewicht: true,
            // Sohldruck unter einer aufstehenden Stütze oder Wand.
            quer_d: true,
            endhaken: false,
            ..self.f.clone()
        };
        f.ringe.clear();
        f.lasten = l
            .iter()
            .map(|q| Last {
                name: q.name.clone(),
                art: q.art.clone(),
                beleg: q.beleg.clone(),
                aktion: q.aktion,
                wasser_mm: q.wasser_mm,
                faktoren: q.faktoren,
                kombination: q.kombination.clone(),
                gewichte: Some(q.gewichte),
                druck: Some(q.druck),
                ecken: None,
                beta: None,
            })
            .collect();
        f
    }
    fn probe(&self, f: &mut Fundament, wand: bool) -> R<Probe> {
        if let Some(v) = &self.f.deckung {
            f.deckung = Some(f.verlegen()?.deckung(f)?.uebernehmen(v)?);
        }
        let e = if wand { f.streifen()? } else { f.rechnen("")? };
        let deckung = e.deckung.as_ref().map_or(&[][..], |d| &d.offen);
        let laenglich = f.c[0].max(f.c[1]) > 2. * f.c[0].min(f.c[1]);
        let mut p = Probe {
            fehler: vec![],
            angaben: vec![],
            eta: 0.,
            fall: String::new(),
            nachweis: String::new(),
            kg: e.bewehrung.masse_kg,
            d: e.bewehrung.d,
            stanzen: 0.,
        };
        // Schubfuge und Stahl in der Fuge hängen nicht von Maßen und Lagen des
        // Fundaments ab. Der ungünstigste Fall bleibt als offener Punkt.
        let (fuge, rest): (Vec<_>, Vec<_>) = e
            .fehler
            .iter()
            .cloned()
            .partition(|m| m.starts_with(anschluss::LASTABTRAG));
        p.fehler = rest;
        if !fuge.is_empty() {
            let schlecht = e
                .faelle
                .iter()
                .filter_map(|q| q.horizontal.as_ref()?.fuge.as_ref())
                .filter(|q| q.mangel.is_some())
                .max_by(|x, y| x.eta().total_cmp(&y.eta()));
            p.angaben.extend(
                schlecht
                    .and_then(|q| q.mangel.clone())
                    .or(fuge.into_iter().next()),
            );
        }
        for m in &e.offen {
            if m.starts_with(BESTAETIGUNG) && self.deckung_bestaetigt {
                continue;
            }
            if deckung.contains(m)
                || ANGABEN.iter().any(|a| m.starts_with(a))
                || laenglich && m.starts_with(LAENGLICH)
            {
                p.angaben.push(m.clone());
            } else {
                p.fehler.push(m.clone());
            }
        }
        let r = &e.regeln;
        for q in &e.faelle {
            let uls = q.art == "ULS_STR";
            for s in &q.schnitte {
                let ort = format!("{} · {}", s.rand, s.streifen);
                if uls {
                    p.wert(&q.name, s.eta_v, format!("Querkraft · {ort}"));
                }
                for l in &s.lagen {
                    let name = |a: &str| format!("{a} {} · {ort}", l.lage);
                    if uls {
                        p.wert(&q.name, l.eta, name("Biegung und Mindeststahl"));
                    }
                    if let Some(a) = &l.anker {
                        p.wert(&q.name, a.eta, name("Verankerung"));
                    }
                    let Some(g) = &l.gzg else { continue };
                    if q.art == "SLS_CHAR" {
                        p.wert(
                            &q.name,
                            g.sigma_s / (r.char_s * f.fyk),
                            name("Stahlspannung"),
                        );
                        p.wert(
                            &q.name,
                            g.sigma_c / (r.char_c * f.fck),
                            name("Betonspannung"),
                        );
                    }
                    if q.art == "SLS_QP" {
                        p.wert(&q.name, g.wk_mm / f.wlim, name("Rissbreite"));
                    }
                }
            }
            if let Some(s) = &q.stanzen {
                p.wert(&q.name, s.kritisch.eta, "Durchstanzen".into());
                p.stanzen = p.stanzen.max(s.kritisch.eta);
            }
            if let Some(h) = &q.horizontal {
                self.waagrecht(&mut p, q, h, f, r);
            }
        }
        Ok(p)
    }
    /// Ausnutzungen aus der Horizontalkraft. Ein Mangel der Fuge ist bereits
    /// als offener Punkt erfasst.
    fn waagrecht(
        &self,
        p: &mut Probe,
        q: &Fall,
        h: &anschluss::Nachweis,
        f: &Fundament,
        r: &National,
    ) {
        if let Some(x) = h.fuge.as_ref().filter(|x| x.mangel.is_none()) {
            p.wert(&q.name, x.eta_v, "Schubfuge".into());
            p.wert(
                &q.name,
                x.eta_m.unwrap_or(f64::INFINITY),
                "Anschlussbewehrung".into(),
            );
        }
        if let Some(x) = &h.paar {
            p.wert(
                &q.name,
                x.eta,
                "Symmetrische Lasteinleitungen am Stützenfuß".into(),
            );
        }
        if let Some(x) = h.eta_stanzen {
            p.wert(&q.name, x, "Durchstanzen mit Horizontalkraft".into());
        }
        for s in &h.zug {
            let name = |a: &str| {
                format!(
                    "{a} mit Horizontalkraft {} · {} · {}",
                    s.lage, s.rand, s.streifen
                )
            };
            let Some(g) = &s.gzg else {
                p.wert(&q.name, s.eta, name("Biegung"));
                p.wert(&q.name, s.eta_v, name("Querkraft"));
                if let Some(k) = &s.anker {
                    p.wert(&q.name, k.eta, name("Verankerung"));
                }
                continue;
            };
            if q.art == "SLS_CHAR" {
                p.wert(
                    &q.name,
                    g.sigma_s / (r.char_s * f.fyk),
                    name("Stahlspannung"),
                );
                p.wert(
                    &q.name,
                    g.sigma_c / (r.char_c * f.fck),
                    name("Betonspannung"),
                );
            }
            if q.art == "SLS_QP" {
                p.wert(&q.name, g.wk_mm / f.wlim, name("Rissbreite"));
            }
        }
    }
    /// Kleinste gleiche Bewehrung aller vier Lagen, danach die kleinste
    /// ausreichende obere Bewehrung. Jeder Schritt ist eine volle Rechnung.
    pub fn waehlen(&self, m: &Mass, lasten: &[Einwirkung]) -> Befund {
        let mut f = self.kandidat(m, lasten);
        let mut raster: Vec<(f64, f64)> = DURCHMESSER
            .iter()
            .flat_map(|&d| TEILUNG.iter().map(move |&s| (d, s)))
            .collect();
        raster.sort_by(|x, y| {
            (flaeche(x.0) / x.1)
                .total_cmp(&(flaeche(y.0) / y.1))
                .then(x.0.total_cmp(&y.0))
        });
        let laeufe = Cell::new(0);
        let alle = std::mem::take(&mut f.lasten);
        // Vorprüfung mit der größten Druckkraft. Fällt sie durch, besteht die
        // volle Rechnung mit denselben Lagen auch nicht.
        let schwer: Vec<Last> = alle
            .iter()
            .filter(|l| l.art == "ULS_STR")
            .min_by(|x, y| x.aktion[2].total_cmp(&y.aktion[2]))
            .cloned()
            .into_iter()
            .collect();
        let ohne = |grund: String, laeufe: usize| Befund {
            gruende: vec![grund],
            laeufe,
            ..Default::default()
        };
        if schwer.is_empty() {
            return ohne("Keine ULS_STR-Kombination vorhanden.".into(), 0);
        }
        if !m.wand {
            // Schranke für das Durchstanzen: Die stärkste Bewehrung hat den
            // größten Bewehrungsgrad. Dünnere Stäbe vergrößern nur d, höchstens
            // bis h − cv. Die Ausnutzung fällt dabei langsamer als mit d³.
            setzen(&mut f, 0..4, (DURCHMESSER[6], TEILUNG[0]));
            f.lasten = schwer.clone();
            laeufe.set(1);
            if let Ok(p) = self.probe(&mut f, false) {
                if p.stanzen > ((m.h - f.deck[0]) / p.d).powi(3) {
                    return ohne(
                        format!(
                            "{} · Durchstanzen auch mit der stärksten Bewehrung überschritten (η = {}).",
                            schwer[0].name,
                            z(p.stanzen)
                        ),
                        1,
                    );
                }
            }
        }
        let pruefen = |f: &mut Fundament| -> R<Probe> {
            f.lasten = schwer.clone();
            laeufe.set(laeufe.get() + 1);
            if let Some(m) = self.probe(f, m.wand)?.grund() {
                return Err(m);
            }
            f.lasten = alle.clone();
            laeufe.set(laeufe.get() + 1);
            let p = self.probe(f, m.wand)?;
            p.grund().map_or(Ok(p), Err)
        };
        let mut gefunden = None;
        let mut grund = String::new();
        // Gerade Stäbe zuerst. Endhaken nur, wenn die Verankerung gefehlt hat.
        for haken in [false, true] {
            f.endhaken = haken;
            let mut anker = false;
            for (i, &q) in raster.iter().enumerate() {
                setzen(&mut f, 0..4, q);
                match pruefen(&mut f) {
                    Ok(p) => {
                        gefunden = Some((i, p));
                        break;
                    }
                    Err(e) => {
                        anker |= e.contains("Verankerung");
                        grund = e;
                    }
                }
            }
            if gefunden.is_some() || !anker {
                break;
            }
        }
        let Some((i, mut p)) = gefunden else {
            return ohne(grund, laeufe.get());
        };
        let mut bestes = f.clone();
        for &q in &raster[..i] {
            setzen(&mut f, 2..4, q);
            if let Ok(neu) = pruefen(&mut f) {
                bestes = f;
                p = neu;
                break;
            }
        }
        Befund {
            wahl: Some(Wahl {
                lagen: std::array::from_fn(|i| {
                    (LAGEN[i], bestes.lagen[i].phi, bestes.lagen[i].teilung)
                }),
                ausnutzung: p.eta,
                massgebend: (p.fall, p.nachweis),
                masse_kg: p.kg,
                endhaken: bestes.endhaken,
            }),
            offen: p.angaben,
            gruende: vec![],
            laeufe: laeufe.get(),
        }
    }
}
impl Fundament {
    /// Streifen unter einer durchgehenden Wand. Kontakt, Verlegung und
    /// Kragstreifen wie beim Einzelfundament, ohne Rundschnitt um die Wand.
    pub(super) fn streifen(&self) -> R<Ergebnis> {
        let (n, mut e) = self.grundlage("")?;
        for l in &self.lasten {
            let s = kontakt::Sohle::neu(self, l).map_err(|m| format!("{} · {m}", l.name))?;
            let schnitte = schnitte::kanten(self, &n, &s, l, &mut e, 2..4)?;
            let teile = (&schnitte[..], None);
            let horizontal = anschluss::rechnen(self, &n, &s, l, teile, true, &mut e)?;
            e.faelle.push(Fall {
                name: l.name.clone(),
                art: l.art.clone(),
                kombination: l.kombination.clone(),
                kontakt: s,
                schnitte,
                stanzen: None,
                horizontal,
            });
        }
        Ok(e)
    }
}

#[cfg(test)]
mod tests;
