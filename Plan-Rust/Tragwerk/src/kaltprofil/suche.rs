//! STR-07 · Kaltprofil mit dem vorhandenen Nachweis prüfen, einschließlich
//! des Laufs mit wirksamen Steifigkeiten.
use super::{gebrauch, modell, Angriff, Eingabe, Kippen, Lauf, Netz, System, R};
use crate::{bemessung::stahl::Befund, system::Körper};

/// Eingabe nur mit diesem Stab, gebunden an den Lauf, und das Ergebnis.
pub(crate) fn pruefen(
    e: &Eingabe,
    s: &System,
    t: &Körper,
    run: &str,
    m: &Netz,
    l: &Lauf,
    neues_profil: bool,
) -> R<(Eingabe, Befund)> {
    let mut v = e
        .staebe
        .get(&t.id)
        .ok_or("Kaltprofil im Modell ohne Bemessungszuordnung.")?
        .clone();
    if neues_profil && (v.halt.kippen == Kippen::Extern || v.halt.n_tf_kn != 0.) {
        return Err("Mcr oder die Drillknicklast sind für das vorhandene Profil vorgegeben. Für ein anderes Profil neu eintragen.".into());
    }
    if neues_profil && v.torsion.angriff == Angriff::Exzentrisch {
        return Err("Der Lastangriff ist auf das vorhandene Profil bezogen. Für ein anderes Profil neu eintragen.".into());
    }
    let bezug = modell::pruefen(e, t, &v, s, run, m, l)?;
    v.bestaetigt = v.stand(&e.national, &bezug);
    let global = gebrauch::system(e, s, m, l);
    let r = modell::rechnen(e, t, &v, bezug, m, l, &global)?;
    let mut b = Befund::default();
    for f in &r.tragfaehigkeit {
        b.merke(f.eta, &f.fall, f.kriterium);
    }
    b.merke(r.eta, &r.fall, r.kriterium);
    // Der Nachweis trennt selbst zwischen fehlenden Teilen und Hinweisen zum
    // Umfang. Fehlende Teile sperren, Hinweise bleiben sichtbar.
    b.offen.extend(r.unvollstaendig);
    for x in r.offen {
        if x.starts_with("Synthetische") {
            continue;
        }
        if x.starts_with("Mindestens eine GZG-Familie") || x.starts_with("Österreichische") {
            b.offen.insert(x);
        } else {
            b.grenzen.insert(x);
        }
    }
    let mut e = e.clone();
    e.staebe = [(t.id.clone(), v)].into();
    Ok((e, b))
}

#[cfg(test)]
mod tests;
