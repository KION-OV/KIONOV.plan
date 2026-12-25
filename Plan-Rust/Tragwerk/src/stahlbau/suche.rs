//! STR-07 · Ein anderes Profil mit den Schnittgrößen des bestätigten Laufs
//! prüfen. Alle Nachweise laufen über die vorhandenen Funktionen des Moduls.
use super::{
    gebrauch::{Bezug, Gebrauch},
    stabilitaet::{Haltung, Kippen},
    Eingabe, Modell, Tragfaehigkeit, GZG,
};
use crate::{
    bemessung::stahl::Befund,
    fem::{Lauf, Netz},
    stabschnitt,
    system::{Körper, System, R},
};
use std::collections::BTreeSet;

/// Schnittgrößen und Verformungen des vorhandenen Stabs, einmal gelesen.
pub(crate) struct Vorlage<'a> {
    v: &'a Eingabe,
    s: &'a System,
    alt: &'a Körper,
    run: &'a str,
    modell: Modell<'a>,
    str_faelle: Vec<stabschnitt::Fall>,
    wege: Vec<Gebrauch>,
    offen: BTreeSet<String>,
}

impl<'a> Vorlage<'a> {
    pub fn neu(
        v: &'a Eingabe,
        s: &'a System,
        alt: &'a Körper,
        run: &'a str,
        m: &Netz,
        l: &Lauf,
    ) -> R<Self> {
        if v.manuell {
            return Err("Der Stahlnachweis verwendet Schnittgrößen von Hand. Für die Suche auf die Kombinationen des Gebäudelaufs umstellen.".into());
        }
        let modell = v.modell(s, alt)?;
        if m.iteration.is_some() || !l.faelle.iter().all(|f| f.schritte.is_empty()) {
            return Err(
                "Stabnachweis und System nach Theorie II. Ordnung getrennt behandeln.".into(),
            );
        }
        if m.querschnitte.get(&alt.id) != Some(&alt.stabwerte()?)
            || m.material.get(&alt.id) != Some(&[alt.e_gpa * 1e6, alt.nu.unwrap_or_default()])
        {
            return Err("Die Steifigkeitswerte im Rechenlauf passen nicht zum Stahlprofil.".into());
        }
        let indices = m
            .staebe
            .iter()
            .enumerate()
            .filter_map(|(i, x)| (x.4 == alt.id).then_some(i))
            .collect::<Vec<_>>();
        let mut str_faelle = vec![];
        let mut wege = vec![];
        let mut vorhanden = [false; 3];
        for (i, c) in stabschnitt::auswerten(alt, m, l, &indices)?
            .cases
            .into_iter()
            .enumerate()
        {
            let familie = m.familie(i);
            if familie == "ULS_STR" {
                str_faelle.push(c);
            } else if let Some(j) = GZG.iter().position(|&a| a == familie) {
                vorhanden[j] = true;
                let f = l.faelle.get(i).ok_or("Lastfall fehlt im Rechenlauf.")?;
                wege.push(Gebrauch::pruefen(
                    &modell, alt, m, f, &c, familie, &v.gzg[j],
                )?);
            }
        }
        if str_faelle.is_empty() {
            return Err("Für diesen Stab liegt keine klassifizierte STR-Kombination vor.".into());
        }
        let mut offen = BTreeSet::new();
        for (i, x) in v.gzg.iter().enumerate() {
            if !vorhanden[i] {
                offen.insert(format!("{} · Kombination fehlt.", GZG[i]));
            } else if !x.aktiv {
                offen.insert(format!(
                    "{} · Durchbiegung ermittelt, Grenzwerte fehlen.",
                    GZG[i]
                ));
            }
        }
        let namen: BTreeSet<_> = str_faelle.iter().map(|c| c.case.as_str()).collect();
        if v.je_fall.keys().any(|k| !namen.contains(k.as_str())) {
            offen.insert("Kippdaten für nicht mehr vorhandene Lastfälle prüfen.".into());
        }
        Ok(Self {
            v,
            s,
            alt,
            run,
            modell,
            str_faelle,
            wege,
            offen,
        })
    }

    /// Eingabe und Ergebnis für denselben Stab mit einem anderen Profil. Die
    /// Eingabe ist an `run` gebunden, weil hier neu gerechnet wird.
    pub fn pruefen(&self, neu: &Körper) -> R<(Eingabe, Befund)> {
        let gleich =
            neu.stahlprofil == self.alt.stahlprofil && neu.b == self.alt.b && neu.h == self.alt.h;
        let mut v = self.v.clone();
        if !gleich {
            for k in std::iter::once(&mut v.kippen).chain(v.je_fall.values_mut()) {
                k.uebertragen(self.alt.h * 1000., neu.h * 1000.)?;
            }
        }
        v.bestaetigt = v.schluessel(self.run, &neu.id);
        let m = v.modell(self.s, neu)?;
        let mut b = Befund {
            offen: self.offen.clone(),
            ..Default::default()
        };
        if m.druckteile.klasse4_berechnet && m.druckteile.rho_steg <= 0.5 {
            b.offen.insert("Für den schlanken Steg den Einfluss des Plattenbeulens auf die globale Steifigkeit nach EN 1993-1-5, 2.2 untersuchen.".into());
        }
        for c in &self.str_faelle {
            let t = Tragfaehigkeit::pruefen(&m, &v, &c.case, &c.samples)?;
            t.merken(&mut b);
        }
        self.wege(&m, gleich, &mut b);
        Ok((v, b))
    }

    /// Bei gleichen Schnittgrößen ist die Krümmung umgekehrt proportional zu
    /// Iy und Iz, die Drillung zum Torsionsträgheitsmoment. Der Weg gegen die
    /// Stabsehne hängt nur davon ab. Alle anderen Bezüge enthalten Wege des
    /// Gebäudes und brauchen einen neuen Lauf.
    fn wege(&self, m: &Modell, gleich: bool, b: &mut Befund) {
        let (alt, neu) = (&self.modell.q, &m.q);
        let [fy, fz, fd] = if gleich {
            [1.; 3]
        } else {
            [
                alt.iz_mm4 / neu.iz_mm4,
                alt.iy_mm4 / neu.iy_mm4,
                alt.j_mm4 / neu.j_mm4,
            ]
        };
        for w in &self.wege {
            if w.ausnutzung.is_none() {
                continue;
            }
            if !gleich && w.bezug != Bezug::Sehne {
                b.offen.insert(format!(
                    "{} · Der Verformungsbezug „{}“ braucht für ein neues Profil einen neuen Gebäudelauf. Profil im Modell ändern und neu rechnen.",
                    w.familie,
                    w.bezug.titel()
                ));
                continue;
            }
            for (name, x, f) in [
                ("Durchbiegung in y", &w.y_mm, fy),
                ("Durchbiegung in z", &w.z_mm, fz),
                ("Verdrehung", &w.verdrehung_mrad, fd),
            ] {
                if let Some(g) = x.grenze {
                    b.merke(
                        x.wert.abs() * f / g,
                        &w.fall,
                        &format!("Gebrauchstauglichkeit · {name}"),
                    );
                }
            }
            if let Some(eta) = w.quer.eta() {
                // Obere Schranke, falls sich beide Richtungen verschieden ändern.
                b.merke(
                    eta * fy.max(fz),
                    &w.fall,
                    "Gebrauchstauglichkeit · Querweg aus beiden Richtungen",
                );
            }
        }
    }
}

impl Kippen {
    /// Kippdaten für eine andere Trägerhöhe. Eine Last am Ober- oder
    /// Untergurt bleibt dort. Werte, die nur für das alte Profil gelten,
    /// lassen sich nicht übertragen.
    fn uebertragen(&mut self, h_alt: f64, h_neu: f64) -> R<()> {
        match self.art {
            Haltung::Extern => Err("Mcr ist für das vorhandene Profil vorgegeben. Für ein anderes Profil den Kippnachweis mit Lagerung und Momentenverlauf eintragen.".into()),
            Haltung::Gabel if self.zg_mm != 0. => {
                if (self.zg_mm.abs() - h_alt / 2.).abs() > 0.1 {
                    return Err("Die Lasthöhe liegt weder im Schubmittelpunkt noch am Gurt. Für ein anderes Profil die Lasthöhe neu festlegen.".into());
                }
                self.zg_mm = self.zg_mm.signum() * h_neu / 2.;
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

impl Tragfaehigkeit {
    fn merken(&self, b: &mut Befund) {
        b.merke(
            self.schnitt.obere_grenze,
            &self.fall,
            "Querschnitt · EN 1993-1-1, 6.2",
        );
        if let Some(s) = &self.stab {
            for (k, name) in [
                (&s.y, "Biegeknicken um y · 6.3.1"),
                (&s.z, "Biegeknicken um z · 6.3.1"),
                (&s.drill, "Drillknicken · 6.3.1"),
            ] {
                if let Some(k) = k {
                    b.merke(k.ausnutzung, &self.fall, name);
                }
            }
            if let Some(k) = &s.kippen {
                b.merke(k.ausnutzung, &self.fall, "Biegedrillknicken · 6.3.2");
            }
            if let Some(k) = &s.interaktion {
                b.merke(k.gl_661, &self.fall, "Druck und Biegung · Gleichung (6.61)");
                b.merke(k.gl_662, &self.fall, "Druck und Biegung · Gleichung (6.62)");
            }
        }
        // Der Gesamtwert des Nachweises gilt, auch wenn hier ein Anteil fehlt.
        b.merke(self.ausnutzung, &self.fall, "Stabnachweis");
        b.offen.extend(self.offen.iter().cloned());
    }
}

impl Eingabe {
    /// Ist diese Eingabe für den Lauf bestätigt?
    pub(crate) fn gilt(&self, run: &str, id: &str) -> bool {
        self.bestaetigt == self.schluessel(run, id)
    }
}

#[cfg(test)]
impl Eingabe {
    pub(crate) fn binden(&mut self, run: &str, id: &str) {
        self.bestaetigt = self.schluessel(run, id);
    }
    pub(crate) fn mcr_vorgeben(&mut self, mcr: f64) {
        self.kippen.art = Haltung::Extern;
        self.kippen.mcr_knm = mcr;
    }
    pub(crate) fn lasthoehe(&mut self, zg_mm: Option<f64>) -> f64 {
        if let Some(z) = zg_mm {
            self.kippen.zg_mm = z;
        }
        self.kippen.zg_mm
    }
    pub(crate) fn ohne_grenzen(&mut self) {
        for g in &mut self.gzg {
            g.aktiv = false;
        }
    }
    /// Verformungsgrenze L/x in allen Kombinationsfamilien.
    pub(crate) fn wegegrenze(&mut self, x: f64) {
        for g in &mut self.gzg {
            (g.y, g.z) = (x, x);
        }
    }
    pub(crate) fn regeln_offen(&mut self) {
        self.regeln = false;
    }
}
