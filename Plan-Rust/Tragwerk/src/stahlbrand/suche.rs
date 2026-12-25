//! STR-07 · Brandnachweis für ein anderes Profil mit den Schnittgrößen des
//! bestätigten Laufs. Erwärmung und Grenzen rechnet das vorhandene Verfahren.
use super::{belegt, schnitt, tragfaehigkeit::Haltung, Eingabe, R};
use crate::{
    bemessung::stahl::Befund,
    fem::{Lauf, Netz},
    system::{Körper, System},
};
use std::collections::BTreeSet;

pub(crate) struct Vorlage<'a> {
    v: &'a Eingabe,
    s: &'a System,
    alt: &'a Körper,
    zuordnungen: R<Vec<schnitt::Zuordnung>>,
}
impl<'a> Vorlage<'a> {
    pub fn neu(v: &'a Eingabe, s: &'a System, alt: &'a Körper, m: &Netz, l: &Lauf) -> R<Self> {
        if v.szenarien.iter().any(|z| z.kombination.manuell) {
            return Err("Der Brandnachweis verwendet Schnittgrößen von Hand. Für die Suche auf die Brandkombinationen des Gebäudelaufs umstellen.".into());
        }
        Ok(Self {
            v,
            s,
            alt,
            zuordnungen: schnitt::aus_modell(alt, s, Some((m, l))),
        })
    }
    /// Der Zeitverlauf ist erst erfüllt, wenn bis zur geforderten Dauer kein
    /// Kriterium verletzt ist.
    pub fn pruefen(&self, neu: &Körper) -> R<Befund> {
        let v = self.v;
        let gleich = neu.stahlprofil == self.alt.stahlprofil
            && neu.b == self.alt.b
            && neu.h == self.alt.h;
        let lagerungen = || {
            v.szenarien
                .iter()
                .flat_map(|z| std::iter::once(&z.lagerung).chain(z.je_fall.values()))
        };
        if !gleich && lagerungen().any(|l| l.kippen == Haltung::Extern) {
            return Err("Mcr im Brandfall ist für das vorhandene Profil vorgegeben. Für ein anderes Profil die Lagerung im Brandfall neu eintragen.".into());
        }
        if !gleich && lagerungen().any(|l| l.kippen == Haltung::Gabel && l.zg_mm != 0.) {
            return Err("Die Lasthöhe im Brandfall gilt für das vorhandene Profil. Für ein anderes Profil neu festlegen.".into());
        }
        let m = v.modell(self.s, neu)?;
        let mut b = Befund::default();
        let mut namen = BTreeSet::new();
        for z in &v.szenarien {
            let id = z.kombination.ad.trim();
            if !namen.insert(id) {
                return Err(format!(
                    "Ereignis {id} doppelt. Je Brand eine eindeutige Ad-Kennung wählen."
                ));
            }
            let e = z
                .rechnen(v, &m, self.s, &self.zuordnungen)
                .map_err(|x| format!("Brand · {id} · {x}"))?;
            for x in e.offen {
                // Mit Beleg ist die Erwärmungsrate beurteilt und nur zu nennen.
                if x.starts_with("Erwärmung in gleitenden Minuten") && belegt(&z.heizrate_beleg) {
                    b.grenzen.insert(format!("Brand · {x}"));
                } else {
                    b.offen.insert(format!("Brand · {id} · {x}"));
                }
            }
            let hoechste = e
                .temperatur
                .minuten
                .iter()
                .map(|p| p.stahl_c)
                .fold(20., f64::max);
            for f in e.faelle {
                let fall = &f.schnitt.fall;
                if let Some(g) = f.massgebend {
                    b.merke(
                        g.grenze.ausnutzung,
                        fall,
                        &format!("Brand · {}", g.grenze.kriterium),
                    );
                } else if let Some(grenze) = f.klasse4_grenze_c {
                    b.merke(
                        hoechste / grenze,
                        fall,
                        "Brand · Temperaturgrenze der Klasse 4",
                    );
                } else {
                    b.offen
                        .insert(format!("Brand · {fall} · Kein auswertbarer Zeitpunkt."));
                }
                if let Some(g) = f.erste_grenze {
                    b.merke(g.ausnutzung, fall, &format!("Brand · {}", g.kriterium));
                    b.verletzt.insert(format!(
                        "Brand · {} ab {} s bei {:.0} °C überschritten.",
                        g.kriterium, g.zeit_s, g.stahl_c
                    ));
                }
                b.offen
                    .extend(f.offen.into_iter().map(|x| format!("Brand · {fall} · {x}")));
            }
        }
        Ok(b)
    }
}
