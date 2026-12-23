//! Ordnet ein, warum ein Bauteil kein ausreichendes Auflager hat, und nennt
//! die Stelle.
use super::super::bauteile::{Art, Bauteil, Form, Hinweis};
use super::super::geometrie::{abstand, dot, offene, richtung, vereint, Strecke, RAND};
use super::super::kontakt::{Auflager, Bereich, Suche, HOEHENTOLERANZ};
use super::super::zahl;
use super::{schwerpunktlage, Befund, Befundart, LUECKE};
use crate::kern::Pt;

/// Ein Tragteil bei der Prüfung.
pub(super) struct Fall<'a> {
    pub suche: &'a Suche<'a>,
    pub i: usize,
    pub t: &'a Bauteil,
    pub bereich: &'a Bereich,
    pub auflager: &'a [Auflager],
    pub weite: f64,
}

impl Fall<'_> {
    fn befund(&self, art: Befundart, ort: Pt, text: String) -> Befund {
        Befund {
            nr: 0,
            art,
            teil: self.i,
            ebene: self.t.ebene,
            ort,
            z: self.t.fuss.0,
            laenge: None,
            versatz: None,
            andere: Vec::new(),
            text,
        }
    }
    fn strecken(&self, auch_ungeklaerte: bool) -> Vec<Strecke> {
        self.auflager
            .iter()
            .filter(|a| auch_ungeklaerte || self.suche.teil(a.teil).geklaert)
            .flat_map(|a| a.strecken.iter().copied())
            .collect()
    }
    fn offene_waende(&self) -> Vec<usize> {
        self.auflager
            .iter()
            .map(|a| a.teil)
            .filter(|j| !self.suche.teil(*j).geklaert)
            .collect()
    }
    fn namen(&self, teile: &[usize]) -> String {
        let mut n: Vec<&str> = teile
            .iter()
            .map(|j| self.suche.teil(*j).titel.as_str())
            .collect();
        n.dedup();
        n.join(", ")
    }

    pub fn ungeklaert(&self) -> Vec<Befund> {
        let waende = self.offene_waende();
        let ort = self
            .auflager
            .iter()
            .find(|a| !self.suche.teil(a.teil).geklaert)
            .map_or(self.t.mitte(), |a| a.ort);
        let mut b = self.befund(
            Befundart::Ungeklaert,
            ort,
            format!(
                "{} liegt auf {}. Ob diese Wand trägt, ist nicht angegeben.",
                self.t.titel,
                self.namen(&waende)
            ),
        );
        b.andere = waende;
        vec![b]
    }

    pub fn unterbrochen(&self) -> Vec<Befund> {
        match self.t.form {
            Form::Punkt(p) => vec![self.stelle(p, "")],
            Form::Linie { .. } if self.t.art.stab() => self.stab(),
            Form::Linie { .. } => self.linie(),
            Form::Flaeche { mitte, .. } => vec![self.decke(mitte)],
        }
    }

    /// Wand oder Dachkante: je Stück ohne Auflager ein Befund.
    fn linie(&self) -> Vec<Befund> {
        let l = self.t.laenge();
        let mut out: Vec<Befund> = offene(l, &self.strecken(true), LUECKE)
            .into_iter()
            .map(|(von, bis)| {
                let mitte = self.t.punkt((von + bis) * 0.5);
                let wo = format!(" auf {} m von {} m Länge", zahl(bis - von, 2), zahl(l, 2));
                let mut b = self.stelle(mitte, &wo);
                b.laenge = Some(bis - von);
                b
            })
            .collect();
        if !self.offene_waende().is_empty() {
            out.extend(self.ungeklaert());
        }
        out
    }

    fn stab(&self) -> Vec<Befund> {
        let l = self.t.laenge();
        let v = vereint(self.strecken(true), LUECKE);
        let (Some(erstes), Some(letztes)) = (v.first(), v.last()) else {
            return [0., l]
                .map(|s| self.stelle(self.t.punkt(s), " am Ende"))
                .into();
        };
        let mitte = l * 0.5;
        if v.len() >= 2 || erstes.1 - erstes.0 >= mitte - LUECKE {
            // Genug Auflager, aber alle vor oder hinter der Mitte.
            let (station, frei) = if letztes.1 < mitte {
                (l, l - letztes.1)
            } else {
                (0., erstes.0)
            };
            let mut b = self.befund(
                Befundart::Einseitig,
                self.t.punkt(station),
                format!(
                    "{} liegt nur auf einer Seite seiner Mitte auf und kragt {} m aus.",
                    self.t.titel,
                    zahl(frei, 2)
                ),
            );
            b.versatz = Some(frei);
            return vec![b];
        }
        [(0., erstes.0), (l, l - letztes.1)]
            .into_iter()
            .filter(|(_, frei)| *frei > LUECKE)
            .map(|(s, _)| self.stelle(self.t.punkt(s), " am Ende"))
            .collect()
    }

    fn decke(&self, mitte: Pt) -> Befund {
        match schwerpunktlage(mitte, self.auflager.iter()) {
            Some(d) => {
                let mut b = self.befund(
                    Befundart::Einseitig,
                    mitte,
                    format!(
                        "Der Schwerpunkt von {} liegt {} m außerhalb der Auflager.",
                        self.t.titel,
                        zahl(-d, 2)
                    ),
                );
                b.versatz = Some(-d);
                b
            }
            None if self.suche.unterste(self.t.unten) => self.befund(
                Befundart::Gruendung,
                mitte,
                format!(
                    "{} ist nicht als Bodenplatte der Gründung zugeordnet und hat kein Fundament.",
                    self.t.titel
                ),
            ),
            None => self.befund(
                Befundart::Fehlt,
                mitte,
                format!("Unter {} liegt kein tragendes Bauteil.", self.t.titel),
            ),
        }
    }

    /// Nächstes Auflager in passender Höhe, das `p` nicht trifft.
    fn versetzt(&self, p: Pt) -> Option<(usize, f64)> {
        (0..self.suche.m.teile.len())
            .filter(|&j| self.suche.hoehe_passt(self.i, j, self.bereich))
            .filter(|j| self.auflager.iter().all(|a| a.teil != *j))
            .map(|j| (j, abstand(&self.suche.teil(j).kontur, p)))
            // Zwei Stabenden am selben Punkt liegen nicht daneben.
            .filter(|(_, d)| *d > RAND && *d <= self.weite)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Auflager genau unter `p`, das zu tief endet.
    fn zu_tief(&self, p: Pt) -> Option<(usize, f64)> {
        let teile = &self.suche.m.teile;
        (0..teile.len())
            .filter(|&j| {
                let s = &teile[j];
                j != self.i
                    && matches!(
                        s.art,
                        Art::Wand | Art::Stuetze | Art::Traeger | Art::Fundament
                    )
                    && s.oben < self.bereich.von - HOEHENTOLERANZ
                    && abstand(&s.kontur, p) <= 0.
            })
            .map(|j| (j, self.bereich.von - teile[j].oben))
            .filter(|(_, d)| *d <= self.weite)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Eine Stelle ohne Auflager einordnen.
    fn stelle(&self, p: Pt, wo: &str) -> Befund {
        let t = self.t;
        if let Some((j, d)) = self.versetzt(p) {
            let mut b = self.befund(
                Befundart::Versetzt,
                p,
                format!(
                    "{}{wo}: {} liegt {} m daneben.",
                    t.titel,
                    self.suche.teil(j).titel,
                    zahl(d, 2)
                ),
            );
            b.versatz = Some(d);
            b.andere = vec![j];
            return b;
        }
        if let Some((j, d)) = self.zu_tief(p) {
            let mut b = self.befund(
                Befundart::Hoehenluecke,
                p,
                format!(
                    "{}{wo}: {} endet {} m zu tief.",
                    t.titel,
                    self.suche.teil(j).titel,
                    zahl(d, 2)
                ),
            );
            b.versatz = Some(d);
            b.andere = vec![j];
            return b;
        }
        if self.suche.unterste(self.bereich.von) {
            return self.befund(
                Befundart::Gruendung,
                p,
                format!("{}{wo}: Darunter ist keine Gründung zugeordnet.", t.titel),
            );
        }
        if let Some(n) = self.bereich.platten.first() {
            return self.befund(
                Befundart::OhneUnterzug,
                p,
                format!(
                    "{} steht{wo} auf {}. Darunter liegt weder Träger noch tragende Wand oder Stütze.",
                    t.titel, self.suche.m.platten[*n].titel
                ),
            );
        }
        self.befund(
            Befundart::Fehlt,
            p,
            format!("{}{wo}: Darunter liegt kein tragendes Bauteil.", t.titel),
        )
    }

    pub fn naechstes_einer_stuetze(&self) -> Option<f64> {
        match self.t.form {
            Form::Punkt(p) if self.auflager.is_empty() => self.versetzt(p).map(|(_, d)| d),
            _ => None,
        }
    }

    /// Stellen, die Beachtung brauchen, obwohl das Auflager genügt.
    pub fn hinweise(&self, out: &mut Vec<Hinweis>) {
        let t = self.t;
        let mut neu = |text: String, ort: Pt| {
            out.push(Hinweis {
                text,
                ebene: t.ebene,
                ort: Some(ort),
                ziel: t.ziel,
            })
        };
        if t.art == Art::Traeger {
            let v = vereint(self.strecken(false), LUECKE);
            if let (Some(erstes), Some(letztes)) = (v.first(), v.last()) {
                let l = t.laenge();
                for (station, frei) in [(0., erstes.0), (l, l - letztes.1)] {
                    if frei > LUECKE {
                        neu(
                            format!("{} kragt am Ende {} m aus.", t.titel, zahl(frei, 2)),
                            t.punkt(station),
                        );
                    }
                }
            }
        }
        if !matches!(t.art, Art::Traeger | Art::Stuetze) {
            return;
        }
        // Einzelne Last über einer Tür oder einem Fenster der Wand darunter.
        for a in self.auflager {
            let s = self.suche.teil(a.teil);
            let Form::Linie {
                a: anfang, b: ende, ..
            } = s.form
            else {
                continue;
            };
            let u = richtung(anfang, ende);
            let station = dot(a.ort - anfang, u);
            for (id, von, bis) in &s.oeffnungen {
                if station > *von && station < *bis {
                    neu(
                        format!(
                            "{} liegt über Öffnung {id} in {}. Der Sturz ist nicht geprüft.",
                            t.titel, s.titel
                        ),
                        a.ort,
                    );
                }
            }
        }
    }
}
