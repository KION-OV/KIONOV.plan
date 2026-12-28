//! BIM-13 · Fenster und Öffnungen im Giebel über der Wandkrone oder der
//! Dachplatte.
//!
//! Die Öffnung gehört zu einer Wand, die das Dach führt. Sie teilt die
//! Wandköpfe aus `wand.rs` in kleinere senkrechte Körper. 3D, Ansicht,
//! Schnitt, Mengen und IFC lesen diese Körper und zeigen deshalb dieselbe
//! Öffnung.
use super::flaechen::{ccw, clip, signed, Ebene};
use super::wand::{dot, eben, gegen, Kopf, Wandkopf, REST};
use super::*;
use crate::kern::{Doc, Item, Kind as ItemKind};
use crate::schichten::Lage;

/// Vorgabe für die Höhe über der Öffnung bis zur Dachunterseite. Ein
/// Entwurfsmaß, kein Normwert und keine Bemessung.
pub(crate) const STURZ: f64 = 0.2;
const EPS: f64 = 1e-6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Giebelart {
    #[default]
    Fenster,
    Oeffnung,
}
impl Giebelart {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Fenster => "Giebelfenster",
            Self::Oeffnung => "Giebelöffnung",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Giebeloeffnung {
    pub id: String,
    pub dach: String,
    pub wand: u32,
    pub name: String,
    #[serde(default)]
    pub art: Giebelart,
    /// Mitte in Metern ab Wandanfang, entlang der Wandachse.
    pub mitte: f64,
    /// Unterkante über OK Fertigfußboden des Bezugsgeschosses.
    pub unten: f64,
    pub breite: f64,
    pub hoehe: f64,
    /// Höhe über der Öffnung, die unter dem Dach frei bleiben muss.
    pub sturz: f64,
}
impl Giebeloeffnung {
    pub fn seiten(&self) -> (f64, f64) {
        (self.mitte - self.breite * 0.5, self.mitte + self.breite * 0.5)
    }
    pub fn oben(&self) -> f64 {
        self.unten + self.hoehe
    }
    fn masse_pruefen(&self) -> R<()> {
        if !valid_id(&self.id) || self.name.trim().is_empty() || self.name.chars().count() > 56 {
            return Err("Kennung oder Name fehlt.".into());
        }
        if ![self.mitte, self.unten, self.breite, self.hoehe, self.sturz].iter().all(|v| v.is_finite())
            || !(0.2..=6.).contains(&self.breite)
            || !(0.2..=4.).contains(&self.hoehe)
            || !(0.0..=1.).contains(&self.sturz)
        {
            return Err("Breite 0,2 bis 6 m, Höhe 0,2 bis 4 m und Sturz bis 1 m wählen.".into());
        }
        Ok(())
    }
}

/// Rahmen und Glas eines Fensters in der Öffnung.
#[derive(Clone, Debug)]
pub(crate) struct Einbau {
    pub oeffnung: Giebeloeffnung,
    /// Senkrechte Körper, beim Glas mit `true`.
    pub teile: Vec<(Kopf, bool)>,
}

pub(crate) fn alle(b: &Book) -> &[Giebeloeffnung] {
    b.volumes.fit.as_ref().map_or(&[][..], |f| f.giebel.as_slice())
}
pub(super) fn der_wand<'a>(b: &'a Book, dach: &str, wand: u32) -> Vec<&'a Giebeloeffnung> {
    alle(b).iter().filter(|o| o.wand == wand && o.dach == dach).collect()
}

/// Halbebene quer zur Wand: Mit `s` = 1 bleibt, was höchstens `x` Meter vom
/// Wandanfang entfernt ist, mit `s` = −1 der Rest.
pub(super) fn quer((a, u): (Pt, Pt), x: f64, s: f64) -> Ebene {
    Ebene { gx: s * u.x, gy: s * u.y, c: -s * (dot(a, u) + x) }
}
fn streifen(ring: &[Pt], achse: (Pt, Pt), (s0, s1): (f64, f64)) -> Vec<Pt> {
    clip(&clip(ring, quer(achse, s0, -1.)), quer(achse, s1, 1.))
}

/// Körper der Wand ohne ihre Öffnungen.
pub(super) fn schneiden(koepfe: &[Kopf], achse: (Pt, Pt), liste: &[&Giebeloeffnung]) -> Vec<Kopf> {
    let mut v = koepfe.to_vec();
    for o in liste {
        v = v.into_iter().flat_map(|k| ausschnitt(k, achse, o)).collect();
    }
    v
}
fn ausschnitt(k: Kopf, achse: (Pt, Pt), o: &Giebeloeffnung) -> Vec<Kopf> {
    let ((s0, s1), z0, z1) = (o.seiten(), o.unten, o.oben());
    let hoch = k.ring.iter().map(|&p| k.oben.at(p)).fold(f64::MIN, f64::max);
    let mitte = streifen(&k.ring, achse, (s0, s1));
    if z1 <= k.unten + EPS || z0 >= hoch - EPS || signed(&mitte).abs() <= REST {
        return vec![k];
    }
    // Teil des Grundrisses, über dem das Dach höher als `z` liegt.
    let ueber = |z: f64| Ebene { gx: -k.oben.gx, gy: -k.oben.gy, c: z - k.oben.c };
    let mut out = Vec::new();
    let mut dazu = |ring: Vec<Pt>, unten: f64, oben: Ebene| {
        if signed(&ring).abs() > REST {
            out.push(Kopf { lage: k.lage, ring: ccw(ring), unten, oben });
        }
    };
    dazu(clip(&k.ring, quer(achse, s0, 1.)), k.unten, k.oben);
    dazu(clip(&k.ring, quer(achse, s1, -1.)), k.unten, k.oben);
    if z0 > k.unten + EPS {
        dazu(clip(&mitte, ueber(z0)), k.unten, eben(z0));
        dazu(clip(&mitte, gegen(ueber(z0))), k.unten, k.oben);
    }
    dazu(clip(&mitte, ueber(z1)), z1, k.oben);
    out
}

/// Fenster in der Öffnung. Lage und Fuge folgen dem Wandaufbau, wie bei
/// einem Fenster im Geschoss.
pub(super) fn einbau(book: &Book, w: &Item, o: &Giebeloeffnung) -> Einbau {
    let mut teile = Vec::new();
    if o.art == Giebelart::Fenster {
        let len = w.a.dist(w.b);
        let u = (w.b - w.a) * (1. / len);
        let v = Pt::new(-u.y, u.x);
        let (s0, s1) = o.seiten();
        let probe = Item {
            id: u32::MAX,
            kind: ItemKind::Window,
            host: w.id,
            a: w.a + u * s0,
            b: w.a + u * s1,
            thick: w.thick,
            height: o.hoehe,
            sill: o.unten,
            ..Item::default()
        };
        let r = crate::schichten::rahmen_an(w, book, &probe);
        let (mitte, halb, fuge, oben, unten) =
            r.map_or((0., 0.055f64.min(w.thick * 0.5), 0., 0., 0.), |r| (r.mitte, r.halb, r.fuge, r.oben, r.unten));
        let (x0, x1, z0, z1) = (s0 + fuge, s1 - fuge, o.unten + unten, o.oben() - oben);
        let rand = 0.065f64.min((x1 - x0) * 0.2).min((z1 - z0) * 0.19);
        let glas = book.walls.get(&w.id).map_or(0.024, |s| s.glass as f64 / 1000.).clamp(0.004, (2. * halb).max(0.004));
        let mut quader = |x: [f64; 2], z: [f64; 2], tief: f64, scheibe: bool| {
            if x[1] - x[0] > EPS && z[1] - z[0] > EPS {
                let p = |s: f64, q: f64| w.a + u * s + v * q;
                let (q0, q1) = (mitte - tief, mitte + tief);
                let ring = ccw(vec![p(x[0], q0), p(x[1], q0), p(x[1], q1), p(x[0], q1)]);
                teile.push((Kopf { lage: Lage::Massiv, ring, unten: z[0], oben: eben(z[1]) }, scheibe));
            }
        };
        quader([x0, x0 + rand], [z0, z1], halb, false);
        quader([x1 - rand, x1], [z0, z1], halb, false);
        quader([x0 + rand, x1 - rand], [z0, z0 + rand], halb, false);
        quader([x0 + rand, x1 - rand], [z1 - rand, z1], halb, false);
        let n = ((x1 - x0) / 1.3).ceil().clamp(1., 20.) as usize;
        let steg = rand * 0.86;
        let feld = (x1 - x0 - 2. * rand - steg * (n - 1) as f64) / n as f64;
        for i in 0..n {
            let x = x0 + rand + (feld + steg) * i as f64;
            quader([x, x + feld], [z0 + rand, z1 - rand], glas * 0.5, true);
            if i + 1 < n {
                quader([x + feld, x + feld + steg], [z0 + rand, z1 - rand], halb, false);
            }
        }
    }
    Einbau { oeffnung: o.clone(), teile }
}

/// Beginn des Giebels und tiefste Dachunterseite über einem Abschnitt der
/// Wand, dazu seine Grundfläche.
fn abschnitt(k: &Wandkopf, seiten: (f64, f64)) -> Option<(f64, f64, f64)> {
    let mut out: Option<(f64, f64, f64)> = None;
    for t in k.ganz() {
        let p = streifen(&t.ring, k.achse, seiten);
        let a = signed(&p).abs();
        if a <= REST {
            continue;
        }
        let tief = p.iter().map(|&q| t.oben.at(q)).fold(f64::MAX, f64::min);
        out = Some(out.map_or((t.unten, tief, a), |(u, o, s)| (u.max(t.unten), o.min(tief), s + a)));
    }
    out
}

/// Liegt die Öffnung samt Sturz ganz im Giebel?
fn platz(k: &Wandkopf, o: &Giebeloeffnung) -> R<()> {
    const SEITLICH: &str = "Die Öffnung reicht seitlich über den Giebel hinaus. Lage oder Breite ändern.";
    let (unten, dach, flaeche) = abschnitt(k, o.seiten()).ok_or(SEITLICH)?;
    if flaeche < 0.999 * o.breite * k.dicke {
        return Err(SEITLICH.into());
    }
    if o.unten < unten - EPS {
        let ab = format!("{unten:.2}").replace('.', ",");
        return Err(format!("Der Giebel beginnt erst bei {ab} m. Unterkante höher setzen."));
    }
    let fehlt = o.oben() + o.sturz - dach;
    if fehlt > EPS {
        let cm = (fehlt * 100. - 1e-6).ceil();
        return Err(format!("Bis zur Dachunterseite fehlen {cm:.0} cm für Öffnung und Sturz. Lage, Höhe oder Sturz ändern."));
    }
    Ok(())
}
fn ueberlappt(a: &Giebeloeffnung, b: &Giebeloeffnung) -> bool {
    let ((a0, a1), (b0, b1)) = (a.seiten(), b.seiten());
    a.wand == b.wand
        && a0 < b1 - EPS
        && b0 < a1 - EPS
        && a.unten < b.oben() + b.sturz - EPS
        && b.unten < a.oben() + a.sturz - EPS
}

/// Prüfung ohne Grundriss: Maße, Kennungen und Bezug zum Dach.
pub(crate) fn angaben_pruefen(liste: &[Giebeloeffnung], dachliste: &[Dach]) -> R<()> {
    if liste.len() > 256 {
        return Err("Höchstens 256 Giebelöffnungen je Projekt.".into());
    }
    for (i, o) in liste.iter().enumerate() {
        o.masse_pruefen().map_err(|e| format!("{} · {e}", o.name))?;
        if liste[..i].iter().any(|x| x.id == o.id) {
            return Err(format!("{} · Die Kennung ist doppelt vergeben.", o.name));
        }
        if !dachliste.iter().any(|d| d.id == o.dach) {
            return Err(format!("{} · Das Dach fehlt.", o.name));
        }
    }
    Ok(())
}
/// Prüfung gegen das ganze Modell. `doc` ist der Plan des aktiven Geschosses.
pub(crate) fn pruefen(doc: &Doc, book: &Book) -> R<()> {
    let liste = alle(book);
    if liste.is_empty() {
        return Ok(());
    }
    let koepfe = wand::koepfe(doc, book);
    for (i, o) in liste.iter().enumerate() {
        let k = koepfe.iter().find(|k| k.wand == o.wand && k.dach == o.dach);
        einzeln(book, k, o).map_err(|e| format!("{} · {e}", o.name))?;
        if let Some(x) = liste[..i].iter().find(|x| ueberlappt(x, o)) {
            return Err(format!("{} · Die Öffnung oder ihr Sturz überschneidet „{}“.", o.name, x.name));
        }
    }
    Ok(())
}
fn einzeln(book: &Book, k: Option<&Wandkopf>, o: &Giebeloeffnung) -> R<()> {
    if daecher(book).iter().any(|d| d.id == o.dach && d.attika.is_some()) {
        return Err("Eine Attika nimmt keine Giebelöffnung auf.".into());
    }
    let k = k.ok_or_else(|| {
        format!(
            "Wand #{} hat unter diesem Dach keinen Giebel. Die Öffnung zuerst entfernen oder die Wand bis zum Dach führen.",
            o.wand
        )
    })?;
    if k.innen {
        return Err("Öffnungen über der Wandkrone gibt es nur in Außenwänden.".into());
    }
    platz(k, o)
}

/// Giebel einer Wand, der Öffnungen aufnehmen kann.
pub(crate) fn giebel_an(doc: &Doc, book: &Book, wand: u32) -> Option<Wandkopf> {
    let k = crate::schichten::dachkoepfe(doc, book).into_iter().find(|k| k.wand == wand && !k.innen)?;
    daecher(book).iter().any(|d| d.id == k.dach && d.attika.is_none()).then_some(k)
}
/// Vorschlag für ein neues Fenster nahe `punkt`, sonst an der höchsten
/// Stelle. `None`, wenn auch das kleinste Fenster keinen Platz findet.
pub(crate) fn vorschlag(doc: &Doc, book: &Book, wand: u32, punkt: Pt) -> Option<Giebeloeffnung> {
    let k = giebel_an(doc, book, wand)?;
    let (a, u) = k.achse;
    let stelle = |p: Pt| (dot(p - a, u) * 100.).round() / 100.;
    let hoch = k
        .ganz()
        .iter()
        .flat_map(|t| t.ring.iter().map(|&p| (t.oben.at(p), p)))
        .max_by(|x, y| x.0.total_cmp(&y.0))?
        .1;
    let vorhanden = der_wand(book, &k.dach, wand);
    for mass in [1., 0.8, 0.6, 0.4] {
        for mitte in [stelle(punkt), stelle(hoch)] {
            let mut o = Giebeloeffnung {
                id: String::new(),
                dach: k.dach.clone(),
                wand,
                name: String::new(),
                art: Giebelart::Fenster,
                mitte,
                unten: 0.,
                breite: mass,
                hoehe: mass,
                sturz: STURZ,
            };
            let Some((unten, dach, _)) = abschnitt(&k, o.seiten()) else { continue };
            // 90 cm über dem Beginn des Giebels, sonst so hoch wie möglich.
            let brust = (unten + 0.9).min(dach - STURZ - mass);
            o.unten = ((brust * 100. + EPS).floor() / 100.).max(unten);
            if platz(&k, &o).is_ok() && !vorhanden.iter().any(|x| ueberlappt(x, &o)) {
                return Some(o);
            }
        }
    }
    None
}

/// Trägt eine Öffnung ein. Ohne Kennung entsteht eine neue, ohne Namen eine
/// Nummer.
pub(super) fn setzen(b: &mut Book, dach: &str, mut o: Giebeloeffnung) -> R<String> {
    let neu = o.id.is_empty();
    if neu {
        o.id = neue_id();
    }
    o.dach = dach.into();
    let fit = b.volumes.fit.as_mut().ok_or("Das Dach fehlt.")?;
    if o.name.trim().is_empty() {
        let frei = |n: &String| !fit.giebel.iter().any(|x| &x.name == n);
        o.name = (1..).map(|n| format!("{} {n}", o.art.titel())).find(frei).unwrap_or_default();
    }
    let masse = format!("{:.2} × {:.2} m", o.breite, o.hoehe).replace('.', ",");
    let s = format!("{} {} · {masse} in Wand #{}", o.name, if neu { "gesetzt" } else { "geändert" }, o.wand);
    match fit.giebel.iter_mut().find(|x| x.id == o.id) {
        Some(x) => *x = o,
        None => fit.giebel.push(o),
    }
    Ok(s)
}
pub(super) fn entfernen(b: &mut Book, dach: &str, id: &str) -> R<String> {
    let liste = &mut b.volumes.fit.as_mut().ok_or("Das Dach fehlt.")?.giebel;
    let i = liste.iter().position(|o| o.id == id && o.dach == dach).ok_or("Die Giebelöffnung fehlt.")?;
    Ok(format!("{} entfernt", liste.remove(i).name))
}
