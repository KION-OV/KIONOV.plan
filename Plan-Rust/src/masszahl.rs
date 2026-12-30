//! Maße dort eingeben, wo sie stehen. Beim Zeichnen liegen zwei Felder am
//! Zeiger, am fertigen Bauteil öffnet ein Klick auf die Maßzahl die Eingabe.
//! Jede Änderung läuft über dieselbe Prüfung wie das Ziehen im Grundriss.
use crate::{
    app::*,
    einstieg::length,
    kern::{self, *},
};
use eframe::egui::*;

const EPS: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mass {
    /// Länge einer Wand oder Linie, Radius eines Kreises
    Laenge(u32),
    Breite(u32),
    /// Abstand der Öffnung zum Anfang der Bezugswand
    Vorne(u32),
    Hinten(u32),
    /// Eingetragenes Maß im Plan
    Kette(u32),
}
pub(crate) struct Offen {
    pub(crate) mass: Mass,
    pub(crate) text: String,
    ort: Pt,
    /// Standard ist das Ende. Auf Wunsch wandert der Anfang.
    anfang: bool,
    fokus: bool,
    start: bool,
}
#[derive(Default)]
pub(crate) struct Zustand {
    /// Zweites Feld beim Zeichnen. Das erste bleibt `Plan::dist`.
    pub(crate) zweite: String,
    pub(crate) feld: bool,
    /// UX-05 · Drittes Feld beim Wandzeichnen: Höhe der neuen Wand.
    pub(crate) hoehe: String,
    pub(crate) dritte: bool,
    /// Tab hat in diesem Bild das Feld gewechselt.
    pub(crate) tab: bool,
    pub(crate) ziele: Vec<(Rect, Mass)>,
    pub(crate) offen: Option<Offen>,
    pub(crate) menue: Option<crate::kontext::Menue>,
}

fn mal(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn richtung(a: Pt, b: Pt) -> Option<Pt> {
    let l = a.dist(b);
    (l > EPS).then(|| (b - a) * (1. / l))
}
fn komma(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = if s.ends_with('0') {
        &s[..s.len() - 1]
    } else {
        &s
    };
    s.replace('.', ",")
}
fn winkel(s: &str) -> Result<f64, String> {
    let s = s.trim();
    s.strip_suffix('°')
        .unwrap_or(s)
        .trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && v.abs() <= 3600.)
        .ok_or_else(|| "Bitte einen Winkel in Grad eingeben.".into())
}
/// Punkt liegt auf der Wandachse einschließlich beider Enden.
fn auf(p: Pt, w: &Item) -> bool {
    let Some(u) = richtung(w.a, w.b) else {
        return false;
    };
    let t = mal(p - w.a, u);
    t >= -EPS && t <= w.a.dist(w.b) + EPS && p.dist(w.a + u * t) < EPS
}
/// Abstand zur Wandachse einschließlich ihrer Enden.
fn abstand(p: Pt, w: &Item) -> f64 {
    let v = richtung(w.a, w.b).unwrap_or_default();
    let t = mal(p - w.a, v).clamp(0., w.a.dist(w.b));
    p.dist(w.a + v * t)
}
/// Die Wand liegt quer zur Messrichtung und der Punkt auf Achse oder Kante.
fn trifft(p: Pt, w: &Item, u: Pt) -> bool {
    let e = mal(p - w.a, u).abs();
    richtung(w.a, w.b).is_some_and(|v| mal(v, u).abs() < EPS)
        && (e < 0.0015 || (e - w.thick * 0.5).abs() < 0.0015)
}
fn querwand(doc: &Doc, p: Pt, u: Pt) -> Option<&Item> {
    doc.items
        .iter()
        .filter(|w| w.kind == Kind::Wall && trifft(p, w, u))
        .min_by(|x, y| abstand(p, x).total_cmp(&abstand(p, y)))
}

/// Verschiebt eine Wandflucht quer zu ihrer Achse. Angeschlossene Wände werden
/// länger oder kürzer, ihre Öffnungen bleiben an Ort und Stelle.
fn flucht(doc: &Doc, start: u32, u: Pt, weg: f64) -> Result<(Doc, Vec<u32>), String> {
    let walls = || doc.items.iter().filter(|i| i.kind == Kind::Wall);
    let erste = find(doc, start).ok_or("Die Wand fehlt.")?;
    let lage = mal(erste.a, u);
    let quer = |w: &Item| (mal(w.a, u) - lage).abs() < EPS && (mal(w.b, u) - lage).abs() < EPS;
    let mut ids = vec![start];
    let mut n = 0;
    while n < ids.len() {
        let Some(w) = find(doc, ids[n]) else { break };
        for v in walls().filter(|v| quer(v)) {
            if !ids.contains(&v.id) && (auf(v.a, w) || auf(v.b, w) || auf(w.a, v) || auf(w.b, v)) {
                ids.push(v.id);
            }
        }
        n += 1;
    }
    let d = u * weg;
    let moved: Vec<&Item> = walls().filter(|w| ids.contains(&w.id)).collect();
    let mut ops = Vec::new();
    for w in walls() {
        let mut item = w.clone();
        if ids.contains(&w.id) {
            item.a = item.a + d;
            item.b = item.b + d;
            ops.push(Op::Set { item });
            continue;
        }
        for (p, alt) in [(&mut item.a, w.a), (&mut item.b, w.b)] {
            if moved.iter().any(|m| auf(alt, m)) {
                *p = alt + d;
            }
        }
        if item == *w {
            continue;
        }
        let (Some(v), Some(n)) = (richtung(w.a, w.b), richtung(item.a, item.b)) else {
            return Err(format!("Wand {} hätte keine Länge mehr.", w.id));
        };
        if mal(v, n) <= 0. {
            return Err(format!("Wand {} würde sich umkehren.", w.id));
        }
        ops.push(Op::Set { item });
        // Die Öffnung behält ihre Lage im Raum, nicht den Abstand zum
        // gerade verschobenen Wandanfang.
        ops.extend(
            doc.items
                .iter()
                .filter(|i| i.host == w.id && i.kind.is_opening())
                .map(|i| Op::Set { item: i.clone() }),
        );
    }
    // Maße auf der verschobenen Flucht mitführen. Liegt eine andere Wand auf
    // derselben Linie näher am Maßpunkt, gehört das Maß zu ihr.
    for m in doc.items.iter().filter(|i| i.kind == Kind::Dim) {
        if richtung(m.a, m.b).is_none_or(|v| mal(v, u).abs() < 1. - EPS) {
            continue;
        }
        let mut item = m.clone();
        for (p, alt) in [(&mut item.a, m.a), (&mut item.b, m.b)] {
            if querwand(doc, alt, u).is_some_and(|w| ids.contains(&w.id)) {
                *p = alt + d;
            }
        }
        if item != *m {
            ops.push(Op::Set { item });
        }
    }
    Ok((kern::apply(doc, &ops)?, ids))
}

pub(crate) fn wert(doc: &Doc, m: Mass) -> Option<f64> {
    Some(match m {
        Mass::Laenge(id) | Mass::Breite(id) | Mass::Kette(id) => {
            let i = find(doc, id)?;
            i.a.dist(i.b)
        }
        Mass::Vorne(id) | Mass::Hinten(id) => {
            let i = find(doc, id)?;
            let w = find(doc, i.host)?;
            let mitte = i.opening_center(w);
            let halb = i.a.dist(i.b) * 0.5;
            if matches!(m, Mass::Vorne(_)) {
                mitte - halb
            } else {
                w.a.dist(w.b) - mitte - halb
            }
        }
    })
}

/// Neuer Zeichenstand und ein kurzer Satz, was sich dabei bewegt.
pub(crate) fn aendern(
    doc: &Doc,
    m: Mass,
    neu: f64,
    anfang: bool,
    linked: bool,
) -> Result<(Doc, String), String> {
    let alt = wert(doc, m).ok_or("Das Maß gehört zu keinem Bauteil mehr.")?;
    let rand = matches!(m, Mass::Vorne(_) | Mass::Hinten(_));
    if !neu.is_finite() || neu < if rand { 0. } else { 0.001 } {
        return Err("Das Maß muss größer als null sein.".into());
    }
    match m {
        Mass::Laenge(id) | Mass::Kette(id) => {
            let i = find(doc, id).ok_or("Das Bauteil fehlt.")?;
            let u = richtung(i.a, i.b).ok_or("Das Maß hat keine Richtung.")?;
            let p = if anfang { i.a } else { i.b };
            let weg = if anfang { alt - neu } else { neu - alt };
            let mm = (weg * 1000.).abs();
            let wand = match i.kind {
                Kind::Wall if linked => querwand(doc, p, u).filter(|w| auf(p, w)),
                Kind::Dim => Some(querwand(doc, p, u).ok_or(
                    "An diesem Ende liegt keine Wand. Seite wechseln oder das Bauteil wählen.",
                )?),
                _ => None,
            };
            if let Some(w) = wand {
                let (d, ids) = flucht(doc, w.id, u, weg)?;
                let text = if ids.len() == 1 {
                    format!("Wand {} wandert {mm:.0} mm", w.id)
                } else {
                    format!("{} Wände wandern {mm:.0} mm", ids.len())
                };
                return Ok((d, text));
            }
            let mut item = i.clone();
            if anfang {
                item.a = i.b - u * neu
            } else {
                item.b = i.a + u * neu
            }
            let d = crate::anschluss::apply(doc, &[Op::Set { item }], linked)?;
            let text = if i.kind == Kind::Circle {
                "Mittelpunkt bleibt".into()
            } else {
                format!(
                    "{} wandert {mm:.0} mm",
                    if anfang { "Anfang" } else { "Ende" }
                )
            };
            Ok((d, text))
        }
        Mass::Breite(id) | Mass::Vorne(id) | Mass::Hinten(id) => {
            let mut item = find(doc, id).ok_or("Die Öffnung fehlt.")?.clone();
            let w = find(doc, item.host).ok_or("Die Bezugswand fehlt.")?;
            let len = w.a.dist(w.b);
            let breite = item.a.dist(item.b);
            let (mitte, breite, text) = match m {
                Mass::Breite(_) => (item.opening_center(w), neu, "Mitte bleibt"),
                Mass::Vorne(_) => (neu + breite * 0.5, breite, "Öffnung wandert"),
                _ => (len - neu - breite * 0.5, breite, "Öffnung wandert"),
            };
            if mitte - breite * 0.5 < -EPS || mitte + breite * 0.5 > len + EPS {
                return Err(format!("Die Wand ist nur {} m lang.", komma(len)));
            }
            item.set_opening_span(w, mitte, breite);
            Ok((kern::apply(doc, &[Op::Set { item }])?, text.into()))
        }
    }
}

impl Plan {
    pub(crate) fn eingabe_leeren(&mut self) {
        self.dist.clear();
        self.masse.zweite.clear();
        self.masse.feld = false;
        self.masse.hoehe.clear();
        self.masse.dritte = false;
    }
    pub(crate) fn eingabe_aktiv(&self) -> bool {
        // Die getippte Höhe gilt sofort (UX-05) und hält einen Klick nicht auf.
        !self.dist.is_empty() || !self.masse.zweite.is_empty()
    }
    /// UX-05 · Wand und Raum haben nach dem ersten Punkt ein drittes Feld
    /// für die Höhe. Tab wechselt Länge, Winkel und Höhe.
    pub(crate) fn drei_felder(&self) -> bool {
        self.zwei_felder() && matches!(self.tool, Tool::Draw(Kind::Wall) | Tool::Box)
    }
    /// UX-05 · Vor dem ersten Punkt von Wand und Raum öffnet Tab allein
    /// das Höhenfeld.
    pub(crate) fn hoehe_vorab(&self) -> bool {
        self.anchor.is_none()
            && matches!(self.tool, Tool::Draw(Kind::Wall) | Tool::Box)
            && self.dist.is_empty()
    }
    /// Aktives Feld am Zeiger: 0 erstes, 1 zweites, 2 Höhe.
    pub(crate) fn feldnummer(&self) -> usize {
        if self.masse.dritte && (self.drei_felder() || self.hoehe_vorab()) {
            2
        } else {
            usize::from(self.masse.feld && self.zwei_felder())
        }
    }
    pub(crate) fn feld_setzen(&mut self, n: usize) {
        self.masse.feld = n == 1;
        self.masse.dritte = n == 2;
    }
    /// Getippte Höhe gilt sofort als feste Höhe des Wandwerkzeugs, wie die
    /// Auswahl „Feste Höhe“ in der Infoleiste. Sie bleibt für weitere Wände.
    pub(crate) fn hoehe_aus_feld(&mut self) -> Result<(), String> {
        let h = length(&self.masse.hoehe)?;
        if !(0.01..=1000.).contains(&h) {
            return Err("Die Wandhöhe muss zwischen 1 cm und 1000 m liegen.".into());
        }
        let mut v = self.zeichenvorgabe(Kind::Wall);
        v.hoehe = crate::typwahl::Hoehe::Fest { mm: (h * 1000.).round() };
        self.vorgabe_aendern(v);
        self.height = h;
        Ok(())
    }
    /// Zwei Felder gibt es nach dem ersten Punkt und beim Setzen einer Öffnung.
    pub(crate) fn zwei_felder(&self) -> bool {
        let oeffnung = matches!(self.tool, Tool::Draw(Kind::Door | Kind::Window));
        let zug = self.anchor.is_some()
            && (self.tool == Tool::Box
                || matches!(self.tool, Tool::Draw(Kind::Wall | Kind::Line | Kind::Dim)));
        (oeffnung || zug) && !self.dist.contains([';', '<', '='])
    }
    /// Endpunkt aus beiden Feldern. Ein leeres Feld folgt der Maus.
    pub(crate) fn eingabe_punkt(&self, mouse: Pt) -> Result<Pt, String> {
        let zweite = self.masse.zweite.trim();
        let Some(a) = self.anchor.filter(|_| self.zwei_felder()) else {
            return crate::flaeche::measure(&self.dist, self.anchor, mouse);
        };
        let d = mouse - a;
        if self.tool == Tool::Box {
            let seite = |s: &str, frei: f64| -> Result<f64, String> {
                if s.trim().is_empty() {
                    return Ok(frei);
                }
                Ok(length(s)? * if frei < 0. { -1. } else { 1. })
            };
            return Ok(a + Pt::new(seite(&self.dist, d.x)?, seite(zweite, d.y)?));
        }
        if zweite.is_empty() {
            return crate::flaeche::measure(&self.dist, self.anchor, mouse);
        }
        let (s, c) = winkel(zweite)?.to_radians().sin_cos();
        let u = Pt::new(c, s);
        let l = if self.dist.trim().is_empty() {
            mal(d, u).max(0.)
        } else {
            length(&self.dist)?
        };
        Ok(a + u * l)
    }
    /// Breite und Mitte der Öffnung. Ohne Angabe gilt die Mausposition.
    pub(crate) fn oeffnung_eingabe(&self, mouse: Pt) -> Result<(f64, Pt), String> {
        let k = if self.tool == Tool::Draw(Kind::Door) {
            Kind::Door
        } else {
            Kind::Window
        };
        let breite = if !self.dist.trim().is_empty() {
            crate::einstieg::opening_width(&self.dist)?
        } else if k == Kind::Door {
            self.door
        } else {
            self.window
        };
        if self.masse.zweite.trim().is_empty() {
            return Ok((breite, mouse));
        }
        let v = length(&self.masse.zweite)?;
        let wand = hit(&self.doc, mouse, 10. / self.scale as f64)
            .and_then(|id| find(&self.doc, id))
            .and_then(|i| {
                if i.kind.is_opening() {
                    find(&self.doc, i.host)
                } else {
                    (i.kind == Kind::Wall).then_some(i)
                }
            })
            .ok_or("Auf eine Wand zeigen.")?;
        let u = richtung(wand.a, wand.b).ok_or("Die Wand hat keine Länge.")?;
        let p = wand.a + u * v;
        opening(&self.doc, wand.id, p, k, breite)?;
        Ok((breite, p))
    }
    /// Felder am Zeiger. Das aktive Feld ist hervorgehoben und nimmt Ziffern an.
    pub(crate) fn felder_zeichnen(
        &self,
        p: &Painter,
        r: Rect,
        at: Pos2,
        m: Pt,
        fehler: bool,
        hinweis: &str,
    ) {
        let (namen, live): ([&str; 2], [String; 2]) = if self.hoehe_vorab() {
            // UX-05: vor dem ersten Punkt nur das Höhenfeld.
            (["", ""], [String::new(), String::new()])
        } else if let Some(a) = self.anchor {
            if self.tool == Tool::Box {
                (
                    ["Breite", "Tiefe"],
                    [
                        format!("{} m", komma((m.x - a.x).abs())),
                        format!("{} m", komma((m.y - a.y).abs())),
                    ],
                )
            } else {
                let w = (m.y - a.y).atan2(m.x - a.x).to_degrees();
                let w = if w.abs() < 0.05 { 0. } else { w };
                (
                    ["Länge", "Winkel"],
                    [
                        format!("{} m", komma(a.dist(m))),
                        format!("{w:.1}°").replace('.', ","),
                    ],
                )
            }
        } else {
            let breite = self.oeffnung_eingabe(m).map_or(0., |v| v.0);
            let ab = self
                .oeffnung_vorschau(m)
                .and_then(|i| Some(i.opening_center(find(&self.doc, i.host)?)));
            (
                ["Breite", "Mitte ab Start"],
                [
                    format!("{} m", komma(breite)),
                    ab.map_or_else(|| "–".into(), |v| format!("{} m", komma(v))),
                ],
            )
        };
        // UX-05: drittes Feld „Höhe“ beim Wandzeichnen.
        // Jedes Feld trägt seine Nummer: 0 erstes, 1 zweites, 2 Höhe.
        let mut felder: Vec<(&str, String, usize)> = if self.hoehe_vorab() {
            Vec::new()
        } else {
            vec![(namen[0], live[0].clone(), 0), (namen[1], live[1].clone(), 1)]
        };
        if self.drei_felder() || self.hoehe_vorab() {
            felder.push(("Höhe", format!("{} m", komma(self.height)), 2));
        }
        let aktiv_n = self.feldnummer();
        let size = vec2((16. + 106. * felder.len() as f32 - 4.).max(190.), 72.);
        let mut q = at + vec2(16., 18.);
        if q.x + size.x > r.right() - 6. {
            q.x = at.x - size.x - 16.
        }
        if q.y + size.y > r.bottom() - 6. {
            q.y = at.y - size.y - 14.
        }
        let karte = Rect::from_min_size(q, size);
        p.rect(
            karte,
            9,
            WHITE,
            Stroke::new(1f32, if fehler { RED } else { EDGE }),
            StrokeKind::Inside,
        );
        for (n, (name, live, nr)) in felder.iter().enumerate() {
            let aktiv = aktiv_n == *nr;
            let text = match nr {
                0 => &self.dist,
                1 => &self.masse.zweite,
                _ => &self.masse.hoehe,
            };
            let feld = Rect::from_min_size(q + vec2(8. + n as f32 * 106., 20.), vec2(102., 28.));
            p.text(
                feld.left_top() - vec2(-2., 3.),
                Align2::LEFT_BOTTOM,
                *name,
                FontId::proportional(11.),
                SUB,
            );
            p.rect(
                feld,
                6,
                if aktiv { SOFT } else { PAPER },
                Stroke::new(
                    if aktiv { 2f32 } else { 1. },
                    if aktiv { TEAL } else { EDGE },
                ),
                StrokeKind::Inside,
            );
            let (t, color) = if text.is_empty() {
                (live.clone(), if aktiv { INK } else { SUB })
            } else {
                (format!("{text}{}", if aktiv { "|" } else { "" }), TEAL)
            };
            p.text(
                feld.left_center() + vec2(9., 0.),
                Align2::LEFT_CENTER,
                t,
                sem(13.),
                color,
            );
        }
        p.text(
            karte.left_bottom() + vec2(10., -5.),
            Align2::LEFT_BOTTOM,
            hinweis,
            FontId::proportional(11.),
            if fehler { RED } else { SUB },
        );
    }

    /// Editierbare Maße am gewählten Bauteil. Keine zusätzlichen Planobjekte.
    pub(crate) fn auswahlmasse(&mut self, p: &Painter, map: impl Fn(Pt) -> Pos2, zeiger: Pos2) {
        let Some(i) = self.sel.and_then(|id| find(&self.doc, id)) else {
            return;
        };
        let mut teile: Vec<(Pt, Pt, Mass)> = Vec::new();
        let (dick, seite) = match i.kind {
            Kind::Wall | Kind::Line | Kind::Circle => {
                teile.push((i.a, i.b, Mass::Laenge(i.id)));
                (if i.kind == Kind::Wall { i.thick } else { 0. }, 1.)
            }
            Kind::Door | Kind::Window => {
                let Some(w) = find(&self.doc, i.host) else {
                    return;
                };
                let (a, b) = if mal(i.b - i.a, w.b - w.a) < 0. {
                    (i.b, i.a)
                } else {
                    (i.a, i.b)
                };
                teile.push((w.a, a, Mass::Vorne(i.id)));
                teile.push((a, b, Mass::Breite(i.id)));
                teile.push((b, w.b, Mass::Hinten(i.id)));
                (w.thick, -1.)
            }
            _ => return,
        };
        // Die Öffnungsbreite hat Vorrang. Erst die Kapseln platzieren,
        // danach über alle Maßlinien zeichnen. Trefferflächen folgen dem Text.
        teile.sort_by_key(|(_,_,m)| !matches!(m, Mass::Breite(_)));
        let mut schilder = Vec::new();
        for (a, b, m) in teile {
            let Some(v) = wert(&self.doc, m) else {
                continue;
            };
            let (s, e) = (map(a), map(b));
            let l = s.distance(e);
            if l < 1. && !matches!(m, Mass::Breite(_)) {
                continue;
            }
            let u = if l > 0.01 { (e - s) / l } else { vec2(1., 0.) };
            let n = vec2(-u.y, u.x) * seite * (dick as f32 * self.scale * 0.5 + 20.);
            let (s, e) = (s + n, e + n);
            let strich = Stroke::new(1f32, TEAL);
            p.line_segment([s, e], strich);
            for q in [s, e] {
                let t = vec2(u.y, -u.x) * 4.;
                p.line_segment([q - t, q + t], strich);
            }
            let g = p.layout_no_wrap(format!("{} m", komma(v)), sem(12.5), TEAL);
            let mitte = s + (e - s) * 0.5;
            let groesse = g.size() + vec2(12., 7.);
            let rand = p.clip_rect().shrink2(groesse * 0.5 + vec2(2.,2.));
            if !rand.is_positive() || !p.clip_rect().intersects(Rect::from_two_pos(s,e).expand(1.)) {
                continue;
            }
            let quer = n.normalized();
            let schritt = groesse.y + 4.;
            let verschub = match m { Mass::Vorne(_) => -1., Mass::Hinten(_) => 1., _ => 0. };
            let mut frei = None;
            'suche: for reihe in [0.,1.,-1.,2.,-2.,3.,-3.] {
                for versatz in [0., 12., 24., 40., 64., 88.] {
                    let punkt = mitte + u * (verschub * versatz) + quer * (reihe * schritt);
                    let feld = Rect::from_center_size(rand.clamp(punkt), groesse);
                    if !self.masse.ziele.iter().any(|(r,_)| r.expand(3.).intersects(feld)) {
                        frei = Some(feld);
                        break 'suche;
                    }
                }
            }
            let Some(feld) = frei else { continue };
            if !feld.contains(mitte) {
                p.line_segment([mitte, feld.clamp(mitte)], strich);
            }
            self.masse.ziele.push((feld, m));
            schilder.push((feld,g));
        }
        for (feld,g) in schilder {
            let nah = feld.contains(zeiger);
            p.rect(
                feld,
                6,
                if nah { SOFT } else { WHITE },
                Stroke::new(1f32, if nah { TEAL } else { EDGE }),
                StrokeKind::Inside,
            );
            p.galley(feld.center() - g.size() * 0.5, g, TEAL);
        }
    }
    pub(crate) fn masszahl_bei(&self, pos: Pos2) -> Option<Mass> {
        self.masse
            .ziele
            .iter()
            .rev()
            .find(|(r, _)| r.contains(pos))
            .map(|v| v.1)
    }
    pub(crate) fn masszahl_oeffnen(&mut self, m: Mass, ort: Pt) {
        let Some(v) = wert(&self.doc, m) else { return };
        if let Mass::Kette(id) = m {
            self.select(Some(id));
        }
        self.masse.offen = Some(Offen {
            mass: m,
            text: komma(v),
            ort,
            anfang: false,
            fokus: true,
            start: true,
        });
    }
    /// Maß des gewählten Bauteils aus dem Menü heraus bearbeiten.
    pub(crate) fn masszahl_auswahl(&mut self, id: u32) {
        let Some(i) = find(&self.doc, id) else { return };
        let ort = (i.a + i.b) * 0.5;
        let m = match i.kind {
            Kind::Door | Kind::Window => Mass::Breite(id),
            Kind::Dim => Mass::Kette(id),
            _ => Mass::Laenge(id),
        };
        self.masszahl_oeffnen(m, ort);
    }
    pub(crate) fn masszahl_ui(&mut self, c: &Context) {
        if std::mem::take(&mut self.masse.tab) {
            c.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id)
                }
            });
        }
        let Some(mut e) = self.masse.offen.take() else {
            return;
        };
        if self.perspective
            || self.section.open
            || self.proposal.is_some()
            || self.tool != Tool::Select
            || wert(&self.doc, e.mass).is_none()
        {
            return;
        }
        let d = e.ort - self.center;
        let pos = self.area.center() + vec2(d.x as f32, d.y as f32) * self.scale;
        let stand =
            length(&e.text).and_then(|v| aendern(&self.doc, e.mass, v, e.anfang, self.linked));
        let wechselbar = match e.mass {
            Mass::Laenge(id) | Mass::Kette(id) => {
                find(&self.doc, id).is_some_and(|i| i.kind != Kind::Circle)
            }
            _ => false,
        };
        let mut seite = false;
        let feld = Id::new("Maßzahl");
        let a = Area::new(Id::new("Maßeingabe"))
            .order(Order::Foreground)
            .pivot(Align2::CENTER_CENTER)
            .fixed_pos(pos)
            .constrain_to(self.area)
            .show(c, |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(212.);
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            TextEdit::singleline(&mut e.text)
                                .id(feld)
                                .desired_width(90.)
                                .margin(Margin::symmetric(9, 7))
                                .font(sem(14.)),
                        );
                        if std::mem::take(&mut e.fokus) {
                            r.request_focus();
                            // Der bisherige Wert ist markiert. Tippen ersetzt ihn.
                            let mut s = TextEdit::load_state(c, feld).unwrap_or_default();
                            s.cursor.set_char_range(Some(text::CCursorRange::two(
                                text::CCursor::new(0),
                                text::CCursor::new(e.text.chars().count()),
                            )));
                            TextEdit::store_state(c, feld, s);
                        }
                        ui.label(txt("m"));
                        if wechselbar {
                            seite = ui
                                .small_button("Seite ⇄")
                                .on_hover_text("Das andere Ende bewegen")
                                .clicked();
                        }
                    });
                    match &stand {
                        Ok((_, t)) => ui.label(txt(t)),
                        Err(t) => ui.label(txt(t).color(RED)),
                    };
                });
            });
        let (enter, esc) = c.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
        let mut fertig = esc;
        if enter {
            match stand {
                Ok((doc, _)) if doc == self.doc => fertig = true,
                Ok((doc, _)) => match self.commit_drawing(doc) {
                    Ok(()) => {
                        self.notice = None;
                        fertig = true
                    }
                    Err(t) => self.note(t, true),
                },
                Err(t) => self.note(t, true),
            }
            e.fokus = true;
        }
        if seite {
            e.anfang = !e.anfang;
            e.fokus = true;
        }
        // Der öffnende Klick selbst zählt nicht als Klick daneben.
        let aussen = a.response.clicked_elsewhere() && !e.start;
        e.start = false;
        if fertig || aussen {
            c.memory_mut(|m| m.surrender_focus(feld));
        } else {
            self.masse.offen = Some(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn raum() -> Doc {
        let p = [
            Pt::new(0., 0.),
            Pt::new(6., 0.),
            Pt::new(6., 4.),
            Pt::new(0., 4.),
        ];
        let mut d = Doc {
            items: (0..4)
                .map(|n| Item {
                    id: n as u32 + 1,
                    a: p[n],
                    b: p[(n + 1) % 4],
                    ..Item::default()
                })
                .collect(),
            ..Doc::default()
        };
        // Wand 3 beginnt am rechten Rand. Das Fenster darf nicht mitwandern.
        let fenster = opening(&d, 3, Pt::new(2., 4.), Kind::Window, 1.2).unwrap();
        d.items.push(Item { id: 5, ..fenster });
        d.items.push(Item {
            id: 6,
            kind: Kind::Dim,
            a: Pt::new(0., 5.),
            b: Pt::new(6., 5.),
            ..Item::default()
        });
        validate(&d).unwrap();
        d
    }
    #[test]
    fn masskette_verschiebt_die_wand_ohne_schraege() {
        let d = raum();
        for m in [Mass::Kette(6), Mass::Laenge(1)] {
            let (n, _) = aendern(&d, m, 7.25, false, true).unwrap();
            validate(&n).unwrap();
            let w = |id| find(&n, id).unwrap();
            assert!(w(2).a.dist(Pt::new(7.25, 0.)) < 1e-9 && w(2).b.dist(Pt::new(7.25, 4.)) < 1e-9);
            assert!(w(1).b.dist(Pt::new(7.25, 0.)) < 1e-9);
            assert!(w(3).a.dist(Pt::new(7.25, 4.)) < 1e-9);
            let f = find(&d, 5).unwrap();
            assert!(w(5).a.dist(f.a) < 1e-9 && w(5).b.dist(f.b) < 1e-9);
            assert!((wert(&n, Mass::Kette(6)).unwrap() - 7.25).abs() < 1e-9);
        }
        let (n, _) = aendern(&d, Mass::Kette(6), 5., true, true).unwrap();
        assert!(find(&n, 4).unwrap().a.dist(Pt::new(1., 4.)) < 1e-9);
        assert_eq!(find(&n, 2), find(&d, 2));
    }
    #[test]
    fn oeffnung_bleibt_in_der_wand() {
        let d = raum();
        let vorne = wert(&d, Mass::Vorne(5)).unwrap();
        let hinten = wert(&d, Mass::Hinten(5)).unwrap();
        assert!((vorne + hinten + 1.2 - 6.).abs() < 1e-9);
        let (n, _) = aendern(&d, Mass::Vorne(5), 0.5, false, true).unwrap();
        assert!((wert(&n, Mass::Vorne(5)).unwrap() - 0.5).abs() < 1e-9);
        assert!((wert(&n, Mass::Breite(5)).unwrap() - 1.2).abs() < 1e-9);
        assert!(aendern(&d, Mass::Breite(5), 6.5, false, true).is_err());
        assert!(aendern(&d, Mass::Vorne(5), 5.5, false, true).is_err());
        assert!(aendern(&d, Mass::Laenge(1), 0., false, true).is_err());
    }
    #[test]
    fn mass_ohne_wand_aendert_nichts() {
        let mut d = raum();
        d.items.retain(|i| i.kind == Kind::Dim);
        assert!(aendern(&d, Mass::Kette(6), 7., false, true).is_err());
    }
}
