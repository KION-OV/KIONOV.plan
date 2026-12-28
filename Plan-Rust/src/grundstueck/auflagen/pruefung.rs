//! Prüfung einer Hauslage gegen die Auflagen.
//!
//! Gerechnet wird im Gitter der Flurstücke mit dem Maßstab 1 der Projektlage.
//! Gegenüber der Örtlichkeit weicht eine Länge um den Abbildungsfaktor ab,
//! höchstens 0,4 mm je Meter. Höhen beziehen sich auf das Bestandsgelände.
use super::haus::Hauslage;
use super::*;
use crate::detail::Book;
use crate::wegsuche::grenzwert::{gueltig, Urteil, RUNDUNG};
use flurstuecke::{finden, kanten, lot, weg};
use i_overlay::core::overlay_rule::OverlayRule;
use super::super::pruefung::{inhalt, op, vereinigung, Ring, Shape};
use umgebung::abstand_strecken;

/// Flächen unter diesem Wert entstehen durch Rundung.
const FLAECHE: f64 = 0.01;
/// Größte Schräge zwischen Baulinie und Außenwand in rad, rund 0,5°.
const PARALLEL: f64 = 0.0087;

/// Außenwand eines Geschosses mit ihrer Abstandsfläche.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wand {
    pub von: XY,
    pub bis: XY,
    pub hoehe: f64,
    pub tiefe: f64,
}
impl Wand {
    /// Einheitsvektor vom Haus weg.
    pub(super) fn aussen(&self) -> XY {
        let l = weg(self.von, self.bis);
        [(self.bis[1] - self.von[1]) / l, -(self.bis[0] - self.von[0]) / l]
    }
    pub(crate) fn feld(&self) -> [XY; 4] {
        let n = self.aussen();
        let ab = |p: XY| [p[0] + n[0] * self.tiefe, p[1] + n[1] * self.tiefe];
        [self.von, ab(self.von), ab(self.bis), self.bis]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub auflage: String,
    pub art: Art,
    /// Ergebnis in der Einheit der Auflage, wenn es sich messen lässt.
    pub mass: Option<f64>,
    /// Grenze einschließlich belegter Ausnahme.
    pub grenze: Option<f64>,
    pub ist: String,
    pub soll: String,
    pub urteil: Urteil,
    /// Ausnahme für diese Hauslage und ob sie belegt ist.
    pub ausnahme: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pruefung {
    pub hauslage: String,
    pub befunde: Vec<Befund>,
    /// Abstandsflächen der ersten auswertbaren Auflage.
    pub waende: Vec<Wand>,
    /// Kennungen des Baugrundstücks, die nur Entwurf sind.
    pub entwurf: Vec<String>,
    pub hinweise: Vec<String>,
}
impl Pruefung {
    pub(crate) fn finden(&self, auflage: &str) -> Option<&Befund> {
        self.befunde.iter().find(|b| b.auflage == auflage)
    }
    /// Abweichungen und offene Auflagen.
    pub(crate) fn zahlen(&self) -> (usize, usize) {
        let n = |r: u8| self.befunde.iter().filter(|b| b.urteil.rang() == r).count();
        (n(2), n(1))
    }
}

/// Baugrundstück und Haus im Gitter.
pub(super) struct Lagebild<'a> {
    pub book: &'a Book,
    pub g: &'a Grundstueck,
    pub lage: Lage,
    pub haus: &'a Hauslage,
    /// Vereinigtes Baugrundstück mit Innenringen.
    pub land: Vec<Shape>,
    /// Vereinigte Grundfläche des Hauses, außen gegen den Uhrzeigersinn.
    pub umriss: Vec<Shape>,
    pub entwurf: Vec<String>,
    o: XY,
}
fn minus(r: &[XY], o: XY) -> Ring {
    r.iter().map(|p| [p[0] - o[0], p[1] - o[1]]).collect()
}
fn plus(s: Vec<Shape>, o: XY) -> Vec<Shape> {
    super::super::pruefung::zurueck(s, o)
}
/// Vereinigt Ringe rund um `o`. Außenringe laufen gegen den Uhrzeigersinn.
fn vereint(ringe: impl Iterator<Item = Vec<XY>>, o: XY) -> Vec<Shape> {
    let mut acc: Vec<Shape> = Vec::new();
    for r in ringe {
        let r = vec![minus(&r, o)];
        acc = if acc.is_empty() { op(&vec![r], &vec![], OverlayRule::Union) } else { op(&acc, &r, OverlayRule::Union) };
    }
    acc
}

impl<'a> Lagebild<'a> {
    pub(super) fn neu(book: &'a Book, haus: &'a Hauslage) -> R<Self> {
        let g = book.site.grundstueck.as_deref().ok_or("Zuerst ein Kataster einlesen.")?;
        let lage = g.lage.ok_or("Zuerst Flurstücke wählen und die Lage festlegen.")?;
        let namen = g.baugrundstueck();
        if namen.is_empty() {
            return Err("Zuerst das Baugrundstück wählen.".into());
        }
        let stand = g.parzellen()?;
        let teile = namen
            .iter()
            .map(|n| finden(&stand, n).ok_or_else(|| format!("Flurstück {n} des Baugrundstücks fehlt im aktuellen Stand.")))
            .collect::<R<Vec<_>>>()?;
        let land = vereinigung(&teile.iter().map(|p| &p.flurstueck).collect::<Vec<_>>());
        let entwurf = teile.iter().filter(|p| p.entwurf).map(|p| p.flurstueck.kennung.clone()).collect();
        let o = land.first().and_then(|s| s.first()).and_then(|r| r.first()).map(|p| [p[0].floor(), p[1].floor()]).ok_or("Das Baugrundstück hat keine Fläche.")?;
        let gitter = |r: &Vec<Pt>| r.iter().map(|&p| lage.gitter(p)).collect::<Vec<_>>();
        let umriss = plus(vereint(haus.koerper.iter().map(|k| gitter(&k.ring)), o), o);
        if umriss.is_empty() {
            return Err(format!("{} hat keine Grundfläche.", haus.name));
        }
        Ok(Self { book, g, lage, haus, land, umriss, entwurf, o })
    }
    /// Fläche außerhalb des Baugrundstücks oder eines anderen Umrisses.
    fn ausserhalb(&self, was: &[Shape], von: &[Shape]) -> f64 {
        let klein = |s: &[Shape]| s.iter().map(|x| x.iter().map(|r| minus(r, self.o)).collect()).collect::<Vec<Shape>>();
        let innen: Vec<Ring> = klein(von).into_iter().flatten().collect();
        inhalt(&op(&klein(was), &innen, OverlayRule::Difference))
    }
    pub(super) fn hauskanten(&self) -> impl Iterator<Item = (XY, XY)> + '_ {
        self.umriss.iter().flatten().flat_map(|r| kanten(r))
    }
    pub(super) fn grenzen(&self) -> impl Iterator<Item = (XY, XY)> + '_ {
        self.land.iter().flatten().flat_map(|r| kanten(r))
    }
    /// Liegt der Punkt auf dem Baugrundstück?
    pub(super) fn auf_land(&self, p: XY) -> bool {
        self.land.iter().any(|s| innen_punkt(p, &s[0]) && !s[1..].iter().any(|h| innen_punkt(p, h)))
    }
    fn im_haus(&self, p: XY) -> bool {
        self.umriss.iter().any(|s| innen_punkt(p, &s[0]) && !s[1..].iter().any(|h| innen_punkt(p, h)))
    }
    pub(super) fn draussen(&self) -> f64 {
        self.ausserhalb(&self.umriss, &self.land)
    }
    /// Höhen des Bestandsgeländes entlang einer Strecke, lückenlos.
    fn gelaende(&self, a: XY, b: XY) -> R<Vec<[f64; 2]>> {
        let zuege = self.book.site.bestandsprofil(&[self.lage.lokal(a), self.lage.lokal(b)])?;
        let l = weg(a, b);
        match zuege.as_slice() {
            [z] if z.first().is_some_and(|p| p[0] < 1e-3) && z.last().is_some_and(|p| p[0] > l - 1e-3) => Ok(z.clone()),
            _ => Err("Das Bestandsgelände reicht nicht um das ganze Haus.".into()),
        }
    }
    /// Bezugshöhe an einer Wand.
    fn bezug_wand(&self, b: Gelaendebezug, von: XY, bis: XY) -> R<f64> {
        if let Gelaendebezug::Fest(h) = b {
            return Ok(h);
        }
        let z = self.gelaende(von, bis)?;
        Ok(match b {
            Gelaendebezug::Eckenmittel => (z[0][1] + z[z.len() - 1][1]) * 0.5,
            _ => z.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
        })
    }
    /// Bezugshöhe für das ganze Haus.
    fn bezug_haus(&self, b: Gelaendebezug) -> R<f64> {
        if let Gelaendebezug::Fest(h) = b {
            return Ok(h);
        }
        let mut tief = f64::INFINITY;
        let (mut summe, mut n) = (0., 0.);
        for (a, e) in self.umriss.iter().flat_map(|s| kanten(&s[0])) {
            let z = self.gelaende(a, e)?;
            summe += z[0][1];
            n += 1.;
            tief = z.iter().map(|p| p[1]).fold(tief, f64::min);
        }
        Ok(if b == Gelaendebezug::Eckenmittel { summe / n } else { tief })
    }
    /// Außenwände aller Geschosse mit Höhe und Tiefe der Abstandsfläche.
    pub(super) fn waende(&self, b: Gelaendebezug, faktor: f64, mindest: f64) -> R<Vec<Wand>> {
        let mut out = Vec::new();
        for k in self.haus.koerper.iter().filter(|k| k.geschoss) {
            let ring: Vec<XY> = k.ring.iter().map(|&p| self.lage.gitter(p)).collect();
            for s in plus(vereint(std::iter::once(ring), self.o), self.o) {
                for (von, bis) in kanten(&s[0]) {
                    let hoehe = k.oben - self.bezug_wand(b, von, bis)?;
                    out.push(Wand { von, bis, hoehe, tiefe: (hoehe * faktor).max(mindest) });
                }
            }
        }
        Ok(out)
    }
    /// Kleinster Abstand des Hauses zu einer Grenze des Baugrundstücks.
    pub(super) fn grenzabstand(&self) -> f64 {
        if self.draussen() > FLAECHE {
            return 0.;
        }
        let mut min = f64::INFINITY;
        for (a, b) in self.hauskanten() {
            for (c, d) in self.grenzen() {
                min = min.min(abstand_strecken(a, b, c, d));
            }
        }
        min
    }
    /// Abstand des Hauses zu einem Verlauf. Null, wenn er darunter liegt.
    fn abstand_verlauf(&self, a: &Auflage) -> f64 {
        let n = if a.geschlossen { a.verlauf.len() } else { a.verlauf.len() - 1 };
        let strecke = |i: usize| (a.verlauf[i], a.verlauf[(i + 1) % a.verlauf.len()]);
        let darin = a.verlauf.iter().any(|&p| self.im_haus(p))
            || a.geschlossen && self.umriss.iter().any(|s| s[0].iter().any(|&p| innen_punkt(p, &a.verlauf)));
        if darin {
            return 0.;
        }
        let mut min = f64::INFINITY;
        for (p, q) in self.hauskanten() {
            for (c, d) in (0..n).map(strecke) {
                min = min.min(abstand_strecken(p, q, c, d));
            }
        }
        min
    }
    /// Abstand der Außenwand, die der Baulinie am nächsten liegt.
    fn baulinie(&self, a: &Auflage) -> Option<f64> {
        let mut best: Option<f64> = None;
        for (p, q) in self.hauskanten() {
            for w in a.verlauf.windows(2) {
                let (c, d) = (w[0], w[1]);
                let l = weg(c, d);
                let u = [(d[0] - c[0]) / l, (d[1] - c[1]) / l];
                let s = |x: XY| (x[0] - c[0]) * u[0] + (x[1] - c[1]) * u[1];
                let quer = |x: XY| ((x[0] - c[0]) * u[1] - (x[1] - c[1]) * u[0]).abs();
                let schraeg = ((q[0] - p[0]) * u[1] - (q[1] - p[1]) * u[0]).abs() / weg(p, q);
                let deckung = s(p).max(s(q)).min(l) - s(p).min(s(q)).max(0.);
                if schraeg <= PARALLEL && deckung > 0.1 {
                    let x = quer(p).max(quer(q));
                    best = Some(best.map_or(x, |b| b.min(x)));
                }
            }
        }
        best
    }
}

/// Zwischenergebnis: Maß, Grenze und Beschreibung.
struct Messung {
    mass: Option<f64>,
    /// Grenze aus der Auflage, ohne Ausnahme.
    grenze: Option<f64>,
    ist: String,
    /// Fehlende Angaben. Nicht leer heißt offen.
    offen: Vec<String>,
    /// Das Maß ist eine untere Schranke. Eine Abweichung steht damit fest,
    /// ein Einhalten nicht.
    mindestens: bool,
}

pub(crate) fn pruefen(book: &Book, haus: &Hauslage) -> R<Pruefung> {
    let l = Lagebild::neu(book, haus)?;
    let mut out = Pruefung { hauslage: haus.name.clone(), befunde: vec![], waende: vec![], entwurf: l.entwurf.clone(), hinweise: haus.hinweise.clone() };
    if !l.entwurf.is_empty() {
        out.hinweise.push(format!("Das Baugrundstück enthält Entwürfe: {}. Sie sind kein amtlicher Bestand.", l.entwurf.join(", ")));
    }
    let auflagen = &l.g.auflagen;
    for a in &auflagen.liste {
        let m = messen(&l, a, &mut out.waende);
        let ausnahme = auflagen.ausnahmen.iter().find(|x| x.auflage == a.name && x.hauslage == haus.name);
        out.befunde.push(urteilen(a, m, ausnahme));
    }
    let ohne: Vec<&str> = Art::ALLE.into_iter().filter(|x| !auflagen.liste.iter().any(|a| a.art == *x)).map(Art::titel).collect();
    if !ohne.is_empty() {
        out.hinweise.push(format!("Ohne Vorgabe im Projekt: {}. Das heißt nicht, dass es keine gibt.", ohne.join(", ")));
    }
    Ok(out)
}

fn messen(l: &Lagebild, a: &Auflage, waende: &mut Vec<Wand>) -> Messung {
    let regeln = &l.book.regelwerk;
    let mut m = Messung { mass: None, grenze: None, ist: "nicht bestimmbar".into(), offen: vec![], mindestens: false };
    if !a.unsicher.trim().is_empty() {
        m.offen.push(a.unsicher.trim().to_owned());
    }
    // Vorgaben
    let mut wert = None;
    if !a.art.wert().is_empty() {
        match gueltig(a.wert.as_ref(), regeln, a.art.wert()) {
            Ok(w) => wert = Some(w.wert),
            Err(e) => m.offen.push(e),
        }
    }
    let verlauf = if a.art.verlauf() == Verlauf::Keiner {
        true
    } else {
        if a.verlauf.is_empty() {
            m.offen.push("Der Verlauf fehlt".into());
        }
        match &a.herkunft {
            None => m.offen.push("Das Dokument zum Verlauf fehlt".into()),
            Some(h) if h.stand.is_empty() => m.offen.push("Der Stand des Dokuments fehlt".into()),
            Some(_) => {}
        }
        !a.verlauf.is_empty()
    };
    if a.art.mit_bezug() && a.bezug.is_none() {
        m.offen.push("Der Höhenbezug fehlt".into());
    }
    if !verlauf {
        return m;
    }
    match a.art {
        Art::Baulinie => {
            m.grenze = wert;
            match l.baulinie(a) {
                Some(x) => m.mass = Some(x),
                None => {
                    m.ist = "keine Außenwand entlang der Linie".into();
                    m.mass = Some(l.abstand_verlauf(a));
                    m.grenze = wert.map(|_| -1.);
                }
            }
        }
        Art::Baugrenze => {
            m.grenze = Some(0.);
            m.mass = Some(l.ausserhalb(&l.umriss, &[vec![a.verlauf.clone()]]));
        }
        Art::Grenzabstand => {
            m.grenze = wert;
            m.mass = Some(l.grenzabstand());
        }
        Art::Wegerecht => {
            m.grenze = wert.map(|w| w * 0.5);
            m.mass = Some(l.abstand_verlauf(a));
        }
        Art::Schutzstreifen => {
            m.grenze = wert;
            m.mass = Some(l.abstand_verlauf(a));
        }
        Art::Grundflaechenzahl => {
            m.grenze = wert;
            m.mass = Some(inhalt(&l.umriss) / inhalt(&l.land));
        }
        Art::Geschossflaechenzahl => {
            m.grenze = wert;
            let summe: f64 = l.haus.koerper.iter().filter(|k| k.geschoss).map(|k| crate::platte::flaeche(&k.ring).abs()).sum();
            m.mass = Some(summe / inhalt(&l.land));
            if !l.haus.flaeche_offen.is_empty() {
                m.mindestens = true;
                m.offen.push(l.haus.flaeche_offen.clone());
            }
        }
        Art::Hoehe => {
            m.grenze = wert;
            if let Some(b) = a.bezug {
                match l.bezug_haus(b) {
                    Ok(h) => m.mass = Some(l.haus.oben() - h),
                    Err(e) => m.offen.push(e),
                }
            }
            if !l.haus.flaeche_offen.is_empty() {
                m.mindestens = true;
                m.offen.push(l.haus.flaeche_offen.clone());
            }
        }
        Art::Abstandsflaeche => {
            m.grenze = Some(0.);
            let mindest = match &a.mindest {
                None => Some(0.),
                w => match gueltig(w.as_ref(), regeln, "Mindesttiefe") {
                    Ok(w) => Some(w.wert),
                    Err(e) => {
                        m.offen.push(e);
                        None
                    }
                },
            };
            if let (Some(b), Some(f), Some(t)) = (a.bezug, wert, mindest) {
                match l.waende(b, f, t) {
                    Ok(w) => {
                        let alle = plus(vereint(w.iter().filter(|w| w.tiefe > 0.).map(|w| w.feld().to_vec()), l.o), l.o);
                        let fremd = l.ausserhalb(&alle, &l.land);
                        m.mass = Some(fremd);
                        if let Some(x) = w.iter().max_by(|x, y| x.tiefe.total_cmp(&y.tiefe)) {
                            m.ist = format!("{} auf fremdem Grund, größte Tiefe {} m bei {} m Wandhöhe", a.art.mass(fremd), de(x.tiefe, 2), de(x.hoehe, 2));
                        }
                        if waende.is_empty() {
                            *waende = w;
                        }
                    }
                    Err(e) => m.offen.push(e),
                }
            }
            if !l.haus.wand_offen.is_empty() {
                m.mindestens = true;
                m.offen.push(l.haus.wand_offen.clone());
            }
        }
    }
    if let (Some(x), true) = (m.mass, m.ist == "nicht bestimmbar") {
        m.ist = match a.art {
            Art::Baugrenze => format!("{} außerhalb", a.art.mass(x)),
            Art::Wegerecht => format!("{} bis zur Achse", a.art.mass(x)),
            _ => a.art.mass(x),
        };
    }
    m
}

fn urteilen(a: &Auflage, m: Messung, ausnahme: Option<&Ausnahme>) -> Befund {
    let art = a.art;
    let belegt = ausnahme.map(Ausnahme::belegt);
    // Eine belegte Ausnahme ersetzt die Grenze. Ohne Beleg ändert sie nichts.
    let zugelassen = ausnahme.filter(|x| x.belegt()).and_then(|x| x.wert);
    let grenze = m.grenze.map(|g| zugelassen.unwrap_or(g));
    let toleranz = if art.einheit() == "m²" { FLAECHE } else { RUNDUNG };
    let abweichung = match (m.mass, grenze) {
        (Some(x), Some(g)) if art.mindestens() && x < g - toleranz => Some(format!("es fehlen {}", art.mass(g - x))),
        (Some(x), Some(g)) if !art.mindestens() && x > g + toleranz => Some(if g < 0. { "die Baulinie ist nicht eingehalten".into() } else { format!("{} zu viel", art.mass(x - g)) }),
        _ => None,
    };
    let urteil = match (&abweichung, m.offen.is_empty()) {
        (Some(t), true) => Urteil::Abweichung(t.clone()),
        (Some(t), false) if m.mindestens && m.offen.len() == 1 => Urteil::Abweichung(t.clone()),
        (_, false) => Urteil::Offen(m.offen.join(". ")),
        (None, true) if m.mass.is_none() || grenze.is_none() => Urteil::Offen("Angaben fehlen".into()),
        (None, true) => Urteil::Eingehalten,
    };
    let regel = match (art, &a.wert) {
        (Art::Baugrenze, _) => "vollständig innerhalb".to_owned(),
        (_, None) => format!("{} fehlt", art.wert()),
        (Art::Abstandsflaeche, Some(w)) => format!(
            "{} × Wandhöhe{}, auf eigenem Grund",
            de(w.wert, 2),
            a.mindest.as_ref().map_or(String::new(), |x| format!(", mindestens {} m", de(x.wert, 2)))
        ),
        (Art::Wegerecht, Some(w)) => format!("mindestens {} m bis zur Achse bei {} m Breite", de(w.wert * 0.5, 2), de(w.wert, 2)),
        (_, Some(w)) => format!("{} {}", if art.mindestens() { "mindestens" } else { "höchstens" }, art.mass(w.wert)),
    };
    let mut soll = regel;
    if let (true, Some(b)) = (art.mit_bezug(), a.bezug) {
        soll = format!("{soll}, {}", b.titel());
    }
    if let Some(z) = zugelassen {
        soll = format!("{soll}. Belegte Ausnahme: {}", art.mass(z));
    }
    Befund { auflage: a.name.clone(), art, mass: m.mass, grenze, ist: m.ist, soll, urteil, ausnahme: belegt }
}

/// Punkt am Haus, Punkt auf der Grenze und die Grenzstrecke dazu.
pub(super) type Stelle = (XY, XY, (XY, XY));
/// Engste Stelle zwischen Haus und Grenze. Bei einer parallelen Wand zählt ihre
/// Mitte und nicht die zufällig zuerst gefundene Ecke.
pub(super) fn engste_stelle(l: &Lagebild) -> Option<Stelle> {
    let auf = |p: XY, u: XY, v: XY| {
        let (x, t) = lot(p, u, v);
        (x, [u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t])
    };
    let mut alle: Vec<(f64, bool, Stelle)> = Vec::new();
    for (a, b) in l.hauskanten() {
        let mitte = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        for (c, d) in l.grenzen() {
            for (p, zentral) in [(mitte, true), (a, false), (b, false)] {
                let (x, q) = auf(p, c, d);
                alle.push((x, zentral, (p, q, (c, d))));
            }
            for q in [c, d] {
                let (x, p) = auf(q, a, b);
                alle.push((x, false, (p, q, (c, d))));
            }
        }
    }
    let min = alle.iter().map(|x| x.0).fold(f64::INFINITY, f64::min);
    alle.retain(|x| x.0 <= min + 1e-6);
    alle.iter().find(|x| x.1).or(alle.first()).map(|x| x.2)
}
