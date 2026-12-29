//! Aus dem Überschlag werden Kennwerte und Hinweise in einfacher Sprache.
use super::{eingaben::Eingaben, Modellstand, Stand};
use crate::mitrechnung::{Guete, Kennwert, Meldung, Stufe};
use tragwerk::{
    ueberschlag::{self, Decke, Ergebnis, Feld, Nachweis},
    Plan,
};

mod staebe;

/// Ab dieser Länge ohne Auflager in m erscheint eine Warnung.
const OHNE_AUFLAGER: f64 = 0.5;
/// Ab dieser Auslastung gilt eine Decke als knapp.
const KNAPP: f64 = 0.95;
/// Darüber sagt die genaue Zahl nichts mehr.
pub(in crate::mitrechnung) const HOECHSTENS: f64 = 999.;

pub(super) fn zahl(v: f64, stellen: usize) -> String {
    format!("{v:.stellen$}").replace('.', ",")
}
fn cm(m: f64) -> String {
    let c = m * 100.;
    zahl(c, usize::from((c - c.round()).abs() > 0.05))
}
fn prozent(a: f64) -> f64 {
    (a * 100.).min(HOECHSTENS)
}
fn wert(name: impl Into<String>, wert: f64, einheit: &str) -> Kennwert {
    Kennwert {
        name: name.into(),
        wert,
        einheit: einheit.into(),
    }
}

/// Ohne Gebäude gibt es keine Decke und damit nichts zu rechnen.
pub(super) fn ohne_decke() -> Stand {
    Stand {
        offen: vec!["Es gibt noch kein Geschoss mit Decke. Zuerst Wände zeichnen und das Gebäude anlegen.".into()],
        ..Default::default()
    }
}

struct Texte<'a> {
    m: &'a Modellstand,
    e: &'a Eingaben,
}
impl Texte<'_> {
    fn name(&self, d: &Decke) -> String {
        if d.dach {
            "Dachdecke".into()
        } else {
            format!("Decke über {}", self.m.book.level_name(d.geschoss))
        }
    }
    fn unter_sparren(&self, d: &Decke) -> bool {
        self.e.vorgaben.daecher.iter().any(|l| l.ebene >= d.geschoss)
    }
    /// Decken haben keine Objektnummer. Der Sprung führt zu einer Wand am
    /// Rand des Feldes, sonst zu einer Wand im Geschoss darunter.
    fn ort(&self, d: &Decke, f: Option<&Feld>) -> Option<(usize, u32)> {
        f.and_then(|f| f.lager.iter().find_map(|t| self.e.orte.get(t)))
            .or_else(|| self.e.orte.values().filter(|o| o.0 == d.geschoss).min())
            .copied()
    }
    fn decke(&self, d: &Decke, gerechnet: bool, out: &mut Vec<Meldung>) {
        let name = self.name(d);
        // Eine Kehlbalkendecke hängt an den Sparren und steht auf keiner Wand.
        if d.dach && !d.lose.is_empty() && self.unter_sparren(d) {
            out.push(Meldung {
                stufe: Stufe::Info,
                text: format!("Die {name} liegt unter dem Dach nicht auf tragenden Wänden."),
                rat: Some(
                    "Hängt sie als Kehlbalkendecke an den Sparren, ist sie hier nicht gerechnet. Liegt sie auf Wänden, dort unter Tragangaben eintragen, dass sie tragen."
                        .into(),
                ),
                ort: self.ort(d, None),
            });
        } else if !d.lose.is_empty() {
            out.push(Meldung {
                stufe: Stufe::Problem,
                text: if d.felder.is_empty() {
                    format!("Die {name} liegt auf zu wenigen tragenden Wänden oder Stützen.")
                } else {
                    format!("Ein Teil der {name} liegt nicht sicher auf.")
                },
                rat: Some(
                    "Darunter eine tragende Wand oder Stützen zeichnen. Trägt eine vorhandene Wand, das bei ihr unter Tragangaben eintragen."
                        .into(),
                ),
                ort: self.ort(d, None),
            });
        }
        if d.holz {
            if gerechnet {
                self.balken(d, out);
            }
            return;
        }
        match &d.bemessung {
            Some(b) if gerechnet => {
                let feld = d.felder.get(b.feld);
                let stufe = if b.auslastung > 1. {
                    Stufe::Warnung
                } else if b.auslastung > KNAPP {
                    Stufe::Info
                } else {
                    return;
                };
                let grund = match (b.nachweis, feld) {
                    (Nachweis::Biegeschlankheit, Some(f)) => format!(
                        "Sie {} {} m und biegt sich sonst zu stark durch.",
                        if f.krag { "kragt aus über" } else { "spannt" },
                        zahl(f.spannweite, 2)
                    ),
                    (Nachweis::Querkraft, _) => "Am Auflager ist die Kraft für eine Decke ohne Bügel zu groß.".into(),
                    _ => "Der angenommene Bewehrungsstahl reicht dafür nicht.".into(),
                };
                let last = if prozent(b.auslastung) >= HOECHSTENS {
                    format!("Die {name} trägt ihre Last mit {} cm im Überschlag nicht.", cm(d.dicke))
                } else {
                    format!(
                        "Die {name} ist mit {} cm im Überschlag zu {} % ausgelastet.",
                        cm(d.dicke),
                        zahl(prozent(b.auslastung), 0)
                    )
                };
                let rat = if stufe == Stufe::Info {
                    "Das ist knapp. Eine Zwischenwand, ein Träger oder eine etwas dickere Decke schafft Reserve.".into()
                } else {
                    match b.reicht {
                        Some(h) => format!(
                            "Im Überschlag reichen {} cm. Eine tragende Wand oder ein Träger dazwischen hilft auch.",
                            cm(h)
                        ),
                        // Oft reicht dann zusätzliche Bewehrung am Auflager.
                        None if b.nachweis == Nachweis::Querkraft => "Zusätzliche Bewehrung oder eine dickere Decke am Auflager kann genügen. Das klärt die Tragwerksplanung.".into(),
                        None => "Auch 35 cm reichen im Überschlag nicht. Das Feld mit einer tragenden Wand, einem Träger oder Stützen teilen.".into(),
                    }
                };
                out.push(Meldung {
                    stufe,
                    text: if stufe == Stufe::Info { last } else { format!("{last} {grund}") },
                    rat: Some(rat),
                    ort: self.ort(d, feld),
                });
            }
            _ => {
                // Das erste Feld hat die größte Spannweite im Verhältnis zu K.
                let Some(f) = d.felder.first().filter(|f| f.mindestdicke() > d.dicke + 1e-6) else {
                    return;
                };
                out.push(Meldung {
                    stufe: Stufe::Warnung,
                    text: format!(
                        "Die {name} {} {} m, dafür sind {} cm knapp.",
                        if f.krag { "kragt aus über" } else { "spannt" },
                        zahl(f.spannweite, 2),
                        cm(d.dicke)
                    ),
                    rat: Some(format!(
                        "Als Faustwert mindestens {} cm vorsehen oder das Feld mit einer tragenden Wand oder einem Träger teilen. Überschlag nach DIN EN 1992-1-1/NA, 7.4.2, l/d höchstens 35 · K.",
                        zahl((f.mindestdicke() * 100. - 1e-6).ceil(), 0)
                    )),
                    ort: self.ort(d, Some(f)),
                });
            }
        }
    }
    fn waende(&self, r: &Ergebnis, out: &mut Vec<Meldung>) {
        for w in r.waende.iter().filter(|w| w.ohne_auflager > OHNE_AUFLAGER) {
            let ganz = w.ohne_auflager > 0.95 * w.laenge;
            let rat = if w.auf_trennwand.is_some() {
                "Darunter steht eine Wand, die nicht als tragend gilt. Trägt sie doch, das bei ihr unter Tragangaben eintragen. Sonst eine tragende Wand, einen Träger oder Stützen darunter setzen."
            } else {
                "Eine tragende Wand, einen Träger oder Stützen darunter setzen. Bleibt es so, muss die Decke das Gewicht der Wand tragen."
            };
            out.push(Meldung {
                stufe: Stufe::Warnung,
                text: if ganz {
                    format!(
                        "Diese Wand im {} steht ohne Auflager auf der Decke, {} m lang.",
                        self.m.book.level_name(w.geschoss),
                        zahl(w.ohne_auflager, 2)
                    )
                } else {
                    format!(
                        "Diese Wand im {} steht auf {} von {} m ohne Auflager auf der Decke.",
                        self.m.book.level_name(w.geschoss),
                        zahl(w.ohne_auflager, 2),
                        zahl(w.laenge, 2)
                    )
                },
                rat: Some(rat.into()),
                ort: self.e.orte.get(&w.token).copied(),
            });
        }
        for (_, geschoss) in &r.traeger_offen {
            out.push(Meldung {
                stufe: Stufe::Warnung,
                text: format!(
                    "Ein Träger im {} liegt nicht an zwei Stellen auf.",
                    self.m.book.level_name(*geschoss)
                ),
                rat: Some("Den Träger bis auf eine tragende Wand oder eine Stütze führen.".into()),
                ort: None,
            });
        }
    }
    fn offen(&self, plan: &Plan, r: &Ergebnis) -> Vec<String> {
        let mut o = self.e.offen.clone();
        for d in &r.decken {
            if let Some(grund) = &d.offen {
                o.push(format!("{}: nicht gerechnet. {grund}", self.name(d)));
            }
        }
        self.staebe_offen(r, &mut o);
        if r.decken.iter().any(|d| d.dach) && !r.schnee {
            o.push("Schneelast fehlt im Projekt. Die Dachdecke und alles darunter ist ohne Schnee gerechnet.".into());
        }
        // LIVE-06 · Der Wind wirkt nur dort, wo ihn der Überschlag sauber fasst.
        o.push(
            if r.daecher.iter().any(|d| d.wind.is_some()) {
                "Der Wind wirkt hier nur auf die Sparren. Wände, Pfetten, flache Dächer, Aussteifung und Erdbeben sind nicht gerechnet."
            } else if self.e.klima.wind.is_none() && !r.daecher.is_empty() {
                "Wind, Erdbeben und Aussteifung sind nicht gerechnet. Für den Wind am Dach fehlt die Windzone."
            } else {
                "Wind, Erdbeben und Aussteifung sind nicht gerechnet."
            }
            .into(),
        );
        if self.e.klima.land == ueberschlag::standort::IT {
            o.push("Die Bemessung folgt den deutschen Regeln. In Italien gelten für Holz höhere Sicherheitswerte, die Auslastung liegt dort bis etwa 15 % höher.".into());
        }
        if !r.raeume_ersatz.is_empty() {
            let mut namen: Vec<_> = r
                .raeume_ersatz
                .iter()
                .take(3)
                .map(|(g, titel, _)| format!("{titel} im {}", self.m.book.level_name(*g)))
                .collect();
            if r.raeume_ersatz.len() > 3 {
                namen.push(format!("{} weitere", r.raeume_ersatz.len() - 3));
            }
            o.push(format!(
                "Nutzung ohne passende Kategorie: {}. Es gilt vorläufig Wohnen.",
                namen.join(", ")
            ));
        }
        let gerechnet = |kennung: &str| r.daecher.iter().any(|d| d.token == kennung);
        let anzahl = plan.teile.iter().filter(|t| t.frei() && !gerechnet(t.kennung())).count();
        if anzahl > 0 {
            o.push(format!(
                "Freie Platten, Dachflächen und Kellerwände sind nicht gerechnet, ihre Last fehlt. Anzahl: {anzahl}."
            ));
        }
        o.push("Wände nur als Last je Meter, weil die Festigkeit des Mauerwerks fehlt. Die Gründung ist nicht bemessen.".into());
        o
    }
}

fn werte(t: &Texte, r: &Ergebnis, gerechnet: bool) -> Vec<Kennwert> {
    let mut w = vec![];
    if gerechnet {
        if let Some(a) = staebe::groesste(r) {
            w.push(wert("Auslastung", prozent(a), "%"));
        }
    }
    let spannweite = r
        .decken
        .iter()
        .flat_map(|d| &d.felder)
        .filter(|f| !f.krag)
        .map(|f| f.spannweite)
        .max_by(f64::total_cmp);
    if let Some(l) = spannweite {
        w.push(wert("Größte Spannweite", l, "m"));
    }
    for d in &r.decken {
        let name = t.name(d);
        if let Some(b) = d.bemessung.as_ref().filter(|_| gerechnet) {
            w.push(wert(format!("{name}: Auslastung"), prozent(b.auslastung), "%"));
            if let Some(h) = b.reicht {
                w.push(wert(format!("{name}: ausreichende Dicke"), h * 100., "cm"));
            }
        }
        if let Some(s) = &d.durchstanzen.groesste {
            w.push(wert(format!("{name}: Auslastung beim Durchstanzen"), prozent(s.auslastung()), "%"));
        }
        if let Some(l) = &d.holzlage {
            staebe::holzwerte(&name, "Balken", l, &mut w);
        }
        if d.flaeche > 0. {
            w.push(wert(format!("{name}: ständige Last"), d.g, "kN/m²"));
            if !d.dach || r.schnee {
                let q = if d.dach { "Schneelast" } else { "Nutzlast" };
                w.push(wert(format!("{name}: {q}"), d.q, "kN/m²"));
            }
        }
    }
    for l in &r.daecher {
        staebe::holzwerte(&l.name, "Sparren", l, &mut w);
    }
    // LIVE-06 · Schnee nur, wenn er auch mitrechnet.
    if r.schnee || !r.daecher.is_empty() {
        w.extend(t.e.klima.kennwert().map(|(name, s)| wert(name, s, "kN/m²")));
    }
    staebe::stabwerte(t, r, &mut w);
    if gerechnet {
        let tragend = r.waende.iter().filter(|w| w.tragend);
        if let Some(n) = tragend.map(|w| w.bemessungslast()).max_by(f64::total_cmp) {
            w.push(wert("Größte Wandlast am Wandfuß", n, "kN/m"));
        }
    }
    w
}

pub(super) fn stand(m: &Modellstand, plan: &Plan, e: &Eingaben, r: &Ergebnis, gerechnet: bool) -> Stand {
    let t = Texte { m, e };
    let mut meldungen = vec![];
    for d in &r.decken {
        t.decke(d, gerechnet, &mut meldungen);
        t.durchstanzen(d, &mut meldungen);
    }
    for l in &r.daecher {
        t.dach(l, &mut meldungen);
    }
    t.staebe(r, &mut meldungen);
    t.waende(r, &mut meldungen);
    meldungen.sort_by_key(|x| std::cmp::Reverse(x.stufe));
    let mut offen = t.offen(plan, r);
    let hat_wert = if gerechnet {
        staebe::groesste(r).is_some()
    } else {
        r.decken.iter().any(|d| !d.felder.is_empty()) || r.daecher.iter().any(|d| d.spannweite > 0.)
    };
    if !hat_wert {
        offen.insert(0, "Noch keine Decke und kein Dach, das sich überschlagen lässt.".into());
    }
    Stand {
        guete: if hat_wert { Guete::Ueberschlag } else { Guete::Offen },
        werte: if hat_wert { werte(&t, r, gerechnet) } else { vec![] },
        annahmen: e.annahmen.clone(),
        offen,
        meldungen,
        ..Default::default()
    }
}
