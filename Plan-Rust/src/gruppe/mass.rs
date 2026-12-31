//! Gemeinsame Eigenschaften der expliziten Auswahl. Mitgeführte Öffnungen
//! erscheinen in der Vorschau, erhalten aber keinen eigenen Änderungsauftrag.
use super::*;
use crate::{detail::Book, rahmen::preisbasis};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Feld {
    #[default]
    Breite,
    Hoehe,
    Brust,
    Typ,
}
impl Feld {
    fn titel(self, art: Kind) -> &'static str {
        match self {
            Self::Breite if art == Kind::Wall => "Dicke",
            Self::Breite => "Breite",
            Self::Hoehe => "Höhe",
            Self::Brust if art == Kind::Door => "Schwelle",
            Self::Brust => "Brüstung",
            Self::Typ => "Typ",
        }
    }
    fn wert(self, i: &Item) -> f64 {
        match self {
            Self::Breite if i.kind == Kind::Wall => i.thick,
            Self::Breite => i.a.dist(i.b),
            Self::Hoehe => i.height,
            Self::Brust => i.sill,
            Self::Typ => 0.,
        }
    }
    fn lokal(self, book: &Book, id: u32) -> bool {
        let maske = match self {
            Self::Breite => 1,
            Self::Hoehe => 2,
            Self::Brust => 4,
            Self::Typ => 7,
        };
        book.types.lokale_masse(id) & maske != 0
    }
    fn lesen(self, s: &str, art: Kind) -> Result<f64, String> {
        let s = s.trim().to_lowercase();
        let (zahl, faktor) = ["mm", "cm", "m"]
            .into_iter()
            .zip([0.001, 0.01, 1.])
            .find_map(|(e, f)| s.strip_suffix(e).map(|v| (v, f)))
            .unwrap_or((&s, 1.));
        let min = if self == Self::Brust { 0. } else { 0.001 };
        let max = if art == Kind::Wall && self == Self::Breite {
            20.
        } else {
            1000.
        };
        crate::inspektor::eingabewert(zahl, &(0. ..=1e6))
            .map(|v| v * faktor)
            .filter(|v| (min..=max).contains(v))
            .ok_or_else(|| {
                format!(
                    "{} von {} bis {max} m eingeben. Auch cm und mm sind möglich.",
                    self.titel(art),
                    min.to_string().replace('.', ",")
                )
            })
    }
}
#[derive(Default)]
pub(super) struct Editor {
    art: Option<Kind>,
    feld: Feld,
    eingabe: String,
    typ: Option<u32>,
    ausnahmen: Ids,
    lokal: bool,
    bestaetigt: bool,
    vorschau: Option<Box<Vorschau>>,
    fehler: Option<String>,
}
struct Vorschau {
    revision: [u64; 2],
    gewaehlt: Ids,
    geaendert: Vec<(Item, Item)>,
    betroffen: Ids,
    vorher: Option<preisbasis::Basis>,
    danach: Option<preisbasis::Basis>,
    stand: Zeichenstand,
}
fn code(i: &Item) -> String {
    format!(
        "{}{}",
        match i.kind {
            Kind::Window => "F",
            Kind::Door => "T",
            Kind::Wall => "W",
            _ => "#",
        },
        i.id
    )
}
fn mass(v: f64) -> String {
    format!("{v:.3} m").replace('.', ",")
}
fn text(b: &Book, f: Feld, i: &Item) -> String {
    if f == Feld::Typ {
        b.types.label(i.id).unwrap_or_else(|| "Ohne Typ".into())
    } else {
        mass(f.wert(i))
    }
}
impl Editor {
    pub(super) fn offen(&self) -> bool {
        self.art.is_some()
    }
    fn zurueck(&mut self) {
        self.vorschau = None;
        self.fehler = None;
        self.bestaetigt = false;
    }
    fn ziel(&self, p: &Plan) -> Ids {
        p.doc
            .items
            .iter()
            .filter(|i| {
                Some(i.kind) == self.art
                    && p.group.picked.contains(&i.id)
                    && !self.ausnahmen.contains(&i.id)
                    && (self.lokal || !self.feld.lokal(&p.book, i.id))
            })
            .map(|i| i.id)
            .collect()
    }
    fn pruefen(&self, p: &Plan) -> Result<Box<Vorschau>, String> {
        if p.job.is_some()
            || p.proposal.is_some()
            || p.group.step.is_some()
            || p.bau.inputs.is_some()
            || p.drag.is_some()
        {
            return Err("Zuerst die laufende Bearbeitung abschließen.".into());
        }
        let art = self.art.ok_or("Bauteilart wählen.")?;
        let ids = self.ziel(p);
        if ids.is_empty() {
            return Err("Alle passenden Bauteile sind ausgenommen.".into());
        }
        let (doc, book) = if self.feld == Feld::Typ {
            p.gruppentyp(
                art,
                &ids,
                self.typ.ok_or("Einen vorhandenen Projekttyp wählen.")?,
            )?
        } else {
            let wert = self.feld.lesen(&self.eingabe, art)?;
            let mut ops = Vec::new();
            for id in &ids {
                let mut i = find(&p.doc, *id).ok_or("Bauteil fehlt.")?.clone();
                if (self.feld.wert(&i) - wert).abs() < EPS {
                    continue;
                }
                match self.feld {
                    Feld::Breite if art == Kind::Wall => i.thick = wert,
                    Feld::Breite => {
                        let w = find(&p.doc, i.host).ok_or("Bezugswand fehlt.")?;
                        let mitte = i.opening_center(w);
                        i.set_opening_span(w, mitte, wert);
                    }
                    Feld::Hoehe => i.height = wert,
                    Feld::Brust => i.sill = wert,
                    Feld::Typ => unreachable!(),
                }
                if i.kind.is_opening() {
                    let wand = find(&p.doc, i.host).ok_or("Bezugswand fehlt.")?;
                    crate::kern::interval(wand, &i).map_err(|e| format!("{} · {e}", code(&i)))?;
                } else {
                    for o in p
                        .doc
                        .items
                        .iter()
                        .filter(|o| o.kind.is_opening() && o.host == i.id)
                    {
                        crate::kern::interval(&i, o)
                            .map_err(|e| format!("{} · {} · {e}", code(&i), code(o)))?;
                    }
                }
                ops.push(Op::Set { item: i });
            }
            if ops.is_empty() {
                return Err("Alle gewählten Werte stimmen bereits überein.".into());
            }
            let d = p.checked_plan(crate::anschluss::apply(&p.doc, &ops, p.linked)?)?;
            let mut b = p.book.clone();
            b.sync(&d);
            (d, b)
        };
        let stand = p.zeichnung_pruefen(doc, book, p.book.index(), None)?;
        let mut betroffen = Ids::new();
        let mut geaendert = Vec::new();
        for alt in &p.doc.items {
            let neu = find(&stand.doc, alt.id).ok_or("Ein Bauteil würde entfallen.")?;
            let ziel = ids.contains(&alt.id);
            let typ = p.book.types.quelle(alt.id) != stand.book.types.quelle(alt.id);
            if alt == neu
                && !typ
                && p.book.types.lokale_masse(alt.id) == stand.book.types.lokale_masse(alt.id)
            {
                continue;
            }
            if !ziel
                && !(alt.kind.is_opening()
                    && ids.contains(&alt.host)
                    && alt.a == neu.a
                    && alt.b == neu.b
                    && alt.sill == neu.sill
                    && alt.height == neu.height)
            {
                return Err(format!(
                    "{} würde durch eine Bindung mitgeändert. Auswahl oder Bindung prüfen.",
                    code(alt)
                ));
            }
            if ziel && self.feld != Feld::Typ {
                for f in [Feld::Breite, Feld::Hoehe, Feld::Brust] {
                    let soll = if f == self.feld {
                        self.feld.lesen(&self.eingabe, art)?
                    } else {
                        f.wert(alt)
                    };
                    if (soll - f.wert(neu)).abs() > EPS {
                        return Err(format!("{} · Bindung ändert {}.", code(alt), f.titel(art)));
                    }
                }
            }
            betroffen.insert(alt.id);
            geaendert.push((alt.clone(), neu.clone()));
        }
        if geaendert.is_empty() {
            return Err("Keine Änderung am Modell.".into());
        }
        crate::typen::vergleich::level(&stand.doc, &stand.book, p.book.index(), &betroffen)?;
        for i in &p.doc.items {
            if i.kind.is_opening() && ids.contains(&i.host) {
                betroffen.insert(i.id);
            }
        }
        let vorher = preisbasis::lesen(&p.doc, &p.book, &betroffen);
        let danach = preisbasis::lesen(&stand.doc, &stand.book, &betroffen);
        Ok(Box::new(Vorschau {
            revision: p.modellrevision(),
            gewaehlt: p.group.picked.clone(),
            geaendert,
            betroffen,
            vorher,
            danach,
            stand,
        }))
    }
    fn anwenden(&mut self, p: &mut Plan) -> Result<(), String> {
        let v = self.vorschau.take().ok_or("Zuerst Vorschau prüfen.")?;
        if v.revision != p.modellrevision()
            || v.gewaehlt != p.group.picked
            || p.group.step.is_some()
            || p.job.is_some()
            || p.proposal.is_some()
            || p.drag.is_some()
            || p.bau.inputs.is_some()
        {
            return Err("Stand oder Auswahl geändert. Vorschau erneut prüfen.".into());
        }
        let id = self
            .ziel(p)
            .into_iter()
            .find(|id| v.geaendert.iter().any(|(i, _)| i.id == *id))
            .ok_or("Kein Ziel mehr ausgewählt.")?;
        let i = find(&p.doc, id).ok_or("Bauteil fehlt.")?;
        p.rahmen.cae.merken(&p.book, i, v.revision);
        p.rahmen.cae.preis_merken(&p.doc, &p.book, i.id);
        let n = v.geaendert.len();
        p.zeichnung_uebernehmen(v.stand);
        p.select(Some(id));
        if p.notice.as_ref().is_none_or(|n| !n.1) {
            p.note(
                format!("{n} Bauteile geändert · Strg+Z nimmt die Gruppe zurück."),
                false,
            );
        }
        Ok(())
    }
}

impl Group {
    pub(crate) fn direkt(&self, id: u32) -> bool {
        self.picked.contains(&id)
    }
    pub(crate) fn vorschau_ziele(&self, revision: [u64; 2]) -> Option<Ids> {
        let v = self.masse.vorschau.as_ref()?;
        (v.revision == revision && v.gewaehlt == self.picked)
            .then(|| v.geaendert.iter().map(|(i, _)| i.id).collect())
    }
    pub(crate) fn vorschau(&self, id: u32, revision: [u64; 2]) -> Option<(&Item, &Book)> {
        let v = self.masse.vorschau.as_ref()?;
        if v.revision != revision || v.gewaehlt != self.picked {
            return None;
        }
        v.geaendert
            .iter()
            .find(|(i, _)| i.id == id)
            .map(|(_, i)| (i, &v.stand.book))
    }
}
impl Plan {
    pub(crate) fn tabellenwahl(&mut self, ix: usize, id: u32, mehrfach: bool) {
        if self.group.step.is_some()
            || self.drag.is_some()
            || self.bau.inputs.is_some()
            || self.anchor.is_some()
            || self.job.is_some()
            || self.proposal.is_some()
            || self.section.panes.placing()
        {
            self.note("Zuerst die laufende Bearbeitung abschließen.", false);
            return;
        }
        if !mehrfach || (self.sel.is_none() && !self.group_active()) {
            self.clear_group();
            self.objekt_zeigen(ix, Some(id), true);
            return;
        }
        if ix != self.book.index() {
            self.note(
                "Gemeinsam bearbeiten ist innerhalb eines Geschosses möglich.",
                false,
            );
            return;
        }
        let mut ids = self.group.picked.clone();
        ids.extend(self.sel);
        toggle(&mut ids, id);
        self.start_group(&ids.into_iter().collect::<Vec<_>>());
        self.workspace.inspector = Some(true);
    }
    pub(super) fn massvorschau(&self, p: &Painter, at: impl Fn(Pt) -> Pos2) {
        let Some(v) = &self.group.masse.vorschau else {
            return;
        };
        if v.revision != self.modellrevision() || v.gewaehlt != self.group.picked {
            return;
        }
        for (_, i) in &v.geaendert {
            let d = normal(unit(i)) * (i.thick * 0.5);
            let ecken = [i.a + d, i.b + d, i.b - d, i.a - d].map(&at);
            p.add(Shape::convex_polygon(
                ecken.to_vec(),
                TEAL.gamma_multiply(0.24),
                Stroke::new(2.0_f32, TEAL),
            ));
        }
    }
    pub(crate) fn gruppenprobe(&mut self, ids: &[u32], eingabe: &str) -> Result<(), String> {
        self.start_group(ids);
        let mut e = Editor {
            art: Some(Kind::Window),
            feld: Feld::Brust,
            eingabe: eingabe.into(),
            ..Default::default()
        };
        if let Some(id) = ids.get(1) {
            e.ausnahmen.insert(*id);
        }
        e.vorschau = Some(e.pruefen(self)?);
        self.group.masse = Box::new(e);
        self.workspace.inspector = Some(true);
        Ok(())
    }
    pub(super) fn gruppenmasse(&mut self, ui: &mut Ui) -> bool {
        let mut e = std::mem::take(&mut self.group.masse);
        let mut ort = None;
        let mut pruefen = false;
        let mut uebernehmen = false;
        let direkt: Vec<_> = self
            .doc
            .items
            .iter()
            .filter(|i| self.group.direkt(i.id))
            .collect();
        let folgt = expanded(&self.doc, &self.group.picked).len() - direkt.len();
        ui.label(txt(format!(
            "{} gewählt · {folgt} folgen ihrer Wand",
            direkt.len()
        )));
        ui.horizontal_wrapped(|ui| {
            for (art, titel) in [
                (Kind::Window, "Fenster"),
                (Kind::Door, "Türen"),
                (Kind::Wall, "Wände"),
            ] {
                let n = direkt.iter().filter(|i| i.kind == art).count();
                if n > 0
                    && ui
                        .selectable_label(e.art == Some(art), format!("{titel} · {n}"))
                        .on_hover_text("Gemeinsame Eigenschaften bearbeiten")
                        .clicked()
                {
                    let neu = (e.art != Some(art)).then_some(art);
                    *e = Editor {
                        art: neu,
                        ..Default::default()
                    };
                }
            }
        });
        let Some(art) = e.art else {
            self.group.masse = e;
            return false;
        };
        let liste: Vec<_> = direkt.into_iter().filter(|i| i.kind == art).collect();
        let mut anders = false;
        ui.separator();
        ui.spacing_mut().item_spacing.y = 4.;
        Grid::new("Gemeinsame Werte").num_columns(2).show(ui, |ui| {
            for f in [Feld::Breite, Feld::Hoehe, Feld::Brust, Feld::Typ] {
                if art == Kind::Wall && f == Feld::Brust {
                    continue;
                }
                let werte: BTreeSet<_> = liste.iter().map(|i| text(&self.book, f, i)).collect();
                if ui.selectable_label(e.feld == f, f.titel(art)).clicked() && f != e.feld {
                    e.feld = f;
                    e.eingabe.clear();
                    e.lokal = false;
                    anders = true;
                }
                let s = if werte.len() == 1 {
                    werte.first().unwrap().clone()
                } else {
                    format!("{} verschiedene", werte.len())
                };
                ui.add(Label::new(txt(s)).truncate())
                    .on_hover_text(werte.into_iter().collect::<Vec<_>>().join("\n"));
                ui.end_row();
            }
        });
        if e.feld == Feld::Typ {
            let typen = self.book.types.eintraege(art);
            if typen.is_empty() {
                ui.label(txt("Noch kein passender Projekttyp angelegt."));
            } else {
                ComboBox::from_id_salt("Gruppentyp")
                    .selected_text(
                        typen
                            .iter()
                            .find(|t| Some(t.id) == e.typ)
                            .map_or("Projekttyp wählen", |t| &t.name),
                    )
                    .show_ui(ui, |ui| {
                        for t in typen {
                            anders |= ui
                                .selectable_value(&mut e.typ, Some(t.id), &t.name)
                                .changed();
                        }
                    });
                ui.label(txt("Der Typ bestimmt alle zugehörigen Maße."));
            }
        } else {
            ui.horizontal(|ui| {
                ui.label(bold(e.feld.titel(art), 13.));
                let a = ui.add(
                    TextEdit::singleline(&mut e.eingabe)
                        .hint_text("m, cm, mm")
                        .desired_width(112.),
                );
                anders |= a.changed();
                pruefen = a.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if !e.eingabe.trim_end().to_lowercase().ends_with('m') {
                    ui.label(txt("m"));
                }
            });
            ui.label(txt(if e.feld == Feld::Breite && art != Kind::Wall {
                "Öffnungsmitte bleibt fest."
            } else {
                "Nur das gewählte Maß ändert sich."
            }));
        }
        if liste.iter().any(|i| e.feld.lokal(&self.book, i.id)) {
            anders |= ui
                .checkbox(&mut e.lokal, "Lokale Typabweichungen ersetzen")
                .changed();
        }
        let ziel = e.ziel(self);
        ui.label(bold(
            format!("{} von {} bearbeiten", ziel.len(), liste.len()),
            13.,
        ));
        ScrollArea::vertical()
            .id_salt("Ausnahmen")
            .max_height(122.)
            .show_rows(ui, 22., liste.len(), |ui, r| {
                for j in r {
                    let i = liste[j];
                    let frei = e.lokal || !e.feld.lokal(&self.book, i.id);
                    ui.horizontal(|ui| {
                        let mut aktiv = ziel.contains(&i.id);
                        if ui
                            .add_enabled(frei, Checkbox::new(&mut aktiv, ""))
                            .on_hover_text("Haken entfernen, um dieses Bauteil zu schützen")
                            .changed()
                        {
                            toggle(&mut e.ausnahmen, i.id);
                            anders = true;
                        }
                        if ui
                            .small_button(code(i))
                            .on_hover_text("Im Grundriss zentrieren")
                            .clicked()
                        {
                            ort = Some((i.a + i.b) * 0.5);
                        }
                        let a = text(&self.book, e.feld, i);
                        let nach = e.vorschau.as_ref().and_then(|v| {
                            v.geaendert
                                .iter()
                                .find(|(alt, _)| alt.id == i.id)
                                .map(|(_, neu)| text(&v.stand.book, e.feld, neu))
                        });
                        let wert = if !frei {
                            format!("{a} · lokal")
                        } else if !aktiv {
                            format!("{a} · bleibt")
                        } else if let Some(b) = nach {
                            format!("{a} → {b}")
                        } else {
                            a
                        };
                        ui.add(Label::new(txt(&wert)).truncate())
                            .on_hover_text(wert);
                    });
                }
            });
        if anders
            || e.vorschau.as_ref().is_some_and(|v| {
                v.gewaehlt != self.group.picked || v.revision != self.modellrevision()
            })
        {
            e.zurueck();
        }
        ui.horizontal_wrapped(|ui| {
            pruefen |= ui.button("Vorschau").clicked();
            if ui.button("Abbrechen").clicked() {
                *e = Editor::default();
                pruefen = false;
            }
        });
        if pruefen {
            e.zurueck();
            match e.pruefen(self) {
                Ok(v) => e.vorschau = Some(v),
                Err(s) => e.fehler = Some(s),
            }
        }
        if let Some(s) = &e.fehler {
            ui.label(txt(s).color(WARNUNG));
            // Die Prüfungen benennen z. B. „W-03“, „Öffnung 13“ oder „F13“.
            // Auch abhängige Objekte außerhalb der Auswahlliste sind erreichbar.
            let mut nummern = Ids::new();
            let mut vorher = "";
            for wort in s.split(|c: char| !c.is_alphanumeric() && c != '-') {
                let zahl = if matches!(
                    vorher,
                    "Wand" | "Öffnung" | "Fenster" | "Tür" | "Bauteil" | "Objekt"
                ) {
                    wort
                } else if wort.starts_with(['W', 'F', 'T']) {
                    wort[1..].trim_start_matches('-')
                } else {
                    ""
                };
                if let Ok(id) = zahl.parse() {
                    nummern.insert(id);
                }
                vorher = wort;
            }
            ui.horizontal_wrapped(|ui| {
                for i in self.doc.items.iter().filter(|i| nummern.contains(&i.id)) {
                    if ui.small_button(format!("{} zeigen", code(i))).clicked() {
                        ort = Some((i.a + i.b) * 0.5);
                    }
                }
            });
        }
        if let Some(v) = &e.vorschau {
            let o = v
                .stand
                .doc
                .items
                .iter()
                .filter(|i| i.kind.is_opening() && v.betroffen.contains(&i.id))
                .count();
            ui.label(
                bold(
                    format!("{} geändert · {o} Öffnungen betroffen", v.geaendert.len()),
                    13.,
                )
                .color(TEAL),
            );
            querschnitt(ui, v);
            let mut betroffene = v
                .stand
                .doc
                .items
                .iter()
                .filter(|i| i.kind.is_opening() && v.betroffen.contains(&i.id))
                .peekable();
            if betroffene.peek().is_some() {
                ui.collapsing("Betroffene Öffnungen", |ui| {
                    for i in betroffene {
                        if ui
                            .small_button(format!(
                                "{} · W{} · {} × {}",
                                code(i),
                                i.host,
                                mass(i.a.dist(i.b)),
                                mass(i.height)
                            ))
                            .clicked()
                        {
                            ort = Some((i.a + i.b) * 0.5);
                        }
                    }
                });
            }
            if !v.stand.summary.is_empty() {
                ui.label(txt(&v.stand.summary));
            }
            if !v.stand.issues.is_empty() {
                ui.label(txt(v.stand.issues.join(" · ")).color(WARNUNG));
            }
            if e.lokal || e.feld == Feld::Typ {
                ui.checkbox(&mut e.bestaetigt, "Typ und örtliche Maße geprüft");
            } else {
                e.bestaetigt = true;
            }
            uebernehmen = ui
                .add_enabled(e.bestaetigt, Button::new("Gruppe übernehmen"))
                .clicked();
            if let Some((a, b)) = v.vorher.as_ref().zip(v.danach.as_ref()) {
                preisbasis::zeigen(ui, a, b);
            }
        }
        if let Some(p) = ort {
            self.center = p;
            self.fit = false;
        }
        if uebernehmen {
            match e.anwenden(self) {
                Ok(()) => return true,
                Err(s) => e.fehler = Some(s),
            }
        }
        let offen = e.offen();
        self.group.masse = e;
        offen
    }
}
fn querschnitt(ui: &mut Ui, v: &Vorschau) {
    let (a, b) = &v.geaendert[0];
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 74.), Sense::hover());
    let width = |i: &Item| {
        if i.kind == Kind::Wall {
            i.thick
        } else {
            i.a.dist(i.b)
        }
    };
    let h = (a.height + a.sill).max(b.height + b.sill);
    let s = (60. / h).min(0.45 * r.width() as f64 / width(a).max(width(b))) as f32;
    let p = ui.painter();
    let fuss = r.left_bottom() + vec2(r.width() * 0.24, -5.);
    for (i, c) in [(a, Color32::GRAY), (b, TEAL)] {
        let u = fuss - vec2(width(i) as f32 * 0.5, i.sill as f32) * s;
        let o = u + vec2(width(i) as f32, -i.height as f32) * s;
        p.rect_stroke(
            Rect::from_two_pos(o, u),
            0,
            Stroke::new(1.6_f32, c),
            StrokeKind::Middle,
        );
    }
    p.line_segment(
        [
            r.left_bottom() - vec2(0., 5.),
            fuss + vec2(0.23 * r.width(), 0.),
        ],
        Stroke::new(1.0_f32, Color32::GRAY),
    );
    p.text(
        r.center(),
        Align2::LEFT_CENTER,
        format!(
            "{} · Vorschau\n{}\n× {}",
            code(b),
            mass(width(b)),
            mass(b.height)
        ),
        FontId::proportional(12.),
        TEAL,
    );
}

#[test]
fn cae_fenstergruppe_mit_ausnahme() {
    let mut p = crate::referenzgebaeude::bauen(&crate::referenzwohnhaus::GEBAEUDE).unwrap();
    p.perspective = false;
    let ix = p.book.index();
    p.tabellenwahl(ix, 9, false);
    for id in [10, 12, 3] {
        p.tabellenwahl(ix, id, true);
    }
    assert!(p.group.direkt(3) && p.group.direkt(9) && !p.group.direkt(13));
    assert!(expanded(&p.doc, &p.group.picked).contains(&13));
    let alt = p.record();
    let start = p.back.len();
    let mut e = Editor {
        art: Some(Kind::Window),
        feld: Feld::Brust,
        ausnahmen: [10].into_iter().collect(),
        ..Default::default()
    };
    assert_eq!(e.ziel(&p), [9, 12].into_iter().collect::<Ids>());
    for falsch in ["-3 cm", "8,7 m", "keine Zahl"] {
        e.eingabe = falsch.into();
        assert!(e.pruefen(&p).is_err());
    }
    assert_eq!(p.doc, alt.doc);
    assert_eq!(p.book, alt.book);
    assert_eq!(p.back.len(), start);
    e.eingabe = "81,5 cm".into();
    e.vorschau = Some(e.pruefen(&p).unwrap());
    assert_eq!(p.doc, alt.doc);
    assert_eq!(p.book, alt.book);
    assert_eq!(e.vorschau.as_ref().unwrap().geaendert.len(), 2);
    e.anwenden(&mut p).unwrap();
    assert_eq!(p.back.len(), start + 1);
    for i in &alt.doc.items {
        let mut soll = i.clone();
        if matches!(soll.id, 9 | 12) {
            soll.sill = 0.815;
        }
        let ist = find(&p.doc, i.id).unwrap();
        assert!((soll.sill - ist.sill).abs() < EPS);
        soll.sill = ist.sill;
        assert_eq!(&soll, ist);
    }
    let nach = p.doc.clone();
    p.projektschritt(false);
    assert_eq!(p.doc, alt.doc);
    p.projektschritt(true);
    assert_eq!(p.doc, nach);
    p.start_group(&[9, 10, 12]);
    e.feld = Feld::Breite;
    e.eingabe = "9000 mm".into();
    assert!(e.pruefen(&p).is_err());
    assert_eq!(p.doc, nach);
    assert_eq!(p.back.len(), start + 1);
}

#[test]
fn cae_typwechsel_mit_lokaler_ausnahme() {
    use crate::referenzgebaeude::{leer, zeichnen, oeffnen};
    for art in [Kind::Wall,Kind::Door] {
        let mut p = leer("Typwechsel");
        let w = [0.,4.,8.].map(|y| ((Pt::new(0.,y), Pt::new(6.,y)),0.24));
        zeichnen(&mut p, 2.8, &w).unwrap();
        for (achse,_) in w {
            oeffnen(&mut p, achse, Pt::new(3., achse.0.y), "tuer_innen").unwrap();
        }
        let ids: Vec<_> = p.doc.items.iter().filter(|i|i.kind==art).map(|i|i.id).collect();
        assert_eq!(ids.len(),3);
        let (alt,neu) = if art==Kind::Wall {
            (p.book.types.wandtyp_mit_aufbau("Bestand",240.), p.book.types.wandtyp_mit_aufbau("Neu",300.))
        } else {
            (p.book.types.typ_anlegen(art,"Tür 90",[900.,2100.,0.]), p.book.types.typ_anlegen(art,"Tür 100",[1000.,2100.,0.]))
        };
        for &id in &ids { p.typ_wechseln(id,Some(alt)).unwrap(); }
        let mut item = find(&p.doc, ids[1]).unwrap().clone();
        item.height -= 0.05;
        let d = crate::anschluss::apply(&p.doc,&[Op::Set{item:item.clone()}],p.linked).unwrap();
        p.commit_drawing(d).unwrap();
        assert!(Feld::Typ.lokal(&p.book,ids[1]));
        p.start_group(&ids);
        let vorher = p.record();
        let schritte = p.back.len();
        let mut e = Editor { art:Some(art), feld:Feld::Typ, typ:Some(neu), ..Default::default() };
        assert_eq!(e.ziel(&p), [ids[0],ids[2]].into_iter().collect::<Ids>());
        e.vorschau = Some(e.pruefen(&p).unwrap());
        assert_eq!(p.book,vorher.book);
        e.anwenden(&mut p).unwrap();
        assert_eq!(p.back.len(),schritte+1);
        assert_eq!(find(&p.doc,ids[1]),Some(&item));
        assert!(Feld::Typ.lokal(&p.book,ids[1]));
        for (i,&id) in ids.iter().enumerate() {
            assert_eq!(p.book.types.quelle(id),Some(if i==1 {alt} else {neu}));
        }
        let danach = p.record();
        p.projektschritt(false);
        assert_eq!(p.doc,vorher.doc);
        assert_eq!(p.book,vorher.book);
        p.projektschritt(true);
        assert_eq!(p.doc,danach.doc);
        assert_eq!(p.book,danach.book);
    }
}
