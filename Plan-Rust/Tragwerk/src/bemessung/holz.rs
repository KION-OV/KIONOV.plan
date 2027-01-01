//! STR-07: Balken, Sparren, Stützen, Brettsperrholz, Holztafeln und Anschlüsse.
//!
//! Hier wird nur gesucht. Jeder Kandidat durchläuft die vorhandenen Nachweise
//! der Holzmodule. Deren offene Punkte sperren den Vorschlag. Ausgenommen sind
//! allgemeine Hinweise ohne fehlende Angabe, sie stehen bei den Quellen.
use super::{Angabe, Auftrag, Vorschlag};
use crate::{
    bilanz::Rolle,
    entwurf::Stand,
    system::{Körper, R},
};
use serde_json::Value;
use std::collections::BTreeSet;

mod decke;
mod platte;
mod stab;
mod tafel;

/// Ergebnis eines vorhandenen Nachweises für genau einen Kandidaten.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Urteil {
    pub eta: f64,
    pub fall: String,
    pub regel: String,
    pub offen: BTreeSet<String>,
    pub hinweise: BTreeSet<String>,
}
impl Urteil {
    /// `hinweise` nennt Textteile, die keine fehlende Angabe bezeichnen. Jeder
    /// andere Text bleibt offen. Ein geänderter Wortlaut sperrt also zunächst.
    pub fn neu(
        eta: f64,
        fall: &str,
        regel: &str,
        punkte: impl IntoIterator<Item = String>,
        hinweise: &[&str],
    ) -> Self {
        let (hinweise, offen) = punkte
            .into_iter()
            .partition(|x| hinweise.iter().any(|h| x.contains(h)));
        Self {
            eta,
            fall: fall.into(),
            regel: regel.into(),
            offen,
            hinweise,
        }
    }
    /// Aus der Ausgabe der Platten- und Wandnachweise.
    pub fn lesen(v: &Value, hinweise: &[&str]) -> R<Self> {
        let eta = v["eta"].as_f64().ok_or("Nachweis ohne Ausnutzung.")?;
        let stelle = v["governing"].as_str().unwrap_or_default();
        let (fall, regel) = stelle.split_once(" · ").unwrap_or(("", stelle));
        let punkte = v["open"]
            .as_array()
            .ok_or("Nachweis ohne Liste der offenen Punkte.")?
            .iter()
            .filter_map(|x| x.as_str().map(str::to_owned));
        Ok(Self::neu(eta, fall, regel, punkte, hinweise))
    }
    pub fn traegt(&self) -> bool {
        (0. ..=1.).contains(&self.eta)
    }
    pub fn dazu(&mut self, x: Self) {
        if x.eta > self.eta || x.eta.is_nan() {
            self.eta = x.eta;
            self.fall = x.fall;
            self.regel = x.regel;
        }
        self.offen.extend(x.offen);
        self.hinweise.extend(x.hinweise);
    }
}

pub(crate) struct Suchlauf<T> {
    pub fund: Option<(T, Urteil)>,
    /// Warum der zuletzt geprüfte Kandidat nicht genügt.
    pub grund: String,
    pub geprueft: usize,
}
/// Erster Kandidat, der ohne offene Punkte trägt. Gibt es nur tragende
/// Kandidaten mit offenen Punkten, gilt der mit den wenigsten. Nach dem ersten
/// davon folgen höchstens `weitere` Versuche.
pub(crate) fn erster<T>(
    kandidaten: impl IntoIterator<Item = T>,
    weitere: usize,
    mut pruefen: impl FnMut(&T) -> R<Urteil>,
) -> Suchlauf<T> {
    let mut z = Suchlauf {
        fund: None,
        grund: String::new(),
        geprueft: 0,
    };
    let mut rest = weitere;
    for k in kandidaten {
        if z.fund.is_some() {
            if rest == 0 {
                break;
            }
            rest -= 1;
        }
        z.geprueft += 1;
        match pruefen(&k) {
            Err(e) => z.grund = e,
            Ok(u) if !u.traegt() => z.grund = format!("{} · η = {:.3}", u.regel, u.eta),
            Ok(u) if u.offen.is_empty() => {
                z.fund = Some((k, u));
                break;
            }
            Ok(u) => {
                if z.fund
                    .as_ref()
                    .is_none_or(|(_, alt)| u.offen.len() < alt.offen.len())
                {
                    z.fund = Some((k, u));
                }
            }
        }
    }
    z
}

pub(crate) fn zahl(x: f64) -> String {
    format!("{}", (x * 100.).round() / 100.)
}
pub(crate) fn angabe(
    name: impl Into<String>,
    vorher: impl Into<String>,
    nachher: impl Into<String>,
    einheit: &str,
    im_modell: bool,
) -> Angabe {
    Angabe {
        name: name.into(),
        vorher: vorher.into(),
        nachher: nachher.into(),
        einheit: einheit.into(),
        im_modell,
    }
}
/// Übernimmt Ausnutzung, maßgebende Stelle, Hinweise und offene Punkte.
fn eintragen(v: &mut Vorschlag, u: Urteil) {
    v.ausnutzung = Some(u.eta);
    v.massgebend = Some((u.fall, u.regel));
    v.offen.extend(u.offen);
    v.quellen
        .extend(u.hinweise.into_iter().map(|x| format!("Hinweis · {x}")));
}

/// Holz ist nur nach eindeutigem Material des Modells zuständig. C-Klassen, die
/// es auch bei Beton gibt, reichen allein nicht aus.
fn hoelzern(material: &str) -> bool {
    let m = material.to_lowercase();
    if ["beton", "zement", "faser", "wolle"]
        .iter()
        .any(|x| m.contains(x))
    {
        return false;
    }
    if m.contains("holz") || m.contains("laminated timber") {
        return true;
    }
    m.split(|c: char| !c.is_alphanumeric()).any(|w| {
        matches!(
            w,
            "bsh" | "kvh" | "bsp" | "clt" | "klh" | "c14" | "c18" | "c22" | "c24" | "c24m" | "c27"
        ) || w
            .strip_prefix("gl")
            .is_some_and(|x| x.starts_with(|c: char| c.is_ascii_digit()))
    })
}
/// Im Prüfplan verlangte Holznachweise ohne Eingabe im Fachstand.
fn verlangt(stand: &Stand, id: &str) -> Vec<String> {
    let Some(v) = stand.pruefplan.get(id) else {
        return Vec::new();
    };
    let pflicht = |nr| v.verlangt(nr);
    let details = stand.holzdetails.as_ref();
    let decke = stand.holzdecke.as_ref();
    [
        (
            11,
            "Anschlussnachweis",
            stand.holzanschluss.values().any(|a| a.stabkennung() == id),
        ),
        (
            15,
            "Brandschutznachweis",
            stand.holzbrand.contains_key(id)
                || stand
                    .brettsperrholz
                    .as_ref()
                    .is_some_and(|e| e.hat_brandvergleich(id)),
        ),
        (
            20,
            "Nachweis der Holzdetails",
            details.is_some_and(|d| d.hat(id)),
        ),
        (
            23,
            "Deckennachweis",
            decke.is_some_and(|d| !d.decken(id).is_empty()),
        ),
    ]
    .into_iter()
    .filter(|(nr, _, da)| pflicht(*nr) && !da)
    .map(|(nr, name, _)| {
        format!("{name} (Nr. {nr}) ist im Prüfplan verlangt. Die Angaben dazu fehlen.")
    })
    .collect()
}

/// Arbeitskopie, deren Eingaben an diesen Lauf gebunden sind. Die Suche liest
/// sie nur, im Fachstand entsteht dadurch keine Bestätigung. `false`, wenn eine
/// Eingabe für diesen Lauf nicht bestätigt war.
fn gebunden(a: &Auftrag, id: &str) -> (Stand, bool) {
    let mut f = a.stand.clone();
    let run = a.run;
    let mut ok = true;
    let decken = f.holzdecke.as_ref().map(|d| d.decken(id));
    let decken = decken.unwrap_or_default();
    let mut staebe = BTreeSet::from([id.to_string()]);
    for d in &decken {
        staebe.extend(f.holzdecke.iter().flat_map(|v| v.staebe(d)));
    }
    for id in &staebe {
        if let Some(v) = f.holzbau.get_mut(id) {
            ok &= v.zeichnen(id, run);
        }
        if let Some(v) = f.holzbrand.get_mut(id) {
            ok &= v.zeichnen(id, run);
        }
        for (k, v) in &mut f.holzanschluss {
            if v.stabkennung() == *id {
                ok &= v.zeichnen(k, run);
            }
        }
        if let Some(v) = f.holzdetails.as_mut().filter(|v| v.hat(id)) {
            // Ein Fehler der Grundlage erscheint im Nachweis Holzbau mit Grund.
            ok &= v.zeichnen(id, &f.holzbau, &f.system, run).unwrap_or(false);
        }
    }
    if let Some(v) = &mut f.holzdecke {
        for d in &decken {
            ok &= v.zeichnen(d, &f.holzbau, run);
        }
    }
    if let Some(v) = &mut f.holztafel {
        ok &= v.zeichnen(id, run);
    }
    if let Some(v) = &mut f.brettsperrholz {
        ok &= v.zeichnen(id, run);
    }
    (f, ok)
}

pub(crate) fn suchen(a: &Auftrag, t: &Körper) -> R<Option<Vorschlag>> {
    let id = t.id.as_str();
    let (f, bestaetigt) = gebunden(a, id);
    let f = &f;
    let a = &Auftrag { stand: f, ..*a };
    let wand = f.holztafel.as_ref().filter(|e| e.ids().any(|x| x == id));
    let clt = f.brettsperrholz.as_ref();
    let mut v = if let Some(e) = wand {
        tafel::suchen(a, t, e)
    } else if let Some(e) = clt.filter(|e| e.ids().any(|x| x == id)) {
        platte::suchen(a, t, e)
    } else if f.system.schichtplatten.contains_key(id) {
        Vorschlag::offen(
            t,
            31,
            "Eingaben im Nachweis Brettsperrholz fehlen. Nutzungsklasse, Einwirkungsdauer, Grenzen und Belege ergänzen.",
        )
    } else if f.holzbau.contains_key(id) {
        let decken = f.holzdecke.as_ref().map(|d| d.decken(id));
        match decken.unwrap_or_default().as_slice() {
            [] => stab::suchen(a, t),
            [d] => decke::suchen(a, t, d),
            _ => Vorschlag::offen(
                t,
                23,
                "Der Balken ist mehreren Decken zugeordnet. Eine eindeutige Zuordnung festlegen.",
            ),
        }
    } else if t.rolle == Rolle::Tragend && hoelzern(&t.material) {
        if t.flaeche {
            Vorschlag::offen(
                t,
                31,
                "Eingaben im Nachweis Brettsperrholz oder Holztafel fehlen. Bauart, Nutzungsklasse und Belege ergänzen.",
            )
        } else {
            Vorschlag::offen(
                t,
                7,
                "Eingaben im Nachweis Holzbau fehlen. Festigkeitsklasse, Nutzungsklasse, Einwirkungsdauer, Lagerung und Belege ergänzen.",
            )
        }
    } else {
        return Ok(None);
    };
    v.offen.extend(verlangt(f, id));
    if !bestaetigt {
        v.quellen.push("Hinweis · Eingaben zu diesem Bauteil sind für diesen Lauf nicht bestätigt. Vor dem Nachweis prüfen und bestätigen.".into());
    }
    Ok(Some(v))
}

/// Rechnet das Tragwerk des Fachstands und sucht für ein Bauteil.
#[cfg(test)]
pub(crate) fn vorschlag(stand: &Stand, plan: &crate::plan::Plan, id: &str) -> Vorschlag {
    let netz = stand.system.netz(plan).unwrap();
    let lauf = crate::fem::rechnen(&netz, false).unwrap();
    let a = Auftrag {
        stand,
        run: &stand.system.bestaetigt,
        netz: &netz,
        lauf: &lauf,
    };
    let t = stand.system.teile.iter().find(|t| t.id == id).unwrap();
    suchen(&a, t).unwrap().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urteil(eta: f64, offen: &[&str]) -> Urteil {
        let offen = offen.iter().map(|x| x.to_string());
        Urteil::neu(eta, "F", "R", offen, &["Hinweis"])
    }

    #[test]
    fn suche_endet_beim_ersten_vollstaendigen_kandidaten() {
        let mut gerufen = 0;
        let z = erster([1.4, 0.9, 0.8, 0.7], 5, |x| {
            gerufen += 1;
            Ok(urteil(
                *x,
                if *x == 0.9 {
                    &["Angabe fehlt"]
                } else {
                    &["Hinweis"]
                },
            ))
        });
        assert_eq!((z.fund.unwrap().0, z.geprueft, gerufen), (0.8, 3, 3));
        // Ohne vollständigen Kandidaten bleibt der erste tragende mit Sperre.
        let z = erster([1.4, 0.9, 0.8, 0.7], 1, |x| {
            Ok(urteil(*x, &["Angabe fehlt"]))
        });
        let (k, u) = z.fund.unwrap();
        assert_eq!((k, z.geprueft, u.offen.len()), (0.9, 3, 1));
        let z = erster([1.4, f64::NAN], 1, |x| Ok(urteil(*x, &[])));
        assert!(z.fund.is_none() && z.geprueft == 2);
        let z = erster([1.], 1, |_| Err("Reihe zu Ende".into()));
        assert!(z.fund.is_none() && z.grund == "Reihe zu Ende");
    }

    #[test]
    fn zustaendig_nur_fuer_eindeutiges_holz() {
        for m in [
            "C24 · Prüfkörper",
            "GL24h",
            "KVH",
            "BSH",
            "KLH 5s 140 DL",
            "Brettsperrholz",
        ] {
            assert!(hoelzern(m), "{m}");
        }
        for m in [
            "C25/30",
            "C20/25",
            "C30/37",
            "S235",
            "Holzbeton",
            "Holzfaser",
            "Glas",
            "",
        ] {
            assert!(!hoelzern(m), "{m}");
        }
    }
}
