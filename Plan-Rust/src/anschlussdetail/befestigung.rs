//! DET-04 · Befestigungspunkte des Rahmens, ihr Grund aus der tatsächlichen
//! Schicht sowie Einbau- und Wartungsraum der Verschattung. Reine Funktionen.
//!
//! Geprüft wird nur Geometrie gegen eingegebene Maße. Die Tragfähigkeit bleibt
//! eine offene Voraussetzung mit eigener Quelle.
use super::{
    eingabe::voll,
    freigabestand, kurzhash,
    verlauf::{ist_daemmung, ist_kern, ist_putz, modellbefunde, rohbauhoehe, zusammenfassen, Rand, Stelle},
    verlauf::{Stellenart, RAUSCHEN},
    Abdichtung, Befestigung, Detail, Freigabestand, Grundlage, Mittel, Wartungsseite,
};
use crate::{
    anschlusskante::{zahl, Hoehenart},
    detail::material::System,
    detailauftrag::Anschluss,
    oeffnung::{Kasten, Kastenlage, Seite, Verschattung},
};
use serde::Serialize;

/// Rechteck im Schnitt, `[von, bis]` mit Punkten `[tiefe, ab]`.
type Feld = [[f64; 2]; 2];

/// Tragende Schicht an der Achse der Befestigung.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Grund {
    pub name: String,
    pub von: f64,
    pub bis: f64,
}
/// Kasten, Führungsschiene oder Wartungsraum.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Koerper {
    pub seite: Option<Seite>,
    pub name: String,
    pub feld: Feld,
    /// Freizuhaltender Raum statt eines Bauteils.
    pub raum: bool,
}
/// Achse eines Befestigungsmittels vom Grund bis zum Stock.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Achse {
    pub seite: Option<Seite>,
    pub punkte: [[f64; 2]; 2],
}

/// Ergebnis für einen Anschluss.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Befestigungsplan {
    pub anschluss: Anschluss,
    /// Stand aus Modell und Eingaben, an den eine Freigabe gebunden ist.
    pub stand: String,
    pub grund: Option<Grund>,
    /// Lage der Punkte ab Stockecke: bei Sohlbank und Sturz von links in der
    /// Ansicht von innen, bei der Laibung von unten.
    pub punkte: Vec<f64>,
    pub achsen: Vec<Achse>,
    pub koerper: Vec<Koerper>,
    pub stellen: Vec<Stelle>,
}

fn ueberschnitt(a: Feld, b: Feld) -> Option<Feld> {
    let von = [a[0][0].max(b[0][0]), a[0][1].max(b[0][1])];
    let bis = [a[1][0].min(b[1][0]), a[1][1].min(b[1][1])];
    (bis[0] - von[0] > RAUSCHEN && bis[1] - von[1] > RAUSCHEN).then_some([von, bis])
}

/// Gleichmäßig verteilte Punkte mit festem Eckabstand. `None`, wenn beide
/// Eckabstände nicht auf die Länge passen.
pub(super) fn verteilen(laenge: f64, ecke: f64, abstand: f64) -> Option<Vec<f64>> {
    let frei = laenge - 2. * ecke;
    if frei < -RAUSCHEN {
        return None;
    }
    if frei <= RAUSCHEN {
        return Some(vec![laenge * 0.5]);
    }
    let felder = ((frei / abstand) - 1e-9).ceil().max(1.) as usize;
    Some((0..=felder).map(|i| ecke + frei * i as f64 / felder as f64).collect())
}

struct Sammler<'a> {
    g: &'a Grundlage,
    a: &'a Abdichtung,
    b: &'a Befestigung,
    anschluss: Anschluss,
    plan: Befestigungsplan,
}
impl Sammler<'_> {
    fn stelle(&mut self, art: Stellenart, r: &Rand, [von, bis]: Feld, mm: Option<f64>, text: String) {
        self.plan.stellen.push(Stelle { art, ebene: None, seite: r.seite, von, bis, mm, text });
    }
    fn schwelle(&self) -> bool {
        self.g.bodentief && self.anschluss == Anschluss::Fensterbank
    }
    fn vorwand(&self) -> f64 {
        self.a.vorwand.wirksam().unwrap_or(0.)
    }
    fn verschattung(&self) -> Option<Verschattung> {
        self.g.typ.as_ref().and_then(|t| t.verschattung)
    }
    /// Kasten im Schnitt durch den Sturz.
    fn kastenfeld(&self) -> Option<(Kasten, Feld)> {
        let k = self.verschattung()?.kasten.filter(|_| self.anschluss == Anschluss::Sturz)?;
        let t = self.g.daten.schnitt(Anschluss::Sturz)?;
        let (z, _) = rohbauhoehe(self.g, Anschluss::Sturz)?;
        let (unten, oben) = (t.hoehe(Hoehenart::KastenUnten)?, t.hoehe(Hoehenart::KastenOben)?);
        // Das Modell setzt den Kasten an die Außenfläche der Wand.
        let tiefe = ((k.tiefe * 1e6).round() / 1e3).min(self.g.daten.wanddicke);
        Some((k, [[0., z - oben], [tiefe, z - unten]]))
    }

    /// Offene Grundlagen aus Modell und DET-02.
    fn grundlagen(&mut self, r: &Rand) {
        let a = r.rahmen[0];
        for (konflikt, text) in modellbefunde(self.g, self.anschluss) {
            let art = if konflikt { Stellenart::Konflikt } else { Stellenart::Offen };
            self.stelle(art, r, [r.punkt(a), [a, r.stock]], None, text);
        }
        if !self.a.vorwand.leer() && self.a.vorwand.wirksam().is_none() && !self.schwelle() {
            let text = "Die Vorwandmontage zählt erst mit Bezeichnung, Tiefe und Quelle.".into();
            self.stelle(Stellenart::Offen, r, [r.punkt(r.kern[0]); 2], None, text);
        }
    }

    fn rahmen(&mut self, r: &Rand) {
        let [a, i] = r.rahmen;
        let ganz = [r.punkt(a), [i, r.stock]];
        let m = self.b.mittel.get(&self.anschluss).cloned().unwrap_or_default();
        if m.leer() {
            let text = "Die Befestigung des Rahmens ist nicht festgelegt.".into();
            self.stelle(Stellenart::Offen, r, ganz, None, text);
            return;
        }
        let fehlt = m.fehlt();
        if !fehlt.is_empty() {
            self.stelle(Stellenart::Offen, r, ganz, None, format!("Angaben fehlen: {}.", fehlt.join(", ")));
        }
        if m.entfaellt {
            return;
        }
        if self.plan.punkte.is_empty() {
            self.punkte(r, &m);
        }
        let Some(achse) = m.achse else { return };
        let x = a + achse;
        if x > i + RAUSCHEN {
            let text =
                format!("Die Achse liegt {} mm ab Außenkante, der Rahmen ist {} mm tief.", zahl(achse), zahl(i - a));
            self.stelle(Stellenart::Konflikt, r, [[i, r.stock], [x, r.stock]], Some(x - i), text);
            return;
        }
        let tief = m.verankerung.unwrap_or(0.);
        let ende = if self.schwelle() { -self.g.lage.aufbau } else { r.rohbau(x) } - tief;
        self.plan.achsen.push(Achse { seite: r.seite, punkte: [[x, ende], [x, r.stock]] });
        if self.schwelle() {
            self.unterbau(r, x);
        } else {
            self.untergrund(r, x, &m);
            self.kasten_im_weg(r, x, ende);
        }
    }

    fn punkte(&mut self, r: &Rand, m: &Mittel) {
        let (Some(ecke), Some(abstand)) = (m.eckabstand, m.abstand.filter(|a| *a > 0.)) else { return };
        let stock = self.g.daten.stock;
        let laenge = if self.anschluss == Anschluss::Laibung { stock[1] } else { stock[0] };
        let ort = [[r.rahmen[0], r.stock], [r.rahmen[1], r.stock]];
        match verteilen(laenge, ecke, abstand) {
            Some(p) => self.plan.punkte = p,
            None => {
                let text =
                    format!("Zwei Eckabstände von {} mm passen nicht auf {} mm Stock.", zahl(ecke), zahl(laenge));
                self.stelle(Stellenart::Platz, r, ort, Some(2. * ecke - laenge), text);
            }
        }
        let felder = self.g.typ.as_ref().map_or(1, |t| t.fluegel.len());
        if felder > 1 && self.anschluss != Anschluss::Laibung {
            let text = format!("{felder} Felder: Zusätzliche Punkte an den Pfosten nach Einbauanleitung prüfen.");
            self.stelle(Stellenart::Hinweis, r, ort, None, text);
        }
    }

    /// Schwelle über dem Bodenaufbau. Fester Grund ist die Rohdecke.
    fn unterbau(&mut self, r: &Rand, x: f64) {
        let tief = self.g.lage.aufbau;
        self.plan.grund = Some(Grund { name: "Rohdecke".into(), von: 0., bis: r.dicke });
        if !self.b.unterbau.belegt() {
            let text = format!(
                "Bis zur Rohdecke sind es {} mm. Konsole oder Unterbau der Schwelle ist nicht festgelegt.",
                zahl(tief + r.stock)
            );
            self.stelle(Stellenart::KeinGrund, r, [[x, -tief], [x, r.stock]], Some(tief + r.stock), text);
        }
    }

    /// Schicht an der Achse, Randabstand und Verankerungstiefe.
    fn untergrund(&mut self, r: &Rand, x: f64, m: &Mittel) {
        let ([kv, kb], v) = (r.kern, self.vorwand());
        let ort = |bis: f64| [r.punkt(x), r.punkt(bis)];
        let vorn = x > kv - v && x <= kv;
        // Auf der Grenze zweier Schichten zählt die äußere.
        let schicht = self.g.daten.schichten.iter().find(|s| x <= s.bis).cloned();
        let grund = match schicht {
            _ if vorn => Grund { name: self.a.vorwand.bezeichnung.trim().into(), von: kv - v, bis: kv },
            Some(s) if ist_kern(&s) => Grund { name: s.name.into(), von: s.von, bis: s.bis },
            Some(s) => {
                debug_assert!(ist_daemmung(&s) || ist_putz(&s));
                let text = format!(
                    "Die Achse bei {} mm liegt in der Schicht {}. Fester Grund reicht von {} bis {} mm.",
                    zahl(x),
                    s.name,
                    zahl(kv - v),
                    zahl(kb)
                );
                let rand = if x <= kv { kv - v } else { kb };
                self.stelle(Stellenart::KeinGrund, r, ort(rand), Some((rand - x).abs()), text);
                return;
            }
            None => {
                let text = "Die Achse liegt außerhalb der Wand.".into();
                self.stelle(Stellenart::KeinGrund, r, ort(kb), Some(x - kb), text);
                return;
            }
        };
        let rand = if x - grund.von <= grund.bis - x { grund.von } else { grund.bis };
        let da = (x - rand).abs();
        if let Some(soll) = m.randabstand.filter(|soll| *soll > da + RAUSCHEN) {
            let text =
                format!("{} mm Abstand zum Rand der Schicht {}, nötig sind {} mm.", zahl(da), grund.name, zahl(soll));
            self.stelle(Stellenart::Randabstand, r, ort(rand), Some(soll - da), text);
        }
        if !vorn {
            self.tragschicht(r, x, m);
        }
        self.plan.grund = Some(grund);
    }

    /// Was in der Tragschicht zusätzlich geklärt sein muss.
    fn tragschicht(&mut self, r: &Rand, x: f64, m: &Mittel) {
        let (system, name) = (self.g.spec.material(), self.g.spec.core_name());
        let ganz = [r.punkt(r.kern[0]), r.punkt(r.kern[1])];
        if system.envelope() && !self.a.laibungsprofil.belegt() {
            let text = format!("{name}: Ständer oder Laibungsprofil als Befestigungsgrund ist nicht festgelegt.");
            self.stelle(Stellenart::Offen, r, ganz, None, text);
        }
        let hoch = match self.anschluss {
            Anschluss::Sturz => {
                let sturz = self.g.daten.sturz.map(|s| s[0]);
                if sturz.is_none() && (system.envelope() || system == System::Masonry) {
                    let text = "Kein Sturzbauteil festgelegt. Der Befestigungsgrund über der Öffnung ist offen.";
                    self.stelle(Stellenart::Offen, r, ganz, None, text.into());
                }
                sturz
            }
            Anschluss::Fensterbank => rohbauhoehe(self.g, self.anschluss).map(|(z, _)| z + self.g.lage.aufbau),
            _ => None,
        };
        if let (Some(tief), Some(hoch)) = (m.verankerung, hoch) {
            if tief > hoch + RAUSCHEN {
                let text =
                    format!("Die Verankerung braucht {} mm, das Bauteil ist dort {} mm hoch.", zahl(tief), zahl(hoch));
                self.stelle(Stellenart::Platz, r, [[x, -tief], [x, -hoch]], Some(tief - hoch), text);
            }
        }
    }

    /// Kreuzt die Achse auf dem Weg in den Grund den Kasten?
    fn kasten_im_weg(&mut self, r: &Rand, x: f64, ende: f64) {
        let Some((k, [von, bis])) = self.kastenfeld() else { return };
        let (oben, unten) = (von[1].max(ende), bis[1].min(r.stock));
        if x < bis[0] - RAUSCHEN && unten - oben > RAUSCHEN {
            let text = format!(
                "Die Befestigung läuft bei {} mm Tiefe {} mm durch den {}.",
                zahl(x),
                zahl(unten - oben),
                k.lage.titel()
            );
            self.stelle(Stellenart::Kollision, r, [[x, oben], [x, unten]], Some(unten - oben), text);
        }
    }

    /// Was an diesem Anschluss schon Platz einnimmt.
    fn hindernisse(&self, r: &Rand) -> Vec<(String, Feld)> {
        let [a, i] = r.rahmen;
        let mut out = vec![
            ("Rahmen".into(), [[a, r.stock], [i, f64::INFINITY]]),
            (self.g.spec.core_name().to_owned(), [[r.kern[0] - self.vorwand(), f64::NEG_INFINITY], [r.kern[1], 0.]]),
        ];
        // Äußere Laibung samt Putz und Überdämmung vor dem Rahmen.
        if let Some(m) = r.anschlag.filter(|m| *m > RAUSCHEN) {
            out.push(("äußere Laibung".into(), [[0., 0.], [a, r.fuge + m]]));
        }
        out
    }
    /// Meldet jede Überschneidung mit einem Hindernis am genauen Ort.
    fn frei_halten(&mut self, r: &Rand, feld: Feld, text: impl Fn(&str, String) -> String) {
        for (name, h) in self.hindernisse(r) {
            if let Some([von, bis]) = ueberschnitt(feld, h) {
                let mm = (bis[0] - von[0]).min(bis[1] - von[1]);
                self.stelle(Stellenart::Kollision, r, [von, bis], Some(mm), text(&name, zahl(mm)));
            }
        }
    }

    /// Kasten am Sturz mit Einbau- und Wartungsraum.
    fn kasten(&mut self, r: &Rand) {
        let Some((k, feld)) = self.kastenfeld() else { return };
        let [[_, oben], [tiefe, unten]] = feld;
        let (s, name) = (self.b.sonnenschutz.clone(), k.lage.titel());
        self.plan.koerper.push(Koerper { seite: None, name: name.into(), feld, raum: false });
        self.frei_halten(r, feld, |h, mm| format!("{name} und {h} beanspruchen {mm} mm desselben Raums."));

        // Vorhandener Raum bis zum nächsten festen Bauteil.
        let grund = r.kern[0] - self.vorwand();
        let (da_hoch, da_tief) = match k.lage {
            Kastenlage::Aufsatz => (r.stock, r.dicke),
            Kastenlage::Vorbau => (unten, r.rahmen[0]),
            Kastenlage::Sturz => (unten - oben, grund),
        };
        for (was, soll, da, ort) in [
            ("Höhe", s.einbau_hoehe, da_hoch, [[0., oben.min(0.)], [0., unten]]),
            ("Tiefe", s.einbau_tiefe, da_tief, [[da_tief, oben], [da_tief, unten]]),
        ] {
            if let Some(soll) = soll.filter(|soll| *soll > da + RAUSCHEN) {
                let text = format!("Einbauraum: {was} {} mm vorhanden, nötig sind {} mm.", zahl(da), zahl(soll));
                self.stelle(Stellenart::Platz, r, ort, Some(soll - da), text);
            }
        }

        if let (Some(seite), Some(raum)) = (s.wartung, s.wartung_raum.filter(|m| *m > 0.)) {
            let feld = match seite {
                Wartungsseite::Aussen => [[-raum, oben], [0., unten]],
                Wartungsseite::Innen => [[tiefe, oben], [tiefe + raum, unten]],
                // Von unten zugänglich ist der Kasten nur vor dem Rahmen.
                Wartungsseite::Unten => [[0., unten], [tiefe.min(r.rahmen[0]), unten + raum]],
            };
            let titel = format!("Wartung {}", seite.titel());
            self.plan.koerper.push(Koerper { seite: None, name: titel.clone(), feld, raum: true });
            self.frei_halten(r, feld, |h, mm| format!("{titel}: {h} ragt {mm} mm in den Wartungsraum."));
        }

        let fehlt = [
            (s.einbau_hoehe.is_some(), "Einbauhöhe"),
            (s.einbau_tiefe.is_some(), "Einbautiefe"),
            (s.wartung.is_some(), "Wartungsseite"),
            (s.wartung_raum.is_some(), "Wartungsraum"),
            (s.halterung.belegt(), "Halterung mit Quelle"),
            (voll(&s.quelle), "Quelle"),
        ];
        self.angaben(r, name, &fehlt, feld);
    }
    fn angaben(&mut self, r: &Rand, name: &str, angaben: &[(bool, &str)], ort: Feld) {
        let fehlt: Vec<&str> = angaben.iter().filter(|(da, _)| !da).map(|(_, n)| *n).collect();
        if !fehlt.is_empty() {
            self.stelle(Stellenart::Offen, r, ort, None, format!("{name}, Angaben fehlen: {}.", fehlt.join(", ")));
        }
    }

    /// Führungsschiene oder Fensterladen an der Laibung.
    fn fuehrung(&mut self, r: &Rand) {
        if self.anschluss != Anschluss::Laibung {
            return;
        }
        let Some(v) = self.verschattung() else { return };
        let (a, s) = (r.rahmen[0], self.b.sonnenschutz.clone());
        if v.kasten.is_none() {
            let ort = [r.punkt(0.); 2];
            self.angaben(r, v.art.titel(), &[(s.halterung.belegt(), "Halterung mit Quelle")], ort);
            return;
        }
        let breite = (v.fuehrung * 1e6).round() / 1e3;
        let ort = [[a, r.stock], [a, r.stock + breite]];
        let fehlt = [
            (s.schiene_tiefe.is_some(), "Tiefe"),
            (s.halterung.belegt(), "Halterung mit Quelle"),
            (voll(&s.quelle), "Quelle"),
        ];
        self.angaben(r, "Führungsschiene", &fehlt, ort);
        let Some(tief) = s.schiene_tiefe.filter(|t| *t > 0.) else { return };
        let feld = [[a - tief, r.stock], [a, r.stock + breite]];
        self.plan.koerper.push(Koerper { seite: r.seite, name: "Führungsschiene".into(), feld, raum: false });
        self.frei_halten(r, feld, |h, mm| format!("Führungsschiene und {h} beanspruchen {mm} mm desselben Raums."));
        if tief > a + RAUSCHEN {
            let text = format!("Die Führungsschiene steht {} mm vor der Fassade.", zahl(tief - a));
            self.stelle(Stellenart::Platz, r, [[a - tief, r.stock], [0., r.stock]], Some(tief - a), text);
        }
    }
}

/// Befestigung und Verschattung an einem Anschluss. `b` darf ein Entwurf sein.
/// Aus DET-03 zählen Vorwandmontage und Laibungsprofil.
pub(crate) fn ableiten(g: &Grundlage, a: &Abdichtung, b: &Befestigung, anschluss: Anschluss) -> Befestigungsplan {
    let plan = Befestigungsplan {
        anschluss,
        stand: stand(g, a, b, anschluss),
        grund: None,
        punkte: vec![],
        achsen: vec![],
        koerper: vec![],
        stellen: vec![],
    };
    let mut s = Sammler { g, a, b, anschluss, plan };
    for r in Rand::alle(g, anschluss) {
        s.grundlagen(&r);
        s.rahmen(&r);
        s.kasten(&r);
        s.fuehrung(&r);
    }
    let mut plan = s.plan;
    plan.stellen = zusammenfassen(plan.stellen);
    plan
}

/// Stand aus Modell und den Eingaben, die diesen Anschluss betreffen.
fn stand(g: &Grundlage, a: &Abdichtung, b: &Befestigung, anschluss: Anschluss) -> String {
    let (a, mut b) = (a.bereinigt(), b.bereinigt());
    b.mittel.retain(|k, _| *k == anschluss);
    if anschluss != Anschluss::Fensterbank || !g.bodentief {
        b.unterbau = Default::default();
    }
    if anschluss == Anschluss::Fensterbank {
        b.sonnenschutz = Default::default();
    }
    let eingabe = serde_json::to_string(&(&b, &a.vorwand, &a.laibungsprofil)).unwrap_or_default();
    kurzhash(&format!("{}\n{}\n{eingabe}", g.modellstand(anschluss), g.typstand()))
}

impl Befestigungsplan {
    /// Gründe, die eine Freigabe verhindern. Leer heißt prüfbar, nicht richtig.
    pub(crate) fn sperren(&self, b: &Befestigung) -> Vec<String> {
        let stellen = self.stellen.iter().filter(|s| s.art.sperrt()).map(|s| format!("{}: {}", s.titel(), s.text));
        let offen = b.offene_tragfaehigkeit().map(|t| format!("Tragfähigkeit: {t}"));
        stellen.chain(offen).collect()
    }
    pub(crate) fn freigabe(&self, d: Option<&Detail>) -> Freigabestand {
        freigabestand(d.and_then(|d| d.freigabe_befestigung.get(&self.anschluss)), &self.stand)
    }
    /// Punkte in Worten, etwa „3 Punkte bei 150, 588, 1026 mm ab Stockecke“.
    pub(crate) fn punkte_text(&self) -> Option<String> {
        let lagen: Vec<String> = self.punkte.iter().map(|p| zahl(*p)).collect();
        let wort = if lagen.len() == 1 { "Punkt" } else { "Punkte" };
        (!lagen.is_empty()).then(|| format!("{} {wort} bei {} mm ab Stockecke", lagen.len(), lagen.join(", ")))
    }
}
