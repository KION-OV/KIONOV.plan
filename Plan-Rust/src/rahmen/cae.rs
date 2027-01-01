//! Gemeinsame Objektwahl für Projektbaum, Modell und Auswertung.
//! Die Auswahl bleibt in Plan. Nur der ausdrücklich gemerkte Vergleich ist eine Kopie.
use super::*;
use crate::{
    einstieg::Action,
    kern::{Item, Kind},
};

#[derive(Default)]
pub(crate) struct Arbeitsplatz {
    pub baum: Option<bool>,
    pub daten: Option<bool>,
    pub detail: bool,
    pub detail_frei: bool,
    pub innenansicht: bool,
    pub schnitt: Option<crate::detail::Cut>,
    pub funktionen: bool,
    pub separat: bool,
    pub rollen: bool,
    pub(super) wechsel: Option<(usize, Option<u32>)>,
    pub(crate) dock: super::arbeitsraum::Dock,
    pub(super) fach: super::arbeitsraum::Fachstand,
    pub tragliste: crate::tragangaben::Liste,
    pub(super) filter: String,
    pub(super) art: Option<Kind>,
    pub(super) vergleich: Option<Merkstand>,
    pub(super) nur_liste: bool,
    raumstand: Option<[u64; 2]>,
    wandraeume: std::collections::HashMap<u32, String>,
    letzte_zeile: Option<u32>,
    gruppenentwurf: bool,
    preis: Option<([u64; 2], super::preisbasis::Basis)>,
    letzter_ast: Option<u32>,
    zurueck: Option<(usize, Option<String>, Pt, f32)>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Merkstand {
    geschoss: String,
    key: String,
    objekt: Item,
    #[serde(skip)]
    preis: Option<std::sync::Arc<super::preisbasis::Basis>>,
    #[serde(skip, default = "frueher")]
    revision: [u64; 2],
}

fn frueher() -> [u64; 2] {
    [u64::MAX; 2]
}

impl Arbeitsplatz {
    pub(crate) fn vergleich_aktiv(&self) -> bool {
        self.vergleich.is_some()
    }
    pub(crate) fn preis_merken(
        &mut self,
        doc: &crate::kern::Doc,
        book: &crate::detail::Book,
        id: u32,
    ) {
        if let Some(v) = &mut self.vergleich {
            v.preis = super::preisbasis::lesen(doc, book, &[id].into_iter().collect())
                .map(std::sync::Arc::new);
        }
    }
    pub(crate) fn merken(&mut self, book: &crate::detail::Book, item: &Item, revision: [u64; 2]) {
        self.nur_liste = false;
        self.preis = None;
        self.vergleich = Some(Merkstand {
            geschoss: book.level_name(book.index()),
            key: book.identity.key(&format!("item/{}", item.id)),
            objekt: item.clone(),
            preis: None,
            revision,
        });
    }
}

fn code(i: &Item) -> String {
    let k = match i.kind {
        Kind::Window => "F",
        Kind::Wall => "W",
        Kind::Door => "T",
        _ => name(i.kind),
    };
    format!("{k}{}", i.id)
}
fn zahl(v: f64) -> String {
    format!("{v:.3}").replace('.', ",")
}
fn treffer(i: &Item, s: &str) -> bool {
    s.is_empty() || code(i).to_lowercase().contains(s) || name(i.kind).to_lowercase().contains(s)
}
/// Die Zeichnungsachse der Öffnung muss sich mit einer echten Raumkante
/// überdecken. Ein gemeinsamer Eckpunkt reicht nicht. Auch bei Bogenwänden
/// liegen die gespeicherten Öffnungsstationen auf der Zeichenachse.
fn grenzt_an(i: &Item, achsen: &[Pt]) -> bool {
    let l = i.a.dist(i.b);
    if l <= 1e-6 {
        return false;
    }
    let u = (i.b - i.a) * (1. / l);
    let ort = |p: Pt| {
        let v = p - i.a;
        ((v.x * u.y - v.y * u.x).abs() < 0.0001).then_some(v.x * u.x + v.y * u.y)
    };
    achsen
        .iter()
        .zip(achsen.iter().cycle().skip(1))
        .any(|(&a, &b)| {
            if let (Some(x), Some(y)) = (ort(a), ort(b)) {
                x.max(y).min(l) - x.min(y).max(0.) > 1e-5
            } else {
                false
            }
        })
}

fn spalten(platz: f32) -> [(&'static str, f32); 14] {
    let mut kopf = [
        ("Objekt", 82.),
        ("Geschoss", 98.),
        ("Bauteil", 110.),
        ("L / B [m]", 94.),
        ("H [m]", 78.),
        ("Dicke [m]", 90.),
        ("Brüstung [m]", 104.),
        ("Wand", 62.),
        ("A¹ [m²]", 76.),
        ("Räume", 145.),
        ("Maßbezug", 140.),
        ("Typ / Bauart", 200.),
        ("Δ L/B [m]", 110.),
        ("Stand", 158.),
    ];
    let mut rest = platz - kopf.iter().map(|(_, b)| *b).sum::<f32>();
    if rest < 0. {
        for (ix, min) in [
            (11, 126.),
            (13, 137.),
            (10, 110.),
            (12, 86.),
            (0, 66.),
            (1, 82.),
            (2, 88.),
            (9, 110.),
        ] {
            let ab = (-rest).min(kopf[ix].1 - min);
            kopf[ix].1 -= ab;
            rest += ab;
        }
    } else {
        let zugabe = (rest * 0.23).min(95.);
        kopf[2].1 += zugabe;
        kopf[9].1 += (rest - zugabe).min(290.);
    }
    kopf
}

/// Den ersten angezeigten Datensatz an der Zeilengrenze beginnen lassen.
pub(crate) fn zeilensprung(ix: usize, n: usize, hoehe: f32, zeile: f32) -> f32 {
    let anzahl = ((hoehe / zeile).floor() as usize).max(1);
    let erste = ix
        .saturating_sub(anzahl / 2)
        .min(n.saturating_sub((hoehe / zeile).ceil() as usize));
    erste as f32 * zeile
}

fn zeile(ui: &mut Ui, spalten: &[(&str, f32)], aktiv: bool, kopf: bool) -> Response {
    let breite = spalten
        .iter()
        .map(|(_, b)| *b)
        .sum::<f32>()
        .max(ui.available_width());
    let (r, a) = ui.allocate_exact_size(
        vec2(breite, 24.),
        if kopf { Sense::hover() } else { Sense::click() },
    );
    let p = ui.painter();
    p.rect_filled(
        r,
        0,
        if aktiv {
            SOFT
        } else if kopf || a.hovered() {
            PAPER
        } else {
            WHITE
        },
    );
    if aktiv {
        p.vline(r.left() + 1., r.y_range(), Stroke::new(3.0f32, TEAL));
    }
    let mut x = r.left();
    for (j, (s, b)) in spalten.iter().enumerate() {
        let rechts = (3..=8).contains(&j);
        let pos = pos2(if rechts { x + b - 9. } else { x + 8. }, r.center().y);
        let zelle = Rect::from_min_size(pos2(x, r.top()), vec2(*b, r.height()));
        p.with_clip_rect(zelle.intersect(ui.clip_rect())).text(
            pos,
            if rechts {
                Align2::RIGHT_CENTER
            } else {
                Align2::LEFT_CENTER
            },
            s,
            if kopf || j == 0 {
                sem(12.)
            } else {
                FontId::proportional(13.)
            },
            if aktiv {
                TEAL
            } else if kopf {
                SUB
            } else {
                INK
            },
        );
        x += b;
    }
    p.hline(r.x_range(), r.bottom(), Stroke::new(0.6f32, EDGE));
    if !kopf {
        a.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, true, aktiv, spalten[0].0)
        });
    }
    a
}

impl Plan {
    pub(crate) fn daten_sichtbar(&self, c: &Context) -> bool {
        self.rahmen.cae.daten.unwrap_or(
            c.screen_rect().width() >= 1600.
                && c.screen_rect().height() >= 920.
                && self.book.house.is_some(),
        )
    }
    pub(crate) fn objekt_zeigen(&mut self, geschoss: usize, id: Option<u32>, merken: bool) -> bool {
        if self.proposal.is_some()
            || self.job.is_some()
            || self.anchor.is_some()
            || self.drag.is_some()
            || self.bau.inputs.is_some()
            || self.group_active()
            || self.section.panes.placing()
        {
            self.note(
                "Zuerst die laufende Bearbeitung abschließen oder mit Esc beenden.",
                false,
            );
            return false;
        }
        let doc = match &self.book.house {
            Some(h) if geschoss < h.levels.len() => h.doc(&self.doc, geschoss),
            None if geschoss == 0 => &self.doc,
            _ => {
                self.note("Das Geschoss ist nicht mehr verfügbar.", true);
                return false;
            }
        };
        if id.is_some_and(|id| find(doc, id).is_none()) {
            self.note(
                "Das Bauteil ist in diesem Geschoss nicht mehr vorhanden.",
                true,
            );
            return false;
        }
        let vorher = (self.book.index(), self.sel, self.center, self.scale);
        if geschoss != vorher.0 && !self.switch_floor(geschoss) {
            return false;
        }
        if self.tool != Tool::Select {
            let perspektive = self.perspective;
            self.tool(Tool::Select);
            self.perspective = perspektive;
        }
        self.stuetze.gewaehlt = None;
        self.decke.gewaehlt = None;
        self.text.gewaehlt = None;
        self.select(id);
        if merken && (vorher.0, vorher.1) != (geschoss, id) {
            let key = vorher
                .1
                .map(|id| self.book.identity.key(&format!("item/{id}")));
            self.rahmen.cae.zurueck = Some((vorher.0, key, vorher.2, vorher.3));
        }
        if id.is_some() {
            self.rahmen.agent.offen = false;
            self.workspace.inspector = Some(true);
            if self.perspective && self.view.target.is_some() {
                self.aim_selection();
            }
            if let Some(i) = &self.edit {
                let ziel = (i.a + i.b) * 0.5;
                let rel = ziel - self.center;
                if rel.x.abs() as f32 * self.scale > self.area.width() * 0.43
                    || rel.y.abs() as f32 * self.scale > self.area.height() * 0.43
                {
                    self.center = ziel;
                }
            }
        }
        true
    }
    pub(crate) fn hat_rueckweg(&self) -> bool {
        self.rahmen.cae.zurueck.is_some()
    }
    pub(crate) fn letzte_auswahl(&mut self) {
        if let Some((g, key, mitte, massstab)) = self.rahmen.cae.zurueck.take() {
            let ziel = if let Some(key) = &key {
                let found =
                    (0..self.book.house.as_ref().map_or(1, |h| h.levels.len())).find_map(|ix| {
                        let d = self
                            .book
                            .house
                            .as_ref()
                            .map_or(&self.doc, |h| h.doc(&self.doc, ix));
                        d.items
                            .iter()
                            .find(|i| self.book.identity.key(&format!("item/{}", i.id)) == *key)
                            .map(|i| (ix, Some(i.id)))
                    });
                let Some(ziel) = found else {
                    self.note(
                        "Die vorherige Auswahl ist in diesem Modellstand nicht mehr vorhanden.",
                        true,
                    );
                    return;
                };
                ziel
            } else {
                (g, None)
            };
            if self.objekt_zeigen(ziel.0, ziel.1, false) {
                self.workspace.plan_rect = None;
                self.center = mitte;
                self.scale = massstab;
                self.fit = false;
            } else {
                self.rahmen.cae.zurueck = Some((g, key, mitte, massstab));
            }
        }
    }
    pub(crate) fn objektbaum(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(bold("Projekt", 14.).color(WHITE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .small_button("×")
                    .on_hover_text("Projektbaum ausblenden")
                    .clicked()
                {
                    self.rahmen.cae.baum = Some(false);
                }
                if ui
                    .add_enabled(
                        self.rahmen.cae.zurueck.is_some(),
                        Button::new("Zurück").small(),
                    )
                    .on_hover_text("Zur letzten Auswahl · Alt+Links")
                    .clicked()
                {
                    self.letzte_auswahl();
                }
            });
        });
        ui.add(
            TextEdit::singleline(&mut self.rahmen.cae.filter)
                .hint_text("Geschoss oder Bauteil")
                .desired_width(f32::INFINITY),
        );
        let filter = self.rahmen.cae.filter.trim().to_lowercase();
        let (fenstergeschoss, kandidaten) = self.fenster_im_baum(filter.is_empty());
        let folgen = self.rahmen.cae.letzter_ast != self.sel;
        self.rahmen.cae.letzter_ast = self.sel;
        let mut wahl = None;
        let mut raum = None;
        ScrollArea::vertical()
            .id_salt("Modellbaum")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let aktiv = self.book.index();
                let Some(haus) = self.book.house.as_ref() else {
                    return;
                };
                for (ix, titel, hoehe) in super::browser::geschosse(haus) {
                    let d = self
                        .book
                        .house
                        .as_ref()
                        .map_or(&self.doc, |h| h.doc(&self.doc, ix));

                    let suchtext = if titel.to_lowercase().contains(&filter) {
                        ""
                    } else {
                        &filter
                    };
                    let mut gruppen = Vec::new();
                    for (k, t) in [
                        (Kind::Window, "Fenster"),
                        (Kind::Door, "Türen"),
                        (Kind::Wall, "Wände"),
                    ] {
                        let mut liste: Vec<_> =
                            d.items
                                .iter()
                                .filter(|i| {
                                    i.kind == k
                                        && (treffer(i, suchtext)
                                            || self.book.types.label(i.id).is_some_and(|t| {
                                                t.to_lowercase().contains(suchtext)
                                            }))
                                })
                                .collect();
                        if !liste.is_empty() {
                            liste.sort_unstable_by_key(|i| i.id);
                            gruppen.push((t, liste));
                        }
                    }
                    let mut raeume: Vec<_> = self
                        .book
                        .rooms
                        .linked_labels()
                        .filter(|(g, _, info)| {
                            *g == ix
                                && (suchtext.is_empty()
                                    || info.label().to_lowercase().contains(suchtext))
                        })
                        .collect();
                    raeume.sort_by(|a, b| a.2.number.cmp(&b.2.number));
                    if gruppen.is_empty() && raeume.is_empty() && !suchtext.is_empty() {
                        continue;
                    }
                    let zeige_fenster = fenstergeschoss == Some(ix);
                    let auf = if !filter.is_empty() || (folgen && aktiv == ix) || zeige_fenster {
                        Some(true)
                    } else {
                        None
                    };
                    CollapsingHeader::new(
                        bold(format!("{titel}  ·  {hoehe}"), 13.).color(if ix == aktiv {
                            AQUA
                        } else {
                            WHITE
                        }),
                    )
                    .id_salt(("Geschoss", &self.book.meta.uid, ix))
                    .default_open(aktiv == ix)
                    .open(auf)
                    .show(ui, |ui| {
                        if ix != aktiv && ui.small_button("Geschoss zeigen").clicked() {
                            wahl = Some((ix, None));
                        }
                        if !raeume.is_empty() {
                            CollapsingHeader::new(format!("Räume  ·  {}", raeume.len()))
                                .id_salt(("Räume", ix))
                                .open((!filter.is_empty()).then_some(true))
                                .show(ui, |ui| {
                                    for (_, key, info) in raeume {
                                        let label = info.label();
                                        if ui
                                            .add(Button::new(&label).frame(false).truncate())
                                            .on_hover_text(format!(
                                                "{label} · In der Analyse öffnen"
                                            ))
                                            .clicked()
                                        {
                                            raum = Some((ix, key.to_owned()));
                                        }
                                    }
                                });
                        }
                        for (t, liste) in gruppen {
                            let gewaehlt = liste
                                .iter()
                                .any(|i| Some(i.id) == self.sel || self.group.direkt(i.id));
                            CollapsingHeader::new(format!("{t}  ·  {}", liste.len()))
                                .id_salt((ix, t))
                                .default_open(gewaehlt || (ix == aktiv && t == "Fenster"))
                                .open(if !filter.is_empty() || (folgen && gewaehlt) || (zeige_fenster && t == "Fenster") {
                                    Some(true)
                                } else {
                                    None
                                })
                                .show(ui, |ui| {
                                    for i in liste {
                                        let an = Some(i.id) == self.sel || self.group.direkt(i.id);
                                        let titel = if i.kind.is_opening() {
                                            format!("{}   ·   W{}", code(i), i.host)
                                        } else {
                                            code(i)
                                        };
                                        let titel = match kandidaten.get(&i.id) {
                                            Some(zusatz) => format!("{titel} · {zusatz}"),
                                            None => titel,
                                        };
                                        let r = ui.selectable_label(an, titel);
                                        if (an && folgen) || (zeige_fenster && kandidaten.keys().next() == Some(&i.id)) {
                                            r.scroll_to_me(Some(Align::Center));
                                        }
                                        if r.clicked() {
                                            wahl = Some((ix, Some(i.id)));
                                        }
                                    }
                                });
                        }
                    });
                }
            });
        if let Some((ix, id)) = raum {
            if self.objekt_zeigen(ix, None, true) {
                self.open_analysis();
                if !self.analysis.raum_waehlen(&id) {
                    if !self.analysis.pending() {
                        self.analysis = Default::default();
                    }
                    self.note(
                        "Raum nicht im aktuellen Zonenmodell. Zuordnung im Raumbuch prüfen.",
                        true,
                    );
                }
            }
        } else if let Some((g, id)) = wahl {
            if let Some(id) = id {
                self.tabellenwahl(
                    g,
                    id,
                    ui.input(|s| s.modifiers.command || s.modifiers.shift),
                );
            } else {
                self.objekt_zeigen(g, None, true);
            }
        }
    }

    pub(crate) fn cae_leiste(&mut self, ui: &mut Ui) {
        let c = ui.ctx().clone();
        if self.book.house.is_some()
            && ui.available_width() > 620.
            && ui.button("Drei Ansichten").clicked()
        {
            self.drei_ansichten();
        }
        let baum = self.cad_breite(&c) >= BREIT;
        if ui.available_width() > 495.
            && self.book.house.is_some()
            && (!self.perspective || c.screen_rect().width() - self.menu_mode(&c).width() >= 1200.)
            && c.screen_rect().width() >= 1060.
            && ui.selectable_label(baum, "Baum").clicked()
        {
            self.rahmen.cae.baum = Some(!baum);
        }
        let sichtbar = self.daten_sichtbar(&c);
        if ui
            .selectable_label(sichtbar, "Tabelle")
            .on_hover_text("Modellwerte vergleichen · Strg+Alt+T")
            .clicked()
        {
            self.rahmen.cae.daten = Some(!sichtbar);
        }
        if ui.available_width() > 445. {
            ui.toggle_value(&mut self.rahmen.cae.detail, "Detail")
                .on_hover_text("Ansicht der gewählten Öffnung neben dem Modell");
        }
        ui.menu_button("Fachansichten", |ui| {
            ui.checkbox(&mut self.rahmen.cae.detail, "Öffnungsdetail");
            if ui
                .checkbox(&mut self.rahmen.cae.separat, "Tabelle im Zweitfenster")
                .changed()
            {
                self.rahmen.cae.daten = Some(true);
            }
            if ui.button("Tragrollen bearbeiten").clicked() {
                self.rahmen.cae.rollen = true;
                self.rahmen.cae.daten = Some(true);
                ui.close_menu();
            }
            ui.separator();
            for (titel, ziel) in [
                ("Detail bearbeiten", Action::Detail),
                ("Tragwerk", Action::Tragwerk),
                ("Stabdiagramme", Action::Stabmodell),
                ("Thermische Zonen", Action::ThermischeZonen),
                ("Wärmebrücken", Action::Waermebruecken),
                ("Bauphysik", Action::Bauphysik),
                ("Analyse und Varianten", Action::Analysis),
                ("Raumbuch", Action::Rooms),
                ("Offene Punkte", Action::Offenliste),
            ] {
                if ui.button(titel).clicked() {
                    ui.close_menu();
                    self.gehe_zu(&c, ziel);
                }
            }
        });
    }

    pub(crate) fn auswertung(&mut self, c: &Context) {
        if self.proposal.is_some()
            || crate::bereich::offen(c)
            || self.ng.agenda
            || self.furnishing.open
        {
            return;
        }
        if self.daten_sichtbar(c) {
            if self.rahmen.cae.separat {
                c.show_viewport_immediate(
                    ViewportId::from_hash_of("PLAN-Modellwerte"),
                    crate::rahmen::monitor::Fenster::Tabelle.starten(
                        c,
                        format!("{} · Modellwerte", self.title),
                        [1080., 560.],
                    ),
                    |ctx, klasse| {
                        if klasse == ViewportClass::Embedded {
                            self.rahmen.cae.separat = false;
                            return;
                        }
                        crate::fensterprobe::cae::eingabe(ctx, klasse);
                        if crate::rahmen::monitor::Fenster::Tabelle.andocken(ctx, klasse) {
                            self.rahmen.cae.separat = false;
                        }
                        CentralPanel::default()
                            .frame(Frame::new().fill(WHITE).inner_margin(8))
                            .show(ctx, |ui| self.datentafel(ui));
                    },
                );
            } else {
                let max = (c.available_rect().height() * 0.48).max(110.);
                (if self.rahmen.cae.dock.tabelle_oben {
                    TopBottomPanel::top("Modellwerte")
                } else {
                    TopBottomPanel::bottom("Modellwerte")
                })
                .resizable(true)
                .default_height((c.screen_rect().height() * 0.22).clamp(110., 325.))
                .height_range(108. ..=max)
                .frame(
                    Frame::new()
                        .fill(WHITE)
                        .inner_margin(5)
                        .stroke(Stroke::new(1.0f32, EDGE)),
                )
                .show(c, |ui| self.datentafel(ui));
            }
        }
        if self.rahmen.cae.detail {
            if self.rahmen.cae.detail_frei {
                c.show_viewport_immediate(
                    ViewportId::from_hash_of("PLAN-Detail"),
                    crate::rahmen::monitor::Fenster::Detail.starten(
                        c,
                        format!("{} · Öffnungsdetail", self.title),
                        [650., 760.],
                    ),
                    |ctx, klasse| {
                        if crate::rahmen::monitor::Fenster::Detail.andocken(ctx, klasse) {
                            self.rahmen.cae.detail_frei = false;
                            return;
                        }
                        CentralPanel::default()
                            .frame(Frame::new().fill(WHITE).inner_margin(10))
                            .show(ctx, |ui| self.oeffnungsdetail(ui, false));
                    },
                );
            } else if c.available_rect().width() > 760. {
                let max = c.available_rect().width() * 0.48;
                (if self.rahmen.cae.dock.detail_links {
                    SidePanel::left("Öffnungsdetail")
                } else {
                    SidePanel::right("Öffnungsdetail")
                })
                .resizable(true)
                .default_width(max * 0.8)
                .width_range(235. ..=max)
                .frame(
                    Frame::new()
                        .fill(WHITE)
                        .inner_margin(8)
                        .stroke(Stroke::new(1.0f32, EDGE)),
                )
                .show(c, |ui| self.oeffnungsdetail(ui, true));
            } else {
                let mut offen = true;
                Window::new("Öffnungsdetail")
                    .open(&mut offen)
                    .default_size([
                        c.screen_rect().width().min(1050.) * 0.55,
                        (c.screen_rect().height() - 224.).clamp(252., 630.),
                    ])
                    .min_size([220., 170.])
                    .show(c, |ui| self.oeffnungsdetail(ui, false));
                self.rahmen.cae.detail &= offen;
            }
        }
    }
    fn oeffnungsdetail(&mut self, ui: &mut Ui, angedockt: bool) {
        ui.horizontal_wrapped(|ui| {
            if self
                .sel
                .and_then(|id| find(&self.doc, id))
                .is_some_and(|i| i.kind.is_opening())
            {
                ui.selectable_value(&mut self.rahmen.cae.innenansicht, false, "Schnitt");
                ui.selectable_value(&mut self.rahmen.cae.innenansicht, true, "Innenansicht");
            } else {
                ui.label(bold("Wanddetail", 13.));
            }
            if !ui.ctx().embed_viewports()
                && ui
                    .small_button(if self.rahmen.cae.detail_frei {
                        "Andocken"
                    } else {
                        "Zweitfenster"
                    })
                    .clicked()
            {
                self.rahmen.cae.detail_frei ^= true;
            }
            if angedockt && ui.small_button("×").clicked() {
                self.rahmen.cae.detail = false;
            }
        });
        ui.separator();
        let Some(i) = self
            .sel
            .and_then(|id| find(&self.doc, id))
            .filter(|i| i.kind.is_opening() || i.kind == Kind::Wall)
        else {
            ui.label(txt(
                "Im Modell oder in der Tabelle eine Wand, ein Fenster oder eine Tür wählen.",
            ));
            return;
        };
        if i.kind == Kind::Wall || (i.kind == Kind::Window && !self.rahmen.cae.innenansicht) {
            let id = i.id;
            let info = if i.kind == Kind::Wall {
                format!(
                    "W{} · {} m · Dicke {} m",
                    id,
                    zahl(i.a.dist(i.b)),
                    zahl(i.thick)
                )
            } else {
                format!(
                    "F{} · W{} · {} × {} m",
                    id,
                    i.host,
                    zahl(i.a.dist(i.b)),
                    zahl(i.height)
                )
            };
            ui.label(bold(info, 13.).color(TEAL));
            let bearbeiten = ScrollArea::vertical()
                .id_salt(("Schnitt", id))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    super::anschluss::detail(
                        ui,
                        &self.doc,
                        &self.book,
                        i,
                        &mut self.rahmen.cae.schnitt,
                    )
                })
                .inner;
            if let Some(cut) = bearbeiten {
                self.open_detail(id);
                if self.ng.open && self.ng.id == id {
                    self.ng.view(cut);
                }
            }
            return;
        }
        let (Some(w), Some(a)) = (find(&self.doc, i.host), self.book.oeffnungen.zu(i.id)) else {
            ui.label(txt("Für die Ansicht fehlen Wand oder Bauart."));
            return;
        };
        ui.label(
            bold(
                format!(
                    "{}  ·  W{}   {} × {} m",
                    code(i),
                    w.id,
                    zahl(i.a.dist(i.b)),
                    zahl(i.height)
                ),
                13.,
            )
            .color(TEAL),
        );
        if !self.rahmen.cae.innenansicht {
            ScrollArea::vertical()
                .id_salt("Schnitt")
                .auto_shrink([false, false])
                .show(ui, |ui| super::anschluss::schnitt(ui, &self.book, i, w, a));
            return;
        }
        let (r, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        if r.height() > 90. {
            crate::oeffnung::ansicht::ansicht(&ui.painter_at(r), r, i, w, a);
        }
    }
    fn datentafel(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(4., 2.);
        if self.rahmen.cae.rollen {
            ui.horizontal(|ui| {
                if ui.button("← Modellwerte").clicked() {
                    self.rahmen.cae.rollen = false;
                }
                ui.label(bold("Tragrollen · Planmodell", 13.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("×").clicked() {
                        self.rahmen.cae.daten = Some(false);
                    }
                });
            });
            let tat = ScrollArea::vertical()
                .id_salt("Tragrollen")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let wand = self
                        .sel
                        .and_then(|id| find(&self.doc, id))
                        .filter(|i| i.kind == Kind::Wall)
                        .map(|i| crate::tragangaben::wand(&self.book, i.id));
                    let stand = self.modellrevision();
                    self.rahmen.cae.tragliste.fokus(wand, &self.book, stand);
                    self.rahmen.cae.tragliste.zeigen(ui, &self.doc, &self.book)
                })
                .inner;
            match tat {
                Some(crate::tragangaben::Wunsch::Zeigen(key)) => {
                    if let Err(e) = self.tragangabe_zeigen(&key) {
                        self.note(e, true);
                    }
                }
                Some(crate::tragangaben::Wunsch::Uebernehmen(a)) => match a.ausfuehren(self) {
                    Ok(t) => {
                        self.rahmen.cae.tragliste.uebernommen();
                        self.note(format!("{t}. Strg+Z nimmt es zurück."), false);
                    }
                    Err(e) => self.note(e, true),
                },
                None => {}
            }
            return;
        }
        let schmal = ui.available_width() <= 920.;
        let revision = self.modellrevision();
        let aktuell = self
            .sel
            .and_then(|id| find(&self.doc, id))
            .filter(|i| i.kind == Kind::Wall || i.kind.is_opening());
        ui.horizontal(|ui| {
            if ui.available_width() > 625. {
                ui.label(bold("Modellwerte", 13.));
            }
            ComboBox::from_id_salt("Art")
                .width(85.)
                .selected_text(self.rahmen.cae.art.map_or("Alle", name))
                .show_ui(ui, |ui| {
                    for (k, t) in [
                        (None, "Alle"),
                        (Some(Kind::Window), "Fenster"),
                        (Some(Kind::Door), "Türen"),
                        (Some(Kind::Wall), "Wände"),
                    ] {
                        ui.selectable_value(&mut self.rahmen.cae.art, k, t);
                    }
                });
            if ui
                .add_enabled(aktuell.is_some(), Button::new("Stand merken"))
                .on_hover_text("Maße der Auswahl für den Vergleich im aktuellen Projekt merken")
                .clicked()
            {
                if let Some(i) = aktuell {
                    self.rahmen.cae.merken(&self.book, i, revision);
                    self.rahmen.cae.preis_merken(&self.doc, &self.book, i.id);
                }
            }
            if schmal
                && self.rahmen.cae.vergleich.is_some()
                && ui
                    .small_button(if self.rahmen.cae.nur_liste {
                        "Vergleich"
                    } else {
                        "Liste"
                    })
                    .clicked()
            {
                self.rahmen.cae.nur_liste ^= true;
            }
            if self.rahmen.cae.vergleich.is_some() && ui.small_button("Lösen").clicked() {
                self.rahmen.cae.vergleich = None;
            }
            if ui.available_width() > 295. && ui.button("Tragrollen").clicked() {
                self.rahmen.cae.rollen = true;
            }
            if ui.available_width() > 300. {
                ui.label(txt("Strg oder Umschalt + Klick · Mehrfachauswahl"));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .small_button("×")
                    .on_hover_text("Tabelle schließen")
                    .clicked()
                {
                    self.rahmen.cae.daten = Some(false);
                }
                if ui.available_width() > 100.
                    && ui
                        .small_button(if self.rahmen.cae.separat {
                            "Andocken"
                        } else {
                            "Zweitfenster"
                        })
                        .on_hover_text(
                            "Im Zweitfenster mit ↑ und ↓ wählen, mit Strg+Enter andocken",
                        )
                        .clicked()
                {
                    self.rahmen.cae.separat ^= true;
                }
            });
        });
        // Die erkannten Räume ändern sich nur mit dem Modell. Bei einer
        // durchlaufenden Wand sind alle angrenzenden Räume aufgeführt.
        if self.rahmen.cae.raumstand != Some(revision) {
            let liste = &mut self.rahmen.cae.wandraeume;
            liste.clear();
            for ix in 0..self.book.house.as_ref().map_or(1, |h| h.levels.len()) {
                let doc = self
                    .book
                    .house
                    .as_ref()
                    .map_or(&self.doc, |h| h.doc(&self.doc, ix));
                let raeume = crate::raeume::im_projekt(doc, &self.book, ix);
                let mut oeffnungen = std::collections::HashMap::<u32, Vec<&Item>>::new();
                for i in doc.items.iter().filter(|i| i.kind.is_opening()) {
                    oeffnungen.entry(i.host).or_default().push(i);
                }
                for (raum, stempel) in raeume
                    .iter()
                    .zip(crate::raumdaten::stamps(&self.book, ix, &raeume))
                {
                    let mut eintragen = |id| {
                        let text = liste.entry(id).or_default();
                        if !text.is_empty() {
                            text.push_str(" · ");
                        }
                        text.push_str(&stempel.info.label());
                    };
                    for &id in &raum.waende {
                        eintragen(id);
                        if let Some(liste) = oeffnungen.get(&id) {
                            for i in liste.iter().filter(|i| grenzt_an(i, &raum.achsen)) {
                                eintragen(i.id);
                            }
                        }
                    }
                }
            }
            self.rahmen.cae.raumstand = Some(revision);
        }
        if let Some(v) = &self.rahmen.cae.vergleich {
            if v.preis.is_some()
                && self.sel == Some(v.objekt.id)
                && v.revision != revision
                && self
                    .rahmen
                    .cae
                    .preis
                    .as_ref()
                    .is_none_or(|(rev, _)| *rev != revision)
            {
                self.rahmen.cae.preis = super::preisbasis::lesen(
                    &self.doc,
                    &self.book,
                    &[v.objekt.id].into_iter().collect(),
                )
                .map(|b| (revision, b));
            }
        }
        let mut zeilen = Vec::new();
        let mut ziel = None;
        for g in 0..self.book.house.as_ref().map_or(1, |h| h.levels.len()) {
            let doc = self
                .book
                .house
                .as_ref()
                .map_or(&self.doc, |h| h.doc(&self.doc, g));
            for i in &doc.items {
                if (i.kind == Kind::Wall || i.kind.is_opening())
                    && self.rahmen.cae.art.is_none_or(|k| k == i.kind)
                {
                    if Some(i.id) == self.sel {
                        ziel = Some(zeilen.len());
                    }
                    zeilen.push((g, i));
                }
            }
        }
        let mut entwurf = false;
        if ziel.is_none() && self.group_active() {
            if let Some(ziele) = self.group.vorschau_ziele(revision) {
                entwurf = true;
                // Die Vorschau bleibt zusammen, auch wenn sie in der normalen
                // Geschossreihenfolge zwischen den Bezugswänden verteilt ist.
                zeilen.sort_by_key(|(_, i)| {
                    if ziele.contains(&i.id) {
                        0
                    } else if self.group.direkt(i.id) {
                        1
                    } else if i.kind.is_opening() && self.group.direkt(i.host) {
                        2
                    } else {
                        3
                    }
                });
            }
            ziel = zeilen.iter().position(|(_, i)| self.group.direkt(i.id));
        }
        let fokus = ziel.map(|j| zeilen[j].1.id);
        let sprung =
            self.rahmen.cae.letzte_zeile != fokus || self.rahmen.cae.gruppenentwurf != entwurf;
        self.rahmen.cae.gruppenentwurf = entwurf;
        self.rahmen.cae.letzte_zeile = fokus;
        let mut wahl = None;
        if self.rahmen.cae.separat && !ui.ctx().wants_keyboard_input() {
            let schritt = ui.input_mut(|i| {
                if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    1
                } else if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    -1
                } else {
                    0
                }
            });
            if schritt != 0 {
                let j = ziel.map_or(0, |j| j.saturating_add_signed(schritt));
                if let Some((g, i)) = zeilen.get(j) {
                    wahl = Some((*g, i.id));
                }
            }
        }
        let mut mehrfach = false;
        let mut tabelle = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            if zeilen.is_empty() {
                ui.label(txt("Keine passenden Wände oder Öffnungen."));
                return;
            }
            ScrollArea::horizontal()
                .id_salt("Spalten")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let kopf=spalten(ui.available_width()-ui.spacing().scroll.bar_width-5.);
                    zeile(ui, &kopf, false, true).on_hover_text(
                        "¹ Rohbreite × Höhe. L ist die Wandachslänge. Räume beziehen sich auf die Öffnung oder auf die ganze Wand.",
                    );
                    let mut scroll = ScrollArea::vertical()
                        .id_salt("Bauteile").auto_shrink([false, false]);
                    if let Some(ix) = ziel.filter(|_| sprung) {
                        let y=zeilensprung(ix,zeilen.len(),ui.available_height(),24.);
                        scroll = scroll.vertical_scroll_offset(y.max(0.));
                    }
                    scroll.show_rows(ui, 24., zeilen.len(), |ui, bereich| {
                        for j in bereich {
                            let (g, original) = zeilen[j];
                            let v=self.group.vorschau(original.id,revision);
                            let (i,buch)=v.unwrap_or((original,&self.book));
                            let direkt=self.group.direkt(i.id);
                            let l = i.a.dist(i.b);
                            let o = i.kind.is_opening();
                            let typ=buch.types.label(i.id).map(|s|s.to_string())
                                .or_else(||buch.oeffnungen.zu(i.id).map(|a|a.vorlage.clone())).unwrap_or_else(||"–".into());
                            let alt=self.rahmen.cae.vergleich.as_ref().filter(|v|v.objekt.kind==i.kind);
                            let delta=alt.map(|v|zahl(l-v.objekt.a.dist(v.objekt.b))).unwrap_or_else(||"–".into());
                            let werte = [
                                code(i), self.book.level_name(g), name(i.kind).into(), zahl(l), zahl(i.height),
                                if o { "–".into() } else { zahl(i.thick) },
                                if o { zahl(i.sill) } else { "–".into() },
                                if o { format!("W{}", i.host) } else { "–".into() },
                                if o { zahl(l * i.height) } else { "–".into() },
                                self.rahmen.cae.wandraeume.get(&i.id).cloned().unwrap_or_else(||"–".into()),
                                if o{"Rohbauöffnung".into()}else{"Wandachse".into()},typ,delta,
                                match alt{
                                    _ if v.is_some()=>"Vorschau",
                                    _ if direkt=>"Gewählt",
                                    _ if o && self.group.direkt(i.host)=>"Folgt Wand",
                                    Some(v) if v.objekt.id!=i.id=>"Anderes Objekt",
                                    Some(v) if v.revision!=revision=>"Neuer Modellstand",
                                    Some(_)=>"Gemerkt",
                                    None if o && self.book.oeffnungen.zu(i.id).is_none()=>"Bauart offen",
                                    None=>"Planmodell"
                                }.into(),
                            ];
                            let zellen: [_; 14] = std::array::from_fn(|n| (werte[n].as_str(), kopf[n].1));
                            let a = zeile(ui, &zellen, direkt || Some(i.id) == self.sel, false);
                            if a.on_hover_ui(|ui| {
                                ui.label(&werte[2]);ui.label(&werte[9]);ui.label(&werte[11]);
                                ui.label(txt(self.book.identity.key(&format!("item/{}", i.id))));
                            }).clicked() {
                                mehrfach=ui.input(|s|s.modifiers.command||s.modifiers.shift);
                                wahl = Some((g, i.id));
                            }
                        }
                    });
                });
        };
        if let Some(stand) = self
            .rahmen
            .cae
            .vergleich
            .as_ref()
            .filter(|_| !schmal || !self.rahmen.cae.nur_liste)
        {
            let alt = &stand.objekt;
            let g = &stand.geschoss;
            let vergleich = |ui: &mut Ui| {
                ui.label(bold(
                    format!("Vergleich · {g} · {} gemerkt", code(alt)),
                    13.,
                ))
                .on_hover_text(format!(
                    "{} · {}",
                    stand.key,
                    if revision == stand.revision {
                        "aktueller Modellstand"
                    } else {
                        "früherer Modellstand"
                    }
                ));
                if let Some(neu) = aktuell.filter(|i| i.kind == alt.kind) {
                    Grid::new("Vergleich")
                        .min_col_width(42.)
                        .spacing(vec2(12., 3.))
                        .show(ui, |ui| {
                            for s in ["Maß", "Gemerkt", &code(neu), "Änderung"] {
                                ui.label(txt(s));
                            }
                            ui.end_row();
                            let a = alt.a.dist(alt.b);
                            let b = neu.a.dist(neu.b);
                            let mut mass = |titel: &str, x: f64, y: f64| {
                                ui.label(txt(titel));
                                ui.label(zahl(x));
                                ui.label(zahl(y));
                                ui.label(bold(zahl(y - x), 12.).color(TEAL));
                                ui.end_row();
                            };
                            mass(
                                if alt.kind.is_opening() {
                                    "Breite [m]"
                                } else {
                                    "Länge [m]"
                                },
                                a,
                                b,
                            );
                            mass("Höhe [m]", alt.height, neu.height);
                            if alt.kind.is_opening() {
                                mass("Brüstung [m]", alt.sill, neu.sill);
                                mass("Öffnung [m²]", a * alt.height, b * neu.height);
                            } else {
                                mass("Dicke [m]", alt.thick, neu.thick);
                            }
                        });
                    if alt.id == neu.id && revision != stand.revision {
                        if let Some((a, (_, b))) = stand
                            .preis
                            .as_deref()
                            .zip(self.rahmen.cae.preis.as_ref())
                            .filter(|(_, (r, _))| *r == revision)
                        {
                            super::preisbasis::zeigen(ui, a, b);
                        } else {
                            ui.label(txt("Frühere Preisbasis fehlt. Keine Kostendifferenz."));
                        }
                    }
                } else {
                    ui.label(txt(format!("{} zum Vergleich auswählen.", name(alt.kind))));
                }
            };
            if !schmal {
                (if self.rahmen.cae.dock.vergleich_links {
                    SidePanel::left("Vergleich")
                } else {
                    SidePanel::right("Vergleich")
                })
                .resizable(true)
                .default_width(345.)
                .width_range(305. ..=500.)
                .show_inside(ui, |ui| {
                    ScrollArea::both().show(ui, vergleich);
                });
                tabelle(ui);
            } else {
                ScrollArea::both().show(ui, vergleich);
            }
        } else {
            tabelle(ui);
        }
        if let Some((g, id)) = wahl {
            self.tabellenwahl(g, id, mehrfach);
        }
    }
}

#[test]
fn wohnhaus_raumbezug_und_neustart() {
    let c = Context::default();
    // Die Oberfläche und ihre Schriften müssen demselben egui-Kontext gehören.
    let mut p = Box::new(Plan::new(&c));
    let haus = &crate::referenzwohnhaus::GEBAEUDE;
    p.show_reference(haus, crate::referenzgebaeude::bauen(haus).unwrap());
    p.perspective = false;
    p.entry.open = false;
    assert!(p.objekt_zeigen(p.book.level(13), Some(13), true));
    let eg = p.book.index();
    let pfad = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("Arbeitsplatz-Test-{}", crate::ausgabe::uid()));
    p.workspace.restore(pfad.clone());
    p.rahmen.cae.daten = Some(true);
    let bild = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1880., 315.))),
        ..Default::default()
    };
    for _ in 0..3 {
        let _ = c.run(bild.clone(), |c| {
            CentralPanel::default().show(c, |ui| p.datentafel(ui));
        });
    }
    let bezug = &p.rahmen.cae.wandraeume;
    assert_eq!(bezug[&13], "R 04");
    assert_eq!(bezug[&3], "R 04 · R 05");
    assert!(p
        .doc
        .items
        .iter()
        .any(|i| i.kind == Kind::Door && bezug.get(&i.id).is_some_and(|s| s.contains(" · "))));
    for w in [1420., 1510., 1780., 2010.] {
        assert!(spalten(w).iter().map(|(_, b)| *b).sum::<f32>() <= w + 0.01);
    }
    assert_eq!(zeilensprung(17, 18, 191., 24.), 240.);
    let vorher = p.doc.clone();
    let revision = p.modellrevision();
    p.rahmen
        .cae
        .merken(&p.book, p.edit.as_ref().unwrap(), revision);
    p.drei_ansichten();
    p.rahmen.cae.detail = true;
    p.section.panes.gespiegelt = true;
    p.section.panes.teile_setzen([0.63, 0.42, 0.58]);
    p.anordnung_merke(&c);
    assert!(p.workspace.anordnung_sichern().unwrap());
    p.section.panes.maximieren(true);
    p.rahmen.cae.detail_frei = true;
    p.rahmen.cae.dock.vergleich_links = true;
    p.center = Pt::new(4.2, 5.1);
    p.scale = 92.;
    p.fit = false;
    p.view.zoom = 1.6;
    p.zuletzt_merken(&c);
    p.workspace.zuletzt_sichern().unwrap();
    let c = Context::default();
    p.workspace = crate::arbeitsplatz::Workspace::new(&c);
    p.rahmen.cae = Default::default();
    p.single_plan();
    p.select(None);
    p.center = Pt::default();
    p.view.zoom = 1.;
    p.workspace.restore(pfad);
    assert!(p.workspace.zuletzt.is_some());
    p.zuletzt_laden(&c);
    assert_eq!((p.book.index(), p.sel), (eg, Some(13)));
    assert_eq!(p.center, Pt::new(4.2, 5.1));
    assert_eq!(p.scale, 92.);
    assert_eq!(p.view.zoom, 1.6);
    assert_eq!(p.section.panes.anordnung(), ([0.63, 0.42, 0.58], true));
    assert!(
        p.section.panes.gespiegelt && p.rahmen.cae.detail_frei && p.rahmen.cae.dock.vergleich_links
    );
    assert_eq!(p.rahmen.cae.vergleich.as_ref().unwrap().objekt.id, 13);
    p.anordnen(&c, false);
    assert!(p.rahmen.cae.detail && !p.rahmen.cae.detail_frei && !p.rahmen.cae.dock.vergleich_links);
    assert_eq!(p.doc, vorher);
    p.book.meta.uid.push_str("-anderes-projekt");
    p.select(None);
    p.rahmen.cae = Default::default();
    p.zuletzt_laden(&c);
    assert!(p.sel.is_none() && !p.rahmen.cae.vergleich_aktiv());
}
