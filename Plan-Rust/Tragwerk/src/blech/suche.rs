//! STR-07 · Blechträgernachweis als zusätzliches Kriterium der Stabsuche.
use super::{rechnen, Eingabe, Liste, System, R};
use crate::{
    bemessung::stahl::Befund,
    fem::{Lauf, Netz},
    system::Körper,
};

/// Ergebnis für das vorhandene Profil. `stahl` enthält die für `run`
/// gebundene Stabeingabe.
pub(crate) fn pruefen(
    e: &Eingabe,
    stahl: &Liste,
    s: &System,
    t: &Körper,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Befund> {
    let mut v = e
        .traeger
        .get(&t.id)
        .ok_or("Blechträger fehlt.")?
        .clone();
    let g = stahl
        .get(&t.id)
        .ok_or("Stabbemessung zum Blechträger fehlt.")?
        .blechwerte(s, t, run)?;
    v.bestaetigt = v.stand(&g, &t.id);
    let r = rechnen(&v, stahl, s, t, run, m, l)?;
    let mut b = Befund::default();
    for k in &r.kombinationen {
        b.merke(
            k.ausnutzung,
            &k.fall,
            &format!("Blechträger · {}", k.massgebend),
        );
        b.offen
            .extend(k.offen.iter().map(|x| format!("Blechträger · {x}")));
    }
    b.offen.extend(
        r.offen
            .iter()
            .filter(|x| !x.starts_with("Synthetische"))
            .map(|x| format!("Blechträger · {x}")),
    );
    Ok(b)
}
