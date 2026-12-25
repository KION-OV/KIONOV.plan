//! Fachliche Ergänzungen zur Anschlusszeichnung (DET-03, DET-04): Verlauf der
//! Ebenen und nummerierte Fundstellen. Ohne Ergänzung bleibt jede Zeichnung
//! unverändert.
//!
//! Orte sind `[tiefe, ab]` in Millimetern: ab fertiger Außenfläche nach innen
//! und ab Rohbaukante in die Öffnung.
use super::{
    knoten, rohbauhoehen,
    schnitt::STREIFEN,
    stift::{Marke, DICK, E, INK, P},
    Inhalt, Stufe,
};
use crate::{
    anschlusskante::{fensteranschluss, Fensteranschluss, Kantenart},
    detail::Cut,
    oeffnung::Seite,
    papier::Bild,
};

const FUND: u32 = 0xa35033;

/// Verlauf einer Ebene, ab 1:10.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Linie {
    pub seite: Option<Seite>,
    pub punkte: Vec<[f64; 2]>,
    pub farbe: u32,
    /// Vollständig festgelegt. Sonst gestrichelt.
    pub belegt: bool,
    pub name: String,
    pub text: String,
}
/// Nummerierte Stelle, ab 1:20. Die Nummer führt in die Liste des Anschlusses.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fund {
    /// Ohne Seite gilt die Stelle an der Laibung beidseitig.
    pub seite: Option<Seite>,
    pub nr: String,
    pub ort: [f64; 2],
    pub name: String,
    pub text: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Zusatz {
    pub linien: Vec<Linie>,
    pub funde: Vec<Fund>,
    /// Stand der Bearbeitung unter der Maßtafel, in jedem Maßstab.
    pub schluss: String,
    /// Zeigt den Verlauf von Dämmung und Abdichtung. Die schematischen Bänder
    /// verlieren dann ihre Beschriftung.
    pub ebenen: bool,
}

/// Länge eines Strichs und einer Lücke auf dem Papier.
const STRICH: f32 = 1.6 * E;
const LUECKE: f32 = 1.1 * E;

fn linienzug(b: &mut Bild, punkte: &[P], farbe: u32, durchgezogen: bool) {
    // Rest des laufenden Strichs (`true`) oder der Lücke, über Ecken hinweg.
    let (mut strich, mut rest) = (true, STRICH);
    for paar in punkte.windows(2) {
        let ([x0, y0], [x1, y1]) = (paar[0], paar[1]);
        let laenge = (x1 - x0).hypot(y1 - y0);
        if durchgezogen || laenge < 0.01 {
            b.line(paar[0], paar[1], DICK * 1.8, farbe);
            continue;
        }
        let an = |t: f32| [x0 + (x1 - x0) * t / laenge, y0 + (y1 - y0) * t / laenge];
        let mut t = 0.;
        while t < laenge {
            let bis = (t + rest).min(laenge);
            if strich {
                b.line(an(t), an(bis), DICK * 1.8, farbe);
            }
            rest -= bis - t;
            t = bis;
            if rest <= 0.001 {
                strich = !strich;
                rest = if strich { STRICH } else { LUECKE };
            }
        }
    }
}

/// Abstand der Rohbaukante zum Stock.
fn stockabstand(d: &Fensteranschluss, cut: Cut) -> Result<f64, String> {
    let t = fensteranschluss(cut).and_then(|a| d.schnitt(a)).ok_or("Der Anschluss hat keine Fachdaten.")?;
    let lage = |art: Kantenart| t.kante(art, None).map(|k| k.bis[1]);
    let paar = lage(Kantenart::Rohbau).zip(lage(Kantenart::Stock));
    paar.map(|(roh, stock)| (stock - roh).abs()).ok_or_else(|| "Rohbau oder Stock fehlt im Anschluss.".into())
}

impl Zusatz {
    /// Beide Ergänzungen in einer Zeichnung.
    pub(crate) fn mit(mut self, b: Self) -> Self {
        self.linien.extend(b.linien);
        self.funde.extend(b.funde);
        let teile = [self.schluss, b.schluss];
        self.schluss = teile.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.ebenen |= b.ebenen;
        self
    }

    /// Zeichnet die Ergänzung und liefert die Marken für den Knoten.
    pub(super) fn zeichne(
        &self,
        b: &mut Bild,
        d: &Fensteranschluss,
        cut: Cut,
        stufe: Stufe,
        k: f32,
    ) -> Result<Vec<Marke>, String> {
        let mut marken = Vec::new();
        if !stufe.zeigt(Inhalt::Schichten) {
            return Ok(marken);
        }
        let (einzeln, laibung) = (stufe.knoten(), cut == Cut::Jamb);
        let [unten, oben] = rohbauhoehen(d)?;
        // Die Zeichnung zeigt die Wand nur bis hierhin.
        // Dasselbe gilt für das Fenster, gemessen ab Stock.
        let (wand, sicht) = if einzeln { knoten::ausschnitt(stufe) } else { (STREIFEN, f64::INFINITY) };
        let ende = sicht + stockabstand(d, cut)?;
        let punkt = |seite: Option<Seite>, [x, z]: [f64; 2]| -> P {
            let z = z.clamp(-wand, ende);
            let (u, v) = match (cut, einzeln) {
                (Cut::Head, true) => (x, z),
                (Cut::Head, false) => (x, z - oben),
                (Cut::Jamb, false) if seite == Some(Seite::Rechts) => (d.rohbau[0] - z, x),
                (Cut::Jamb, _) => (z, x),
                (_, true) => (x, -z),
                (_, false) => (x, -unten - z),
            };
            [u as f32 * k, v as f32 * k]
        };
        // Der Knoten zeigt die linke Laibung, der Schnitt beide.
        let seiten = |s: Option<Seite>| -> Vec<Option<Seite>> {
            match (laibung, einzeln, s) {
                (false, ..) => vec![None],
                (true, true, Some(Seite::Rechts)) => vec![],
                (true, true, _) => vec![Some(Seite::Links)],
                (true, false, None) => vec![Some(Seite::Links), Some(Seite::Rechts)],
                (true, false, s) => vec![s],
            }
        };
        let links = |x: f64| !laibung && x < d.wanddicke * 0.5;
        if stufe.zeigt(Inhalt::Einbaumass) {
            for l in &self.linien {
                for seite in seiten(l.seite) {
                    let v: Vec<P> = l.punkte.iter().map(|p| punkt(seite, *p)).collect();
                    linienzug(b, &v, l.farbe, l.belegt);
                    if let Some([x, z]) = l.punkte.last().filter(|_| einzeln) {
                        marken.push(Marke {
                            links: links(*x),
                            name: l.name.clone(),
                            zusatz: l.text.clone(),
                            ziel: punkt(seite, [*x, *z]),
                        });
                    }
                }
            }
        }
        let mut belegt: Vec<P> = Vec::new();
        for f in &self.funde {
            for seite in seiten(f.seite) {
                let mut p = punkt(seite, f.ort);
                // Mehrere Funde an einer Stelle stehen nebeneinander.
                while belegt.iter().any(|q| (q[0] - p[0]).hypot(q[1] - p[1]) < 3.4 * E) {
                    p[0] += 3.6 * E;
                }
                belegt.push(p);
                b.circle(p, 1.6 * E, 0xffffff, FUND, DICK);
                b.text(p[0], p[1], f.nr.as_str(), 2.2 * E, INK, true, 0);
                if einzeln {
                    let name = format!("{} · {}", f.nr, f.name);
                    marken.push(Marke { links: links(f.ort[0]), name, zusatz: f.text.clone(), ziel: p });
                }
            }
        }
        Ok(marken)
    }
}
