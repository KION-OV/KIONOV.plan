//! Prüfung einer Hauslage gegen die Auflagen.
//!
//! Gerechnet wird im Gitter der Flurstücke mit dem Maßstab 1 der Projektlage.
//! Gegenüber der Örtlichkeit weicht eine Länge um den Abbildungsfaktor ab,
//! höchstens 0,4 mm je Meter. Höhen beziehen sich auf das Bestandsgelände.
//!
//! LAND-14: Wände, Dachüberstand und Untergeschosse werden getrennt gemessen.
//! Ob und wie weit Überstand und Untergeschosse zählen, sagt die Auflage. Zu
//! Balkonen, Vordächern und Wintergärten gibt es keinen Ansatz. Hängt das
//! Ergebnis davon ab, bleibt die Auflage offen.
use super::ansatz::Posten;
use super::feld::{abstandsflaechen, Ecke, Felder, Vorgaben, Wand};
use super::haus::Hauslage;
use super::*;
use crate::detail::Book;
use crate::wegsuche::grenzwert::{gueltig, Urteil, RUNDUNG};
use flurstuecke::{finden, kanten, lot, weg};
use i_overlay::core::overlay_rule::OverlayRule;
use super::super::pruefung::{inhalt, op, vereinigung, zurueck, Ring, Shape};
use umgebung::abstand_strecken;

/// Flächen unter diesem Wert entstehen durch Rundung.
const FLAECHE: f64 = 0.01;
/// Größte Schräge zwischen Baulinie und Außenwand in rad, rund 0,5°.
const PARALLEL: f64 = 0.0087;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub auflage: String,
    pub art: Art,
    /// Der Befund gilt für die Untergeschosse.
    pub unten: bool,
    /// Ergebnis in der Einheit der Auflage, wenn es sich messen lässt.
    pub mass: Option<f64>,
    /// Grenze einschließlich belegter Ausnahme.
    pub grenze: Option<f64>,
    pub ist: String,
    pub soll: String,
    pub urteil: Urteil,
    /// Ausnahme für diese Hauslage auf diesem Baugrundstück und ob sie wirkt.
    pub ausnahme: Option<bool>,
    /// EUR-08: Warum eine eingetragene Ausnahme hier nicht wirkt.
    pub ausnahme_grund: String,
    /// EUR-08: Geänderte Grundlagen. Die Auflage ist damit zu überprüfen.
    pub veraltet: Vec<String>,
}
impl Befund {
    pub(crate) fn titel(&self) -> String {
        if self.unten { format!("{} · Untergeschosse", self.auflage) } else { self.auflage.clone() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pruefung {
    pub hauslage: String,
    pub befunde: Vec<Befund>,
    /// Abstandsflächen der ersten auswertbaren Auflage.
    pub waende: Vec<Wand>,
    /// Bögen an den Gebäudeecken dazu.
    pub ecken: Vec<Ecke>,
    /// Teile des Hauses außerhalb des Baugrundstücks.
    pub ueberbau: Vec<String>,
    /// Kennungen des Baugrundstücks, die nur Entwurf sind.
    pub entwurf: Vec<String>,
    pub hinweise: Vec<String>,
}
impl Pruefung {
    pub(crate) fn finden(&self, auflage: &str) -> Option<&Befund> {
        self.befunde.iter().find(|b| b.auflage == auflage && !b.unten)
    }
    pub(crate) fn finden_unten(&self, auflage: &str) -> Option<&Befund> {
        self.befunde.iter().find(|b| b.auflage == auflage && b.unten)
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
    /// Vereinigte Grundfläche der Wände und Platten, außen gegen den
    /// Uhrzeigersinn.
    pub umriss: Vec<Shape>,
    /// Dieselbe Fläche mit Dachüberstand.
    pub mit_dach: Vec<Shape>,
    /// Vereinigte Untergeschosse.
    pub unten: Vec<Shape>,
    pub entwurf: Vec<String>,
    pub o: XY,
}
fn minus(r: &[XY], o: XY) -> Ring {
    r.iter().map(|p| [p[0] - o[0], p[1] - o[1]]).collect()
}
/// Vereinigt Ringe und rechnet dabei rund um `o`. Außenringe laufen gegen den
/// Uhrzeigersinn.
pub(super) fn vereint(ringe: impl Iterator<Item = Vec<XY>>, o: XY) -> Vec<Shape> {
    let mut acc: Vec<Shape> = Vec::new();
    for r in ringe {
        let r = vec![minus(&r, o)];
        acc = if acc.is_empty() { op(&vec![r], &vec![], OverlayRule::Union) } else { op(&acc, &r, OverlayRule::Union) };
    }
    zurueck(acc, o)
}
fn formkanten(s: &[Shape]) -> impl Iterator<Item = (XY, XY)> + '_ {
    s.iter().flatten().flat_map(|r| kanten(r))
}
fn enthalten(p: XY, s: &[Shape]) -> bool {
    s.iter().any(|s| innen_punkt(p, &s[0]) && !s[1..].iter().any(|h| innen_punkt(p, h)))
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
        let waende = || haus.koerper.iter().map(|k| gitter(&k.ring));
        let mit_dach = vereint(waende().chain(haus.dach.iter().map(|d| gitter(&d.ring))), o);
        let umriss = if haus.koerper.is_empty() { mit_dach.clone() } else { vereint(waende(), o) };
        if umriss.is_empty() {
            return Err(format!("{} hat über dem Gelände keine Grundfläche.", haus.name));
        }
        let unten = vereint(haus.untergeschosse.iter().map(|u| gitter(&u.ring)), o);
        Ok(Self { book, g, lage, haus, land, umriss, mit_dach, unten, entwurf, o })
    }
    /// Fläche außerhalb des Baugrundstücks oder eines anderen Umrisses.
    fn ausserhalb(&self, was: &[Shape], von: &[Shape]) -> f64 {
        if was.is_empty() {
            return 0.;
        }
        let klein = |s: &[Shape]| s.iter().map(|x| x.iter().map(|r| minus(r, self.o)).collect()).collect::<Vec<Shape>>();
        let innen: Vec<Ring> = klein(von).into_iter().flatten().collect();
        inhalt(&op(&klein(was), &innen, OverlayRule::Difference))
    }
    /// Kanten der Wände und der Untergeschosse, soweit diese darüber
    /// hinausragen.
    pub(super) fn hauskanten(&self) -> impl Iterator<Item = (XY, XY)> + '_ {
        let unten: &[Shape] = if self.unten_ragt() { &self.unten } else { &[] };
        formkanten(&self.umriss).chain(formkanten(unten))
    }
    pub(super) fn grenzen(&self) -> impl Iterator<Item = (XY, XY)> + '_ {
        formkanten(&self.land)
    }
    /// Liegt der Punkt auf dem Baugrundstück?
    pub(super) fn auf_land(&self, p: XY) -> bool {
        enthalten(p, &self.land)
    }
    /// Ragen die Untergeschosse über die Grundfläche darüber hinaus?
    fn unten_ragt(&self) -> bool {
        self.ausserhalb(&self.unten, &self.umriss) > FLAECHE
    }
    fn unterbau(&self, u: &haus::Unterbau) -> Vec<Shape> {
        vereint(std::iter::once(self.im_gitter(&u.ring)), self.o)
    }
    fn im_gitter(&self, ring: &[Pt]) -> Vec<XY> {
        ring.iter().map(|&p| self.lage.gitter(p)).collect()
    }
    /// Umriss zusammen mit allen Vorbauten.
    fn mit_vorbauten(&self, form: &[Shape]) -> Vec<Shape> {
        let mut acc: Vec<Shape> = form.iter().map(|s| s.iter().map(|r| minus(r, self.o)).collect()).collect();
        for v in &self.haus.vorbauten {
            acc = op(&acc, &vec![minus(&self.im_gitter(&v.ring), self.o)], OverlayRule::Union);
        }
        zurueck(acc, self.o)
    }
    /// Größte Entfernung von der Grenze außerhalb des Baugrundstücks.
    fn jenseits(&self, was: &[Shape]) -> f64 {
        let bis_grenze = |p: XY| self.grenzen().map(|(c, d)| lot(p, c, d).0).fold(f64::INFINITY, f64::min);
        was.iter().flatten().flatten().filter(|&&p| !self.auf_land(p)).map(|&p| bis_grenze(p)).fold(0.01, f64::max)
    }
    /// Teile außerhalb des Baugrundstücks mit Fläche und Tiefe.
    fn ueberbau(&self) -> Vec<String> {
        let zeile = |was: &str, m2: f64, form: &[Shape]| {
            (m2 > FLAECHE).then(|| format!("{was}: {} m² außerhalb des Baugrundstücks, bis {} m über die Grenze", de(m2, 2), de(self.jenseits(form), 2)))
        };
        let wand = self.ausserhalb(&self.umriss, &self.land);
        let mut out = Vec::new();
        out.extend(zeile("Haus", wand, &self.umriss));
        out.extend(zeile("Dachüberstand", self.ausserhalb(&self.mit_dach, &self.land) - wand, &self.mit_dach));
        for v in &self.haus.vorbauten {
            let form = vereint(std::iter::once(self.im_gitter(&v.ring)), self.o);
            out.extend(zeile(&v.name, self.ausserhalb(&form, &self.land), &form));
        }
        for u in &self.haus.untergeschosse {
            let form = self.unterbau(u);
            out.extend(zeile(&u.name, self.ausserhalb(&form, &self.land), &form));
        }
        out
    }
    /// So weit steht das Dach rechtwinklig über Wände und Platten hinaus.
    fn dachueberstand(&self) -> f64 {
        formkanten(&self.mit_dach)
            .map(|(a, b)| formkanten(&self.umriss).map(|(c, d)| abstand_strecken(a, b, c, d)).fold(f64::INFINITY, f64::min))
            .fold(0., f64::max)
    }
    /// Untergeschosse neben dem Haus, die über das Gelände ragen.
    fn unten_ueber_gelaende(&self) -> Vec<String> {
        let mut out = Vec::new();
        for u in &self.haus.untergeschosse {
            let form = self.unterbau(u);
            if self.ausserhalb(&form, &self.umriss) <= FLAECHE {
                continue;
            }
            match self.bezug(&form, Gelaendebezug::TiefsterPunkt) {
                Ok(g) if u.oben <= g + 0.01 => {}
                Ok(g) => out.push(format!("„{}“ ragt neben dem Haus bis {} m über das Gelände. Die Abstandsfläche davor ist nicht berücksichtigt", u.name, de(u.oben - g, 2))),
                Err(_) => out.push(format!("Ob „{}“ neben dem Haus über das Gelände ragt, ist ohne Gelände nicht prüfbar", u.name)),
            }
        }
        out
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
    pub(super) fn bezug_wand(&self, b: Gelaendebezug, von: XY, bis: XY) -> R<f64> {
        if let Gelaendebezug::Fest(h) = b {
            return Ok(h);
        }
        let z = self.gelaende(von, bis)?;
        Ok(match b {
            Gelaendebezug::Eckenmittel => (z[0][1] + z[z.len() - 1][1]) * 0.5,
            _ => z.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
        })
    }
    /// Bezugshöhe für einen ganzen Umriss.
    fn bezug(&self, was: &[Shape], b: Gelaendebezug) -> R<f64> {
        if let Gelaendebezug::Fest(h) = b {
            return Ok(h);
        }
        let mut tief = f64::INFINITY;
        let (mut summe, mut n) = (0., 0.);
        for (a, e) in was.iter().flat_map(|s| kanten(&s[0])) {
            let z = self.gelaende(a, e)?;
            summe += z[0][1];
            n += 1.;
            tief = z.iter().map(|p| p[1]).fold(tief, f64::min);
        }
        Ok(if b == Gelaendebezug::Eckenmittel { summe / n } else { tief })
    }
    /// Kleinster Abstand zu einer Grenze des Baugrundstücks. Jenseits der
    /// Grenze ist er negativ.
    fn grenzabstand(&self, was: &[Shape]) -> f64 {
        if self.ausserhalb(was, &self.land) > FLAECHE {
            return -self.jenseits(was);
        }
        let mut min = f64::INFINITY;
        for (a, b) in formkanten(was) {
            for (c, d) in self.grenzen() {
                min = min.min(abstand_strecken(a, b, c, d));
            }
        }
        min
    }
    /// Abstand zu einem Verlauf. Null, wenn er darunter liegt.
    fn abstand_verlauf(&self, a: &Auflage, was: &[Shape]) -> f64 {
        let n = if a.geschlossen { a.verlauf.len() } else { a.verlauf.len() - 1 };
        let strecke = |i: usize| (a.verlauf[i], a.verlauf[(i + 1) % a.verlauf.len()]);
        let darin = a.verlauf.iter().any(|&p| enthalten(p, was)) || a.geschlossen && was.iter().any(|s| s[0].iter().any(|&p| innen_punkt(p, &a.verlauf)));
        if darin {
            return 0.;
        }
        let mut min = f64::INFINITY;
        for (p, q) in formkanten(was) {
            for (c, d) in (0..n).map(strecke) {
                min = min.min(abstand_strecken(p, q, c, d));
            }
        }
        min
    }
    /// Ergebnis der räumlichen Auflagen für einen Umriss.
    fn raeumlich(&self, a: &Auflage, was: &[Shape]) -> f64 {
        match a.art {
            Art::Grenzabstand => self.grenzabstand(was),
            Art::Baugrenze => self.ausserhalb(was, &[vec![a.verlauf.clone()]]),
            _ => self.abstand_verlauf(a, was),
        }
    }
    /// Abstand der Außenwand, die der Baulinie am nächsten liegt.
    fn baulinie(&self, a: &Auflage) -> Option<f64> {
        let mut best: Option<f64> = None;
        for (p, q) in formkanten(&self.umriss) {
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

const OHNE_MASS: &str = "nicht bestimmbar";

/// Zwischenergebnis: Maß, Grenze und Beschreibung.
struct Messung {
    mass: Option<f64>,
    /// Grenze aus der Auflage, ohne Ausnahme.
    grenze: Option<f64>,
    ist: String,
    soll: String,
    /// Fehlende Angaben, ohne die nichts feststeht.
    offen: Vec<String>,
    /// Was im Maß noch fehlt. Es kann nur schlechter werden: Eine Abweichung
    /// steht damit fest, ein Einhalten nicht.
    schranke: Vec<String>,
    /// Maß mit Dachüberstand, wenn die Auflage ihn nicht regelt.
    mit_dach: Option<f64>,
    /// Maß mit allen Vorbauten, dahinter zusätzlich mit einem ungeregelten
    /// Dachüberstand.
    mit_vorbau: Option<[f64; 2]>,
    /// EUR-08: Verweise auf eine frühere Ausgabe.
    veraltet: Vec<String>,
}
impl Messung {
    fn neu(l: &Lagebild, a: &Auflage) -> Self {
        let belege = a.belege(l.g, &l.book.regelwerk);
        let mut m = Self { mass: None, grenze: None, ist: OHNE_MASS.into(), soll: String::new(), offen: vec![], schranke: vec![], mit_dach: None, mit_vorbau: None, veraltet: belege.veraltet };
        if !a.unsicher.trim().is_empty() {
            m.offen.push(a.unsicher.trim().to_owned());
        }
        if a.art.verlauf() != Verlauf::Keiner {
            if a.verlauf.is_empty() {
                m.offen.push("Der Verlauf fehlt".into());
            }
            match &a.herkunft {
                None => m.offen.push("Das Dokument zum Verlauf fehlt".into()),
                Some(h) if h.stand.is_empty() => m.offen.push("Der Stand des Dokuments fehlt".into()),
                Some(_) => {}
            }
        }
        m.offen.extend(belege.offen);
        m
    }
    /// Ansatz der Auflage. Ist er eingetragen, gilt aber nicht mehr, bleibt
    /// alles offen.
    fn ansatz(&mut self, a: &Auflage, regeln: &regelwerk::Regelwerk, posten: Posten) -> Option<f64> {
        match a.ansaetze.get(&posten)?.gueltig(regeln, posten.titel(a.art)) {
            Ok(w) => Some(w),
            Err(e) => {
                self.offen.push(e);
                None
            }
        }
    }
}
fn fehlt(a: &Auflage, posten: Posten) -> String {
    format!("Ansatz fehlt: {}", posten.titel(a.art))
}
fn beschreiben(art: Art, x: f64) -> String {
    match art {
        Art::Baugrenze => format!("{} außerhalb", art.mass(x)),
        Art::Wegerecht => format!("{} bis zur Achse", art.mass(x)),
        Art::Grenzabstand if x < 0. => format!("{} jenseits der Grenze", art.mass(-x)),
        _ => art.mass(x),
    }
}
fn summe<'a>(ringe: impl Iterator<Item = &'a Vec<Pt>>) -> f64 {
    ringe.map(|r| crate::platte::flaeche(r).abs()).sum()
}

pub(crate) fn pruefen(book: &Book, haus: &Hauslage) -> R<Pruefung> {
    let l = Lagebild::neu(book, haus)?;
    let mut out = Pruefung {
        hauslage: haus.name.clone(),
        befunde: vec![],
        waende: vec![],
        ecken: vec![],
        ueberbau: l.ueberbau(),
        entwurf: l.entwurf.clone(),
        hinweise: haus.hinweise.clone(),
    };
    if !l.entwurf.is_empty() {
        out.hinweise.push(format!("Das Baugrundstück enthält Entwürfe: {}. Sie sind kein amtlicher Bestand.", l.entwurf.join(", ")));
    }
    let auflagen = &l.g.auflagen;
    let mut felder = None;
    for a in &auflagen.liste {
        let oben = messen(&l, a, &mut felder);
        let namen = l.g.baugrundstueck();
        for (m, unten) in [(Some(oben), false), (messen_unten(&l, a), true)] {
            let Some(m) = m else { continue };
            let ausnahme = auflagen.ausnahme_fuer(&a.name, &haus.name, unten, namen).map(|x| (x.umfasst(namen) || x.flurstuecke.is_empty(), x.wirkung(&book.regelwerk, namen)));
            out.befunde.push(urteilen(a, m, unten, ausnahme, &haus.vorbauten));
        }
    }
    if let Some(f) = felder {
        (out.waende, out.ecken) = (f.waende, f.ecken);
    }
    if auflagen.grenzen.is_none() {
        out.hinweise.push("Für die Grundstücksgrenzen ist keine Grundlage eingetragen. Gerechnet wird mit dem eingelesenen Kataster.".into());
    }
    let ohne: Vec<&str> = Art::ALLE.into_iter().filter(|x| !auflagen.liste.iter().any(|a| a.art == *x)).map(Art::titel).collect();
    if !ohne.is_empty() {
        out.hinweise.push(format!("Ohne Vorgabe im Projekt: {}. Das heißt nicht, dass es keine gibt.", ohne.join(", ")));
    }
    Ok(out)
}

fn messen(l: &Lagebild, a: &Auflage, felder: &mut Option<Felder>) -> Messung {
    let regeln = &l.book.regelwerk;
    let mut m = Messung::neu(l, a);
    m.soll = soll(a);
    // Vorgaben
    let mut wert = None;
    if !a.art.wert().is_empty() {
        match gueltig(a.wert.as_ref(), regeln, a.art.wert()) {
            Ok(w) => wert = Some(w.wert),
            Err(e) => m.offen.push(e),
        }
    }
    if a.art.mit_bezug() && a.bezug.is_none() {
        m.offen.push("Der Höhenbezug fehlt".into());
    }
    if a.art.verlauf() != Verlauf::Keiner && a.verlauf.is_empty() {
        return m;
    }
    m.grenze = match a.art {
        Art::Baugrenze | Art::Abstandsflaeche => Some(0.),
        Art::Wegerecht => wert.map(|w| w * 0.5),
        _ => wert,
    };
    // Grundfläche der Wände oder mit Dachüberstand, je nach Ansatz.
    let mut form = &l.umriss;
    let mut ueberstand = 0.;
    let mut vergleich = false;
    if Posten::fuer(a.art).contains(&Posten::Ueberstand) {
        ueberstand = l.dachueberstand();
        if ueberstand > 0.001 {
            match m.ansatz(a, regeln, Posten::Ueberstand) {
                Some(u) if ueberstand <= u + 0.001 => {}
                Some(_) => form = &l.mit_dach,
                None => vergleich = !a.ansaetze.contains_key(&Posten::Ueberstand),
            }
        }
    }
    let vorbauten = (!l.haus.vorbauten.is_empty()).then(|| [l.mit_vorbauten(form), l.mit_vorbauten(if vergleich { &l.mit_dach } else { form })]);
    match a.art {
        Art::Baulinie => match l.baulinie(a) {
            Some(x) => m.mass = Some(x),
            None => {
                m.ist = "keine Außenwand entlang der Linie".into();
                m.mass = Some(l.abstand_verlauf(a, &l.umriss));
                m.grenze = wert.map(|_| -1.);
            }
        },
        Art::Baugrenze | Art::Grenzabstand | Art::Wegerecht | Art::Schutzstreifen => {
            m.mass = Some(l.raeumlich(a, form));
            m.mit_dach = vergleich.then(|| l.raeumlich(a, &l.mit_dach));
            m.mit_vorbau = vorbauten.map(|v| v.map(|f| l.raeumlich(a, &f)));
        }
        Art::Grundflaechenzahl => {
            let mut anteil = 0.;
            if l.unten_ragt() {
                anteil = m.ansatz(a, regeln, Posten::Unten).unwrap_or(0.);
                if !a.ansaetze.contains_key(&Posten::Unten) {
                    m.schranke.push(fehlt(a, Posten::Unten));
                }
            }
            let zahl = |form: &[Shape]| (inhalt(form) + anteil * l.ausserhalb(&l.unten, form)) / inhalt(&l.land);
            m.mass = Some(zahl(form));
            m.mit_dach = vergleich.then(|| zahl(&l.mit_dach));
            m.mit_vorbau = vorbauten.map(|v| v.map(|f| zahl(&f)));
        }
        Art::Geschossflaechenzahl => {
            let mut m2 = summe(l.haus.koerper.iter().filter(|k| k.geschoss).map(|k| &k.ring));
            if !l.haus.untergeschosse.is_empty() {
                m2 += m.ansatz(a, regeln, Posten::Unten).unwrap_or(0.) * summe(l.haus.untergeschosse.iter().map(|u| &u.ring));
                if !a.ansaetze.contains_key(&Posten::Unten) {
                    m.schranke.push(fehlt(a, Posten::Unten));
                }
            }
            m.mass = Some(m2 / inhalt(&l.land));
            for v in l.haus.vorbauten.iter().filter(|v| v.raum) {
                m.schranke.push(format!("Ob „{}“ zur Geschossfläche zählt, ist nicht festgelegt", v.name));
            }
            if !l.haus.flaeche_offen.is_empty() {
                m.schranke.push(l.haus.flaeche_offen.clone());
            }
        }
        Art::Hoehe => {
            if let Some(b) = a.bezug {
                match l.bezug(&l.umriss, b) {
                    Ok(h) => m.mass = Some(l.haus.oben() - h),
                    Err(e) => m.offen.push(e),
                }
            }
            if !l.haus.flaeche_offen.is_empty() {
                m.schranke.push(l.haus.flaeche_offen.clone());
            }
        }
        Art::Abstandsflaeche => flaeche_messen(l, a, wert, &mut m, felder),
    }
    if let (Some(x), true) = (m.mass, m.ist == OHNE_MASS) {
        m.ist = beschreiben(a.art, x);
        if let Some(y) = m.mit_dach.filter(|y| (x - y).abs() > RUNDUNG) {
            m.ist = format!("{}, mit Dachüberstand {}", m.ist, beschreiben(a.art, y));
        } else if !std::ptr::eq(form, &l.umriss) {
            m.ist = format!("{}, einschließlich {} m Dachüberstand", m.ist, de(ueberstand, 2));
        }
        if let Some([y, _]) = m.mit_vorbau.filter(|y| (x - y[0]).abs() > RUNDUNG) {
            m.ist = format!("{}, mit Vorbauten {}", m.ist, beschreiben(a.art, y));
        }
    }
    if !l.haus.weitere.is_empty() {
        m.schranke.push(format!("Weitere Häuser im Projekt sind nicht enthalten: {}", l.haus.weitere.join(", ")));
    }
    m
}

fn flaeche_messen(l: &Lagebild, a: &Auflage, wert: Option<f64>, m: &mut Messung, felder: &mut Option<Felder>) {
    let regeln = &l.book.regelwerk;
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
    let [traufe, giebel, neigung, ecken] = [Posten::Traufe, Posten::Giebel, Posten::Neigung, Posten::Ecken].map(|p| m.ansatz(a, regeln, p));
    if let (Some(bezug), Some(faktor), Some(mindest)) = (a.bezug, wert, mindest) {
        match abstandsflaechen(l, &Vorgaben { bezug, faktor, mindest, traufe, giebel, form: a.giebelform, neigung, ecken }) {
            Ok(f) => {
                let fremd = l.ausserhalb(&vereint(f.raender(), l.o), &l.land);
                m.mass = Some(fremd);
                if let Some(x) = f.waende.iter().max_by(|x, y| x.tiefe.total_cmp(&y.tiefe)) {
                    let dach = if x.dach > 0.005 { format!(", davon {} m Dachanteil", de(x.dach, 2)) } else { String::new() };
                    m.ist = format!("{} auf fremdem Grund, größte Tiefe {} m bei {} m Wandhöhe{dach}", a.art.mass(fremd), de(x.tiefe, 2), de(x.hoehe, 2));
                }
                m.schranke.extend(f.fehlt.iter().filter(|p| !a.ansaetze.contains_key(*p)).map(|&p| fehlt(a, p)));
                m.schranke.extend(f.gruende.iter().cloned());
                if felder.is_none() {
                    *felder = Some(f);
                }
            }
            Err(e) => m.offen.push(e),
        }
    }
    if !l.haus.wand_offen.is_empty() {
        m.schranke.push(l.haus.wand_offen.clone());
    }
    m.schranke.extend(l.unten_ueber_gelaende());
}

/// Untergeschosse gegen dieselbe Auflage. Sie bekommen keinen eigenen Befund,
/// wenn sie nicht über das Haus hinausragen und die Auflage nichts Eigenes
/// dazu sagt.
fn messen_unten(l: &Lagebild, a: &Auflage) -> Option<Messung> {
    if l.unten.is_empty() || !matches!(a.art, Art::Baugrenze | Art::Grenzabstand | Art::Wegerecht | Art::Schutzstreifen) {
        return None;
    }
    if a.art.verlauf() != Verlauf::Keiner && a.verlauf.is_empty() {
        return None;
    }
    let geregelt = a.ansaetze.contains_key(&Posten::Unten);
    let mut mass = l.raeumlich(a, &l.unten);
    if !geregelt && (!l.unten_ragt() || a.art == Art::Baugrenze && mass <= FLAECHE) {
        return None;
    }
    let mut m = Messung::neu(l, a);
    m.ist = beschreiben(a.art, mass);
    if !geregelt {
        m.offen.push(fehlt(a, Posten::Unten));
    }
    m.soll = "nicht festgelegt".into();
    if let Some(w) = m.ansatz(a, &l.book.regelwerk, Posten::Unten) {
        let zahl = de(w, 2);
        (m.grenze, m.soll) = match a.art {
            Art::Baugrenze => {
                mass *= w;
                (Some(0.), if w > 0. { format!("vollständig innerhalb, die Fläche außerhalb zählt zu {zahl}") } else { "Untergeschosse zählen nicht".into() })
            }
            Art::Wegerecht => (Some(w * 0.5), format!("mindestens {} m bis zur Achse bei {zahl} m Breite", de(w * 0.5, 2))),
            _ => (Some(w), format!("mindestens {zahl} m")),
        };
    }
    m.mass = Some(mass);
    Some(m)
}

/// Vorgabe der Auflage in Worten.
pub(super) fn soll(a: &Auflage) -> String {
    let art = a.art;
    let regel = match (art, &a.wert) {
        (Art::Baugrenze, _) => "vollständig innerhalb".to_owned(),
        (_, None) => format!("{} fehlt", art.wert()),
        (Art::Abstandsflaeche, Some(w)) => {
            let anteil = |p: Posten, was: &str| a.ansaetze.get(&p).filter(|x| x.wert() > 0.).map_or(String::new(), |x| format!(" + {} × {was}", de(x.wert(), 2)));
            let dach = format!("{}{}", anteil(Posten::Traufe, "Dachhöhe an der Traufseite"), anteil(Posten::Giebel, "Giebelhöhe an der Giebelseite"));
            let hoehe = if dach.is_empty() { "Wandhöhe".to_owned() } else { format!("(Wandhöhe{dach})") };
            format!("{} × {hoehe}{}, auf eigenem Grund", de(w.wert, 2), a.mindest.as_ref().map_or(String::new(), |x| format!(", mindestens {} m", de(x.wert, 2))))
        }
        (Art::Wegerecht, Some(w)) => format!("mindestens {} m bis zur Achse bei {} m Breite", de(w.wert * 0.5, 2), de(w.wert, 2)),
        (_, Some(w)) => format!("{} {}", if art.mindestens() { "mindestens" } else { "höchstens" }, art.mass(w.wert)),
    };
    match a.bezug {
        Some(b) if art.mit_bezug() => format!("{regel}, {}", b.titel()),
        _ => regel,
    }
}

fn urteilen(a: &Auflage, m: Messung, unten: bool, ausnahme: Option<(bool, R<f64>)>, vorbauten: &[haus::Vorbau]) -> Befund {
    let art = a.art;
    // Eine belegte Ausnahme für dieses Grundstück ersetzt die Grenze. Sonst
    // ändert sie nichts.
    let (hier, zugelassen, ausnahme_grund) = match ausnahme {
        None => (false, None, String::new()),
        Some((hier, Ok(w))) => (hier, Some(w), String::new()),
        Some((hier, Err(t))) => (hier, None, t),
    };
    let grenze = m.grenze.map(|g| zugelassen.unwrap_or(g));
    let toleranz = if art.einheit() == "m²" { FLAECHE } else { RUNDUNG };
    let vergleichen = |mass: Option<f64>| match (mass, grenze) {
        (Some(x), Some(g)) if art.mindestens() && x < g - toleranz => Some(format!("es fehlen {}", art.mass(g - x))),
        (Some(x), Some(g)) if !art.mindestens() && x > g + toleranz => Some(if g < 0. { "die Baulinie ist nicht eingehalten".into() } else { format!("{} zu viel", art.mass(x - g)) }),
        _ => None,
    };
    let abweichung = vergleichen(m.mass);
    let mut schranke = m.schranke;
    if abweichung.is_none() {
        // Reicht erst beides zusammen für eine Abweichung, wird beides genannt.
        let dach = vergleichen(m.mit_dach).is_some();
        let [vorbau, beides] = m.mit_vorbau.map_or([false; 2], |v| v.map(|x| vergleichen(Some(x)).is_some()));
        if dach || beides && !vorbau {
            schranke.push(fehlt(a, Posten::Ueberstand));
        }
        if vorbau || beides && !dach {
            let namen: Vec<String> = vorbauten.iter().map(|v| format!("„{}“", v.name)).collect();
            schranke.push(format!("Nicht festgelegt ist, wie Vorbauten zählen: {}", namen.join(", ")));
        }
    }
    let urteil = match abweichung {
        Some(t) if m.offen.is_empty() => Urteil::Abweichung(t),
        _ if !m.offen.is_empty() || !schranke.is_empty() => Urteil::Offen(m.offen.into_iter().chain(schranke).collect::<Vec<_>>().join(". ")),
        _ if m.mass.is_none() || grenze.is_none() => Urteil::Offen("Angaben fehlen".into()),
        _ => Urteil::Eingehalten,
    };
    let mut soll = m.soll;
    if let Some(z) = zugelassen {
        soll = format!("{soll}. Belegte Ausnahme: {}", art.mass(z));
    }
    Befund { auflage: a.name.clone(), art, unten, mass: m.mass, grenze, ist: m.ist, soll, urteil, ausnahme: hier.then_some(zugelassen.is_some()), ausnahme_grund, veraltet: m.veraltet }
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
