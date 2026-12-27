//! ELT-09 · Eingaben zur Einspeisung eines Verteilers in der Ansicht
//! „Stromlaufplan“: Netzform, Zähler, Überspannungsschutz und Zuleitung.
use super::ansicht::Editor;
use super::eingaben::{Angabefeld, Folge};
use super::leitungsansicht::{als_angabe, querschnitt};
use super::nachweisansicht::{klappfeld, klappfeld_mit};
use super::*;
use crate::app::{bold, txt, INK, WARNUNG};
use eframe::egui::*;

/// Noch nicht angewandte Eingaben zur Einspeisung.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Netzfelder {
    form: Option<Netzform>,
    /// Quelle und Stand der Netzform.
    netzform: Angabefeld,
    zaehler: Angabefeld,
    ableiter: Angabefeld,
    /// Der Verteiler hat begründet kein eigenes Gerät.
    ohne: bool,
    schaltung: Option<Schaltung>,
    leitung: [Angabefeld; 3],
    /// Leiste und Nummern je Ende. Null steht für „offen“.
    enden: [Klemmen; 2],
}
const ENDEN: [Ende; 2] = [Ende::Abgang, Ende::Eingang];

fn endenfelder(n: &Netz) -> [Klemmen; 2] {
    ENDEN.map(|ende| {
        let mut k = n.klemmen(ende).cloned().unwrap_or_default();
        k.leiste = k.leiste.max(1);
        k
    })
}
impl Netzfelder {
    pub fn aus(n: &Netz) -> Self {
        let ableiter = n.ueberspannung.as_ref();
        Self {
            form: n.netzform.as_ref().map(|n| n.form),
            netzform: n
                .netzform
                .as_ref()
                .map(|n| Angabefeld {
                    text: String::new(),
                    quelle: n.quelle.clone(),
                    stand: n.stand.clone(),
                })
                .unwrap_or_default(),
            zaehler: Angabefeld::aus(n.zaehler.as_ref()),
            ableiter: Angabefeld::aus(ableiter.map(|a| a.angabe())),
            ohne: matches!(ableiter, Some(Ueberspannungsschutz::Ohne { .. })),
            schaltung: match ableiter {
                Some(Ueberspannungsschutz::Geraet { schaltung, .. }) => *schaltung,
                _ => None,
            },
            leitung: Angabefeld::leitung(&n.zuleitung),
            enden: endenfelder(n),
        }
    }
    /// Neu vergebene Klemmen in die Felder übernehmen.
    pub fn klemmen_nachfuehren(&mut self, n: &Netz) {
        self.enden = endenfelder(n);
    }
}

pub(super) fn einspeisung(e: &mut Editor, ui: &mut Ui, id: u32, v: &Verteiler, folge: &mut Folge) {
    ui.separator();
    ui.label(bold("Einspeisung", 14.));
    netzform(e, ui, id, v, folge);
    let am_netz = v.einspeisung.is_none();
    let f = &mut e.felder.netz;
    let gesetzt = v.netz.zaehler.as_ref().map(|a| a.text.trim().to_string());
    if let Some(setzen) = klappfeld_mit(
        ui,
        ("Zähler", "elektro.zaehler", am_netz),
        gesetzt,
        "Zähler in der Zuleitung, hinter deren Schutzorgan.",
        &mut f.zaehler,
        |ui, f| {
            ui.add(
                TextEdit::singleline(&mut f.text)
                    .char_limit(96)
                    .desired_width(292.)
                    .hint_text("Typ des Zählers"),
            );
            text_ok(&f.text, 96)
        },
    ) {
        folge.vorgaenge.push(Vorgang::ZaehlerSetzen {
            verteiler: id,
            angabe: setzen.then(|| als_angabe(&f.zaehler)),
        });
    }
    ableiter(ui, f, id, v, folge);
    leitung(ui, f, id, v, folge);
    for (i, ende) in ENDEN.into_iter().enumerate() {
        // Die Klemmen am Netzanschluss führt das Modell nicht.
        if ende == Ende::Eingang || !am_netz {
            anschluss(e, ui, (id, i, ende), v, folge);
        }
    }
    ui.label(txt(
        "Schutzorgan und Nennstrom der Zuleitung stehen unter „Bemessung“.",
    ));
}

fn netzform(e: &mut Editor, ui: &mut Ui, id: u32, v: &Verteiler, folge: &mut Folge) {
    let eigene = v.netz.netzform.as_ref();
    let wirksam = e.entwurf.netzform(id);
    if let (None, Some((n, quelle))) = (eigene, &wirksam) {
        ui.label(txt(format!("Netzform {}, {quelle}", n.titel())).color(INK));
    }
    let f = &mut e.felder.netz;
    let (form, quelle) = (&mut f.form, &mut f.netzform);
    let gesetzt = eigene.map(|n| n.form.titel().to_string());
    let titel = if wirksam.is_some() && eigene.is_none() {
        "Eigene Netzform"
    } else {
        "Netzform"
    };
    if let Some(setzen) = klappfeld_mit(
        ui,
        (titel, "elektro.netzform", wirksam.is_none()),
        gesetzt,
        "TN-C führt einen PEN bis in diesen Verteiler, bei TN-C-S wird er hier aufgeteilt.",
        quelle,
        |ui, _| {
            ui.horizontal_wrapped(|ui| {
                for n in Netzform::ALLE {
                    ui.selectable_value(form, Some(n), n.titel());
                }
            });
            form.is_some()
        },
    ) {
        let angabe = form.filter(|_| setzen).map(|form| Netzangabe {
            form,
            quelle: quelle.quelle.trim().into(),
            stand: quelle.stand.trim().into(),
        });
        folge.vorgaenge.push(Vorgang::NetzformSetzen {
            verteiler: id,
            netzform: angabe,
        });
    }
}

fn ableiter(ui: &mut Ui, f: &mut Netzfelder, id: u32, v: &Verteiler, folge: &mut Folge) {
    let gesetzt = v.netz.ueberspannung.as_ref().map(|a| match a {
        Ueberspannungsschutz::Geraet { angabe, .. } => angabe.text.trim().to_string(),
        Ueberspannungsschutz::Ohne { .. } => "entfällt".into(),
    });
    let (ohne, schaltung) = (&mut f.ohne, &mut f.schaltung);
    if let Some(setzen) = klappfeld_mit(
        ui,
        (
            "Überspannungsschutz",
            "elektro.ableiter",
            v.einspeisung.is_none(),
        ),
        gesetzt,
        "Gerät an den Sammelschienen, vor den Fehlerstrom-Schutzgeräten.",
        &mut f.ableiter,
        |ui, f| {
            ui.checkbox(ohne, "entfällt mit Begründung");
            let platz = if *ohne {
                "Begründung"
            } else {
                "Typ des Ableiters"
            };
            ui.add(
                TextEdit::singleline(&mut f.text)
                    .char_limit(96)
                    .desired_width(292.)
                    .hint_text(platz),
            );
            if !*ohne {
                ui.horizontal_wrapped(|ui| {
                    ui.label(txt("Schaltung"));
                    ui.selectable_value(schaltung, None, "offen");
                    for s in Schaltung::ALLE {
                        ui.selectable_value(schaltung, Some(s), s.titel());
                    }
                });
            }
            text_ok(&f.text, 96)
        },
    ) {
        let angabe = als_angabe(&f.ableiter);
        let schutz = if f.ohne {
            Ueberspannungsschutz::Ohne { angabe }
        } else {
            Ueberspannungsschutz::Geraet {
                angabe,
                schaltung: f.schaltung,
            }
        };
        folge.vorgaenge.push(Vorgang::UeberspannungsschutzSetzen {
            verteiler: id,
            schutz: setzen.then_some(schutz),
        });
    }
}

fn leitung(ui: &mut Ui, f: &mut Netzfelder, id: u32, v: &Verteiler, folge: &mut Folge) {
    let alt = &v.netz.zuleitung;
    let text = |a: &Option<Angabe>| a.as_ref().map(|a| a.text.trim().to_string());
    let flaeche = alt.querschnitt.as_ref();
    let gesetzt = [
        text(&alt.typ),
        flaeche.map(|b| mit_einheit(b.wert, "mm²")),
        text(&alt.verlegeart),
    ];
    let texte = [
        ("Leitungstyp der Zuleitung", "Bezeichnung mit Aderzahl"),
        ("Querschnitt der Zuleitung", "Leiterquerschnitt in mm²"),
        ("Verlegeart der Zuleitung", "Bezeichnung aus deiner Planung"),
    ];
    for (i, ((titel, platz), gesetzt)) in texte.into_iter().zip(gesetzt).enumerate() {
        let f = &mut f.leitung[i];
        let gueltig = |t: &str| {
            if i == 1 {
                querschnitt(t).is_some()
            } else {
                text_ok(t, 96)
            }
        };
        let hinweis = "Angabe aus deiner Planung. Das Programm bemisst die Zuleitung nicht.";
        let Some(setzen) = klappfeld(ui, titel, gesetzt, (hinweis, platz), f, gueltig) else {
            continue;
        };
        let mut neu = alt.clone();
        match i {
            0 => neu.typ = setzen.then(|| als_angabe(f)),
            1 => {
                neu.querschnitt = querschnitt(&f.text).filter(|_| setzen).map(|wert| Beleg {
                    wert,
                    quelle: f.quelle.trim().into(),
                    stand: f.stand.trim().into(),
                });
            }
            _ => neu.verlegeart = setzen.then(|| als_angabe(f)),
        }
        folge.vorgaenge.push(Vorgang::ZuleitungSetzen {
            verteiler: id,
            leitung: neu,
        });
    }
}

/// Ein Ende der Zuleitung: am Gerät, an den nächsten freien Klemmen oder mit
/// Nummern von Hand.
fn anschluss(
    e: &mut Editor,
    ui: &mut Ui,
    (id, i, ende): (u32, usize, Ende),
    v: &Verteiler,
    folge: &mut Folge,
) {
    let leiter = e.entwurf.zuleiter(id);
    let f = &mut e.felder.netz.enden[i];
    let stand = v.netz.ende(ende);
    let text = match stand {
        None => "offen".into(),
        Some(Anschluss::Geraet) => "am Gerät".into(),
        Some(Anschluss::Klemmen(k)) => k.text(),
    };
    let ort = match ende {
        Ende::Abgang => "Abgang im vorgelagerten Verteiler",
        Ende::Eingang => "Eingang in diesem Verteiler",
    };
    let farbe = if stand.is_some() { INK } else { WARNUNG };
    let mut neu = None;
    CollapsingHeader::new(txt(format!("{ort} · {text}")).color(farbe))
        .id_salt(("elektro.ende", i))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(DragValue::new(&mut f.leiste).range(1..=99).prefix("XD"));
                if ui
                    .add_enabled(leiter.is_some(), Button::new("Nächste freie Klemmen"))
                    .on_disabled_hover_text("Zuerst die Netzform festlegen.")
                    .clicked()
                {
                    folge.vorgaenge.push(Vorgang::ZuleitungKlemmen {
                        verteiler: id,
                        ende,
                        leiste: f.leiste,
                    });
                }
                let am_geraet = stand == Some(&Anschluss::Geraet);
                if !am_geraet && ui.button("Am Gerät").clicked() {
                    neu = Some(Some(Anschluss::Geraet));
                }
                if stand.is_some() && ui.button("Zurücknehmen").clicked() {
                    neu = Some(None);
                }
            });
            let mut alle: BTreeSet<Leiter> = leiter.into_iter().flatten().collect();
            alle.extend(f.nummern.keys());
            ui.horizontal_wrapped(|ui| {
                for l in alle {
                    let wert = f.nummern.entry(l).or_insert(0);
                    super::stromlaufansicht::nummernfeld(ui, l, wert);
                }
            });
            let nummern: BTreeMap<Leiter, u16> = f
                .nummern
                .iter()
                .filter(|(_, n)| **n > 0)
                .map(|(l, n)| (*l, *n))
                .collect();
            let klemmen = Klemmen {
                leiste: f.leiste,
                nummern,
            };
            let geaendert = !klemmen.is_empty() && v.netz.klemmen(ende) != Some(&klemmen);
            if ui
                .add_enabled(geaendert, Button::new("Nummern ansetzen"))
                .clicked()
            {
                neu = Some(Some(Anschluss::Klemmen(klemmen)));
            }
        });
    if let Some(anschluss) = neu {
        folge.vorgaenge.push(Vorgang::ZuleitungAnschliessen {
            verteiler: id,
            ende,
            anschluss,
        });
    }
}
