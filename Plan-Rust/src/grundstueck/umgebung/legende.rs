//! LAND-13 · Legende der Umgebung in der 3D-Ansicht: Ebenen mit Quelle und
//! Stand, angenommene Höhen und Sichtbarkeit. Schalten läuft über dieselbe
//! Fachoperation wie im Lageplan.
use super::koerper::{raeumlich, Ebenenbild, ANGENOMMEN, BAUM_OHNE_HOEHE, HAUS, HAUS_OHNE_HOEHE, KRONE, REICHWEITE};
use super::*;
use crate::app::{bold, sem, txt, Plan, EDGE, NAVY, SUB, WARNUNG, WHITE};
use eframe::egui::*;

fn anzahl(n: usize, eins: &str, viele: &str) -> String {
    format!("{n} {}", if n == 1 { eins } else { viele })
}
/// Was an einer gezeigten Ebene offen ist. Leer, wenn nichts fehlt.
pub(crate) fn offen(b: &Ebenenbild) -> String {
    let mut t = Vec::new();
    if b.angenommen() > 0 {
        t.push(anzahl(b.angenommen(), "Höhe angenommen", "Höhen angenommen"));
    }
    if b.im_garten > 0 {
        t.push(format!("{} im Garten geführt", b.im_garten));
    }
    if b.ohne_koerper > 0 {
        t.push(format!("{} nur im Lageplan", b.ohne_koerper));
    }
    if b.entfernt > 0 {
        t.push(format!("{} zu weit entfernt", b.entfernt));
    }
    t.join(", ")
}
fn farbfeld(ui: &mut Ui, farben: &[[u8; 3]], text: &str) {
    for f in farben {
        let (r, _) = ui.allocate_exact_size(vec2(11., 11.), Sense::hover());
        ui.painter().rect_filled(r, 2., Color32::from_rgb(f[0], f[1], f[2]));
    }
    ui.label(RichText::new(text).size(11.).color(SUB));
}

impl Plan {
    /// Links unten über der Bedienhilfe.
    pub(crate) fn umfeld_legende(&mut self, ui: &mut Ui, area: Rect, bilder: &[Ebenenbild]) {
        if (self.view.single && self.book.house.is_some()) || area.width() < 300. || area.height() < 220. {
            return;
        }
        let Some(g) = self.book.site.grundstueck.as_deref() else { return };
        let ebenen: Vec<(String, bool, String)> = g
            .ebenen
            .iter()
            .filter(|e| raeumlich(e.art))
            .map(|e| {
                let stand = if e.stand.is_empty() { "Stand unbekannt".into() } else { format!("Stand {}", e.stand) };
                (e.name.clone(), e.sichtbar, format!("{} · {stand}", e.quelle))
            })
            .collect();
        if ebenen.is_empty() {
            return;
        }
        let ohne_lage = g.lage.is_none();
        let id = Id::new("umfeld.legende");
        let mut auf = ui.data(|d| d.get_temp(id)).unwrap_or(area.width() >= 560. && area.height() >= 420.);
        let hoch = if auf { (74. + ebenen.len() as f32 * 40.).min(area.height() * 0.5) } else { 34. };
        let breit = if auf { 310_f32.min(area.width() - 28.) } else { 128. };
        let feld = Rect::from_min_size(pos2(area.left() + 14., area.bottom() - 56. - hoch), vec2(breit, hoch));
        ui.painter().rect(feld, 9., WHITE, Stroke::new(1_f32, EDGE), StrokeKind::Inside);
        // Klicks auf die Legende wählen kein Bauteil dahinter.
        ui.interact(feld, id.with("feld"), Sense::click_and_drag());
        let mut schalten = None;
        let mut kind = ui.new_child(UiBuilder::new().id_salt(id).max_rect(feld.shrink2(vec2(10., 7.))).layout(Layout::top_down(Align::Min)));
        kind.set_clip_rect(feld.intersect(ui.clip_rect()));
        kind.spacing_mut().item_spacing.y = 3.;
        let titel = Button::new(bold(if auf { "Umgebung  −" } else { "Umgebung  +" }, 12.5).color(NAVY)).frame(false);
        if kind.add(titel).on_hover_text("Ebenen der Umgebung in 3D").clicked() {
            auf = !auf;
            ui.data_mut(|d| d.insert_temp(id, auf));
            ui.ctx().request_repaint();
            return;
        }
        if !auf {
            return;
        }
        if ohne_lage {
            kind.label(RichText::new("Für 3D fehlt die Lage im Projekt.").size(11.5).color(WARNUNG));
        }
        ScrollArea::vertical().id_salt("umfeld.ebenen").max_height((hoch - 62.).max(30.)).auto_shrink([false, true]).show(&mut kind, |ui| {
            for (name, sichtbar, herkunft) in &ebenen {
                let mut an = *sichtbar;
                if ui.checkbox(&mut an, txt(name)).changed() {
                    schalten = Some((name.clone(), an));
                }
                let mangel = bilder.iter().find(|b| &b.name == name && *sichtbar).map(offen).unwrap_or_default();
                let mut zeile = text::LayoutJob::default();
                zeile.append(herkunft, 0., TextFormat { font_id: sem(10.5), color: SUB, ..Default::default() });
                if !mangel.is_empty() {
                    zeile.append(&mangel, 6., TextFormat { font_id: sem(10.5), color: WARNUNG, ..Default::default() });
                }
                ui.add(Label::new(zeile).truncate()).on_hover_text(if mangel.is_empty() { herkunft.clone() } else { format!("{herkunft}\n{mangel}") });
            }
        });
        kind.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            farbfeld(ui, &[HAUS, KRONE], "Höhe belegt");
            ui.add_space(6.);
            farbfeld(ui, &[ANGENOMMEN], "Höhe angenommen");
        })
        .response
        .on_hover_text(format!(
            "Ohne Höhe zeigt PLAN Gebäude {} m und Bäume {} m hoch. Das Projekt bleibt unverändert. Fehlt die Geländehöhe, stehen Objekte auf dem aufgenommenen Gelände oder dessen nächstem Rand. Dachform, Straßen- und Kronenbreite sind Zeichen. Gezeigt wird bis {} m Abstand.",
            de(HAUS_OHNE_HOEHE, 0),
            de(BAUM_OHNE_HOEHE, 0),
            de(REICHWEITE, 0)
        ));
        if let Some((ebene, an)) = schalten {
            if let Err(e) = self.grundstueck_anwenden(None, vec![Schritt::Umgebung(Vorgang::Sichtbar { ebene, an })]) {
                self.note(e, false);
            }
        }
    }
}
