//! Abschnitt „Tragfunktion“ in den Eigenschaften eines Bauteils und die
//! gemeinsamen Eingabefelder. Die Eingabe wirkt erst mit dem Übernehmen.
use super::{titel, Angabe, Auftrag};
use crate::app::{bold, txt, RED, SUB, WARNUNG};
use crate::detail::Book;
use eframe::egui::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Wahl {
    #[default]
    Ungeklaert,
    Nicht,
    Tragend,
}
impl Wahl {
    const ALLE: [Self; 3] = [Self::Ungeklaert, Self::Nicht, Self::Tragend];
    fn titel(self) -> &'static str {
        match self {
            Self::Ungeklaert => "ungeklärt",
            Self::Nicht => "nicht tragend",
            Self::Tragend => "tragend",
        }
    }
}

/// Offene Eingabe, noch nicht im Projekt.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Eingabe {
    pub wahl: Wahl,
    pub quelle: String,
    pub stand: String,
}
impl Eingabe {
    fn aus(a: Option<&Angabe>) -> Self {
        a.map_or_else(Self::default, |a| Self {
            wahl: if a.tragend {
                Wahl::Tragend
            } else {
                Wahl::Nicht
            },
            quelle: a.quelle.clone(),
            stand: a.stand.clone(),
        })
    }

    pub fn auftrag(&self, teile: Vec<String>) -> Auftrag {
        match self.wahl {
            Wahl::Ungeklaert => Auftrag::Loesen { teile },
            wahl => Auftrag::Angeben {
                teile,
                tragend: wahl == Wahl::Tragend,
                quelle: self.quelle.clone(),
                stand: self.stand.clone(),
            },
        }
    }

    /// Was vor dem Übernehmen noch fehlt.
    fn luecke(&self) -> Option<String> {
        if self.wahl == Wahl::Ungeklaert {
            return None;
        }
        let angabe = Angabe {
            tragend: self.wahl == Wahl::Tragend,
            quelle: self.quelle.clone(),
            stand: self.stand.clone(),
        };
        angabe.pruefe().err()
    }

    pub fn felder(&mut self, ui: &mut Ui) -> (bool, bool) {
        ui.horizontal_wrapped(|ui| {
            for wahl in Wahl::ALLE {
                ui.selectable_value(&mut self.wahl, wahl, wahl.titel());
            }
        });
        if self.wahl == Wahl::Ungeklaert {
            return (false, false);
        }
        let mut esc = false;
        let mut enter = false;
        let breite = ui.available_width().min(320.);
        for (feld, hinweis) in [
            (&mut self.quelle, "Quelle, z. B. Tragwerksplan"),
            (&mut self.stand, "Stand, z. B. Index B oder Datum"),
        ] {
            let feld = ui.add(
                TextEdit::singleline(feld)
                    .desired_width(breite)
                    .hint_text(hinweis),
            );
            esc |= feld.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape));
            enter |= feld.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        }
        (enter, esc)
    }
}

/// Gespeicherte Angabe, zu der die offene Eingabe gehört, und die Eingabe.
type Offen = (Option<Angabe>, Eingabe);

/// Abschnitt für ein Bauteil. Liefert den Auftrag nach dem Übernehmen.
pub(crate) fn eigenschaften(ui: &mut Ui, book: &Book, key: &str) -> Option<Auftrag> {
    let jetzt = book.tragangaben.zu(key);
    let ort = Id::new(("tragangabe", book.meta.uid.as_str(), key));
    // Nach einer Rücknahme oder Übernahme beginnt die Eingabe neu.
    let mut eingabe = ui
        .data(|d| d.get_temp::<Offen>(ort))
        .filter(|(angabe, _)| angabe.as_ref() == jetzt)
        .map_or_else(|| Eingabe::aus(jetzt), |(_, e)| e);
    ui.add_space(4.);
    ui.separator();
    ui.label(bold("Tragfunktion", 13.));
    match jetzt {
        Some(a) => ui.label(txt(format!("{} · {}", titel(jetzt), a.herkunft())).color(SUB)),
        None => ui.label(txt("ungeklärt · keine belegte Angabe").color(WARNUNG)),
    };
    let (enter, esc) = eingabe.felder(ui);
    if esc {
        eingabe = Eingabe::aus(jetzt);
    }
    let mut auftrag = None;
    if eingabe != Eingabe::aus(jetzt) {
        let luecke = eingabe.luecke();
        match &luecke {
            Some(e) => ui.label(txt(e.as_str()).color(RED)),
            None => ui.label(txt(format!(
                "Bisher {} · neu {}",
                titel(jetzt),
                eingabe.wahl.titel()
            ))),
        };
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(luecke.is_none(), Button::new("Tragangabe übernehmen"))
                .clicked() || (enter && luecke.is_none())
            {
                auftrag = Some(eingabe.auftrag(vec![key.to_owned()]));
            }
            if ui.button("Eingabe verwerfen").clicked() {
                eingabe = Eingabe::aus(jetzt);
            }
        });
    }
    ui.data_mut(|d| d.insert_temp::<Offen>(ort, (jetzt.cloned(), eingabe)));
    auftrag
}
