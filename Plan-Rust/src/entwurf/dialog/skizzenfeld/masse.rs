//! Maßstab und Gegenprobe teilen sich die Eingaben, die Vorschau und den Verlauf.
use super::*;
use crate::entwurf::kontrollmass::Wahl;

impl Pad {
    pub(super) fn masse(&mut self, ui: &mut Ui) {
        ui.label(bold("Maßstab", 15.));
        let frei = !self.state.0.locked;
        ui.add_enabled_ui(frei, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(self.tool == Tool::Measure, "Zwei Punkte wählen")
                    .clicked()
                {
                    self.reset_tool(Tool::Measure);
                }
                let erste = self.state.0.lines.edges().next();
                if let Some([a, b]) = erste {
                    if ui
                        .button("Wand 1")
                        .on_hover_text(
                            "Anfang und Ende der ersten gezeichneten Wand als Bezug wählen",
                        )
                        .clicked()
                    {
                        self.state.0.reference = vec![a, b];
                        self.state.0.wahl = None;
                        self.reset_tool(Tool::Move);
                    }
                }
            });
            if number(ui, "Länge in m", &mut self.state.0.length, 0.0..=500.) {
                self.state.0.wahl = None;
            }
        });
        ui.checkbox(&mut self.state.0.assumed, "Länge als Annahme kennzeichnen");
        let s = &self.state.0;
        let mass = s.scale();
        match &mass {
            Ok(f) => {
                ui.small(format!("Bezug · {:.2} mm je Bildpunkt", 1000. * f).replace('.', ","));
            }
            Err(e) => {
                ui.small(e.as_str());
            }
        }
        let gesetzt = !s.kontrollpunkte.is_empty();
        let zweite = s.reference.get(0..2).and_then(|b| {
            let (dx, dy) = (b[1][0] - b[0][0], b[1][1] - b[0][1]);
            let len = dx.hypot(dy);
            s.lines
                .edges()
                .take(s.lines.ring.len())
                .enumerate()
                .filter(|(_, [a, b])| {
                    let quer = ((b[0] - a[0]) * dy - (b[1] - a[1]) * dx).abs();
                    quer >= 0.95 * len * dist(*a, *b) && dist(*a, *b) >= 5.
                })
                .max_by(|(_, [a, b]), (_, [c, d])| dist(*a, *b).total_cmp(&dist(*c, *d)))
        });
        if mass.is_err() && !gesetzt {
            return;
        }
        ui.add_enabled_ui(frei,|ui|{
            ui.horizontal_wrapped(|ui|{
                if ui.selectable_label(self.tool==Tool::Kontrolle,"Kontrollmaß setzen")
                    .on_hover_text("Zwei Punkte einer weiteren bekannten Strecke anklicken").clicked(){
                    self.reset_tool(Tool::Kontrolle)
                }
                if let Some((i,[a,b]))=zweite {
                    if ui.button(format!("Querwand {}",i+1)).on_hover_text("Endpunkte der längsten quer verlaufenden Außenwand als Kontrolle wählen").clicked(){
                        self.state.0.kontrollpunkte=vec![a,b];
                        self.state.0.wahl=None;
                        self.reset_tool(Tool::Move);
                    }
                }
            });
            if self.state.0.kontrollpunkte.is_empty() {return}
            let s=&mut self.state.0;
            if number(ui,"Kontrolle in m",&mut s.querlaenge,0.0..=500.){
                s.wahl=None;
            }
            match s.vergleich(Wahl::NurBezug) {
                Ok(k)=>{
                    let Ok(f)=mass.as_ref().copied() else {return};
                    let roh=k.skizze(f);
                    let d=roh-k.laenge;
                    let bild = format!("Im Bild {roh:.3} m").replace('.', ",");
                    let differenz = format!("Abweichung {:+.1} mm ({:+.1} %)", d*1000., 100.*d/k.laenge).replace('.', ",");
                    ui.horizontal_wrapped(|ui| {
                        ui.label(bild);
                        ui.label(bold(&differenz, 14.));
                    });
                    ui.radio_value(&mut s.wahl,Some(Wahl::NurBezug),"Nur das Bezugsmaß verwenden");
                    match k.streckung(f) {
                        Ok(q)=>{
                            ui.radio_value(&mut s.wahl,Some(Wahl::QuerAnpassen),format!("Quer um {:+.2} % anpassen",(q-1.)*100.).replace('.', ","));
                            ui.small("Die Korrektur wirkt rechtwinklig zum Bezug auf Wände, Öffnungen und Bild. Die Originaldatei bleibt unverändert.");
                        }
                        Err(e)=>{ui.small(e);}
                    }
                }
                Err(e)=>{ui.small(e);}
            }
            if ui.button("Kontrollmaß entfernen").clicked() {
                s.kontrollpunkte.clear();
                s.querlaenge=0.;
                s.wahl=None;
                self.reset_tool(Tool::Move);
            }
        });
    }
}
