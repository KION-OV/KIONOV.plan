//! Der Vergleich folgt einer stabilen Raum-ID. Zeitangaben sind die UTC-Enden
//! der berechneten Stunden. Auswahl und Cursor sind reiner Fensterzustand.
use super::{grid, paar, Daten, Lang, Liste};
use bp::engine::energy::{Energy, ZoneHour};
use bp::weather::Hour;
use eframe::egui::{self, Ui};

mod verlauf;

/// Auch bei gleichen Raumnamen muss das Ziel in jeder Variante eindeutig sein.
fn einzig<'a>(ids: impl Iterator<Item = &'a str>, id: &str) -> Option<usize> {
    if id.trim().is_empty() {
        return None;
    }
    let mut treffer = ids.enumerate().filter(|(_, s)| *s == id);
    let (i, _) = treffer.next()?;
    treffer.next().is_none().then_some(i)
}
pub(super) fn raum(d: &Daten, i: usize) -> Option<usize> {
    let s = &d.studie;
    let z = &s.case().model.zones;
    let id = z.get(s.zone)?.id.as_str();
    einzig(z.iter().map(|q| q.id.as_str()), id)?;
    einzig(
        s.project
            .cases
            .get(i)?
            .model
            .zones
            .iter()
            .map(|q| q.id.as_str()),
        id,
    )
}

/// Die Wetterreihe stammt aus derselben Eingaberevision wie der aktive Lauf.
/// Ein abgeschnittener oder verschobener Verlauf bekommt keine fremden Daten.
pub(super) fn zeitbezug(e: &Energy, w: &[Hour]) -> bool {
    !w.is_empty()
        && w.len() == e.hours
        && w[0].time == e.start
        && w.windows(2)
            .all(|p| p[1].time.timestamp() - p[0].time.timestamp() == 3600)
}
pub(super) fn vergleichbar(d: &Daten) -> bool {
    let s = &d.studie;
    let c = &s.project.cases;
    s.project.site.oriented && c[0].model.revision == c[1].model.revision
}
#[derive(Clone, Copy)]
pub(super) struct Reihe<'a> {
    pub(super) werte: &'a [ZoneHour],
    pub(super) solar: bool,
}
pub(super) fn reihe<'a>(d: &Daten, i: usize, e: &'a Energy) -> Option<Reihe<'a>> {
    let p = &d.studie.project;
    let z = raum(d, i)?;
    let werte = e.zones.get(z)?;
    (e.zones.len() == p.cases[i].model.zones.len()
        && werte.len() == e.hours
        && zeitbezug(e, &p.weather.hours))
    .then_some(Reihe {
        werte,
        solar: e.solar_available,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Messwert {
    Operativ,
    Luft,
    Kuehlen,
    Heizen,
    Solar,
}
impl Messwert {
    const ALLE: [Self; 5] = [
        Self::Operativ,
        Self::Luft,
        Self::Kuehlen,
        Self::Heizen,
        Self::Solar,
    ];
    fn name(self, l: Lang) -> &'static str {
        match self {
            Self::Operativ => l.t("Operativ", "Operante"),
            Self::Luft => l.t("Luft", "Aria"),
            Self::Kuehlen => l.t("Kühlen", "Raffrescamento"),
            Self::Heizen => l.t("Heizen", "Riscaldamento"),
            Self::Solar => l.t("Solar", "Solare"),
        }
    }
    fn einheit(self) -> &'static str {
        match self {
            Self::Luft | Self::Operativ => "°C",
            _ => "kWh",
        }
    }
    fn wert(self, z: &ZoneHour) -> f64 {
        match self {
            Self::Operativ => z.operative,
            Self::Luft => z.air,
            Self::Kuehlen => z.cool,
            Self::Heizen => z.heat,
            Self::Solar => z.solar,
        }
    }
}

#[derive(Clone, Copy)]
struct Auswahl {
    von: usize,
    bis: usize,
    art: Messwert,
}

#[derive(Clone, Copy)]
struct Bilanz {
    spitze: usize,
    tief: f64,
    hoch: f64,
    summe: f64,
}
impl Auswahl {
    fn bilanz(self, r: Reihe<'_>) -> Option<Bilanz> {
        if self.von == 0 || self.von > self.bis || self.art == Messwert::Solar && !r.solar {
            return None;
        }
        let zeiten = r.werte.get(self.von - 1..self.bis)?;
        let mut b = Bilanz {
            spitze: self.von,
            tief: f64::INFINITY,
            hoch: f64::NEG_INFINITY,
            summe: 0.,
        };
        for (i, h) in zeiten.iter().enumerate() {
            let v = self.art.wert(h);
            if !v.is_finite() {
                return None;
            }
            b.summe += v;
            if v > b.hoch {
                b.hoch = v;
                b.spitze = self.von + i;
            }
            b.tief = b.tief.min(v);
        }
        b.summe.is_finite().then_some(b)
    }
    fn tabelle(self, l: Lang, r: Reihe<'_>) -> Liste {
        let mut werte = Liste::default();
        for art in Messwert::ALLE {
            let b = Self { art, ..self }.bilanz(r);
            let name = art.name(l);
            if matches!(art, Messwert::Operativ | Messwert::Luft) {
                werte.wert(
                    format!("{name} · {}", l.t("Mittel", "Media")),
                    art.einheit(),
                    b.map(|x| x.summe / (self.bis - self.von + 1) as f64),
                );
                werte.wert(format!("{name} · Min."), art.einheit(), b.map(|x| x.tief));
            } else {
                werte.wert(
                    format!("{name} · {}", l.t("Summe", "Somma")),
                    art.einheit(),
                    b.map(|x| x.summe),
                );
            }
            werte.wert(format!("{name} · Max."), art.einheit(), b.map(|x| x.hoch));
        }
        werte
    }
}

// Select only complete UTC intervals. A partial input must never be shown
// as a calendar day or an entire summer. A midnight stamp closes the day before.
fn block(w: &[Hour], anfang: &str, ende: &str, n: usize) -> Option<(usize, usize)> {
    let suche = |t: &str| {
        w.binary_search_by(|h| h.time.format("%Y-%m-%d %H").to_string().as_str().cmp(t))
            .ok()
    };
    let a = suche(anfang)?;
    let b = suche(ende)?;
    (a.checked_add(n)? == b + 1).then_some((a + 1, b + 1))
}
fn tag(w: &[Hour], h: &Hour) -> Option<(usize, usize)> {
    let datum = h.middle().date_naive();
    block(
        w,
        &format!("{datum} 01"),
        &format!("{} 00", datum.succ_opt()?),
        24,
    )
}
fn sommer(w: &[Hour], h: &Hour) -> Option<(usize, usize)> {
    let jahr = h.middle().format("%Y").to_string();
    block(
        w,
        &format!("{jahr}-06-01 01"),
        &format!("{jahr}-09-01 00"),
        92 * 24,
    )
}
fn zeit(w: &[Hour], nr: usize) -> String {
    w[nr - 1].time.format("%d.%m.%Y %H:%M").to_string()
}

pub(super) fn anzeigen(
    ui: &mut Ui,
    d: &Daten,
    reihen: [Option<Reihe<'_>>; 2],
    gleich: bool,
) -> Option<usize> {
    let s = &d.studie;
    let sp = s.lang;
    let raum = s.case().model.zones.get(s.zone)?;
    let w = &s.project.weather.hours;
    let n = w.len();
    if n == 0 || reihen.iter().all(Option::is_none) {
        return None;
    }
    let id = ui.make_persistent_id((
        "energie-zeit",
        &s.project.name,
        &raum.id,
        &s.project.weather.digest,
        n,
        w[0].time.timestamp(),
    ));
    let (mut a, mut step) = ui.data(|d| d.get_temp::<(Auswahl, usize)>(id)).unwrap_or((
        Auswahl {
            von: 1,
            bis: n,
            art: Messwert::Operativ,
        },
        1,
    ));
    let datum = tag(w, &w[step - 1]);
    let saison = sommer(w, &w[step - 1]);
    ui.horizontal_wrapped(|ui| {
        ui.strong(&raum.name);
        if ui.button(sp.t("Alle Stunden", "Tutte le ore")).clicked() {
            a.von = 1;
            a.bis = n;
        }
        for (titel, block) in [
            (sp.t("Tag der Stunde", "Giorno selezionato"), datum),
            (sp.t("Juni bis August", "Da giugno ad agosto"), saison),
        ] {
            if ui
                .add_enabled(block.is_some(), egui::Button::new(titel))
                .on_disabled_hover_text(sp.t(
                    "Die Wetterreihe enthält diesen Zeitraum nicht vollständig.",
                    "I dati meteo non coprono l’intero periodo.",
                ))
                .clicked()
            {
                if let Some((von, bis)) = block {
                    a.von = von;
                    a.bis = bis;
                }
            }
        }
        ui.label(sp.t("Von Stunde", "Dall’ora"));
        ui.add(egui::DragValue::new(&mut a.von).range(1..=a.bis));
        ui.label(sp.t("bis", "fino all’ora"));
        ui.add(egui::DragValue::new(&mut a.bis).range(a.von..=n));
    });
    step = step.clamp(a.von, a.bis);
    ui.horizontal_wrapped(|ui| {
        for m in Messwert::ALLE {
            let wahl = ui.selectable_value(&mut a.art, m, m.name(sp));
            let key = egui::Id::new("plan-gepruefter-zeitverlauf");
            if ui.data(|d| d.get_temp::<bool>(key)) == Some(true) {
                ui.data_mut(|d| d.insert_temp(key.with(m as usize), wahl.rect.center()));
            }
        }
        ui.label(format!(
            "{} · {} h · UTC",
            a.art.einheit(),
            a.bis - a.von + 1
        ));
    });
    let b = reihen.map(|q| q.and_then(|r| a.bilanz(r)));
    ui.horizontal_wrapped(|ui| {
        for (j, m) in b.iter().enumerate() {
            let name = ["A", "B"][j];
            let tinte = verlauf::TINTE[j];
            if let Some(m) = m {
                let t = format!(
                    "{name} · Max. {} {} · {}",
                    sp.num(m.hoch, 4),
                    a.art.einheit(),
                    zeit(w, m.spitze)
                );
                if ui
                    .button(egui::RichText::new(t).color(tinte))
                    .on_hover_text(sp.t(
                        "Zur ersten Stunde mit diesem Höchstwert",
                        "Vai alla prima ora con questo valore massimo",
                    ))
                    .clicked()
                {
                    step = m.spitze;
                }
            } else {
                ui.label(format!("{name} · {}", sp.t("offen", "aperto")));
            }
        }
    });
    if reihen.iter().any(Option::is_none) || !gleich {
        ui.small(sp.t("Für die Differenz braucht es zwei aktuelle Reihen für denselben Raum, Modellstand und Wetterzeitraum mit bekannter Nordrichtung.",
            "La differenza richiede due serie aggiornate per lo stesso locale, modello e periodo meteo, con il nord definito."));
    }
    if a.art == Messwert::Solar && b.iter().all(Option::is_none) {
        ui.label(sp.t(
            "Die für solare Gewinne nötigen Strahlungswerte fehlen.",
            "Mancano i dati di irraggiamento per gli apporti solari.",
        ));
    }
    verlauf::zeichnen(ui, sp, w, a, reihen, b, &mut step);
    let key = egui::Id::new("plan-gepruefter-zeitverlauf");
    if ui.data(|d| d.get_temp::<bool>(key)) == Some(true) {
        let bereit = gleich && b.iter().all(Option::is_some);
        ui.data_mut(|d| {
            d.insert_temp(key.with("sichtbar"), (a.art as usize, a.von, a.bis, bereit))
        });
    }
    ui.small(sp.t("A durchgezogen · B gestrichelt · Stundenende UTC. Im Diagramm klicken oder ziehen. Maxima beziehen sich jeweils auf die ausgewählten Stunden.",
                  "A continua · B tratteggiata · Fine ora UTC. Fai clic o trascina nel grafico. I massimi si riferiscono alle ore selezionate."));
    ui.collapsing(
        sp.t(
            "Summen und Temperaturen im Zeitraum",
            "Totali e temperature nel periodo",
        ),
        |ui| {
            let [l, r] = reihen.map(|q| q.map(|q| a.tabelle(sp, q)).unwrap_or_default());
            ui.push_id("energie-zeitraum", |ui| {
                grid(sp, ui, &paar(l, r, sp, gleich), 5)
            });
        },
    );
    ui.horizontal_wrapped(|ui| {
        if a.von < a.bis {
            ui.add(egui::Slider::new(&mut step, a.von..=a.bis).text(sp.t("Stunde", "Ora")));
        }
        ui.strong(format!("{} UTC", zeit(w, step)));
    });
    ui.data_mut(|d| d.insert_temp(id, (a, step)));
    Some(step)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raum_eindeutig_und_zeitraum_nur_bei_vollstaendiger_folge() {
        assert_eq!(einzig(["EG/B", "EG/A"].into_iter(), "EG/A"), Some(1));
        assert_eq!(einzig(["EG/A", "EG/A"].into_iter(), "EG/A"), None);
        assert!(einzig(["EG/B"].into_iter(), "EG/A").is_none());
        let w = bp::weather::Weather::example().hours;
        assert!(sommer(&w, &w[0]).is_none());
        let mut h = w[0];
        h.time = "2026-06-01T01:00:00Z".parse().unwrap();
        let anfang = h.time;
        let delta = w[1].time - w[0].time;
        let s: Vec<Hour> = (0..92 * 24)
            .map(|i| Hour {
                time: anfang + delta * i,
                ..h
            })
            .collect();
        assert_eq!(tag(&s, &s[23]), Some((1, 24)));
        assert_eq!(tag(&s, &s[24]), Some((25, 48)));
        assert_eq!(sommer(&s, &s[2207]), Some((1, 2208)));
        assert_eq!(sommer(&s[1..], &s[0]), None);
        assert_eq!(sommer(&s[..2207], &s[0]), None);
        let mut z = vec![ZoneHour::default(); 24];
        z[0].cool = 88.;
        z[2].cool = 3.;
        z[4].cool = 1.5;
        let a = Auswahl {
            von: 2,
            bis: 5,
            art: Messwert::Kuehlen,
        };
        let r = Reihe {
            werte: &z,
            solar: false,
        };
        let q = a.bilanz(r).unwrap();
        assert_eq!((q.spitze, q.hoch, q.tief, q.summe), (3, 3., 0., 4.5));
        assert!(Auswahl {
            art: Messwert::Solar,
            ..a
        }
        .bilanz(r)
        .is_none());
        assert!(Auswahl { bis: 25, ..a }.bilanz(r).is_none());
        z[2].cool = f64::NAN;
        assert!(a
            .bilanz(Reihe {
                werte: &z,
                solar: true
            })
            .is_none());
    }
}
