//! LIVE-05 · Hinweise zu Balken, Sparren, Trägern, Stützen und Durchstanzen.
use super::{cm, prozent, wert, zahl, Meldung, Stufe, Texte, HOECHSTENS, KNAPP};
use crate::mitrechnung::Kennwert;
use std::collections::BTreeMap;
use tragwerk::ueberschlag::{Bauteilwert, Decke, Durchstanz, Ergebnis, Grund, Holzlage, Stabwert, Stoff};

/// Größte Auslastung über alle Bauteile. Wechsel zählen hier nicht mit: PLAN
/// legt sie selbst mit dem Querschnitt der Balken an, sie haben einen eigenen
/// Wert und einen eigenen Hinweis.
pub(super) fn groesste(r: &Ergebnis) -> Option<f64> {
    let decken = r.decken.iter().filter_map(|d| d.bemessung.as_ref()).map(|b| b.auslastung);
    let holz = r.decken.iter().filter_map(|d| d.holzlage.as_ref()).chain(&r.daecher);
    let holz = holz.filter_map(|l| l.regel.as_ref()).map(|w| w.auslastung);
    let durch = r.decken.iter().filter_map(|d| d.durchstanzen.groesste.as_ref()).map(|s| s.auslastung());
    let staebe = r.staebe.iter().filter_map(|s| s.auslastung);
    decken.chain(holz).chain(durch).chain(staebe).max_by(f64::total_cmp)
}

/// „ist … zu 82 % ausgelastet“ oder „reicht … nicht“.
fn urteil(viele: bool, masse: &str, a: f64) -> String {
    let (ist, tragen) = if viele { ("sind", "tragen") } else { ("ist", "trägt") };
    if prozent(a) >= HOECHSTENS {
        format!("{tragen} mit {masse} im Überschlag nicht genug.")
    } else {
        format!("{ist} mit {masse} im Überschlag zu {} % ausgelastet.", zahl(prozent(a), 0))
    }
}
fn masse(b: f64, h: f64) -> String {
    format!("{}/{} cm", cm(b), cm(h))
}
fn stufe(a: f64) -> Option<Stufe> {
    if a > 1. {
        Some(Stufe::Warnung)
    } else if a > KNAPP {
        Some(Stufe::Info)
    } else {
        None
    }
}

impl Texte<'_> {
    fn wandort(&self, lager: &[String]) -> Option<(usize, u32)> {
        lager.iter().find_map(|t| self.e.orte.get(t)).copied()
    }
    fn holzwert(&self, wer: &str, l: &Holzlage, w: &Stabwert, rat: &str, out: &mut Vec<Meldung>) {
        let Some(stufe) = stufe(w.auslastung) else { return };
        let grund = match w.grund {
            Grund::Durchbiegung => "und biegen sich sonst zu stark durch",
            Grund::Querkraft => "und sind am Auflager zu schwach",
            _ => "und sind dafür zu schwach",
        };
        let last = urteil(true, &masse(l.masse[0], l.masse[1]), w.auslastung);
        let hoehe = match w.reicht {
            _ if stufe == Stufe::Info => "Das ist knapp.".into(),
            Some(h) => format!("Im Überschlag reichen {} cm Höhe.", cm(h)),
            None => "Auch 32 cm Höhe reichen im Überschlag nicht.".into(),
        };
        out.push(Meldung {
            stufe,
            text: if stufe == Stufe::Info {
                format!("{wer} {last}")
            } else {
                format!("{wer} {last} Sie spannen {} m {grund}.", zahl(w.spannweite, 2))
            },
            rat: Some(format!("{hoehe} {rat}")),
            ort: self.wandort(&w.lager),
        });
    }
    fn oeffnung(&self, wo: &str, l: &Holzlage, out: &mut Vec<Meldung>) {
        let Some(w) = l.auswechslung.as_ref().filter(|w| w.auslastung > 1.) else { return };
        out.push(Meldung {
            stufe: Stufe::Warnung,
            text: format!("Neben einer Öffnung {wo} sind einzelne Hölzer mit {} zu schwach. Sie tragen dort die abgeschnittenen Hölzer mit.", masse(l.masse[0], l.masse[1])),
            rat: Some("Dort stärkere oder doppelte Hölzer vorsehen oder den Rand der Öffnung mit einer tragenden Wand, einem Träger oder Stützen unterstützen.".into()),
            ort: self.wandort(&w.lager),
        });
    }
    pub(super) fn balken(&self, d: &Decke, out: &mut Vec<Meldung>) {
        let Some(l) = &d.holzlage else { return };
        let name = self.name(d);
        if l.anzahl > 0 && l.ohne_auflager == l.anzahl && d.lose.is_empty() {
            out.push(Meldung {
                stufe: Stufe::Problem,
                text: format!("Die Balken der {name} liegen nicht auf zwei tragenden Wänden oder Trägern."),
                rat: Some("Die Balkenrichtung drehen oder unter beiden Balkenenden eine tragende Wand oder einen Träger zeichnen.".into()),
                ort: self.ort(d, None),
            });
        }
        if let Some(w) = &l.regel {
            let rat = "Eine tragende Wand oder ein Träger quer unter den Balken hilft am meisten.";
            self.holzwert(&format!("Die Balken der {name}"), l, w, rat, out);
        }
        self.oeffnung(&format!("in der {name}"), l, out);
    }
    pub(super) fn dach(&self, l: &Holzlage, out: &mut Vec<Meldung>) {
        if l.anzahl > 0 && l.ohne_auflager == l.anzahl {
            out.push(Meldung {
                stufe: Stufe::Problem,
                text: format!("Die Sparren von „{}“ liegen nicht an zwei Stellen auf.", l.name),
                rat: Some("Die Außenwände bis ans Dach führen oder unter die Sparren einen Träger als Pfette legen.".into()),
                ort: None,
            });
        }
        if let Some(w) = &l.regel {
            let rat = "Eine Pfette in der Mitte hilft am meisten: Dazu unter den Sparren einen Träger auf Wände oder Stützen legen. Kehlbalken zählen hier noch nicht mit.";
            self.holzwert(&format!("Die Sparren von „{}“", l.name), l, w, rat, out);
        }
        self.oeffnung(&format!("in „{}“", l.name), l, out);
        // LIVE-06 · Abheben ist üblich und eine Aufgabe für die Verbindung.
        if let Some(w) = l.wind.as_ref().filter(|w| w.abheben > 0.05) {
            let mitte = if w.regel > 0.05 {
                format!("Abseits der Giebel sind es {} kN.", zahl(w.regel, 1))
            } else {
                "Abseits der Giebel hält das Gewicht des Dachs die Sparren.".into()
            };
            out.push(Meldung {
                stufe: Stufe::Info,
                text: format!("Der Wind kann die Sparren von „{}“ am Giebel mit bis zu {} kN je Auflager anheben. {mitte}", l.name, zahl(w.abheben, 1)),
                rat: Some("Die Sparren mit Schrauben oder Ankern an Pfetten und Wänden befestigen. Welche nötig sind, legt die Tragwerksplanung fest.".into()),
                ort: w.lager.as_ref().and_then(|t| self.e.orte.get(t)).copied(),
            });
        }
    }

    /// Je Geschoss nur das ungünstigste Bauteil einer Art, die übrigen als Zahl.
    pub(super) fn staebe(&self, r: &Ergebnis, out: &mut Vec<Meldung>) {
        for liste in gruppen(r).into_values() {
            let voll = |s: &&&Bauteilwert| s.auslastung.is_some_and(|a| a > 1.);
            let weitere = liste.iter().filter(voll).count().saturating_sub(1);
            let Some(s) = schlimmster(&liste) else { continue };
            let a = s.auslastung.unwrap_or_default();
            let Some(stufe) = stufe(a) else { continue };
            let masse = match s.stoff {
                Some(Stoff::Stahl) => format!("dem Stahlprofil {}", masse(s.masse[0], s.masse[1])),
                _ => masse(s.masse[0], s.masse[1]),
            };
            let im = self.m.book.level_name(s.geschoss);
            let mut text = format!("{} im {im} {}", s.titel, urteil(false, &masse, a));
            if stufe == Stufe::Warnung {
                text += &if s.stuetze {
                    format!(" Auf {} lasten im Überschlag {} kN.", if weitere > 0 { "dieser Stütze" } else { "ihr" }, zahl(s.last, 0))
                } else {
                    let grund = match s.grund {
                        Grund::Durchbiegung => "und biegt sich sonst zu stark durch",
                        Grund::Querkraft => "und ist am Auflager zu schwach",
                        _ => "und ist dafür zu schwach",
                    };
                    format!(" Er spannt {} m {grund}.", zahl(s.laenge, 2))
                };
            }
            let art = if s.stuetze { ["Stütze", "Stützen"] } else { ["Träger", "Träger"] };
            if weitere > 0 {
                let was = if weitere == 1 { "ist 1 weitere" } else { "sind weitere" };
                let was = if s.stuetze || weitere > 1 { was.to_owned() } else { "ist 1 weiterer".into() };
                let n = if weitere == 1 { String::new() } else { format!(" {weitere}") };
                text += &format!(" Dort {was}{n} {} überlastet.", art[usize::from(weitere > 1)]);
            }
            let hilft = if s.stuetze {
                "Weitere Stützen oder tragende Wände in der Nähe entlasten sie."
            } else {
                "Eine weitere Stütze darunter hilft am meisten."
            };
            let zuerst = match (stufe, s.reicht, s.stoff) {
                (Stufe::Info, ..) => "Das ist knapp.".into(),
                (_, Some(h), _) if s.stuetze => format!("Im Überschlag reichen {} cm für die kürzere Seite.", cm(h)),
                (_, Some(h), _) => format!("Im Überschlag reichen {} cm Höhe.", cm(h)),
                (_, None, Some(Stoff::Stahl)) => "Ein größeres Profil wählen.".into(),
                _ => "Ein größerer Querschnitt allein reicht im Überschlag nicht.".into(),
            };
            out.push(Meldung {
                stufe,
                text,
                rat: Some(format!("{zuerst} {hilft}")),
                ort: None,
            });
        }
    }

    pub(super) fn durchstanzen(&self, d: &Decke, out: &mut Vec<Meldung>) {
        let Some(s) = &d.durchstanzen.groesste else { return };
        let name = self.name(d);
        let Durchstanz { stuetze, ohne, .. } = *s;
        let (wo, was) = if stuetze { ("an einer Stütze", "Die Stütze") } else { ("an einem freien Wandende", "Die Wand") };
        let ort = self.e.orte.get(&s.token).copied();
        if s.auslastung() > 1. {
            let zuerst = match s.reicht {
                Some(h) => format!("Im Überschlag reichen {} cm Deckendicke.", cm(h)),
                None => "Auch 35 cm Deckendicke reichen im Überschlag nicht.".into(),
            };
            let hilft = if stuetze {
                "Breitere oder weitere Stützen helfen auch."
            } else {
                "Eine längere Wand, eine Stütze oder ein Träger am Wandende hilft auch."
            };
            out.push(Meldung {
                stufe: Stufe::Warnung,
                text: format!("Die {name} ist {wo} mit {} cm zu dünn. {was} könnte dort durch die Decke brechen, im Überschlag mit {} % der zulässigen Last.", cm(d.dicke), zahl(prozent(s.auslastung()), 0)),
                rat: Some(format!("{zuerst} {hilft}")),
                ort,
            });
        } else if ohne > 1. {
            out.push(Meldung {
                stufe: Stufe::Info,
                text: format!("Die {name} braucht {wo} zusätzliche Bügel im Beton, damit sie dort nicht durchbricht."),
                rat: Some("Die Bügel legt die Tragwerksplanung fest. Eine dickere Decke oder ein breiteres Auflager kann sie ersparen.".into()),
                ort,
            });
        }
    }

    pub(super) fn staebe_offen(&self, r: &Ergebnis, o: &mut Vec<String>) {
        for d in &r.decken {
            let name = self.name(d);
            if let Some(l) = &d.holzlage {
                if let Some(grund) = &l.offen {
                    o.push(format!("{name}: Einzelne Balken sind nicht gerechnet. {grund}"));
                }
                if l.ohne_auflager > 0 && l.ohne_auflager < l.anzahl {
                    o.push(format!("{name}: {} von {} Hölzern liegen nicht auf zwei Auflagern und sind nicht gerechnet.", l.ohne_auflager, l.anzahl));
                }
            }
            if d.durchstanzen.offen > 0 {
                o.push(format!(
                    "{name}: Ob Stützen oder Wandenden durch die Decke brechen, ist an {} Stellen offen. Sie liegen am Rand oder an einer Öffnung, haben eine besondere Form oder sind aus Holz oder Stahl.",
                    d.durchstanzen.offen
                ));
            }
        }
        if r.decken.iter().any(|d| d.bemessung.is_some()) {
            o.push("Durchstanzen an Wandecken ist nicht gerechnet.".into());
        }
        if r.decken.iter().any(|d| d.holzlage.is_some()) {
            o.push("Holzbalkendecken: Schwingungen, Brandschutz und Verbindungen sind nicht gerechnet.".into());
        }
        for l in &r.daecher {
            if let Some(grund) = &l.offen {
                o.push(format!("{}: Einzelne Sparren sind nicht gerechnet. {grund}", l.name));
            }
            if l.ohne_auflager > 0 && l.ohne_auflager < l.anzahl {
                o.push(format!(
                    "{}: {} von {} Sparren sind nicht gerechnet. Unter ihnen fehlt eine Wand oder Pfette, etwa am Dachüberstand vor dem Giebel.",
                    l.name, l.ohne_auflager, l.anzahl
                ));
            }
        }
        for l in &r.daecher {
            if let Some(grund) = &l.wind_offen {
                o.push(format!("{}: ohne Wind gerechnet. {grund}", l.name));
            }
        }
        if !r.daecher.is_empty() {
            o.push("Dächer: Schneeanhäufungen, der Schub der Sparren, Firstpfette, Grat- und Kehlsparren sind nicht gerechnet.".into());
        }
        let mut gruende: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for s in &r.staebe {
            if let Some(grund) = &s.offen {
                let name = format!("{} im {}", s.titel, self.m.book.level_name(s.geschoss));
                gruende.entry(grund).or_default().push(name);
            }
        }
        for (grund, mut namen) in gruende {
            let mehr = namen.len().saturating_sub(3);
            namen.truncate(3);
            let weitere = if mehr > 0 { format!(" und {mehr} weitere") } else { String::new() };
            o.push(format!("Nicht gerechnet: {}{weitere}. {grund}", namen.join(", ")));
        }
        if !r.staebe.is_empty() {
            o.push("Stützen und Träger: Biegung am Stützenkopf, Anprall, Verdrehung, Anschlüsse und Brandschutz sind nicht gerechnet.".into());
        }
    }
}

/// Stützen und Träger je Geschoss, von unten nach oben.
fn gruppen(r: &Ergebnis) -> BTreeMap<(usize, bool), Vec<&Bauteilwert>> {
    let mut g: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for s in &r.staebe {
        g.entry((s.geschoss, s.stuetze)).or_default().push(s);
    }
    g
}
fn schlimmster<'a>(liste: &[&'a Bauteilwert]) -> Option<&'a Bauteilwert> {
    let a = |s: &Bauteilwert| s.auslastung.unwrap_or(-1.);
    let s = liste.iter().copied().max_by(|x, y| a(x).total_cmp(&a(y)));
    s.filter(|s| s.auslastung.is_some())
}

/// Kennwerte einer Holzlage. `was` ist „Balken“ oder „Sparren“.
pub(super) fn holzwerte(name: &str, was: &str, l: &Holzlage, w: &mut Vec<Kennwert>) {
    if let Some(s) = &l.regel {
        w.push(wert(format!("{name}: Auslastung der {was}"), prozent(s.auslastung), "%"));
        if let Some(h) = s.reicht.filter(|_| s.auslastung > 1.) {
            w.push(wert(format!("{name}: ausreichende Höhe der {was}"), h * 100., "cm"));
        }
    }
    if let Some(s) = &l.auswechslung {
        w.push(wert(format!("{name}: Auslastung neben Öffnungen"), prozent(s.auslastung), "%"));
    }
    if l.spannweite > 0. {
        w.push(wert(format!("{name}: Spannweite der {was}"), l.spannweite, "m"));
    }
    // LIVE-06
    if let Some(v) = &l.wind {
        w.push(wert(format!("{name}: Winddruck"), v.druck, "kN/m²"));
        w.push(wert(format!("{name}: größte Kraft beim Abheben"), v.abheben, "kN"));
    }
}
pub(super) fn stabwerte(t: &Texte, r: &Ergebnis, w: &mut Vec<Kennwert>) {
    for ((geschoss, stuetze), liste) in gruppen(r) {
        let im = t.m.book.level_name(geschoss);
        if let Some(a) = schlimmster(&liste).and_then(|s| s.auslastung) {
            let art = if stuetze { "Stützen" } else { "Träger" };
            w.push(wert(format!("{art} im {im}: Auslastung"), prozent(a), "%"));
        }
        let lang = liste.iter().map(|s| s.laenge).fold(0., f64::max);
        if !stuetze && lang > 0. {
            w.push(wert(format!("Träger im {im}: größte Spannweite"), lang, "m"));
        }
    }
}
