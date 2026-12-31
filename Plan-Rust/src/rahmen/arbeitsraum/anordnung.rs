use super::*;
use crate::{detail::Cut, flaeche::teilung::Aufteilung, kern::Kind};

#[derive(Default, Serialize, Deserialize, Clone, Copy)]
#[serde(default)]
pub(crate) struct Dock {
    pub tabelle_oben: bool,
    pub detail_links: bool,
    pub eigenschaften_links: bool,
    pub vergleich_links: bool,
    pub diagramme_links: bool,
}

#[derive(Default, Serialize, Deserialize, Clone)]
pub(crate) struct Fachstand {
    stab: Option<(String, usize, Option<crate::stabmodell::Stellen>)>,
    #[serde(default)]
    objekt: Option<(usize, Option<u32>)>,
    analyse: Option<(usize, Option<String>)>,
    #[serde(default)]
    bauphysik: Option<crate::analyse::Bauphysikansicht>,
    #[serde(default)]
    fachformular: bool,
    huelle: Option<(usize, Option<String>)>,
    diagramme: bool,
    raeume: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Modellort {
    pub(super) modell: [String; 3],
    ebene: usize,
    objekt: Option<String>,
    kamera: (Pt, f32),
    eingepasst: bool,
    perspektive: bool,
    blick: [f32; 3],
    pan: [f32; 2],
    ziel: Option<crate::raum::Target>,
    einzeln: bool,
    schnitt: (f32, [f32; 2], bool),
    paneele: Aufteilung,
    vergleich: Option<super::super::cae::Merkstand>,
    liste: bool,
    #[serde(default)]
    rollen: bool,
    filter: String,
    art: Option<Kind>,
    innen: bool,
    detail: Option<Cut>,
    fenster: [bool; 2],
    bereich: usize,
    fach: Fachstand,
}

impl Plan {
    pub(super) fn modellbezug(&self) -> [String; 3] {
        let meta = &self.book.meta;
        [
            crate::hausgruppe::namensraum(&self.book, &meta.uid),
            meta.project.clone(),
            meta.revision.clone(),
        ]
    }
    pub(super) fn fachstand(&self, c: &Context) -> Fachstand {
        let mut f = self.rahmen.cae.fach.clone();
        if self.fachraum() {
            f.objekt = Some((self.book.index(), self.sel));
        }
        if self.stabmodell.open {
            let e = &self.stabmodell;
            if e.stand_bereit() || f.stab.is_none() {
                f.stab = Some((e.bauteil.clone(), e.fall, e.station(c)));
            }
            f.diagramme = e.separat;
        }
        if self.analysis.open {
            if self.analysis.ist_bauphysik() {
                f.fachformular = true;
                f.bauphysik = self.analysis.bauphysikansicht(self);
            } else {
                // Der nächste Aufruf aus Energie soll der gerade gewählten Zone folgen.
                f.fachformular = false;
                f.analyse = Some((self.analysis.tab, self.analysis.raumkennung()));
            }
            f.raeume = self.analysis.liste_frei;
        }
        if self.gebaeudehuelle.fenster {
            f.fachformular = false;
            f.huelle = Some(self.gebaeudehuelle.ansicht());
        }
        f
    }
    pub(super) fn modellort(&self, c: &Context) -> Modellort {
        let e = &self.rahmen.cae;
        Modellort {
            modell: self.modellbezug(),
            ebene: self.book.index(),
            objekt: self
                .sel
                .map(|id| self.book.identity.key(&format!("item/{id}"))),
            kamera: (self.center, self.scale),
            eingepasst: self.fit || self.section.panes.fitted == Some((self.center, self.scale)),
            perspektive: self.perspective,
            blick: [self.view.yaw, self.view.pitch, self.view.zoom],
            pan: self.view.pan,
            ziel: self.view.target,
            einzeln: self.view.single,
            schnitt: (
                self.section.zoom,
                self.section.pan.into(),
                self.section.show_line,
            ),
            paneele: self.aufteilung(),
            vergleich: e.vergleich.clone(),
            liste: e.nur_liste,
            rollen: e.rollen,
            filter: e.filter.clone(),
            art: e.art,
            innen: e.innenansicht,
            detail: e.schnitt,
            fenster: [e.separat, e.detail_frei],
            bereich: self.fachindex(),
            fach: self.fachstand(c),
        }
    }
    pub(super) fn ort_setzen(&mut self, c: &Context, o: Modellort, start: bool) {
        let Some(h) = self.book.house.as_ref() else {
            return;
        };
        if o.ebene >= h.levels.len() {
            return;
        }
        let id = o.objekt.as_ref().and_then(|key| {
            h.doc(&self.doc, o.ebene)
                .items
                .iter()
                .find(|i| self.book.identity.key(&format!("item/{}", i.id)) == *key)
                .map(|i| i.id)
        });
        if o.objekt.is_some() && id.is_none() {
            self.note("Gespeichertes Bauteil fehlt in diesem Modellstand.", false);
            return;
        }
        if !self.objekt_zeigen(o.ebene, id, false) {
            return;
        }
        self.aufteilen(o.paneele);
        (self.center, self.scale) = o.kamera;
        self.fit = o.eingepasst || self.scale <= 0.;
        self.perspective = o.perspektive;
        [self.view.yaw, self.view.pitch, self.view.zoom] = o.blick;
        self.view.zoom = self.view.zoom.max(0.001);
        self.view.pan = o.pan;
        self.view.target = o.ziel;
        self.view.single = o.einzeln;
        self.section.zoom = o.schnitt.0.max(0.001);
        self.section.pan = o.schnitt.1.into();
        self.section.show_line = o.schnitt.2;
        let e = &mut self.rahmen.cae;
        e.vergleich = o.vergleich;
        e.nur_liste = o.liste;
        e.rollen = o.rollen;
        e.filter = o.filter;
        e.art = o.art;
        e.innenansicht = o.innen;
        e.schnitt = o.detail;
        [e.separat, e.detail_frei] = o.fenster;
        e.fach = o.fach;
        // Ein aktiver Fachbereich schließt über seinen eigenen Rückweg.
        let andere_ansicht =
            o.bereich == 2 && self.rahmen.cae.fach.fachformular != self.analysis.ist_bauphysik();
        if o.bereich < 4
            && (o.bereich != self.fachindex() || andere_ansicht)
            && (!start || !crate::bereich::offen(c))
        {
            let ziel = match o.bereich {
                0 => Action::Stabmodell,
                2 if self.rahmen.cae.fach.fachformular => Action::Bauphysik,
                2 => Action::Waermebruecken,
                3 => Action::Analysis,
                _ if self.perspective => Action::Model,
                _ => Action::Plan,
            };
            self.rahmen.cae.wechsel = Some((o.bereich, self.sel));
            self.gehe_zu(c, ziel);
            if self.workspace.wechsel.is_some() {
                return;
            }
        }
        self.fachort_setzen(c);
    }
    pub(super) fn fachort_setzen(&mut self, c: &Context) {
        let f = &self.rahmen.cae.fach;
        // Eine neue Wahl im Plan hat Vorrang vor der früheren Fachauswahl.
        if f.objekt
            .is_some_and(|ort| ort != (self.book.index(), self.sel))
        {
            self.analysis.liste_frei = f.raeume && self.analysis.open;
            self.stabmodell.separat = f.diagramme && self.stabmodell.open;
            return;
        }
        if self.analysis.ist_bauphysik() {
            if let Some(ort) = f.bauphysik.as_ref().filter(|_| f.fachformular) {
                self.analysis
                    .bauphysik_zurueck(ort, (self.book.index(), self.sel));
            }
            self.analysis.liste_frei = f.raeume;
        } else if self.analysis.open && !self.analysis.pending() {
            if let Some((tab, raum)) = &f.analyse {
                self.analysis.tab = match *tab {
                    0..=5 | crate::analyse::PROTOKOLL => *tab,
                    _ => 0,
                };
                if let Some(id) = raum {
                    self.analysis.raum_waehlen(id);
                }
            }
            self.analysis.liste_frei = f.raeume;
        }
        if self.stabmodell.open && !self.stabmodell.pending() {
            if let Some((b, fall, station)) = &f.stab {
                self.stabmodell.bauteil = b.clone();
                self.stabmodell.stelle_setzen(c, *fall, station.clone());
            }
            self.stabmodell.separat = f.diagramme;
        }
        if self.gebaeudehuelle.fenster {
            if let Some((bereich, typ)) = &f.huelle {
                self.gebaeudehuelle.zeigen(*bereich, typ.clone());
            }
        }
    }
    pub(super) fn fachfenster_schliessen(&mut self) {
        self.rahmen.cae.fach.diagramme = false;
        self.rahmen.cae.fach.raeume = false;
    }
}

const NAMEN: [&str; 4] = [
    "Systembreite",
    "Stabeigenschaften",
    "Analysewerte",
    "Hülleneingabe",
];
pub(super) fn breiten(c: &Context) -> [Option<f32>; 4] {
    let mut b = NAMEN.map(|name| c.data(|d| d.get_temp::<f32>(Id::new(name))));
    b[3] = PanelState::load(c, Id::new(NAMEN[3])).map(|p| p.rect.width());
    b
}
pub(super) fn breiten_setzen(c: &Context, b: [Option<f32>; 4]) {
    c.data_mut(|d| {
        for (i, (name, w)) in NAMEN.into_iter().zip(b).enumerate() {
            let id = Id::new(name);
            d.remove::<f32>(id);
            if i == 3 {
                d.remove::<PanelState>(id);
            }
            if let Some(w) = w.filter(|n| *n > 0.) {
                if i == 3 {
                    d.insert_persisted(
                        id,
                        PanelState {
                            rect: Rect::from_min_size(Pos2::ZERO, vec2(w, 480.)),
                        },
                    );
                } else {
                    d.insert_temp(id, w);
                }
            }
        }
    });
}
pub(crate) fn breite(ui: &Ui, ix: usize, default: f32, min: f32, max: f32) -> f32 {
    ui.data(|d| d.get_temp::<f32>(Id::new(NAMEN[ix])))
        .unwrap_or(default)
        .clamp(min, max.max(min))
}
pub(crate) fn griff(ui: &mut Ui, ix: usize, h: f32, w: f32, rechts: bool) {
    let id = Id::new(NAMEN[ix]);
    let (r, antwort) = ui.allocate_exact_size(vec2(6., h), Sense::click_and_drag());
    let antwort = antwort
        .on_hover_cursor(CursorIcon::ResizeHorizontal)
        .on_hover_text("Breite ziehen · Doppelklick für Standardbreite");
    let aktiv = antwort.hovered() || antwort.dragged();
    ui.painter()
        .rect_filled(r, 2., if aktiv { TEAL } else { EDGE });
    if antwort.double_clicked() {
        ui.data_mut(|d| d.remove::<f32>(id));
    } else if antwort.dragged() {
        let delta = antwort.drag_delta().x;
        ui.data_mut(|d| d.insert_temp(id, w + if rechts { -delta } else { delta }));
    }
}
