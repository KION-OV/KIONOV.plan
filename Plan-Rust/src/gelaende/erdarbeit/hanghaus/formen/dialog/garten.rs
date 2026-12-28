//! LAND-09 · Werkzeug „Freianlagen“: Flächen, Mauern, Zäune, Bäume und
//! Ausstattung zeichnen, beschreiben und prüfen. Jede Bedienung führt einen
//! [`Gartenvorgang`] aus, denselben wie der KI-Agent.
use super::*;
use crate::app::WARNUNG;
use crate::gelaende::erdarbeit::hanghaus::formen::{
    garten::{
        beispiel,
        bilanz::{aenderungen, gebaeude, Bilanz},
        konflikt::{Meldung, Stufe},
        umgebung::Umgebungsbaum,
        vorgang::Gartenvorgang,
        Angabe, Baum, Ding, Dingart, Flaeche, Flaechenart, Garten, Linie, Linienart, Pflanze,
        Schicht, Tor, Wegbelag, Zustand, ECKEN,
    },
    netz::meter,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::gelaende::erdarbeit::hanghaus::formen) enum Neu {
    Flaeche(Flaechenart),
    Linie(Linienart),
    Baum,
    Ding(Dingart),
}
impl Neu {
    fn titel(self) -> &'static str {
        match self {
            Self::Flaeche(a) => a.titel(),
            Self::Linie(a) => a.titel(),
            Self::Baum => "Baum",
            Self::Ding(a) => a.titel(),
        }
    }
    fn hilfe(self) -> &'static str {
        match self {
            Self::Flaeche(_) => {
                "Die Ecken nacheinander anklicken. Vorhandene Ecken und die Grenze rasten ein."
            }
            Self::Linie(_) => "Die Achse vom Anfang bis zum Ende klicken.",
            Self::Baum => "Zuerst die Art eintragen, dann die Mitte des Stamms anklicken.",
            Self::Ding(_) => "Zuerst den Baustoff eintragen, dann den Standort anklicken.",
        }
    }
    /// So viele Punkte braucht das Teil. `None` setzt es mit dem ersten Klick.
    fn punkte(self) -> Option<usize> {
        match self {
            Self::Flaeche(_) => Some(3),
            Self::Linie(_) => Some(2),
            Self::Baum | Self::Ding(_) => None,
        }
    }
}
/// Ein Teil des Gartens in Bearbeitung.
#[derive(Clone, PartialEq)]
enum Stueck {
    Flaeche(Flaeche),
    Belag(Wegbelag),
    Linie(Linie),
    Baum(Baum),
    Ding(Ding),
}
/// Angaben, die noch nicht vollständig sind, bleiben hier stehen. Übernommen
/// wird erst, was die Prüfung besteht.
struct Entwurf {
    /// Stand im Garten, aus dem der Entwurf entstanden ist.
    basis: Stueck,
    teil: Stueck,
    name: String,
    offen: String,
}
pub(in crate::gelaende::erdarbeit::hanghaus::formen) struct Leiste {
    gebaeude: Vec<Vec<Pt>>,
    pub gewaehlt: Option<String>,
    /// Was gerade gezeichnet wird, mit den bisherigen Punkten.
    pub neu: Option<(Neu, Vec<Pt>)>,
    /// Baustoff oder Art des neuen Teils.
    pub stoff: String,
    breite: f64,
    tiefe: f64,
    hoehe: f64,
    weg: Pt,
    entwurf: Option<Entwurf>,
    stand: Option<Forms>,
    pub bilanz: Bilanz,
    pub meldungen: Vec<Meldung>,
    umgebung: Vec<Umgebungsbaum>,
}
impl Leiste {
    pub(super) fn neu(p: &Plan) -> Self {
        Self {
            gebaeude: gebaeude(&p.book),
            gewaehlt: None,
            neu: None,
            stoff: String::new(),
            breite: 1.,
            tiefe: 0.5,
            hoehe: 1.,
            weg: Pt::default(),
            entwurf: None,
            stand: None,
            bilanz: Bilanz::default(),
            meldungen: vec![],
            umgebung: vec![],
        }
    }
}

const HANG: &str = include_str!("../../../../../../Test/LAND-05/Hanggrundstueck.csv");
impl Plan {
    /// Bilder der Fensterprobe am synthetischen Garten: Übersicht in 3D,
    /// Lageplan, Konflikt nach dem Verschieben und Prüfansicht.
    pub(crate) fn garten_zeigen(&mut self, ix: usize) {
        let land = Terrain::parse(HANG, "Synthetisches Prüfgrundstück".into()).expect("Prüffall");
        self.book.site = Site {
            land: Some(land),
            datum: 100.64,
            show_land: true,
            ..Default::default()
        };
        self.open_terrain_tools();
        let Some(e) = &mut self.land_tools else {
            return;
        };
        assert!(e.wege_tun(&beispiel::wege()), "{}", e.hint);
        e.recalc();
        assert!(e.garten_tun(&beispiel::vorgaenge()), "{}", e.hint);
        e.recalc();
        if ix > 1 {
            // Der Garten gehört zum Projekt, geändert wird nur die Terrasse.
            self.book.site = e.current.site.clone();
            self.land_tools = None;
            self.open_terrain_tools();
        }
        let Some(e) = &mut self.land_tools else {
            return;
        };
        if ix > 1 {
            assert!(e.garten_tun(&[beispiel::verschieben()]), "{}", e.hint);
            e.recalc();
        }
        e.walls.clear();
        e.garten.gebaeude.clear();
        e.netz.meldung.clear();
        e.tool = Tool::Garten;
        e.garten_rechnen();
        e.garten.gewaehlt = Some(["Terrasse Süd", "Terrasse Süd", "Linde", "Linde"][ix].into());
        e.netz.lageplan = ix > 0;
        e.review = ix == 3;
    }
}

fn farbe(s: Stufe) -> egui::Color32 {
    match s {
        Stufe::Hinweis => SUB,
        Stufe::Offen => WARNUNG,
        Stufe::Konflikt => RED,
    }
}
fn meldung_zeigen(ui: &mut Ui, m: &Meldung) {
    ui.colored_label(farbe(m.stufe), &m.text);
    ui.small(&m.hilfe);
}
fn textfeld(ui: &mut Ui, titel: &str, text: &mut String) {
    ui.horizontal(|ui| {
        ui.label(titel);
        ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY));
    });
}
/// Wert mit Häkchen und Quelle. Ohne Quelle gilt er nicht.
fn angabe(ui: &mut Ui, titel: &str, a: &mut Option<Angabe>, bis: f64, einheit: &str) {
    let mut da = a.is_some();
    if ui.checkbox(&mut da, titel).changed() {
        *a = da.then(|| Angabe {
            wert: 0.,
            quelle: String::new(),
        });
    }
    if let Some(a) = a {
        ui.push_id(titel, |ui| {
            number(ui, "Wert", &mut a.wert, 0., bis, einheit);
            textfeld(ui, "Quelle", &mut a.quelle);
        });
    }
}
fn schichten(ui: &mut Ui, v: &mut Vec<Schicht>) {
    ui.strong("Aufbau von oben nach unten");
    let mut weg = None;
    for (i, s) in v.iter_mut().enumerate() {
        ui.push_id(("Schicht", i), |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut s.baustoff)
                        .desired_width(150.)
                        .hint_text("Baustoff"),
                );
                ui.add(
                    egui::DragValue::new(&mut s.dicke)
                        .range(0.001..=3.)
                        .speed(0.005)
                        .max_decimals(3)
                        .suffix(" m"),
                );
                if ui.button("−").on_hover_text("Schicht entfernen").clicked() {
                    weg = Some(i);
                }
            });
        });
    }
    if let Some(i) = weg {
        v.remove(i);
    }
    if v.len() < 12 && ui.button("Schicht ergänzen").clicked() {
        v.push(Schicht {
            id: 0,
            baustoff: String::new(),
            dicke: 0.1,
        });
    }
}
fn pflanzen(ui: &mut Ui, v: &mut Vec<Pflanze>) {
    ui.strong("Pflanzen");
    let mut weg = None;
    for (i, p) in v.iter_mut().enumerate() {
        ui.push_id(("Pflanze", i), |ui| {
            textfeld(ui, "Art", &mut p.art);
            textfeld(ui, "Größe", &mut p.groesse);
            let mut fest = p.stueck.is_some();
            if ui.checkbox(&mut fest, "Feste Stückzahl").changed() {
                p.stueck = fest.then_some(1);
                p.dichte = None;
            }
            match &mut p.stueck {
                Some(n) => {
                    ui.add(egui::DragValue::new(n).range(1..=100_000).suffix(" Stück"));
                }
                None => angabe(ui, "Stück je m²", &mut p.dichte, 500., ""),
            }
            if ui.button("Pflanze entfernen").clicked() {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        v.remove(i);
    }
    if v.len() < 40 && ui.button("Pflanze ergänzen").clicked() {
        v.push(Pflanze {
            id: 0,
            art: String::new(),
            groesse: String::new(),
            stueck: None,
            dichte: None,
        });
    }
}
fn punkte(ui: &mut Ui, v: &mut [Pt]) {
    egui::CollapsingHeader::new(format!("{} Punkte", v.len()))
        .id_salt("Gartenpunkte")
        .show(ui, |ui| {
            for (i, p) in v.iter_mut().enumerate() {
                xy(ui, p, &(i + 1).to_string());
            }
        });
}
fn tore(ui: &mut Ui, v: &mut Vec<Tor>) {
    ui.strong("Tore");
    let mut weg = None;
    for (i, t) in v.iter_mut().enumerate() {
        ui.push_id(("Tor", i), |ui| {
            number(ui, "Ab dem Anfang", &mut t.ab, 0., 1e4, " m");
            number(ui, "Breite", &mut t.breite, 0.3, 15., " m");
            number(ui, "Höhe", &mut t.hoehe, 0.1, 6., " m");
            textfeld(ui, "Baustoff", &mut t.baustoff);
            if ui.button("Tor entfernen").clicked() {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        v.remove(i);
    }
    if v.len() < 20 && ui.button("Tor ergänzen").clicked() {
        v.push(Tor {
            id: 0,
            ab: 0.5,
            breite: 1.,
            hoehe: 1.,
            baustoff: String::new(),
        });
    }
}
fn glatt(t: &mut String) {
    *t = t.trim().into();
}
fn quelle_glatt(a: &mut Option<Angabe>) {
    if let Some(a) = a {
        glatt(&mut a.quelle);
    }
}
impl Stueck {
    fn aus(g: &Garten, name: &str) -> Option<Self> {
        let a = g.flaechen.iter().find(|t| t.name == name);
        let b = g.belaege.iter().find(|t| t.weg == name);
        let c = g.linien.iter().find(|t| t.name == name);
        let d = g.baeume.iter().find(|t| t.name == name);
        let e = g.dinge.iter().find(|t| t.name == name);
        a.map(|t| Self::Flaeche(t.clone()))
            .or_else(|| b.map(|t| Self::Belag(t.clone())))
            .or_else(|| c.map(|t| Self::Linie(t.clone())))
            .or_else(|| d.map(|t| Self::Baum(t.clone())))
            .or_else(|| e.map(|t| Self::Ding(t.clone())))
    }
    fn titel(&self) -> &'static str {
        match self {
            Self::Flaeche(t) => t.art.titel(),
            Self::Belag(_) => "Aufbau",
            Self::Linie(t) => t.art.titel(),
            Self::Baum(_) => "Baum",
            Self::Ding(t) => t.art.titel(),
        }
    }
    fn zustand(&mut self) -> &mut Zustand {
        match self {
            Self::Flaeche(t) => &mut t.zustand,
            Self::Belag(t) => &mut t.zustand,
            Self::Linie(t) => &mut t.zustand,
            Self::Baum(t) => &mut t.zustand,
            Self::Ding(t) => &mut t.zustand,
        }
    }
    /// Vorgang mit bereinigten Texten. Beim Tippen steht oft noch ein
    /// Leerzeichen am Ende.
    fn setzen(&self) -> Gartenvorgang {
        let schichten = |v: &mut Vec<Schicht>| v.iter_mut().for_each(|s| glatt(&mut s.baustoff));
        match self.clone() {
            Self::Flaeche(mut t) => {
                schichten(&mut t.schichten);
                quelle_glatt(&mut t.versiegelung);
                glatt(&mut t.pflege);
                for p in &mut t.pflanzen {
                    glatt(&mut p.art);
                    glatt(&mut p.groesse);
                    quelle_glatt(&mut p.dichte);
                }
                Gartenvorgang::FlaecheSetzen { flaeche: t }
            }
            Self::Belag(mut t) => {
                schichten(&mut t.schichten);
                quelle_glatt(&mut t.versiegelung);
                Gartenvorgang::BelagSetzen { belag: t }
            }
            Self::Linie(mut t) => {
                glatt(&mut t.baustoff);
                quelle_glatt(&mut t.versiegelung);
                t.tore.iter_mut().for_each(|q| glatt(&mut q.baustoff));
                Gartenvorgang::LinieSetzen { linie: t }
            }
            Self::Baum(mut t) => {
                glatt(&mut t.art);
                glatt(&mut t.groesse);
                for a in [&mut t.krone, &mut t.wurzel, &mut t.schutz] {
                    quelle_glatt(a);
                }
                Gartenvorgang::BaumSetzen { baum: t }
            }
            Self::Ding(mut t) => {
                glatt(&mut t.baustoff);
                Gartenvorgang::DingSetzen { ding: t }
            }
        }
    }
    /// Neu vergebene Kennungen in den Entwurf holen.
    fn nummern_von(&mut self, neu: &Self) {
        let schichten = |a: &mut [Schicht], b: &[Schicht]| {
            a.iter_mut().zip(b).for_each(|(a, b)| a.id = b.id);
        };
        match (self, neu) {
            (Self::Flaeche(a), Self::Flaeche(b)) => {
                schichten(&mut a.schichten, &b.schichten);
                let v = a.pflanzen.iter_mut().zip(&b.pflanzen);
                v.for_each(|(a, b)| a.id = b.id);
            }
            (Self::Belag(a), Self::Belag(b)) => schichten(&mut a.schichten, &b.schichten),
            (Self::Linie(a), Self::Linie(b)) => {
                a.tore.iter_mut().zip(&b.tore).for_each(|(a, b)| a.id = b.id);
            }
            _ => {}
        }
    }
    fn zeigen(&mut self, ui: &mut Ui) {
        let z = self.zustand();
        ui.horizontal_wrapped(|ui| {
            for neu in Zustand::ALLE {
                ui.selectable_value(z, neu, neu.titel());
            }
        });
        match self {
            Self::Flaeche(t) => {
                ui.horizontal_wrapped(|ui| {
                    for art in Flaechenart::ALLE {
                        ui.selectable_value(&mut t.art, art, art.titel());
                    }
                });
                schichten(ui, &mut t.schichten);
                angabe(ui, "Versiegelungsgrad", &mut t.versiegelung, 100., " %");
                if t.art.pflege() {
                    textfeld(ui, "Pflege", &mut t.pflege);
                    pflanzen(ui, &mut t.pflanzen);
                }
                punkte(ui, &mut t.ring);
            }
            Self::Belag(t) => {
                ui.small("Lage und Breite stehen unter „Wege & Zufahrt“.");
                schichten(ui, &mut t.schichten);
                angabe(ui, "Versiegelungsgrad", &mut t.versiegelung, 100., " %");
            }
            Self::Linie(t) => {
                number(ui, "Höhe", &mut t.hoehe, 0.1, 6., " m");
                number(ui, "Dicke", &mut t.dicke, 0.01, 1.5, " m");
                textfeld(ui, "Baustoff", &mut t.baustoff);
                if t.art == Linienart::Mauer {
                    angabe(ui, "Versiegelungsgrad", &mut t.versiegelung, 100., " %");
                    ui.small("Die Bemessung gehört zum Tragwerk.");
                }
                tore(ui, &mut t.tore);
                punkte(ui, &mut t.punkte);
            }
            Self::Baum(t) => {
                textfeld(ui, "Art", &mut t.art);
                textfeld(ui, "Größe", &mut t.groesse);
                xy(ui, &mut t.ort, "Stamm");
                let mut da = t.hoehe.is_some();
                if ui.checkbox(&mut da, "Höhe bekannt").changed() {
                    t.hoehe = da.then_some(1.);
                }
                if let Some(h) = &mut t.hoehe {
                    number(ui, "Höhe", h, 0.2, 80., " m");
                }
                angabe(ui, "Durchmesser der Krone", &mut t.krone, 60., " m");
                angabe(ui, "Radius des Wurzelbereichs", &mut t.wurzel, 60., " m");
                angabe(ui, "Schutzabstand zum Stamm", &mut t.schutz, 60., " m");
                if let Some(h) = &t.umgebung {
                    ui.small(format!("Übernommen aus der Ebene „{}“.", h.ebene));
                }
            }
            Self::Ding(t) => {
                xy(ui, &mut t.ort, "Mitte");
                number(ui, "Breite", &mut t.breite, 0.02, 20., " m");
                number(ui, "Tiefe", &mut t.tiefe, 0.02, 20., " m");
                number(ui, "Höhe", &mut t.hoehe, 0.02, 20., " m");
                number(ui, "Drehung", &mut t.winkel, -360., 360., " °");
                textfeld(ui, "Baustoff", &mut t.baustoff);
            }
        }
    }
}

impl Editor {
    fn garten_versuchen(&mut self, v: &[Gartenvorgang]) -> R<()> {
        self.netz_ruhig();
        if !self.error.is_empty() {
            return Err("Zuerst die gemeldete Eingabe korrigieren oder zurücknehmen.".into());
        }
        let (forms, _, texte) = self.current.garten_aendern(&self.base, &self.params, v)?;
        self.params = forms;
        self.netz.meldung = match texte.as_slice() {
            [t] => format!("{t}."),
            v => format!("{} Schritte ausgeführt.", v.len()),
        };
        Ok(())
    }
    /// Führt Vorgänge an der Vorschau aus.
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn garten_tun(
        &mut self,
        v: &[Gartenvorgang],
    ) -> bool {
        let ergebnis = self.garten_versuchen(v);
        if let Err(m) = &ergebnis {
            self.hint = m.clone();
        }
        ergebnis.is_ok()
    }
    /// Bilanz und Meldungen zum gezeigten Stand. Gerechnet wird nur nach einer
    /// Änderung.
    pub(super) fn garten_rechnen(&mut self) {
        if !self.error.is_empty() || self.garten.stand.as_ref() == Some(&self.params) {
            return;
        }
        let g = &mut self.garten;
        g.stand = Some(self.params.clone());
        g.bilanz = self.current.garten_bilanz(&g.gebaeude);
        g.meldungen = self.current.garten_pruefen(&g.bilanz);
        g.umgebung = self.current.umgebungsbaeume();
        let da = self.current.garten();
        let da = |n: &String| da.is_some_and(|g| g.namen().any(|m| m == n));
        if !g.gewaehlt.as_ref().is_some_and(da) {
            g.gewaehlt = None;
            g.entwurf = None;
        }
    }
    /// Klick ins Modell: Punkt des neuen Teils oder Auswahl.
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn garten_klick(&mut self, p: Pt) {
        if self.garten.neu.is_none() {
            self.garten.gewaehlt = self.garten_unter(p);
            return;
        }
        let p = self.garten_ort(p);
        let Some((art, pts)) = &mut self.garten.neu else {
            return;
        };
        if pts.len() < ECKEN && pts.last().is_none_or(|q| q.dist(p) > 0.1) {
            pts.push(p);
        }
        if art.punkte().is_none() {
            self.garten_fertig();
        }
    }
    /// Teil unter dem Klick, das kleinste zuerst.
    fn garten_unter(&self, p: Pt) -> Option<String> {
        let g = self.current.garten()?;
        let baum = g.baeume.iter().find(|b| b.ort.dist(p) < 0.5);
        if let Some(b) = baum {
            return Some(b.name.clone());
        }
        let ding = g
            .dinge
            .iter()
            .find(|d| d.ort.dist(p) < 0.25 || terrain::inside(p, &d.ecken()));
        if let Some(d) = ding {
            return Some(d.name.clone());
        }
        let nah = |l: &&Linie| {
            l.punkte.windows(2).any(|w| {
                let (d, q) = (w[1] - w[0], p - w[0]);
                let u = (q.x * d.x + q.y * d.y) / (d.x * d.x + d.y * d.y).max(1e-12);
                p.dist(w[0] + d * u.clamp(0., 1.)) < l.dicke / 2. + 0.2
            })
        };
        if let Some(l) = g.linien.iter().find(nah) {
            return Some(l.name.clone());
        }
        let felder = self.garten.bilanz.felder.iter().filter(|f| f.id > 0);
        let mut felder = felder.filter(|f| {
            let mut v = crate::ausbau::geometrie::dreiecke(&f.netto).into_iter();
            v.any(|d| terrain::inside(p, &d))
        });
        felder.next().map(|f| f.name.clone())
    }
    /// Ecken des Gartens fangen den Klick ein, sonst wie bei den Wegen.
    fn garten_ort(&self, p: Pt) -> Pt {
        let g = self.current.garten();
        let ecken = g.iter().flat_map(|g| {
            let a = g.flaechen.iter().flat_map(|f| &f.ring);
            a.chain(g.linien.iter().flat_map(|l| &l.punkte))
        });
        ecken
            .copied()
            .filter(|q| q.dist(p) < 0.2)
            .min_by(|a, b| a.dist(p).total_cmp(&b.dist(p)))
            .unwrap_or_else(|| self.weg_ort(p))
    }
    fn garten_name(&self, titel: &str) -> String {
        let g = self.params.garten.as_deref();
        let w = self.params.verkehr.as_deref();
        let belegt = |n: &str| {
            g.is_some_and(|g| g.namen().any(|m| m.eq_ignore_ascii_case(n)))
                || w.is_some_and(|w| w.namen().any(|m| m.eq_ignore_ascii_case(n)))
        };
        std::iter::once(titel.to_owned())
            .chain((2..).map(|k| format!("{titel} {k}")))
            .find(|n| !belegt(n))
            .unwrap()
    }
    fn garten_fertig(&mut self) {
        let Some((art, pts)) = self.garten.neu.clone() else {
            return;
        };
        let name = self.garten_name(art.titel());
        let stoff = self.garten.stoff.trim().to_owned();
        if stoff.is_empty() && !matches!(art, Neu::Flaeche(_)) {
            let was = if art == Neu::Baum {
                "die Art"
            } else {
                "den Baustoff"
            };
            self.hint = format!("Zuerst {was} eintragen. Danach noch einmal setzen.");
            if art.punkte().is_none() {
                if let Some((_, pts)) = &mut self.garten.neu {
                    pts.clear();
                }
            }
            return;
        }
        let (breite, tiefe, hoehe) = (self.garten.breite, self.garten.tiefe, self.garten.hoehe);
        let zustand = Zustand::Planung;
        let teil = match art {
            Neu::Flaeche(art) => Stueck::Flaeche(Flaeche {
                id: 0,
                name: name.clone(),
                art,
                zustand,
                ring: pts,
                schichten: vec![],
                versiegelung: None,
                pflege: String::new(),
                pflanzen: vec![],
            }),
            Neu::Linie(art) => Stueck::Linie(Linie {
                id: 0,
                name: name.clone(),
                art,
                zustand,
                punkte: pts,
                hoehe,
                dicke: tiefe,
                baustoff: stoff,
                versiegelung: None,
                tore: vec![],
            }),
            Neu::Baum => Stueck::Baum(Baum {
                id: 0,
                name: name.clone(),
                art: stoff,
                groesse: String::new(),
                zustand,
                ort: pts[0],
                hoehe: None,
                krone: None,
                wurzel: None,
                schutz: None,
                umgebung: None,
            }),
            Neu::Ding(art) => Stueck::Ding(Ding {
                id: 0,
                name: name.clone(),
                art,
                zustand,
                ort: pts[0],
                winkel: 0.,
                breite,
                tiefe,
                hoehe,
                baustoff: stoff,
            }),
        };
        if self.garten_tun(&[teil.setzen()]) {
            self.garten.gewaehlt = Some(name);
            self.garten.neu = None;
        } else if art.punkte().is_none() {
            // Neu ansetzen, die Meldung nennt den Grund.
            if let Some((_, pts)) = &mut self.garten.neu {
                pts.clear();
            }
        }
    }
    pub(super) fn garten_controls(&mut self, ui: &mut Ui) {
        self.garten_rechnen();
        ui.label(bold("Garten und Freianlagen", 19.));
        self.garten_zeichnen_panel(ui);
        self.garten_teile_panel(ui);
        self.garten_umgebung_panel(ui);
        self.garten_auswertung(ui);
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
    fn garten_zeichnen_panel(&mut self, ui: &mut Ui) {
        let Some((art, pts)) = self.garten.neu.clone() else {
            ui.horizontal_wrapped(|ui| {
                for (art, name) in [
                    (Neu::Flaeche(Flaechenart::Terrasse), "Terrasse zeichnen"),
                    (Neu::Flaeche(Flaechenart::Belag), "Belag zeichnen"),
                    (Neu::Flaeche(Flaechenart::Pflanzflaeche), "Pflanzfläche zeichnen"),
                    (Neu::Flaeche(Flaechenart::Rasen), "Rasen zeichnen"),
                    (Neu::Linie(Linienart::Mauer), "Mauer zeichnen"),
                    (Neu::Linie(Linienart::Zaun), "Zaun zeichnen"),
                    (Neu::Baum, "Baum setzen"),
                    (Neu::Ding(Dingart::Leuchte), "Leuchte setzen"),
                    (Neu::Ding(Dingart::Ausstattung), "Ausstattung setzen"),
                ] {
                    if ui.button(name).clicked() {
                        let g = &mut self.garten;
                        (g.breite, g.tiefe, g.hoehe) = match art {
                            Neu::Linie(Linienart::Mauer) => (1., 0.25, 1.),
                            Neu::Linie(Linienart::Zaun) => (1., 0.05, 1.2),
                            Neu::Ding(Dingart::Leuchte) => (0.15, 0.15, 0.9),
                            _ => (1., 0.5, 0.5),
                        };
                        g.stoff.clear();
                        g.neu = Some((art, vec![]));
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
        let g = &mut self.garten;
        match art {
            Neu::Flaeche(_) => {}
            Neu::Baum => textfeld(ui, "Art", &mut g.stoff),
            Neu::Linie(_) => {
                textfeld(ui, "Baustoff", &mut g.stoff);
                number(ui, "Höhe", &mut g.hoehe, 0.1, 6., " m");
                number(ui, "Dicke", &mut g.tiefe, 0.01, 1.5, " m");
            }
            Neu::Ding(_) => {
                textfeld(ui, "Baustoff", &mut g.stoff);
                number(ui, "Breite", &mut g.breite, 0.02, 20., " m");
                number(ui, "Tiefe", &mut g.tiefe, 0.02, 20., " m");
                number(ui, "Höhe", &mut g.hoehe, 0.02, 20., " m");
            }
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(n) = art.punkte() {
                if ui
                    .add_enabled(pts.len() >= n, egui::Button::new("Teil anlegen"))
                    .clicked()
                {
                    self.garten_fertig();
                }
                if ui
                    .add_enabled(!pts.is_empty(), egui::Button::new("Letzten Punkt entfernen"))
                    .clicked()
                {
                    if let Some((_, pts)) = &mut self.garten.neu {
                        pts.pop();
                    }
                }
            }
            if ui.button("Abbrechen").clicked() {
                self.garten.neu = None;
            }
        });
        ui.separator();
    }
    fn garten_teile_panel(&mut self, ui: &mut Ui) {
        let g = self.params.garten.clone().unwrap_or_default();
        let namen = g.namen().map(str::to_owned).collect::<Vec<_>>();
        if namen.is_empty() {
            ui.label("Terrassen, Pflanzflächen, Mauern, Zäune und Bäume eintragen. Flächen, Schichten, Versiegelung und Pflanzliste entstehen beim Zeichnen.");
        }
        for name in namen {
            let Some(teil) = Stueck::aus(&g, &name) else {
                continue;
            };
            let ist = self.garten.gewaehlt.as_ref() == Some(&name);
            let feld = self.garten.bilanz.feld(&name);
            let gross = feld.map_or(String::new(), |f| format!(" · {} m²", meter(f.m2)));
            let titel = format!("{name}   {}{gross}", teil.titel());
            if ui.selectable_label(ist, titel).clicked() {
                self.garten.gewaehlt = (!ist).then(|| name.clone());
                self.garten.entwurf = None;
            }
            let meldungen = self.garten.meldungen.iter();
            for m in meldungen.filter(|m| m.betrifft(&name)) {
                if ist {
                    meldung_zeigen(ui, m);
                } else if m.stufe == Stufe::Konflikt {
                    ui.colored_label(RED, "Konflikt");
                    break;
                }
            }
            if ist {
                self.garten_teil_panel(ui, &name, teil);
                ui.separator();
            }
        }
        // Wege und Stellplätze ohne Aufbau.
        let v = self.params.verkehr.as_deref();
        let strecken = v.into_iter().flat_map(|v| v.strecken.iter().map(|s| &s.name));
        let platz = v.into_iter().flat_map(|v| v.stellplaetze.iter().map(|s| &s.name));
        let ohne = strecken.chain(platz);
        let ohne = ohne.filter(|n| !g.belaege.iter().any(|b| b.weg == **n));
        let ohne = ohne.cloned().collect::<Vec<_>>();
        for weg in ohne {
            if ui.button(format!("Aufbau für „{weg}“ eintragen")).clicked() {
                let teil = Stueck::Belag(Wegbelag {
                    id: 0,
                    weg: weg.clone(),
                    zustand: Zustand::Planung,
                    schichten: vec![],
                    versiegelung: None,
                });
                if self.garten_tun(&[teil.setzen()]) {
                    self.garten.gewaehlt = Some(weg);
                }
            }
        }
    }
    fn garten_teil_panel(&mut self, ui: &mut Ui, name: &str, da: Stueck) {
        let mut e = match self.garten.entwurf.take() {
            Some(e) if e.basis == da => e,
            _ => Entwurf {
                teil: da.clone(),
                basis: da,
                name: name.into(),
                offen: String::new(),
            },
        };
        let beweglich = match &e.basis {
            Stueck::Belag(_) => false,
            Stueck::Baum(b) => b.zustand == Zustand::Planung,
            _ => true,
        };
        if !matches!(e.basis, Stueck::Belag(_)) {
            let feld = ui.horizontal(|ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(&mut e.name).desired_width(f32::INFINITY))
            });
            let neu = e.name.trim().to_owned();
            if feld.inner.lost_focus() && neu != name {
                let v = Gartenvorgang::Umbenennen {
                    name: name.into(),
                    neu: neu.clone(),
                };
                if self.garten_tun(&[v]) {
                    self.garten.gewaehlt = Some(neu);
                    return;
                }
                e.name = name.into();
            }
        }
        let vorher = e.teil.clone();
        e.teil.zeigen(ui);
        if e.teil != vorher {
            match self.garten_versuchen(&[e.teil.setzen()]) {
                Ok(()) => {
                    let g = self.params.garten.as_deref();
                    if let Some(neu) = g.and_then(|g| Stueck::aus(g, name)) {
                        e.teil.nummern_von(&neu);
                        e.basis = neu;
                    }
                    e.offen.clear();
                }
                Err(m) => e.offen = m,
            }
        }
        if !e.offen.is_empty() {
            ui.colored_label(RED, format!("Noch nicht übernommen. {}", e.offen));
        }
        self.garten.entwurf = Some(e);
        if beweglich {
            xy(ui, &mut self.garten.weg, "Um");
        }
        ui.horizontal_wrapped(|ui| {
            if beweglich && ui.button("Verschieben").clicked() {
                let weg = self.garten.weg;
                self.garten_tun(&[Gartenvorgang::Verschieben {
                    name: name.into(),
                    dx: weg.x,
                    dy: weg.y,
                }]);
            }
            if ui.button("Teil entfernen").clicked() {
                self.garten_tun(&[Gartenvorgang::Entfernen { name: name.into() }]);
            }
        });
    }
    /// Bäume aus der Umgebung als Bestand übernehmen.
    fn garten_umgebung_panel(&mut self, ui: &mut Ui) {
        if self.garten.umgebung.is_empty() || self.garten.neu.is_some() {
            return;
        }
        ui.separator();
        ui.strong("Bäume der Umgebung");
        textfeld(ui, "Art", &mut self.garten.stoff);
        let art = self.garten.stoff.trim().to_owned();
        let mut nimm = None;
        for b in self.garten.umgebung.iter().take(10) {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{} {} · X {} · Y {}",
                    b.ebene,
                    b.nummer,
                    meter(b.ort.x),
                    meter(b.ort.y)
                ));
                if ui
                    .add_enabled(!art.is_empty(), egui::Button::new("Übernehmen"))
                    .on_disabled_hover_text("Zuerst die Art eintragen.")
                    .clicked()
                {
                    nimm = Some((b.ebene.clone(), b.nummer));
                }
            });
        }
        let weitere = self.garten.umgebung.len().saturating_sub(10);
        if weitere > 0 {
            ui.small(format!("{weitere} weitere Bäume erscheinen nach und nach."));
        }
        if let Some((ebene, nummer)) = nimm {
            let name = self.garten_name("Baum");
            let v = Gartenvorgang::BaumUebernehmen {
                ebene,
                nummer,
                name: name.clone(),
                art,
            };
            if self.garten_tun(&[v]) {
                self.garten.gewaehlt = Some(name);
            }
        }
    }
    fn garten_auswertung(&self, ui: &mut Ui) {
        let Some(g) = self.current.garten() else {
            return;
        };
        let b = &self.garten.bilanz;
        ui.separator();
        ui.label(bold("Auswertung", 16.));
        egui::Grid::new("Gartenbilanz")
            .striped(true)
            .spacing(vec2(12., 5.))
            .show(ui, |ui| {
                for (titel, wert) in [
                    ("Grundstück", b.grundstueck),
                    ("Pflegefläche", b.pflege()),
                    ("Versiegelt, soweit angegeben", b.versiegelt()),
                    ("Versiegelungsgrad offen", b.versiegelung_offen()),
                    ("Davon ohne Fläche", b.ohne),
                ] {
                    ui.label(titel);
                    ui.label(format!("{} m²", meter(wert)));
                    ui.end_row();
                }
            });
        egui::CollapsingHeader::new("Pflanzliste")
            .default_open(false)
            .show(ui, |ui| {
                for p in b.pflanzliste(g) {
                    let n = p.stueck.map_or("offen".into(), |n| format!("{n} Stück"));
                    ui.label(format!("{} · {} · {n}", p.art, p.ort));
                }
            });
        let konflikte = self.garten.meldungen.iter();
        let konflikte = konflikte.filter(|m| m.stufe == Stufe::Konflikt);
        for m in konflikte {
            meldung_zeigen(ui, m);
        }
        let offen = self.garten.meldungen.iter();
        let offen = offen.filter(|m| m.stufe != Stufe::Konflikt);
        let offen = offen.collect::<Vec<_>>();
        if !offen.is_empty() {
            egui::CollapsingHeader::new(format!("Offene Angaben und Hinweise ({})", offen.len()))
                .id_salt("Gartenhinweise")
                .show(ui, |ui| {
                    for m in offen {
                        meldung_zeigen(ui, m);
                    }
                });
        }
    }
    /// Zeilen für „Änderungen prüfen“.
    pub(super) fn garten_aenderungen(&self) -> Vec<(String, Option<String>, Option<String>)> {
        if self.original.garten.is_none() && self.params.garten.is_none() {
            return vec![];
        }
        let leer = Garten::default();
        let stand = |s: &Study| {
            let b = s.garten_bilanz(&self.garten.gebaeude);
            b.beschreiben(s.garten().unwrap_or(&leer))
        };
        aenderungen(stand(&self.before), stand(&self.current))
    }
}
