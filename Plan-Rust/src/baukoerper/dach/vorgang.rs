//! Gemeinsame Fachoperation für Dächer. Werkzeug, Rechtsklickmenü und Agent
//! übergeben dieselbe Änderung. Die Prüfung läuft gegen das ganze Modell, die
//! Übernahme ist ein Schritt der Projektgeschichte und lässt sich mit Strg+Z
//! zurücknehmen.
use super::flaechen::{self, innen, laengen, linien, Flaeche};
use super::umriss;
use super::*;
use crate::app::Plan;
use crate::baukoerper::wandform::Head;
use crate::kern::Kind as ItemKind;

/// Eine Änderung an einem Dach. `dach` ist die Dachkennung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Aenderung {
    Neu(Dach),
    Neigung { dach: String, grad: f64 },
    Form { dach: String, form: Form },
    Kante { dach: String, teil: usize, kante: usize, rolle: Kante },
    Traufe { dach: String, hoehe: f64 },
    Ueberstand { dach: String, meter: f64 },
    Typ { dach: String, typ: String },
    Gaube { dach: String, gaube: Gaube },
    GaubeEntfernen { dach: String, id: String },
    Ablauf { dach: String, ablauf: Ablauf },
    AblaufEntfernen { dach: String, id: String },
    Loeschen { dach: String },
}

/// Geprüfte, noch nicht übernommene Dachänderung.
pub(crate) struct Dachwechsel {
    pub book: Book,
    pub bericht: String,
    epoch: u64,
}

/// Vorgaben für ein neues Dach aus dem Werkzeug.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Vorgabe {
    pub form: Form,
    pub neigung: f64,
    pub traufe: f64,
    pub ueberstand: f64,
    pub typ: String,
}
impl Default for Vorgabe {
    fn default() -> Self {
        Self {
            form: Form::Sattel,
            neigung: 35.,
            traufe: 3.,
            ueberstand: 0.5,
            typ: TYPEN[0].key.into(),
        }
    }
}

fn fit(b: &mut Book) -> &mut Vec<Dach> {
    &mut b.volumes.fit.get_or_insert_with(Default::default).daecher
}
fn finden<'a>(b: &'a mut Book, id: &str) -> R<&'a mut Dach> {
    fit(b).iter_mut().find(|d| d.id == id).ok_or_else(|| "Das Dach fehlt.".into())
}

impl Dach {
    /// Neues Dach über einem Umriss in der Außenwandflucht.
    pub(crate) fn neu(b: &Book, ix: usize, umriss: Vec<Pt>, v: &Vorgabe) -> R<Self> {
        let teile = umriss::teile(&umriss, v.form, v.neigung)?;
        let n = daecher(b).len() + 1;
        let d = Self {
            id: neue_id(),
            name: format!("Dach {n}"),
            level: b.identity.part("storey", ix),
            traufe: v.traufe,
            ueberstand: v.ueberstand,
            typ: v.typ.clone(),
            form: v.form,
            umriss: teile_umriss(&umriss),
            teile,
            gauben: Vec::new(),
            ablaeufe: Vec::new(),
            flaechen: Vec::new(),
        };
        Ok(d)
    }
    /// Dachkörper je sichtbarer Fläche, mit Gaubenöffnungen.
    pub(crate) fn koerper(&self) -> R<Vec<Body>> {
        let f = self.flaechen()?;
        let mut cuts: Vec<Vec<Cut>> = vec![Vec::new(); f.len()];
        for g in &self.gauben {
            let i = g.flaeche(self, &f)?;
            cuts[i].push(g.oeffnung(self)?);
        }
        let dicke = self.dachtyp().dicke();
        let mut out = Vec::with_capacity(f.len());
        for (n, (x, cuts)) in f.iter().zip(cuts).enumerate() {
            let g = x.ebene.steigung();
            let s = g.dist(Pt::default());
            let gu = g * (1. / s);
            // Ebene Dachfläche als Körper mit First am Rand der Fläche:
            // ridge 0 mit Normale −g oder ridge 1 mit Normale g, je nachdem,
            // welche Richtung im Winkelbereich 0° bis 180° liegt.
            let (nv, ridge) = if gu.x > 1e-12 { (gu * -1., 0.) } else if gu.x < -1e-12 { (gu, 1.) } else { (gu * -1., 0.) };
            let angle = (-nv.x).atan2(nv.y).abs().to_degrees().clamp(0., 180.);
            let tief = x
                .ring
                .iter()
                .copied()
                .min_by(|p, q| (p.x * gu.x + p.y * gu.y).total_cmp(&(q.x * gu.x + q.y * gu.y)))
                .unwrap();
            out.push(Body {
                id: self.flaechen_id(n),
                label: format!("{} · Fläche {}", self.name, n + 1),
                kind: BodyKind::Roof,
                level: Some(self.level.clone()),
                z: x.ebene.at(tief),
                depth: dicke,
                ring: x.ring.clone(),
                cuts,
                pitch: x.neigung,
                angle,
                ridge,
                clear: 2.6,
                wall: 0.24,
                gable: None,
            });
        }
        Ok(out)
    }
}

/// Der gespeicherte Umriss gegen den Uhrzeigersinn ohne doppelte Punkte.
fn teile_umriss(u: &[Pt]) -> Vec<Pt> {
    flaechen::bereinigen(flaechen::ccw(u.to_vec()), 1e-6)
}

/// Ersetzt die Dachkörper eines Dachs durch neu erzeugte.
fn erzeugen(b: &mut Book, id: &str) -> R<()> {
    let d = daecher(b).iter().find(|d| d.id == id).ok_or("Das Dach fehlt.")?.clone();
    d.pruefen()?;
    let neu = d.koerper()?;
    let alt = &d.flaechen;
    let pos = b.volumes.bodies.iter().position(|v| alt.contains(&v.id)).unwrap_or(b.volumes.bodies.len());
    b.volumes.bodies.retain(|v| !alt.contains(&v.id));
    let ids: Vec<String> = neu.iter().map(|v| v.id.clone()).collect();
    let pos = pos.min(b.volumes.bodies.len());
    b.volumes.bodies.splice(pos..pos, neu);
    finden(b, id)?.flaechen = ids;
    Ok(())
}

/// Wendet eine Änderung auf das Projekt an. Ohne Rücknahme, die regelt der Plan.
pub(crate) fn anwenden(b: &mut Book, a: Aenderung) -> R<String> {
    let id = match &a {
        Aenderung::Neu(d) => d.id.clone(),
        Aenderung::Neigung { dach, .. }
        | Aenderung::Form { dach, .. }
        | Aenderung::Kante { dach, .. }
        | Aenderung::Traufe { dach, .. }
        | Aenderung::Ueberstand { dach, .. }
        | Aenderung::Typ { dach, .. }
        | Aenderung::Gaube { dach, .. }
        | Aenderung::GaubeEntfernen { dach, .. }
        | Aenderung::Ablauf { dach, .. }
        | Aenderung::AblaufEntfernen { dach, .. }
        | Aenderung::Loeschen { dach } => dach.clone(),
    };
    let was = match a {
        Aenderung::Neu(d) => {
            if daecher(b).iter().any(|x| x.id == d.id) {
                return Err("Ein Dach mit dieser Kennung gibt es schon.".into());
            }
            if daecher(b).len() >= 16 {
                return Err("Höchstens 16 Dächer je Projekt.".into());
            }
            let t = format!("{} angelegt", d.form.titel());
            fit(b).push(d);
            t
        }
        Aenderung::Neigung { dach, grad } => {
            let d = finden(b, &dach)?;
            if !(1.0..=75.).contains(&grad) {
                return Err("Die Neigung muss zwischen 1° und 75° liegen.".into());
            }
            let alt = d.neigung();
            for t in &mut d.teile {
                t.neigung = grad;
            }
            format!("Neigung {alt:.1}° → {grad:.1}°")
        }
        Aenderung::Form { dach, form } => {
            let d = finden(b, &dach)?;
            let neigung = if d.neigung() <= FLACH_BIS { 35. } else { d.neigung() };
            d.teile = umriss::teile(&d.umriss, form, neigung)?;
            let alt = d.form;
            d.form = form;
            for g in &d.gauben {
                g.rahmen(d).map_err(|e| format!("{} · {e} Gaube zuerst entfernen.", g.art.titel()))?;
            }
            format!("{} → {}", alt.titel(), form.titel())
        }
        Aenderung::Kante { dach, teil, kante, rolle } => {
            let d = finden(b, &dach)?;
            let t = d.teile.get_mut(teil).ok_or("Das Dachteil fehlt.")?;
            let k = t.kanten.get_mut(kante).ok_or("Die Dachkante fehlt.")?;
            if *k == Kante::Anschluss || rolle == Kante::Anschluss {
                return Err("Innere Anschlusskanten bleiben, wie sie sind.".into());
            }
            let alt = *k;
            *k = rolle;
            format!("Kante {} von Teil {} · {} → {}", kante + 1, teil + 1, alt.titel(), rolle.titel())
        }
        Aenderung::Traufe { dach, hoehe } => {
            let d = finden(b, &dach)?;
            let alt = d.traufe;
            d.traufe = hoehe;
            format!("Traufhöhe {alt:.2} → {hoehe:.2} m")
        }
        Aenderung::Ueberstand { dach, meter } => {
            let d = finden(b, &dach)?;
            let alt = d.ueberstand;
            d.ueberstand = meter;
            format!("Überstand {alt:.2} → {meter:.2} m")
        }
        Aenderung::Typ { dach, typ } => {
            let t = Dachtyp::finden(&typ).ok_or("Unbekannter Dachtyp.")?;
            let d = finden(b, &dach)?;
            d.typ = typ;
            format!("Dachtyp {} · {:.0} mm", t.name, t.dicke() * 1000.)
        }
        Aenderung::Gaube { dach, mut gaube } => {
            if gaube.id.is_empty() {
                gaube.id = neue_id();
            }
            let d = finden(b, &dach)?;
            let t = gaube.art.titel();
            match d.gauben.iter_mut().find(|g| g.id == gaube.id) {
                Some(g) => *g = gaube,
                None => d.gauben.push(gaube),
            }
            format!("{t} gesetzt")
        }
        Aenderung::GaubeEntfernen { dach, id } => {
            let d = finden(b, &dach)?;
            let n = d.gauben.len();
            d.gauben.retain(|g| g.id != id);
            if d.gauben.len() == n {
                return Err("Die Gaube fehlt.".into());
            }
            "Gaube entfernt".into()
        }
        Aenderung::Ablauf { dach, mut ablauf } => {
            if ablauf.id.is_empty() {
                ablauf.id = neue_id();
            }
            let d = finden(b, &dach)?;
            if ablauf.name.trim().is_empty() {
                ablauf.name = format!("Ablauf {}", d.ablaeufe.len() + 1);
            }
            let name = ablauf.name.clone();
            match d.ablaeufe.iter_mut().find(|x| x.id == ablauf.id) {
                Some(x) => *x = ablauf,
                None => d.ablaeufe.push(ablauf),
            }
            format!("{name} gesetzt")
        }
        Aenderung::AblaufEntfernen { dach, id } => {
            let d = finden(b, &dach)?;
            let n = d.ablaeufe.len();
            d.ablaeufe.retain(|x| x.id != id);
            if d.ablaeufe.len() == n {
                return Err("Der Ablauf fehlt.".into());
            }
            "Ablauf entfernt".into()
        }
        Aenderung::Loeschen { dach } => {
            let alt = finden(b, &dach)?.flaechen.clone();
            b.volumes.bodies.retain(|v| !alt.contains(&v.id));
            fit(b).retain(|d| d.id != dach);
            if b.volumes.fit.as_deref().is_some_and(|f| *f == Default::default()) {
                b.volumes.fit = None;
            }
            b.volumes.validate()?;
            return Ok("Dach gelöscht".into());
        }
    };
    erzeugen(b, &id)?;
    b.volumes.validate()?;
    b.volumes.validate_levels(b)?;
    let d = daecher(b).iter().find(|d| d.id == id).ok_or("Das Dach fehlt.")?;
    Ok(format!("{} · {was} · {}", d.name, d.kurzbericht()?))
}

/// Zuordnung von Dachteilflächen zu einem Ablauf.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Einzug {
    pub ablauf: String,
    pub name: String,
    /// (Teilfläche, Grundfläche, Dachfläche) in m².
    pub teile: Vec<(String, f64, f64)>,
    pub grund: f64,
    pub dach: f64,
}

/// Mengen eines Dachs.
#[derive(Clone, Debug)]
pub(crate) struct Mengen {
    pub grund: f64,
    pub dach: f64,
    /// Öffnungen in der Dachfläche (wahre Fläche).
    pub abzug: f64,
    pub linien: Vec<(flaechen::Art, f64)>,
    /// (Schicht, Fläche m², Volumen m³).
    pub schichten: Vec<(String, f64, f64)>,
    /// (Art, Gaubendach, Front, Wangen).
    pub gauben: Vec<(String, f64, f64, f64)>,
    pub einzuege: Vec<Einzug>,
}

impl Dach {
    /// Teilflächen: alle Stücke derselben Traufebene.
    pub(crate) fn teilflaechen(f: &[Flaeche]) -> Vec<((usize, usize), Vec<usize>)> {
        let mut out: Vec<((usize, usize), Vec<usize>)> = Vec::new();
        for (i, x) in f.iter().enumerate() {
            match out.iter_mut().find(|(k, _)| *k == (x.teil, x.kante)) {
                Some((_, v)) => v.push(i),
                None => out.push(((x.teil, x.kante), vec![i])),
            }
        }
        out
    }
    pub(crate) fn teilname(&self, (teil, kante): (usize, usize)) -> String {
        format!("Teil {} · Traufe {}", teil + 1, kante + 1)
    }
    /// Abläufe mit ihren Dachteilflächen. Geneigte Teilflächen gehen ganz an
    /// den Ablauf, der ihrer Traufmitte am nächsten liegt. Flache Teilflächen
    /// teilen sich nach dem nächstgelegenen Ablauf auf.
    pub(crate) fn einzuege(&self, f: &[Flaeche]) -> Vec<Einzug> {
        let mut out: Vec<Einzug> = self
            .ablaeufe
            .iter()
            .map(|a| Einzug { ablauf: a.id.clone(), name: a.name.clone(), teile: Vec::new(), grund: 0., dach: 0. })
            .collect();
        if out.is_empty() {
            return out;
        }
        let naechster = |p: Pt| {
            (0..self.ablaeufe.len())
                .min_by(|i, j| self.ablaeufe[*i].ort.dist(p).total_cmp(&self.ablaeufe[*j].ort.dist(p)))
                .unwrap()
        };
        for (key, ix) in Self::teilflaechen(f) {
            let name = self.teilname(key);
            let neigung = f[ix[0]].neigung;
            let cos = neigung.to_radians().cos();
            let mut anteile = vec![0.; out.len()];
            if neigung <= FLACH_BIS {
                for &i in &ix {
                    for (k, a) in self.ablaeufe.iter().enumerate() {
                        let mut stueck = f[i].ring.clone();
                        for (j, o) in self.ablaeufe.iter().enumerate() {
                            if j == k {
                                continue;
                            }
                            // |p − a|² ≤ |p − o|²  ⇔  2(o − a)·p + |a|² − |o|² ≤ 0
                            let e = flaechen::Ebene {
                                gx: 2. * (o.ort.x - a.ort.x),
                                gy: 2. * (o.ort.y - a.ort.y),
                                c: a.ort.x.powi(2) + a.ort.y.powi(2) - o.ort.x.powi(2) - o.ort.y.powi(2),
                            };
                            stueck = flaechen::clip(&stueck, e);
                        }
                        anteile[k] += flaechen::signed(&stueck).abs();
                    }
                }
            } else {
                let (p, q) = ix
                    .iter()
                    .map(|&i| f[i].tiefste_kante())
                    .min_by(|x, y| {
                        let h = |(a, b): (Pt, Pt)| f[ix[0]].ebene.at((a + b) * 0.5);
                        h(*x).total_cmp(&h(*y))
                    })
                    .unwrap();
                // Die ganze Traufe der Teilfläche, nicht nur ein Stück.
                let ebene = f[ix[0]].ebene;
                let z = ebene.at((p + q) * 0.5);
                let mut punkte: Vec<Pt> = Vec::new();
                for &i in &ix {
                    let r = &f[i].ring;
                    for k in 0..r.len() {
                        let (a, b) = (r[k], r[(k + 1) % r.len()]);
                        if (ebene.at(a) - z).abs() < 1e-6 && (ebene.at(b) - z).abs() < 1e-6 {
                            punkte.push(a);
                            punkte.push(b);
                        }
                    }
                }
                let u = q - p;
                let t = |x: &Pt| (x.x - p.x) * u.x + (x.y - p.y) * u.y;
                let lo = punkte.iter().copied().min_by(|a, b| t(a).total_cmp(&t(b))).unwrap_or(p);
                let hi = punkte.iter().copied().max_by(|a, b| t(a).total_cmp(&t(b))).unwrap_or(q);
                let k = naechster((lo + hi) * 0.5);
                anteile[k] = ix.iter().map(|&i| f[i].grundflaeche()).sum();
            }
            for (k, g) in anteile.into_iter().enumerate() {
                if g > 1e-6 {
                    out[k].teile.push((name.clone(), g, g / cos));
                    out[k].grund += g;
                    out[k].dach += g / cos;
                }
            }
        }
        out
    }
    pub(crate) fn mengen(&self) -> R<Mengen> {
        let f = self.flaechen()?;
        let grund: f64 = f.iter().map(Flaeche::grundflaeche).sum();
        let brutto: f64 = f.iter().map(Flaeche::dachflaeche).sum();
        let mut abzug = 0.;
        let mut gauben = Vec::new();
        for g in &self.gauben {
            let c = g.oeffnung(self)?;
            let cos = self.teile[g.teil].neigung.to_radians().cos();
            abzug += c.area() / cos;
            let (d, v, w) = g.mengen(self)?;
            gauben.push((g.art.titel().to_string(), d, v, w));
        }
        let dach = brutto - abzug;
        let schichten = self
            .dachtyp()
            .schichten
            .iter()
            .map(|(n, mm)| (n.to_string(), dach, dach * mm / 1000.))
            .collect();
        Ok(Mengen {
            grund,
            dach,
            abzug,
            linien: laengen(&linien(&f)),
            schichten,
            gauben,
            einzuege: self.einzuege(&f),
        })
    }
    pub(crate) fn kurzbericht(&self) -> R<String> {
        let m = self.mengen()?;
        Ok(format!(
            "{} · {:.1}° · {} · Dachfläche {:.2} m² · Grundfläche {:.2} m²",
            self.form.kurz(),
            self.neigung(),
            self.dachtyp().name,
            m.dach,
            m.grund
        )
        .replace('.', ","))
    }
    /// Ausführlicher Mengenbericht für Prüfung und Agent.
    pub(crate) fn bericht(&self) -> R<String> {
        let m = self.mengen()?;
        let mut s = format!("{} · {}\n", self.name, self.kurzbericht()?);
        for (art, l) in &m.linien {
            s += &format!("{} {:.2} m\n", art.titel(), l);
        }
        for (n, a, v) in &m.schichten {
            s += &format!("{n} · {a:.2} m² · {v:.3} m³\n");
        }
        for (n, d, v, w) in &m.gauben {
            s += &format!("{n} · Dach {d:.2} m² · Front {v:.2} m² · Wangen {w:.2} m²\n");
        }
        for e in &m.einzuege {
            s += &format!("{} · Grundfläche {:.2} m² · Dachfläche {:.2} m²\n", e.name, e.grund, e.dach);
            for (t, g, d) in &e.teile {
                s += &format!("  {t} · {g:.2} m² · {d:.2} m²\n");
            }
        }
        Ok(s.replace('.', ","))
    }
}

impl Plan {
    /// Prüft eine Dachänderung gegen das ganze Modell.
    pub(crate) fn dach_pruefen(&self, a: Aenderung) -> R<Dachwechsel> {
        let mut book = self.book.clone();
        let bericht = anwenden(&mut book, a)?;
        book.volumes.forms.verify(&self.doc, &book)?;
        Ok(Dachwechsel { book, bericht, epoch: self.revision.epoch() })
    }
    pub(crate) fn dach_uebernehmen(&mut self, w: Dachwechsel) -> R<String> {
        if w.epoch != self.revision.epoch() {
            return Err("Das Modell wurde inzwischen geändert. Dach erneut prüfen.".into());
        }
        self.try_commit_all(self.doc.clone(), w.book, false)?;
        Ok(w.bericht)
    }
    /// Prüfen und Übernehmen in einem Schritt, für Bedienung und Agent.
    pub(crate) fn dach_setzen(&mut self, a: Aenderung) -> R<String> {
        let w = self.dach_pruefen(a)?;
        self.dach_uebernehmen(w)
    }
    /// Neues Dach über den Außenwänden des aktiven Geschosses, wenn `punkt`
    /// im Gebäude liegt.
    pub(crate) fn dach_aus_gebaeude(&mut self, punkt: Pt, v: &Vorgabe) -> R<String> {
        let umriss = umriss::aus_waenden(&self.doc)?;
        if !innen(&umriss, punkt) {
            return Err("Der Punkt liegt nicht im Gebäude. Umriss als Polygon zeichnen.".into());
        }
        self.dach_aus_umriss(umriss, v)
    }
    pub(crate) fn dach_aus_umriss(&mut self, umriss: Vec<Pt>, v: &Vorgabe) -> R<String> {
        let d = Dach::neu(&self.book, self.book.index(), umriss, v)?;
        self.dach_setzen(Aenderung::Neu(d))
    }
    /// Führt die Wände unter dem Dach bis zur Dachfläche (BIM-10,
    /// Dachanschluss). Wände unter Grat, Kehle oder First bleiben stehen,
    /// der Grund steht im Bericht. Ein Schritt der Projektgeschichte.
    pub(crate) fn dach_waende_fuehren(&mut self, dach: &str) -> R<String> {
        let d = daecher(&self.book).iter().find(|d| d.id == dach).ok_or("Das Dach fehlt.")?.clone();
        let ix = self
            .book
            .volumes
            .bodies
            .iter()
            .find(|v| d.flaechen.contains(&v.id))
            .and_then(|v| v.ix(&self.book))
            .ok_or("Der Geschossbezug des Dachs fehlt.")?;
        let waende: Vec<(u32, Pt)> = {
            let doc = self.book.house.as_ref().map_or(&self.doc, |h| h.doc(&self.doc, ix));
            doc.items.iter().filter(|w| w.kind == ItemKind::Wall).map(|w| (w.id, (w.a + w.b) * 0.5)).collect()
        };
        let start = self.book.clone();
        let mut gut = Vec::new();
        let mut nein = Vec::new();
        for (id, mitte) in waende {
            let Some(flaeche) = self
                .book
                .volumes
                .bodies
                .iter()
                .find(|v| d.flaechen.contains(&v.id) && innen(&v.ring, mitte))
                .map(|v| v.id.clone())
            else {
                continue;
            };
            let mut p = self.book.volumes.forms.0.get(&id).cloned().unwrap_or_default();
            if p.head.as_ref().is_some_and(|h| h.roof == flaeche) {
                continue;
            }
            p.head = Some(Head { roof: flaeche, gap: 0. });
            p.end_height = None;
            match self.wandform_pruefen(id, Some(p)) {
                Ok(w) => {
                    self.book = w.book;
                    gut.push(id);
                }
                Err(e) => nein.push(format!("Wand #{id} · {e}")),
            }
        }
        let ziel = std::mem::replace(&mut self.book, start);
        if gut.is_empty() {
            return Err(if nein.is_empty() {
                "Unter diesem Dach steht keine Wand, die noch anzuschließen ist.".into()
            } else {
                format!("Keine Wand angeschlossen.\n{}", nein.join("\n"))
            });
        }
        self.try_commit_all(self.doc.clone(), ziel, false)?;
        let mut s = format!(
            "{} Wand{} bis zur Dachfläche geführt: {}",
            gut.len(),
            if gut.len() == 1 { "" } else { "e" },
            gut.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(", ")
        );
        if !nein.is_empty() {
            s += &format!("\nNicht angeschlossen:\n{}", nein.join("\n"));
        }
        Ok(s)
    }
}
