//! LAND-11 · Werkzeug „Oberflächenwasser“: Fließwege, Einzugsgebiete, Senken
//! und Anlagen, jeweils vorher und nachher. Jede Bedienung führt einen
//! [`Wasservorgang`] aus, denselben wie der KI-Agent.
use super::{wege::farbe, *};
use crate::gelaende::erdarbeit::hanghaus::{
    self,
    formen::{
        netz::meter,
        verkehr::{beispiel, pruefung::Urteil},
        wasser::{
            fluss::Ziel,
            urteil::{gegenueber, Meldung, GRENZEN},
            vorgang::Wasservorgang,
            Abgabe, Anlage, Bauform, Belag, Ereignis, Stand, Umgebung, KLEIN,
        },
    },
};
use std::sync::Arc;

type Spur = (Vec<V>, Ziel);
const LINIEN: usize = 40;
const TROPFEN: usize = 8;

/// Berechneter Stand mit den Fließwegen für das Bild.
pub(in crate::gelaende::erdarbeit::hanghaus::formen) struct Bild {
    pub stand: Arc<Stand>,
    pub linien: Vec<Spur>,
}
impl Bild {
    fn neu(site: &Site, umgebung: &Umgebung) -> R<Self> {
        let stand = Stand::von(site, &umgebung.gebaeude)?;
        // Die größten Teilflächen zeigen, wohin das Wasser vor allem läuft.
        let mut stuecke = stand.lauf.stuecke.iter().collect::<Vec<_>>();
        stuecke.retain(|s| s.flaeche > KLEIN && !s.eigen);
        stuecke.sort_by(|a, b| b.flaeche.total_cmp(&a.flaeche));
        let mut linien: Vec<Spur> = vec![];
        for s in stuecke {
            let n = s.ecken.len() as f64;
            let m = s
                .ecken
                .iter()
                .fold(Pt::default(), |m, q| m + Pt::new(q[0], q[1]) * (1. / n));
            // Abstand zu vorhandenen Linien, sonst liegen alle beieinander.
            let nah = |l: &Spur| {
                l.0.first()
                    .is_some_and(|q| Pt::new(q[0], q[1]).dist(m) < 0.8)
            };
            if linien.len() == LINIEN {
                break;
            }
            if linien.iter().any(nah) {
                continue;
            }
            linien.extend(stand.lauf.verlauf(m).filter(|l| l.0.len() > 1));
        }
        Ok(Self { stand, linien })
    }
}
pub(in crate::gelaende::erdarbeit::hanghaus::formen) struct Leiste {
    pub umgebung: Umgebung,
    stand: Option<Forms>,
    pub vorher: Option<Bild>,
    pub nachher: Option<Bild>,
    meldungen: Vec<Meldung>,
    fehler: String,
    pub gewaehlt: Option<String>,
    /// Was gerade gezeichnet wird, mit den bisherigen Punkten.
    pub neu: Option<(Bauform, Vec<Pt>)>,
    name: String,
    /// Angeklickte Orte, deren Fließweg gezeigt wird.
    pub tropfen: Vec<Pt>,
    ereignis: usize,
    /// Eingaben für Abflussbeiwerte vor der Übernahme: Wert und Quelle.
    beiwerte: BTreeMap<Belag, [String; 2]>,
}
impl Leiste {
    pub(super) fn neu(p: &Plan) -> Self {
        Self {
            umgebung: Umgebung::aus(&p.book),
            stand: None,
            vorher: None,
            nachher: None,
            meldungen: vec![],
            fehler: String::new(),
            gewaehlt: None,
            neu: None,
            name: String::new(),
            tropfen: vec![],
            ereignis: 0,
            beiwerte: BTreeMap::new(),
        }
    }
}
impl Plan {
    /// Bilder der Fensterprobe am synthetischen Hanghaus: Fließwege mit Mulde
    /// und die Prüfansicht. Regen und Beiwerte sind Rechenbeispiele.
    pub(crate) fn wasser_zeigen(&mut self, ix: usize) {
        self.hang_zeigen(0);
        let (_, book) = hanghaus::project().expect("Hanghaus");
        let Some(e) = &mut self.land_tools else {
            return;
        };
        e.wasser.umgebung = Umgebung::aus(&book);
        e.wasser.umgebung.regen = vec![Ereignis {
            name: "Rechenbeispiel".into(),
            spende: 300.,
            dauer: 10.,
            quelle: "Rechenbeispiel, kein Bemessungswert".into(),
        }];
        e.wege_tun(&beispiel::vorgaenge(true));
        e.recalc();
        e.tool = Tool::Wasser;
        let beiwert = |belag, wert| Wasservorgang::BeiwertSetzen {
            belag,
            wert,
            quelle: "Rechenbeispiel, kein Bemessungswert".into(),
        };
        let mut v = vec![Wasservorgang::AnlageSetzen {
            name: "Mulde Garten".into(),
            art: Bauform::Mulde,
            punkte: vec![[2., 13.], [8., 13.], [8., 15.], [2., 15.]],
            abgabe: Some(Abgabe::Versickerung {}),
        }];
        v.extend([
            beiwert(Belag::Zufahrt, 0.9),
            beiwert(Belag::Weg, 0.7),
            beiwert(Belag::Stellplatz, 0.7),
            beiwert(Belag::Terrasse, 0.8),
            beiwert(Belag::Gruen, 0.2),
        ]);
        e.wasser_tun(&v);
        e.recalc();
        e.wasser_rechnen();
        e.wasser.gewaehlt = Some("Mulde Garten".into());
        e.review = ix == 1;
    }
}

impl Editor {
    /// Führt Vorgänge an der Vorschau aus.
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn wasser_tun(
        &mut self,
        v: &[Wasservorgang],
    ) -> bool {
        self.netz_ruhig();
        if !self.error.is_empty() {
            self.hint = "Zuerst die gemeldete Eingabe korrigieren oder zurücknehmen.".into();
            return false;
        }
        match self.current.wasser_aendern(&self.base, &self.params, v) {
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
    /// Fließwege zum gezeigten Stand. Gerechnet wird nur nach einer Änderung.
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn wasser_rechnen(&mut self) {
        let w = &mut self.wasser;
        if !self.error.is_empty() || w.stand.as_ref() == Some(&self.params) {
            return;
        }
        w.stand = Some(self.params.clone());
        w.fehler.clear();
        if w.vorher.is_none() {
            match Bild::neu(&self.before.site, &w.umgebung) {
                Ok(b) => w.vorher = Some(b),
                Err(e) => w.fehler = format!("Ausgangsstand · {e}"),
            }
        }
        w.nachher = match Bild::neu(&self.current.site, &w.umgebung) {
            Ok(b) => Some(b),
            Err(e) => {
                w.fehler = e;
                None
            }
        };
        let regen = &w.umgebung.regen;
        w.meldungen = w
            .nachher
            .as_ref()
            .map_or(vec![], |b| b.stand.meldungen(regen));
        let namen = |f: &Forms, n: &String| {
            let w = f.wasser.as_ref();
            w.is_some_and(|w| w.anlagen.iter().any(|a| a.name == *n))
        };
        if w.gewaehlt.as_ref().is_some_and(|n| !namen(&self.params, n)) {
            w.gewaehlt = None;
        }
    }
    /// Für „Änderungen prüfen“ nur, wenn Wasser im Projekt eine Rolle spielt.
    pub(super) fn wasser_vergleichen(&mut self) {
        use hang::Art;
        let oeffnungen = self.params.hang.iter().flat_map(|h| &h.anschluesse);
        let mut oeffnungen =
            oeffnungen.filter(|a| matches!(a.art, Art::Eingang | Art::Keller | Art::Lichtschacht));
        if self.params.wasser.is_some()
            || self.original.wasser.is_some()
            || oeffnungen.next().is_some()
        {
            self.wasser_rechnen();
        }
    }
    /// Klick ins Modell: Punkt einer Anlage, Auswahl oder Fließweg ab hier.
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn wasser_klick(&mut self, p: Pt) {
        if self.wasser.neu.is_none() {
            let anlagen = self.params.wasser.iter().flat_map(|w| &w.anlagen);
            let da = anlagen
                .into_iter()
                .find(|a| match a.punkte.as_slice() {
                    [a] => a.dist(p) < 0.3,
                    [a, b] => {
                        let d = *b - *a;
                        let s = ((p - *a).x * d.x + (p - *a).y * d.y) / (d.x * d.x + d.y * d.y);
                        p.dist(*a + d * s.clamp(0., 1.)) < 0.3
                    }
                    ring => terrain::inside(p, ring),
                })
                .map(|a| a.name.clone());
            if da.is_some() {
                self.wasser.gewaehlt = da;
                return;
            }
            let v = &mut self.wasser.tropfen;
            if v.len() == TROPFEN {
                v.remove(0);
            }
            v.push(p);
            return;
        }
        let p = self.weg_ort(p);
        let Some((art, pts)) = &mut self.wasser.neu else {
            return;
        };
        if pts.len() < art.punkte().1 && pts.last().is_none_or(|q| q.dist(p) > 0.05) {
            pts.push(p);
        }
        if art.punkte().1 < 3 && pts.len() == art.punkte().1 {
            self.anlage_fertig();
        }
    }
    fn anlage_fertig(&mut self) {
        let Some((art, pts)) = self.wasser.neu.clone() else {
            return;
        };
        let name = self.wasser.name.trim().to_owned();
        let belegt = self.params.wasser.as_ref();
        if belegt.is_some_and(|w| w.anlagen.iter().any(|a| a.name == name)) {
            self.hint = format!("Den Namen „{name}“ gibt es schon.");
            return;
        }
        let v = Wasservorgang::AnlageSetzen {
            name: name.clone(),
            art,
            punkte: pts.iter().map(|p| [p.x, p.y]).collect(),
            abgabe: None,
        };
        if self.wasser_tun(&[v]) {
            self.wasser.gewaehlt = Some(name);
            self.wasser.neu = None;
        } else if art.punkte().1 < 3 {
            // Neu ansetzen, die Meldung nennt den Grund.
            if let Some((_, pts)) = &mut self.wasser.neu {
                pts.clear();
            }
        }
    }
    pub(super) fn wasser_controls(&mut self, ui: &mut Ui) {
        self.wasser_rechnen();
        let mut tun = vec![];
        ui.label(bold("Oberflächenwasser", 19.));
        self.anlage_zeichnen(ui);
        if !self.wasser.fehler.is_empty() {
            ui.colored_label(RED, &self.wasser.fehler);
        }
        if !self.hint.is_empty() {
            ui.colored_label(RED, &self.hint);
        }
        if !self.netz.meldung.is_empty() {
            ui.colored_label(TEAL, &self.netz.meldung);
        }
        for m in &self.wasser.meldungen {
            ui.colored_label(farbe(m.urteil), &m.text);
            if let Some(rat) = m.rat {
                ui.indent(("Rat", &m.text), |ui| ui.label(rat));
            }
        }
        ui.separator();
        self.vergleich_panel(ui);
        self.anlagen_panel(ui, &mut tun);
        self.beiwerte_panel(ui, &mut tun);
        if !self.wasser.tropfen.is_empty() && ui.button("Einzelne Fließwege ausblenden").clicked()
        {
            self.wasser.tropfen.clear();
        }
        ui.small(GRENZEN);
        if !tun.is_empty() {
            self.wasser_tun(&tun);
        }
        if self.pending() && ui.button("Zum Projektstand").clicked() {
            self.params = self.original.clone();
        }
    }
    fn anlage_zeichnen(&mut self, ui: &mut Ui) {
        let Some((art, pts)) = self.wasser.neu.clone() else {
            ui.label("Ins Gelände klicken zeigt den Weg des Wassers ab dieser Stelle.");
            ui.horizontal_wrapped(|ui| {
                for art in Bauform::ALLE {
                    if ui.button(format!("{} setzen", art.titel())).clicked() {
                        self.wasser.name = self.freie_anlage(art);
                        self.wasser.neu = Some((art, vec![]));
                        self.hint.clear();
                        self.netz.meldung.clear();
                    }
                }
            });
            ui.separator();
            return;
        };
        ui.label(bold(format!("{} setzen", art.titel()), 15.));
        ui.label(match art {
            Bauform::Ablauf => {
                "Den tiefsten Punkt einer Senke anklicken. Ein Ablauf wirkt nur an seinem Punkt."
            }
            Bauform::Rinne => "Anfang und Ende anklicken, quer zum Fließweg.",
            _ => "Die Ecken der Reihe nach anklicken. Die Höhen im Gelände bleiben, wie sie sind.",
        });
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut self.wasser.name);
        });
        ui.horizontal_wrapped(|ui| {
            if art.punkte().1 > 2
                && ui
                    .add_enabled(pts.len() > 2, egui::Button::new("Anlage übernehmen"))
                    .clicked()
            {
                self.anlage_fertig();
            }
            if ui
                .add_enabled(!pts.is_empty(), egui::Button::new("Letzten Punkt entfernen"))
                .clicked()
            {
                if let Some((_, pts)) = &mut self.wasser.neu {
                    pts.pop();
                }
            }
            if ui.button("Abbrechen").clicked() {
                self.wasser.neu = None;
            }
        });
        ui.separator();
    }
    fn freie_anlage(&self, art: Bauform) -> String {
        let w = self.params.wasser.as_ref();
        let belegt = |n: &str| w.is_some_and(|w| w.anlagen.iter().any(|a| a.name == n));
        std::iter::once(art.titel().to_owned())
            .chain((2..).map(|k| format!("{} {k}", art.titel())))
            .find(|n| !belegt(n))
            .unwrap()
    }
    /// Einzugsgebiete und Wassermengen vorher und nachher.
    fn vergleich_panel(&mut self, ui: &mut Ui) {
        let w = &mut self.wasser;
        let (Some(alt), Some(neu)) = (&w.vorher, &w.nachher) else {
            return;
        };
        tabelle(
            ui,
            "Einzugsgebiete in m²",
            &gegenueber(&alt.stand.flaechen(), &neu.stand.flaechen()),
        );
        let regen = &w.umgebung.regen;
        if regen.is_empty() {
            return;
        }
        w.ereignis = w.ereignis.min(regen.len() - 1);
        let text = |e: &Ereignis| {
            format!(
                "{} l/(s·ha) · {} min",
                meter(e.spende),
                meter(e.dauer)
            )
        };
        ui.strong("Regen");
        egui::ComboBox::from_id_salt("Regenereignis")
            .selected_text(text(&regen[w.ereignis]))
            .width(190.)
            .show_ui(ui, |ui| {
                for (i, e) in regen.iter().enumerate() {
                    ui.selectable_value(&mut w.ereignis, i, format!("{} · {}", text(e), e.name));
                }
            });
        let e = &regen[w.ereignis];
        ui.small(format!("{} · {}", e.name, e.quelle));
        if let Ok(n) = neu.stand.volumen(e) {
            let a = alt.stand.volumen(e).unwrap_or_default();
            tabelle(ui, "Wassermengen in m³", &gegenueber(&a, &n));
        } else {
            ui.label("Wassermengen erscheinen, sobald alle Abflussbeiwerte eingetragen sind.");
        }
        if let Ok(b) = neu.stand.mengen(e) {
            ui.small(format!(
                "Zusammen {} m³, davon {} m³ in Senken.",
                meter(b.gesamt),
                meter(b.in_senken())
            ));
        }
        ui.separator();
    }
    fn anlagen_panel(&mut self, ui: &mut Ui, tun: &mut Vec<Wasservorgang>) {
        let Some(w) = self.params.wasser.clone() else {
            return;
        };
        for a in &w.anlagen {
            let ist = self.wasser.gewaehlt.as_ref() == Some(&a.name);
            let titel = format!("{}   {} · {}", a.name, a.art.titel(), a.kennung);
            if ui.selectable_label(ist, titel).clicked() {
                self.wasser.gewaehlt = (!ist).then(|| a.name.clone());
            }
            if !ist {
                continue;
            }
            let mut neu = a.clone();
            anlage_panel(ui, &mut neu);
            if neu != *a {
                tun.push(Wasservorgang::AnlageSetzen {
                    name: neu.name,
                    art: neu.art,
                    punkte: neu.punkte.iter().map(|p| [p.x, p.y]).collect(),
                    abgabe: neu.abgabe,
                });
            }
            if ui.button("Anlage entfernen").clicked() {
                *tun = vec![Wasservorgang::AnlageEntfernen {
                    name: a.name.clone(),
                }];
            }
        }
        if !w.anlagen.is_empty() {
            ui.separator();
        }
    }
    fn beiwerte_panel(&mut self, ui: &mut Ui, tun: &mut Vec<Wasservorgang>) {
        let Some(b) = &self.wasser.nachher else {
            return;
        };
        let stand = b.stand.clone();
        let mut belaege = stand.summe(|_| true).into_keys().collect::<Vec<_>>();
        belaege.extend(stand.beiwerte.keys());
        belaege.sort();
        belaege.dedup();
        ui.strong("Abflussbeiwerte");
        for b in belaege {
            let da = stand.beiwerte.get(&b);
            let titel = match da {
                Some(w) => format!("{} · {}", b.titel(), meter(w.wert)),
                None => format!("{} · offen", b.titel()),
            };
            let feld = self.wasser.beiwerte.entry(b).or_insert_with(|| {
                da.map_or_else(Default::default, |w| {
                    [w.wert.to_string().replace('.', ","), w.quelle.clone()]
                })
            });
            egui::CollapsingHeader::new(titel)
                .id_salt(("Abflussbeiwert", b))
                .show(ui, |ui| {
                    let [wert, quelle] = feld;
                    ui.add(egui::TextEdit::singleline(wert).hint_text("Wert von 0 bis 1"));
                    ui.add(egui::TextEdit::singleline(quelle).hint_text("Quelle mit Stand"));
                    let zahl = wert.trim().replace(',', ".").parse::<f64>().ok();
                    let zahl = zahl.filter(|z| (0. ..=1.).contains(z));
                    let anders = da.is_none_or(|w| {
                        Some(w.wert) != zahl || w.quelle != quelle.trim()
                    });
                    let gut = zahl.filter(|_| !quelle.trim().is_empty() && anders);
                    if ui
                        .add_enabled(gut.is_some(), egui::Button::new("Beiwert eintragen"))
                        .clicked()
                    {
                        tun.extend(gut.map(|wert| Wasservorgang::BeiwertSetzen {
                            belag: b,
                            wert,
                            quelle: quelle.trim().into(),
                        }));
                    }
                    if da.is_some() && ui.button("Beiwert entfernen").clicked() {
                        *feld = Default::default();
                        tun.push(Wasservorgang::BeiwertEntfernen { belag: b });
                    }
                });
        }
        ui.separator();
    }
    /// Zeilen für „Änderungen prüfen“: Anlagen, Beiwerte und Einzugsgebiete.
    pub(super) fn wasser_aenderungen(&self) -> Vec<(String, Option<String>, Option<String>)> {
        let mut out = vec![];
        let (alt, neu) = (
            self.original.wasser.clone().unwrap_or_default(),
            self.params.wasser.clone().unwrap_or_default(),
        );
        let mut kennungen = alt.anlagen.iter().chain(&neu.anlagen).collect::<Vec<_>>();
        kennungen.sort_by(|a, b| a.kennung.cmp(&b.kennung));
        kennungen.dedup_by(|a, b| a.kennung == b.kennung);
        for k in kennungen {
            let text = |v: &[Anlage]| v.iter().find(|a| a.kennung == k.kennung).map(kurz);
            let (a, b) = (text(&alt.anlagen), text(&neu.anlagen));
            if a != b {
                out.push((format!("{} · {}", k.kennung, k.name), a, b));
            }
        }
        for b in Belag::ALLE {
            let text = |w: &super::super::wasser::Wasser| {
                let w = w.beiwerte.get(&b)?;
                Some(format!("{} · {}", meter(w.wert), w.quelle))
            };
            let (x, y) = (text(&alt), text(&neu));
            if x != y {
                out.push((format!("Abflussbeiwert {}", b.titel()), x, y));
            }
        }
        let w = &self.wasser;
        if let (Some(a), Some(n), true) =
            (&w.vorher, &w.nachher, w.stand.as_ref() == Some(&self.params))
        {
            for (name, x, y) in gegenueber(&a.stand.flaechen(), &n.stand.flaechen()) {
                if (x.unwrap_or(0.) - y.unwrap_or(0.)).abs() >= KLEIN {
                    let text = |x: Option<f64>| x.map(|x| format!("{} m² Einzugsgebiet", meter(x)));
                    out.push((format!("Wasser · {name}"), text(x), text(y)));
                }
            }
            for m in w.meldungen.iter().filter(|m| m.urteil == Urteil::Abweichung) {
                out.push(("Starkregen".into(), None, Some(m.text.clone())));
            }
        }
        out
    }
}
/// Eine Zeile je Ziel. Ist nichts anders, steht der Wert nur einmal da.
fn tabelle(ui: &mut Ui, titel: &str, zeilen: &[(String, Option<f64>, Option<f64>)]) {
    ui.strong(titel);
    egui::Grid::new(titel)
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            for kopf in ["Ziel", "Vorher", "Neu"] {
                ui.small(kopf);
            }
            ui.end_row();
            for (name, x, y) in zeilen {
                let text = |x: &Option<f64>| x.map_or("–".to_owned(), meter);
                ui.label(name);
                ui.label(text(x));
                if (x.unwrap_or(0.) - y.unwrap_or(0.)).abs() >= 0.005 {
                    ui.strong(text(y));
                } else {
                    ui.label(text(y));
                }
                ui.end_row();
            }
        });
}
fn anlage_panel(ui: &mut Ui, a: &mut Anlage) {
    let text = a.abgabe.as_ref().map_or("offen", |z| match z {
        Abgabe::Rueckhaltung {} => "Rückhaltung",
        Abgabe::Versickerung {} => "Versickerung",
        Abgabe::Einleitung { .. } => "Einleitung",
    });
    egui::ComboBox::from_label("Abgabe")
        .selected_text(text)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut a.abgabe, None, "offen");
            ui.selectable_value(
                &mut a.abgabe,
                Some(Abgabe::Rueckhaltung {}),
                "Rückhaltung",
            );
            ui.selectable_value(
                &mut a.abgabe,
                Some(Abgabe::Versickerung {}),
                "Versickerung",
            );
            let ist = matches!(a.abgabe, Some(Abgabe::Einleitung { .. }));
            if ui.selectable_label(ist, "Einleitung").clicked() && !ist {
                a.abgabe = Some(Abgabe::Einleitung {
                    name: "Kanal".into(),
                });
            }
        });
    if let Some(Abgabe::Einleitung { name }) = &mut a.abgabe {
        ui.horizontal(|ui| {
            ui.label("Ziel");
            let mut text = name.clone();
            if ui.text_edit_singleline(&mut text).changed() && !text.trim().is_empty() {
                *name = text;
            }
        });
    }
    for (i, p) in a.punkte.iter_mut().enumerate() {
        xy(ui, p, &format!("P{}", i + 1));
    }
}
fn kurz(a: &Anlage) -> String {
    let orte = a
        .punkte
        .iter()
        .map(|p| format!("{} | {}", meter(p.x), meter(p.y)));
    format!(
        "{} · {} · Abgabe {}",
        a.art.titel(),
        orte.collect::<Vec<_>>().join(", "),
        a.abgabe.as_ref().map_or("offen".into(), Abgabe::titel)
    )
}
