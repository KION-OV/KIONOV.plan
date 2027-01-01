//! Historische Tragwerksläufe aus RECH-01. Das Öffnen eines Belegs ändert
//! weder die aktiven Annahmen noch den Status einer Rechnung.
use super::{R, RED, WARNUNG, ZEILE};
use crate::detail::Book;
use crate::rechnung::{Ablage, Lauf, Rechenstand};
use crate::tragwerkslauf::beleg::FACH;
use eframe::egui::*;

impl crate::app::Plan {
    /// Für die native Fensterprobe am frisch erzeugten BIM-20-Wohnhaus.
    /// Derselbe Rechen- und Speicherweg wie bei manueller Bedienung.
    pub(crate) fn tragwerksarchiv_probe(&mut self) -> R<()> {
        let (modell, _) = self.tragbild()?;
        let a = crate::tragwerkslauf::modell::probe(&modell, false);
        self.tragwerkslauf_starten(a, None)?;
        self.tragwerkslauf_abwarten()?;
        self.traglauf_ablegen(true)?;
        self.traglauf_laden()?;
        self.tragwerkslauf_oeffnen();
        self.tragwerkslauf.reiter = super::Reiter::Archiv;
        Ok(())
    }
}

pub(super) struct Ansicht {
    projekt: String,
    quelle: Ablage,
    auswahl: Ablage,
    laeufe: R<Vec<Lauf>>,
    index: usize,
    eingaben: bool,
    suche: String,
    treffer: Vec<String>,
}

impl Ansicht {
    fn lesen(b: &Book) -> Self {
        let laeufe = Rechenstand::aus_projekt(b, FACH).map(|s| s.archiv);
        let index = laeufe.as_ref().map_or(0, |v| v.len().saturating_sub(1));
        Self {
            projekt: b.meta.uid.clone(),
            quelle: b.rechenarchiv.clone(),
            auswahl: b.rechenstaende.clone(),
            laeufe,
            index,
            eingaben: false,
            suche: String::new(),
            treffer: Vec::new(),
        }
    }
}

fn titel(i: usize, l: &Lauf) -> String {
    let kurz = l.id.get(..10).unwrap_or(&l.id);
    let kraft = l
        .werte
        .get("G/reaktion/Fz")
        .map_or(String::new(), |(v, u)| {
            format!(" · G · Auflager Fz {:.3} {u}", v).replace('.', ",")
        });
    format!("Lauf {}{kraft} · {kurz}", i + 1)
}

pub(super) fn zeigen(
    ui: &mut Ui,
    cache: &mut Option<Ansicht>,
    b: &Book,
    aktuell: Option<&str>,
    bauteil: &str,
    hoehe: f32,
) {
    // Die vielen Knotenwerte nur beim Öffnen oder bei Änderungen einlesen.
    let neu = cache.as_ref().is_none_or(|a| {
        a.projekt != b.meta.uid || a.quelle != b.rechenarchiv || a.auswahl != b.rechenstaende
    });
    if neu {
        *cache = Some(Ansicht::lesen(b));
    }
    let Some(a) = cache else { return };
    let laeufe = match &a.laeufe {
        Ok(v) if v.is_empty() => {
            ui.label("Unter Ergebnis kannst du den ersten Lauf im Projekt speichern.");
            return;
        }
        Ok(v) => v,
        Err(e) => {
            ui.colored_label(RED, e);
            return;
        }
    };
    let vorher = a.index;
    ComboBox::from_id_salt("tragwerk.archiv.lauf")
        .selected_text(titel(a.index, &laeufe[a.index]))
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for (i, l) in laeufe.iter().enumerate().rev() {
                ui.selectable_value(&mut a.index, i, titel(i, l));
            }
        });
    let l = &laeufe[a.index];
    if aktuell == Some(l.id.as_str()) {
        ui.label("Der Beleg gehört zum aktuell geladenen Ergebnis.");
    } else {
        ui.colored_label(
            WARNUNG,
            "Historischer Beleg · keine Aussage zum aktuellen Modell.",
        );
    }
    for hinweis in &l.warnungen {
        if hinweis != super::HINWEIS && !hinweis.starts_with("Fachwerte in ") {
            ui.colored_label(WARNUNG, hinweis);
        }
    }
    ui.collapsing("Methode, Modellstand und Prüfwerte", |ui| {
        ScrollArea::vertical()
            .id_salt("tragwerk.archiv.beleg")
            .max_height(105.)
            .show(ui, |ui| {
                ui.label(format!(
                    "{} · {} v{}",
                    l.programmversion, l.methode.name, l.methode.version
                ));
                ui.label(format!("{} · {}", l.regel.regelwerk, l.regel.stand));
                if let Some(h) = &l.fachmodell {
                    ui.label(format!("Projekt {} · {}", h.objekt, h.stand));
                }
                ui.label(format!("Eingaben · {}", l.eingabe_hash));
                ui.label(format!("Lauf · {}", l.id));
                for h in &l.warnungen {
                    ui.small(h);
                }
            });
    });
    let bisher = a.eingaben;
    let mut filtern = neu || vorher != a.index;
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut a.eingaben, false, "Ergebnisse");
        ui.selectable_value(&mut a.eingaben, true, "Eingaben und Quellen");
        if !bauteil.is_empty() && ui.button("Auswahl suchen").on_hover_text(bauteil).clicked() {
            a.suche = bauteil.into();
            filtern = true;
        }
        if !a.suche.is_empty() && ui.button("Alle").clicked() {
            a.suche.clear();
            filtern = true;
        }
    });
    filtern |= bisher != a.eingaben;
    filtern |= ui
        .add(
            TextEdit::singleline(&mut a.suche)
                .hint_text("Bauteil, Lastfall oder Größe suchen, z. B. G/reaktion/Fz")
                .desired_width(f32::INFINITY),
        )
        .changed();
    if filtern {
        let q = a.suche.trim().to_lowercase();
        let passt = |id: &&String| q.is_empty() || id.to_lowercase().contains(&q);
        a.treffer = if a.eingaben {
            l.eingaben.keys().filter(passt).cloned().collect()
        } else {
            l.werte.keys().filter(passt).cloned().collect()
        };
    }
    ui.small(format!(
        "{} Einträge · Für den vollständigen Beleg auf eine Zeile zeigen.",
        a.treffer.len()
    ));
    let mut liste = ScrollArea::vertical()
        .id_salt("tragwerk.archiv.werte")
        .max_height((hoehe - 275.).max(ZEILE * 3.))
        .auto_shrink([false, true]);
    if filtern {
        liste = liste.vertical_scroll_offset(0.);
    }
    liste.show_rows(ui, ZEILE, a.treffer.len(), |ui, bereich| {
        for id in &a.treffer[bereich] {
            let (v, u, quelle) = if a.eingaben {
                let w = &l.eingaben[id];
                (
                    w.wert,
                    &w.einheit,
                    format!("\nQuelle · {} · {}", w.herkunft.objekt, w.herkunft.stand),
                )
            } else {
                let (v, u) = &l.werte[id];
                (*v, u, String::new())
            };
            let wert = v.to_string().replace('.', ",");
            let zeile = format!("{wert} {u} · {id}");
            ui.add_sized([ui.available_width(), ZEILE], Label::new(&zeile).truncate())
                .on_hover_text(format!("{zeile}{quelle}"));
        }
    });
}
