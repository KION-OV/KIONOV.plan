//! PLN-06 · Angaben für den Bewehrungsplan neben Stäben und Stahlliste.
//!
//! Betonkörper, Betondeckung, verlegte Abstände und Übergreifungen stehen in
//! den Fachteilen. PLAN liest sie hier für die Zeichnung. Nichts wird bemessen
//! und nichts ergänzt: Was die Eingaben nicht nennen, bleibt leer.
use crate::{bild::Lage, Bereich, Stand};

type Punkt = [f64; 3];

/// Betonkörper mit gleichbleibendem Querschnitt. Der Umriss liegt in der Ebene
/// der ersten beiden Achsen, die dritte ist die Richtung des Körpers.
#[derive(Clone, Debug, PartialEq)]
pub struct Koerper {
    /// Punkt im Modell in Metern, zu dem der lokale Nullpunkt gehört.
    pub ursprung_m: Punkt,
    pub achsen: [Punkt; 3],
    /// Außenrand und Öffnungen in Millimetern.
    pub umriss_mm: Vec<Vec<[f64; 2]>>,
    pub von_mm: f64,
    pub bis_mm: f64,
}
impl Koerper {
    /// Punkt des Modells in lokalen Millimetern.
    pub fn lokal(&self, p: Punkt) -> Punkt {
        self.achsen.map(|a| {
            (0..3)
                .map(|i| (p[i] - self.ursprung_m[i]) * a[i])
                .sum::<f64>()
                * 1000.
        })
    }
    /// Lokaler Punkt in Millimetern im Modell in Metern.
    pub fn ort(&self, l: Punkt) -> Punkt {
        std::array::from_fn(|i| {
            self.ursprung_m[i] + (0..3).map(|j| l[j] * self.achsen[j][i]).sum::<f64>() / 1000.
        })
    }
}

/// Geplante Übergreifung. Ohne Eintrag ist keine Übergreifung geplant.
#[derive(Clone, Debug, PartialEq)]
pub struct Uebergreifung {
    /// Beteiligte Stäbe oder das Stützenende.
    pub ort: String,
    pub laenge_mm: f64,
    /// Strecke längs des Bauteils, soweit bekannt.
    pub strecke_mm: Option<[f64; 2]>,
}

/// Angaben zu einem Teil der Bewehrung.
#[derive(Clone, Debug, PartialEq)]
pub struct Angaben {
    /// PLAN-Kennung des Bauteils.
    pub bauteil: String,
    /// Kennung im Tragwerk.
    pub teil: String,
    pub bereich: Bereich,
    /// Senkrechte Fläche. Die beiden Seiten heißen dann nicht unten und oben.
    pub wand: bool,
    pub koerper: Option<Koerper>,
    /// Betondeckung der äußersten Stäbe je Seite in Millimetern.
    pub deckung_mm: Vec<(String, f64)>,
    /// Achsabstand nach der Einteilung, nicht die eingegebene Obergrenze.
    pub abstand_mm: Vec<(Lage, f64)>,
    /// Leer heißt nicht festgelegt.
    pub beton: String,
    pub exposition: String,
    pub uebergreifung: Vec<Uebergreifung>,
    /// Hinweise der Verlegung, etwa fehlende Stoßplanung.
    pub offen: Vec<String>,
}
impl Angaben {
    pub(crate) fn neu(bauteil: &str, teil: &str, bereich: Bereich) -> Self {
        Self {
            bauteil: bauteil.into(),
            teil: teil.into(),
            bereich,
            wand: false,
            koerper: None,
            deckung_mm: vec![],
            abstand_mm: vec![],
            beton: String::new(),
            exposition: String::new(),
            uebergreifung: vec![],
            offen: vec![],
        }
    }
}
/// Betonfestigkeit nach Eingabe. Die Sorte leitet PLAN daraus nicht ab.
pub(crate) fn festigkeit(fck: f64) -> String {
    if fck > 0. {
        format!("fck = {fck} N/mm²").replace('.', ",")
    } else {
        String::new()
    }
}
/// Rechteck von 0 bis `b` und 0 bis `h`.
pub(crate) fn rechteck(b: f64, h: f64) -> Vec<Vec<[f64; 2]>> {
    vec![vec![[0., 0.], [b, 0.], [b, h], [0., h]]]
}

impl Stand {
    /// Angaben zu allen Bauteilen mit einem Bewehrungsentwurf. Ob der Entwurf
    /// zum Modell und zum Rechenlauf gehört, sagt [`Stand::bewehrung`].
    pub fn angaben(&self) -> Vec<Angaben> {
        let mut out: Vec<Angaben> = self.fach.alle().map(|f| self.traeger(f)).collect();
        out.extend(self.flaechen.iter().map(|f| f.angaben()));
        out.extend(self.stuetzenkorb.iter().flat_map(|s| s.angaben()));
        out.extend(self.fundament.iter().flat_map(|f| f.angaben()));
        out
    }
    fn traeger(&self, f: &crate::fach::Feld) -> Angaben {
        let q = &f.quelle.plan;
        let mut a = Angaben::neu(&q.member_id, &q.member_id, Bereich::Traeger);
        let [b, h] = q.section_mm.map(f64::from);
        match crate::kollision::rahmen(f) {
            Ok((ursprung_m, achsen)) => {
                a.koerper = Some(Koerper {
                    ursprung_m,
                    achsen,
                    umriss_mm: rechteck(b, h),
                    von_mm: 0.,
                    bis_mm: f.quelle.laenge().into(),
                })
            }
            Err(e) => a.offen.push(format!("Lage im Raum offen · {e}")),
        }
        if !q.sections_mm.is_empty() {
            a.offen
                .push("Der Querschnitt ändert sich längs des Trägers.".into());
        }
        let seiten = ["links", "rechts", "oben", "unten", "Anfang", "Ende"];
        a.deckung_mm = seiten
            .iter()
            .zip(q.cover_mm)
            .map(|(s, c)| ((*s).into(), c.into()))
            .collect();
        a.beton = self.blatt.beton.trim().into();
        a.exposition = self.blatt.exposition.trim().into();
        if let Some(l) = &f.laengs {
            a.uebergreifung = l
                .bilanz(&f.quelle)
                .stoesse
                .into_iter()
                .map(|s| Uebergreifung {
                    ort: format!("{} / {}", s.links, s.rechts),
                    laenge_mm: (s.bis - s.von).into(),
                    strecke_mm: Some([s.von.into(), s.bis.into()]),
                })
                .collect();
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{schnittstelle::masse_kg, Plan};

    /// Decke 5,00 × 4,00 × 0,20 m aus `Test/PLN-06/Handrechnung.md`.
    #[test]
    fn decke_wie_von_hand_gerechnet() {
        let s = Stand {
            flaechen: vec![crate::flaechen::pruefdecke("slab/1")],
            ..Default::default()
        };
        let b = s.bewehrung(&Plan::neu(), "");
        let soll = [
            (28, 10., 4920., 84.934),
            (34, 10., 3920., 82.172),
            (21, 8., 4922., 40.785),
            (26, 8., 3922., 40.237),
        ];
        let liste = b.stahlliste(Some("slab/1"));
        assert_eq!(liste.len(), soll.len());
        for (z, (n, d, l, kg)) in liste.iter().zip(soll) {
            assert_eq!((z.anzahl, z.d_mm, z.laenge_mm), (n, d, Some(l)));
            assert!((z.masse_kg.unwrap() - kg).abs() < 0.001, "{z:?}");
        }
        assert!((masse_kg(&liste).unwrap() - 248.128).abs() < 0.001);

        let a = &s.angaben()[0];
        let abstand = [3920. / 27., 4920. / 33., 3922. / 20., 4922. / 25.];
        assert_eq!(a.abstand_mm.len(), 4);
        for ((_, ist), soll) in a.abstand_mm.iter().zip(abstand) {
            assert!((ist - soll).abs() < 1e-6);
        }
        let k = a.koerper.as_ref().unwrap();
        assert_eq!((k.von_mm, k.bis_mm), (-100., 100.));
        // Unterste Lage: 30 mm Deckung und halber Stab über der Unterseite.
        let z = |lage| {
            let s = b.staebe.iter().find(|s| s.lage == lage).unwrap();
            k.lokal(s.achsen_m[0][0])[2]
        };
        for (lage, soll) in [
            (Lage::MinusX, -65.),
            (Lage::MinusY, -55.),
            (Lage::PlusX, 66.),
            (Lage::PlusY, 58.),
        ] {
            assert!((z(lage) - soll).abs() < 1e-6, "{lage:?}");
        }
    }
    #[test]
    fn lokal_und_ort_heben_sich_auf() {
        let k = Koerper {
            ursprung_m: [1., 2., 3.],
            achsen: [[0., 1., 0.], [-1., 0., 0.], [0., 0., 1.]],
            umriss_mm: rechteck(300., 500.),
            von_mm: 0.,
            bis_mm: 4000.,
        };
        assert_eq!(k.ort([1000., 0., 0.]), [1., 3., 3.]);
        let l = k.lokal(k.ort([120., 340., 560.]));
        for (a, b) in l.iter().zip([120., 340., 560.]) {
            assert!((a - b).abs() < 1e-9);
        }
    }
}
