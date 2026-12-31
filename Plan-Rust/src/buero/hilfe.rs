//! F1 ist auch ohne lokale KI verfügbar. Gruppierung entspricht dem
//! Grundriss, Sondertasten gelten jeweils außerhalb von Eingabefeldern.
use super::*;

type KeyRow = (&'static str, &'static str, &'static str);
const DRAW: &[KeyRow] = &[
    ("V  /  H", "Auswahl / Hand", "Selezione / Panoramica"),
    ("W  /  R", "Wand / Raum", "Parete / Stanza"),
    ("T  /  F", "Tür / Fenster", "Porta / Finestra"),
    (
        "L  /  K  /  M",
        "Linie / Kreis / Maß",
        "Linea / Cerchio / Quota",
    ),
    ("E  /  A", "Leuchte / Luftauslass", "Luce / Bocchetta"),
    (
        "Z  /  O",
        "Verbinden / Parallelversatz",
        "Raccordo / Parallela",
    ),
    (
        "B  /  J",
        "Öffnungsserie / Detailserie",
        "Serie aperture / Dettagli",
    ),
    (
        "S  /  D  /  G",
        "Schnitt / Detail / Treppe",
        "Sezione / Dettaglio / Scala",
    ),
    ("P", "Ausgabe und Listen", "Tavole ed elenchi"),
    ("Pos1", "Zeichnung einpassen", "Inquadra tutto"),
    ("F8", "Orthogonal ein / aus", "Modalità ortogonale"),
];
const EDIT: &[KeyRow] = &[
    ("Ctrl + K", "Befehl suchen", "Cerca un comando"),
    (
        "↑  ↓  Enter",
        "Treffer wählen und starten",
        "Scegli ed esegui il comando",
    ),
    ("Ctrl + N / O", "Neu / Öffnen", "Nuovo / Apri"),
    ("Ctrl + S", "Projekt speichern", "Salva progetto"),
    ("Ctrl + Shift + S", "Speichern unter …", "Salva con nome …"),
    (
        "Ctrl + Z / Y",
        "Rückgängig / Wiederholen",
        "Annulla / Ripeti",
    ),
    (
        "Ctrl + A",
        "Aktive Ebene wählen",
        "Seleziona il piano attivo",
    ),
    ("Ctrl + D / M", "Kopieren / Verschieben", "Copia / Sposta"),
    (
        "Shift + Klick",
        "Auswahl ändern",
        "Aggiungi o togli dalla selezione",
    ),
    ("Ctrl + Klick", "Tabellenzeile zur Auswahl hinzufügen oder lösen", "Aggiungi o togli una riga dalla selezione"),
    ("Enter", "Gruppenmaß oder Raumprofil prüfen", "Verifica misura di gruppo o profilo locali"),
    ("N", "Tragwerk · Netz und offene Eingaben", "Strutture · Mesh e dati mancanti"),
    ("Enter / Esc", "Tragrolle im Textfeld übernehmen oder verwerfen", "Conferma o scarta il ruolo strutturale nel campo"),
    ("Alt + ←", "Im Plan zurück zum Modellort", "Torna alla posizione precedente in pianta"),
    ("Ctrl + Alt + T", "Modelltabelle ein- oder ausblenden", "Mostra o nascondi la tabella del modello"),
    ("Ctrl + Alt + Pos1", "Fenster zurückholen", "Riporta le finestre nella vista principale"),
    ("Entf", "Auswahl löschen", "Elimina selezione"),
    (
        "Esc",
        "Abbrechen / Vorschlag verwerfen",
        "Annulla o scarta la proposta",
    ),
];
fn rows(ui: &mut Ui, it: bool, id: &'static str, title: &str, list: &[KeyRow]) {
    ui.label(bold(title, 15.).color(TEAL));
    ui.add_space(5.);
    Grid::new(id)
        .num_columns(2)
        .min_col_width(56.)
        .max_col_width((ui.available_width() - 133.).max(156.))
        .spacing(vec2(10., 4.))
        .show(ui, |ui| {
            for &(key, de, ita) in list {
                let label = if it {
                    key.replace("Klick", "clic")
                        .replace("Pos1", "Home")
                        .replace("Entf", "Canc")
                } else {
                    key.replace("Ctrl", "Strg")
                };
                ui.add_sized(
                    [119., 21.],
                    Label::new(bold(label, 12.5).color(INK).background_color(PAPER)),
                );
                ui.label(
                    RichText::new(if it { ita } else { de })
                        .size(13.5)
                        .color(INK),
                );
                ui.end_row();
            }
        });
}
impl Plan {
    pub fn help_ui(&mut self, c: &Context) {
        if !self.help_open {
            return;
        }
        let key = Id::new("hilfe-it");
        let mut it = c
            .data(|d| d.get_temp::<bool>(key))
            .unwrap_or(self.book.meta.lang == 1);
        let mut close = false;
        let mut search = false;
        let w = (c.screen_rect().width() - 56.).clamp(290., 930.);
        let h = (c.screen_rect().height() - 138.).clamp(133., 429.);
        let r=Modal::new(Id::new("tastaturhilfe")).frame(Frame::new().fill(WHITE).inner_margin(16).corner_radius(14)).show(c,|ui|{
            ui.set_width(w);
            ui.horizontal(|ui|{
                ui.label(bold(if it{"Scorciatoie"}else{"Tastaturhilfe"},21.));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    ui.selectable_value(&mut it,true,"IT");
                    ui.selectable_value(&mut it,false,"DE");
                });
            });
            ui.separator();
            ScrollArea::vertical().id_salt("kurzbefehle").max_height(h).show(ui,|ui|{
                let a=if it{"Disegnare in pianta"}else{"Im Grundriss zeichnen"};
                let b=if it{"Lavorare nel progetto"}else{"Projekt bearbeiten"};
                if w>=720.{
                    ui.columns(2,|cols|{
                        rows(&mut cols[0],it,"zeichnen",a,DRAW);
                        rows(&mut cols[1],it,"ändern",b,EDIT);
                    });
                }else{
                    rows(ui,it,"zeichnen",a,DRAW);
                    ui.add_space(10.);
                    rows(ui,it,"ändern",b,EDIT);
                }
                ui.add_space(8.);
                Frame::new().fill(PAPER).inner_margin(10).corner_radius(9).show(ui,|ui|{
                    ui.label(bold(if it{"Un esempio senza mouse"}else{"Ein Beispiel ohne Maus"},14.));
                    ui.label(RichText::new("W     =0;0     Enter     4m<0°     Enter     Esc     Pos1 / Home").size(14.).strong().color(TEAL));
                    ui.label(txt(if it{"Parete di 4 m verso destra. Per una finestra premi F, digita 90 cm, premi Invio e fai clic sulla parete. Anche 900 mm e 0,9 m vanno bene."}
                        else{"Eine 4 m lange Wand nach rechts. Für ein Fenster F drücken, 90 cm eingeben, mit Enter bestätigen und auf die Wand klicken. 900 mm und 0,9 m sind gleichwertig."}));
                });
                ui.add_space(4.);
                ui.label(txt(if it{"I tasti valgono in pianta, fuori dai campi di testo. Cerca «Sprachbefehle» per i comandi vocali."}
                    else{"Kürzel gelten im Grundriss außerhalb von Eingabefeldern. Für Spracheingabe nach „Sprachbefehle“ suchen."}));
            });
            ui.separator();
            ui.horizontal_wrapped(|ui|{
                if ui.button(if it{"Chiudi · Esc"}else{"Schließen · Esc"}).clicked(){close=true;}
                if ui.button(if it{"Cerca comando …"}else{"Befehl suchen …"}).clicked(){search=true;}
            });
        });
        c.data_mut(|d| d.insert_temp(key, it));
        if close || search || r.should_close() {
            self.help_open = false;
        }
        if search {
            self.open_commands();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Testet die Anwendung über die Tastaturereignisse von egui. Eine echte
    // Windows-Anzeigeskalierung und Tests mit Menschen bleiben separate Proben.
    fn frame(
        c: &Context,
        p: &mut Plan,
        size: Vec2,
        scale: f32,
        key: Option<(Key, bool)>,
    ) -> FullOutput {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            focused: true,
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        if let Some((key, pressed)) = key {
            input.events.push(Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
        }
        c.run(input, |ctx| p.ui(ctx))
    }
    #[test]
    fn f1_und_escape_ohne_maus_de_it_auch_bei_faktor_1_5() {
        for (size, scale) in [(vec2(1024., 620.), 1.), (vec2(1280., 720.), 1.5)] {
            for it in [false, true] {
                let c = Context::default();
                let mut p = Plan::new(&c);
                p.replace(Doc::default(), "Test");
                p.book.meta.lang = usize::from(it);
                let _ = frame(&c, &mut p, size, scale, None);
                for down in [true, false] {
                    let _ = frame(&c, &mut p, size, scale, Some((Key::F1, down)));
                }
                assert!(p.help_open);
                for _ in 0..4 {
                    let _ = frame(&c, &mut p, size, scale, None);
                }
                let out = frame(&c, &mut p, size, scale, None);
                assert!((c.pixels_per_point() - scale).abs() < 0.001);
                for label in if it {
                    ["Scorciatoie", "Disegnare in pianta", "Chiudi · Esc"]
                } else {
                    ["Tastaturhilfe", "Im Grundriss zeichnen", "Schließen · Esc"]
                } {
                    let visible = out.shapes.iter().any(|s| {
                        let Shape::Text(t) = &s.shape else {
                            return false;
                        };
                        let r = Rect::from_min_size(t.pos, t.galley.size());
                        t.galley.text() == label
                            && s.clip_rect.expand(1.).contains_rect(r)
                            && Rect::from_min_size(Pos2::ZERO, size).contains_rect(r)
                    });
                    assert!(visible, "{label} bei {size:?}, Faktor {scale}");
                }
                for down in [true, false] {
                    let _ = frame(&c, &mut p, size, scale, Some((Key::Escape, down)));
                }
                assert!(!p.help_open);
                assert!(p.doc.items.is_empty());
            }
        }
    }
}
