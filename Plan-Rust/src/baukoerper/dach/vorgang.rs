//! Gemeinsame Fachoperation für Dächer. Werkzeug, Rechtsklickmenü und Agent
//! übergeben dieselbe Änderung. Die Prüfung läuft gegen das ganze Modell, die
//! Übernahme ist ein Schritt der Projektgeschichte und lässt sich mit Strg+Z
//! zurücknehmen.
use super::flaechen::{self, innen, linien, Flaeche};
use super::umriss;
use super::*;
use crate::app::Plan;
use crate::baukoerper::wandform::Head;
use crate::kern::Kind as ItemKind;
use crate::regenwasser::{Entwaesserung, Fallrohr, Rinne, Rinnenmass, Rohrmass, Traufe};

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
    /// Das Dach führt die Außenwände bis an seine Unterseite.
    Waende { dach: String, an: bool },
    Attika { dach: String, attika: Option<Attika> },
    /// Fußpfette an allen Traufen. `None` nimmt sie weg.
    Fusspfette { dach: String, pfette: Option<Fusspfette> },
    /// Traufbrett an allen Traufen. `None` nimmt es weg.
    Traufbrett { dach: String, brett: Option<Traufbrett> },
    /// Fenster oder Öffnung im Giebel einer geführten Außenwand.
    Giebel { dach: String, oeffnung: giebel::Giebeloeffnung },
    GiebelEntfernen { dach: String, id: String },
    /// Maße der Rinne an einer Traufe. Ohne Rinne entsteht eine neue in der
    /// Dachentwässerung, mit den Abläufen der Fläche dahinter.
    Rinne { dach: String, teil: usize, kante: usize, masse: Rinnenmass },
    RinneEntfernen { dach: String, id: String },
    /// Fallrohr an einem Ablauf. Beide entstehen, wenn sie fehlen, und der
    /// Ablauf kommt zur Rinne, vor der er liegt.
    Fallrohr { dach: String, ablauf: Ablauf, masse: Rohrmass },
    FallrohrEntfernen { dach: String, id: String },
    /// BIM-36: eigene Maße der Dachform. Nicht genannte bleiben.
    Formmasse { dach: String, masse: Formmasse },
    /// BIM-36: größter Achsabstand der Sparren, `None` nimmt die Lage weg.
    Sparren { dach: String, abstand: Option<f64> },
    /// BIM-36: Angaben zur Shedverglasung, `None` nimmt sie weg.
    Shedglas { dach: String, angaben: Option<shedglas::Angaben> },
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
    /// BIM-36: eigene Maße der Dachform, sonst gelten Vorschläge.
    pub masse: Formmasse,
}
impl Default for Vorgabe {
    fn default() -> Self {
        Self {
            form: Form::Sattel,
            neigung: 35.,
            traufe: 3.,
            ueberstand: 0.5,
            typ: TYPEN[0].key.into(),
            masse: Formmasse::default(),
        }
    }
}

/// Fußpfette und Traufbrett gehören zu Sparren an einer freien Traufe.
fn traufholz_moeglich(d: &Dach) -> R<()> {
    if d.attika.is_some() {
        return Err("Hinter einer Attika gibt es keine freie Traufe. Die Attika zuerst entfernen.".into());
    }
    if rand::traufe::sparren(d.dachtyp()).is_none() {
        return Err(format!("Der Dachtyp „{}“ hat keine Sparren.", d.dachtyp().name));
    }
    Ok(())
}

/// Bis zu diesem Abstand gilt ein Dach als aufliegend.
const AUFLIEGEND: f64 = 0.005;

impl Vorgabe {
    /// Neigung, die das neue Dach an der Traufe bekommt. Ein Flachdach hat
    /// immer 2 %.
    pub(crate) fn anfangsneigung(&self) -> f64 {
        match self.form {
            Form::Flach => FLACH,
            _ => self.neigung,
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
        let teile = umriss::teile_mit(&umriss, v.form, v.neigung, &v.masse)?;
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
            waende: true,
            attika: None,
            traufholz: Default::default(),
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

/// Ändert die Angaben der Dachentwässerung als eine Änderung. `false`, wenn
/// alles beim Alten bleibt.
fn entwaesserung(b: &mut Book, f: impl FnOnce(&mut Entwaesserung)) -> R<bool> {
    let mut e = b.regenwasser.clone();
    f(&mut e);
    if e == b.regenwasser {
        return Ok(false);
    }
    e.revision = e.revision.saturating_add(1);
    e.pruefe()?;
    b.regenwasser = e;
    Ok(true)
}
/// Bis zu diesem Abstand von der Traufe gehört ein Ablauf zur Rinne davor.
const AN_RINNE: f64 = 0.6;

/// Ersetzt die Dachkörper eines Dachs durch neu erzeugte.
fn erzeugen(b: &mut Book, id: &str) -> R<()> {
    let d = daecher(b).iter().find(|d| d.id == id).ok_or("Das Dach fehlt.")?.clone();
    d.pruefen()?;
    let mut neu = d.koerper()?;
    crate::dacheinbau::oeffnen(b, &d, &mut neu)?; // BIM-24
    let alt = &d.flaechen;
    let pos = b.volumes.bodies.iter().position(|v| alt.contains(&v.id)).unwrap_or(b.volumes.bodies.len());
    let mitten: Vec<(String, Pt)> = b
        .volumes
        .bodies
        .iter()
        .filter(|v| alt.contains(&v.id) && !v.ring.is_empty())
        .map(|v| {
            let summe = v.ring.iter().fold(Pt::default(), |s, q| s + *q);
            (v.id.clone(), summe * (1. / v.ring.len() as f64))
        })
        .collect();
    // Ändert sich die Zahl der Flächen, folgt ein Wandanschluss der Fläche an
    // derselben Stelle und nicht ihrer Nummer.
    for h in b.volumes.forms.0.values_mut().filter_map(|f| f.head.as_mut()) {
        let Some((_, m)) = mitten.iter().find(|(id, _)| *id == h.roof) else { continue };
        if let Some(v) = neu.iter().find(|v| flaechen::innen(&v.ring, *m)) {
            h.roof = v.id.clone();
        }
    }
    b.volumes.bodies.retain(|v| !alt.contains(&v.id));
    let ids: Vec<String> = neu.iter().map(|v| v.id.clone()).collect();
    let pos = pos.min(b.volumes.bodies.len());
    b.volumes.bodies.splice(pos..pos, neu);
    finden(b, id)?.flaechen = ids;
    Ok(())
}

/// BIM-24: Erzeugt die Dachkörper neu, nachdem sich Dacheinbauten geändert haben.
pub(crate) fn neu_erzeugen(b: &mut Book, id: &str) -> R<()> {
    erzeugen(b, id)?;
    b.volumes.validate()?;
    b.volumes.validate_levels(b)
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
        | Aenderung::Waende { dach, .. }
        | Aenderung::Attika { dach, .. }
        | Aenderung::Fusspfette { dach, .. }
        | Aenderung::Traufbrett { dach, .. }
        | Aenderung::Giebel { dach, .. }
        | Aenderung::GiebelEntfernen { dach, .. }
        | Aenderung::Rinne { dach, .. }
        | Aenderung::RinneEntfernen { dach, .. }
        | Aenderung::Fallrohr { dach, .. }
        | Aenderung::FallrohrEntfernen { dach, .. }
        | Aenderung::Formmasse { dach, .. }
        | Aenderung::Sparren { dach, .. }
        | Aenderung::Shedglas { dach, .. }
        | Aenderung::Loeschen { dach } => dach.clone(),
    };
    let mut was = match a {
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
            let neigung = form.neigung_nach(d.form, d.neigung());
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
            let alt = d.rolle_setzen(teil, kante, rolle)?;
            format!("Kante {} von Teil {} · {} → {}", kante + 1, teil + 1, alt.titel(), rolle.titel())
        }
        Aenderung::Formmasse { dach, masse } => {
            let d = finden(b, &dach)?;
            let was = d.masse_setzen(&masse)?;
            for g in &d.gauben {
                g.rahmen(d).map_err(|e| format!("{} · {e} Gaube zuerst entfernen.", g.art.titel()))?;
            }
            was
        }
        Aenderung::Sparren { dach, abstand } => {
            finden(b, &dach)?;
            let l = &mut b.volumes.fit.get_or_insert_with(Default::default).sparrenlagen;
            let vorher = l.len();
            l.retain(|s| s.dach != dach);
            match abstand {
                Some(abstand) => {
                    l.push(sparren::Sparrenlage { dach, abstand });
                    format!("Sparrenlage mit höchstens {abstand:.2} m Achsabstand")
                }
                None if l.len() == vorher => return Err("Dieses Dach hat keine Sparrenlage.".into()),
                None => "Sparrenlage entfernt".into(),
            }
        }
        Aenderung::Shedglas { dach, angaben } => shedglas::setzen(b, &dach, angaben)?,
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
        Aenderung::Waende { dach, an } => {
            finden(b, &dach)?.waende = an;
            if an { "Außenwände bis zum Dach".into() } else { "Außenwände enden an der Wandkrone".into() }
        }
        Aenderung::Giebel { dach, oeffnung } => {
            finden(b, &dach)?;
            giebel::setzen(b, &dach, oeffnung)?
        }
        Aenderung::GiebelEntfernen { dach, id } => giebel::entfernen(b, &dach, &id)?,
        Aenderung::Attika { dach, attika } => {
            let d = finden(b, &dach)?;
            d.attika = attika;
            match attika {
                // Die Attika ist die Fortsetzung der Außenwand.
                Some(a) => {
                    d.waende = true;
                    let mut t = format!("Attika {:.0} cm über Dachhaut", a.hoehe * 100.);
                    if let Some(x) = a.abdeckung {
                        t += &format!(" · Abdeckung {}", x.art.titel());
                    }
                    t
                }
                None => "Attika entfernt".into(),
            }
        }
        Aenderung::Fusspfette { dach, pfette } => {
            let d = finden(b, &dach)?;
            if let Some(p) = pfette {
                traufholz_moeglich(d)?;
                if p == Fusspfette::default() {
                    return Err("Ein Maß der Fußpfette eingeben.".into());
                }
            }
            if d.traufholz.pfette == pfette {
                return Err(if pfette.is_some() { "Die Angaben zur Fußpfette sind unverändert." } else { "Dieses Dach hat keine Fußpfette." }.into());
            }
            d.traufholz.pfette = pfette;
            if pfette.is_some() { "Fußpfette gesetzt".into() } else { "Fußpfette entfernt".into() }
        }
        Aenderung::Traufbrett { dach, brett } => {
            let d = finden(b, &dach)?;
            if let Some(x) = brett {
                traufholz_moeglich(d)?;
                if x == Traufbrett::default() {
                    return Err("Ein Maß des Traufbretts eingeben.".into());
                }
            }
            if d.traufholz.brett == brett {
                return Err(if brett.is_some() { "Die Angaben zum Traufbrett sind unverändert." } else { "Dieses Dach hat kein Traufbrett." }.into());
            }
            d.traufholz.brett = brett;
            if brett.is_some() { "Traufbrett gesetzt".into() } else { "Traufbrett entfernt".into() }
        }
        Aenderung::Rinne { dach, teil, kante, masse } => {
            let d = finden(b, &dach)?.clone();
            if d.attika.is_some() {
                return Err("Hinter einer Attika gibt es keine vorgehängte Rinne. Die Attika zuerst entfernen.".into());
            }
            let f = d.flaechen()?;
            if d.shedrinne(teil) {
                return Err("Zwischen zwei Sheds liegt eine Shedrinne im Dach, keine vorgehängte Rinne. Dort Abläufe setzen und in der Dachentwässerung zuordnen.".into());
            }
            if !rand::abschnitte(&f).iter().any(|a| (a.teil, a.kante) == (teil, kante)) {
                return Err("An dieser Kante gibt es keine sichtbare Traufe.".into());
            }
            let t = Traufe { teil, kante };
            let name = d.teilname((teil, kante));
            let ablaeufe = || d.einzuege(&f).into_iter().filter(|z| z.teile.iter().any(|x| x.0 == name)).map(|z| z.ablauf).collect();
            let mut titel = String::new();
            let neu = entwaesserung(b, |e| {
                let da = e.rinnen.iter().position(|r| r.dach == dach && r.traufen.contains(&t));
                let i = da.unwrap_or_else(|| {
                    e.rinnen.push(Rinne {
                        id: neue_id(),
                        name: format!("Rinne {name}"),
                        dach: dach.clone(),
                        traufen: vec![t],
                        ablaeufe: ablaeufe(),
                        masse,
                    });
                    e.rinnen.len() - 1
                });
                e.rinnen[i].masse = masse;
                titel = e.rinnen[i].name.clone();
            })?;
            if !neu {
                return Err("Die Angaben zur Rinne sind unverändert.".into());
            }
            format!("{titel} gesetzt")
        }
        Aenderung::RinneEntfernen { dach, id } => {
            if !entwaesserung(b, |e| e.rinnen.retain(|r| r.id != id || r.dach != dach))? {
                return Err("Die Rinne fehlt.".into());
            }
            "Rinne entfernt".into()
        }
        Aenderung::Fallrohr { dach, mut ablauf, masse } => {
            if ablauf.id.is_empty() {
                ablauf.id = neue_id();
            }
            let d = finden(b, &dach)?;
            if ablauf.name.trim().is_empty() {
                ablauf.name = format!("Ablauf {}", d.ablaeufe.len() + 1);
            }
            let alt = d.ablaeufe.clone();
            match d.ablaeufe.iter_mut().find(|x| x.id == ablauf.id) {
                Some(x) => *x = ablauf.clone(),
                None => d.ablaeufe.push(ablauf.clone()),
            }
            let bewegt = d.ablaeufe != alt;
            let nah: Vec<(f64, Traufe)> = rand::abschnitte(&d.flaechen()?)
                .iter()
                .map(|a| (werkzeug::abstand(ablauf.ort, a.a, a.b), Traufe { teil: a.teil, kante: a.kante }))
                .filter(|x| x.0 <= AN_RINNE)
                .collect();
            let neu = entwaesserung(b, |e| {
                if !e.rinnen.iter().any(|r| r.ablaeufe.contains(&ablauf.id)) {
                    let passend = nah
                        .iter()
                        .filter_map(|(w, t)| Some((*w, e.rinnen.iter().position(|r| r.dach == dach && r.traufen.contains(t))?)))
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((_, i)) = passend {
                        e.rinnen[i].ablaeufe.push(ablauf.id.clone());
                    }
                }
                match e.fallrohre.iter_mut().find(|f| f.ablaeufe.contains(&ablauf.id)) {
                    Some(f) => f.masse = masse,
                    None => e.fallrohre.push(Fallrohr {
                        id: neue_id(),
                        name: ablauf.name.replacen("Ablauf", "Fallrohr", 1),
                        ablaeufe: vec![ablauf.id.clone()],
                        ziel: None,
                        masse,
                    }),
                }
            })?;
            if !neu && !bewegt {
                return Err("Die Angaben zum Fallrohr sind unverändert.".into());
            }
            format!("Fallrohr an {} gesetzt", ablauf.name)
        }
        Aenderung::FallrohrEntfernen { dach, id } => {
            finden(b, &dach)?;
            if !entwaesserung(b, |e| e.fallrohre.retain(|f| f.id != id))? {
                return Err("Das Fallrohr fehlt.".into());
            }
            "Fallrohr entfernt".into()
        }
        Aenderung::Loeschen { dach } => {
            let alt = finden(b, &dach)?.flaechen.clone();
            b.volumes.bodies.retain(|v| !alt.contains(&v.id));
            fit(b).retain(|d| d.id != dach);
            if let Some(f) = &mut b.volumes.fit {
                f.gruendaecher.retain(|g| g.dach != dach); // BIM-23
                f.sparrenlagen.retain(|s| s.dach != dach); // BIM-36
                f.shedglas.retain(|s| s.dach != dach); // BIM-36
                f.giebel.retain(|o| o.dach != dach);
                f.innenwaende.retain(|w| w.dach != dach);
            }
            b.dacheinbauten.liste.retain(|e| e.dach != dach); // BIM-24
            b.flachdach.dach_entfernt(&dach); // BIM-25
            if b.volumes.fit.as_deref().is_some_and(|f| *f == Default::default()) {
                b.volumes.fit = None;
            }
            b.volumes.validate()?;
            return Ok("Dach gelöscht".into());
        }
    };
    was += shedglas::aufraeumen(b, &id); // BIM-36
    erzeugen(b, &id)?;
    b.volumes.validate()?;
    b.volumes.validate_levels(b)?;
    let d = daecher(b).iter().find(|d| d.id == id).ok_or("Das Dach fehlt.")?;
    Ok(format!("{} · {was} · {}", d.name, d.kurzbericht(b)?))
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
    /// BIM-36: First über der Traufe und Rauminhalt zwischen Traufhöhe und
    /// Dachhaut, in der Außenwandflucht.
    pub first: f64,
    pub inhalt: f64,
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
    /// BIM-36: Dachflächen, wie sie heißen und zählen. Am Tonnendach ist das
    /// eine je Traufe, sonst eine je Ebene.
    pub(crate) fn benannte_flaechen(&self, f: &[Flaeche]) -> Vec<((usize, usize), Vec<usize>)> {
        if self.form == Form::Tonne { self.wasserflaechen(f) } else { Self::teilflaechen(f) }
    }
    /// BIM-36: Stücke, deren Wasser zur selben Traufe läuft. Am Mansard- und
    /// Tonnendach gehören dazu alle Ebenen über dieser Traufe.
    pub(crate) fn wasserflaechen(&self, f: &[Flaeche]) -> Vec<((usize, usize), Vec<usize>)> {
        let mut out: Vec<((usize, usize), Vec<usize>)> = Vec::new();
        for ((teil, kante), ix) in Self::teilflaechen(f) {
            let key = (teil, self.teile[teil].basis(kante));
            match out.iter_mut().find(|(k, _)| *k == key) {
                Some((_, v)) => v.extend(ix),
                None => out.push((key, ix)),
            }
        }
        out
    }
    pub(crate) fn teilname(&self, (teil, kante): (usize, usize)) -> String {
        let Some(t) = self.teile.get(teil) else {
            return format!("Teil {} · Traufe {}", teil + 1, kante + 1);
        };
        let (basis, stufe) = (t.basis(kante), t.stufe(kante));
        let rolle = if t.kanten[basis] == Kante::Krueppelwalm { "Krüppelwalm" } else { "Traufe" };
        let zusatz = match t.profil {
            Some(Profil::Mansarde { .. }) if stufe > 0 => " oben".to_owned(),
            _ => String::new(),
        };
        format!("Teil {} · {rolle} {}{zusatz}", teil + 1, basis + 1)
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
        for (key, ix) in self.wasserflaechen(f) {
            let name = self.teilname(key);
            let neigung = f[ix[0]].neigung;
            let faktor = ix.iter().map(|&i| self.dachflaeche(&f[i])).sum::<f64>()
                / ix.iter().map(|&i| f[i].grundflaeche()).sum::<f64>();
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
                    out[k].teile.push((name.clone(), g, g * faktor));
                    out[k].grund += g;
                    out[k].dach += g * faktor;
                }
            }
        }
        out
    }
    pub(crate) fn mengen(&self) -> R<Mengen> {
        let f = self.flaechen()?;
        let grund: f64 = f.iter().map(Flaeche::grundflaeche).sum();
        let brutto: f64 = f.iter().map(|x| self.dachflaeche(x)).sum();
        let mut abzug = 0.;
        let mut gauben = Vec::new();
        for g in &self.gauben {
            let c = g.oeffnung(self)?;
            let cos = self.teile[g.teil].neigung_von(g.kante).to_radians().cos();
            abzug += (c.area() - g.rest(self)?) / cos;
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
        let (first, inhalt) = self.raum(&f);
        Ok(Mengen {
            grund,
            dach,
            first,
            inhalt,
            abzug,
            linien: self.wahre_laengen(&linien(&f)),
            schichten,
            gauben,
            einzuege: self.einzuege(&f),
        })
    }
    /// BIM-24: Mengen im Projekt, auch abzüglich der Öffnungen für Einbauten.
    pub(crate) fn mengen_im(&self, b: &Book) -> R<Mengen> {
        let mut m = self.mengen()?;
        let ab = crate::dacheinbau::abzug(b, &self.id);
        if ab > 0. {
            let bleibt = (m.dach - ab) / m.dach;
            m.dach -= ab;
            m.abzug += ab;
            for s in &mut m.schichten {
                s.1 *= bleibt;
                s.2 *= bleibt;
            }
        }
        Ok(m)
    }
    pub(crate) fn kurzbericht(&self, b: &Book) -> R<String> {
        let m = self.mengen_im(b)?;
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
    pub(crate) fn bericht(&self, b: &Book) -> R<String> {
        let m = self.mengen_im(b)?;
        let mut s = format!("{} · {}\n", self.name, self.kurzbericht(b)?);
        s += &crate::dacheinbau::berichtszeilen(b, &self.id); // BIM-24
        if let Some(z) = self.masszeile() {
            s += &format!("{z}\n");
        }
        s += &format!("First {:.2} m über der Traufe · Rauminhalt darunter {:.2} m³\n", m.first, m.inhalt);
        for (art, l) in &m.linien {
            s += &format!("{} {:.2} m\n", art.titel(), l);
        }
        s += &sparren::bericht(b, self); // BIM-36
        s += &shedglas::bericht(b, self); // BIM-36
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
        // Ein aufliegendes Dach bleibt aufliegend, wenn sich seine Dicke in
        // der Wandflucht durch Neigung, Form oder Dachtyp ändert.
        let folgt = match &a {
            Aenderung::Neigung { dach, .. } | Aenderung::Form { dach, .. } | Aenderung::Typ { dach, .. } => daecher(&book)
                .iter()
                .find(|d| &d.id == dach && d.waende)
                .filter(|d| self.dach_luft(d).is_some_and(|x| x.abs() < AUFLIEGEND))
                .map(|d| d.id.clone()),
            _ => None,
        };
        let id = match &a {
            Aenderung::Neu(d) => Some(d.id.clone()),
            Aenderung::Traufe { dach, .. }
            | Aenderung::Waende { dach, .. }
            | Aenderung::Neigung { dach, .. }
            | Aenderung::Form { dach, .. }
            | Aenderung::Typ { dach, .. } => Some(dach.clone()),
            _ => None,
        };
        let mut bericht = anwenden(&mut book, a)?;
        let hinweis = id.as_ref().and_then(|id| daecher(&book).iter().find(|d| &d.id == id)?.formhinweis()); // BIM-36
        if let Some(dach) = folgt {
            let (traufe, hoehe) = {
                let d = daecher(&book).iter().find(|d| d.id == dach).ok_or("Das Dach fehlt.")?;
                let ix = wand::ebene_von(&book, d).ok_or("Der Geschossbezug des Dachs fehlt.")?;
                (d.traufe, self.dach_auflage(ix, d.dachtyp(), d.traufneigung()))
            };
            if (hoehe - traufe).abs() > 5e-4 {
                anwenden(&mut book, Aenderung::Traufe { dach, hoehe })?;
                bericht += &format!(" · Traufe folgt auf {hoehe:.2} m").replace('.', ",");
            }
        } else if let Some(d) = id.and_then(|id| daecher(&book).iter().find(|d| d.id == id && d.waende)) {
            if let Some(x) = self.dach_luft(d).filter(|x| *x < -AUFLIEGEND) {
                bericht += &format!(
                    " · Achtung: Das Dach schneidet {:.0} cm in Platte oder Wand. Rechtsklick am Dach, „Traufe auf Auflager setzen“",
                    (-x * 100.).max(1.)
                );
            }
        }
        if let Some(h) = hinweis {
            bericht += &format!(" · Hinweis: {h}");
        }
        book.volumes.forms.verify(&self.doc, &book)?;
        giebel::pruefen(&self.doc, &book)?;
        bericht += &crate::solar::pruefhinweis(&self.book, &book); // BIM-22
        bericht += &crate::dacheinbau::pruefhinweis(&self.book, &book); // BIM-24
        bericht += &crate::dachsicherheit::nachfuehren(&self.doc, &self.book, &mut book); // BIM-26
        bericht += &crate::flachdach::pruefhinweis(&self.book, &book); // BIM-25
        bericht += &crate::vorbau::dachhinweis(&self.doc, &self.book, &book); // BIM-47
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
        let umriss = umriss::hausflucht(&self.doc, &self.book)?;
        if !innen(&umriss, punkt) {
            return Err("Der Punkt liegt nicht im Gebäude. Umriss als Polygon zeichnen.".into());
        }
        self.dach_aus_umriss(umriss, v)
    }
    pub(crate) fn dach_aus_umriss(&mut self, umriss: Vec<Pt>, v: &Vorgabe) -> R<String> {
        let d = Dach::neu(&self.book, self.book.index(), umriss, v)?;
        self.dach_setzen(Aenderung::Neu(d))
    }
    /// Führt die Wände unter dem Dach bis zur Dachunterseite. Außenwände führt
    /// das Dach selbst, auch über First, Grat und Kehle. Innenwände unter
    /// einer Dachfläche erhalten den Dachanschluss aus BIM-10, unter mehreren
    /// führt sie das Dach selbst. Wände, für die beides nicht geht, nennt der
    /// Bericht mit dem Grund. Ein Schritt der Projektgeschichte.
    pub(crate) fn dach_waende_fuehren(&mut self, dach: &str) -> R<String> {
        let w = self.dach_waende_pruefen(dach)?;
        if w.book == self.book {
            return Ok(format!("Keine Änderung nötig.\n{}", w.bericht));
        }
        self.dach_uebernehmen(w)
    }
    /// Prüft den Wandanschluss, ohne etwas zu ändern.
    pub(crate) fn dach_waende_pruefen(&self, dach: &str) -> R<Dachwechsel> {
        let d = daecher(&self.book).iter().find(|d| d.id == dach).ok_or("Das Dach fehlt.")?.clone();
        let ix = wand::ebene_von(&self.book, &d).ok_or("Der Geschossbezug des Dachs fehlt.")?;
        let (aussen, innenwaende): (Vec<u32>, Vec<(u32, Pt)>) = {
            let doc = self.book.house.as_ref().map_or(&self.doc, |h| h.doc(&self.doc, ix));
            let aussen: Vec<u32> = wand::aussenwaende(doc, &self.book, &d)
                .iter()
                .filter(|(w, _)| !self.book.walls.get(&w.id).is_some_and(|s| s.partition()))
                .map(|(w, _)| w.id)
                .collect();
            let rest = doc
                .items
                .iter()
                .filter(|w| w.kind == ItemKind::Wall && !aussen.contains(&w.id))
                .map(|w| (w.id, (w.a + w.b) * 0.5))
                .collect();
            (aussen, rest)
        };
        let mut book = self.book.clone();
        // Ein älterer Anschluss an eine Fläche dieses Dachs geht in der
        // Führung durch das Dach auf.
        for id in &aussen {
            let Some(mut p) = book.volumes.forms.0.get(id).cloned() else { continue };
            if p.head.as_ref().is_some_and(|h| d.flaechen.contains(&h.roof)) {
                p.head = None;
                if let Ok(w) = self.wandform_wechsel(&book, *id, Some(p)) {
                    book = w.book;
                }
            }
        }
        if let Ok(d) = finden(&mut book, dach) {
            d.waende = true;
        }
        let mut gut = Vec::new();
        let mut nein = Vec::new();
        for (id, mitte) in innenwaende {
            if innenwand::gefuehrt(&book, dach, id) {
                continue;
            }
            let flaeche = book
                .volumes
                .bodies
                .iter()
                .find(|v| d.flaechen.contains(&v.id) && innen(&v.ring, mitte))
                .map(|v| v.id.clone());
            let mut fehler = None;
            if let Some(flaeche) = flaeche {
                let mut p = book.volumes.forms.0.get(&id).cloned().unwrap_or_default();
                if p.head.as_ref().is_some_and(|h| h.roof == flaeche) {
                    continue;
                }
                p.head = Some(Head { roof: flaeche, gap: 0. });
                p.end_height = None;
                match self.wandform_wechsel(&book, id, Some(p)) {
                    Ok(w) => {
                        book = w.book;
                        gut.push(id);
                        continue;
                    }
                    Err(e) => fehler = Some(e),
                }
            }
            // Unter First, Grat oder Kehle führt das Dach die Wand selbst. Ein
            // älterer Anschluss an eine einzelne Fläche entfällt dabei.
            let mut b = book.clone();
            if let Some(mut p) = b.volumes.forms.0.get(&id).cloned() {
                if p.head.as_ref().is_some_and(|h| d.flaechen.contains(&h.roof)) {
                    p.head = None;
                    if let Ok(w) = self.wandform_wechsel(&book, id, Some(p)) {
                        b = w.book;
                    }
                }
            }
            innenwand::eintragen(&mut b, dach, id);
            let geht = {
                let doc = b.house.as_ref().map_or(&self.doc, |h| h.doc(&self.doc, ix));
                wand::koepfe_ebene(doc, &b, ix).iter().any(|k| k.wand == id && k.dach == dach)
            };
            if geht {
                book = b;
            } else if let Some(e) = fehler {
                nein.push(format!("Wand #{id} · {e}"));
            }
        }
        let mut gefuehrt: Vec<u32> = Vec::new();
        for k in wand::koepfe(&self.doc, &book).iter().filter(|k| k.dach == dach) {
            if k.innen { gut.push(k.wand) } else { gefuehrt.push(k.wand) }
        }
        gut.sort_unstable();
        if gefuehrt.is_empty() && gut.is_empty() {
            return Err(if aussen.is_empty() {
                "Unter diesem Dach steht keine Wand, die noch anzuschließen ist.".into()
            } else {
                "Das Dach liegt nirgends über der Wandkrone. Zuerst die Traufhöhe prüfen.".to_string()
            });
        }
        let liste = |v: &[u32]| v.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(", ");
        let mut s = Vec::new();
        if !gefuehrt.is_empty() {
            let art = if gefuehrt.len() == 1 { "Außenwand" } else { "Außenwände" };
            s.push(format!("{} {art} bis zur Dachunterseite geführt: {}", gefuehrt.len(), liste(&gefuehrt)));
        }
        if !gut.is_empty() {
            let art = if gut.len() == 1 { "Innenwand" } else { "Innenwände" };
            s.push(format!("{} {art} bis zur Dachunterseite geführt: {}", gut.len(), liste(&gut)));
        }
        if !nein.is_empty() {
            s.push(format!("Nicht angeschlossen:\n{}", nein.join("\n")));
        }
        Ok(Dachwechsel { book, bericht: s.join("\n"), epoch: self.revision.epoch() })
    }
    /// Traufhöhe, bei der das Dach in der Außenwandflucht genau aufliegt: auf
    /// der Dachplatte, ohne Haus auf der Wandkrone.
    pub(crate) fn dach_auflage(&self, ix: usize, typ: &Dachtyp, neigung: f64) -> f64 {
        let doc = self.book.house.as_ref().map_or(&self.doc, |h| h.doc(&self.doc, ix));
        let z = wand::auflager(doc, &self.book, ix) + Dach::aufbauhoehe(typ, neigung);
        (z * 1000.).round() / 1000.
    }
    /// Abstand der Dachunterseite vom Auflager in der Außenwandflucht.
    /// Negativ, wenn das Dach in Platte oder Wand schneidet.
    pub(crate) fn dach_luft(&self, d: &Dach) -> Option<f64> {
        let ix = wand::ebene_von(&self.book, d)?;
        Some(d.traufe - self.dach_auflage(ix, d.dachtyp(), d.traufneigung()))
    }
    /// Setzt die Traufe so, dass das Dach genau aufliegt.
    pub(crate) fn dach_auflegen(&mut self, dach: &str) -> R<String> {
        let d = daecher(&self.book).iter().find(|d| d.id == dach).ok_or("Das Dach fehlt.")?;
        let ix = wand::ebene_von(&self.book, d).ok_or("Der Geschossbezug des Dachs fehlt.")?;
        let hoehe = self.dach_auflage(ix, d.dachtyp(), d.traufneigung());
        self.dach_setzen(Aenderung::Traufe { dach: dach.into(), hoehe })
    }
    /// Attika in der Dicke der Außenwände. `None` nimmt sie weg.
    pub(crate) fn dach_attika(&mut self, dach: &str, hoehe: Option<f64>) -> R<String> {
        let d = daecher(&self.book).iter().find(|d| d.id == dach).ok_or("Das Dach fehlt.")?;
        let attika = match hoehe {
            None => None,
            Some(hoehe) => {
                let ix = wand::ebene_von(&self.book, d).ok_or("Der Geschossbezug des Dachs fehlt.")?;
                let doc = self.book.house.as_ref().map_or(&self.doc, |h| h.doc(&self.doc, ix));
                let breite = wand::aussenwaende(doc, &self.book, d).iter().map(|(w, _)| w.thick).reduce(f64::min);
                Some(Attika {
                    hoehe,
                    breite: breite.ok_or("Unter diesem Dach steht keine Außenwand für eine Attika.")?,
                    abdeckung: d.attika.and_then(|a| a.abdeckung),
                })
            }
        };
        self.dach_setzen(Aenderung::Attika { dach: dach.into(), attika })
    }
}
