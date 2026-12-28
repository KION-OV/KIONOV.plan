//! LAND-08 · Werkzeug „Wege & Zufahrt“: Strecken, Stellplätze und
//! Bewegungsflächen zeichnen und prüfen. Jede Bedienung führt einen
//! [`Wegvorgang`] aus, denselben wie der KI-Agent.
use super::*;
use crate::app::WARNUNG;
use crate::barrierefrei::Form;
use crate::gelaende::erdarbeit::hanghaus::{
    self,
    formen::{
        hang::mm,
        netz::meter,
        verkehr::{
            achse::Stueck,
            beispiel,
            pruefung::{Befund, Flaechenbefund, Punkt, Umfeld, Urteil},
            vorgang::Wegvorgang,
            Bauart, Bewegungsflaeche, Borde, Grenzen, Knoten, Nutzung, Schwelle, Stellplatz,
            Strecke, Verkehr, KNOTEN,
        },
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::gelaende::erdarbeit::hanghaus::formen) enum Neu {
    Fahrt,
    Gang,
    Stellplatz,
    Flaeche,
}
impl Neu {
    fn titel(self) -> &'static str {
        match self {
            Self::Fahrt => "Zufahrt",
            Self::Gang => "Weg",
            Self::Stellplatz => "Stellplatz",
            Self::Flaeche => "Bewegungsfläche",
        }
    }
    fn hilfe(self) -> &'static str {
        match self {
            Self::Fahrt | Self::Gang => "Vom Straßenrand zum Ziel klicken. Anfang und Ende liegen auf dem Gelände, dazwischen verteilt sich das Gefälle gleichmäßig.",
            Self::Stellplatz => "Zwei Punkte der Einfahrtskante klicken. Der Stellplatz liegt in Klickrichtung rechts davon.",
            Self::Flaeche => "Die Mitte der Fläche anklicken.",
        }
    }
}
pub(in crate::gelaende::erdarbeit::hanghaus::formen) struct Leiste {
    pub umfeld: Umfeld,
    pub gewaehlt: Option<String>,
    /// Was gerade gezeichnet wird, mit den bisherigen Punkten.
    pub neu: Option<(Neu, Vec<Pt>)>,
    breite: f64,
    radius: f64,
    tiefe: f64,
    stand: Option<Forms>,
    pub befunde: Vec<Befund>,
    pub flaechen: Vec<Flaechenbefund>,
    /// Bestand entlang der Achsen als Station und Höhe, an Lücken geteilt.
    pub bestand: Vec<Vec<Vec<[f64; 2]>>>,
}
impl Leiste {
    pub(super) fn neu(p: &Plan) -> Self {
        Self {
            umfeld: Umfeld::aus(&p.doc, &p.book),
            gewaehlt: None,
            neu: None,
            breite: 2.,
            radius: 0.,
            tiefe: 5.,
            stand: None,
            befunde: vec![],
            flaechen: vec![],
            bestand: vec![],
        }
    }
}
impl Plan {
    /// Bilder der Fensterprobe am synthetischen Hanghaus: Längsprofil des
    /// Zugangs, Schleppkurve der Zufahrt und Prüfansicht.
    pub(crate) fn wege_zeigen(&mut self, ix: usize) {
        self.hang_zeigen(0);
        let (doc, book) = hanghaus::project().expect("Hanghaus");
        let Some(e) = &mut self.land_tools else {
            return;
        };
        e.wege.umfeld = Umfeld::aus(&doc, &book);
        e.tool = Tool::Wege;
        e.wege_tun(&beispiel::vorgaenge(true));
        e.recalc();
        e.wege_rechnen();
        e.wege.gewaehlt = Some(["Zugang Haus", "Zufahrt Garage", "Zugang Haus"][ix].into());
        e.netz.lageplan = ix == 1;
        e.review = ix == 2;
    }
}

pub(super) fn farbe(u: Urteil) -> egui::Color32 {
    match u {
        Urteil::Gut => SUB,
        Urteil::Offen => WARNUNG,
        Urteil::Abweichung => RED,
    }
}
fn punkte_zeigen(ui: &mut Ui, punkte: &[Punkt]) {
    for p in punkte {
        let wo = p.s.map_or(String::new(), |s| format!(" · bei {} m", meter(s)));
        ui.colored_label(farbe(p.urteil), format!("{}{wo}", p.text));
    }
}
/// Eigener Grenzwert mit Häkchen.
fn grenzwert(ui: &mut Ui, titel: &str, wert: &mut Option<f64>, start: f64, bis: f64, unit: &str) {
    let mut da = wert.is_some();
    if ui.checkbox(&mut da, titel).changed() {
        *wert = da.then_some(start);
    }
    if let Some(w) = wert {
        number(ui, "Wert", w, 0., bis, unit);
    }
}

impl Editor {
    /// Führt Vorgänge an der Vorschau aus.
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn wege_tun(
        &mut self,
        v: &[Wegvorgang],
    ) -> bool {
        self.netz_ruhig();
        if !self.error.is_empty() {
            self.hint = "Zuerst die gemeldete Eingabe korrigieren oder zurücknehmen.".into();
            return false;
        }
        match self.current.wege_aendern(&self.base, &self.params, v) {
            Ok((forms, _, texte)) => {
                self.params = forms;
                self.netz.meldung = match texte.as_slice() {
                    [t] => format!("{t}."),
                    v => format!("{} Schritte ausgeführt.", v.len()),
                };
                true
            }
            Err(m) => {
                self.hint = m;
                false
            }
        }
    }
    /// Befunde zum gezeigten Stand. Gerechnet wird nur nach einer Änderung.
    pub(super) fn wege_rechnen(&mut self) {
        if !self.error.is_empty() || self.wege.stand.as_ref() == Some(&self.params) {
            return;
        }
        self.wege.stand = Some(self.params.clone());
        self.wege.befunde = self.current.wege_pruefen(&self.wege.umfeld);
        self.wege.flaechen = self.current.flaechen_pruefen(&self.wege.umfeld);
        let land = self.base.land.as_ref();
        self.wege.bestand = self
            .current
            .verkehr
            .achsen
            .iter()
            .map(|a| {
                let n = (a.laenge / 0.25).ceil().clamp(1., 400.) as usize;
                let mut zuege = vec![vec![]];
                for i in 0..=n {
                    let s = a.laenge * i as f64 / n as f64;
                    match land.and_then(|t| t.height(&self.stock_tin, a.ort(s).0)) {
                        Some(z) => zuege.last_mut().unwrap().push([s, z]),
                        None => zuege.push(vec![]),
                    }
                }
                zuege.retain(|z| z.len() > 1);
                zuege
            })
            .collect();
        let namen = self.wege.befunde.iter().map(|b| &b.name);
        let mut namen = namen.chain(self.wege.flaechen.iter().map(|f| &f.name));
        if !namen.any(|n| Some(n) == self.wege.gewaehlt.as_ref()) {
            self.wege.gewaehlt = None;
        }
    }
    /// Klick ins Modell: Punkt der neuen Fläche oder Auswahl.
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn weg_klick(&mut self, p: Pt) {
        if self.wege.neu.is_none() {
            let v = self.current.verkehr();
            let strecken = v.iter().flat_map(|v| &v.strecken).map(|s| &s.name);
            let da = strecken
                .zip(&self.current.verkehr.achsen)
                .find(|(_, a)| terrain::inside(p, &a.ring()))
                .map(|(n, _)| n.clone());
            let flaeche = || {
                let mut v = self.wege.flaechen.iter();
                v.find(|f| terrain::inside(p, &f.kontur))
                    .map(|f| f.name.clone())
            };
            self.wege.gewaehlt = da.or_else(flaeche);
            return;
        }
        let p = self.weg_ort(p);
        let Some((art, pts)) = &mut self.wege.neu else {
            return;
        };
        if pts.len() < KNOTEN && pts.last().is_none_or(|q| q.dist(p) > 0.05) {
            pts.push(p);
        }
        let fertig = match art {
            Neu::Fahrt | Neu::Gang => false,
            Neu::Stellplatz => pts.len() == 2,
            Neu::Flaeche => true,
        };
        if fertig {
            self.weg_fertig();
        }
    }
    /// Vorhandene Punkte und die Grundstücksgrenze fangen den Klick ein.
    pub(super) fn weg_ort(&self, p: Pt) -> Pt {
        let t = &self.current.surface;
        let punkt = t.points[..self.current.ansprechbar.min(t.points.len())]
            .iter()
            .map(|n| n.p)
            .filter(|q| q.dist(p) < 0.2)
            .min_by(|a, b| a.dist(p).total_cmp(&b.dist(p)));
        if let Some(q) = punkt {
            return q;
        }
        let glatt = Pt::new((p.x * 20.).round() / 20., (p.y * 20.).round() / 20.);
        let ring = t.plot();
        ring.iter()
            .zip(ring.iter().cycle().skip(1))
            .map(|(&a, &b)| {
                let (d, q) = (b - a, glatt - a);
                let u = (q.x * d.x + q.y * d.y) / (d.x * d.x + d.y * d.y).max(1e-12);
                a + d * u.clamp(0., 1.)
            })
            .filter(|q| q.dist(p) < 0.3)
            .min_by(|a, b| a.dist(p).total_cmp(&b.dist(p)))
            .unwrap_or(glatt)
    }
    fn freier_name(&self, titel: &str) -> String {
        let v = self.params.verkehr.as_deref();
        let belegt = |n: &str| v.is_some_and(|v| v.namen().any(|m| m == n));
        std::iter::once(titel.to_owned())
            .chain((2..).map(|k| format!("{titel} {k}")))
            .find(|n| !belegt(n))
            .unwrap()
    }
    fn weg_fertig(&mut self) {
        let Some((art, pts)) = self.wege.neu.clone() else {
            return;
        };
        let name = self.freier_name(art.titel());
        let (breite, radius, tiefe) = (self.wege.breite, self.wege.radius, self.wege.tiefe);
        let vorgang = match art {
            Neu::Fahrt | Neu::Gang => {
                let n = pts.len();
                let knoten = pts.iter().enumerate().map(|(i, p)| Knoten {
                    radius: if i > 0 && i + 1 < n { radius } else { 0. },
                    ..Knoten::neu(p.x, p.y, breite)
                });
                Wegvorgang::StreckeSetzen {
                    strecke: Strecke {
                        name: name.clone(),
                        nutzung: if art == Neu::Fahrt {
                            Nutzung::Fahrt
                        } else {
                            Nutzung::Gang
                        },
                        knoten: knoten.collect(),
                        borde: Borde::default(),
                        schwelle: None,
                        oeffnung: None,
                        grenzen: Grenzen::default(),
                        stufenlos: false,
                        gelaende: true,
                    },
                }
            }
            Neu::Stellplatz => Wegvorgang::StellplatzSetzen {
                stellplatz: Stellplatz {
                    name: name.clone(),
                    a: pts[0],
                    b: pts[1],
                    tiefe,
                    gefaelle: 0.,
                },
            },
            Neu::Flaeche => Wegvorgang::FlaecheSetzen {
                flaeche: Bewegungsflaeche {
                    name: name.clone(),
                    mitte: pts[0],
                    winkel: 0.,
                    form: Form::Rechteck { breite, tiefe },
                    hoechstens: None,
                },
            },
        };
        if self.wege_tun(&[vorgang]) {
            self.wege.gewaehlt = Some(name);
            self.wege.neu = None;
        } else if art == Neu::Stellplatz || art == Neu::Flaeche {
            // Neu ansetzen, die Meldung nennt den Grund.
            if let Some((_, pts)) = &mut self.wege.neu {
                pts.clear();
            }
        }
    }
    pub(super) fn wege_controls(&mut self, ui: &mut Ui) {
        self.wege_rechnen();
        let mut tun = vec![];
        ui.label(bold("Wege und Zufahrt", 19.));
        self.weg_zeichnen_panel(ui);
        let verkehr = self.params.verkehr.clone();
        if let Some(v) = &verkehr {
            self.strecken_panel(ui, v, &mut tun);
            self.flaechen_panel(ui, v, &mut tun);
            fahrzeug_panel(ui, v, &mut tun);
        } else {
            ui.label("Strecken vom Straßenrand zur Garage und zum Eingang führen. Längsprofil, Gefälle, Engstellen und Schleppkurve entstehen beim Zeichnen.");
            if self.current.hill || self.current.hang().is_some() && self.base.hill_cm().is_some() {
                let gekoppelt = self.current.hang().is_some_and(|h| {
                    ["Garagenhof", "Hauseingang"]
                        .iter()
                        .all(|n| h.anschluss(n).is_ok())
                });
                if ui.button("Erschließung des Beispiels").clicked() {
                    tun = beispiel::vorgaenge(gekoppelt);
                }
            }
        }
        if !tun.is_empty() {
            self.wege_tun(&tun);
        }
        if !self.hint.is_empty() {
            ui.colored_label(RED, &self.hint);
        }
        if !self.netz.meldung.is_empty() {
            ui.colored_label(TEAL, &self.netz.meldung);
        }
        if self.pending() && ui.button("Zum Projektstand").clicked() {
            self.params = self.original.clone();
        }
    }
    fn weg_zeichnen_panel(&mut self, ui: &mut Ui) {
        let Some((art, pts)) = self.wege.neu.clone() else {
            ui.horizontal_wrapped(|ui| {
                for (art, name) in [
                    (Neu::Fahrt, "Zufahrt zeichnen"),
                    (Neu::Gang, "Weg zeichnen"),
                    (Neu::Stellplatz, "Stellplatz setzen"),
                    (Neu::Flaeche, "Bewegungsfläche setzen"),
                ] {
                    if ui.button(name).clicked() {
                        let r = self.params.verkehr.as_ref();
                        let r = r.map_or_else(|| Verkehr::default().fahrzeug.radius, |v| v.fahrzeug.radius);
                        (self.wege.breite, self.wege.radius, self.wege.tiefe) = match art {
                            Neu::Fahrt => (3., r, 5.),
                            Neu::Gang => (2., 0., 5.),
                            Neu::Stellplatz => (2.5, 0., 5.),
                            Neu::Flaeche => (1.5, 0., 1.5),
                        };
                        self.wege.neu = Some((art, vec![]));
                        self.hint.clear();
                        self.netz.meldung.clear();
                    }
                }
            });
            ui.separator();
            return;
        };
        ui.label(bold(format!("{} zeichnen", art.titel()), 15.));
        ui.label(art.hilfe());
        match art {
            Neu::Fahrt | Neu::Gang => {
                number(ui, "Breite", &mut self.wege.breite, 0.3, 30., " m");
                number(ui, "Kurvenradius", &mut self.wege.radius, 0., 500., " m");
            }
            Neu::Stellplatz => number(ui, "Tiefe", &mut self.wege.tiefe, 1., 30., " m"),
            Neu::Flaeche => {
                number(ui, "Breite", &mut self.wege.breite, 0.05, 20., " m");
                number(ui, "Tiefe", &mut self.wege.tiefe, 0.05, 20., " m");
            }
        }
        ui.horizontal_wrapped(|ui| {
            if matches!(art, Neu::Fahrt | Neu::Gang)
                && ui
                    .add_enabled(pts.len() > 1, egui::Button::new("Strecke anlegen"))
                    .clicked()
            {
                self.weg_fertig();
            }
            if ui
                .add_enabled(!pts.is_empty(), egui::Button::new("Letzten Punkt entfernen"))
                .clicked()
            {
                if let Some((_, pts)) = &mut self.wege.neu {
                    pts.pop();
                }
            }
            if ui.button("Abbrechen").clicked() {
                self.wege.neu = None;
            }
        });
        ui.separator();
    }
    fn strecken_panel(&mut self, ui: &mut Ui, v: &Verkehr, tun: &mut Vec<Wegvorgang>) {
        for (i, s) in v.strecken.iter().enumerate() {
            let ist = self.wege.gewaehlt.as_ref() == Some(&s.name);
            if ui
                .selectable_label(ist, format!("{}   {}", s.name, s.nutzung.titel()))
                .clicked()
            {
                self.wege.gewaehlt = (!ist).then(|| s.name.clone());
            }
            let b = self.wege.befunde.get(i).filter(|b| b.name == s.name);
            if let Some(b) = b {
                ui.colored_label(farbe(b.urteil()), b.text());
                if ist {
                    ui.label(format!(
                        "Höhe {} → {} m · größter Neigungswechsel {} %",
                        meter(b.von),
                        meter(b.nach),
                        meter(b.wechsel[0].abs())
                    ));
                    punkte_zeigen(ui, &b.punkte);
                }
            }
            if ist {
                let mut neu = s.clone();
                self.strecke_panel(ui, &mut neu);
                if neu != *s {
                    tun.push(Wegvorgang::StreckeSetzen { strecke: neu });
                }
                if ui.button("Strecke entfernen").clicked() {
                    *tun = vec![Wegvorgang::Entfernen {
                        name: s.name.clone(),
                    }];
                }
            }
        }
        if !v.strecken.is_empty() {
            ui.separator();
        }
    }
    fn strecke_panel(&self, ui: &mut Ui, s: &mut Strecke) {
        ui.strong("Ziel");
        let text = match &s.schwelle {
            None => "keine Schwelle".to_owned(),
            Some(Schwelle::Eg { .. }) => "Höhe zum EG".into(),
            Some(Schwelle::Anschluss { name }) => name.clone(),
        };
        egui::ComboBox::from_label("Schwelle")
            .selected_text(text)
            .width(150.)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut s.schwelle, None, "keine Schwelle");
                let eg = matches!(s.schwelle, Some(Schwelle::Eg { .. }));
                if ui.selectable_label(eg, "Höhe zum EG").clicked() && !eg {
                    s.schwelle = Some(Schwelle::Eg { versatz: 0. });
                }
                for a in self.current.hang().iter().flat_map(|h| &h.anschluesse) {
                    if a.bauteil.is_some() {
                        let wert = Schwelle::Anschluss {
                            name: a.name.clone(),
                        };
                        ui.selectable_value(&mut s.schwelle, Some(wert), &a.name);
                    }
                }
            });
        if let Some(Schwelle::Eg { versatz }) = &mut s.schwelle {
            number(ui, "Schwelle zum EG", versatz, -100., 100., " m");
        }
        let mut tor = s.oeffnung.is_some();
        if ui.checkbox(&mut tor, "Tür oder Tor am Ziel").changed() {
            s.oeffnung = tor.then_some(1.);
        }
        if let Some(b) = &mut s.oeffnung {
            number(ui, "Lichte Breite", b, 0.3, 30., " m");
        }
        ui.strong("Bordsteine");
        number(ui, "An der Straße", &mut s.borde.anfang, 0., 0.5, " m");
        number(ui, "Links", &mut s.borde.links, 0., 0.5, " m");
        number(ui, "Rechts", &mut s.borde.rechts, 0., 0.5, " m");
        ui.checkbox(&mut s.stufenlos, "Stufenlos nutzbar prüfen")
            .on_hover_text("Mit den Grenzwerten aus der Barrierefreiheit des Projekts.");
        ui.checkbox(&mut s.gelaende, "Gelände folgt der Strecke");
        ui.strong("Eigene Grenzwerte");
        let g = &mut s.grenzen;
        grenzwert(ui, "Längsgefälle höchstens", &mut g.laengs, 10., 100., " %");
        grenzwert(ui, "Quergefälle höchstens", &mut g.quer, 3., 100., " %");
        grenzwert(ui, "Freie Breite mindestens", &mut g.breite, 1., 30., " m");
        let n = s.knoten.len();
        for i in 0..n {
            let bei = self
                .current
                .verkehr()
                .and_then(|v| v.strecken.iter().position(|q| q.name == s.name))
                .and_then(|k| self.current.verkehr.achsen.get(k))
                .and_then(|a| Some((a, *a.knoten.get(i)?)));
            let titel = match bei {
                Some((a, x)) => format!(
                    "Knoten {} · bei {} m · {} m hoch",
                    i + 1,
                    meter(x),
                    meter(a.hoehe(x))
                ),
                None => format!("Knoten {}", i + 1),
            };
            let z = bei.map(|(a, x)| mm(a.hoehe(x)));
            egui::CollapsingHeader::new(titel)
                .id_salt(("Wegknoten", &s.name, i))
                .show(ui, |ui| {
                    let k = &mut s.knoten[i];
                    number(ui, "X", &mut k.x, -1e5, 1e5, " m");
                    number(ui, "Y", &mut k.y, -1e5, 1e5, " m");
                    number(ui, "Breite", &mut k.breite, 0.3, 30., " m");
                    if i > 0 && i + 1 < n {
                        number(ui, "Kurvenradius", &mut k.radius, 0., 500., " m");
                    }
                    let mut fest = k.hoehe.is_some();
                    if ui.checkbox(&mut fest, "Eigene Höhe").changed() {
                        k.hoehe = z.filter(|_| fest);
                    }
                    if let Some(z) = &mut k.hoehe {
                        number(ui, "Höhe", z, -1e5, 1e5, " m");
                    }
                    if k.hoehe.is_some() || i > 0 && i + 1 < n {
                        number(ui, "Quergefälle nach rechts", &mut k.quer, -20., 20., " %");
                    }
                    if i + 1 < n {
                        bauart_panel(ui, &mut k.weiter);
                    }
                });
        }
        if n < KNOTEN && ui.button("Knoten vor dem Ziel einfügen").clicked() {
            let (a, b) = (s.knoten[n - 2], s.knoten[n - 1]);
            let m = (a.ort() + b.ort()) * 0.5;
            s.knoten.insert(
                n - 1,
                Knoten::neu(mm(m.x), mm(m.y), mm((a.breite + b.breite) / 2.)),
            );
        }
        if n > 2 && ui.button("Letzten Zwischenknoten entfernen").clicked() {
            s.knoten.remove(n - 2);
        }
    }
    fn flaechen_panel(&mut self, ui: &mut Ui, v: &Verkehr, tun: &mut Vec<Wegvorgang>) {
        for f in &self.wege.flaechen {
            let ist = self.wege.gewaehlt.as_ref() == Some(&f.name);
            let schlecht = f.punkte.iter().map(|p| p.urteil).max();
            if ui.selectable_label(ist, &f.name).clicked() {
                self.wege.gewaehlt = (!ist).then(|| f.name.clone());
            }
            ui.colored_label(
                farbe(schlecht.unwrap_or(Urteil::Gut)),
                format!("Gefälle bis {} %", meter(f.gefaelle)),
            );
            if !ist {
                continue;
            }
            punkte_zeigen(ui, &f.punkte);
            if let Some(s) = v.stellplaetze.iter().find(|s| s.name == f.name) {
                let mut neu = s.clone();
                number(ui, "Tiefe", &mut neu.tiefe, 1., 30., " m");
                number(ui, "Gefälle von der Kante weg", &mut neu.gefaelle, -20., 20., " %");
                if neu != *s {
                    tun.push(Wegvorgang::StellplatzSetzen { stellplatz: neu });
                }
            }
            if let Some(q) = v.flaechen.iter().find(|q| q.name == f.name) {
                let mut neu = q.clone();
                match &mut neu.form {
                    Form::Rechteck { breite, tiefe } => {
                        number(ui, "Breite", breite, 0.05, 20., " m");
                        number(ui, "Tiefe", tiefe, 0.05, 20., " m");
                        number(ui, "Drehung", &mut neu.winkel, -360., 360., " °");
                    }
                    Form::Kreis { durchmesser } => {
                        number(ui, "Durchmesser", durchmesser, 0.05, 20., " m");
                    }
                }
                number(ui, "Mitte X", &mut neu.mitte.x, -1e5, 1e5, " m");
                number(ui, "Mitte Y", &mut neu.mitte.y, -1e5, 1e5, " m");
                grenzwert(ui, "Eigenes größtes Gefälle", &mut neu.hoechstens, 3., 100., " %");
                if neu != *q {
                    tun.push(Wegvorgang::FlaecheSetzen { flaeche: neu });
                }
            }
            if ui.button("Fläche entfernen").clicked() {
                *tun = vec![Wegvorgang::Entfernen {
                    name: f.name.clone(),
                }];
            }
        }
        if !self.wege.flaechen.is_empty() {
            ui.separator();
        }
    }
    /// Zeilen für „Änderungen prüfen“.
    pub(super) fn wege_aenderungen(&self) -> Vec<(String, Option<String>, Option<String>)> {
        let leer = Verkehr::default();
        let alt = self.original.verkehr.as_deref().unwrap_or(&leer);
        let neu = self.params.verkehr.as_deref().unwrap_or(&leer);
        let mut namen = alt.namen().collect::<Vec<_>>();
        for n in neu.namen() {
            if !namen.contains(&n) {
                namen.push(n);
            }
        }
        let mut out = vec![];
        for n in namen {
            let (a, b) = (kurz(&self.before, alt, n), kurz(&self.current, neu, n));
            if a != b {
                out.push((n.to_owned(), a, b));
            } else if !gleich(alt, neu, n) {
                let b = b.map(|t| format!("{t} · Angaben geändert"));
                out.push((n.to_owned(), a, b));
            }
        }
        if alt.fahrzeug != neu.fahrzeug {
            let t = |v: &Verkehr| {
                let f = &v.fahrzeug;
                Some(format!(
                    "{} · {} × {} m · Radius {} m",
                    f.name,
                    meter(f.laenge),
                    meter(f.breite),
                    meter(f.radius)
                ))
            };
            out.push(("Prüffahrzeug".into(), t(alt), t(neu)));
        }
        out
    }
}
fn bauart_panel(ui: &mut Ui, b: &mut Bauart) {
    ui.horizontal_wrapped(|ui| {
        for (neu, name) in [
            (Bauart::Belag, "Belag"),
            (
                Bauart::Rampe {
                    lauf: 6.,
                    podest: 1.5,
                },
                "Rampe",
            ),
            (Bauart::Treppe { stufen: 3 }, "Treppe"),
        ] {
            let ist = std::mem::discriminant(&neu) == std::mem::discriminant(b);
            if ui.selectable_label(ist, name).clicked() && !ist {
                *b = neu;
            }
        }
    });
    match b {
        Bauart::Belag => {}
        Bauart::Rampe { lauf, podest } => {
            number(ui, "Lauf höchstens", lauf, 0.5, 100., " m");
            number(ui, "Podest", podest, 0.5, 20., " m");
        }
        Bauart::Treppe { stufen } => {
            ui.horizontal(|ui| {
                ui.label("Stufen");
                ui.add(egui::DragValue::new(stufen).range(1..=60));
            });
        }
    }
}
fn fahrzeug_panel(ui: &mut Ui, v: &Verkehr, tun: &mut Vec<Wegvorgang>) {
    if v.strecken.iter().all(|s| s.nutzung != Nutzung::Fahrt) && v.stellplaetze.is_empty() {
        return;
    }
    let mut f = v.fahrzeug.clone();
    egui::CollapsingHeader::new(format!("Prüffahrzeug · {}", f.name))
        .id_salt("Prüffahrzeug")
        .show(ui, |ui| {
            ui.label("Beispielwerte. Die Maße des maßgebenden Fahrzeugs eintragen.");
            number(ui, "Länge", &mut f.laenge, 1., 30., " m");
            number(ui, "Breite", &mut f.breite, 0.5, 5., " m");
            number(ui, "Radstand", &mut f.radstand, 0.5, 20., " m");
            number(ui, "Überhang vorn", &mut f.vorn, 0., 10., " m");
            number(ui, "Kleinster Radius", &mut f.radius, 0.5, 100., " m")
        });
    if f != v.fahrzeug {
        tun.push(Wegvorgang::FahrzeugSetzen { fahrzeug: f });
    }
}
/// Eine Zeile je Strecke oder Fläche für die Prüfansicht.
fn kurz(s: &Study, v: &Verkehr, name: &str) -> Option<String> {
    if let Some(i) = v.strecken.iter().position(|q| q.name == name) {
        let a = s.verkehr.achsen.get(i)?;
        let steil = a
            .abschnitte
            .iter()
            .filter(|q| !matches!(q.stueck, Stueck::Treppe(_)))
            .map(|q| q.prozent().abs())
            .fold(0., f64::max);
        return Some(format!(
            "{} · {} m · {} → {} m · längs bis {} %",
            v.strecken[i].nutzung.titel(),
            meter(a.laenge),
            meter(a.hoehe(0.)),
            meter(a.hoehe(a.laenge)),
            meter(steil)
        ));
    }
    if let Some(i) = v.stellplaetze.iter().position(|q| q.name == name) {
        let (q, e) = (&v.stellplaetze[i], s.verkehr.stellplaetze.get(i)?);
        return Some(format!(
            "{} × {} m · Kante {} m · Gefälle {} %",
            meter(q.breite()),
            meter(q.tiefe),
            meter((e[0][2] + e[1][2]) / 2.),
            meter(q.gefaelle)
        ));
    }
    let q = v.flaechen.iter().find(|q| q.name == name)?;
    Some(format!(
        "{} bei X {} · Y {}",
        q.form.text(),
        meter(q.mitte.x),
        meter(q.mitte.y)
    ))
}
fn gleich(a: &Verkehr, b: &Verkehr, name: &str) -> bool {
    a.strecken.iter().find(|q| q.name == name) == b.strecken.iter().find(|q| q.name == name)
        && a.stellplaetze.iter().find(|q| q.name == name)
            == b.stellplaetze.iter().find(|q| q.name == name)
        && a.flaechen.iter().find(|q| q.name == name) == b.flaechen.iter().find(|q| q.name == name)
}
