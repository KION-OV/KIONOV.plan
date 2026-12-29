//! PLN-17 · Verlegung eines Fußbodenaufbaus: Richtung, Verband, Format,
//! Fugen, Gefälle und Bodenabläufe. Die Angaben gehören zum Bauteil und stehen
//! im Bodenplan. Was fehlt, bleibt offen.
//!
//! Gefälle: Der Rand der Fläche liegt waagerecht auf dem Fertigfußboden. Das
//! eingegebene Gefälle gilt auf dem längsten Weg zum Ablauf, kürzere Wege sind
//! steiler. Bei mehreren Abläufen entwässert jede Stelle zum nächsten, die
//! Grenze dazwischen liegt wieder auf dem Fertigfußboden.
use super::ansicht::komma;
use super::geometrie::{abziehen, aus_kontur, inhalt, raender, schneiden, strecken, Flaeche};
use super::{Art, Ausbau, Stoff, R};
use crate::app::{bold, txt, SUB};
use crate::kern::Pt;
use eframe::egui::{Button, ComboBox, DragValue, Ui};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Muster {
    Kreuzfuge,
    Halbverband,
    Drittelverband,
    Wild,
    Fischgraet,
}
impl Muster {
    pub const ALLE: [Self; 5] = [Self::Kreuzfuge, Self::Halbverband, Self::Drittelverband, Self::Wild, Self::Fischgraet];
    pub fn label(self) -> &'static str {
        match self {
            Self::Kreuzfuge => "Kreuzfuge",
            Self::Halbverband => "Halbverband",
            Self::Drittelverband => "Drittelverband",
            Self::Wild => "wilder Verband",
            Self::Fischgraet => "Fischgrät",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fugenart {
    Bewegung,
    Schein,
    Gebaeude,
}
impl Fugenart {
    pub const ALLE: [Self; 3] = [Self::Bewegung, Self::Schein, Self::Gebaeude];
    pub fn label(self) -> &'static str {
        match self {
            Self::Bewegung => "Bewegungsfuge",
            Self::Schein => "Scheinfuge",
            Self::Gebaeude => "Gebäudetrennfuge",
        }
    }
    pub fn kuerzel(self) -> &'static str {
        match self {
            Self::Bewegung => "BWF",
            Self::Schein => "SF",
            Self::Gebaeude => "GTF",
        }
    }
}

/// Fuge in Estrich und Belag als gerade Strecke im Grundriss.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fuge {
    pub von: Pt,
    pub bis: Pt,
    pub art: Fugenart,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bodenablauf {
    pub punkt: Pt,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Nennweite DN. Ohne Angabe steht sie im Plan als offen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nennweite: Option<u32>,
}
impl Bodenablauf {
    /// Name im Plan, `i` ist die Stelle in der Liste.
    pub fn titel(&self, i: usize) -> String {
        if self.name.trim().is_empty() {
            format!("Ablauf {}", i + 1)
        } else {
            self.name.clone()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Verlegung {
    /// Längsrichtung des Belags in Grad, 0 nach rechts im Plan, 90 nach unten.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub richtung: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muster: Option<Muster>,
    /// Länge und Breite des Belagselements in Metern.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fugen: Vec<Fuge>,
    /// Gefälle auf dem längsten Weg zum Ablauf in Prozent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gefaelle: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ablaeufe: Vec<Bodenablauf>,
}

const TOL: f64 = 1e-6;

fn endlich(p: Pt) -> bool {
    p.x.is_finite() && p.y.is_finite()
}
/// Eine Richtung ohne Vorzeichen, 0 bis unter 180 Grad.
pub(crate) fn halb(w: f64) -> f64 {
    let w = w.rem_euclid(180.);
    if 180. - w < 1e-9 {
        0.
    } else {
        w
    }
}

impl Verlegung {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn pruefe(&self) -> R<()> {
        if self.richtung.is_some_and(|w| !w.is_finite()) {
            return Err("Die Verlegerichtung ist ein Winkel in Grad.".into());
        }
        if self.format.is_some_and(|f| f.iter().any(|v| !v.is_finite() || !(0.02..=4.).contains(v))) {
            return Err("Ein Belagselement ist zwischen 2 cm und 4 m lang und breit.".into());
        }
        if self.fugen.len() > 64 || self.ablaeufe.len() > 16 {
            return Err("Höchstens 64 Fugen und 16 Abläufe je Fußboden möglich.".into());
        }
        if self.fugen.iter().any(|f| !endlich(f.von) || !endlich(f.bis) || f.von.dist(f.bis) < 0.05) {
            return Err("Eine Fuge braucht zwei verschiedene Punkte.".into());
        }
        if self.ablaeufe.iter().any(|a| !endlich(a.punkt) || a.name.chars().count() > 40) {
            return Err("Ein Ablauf braucht einen Punkt und einen Namen mit höchstens 40 Zeichen.".into());
        }
        if self.ablaeufe.iter().filter_map(|a| a.nennweite).any(|n| !(30..=300).contains(&n)) {
            return Err("Die Nennweite eines Ablaufs liegt zwischen DN 30 und DN 300.".into());
        }
        if let Some(g) = self.gefaelle {
            if !g.is_finite() || !(0.1..=10.).contains(&g) {
                return Err("Das Gefälle liegt zwischen 0,1 und 10 %.".into());
            }
            if self.ablaeufe.is_empty() {
                return Err("Ein Gefälle braucht einen Ablauf als Tiefpunkt.".into());
            }
        }
        for (i, a) in self.ablaeufe.iter().enumerate() {
            if self.ablaeufe[..i].iter().any(|b| b.punkt.dist(a.punkt) < 0.05) {
                return Err("Zwei Abläufe liegen an derselben Stelle.".into());
            }
        }
        Ok(())
    }
    /// Dieselbe Verlegung an anderer Stelle, für Kopien und Raumtypen.
    pub fn bewegt(&self, punkt: impl Fn(Pt) -> Pt, grad: impl Fn(f64) -> f64) -> Self {
        let mut n = self.clone();
        n.richtung = n.richtung.map(|w| halb(grad(w)));
        for f in &mut n.fugen {
            (f.von, f.bis) = (punkt(f.von), punkt(f.bis));
        }
        for a in &mut n.ablaeufe {
            a.punkt = punkt(a.punkt);
        }
        n
    }
    pub fn gleich(&self, o: &Self) -> bool {
        let winkel = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => {
                let d = (halb(a) - halb(b)).abs();
                d.min(180. - d) < TOL
            }
            (a, b) => a.is_none() && b.is_none(),
        };
        let nah = |a: Pt, b: Pt| a.dist(b) <= TOL;
        winkel(self.richtung, o.richtung)
            && (self.muster, self.format, self.gefaelle) == (o.muster, o.format, o.gefaelle)
            && self.fugen.len() == o.fugen.len()
            && self.fugen.iter().zip(&o.fugen).all(|(a, b)| a.art == b.art && nah(a.von, b.von) && nah(a.bis, b.bis))
            && self.ablaeufe.len() == o.ablaeufe.len()
            && self
                .ablaeufe
                .iter()
                .zip(&o.ablaeufe)
                .all(|(a, b)| a.name == b.name && a.nennweite == b.nennweite && nah(a.punkt, b.punkt))
    }
    /// Kurzfassung für Meldung, Liste und Agent.
    pub fn text(&self) -> String {
        let mut t = Vec::new();
        if let Some(m) = self.muster {
            t.push(m.label().to_owned());
        }
        if let Some([l, b]) = self.format {
            t.push(format!("{} × {} mm", komma(l * 1000., 0), komma(b * 1000., 0)));
        }
        if let Some(w) = self.richtung.map(halb) {
            t.push(format!("Richtung {}°", komma(w, usize::from((w - w.round()).abs() > 0.05))));
        }
        if !self.fugen.is_empty() {
            t.push(format!("Fugen: {}", self.fugen.len()));
        }
        if let Some(g) = self.gefaelle {
            t.push(format!("{} % Gefälle", komma(g, 1)));
        }
        if !self.ablaeufe.is_empty() {
            t.push(format!("Abläufe: {}", self.ablaeufe.len()));
        }
        if t.is_empty() {
            "ohne Angaben zur Verlegung".into()
        } else {
            t.join(" · ")
        }
    }
}

/// Gefällefläche eines Ablaufs.
#[derive(Clone, Debug)]
pub(crate) struct Senke {
    /// Längster Weg zum Ablauf in Metern.
    pub weg: f64,
    /// Tiefe des Rosts unter dem Fertigfußboden in Metern.
    pub tiefe: f64,
    /// Größtes Gefälle auf dem kürzesten Weg in Prozent.
    pub steilste: f64,
    /// Ecken der Fläche. Von jeder läuft eine Kehle zum Ablauf.
    pub ecken: Vec<Pt>,
}

fn kreuz(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
/// Teil der Fläche, der näher an `a` als an `b` liegt.
fn naeher(f: &Flaeche, a: Pt, b: Pt) -> Flaeche {
    const WEIT: f64 = 1e4;
    let m = (a + b) * 0.5;
    let u = (b - a) * a.dist(b).recip();
    let (v, w) = (Pt::new(-u.y, u.x) * WEIT, u * WEIT);
    schneiden(f, &aus_kontur(&[m - v, m + v, m + v - w, m - v - w]))
}

/// Gefälleflächen je Ablauf, ohne Gefälle leer. Eine Fläche, die sich nicht von
/// jedem Randpunkt aus geradlinig zum Ablauf neigen lässt, liefert einen
/// Hinweis.
pub(crate) fn senken(v: &Verlegung, umriss: &Flaeche) -> Vec<R<Senke>> {
    let Some(g) = v.gefaelle else { return vec![] };
    v.ablaeufe.iter().enumerate().map(|(i, a)| senke(v, umriss, g, i, a)).collect()
}
fn senke(v: &Verlegung, umriss: &Flaeche, g: f64, i: usize, a: &Bodenablauf) -> R<Senke> {
    let name = a.titel(i);
    let andere = v.ablaeufe.iter().enumerate().filter(|(j, _)| *j != i);
    let f = andere.fold(umriss.clone(), |f, (_, b)| naeher(&f, a.punkt, b.punkt));
    let [teil] = f.as_slice() else {
        return Err(format!("{name}: Die Gefällefläche hängt nicht zusammen. Bereiche einzeln anlegen."));
    };
    let [ring] = teil.as_slice() else {
        return Err(format!("{name}: In der Gefällefläche liegt eine Öffnung. Gefälle dort von Hand planen."));
    };
    let p: Vec<Pt> = ring.iter().map(|q| Pt::new(q[0], q[1])).collect();
    let n = p.len();
    let sinn: Vec<f64> = (0..n).map(|k| kreuz(p[k] - a.punkt, p[(k + 1) % n] - a.punkt)).collect();
    if !sinn.iter().all(|s| *s > TOL) && !sinn.iter().all(|s| *s < -TOL) {
        return Err(format!("{name}: Der Raum springt ein oder der Ablauf liegt am Rand. Gefälle in Bereiche teilen."));
    }
    let weg = p.iter().map(|q| q.dist(a.punkt)).fold(0., f64::max);
    let kurz = (0..n).map(|k| sinn[k].abs() / p[k].dist(p[(k + 1) % n])).fold(f64::INFINITY, f64::min);
    let tiefe = weg * g / 100.;
    // Punkte auf gerader Kante sind keine Ecken.
    let ecken = (0..n).filter(|&k| kreuz(p[k] - p[(k + n - 1) % n], p[(k + 1) % n] - p[k]).abs() > TOL).map(|k| p[k]).collect();
    Ok(Senke { weg, tiefe, steilste: tiefe / kurz * 100., ecken })
}

/// Was nicht (mehr) zur Fläche passt. Leer, wenn alles stimmt.
pub(crate) fn hinweise(a: &Ausbau, umriss: &Flaeche) -> Vec<String> {
    let Some(v) = &a.verlegung else { return vec![] };
    let mut out = Vec::new();
    for (i, x) in v.ablaeufe.iter().enumerate() {
        let ecke = |dx: f64, dy: f64| x.punkt + Pt::new(dx, dy) * 0.01;
        let feld = aus_kontur(&[ecke(-1., -1.), ecke(1., -1.), ecke(1., 1.), ecke(-1., 1.)]);
        if inhalt(&abziehen(&feld, umriss)) > 1e-7 {
            out.push(format!("{} liegt nicht im Fußboden.", x.titel(i)));
        }
    }
    for (i, f) in v.fugen.iter().enumerate() {
        let l = f.von.dist(f.bis);
        let drin: f64 = strecken(umriss, f.von, f.bis).iter().map(|(p, q)| q - p).sum();
        if drin < 0.05 {
            out.push(format!("Fuge {} liegt nicht im Fußboden.", i + 1));
        } else if l - drin > 0.02 {
            out.push(format!("Fuge {} reicht über den Fußboden hinaus.", i + 1));
        }
    }
    if !out.is_empty() {
        return out;
    }
    let estrich = a.typ.schichten.iter().find(|x| x.stoff == Stoff::Estrich);
    for s in senken(v, umriss) {
        match (s, estrich) {
            (Err(e), _) => out.push(e),
            (Ok(s), Some(e)) if e.dicke - s.tiefe <= TOL => out.push(format!(
                "Der Rost liegt {} mm unter dem Fertigfußboden, der {} ist nur {} mm dick. Aufbau oder Gefälle ändern.",
                komma(s.tiefe * 1000., 0),
                e.name,
                komma(e.dicke * 1000., 0)
            )),
            _ => {}
        }
    }
    out
}

/// Prüfung beim Setzen. Nach einem späteren Umbau bleiben die Angaben
/// erhalten und der Plan nennt die Abweichung.
pub(super) fn pruefe_lage(doc: &crate::kern::Doc, book: &crate::detail::Book, ix: usize, id: u32) -> R<()> {
    let lagen = super::geometrie::ebene(doc, book, ix);
    let (Some(a), Some((_, Ok(l)))) = (book.ausbau.get(id), lagen.iter().find(|(i, _)| *i == id)) else { return Ok(()) };
    match hinweise(a, &l.umriss).into_iter().next() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Linke obere Ecke der Fläche. Das Fenster zeigt Maße ab hier.
fn obere_ecke(umriss: &Flaeche) -> Pt {
    let k = raender(umriss);
    let kleinst = |f: fn(Pt) -> f64| k.iter().map(|(p, _)| f(*p)).fold(f64::INFINITY, f64::min);
    Pt::new(kleinst(|p| p.x), kleinst(|p| p.y))
}
/// Eingabe eines Punkts in Metern ab `null`.
fn punktfeld(ui: &mut Ui, p: &mut Pt, null: Pt) {
    let (mut x, mut y) = (p.x - null.x, p.y - null.y);
    let feld = |w: f64| (0.0..=500.0_f64.max(w), 0.01);
    let (bereich, schritt) = feld(x.max(y));
    let a = ui.add(DragValue::new(&mut x).speed(schritt).range(bereich.clone()).max_decimals(3).prefix("x ").suffix(" m"));
    let b = ui.add(DragValue::new(&mut y).speed(schritt).range(bereich).max_decimals(3).prefix("y ").suffix(" m"));
    if a.changed() || b.changed() {
        *p = null + Pt::new(x, y);
    }
}

/// Abschnitt „Verlegung“ im Fenster Innenausbau. Der Entwurf gilt erst mit
/// „Übernehmen“ und ist dann ein Schritt im Verlauf.
pub(super) fn abschnitt(
    ui: &mut Ui,
    a: &Ausbau,
    punkt: Pt,
    umriss: Option<&Flaeche>,
    entwurf: &mut Option<(u32, Verlegung)>,
    auftraege: &mut Vec<super::Auftrag>,
) {
    let Some(umriss) = umriss.filter(|_| a.art() == Art::Boden) else { return };
    let null = obere_ecke(umriss);
    let bisher = a.verlegung.clone().unwrap_or_default();
    ui.collapsing("Verlegung", |ui| {
        let mut v = entwurf.as_ref().filter(|e| e.0 == a.id).map_or_else(|| bisher.clone(), |e| e.1.clone());
        belag(ui, &mut v);
        ui.label(txt("Maße ab der linken oberen Ecke des Fußbodens").color(SUB));
        let mut weg = None;
        for (i, f) in v.fugen.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ComboBox::from_id_salt(("verlegung-fuge", i)).selected_text(f.art.label()).show_ui(ui, |ui| {
                    for n in Fugenart::ALLE {
                        ui.selectable_value(&mut f.art, n, n.label());
                    }
                });
                punktfeld(ui, &mut f.von, null);
                ui.label("bis");
                punktfeld(ui, &mut f.bis, null);
                if ui.small_button("×").on_hover_text("Fuge entfernen").clicked() {
                    weg = Some(i);
                }
            });
        }
        if let Some(i) = weg.take() {
            v.fugen.remove(i);
        }
        for (i, x) in v.ablaeufe.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(txt(x.titel(i)));
                punktfeld(ui, &mut x.punkt, null);
                let mut an = x.nennweite.is_some();
                if ui.checkbox(&mut an, "DN").changed() {
                    x.nennweite = an.then_some(50);
                }
                if let Some(n) = &mut x.nennweite {
                    ui.add(DragValue::new(n).range(30..=300));
                }
                if ui.small_button("×").on_hover_text("Ablauf entfernen").clicked() {
                    weg = Some(i);
                }
            });
        }
        if let Some(i) = weg {
            v.ablaeufe.remove(i);
        }
        if v.ablaeufe.is_empty() {
            v.gefaelle = None;
        } else {
            ui.horizontal(|ui| {
                let mut an = v.gefaelle.is_some();
                if ui.checkbox(&mut an, "Gefälle zum Ablauf").changed() {
                    v.gefaelle = an.then_some(1.5);
                }
                if let Some(g) = &mut v.gefaelle {
                    ui.add(DragValue::new(g).speed(0.1).range(0.1..=10.0).max_decimals(1).suffix(" %"))
                        .on_hover_text("Gilt auf dem längsten Weg. Der Raumrand bleibt auf dem Fertigfußboden.");
                }
            });
        }
        ui.horizontal(|ui| {
            // Durch den Klickpunkt von Rand zu Rand.
            for (text, u) in [("Fuge senkrecht im Plan", Pt::new(0., 1.)), ("Fuge waagerecht im Plan", Pt::new(1., 0.))] {
                if ui.button(text).on_hover_text("Durch die Stelle, an der Sie im Raum rechts geklickt haben.").clicked() {
                    let von = punkt - u * 200.;
                    let lauf = strecken(umriss, von, punkt + u * 200.).into_iter().find(|(p, q)| *p <= 200. && *q >= 200.);
                    if let Some((p, q)) = lauf {
                        v.fugen.push(Fuge { von: von + u * p, bis: von + u * q, art: Fugenart::Bewegung });
                    }
                }
            }
            if ui.button("Ablauf hier").on_hover_text("An der Stelle, an der Sie im Raum rechts geklickt haben.").clicked() {
                v.ablaeufe.push(Bodenablauf { punkt, name: String::new(), nennweite: None });
            }
        });
        for h in hinweise(a, umriss) {
            ui.label(bold(h, 12.));
        }
        for (x, s) in v.ablaeufe.iter().enumerate().zip(senken(&v, umriss)) {
            if let Ok(s) = s {
                let (mm, weg, prozent) = (komma(s.tiefe * 1000., 0), komma(s.weg, 2), komma(s.steilste, 1));
                let t = format!("{}: Rost {mm} mm unter Fertigfußboden, längster Weg {weg} m, höchstens {prozent} %", x.1.titel(x.0));
                ui.label(txt(t).color(SUB));
            }
        }
        let anders = v != bisher;
        ui.horizontal(|ui| {
            if ui.add_enabled(anders, Button::new("Verlegung übernehmen")).clicked() {
                auftraege.push(super::Auftrag::Verlegen { ausbau: a.id, verlegung: Some(v.clone()).filter(|v| !v.is_empty()) });
            }
            if ui.add_enabled(anders, Button::new("Verwerfen")).clicked() {
                v = bisher.clone();
            }
        });
        *entwurf = (v != bisher).then_some((a.id, v));
    });
}

/// Richtung, Verband und Format des Belags.
fn belag(ui: &mut Ui, v: &mut Verlegung) {
    ui.horizontal(|ui| {
        let mut an = v.richtung.is_some();
        if ui.checkbox(&mut an, "Verlegerichtung").changed() {
            v.richtung = an.then_some(0.);
        }
        if let Some(w) = &mut v.richtung {
            ui.add(DragValue::new(w).speed(1.).range(0.0..=179.9).max_decimals(1).suffix("°"))
                .on_hover_text("0° verläuft waagerecht im Plan, 90° senkrecht.");
        }
    });
    ui.horizontal(|ui| {
        ui.label(txt("Verband"));
        ComboBox::from_id_salt("verlegung-muster").selected_text(v.muster.map_or("offen", Muster::label)).show_ui(ui, |ui| {
            ui.selectable_value(&mut v.muster, None, "offen");
            for m in Muster::ALLE {
                ui.selectable_value(&mut v.muster, Some(m), m.label());
            }
        });
        let mut an = v.format.is_some();
        if ui.checkbox(&mut an, "Format").changed() {
            v.format = an.then_some([0.6, 0.6]);
        }
        for x in v.format.iter_mut().flatten() {
            let mut mm = *x * 1000.;
            if ui.add(DragValue::new(&mut mm).speed(1.).range(20.0..=4000.0).max_decimals(0).suffix(" mm")).changed() {
                *x = mm / 1000.;
            }
        }
    });
}
