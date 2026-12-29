//! LAND-07 · Baugrube mit Bauwerk, Arbeitsraum, Verbau und Hinterfüllung,
//! dazu die Bilanz je Bodenklasse.
//!
//! Hier entstehen nur Geometrie und Mengen. Verbau, Stützwand und
//! Unterfangung bemisst der Arbeitsbereich Tragwerk. Was dafür noch fehlt,
//! steht in [`offen`].
use super::*;
use baugrund::{index, valid, Klasse, NAMEN, OFFEN};
use netz::meter;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Art {
    Boeschung,
    /// Senkrecht mit Verbau
    Verbau,
    /// Senkrecht an einem vorhandenen Bauwerk
    Bauwerk,
}
impl Art {
    pub const ALLE: [Self; 3] = [Self::Boeschung, Self::Verbau, Self::Bauwerk];
    pub fn name(self) -> &'static str {
        ["Böschung", "Verbau", "am Bauwerk"][self as usize]
    }
}
/// Senkrechte Seite. Kante k läuft von Ecke k zur nächsten, gezählt ab 0.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Seite {
    pub kante: usize,
    pub art: Art,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Fuellung {
    pub phase: u8,
    pub material: String,
    /// Höhe der Oberkante. Ohne Angabe bis zum Endgelände.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bis: Option<f64>,
}
/// Gefordertes Maß des Arbeitsraums mit seiner Quelle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Mindestmass {
    pub mass: f64,
    pub quelle: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Bau {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bauwerk: Vec<Pt>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mindest: Option<Mindestmass>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub seiten: Vec<Seite>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fuellung: Option<Fuellung>,
}
/// Wiedereinbau und Abfuhr einer Bodenklasse, feste Masse in m³.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Posten {
    pub klasse: Klasse,
    pub wiedereinbau: f64,
    pub abfuhr: f64,
}

fn abstand(p: Pt, a: Pt, b: Pt) -> f64 {
    let d = b - a;
    let s = ((p.x - a.x) * d.x + (p.y - a.y) * d.y) / (d.x * d.x + d.y * d.y);
    p.dist(a + d * s.clamp(0., 1.))
}
fn seiten(ring: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    ring.iter()
        .copied()
        .zip(ring.iter().copied().cycle().skip(1))
}
/// Sohle aus dem Umriss des Bauwerks mit eigenem Abstand je Seite. Die
/// Kanten behalten ihre Nummer.
pub(super) fn versatz(ring: &[Pt], mass: &[f64]) -> R<Vec<Pt>> {
    platte::pruefe(ring).map_err(|e| format!("Umriss des Bauwerks · {e}"))?;
    let n = ring.len();
    let sinn = seiten(ring)
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum::<f64>()
        .signum();
    let aussen = seiten(ring)
        .map(|(a, b)| {
            let d = (b - a) * (sinn / a.dist(b));
            Pt::new(d.y, -d.x)
        })
        .collect::<Vec<_>>();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let k = (i + n - 1) % n;
        let (u, v) = (aussen[k], aussen[i]);
        let det = u.x * v.y - u.y * v.x;
        let um = if det.abs() < 1e-9 {
            if (mass[k] - mass[i]).abs() > 1e-9 {
                return Err(format!(
                    "An Ecke {} laufen zwei Seiten geradeaus. Dort denselben Arbeitsraum wählen.",
                    i + 1
                ));
            }
            u * mass[k]
        } else {
            Pt::new(
                (mass[k] * v.y - mass[i] * u.y) / det,
                (u.x * mass[i] - v.x * mass[k]) / det,
            )
        };
        let p = ring[i] + um;
        let rund = |x: f64| (x * 1e6).round() / 1e6;
        out.push(Pt::new(rund(p.x), rund(p.y)));
    }
    platte::pruefe(&out).map_err(|_| {
        "Mit diesem Arbeitsraum überschneidet sich die Sohle. Maß verkleinern oder Umriss vereinfachen."
            .to_owned()
    })?;
    Ok(out)
}

impl Pit {
    pub(super) fn fuellung(&self) -> Option<&Fuellung> {
        self.bau.as_ref()?.fuellung.as_ref()
    }
    pub(super) fn bauwerk(&self) -> &[Pt] {
        self.bau.as_ref().map_or(&[], |b| b.bauwerk.as_slice())
    }
    fn seitenliste(&self) -> &[Seite] {
        self.bau.as_ref().map_or(&[], |b| b.seiten.as_slice())
    }
    /// Art der senkrechten Kante, sonst Böschung.
    pub(super) fn senkrecht(&self, kante: usize) -> Option<Art> {
        self.seitenliste()
            .iter()
            .find(|s| s.kante == kante)
            .map(|s| s.art)
    }
    pub(super) fn bau_pruefen(&self, ring: &[Pt], sohle: f64) -> R<()> {
        let Some(b) = self.bau.as_deref() else {
            return Ok(());
        };
        if !b.name.is_empty() && !valid(&b.name) {
            return Err("Name des Bauwerks prüfen.".into());
        }
        for (i, s) in b.seiten.iter().enumerate() {
            if s.kante >= ring.len()
                || s.art == Art::Boeschung
                || b.seiten[..i].iter().any(|q| q.kante == s.kante)
                || (!s.text.is_empty() && !valid(&s.text))
            {
                return Err(format!(
                    "Verbau an Kante {} passt nicht zur Sohle.",
                    s.kante.saturating_add(1)
                ));
            }
        }
        if !b.bauwerk.is_empty() {
            if b.bauwerk.len() > 64 {
                return Err("Umriss des Bauwerks mit höchstens 64 Ecken angeben.".into());
            }
            platte::pruefe(&b.bauwerk).map_err(|e| format!("Umriss des Bauwerks · {e}"))?;
            if !terrain::enclosed(&b.bauwerk, ring) {
                return Err("Das Bauwerk liegt nicht vollständig in der Sohle.".into());
            }
        }
        if let Some(m) = &b.mindest {
            if !(0. ..=10.).contains(&m.mass) || !valid(&m.quelle) {
                return Err("Mindestmaß des Arbeitsraums mit Quelle angeben.".into());
            }
        }
        if let Some(f) = &b.fuellung {
            if f.phase <= self.phase || f.phase > 16 {
                return Err("Hinterfüllung nach dem Aushub einplanen, bis Phase 16.".into());
            }
            if !valid(&f.material) {
                return Err("Material der Hinterfüllung angeben.".into());
            }
            if f.bis.is_some_and(|z| !(z > sohle && z <= 1e5)) {
                return Err("Hinterfüllung endet unter der Sohle.".into());
            }
        }
        Ok(())
    }
    /// Kleinster Abstand zwischen Bauwerk und Sohlkante mit ihrer Nummer.
    /// Seiten an einem vorhandenen Bauwerk zählen nicht.
    pub(super) fn arbeitsraum(&self) -> Option<(f64, usize)> {
        let (ring, haus) = (self.ring(), self.bauwerk());
        if haus.is_empty() {
            return None;
        }
        seiten(&ring)
            .enumerate()
            .filter(|(k, _)| self.senkrecht(*k) != Some(Art::Bauwerk))
            .map(|(k, (a, b))| {
                let ecken = haus.iter().map(|&p| abstand(p, a, b));
                let enden = seiten(haus).flat_map(|(p, q)| [abstand(a, p, q), abstand(b, p, q)]);
                (ecken.chain(enden).fold(f64::INFINITY, f64::min), k)
            })
            .min_by(|x, y| x.0.total_cmp(&y.0))
    }
    /// Bauwerk wandert beim Verschieben der Grube mit.
    pub(super) fn bau_schieben(&mut self, um: Pt) {
        for p in self.bau.iter_mut().flat_map(|b| &mut b.bauwerk) {
            *p = *p + um;
        }
    }
    /// Kante k ist jetzt geteilt. Beide Teile behalten ihre Art.
    pub(super) fn kante_teilen(&mut self, k: usize) {
        if let Some(b) = &mut self.bau {
            let doppelt = b.seiten.iter().find(|s| s.kante == k).cloned();
            for s in b.seiten.iter_mut().filter(|s| s.kante > k) {
                s.kante += 1;
            }
            if let Some(mut s) = doppelt {
                s.kante += 1;
                b.seiten.push(s);
            }
        }
    }
    /// Ecke k entfällt, die Kante davor läuft bis zur nächsten Ecke.
    pub(super) fn ecke_entfernt(&mut self, k: usize) {
        if let Some(b) = &mut self.bau {
            b.seiten.retain(|s| s.kante != k);
            for s in b.seiten.iter_mut().filter(|s| s.kante > k) {
                s.kante -= 1;
            }
        }
    }
    pub(super) fn bau_text(&self) -> String {
        let Some(b) = self.bau.as_deref() else {
            return String::new();
        };
        let mut v = vec![];
        if !b.bauwerk.is_empty() {
            v.push(format!(
                "Bauwerk {} · {} m²",
                if b.name.is_empty() {
                    "ohne Name"
                } else {
                    &b.name
                },
                meter(platte::flaeche(&b.bauwerk))
            ));
        }
        if let Some((m, k)) = self.arbeitsraum() {
            v.push(format!(
                "Arbeitsraum mindestens {} m, an Kante {}",
                meter(m),
                k + 1
            ));
        }
        if let Some(m) = &b.mindest {
            v.push(format!("Gefordert {} m nach {}", meter(m.mass), m.quelle));
        }
        for s in &b.seiten {
            let zusatz = if s.text.is_empty() {
                String::new()
            } else {
                format!(" · {}", s.text)
            };
            v.push(format!("Kante {} {}{zusatz}", s.kante + 1, s.art.name()));
        }
        if let Some(f) = &b.fuellung {
            v.push(format!(
                "Hinterfüllung in Phase {} mit {} {}",
                f.phase,
                f.material,
                f.bis
                    .map_or("bis Gelände".into(), |z| format!("bis {} m", meter(z)))
            ));
        }
        v.iter().map(|t| format!("\n{t}")).collect()
    }
}

impl Forms {
    /// Alle Phasen mit Aushub oder Hinterfüllung.
    pub(super) fn phasen(&self) -> BTreeSet<u8> {
        self.pit
            .iter()
            .flat_map(|p| [Some(p.phase), p.fuellung().map(|f| f.phase)])
            .flatten()
            .collect()
    }
}

/// Stand der Bodenklassen nach einer Phase, feste Masse in m³.
#[derive(Clone, Debug, Default)]
pub(super) struct Klassenbilanz {
    /// Aushub dieser Phase, zuletzt der Anteil ohne Einstufung.
    pub aushub: [f64; 4],
    pub lager: [f64; 4],
    /// Wiedereinbau und Abfuhr aller Phasen bisher, ohne Bodenklasse.
    pub ohne: f64,
    /// Hinterfüllung dieser Phase und der Teil, dessen Herkunft fehlt.
    pub fuellung: f64,
    pub fehlt: f64,
    /// Belastete Fläche und Aushubmenge dieser Phase.
    pub belastet: Vec<(usize, f64)>,
}
impl Klassenbilanz {
    pub(super) fn weiter(
        &self,
        forms: &Forms,
        stock: &Terrain,
        step: &grube::Step,
        stoffe: &[(String, f64)],
        flow: &phasen::Flow,
    ) -> R<Self> {
        let mut neu = Self {
            aushub: [0.; 4],
            lager: self.lager,
            ohne: self.ohne + flow.reuse + flow.haul,
            fuellung: step.fuellung,
            fehlt: 0.,
            belastet: vec![],
        };
        for (name, menge) in stoffe {
            let k = forms.klasse(name).map_or(OFFEN, |k| k as usize);
            neu.aushub[k] += menge;
            neu.lager[k] += menge;
        }
        let mut ein = flow.reuse + flow.supply;
        for (i, p) in flow.posten.iter().enumerate() {
            if flow.posten[..i].iter().any(|q| q.klasse == p.klasse) {
                return Err(format!("{} ist doppelt verplant.", p.klasse.name()));
            }
            let rest = neu.lager[p.klasse as usize] - p.wiedereinbau - p.abfuhr;
            if rest < -1e-6 {
                return Err(format!(
                    "Für {} sind {:.3} m³ mehr verplant, als im Lager liegen.",
                    p.klasse.name(),
                    -rest
                ));
            }
            neu.lager[p.klasse as usize] = rest.max(0.);
            // Oberboden gehört nicht in die Hinterfüllung.
            if p.klasse != Klasse::Oberboden {
                ein += p.wiedereinbau;
            }
        }
        neu.fehlt = (step.fuellung - ein).max(0.);
        for (i, l) in forms.lasten.iter().enumerate() {
            let m = l.menge(stock, &step.pieces)?;
            if m > 1e-6 {
                neu.belastet.push((i, m));
            }
        }
        Ok(neu)
    }
    /// Zeilen für Prüfblatt, Oberfläche und Agent. Belegte Klassen zuerst.
    pub(super) fn zeilen(&self) -> Vec<String> {
        let mut v = vec![];
        for k in 0..4 {
            if self.aushub[k] > 0.0005 || self.lager[k] > 0.0005 {
                v.push(format!(
                    "{} · Aushub {} · Lager {} m³",
                    NAMEN[k],
                    meter(self.aushub[k]),
                    meter(self.lager[k])
                ));
            }
        }
        if self.ohne > 0.0005 {
            v.push(format!(
                "Ohne Bodenklasse verplant {} m³, das Lager je Klasse ist eine Obergrenze",
                meter(self.ohne)
            ));
        }
        if self.fuellung > 0.0005 {
            v.push(format!(
                "Hinterfüllung {} m³, davon ohne Herkunft {} m³",
                meter(self.fuellung),
                meter(self.fehlt)
            ));
        }
        v
    }
}

/// Liegt neben der Kante das Bauwerk einer früheren Grube?
fn nachbar(forms: &Forms, i: usize, a: Pt, b: Pt) -> bool {
    let mitte = (a + b) * 0.5;
    forms.pit.iter().enumerate().any(|(j, q)| {
        j != i
            && q.phase < forms.pit[i].phase
            && seiten(q.bauwerk()).any(|(c, d)| abstand(mitte, c, d) < 0.01)
    })
}
/// Offene Punkte zu Baugrund, Baugrube und Mengen. Geometrie allein
/// beantwortet keinen davon.
pub(super) fn offen(
    forms: &Forms,
    stock: &Terrain,
    ziel: &Terrain,
    tin: &[[usize; 3]],
    cut: Option<&grube::Cut>,
    bills: &[phasen::Bill],
    datum: f64,
) -> R<Vec<String>> {
    let mut v = vec![];
    for name in forms.schichtnamen() {
        if forms.klasse(&name).is_none() {
            v.push(format!(
                "Schicht „{name}“ ist keiner Bodenklasse zugeordnet."
            ));
        }
    }
    for (i, b) in forms.bores.iter().enumerate() {
        let m = &b.mehr;
        if m.lage.is_none() || m.tiefe.is_none() {
            v.push(format!("Bohrung {} · Unsicherheit nicht angegeben.", i + 1));
        }
        if b.messungen().is_empty() {
            v.push(format!("Bohrung {} · Grundwasser nicht gemessen.", i + 1));
        }
    }
    for b in bills {
        for (name, m) in &b.materials {
            if name == "Unbekannt" && *m > 0.0005 {
                v.push(format!(
                    "Phase {} · Für {} m³ Aushub fehlen Bodenwerte.",
                    b.phase,
                    meter(*m)
                ));
            }
        }
        let k = &b.klassen;
        if k.fehlt > 0.0005 {
            v.push(format!(
                "Phase {} · Für {} m³ Hinterfüllung ist keine Herkunft geplant.",
                b.phase,
                meter(k.fehlt)
            ));
        }
        for &(i, m) in &k.belastet {
            let l = &forms.lasten[i];
            v.push(format!(
                "Phase {} · {}{} m³ Aushub aus „{}“. Umgang mit dem Material klären.",
                b.phase,
                if l.bis.is_none() { "bis zu " } else { "" },
                meter(m),
                l.name
            ));
        }
    }
    if bills.last().is_some_and(|b| b.klassen.ohne > 0.0005) {
        v.push("Wiedereinbau oder Abfuhr ohne Bodenklasse geplant.".into());
    }
    let wasser = forms
        .bores
        .iter()
        .any(|b| !b.messungen().is_empty())
        .then(|| stock.triangulate())
        .transpose()?;
    for (i, p) in forms.pit.iter().enumerate() {
        let n = i + 1;
        let ring = p.ring();
        let mut hoch: Option<(f64, usize, String)> = None;
        for (k, b) in forms.bores.iter().enumerate() {
            if !terrain::inside(b.at, &ring) {
                continue;
            }
            let Some(z) = wasser.as_ref().and_then(|t| stock.height(t, b.at)) else {
                continue;
            };
            for m in b.messungen() {
                let ueber = z - m.tiefe - p.floor(datum);
                if hoch.as_ref().is_none_or(|h| ueber > h.0) {
                    hoch = Some((ueber, k + 1, m.datum));
                }
            }
        }
        v.push(match hoch {
            Some((z, k, tag)) if z >= 0. => format!(
                "Grube {n} · Wasser stand am {tag} in B{k} {} m über der Sohle. Wasserhaltung klären.",
                meter(z)
            ),
            Some((z, k, tag)) => format!(
                "Grube {n} · Höchster gemessener Wasserstand {} m unter der Sohle, B{k} am {tag}. Bemessungswasserstand offen.",
                meter(-z)
            ),
            None => format!("Grube {n} · In der Sohle ist kein Grundwasserstand gemessen."),
        });
        let senkrecht = |a: Art| (0..ring.len()).filter(move |&k| p.senkrecht(k) == Some(a));
        if (0..ring.len()).any(|k| p.senkrecht(k).is_none()) {
            v.push(format!(
                "Grube {n} · Standsicherheit der Böschung {}.",
                if p.proof.is_some() {
                    "nur vorgeprüft"
                } else {
                    "ungeprüft"
                }
            ));
        }
        if senkrecht(Art::Verbau).next().is_some() {
            v.push(format!(
                "Grube {n} · Verbau mit {} m² Ansichtsfläche ist nicht bemessen. Bemessung im Tragwerk.",
                meter(cut.map_or(0., |c| c.verbau[i]))
            ));
        }
        for k in senkrecht(Art::Bauwerk) {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            v.push(if nachbar(forms, i, a, b) {
                format!("Grube {n} · Kante {} steht senkrecht am Bauwerk. Standsicherheit des Bestands ungeprüft.", k + 1)
            } else {
                format!("Grube {n} · An Kante {} ist kein früheres Bauwerk hinterlegt.", k + 1)
            });
        }
        match (
            p.arbeitsraum(),
            p.bau.as_ref().and_then(|b| b.mindest.as_ref()),
        ) {
            (None, _) => v.push(format!(
                "Grube {n} · Bauwerk und Arbeitsraum sind nicht hinterlegt."
            )),
            (Some((m, _)), None) => v.push(format!(
                "Grube {n} · Arbeitsraum {} m, gefordertes Mindestmaß mit Quelle fehlt.",
                meter(m)
            )),
            (Some((m, k)), Some(soll)) if m < soll.mass - 0.0005 => v.push(format!(
                "Grube {n} · Arbeitsraum an Kante {} nur {} statt {} m nach {}.",
                k + 1,
                meter(m),
                meter(soll.mass),
                soll.quelle
            )),
            _ => {}
        }
        match p.fuellung() {
            Some(f) => {
                v.push(format!(
                    "Grube {n} · Eignung und Verdichtung von „{}“ für die Hinterfüllung offen.",
                    f.material
                ));
                if p.bauwerk().is_empty() {
                    v.push(format!(
                        "Grube {n} · Ohne Bauwerk wird die ganze Grube verfüllt."
                    ));
                }
                // Grenzt eine offene Grube an, braucht die Verfüllung dort Halt.
                let grenzen = |q: &Pit| {
                    let r = q.ring();
                    let rand = q.depth * q.run;
                    let um = |f: fn(f64, f64) -> f64, a: fn(&Pt) -> f64| {
                        r.iter().map(a).reduce(f).unwrap_or_default()
                    };
                    [
                        um(f64::min, |p| p.x) - rand,
                        um(f64::min, |p| p.y) - rand,
                        um(f64::max, |p| p.x) + rand,
                        um(f64::max, |p| p.y) + rand,
                    ]
                };
                let a = grenzen(p);
                for (j, q) in forms.pit.iter().enumerate() {
                    let auf = q.phase <= f.phase && q.fuellung().is_none_or(|g| g.phase > f.phase);
                    let b = grenzen(q);
                    if j != i && auf && a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3] {
                        v.push(format!(
                            "Grube {n} · Beim Verfüllen in Phase {} liegt Grube {} daneben offen.",
                            f.phase,
                            j + 1
                        ));
                    }
                }
            }
            None if !p.bauwerk().is_empty() => {
                v.push(format!("Grube {n} · Hinterfüllung nicht geplant."))
            }
            None => {}
        }
    }
    for (i, w) in forms.wall.iter().enumerate() {
        let n = i + 1;
        v.push(format!(
            "Stützmauer {n} · Standsicherheit nicht bemessen.{}",
            if w.bauphase.is_none() && cut.is_some() {
                " Bauphase offen."
            } else {
                ""
            }
        ));
        let Some(cut) = cut else { continue };
        let ab = w.bauphase.unwrap_or(1);
        // Neun Stellen der Achse genügen als Hinweis.
        let graben = cut.steps.iter().filter(|s| s.phase >= ab).find(|s| {
            (0..9).any(|k| {
                let p = w.a + (w.b - w.a) * (k as f64 / 8.);
                ziel.height(tin, p).is_some_and(|z| {
                    s.mesh
                        .iter()
                        .filter_map(|f| hoehe(f, p))
                        .any(|h| h < z - 0.001)
                })
            })
        });
        if let Some(s) = graben {
            v.push(format!(
                "Stützmauer {n} · In Phase {} liegt ein Aushub unter dem Mauerfuß.",
                s.phase
            ));
        }
    }
    Ok(v)
}
/// Höhe einer Fläche an einem Ort. Senkrechte Flächen haben keine.
fn hoehe(f: &Facet, p: Pt) -> Option<f64> {
    let [a, b, c] = f.v;
    let det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    if det.abs() < 1e-9 {
        return None;
    }
    let u = ((p.x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (p.y - a[1])) / det;
    let w = ((b[0] - a[0]) * (p.y - a[1]) - (p.x - a[0]) * (b[1] - a[1])) / det;
    (u >= -1e-9 && w >= -1e-9 && u + w <= 1. + 1e-9)
        .then(|| a[2] + u * (b[2] - a[2]) + w * (c[2] - a[2]))
}

fn boeschung() -> Art {
    Art::Boeschung
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Seitenangabe {
    pub kante: usize,
    #[serde(default = "boeschung")]
    pub art: Art,
    #[serde(default)]
    pub text: String,
    /// Ohne Angabe gilt das Maß der Grube, an einem Bauwerk 0.
    #[serde(default)]
    pub arbeitsraum: Option<f64>,
}
/// Gemeinsame Fachoperation für Hand und Agent. Nummern zählen ab 1.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(super) enum Bauschritt {
    /// Sohle aus Bauwerk und Arbeitsraum. Höhen in lokalen Metern.
    GrubeAnlegen {
        name: String,
        bauwerk: Vec<[f64; 2]>,
        arbeitsraum: f64,
        sohle: f64,
        ausladung: f64,
        phase: u8,
        #[serde(default)]
        seiten: Vec<Seitenangabe>,
    },
    GrubeEntfernen {
        grube: usize,
    },
    /// Bauwerk zu einer vorhandenen Sohle
    BauwerkSetzen {
        grube: usize,
        name: String,
        bauwerk: Vec<[f64; 2]>,
    },
    MindestmassSetzen {
        grube: usize,
        mass: f64,
        quelle: String,
    },
    SeiteSetzen {
        grube: usize,
        kante: usize,
        art: Art,
        #[serde(default)]
        text: String,
    },
    HinterfuellungSetzen {
        grube: usize,
        phase: u8,
        material: String,
        #[serde(default)]
        bis: Option<f64>,
    },
    HinterfuellungEntfernen {
        grube: usize,
    },
    /// Ohne Phase wird die Bauphase wieder offen.
    MauerEinordnen {
        mauer: usize,
        #[serde(default)]
        phase: Option<u8>,
    },
    MengenSetzen {
        phase: u8,
        klasse: Klasse,
        wiedereinbau: f64,
        abfuhr: f64,
    },
    ZufuhrSetzen {
        phase: u8,
        menge: f64,
    },
}
fn orte(v: &[[f64; 2]]) -> Vec<Pt> {
    v.iter().map(|&[x, y]| Pt::new(x, y)).collect()
}
impl Forms {
    pub(super) fn baugrube_eintragen(&self, s: &Study, e: &Bauschritt) -> R<(Self, String)> {
        let mut f = self.clone();
        let zahl = f.pit.len();
        let text = match e {
            Bauschritt::GrubeAnlegen {
                name,
                bauwerk,
                arbeitsraum,
                sohle,
                ausladung,
                phase,
                seiten,
            } => {
                let haus = orte(bauwerk);
                let n = haus.len();
                if !(0. ..=10.).contains(arbeitsraum) {
                    return Err("Arbeitsraum zwischen 0 und 10 m angeben.".into());
                }
                let mut mass = vec![*arbeitsraum; n];
                let mut bau = Bau {
                    name: name.trim().to_owned(),
                    bauwerk: haus,
                    ..Default::default()
                };
                for q in seiten {
                    let k = index(q.kante, n, "Kante")?;
                    if q.art == Art::Bauwerk {
                        mass[k] = 0.;
                    }
                    if let Some(m) = q.arbeitsraum {
                        if !(0. ..=10.).contains(&m) {
                            return Err("Arbeitsraum zwischen 0 und 10 m angeben.".into());
                        }
                        mass[k] = m;
                    }
                    if q.art != Art::Boeschung {
                        bau.seiten.push(Seite {
                            kante: k,
                            art: q.art,
                            text: q.text.trim().to_owned(),
                        });
                    }
                }
                let outline = versatz(&bau.bauwerk, &mass)?;
                let oben = s
                    .surface
                    .height(&s.tin, outline[0])
                    .ok_or("Die Sohle liegt außerhalb des Geländes.")?;
                let bezug = (oben * 1000.).round() / 1000.;
                let mut pit = Pit {
                    phase: *phase,
                    outline,
                    reference: Some(bezug),
                    depth: bezug - sohle,
                    run: *ausladung,
                    bau: Some(Box::new(bau)),
                    ..Default::default()
                };
                pit.resize_bounds();
                let text = format!(
                    "Baugrube {} „{}“ in Phase {phase}, Sohle {} m",
                    zahl + 1,
                    name.trim(),
                    meter(*sohle)
                );
                f.pit.push(pit);
                text
            }
            Bauschritt::GrubeEntfernen { grube } => {
                f.pit.remove(index(*grube, zahl, "Baugrube")?);
                format!("Baugrube {grube} entfernt, folgende rücken nach")
            }
            Bauschritt::BauwerkSetzen {
                grube,
                name,
                bauwerk,
            } => {
                let p = &mut f.pit[index(*grube, zahl, "Baugrube")?];
                let b = p.bau.get_or_insert_with(Default::default);
                b.name = name.trim().to_owned();
                b.bauwerk = orte(bauwerk);
                format!("Bauwerk „{}“ in Baugrube {grube}", name.trim())
            }
            Bauschritt::MindestmassSetzen {
                grube,
                mass,
                quelle,
            } => {
                let p = &mut f.pit[index(*grube, zahl, "Baugrube")?];
                p.bau.get_or_insert_with(Default::default).mindest = Some(Mindestmass {
                    mass: *mass,
                    quelle: quelle.trim().to_owned(),
                });
                format!(
                    "Arbeitsraum in Baugrube {grube} mindestens {} m nach {}",
                    meter(*mass),
                    quelle.trim()
                )
            }
            Bauschritt::SeiteSetzen {
                grube,
                kante,
                art,
                text,
            } => {
                let p = &mut f.pit[index(*grube, zahl, "Baugrube")?];
                let k = index(*kante, p.ring().len(), "Kante")?;
                let b = p.bau.get_or_insert_with(Default::default);
                b.seiten.retain(|s| s.kante != k);
                if *art != Art::Boeschung {
                    b.seiten.push(Seite {
                        kante: k,
                        art: *art,
                        text: text.trim().to_owned(),
                    });
                    b.seiten.sort_by_key(|s| s.kante);
                }
                format!("Baugrube {grube}, Kante {kante} · {}", art.name())
            }
            Bauschritt::HinterfuellungSetzen {
                grube,
                phase,
                material,
                bis,
            } => {
                let p = &mut f.pit[index(*grube, zahl, "Baugrube")?];
                p.bau.get_or_insert_with(Default::default).fuellung = Some(Fuellung {
                    phase: *phase,
                    material: material.trim().to_owned(),
                    bis: *bis,
                });
                format!("Hinterfüllung von Baugrube {grube} in Phase {phase}")
            }
            Bauschritt::HinterfuellungEntfernen { grube } => {
                let p = &mut f.pit[index(*grube, zahl, "Baugrube")?];
                if p.bau.as_mut().and_then(|b| b.fuellung.take()).is_none() {
                    return Err(format!("Baugrube {grube} hat keine Hinterfüllung."));
                }
                format!("Hinterfüllung von Baugrube {grube} entfernt")
            }
            Bauschritt::MauerEinordnen { mauer, phase } => {
                if phase.is_some_and(|p| !(1..=16).contains(&p)) {
                    return Err("Bauphase zwischen 1 und 16 wählen.".into());
                }
                let i = index(*mauer, f.wall.len(), "Stützmauer")?;
                f.wall[i].bauphase = *phase;
                format!(
                    "Stützmauer {mauer} · {}",
                    phase.map_or("Bauphase offen".into(), |p| format!("ab Phase {p}"))
                )
            }
            Bauschritt::MengenSetzen {
                phase,
                klasse,
                wiedereinbau,
                abfuhr,
            } => {
                let flow = f.flows.entry(*phase).or_default();
                flow.posten.retain(|p| p.klasse != *klasse);
                if *wiedereinbau != 0. || *abfuhr != 0. {
                    flow.posten.push(Posten {
                        klasse: *klasse,
                        wiedereinbau: *wiedereinbau,
                        abfuhr: *abfuhr,
                    });
                    flow.posten.sort_by_key(|p| p.klasse as u8);
                }
                format!(
                    "Phase {phase} · {} · Wiedereinbau {} · Abfuhr {} m³",
                    klasse.name(),
                    meter(*wiedereinbau),
                    meter(*abfuhr)
                )
            }
            Bauschritt::ZufuhrSetzen { phase, menge } => {
                f.flows.entry(*phase).or_default().supply = *menge;
                format!("Phase {phase} · Zufuhr {} m³", meter(*menge))
            }
        };
        // Leere Angaben stehen nicht in der Datei.
        for p in &mut f.pit {
            if p.bau.as_deref() == Some(&Bau::default()) {
                p.bau = None;
            }
        }
        f.flows.retain(|_, q| *q != Default::default());
        let phasen = f.phasen();
        let mengen = matches!(
            e,
            Bauschritt::MengenSetzen { .. } | Bauschritt::ZufuhrSetzen { .. }
        );
        // Fällt eine Phase weg, entfallen ihre Mengen. Neue Mengen brauchen
        // dagegen eine vorhandene Phase.
        if !mengen {
            f.flows.retain(|k, _| phasen.contains(k));
        } else if f.flows.keys().any(|k| !phasen.contains(k)) {
            return Err("In dieser Phase gibt es weder Aushub noch Hinterfüllung.".into());
        }
        Ok((f, text))
    }
}
/// Ein Eintrag mit neu gerechneter Studie. Gemeinsamer Weg von Hand und Agent.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Vorgang {
    Baugrund(baugrund::Eintrag),
    Baugrube(Bauschritt),
}
impl Study {
    pub(super) fn eintragen(
        &self,
        base: &Site,
        forms: &Forms,
        e: &Vorgang,
    ) -> R<(Forms, Self, String)> {
        let (neu, text) = match e {
            Vorgang::Baugrund(e) => forms.baugrund_eintragen(e)?,
            Vorgang::Baugrube(e) => forms.baugrube_eintragen(self, e)?,
        };
        if neu == *forms {
            return Err("Der Eintrag ändert nichts.".into());
        }
        let studie = Self::prepare(base, &neu)?;
        Ok((neu, studie, text))
    }
}
