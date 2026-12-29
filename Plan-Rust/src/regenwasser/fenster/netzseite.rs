//! REG-04 · Seite „Grundstück“ im Bereich „Dachentwässerung“: Lageplan mit
//! Senken, Überlaufwegen, Quellen und Leitungen, daneben Mengen je Strecke und
//! Ziel, Rechenweg, Befunde und die Angaben mit Quelle.
use super::formular::{belegfelder, textfeld};
use super::*;
use crate::app::{EDGE, GUT, SUB, TEAL, WARNUNG};
use crate::aussenleitungen::{hausumriss, laeufe, malen, zeichnung, Sparte, Teil};
use crate::regenwasser::speicher::Anlage;
use crate::regenwasser::verbund::{
    auswerten as verfolgen, senkentext, stellenname, streckenname, titel, ueberlaufstelle, wegtext, werte,
    zuordnung, Endziel, Ergebnis, Quelle, Quellart, Schluss, Verbund,
};
use crate::trinkwasser::nachweis;

/// So nah muss ein Klick liegen, in Bildpunkten.
const TREFFER: f32 = 14.;

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::regenwasser) enum Wahl {
    #[default]
    Nichts,
    Quelle(String),
    Strecke(String),
    Senke(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sicht {
    zoom: f32,
    verschub: Vec2,
}
impl Default for Sicht {
    fn default() -> Self {
        Self { zoom: 1., verschub: Vec2::ZERO }
    }
}

/// Eingabe für genau eine Angabe.
#[derive(Clone, Debug, PartialEq)]
struct Eingabe {
    stelle: String,
    name: String,
    /// Abflussbeiwert als Text. `None` steht für die Eingabe eines Ziels.
    wert: Option<String>,
    ziel: Option<Endziel>,
    beleg: Beleg,
}
impl Eingabe {
    fn vorgang(&self) -> R<Vorgang> {
        let (stelle, beleg) = (self.stelle.clone(), self.beleg.clone());
        match &self.wert {
            Some(t) => {
                let wert = t.trim().replace(',', ".").parse::<f64>();
                let wert = wert.map_err(|_| "Den Abflussbeiwert als Zahl über 0 bis 1 eintragen.")?;
                Ok(Vorgang::NetzbeiwertSetzen { stelle, wert, beleg })
            }
            None => {
                let ziel = self.ziel.clone().ok_or("Zuerst ein Ziel wählen.")?;
                Ok(Vorgang::NetzzielSetzen { stelle, ziel, beleg })
            }
        }
    }
}

/// Ergebnis zu genau einem Planstand und einer vorgemerkten Änderung.
struct Stand {
    revision: [u64; 2],
    vorgemerkt: Option<Vorgang>,
    ergebnis: R<Ergebnis>,
    verbund: Verbund,
    /// Fallrohre, die nicht zu ihrer Leitung passen.
    ungleich: usize,
}

#[derive(Default)]
pub(in crate::regenwasser) struct Netzseite {
    pub wahl: Wahl,
    eingabe: Option<(Eingabe, Eingabe)>,
    /// Geprüfte, noch nicht übernommene Änderung.
    pub vorgemerkt: Option<Vorgang>,
    stand: Option<Stand>,
    sicht: Sicht,
}
impl Netzseite {
    pub fn offen(&self) -> bool {
        let geaendert = self.eingabe.as_ref().is_some_and(|(neu, alt)| neu != alt);
        self.vorgemerkt.is_some() || geaendert
    }
    pub fn verwerfen(&mut self) {
        self.vorgemerkt = None;
        self.eingabe = None;
    }
    fn beginnen(&mut self, e: Eingabe) {
        self.vorgemerkt = None;
        self.eingabe = Some((e.clone(), e));
    }
}

impl Plan {
    /// Rechnet nur bei geändertem Plan oder neuer Vormerkung.
    pub(super) fn netz_rechnen(&self, e: &mut Editor) {
        if e.seite != Seite::Netz {
            return;
        }
        let revision = self.entwaesserung_stand();
        let x = &mut e.netz;
        if x.stand.as_ref().is_some_and(|s| s.revision == revision && s.vorgemerkt == x.vorgemerkt) {
            return;
        }
        let neu = x.vorgemerkt.as_ref().map(|v| v.anwenden(&self.book));
        let book = match &neu {
            Some(Ok((b, _))) => b,
            _ => &self.book,
        };
        let ergebnis = match &neu {
            Some(Err(g)) => Err(g.clone()),
            _ => verfolgen(&self.doc, book),
        };
        let ungleich = ergebnis.as_ref().map_or(0, |x| zuordnung(book, &x.wege).len());
        x.stand = Some(Stand {
            revision,
            vorgemerkt: x.vorgemerkt.clone(),
            ergebnis,
            verbund: book.regenwasser.verbund.clone(),
            ungleich,
        });
    }

    pub(super) fn netz_vormerken(&self, e: &mut Editor, v: Vorgang) -> R<()> {
        v.anwenden(&self.book)?;
        e.netz.eingabe = None;
        e.netz.vorgemerkt = Some(v);
        Ok(())
    }

    pub(super) fn netz_uebernehmen(&mut self, e: &mut Editor) -> R<()> {
        let v = e.netz.vorgemerkt.clone().ok_or("Es ist nichts vorgemerkt.")?;
        self.regenwasser_setzen(&[v])?;
        e.beenden();
        e.letzter = Some(self.entwaesserung_stand());
        Ok(())
    }

    /// Prüfbilder mit dem synthetischen Abnahmefall: Überlauf, Strecke mit
    /// Rechenweg, Grenzfall ohne Ziel und Eingabe eines Ziels.
    pub(crate) fn entwaesserung_zeigen(&mut self, ix: usize) {
        use crate::regenwasser::verbund::beispiel;
        let doc = Doc::default();
        let book = beispiel::projekt(&doc, [200., 60.], ix < 2).expect("Prüffall");
        self.load_project(doc, book, "Grundstücksentwässerung");
        self.entry.open = false;
        *self.entwaesserung = Editor::default();
        self.entwaesserung_oeffnen(None);
        let e = &mut self.entwaesserung;
        e.seite = Seite::Netz;
        match ix {
            0 => e.netz.wahl = Wahl::Senke(1),
            1 => e.netz.wahl = Wahl::Strecke("AL-03-1".into()),
            2 => {}
            _ => e.netz.beginnen(ziel_eingabe("AL-03", "Ende von AL-03".into(), &Verbund::default())),
        }
    }
}

pub(super) fn zeigen(ui: &mut Ui, u: &Umfeld, e: &mut Editor) -> Option<Tat> {
    const SPALTE: f32 = 480.;
    let s = e.netz.stand.take()?;
    let tat = if u.w >= 1000. {
        ui.horizontal_top(|ui| {
            let links = vec2(u.w - SPALTE - 32., u.h);
            feld(ui, links, |ui| lageplan(ui, links, u, &mut e.netz, &s));
            ui.add_space(12.);
            feld(ui, vec2(SPALTE, u.h), |ui| spalte(ui, u.h, u, e, &s))
        })
        .inner
    } else {
        let oben = vec2(u.w, (u.h * 0.4).max(140.));
        feld(ui, oben, |ui| lageplan(ui, oben, u, &mut e.netz, &s));
        let h = (u.h - oben.y - 12.).max(190.);
        feld(ui, vec2(u.w, h), |ui| spalte(ui, h, u, e, &s))
    };
    e.netz.stand = Some(s);
    tat
}

fn regensparte(s: Sparte) -> bool {
    matches!(s, Sparte::Regenwasser | Sparte::Mischwasser)
}
/// Hat die Quelle ein Ziel?
fn versorgt(q: &Quelle) -> bool {
    matches!(q.schluss, Schluss::Ziel { .. })
}

/// Lageplan. Ein Klick wählt Quelle, Senke oder Strecke.
fn lageplan(ui: &mut Ui, groesse: Vec2, u: &Umfeld, n: &mut Netzseite, s: &Stand) {
    let (r, p) = ui.allocate_painter(groesse, Sense::click_and_drag());
    let flaeche = r.rect;
    p.rect_filled(flaeche, 9, WHITE);
    let rahmen = Stroke::new(1_f32, EDGE);
    let klein = FontId::proportional(11.);
    let Ok(x) = &s.ergebnis else {
        p.rect_stroke(flaeche, 9, rahmen, StrokeKind::Inside);
        return;
    };
    let w = &x.wege;
    let gelaende = u.book.site.koordination().ok();
    let grenze = gelaende.as_ref().map(|k| k.grenze()).unwrap_or_default();
    let haus = hausumriss(u.book).unwrap_or_default();
    let mut alle: Vec<Pt> = grenze.iter().chain(&haus).copied().collect();
    alle.extend(w.strecken.iter().flat_map(|s| s.lage));
    alle.extend(w.quellen.iter().filter_map(|q| q.ort));
    if alle.is_empty() {
        alle.extend(u.doc.items.iter().flat_map(|i| [i.a, i.b]));
    }
    let Some(&erster) = alle.first() else {
        let t = "Noch kein Gelände, keine Leitung und keine Quelle.";
        p.text(flaeche.center(), Align2::CENTER_CENTER, t, FontId::proportional(13.), SUB);
        p.rect_stroke(flaeche, 9, rahmen, StrokeKind::Inside);
        return;
    };
    let (min, max) = alle.iter().fold((erster, erster), |(lo, hi), q| {
        (Pt::new(lo.x.min(q.x), lo.y.min(q.y)), Pt::new(hi.x.max(q.x), hi.y.max(q.y)))
    });
    let mitte = (min + max) * 0.5;
    let frei = (flaeche.size() - vec2(70., 70.)).max(vec2(20., 20.));
    let passend = (frei.x / ((max.x - min.x) as f32).max(1.)).min(frei.y / ((max.y - min.y) as f32).max(1.));
    let sicht = &mut n.sicht;
    if r.dragged() {
        sicht.verschub += r.drag_delta();
    }
    if let Some(zeiger) = r.hover_pos() {
        let alt = sicht.zoom;
        sicht.zoom = (alt * ui.input(|i| i.zoom_delta())).clamp(0.3, 60.);
        // Die Stelle unter dem Zeiger bleibt stehen.
        let ab = zeiger - flaeche.center() - sicht.verschub;
        sicht.verschub += ab * (1. - sicht.zoom / alt);
    }
    let scale = passend.max(0.01) * sicht.zoom;
    let o = flaeche.center() + sicht.verschub - vec2(mitte.x as f32, mitte.y as f32) * scale;
    let map = |q: Pt| o + vec2(q.x as f32, q.y as f32) * scale;
    let schrift = |q: Pos2, t: String, c: Color32| {
        p.text(q + vec2(8., 4.), Align2::LEFT_TOP, t, klein.clone(), c);
    };
    let ring = |k: &[Pt], s: Stroke| {
        if k.len() > 2 {
            p.add(Shape::closed_line(k.iter().map(|q| map(*q)).collect(), s));
        }
    };
    ring(&grenze, Stroke::new(1_f32, SUB));
    ring(&haus, Stroke::new(2_f32, INK));

    // Senken mit Wasserfläche und Überlaufweg.
    let leer = Default::default();
    let o = x.gelaende.as_ref().unwrap_or(&leer);
    for s in &o.senken {
        let an = n.wahl == Wahl::Senke(s.nummer);
        for k in s.wasser.iter().filter(|k| k.len() > 2) {
            let k: Vec<Pos2> = k.iter().map(|q| map(*q)).collect();
            p.add(Shape::convex_polygon(k, TEAL.gamma_multiply(if an { 0.4 } else { 0.22 }), Stroke::NONE));
        }
        let tief = map(Pt::new(s.ort[0], s.ort[1]));
        p.circle_filled(tief, 3.5, TEAL);
        let tiefe = s.tiefe.map_or(String::new(), |t| format!(" · {} m tief", zahl(t, 2)));
        schrift(tief, format!("Senke {}{tiefe}", s.nummer), INK);
        let Some(v) = &s.ueber else { continue };
        let farbe = if v.kontrolliert() { TEAL } else { RED };
        let weg: Vec<Pos2> = v.weg.iter().map(|q| map(*q)).collect();
        p.extend(Shape::dashed_line(&weg, Stroke::new(if an { 3_f32 } else { 2. }, farbe), 6., 4.));
        if let [.., a, b] = weg[..] {
            if (b - a).length() > 6. {
                p.arrow(b - (b - a).normalized() * 6., (b - a).normalized() * 6., Stroke::new(2_f32, farbe));
            }
        }
        let stelle = map(Pt::new(v.stelle[0], v.stelle[1]));
        p.circle(stelle, 5., WHITE, Stroke::new(2_f32, farbe));
        schrift(stelle, format!("Überlauf {} m", zahl(v.stelle[2], 2)), farbe);
    }
    for f in &o.anlagen {
        let k: Vec<Pos2> = f.punkte.iter().map(|q| map(*q)).collect();
        match k.len() {
            0 | 1 => {}
            2 => {
                p.line_segment([k[0], k[1]], Stroke::new(4_f32, INK));
            }
            _ => {
                p.add(Shape::closed_line(k, Stroke::new(2_f32, INK)));
            }
        }
    }

    // Leitungen wie im Bereich „Leitungen & Hausanschlüsse“.
    let mut e = u.book.aussenleitungen.clone();
    e.leitungen.retain(|_, l| regensparte(l.sparte));
    e.schaechte.retain(|_, s| regensparte(s.sparte));
    let alle = laeufe(u.doc, u.book);
    malen(&p, &zeichnung(&e, &alle), None, scale, map);
    let gewaehlt: Vec<usize> = match &n.wahl {
        Wahl::Quelle(k) => w.quellen.iter().find(|q| q.key == *k).map_or(vec![], |q| q.weg.clone()),
        Wahl::Strecke(k) => (0..w.strecken.len()).filter(|&i| w.strecken[i].key == *k).collect(),
        _ => vec![],
    };
    for i in gewaehlt {
        p.line_segment(w.strecken[i].lage.map(map), Stroke::new(5_f32, HAUPT.gamma_multiply(0.55)));
    }
    for q in &w.quellen {
        let Some(ort) = q.ort.map(map) else { continue };
        let farbe = if versorgt(q) { GUT } else { WARNUNG };
        let radius = if n.wahl == Wahl::Quelle(q.key.clone()) { 8. } else { 5. };
        p.circle(ort, radius, farbe, Stroke::new(1.5_f32, WHITE));
        schrift(ort + vec2(0., 10.), q.name.clone(), SUB);
    }
    for (k, ort) in &w.enden {
        let ort = map(*ort);
        match s.verbund.ziele.get(k) {
            Some(z) => {
                p.rect_filled(Rect::from_center_size(ort, vec2(11., 11.)), 2, GUT);
                schrift(ort, z.ziel.titel(), INK);
            }
            None => {
                p.circle_stroke(ort, 7., Stroke::new(2.5_f32, WARNUNG));
                schrift(ort, format!("{k} ohne Ziel"), WARNUNG);
            }
        }
    }
    p.rect_stroke(flaeche, 9, rahmen, StrokeKind::Inside);
    let t = "Klick zeigt Weg und Rechnung";
    p.text(flaeche.left_bottom() + vec2(10., -8.), Align2::LEFT_BOTTOM, t, klein.clone(), SUB);
    if flaeche.width() > 520. {
        let t = "Ziehen verschiebt, Strg+Mausrad zoomt";
        p.text(flaeche.right_bottom() + vec2(-10., -8.), Align2::RIGHT_BOTTOM, t, klein.clone(), SUB);
    }
    if n.sicht != Sicht::default() {
        let ort = Rect::from_min_size(flaeche.right_top() + vec2(-106., 8.), vec2(98., 30.));
        if ui.put(ort, Button::new("Alles zeigen")).clicked() {
            n.sicht = Sicht::default();
            return;
        }
    }
    let Some(q) = r.clicked().then(|| r.interact_pointer_pos()).flatten() else { return };
    let mut nah: Vec<(f32, Wahl)> = Vec::new();
    for x in &w.quellen {
        if let Some(ort) = x.ort {
            nah.push((map(ort).distance(q), Wahl::Quelle(x.key.clone())));
        }
    }
    for x in &o.senken {
        nah.push((map(Pt::new(x.ort[0], x.ort[1])).distance(q), Wahl::Senke(x.nummer)));
    }
    let punkt = nah.into_iter().filter(|x| x.0 <= TREFFER).min_by(|a, b| a.0.total_cmp(&b.0));
    let strecke = || {
        let abstand = |s: &crate::regenwasser::verbund::Strecke| {
            let [a, b] = s.lage.map(map);
            let t = ((q - a).dot(b - a) / (b - a).length_sq().max(1e-6)).clamp(0., 1.);
            (a + (b - a) * t).distance(q)
        };
        let alle = w.strecken.iter().map(|s| (abstand(s), Wahl::Strecke(s.key.clone())));
        alle.filter(|x| x.0 <= TREFFER).min_by(|a, b| a.0.total_cmp(&b.0))
    };
    n.wahl = punkt.or_else(strecke).map_or(Wahl::Nichts, |x| x.1);
}

fn ziel_eingabe(stelle: &str, name: String, v: &Verbund) -> Eingabe {
    let alt = v.ziele.get(stelle);
    let leer = Beleg { quelle: String::new(), stand: String::new() };
    Eingabe {
        stelle: stelle.into(),
        name,
        wert: None,
        ziel: alt.map(|z| z.ziel.clone()),
        beleg: alt.map_or(leer, |z| z.beleg.clone()),
    }
}

fn spalte(ui: &mut Ui, h: f32, u: &Umfeld, e: &mut Editor, s: &Stand) -> Option<Tat> {
    if e.verwerfen {
        let mut tat = None;
        ui.label(bold("Eingaben verwerfen?", 14.).color(RED));
        ui.horizontal_wrapped(|ui| {
            if ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
            if ui.add(knopf("Weiter bearbeiten", true)).clicked() {
                tat = Some(Tat::Weiter);
            }
        });
        return tat;
    }
    if e.netz.eingabe.is_some() {
        return eingabe(ui, h, &mut e.netz);
    }
    let fuss = if e.netz.vorgemerkt.is_some() { 84. } else { 0. };
    let mut tat = ScrollArea::vertical()
        .id_salt("regen-netz")
        .max_height((h - fuss).max(110.))
        .auto_shrink([false, false])
        .show(ui, |ui| match &s.ergebnis {
            Ok(x) => uebersicht(ui, u, &mut e.netz, s, x),
            Err(g) => {
                ui.label(txt(g.as_str()).color(RED));
                None
            }
        })
        .inner;
    if e.netz.vorgemerkt.is_some() {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Vorschau · noch nicht übernommen", 13.).color(TEAL));
            if ui.add_enabled(s.ergebnis.is_ok(), knopf("Übernehmen", true)).clicked() {
                tat = Some(Tat::NetzUebernehmen);
            }
            if ui.add(knopf("Verwerfen", false)).clicked() {
                tat = Some(Tat::Verwerfen);
            }
        });
    }
    tat
}

/// Eingabefelder für ein Ziel oder einen Abflussbeiwert.
fn eingabe(ui: &mut Ui, h: f32, n: &mut Netzseite) -> Option<Tat> {
    let (f, _) = n.eingabe.as_mut()?;
    let mut tat = None;
    ScrollArea::vertical().id_salt("regen-netz-eingabe").max_height((h - 56.).max(110.)).show(ui, |ui| {
        ui.label(bold(f.name.as_str(), 15.));
        if let Some(wert) = &mut f.wert {
            textfeld(ui, "Abflussbeiwert", "Wert über 0 bis 1", wert);
        } else {
            ui.label(txt("Wohin läuft das Wasser?"));
            let eigen = Anlage::ALLE.iter().find(|a| ueberlaufstelle(**a) == f.stelle);
            for z in [Endziel::Rueckhaltung {}, Endziel::Versickerung {}] {
                // Ein Speicher läuft nicht in sich selbst über.
                if eigen.copied() != z.anlage() || eigen.is_none() {
                    let titel = z.titel();
                    ui.radio_value(&mut f.ziel, Some(z), titel);
                }
            }
            let an = matches!(f.ziel, Some(Endziel::Anschluss { .. }));
            if ui.radio(an, "Anschluss").clicked() && !an {
                f.ziel = Some(Endziel::Anschluss { name: String::new() });
            }
            if let Some(Endziel::Anschluss { name }) = &mut f.ziel {
                textfeld(ui, "Name des Anschlusses", "Kanal, Graben, Vorfluter …", name);
            }
        }
        belegfelder(ui, &mut f.beleg);
    });
    let mut zu = false;
    ui.horizontal_wrapped(|ui| {
        let vorgang = f.vorgang();
        let k = ui.add_enabled(vorgang.is_ok(), knopf("Vorschau", true));
        let k = match &vorgang {
            Err(g) => k.on_disabled_hover_text(g.as_str()),
            Ok(_) => k,
        };
        if let (true, Ok(v)) = (k.clicked(), vorgang) {
            tat = Some(Tat::NetzVormerken(v));
        }
        zu = ui.add(knopf("Abbrechen", false)).clicked();
    });
    if zu {
        n.eingabe = None;
    }
    tat
}

fn uebersicht(ui: &mut Ui, u: &Umfeld, n: &mut Netzseite, s: &Stand, x: &Ergebnis) -> Option<Tat> {
    let w = &x.wege;
    let mut tat = None;
    match &u.book.regenwasser.regen {
        Some(r) => ui.label(txt(format!(
            "Regenspende {} l/(s·ha) über {} min · {} · {}",
            zahl(r.spende, 1),
            zahl(r.dauer, 0),
            r.beleg.quelle,
            r.beleg.stand
        ))),
        None => ui.label(txt("Regenspende fehlt. Sie steht auf der Seite „Dachflächen“ oder kommt vom KI-Agenten.").color(WARNUNG)),
    };
    if w.quellen.is_empty() {
        ui.label(txt("Noch keine Quelle. Fallrohre, Anlagen im Gelände, Vordächer, Wintergärten und Balkone mit Rinne oder Ablauf erscheinen hier von selbst."));
    }
    ui.add_space(4.);
    for g in &w.gruppen {
        let farbe = if g.ziel.is_some() { INK } else { WARNUNG };
        ui.label(bold(g.titel(), 14.).color(farbe));
        ui.label(txt(werte(&x.ziel(g))));
    }
    if s.ungleich > 0 && n.vorgemerkt.is_none() {
        ui.add_space(4.);
        if ui.add(knopf("Zuordnung der Fallrohre angleichen", false)).clicked() {
            tat = Some(Tat::NetzVormerken(Vorgang::Netzzuordnung));
        }
    }
    let zeile = |ui: &mut Ui, wahl: &mut Wahl, neu: Wahl, name: String, farbe: Color32| {
        let an = *wahl == neu;
        if ui.selectable_label(an, txt(name).color(farbe)).clicked() {
            *wahl = if an { Wahl::Nichts } else { neu };
        }
    };
    if !w.quellen.is_empty() {
        ui.add_space(6.);
        ui.label(bold("Quellen und Wege", 13.));
    }
    for q in &w.quellen {
        let farbe = if versorgt(q) { INK } else { WARNUNG };
        zeile(ui, &mut n.wahl, Wahl::Quelle(q.key.clone()), format!("{} · {}", q.name, wegtext(w, q)), farbe);
        ui.label(txt(werte(&x.quelle(q))).color(SUB));
    }
    if w.strecken.iter().any(|s| !s.quellen.is_empty()) {
        ui.add_space(6.);
        ui.label(bold("Strecken", 13.));
    }
    for t in w.strecken.iter().filter(|s| !s.quellen.is_empty()) {
        let text = format!("{} · {}", streckenname(&t.key), werte(&x.strecke(t)));
        zeile(ui, &mut n.wahl, Wahl::Strecke(t.key.clone()), text, INK);
        if n.wahl == Wahl::Strecke(t.key.clone()) {
            let namen: Vec<&str> = t.quellen.iter().map(|&i| w.quellen[i].name.as_str()).collect();
            ui.label(txt(format!("{} · aus {}", Teil::Leitung(t.leitung).kennung(), namen.join(", "))).color(SUB));
        }
    }
    if let Some(o) = x.gelaende.as_ref().filter(|o| !o.senken.is_empty()) {
        ui.add_space(6.);
        ui.label(bold("Senken im Gelände", 13.));
        for t in &o.senken {
            let texte = senkentext(t);
            zeile(ui, &mut n.wahl, Wahl::Senke(t.nummer), format!("Senke {}", t.nummer), INK);
            for z in texte {
                ui.label(txt(z).color(SUB));
            }
        }
    }
    if let Some(t) = angaben(ui, u, n, s, x) {
        tat = Some(t);
    }
    nachweis::befunde(ui, &x.meldungen, None);
    ui.add_space(6.);
    // Mit einer Auswahl steht hier nur ihr eigener Rechenweg.
    let nur: Option<Vec<String>> = match &n.wahl {
        Wahl::Quelle(k) => Some(vec![format!("quelle/{k}"), format!("menge/{k}")]),
        Wahl::Strecke(k) => Some(vec![format!("strecke/{k}"), format!("fluss/{k}")]),
        _ => None,
    };
    ui.label(bold(if nur.is_some() { "Rechenweg zur Auswahl" } else { "Rechenweg" }, 13.));
    let name = |k: &str| {
        let passt = nur.as_ref().is_none_or(|l| l.iter().any(|x| x == k));
        passt.then(|| titel(w, k)).flatten()
    };
    nachweis::rechenweg(ui, &x.stand, "regen-netz", &name);
    ui.add_space(4.);
    ui.label(txt("Mengen ohne Rohrbemessung, Fließzeit und Rückstau. Kein Nachweis nach einer Norm.").color(SUB));
    tat
}

/// Ziele und Abflussbeiwerte mit Quelle, dazu Stellen, an denen sie fehlen.
fn angaben(ui: &mut Ui, u: &Umfeld, n: &mut Netzseite, s: &Stand, x: &Ergebnis) -> Option<Tat> {
    let (w, v) = (&x.wege, &s.verbund);
    let mut tat = None;
    let mit_flaeche = |q: &&Quelle| matches!(q.art, Quellart::Vorbau | Quellart::Balkon);
    let mut stellen: Vec<String> = w.enden.keys().cloned().collect();
    stellen.extend(w.quellen.iter().filter(mit_flaeche).filter(|q| !q.an_leitung()).map(|q| q.key.clone()));
    for &a in Anlage::ALLE {
        let da = w.gruppen.iter().any(|g| g.ziel.as_ref().and_then(Endziel::anlage) == Some(a));
        if da || !a.angaben(&u.book.regenwasser).is_empty() {
            stellen.push(ueberlaufstelle(a));
        }
    }
    // Angaben zu Stellen, die es nicht mehr gibt, bleiben entfernbar.
    stellen.extend(v.ziele.keys().filter(|k| !stellen.contains(k)).cloned().collect::<Vec<_>>());
    if !stellen.is_empty() {
        ui.add_space(6.);
        ui.label(bold("Ziele", 13.));
    }
    let frei = n.vorgemerkt.is_none();
    for k in &stellen {
        let name = match stellenname(u.book, k) {
            Ok(t) if w.enden.contains_key(k) => format!("Ende von {t}"),
            Ok(t) => t,
            Err(_) => format!("{k} · fehlt im Projekt"),
        };
        let alt = v.ziele.get(k);
        let text = alt.map_or("Ziel offen".into(), |z| {
            format!("{} · {} · {}", z.ziel.titel(), z.beleg.quelle, z.beleg.stand)
        });
        ui.push_id(("netzziel", k), |ui| {
            ui.label(txt(format!("{name} · {text}")).color(if alt.is_some() { INK } else { WARNUNG }));
            ui.horizontal(|ui| {
                let wort = if alt.is_some() { "Ziel ändern" } else { "Ziel eintragen" };
                if ui.add_enabled(frei, Button::new(wort)).clicked() {
                    n.beginnen(ziel_eingabe(k, name.clone(), v));
                }
                if alt.is_some() && ui.add_enabled(frei, Button::new("Entfernen")).clicked() {
                    tat = Some(Tat::NetzVormerken(Vorgang::NetzzielEntfernen { stelle: k.clone() }));
                }
            });
        });
    }
    let mut flaechen: Vec<(String, String)> =
        w.quellen.iter().filter(mit_flaeche).map(|q| (q.key.clone(), q.name.clone())).collect();
    for k in v.beiwerte.keys() {
        if !flaechen.iter().any(|f| f.0 == *k) {
            flaechen.push((k.clone(), stellenname(u.book, k).unwrap_or_else(|_| format!("{k} · fehlt im Projekt"))));
        }
    }
    if !flaechen.is_empty() {
        ui.add_space(6.);
        ui.label(bold("Abflussbeiwerte", 13.));
    }
    for (k, name) in flaechen {
        let alt = v.beiwerte.get(&k);
        let text = alt.map_or("offen".into(), |w| {
            format!("{} · {} · {}", zahl(w.wert, 2), w.beleg.quelle, w.beleg.stand)
        });
        ui.push_id(("netzbeiwert", &k), |ui| {
            ui.label(txt(format!("{name} · {text}")).color(if alt.is_some() { INK } else { WARNUNG }));
            ui.horizontal(|ui| {
                let wort = if alt.is_some() { "Beiwert ändern" } else { "Beiwert eintragen" };
                if ui.add_enabled(frei, Button::new(wort)).clicked() {
                    let leer = Beleg { quelle: String::new(), stand: String::new() };
                    n.beginnen(Eingabe {
                        stelle: k.clone(),
                        name: format!("{name} · Abflussbeiwert"),
                        wert: Some(alt.map_or(String::new(), |w| w.wert.to_string().replace('.', ","))),
                        ziel: None,
                        beleg: alt.map_or(leer, |w| w.beleg.clone()),
                    });
                }
                if alt.is_some() && ui.add_enabled(frei, Button::new("Entfernen")).clicked() {
                    tat = Some(Tat::NetzVormerken(Vorgang::NetzbeiwertEntfernen { stelle: k.clone() }));
                }
            });
        });
    }
    tat
}
