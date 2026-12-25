//! STR-07 · Aluminiumstab mit dem vorhandenen Nachweis prüfen.
use super::{Eingabe, System, R};
use crate::{
    bemessung::stahl::Befund,
    fem::{Lauf, Netz},
};

/// Eingabe nur mit diesem Stab, gebunden an `run`, und das Ergebnis.
pub(crate) fn pruefen(
    e: &Eingabe,
    s: &System,
    id: &str,
    run: &str,
    m: &Netz,
    l: &Lauf,
    neues_profil: bool,
) -> R<(Eingabe, Befund)> {
    let mut e = e.clone();
    e.staebe.retain(|x| x.id == id);
    let mut stab = e.staebe.first().ok_or("Aluminiumstab fehlt.")?.clone();
    if neues_profil && !stab.gehalten && stab.mcr > 0. {
        return Err(
            "Mcr ist für das vorhandene Profil vorgegeben. Für ein anderes Profil neu eintragen."
                .into(),
        );
    }
    if neues_profil && !stab.naehte.is_empty() {
        return Err("Nahtlage und Partnerdicken gelten für das vorhandene Profil. Für ein anderes Profil neu eintragen.".into());
    }
    stab.stand = stab.key(&e, run);
    // Der Nachweis sucht den Stab in der Liste, daher zuerst eintragen.
    e.staebe = vec![stab.clone()];
    let r = stab.rechnen(&e, s, run, Some((m, l)))?;
    let mut b = Befund::default();
    for c in r["cases"].as_array().into_iter().flatten() {
        b.merke(
            c["eta"].as_f64().unwrap_or(f64::NAN),
            c["combination"]["case"].as_str().unwrap_or("–"),
            if c["combination"]["kind"] == "ULS_STR" {
                "Querschnitt und Stabilität · EN 1999-1-1, 6.2 und 6.3"
            } else {
                "Gebrauchstauglichkeit"
            },
        );
    }
    if let Some(x) = r["additionalCheck"].as_str() {
        b.offen.insert(x.into());
    }
    Ok((e, b))
}
/// Gibt es für diesen Stab Aluminiumangaben?
pub(crate) fn hat(e: &Eingabe, id: &str) -> bool {
    e.staebe.iter().any(|x| x.id == id)
}
