//! PLN-05 · Höhen eines Gebäudes für Ansicht, Schnitt und Lageplan. Alle
//! Zeichnungen lesen dieselben Werte aus dem Modell, absolut über ±0,00.
use crate::{
    baukoerper::{
        dach::{daecher, wand},
        Kind,
    },
    detail::Book,
    kern::Pt,
    planblatt::Drawing,
};
use eframe::egui::pos2;

/// Traufe und First eines Dachs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dachhoehe {
    pub name: String,
    /// Oberkante der Dachhaut in der Außenwandflucht. So führt auch das Dach
    /// seine Traufhöhe.
    pub traufe: f64,
    /// Höchster Punkt der Dachhaut.
    pub first: f64,
    /// Bis 5 Grad Neigung gibt es keinen First, nur einen Dachrand.
    pub flach: bool,
    /// Kennungen der Dachkörper.
    pub koerper: Vec<String>,
}

pub(crate) fn dachhoehen(b: &Book) -> Vec<Dachhoehe> {
    let mut out: Vec<Dachhoehe> = Vec::new();
    for d in daecher(b) {
        let Some(ix) = wand::ebene_von(b, d) else { continue };
        let z = b.house.as_ref().map_or(0., |h| h.z(ix));
        let Ok(flaechen) = d.flaechen() else { continue };
        let first = flaechen
            .iter()
            .flat_map(|f| f.ring.iter().map(|&p| f.ebene.at(p)))
            .fold(d.traufe, f64::max);
        let eigene = format!("{}-", d.id);
        let koerper = b.volumes.bodies.iter().map(|k| &k.id);
        out.push(Dachhoehe {
            name: d.name.clone(),
            traufe: z + d.traufe,
            first: z + first,
            flach: d.neigung() <= 5.,
            koerper: koerper.filter(|id| d.flaechen.contains(id) || id.starts_with(&eigene)).cloned().collect(),
        });
    }
    // Frei gezeichnete Satteldächer ohne Dachteile.
    for k in b.volumes.bodies.iter().filter(|k| k.kind == Kind::Roof) {
        if out.iter().any(|d| d.koerper.contains(&k.id)) {
            continue;
        }
        let traufe = k.z(b);
        out.push(Dachhoehe {
            name: k.label.clone(),
            traufe,
            first: traufe + k.summit(),
            flach: false,
            koerper: vec![k.id.clone()],
        });
    }
    out
}
/// Dächer, die eine Schnittlinie trifft.
pub(crate) fn geschnitten(b: &Book, von: Pt, bis: Pt) -> Vec<Dachhoehe> {
    let trifft = |id: &String| {
        b.volumes.bodies.iter().any(|k| k.id == *id && !crate::platte::strecken(&k.ring, von, bis).is_empty())
    };
    dachhoehen(b).into_iter().filter(|d| d.koerper.iter().any(trifft)).collect()
}

/// Beschriftete Höhe über ±0,00.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kote {
    pub z: f64,
    pub text: String,
}

/// Rückt Zeilen auf den Mindestabstand auseinander. `y` ist aufsteigend
/// sortiert, die Zeilen bleiben so nah wie möglich an ihrem Ort.
pub(crate) fn spreizen(y: &[f32], abstand: f32) -> Vec<f32> {
    let mut vor = y.to_vec();
    for i in 1..vor.len() {
        vor[i] = vor[i].max(vor[i - 1] + abstand);
    }
    let mut zurueck = y.to_vec();
    for i in (1..zurueck.len()).rev() {
        zurueck[i - 1] = zurueck[i - 1].min(zurueck[i] - abstand);
    }
    vor.iter().zip(&zurueck).map(|(a, b)| (a + b) * 0.5).collect()
}

/// Höhenkoten links neben einer Zeichnung. `ab` ist deren linker Rand, `y`
/// rechnet eine Höhe in Papiermillimeter um. Eng liegende Koten rücken
/// auseinander, ihre Linie führt trotzdem auf die wahre Höhe.
pub(crate) fn kotenreihe(d: &mut Drawing, ab: f32, y: &dyn Fn(f64) -> f32, koten: &[Kote], zahlen: usize) {
    const BLAU: u32 = 0x00788c;
    const FEIN: u32 = 0x9fb1b9;
    let von = d.marks.len();
    let mut zeilen: Vec<(f64, String)> = Vec::new();
    for k in koten {
        if let Some(z) = zeilen.iter_mut().find(|z| (z.0 - k.z).abs() < 0.0005) {
            if !z.1.contains(&k.text) {
                z.1 = format!("{} / {}", z.1, k.text);
            }
        } else {
            zeilen.push((k.z, k.text.clone()));
        }
    }
    zeilen.sort_by(|a, b| b.0.total_cmp(&a.0));
    let wahr: Vec<f32> = zeilen.iter().map(|z| y(z.0)).collect();
    let x = ab - 9.;
    for ((hoch, text), (wahr, ort)) in zeilen.into_iter().zip(wahr.iter().zip(spreizen(&wahr, 4.2))) {
        d.line(pos2(ab - 1., *wahr), pos2(ab - 5., *wahr), 0.13, FEIN);
        d.line(pos2(ab - 5., *wahr), pos2(x, ort), 0.13, FEIN);
        d.path([pos2(x, ort), pos2(x - 0.9, ort - 1.5), pos2(x + 0.9, ort - 1.5)], BLAU, 0.);
        d.text(x - 2.2, ort - 0.6, super::blattarten::kote(hoch, zahlen), 2.5, BLAU, true, 1);
        d.text(x - 15.5, ort - 0.6, text, 2.3, 0x526775, false, 1);
    }
    // PLN-07: Die Reihe ist schon geordnet, andere Texte weichen aus.
    d.feststellen(von);
}
