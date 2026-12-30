//! Drei Schnitte je Fenster aus einem gemeinsamen Parametersatz. Die Vorlage
//! gibt den Vergleich vor. Die Geometrie und die Freigabe bleiben je Bauteil.
use crate::{
    app::{bold, txt, Plan, RED, TEAL, WHITE},
    detail::{Basis, Book, Cut, Draft, Spec, FIELDS},
    kern::{Doc, Item},
    papier::Bild,
};
use eframe::egui::*;
use std::collections::BTreeMap;

fn quelle(d: &Draft, k: usize) -> &'static str {
    let differs = |s: &Spec| match k {
        17 => s.wood != d.spec.wood,
        18 => s.material() != d.spec.material(),
        _ => s.get(k) != d.spec.get(k),
    };
    if d.ai && d.suggested.as_ref().is_some_and(differs) {
        return "Handkorrektur";
    }
    if differs(&d.was) {
        return if d.ai { "Lokale KI" } else { "Direkteingabe" };
    }
    if (4..=10).contains(&k) && d.cache.windows.contains_key(&d.base.id) {
        return "Fensterdetail";
    }
    if (11..=14).contains(&k) && d.reference.is_some() {
        return "Geschossplatte";
    }
    if d.cache.walls.contains_key(&d.base.wall) {
        return if (4..=10).contains(&k) {
            "Wandvorlage"
        } else {
            "Wanddetail"
        };
    }
    "Vorlage nach Wanddicke"
}
pub(crate) fn wert(s: &Spec, k: usize) -> String {
    match k {
        17 => s.insulation_name().into(),
        18 => s.core_name().into(),
        _ => format!("{} {}", s.get(k), if k == 10 { "°" } else { "mm" }).replace('.', ","),
    }
}
pub(crate) fn feld(k: usize) -> &'static str {
    match k {
        17 => "Dämmstoff",
        18 => "Kern",
        _ => FIELDS[k].1,
    }
}
/// Das Protokoll speichert die Werte bei der Übernahme, auch wenn die
/// Projektvorlage, Wand oder Etage später einen neuen Stand erhält.
pub fn herkunft(d: &Draft) -> Vec<String> {
    let mut list = BTreeMap::<_, Vec<String>>::new();
    for k in 0..19 {
        if !d.base.window() && (4..=10).contains(&k) {
            continue;
        }
        list.entry(quelle(d, k))
            .or_default()
            .push(format!("{} {}", feld(k), wert(&d.spec, k)));
    }
    list.into_iter()
        .map(|(q, values)| format!("{q}   ·   {}", values.join(", ")))
        .collect()
}

pub(crate) struct Vorlage {
    pub name: String,
    pub spec: Spec,
    pub id: Option<u32>,
}
impl Vorlage {
    pub fn neu(doc: &Doc, book: &Book, id: Option<u32>) -> Self {
        if let Some(id) = id.filter(|i| book.windows.contains_key(i)) {
            if let Some(b) = Basis::read(book.plan(doc, id), id).filter(|b| b.window()) {
                let spec = book.spec(&b);
                if (spec.total() - b.thickness).abs() < 0.05 && spec.validate(&b).is_ok() {
                    return Self {
                        id: Some(id),
                        name: format!("Projekt · F-{id:02}"),
                        spec,
                    };
                }
            }
        }
        Self {
            id: None,
            name: "Standard · 360 mm".into(),
            spec: Spec::for_wall(360.),
        }
    }
    pub fn ausnahme(&self, s: &Spec) -> bool {
        self.spec.wood != s.wood
            || self.spec.material() != s.material()
            || (0..4).any(|k| (s.get(k) - self.spec.get(k)).abs() > 0.05)
    }
    pub fn eintrag(&self, s: &Spec) -> String {
        let label = if self.ausnahme(s) {
            "Abweichender Wandaufbau"
        } else {
            "Wie Vorlage"
        };
        format!(
            "{label}   ·   {} mm   ·   {} / {}",
            s.total(),
            s.core_name(),
            s.insulation_name()
        )
    }
}

fn lage(old: &Item, new: &Item) -> String {
    let mut deltas = Vec::new();
    let shift = ((new.a - old.a) + (new.b - old.b)) * 500.;
    if shift.x.abs() > 0.01 || shift.y.abs() > 0.01 {
        deltas.push(format!("Mitte Δx {:+.1}, Δy {:+.1} mm", shift.x, shift.y));
    }
    for (name, a, b) in [
        ("Breite", old.a.dist(old.b), new.a.dist(new.b)),
        ("Brüstung", old.sill, new.sill),
        ("Sturz", old.sill + old.height, new.sill + new.height),
    ] {
        if (a - b).abs() > 1e-5 {
            deltas.push(format!("{name} {:.1} → {:.1} mm", a * 1000., b * 1000.))
        }
    }
    if old.host != new.host {
        deltas.push(format!("W-{:02} → W-{:02}", old.host, new.host))
    }
    deltas.join(" · ")
}

pub(crate) fn verschoben(book: &Book, d: &Draft, old: Option<&Doc>) -> String {
    let id = d.base.id;
    let Some(new) = d.base.members.iter().find(|i| i.id == id) else {
        return String::new();
    };
    let before = if let Some(doc) = old {
        doc.items.iter().find(|i| i.id == id && i.kind == new.kind)
    } else {
        book.history
            .iter()
            .rev()
            .find(|n| n.id == id && n.source.window())
            .and_then(|n| n.source.members.iter().find(|i| i.id == id))
    };
    before.map(|i| lage(i, new)).unwrap_or_default()
}

pub(crate) fn auftrag(
    book: &Book,
    d: &Draft,
    vorlage: &Vorlage,
    old: Option<&Doc>,
    anweisung: &str,
) -> String {
    let b = &d.base;
    let lage = verschoben(book, d, old);
    let pos = if lage.is_empty() {
        format!("Brüstung {} mm, Sturz {} mm", b.sill, b.sill + b.height)
    } else {
        lage
    };
    let v = &vorlage.spec;
    let vergleich = if vorlage.ausnahme(&d.was) {
        "Anderer Wandtyp. Keine Einrückung aus der Vorlage kopieren."
    } else {
        "Wandaufbau wie Vorlage."
    };
    let text=format!("{} · F-{:02} an W-{:02}. {}. D01 Fensterbank, D02 Laibung und D03 Sturz gemeinsam ausarbeiten. Nur Fensterparameter ändern. Wand und Bodenaufbau beibehalten. {} Vergleich {} mit {} mm Wand, Einrückung {} mm, Fuge {} mm, Überdämmung {} mm, Überstand {} mm, Neigung {}°. Prüfpunkt zur Verbindung nennen. Auftrag: {}",
        book.level_name(book.level(b.id)),b.id,b.wall,pos,vergleich,vorlage.name,v.total(),v.recess,v.gap,v.overlap,v.projection,v.slope,anweisung);
    text.chars().take(1700).collect()
}

pub(crate) fn gemeinsam(d: &Draft) -> bool {
    let mut allowed = d.was.clone();
    allowed.window_from(&d.spec);
    allowed != d.spec
}
pub(crate) fn bereit(doc: &Doc, book: &Book, d: &Draft) -> bool {
    d.base.window()
        && d.error.is_empty()
        && !gemeinsam(d)
        && d.fresh(doc, book)
        && d.spec.validate(&d.base).is_ok()
        && (d.spec.total() - d.base.thickness).abs() < 0.05
}

pub(crate) fn vergleich(ui: &mut Ui, d: &Draft, v: &Vorlage, book: &Book) -> Option<Cut> {
    let mut chosen = None;
    ui.columns(3, |cols| {
        for (ui, cut) in cols.iter_mut().zip([Cut::Sill, Cut::Jamb, Cut::Head]) {
            let width = ui.available_width();
            let (r, response) = ui.allocate_exact_size(vec2(width, width * 0.66), Sense::click());
            if ui.is_rect_visible(r) {
                ui.painter().rect_filled(r, 4, WHITE);
                let pen = ui.painter_at(r);
                crate::anschlusskante::bild(cut, &d.spec, &d.base, book).paint(&pen, r, true); // DET-05
            }
            if response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Diesen Anschluss im Detail öffnen")
                .clicked()
            {
                chosen = Some(cut)
            }
            ui.label(bold(format!("D{}   {}", cut.code(), cut.name()), 13.).color(TEAL));
        }
    });
    ui.add_space(4.);
    Grid::new(("anschlussvergleich", d.base.id))
        .striped(true)
        .min_col_width((ui.available_width() - 36.) / 5.)
        .spacing(vec2(7., 4.))
        .show(ui, |ui| {
            for label in ["Merkmal", &v.name, "Bestand", "Entwurf", "Herkunft"] {
                ui.label(bold(label, 12.));
            }
            ui.end_row();
            for k in [
                18, 17, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
            ] {
                let a = wert(&v.spec, k);
                let b = wert(&d.was, k);
                let c = wert(&d.spec, k);
                if a == b && b == c && !(4..=10).contains(&k) {
                    continue;
                }
                ui.label(txt(feld(k)));
                ui.label(txt(&a));
                ui.label(txt(&b));
                if c != b {
                    ui.label(bold(c, 12.).color(TEAL));
                } else if c != a {
                    ui.label(bold(c, 12.));
                } else {
                    ui.label(txt(c));
                }
                ui.label(txt(quelle(d, k)));
                ui.end_row();
            }
        });
    if gemeinsam(d) {
        ui.label(bold(format!("Gemeinsam genutzte Wand W-{:02} oder Platte geändert. Einzeln freigeben. Betroffen sind {}.",d.base.wall,d.base.affected()),12.).color(RED));
    }
    chosen
}

impl Plan {
    /// Synthetisches Haus mit zwölf ausgewählten Fenstern. Zwei andere
    /// Wandaufbauten erhalten ihre eigenen Rahmenlagen. Kein Modellaufruf.
    pub fn sample_connections(&mut self) {
        self.sample_workshop();
        for id in [21, 20, 60] {
            let Some(b) = Basis::read(self.book.plan(&self.doc, id), id) else {
                continue;
            };
            let mut s = self.book.spec(&b);
            match id {
                20 => {
                    s.assign_material(crate::detail::material::System::Reinforced);
                    s.recess = 115.;
                }
                60 => {
                    s.wood = true;
                    s.recess = 135.;
                }
                _ => {
                    s.projection = 55.;
                    s.slope = 5.;
                }
            }
            self.book.store(&b, &s);
        }
        *self.saved_book = self.book.clone();
        self.campaign = Default::default();
        self.campaign.template = Some(21);
        self.campaign.chosen = [18, 19, 20, 21, 22, 24, 54, 55, 56, 57, 58, 60]
            .into_iter()
            .collect();
        self.campaign.all_cuts = true;
        self.campaign.recess = 145.;
        self.campaign.gap = 15.;
        self.campaign.overlap = 35.;
        self.open_campaign();
        if let Err(e) = self.stage_group(false) {
            self.campaign.message = e;
        }
    }

    pub(crate) fn vorlage(&self) -> Vorlage {
        Vorlage::neu(&self.doc, &self.book, self.campaign.template)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> Plan {
        let mut p = Plan::new(&Context::default());
        p.sample_connections();
        assert!(p.campaign.message.is_empty(), "{}", p.campaign.message);
        p
    }
    #[test]
    fn zwoelf_fenster_zwei_wandabweichungen_und_drei_schnitte() {
        let mut p = plan();
        let v = p.vorlage();
        assert_eq!(v.id, Some(21));
        assert_eq!(p.ng.drafts.len(), 12);
        assert!(p.ng.busy.is_none() && p.ng.queue.is_empty());
        let mut abweichungen = Vec::new();
        for (&id, d) in &p.ng.drafts {
            assert!(bereit(&p.doc, &p.book, d));
            if v.ausnahme(&d.was) {
                assert_eq!(d.was.recess, d.spec.recess);
                abweichungen.push(id);
            } else {
                assert_eq!(d.spec.recess, 145.);
            }
            assert_eq!(d.spec.gap, 15.);
            assert_eq!(d.spec.overlap, 35.);
            for cut in [Cut::Sill, Cut::Jamb, Cut::Head] {
                let _bild = Bild::build(cut, &d.spec, &d.base);
            }
        }
        assert_eq!(abweichungen, [20, 60]);
        let vorher = p.book.clone();
        p.take_group().unwrap();
        assert_eq!(p.book.history.len(), 12);
        assert_eq!(p.book.windows[&20].recess, 115.);
        assert_eq!(p.book.windows[&60].recess, 135.);
        let (_, read) =
            crate::detail::decode(crate::detail::encode(&p.doc, &p.book).as_bytes()).unwrap();
        for n in &read.history {
            let text = n.origin.join(" ");
            assert!(text.contains("Direkteingabe"));
            for k in 0..19 {
                assert!(text.contains(feld(k)), "{}", feld(k));
            }
        }
        p.history(false);
        assert_eq!(p.book, vorher);
    }
    #[test]
    fn geaenderte_lage_und_gemeinsamer_boden_bleiben_zur_einzelpruefung() {
        let mut p = plan();
        let mut neu = p.doc.clone();
        neu.items.iter_mut().find(|i| i.id == 18).unwrap().sill += 0.05;
        p.try_commit_all(neu, p.book.clone(), true).unwrap();
        p.ng.drafts.get_mut(&20).unwrap().spec.impact += 5.;
        assert!(p.take_group().is_err());
        let rest =
            p.ng.drafts
                .iter()
                .filter(|(_, d)| bereit(&p.doc, &p.book, d))
                .map(|(&id, _)| id)
                .collect();
        p.campaign.chosen = rest;
        assert!(!p.campaign.chosen.contains(&18) && !p.campaign.chosen.contains(&20));
        p.take_group().unwrap();
        assert!(p.ng.drafts.contains_key(&18) && p.ng.drafts.contains_key(&20));
        assert!(!p.book.history.iter().any(|n| n.id == 18 || n.id == 20));
    }
    #[test]
    fn automatische_lageaenderung_uebergibt_delta_an_echten_auftragsweg() {
        let mut p = Plan::new(&Context::default());
        p.sample_workshop();
        p.ng.auto = true;
        let mut neu = p.doc.clone();
        let f = neu.items.iter_mut().find(|i| i.id == 18).unwrap();
        f.a.y += 0.08;
        f.b.y += 0.08;
        // DET-01: Verschieben entlang der Wand allein ändert keinen Anschluss.
        // Erst die höhere Brüstung merkt das Fenster vor, das Lagedelta reist mit.
        f.sill += 0.05;
        p.try_commit_all(neu, p.book.clone(), true).unwrap();
        let auftrag = &p.ng.briefs[&18];
        for word in ["D01", "D02", "D03", "Δy +80.0", "Brüstung", "W-06"] {
            assert!(auftrag.request.contains(word), "{}", auftrag.request);
        }
        assert!(auftrag.ai && p.ng.busy.is_none());
    }
    #[test]
    fn korrigierter_ki_wert_bleibt_von_unveraenderten_feldern_getrennt() {
        let mut p = Plan::new(&Context::default());
        p.sample_workshop();
        p.open_campaign();
        p.campaign.chosen = [21].into_iter().collect();
        p.stage_group(true).unwrap();
        let d = &p.ng.briefs[&21];
        let mut parsed=crate::assistenz::parse(d,r#"{"set":{"projection":65,"gap":14,"overlap":36},"reason":"Laibung angepasst.","check":"Wie trifft die Bank auf den Putz?"}"#).unwrap();
        parsed.edited = true;
        parsed.spec.overlap = 32.;
        assert_eq!(quelle(&parsed, 7), "Handkorrektur");
        assert_eq!(quelle(&parsed, 6), "Lokale KI");
        assert_eq!(quelle(&parsed, 11), "Geschossplatte");
        assert_eq!(quelle(&parsed, 5), "Vorlage nach Wanddicke");
        let (_, book) = parsed.checked(&p.doc, &p.book).unwrap();
        let sources = book.history.last().unwrap().origin.join(" ");
        assert!(sources.contains("Handkorrektur") && sources.contains("Lokale KI"));
        assert!(sources.contains("32 mm") && sources.contains("65 mm"));
    }
}
