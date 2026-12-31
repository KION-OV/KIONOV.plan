//! Lage einer Öffnung im Bauteil. Wand und Träger liegen in ihrer Ansicht vor
//! (entlang der Achse und Höhe über Projekt-Null), die Platte im Grundriss.
use super::*;
use crate::kern::{Item, Kind};
use crate::stuetze::{Hoehen, Querschnitt};

/// Rechteck `[von, bis, unten, oben]` in m.
pub(crate) type Feld = [f64; 4];

pub(super) fn gemeinsam(a: &Feld, b: &Feld) -> f64 {
    let kante = |i: usize| (a[i + 1].min(b[i + 1]) - a[i].max(b[i])).max(0.);
    kante(0) * kante(2)
}
/// `r` ohne `l`, zerlegt in höchstens vier Rechtecke: unten und oben über die
/// ganze Länge, dazwischen links und rechts.
pub(super) fn reste(r: &Feld, l: &Feld) -> Vec<Feld> {
    if gemeinsam(r, l) <= 0. {
        return vec![*r];
    }
    let (u, o) = (r[2].max(l[2]), r[3].min(l[3]));
    let alle = [
        [r[0], r[1], r[2], u],
        [r[0], l[0], u, o],
        [l[1], r[1], u, o],
        [r[0], r[1], o, r[3]],
    ];
    alle.into_iter().filter(|f| f[1] - f[0] > T && f[3] - f[2] > T).collect()
}
pub(super) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
/// Einheitsvektor von `a` nach `b`.
pub(super) fn richtung(a: Pt, b: Pt) -> Pt {
    (b - a) * (1. / a.dist(b).max(1e-9))
}

enum Form {
    /// Wand oder Träger mit Anfangspunkt, Richtung, Länge und Dicke.
    Stab { a: Pt, u: Pt, laenge: f64, dicke: f64, null: f64, profil: Option<Querschnitt> },
    /// Geschossplatte mit Umriss und Rohdicke.
    Platte { umriss: Vec<Pt>, roh: f64 },
}
/// Bauteil am heutigen Modell, bereit für eine Öffnung.
pub(crate) struct Teil {
    pub name: String,
    pub ix: usize,
    /// Unter- und Oberkante über Projekt-Null.
    unten: f64,
    oben: f64,
    /// Türen und Fenster der Wand.
    belegt: Vec<(String, Feld)>,
    form: Form,
}

impl Teil {
    pub fn neu(teil: &Bauteil, d: &Doc, b: &Book) -> R<Self> {
        match teil {
            Bauteil::Wand(id) => Self::wand(*id, d, b),
            Bauteil::Traeger(id) => {
                let t = b.tragwerk.traeger.get(id).ok_or_else(|| format!("Träger T-{id:02} fehlt"))?;
                let h = Hoehen::aus(b);
                let (unten, oben) = t.z(&h);
                Ok(Self {
                    name: format!("Träger {} · {}", t.kennung(), b.level_name(t.ebene)),
                    ix: t.ebene,
                    unten,
                    oben,
                    belegt: Vec::new(),
                    form: Form::Stab {
                        a: t.a,
                        u: richtung(t.a, t.b),
                        laenge: t.laenge(),
                        dicke: t.querschnitt.breite(),
                        null: h.z(t.ebene),
                        profil: Some(t.querschnitt.clone()),
                    },
                })
            }
            Bauteil::Decke(key) => {
                let fehlt = "Die Geschossplatte fehlt";
                let h = b.house.as_ref().ok_or(fehlt)?;
                let ix = (0..h.levels.len()).find(|ix| b.identity.key(&format!("slab/{ix}")) == *key).ok_or(fehlt)?;
                let plate = &h.levels[ix].plate;
                Ok(Self {
                    name: format!("Platte · {}", b.level_name(ix)),
                    ix,
                    unten: h.z(ix) - plate.depth(),
                    oben: h.z(ix),
                    belegt: Vec::new(),
                    form: Form::Platte { umriss: plate.outline.clone(), roh: plate.slab },
                })
            }
        }
    }
    fn wand(id: u32, d: &Doc, b: &Book) -> R<Self> {
        let plan = b.plan(d, id);
        let gesucht = |w: &&Item| w.id == id && w.kind == Kind::Wall;
        let w = plan.items.iter().find(gesucht).ok_or_else(|| format!("Wand W-{id:02} fehlt"))?;
        let ix = b.level(id);
        let name = format!("W-{id:02} · {}", b.level_name(ix));
        if b.glaswaende.zu(id).is_some() {
            return Err(format!("{name} ist eine Glastrennwand. Dort ein Feld im Raster als Füllung ausführen"));
        }
        if b.volumes.forms.0.contains_key(&id) {
            return Err(format!("{name} ist gebogen, geneigt oder in der Höhe verändert. Für solche Wände gibt es noch keinen Durchbruch"));
        }
        let null = gesamt::geschosshoehe(b, ix);
        let u = richtung(w.a, w.b);
        let oeffnungen = plan.items.iter().filter(|o| o.kind.is_opening() && o.host == id);
        let belegt = oeffnungen.map(|o| {
            let was = if o.kind == Kind::Window { "Fenster" } else { "Tür" };
            let (x, y) = (dot(o.a - w.a, u), dot(o.b - w.a, u));
            (format!("{was} {}", o.id), [x.min(y), x.max(y), null + o.sill, null + o.sill + o.height])
        });
        Ok(Self {
            belegt: belegt.collect(),
            name,
            ix,
            unten: null,
            oben: null + w.height,
            form: Form::Stab { a: w.a, u, laenge: w.a.dist(w.b), dicke: w.thick, null, profil: None },
        })
    }

    pub(super) fn feld(&self, l: &Lage) -> Feld {
        let (b, h) = (l.breite * 0.5, l.hoehe * 0.5);
        let (x, y) = match &self.form {
            Form::Stab { a, u, null, .. } => (dot(l.p - *a, *u), null + l.z),
            Form::Platte { .. } => (l.p.x, l.p.y),
        };
        [x - b, x + b, y - h, y + h]
    }
    /// Bereich, den die Leitung zwischen beiden Oberflächen des Bauteils
    /// einnimmt. Eine schräge Leitung braucht mehr Platz als ihr Außenmaß.
    fn belegung(&self, r: &Rohr) -> R<Feld> {
        let name = &self.name;
        let [breit, hoch] = r.halb;
        let lang = r.a.dist(r.b);
        let endet = || format!("Die Leitung führt nicht durch {name} hindurch. Sie endet darin oder berührt nur den Rand");
        let mut punkte: Vec<Feld> = Vec::new();
        match &self.form {
            Form::Stab { a, u, dicke, .. } => {
                let quer = Pt::new(-u.y, u.x);
                let seite = [dot(r.a - *a, quer), dot(r.b - *a, quer)];
                let weg = seite[1] - seite[0];
                if lang < T || weg.abs() / lang < 0.05 {
                    return Err(format!("Die Leitung läuft in {name} statt hindurch. Sie muss umgelegt werden"));
                }
                // Anteil quer und längs zum Bauteil je Meter Leitung.
                let (sinus, cosinus) = (weg.abs() / lang, dot(r.b - r.a, *u) / lang);
                let gefaelle = (r.z[1] - r.z[0]) / lang;
                for flaeche in [-dicke * 0.5, dicke * 0.5] {
                    let t = (flaeche - seite[0]) / weg;
                    if !(-1e-9..=1. + 1e-9).contains(&t) {
                        return Err(endet());
                    }
                    let x = dot(r.a + (r.b - r.a) * t - *a, *u);
                    let z = r.z[0] + (r.z[1] - r.z[0]) * t;
                    let halb = breit / sinus;
                    let halb_z = hoch + (gefaelle * breit * cosinus / sinus).abs();
                    punkte.push([x - halb, x + halb, z - halb_z, z + halb_z]);
                }
            }
            Form::Platte { .. } => {
                let weg = r.z[1] - r.z[0];
                if weg.abs() < T || (lang > T && weg.abs() / lang < 0.05) {
                    return Err(format!("Die Leitung läuft in {name} statt hindurch. Sie muss umgelegt werden"));
                }
                // Bei Steigleitungen liegt der Querschnitt in X und Y.
                let halb = if lang < T {
                    [breit, hoch]
                } else {
                    let w = richtung(r.a, r.b);
                    let laengs = hoch * lang / weg.abs();
                    [w.x.abs() * laengs + w.y.abs() * breit, w.y.abs() * laengs + w.x.abs() * breit]
                };
                for z in [self.unten, self.oben] {
                    let t = (z - r.z[0]) / weg;
                    if !(-1e-9..=1. + 1e-9).contains(&t) {
                        return Err(endet());
                    }
                    let p = r.a + (r.b - r.a) * t;
                    punkte.push([p.x - halb[0], p.x + halb[0], p.y - halb[1], p.y + halb[1]]);
                }
            }
        }
        let [p, q] = [punkte[0], punkte[1]];
        Ok([p[0].min(q[0]), p[1].max(q[1]), p[2].min(q[2]), p[3].max(q[3])])
    }
    /// Kleinste Öffnung ohne Zuschlag, aufgerundet auf ganze Millimeter.
    pub fn mindestmass(&self, r: &Rohr) -> R<Mass> {
        let f = self.belegung(r)?;
        let mm = |v: f64| (v * 1000. - 0.01).ceil().max(10.);
        Ok(Mass { breite: mm(f[1] - f[0]), hoehe: mm(f[3] - f[2]), ..Default::default() })
    }
    /// Öffnung an der Leitungsachse, verschoben um den Versatz.
    pub fn lage(&self, r: &Rohr, mass: &Mass) -> R<Lage> {
        let f = self.belegung(r)?;
        let x = (f[0] + f[1]) * 0.5 + mass.laengs / 1000.;
        let y = (f[2] + f[3]) * 0.5;
        let (p, z) = match &self.form {
            Form::Stab { a, u, null, .. } => (*a + *u * x, y - null + mass.hoch / 1000.),
            Form::Platte { .. } => (Pt::new(x, y + mass.hoch / 1000.), 0.),
        };
        let lage = Lage { p, z, breite: mass.breite / 1000., hoehe: mass.hoehe / 1000. }.gerundet();
        if umschliesst(&self.feld(&lage), &f) {
            return Ok(lage);
        }
        let knapp = self.mindestmass(r)?;
        Err(format!(
            "Die Öffnung mit {} umschließt die Leitung nicht. Ohne Versatz sind mindestens {} nötig.",
            mass.text(),
            knapp.text()
        ))
    }
    /// Kleinstes lichtes Restmaß in der Ebene der Öffnung.
    pub(super) fn restmass(&self, l: &Lage, r: &Rohr) -> Option<f64> {
        let f = self.belegung(r).ok()?;
        let a = self.feld(l);
        umschliesst(&a, &f).then(|| {
            (f[0]-a[0]).min(a[1]-f[1]).min(f[2]-a[2]).min(a[3]-f[3]).max(0.)
        })
    }
    /// Die Öffnung liegt im Bauteil und trifft keine andere. `nr` ist die
    /// eigene Nummer.
    pub fn passt(&self, l: &Lage, nr: u32, teil: &Bauteil, d: &Doc, b: &Book) -> R<()> {
        let (f, name) = (self.feld(l), &self.name);
        match &self.form {
            Form::Stab { laenge, profil, .. } => {
                if f[0] < -T || f[1] > laenge + T || f[2] < self.unten - T || f[3] > self.oben + T {
                    return Err(format!("Die Öffnung ragt über {name} hinaus."));
                }
                if profil.is_some() && (f[2] < self.unten + T || f[3] > self.oben - T) {
                    return Err(format!("Über und unter der Öffnung muss {name} stehen bleiben."));
                }
                if let Some((was, _)) = self.belegt.iter().find(|(_, o)| gemeinsam(&f, o) > T * T) {
                    return Err(format!("Die Öffnung überschneidet {was} in {name}."));
                }
            }
            Form::Platte { umriss, .. } => {
                let ring = ecken(&f);
                let flaeche = l.breite * l.hoehe;
                if crate::teilgeschoss::schnittflaeche(&ring, umriss) < flaeche - 1e-6 {
                    return Err(format!("Die Öffnung ragt über {name} hinaus."));
                }
                let treppen = b.house.iter().flat_map(|h| h.loecher(self.ix));
                let treppe = treppen.into_iter().any(|(lo, hi)| gemeinsam(&f, &[lo.x, hi.x, lo.y, hi.y]) > T * T);
                let andere = gesamt::plattenoeffnungen(b, self.ix);
                if treppe || andere.iter().any(|k| crate::teilgeschoss::schnittflaeche(&ring, k) > T * T) {
                    return Err(format!("An dieser Stelle hat {name} schon eine Öffnung."));
                }
                if let Some(teil) = gesamt::hindernis(d, b, l.p, [l.breite, l.hoehe], self.unten, self.oben) {
                    return Err(format!("Die Öffnung in {name} trifft {teil}. Die Leitung umlegen."));
                }
            }
        }
        for (id, x) in b.durchbrueche.0.iter().filter(|(id, x)| **id != nr && x.bauteil == *teil) {
            if gemeinsam(&f, &self.feld(&x.lage)) > T * T {
                return Err(format!("Die Öffnung überschneidet {}.", kennung(*id)));
            }
        }
        Ok(())
    }

    /// Öffnungsfläche in m² und Abzug in m³.
    pub fn abzug(&self, l: &Lage) -> (f64, f64) {
        let flaeche = l.breite * l.hoehe;
        let volumen = match &self.form {
            Form::Stab { profil: Some(q), .. } => {
                let f = self.feld(l);
                let mitte = (self.unten + self.oben) * 0.5;
                l.breite * super::modell::profilflaeche(q, f[2] - mitte, f[3] - mitte)
            }
            Form::Stab { dicke, .. } => flaeche * dicke,
            Form::Platte { roh, .. } => flaeche * roh,
        };
        (flaeche, volumen)
    }
    /// Maße, die bei der Entscheidung helfen. Eine Bewertung ist das nicht.
    pub fn angaben(&self, l: &Lage) -> Vec<(&'static str, String)> {
        let f = self.feld(l);
        let mm = |v: f64| format!("{} mm", zahl(v * 1000.));
        match &self.form {
            Form::Stab { laenge, null, profil, .. } => {
                let mut out = Vec::new();
                if profil.is_some() {
                    out.push(("Rest unter der Öffnung", mm(f[2] - self.unten)));
                    out.push(("Rest über der Öffnung", mm(self.oben - f[3])));
                } else {
                    out.push(("Unterkante über Fußboden", mm(f[2] - null)));
                    out.push(("Bis Wandoberkante", mm(self.oben - f[3])));
                }
                out.push(("Vom Anfang", mm(f[0])));
                out.push(("Bis zum Ende", mm(laenge - f[1])));
                out
            }
            Form::Platte { umriss, .. } => {
                let kanten = umriss.iter().zip(umriss.iter().cycle().skip(1));
                let weit = |p: Pt| kanten.clone().map(|(a, b)| abstand(p, *a, *b)).fold(f64::MAX, f64::min);
                vec![("Bis zum Plattenrand", mm(ecken(&f).into_iter().map(weit).fold(f64::MAX, f64::min)))]
            }
        }
    }
    /// Umriss der Öffnung im Grundriss.
    pub fn umriss(&self, l: &Lage) -> Vec<Pt> {
        let f = self.feld(l);
        match &self.form {
            Form::Stab { a, u, dicke, .. } => {
                let quer = Pt::new(-u.y, u.x) * (dicke * 0.5);
                let (p, q) = (*a + *u * f[0], *a + *u * f[1]);
                vec![p - quer, q - quer, q + quer, p + quer]
            }
            Form::Platte { .. } => ecken(&f).to_vec(),
        }
    }
}
fn umschliesst(aussen: &Feld, innen: &Feld) -> bool {
    aussen[0] <= innen[0] + T && aussen[1] >= innen[1] - T && aussen[2] <= innen[2] + T && aussen[3] >= innen[3] - T
}
pub(super) fn ecken(f: &Feld) -> [Pt; 4] {
    [Pt::new(f[0], f[2]), Pt::new(f[1], f[2]), Pt::new(f[1], f[3]), Pt::new(f[0], f[3])]
}
fn abstand(p: Pt, a: Pt, b: Pt) -> f64 {
    let u = b - a;
    let t = (dot(p - a, u) / dot(u, u).max(1e-24)).clamp(0., 1.);
    p.dist(a + u * t)
}
