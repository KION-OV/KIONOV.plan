//! Zugang für den Bemessungslauf in STRUCT. Gerechnet wird ausschließlich mit
//! der vorhandenen Lagenwahl und ihrer Vorgabe.
use super::*;

/// Kleinste Stahlmasse aus der vorhandenen Lagenwahl.
#[derive(Clone, Debug, PartialEq)]
pub struct Lagen {
    /// Name, Durchmesser und Teilung in mm je Lage.
    pub lagen: [(&'static str, f64, f64); 4],
    pub dicke_mm: f64,
    pub ausnutzung: f64,
    pub massgebend: String,
    pub versuche: usize,
    pub offen: Vec<String>,
}
impl crate::Stand {
    /// `None`, wenn für die Fläche keine Flächenbewehrung angelegt ist.
    pub fn lagen_waehlen(&self, id: &str, run: &str) -> Option<Result<Lagen, String>> {
        let f = self.flaechen.iter().find(|f| f.id == id)?;
        Some(f.waehlen(run))
    }
}
impl Feld {
    fn waehlen(&self, run: &str) -> R<Lagen> {
        if self.herkunft.as_ref().is_none_or(|h| h.lauf != run) {
            return Err(
                "Die Flächenbewehrung gehört zu einem anderen Lauf. Schnittgrößen neu übernehmen."
                    .into(),
            );
        }
        let z = pruefen(self, &Vorgabe::default(), &AtomicBool::new(false))?;
        let t = z.beste.ok_or(z.info)?;
        let mut f = self.clone();
        t.raster.einsetzen(&mut f);
        let namen = f.lagnamen();
        Ok(Lagen {
            lagen: std::array::from_fn(|i| (namen[i], t.raster.d[i], t.raster.s[i])),
            dicke_mm: f.dicke_mm,
            ausnutzung: t.eta,
            massgebend: t.fall,
            versuche: z.versuche,
            offen: f.details(None)?.offen,
        })
    }
}
