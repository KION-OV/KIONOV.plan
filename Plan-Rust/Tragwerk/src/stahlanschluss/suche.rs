//! STR-07 · Anschlussblech und Kehlnaht eines Stabanschlusses suchen.
//! Schraubenbild, Gegenblech und Lastpfad bleiben, wie sie eingetragen sind.
use super::{rechnen, stummel::Ansatz, Eingabe, Liste, System, R};
use crate::{
    bemessung::stahl::{kleinster, mm, Auswahl, Befund},
    fem::{Lauf, Netz},
    system::Körper,
};
use serde_json::json;

/// Blechdicken und Nahtdicken im zugelassenen Bereich des Nachweises.
const BLECHE: [f64; 11] = [5., 6., 8., 10., 12., 15., 20., 25., 30., 35., 40.];
const NAEHTE: [f64; 10] = [3., 4., 5., 6., 7., 8., 9., 10., 12., 14.];
pub(crate) const RASTER: &str = "Anschlussblech und Kehlnaht · Suchraster von KIONOV.plan, 5 bis 40 mm und a = 3 bis 14 mm. Keine Lieferreihe, Blechdicke mit dem Lieferprogramm abgleichen.";

#[derive(Clone)]
pub(crate) struct Kandidat {
    v: Eingabe,
    pub blech_mm: f64,
    /// Einheitliche Nahtdicke, `None` ohne Naht.
    pub naht_mm: Option<f64>,
}
impl Kandidat {
    fn neu(v: &Eingabe) -> Self {
        Self {
            blech_mm: v.bleche[0].t_mm,
            naht_mm: v
                .art
                .naehte()
                .then(|| v.naehte.linien.iter().map(|x| x.a_mm).reduce(f64::max))
                .flatten(),
            v: v.clone(),
        }
    }
    pub fn name(&self) -> String {
        match self.naht_mm {
            Some(a) => format!("Blech {} mm, Naht a = {} mm", mm(self.blech_mm), mm(a)),
            None => format!("Blech {} mm", mm(self.blech_mm)),
        }
    }
}
pub(crate) struct Suche {
    pub name: String,
    pub jetzt: Kandidat,
    pub auswahl: Auswahl<Kandidat>,
}

fn reihe(basis: &[f64], jetzt: f64) -> Vec<f64> {
    let mut r = basis.to_vec();
    if !r.contains(&jetzt) {
        r.push(jetzt);
        r.sort_by(f64::total_cmp);
    }
    r
}
/// Alle Anschlüsse dieses Stabs in der Reihenfolge ihrer Namen.
pub(crate) fn suchen(
    liste: &Liste,
    s: &System,
    t: &Körper,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Vec<Suche>> {
    let mut alle = vec![];
    for (name, v) in liste.iter().filter(|(_, v)| v.bauteil == t.id) {
        if v.manuell {
            return Err(format!("{name} · Der Anschluss verwendet Schnittgrößen von Hand. Für die Suche auf die Kombinationen des Gebäudelaufs umstellen."));
        }
        let jetzt = Kandidat::neu(v);
        let naehte = match jetzt.naht_mm {
            Some(a) => reihe(&NAEHTE, a).into_iter().map(Some).collect(),
            None => vec![None],
        };
        let mut kandidaten = vec![];
        for b in reihe(&BLECHE, jetzt.blech_mm) {
            for &a in &naehte {
                // Die vorhandene Ausführung bleibt auch mit verschiedenen
                // Nahtdicken unverändert im Suchbereich.
                if (b, a) == (jetzt.blech_mm, jetzt.naht_mm) {
                    kandidaten.push(jetzt.clone());
                    continue;
                }
                let mut n = v.clone();
                n.bleche[0].t_mm = b;
                if let Some(a) = a {
                    for x in &mut n.naehte.linien {
                        x.a_mm = a;
                    }
                }
                kandidaten.push(Kandidat::neu(&n));
            }
        }
        let auswahl = kleinster(kandidaten, Kandidat::name, |k| {
            let mut n = k.v.clone();
            n.bestaetigt = n.schluessel(name, run);
            let r = rechnen(name, &n, t, s, run, Some((m, l)))?;
            let mut b = Befund::default();
            for f in &r.faelle {
                let fall = &f.satz.fall;
                if let Some(x) = &f.schrauben {
                    b.merke(x.grad_schrauben, fall, "Schrauben");
                    b.merke(x.grad_bleche, fall, "Bleche und Lochleibung");
                    b.merke(x.grad_stummel, fall, "T-Stummel");
                }
                if let Some(x) = &f.naht {
                    b.merke(x.ausnutzung, fall, "Kehlnähte");
                }
                b.merke(f.ausnutzung, fall, "Anschluss");
                b.offen.extend(f.offen.iter().cloned());
            }
            b.offen.extend(
                r.offen
                    .into_iter()
                    .filter(|x| !x.starts_with("Synthetische")),
            );
            if n.bleche[0].t_mm != v.bleche[0].t_mm {
                if n.hebel_mm[2] != 0. {
                    b.offen.insert(
                        "Hebelarm zum Stabende mit der neuen Blechdicke abgleichen.".into(),
                    );
                }
                if n.art.schrauben() && n.schrauben.dehnlaenge_mm != 0. {
                    b.offen.insert(
                        "Dehnlänge der Schrauben mit der neuen Blechdicke abgleichen.".into(),
                    );
                }
            }
            if n != *v
                && n.art.schrauben()
                && k.naht_mm != jetzt.naht_mm
                && n.schrauben.stummel[0].ansatz != Ansatz::Offen
            {
                b.offen
                    .insert("Abstand m des T-Stummels mit der neuen Naht abgleichen.".into());
            }
            Ok((json!(n), b))
        });
        alle.push(Suche {
            name: name.clone(),
            jetzt,
            auswahl,
        });
    }
    Ok(alle)
}
