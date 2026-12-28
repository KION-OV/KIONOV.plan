//! LAND-11 · Meldungen in einfacher Sprache: was passiert und was hilft.
use super::*;
use netz::meter;

pub(in super::super) const GRENZEN: &str = "Aus der Geländeform abgeleitet, keine hydraulische Simulation. Zufluss von Nachbargrundstücken, Rückstau und Versickerung unterwegs sind nicht enthalten.";

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Meldung {
    pub urteil: Urteil,
    pub text: String,
    pub rat: Option<&'static str>,
    pub ort: Option<Pt>,
}
fn neu(urteil: Urteil, text: String, rat: &'static str, ort: Option<Pt>) -> Meldung {
    Meldung {
        urteil,
        text,
        rat: (!rat.is_empty()).then_some(rat),
        ort,
    }
}
fn aufzaehlen(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [a] => a.clone(),
        [vorn @ .., letzter] => format!("{} und {letzter}", vorn.join(", ")),
    }
}
/// „der Zufahrt (24,00 m²) und der Grünfläche (40,00 m²)“
fn woher(v: &BTreeMap<Belag, f64>) -> String {
    let teile = v
        .iter()
        .filter(|(_, m2)| **m2 >= KLEIN)
        .map(|(b, m2)| format!("{} ({} m²)", b.von(), meter(*m2)))
        .collect::<Vec<_>>();
    aufzaehlen(&teile)
}
fn beim(p: &V) -> String {
    format!("bei X {} · Y {}", meter(p[0]), meter(p[1]))
}
fn summe(v: &BTreeMap<Belag, f64>) -> f64 {
    v.values().sum()
}
impl Stelle {
    fn titel(&self) -> String {
        match self.art {
            hang::Art::Keller => format!("Kellereingang „{}“", self.name),
            hang::Art::Lichtschacht => format!("Lichtschacht „{}“", self.name),
            _ => format!("Eingang „{}“", self.name),
        }
    }
}
/// Werte je Ziel nebeneinander: vorher und nachher.
pub(in super::super) fn gegenueber(
    alt: &[(String, f64)],
    neu: &[(String, f64)],
) -> Vec<(String, Option<f64>, Option<f64>)> {
    let wert = |v: &[(String, f64)], n: &str| v.iter().find(|z| z.0 == n).map(|z| z.1);
    let nur_alt = alt.iter().filter(|z| wert(neu, &z.0).is_none());
    neu.iter()
        .chain(nur_alt)
        .map(|z| (z.0.clone(), wert(alt, &z.0), wert(neu, &z.0)))
        .collect()
}
impl Stand {
    fn zielname(&self, z: Ziel) -> String {
        match z {
            Ziel::Grenze(i) => format!("Grenze nach {}", self.seite(i)),
            Ziel::Loch => "Aussparung im Gelände".into(),
            Ziel::Oeffnung(i) => self.oeffnungen[i].titel(),
            Ziel::Anlage(k) => {
                let a = &self.anlagen[k];
                format!("{} „{}“", a.art.titel(), a.name)
            }
            Ziel::Senke(_) => "Senken".into(),
        }
    }
    /// Öffnungen und Anlagen stehen immer da, auch wenn nichts ankommt.
    fn je_ziel(&self, werte: impl IntoIterator<Item = (Ziel, f64)>) -> Vec<(String, f64)> {
        let mut v = (0..self.oeffnungen.len())
            .map(Ziel::Oeffnung)
            .chain((0..self.anlagen.len()).map(Ziel::Anlage))
            .map(|z| (self.zielname(z), 0.))
            .collect::<Vec<_>>();
        for (z, w) in werte {
            let name = self.zielname(z);
            match v.iter_mut().find(|q| q.0 == name) {
                Some(q) => q.1 += w,
                None => v.push((name, w)),
            }
        }
        v
    }
    /// Einzugsgebiet je Ziel in m². Zusammen ergeben sie das Gelände ohne Haus.
    pub fn flaechen(&self) -> Vec<(String, f64)> {
        let mut ziele = BTreeMap::<Ziel, f64>::new();
        for s in &self.lauf.stuecke {
            *ziele.entry(s.ziel).or_default() += s.flaeche;
        }
        self.je_ziel(ziele)
    }
    /// Wassermenge je Ziel in m³, nachdem volle Senken übergelaufen sind.
    pub fn volumen(&self, e: &Ereignis) -> Result<Vec<(String, f64)>, Vec<Belag>> {
        let b = self.mengen(e)?;
        let senken = b.senken.iter().enumerate();
        let senken = senken.map(|(i, s)| (Ziel::Senke(i), s.bleibt));
        Ok(self.je_ziel(b.ziele.iter().map(|(z, v)| (*z, *v)).chain(senken)))
    }
    /// Alle Aussagen zum Stand, das Wichtigste zuerst.
    pub fn meldungen(&self, regen: &[Ereignis]) -> Vec<Meldung> {
        let mut m = vec![];
        self.oeffnungen_beurteilen(&mut m);
        self.senken_beurteilen(&mut m);
        self.anlagen_beurteilen(&mut m);
        self.grenzen_beurteilen(&mut m);
        self.angaben_beurteilen(regen, &mut m);
        m.sort_by_key(|x| std::cmp::Reverse(x.urteil));
        m
    }
    fn oeffnungen_beurteilen(&self, m: &mut Vec<Meldung>) {
        for (i, o) in self.oeffnungen.iter().enumerate() {
            let ort = Some(o.ort);
            let zu = self.einzug(Ziel::Oeffnung(i));
            let trocken = summe(&zu) < KLEIN;
            if !trocken {
                m.push(neu(
                    Urteil::Abweichung,
                    format!("Bei Starkregen läuft Wasser von {} zum {}.", woher(&zu), o.titel()),
                    "Das Gefälle vom Haus weg führen, die Schwelle anheben oder davor eine Rinne setzen.",
                    ort,
                ));
            }
            for (k, s) in self.lauf.senken.iter().enumerate() {
                if s.volumen < 0.001 || !matches!(s.ueber, Some((Ziel::Oeffnung(j), _)) if j == i) {
                    continue;
                }
                m.push(neu(
                    Urteil::Abweichung,
                    format!(
                        "Ist Senke {} mit {} m³ voll, läuft das Wasser zum {}.",
                        k + 1,
                        meter(s.volumen),
                        o.titel()
                    ),
                    "In der Senke einen Ablauf setzen oder das Gelände so formen, dass sie vorher an anderer Stelle überläuft.",
                    ort,
                ));
            }
            let vorbei = self.summe(|s| s.beruehrt >> i & 1 == 1 && s.ziel != Ziel::Oeffnung(i));
            if summe(&vorbei) >= KLEIN {
                let absatz = o.oberkante.zip(o.gelaende).map(|(k, z)| k - z);
                let hoch = absatz.filter(|d| *d > 0.).map_or(String::new(), |d| {
                    format!(" Die Schwelle liegt {} m über dem Gelände.", meter(d))
                });
                m.push(neu(
                    Urteil::Offen,
                    format!(
                        "Wasser von {} läuft am {} entlang.{hoch}",
                        woher(&vorbei),
                        o.titel()
                    ),
                    "Wie hoch es dort steht, ist nicht berechnet. Schwelle und Abdichtung fachlich prüfen.",
                    ort,
                ));
            } else if trocken {
                m.push(neu(
                    Urteil::Gut,
                    format!("Zum {} läuft kein Wasser vom Gelände.", o.titel()),
                    "",
                    ort,
                ));
            }
            if o.oberkante.is_none() {
                m.push(neu(
                    Urteil::Offen,
                    format!(
                        "Für {} fehlt die Höhe. Gerechnet wird ohne Schwelle.",
                        o.titel()
                    ),
                    "Unter „Anschlüsse“ die Höhe des Bauteils eintragen.",
                    ort,
                ));
            }
        }
        if self.oeffnungen.is_empty() {
            m.push(neu(
                Urteil::Offen,
                "Es gibt noch keine Eingänge, Kellereingänge oder Lichtschächte im Gelände.".into(),
                "Unter „Anschlüsse“ anlegen, dann prüft das Programm den Zulauf.",
                None,
            ));
        }
        if !self.haus {
            m.push(neu(
                Urteil::Offen,
                "Es gibt noch kein Haus. Das Wasser läuft über seine spätere Fläche hinweg.".into(),
                "",
                None,
            ));
        }
    }
    fn senken_beurteilen(&self, m: &mut Vec<Meldung>) {
        for (k, s) in self.lauf.senken.iter().enumerate() {
            let ort = Some(Pt::new(s.ort[0], s.ort[1]));
            let rat = "Einen Ablauf setzen oder das Gelände auffüllen.";
            let Some((tiefe, (z, _))) = s.tiefe().zip(s.ueber) else {
                let text = format!(
                    "Senke {} {} hat keinen Überlauf. Das Wasser bleibt stehen.",
                    k + 1,
                    beim(&s.ort)
                );
                m.push(neu(Urteil::Abweichung, text, rat, ort));
                continue;
            };
            if s.volumen < 0.01 {
                continue;
            }
            let text = format!(
                "In Senke {} {} sammelt sich Wasser auf {} m², bis {} m tief und {} m³. Bei {} m läuft sie {} über.",
                k + 1,
                beim(&s.ort),
                meter(s.flaeche),
                meter(tiefe),
                meter(s.volumen),
                meter(s.spiegel.unwrap_or(s.ort[2])),
                self.wohin(z)
            );
            m.push(neu(Urteil::Offen, text, rat, ort));
        }
    }
    fn anlagen_beurteilen(&self, m: &mut Vec<Meldung>) {
        for (k, a) in self.anlagen.iter().enumerate() {
            let ort = a.punkte.first().copied();
            let titel = format!("{} „{}“", a.art.titel(), a.name);
            let zu = self.einzug(Ziel::Anlage(k));
            if summe(&zu) < KLEIN {
                m.push(neu(
                    Urteil::Offen,
                    format!("{titel} erreicht kein Wasser vom Gelände."),
                    "Die Anlage in den Fließweg oder an den tiefsten Punkt einer Senke legen.",
                    ort,
                ));
            } else {
                m.push(neu(
                    Urteil::Gut,
                    format!("{titel} nimmt Wasser von {} auf.", woher(&zu)),
                    "",
                    ort,
                ));
            }
            if let (Some(v), Bauform::Mulde | Bauform::Rueckhalt) =
                (self.fasst.get(k).copied().flatten(), a.art)
            {
                let (urteil, text, rat) = if v < 0.01 {
                    (
                        Urteil::Offen,
                        format!("{titel} hat im Gelände noch keine Vertiefung."),
                        "Die Höhenpunkte in der Anlage absenken.",
                    )
                } else {
                    let text =
                        format!("{titel} fasst im Gelände {} m³ bis zum Überlauf.", meter(v));
                    (Urteil::Gut, text, "")
                };
                m.push(neu(urteil, text, rat, ort));
            }
            if a.abgabe.is_none() {
                m.push(neu(
                    Urteil::Offen,
                    format!("Für {titel} ist offen, wohin das Wasser weiterläuft."),
                    "Rückhaltung, Versickerung oder Einleitung wählen.",
                    ort,
                ));
            }
        }
    }
    fn grenzen_beurteilen(&self, m: &mut Vec<Meldung>) {
        let mut seiten = BTreeMap::<&str, f64>::new();
        for s in &self.lauf.stuecke {
            if let Ziel::Grenze(i) = s.ziel {
                *seiten.entry(self.seite(i)).or_default() += s.flaeche;
            }
        }
        for (seite, m2) in seiten.into_iter().filter(|s| s.1 >= KLEIN) {
            m.push(neu(
                Urteil::Offen,
                format!("{} m² entwässern über die Grenze nach {seite}.", meter(m2)),
                "Klären, ob das Wasser dorthin abfließen darf.",
                None,
            ));
        }
    }
    fn angaben_beurteilen(&self, regen: &[Ereignis], m: &mut Vec<Meldung>) {
        if regen.is_empty() {
            m.push(neu(
                Urteil::Offen,
                "Regenspende und Regendauer fehlen. Wassermengen bleiben offen.".into(),
                "Im Bereich Regenwasser mit Quelle eintragen.",
                None,
            ));
        }
        if let Err(offen) = self.wirksam(&self.summe(|_| true)) {
            let namen = offen
                .iter()
                .map(|b| b.titel().to_owned())
                .collect::<Vec<_>>();
            m.push(neu(
                Urteil::Offen,
                format!(
                    "Abflussbeiwert fehlt für {}. Wassermengen bleiben offen.",
                    aufzaehlen(&namen)
                ),
                "Den Wert aus dem geltenden Regelwerk oder vom Hersteller mit Quelle eintragen.",
                None,
            ));
        }
    }
}
