//! ENT-03 · Innenaufteilung und Flächenkontrolle an der Vorschau.
use super::*;
use crate::entwurf::skizze::zugang::{wege, Verbindung, Weg};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    Links,
    Oben,
    Beide,
    #[default]
    Frei,
}

pub(super) struct Wunsch {
    pub(super) epoch: u64,
    pub(super) basis: Sketch,
    liste: Vec<(String, Option<f64>)>,
    form: Form,
    tuer: Option<f64>,
    ersetzen: bool,
}
impl Wunsch {
    pub(super) fn rechnen(&self, stop: &std::sync::atomic::AtomicBool) -> R<Vec<Sketch>> {
        let eine = match self.form {
            Form::Frei => {
                return self
                    .basis
                    .raumvorschlaege(&self.liste, self.tuer, self.ersetzen, stop)
            }
            Form::Beide => self
                .basis
                .vergleichen(&self.liste, self.tuer, self.ersetzen),
            Form::Links | Form::Oben => self.basis.aufteilung(
                &self.liste,
                self.form == Form::Oben,
                self.tuer,
                self.ersetzen,
            ),
        }?;
        Ok(vec![eine])
    }
}

#[derive(Default, Clone, PartialEq)]
pub(super) struct Eingabe {
    pub(super) auftrag: String,
    pub(super) form: Form,
    pub(super) innentuer: Option<f64>,
    pub(super) ersetzen: bool,
    pub(super) moebel: moebelauswahl::Auswahl,
}
impl Eingabe {
    pub(super) fn zeigen(&mut self, ui: &mut Ui, skizze: &Sketch, p: &Plan) -> R<Option<Wunsch>> {
        if !skizze.locked || skizze.room {
            self.ersetzen = false;
            return Ok(None);
        }
        ui.separator();
        ui.label(bold("Innen aufteilen", 15.));
        ui.small(
            "Räume durch Kommas trennen. Flächen in m². Räume ohne Vorgabe teilen sich den Rest.",
        );
        ui.add(
            egui::TextEdit::multiline(&mut self.auftrag)
                .desired_rows(2)
                .char_limit(600)
                .hint_text("Küche 12 m², Bad 6 m², Wohnen")
                .desired_width(f32::INFINITY),
        );
        if !self.auftrag.trim().is_empty() {
            match raumliste::lesen(&self.auftrag) {
                Ok(l) => {
                    let summe = l.iter().filter_map(|s| s.1).sum::<f64>();
                    let namen = l
                        .iter()
                        .map(|(name, _)| name.as_str())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    ui.small(if summe > 0. {
                        format!("{namen} · {} m² vorgegeben", dezimal(summe))
                    } else {
                        namen
                    });
                }
                Err(e) => {
                    ui.colored_label(RED, e);
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.form, Form::Links, "Von links");
            ui.selectable_value(&mut self.form, Form::Oben, "Von oben");
            ui.selectable_value(&mut self.form, Form::Beide, "Beide prüfen");
            ui.selectable_value(&mut self.form, Form::Frei, "Frei anordnen");
        });
        if self.form == Form::Frei {
            ui.small("Bis zu drei Aufteilungen nach Flächen, Türen, Fensterlage und Raumform. Außenwände und Öffnungen bleiben fixiert. Die Reihenfolge darf sich ändern.");
        }
        let mut mit = self.innentuer.is_some();
        if ui
            .checkbox(&mut mit, "Räume durch Türen verbinden")
            .changed()
        {
            self.innentuer = mit.then_some(0.90);
        }
        if let Some(b) = &mut self.innentuer {
            number(ui, "Türbreite in m", b, 0.30..=8.);
            ui.small("Türpositionen und Öffnungsrichtung in der Vorschau prüfen.");
        }
        let vorhanden = skizze.mit_innenausbau();
        if vorhanden {
            ui.checkbox(
                &mut self.ersetzen,
                "Innenwände, Öffnungen innen und Raumnamen der Skizze ersetzen",
            );
            ui.small("Die Außenkontur, ihre Öffnungen und der Gebäudebestand bleiben erhalten.");
        }
        if !ui
            .add_enabled(
                !vorhanden || self.ersetzen,
                egui::Button::new("Aufteilung vorschlagen"),
            )
            .clicked()
        {
            return Ok(None);
        }
        let liste = raumliste::lesen(&self.auftrag)?;
        let wunsch = Wunsch {
            epoch: p.revision.epoch(),
            basis: skizze.clone(),
            liste,
            form: self.form,
            tuer: self.innentuer,
            ersetzen: self.ersetzen,
        };
        self.ersetzen = false;
        Ok(Some(wunsch))
    }
}

fn dezimal(x: f64) -> String {
    format!("{:.2}", if x.abs() < 0.005 { 0. } else { x }).replace('.', ",")
}
struct Zeile {
    name: String,
    benannt: bool,
    ort: Pt,
    soll: f64,
    ist: f64,
    innen: bool,
    fenster: Vec<(u32, Option<f64>)>,
    weg: Weg,
}
impl Zeile {
    fn eng(&self) -> Vec<String> {
        self.fenster
            .iter()
            .filter_map(|&(id, t)| {
                let x = t?;
                (x < Sketch::NISCHE).then(|| {
                    format!(
                        "{} · Vor Fenster {} liegen nur {} m bis zur gegenüberliegenden Wand.",
                        self.name,
                        id,
                        dezimal(x)
                    )
                })
            })
            .collect()
    }
}

pub(super) struct Bilanz {
    raeume: Vec<Zeile>,
    schmal: Vec<(usize, f64)>,
}

impl Bilanz {
    pub(super) fn neu(s: &Sketch, d: &Doc, b: &Book, ix: usize) -> Self {
        let raeume = crate::raeume::im_projekt(d, b, ix);
        let namen = crate::raumdaten::stamps(b, ix, &raeume);
        let wege = wege(d, &raeume);
        // Auch im Bestand kann es schon eine Küche mit demselben Namen
        // geben. Für die Aufteilung zählt der gesetzte Punkt im Raum.
        let lage = s.placement().ok();
        let marken = s
            .labels
            .iter()
            .filter_map(|(p, _)| lage.as_ref().map(|v| v.world(*p)))
            .collect::<Vec<_>>();
        let raeume = raeume
            .iter()
            .zip(namen)
            .zip(wege)
            .map(|((r, stempel), weg)| {
                let marke = marken
                    .iter()
                    .copied()
                    .find(|q| crate::gelaende::contains_path(&r.punkte, &[*q]));
                Zeile {
                    benannt: marke.is_some(),
                    ort: marke.unwrap_or(r.mitte),
                    name: if stempel.info.name.is_empty() {
                        stempel.info.number
                    } else {
                        stempel.info.name
                    },
                    soll: stempel.info.target,
                    ist: r.flaeche,
                    innen: r.innen,
                    fenster: Sketch::fenstertiefen(d, r),
                    weg,
                }
            })
            .collect();
        // Hinweis zur Lesbarkeit kleiner Zeichnungen. Ersetzt keine Fachprüfung.
        let schmal = s
            .lines
            .cuts
            .iter()
            .enumerate()
            .filter_map(|(j, &(nr, _, w, fenster))| {
                if fenster {
                    return None;
                }
                let e = s.lines.edges().nth(nr)?;
                let breite = w * s.wandmass(e).ok()?;
                (breite < 0.6 - 1e-8).then_some((j, breite))
            })
            .collect();
        Self { raeume, schmal }
    }

    pub(super) fn getrennt(&self) -> bool {
        self.raeume.iter().any(|r| r.weg.art == Verbindung::Zugang)
            && self.raeume.iter().any(|r| r.weg.art != Verbindung::Zugang)
    }

    pub(super) fn stempel(&self) -> impl Iterator<Item = (Pt, &str, f64)> {
        self.raeume
            .iter()
            .filter(|r| r.innen || r.benannt)
            .map(|r| (r.ort, r.name.as_str(), r.ist))
    }

    fn restflaeche(&self) -> Option<String> {
        let teile = || self.raeume.iter().filter(|r| r.benannt);
        let mut ohne = teile().filter(|r| r.soll <= 0.);
        let frei = ohne.next()?;
        if ohne.next().is_some()
            || !teile().any(|r| r.soll > 0.)
            || !matches!(frei.name.split_whitespace().next(), Some("Diele" | "Flur"))
            || teile().any(|r| r.soll > 0. && r.ist >= frei.ist - 0.005)
        {
            return None;
        }
        Some(format!(
            "Die größte Fläche geht an „{}“ ({} m²). Für einen kleineren Flur dessen Fläche festlegen und bei einem anderen Zimmer die Fläche offenlassen.",
            frei.name, dezimal(frei.ist)
        ))
    }

    pub(super) fn unterschiede(&self) -> (String, Vec<String>) {
        let zeilen: Vec<_> = self.raeume.iter().filter(|r| r.benannt).collect();
        let info = zeilen
            .iter()
            .map(|r| format!("{} {} m²", r.name, dezimal(r.ist)))
            .collect::<Vec<_>>()
            .join(" · ");
        let mut hinweise = zeilen.iter().flat_map(|r| r.eng()).collect::<Vec<_>>();
        hinweise.extend(self.restflaeche());
        let mut durchgang = std::collections::BTreeSet::new();
        for r in &zeilen {
            if let Some(i) = r.weg.von {
                let name = &self.raeume[i].name;
                let typ = name.split_whitespace().next().unwrap_or("").to_lowercase();
                if matches!(
                    typ.as_str(),
                    "schlafen"
                        | "schlafzimmer"
                        | "kind"
                        | "gäste"
                        | "bad"
                        | "wc"
                        | "duschbad"
                        | "technik"
                        | "zimmer"
                ) {
                    durchgang.insert(name.as_str());
                }
            }
        }
        for name in durchgang {
            hinweise.push(format!("Raumfolge prüfen. Ein Zugang führt durch {name}."));
        }
        let offen = zeilen
            .iter()
            .filter(|r| r.fenster.is_empty())
            .map(|r| r.name.as_str())
            .collect::<Vec<_>>();
        if !offen.is_empty() {
            hinweise.push(format!(
                "Ohne Fenster an der Raumgrenze · {}",
                offen.join(", ")
            ));
        }
        for r in zeilen
            .into_iter()
            .filter(|r| r.soll > 0. && (r.ist - r.soll).abs() >= 0.005)
        {
            hinweise.push(format!(
                "{} · Ziel {} m², Abweichung {} m²",
                r.name,
                dezimal(r.soll),
                dezimal(r.ist - r.soll)
            ));
        }
        (info, hinweise)
    }

    pub(super) fn kopf(&self, ui: &mut Ui, geschoss: &str) {
        let n = self.raeume.len();
        let flaeche = dezimal(self.raeume.iter().map(|r| r.ist).sum());
        ui.label(format!(
            "{geschoss} gesamt · {n} {} · {flaeche} m²",
            if n == 1 { "Raum" } else { "Räume" }
        ));
        let neu = self.raeume.iter().filter(|r| r.benannt).collect::<Vec<_>>();
        if !neu.is_empty() && neu.len() < n {
            ui.small(format!(
                "Davon in der Skizze benannt · {} · {} m²",
                neu.len(),
                dezimal(neu.iter().map(|r| r.ist).sum())
            ));
        }
    }

    pub(super) fn zeigen(&self, ui: &mut Ui) -> Option<usize> {
        let mut praezisieren = None;
        for &(j, wert) in &self.schmal {
            ui.colored_label(
                RED,
                format!("Tür {} · nur {} m breit", j + 1, dezimal(wert)),
            );
            if ui.button(format!("Öffnung {} prüfen", j + 1)).clicked() {
                praezisieren = Some(j)
            }
        }
        let ziele = self.raeume.iter().any(|r| r.soll > 0.);
        if let Some(text) = self.restflaeche() {
            ui.label(text);
        }
        egui::CollapsingHeader::new("Raumflächen in m²")
            .default_open(ziele || self.raeume.len() <= 6)
            .show(ui, |ui| {
                egui::Grid::new("SkizzeRaumflaechen")
                    .min_col_width(12.)
                    .max_col_width(104.)
                    .spacing([8., 3.])
                    .striped(true)
                    .show(ui, |ui| {
                        ui.strong("Raum");
                        if ziele {
                            ui.strong("Soll");
                        }
                        ui.strong("Ist");
                        if ziele {
                            ui.strong("Δ");
                        }
                        ui.end_row();
                        for r in &self.raeume {
                            ui.label(&r.name);
                            if ziele {
                                ui.label(if r.soll > 0. {
                                    dezimal(r.soll)
                                } else {
                                    "–".into()
                                });
                            }
                            ui.label(dezimal(r.ist));
                            if ziele {
                                let wert = if r.soll > 0. {
                                    dezimal(r.ist - r.soll)
                                } else {
                                    "–".into()
                                };
                                ui.label(wert);
                            }
                            ui.end_row();
                        }
                    });
                if self.raeume.iter().any(|r| !r.innen) {
                    ui.colored_label(
                        RED,
                        "Fläche teils über Wandachsen ermittelt. Raumkontur prüfen.",
                    );
                }
            });
        for text in self.raeume.iter().flat_map(Zeile::eng) {
            ui.colored_label(RED,text).on_hover_text("Freie Tiefe senkrecht zur Fenstermitte. Unter 60 cm weist PLAN auf eine enge Stelle hin. Das ist eine Entwurfshilfe.");
        }
        let fensterlos = self
            .raeume
            .iter()
            .filter(|r| r.fenster.is_empty())
            .map(|r| r.name.as_str())
            .collect::<Vec<_>>();
        if !fensterlos.is_empty() {
            ui.small(format!("Ohne Fenster an der Raumgrenze · {}",fensterlos.join(", "))).on_hover_text("Direkte Zuordnung im Grundriss. Außenbezug, Tageslicht und Lüftung gesondert beurteilen.");
        }
        if self.raeume.len() > 1 {
            if self.raeume.iter().any(|r| r.weg.art == Verbindung::Zugang) {
                egui::CollapsingHeader::new("Wege über Türen").show(ui, |ui| {
                    ui.small("Mögliche Zugänge auf diesem Geschoss. Gezählt werden Türen mit einer oder zwei erkannten Raumseiten.");
                    for r in &self.raeume {
                        let Some(id)=r.weg.tuer else {continue};
                        let von=r.weg.von.map_or("Zugang",|i|self.raeume[i].name.as_str());
                        ui.label(format!("{von} → {} · Tür {id}",r.name))
                            .on_hover_ui(|ui|{
                                let mut schritte=vec![];
                                let mut jetzt=r;
                                while let Some(t)=jetzt.weg.tuer {
                                    schritte.push(format!("Tür {t} → {}",jetzt.name));
                                    let Some(i)=jetzt.weg.von else {break};
                                    jetzt=&self.raeume[i];
                                }
                                schritte.reverse();
                                ui.label(schritte.join("\n"));
                            });
                    }
                    ui.small("Treppen, freie Durchgänge und Fluchtwege separat prüfen.");
                });
            }
            for (art, hinweis) in [
                (Verbindung::KeineTuer, "Keine Tür an der Raumgrenze"),
                (Verbindung::NurInnen, "Nur Innentüren verbunden"),
            ] {
                let offen = self
                    .raeume
                    .iter()
                    .filter(|r| r.weg.art == art)
                    .map(|r| r.name.as_str())
                    .collect::<Vec<_>>();
                if !offen.is_empty() {
                    ui.label(format!("{hinweis} bei {}. Zugang prüfen.",offen.join(", ")))
                        .on_hover_text("Die Vorschau verfolgt Türen auf diesem Geschoss bis zu einer Tür mit nur einer erkannten Raumseite. Offene Durchgänge und Treppen gesondert prüfen.");
                }
            }
        }
        praezisieren
    }
}

#[test]
fn skizze_bilanz_trennt_gleichnamige_raeume_im_bestand() {
    let mut p = Plan::new(&Default::default());
    p.replace(Doc::default(), "Anbau");
    let mut s = Sketch {
        lines: linien::Lines {
            ring: vec![[0., 0.], [800., 0.], [800., 500.], [0., 500.]],
            ..Default::default()
        },
        length: 8.,
        reference: vec![[0., 0.], [800., 0.]],
        labels: vec![([150., 230.], "Küche".into())],
        shift: [1., 1.],
        ..Default::default()
    };
    let alt = s.prepare(&p, None, None).unwrap();
    p.commit_identified(alt.doc, alt.book, false).unwrap();
    s.shift = [10., 1.];
    s.lines.inside.push([[300., 0.], [300., 500.]]);
    s.labels.push(([500., 200.], "Diele".into()));
    s.soll = vec![13., 0.];
    let neu = s.prepare(&p, None, None).unwrap();
    let mut bilanz = Bilanz::neu(&s, &neu.doc, &neu.book, 0);
    assert_eq!(bilanz.raeume.len(), 3);
    assert_eq!(
        bilanz.raeume.iter().filter(|r| r.name == "Küche").count(),
        2
    );
    let (aufteilung, hinweise) = bilanz.unterschiede();
    assert_eq!(aufteilung.matches("Küche").count(), 1);
    assert!(hinweise.iter().any(|q| q.contains("größte Fläche")));
    let diele = bilanz
        .raeume
        .iter_mut()
        .find(|r| r.name == "Diele")
        .unwrap();
    diele.soll = diele.ist;
    assert!(bilanz.restflaeche().is_none());
}
