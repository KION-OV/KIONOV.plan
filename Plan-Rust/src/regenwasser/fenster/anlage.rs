//! REG-02 · Seite einer Anlage im Bereich „Dachentwässerung“: Grundriss mit
//! den angeschlossenen Flächen, Ergebnis je Regendauer, Befunde, Rechenweg und
//! Eingaben mit Quelle.
use super::*;
use crate::app::{TEAL, WARNUNG};
use crate::regenwasser::speicher::{self, Anlage, Bilanz, HERKUNFT, REIHENWAHL};
use crate::regenwasser::versickerung::ART;
use crate::trinkwasser::block::{Block, Stufe};
use crate::trinkwasser::inhalt::{kopf, rechts, wert};
use crate::trinkwasser::maske::{Eintrag, Maske};
use crate::trinkwasser::nachweis;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::regenwasser) enum Seite {
    #[default]
    Dach,
    /// REG-04: Weg des Wassers auf dem Grundstück.
    Netz,
    Anlage(Anlage),
}

/// Ergebnis zu genau einem Planstand und einer vorgemerkten Änderung.
struct Stand {
    revision: [u64; 2],
    anlage: Anlage,
    vorgemerkt: Option<Vorgang>,
    /// Eingaben dieser Anlage für die Maske.
    eigene: Block,
    /// Angaben, mit denen gerechnet wird, auch mit geteilter Regenreihe.
    angaben: Block,
    ergebnis: R<Bilanz>,
}

#[derive(Default)]
pub(in crate::regenwasser) struct Bearbeitung {
    pub maske: Maske,
    /// Geprüfte, noch nicht übernommene Änderung.
    pub vorgemerkt: Option<Vorgang>,
    stand: Option<Stand>,
}
impl Bearbeitung {
    pub fn offen(&self) -> bool {
        self.vorgemerkt.is_some() || self.maske.geaendert()
    }
    pub fn verwerfen(&mut self) {
        self.vorgemerkt = None;
        self.stand = None;
        self.maske.zuruecksetzen();
    }
}

impl Plan {
    /// Rechnet nur bei geändertem Plan, anderer Seite oder neuer Vormerkung.
    pub(super) fn anlage_rechnen(&self, e: &mut Editor) {
        let Seite::Anlage(anlage) = e.seite else {
            return;
        };
        let revision = self.entwaesserung_stand();
        let x = &mut e.anlage;
        if x.stand.as_ref().is_some_and(|s| {
            s.revision == revision && s.anlage == anlage && s.vorgemerkt == x.vorgemerkt
        }) {
            return;
        }
        let neu = x.vorgemerkt.as_ref().map(|v| v.anwenden(&self.book));
        let book: &crate::detail::Book = match &neu {
            Some(Ok((b, _))) => b,
            _ => &self.book,
        };
        let ergebnis = match &neu {
            Some(Err(g)) => Err(g.clone()),
            _ => speicher::auswerten_mit(&self.doc, book, anlage),
        };
        x.stand = Some(Stand {
            revision,
            anlage,
            vorgemerkt: x.vorgemerkt.clone(),
            eigene: anlage.angaben(&book.regenwasser).clone(),
            angaben: anlage.wirksam(&book.regenwasser),
            ergebnis,
        });
        x.maske.nachladen();
    }

    pub(super) fn anlage_vormerken(&self, e: &mut Editor, v: Vorgang) -> R<()> {
        v.anwenden(&self.book)?;
        e.anlage.vorgemerkt = Some(v);
        e.anlage.maske.abschliessen();
        Ok(())
    }

    pub(super) fn anlage_uebernehmen(&mut self, e: &mut Editor) -> R<()> {
        let v = e
            .anlage
            .vorgemerkt
            .clone()
            .ok_or("Es ist nichts vorgemerkt.")?;
        self.regenwasser_setzen(&[v])?;
        e.beenden();
        e.letzter = Some(self.entwaesserung_stand());
        Ok(())
    }
}

/// Umschalter zwischen Dachflächen, Grundstück und Anlagen.
pub(super) fn seiten(ui: &mut Ui, e: &Editor) -> Option<Tat> {
    let mut tat = None;
    ui.horizontal_wrapped(|ui| {
        let anlagen = Anlage::ALLE.iter().map(|a| (Seite::Anlage(*a), a.name()));
        let feste = [(Seite::Dach, "Dachflächen"), (Seite::Netz, "Grundstück")];
        for (s, name) in feste.into_iter().chain(anlagen) {
            if ui.selectable_label(e.seite == s, name).clicked() && e.seite != s {
                tat = Some(Tat::Seite(s));
            }
        }
    });
    tat
}

pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 580.;
    let s = e.anlage.stand.take()?;
    e.auswahl = Auswahl::Rohre(s.angaben.bezug.iter().cloned().collect());
    // Ohne Dach gibt es keinen Grundriss mit Teilflächen.
    let plan = e.bild.as_ref().and_then(Bild::gezeigt).is_some();
    let tat = if plan && u.w >= 1000. {
        ui.horizontal_top(|ui| {
            let links = vec2(u.w - SPALTE - 32., u.h);
            feld(ui, links, |ui| grundriss::zeigen(ui, links, u, e));
            ui.add_space(12.);
            feld(ui, vec2(SPALTE, u.h), |ui| spalte(ui, u.h, u, e, &s))
        })
        .inner
    } else {
        let mut h = u.h;
        if plan {
            let oben = vec2(u.w, (u.h * 0.3).max(120.));
            feld(ui, oben, |ui| grundriss::zeigen(ui, oben, u, e));
            h = (u.h - oben.y - 12.).max(190.);
        }
        feld(ui, vec2(u.w, h), |ui| spalte(ui, h, u, e, &s))
    };
    e.anlage.stand = Some(s);
    tat
}

fn spalte(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor, s: &Stand) -> Option<Tat> {
    let form = s.anlage.form();
    let fuss = if e.anlage.vorgemerkt.is_some() || e.anlage.maske.fehler.is_some() {
        100.
    } else {
        56.
    };
    ScrollArea::both()
        .id_salt(("regen-anlage", s.anlage.key()))
        .max_height((h - fuss).max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if s.angaben.is_empty() {
                ui.label(txt(
                    "Fallrohre zuordnen, Regenreihe für den Ort und die Kennwerte mit Quelle eintragen. Danach erscheint hier das Ergebnis.",
                ));
            } else {
                match &s.ergebnis {
                    Ok(b) => {
                        ergebnis(ui, s, b);
                        nachweis::befunde(ui, &b.meldungen, None);
                        ui.add_space(6.);
                        ui.label(bold("Rechenweg", 13.));
                        let titel = |k: &str| s.anlage.titel(k, &s.angaben);
                        nachweis::rechenweg(ui, &b.stand, s.anlage.key(), &titel);
                    }
                    Err(g) => {
                        ui.label(txt(g.as_str()).color(RED));
                    }
                }
            }
            ui.separator();
            let rohre = rohre(u, s);
            let m = &mut e.anlage.maske;
            m.laden(s.anlage.key(), form, Some(&s.eigene));
            m.zeigen(ui, form, &auswahl(s.anlage), &rohre);
        });
    ui.separator();
    if e.verwerfen {
        let mut tat = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Eingaben verwerfen?", 14.).color(RED));
            if ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
            if ui.add(knopf("Weiter bearbeiten", true)).clicked() {
                tat = Some(Tat::Weiter);
            }
        });
        return tat;
    }
    let mut tat = None;
    if e.anlage.vorgemerkt.is_some() {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Vorschau · noch nicht übernommen", 13.).color(TEAL));
            let frei = !e.anlage.maske.geaendert() && s.ergebnis.is_ok();
            if ui
                .add_enabled(frei, knopf("Übernehmen", true))
                .on_disabled_hover_text("Zuerst die neuen Eingaben vormerken oder zurücksetzen.")
                .clicked()
            {
                tat = Some(Tat::AnlageUebernehmen);
            }
            if ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
        });
    }
    if let Some(b) = e.anlage.maske.knoepfe(ui, form) {
        tat = Some(Tat::Vormerken(s.anlage.vorgang(b)));
    }
    tat
}

/// Auswahllisten der Form. Ort und Häufigkeit sind freie Texte.
fn auswahl(a: Anlage) -> Vec<(&'static str, Vec<Eintrag>)> {
    match a {
        Anlage::Rueckhaltung => vec![],
        Anlage::Versickerung => {
            let liste = |x: [(&str, &str); 2]| x.map(|(k, n)| (k.to_string(), n.to_string()));
            vec![
                ("art", liste(ART).to_vec()),
                (REIHENWAHL.0, liste(HERKUNFT).to_vec()),
            ]
        }
    }
}

/// Fallrohre mit eigener Einleitstelle. Wer auf ein tieferes Dach entwässert,
/// zählt erst am letzten Rohr.
fn rohre(u: &Umfeld, s: &Stand) -> Vec<Eintrag> {
    let rohre = u.book.regenwasser.fallrohre.iter();
    rohre
        .filter(|f| !matches!(f.ziel, Some(Ziel::Dach { .. })) || s.angaben.bezug.contains(&f.id))
        .map(|f| {
            let bezug = format!("wirksam-fallrohr/{}.wirksam", f.id);
            let a = s.ergebnis.as_ref().ok().and_then(|b| b.wert(&bezug));
            let a = uebersicht::wert(a, 2, "m²");
            (f.id.clone(), format!("{} · abflusswirksam {a}", f.name))
        })
        .collect()
}

fn ergebnis(ui: &mut Ui, s: &Stand, b: &Bilanz) {
    let offen = b.meldungen.iter().any(|m| m.stufe == Stufe::Offen);
    let zeile = |ui: &mut Ui, name: &str, v: Option<f64>, stellen: usize, einheit: &str| {
        let farbe = if v.is_some() { INK } else { WARNUNG };
        let text = format!("{name} {}", uebersicht::wert(v, stellen, einheit));
        ui.label(bold(text, 14.).color(farbe));
    };
    match s.anlage {
        Anlage::Rueckhaltung => {
            let v = b.wert("rueck-volumen.volumen");
            zeile(ui, "Erforderliches Volumen", v, 2, "m³");
            let t = b.wert("rueck-entleerung.dauer");
            zeile(ui, "Entleerungszeit", t, 2, "h");
            zeile(
                ui,
                "Angeschlossen, abflusswirksam",
                b.wert("rueck-flaeche.wirksam"),
                2,
                "m²",
            );
            rueckhaltung(ui, s, b, v);
        }
        Anlage::Versickerung => {
            let art = s.angaben.text("art");
            let groesster = if art == Some("rigole") {
                let l = b.wert("sicker-laenge.laenge");
                zeile(ui, "Erforderliche Rigolenlänge", l, 2, "m");
                let v = b.wert("sicker-laenge.volumen");
                zeile(ui, "Speichervolumen der Rigole", v, 2, "m³");
                l
            } else {
                let v = b.wert("sicker-volumen.volumen");
                zeile(ui, "Erforderliches Muldenvolumen", v, 2, "m³");
                let h = b.wert("sicker-volumen.einstau");
                zeile(ui, "Einstauhöhe", h, 2, "m");
                v
            };
            let t = b.wert("sicker-entleerung.dauer");
            zeile(ui, "Entleerungszeit", t, 2, "h");
            let g = b.wert("sicker-grundwasser.abstand");
            zeile(ui, "Abstand zum Grundwasser", g, 2, "m");
            versickerung(ui, s, b, groesster);
        }
    }
    let text = if offen {
        "Vorbemessung mit offenen Angaben"
    } else {
        "Vorbemessung, bis eine Fachperson sie freigibt"
    };
    ui.label(txt(text));
}

/// Zeilen der Regenreihe nach Dauer, mit ihrer Nummer im Rechenmodell.
fn stufen(b: &Block) -> Vec<(usize, f64, f64)> {
    let mut out: Vec<(usize, f64, f64)> = b
        .posten
        .iter()
        .enumerate()
        .filter_map(|(i, p)| Some((i, *p.werte.get("dauer")?, *p.werte.get("spende")?)))
        .collect();
    out.sort_by(|x, y| x.1.total_cmp(&y.1));
    out
}
/// Steht neben der Dauer, die den größten Wert liefert.
fn marke(ui: &mut Ui, wert: Option<f64>, groesster: Option<f64>) {
    if wert.is_some_and(|w| w > 0. && Some(w) == groesster) {
        ui.label(bold("maßgebend", 12.).color(TEAL));
    } else {
        ui.label("");
    }
}

fn rueckhaltung(ui: &mut Ui, s: &Stand, b: &Bilanz, groesstes: Option<f64>) {
    // BIM-23: Auch ein Retentionsdach bringt einen Speicher mit.
    let bilanz = s.angaben.wert("speicher").is_some() || b.wert("rueck-bilanz-000.speicher").is_some();
    let mut spalten = vec![("min", 48.), ("l/(s·ha)", 60.), ("Erf. m³", 58.)];
    if bilanz {
        spalten.extend([
            ("Zulauf m³", 68.),
            ("Ablauf m³", 68.),
            ("Speicher m³", 80.),
            ("Überlauf m³", 80.),
        ]);
    }
    Grid::new("regen.rueckhaltung")
        .striped(true)
        .min_col_width(20.)
        .spacing(vec2(8., 4.))
        .show(ui, |ui| {
            kopf(ui, &["Regendauer"], &spalten);
            for (i, dauer, spende) in stufen(&s.angaben) {
                let v = b.wert(&format!("rueck-dauer-{i:03}.erforderlich"));
                marke(ui, v, groesstes);
                rechts(ui, 48., &zahl(dauer, 0), INK, false);
                wert(ui, 60., Some(spende), 1);
                wert(ui, 58., v, 2);
                if bilanz {
                    for (key, breite) in [
                        ("zulauf", 68.),
                        ("ablauf", 68.),
                        ("speicher", 80.),
                        ("ueberlauf", 80.),
                    ] {
                        wert(ui, breite, b.wert(&format!("rueck-bilanz-{i:03}.{key}")), 2);
                    }
                }
                ui.end_row();
            }
        });
}

fn versickerung(ui: &mut Ui, s: &Stand, b: &Bilanz, groesster: Option<f64>) {
    let (key, titel) = match s.angaben.text("art") {
        Some("rigole") => ("laenge", "Länge m"),
        Some(_) => ("volumen", "Volumen m³"),
        None => return,
    };
    Grid::new("regen.versickerung")
        .striped(true)
        .min_col_width(20.)
        .spacing(vec2(8., 4.))
        .show(ui, |ui| {
            let spalten = [("min", 48.), ("l/(s·ha)", 60.), (titel, 84.)];
            kopf(ui, &["Regendauer"], &spalten);
            for (i, dauer, spende) in stufen(&s.angaben) {
                let v = b.wert(&format!("sicker-dauer-{i:03}.{key}"));
                marke(ui, v, groesster);
                rechts(ui, 48., &zahl(dauer, 0), INK, false);
                wert(ui, 60., Some(spende), 1);
                wert(ui, 84., v, 2);
                ui.end_row();
            }
        });
}
