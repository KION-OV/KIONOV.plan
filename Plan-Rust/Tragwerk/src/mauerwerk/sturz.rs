//! Einfeldsturz mit Gleichlast und einer Einzellast. Die Auflagerkraft
//! ist Teil der Wandkopfkraft desselben Falls und wird nicht erneut addiert.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sturz {
    pub id: String,
    pub gegenseite: String,
    pub rechts: bool,
    pub laenge: f64,
    pub q: f64,
    pub p: f64,
    pub x: f64,
    pub m_rd: f64,
    pub v_rd: f64,
    pub quelle: String,
}
impl Sturz {
    fn werte(&self) -> R<([f64; 2], f64, f64)> {
        let (l, q, p, x) = (self.laenge, self.q, self.p, self.x);
        if leer(&self.id)
            || leer(&self.gegenseite)
            || leer(&self.quelle)
            || ![l, self.m_rd, self.v_rd].into_iter().all(positiv)
            || ![q, p, x].into_iter().all(|z| z.is_finite() && z >= 0.)
            || q + p <= 0.
            || x > l
            || (p > 0. && (x <= 0. || x >= l))
        {
            return Err("Sturz · Kennung, Gegenseite, Spannweite, Lasten ab links und belegte Widerstände für diesen STR-Fall prüfen.".into());
        }
        let a = q * l / 2. + p * (l - x) / l;
        let b = q * l / 2. + p * x / l;
        // M ist abschnittsweise quadratisch. Kandidaten sind Lastsprung
        // und die Nullstellen der Querkraft in beiden Intervallen.
        let m = |s: f64| a * s - q * s * s / 2. - p * (s - x).max(0.);
        let mut max = m(x);
        if q > 0. {
            max = max
                .max(m((a / q).clamp(0., x)))
                .max(m(((a - p) / q).clamp(x, l)));
        }
        let eta = (max / self.m_rd).max(a.max(b) / self.v_rd);
        if ![a, b, max, eta].into_iter().all(positiv) {
            return Err("Sturzergebnis außerhalb des Zahlenbereichs.".into());
        }
        Ok(([a, b], max, eta))
    }
    pub(super) fn ausgabe(&self, kraft: f64) -> R<Value> {
        let (lager, m, eta) = self.werte()?;
        if kraft != lager[usize::from(self.rechts)] {
            return Err("Auflagerkraft des Sturzes neu übernehmen. Die Lasten im Wandschnitt müssen sie bereits enthalten.".into());
        }
        Ok(
            json!({"id":self.id,"opposite":self.gegenseite,"reactionsKN":lager,"momentKNm":m,"utilization":eta,"source":self.quelle}),
        )
    }
}

impl Wand {
    pub(super) fn gegenlager(&self, e: &Eingabe, a: &Auflager) -> bool {
        let Some(s) = &a.sturz else { return false };
        let mut paar = e
            .waende
            .iter()
            .flat_map(|w| w.lager.iter())
            .filter(|b| b.fall == a.fall && b.sturz.as_ref().is_some_and(|p| p.id == s.id));
        let mut seiten = [false; 2];
        for b in &mut paar {
            let p = b.sturz.as_ref().unwrap();
            let i = usize::from(p.rechts);
            if seiten[i] || p.werte().is_err() || p.ausgabe(b.kraft).is_err() {
                return false;
            }
            seiten[i] = true;
            if p.rechts != s.rechts {
                let mut soll = s.clone();
                soll.gegenseite = a.name.clone();
                soll.rechts = !s.rechts;
                if b.name != s.gegenseite || b.name == a.name || *p != soll {
                    return false;
                }
            }
        }
        seiten == [true, true]
    }
}

pub(super) fn eingabe(ui: &mut eframe::egui::Ui, a: &mut Auflager) {
    use sicht::{text, zahl};
    let mut aktiv = a.sturz.is_some();
    if ui
        .checkbox(&mut aktiv, "Auflager eines gelenkigen Einfeldsturzes")
        .changed()
    {
        a.sturz = aktiv.then(Sturz::default);
        a.kraft = 0.;
    }
    let Some(s) = a.sturz.as_mut() else { return };
    text(ui, "Sturz / Öffnung", &mut s.id);
    text(
        ui,
        "Kennung des gegenüberliegenden Auflagers",
        &mut s.gegenseite,
    );
    ui.checkbox(&mut s.rechts, "Rechtes Auflager (Blick in Wandansicht)");
    zahl(ui, "Stützweite [m]", &mut s.laenge);
    zahl(ui, "qEd einschließlich Eigengewicht [kN/m]", &mut s.q);
    zahl(ui, "PEd [kN]", &mut s.p);
    zahl(ui, "Abstand P ab linkem Lager [m]", &mut s.x);
    zahl(ui, "MRd [kNm]", &mut s.m_rd);
    zahl(ui, "VRd [kN]", &mut s.v_rd);
    text(
        ui,
        "Beleg für Lastzuordnung, Norm mit Anhang und Widerstände bei gleichzeitiger Beanspruchung",
        &mut s.quelle,
    );
    match s.werte() {
        Ok(([l, r], m, eta)) => {
            ui.label(format!(
                "Links {l:.3} kN · rechts {r:.3} kN · M {m:.3} kNm · η {eta:.3}"
            ));
            if ui
                .button("Lagerkraft für örtliche Pressung übernehmen")
                .clicked()
            {
                a.kraft = if s.rechts { r } else { l };
            }
        }
        Err(x) => {
            ui.label(x);
        }
    }
    ui.small("Beide Einleitungsstellen und Lastweiterleitung separat prüfen. Lasten im Tragmodell genau einmal ansetzen.");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn str07_sturz_einzel_und_gleichlast() {
        let mut s = Sturz {
            id: "O1".into(),
            gegenseite: "A2".into(),
            laenge: 4.,
            q: 2.,
            p: 8.,
            x: 1.,
            m_rd: 9.,
            v_rd: 10.,
            quelle: "Teststatik".into(),
            ..Default::default()
        };
        assert_eq!(s.werte().unwrap(), ([10., 6.], 9., 1.));
        assert!(s.ausgabe(6.).is_err());
        s.p = 0.;
        assert_eq!(s.werte().unwrap().1, 4.);
        s.q = 0.;
        assert!(s.werte().is_err());
    }
}
