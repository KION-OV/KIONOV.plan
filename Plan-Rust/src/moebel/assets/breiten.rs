//! Lichte Breiten in mm. Feste Fächer zuerst, dann Verteilung des Rests
//! ohne Rundung. Identische Teilung für 3D, Bewegungsraum und Zeigebezug.
use super::*;

pub(super) enum Conflict {
    Full(f64),
    Narrow(usize, f64),
    Invalid,
}
impl Conflict {
    pub(super) fn message(&self, it: bool) -> String {
        match (self,it) {
            (Self::Full(delta),false)=>format!("Alle Breiten fest. Rest {delta:+.1} mm. Eine Spalte freigeben oder Außenbreite ändern."),
            (Self::Full(delta),true)=>format!("Tutte le larghezze fisse. Residuo {delta:+.1} mm. Sblocca una colonna o modifica la larghezza esterna."),
            (Self::Narrow(i,v),false)=>format!("Spalte {i} benötigt mindestens 50 mm. Es fehlen {:.1} mm.",50.-v),
            (Self::Narrow(i,v),true)=>format!("La colonna {i} richiede almeno 50 mm. Mancano {:.1} mm.",50.-v),
            (Self::Invalid,false)=>"Spalten und Breiten prüfen.".into(),
            (Self::Invalid,true)=>"Verifica le colonne e le larghezze.".into(),
        }
    }
}

impl Asset {
    pub(super) fn widths(&self, w: f64, t: f64) -> Result<[f64; 10], Conflict> {
        let mut widths = [0.; 10];
        if self.bays.len() > widths.len() || !w.is_finite() || !t.is_finite() {
            return Err(Conflict::Invalid);
        }
        let mut free = w - t * (self.bays.len() + 1) as f64;
        let mut total = 0.;
        for b in &self.bays {
            if !(20..=400).contains(&b.weight) {
                return Err(Conflict::Invalid);
            }
            if let Some(mm) = b.fixed_mm {
                free -= f64::from(mm)
            } else {
                total += f64::from(b.weight)
            }
        }
        if !self.bays.is_empty() && total == 0. && free.abs() > 1e-7 {
            return Err(Conflict::Full(free));
        }
        for (i, b) in self.bays.iter().enumerate() {
            let width = match b.fixed_mm {
                Some(mm) => f64::from(mm),
                None => free / total * f64::from(b.weight),
            };
            if width < 50. - 1e-7 {
                return Err(Conflict::Narrow(i + 1, width));
            }
            widths[i] = width;
        }
        Ok(widths)
    }
}
