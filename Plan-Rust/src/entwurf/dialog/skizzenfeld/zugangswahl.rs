//! Fehlende Verbindung als ausdrückliche Ergänzung der Skizze prüfen.
//! Der Ausgangszustand bleibt auch bei Breitenwechsel und Abbruch erhalten.
use super::*;
use crate::entwurf::skizze::zugang::{self, Tuerort, Verbindung};

pub(super) struct Auswahl {
    raeume: Vec<String>,
    vorher: usize,
    breite: f64,
    berechnet: f64,
    pub(super) orte: Vec<Tuerort>,
    pub(super) aktiv: usize,
}

fn offen(d: &Doc, r: &[crate::raeume::Raum]) -> usize {
    zugang::verbindungen(d, r)
        .iter()
        .filter(|w| **w != Verbindung::Zugang)
        .count()
}
fn geschoss(s: &Sketch, entwurf: &Proposal) -> usize {
    if s.hausaufbau.is_some() {
        entwurf.book.index()
    } else {
        s.level
    }
}
fn plan(entwurf: &Proposal, i: usize) -> &Doc {
    entwurf
        .book
        .house
        .as_ref()
        .map_or(&entwurf.doc, |h| h.doc(&entwurf.doc, i))
}

impl Pad {
    pub(super) fn tuer_suchen(&mut self, p: &Plan, breite: f64) -> R<()> {
        let v = self
            .preview
            .as_ref()
            .ok_or("Bitte den Entwurf erneut prüfen.")?;
        if v.epoch != p.revision.epoch() || self.ausstattung.laeuft() {
            return Err("Die aktuelle Vorschau abwarten oder den Entwurf erneut prüfen.".into());
        }
        let s = &self.state.0;
        let ix = geschoss(s, v);
        let d = plan(v, ix);
        let alt = p
            .book
            .house
            .as_ref()
            .filter(|h| ix < h.levels.len())
            .map_or(&p.doc, |h| h.doc(&p.doc, ix));
        let r = crate::raeume::im_projekt(d, &v.book, ix);
        let namen = crate::raumdaten::stamps(&v.book, ix, &r)
            .into_iter()
            .map(|st| {
                if st.info.name.is_empty() {
                    st.info.number
                } else {
                    st.info.name
                }
            })
            .collect::<Vec<_>>();
        let orte = s.innentueren(
            d,
            alt,
            &r,
            &namen.iter().map(String::as_str).collect::<Vec<_>>(),
            breite,
        )?;
        let raeume = namen
            .iter()
            .zip(&r)
            .map(|(name, raum)| {
                let wert = format!("{:.2}", raum.flaeche).replace('.', ",");
                format!("{name} · {wert} m²")
            })
            .collect();
        self.spatial = false;
        self.tuerwahl = Some(Auswahl {
            raeume,
            vorher: offen(d, &r),
            breite,
            berechnet: breite,
            orte,
            aktiv: 0,
        });
        Ok(())
    }

    /// Die Tür wird zuerst an einer Kopie durch dieselbe Modellübernahme
    /// geprüft. Erst danach wird sie Teil der bearbeitbaren Skizze.
    pub(super) fn tuer_einsetzen(&mut self, p: &Plan, plot: Option<&Plot>) -> R<()> {
        let v = self.preview.as_ref().ok_or("Vorschau fehlt.")?;
        if v.epoch != p.revision.epoch() {
            return Err("Modell geändert. Vorschau erneut prüfen.".into());
        }
        let auswahl = self
            .tuerwahl
            .as_ref()
            .ok_or("Ort für eine Innentür wählen.")?;
        let t = auswahl
            .gewaehlt()
            .ok_or("Türbreite und Ort erneut prüfen.")?;
        let mut s = self.state.0.clone();
        let k = s.lines.cuts.len();
        s.lines.cuts.push(t.schnitt);
        let pruefung = s.prepare(p, self.state.1.as_deref(), plot)?;
        let ix = geschoss(&s, &pruefung);
        let d = plan(&pruefung, ix);
        let r = crate::raeume::im_projekt(d, &pruefung.book, ix);
        let [a, b, c] = t.fluegel;
        if r.len() != auswahl.raeume.len()
            || offen(d, &r) + t.zusaetzlich != auswahl.vorher
            || !d.items.iter().any(|o| {
                o.kind == Kind::Door
                    && o.a.dist(a) < 1e-6
                    && o.b.dist(b) < 1e-6
                    && o.leaf().dist(c) < 1e-6
            })
        {
            return Err("Der Zugangsweg hat sich geändert. Lage und Anschlag prüfen.".into());
        }
        self.state.0 = s;
        self.tuerwahl = None;
        self.preview = None;
        self.spatial = false;
        self.ausstattung = Default::default();
        self.bilanz = None;
        self.varianten = None;
        self.selected = Some(k);
        self.zeige_oeffnung = true;
        self.reset_tool(Tool::Move);
        Ok(())
    }

    pub(super) fn tuer_zeigen(
        &mut self,
        ui: &mut Ui,
        fuss: &mut Ui,
        p: &Plan,
        plot: Option<&Plot>,
    ) -> R<bool> {
        let Some(w) = &mut self.tuerwahl else {
            return Ok(false);
        };
        ui.label(bold("Innentür ergänzen", 16.));
        ui.label("Neue Türorte sind grün markiert. Gezeichnete Öffnungen bleiben erhalten.");
        if self.state.0.assumed {
            ui.colored_label(RED, "Maßstab angenommen");
        }
        number(ui, "Türbreite in m", &mut w.breite, 0.3..=8.);
        let neu = w.breite != w.berechnet;
        if neu {
            ui.label("Türorte mit der geänderten Breite prüfen.");
        } else if w.orte.is_empty() {
            ui.label("Kein freier Platz für diese Tür an einer neuen Innenwand. Breite und Raumzuordnung prüfen oder von Hand weiterzeichnen.");
        } else {
            if w.orte.len() > 1 {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(w.aktiv > 0, egui::Button::new("Vorige"))
                        .clicked()
                    {
                        w.aktiv -= 1;
                    }
                    ui.label(format!("{} von {}", w.aktiv + 1, w.orte.len()));
                    if ui
                        .add_enabled(w.aktiv + 1 < w.orte.len(), egui::Button::new("Nächste"))
                        .clicked()
                    {
                        w.aktiv += 1;
                    }
                });
            }
            if let Some(t) = w.gewaehlt() {
                ui.separator();
                ui.label(bold(
                    format!("Wand {} · neue Verbindung", t.schnitt.0 + 1),
                    14.,
                ));
                ui.label(format!("Von {}", w.raeume[t.von]));
                ui.label(format!("Nach {}", w.raeume[t.nach]));
                let rest = w.vorher - t.zusaetzlich;
                let neu = if t.zusaetzlich == 1 {
                    "Ein weiterer Raum ist".to_owned()
                } else {
                    format!("{} weitere Räume sind", t.zusaetzlich)
                };
                ui.colored_label(TEAL, format!("{neu} über Türen erreichbar."));
                ui.label(format!("Räume ohne Zugang · {} → {rest}", w.vorher));
                ui.small(format!("Längster neuer Weg über {} Türen, die Eingangstür mitgezählt. Offene Durchgänge und Treppen separat prüfen.",t.laengster));
                ui.small("Nutzung, Anschlag und Platz für Möbel prüfen. Eine vorhandene Einrichtung in der Vorschau wird beim Ändern der Skizze verworfen.");
            }
        }
        fuss.separator();
        if fuss.button("Zurück zur Vorschau").clicked() {
            self.tuerwahl = None;
            return Ok(true);
        }
        if neu {
            let breite = w.breite;
            if primary(fuss, "Türorte neu prüfen") {
                self.tuer_suchen(p, breite)?;
            }
        } else if w.gewaehlt().is_some() && primary(fuss, "Tür in Skizze setzen") {
            self.tuer_einsetzen(p, plot)?;
        }
        Ok(true)
    }
}

impl Auswahl {
    fn gewaehlt(&self) -> Option<&Tuerort> {
        if self.breite != self.berechnet {
            return None;
        }
        self.orte.get(self.aktiv)
    }

    pub(super) fn zeichnen(
        &self,
        painter: &egui::Painter,
        abbildung: impl Fn(Pt) -> Pos2,
        texte: &mut beschriftung::Schrift,
    ) {
        let Some(t) = self.gewaehlt() else { return };
        let [a, b, c] = t.fluegel.map(abbildung);
        let farbe = Color32::from_rgb(0, 122, 84);
        let punkte = (0..=24)
            .map(|k| {
                let u = k as f32 * std::f32::consts::FRAC_PI_2 / 24.;
                a + (b - a) * u.cos() + (c - a) * u.sin()
            })
            .collect::<Vec<_>>();
        for (f, l) in [(WHITE, 6_f32), (farbe, 3_f32)] {
            painter.line_segment([a, b], Stroke::new(l + 1., f));
            painter.line_segment([a, c], Stroke::new(l, f));
            painter.add(egui::Shape::line(punkte.clone(), Stroke::new(l - 1., f)));
        }
        painter.circle_filled(a, 4., farbe);
        texte.punkt(
            painter,
            a.lerp(b, 0.5),
            format!("Vorschlag · {:.2} m", self.breite).replace('.', ","),
            farbe,
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vorschlag_behaelt_wand_und_wartet_auf_zustimmung() {
        let mut p = Plan::new(&Default::default());
        p.replace(Doc::default(), "Wohnung");
        let s = Sketch {
            lines: linien::Lines {
                ring: vec![[0., 0.], [1200., 0.], [1200., 500.], [0., 500.]],
                inside: vec![[[400., 0.], [400., 500.]], [[800., 0.], [800., 500.]]],
                cuts: vec![
                    (0, 0.12, 90., false),
                    (5, 0.50, 85., false),
                    (2, 0.20, 100., true),
                ],
                ..Default::default()
            },
            labels: vec![
                ([200., 200.], "Diele".into()),
                ([600., 200.], "Wohnen".into()),
                ([1000., 200.], "Essen".into()),
            ],
            reference: vec![[0., 0.], [1200., 0.]],
            length: 12.,
            locked: true,
            shift: [-1.6, 2.4],
            angle: 17.,
            ..Default::default()
        };
        let mut pad = Pad::default();
        pad.state.0 = s.clone();
        let entwurf = s.prepare(&p, None, None).unwrap();
        let d = entwurf.doc.clone();
        let r = crate::raeume::erkennen(&d);
        assert_eq!((r.len(), offen(&d, &r)), (3, 2));
        let namen = vec![""; r.len()];
        assert!(s.innentueren(&d, &d, &r, &namen, 0.9).unwrap().is_empty());
        assert!(s
            .innentueren(&d, &Doc::default(), &r, &vec!["WC"; r.len()], 0.9)
            .unwrap()
            .is_empty());
        pad.preview = Some(entwurf);
        pad.tuer_suchen(&p, 0.9).unwrap();
        let w = pad.tuerwahl.as_mut().unwrap();
        assert_eq!(
            (w.orte.len(), w.orte[0].zusaetzlich, w.orte[0].laengster),
            (1, 2, 3)
        );
        w.breite = 0.8;
        assert!(pad.tuer_einsetzen(&p, None).is_err());
        assert!(pad.uebernehmen(&mut p).is_err() && p.doc.items.is_empty());
        assert!(pad.abbrechen() && pad.tuerwahl.is_none());
        assert_eq!(&pad.preview.as_ref().unwrap().doc, &d);
        assert_eq!(pad.state.0, s);
        pad.tuer_suchen(&p, 0.8).unwrap();
        let vor = pad.state.clone();
        pad.tuer_einsetzen(&p, None).unwrap();
        pad.record(vor);
        assert!(p.doc.items.is_empty());
        let neu = pad.state.0.clone();
        assert!(
            neu.locked
                && neu.lines.ring == s.lines.ring
                && neu.lines.inside == s.lines.inside
                && neu.lines.cuts.starts_with(&s.lines.cuts)
        );
        pad.history(false);
        assert_eq!(pad.state.0, s);
        pad.history(true);
        assert_eq!(pad.state.0, neu);
        let b = neu.prepare(&p, None, None).unwrap();
        let neu_r = crate::raeume::erkennen(&b.doc);
        assert_eq!((neu_r.len(), offen(&b.doc, &neu_r)), (3, 0));
        assert!(b
            .doc
            .items
            .iter()
            .any(|w| w.kind == Kind::Door && (w.a.dist(w.b) - 0.80).abs() < 1e-6));
        assert!(b
            .doc
            .items
            .iter()
            .filter(|w| w.kind == Kind::Wall || w.kind == Kind::Window)
            .all(|w| d
                .items
                .iter()
                .any(|u| u.kind == w.kind && u.a.dist(w.a) < 1e-6 && u.b.dist(w.b) < 1e-6)));
        assert!(r
            .iter()
            .zip(&neu_r)
            .all(|(a, b)| (a.flaeche - b.flaeche).abs() < 1e-7));
        pad.preview = Some(b);
        pad.uebernehmen(&mut p).unwrap();
        assert!(p.apply_step(false).unwrap() && p.doc.items.is_empty());
        assert!(p.apply_step(true).unwrap());
        assert_eq!(offen(&p.doc, &crate::raeume::erkennen(&p.doc)), 0);
    }
}
