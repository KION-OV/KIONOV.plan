//! Konturen teilen und runden. Während der Auswahl bleibt die ursprüngliche
//! Zeichnung sichtbar. Erst der Knopf verändert den zurücknehmbaren Entwurf.
use super::*;
use geometriekern::umformen::{Change, Fillet};
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::profil) enum ToolKind {
    #[default]
    Round,
    Divide,
    Rotate,
    Mirror,
    Stretch,
}
impl ToolKind {
    fn name(self) -> &'static str {
        match self {
            Self::Round => "Ecke runden",
            Self::Divide => "Nach Länge teilen",
            Self::Rotate => "Profil drehen",
            Self::Mirror => "Profil spiegeln",
            Self::Stretch => "Ende strecken",
        }
    }
}
#[derive(Clone, Default)]
pub(in crate::profil) struct Edit {
    pub active: bool,
    pub kind: ToolKind,
    pub value: String,
    pub y: String,
}
#[derive(Clone, Copy)]
pub(in crate::profil) enum Operation {
    Round(Fillet),
    Divide(f64, Point),
    Rigid(Change, Point),
    Stretch(Point, Point),
}
impl Operation {
    fn description(self) -> String {
        match self {
            Self::Round(f) => format!(
                "R {} mm · Tangentenabstand {} mm · Bogen {} mm",
                mm(f.radius),
                mm(f.setback),
                mm(f.turn.abs() * f.radius)
            ),
            Self::Divide(_, q) => format!("Teilpunkt {} mm ab Projektursprung", xy(q)),
            Self::Rigid(_, q) => format!("Bezug {} mm · alle Ränder", xy(q)),
            Self::Stretch(_, q) => format!("Neues Ende {} mm", xy(q)),
        }
    }
    fn apply(self, sk: &mut Sketch, ix: Index) -> R<()> {
        match self {
            Self::Round(f) => {
                let g = sk.geom.as_ref().ok_or("Kontur fehlt.")?;
                let (rounded, _) = g.rounded(ix, f.radius).map_err(cause)?;
                sk.geom = Some(rounded);
                sk.select(Some(Index::new(ix.ring, ix.edge + 1)));
            }
            Self::Divide(t, _) => {
                let g = sk.geom.as_mut().ok_or("Kontur fehlt.")?;
                g.get_mut(ix.ring)
                    .ok_or("Rand fehlt.")?
                    .split(ix.edge, t)
                    .map_err(cause)?;
            }
            Self::Rigid(q, _) => {
                let g = sk.geom.as_ref().ok_or("Kontur fehlt.")?;
                sk.geom = Some(q.profile(g).map_err(cause)?);
            }
            Self::Stretch(_, pt) => sk.reposition(ix, Handle::End, pt)?,
        }
        sk.result().map_err(cause)?;
        Ok(())
    }
}
impl Pad {
    pub(in crate::profil) fn preview_trim(&self) -> R<(Index, Operation)> {
        let sk = &self.state.sketch;
        if sk.tool != Tool::Select {
            return Err("Eine Kante wählen.".into());
        }
        let ix = sk.selected.ok_or("Eine Kante wählen.")?;
        let path = sk.current().ok_or("Aktueller Rand fehlt.")?;
        let c = path.curve(ix.edge).map_err(cause)?;
        let value = &self.trim.value;
        let op = match self.trim.kind {
            ToolKind::Round => {
                let next = ix.edge + 1;
                if next == path.edges.len() && !path.closed() {
                    return Err("Am freien Ende fehlt die nächste Kante.".into());
                }
                let other = path.curve(next % path.edges.len()).map_err(cause)?;
                if !matches!(
                    (c.edge(), other.edge()),
                    (Edge::Line { .. }, Edge::Line { .. })
                ) {
                    return Err(
                        "Für einen Radius zwei aufeinanderfolgende gerade Kanten wählen.".into(),
                    );
                }
                let radius = number(value)?;
                let f=Fillet::new(c.start(),c.end(),other.end(),radius).map_err(|_|"Der Radius passt nicht zwischen diese beiden Kanten. Einen kleineren positiven Wert wählen.")?;
                Operation::Round(f)
            }
            ToolKind::Divide => {
                let distance = number(value)?;
                let t = c
                    .parameter_at_distance(distance)
                    .filter(|x| *x > 0. && *x < 1.)
                    .ok_or_else(|| {
                        format!(
                            "Abstand ab Start größer als 0 und kleiner als {} mm wählen.",
                            mm(c.length())
                        )
                    })?;
                Operation::Divide(t, c.at(t))
            }
            ToolKind::Rotate | ToolKind::Mirror => {
                let (base, axis) = self
                    .aim
                    .pin
                    .map(|a| (a.origin(), a.axis()))
                    .unwrap_or((c.start(), p(1., 0.)));
                let angle = mass::angle(value)?;
                let action = if self.trim.kind == ToolKind::Rotate {
                    Change::Rotate {
                        center: base,
                        angle,
                    }
                } else {
                    Change::Reflect {
                        through: base,
                        bearing: axis.y.atan2(axis.x) + angle,
                    }
                };
                Operation::Rigid(action, base)
            }
            ToolKind::Stretch => {
                let v = p(number(value)?, number(&self.trim.y)?);
                if v.length() < geometriekern::GAP {
                    return Err("Eine Strecke größer als null angeben.".into());
                }
                Operation::Stretch(c.end(), c.end() + v)
            }
        };
        Ok((ix, op))
    }
    pub(in crate::profil) fn apply_trim(&mut self) -> R<()> {
        let (ix, op) = self.preview_trim()?;
        if !self.edit(|sk| op.apply(sk, ix)) {
            return Err(self.error.clone());
        }
        self.trim.active = false;
        self.side = false;
        self.info = op.description();
        self.view.fit = matches!(op, Operation::Rigid(..));
        Ok(())
    }
    pub(super) fn edge_tools(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let label = if self.trim.active {
                "Bearbeitung schließen"
            } else {
                "Kante bearbeiten"
            };
            if ui.button(label).clicked() {
                self.trim.active = !self.trim.active;
                if self.trim.value.is_empty() {
                    self.trim.value = "250".into();
                    self.trim.y = "0".into()
                }
                self.error.clear()
            }
        });
        if !self.trim.active {
            return;
        }
        ui.separator();
        let old = self.trim.kind;
        egui::ComboBox::from_id_salt("Kurvenbearbeitung")
            .width(200.)
            .selected_text(self.trim.kind.name())
            .show_ui(ui, |ui| {
                for k in [
                    ToolKind::Round,
                    ToolKind::Divide,
                    ToolKind::Rotate,
                    ToolKind::Mirror,
                    ToolKind::Stretch,
                ] {
                    ui.selectable_value(&mut self.trim.kind, k, k.name());
                }
            });
        if self.trim.kind != old {
            self.trim.value = match self.trim.kind {
                ToolKind::Rotate => "30",
                ToolKind::Mirror => "90",
                _ => "250",
            }
            .into();
            self.trim.y = "0".into();
            self.error.clear();
        }
        let label = match self.trim.kind {
            ToolKind::Round => "Radius am Ende · mm",
            ToolKind::Divide => "Abstand ab Start · mm",
            ToolKind::Rotate | ToolKind::Mirror => "Winkel · °",
            ToolKind::Stretch => "ΔX · mm",
        };
        ui.horizontal_wrapped(|ui| {
            for (s, t) in [(label, &mut self.trim.value), ("ΔY · mm", &mut self.trim.y)] {
                if s.starts_with("ΔY") && self.trim.kind != ToolKind::Stretch {
                    continue;
                }
                ui.label(txt(s));
                if ui
                    .add_sized(vec2(90., 26.), TextEdit::singleline(t).char_limit(36))
                    .changed()
                {
                    self.error.clear()
                }
            }
        });
        if matches!(self.trim.kind, ToolKind::Rotate | ToolKind::Mirror) {
            ui.label(txt(if self.aim.pin.is_some() {
                "Bezugspunkt aktiv. Spiegelwinkel relativ zur Bezugsachse."
            } else {
                "Der Anfang der Kante dient als Bezug. Spiegelwinkel ab X."
            }));
        }
        let info = self.preview_trim();
        match &info {
            Ok((_, q)) => {
                ui.label(txt(q.description()).color(TEAL));
            }
            Err(e) => {
                ui.label(txt(e).color(RED));
            }
        }
    }
    pub(in crate::profil) fn trim_order(&mut self) -> bool {
        if self.state.sketch.selected.is_none() {
            return false;
        }
        let norm = self.text.trim().trim_end_matches('.').to_lowercase();
        let Some((kind, value)) = [
            ("ecke runden radius ", ToolKind::Round),
            ("abrunden mit ", ToolKind::Round),
            ("raccorda raggio ", ToolKind::Round),
            ("kante teilen bei ", ToolKind::Divide),
            ("dividi a ", ToolKind::Divide),
            ("profil drehen um ", ToolKind::Rotate),
            ("ruota profilo di ", ToolKind::Rotate),
            ("profil spiegeln an ", ToolKind::Mirror),
            ("specchia profilo a ", ToolKind::Mirror),
        ]
        .into_iter()
        .find_map(|(prefix, k)| norm.strip_prefix(prefix).map(|s| (k, s))) else {
            return false;
        };
        if let Err(e) = self.guard() {
            self.error = e;
            return true;
        }
        self.trim = Edit {
            active: true,
            kind,
            value: value.to_owned(),
            y: "0".into(),
        };
        self.state.sketch.select(self.state.sketch.selected);
        self.refresh();
        self.prompt = false;
        self.side = true;
        self.info = "Maßvorschlag an der gewählten Kante prüfen.".into();
        true
    }
}
