//! LAND-05 · Werkzeug „Anschlüsse“: Höhen an Haus und Straße koppeln, das EG
//! heben und Varianten vergleichen. Jede Bedienung führt einen [`Vorgang`]
//! aus, denselben wie der KI-Agent.
use super::*;
use crate::app::WARNUNG;
use crate::gelaende::erdarbeit::hanghaus::{
    self,
    formen::{
        hang::{
            beispiel, mm,
            vergleich::{Vergleich, Zeile},
            vorgang::{Ecke, Vorgang},
            Art, Befund, Hang, Kopplung, Neigung,
        },
        netz::meter,
    },
};
use std::collections::BTreeSet;

pub(in crate::gelaende::erdarbeit::hanghaus::formen) struct Leiste {
    /// Im Modell angeklickte Punkte.
    pub auswahl: Vec<usize>,
    /// Kellerboden über dem EG, aus den Geschosshöhen des Hauses.
    keller: Option<f64>,
    pub gewaehlt: Option<String>,
    name: String,
    pub art: Art,
    variante: String,
    /// Zentimeter für „EG anheben“.
    pub heben: f64,
    /// Anschlüsse, die dem EG beim nächsten Anheben nicht folgen.
    pub stehen: BTreeSet<String>,
    paar: [String; 2],
    begrenzt: bool,
    hoechstens: f64,
    /// Variante, mit der die gewählte verglichen wird.
    pub mit: Option<String>,
    pub vergleich: Option<Vergleich>,
    verglichen: Option<(Forms, [usize; 2])>,
    stand: Option<Forms>,
    befunde: Vec<Befund>,
    neigungen: Vec<Neigung>,
}
fn kellerboden(b: &crate::detail::Book) -> Option<f64> {
    let g = b.house.as_ref()?.datum.ground;
    let h = crate::stuetze::Hoehen::aus(b);
    (g > 0).then(|| mm(h.z(g - 1) - h.z(g)))
}
impl Leiste {
    pub(super) fn neu(p: &Plan) -> Self {
        Self {
            auswahl: vec![],
            keller: kellerboden(&p.book),
            gewaehlt: None,
            name: String::new(),
            art: Art::Eingang,
            variante: String::new(),
            heben: 30.,
            stehen: BTreeSet::new(),
            paar: Default::default(),
            begrenzt: false,
            hoechstens: 6.,
            mit: None,
            vergleich: None,
            verglichen: None,
            stand: None,
            befunde: vec![],
            neigungen: vec![],
        }
    }
    pub fn waehle(&mut self, k: usize) {
        match self.auswahl.iter().position(|i| *i == k) {
            Some(i) => {
                self.auswahl.remove(i);
            }
            None => self.auswahl.push(k),
        }
    }
}
impl Plan {
    /// Bilder der Fensterprobe am synthetischen Hanghaus: Anschlüsse,
    /// Variantenvergleich und Prüfansicht.
    pub(crate) fn hang_zeigen(&mut self, ix: usize) {
        let (doc, book) = hanghaus::project().expect("Hanghaus");
        self.book.site = book.site.clone();
        self.open_terrain_tools();
        let Some(e) = &mut self.land_tools else {
            return;
        };
        e.hang.keller = kellerboden(&book);
        e.walls = book
            .house
            .as_ref()
            .map(|h| {
                let d = h.doc(&doc, h.datum.ground);
                let w = d.items.iter().filter(|w| w.kind == Kind::Wall);
                w.map(|w| (w.a, w.b)).collect()
            })
            .unwrap_or_default();
        e.tool = Tool::Hang;
        let mut v = beispiel::anschluesse(e.hang.keller);
        if ix > 0 {
            v.extend(beispiel::varianten());
            e.hang.mit = Some(beispiel::A.into());
        }
        e.hang_tun(&v);
        e.recalc();
        e.hang.gewaehlt = (ix == 0).then(|| "Hauseingang".into());
        e.netz.lageplan = ix == 1;
        e.review = ix == 2;
    }
}

impl Editor {
    /// Führt Vorgänge an der Vorschau aus.
    pub(in crate::gelaende::erdarbeit::hanghaus::formen) fn hang_tun(
        &mut self,
        v: &[Vorgang],
    ) -> bool {
        self.netz_ruhig();
        if !self.error.is_empty() {
            self.hint = "Zuerst die gemeldete Eingabe korrigieren oder zurücknehmen.".into();
            return false;
        }
        match self.current.koppeln_alle(&self.base, &self.params, v) {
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
    /// Werte zum gezeigten Stand. Gerechnet wird nur nach einer Änderung.
    fn hang_rechnen(&mut self) {
        if !self.error.is_empty() {
            return;
        }
        if self.hang.stand.as_ref() != Some(&self.params) {
            self.hang.stand = Some(self.params.clone());
            let bis = self.current.ansprechbar;
            self.hang.auswahl.retain(|k| *k < bis);
            let s = &self.current;
            match s.befunde().and_then(|b| Ok((b, s.neigungen()?))) {
                Ok(v) => (self.hang.befunde, self.hang.neigungen) = v,
                Err(e) => {
                    self.hang.befunde.clear();
                    self.hang.neigungen.clear();
                    self.hint = e;
                }
            }
        }
        let paar = self.params.hang.as_ref().and_then(|h| {
            let i = h.variante_mit(self.hang.mit.as_ref()?).ok()?;
            (i != h.aktiv).then_some([i, h.aktiv])
        });
        let Some(paar) = paar else {
            self.hang.vergleich = None;
            self.hang.verglichen = None;
            return;
        };
        let neu = Some((self.params.clone(), paar));
        if self.hang.verglichen != neu {
            self.hang.verglichen = neu;
            self.hang.vergleich = match Vergleich::neu(&self.base, &self.params, paar) {
                Ok(v) => Some(v),
                Err(e) => {
                    self.hint = e;
                    None
                }
            };
        }
    }
    pub(super) fn hang_controls(&mut self, ui: &mut Ui) {
        self.hang_rechnen();
        let mut tun = vec![];
        ui.label(bold("Anschlüsse", 19.));
        let hang = self.params.hang.clone();
        let da = hang.as_ref().is_some_and(|h| !h.anschluesse.is_empty());
        if let Some(h) = &hang {
            self.varianten_panel(ui, h, &mut tun);
        }
        if let Some(h) = hang.as_ref().filter(|_| da) {
            self.haus_panel(ui, h, &mut tun);
            self.anschluss_panel(ui, h, &mut tun);
        }
        if !da {
            ui.label("Geländepunkte an Eingang, Keller, Lichtschacht, Terrasse, Hof und Straße mit der Höhe des Hauses koppeln. Das Anlegen selbst ändert keine Höhe.");
            if self.current.hill && ui.button("Anschlüsse des Beispiels").clicked() {
                tun = beispiel::anschluesse(self.hang.keller);
            }
        }
        self.auswahl_panel(ui, hang.as_deref(), &mut tun);
        if let Some(h) = hang.as_ref().filter(|h| h.anschluesse.len() > 1) {
            self.uebergang_panel(ui, h, &mut tun);
        }
        if da
            && ui
                .button("Kopplungen aufheben")
                .on_hover_text("Die Höhen bleiben stehen und lassen sich wieder einzeln ändern.")
                .clicked()
        {
            tun = vec![Vorgang::AnschluesseAufheben {}];
        }
        if !tun.is_empty() {
            self.hang_tun(&tun);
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
    fn varianten_panel(&mut self, ui: &mut Ui, h: &Hang, tun: &mut Vec<Vorgang>) {
        ui.label(bold("Varianten", 15.));
        ui.horizontal_wrapped(|ui| {
            for (i, v) in h.varianten.iter().enumerate() {
                if ui.selectable_label(i == h.aktiv, &v.name).clicked() && i != h.aktiv {
                    tun.push(Vorgang::VarianteWaehlen {
                        name: v.name.clone(),
                    });
                }
            }
        });
        let v = h.variante();
        ui.label(bold(format!("EG ±0,00   {} m", meter(v.eg)), 16.).color(TEAL));
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.hang.variante)
                    .hint_text("Neue Variante")
                    .desired_width(130.),
            );
            let name = self.hang.variante.trim().to_owned();
            if ui
                .add_enabled(!name.is_empty(), egui::Button::new("Anlegen"))
                .clicked()
            {
                tun.push(Vorgang::VarianteAnlegen {
                    name,
                    vorlage: None,
                });
                self.hang.variante.clear();
            }
        });
        if h.varianten.len() < 2 {
            return;
        }
        if ui.button("Gewählte Variante entfernen").clicked() {
            tun.push(Vorgang::VarianteEntfernen {
                name: v.name.clone(),
            });
        }
        egui::ComboBox::from_label("Vergleich")
            .selected_text(self.hang.mit.as_deref().unwrap_or("keiner"))
            .width(130.)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.hang.mit, None, "keiner");
                for (i, v) in h.varianten.iter().enumerate() {
                    if i != h.aktiv {
                        ui.selectable_value(&mut self.hang.mit, Some(v.name.clone()), &v.name);
                    }
                }
            });
        if let Some(q) = &self.hang.vergleich {
            vergleich_zeigen(ui, q);
        }
        ui.separator();
    }
    fn haus_panel(&mut self, ui: &mut Ui, h: &Hang, tun: &mut Vec<Vorgang>) {
        ui.label(bold("Haus heben oder senken", 15.));
        number(ui, "EG ±0,00 um", &mut self.hang.heben, -500., 500., " cm");
        let am_haus = h
            .anschluesse
            .iter()
            .zip(&h.variante().lagen)
            .filter(|(_, l)| matches!(l.kopplung, Kopplung::Haus { .. }))
            .map(|(a, _)| a.name.clone())
            .collect::<Vec<_>>();
        if !am_haus.is_empty() {
            ui.small("Diese Anschlüsse folgen dem Haus. Ohne Häkchen bleibt ihr Gelände stehen.");
        }
        for name in &am_haus {
            let mut folgt = !self.hang.stehen.contains(name);
            if ui.checkbox(&mut folgt, name).changed() {
                if folgt {
                    self.hang.stehen.remove(name);
                } else {
                    self.hang.stehen.insert(name.clone());
                }
            }
        }
        if ui
            .add_enabled(
                self.hang.heben.abs() >= 0.1,
                egui::Button::new("Höhe des EG ändern"),
            )
            .clicked()
        {
            let folgen = am_haus
                .into_iter()
                .filter(|n| !self.hang.stehen.contains(n))
                .collect();
            tun.push(Vorgang::EgHeben {
                variante: None,
                dz: self.hang.heben / 100.,
                folgen: Some(folgen),
            });
        }
        ui.separator();
    }
    fn anschluss_panel(&mut self, ui: &mut Ui, h: &Hang, tun: &mut Vec<Vorgang>) {
        ui.label(bold("Höhen am Haus und an der Straße", 15.));
        for (i, a) in h.anschluesse.iter().enumerate() {
            let ist = self.hang.gewaehlt.as_ref() == Some(&a.name);
            let b = self.hang.befunde.get(i).filter(|b| b.name == a.name);
            let hoehe = b.map_or(String::new(), |b| format!("   {} m", meter(b.hoehe)));
            if ui
                .selectable_label(ist, format!("{}{hoehe}", a.name))
                .clicked()
            {
                self.hang.gewaehlt = (!ist).then(|| a.name.clone());
            }
            if let Some((text, achtung)) = b.and_then(Befund::urteil) {
                ui.colored_label(if achtung { WARNUNG } else { SUB }, text);
            }
            if ist {
                self.lage_panel(ui, h, i, tun);
            }
        }
        ui.separator();
    }
    fn lage_panel(&mut self, ui: &mut Ui, h: &Hang, i: usize, tun: &mut Vec<Vorgang>) {
        let (a, l, eg) = (&h.anschluesse[i], h.variante().lagen[i], h.variante().eg);
        let z = self.hang.befunde.get(i).map_or(eg, |b| b.hoehe);
        let neu = |kopplung, gefaelle| Vorgang::LageAendern {
            variante: None,
            anschluss: a.name.clone(),
            kopplung,
            gefaelle,
            dz: None,
        };
        if let Some(b) = self.hang.befunde.get(i).and_then(|b| b.bestand) {
            ui.label(format!("Bestand {} m · {}", meter(b), a.art.titel()));
        }
        ui.horizontal_wrapped(|ui| {
            let ist = |k: &Kopplung| std::mem::discriminant(k) == std::mem::discriminant(&l.kopplung);
            for (k, name) in [
                (
                    Kopplung::Haus {
                        versatz: mm(z - eg),
                    },
                    "Folgt dem EG",
                ),
                (Kopplung::Fest { hoehe: mm(z) }, "Feste Höhe"),
                (Kopplung::Unveraendert {}, "Bleibt"),
            ] {
                if ui.selectable_label(ist(&k), name).clicked() && !ist(&k) {
                    tun.push(neu(Some(k), None));
                }
            }
        });
        let k = match l.kopplung {
            Kopplung::Haus { mut versatz } => {
                let alt = versatz;
                number(ui, "Versatz zum EG", &mut versatz, -100., 100., " m");
                if versatz != alt {
                    versatz = mm(versatz);
                }
                Kopplung::Haus { versatz }
            }
            Kopplung::Fest { mut hoehe } => {
                let alt = hoehe;
                number(ui, "Höhe", &mut hoehe, -1e5, 1e5, " m");
                if hoehe != alt {
                    hoehe = mm(hoehe);
                }
                Kopplung::Fest { hoehe }
            }
            k => k,
        };
        if k != l.kopplung {
            tun.push(neu(Some(k), None));
        }
        if a.punkte.len() > 2 && !matches!(l.kopplung, Kopplung::Unveraendert {}) {
            let mut g = l.gefaelle;
            number(ui, "Gefälle vom Haus weg", &mut g, -50., 50., " %");
            if g != l.gefaelle {
                tun.push(neu(None, Some(g)));
            }
        }
        if a.art != Art::Strasse {
            let mut bauteil = a.bauteil;
            let mut da = bauteil.is_some();
            if ui.checkbox(&mut da, a.art.bauteil()).changed() {
                bauteil = da.then_some(0.);
            }
            if let Some(b) = &mut bauteil {
                number(ui, "Höhe zum EG", b, -100., 100., " m");
            }
            if bauteil != a.bauteil {
                let t = &self.current.surface;
                tun.push(Vorgang::AnschlussSetzen {
                    name: a.name.clone(),
                    anschluss: a.art,
                    punkte: a
                        .punkte
                        .iter()
                        .map(|&k| Ecke::Punkt(t.points[k].code.clone()))
                        .collect(),
                    bauteil,
                    kopplung: None,
                    gefaelle: None,
                });
            }
        }
        if ui.button("Anschluss entfernen").clicked() {
            tun.push(Vorgang::AnschlussEntfernen {
                name: a.name.clone(),
            });
        }
    }
    fn auswahl_panel(&mut self, ui: &mut Ui, h: Option<&Hang>, tun: &mut Vec<Vorgang>) {
        ui.label(bold("Punkte wählen", 15.));
        let t = &self.current.surface;
        let codes = self
            .hang
            .auswahl
            .iter()
            .filter_map(|&k| t.points.get(k))
            .map(|n| n.code.clone())
            .collect::<Vec<_>>();
        if codes.is_empty() {
            ui.label("Im Modell anklicken: ein Punkt, zwei für eine Kante, ab drei eine Fläche. Die ersten beiden liegen am Haus.");
        } else {
            ui.label(codes.join(" · "));
            ui.horizontal_wrapped(|ui| {
                for a in Art::ALLE {
                    ui.selectable_value(&mut self.hang.art, a, a.titel());
                }
            });
            // Ohne eigenen Namen gilt die Art, bei Bedarf mit Nummer.
            let art = self.hang.art;
            let belegt = |n: &str| h.is_some_and(|h| h.anschluss(n).is_ok());
            let vorschlag = std::iter::once(art.titel().to_owned())
                .chain((2..).map(|k| format!("{} {k}", art.titel())))
                .find(|n| !belegt(n))
                .unwrap();
            ui.add(
                egui::TextEdit::singleline(&mut self.hang.name)
                    .hint_text(&vorschlag)
                    .desired_width(190.),
            );
            let name = match self.hang.name.trim() {
                "" => vorschlag,
                n => n.to_owned(),
            };
            let knopf = if belegt(&name) {
                "Anschluss ersetzen"
            } else {
                "Anschluss anlegen"
            };
            if ui.button(knopf).clicked() {
                tun.push(Vorgang::AnschlussSetzen {
                    name: name.clone(),
                    anschluss: art,
                    punkte: codes.iter().cloned().map(Ecke::Punkt).collect(),
                    bauteil: match art {
                        Art::Eingang | Art::Terrasse | Art::Hof => Some(0.),
                        Art::Keller => self.hang.keller,
                        Art::Lichtschacht | Art::Strasse => None,
                    },
                    kopplung: None,
                    gefaelle: None,
                });
                self.hang.gewaehlt = Some(name);
                self.hang.name.clear();
                self.hang.auswahl.clear();
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Höhe sperren").clicked() {
                    tun.push(Vorgang::PunkteSperren {
                        punkte: codes.clone(),
                    });
                }
                if ui.button("Auswahl leeren").clicked() {
                    self.hang.auswahl.clear();
                }
            });
        }
        let fest = h.map(|h| &h.gesperrt).filter(|g| !g.is_empty());
        for (&k, &z) in fest.into_iter().flatten() {
            let Some(n) = t.points.get(k) else { continue };
            ui.horizontal(|ui| {
                ui.colored_label(WARNUNG, format!("{} gesperrt auf {} m", n.code, meter(z)));
                if ui.button("Freigeben").clicked() {
                    tun.push(Vorgang::PunkteFreigeben {
                        punkte: vec![n.code.clone()],
                    });
                }
            });
        }
        ui.separator();
    }
    fn uebergang_panel(&mut self, ui: &mut Ui, h: &Hang, tun: &mut Vec<Vorgang>) {
        ui.label(bold("Übergänge", 15.));
        for (u, n) in h.uebergaenge.iter().zip(&self.hang.neigungen) {
            ui.strong(&n.name);
            let text = format!("{} m · {}", meter(n.laenge), n.text());
            ui.colored_label(if n.ueberschritten() { RED } else { SUB }, text);
            if let Some(p) = n.hoechstens.filter(|_| n.ueberschritten()) {
                ui.colored_label(RED, format!("Mehr als {} %", meter(p)));
            }
            if ui.small_button("Übergang entfernen").clicked() {
                tun.push(Vorgang::UebergangEntfernen {
                    von: h.anschluesse[u.von].name.clone(),
                    nach: h.anschluesse[u.nach].name.clone(),
                });
            }
        }
        for (k, titel) in ["Von", "Nach"].into_iter().enumerate() {
            let wahl = &mut self.hang.paar[k];
            if h.anschluss(wahl).is_err() {
                wahl.clear();
            }
            egui::ComboBox::from_label(titel)
                .selected_text(if wahl.is_empty() { "wählen" } else { wahl.as_str() })
                .width(150.)
                .show_ui(ui, |ui| {
                    for a in &h.anschluesse {
                        ui.selectable_value(wahl, a.name.clone(), &a.name);
                    }
                });
        }
        ui.checkbox(&mut self.hang.begrenzt, "Eigener Höchstwert");
        if self.hang.begrenzt {
            number(ui, "Höchstens", &mut self.hang.hoechstens, 0., 100., " %");
        }
        let [von, nach] = self.hang.paar.clone();
        let kann = !von.is_empty() && !nach.is_empty() && von != nach;
        if ui
            .add_enabled(kann, egui::Button::new("Gleichmäßig verbinden"))
            .clicked()
        {
            tun.push(Vorgang::UebergangSetzen {
                von,
                nach,
                hoechstens: self.hang.begrenzt.then_some(self.hang.hoechstens),
            });
        }
        ui.separator();
    }
    /// Zeilen für „Änderungen prüfen“.
    pub(super) fn hang_aenderungen(&self) -> Vec<(String, Option<String>, Option<String>)> {
        let (alt, neu) = (
            self.original.hang.as_deref(),
            self.params.hang.as_deref(),
        );
        let mut out = vec![];
        if alt == neu {
            return out;
        }
        let mut zeile = |name: String, a: Option<String>, b: Option<String>| {
            if a != b {
                out.push((name, a, b));
            }
        };
        let eg = |s: &Study| Some(format!("{} m", meter(s.site.datum)));
        zeile("EG ±0,00".into(), eg(&self.before), eg(&self.current));
        zeile(
            "Höhenvariante".into(),
            alt.map(|h| h.variante().name.clone()),
            neu.map(|h| h.variante().name.clone()),
        );
        let namen = |f: fn(&Hang) -> Vec<String>| {
            let mut v = alt.map(f).unwrap_or_default();
            for n in neu.map(f).unwrap_or_default() {
                if !v.contains(&n) {
                    v.push(n);
                }
            }
            v
        };
        let anschluss = |h: Option<&Hang>, name: &str| {
            let h = h?;
            let i = h.anschluss(name).ok()?;
            let (a, l) = (&h.anschluesse[i], h.variante().lagen[i]);
            Some(format!(
                "{} · {} {} · {} · Gefälle {} %",
                a.art.titel(),
                a.punkte.len(),
                if a.punkte.len() == 1 { "Punkt" } else { "Punkte" },
                l.kopplung.text(),
                meter(l.gefaelle)
            ))
        };
        for n in namen(|h| h.anschluesse.iter().map(|a| a.name.clone()).collect()) {
            zeile(n.clone(), anschluss(alt, &n), anschluss(neu, &n));
        }
        let uebergang = |s: &Study, name: &str| {
            let v = s.neigungen().ok()?;
            v.iter().find(|n| n.name == name).map(Neigung::text)
        };
        for n in namen(|h| {
            let name = |i: usize| h.anschluesse[i].name.as_str();
            h.uebergaenge
                .iter()
                .map(|u| format!("{} → {}", name(u.von), name(u.nach)))
                .collect()
        }) {
            zeile(
                n.clone(),
                uebergang(&self.before, &n),
                uebergang(&self.current, &n),
            );
        }
        let fest = |h: Option<&Hang>, t: &Terrain| {
            let g = &h?.gesperrt;
            let v = g.keys().filter_map(|&k| t.points.get(k));
            let v = v.map(|n| n.code.as_str()).collect::<Vec<_>>();
            (!v.is_empty()).then(|| v.join(", "))
        };
        zeile(
            "Gesperrte Höhen".into(),
            fest(alt, &self.before.surface),
            fest(neu, &self.current.surface),
        );
        let alle = |h: Option<&Hang>| {
            h.map(|h| {
                let v = h.varianten.iter();
                v.map(|v| format!("{} (EG {} m)", v.name, meter(v.eg)))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
        };
        zeile("Alle Varianten".into(), alle(alt), alle(neu));
        out
    }
}

fn vergleich_zeigen(ui: &mut Ui, q: &Vergleich) {
    let [a, b] = &q.staende;
    ui.label(bold(format!("{} → {}", a.name, b.name), 15.));
    egui::Grid::new("Hangvergleich")
        .striped(true)
        .spacing(vec2(12., 6.))
        .show(ui, |ui| {
            for (titel, x, y) in [
                ("EG in m", a.eg, b.eg),
                ("Abtrag in m³", a.mengen.cut, b.mengen.cut),
                ("Auftrag in m³", a.mengen.fill, b.mengen.fill),
            ] {
                ui.label(titel);
                ui.label(meter(x));
                ui.colored_label(TEAL, meter(y));
                ui.end_row();
            }
        });
    ui.strong("Unterschied im Gelände");
    if q.flaechen.is_empty() {
        ui.label("Beide Varianten haben dasselbe Gelände.");
    }
    for (i, f) in q.flaechen.iter().enumerate().take(6) {
        ui.label(format!("{} · {}", i + 1, f.text()));
    }
    if q.flaechen.len() > 6 {
        ui.label(format!("und {} kleinere Flächen", q.flaechen.len() - 6));
    }
    ui.colored_label(SUB, format!("{} m² gleich", meter(q.gleich_m2)));
    for (titel, zeilen) in [
        ("Geänderte Anschlüsse", q.anschluesse()),
        ("Geänderte Übergänge", q.uebergaenge()),
    ] {
        let (neu, gleich): (Vec<Zeile>, Vec<Zeile>) =
            zeilen.into_iter().partition(|z| z.geaendert);
        if neu.is_empty() && gleich.is_empty() {
            continue;
        }
        ui.strong(titel);
        for z in &neu {
            ui.label(&z.name);
            ui.colored_label(SUB, &z.werte[0]);
            ui.colored_label(TEAL, &z.werte[1]);
        }
        if !gleich.is_empty() {
            let v = gleich.iter().map(|z| z.name.as_str()).collect::<Vec<_>>();
            ui.colored_label(SUB, format!("Unverändert: {}", v.join(", ")));
        }
    }
}
