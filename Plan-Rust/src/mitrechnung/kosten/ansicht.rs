//! KOS-02 · Übersicht im Bereich „Baukosten“. Jede Eingabe ist ein
//! [`Auftrag`] am Entwurf. Ins Projekt kommt er erst mit „Übernehmen“.
use super::{
    auftrag::Auftrag,
    berechnen, geld,
    katalog::{self, Katalog, Treffer},
    luecken::{Agent, Dienst},
    typ, Ansatz, Bauteil, Gebaeudekosten, Herkunft, OhneStufe, Preis,
    Zuordnung,
};
use crate::{
    app::*,
    detail::Book,
    detail_ui::button,
    kern::Doc,
    kosten::{Costs, Rate},
    mitrechnung::{
        mengenliste::{self, zahl, Einheit, Posten, Speicher},
        Abbruch,
    },
};
use eframe::egui::*;
use std::{collections::BTreeSet, sync::Arc};

/// So viele einzelne Bauteile zeigt die rechte Spalte.
const BAUTEILE: usize = 60;
const TREFFER: usize = 12;

#[derive(Clone, Copy, Default, PartialEq)]
enum Liste {
    #[default]
    Bauteile,
    Gruppen,
    Geschosse,
}
#[derive(Default)]
struct Eigen {
    preis: f64,
    einheit: Option<Einheit>,
    quelle: String,
    datum: String,
}

#[derive(Default)]
pub(crate) struct Uebersicht {
    katalog: Option<Arc<Katalog>>,
    /// Was am Preisverzeichnis zu tun ist.
    hinweis: Option<String>,
    /// Bei mehreren Häusern: welches gerechnet ist.
    haus: Option<String>,
    posten: Vec<Posten>,
    typen: BTreeSet<String>,
    bgf: Option<f64>,
    /// Kosten zum Entwurf und zum Inhalt des Preisverzeichnisses in `fuer`.
    kosten: Gebaeudekosten,
    fuer: Option<(Costs, Option<String>)>,
    liste: Liste,
    wahl: Option<String>,
    suche: String,
    treffer: Vec<Treffer>,
    eigen: Eigen,
    grund: String,
    meldung: String,
    /// KOS-05 · Füllt Preislücken im Hintergrund.
    agent: Agent,
}
impl Uebersicht {
    pub fn neu(doc: &Doc, book: &Book) -> Self {
        let posten = Speicher::default().liste(doc, book, &Abbruch::default()).unwrap_or_default();
        Self {
            typen: posten.iter().map(typ).collect(),
            bgf: mengenliste::bruttogrundflaeche(doc, book),
            haus: super::nur_dieses_haus(book),
            posten,
            ..Default::default()
        }
    }
    /// Rechnet nur, wenn sich Entwurf oder Preisverzeichnis geändert haben.
    fn nachrechnen(&mut self, c: &Costs) {
        let inhalt = self.katalog.as_ref().map(|k| k.kopf.inhalt.clone());
        let anderer = self.fuer.as_ref().is_none_or(|f| f.1 != inhalt);
        if !anderer && self.fuer.as_ref().is_some_and(|f| f.0 == *c) {
            return;
        }
        self.kosten = berechnen(self.posten.clone(), c, self.katalog.as_deref(), self.bgf);
        self.fuer = Some((c.clone(), inhalt));
        if self.wahl.is_none() {
            let erster = self.kosten.typen().first().map(|t| t.typ.clone());
            self.waehlen(erster);
        } else if anderer {
            self.suchen();
        }
    }
    fn waehlen(&mut self, t: Option<String>) {
        self.suche = t.as_deref().map(suchwort).unwrap_or_default();
        self.wahl = t;
        self.eigen = Eigen::default();
        self.grund.clear();
        self.suchen();
    }
    fn suchen(&mut self) {
        self.treffer.clear();
        let (Some(k), Some(b)) = (self.katalog.clone(), self.muster()) else { return };
        self.treffer = katalog::suche(&k, &self.suche, (b.posten.einheit, b.posten.dicke), TREFFER);
    }
    /// Ein Bauteil des gewählten Typs. Alle haben dieselben Einheiten.
    fn muster(&self) -> Option<&Bauteil> {
        let t = self.wahl.as_ref()?;
        self.kosten.bauteile.iter().find(|b| b.typ == *t && b.zaehlt())
    }

    /// Zeichnet die Übersicht. Die Antwort nennt ein Bauteil, zu dem der Plan
    /// springen soll.
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        c: &mut Costs,
        book: &Book,
        d: &mut Dienst,
        (w, h): (f32, f32),
    ) -> Option<(usize, u32)> {
        self.katalog = katalog::fuer(book);
        self.hinweis = book.richtpreise.stand().hinweis().map(|(was, hilft)| format!("{was} {hilft}"));
        self.nachrechnen(c);
        let mut tun: Option<Auftrag> = None;
        let mut sprung = None;
        self.kopf(ui, c, &mut tun);
        // Die Listen geben so viel Höhe ab, wie der Agent braucht.
        let oben = ui.cursor().min.y;
        if let Some(a) = self.agent.zeigen(ui, &self.kosten, c, self.katalog.as_ref(), d) {
            tun = Some(a);
        }
        let h = (h - (ui.cursor().min.y - oben)).max(160.);
        ui.separator();
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(vec2(w - 412., h), Layout::top_down(Align::Min), |ui| {
                ui.horizontal(|ui| {
                    for (l, t) in
                        [(Liste::Bauteile, "Bauteile"), (Liste::Gruppen, "Gruppen"), (Liste::Geschosse, "Geschosse")]
                    {
                        ui.selectable_value(&mut self.liste, l, t);
                    }
                });
                ScrollArea::both().id_salt(("baukosten", self.liste as u8)).max_height(h - 32.).auto_shrink([false, false]).show(
                    ui,
                    |ui| match self.liste {
                        Liste::Bauteile => self.bauteile(ui),
                        Liste::Gruppen => {
                            summen(ui, self.kosten.gruppen.iter().map(|s| (s.titel.clone(), s)));
                        }
                        Liste::Geschosse => {
                            summen(ui, self.kosten.geschosse.iter().map(|(ix, s)| (book.level_name(*ix), s)));
                        }
                    },
                );
            });
            ui.allocate_ui_with_layout(vec2(398., h), Layout::top_down(Align::Min), |ui| {
                ScrollArea::vertical().id_salt("baukosten.typ").max_height(h).auto_shrink([false, false]).show(ui, |ui| {
                    self.einzelheiten(ui, c, book, &mut tun, &mut sprung);
                });
            });
        });
        if !self.meldung.is_empty() {
            ui.label(txt(&self.meldung).color(RED));
        }
        if let Some(a) = tun {
            self.meldung = a.anwenden(c, &self.typen, self.katalog.as_deref()).err().unwrap_or_default();
            ui.ctx().request_repaint();
        }
        sprung
    }

    /// Summe, Kennwerte, Aufschläge und die Frage nach Bestand oder Neubau.
    fn kopf(&self, ui: &mut Ui, c: &Costs, tun: &mut Option<Auftrag>) {
        let g = &self.kosten;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(geld(g.netto), 20.));
            ui.label(txt("netto"));
            match g.je_quadratmeter() {
                Some(v) => {
                    ui.label(bold(format!("{} EUR je m²", zahl(v, 0)), 15.)).on_hover_text(format!(
                        "Bezogen auf {} m² Bruttogrundfläche",
                        zahl(g.bgf.unwrap_or_default(), 2)
                    ));
                }
                None if g.bgf.is_none() => {
                    ui.label(txt("Kosten je m² offen")).on_hover_text(
                        "Dafür müssen die Außenwände in jedem Geschoss einen geschlossenen Umriss bilden.",
                    );
                }
                None => {}
            }
            if g.offen > 0 {
                let mengen =
                    g.offene_mengen.iter().map(|(e, m)| format!("{} {}", zahl(*m, 1), e.kurz())).collect::<Vec<_>>();
                ui.label(
                    bold(
                        format!(
                            "{} von {} Bauteilen ohne vollständigen Preis ({} %)",
                            g.offen,
                            g.gezaehlt,
                            zahl(g.offener_anteil().unwrap_or_default(), 0)
                        ),
                        13.,
                    )
                    .color(RED),
                )
                .on_hover_text(format!("Offene Mengen: {}", mengen.join(" · ")));
            }
            if g.vorschlaege > 0 {
                ui.label(txt(format!("{} Bauteile mit Preisvorschlag", g.vorschlaege)))
                    .on_hover_text("Einen Vorschlag rechts prüfen und bestätigen oder ändern.");
            }
            if g.agent > 0 {
                ui.label(txt(format!("{} Bauteile mit Preis des KI-Agenten: {}", g.agent, geld(g.agent_cent))))
                    .on_hover_text(format!("Davon {} geschätzt, ohne amtliche Position.", geld(g.geschaetzt)));
            }
        });
        let a = &c.gebaeude;
        ui.horizontal_wrapped(|ui| {
            let (mut nk, mut mwst) = (a.nebenkosten, a.mwst);
            for (name, v, betrag) in
                [("Nebenkosten", &mut nk, g.nebenkosten), ("Mehrwertsteuer", &mut mwst, g.mwst)]
            {
                let mut an = v.is_some();
                if ui.checkbox(&mut an, name).changed() {
                    *v = an.then_some(0.);
                }
                if let Some(p) = v {
                    ui.add(DragValue::new(p).range(0.0..=100.).speed(0.1).suffix(" %"));
                    ui.label(txt(geld(betrag.unwrap_or_default())));
                }
            }
            if (nk, mwst) != (a.nebenkosten, a.mwst) {
                *tun = Some(Auftrag::Aufschlaege { nebenkosten: nk, mehrwertsteuer: mwst });
            }
            if g.gesamt() != g.netto {
                ui.label(bold(format!("Zusammen {}", geld(g.gesamt())), 14.).color(TEAL));
            }
            if let (Some(q), Some(k)) = (&g.quelle, &self.katalog) {
                ui.label(txt(format!("Preise: {q}"))).on_hover_text(k.kopf.quellenangabe());
            }
        });
        if let Some(t) = &self.haus {
            ui.label(txt(t));
        }
        if let Some(t) = &self.hinweis {
            ui.label(txt(t).color(RED));
        }
        if g.ungeklaert > 0 || a.ohne_stufe.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt("Decken, Böden, Dach und Technik in Geschossen mit Bestand:"));
                for (w, t) in [
                    (None, "offen"),
                    (Some(OhneStufe::Bestand), "stehen schon"),
                    (Some(OhneStufe::Neubau), "werden neu gebaut"),
                ] {
                    if ui.selectable_label(a.ohne_stufe == w, t).clicked() && a.ohne_stufe != w {
                        *tun = Some(Auftrag::OhneStufe { wahl: w });
                    }
                }
            });
        }
    }

    /// Bauteiltypen, die größten Kostentreiber zuerst.
    fn bauteile(&mut self, ui: &mut Ui) {
        let typen = self.kosten.typen();
        if typen.is_empty() {
            ui.label(txt("Sobald die erste Wand steht, erscheinen hier ihre Kosten."));
            return;
        }
        let mut neu = None;
        // Lange Namen kürzen, damit Menge, Betrag und Preis im Bild bleiben.
        let breite = (ui.available_width() - 270.).max(160.);
        Grid::new("baukosten.typen").striped(true).spacing(vec2(12., 9.)).show(ui, |ui| {
            for t in ["Bauteil", "Menge", "Betrag", "Preis"] {
                ui.label(bold(t, 13.));
            }
            ui.end_row();
            for t in &typen {
                let b = &self.kosten.bauteile[t.bauteile[0]];
                let an = self.wahl.as_ref() == Some(&t.typ);
                let zeile = ui
                    .scope(|ui| {
                        ui.set_max_width(breite);
                        ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                        ui.selectable_label(an, txt(&t.titel))
                    })
                    .inner;
                if zeile.on_hover_text(&t.titel).clicked() {
                    neu = Some(t.typ.clone());
                }
                let menge: f64 = t.bauteile.iter().map(|i| self.kosten.bauteile[*i].posten.menge).sum();
                ui.label(txt(format!("{} {}", zahl(menge, 2), b.posten.einheit.kurz())));
                ui.label(if t.cent > 0 {
                    bold(geld(t.cent), 13.).color(TEAL)
                } else if b.ohne.is_some() {
                    txt("enthalten")
                } else {
                    txt("offen").color(RED)
                });
                let teilweise = t.cent > 0 && t.offen > 0;
                ui.label(if teilweise {
                    txt(format!("{}, teilweise offen", b.herkunft.titel())).color(RED)
                } else {
                    txt(b.herkunft.titel())
                });
                ui.end_row();
            }
        });
        if neu.is_some() {
            self.waehlen(neu);
        }
    }

    /// Rechte Spalte: Preis des gewählten Typs prüfen, ändern und Bauteile zeigen.
    fn einzelheiten(
        &mut self,
        ui: &mut Ui,
        c: &Costs,
        book: &Book,
        tun: &mut Option<Auftrag>,
        sprung: &mut Option<(usize, u32)>,
    ) {
        let Some(b) = self.muster().cloned() else {
            ui.label(txt("Links ein Bauteil wählen."));
            return;
        };
        let bauteiltyp = b.typ.clone();
        let gewaehlt = c.gebaeude.typen.get(&bauteiltyp);
        let vorschlag = self.kosten.vorschlag(&bauteiltyp);
        let zuordnen = |positionen: Vec<Ansatz>| Auftrag::Zuordnen { bauteiltyp: bauteiltyp.clone(), positionen };
        // Grundlage für Änderungen: eigene Wahl, sonst der Vorschlag.
        let liste: Vec<Ansatz> = match gewaehlt.or(vorschlag.as_ref()) {
            Some(Zuordnung::Positionen { liste }) => liste.clone(),
            _ => Vec::new(),
        };
        ui.label(bold(super::typtitel(&bauteiltyp), 16.));
        if b.herkunft == Herkunft::Einzelpreis {
            ui.label(txt("Hier gilt ein Einzelpreis aus den Mengenlisten. Er hat Vorrang vor der Wahl für gleiche Bauteile."));
        }
        if let Some(m) = &b.offen {
            ui.label(txt(m).color(RED));
        }
        if let Some(m) = &b.ohne {
            ui.label(txt(format!("Kein eigener Preis. {m}.")));
        }
        for (i, z) in b.zeilen.iter().enumerate() {
            ui.separator();
            ui.label(bold(&z.leistung, 13.));
            let quelle = [z.kodex.as_deref().unwrap_or_default(), &z.quelle];
            ui.label(txt(quelle.iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" · ")));
            if let (Some(m), Some(p)) = (z.menge, z.preis) {
                ui.label(txt(format!(
                    "{} {} × {} EUR = {}",
                    zahl(m, 3),
                    z.einheit.kurz(),
                    zahl(p, 2),
                    geld(z.cent.unwrap_or_default())
                )));
            }
            for m in [&z.offen, &z.hinweis].into_iter().flatten() {
                ui.label(txt(m).color(RED));
            }
            // Zeilen und Ansätze laufen nur ohne Einzelpreis parallel.
            let Some(a) = liste.get(i).filter(|_| b.herkunft != Herkunft::Einzelpreis) else { continue };
            ui.horizontal(|ui| {
                if a.einheit != a.aus || a.faktor.is_none() {
                    let mut f = a.faktor.unwrap_or_default();
                    let einheit = format!(" {} je {}", a.einheit.kurz(), a.aus.kurz());
                    if ui.add(DragValue::new(&mut f).range(0.0..=100_000.).speed(0.5).suffix(einheit)).changed() {
                        let mut neu = liste.clone();
                        neu[i].eigener_wert(f);
                        *tun = Some(zuordnen(neu));
                    }
                }
                if liste.len() > 1 && ui.button("Entfernen").clicked() {
                    let mut neu = liste.clone();
                    neu.remove(i);
                    *tun = Some(zuordnen(neu));
                }
            });
        }
        ui.separator();
        match gewaehlt {
            None => {
                if let Some(Zuordnung::Positionen { liste }) = &vorschlag {
                    ui.label(txt("Vorschlag der App. Bitte prüfen."));
                    if button(ui, 220., "Vorschlag bestätigen", true).clicked() {
                        *tun = Some(zuordnen(liste.clone()));
                    }
                }
            }
            Some(z) => {
                let vom_agenten = c.gebaeude.agent.get(&bauteiltyp);
                if let Some(grund) = vom_agenten {
                    ui.label(bold("Vom KI-Agenten gefüllt. Bitte prüfen.", 13.));
                    ui.label(txt(grund));
                    if let Zuordnung::Positionen { liste } = z {
                        if button(ui, 220., "Preis bestätigen", true).clicked() {
                            *tun = Some(zuordnen(liste.clone()));
                        }
                    }
                }
                let loeschen = if vom_agenten.is_some() { "Preis verwerfen" } else { "Eigene Wahl löschen" };
                if button(ui, 220., loeschen, false).clicked() {
                    *tun = Some(Auftrag::Zuruecksetzen { bauteiltyp: bauteiltyp.clone() });
                }
            }
        }
        ui.label(txt("Jede Wahl gilt für alle gleichen Bauteile."));

        ui.add_space(6.);
        ui.label(bold("Position suchen", 14.));
        if self.katalog.is_none() {
            ui.label(txt("Es ist kein Preisverzeichnis geladen."));
        } else if ui
            .add(TextEdit::singleline(&mut self.suche).desired_width(360.).hint_text("Leistung oder Kodex"))
            .changed()
        {
            self.suchen();
        }
        for t in &self.treffer {
            ui.label(txt(&t.text));
            ui.horizontal(|ui| {
                ui.label(txt(match &t.preis {
                    Ok(v) => format!("{} · {} EUR/{}", t.kodex, zahl(*v, 2), t.einheit.map_or("", Einheit::kurz)),
                    Err(m) => format!("{} · {m}", t.kodex),
                }));
                let Some(einheit) = t.einheit else { return };
                let passt = b.posten.menge_in(einheit).is_some();
                let a = Ansatz {
                    leistung: t.text.chars().filter(|c| !c.is_control()).take(200).collect(),
                    preis: Preis::Kodex(t.kodex.clone()),
                    einheit,
                    aus: if passt { einheit } else { b.posten.einheit },
                    faktor: passt.then_some(1.),
                };
                if ui.button("Wählen").on_hover_text("Ersetzt alle bisherigen Positionen").clicked() {
                    *tun = Some(zuordnen(vec![a]));
                } else if !liste.is_empty()
                    && ui.button("Dazu").on_hover_text("Ergänzt die bisherigen Positionen").clicked()
                {
                    *tun = Some(zuordnen(liste.iter().cloned().chain([a]).collect()));
                }
            });
        }

        CollapsingHeader::new("Eigener Preis").id_salt("baukosten.eigen").show(ui, |ui| {
            let e = &mut self.eigen;
            let mut einheit = e.einheit.unwrap_or(b.posten.einheit);
            ui.horizontal(|ui| {
                ui.add(DragValue::new(&mut e.preis).range(0.0..=1e8).speed(0.1).suffix(" EUR je"));
                for x in Einheit::ALLE.into_iter().filter(|x| b.posten.menge_in(*x).is_some()) {
                    ui.selectable_value(&mut einheit, x, x.kurz());
                }
            });
            e.einheit = Some(einheit);
            ui.add(TextEdit::singleline(&mut e.quelle).desired_width(360.).hint_text("Quelle, z. B. Angebot und Position"));
            ui.add(TextEdit::singleline(&mut e.datum).desired_width(140.).hint_text("JJJJ-MM-TT"));
            let r = Rate {
                unit: Some(e.preis),
                currency: "EUR".into(),
                date: e.datum.trim().into(),
                source: e.quelle.trim().into(),
                threshold: 0.,
            };
            let gut = e.preis > 0. && r.check().is_ok();
            if ui.add_enabled_ui(gut, |ui| button(ui, 220., "Eigenen Preis wählen", false)).inner.clicked() {
                *tun = Some(zuordnen(vec![Ansatz {
                    leistung: "Eigener Preis".into(),
                    preis: Preis::Eigen(r),
                    einheit,
                    aus: einheit,
                    faktor: Some(1.),
                }]));
            }
        });
        CollapsingHeader::new("Kein eigener Preis").id_salt("baukosten.ohne").show(ui, |ui| {
            ui.add(
                TextEdit::singleline(&mut self.grund).desired_width(360.).hint_text("Grund, z. B. im Estrich enthalten"),
            );
            let gut = !self.grund.trim().is_empty();
            if ui.add_enabled_ui(gut, |ui| button(ui, 220., "Ohne Preis führen", false)).inner.clicked() {
                *tun = Some(Auftrag::OhnePreis { bauteiltyp: bauteiltyp.clone(), grund: self.grund.trim().into() });
            }
        });

        ui.add_space(6.);
        let alle: Vec<&Bauteil> =
            self.kosten.bauteile.iter().filter(|b| b.typ == bauteiltyp && b.zaehlt()).collect();
        ui.label(bold(format!("{} Bauteile", alle.len()), 14.));
        for x in alle.iter().take(BAUTEILE) {
            ui.horizontal(|ui| {
                if let Some(ort) = x.ort() {
                    if ui.button("Zeigen").on_hover_text("Im Plan zeigen").clicked() {
                        *sprung = Some(ort);
                    }
                }
                let nr = x.posten.objekt.map_or(String::new(), |id| format!(" · Nr. {id}"));
                let betrag = if x.cent() > 0 { format!(" · {}", geld(x.cent())) } else { String::new() };
                ui.label(txt(format!(
                    "{}{nr} · {} {}{betrag}",
                    book.level_name(x.posten.geschoss),
                    zahl(x.posten.menge, 2),
                    x.posten.einheit.kurz()
                )))
                .on_hover_text(format!("{} · {}", x.posten.bezeichnung, x.posten.herleitung));
            });
        }
        if alle.len() > BAUTEILE {
            ui.label(txt(format!("Dazu {} weitere.", alle.len() - BAUTEILE)));
        }
    }
}

/// Vorbelegte Suche: der Baustoff, sonst die Bauteilart. Das Verzeichnis sucht
/// nach allen Wörtern zugleich, deshalb nur eines.
fn suchwort(typ: &str) -> String {
    let mut teile = typ.split('|');
    let art = super::arttitel(teile.next().unwrap_or_default());
    let stoff = teile.next().filter(|s| !s.is_empty()).unwrap_or(art);
    stoff.split_whitespace().next().unwrap_or_default().trim_end_matches(',').to_owned()
}

fn summen<'a>(ui: &mut Ui, zeilen: impl Iterator<Item = (String, &'a super::Summe)>) {
    Grid::new("baukosten.summen").striped(true).spacing(vec2(18., 9.)).show(ui, |ui| {
        for t in ["", "Betrag netto", "Bauteile", "Ohne vollständigen Preis"] {
            ui.label(bold(t, 13.));
        }
        ui.end_row();
        for (titel, s) in zeilen {
            ui.label(txt(titel));
            // Ohne einen einzigen Preis steht kein Betrag da.
            ui.label(if s.cent == 0 && s.offen > 0 {
                txt("offen").color(RED)
            } else {
                bold(geld(s.cent), 13.).color(TEAL)
            });
            ui.label(txt(s.bauteile.to_string()));
            ui.label(txt(s.offen.to_string()));
            ui.end_row();
        }
    });
}
