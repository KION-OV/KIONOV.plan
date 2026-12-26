//! Bausteine der Eigenschaften: Textpuffer, Quellen, Gleichzeitigkeit und
//! die Ergebnisse eines Rechenschritts.
use super::ansicht::Auswahl;
use super::rechnung::Bilanz;
use super::stromlaufansicht::Klemmenfeld;
use super::tabellen::watt;
use super::*;
use crate::app::{bold, txt, GUT, INK, RED, TEAL, WARNUNG};
use eframe::egui::*;

/// Noch nicht angewandte Texteingaben der Auswahl.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Felder {
    pub name: String,
    /// Gleichzeitigkeit des Stromkreises oder Verteilers.
    pub anteil: f64,
    pub quelle: String,
    pub stand: String,
    /// Quelle zur Leistung oder zum Faktor von Verbrauchern.
    pub wertquelle: String,
    pub wertstand: String,
    /// ELT-05: Leitungstyp, Querschnitt und Verlegeart.
    pub leitung: [Angabefeld; 3],
    /// ELT-06: Kennwerte der Auswahl.
    pub kennwerte: BTreeMap<Kennwert, Angabefeld>,
    /// Querschnitt und Belastbarkeit einer neuen Stufe.
    pub stufe: (String, Angabefeld),
    /// ELT-08: Schutzorgan, Ausnahme und Selektivitätsgrenze.
    pub organ: Angabefeld,
    pub ausnahme: Angabefeld,
    pub selektivitaet: Angabefeld,
    /// ELT-09: Klemmen und ein neues Fehlerstrom-Schutzgerät.
    pub klemmen: Klemmenfeld,
    pub geraet: Angabefeld,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Angabefeld {
    pub text: String,
    pub quelle: String,
    pub stand: String,
}
impl Angabefeld {
    pub fn aus_beleg(b: &Beleg) -> Self {
        Self {
            text: unveraendert(b.wert),
            quelle: b.quelle.clone(),
            stand: b.stand.clone(),
        }
    }
    fn aus(a: Option<&Angabe>) -> Self {
        a.map_or_else(Self::default, |a| Self {
            text: a.text.clone(),
            quelle: a.quelle.clone(),
            stand: a.stand.clone(),
        })
    }
}
impl Felder {
    fn bemessung(&mut self, b: &Bemessung) {
        self.kennwerte = b
            .kennwerte
            .iter()
            .map(|(&kw, b)| (kw, Angabefeld::aus_beleg(b)))
            .collect();
        self.organ = Angabefeld::aus(b.organ.as_ref());
        self.ausnahme = Angabefeld::aus(b.ohne_fehlerstrom.as_ref());
        self.selektivitaet = b
            .selektivitaet
            .as_ref()
            .map(|s| Angabefeld::aus_beleg(&s.grenze))
            .unwrap_or_default();
    }
    pub fn fuer(a: &Auswahl, e: &Elektro) -> Self {
        let mut f = Self {
            anteil: 1.,
            ..Default::default()
        };
        let beleg = match a {
            Auswahl::Verteiler(id) => e.verteiler.get(id).and_then(|v| {
                f.name = v.name.clone();
                f.bemessung(&v.bemessung);
                v.gleichzeitigkeit.as_ref()
            }),
            Auswahl::Kreis(nr) => e.kreise.get(nr).and_then(|k| {
                f.name = k.name.clone();
                f.bemessung(&k.bemessung);
                f.klemmen = Klemmenfeld::aus(&k.klemmen);
                let l = &k.leitung;
                let querschnitt = l.querschnitt.as_ref().map(|b| Angabefeld {
                    text: b.wert.to_string().replace('.', ","),
                    quelle: b.quelle.clone(),
                    stand: b.stand.clone(),
                });
                f.leitung = [
                    Angabefeld::aus(l.typ.as_ref()),
                    querschnitt.unwrap_or_default(),
                    Angabefeld::aus(l.verlegeart.as_ref()),
                ];
                k.gleichzeitigkeit.as_ref()
            }),
            Auswahl::Verbraucher(key) => {
                if let Some(b) = e.verbraucher.get(key).and_then(|z| z.leistung.as_ref()) {
                    f.wertquelle = b.quelle.clone();
                    f.wertstand = b.stand.clone();
                }
                None
            }
            Auswahl::Nichts => None,
        };
        if let Some(b) = beleg {
            f.anteil = b.wert;
            f.quelle = b.quelle.clone();
            f.stand = b.stand.clone();
        }
        f
    }
}

/// Was nach dem Zeichnen zu tun ist.
#[derive(Default)]
pub(super) struct Folge {
    pub vorgaenge: Vec<Vorgang>,
    /// Sofortiger Wechsel der Auswahl.
    pub auswahl: Option<Auswahl>,
    /// Auswahl nach erfolgreichem Vorgang, etwa ein neuer Stromkreis.
    pub danach: Option<Auswahl>,
    pub ziel: Option<Ziel>,
}

pub(super) fn quellenfelder(ui: &mut Ui, quelle: &mut String, stand: &mut String) {
    ui.add(
        TextEdit::singleline(quelle)
            .char_limit(120)
            .desired_width(292.)
            .hint_text("Quelle, z. B. Datenblatt und Position"),
    );
    ui.add(
        TextEdit::singleline(stand)
            .char_limit(40)
            .desired_width(170.)
            .hint_text("Stand oder Ausgabe"),
    );
}

/// Eingabe der Gleichzeitigkeit. Liefert den neuen Beleg oder die Rücknahme.
pub(super) fn gleichzeitigkeit(
    ui: &mut Ui,
    f: &mut Felder,
    gesetzt: Option<&Beleg>,
) -> Option<Option<Beleg>> {
    let mut out = None;
    ui.separator();
    ui.label(bold("Gleichzeitigkeit", 14.));
    if gesetzt.is_none() {
        ui.label(
            txt("Noch nicht belegt. Bis dahin wird ohne Abminderung gerechnet.").color(WARNUNG),
        );
    }
    ui.add(
        DragValue::new(&mut f.anteil)
            .range(0.0..=1.)
            .speed(0.01)
            .max_decimals(3)
            .prefix("Faktor "),
    );
    quellenfelder(ui, &mut f.quelle, &mut f.stand);
    ui.horizontal(|ui| {
        let vollstaendig = text_ok(&f.quelle, 120) && text_ok(&f.stand, 40);
        if ui
            .add_enabled(vollstaendig, Button::new("Annahme ansetzen"))
            .on_disabled_hover_text("Quelle und Stand angeben.")
            .clicked()
        {
            out = Some(Some(Beleg {
                wert: f.anteil,
                quelle: f.quelle.trim().into(),
                stand: f.stand.trim().into(),
            }));
        }
        if gesetzt.is_some() && ui.button("Zurücknehmen").clicked() {
            out = Some(None);
        }
    });
    out
}

pub(super) fn ergebnis(ui: &mut Ui, b: Option<&Bilanz>) {
    ui.separator();
    let Some(b) = b else {
        ui.label(txt("Kein gültiges Ergebnis.").color(RED));
        return;
    };
    ui.horizontal(|ui| {
        ui.label(bold(format!("Summe {}", watt(b.summe)), 15.).color(TEAL));
        ui.label(if b.geklaert() {
            txt("alle Eingaben belegt").color(GUT)
        } else {
            txt("ungeklärt").color(WARNUNG)
        });
    });
    Grid::new("elektro.phasen")
        .spacing(vec2(16., 5.))
        .show(ui, |ui| {
            for t in ["", "Anschluss", "mit Gleichz."] {
                ui.label(txt(t));
            }
            ui.end_row();
            for (i, t) in ["L1", "L2", "L3", "ohne Phase"].into_iter().enumerate() {
                if i == 3 && b.luecken[2] == 0 {
                    continue;
                }
                ui.label(txt(t).color(INK));
                ui.label(txt(watt(b.inst[i])).color(INK));
                ui.label(txt(watt(b.nach[i])).color(INK));
                ui.end_row();
            }
            ui.label(txt("gesamt").color(INK));
            ui.label(txt(watt(b.anschluss)).color(INK));
            ui.label(txt(watt(b.summe)).color(INK));
            ui.end_row();
        });
    ui.label(txt(format!(
        "Größter Unterschied der Phasen {}",
        watt(b.schieflast)
    )));
    for w in &b.warnungen {
        ui.label(txt(w).color(WARNUNG));
    }
    ui.label(txt(format!("Eingabestand {}", b.eingaben)))
        .on_hover_text("Prüfsumme aller Eingaben dieses Rechenschritts");
}

pub(super) fn sprung(ui: &mut Ui, pending: bool, ziel: Ziel, folge: &mut Folge) {
    let text = match ziel {
        Ziel::Bauteil(..) => "Im Grundriss zeigen",
        Ziel::Netzpunkt(_) => "Im Leitungsnetz zeigen",
        Ziel::Strecke(_) => "Strecke zeigen",
    };
    if ui
        .add_enabled(!pending, Button::new(text))
        .on_disabled_hover_text("Zuerst die Vorschau übernehmen oder verwerfen.")
        .clicked()
    {
        folge.ziel = Some(ziel);
    }
}

/// Bezeichnung mit eigener Schaltfläche. Ein leeres Feld bleibt so bedienbar.
pub(super) fn bezeichnung(ui: &mut Ui, f: &mut Felder, bisher: &str, setzen: impl FnOnce(String)) {
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(&mut f.name)
                .char_limit(64)
                .desired_width(196.)
                .hint_text("Bezeichnung"),
        );
        let neu = f.name.trim();
        if ui
            .add_enabled(!neu.is_empty() && neu != bisher, Button::new("Umbenennen"))
            .clicked()
        {
            setzen(neu.to_string());
        }
    });
}

pub(super) fn phasenwahl(ui: &mut Ui, aktuell: Option<Phase>) -> Option<Option<Phase>> {
    let mut out = None;
    ui.horizontal_wrapped(|ui| {
        for p in std::iter::once(None).chain(Phase::ALLE.map(Some)) {
            let text = p.map_or("offen", Phase::titel);
            if ui.selectable_label(aktuell == p, text).clicked() && aktuell != p {
                out = Some(p);
            }
        }
    });
    out
}
