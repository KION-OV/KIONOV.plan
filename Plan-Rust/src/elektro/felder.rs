//! Eigenschaften der Auswahl. Jede Eingabe wird ein [`Vorgang`] auf der
//! Vorschau. Texte und Belege wirken erst mit ihrer Schaltfläche.
use super::ansicht::{Ansicht, Auswahl, Editor};
use super::eingaben::*;
use super::rechnung::{kreis_schritt, verteiler_schritt, Bilanz};
use super::tabellen::watt;
use super::*;
use crate::{
    app::{bold, txt, GUT, INK, RED, TEAL, WARNUNG},
    detail_ui::button,
};
use eframe::egui::*;

fn naechster_kreis(e: &Elektro) -> Option<u16> {
    (1..=999).find(|n| !e.kreise.contains_key(n))
}

pub(super) fn eigenschaften(e: &mut Editor, ui: &mut Ui) -> Folge {
    match e.auswahl.clone() {
        Auswahl::Nichts => anlegen(e, ui),
        Auswahl::Verteiler(id) if e.ansicht == Ansicht::Bemessung => {
            super::nachweisansicht::verteiler(e, ui, id)
        }
        Auswahl::Verteiler(id) if e.ansicht == Ansicht::Stromlauf => {
            super::stromlaufansicht::verteiler(e, ui, id)
        }
        Auswahl::Verteiler(id) => verteiler(e, ui, id),
        Auswahl::Kreis(nr) if e.ansicht == Ansicht::Stromlauf => {
            super::stromlaufansicht::kreis(e, ui, nr)
        }
        Auswahl::Kreis(nr) if e.ansicht == Ansicht::Bemessung => {
            super::nachweisansicht::kreis(e, ui, nr)
        }
        Auswahl::Kreis(nr) if e.ansicht == Ansicht::Leitungen => {
            super::leitungsansicht::kreis(e, ui, nr)
        }
        Auswahl::Kreis(nr) => kreis(e, ui, nr),
        Auswahl::Verbraucher(key) => verbraucher(e, ui, &key),
    }
}

fn anlegen(e: &Editor, ui: &mut Ui) -> Folge {
    let mut folge = Folge::default();
    ui.label(bold("Nichts ausgewählt", 16.));
    ui.label(txt(
        "Wähle links einen Verteiler, Stromkreis oder Verbraucher.",
    ));
    ui.add_space(8.);
    if button(ui, 170., "Verteiler anlegen", false).clicked() {
        let id = e.entwurf.verteiler.keys().next_back().map_or(1, |k| k + 1);
        folge.vorgaenge.push(Vorgang::VerteilerSetzen {
            verteiler: id,
            name: format!("Verteiler {id}"),
            netzpunkt: None,
            einspeisung: None,
        });
        folge.danach = Some(Auswahl::Verteiler(id));
    }
    if e.ansicht == Ansicht::Stromlauf {
        super::stromlaufansicht::uebersicht(e, ui, &mut folge);
    }
    folge
}

fn verteiler(e: &mut Editor, ui: &mut Ui, id: u32) -> Folge {
    let mut folge = Folge::default();
    let pending = e.pending();
    let Some(v) = e.entwurf.verteiler.get(&id).cloned() else {
        folge.auswahl = Some(Auswahl::Nichts);
        return folge;
    };
    let setzen = |name: String, netzpunkt, einspeisung| Vorgang::VerteilerSetzen {
        verteiler: id,
        name,
        netzpunkt,
        einspeisung,
    };
    ui.label(bold(&v.name, 16.));
    bezeichnung(ui, &mut e.felder, &v.name, |name| {
        folge
            .vorgaenge
            .push(setzen(name, v.netzpunkt, v.einspeisung))
    });
    ui.label(txt("Zentrale im Leitungsnetz"));
    let zentrale = |p: u32| {
        e.modell.zentralen.get(&p).map_or_else(
            || format!("Netzpunkt {p} fehlt"),
            |z| format!("{} · {}", z.name, z.ebenenname),
        )
    };
    ComboBox::from_id_salt("elektro.zentrale")
        .width(270.)
        .selected_text(v.netzpunkt.map_or_else(|| "keine".into(), zentrale))
        .show_ui(ui, |ui| {
            for p in std::iter::once(None).chain(e.modell.zentralen.keys().copied().map(Some)) {
                let text = p.map_or_else(|| "keine".into(), zentrale);
                if ui.selectable_label(v.netzpunkt == p, text).clicked() && v.netzpunkt != p {
                    folge
                        .vorgaenge
                        .push(setzen(v.name.clone(), p, v.einspeisung));
                }
            }
        });
    ui.label(txt("Einspeisung"));
    let vor = |x: u32| {
        e.entwurf
            .verteiler
            .get(&x)
            .map_or_else(String::new, |q| q.name.clone())
    };
    ComboBox::from_id_salt("elektro.einspeisung")
        .width(270.)
        .selected_text(v.einspeisung.map_or_else(|| "Netzanschluss".into(), vor))
        .show_ui(ui, |ui| {
            for x in std::iter::once(None).chain(
                e.entwurf
                    .verteiler
                    .keys()
                    .copied()
                    .filter(|x| *x != id)
                    .map(Some),
            ) {
                let text = x.map_or_else(|| "Netzanschluss".into(), vor);
                if ui.selectable_label(v.einspeisung == x, text).clicked() && v.einspeisung != x {
                    folge.vorgaenge.push(setzen(v.name.clone(), v.netzpunkt, x));
                }
            }
        });
    if let Some(beleg) = gleichzeitigkeit(ui, &mut e.felder, v.gleichzeitigkeit.as_ref()) {
        folge.vorgaenge.push(Vorgang::VerteilerGleichzeitigkeit {
            verteiler: id,
            beleg,
        });
    }
    ergebnis(ui, Bilanz::lies(&e.stand, &verteiler_schritt(id)).as_ref());
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if ui.button("Stromkreis anlegen").clicked() {
            if let Some(nr) = naechster_kreis(&e.entwurf) {
                folge.vorgaenge.push(Vorgang::KreisSetzen {
                    kreis: nr,
                    name: format!("Stromkreis {nr:02}"),
                    verteiler: id,
                    phase: None,
                });
                folge.danach = Some(Auswahl::Kreis(nr));
            }
        }
        if let Some(p) = v.netzpunkt.filter(|p| e.modell.zentralen.contains_key(p)) {
            sprung(ui, pending, Ziel::Netzpunkt(p), &mut folge);
        }
        if ui.button("Verteiler entfernen").clicked() {
            folge
                .vorgaenge
                .push(Vorgang::VerteilerEntfernen { verteiler: id });
        }
    });
    folge
}

fn kreis(e: &mut Editor, ui: &mut Ui, nr: u16) -> Folge {
    let mut folge = Folge::default();
    let Some(k) = e.entwurf.kreise.get(&nr).cloned() else {
        folge.auswahl = Some(Auswahl::Nichts);
        return folge;
    };
    let setzen = |name: String, verteiler, phase| Vorgang::KreisSetzen {
        kreis: nr,
        name,
        verteiler,
        phase,
    };
    ui.label(bold(format!("{} · {}", kreisname(nr), k.name), 16.));
    bezeichnung(ui, &mut e.felder, &k.name, |name| {
        folge.vorgaenge.push(setzen(name, k.verteiler, k.phase))
    });
    ui.label(txt("Phase"));
    if let Some(p) = phasenwahl(ui, k.phase) {
        folge.vorgaenge.push(setzen(k.name.clone(), k.verteiler, p));
    }
    ui.label(txt("Verteiler"));
    ComboBox::from_id_salt("elektro.kreis.verteiler")
        .width(270.)
        .selected_text(
            e.entwurf
                .verteiler
                .get(&k.verteiler)
                .map_or("fehlt", |v| v.name.as_str()),
        )
        .show_ui(ui, |ui| {
            for (&id, v) in &e.entwurf.verteiler {
                if ui
                    .selectable_label(k.verteiler == id, v.name.as_str())
                    .clicked()
                    && k.verteiler != id
                {
                    folge.vorgaenge.push(setzen(k.name.clone(), id, k.phase));
                }
            }
        });
    if let Some(beleg) = gleichzeitigkeit(ui, &mut e.felder, k.gleichzeitigkeit.as_ref()) {
        folge
            .vorgaenge
            .push(Vorgang::KreisGleichzeitigkeit { kreis: nr, beleg });
    }
    ergebnis(ui, Bilanz::lies(&e.stand, &kreis_schritt(nr)).as_ref());
    let keys: Vec<String> = e
        .entwurf
        .verbraucher
        .iter()
        .filter(|(_, z)| z.kreis == nr)
        .map(|(k, _)| k.clone())
        .collect();
    ui.separator();
    ui.label(bold(format!("{} Verbraucher", keys.len()), 14.));
    for key in keys.iter().take(40) {
        let (name, ort) = e.modell.verbraucher.get(key).map_or_else(
            || ("Objekt fehlt".to_string(), String::new()),
            |v| (v.name.clone(), v.ort()),
        );
        if ui
            .selectable_label(false, txt(format!("{name} · {ort}")).color(INK))
            .clicked()
        {
            folge.auswahl = Some(Auswahl::Verbraucher(key.clone()));
        }
    }
    if keys.len() > 40 {
        ui.label(txt(format!(
            "{} weitere in der Liste „Verbraucher“.",
            keys.len() - 40
        )));
    }
    if keys.is_empty() {
        if ui.button("Stromkreis entfernen").clicked() {
            folge.vorgaenge.push(Vorgang::KreisEntfernen { kreis: nr });
        }
    } else {
        ui.label(txt("Gemeinsame Quelle der Leistungen"));
        quellenfelder(ui, &mut e.felder.wertquelle, &mut e.felder.wertstand);
        if ui
            .add_enabled(
                text_ok(&e.felder.wertquelle, 120) && text_ok(&e.felder.wertstand, 40),
                Button::new("Für vorhandene Leistungen ansetzen"),
            )
            .on_disabled_hover_text("Quelle und Stand angeben.")
            .clicked()
        {
            let mit_wert: Vec<String> = keys
                .into_iter()
                .filter(|k| {
                    e.modell
                        .verbraucher
                        .get(k)
                        .is_some_and(|v| v.leistung.is_some())
                })
                .collect();
            folge.vorgaenge.push(Vorgang::LeistungBelegen {
                verbraucher: mit_wert,
                quelle: e.felder.wertquelle.clone(),
                stand: e.felder.wertstand.clone(),
            });
        }
    }
    folge
}

fn verbraucher(e: &mut Editor, ui: &mut Ui, key: &str) -> Folge {
    let mut folge = Folge::default();
    let pending = e.pending();
    let liste = || vec![key.to_string()];
    let z = e.entwurf.verbraucher.get(key).cloned();
    let Some(v) = e.modell.verbraucher.get(key).cloned() else {
        ui.label(bold("Objekt fehlt im Modell", 16.).color(RED));
        ui.label(txt(
            "Das Bauteil wurde gelöscht oder ersetzt. Die Zuordnung zählt nicht mit und bleibt als offene Stelle sichtbar.",
        ));
        if z.is_some() && ui.button("Zuordnung entfernen").clicked() {
            folge.vorgaenge.push(Vorgang::Loesen {
                verbraucher: liste(),
            });
        }
        return folge;
    };
    ui.label(bold(&v.name, 16.));
    ui.label(txt(v.ort()));
    if let Some(p) = v.leistung {
        ui.label(bold(format!("Leistung {}", watt(p)), 15.).color(TEAL));
    } else {
        ui.label(bold("Leistung fehlt", 15.).color(RED));
        ui.label(txt(
            "Den Anschlusswert in der Technik oder im Leitungsnetz eingeben.",
        ));
    }
    if v.faktor != 1. {
        ui.label(txt(format!(
            "Faktor im Leitungsnetz {}",
            komma(v.faktor, 2)
        )));
    }
    if let Some(h) = &v.hinweis {
        ui.label(txt(h).color(WARNUNG));
    }
    sprung(ui, pending, v.ziel, &mut folge);
    ui.separator();
    ui.label(txt("Stromkreis"));
    let bezeichnung = |nr: u16| {
        e.entwurf.kreise.get(&nr).map_or_else(
            || kreisname(nr),
            |k| {
                format!(
                    "{} {} · {}",
                    kreisname(nr),
                    k.name,
                    k.phase.map_or("Phase offen", Phase::titel)
                )
            },
        )
    };
    let aktuell = z.as_ref().map(|z| z.kreis);
    ComboBox::from_id_salt("elektro.kreiswahl")
        .width(292.)
        .selected_text(aktuell.map_or_else(|| "offen".into(), bezeichnung))
        .show_ui(ui, |ui| {
            if aktuell.is_some() && ui.selectable_label(false, "Zuordnung lösen").clicked() {
                folge.vorgaenge.push(Vorgang::Loesen {
                    verbraucher: liste(),
                });
            }
            for &nr in e.entwurf.kreise.keys() {
                if ui
                    .selectable_label(aktuell == Some(nr), bezeichnung(nr))
                    .clicked()
                    && aktuell != Some(nr)
                {
                    folge.vorgaenge.push(Vorgang::Zuordnen {
                        verbraucher: liste(),
                        kreis: nr,
                        phase: None,
                    });
                }
            }
        });
    let Some(z) = z else {
        if e.entwurf.kreise.is_empty() {
            ui.label(txt("Zuerst einen Verteiler und einen Stromkreis anlegen."));
        }
        return folge;
    };
    ui.label(txt("Phase"));
    if e.entwurf
        .kreise
        .get(&z.kreis)
        .is_some_and(|k| k.phase == Some(Phase::Drehstrom))
    {
        if let Some(phase) = phasenwahl(ui, z.phase) {
            folge.vorgaenge.push(Vorgang::Zuordnen {
                verbraucher: liste(),
                kreis: z.kreis,
                phase,
            });
        }
    } else {
        ui.label(
            txt(e
                .entwurf
                .phase(&z)
                .map_or("offen, am Stromkreis festlegen", Phase::titel))
            .color(INK),
        );
    }
    ui.separator();
    ui.label(bold("Quelle der Leistung", 14.));
    match (&z.leistung, v.leistung) {
        (Some(b), Some(p)) if b.wert == p => {
            ui.label(txt(format!("{} aus {}", watt(b.wert), b.text())).color(GUT));
        }
        (Some(b), _) => {
            ui.label(
                txt(format!(
                    "Der Beleg nennt {}. Das Modell hat sich geändert.",
                    watt(b.wert)
                ))
                .color(WARNUNG),
            );
        }
        (None, _) => {
            ui.label(txt("Noch nicht belegt.").color(WARNUNG));
        }
    }
    quellenfelder(ui, &mut e.felder.wertquelle, &mut e.felder.wertstand);
    let vollstaendig = text_ok(&e.felder.wertquelle, 120) && text_ok(&e.felder.wertstand, 40);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                vollstaendig && v.leistung.is_some(),
                Button::new("Leistung belegen"),
            )
            .clicked()
        {
            folge.vorgaenge.push(Vorgang::LeistungBelegen {
                verbraucher: liste(),
                quelle: e.felder.wertquelle.clone(),
                stand: e.felder.wertstand.clone(),
            });
        }
        if v.faktor != 1.
            && ui
                .add_enabled(vollstaendig, Button::new("Faktor belegen"))
                .clicked()
        {
            folge.vorgaenge.push(Vorgang::FaktorBelegen {
                verbraucher: liste(),
                quelle: e.felder.wertquelle.clone(),
                stand: e.felder.wertstand.clone(),
            });
        }
    });
    if let Some(b) = &z.faktor {
        ui.label(txt(format!("Faktor {} aus {}", komma(b.wert, 2), b.text())));
    }
    folge
}
