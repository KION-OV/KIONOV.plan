//! BIM-36 · Zeltdach, Krüppelwalmdach, Mansarddach, Sheddach und Tonnendach.
//!
//! Alle Formen bleiben Dachteile mit Kantenrollen. Ein Profil am Dachteil sagt
//! nur, wie die Ebenen über einer Kante liegen. Gespeichert sind die Eingaben,
//! die Ebenen folgen daraus bei jeder Änderung neu.
//!
//! * Zelt: Alle Ebenen treffen sich über dem Schwerpunkt. Die Dachneigung gilt
//!   für die Traufe, die ihm am nächsten liegt, die anderen sind flacher.
//! * Krüppelwalm: Die Ebene am Giebel beginnt um `hoehe` über der Traufe.
//! * Mansarde: über jeder Traufe eine steile Ebene bis zum Knick, darüber eine
//!   flachere.
//! * Tonne: Kreisbogen. Seine Dachkörper sind ebene Streifen mit Kanten auf dem
//!   Bogen, Maße und Darstellung kommen aus `tonne.rs`.
//! * Shed: mehrere Pultstreifen hintereinander, siehe `shed.rs`.
//!
//! Mehrere Ebenen über derselben Kante unterscheidet die Stufe. Die Nummer
//! einer Dachebene ist `Stufe · Eckenzahl + Umrisskante`. Bei den bisherigen
//! Formen gibt es nur die Stufe 0, Nummer und Umrisskante sind dort gleich.
use super::flaechen::{ccw, clip, konvex, Ebene, Flaeche};
use super::*;

/// Streifen des Tonnendachs je Seite. Sie teilen das Dach für Öffnungen und
/// Wandanschlüsse. Gemessen wird am Kreisbogen, siehe `tonne.rs`.
const STREIFEN: usize = 8;
/// So viel steiler muss die untere Fläche am Mansarddach mindestens sein.
/// Ein kleinerer Winkel gilt in `flaechen.rs` als gerundet, ohne Knicklinie.
pub(super) const KNICKWINKEL: f64 = 10.;
/// Neigung der oberen Mansardfläche, wenn nichts eingegeben ist.
pub(super) const OBEN: f64 = 30.;

/// Lage der Dachebenen über den Kanten eines Dachteils.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Profil {
    Zelt {},
    /// Beginn des Walms über der Traufe in Metern.
    Krueppelwalm { hoehe: f64 },
    /// Höhe des Knicks über der Traufe und Neigung darüber in Grad.
    Mansarde { knick: f64, oben: f64 },
    /// Zahl der Streifen je Seite.
    Tonne { streifen: usize },
}

/// Maße einer Dachform, soweit sie von den Vorschlägen abweichen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Formmasse {
    /// Beginn des Krüppelwalms oder Höhe des Mansardknicks über der Traufe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f64>,
    /// Obere Neigung am Mansarddach.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oben: Option<f64>,
    /// Mansarddach mit Giebeln (`true`) oder ringsum abgewalmt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub giebel: Option<bool>,
    /// Zahl der Shedstreifen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheds: Option<usize>,
    /// Wohin die Glasflächen des Sheddachs im Plan zeigen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub richtung: Option<Richtung>,
}

/// Blickrichtung im Plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Richtung {
    Oben,
    Rechts,
    Unten,
    Links,
}
impl Richtung {
    pub const ALLE: [Self; 4] = [Self::Oben, Self::Rechts, Self::Unten, Self::Links];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Oben => "nach oben im Plan",
            Self::Rechts => "nach rechts im Plan",
            Self::Unten => "nach unten im Plan",
            Self::Links => "nach links im Plan",
        }
    }
    pub(super) fn vektor(self) -> Pt {
        match self {
            Self::Oben => Pt::new(0., -1.),
            Self::Rechts => Pt::new(1., 0.),
            Self::Unten => Pt::new(0., 1.),
            Self::Links => Pt::new(-1., 0.),
        }
    }
}

impl Form {
    /// Dachneigung, mit der eine Form im Werkzeug beginnt.
    pub(crate) fn startneigung(self) -> f64 {
        match self {
            Self::Mansard => 70.,
            Self::Tonne => 60.,
            Self::Shed => 30.,
            _ => 35.,
        }
    }
    /// Üblicher Überstand zu Beginn. Vor einer steilen Mansardfläche bleibt er
    /// klein, sonst hinge die Traufe weit unter der Decke.
    pub(crate) fn startueberstand(self) -> f64 {
        if self == Self::Mansard { 0.15 } else { 0.5 }
    }
    /// Passt die bisherige Neigung nicht zur neuen Form, gilt deren Vorschlag.
    pub(super) fn neigung_nach(self, alt: Self, neigung: f64) -> f64 {
        let eigen = |f: Self| matches!(f, Self::Mansard | Self::Tonne);
        if neigung <= FLACH_BIS || (alt != self && (eigen(alt) || eigen(self))) {
            self.startneigung()
        } else {
            neigung
        }
    }
}

pub(super) fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
/// Länge in Metern mit Komma.
pub(super) fn meter(v: f64) -> String {
    format!("{v:.2} m").replace('.', ",")
}
fn grad(v: f64) -> String {
    let s = format!("{v:.1}");
    format!("{}°", s.trim_end_matches(".0").replace('.', ","))
}
fn schwerpunkt(p: &[Pt]) -> Pt {
    let (mut s, mut f) = (Pt::default(), 0.);
    for i in 1..p.len().saturating_sub(1) {
        let (a, b) = (p[i] - p[0], p[i + 1] - p[0]);
        let k = a.x * b.y - a.y * b.x;
        s = s + (a + b) * (k / 3.);
        f += k;
    }
    p[0] + s * (1. / f)
}

/// Eckpunkt `i` des Bogens über der Breite `b`: Abstand von der Traufe, Höhe.
fn bogen(b: f64, neigung: f64, streifen: usize, i: usize) -> (f64, f64) {
    let a = neigung.to_radians();
    let r = b * 0.5 / a.sin();
    let w = a * (1. - i as f64 / streifen as f64);
    (b * 0.5 - r * w.sin(), r * (w.cos() - a.cos()))
}

impl Teil {
    /// Tonnendach über einem Kreisbogen.
    pub(crate) fn gebogen(&self) -> bool {
        self.streifen().is_some()
    }
    pub(super) fn streifen(&self) -> Option<usize> {
        match self.profil {
            Some(Profil::Tonne { streifen }) => Some(streifen),
            _ => None,
        }
    }
    fn stufen(&self) -> usize {
        match self.profil {
            Some(Profil::Mansarde { .. }) => 2,
            Some(Profil::Tonne { streifen }) => streifen,
            _ => 1,
        }
    }
    /// Umrisskante unter einer Dachebene. Dorthin läuft auch ihr Wasser.
    pub(crate) fn basis(&self, k: usize) -> usize {
        k % self.ring.len()
    }
    /// Stufe einer Dachebene über ihrer Umrisskante, unten beginnend.
    pub(crate) fn stufe(&self, k: usize) -> usize {
        k / self.ring.len()
    }
    /// Nummern aller Ebenen, die dieses Dachteil aufspannt.
    pub(crate) fn dachkanten(&self) -> Vec<usize> {
        let n = self.ring.len();
        (0..n * self.stufen())
            .filter(|&k| match self.kanten[k % n] {
                Kante::Traufe => true,
                Kante::Krueppelwalm => k < n,
                _ => false,
            })
            .collect()
    }
    /// Breite des Dachteils quer zur Umrisskante `k`.
    pub(super) fn breite(&self, k: usize) -> f64 {
        let (a, _, m) = self.umrisskante(k);
        self.ring.iter().map(|p| dot(*p - a, m)).fold(0., f64::max)
    }
    /// Beginn der Ebene `k`: Abstand von der Umrisskante, Höhe über der Traufe
    /// und Steigung je Meter.
    pub(super) fn beginn(&self, k: usize) -> (f64, f64, f64) {
        let steigung = self.neigung.to_radians().tan();
        let (basis, stufe) = (self.basis(k), self.stufe(k));
        match self.profil {
            Some(Profil::Krueppelwalm { hoehe }) if self.kanten[basis] == Kante::Krueppelwalm => (0., hoehe, steigung),
            Some(Profil::Zelt {}) => {
                let s = schwerpunkt(&self.ring);
                let tief = |k: usize| {
                    let (a, _, m) = self.umrisskante(k);
                    dot(s - a, m)
                };
                let kleinste = (0..self.ring.len()).map(tief).fold(f64::MAX, f64::min);
                (0., 0., steigung * kleinste / tief(basis))
            }
            Some(Profil::Mansarde { knick, oben }) if stufe > 0 => (knick / steigung, knick, oben.to_radians().tan()),
            Some(Profil::Tonne { streifen }) => {
                let b = self.breite(basis);
                let (von, bis) = (bogen(b, self.neigung, streifen, stufe), bogen(b, self.neigung, streifen, stufe + 1));
                // Der erste Streifen beginnt genau in der Wandflucht.
                let fuss = if stufe == 0 { (0., 0.) } else { von };
                (fuss.0, fuss.1, (bis.1 - von.1) / (bis.0 - von.0))
            }
            _ => (0., 0., steigung),
        }
    }
    /// Neigung der Dachebene `k` in Grad.
    pub(crate) fn neigung_von(&self, k: usize) -> f64 {
        match self.profil {
            Some(Profil::Mansarde { oben, .. }) if self.stufe(k) > 0 => oben,
            Some(Profil::Zelt {} | Profil::Tonne { .. }) => self.beginn(k).2.atan().to_degrees(),
            _ => self.neigung,
        }
    }
    /// Überstand vor der Umrisskante `k`. Am Zeltdach steigen die Seiten
    /// verschieden steil. Der Überstand folgt dem Abstand zur Spitze, damit
    /// die Traufe ringsum gleich hoch liegt und die Grate durch die Hausecken
    /// laufen. Die Eingabe gilt für die steilste Seite.
    pub(crate) fn ueberstand(&self, k: usize, ueberstand: f64) -> f64 {
        match (self.kanten[k], self.profil) {
            (Kante::Anschluss, _) => 0.,
            (Kante::Traufe, Some(Profil::Zelt {})) if ueberstand > 0. => {
                ueberstand * self.neigung.to_radians().tan() / self.beginn(k).2
            }
            _ => ueberstand,
        }
    }
    /// Höchster Punkt über der Traufe innerhalb der Außenwandflucht.
    pub(super) fn firsthoehe(&self, mit_krueppelwalm: bool) -> f64 {
        let e: Vec<Ebene> = self
            .dachkanten()
            .into_iter()
            .filter(|k| mit_krueppelwalm || self.kanten[self.basis(*k)] == Kante::Traufe)
            .map(|k| self.ebene(k, 0.))
            .collect();
        let mut hoch = 0f64;
        for (i, x) in e.iter().enumerate() {
            let mut p = self.ring.clone();
            for (j, y) in e.iter().enumerate() {
                if i != j && !p.is_empty() {
                    p = clip(&p, x.minus(*y, 0.));
                }
            }
            hoch = p.iter().map(|q| x.at(*q)).fold(hoch, f64::max);
        }
        hoch
    }
    /// Höhe, auf der sich die unteren Ebenen ohne Knick treffen würden.
    fn steile_hoehe(&self) -> f64 {
        Teil { profil: None, ..self.clone() }.firsthoehe(false)
    }
    /// Passen Profil, Umriss und Neigung zusammen?
    fn profil_pruefen(&self) -> R<()> {
        let krueppel = self.kanten.contains(&Kante::Krueppelwalm);
        if krueppel && !matches!(self.profil, Some(Profil::Krueppelwalm { .. })) {
            return Err("Einen Krüppelwalm gibt es am Sattel- und am Krüppelwalmdach. Zuerst die Dachform ändern.".into());
        }
        let Some(profil) = self.profil else { return Ok(()) };
        if !konvex(&self.ring) {
            return Err("Diese Dachform braucht einen Grundriss ohne einspringende Ecken.".into());
        }
        let traufen: Vec<usize> = (0..self.ring.len()).filter(|k| self.kanten[*k] == Kante::Traufe).collect();
        match profil {
            Profil::Zelt {} => {
                if traufen.len() < self.ring.len() {
                    return Err("Am Zeltdach ist jede Kante eine Traufe. Für einen Giebel ein Sattel- oder Krüppelwalmdach wählen.".into());
                }
            }
            Profil::Krueppelwalm { hoehe } => {
                if !(0.1..=30.).contains(&hoehe) {
                    return Err("Der Krüppelwalm beginnt 0,10 bis 30 m über der Traufe.".into());
                }
                let first = self.firsthoehe(false);
                if krueppel && hoehe > first - 0.1 {
                    return Err(format!(
                        "Der Krüppelwalm beginnt {} über der Traufe, der First liegt aber nur {} darüber. Den Walm tiefer beginnen lassen oder die Dachneigung vergrößern.",
                        meter(hoehe),
                        meter(first)
                    ));
                }
            }
            Profil::Mansarde { knick, oben } => {
                if !(0.3..=15.).contains(&knick) || !(1.0..=65.).contains(&oben) {
                    return Err("Am Mansarddach liegt der Knick 0,30 bis 15 m über der Traufe, die obere Neigung zwischen 1° und 65°.".into());
                }
                if self.neigung < oben + KNICKWINKEL - 1e-9 {
                    return Err(format!(
                        "Am Mansarddach muss die untere Fläche mindestens {} steiler sein als die obere. Unten sind es {}, oben {}.",
                        grad(KNICKWINKEL),
                        grad(self.neigung),
                        grad(oben)
                    ));
                }
                let first = self.steile_hoehe();
                if knick > first - 0.05 {
                    return Err(format!(
                        "Der Knick liegt {} über der Traufe, die unteren Flächen treffen sich aber schon bei {}. Den Knick tiefer legen oder die untere Neigung vergrößern.",
                        meter(knick),
                        meter(first)
                    ));
                }
            }
            Profil::Tonne { streifen } => {
                if !(4..=12).contains(&streifen) {
                    return Err("Das Tonnendach hat 4 bis 12 Streifen je Seite.".into());
                }
                if !(20.0..=75.).contains(&self.neigung) {
                    return Err("Am Tonnendach gilt die Neigung an der Traufe, möglich sind 20° bis 75°. Ein voller Halbkreis stünde dort senkrecht und wäre eine Wand.".into());
                }
                let parallel = match traufen[..] {
                    [a, b] => {
                        let (u, v) = (self.umrisskante(a).1, self.umrisskante(b).1);
                        (u.x * v.y - u.y * v.x).abs() < 1e-3
                    }
                    _ => false,
                };
                if !parallel {
                    return Err("Ein Tonnendach spannt zwischen zwei parallelen Traufen. Die übrigen Kanten sind Giebel.".into());
                }
            }
        }
        Ok(())
    }
}

/// Dachteile für eine der neuen Formen. `ring` ist bereinigt und läuft gegen
/// den Uhrzeigersinn. Fehlende Maße füllt ein Vorschlag aus dem Umriss.
pub(super) fn teile(ring: &[Pt], form: Form, neigung: f64, m: &Formmasse) -> R<Vec<Teil>> {
    let grundform = |f: Form| umriss::teile(ring, f, neigung);
    let hat_giebel = |t: &Vec<Teil>| t.iter().any(|t| t.kanten.contains(&Kante::Giebel));
    match form {
        Form::Zelt => {
            if !konvex(ring) {
                return Err("Ein Zeltdach läuft in einer Spitze zusammen und braucht einen Grundriss ohne einspringende Ecken. Für diesen Umriss ein Walmdach wählen.".into());
            }
            Ok(vec![Teil { ring: ring.to_vec(), kanten: vec![Kante::Traufe; ring.len()], neigung, profil: Some(Profil::Zelt {}) }])
        }
        Form::Krueppelwalm => {
            let mut teile = grundform(Form::Sattel)?;
            if !hat_giebel(&teile) {
                return Err("Dieser Umriss hat keinen Giebel für einen Krüppelwalm. Ein Walm- oder Zeltdach wählen.".into());
            }
            for t in &mut teile {
                let hoehe = m.hoehe.unwrap_or_else(|| halb(t.firsthoehe(false)));
                for k in t.kanten.iter_mut().filter(|k| **k == Kante::Giebel) {
                    *k = Kante::Krueppelwalm;
                }
                t.profil = Some(Profil::Krueppelwalm { hoehe });
            }
            Ok(teile)
        }
        Form::Mansard => {
            let mut teile = grundform(if m.giebel.unwrap_or(true) { Form::Sattel } else { Form::Walm })?;
            // Alle Teile knicken auf derselben Höhe, sonst läuft die Linie
            // nicht um das Haus.
            let steil = teile.iter().map(Teil::steile_hoehe).fold(f64::MAX, f64::min);
            let knick = m.hoehe.unwrap_or_else(|| halb(steil).min(2.3));
            for t in &mut teile {
                t.profil = Some(Profil::Mansarde { knick, oben: m.oben.unwrap_or(OBEN) });
            }
            Ok(teile)
        }
        Form::Tonne => {
            if !konvex(ring) {
                return Err("Ein Tonnendach spannt zwischen zwei parallelen Traufen und braucht einen Grundriss ohne einspringende Ecken. Für diesen Umriss ein Sattel- oder Walmdach wählen.".into());
            }
            let mut teile = grundform(Form::Sattel)?;
            if !hat_giebel(&teile) {
                return Err("Ein Tonnendach braucht zwei parallele Traufen. Dieser Umriss hat keine.".into());
            }
            teile[0].profil = Some(Profil::Tonne { streifen: STREIFEN });
            Ok(teile)
        }
        Form::Shed => shed::teile(ring, neigung, m.sheds, m.richtung.map(Richtung::vektor)),
        _ => Err("Diese Dachform hat keine eigenen Maße.".into()),
    }
}
/// Halbe Höhe, auf Zentimeter gerundet.
fn halb(h: f64) -> f64 {
    (h * 50.).round() / 100.
}

impl Dach {
    /// Neigung an der Traufe. Sie bestimmt, wie dick das Dach in der
    /// Außenwandflucht ist und auf welcher Höhe es aufliegt.
    pub(crate) fn traufneigung(&self) -> f64 {
        let traufe = |t: &Teil| {
            if t.gebogen() {
                return t.neigung;
            }
            let k = (0..t.ring.len()).filter(|k| t.kanten[*k] == Kante::Traufe);
            k.map(|k| t.neigung_von(k)).fold(0., f64::max)
        };
        self.teile.iter().map(traufe).fold(0., f64::max)
    }
    /// Die Maße der Dachform, wie sie gerade gelten.
    pub(crate) fn formmasse(&self) -> Formmasse {
        let mut m = Formmasse::default();
        match self.teile.first().and_then(|t| t.profil) {
            Some(Profil::Krueppelwalm { hoehe }) => m.hoehe = Some(hoehe),
            Some(Profil::Mansarde { knick, oben }) => {
                m.hoehe = Some(knick);
                m.oben = Some(oben);
                m.giebel = Some(self.teile.iter().any(|t| t.kanten.contains(&Kante::Giebel)));
            }
            _ => {}
        }
        if self.form == Form::Shed {
            m.sheds = Some(self.teile.len());
            m.richtung = shed::richtung(self);
        }
        m
    }
    /// Ändert nur die genannten Maße der Dachform.
    pub(super) fn masse_setzen(&mut self, m: &Formmasse) -> R<String> {
        let erlaubt = match self.form {
            Form::Krueppelwalm => Formmasse { hoehe: m.hoehe, ..Default::default() },
            Form::Mansard => Formmasse { sheds: None, richtung: None, ..*m },
            Form::Shed => Formmasse { sheds: m.sheds, richtung: m.richtung, ..Default::default() },
            _ => return Err(format!("{} hat als {} nur Neigung, Traufhöhe und Überstand.", self.name, self.form.titel())),
        };
        if erlaubt != *m {
            return Err(format!("{} · Eines der Maße gehört nicht zur Dachform {}.", self.name, self.form.titel()));
        }
        let alt = self.formmasse();
        if self.form == Form::Shed {
            // Ohne neue Richtung zeigt das Glas weiter dorthin wie bisher, auch
            // an einem gedrehten Haus.
            let blick = m.richtung.map(Richtung::vektor).or_else(|| shed::blick(self));
            self.teile = shed::teile(&self.umriss, self.neigung(), m.sheds.or(alt.sheds), blick)?;
        } else if m.giebel.is_some_and(|g| Some(g) != alt.giebel) {
            let neu = Formmasse { hoehe: m.hoehe.or(alt.hoehe), oben: m.oben.or(alt.oben), giebel: m.giebel, ..Default::default() };
            self.teile = umriss::teile_mit(&self.umriss, self.form, self.neigung(), &neu)?;
        } else {
            // Einzeln geänderte Kanten bleiben, wie sie sind.
            for t in &mut self.teile {
                match &mut t.profil {
                    Some(Profil::Krueppelwalm { hoehe }) => *hoehe = m.hoehe.unwrap_or(*hoehe),
                    Some(Profil::Mansarde { knick, oben }) => {
                        *knick = m.hoehe.unwrap_or(*knick);
                        *oben = m.oben.unwrap_or(*oben);
                    }
                    _ => {}
                }
            }
        }
        self.form_pruefen()?;
        Ok(self.masszeile().unwrap_or_else(|| self.form.titel().into()))
    }
    /// Gibt einer Umrisskante eine andere Rolle. Ein Krüppelwalm bringt am
    /// Satteldach seine Höhe mit. Liefert die bisherige Rolle.
    pub(super) fn rolle_setzen(&mut self, teil: usize, kante: usize, rolle: Kante) -> R<Kante> {
        let t = self.teile.get_mut(teil).ok_or("Das Dachteil fehlt.")?;
        let alt = *t.kanten.get(kante).ok_or("Die Dachkante fehlt.")?;
        if alt == Kante::Anschluss || rolle == Kante::Anschluss {
            return Err("Innere Anschlusskanten bleiben, wie sie sind.".into());
        }
        if self.form == Form::Shed {
            return Err("Am Sheddach folgen die Kanten den Streifen. Dort Zahl oder Richtung der Sheds ändern.".into());
        }
        t.kanten[kante] = rolle;
        if rolle == Kante::Krueppelwalm && t.profil.is_none() {
            t.profil = Some(Profil::Krueppelwalm { hoehe: halb(t.firsthoehe(false)) });
            if self.form == Form::Sattel {
                self.form = Form::Krueppelwalm;
            }
        }
        Ok(alt)
    }
    /// Prüft die Profile aller Dachteile und die Glasflächen eines Sheddachs.
    pub(super) fn form_pruefen(&self) -> R<()> {
        for (i, t) in self.teile.iter().enumerate() {
            t.profil_pruefen().map_err(|e| if self.teile.len() > 1 { format!("Dachteil {} · {e}", i + 1) } else { e })?;
        }
        if self.form == Form::Shed {
            shed::pruefen(self)
        } else {
            Ok(())
        }
    }
    /// Was an dieser Dachform fachlich noch nicht passt, ohne sie zu sperren.
    pub(crate) fn formhinweis(&self) -> Option<&'static str> {
        let ziegel = self.dachtyp().schichten.iter().any(|s| s.0.contains("ziegel"));
        (self.form == Form::Tonne && ziegel).then_some(
            "Dachziegel brauchen überall Gefälle, am Scheitel ist das Tonnendach fast waagerecht. Einen Dachtyp mit Blech wählen.",
        )
    }
    /// Eigene Maße der Dachform in einer Zeile.
    pub(crate) fn masszeile(&self) -> Option<String> {
        let m = self.formmasse();
        match self.form {
            Form::Krueppelwalm => Some(format!("Walm ab {} über der Traufe", meter(m.hoehe?))),
            Form::Mansard => Some(format!("Knick {} über der Traufe, darüber {}", meter(m.hoehe?), grad(m.oben?))),
            Form::Shed => Some(format!("{} Sheds, Glas {}", m.sheds?, m.richtung.map_or("quer zum Dach", Richtung::titel))),
            Form::Tonne => {
                let t = self.teile.first()?;
                let k = t.kanten.iter().position(|k| *k == Kante::Traufe)?;
                let b = tonne::bogen(self, k)?;
                Some(format!("Radius {}, Stich {}", meter(b.radius), meter(b.stich())))
            }
            _ => None,
        }
    }
    /// Firsthöhe über der Traufe und Rauminhalt zwischen Traufhöhe und
    /// Oberkante Dachhaut, beides innerhalb der Außenwandflucht.
    pub(crate) fn raum(&self, f: &[Flaeche]) -> (f64, f64) {
        let haus = wand::konvexe(&ccw(self.umriss.clone()));
        let (mut hoch, mut inhalt) = (0f64, 0.);
        for x in f {
            let h = |p: Pt| x.ebene.at(p) - self.traufe;
            let bogen = tonne::bogen(self, x.kante);
            for p in haus.iter().map(|k| wand::und(x.ring.clone(), k)).filter(|p| p.len() > 2) {
                hoch = p.iter().map(|q| h(*q)).fold(hoch, f64::max);
                if let Some(b) = &bogen {
                    inhalt += b.inhalt(&p);
                    continue;
                }
                for i in 2..p.len() {
                    let (a, b, c) = (p[0], p[i - 1], p[i]);
                    let (u, v) = (b - a, c - a);
                    inhalt += (u.x * v.y - u.y * v.x).abs() * 0.5 * (h(a) + h(b) + h(c)) / 3.;
                }
            }
        }
        (hoch, inhalt)
    }
}
