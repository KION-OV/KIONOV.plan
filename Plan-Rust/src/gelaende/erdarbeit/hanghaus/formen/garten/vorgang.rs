//! LAND-09 · Gemeinsame Fachoperation für die Hand und den KI-Agenten.
use super::*;
use netz::meter;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(in super::super) enum Gartenvorgang {
    /// Legt eine Fläche an oder ersetzt die gleichnamige.
    FlaecheSetzen { flaeche: Flaeche },
    /// Aufbau und Versiegelung für eine Strecke oder einen Stellplatz.
    BelagSetzen { belag: Wegbelag },
    LinieSetzen { linie: Linie },
    BaumSetzen { baum: Baum },
    /// Übernimmt einen Baum der Umgebung als Bestand, gezählt ab 1.
    BaumUebernehmen {
        ebene: String,
        nummer: usize,
        name: String,
        art: String,
    },
    DingSetzen { ding: Ding },
    /// Verschiebt Fläche, Linie, geplanten Baum oder Ausstattung.
    Verschieben { name: String, dx: f64, dy: f64 },
    Umbenennen { name: String, neu: String },
    ZustandSetzen { name: String, zustand: Zustand },
    Entfernen { name: String },
}
/// Teil mit eigener Kennung unterhalb eines Bauteils.
trait Nummer {
    fn id(&mut self) -> &mut u32;
    fn nummer(&self) -> u32;
    fn gleich(&self, b: &Self) -> bool;
}
impl Nummer for Schicht {
    fn id(&mut self) -> &mut u32 {
        &mut self.id
    }
    fn nummer(&self) -> u32 {
        self.id
    }
    fn gleich(&self, b: &Self) -> bool {
        self.baustoff == b.baustoff
    }
}
impl Nummer for Pflanze {
    fn id(&mut self) -> &mut u32 {
        &mut self.id
    }
    fn nummer(&self) -> u32 {
        self.id
    }
    fn gleich(&self, b: &Self) -> bool {
        self.art == b.art && self.groesse == b.groesse
    }
}
impl Nummer for Tor {
    fn id(&mut self) -> &mut u32 {
        &mut self.id
    }
    fn nummer(&self) -> u32 {
        self.id
    }
    fn gleich(&self, b: &Self) -> bool {
        self.baustoff == b.baustoff && self.breite == b.breite
    }
}
/// Bestehende Kennungen bleiben erhalten: zuerst über die Kennung selbst,
/// dann über Baustoff oder Art. Der Rest wird danach neu nummeriert.
fn kennungen<T: Nummer>(neu: &mut [T], alt: &[T]) {
    let mut frei = alt.iter().collect::<Vec<&T>>();
    for n in neu.iter_mut() {
        match frei.iter().position(|a| a.nummer() == n.nummer()) {
            Some(k) => {
                frei.remove(k);
            }
            None => *n.id() = 0,
        }
    }
    for n in neu.iter_mut().filter(|n| n.nummer() == 0) {
        if let Some(k) = frei.iter().position(|a| a.gleich(n)) {
            *n.id() = frei.remove(k).nummer();
        }
    }
}
fn wie(alt: Option<usize>) -> &'static str {
    match alt {
        Some(_) => "geändert",
        None => "angelegt",
    }
}
impl Garten {
    /// Zugriff auf den Zustand eines Teils über seinen Namen.
    fn zustand(&mut self, n: &str) -> Option<&mut Zustand> {
        let a = self.flaechen.iter_mut().map(|t| (&t.name, &mut t.zustand));
        let b = self.belaege.iter_mut().map(|t| (&t.weg, &mut t.zustand));
        let c = self.linien.iter_mut().map(|t| (&t.name, &mut t.zustand));
        let d = self.baeume.iter_mut().map(|t| (&t.name, &mut t.zustand));
        let e = self.dinge.iter_mut().map(|t| (&t.name, &mut t.zustand));
        a.chain(b)
            .chain(c)
            .chain(d)
            .chain(e)
            .find(|(name, _)| name.as_str() == n)
            .map(|(_, z)| z)
    }
    /// Name eines Teils. Ein Aufbau heißt immer wie seine Strecke.
    fn name(&mut self, n: &str) -> Option<&mut String> {
        let a = self.flaechen.iter_mut().map(|t| &mut t.name);
        let b = self.linien.iter_mut().map(|t| &mut t.name);
        let c = self.baeume.iter_mut().map(|t| &mut t.name);
        let d = self.dinge.iter_mut().map(|t| &mut t.name);
        a.chain(b).chain(c).chain(d).find(|t| t.as_str() == n)
    }
    /// `da` kennt die Wege samt Vorschau.
    fn vorgang(&mut self, da: &Site, e: &Gartenvorgang) -> R<String> {
        let fehlt = |n: &str| format!("„{n}“ gibt es im Garten nicht.");
        Ok(match e {
            Gartenvorgang::FlaecheSetzen { flaeche } => {
                let mut f = flaeche.clone();
                f.name = f.name.trim().into();
                let text = format!("{} „{}“", f.art.titel(), f.name);
                let alt = self.flaechen.iter().position(|a| a.name == f.name);
                if let Some(i) = alt {
                    let a = &mut self.flaechen[i];
                    f.id = a.id;
                    kennungen(&mut f.schichten, &a.schichten);
                    kennungen(&mut f.pflanzen, &a.pflanzen);
                    *a = f;
                } else {
                    f.id = 0;
                    kennungen(&mut f.schichten, &[]);
                    kennungen(&mut f.pflanzen, &[]);
                    self.flaechen.push(f);
                }
                format!("{text} {}", wie(alt))
            }
            Gartenvorgang::BelagSetzen { belag } => {
                let mut f = belag.clone();
                f.weg = f.weg.trim().into();
                let forms = da.forms();
                let gibt_es = forms.verkehr.as_deref().is_some_and(|v| {
                    v.strecken.iter().any(|s| s.name == f.weg)
                        || v.stellplaetze.iter().any(|s| s.name == f.weg)
                });
                if !gibt_es {
                    return Err(format!(
                        "Die Strecke oder den Stellplatz „{}“ gibt es nicht. Zuerst unter „Wege & Zufahrt“ anlegen.",
                        f.weg
                    ));
                }
                let text = format!("Aufbau von „{}“", f.weg);
                let alt = self.belaege.iter().position(|a| a.weg == f.weg);
                if let Some(i) = alt {
                    let a = &mut self.belaege[i];
                    f.id = a.id;
                    kennungen(&mut f.schichten, &a.schichten);
                    *a = f;
                } else {
                    f.id = 0;
                    kennungen(&mut f.schichten, &[]);
                    self.belaege.push(f);
                }
                format!("{text} {}", wie(alt))
            }
            Gartenvorgang::LinieSetzen { linie } => {
                let mut f = linie.clone();
                f.name = f.name.trim().into();
                let text = format!("{} „{}“", f.art.titel(), f.name);
                let alt = self.linien.iter().position(|a| a.name == f.name);
                if let Some(i) = alt {
                    let a = &mut self.linien[i];
                    f.id = a.id;
                    kennungen(&mut f.tore, &a.tore);
                    *a = f;
                } else {
                    f.id = 0;
                    kennungen(&mut f.tore, &[]);
                    self.linien.push(f);
                }
                format!("{text} {}", wie(alt))
            }
            Gartenvorgang::BaumSetzen { baum } => {
                let mut f = baum.clone();
                f.name = f.name.trim().into();
                let text = format!("Baum „{}“", f.name);
                let alt = self.baeume.iter().position(|a| a.name == f.name);
                if let Some(i) = alt {
                    let a = &mut self.baeume[i];
                    f.id = a.id;
                    // Die Herkunft setzt nur die Übernahme.
                    f.umgebung = a.umgebung.clone();
                    *a = f;
                } else {
                    f.id = 0;
                    f.umgebung = None;
                    self.baeume.push(f);
                }
                format!("{text} {}", wie(alt))
            }
            Gartenvorgang::BaumUebernehmen {
                ebene,
                nummer,
                name,
                art,
            } => {
                let alle = umgebung::baeume(da);
                let b = alle
                    .iter()
                    .find(|b| b.ebene == ebene.trim() && b.nummer == *nummer)
                    .ok_or_else(|| {
                        format!("Baum {nummer} gibt es in der Ebene „{ebene}“ nicht.")
                    })?;
                if self.baeume.iter().any(|a| b.ist(a)) {
                    return Err(format!(
                        "Baum {nummer} aus „{ebene}“ ist schon übernommen."
                    ));
                }
                self.baeume.push(Baum {
                    id: 0,
                    name: name.trim().into(),
                    art: art.trim().into(),
                    groesse: String::new(),
                    zustand: Zustand::Bestand,
                    ort: b.ort,
                    hoehe: b.hoehe,
                    krone: None,
                    wurzel: None,
                    schutz: None,
                    umgebung: Some(Herkunft {
                        ebene: b.ebene.clone(),
                        objekt: b.objekt.clone(),
                    }),
                });
                format!("Baum „{}“ aus „{}“ übernommen", name.trim(), ebene.trim())
            }
            Gartenvorgang::DingSetzen { ding } => {
                let mut f = ding.clone();
                f.name = f.name.trim().into();
                let text = format!("{} „{}“", f.art.titel(), f.name);
                let alt = self.dinge.iter().position(|a| a.name == f.name);
                if let Some(i) = alt {
                    f.id = self.dinge[i].id;
                    self.dinge[i] = f;
                } else {
                    f.id = 0;
                    self.dinge.push(f);
                }
                format!("{text} {}", wie(alt))
            }
            Gartenvorgang::Verschieben { name, dx, dy } => {
                let n = name.trim();
                let um = Pt::new(*dx, *dy);
                if !ort_ok(um) || um == Pt::default() {
                    return Err("Den Weg in X oder Y in Metern angeben.".into());
                }
                if self.belaege.iter().any(|b| b.weg == n) {
                    return Err(format!(
                        "„{n}“ ist eine Verkehrsfläche. Die Lage unter „Wege & Zufahrt“ ändern."
                    ));
                }
                let fest = |b: &Baum| b.name == n && b.zustand != Zustand::Planung;
                if self.baeume.iter().any(fest) {
                    return Err(format!(
                        "„{n}“ steht schon. Eine falsche Lage beim Baum selbst berichtigen."
                    ));
                }
                let mut orte: Vec<&mut Pt> = vec![];
                for t in self.flaechen.iter_mut().filter(|t| t.name == n) {
                    orte.extend(t.ring.iter_mut());
                }
                for t in self.linien.iter_mut().filter(|t| t.name == n) {
                    orte.extend(t.punkte.iter_mut());
                }
                for t in self.baeume.iter_mut().filter(|t| t.name == n) {
                    orte.push(&mut t.ort);
                }
                for t in self.dinge.iter_mut().filter(|t| t.name == n) {
                    orte.push(&mut t.ort);
                }
                if orte.is_empty() {
                    return Err(fehlt(name));
                }
                for p in orte {
                    *p = *p + um;
                }
                format!(
                    "„{n}“ um X {} und Y {} m verschoben",
                    meter(*dx),
                    meter(*dy)
                )
            }
            Gartenvorgang::Umbenennen { name, neu } => {
                let n = name.trim();
                *self.name(n).ok_or_else(|| fehlt(name))? = neu.trim().into();
                format!("„{n}“ heißt jetzt „{}“", neu.trim())
            }
            Gartenvorgang::ZustandSetzen { name, zustand } => {
                let n = name.trim();
                *self.zustand(n).ok_or_else(|| fehlt(name))? = *zustand;
                format!("„{n}“ · {}", zustand.titel())
            }
            Gartenvorgang::Entfernen { name } => {
                let vorher = self.namen().count();
                let n = name.trim();
                self.flaechen.retain(|t| t.name != n);
                self.belaege.retain(|t| t.weg != n);
                self.linien.retain(|t| t.name != n);
                self.baeume.retain(|t| t.name != n);
                self.dinge.retain(|t| t.name != n);
                if self.namen().count() == vorher {
                    return Err(fehlt(name));
                }
                format!("„{n}“ entfernt")
            }
        })
    }
}
impl Study {
    /// Führt Vorgänge aus. Schlägt einer fehl, gilt keiner. Gemeinsamer Weg
    /// von Hand und Agent. Die Höhen des Geländes ändern sich nicht.
    pub(in super::super) fn garten_aendern(
        &self,
        base: &Site,
        forms: &Forms,
        alle: &[Gartenvorgang],
    ) -> R<(Forms, Self, Vec<String>)> {
        if alle.is_empty() {
            return Err("Mindestens einen Vorgang angeben.".into());
        }
        let mut f = forms.clone();
        let mut g = f.garten.take().unwrap_or_default();
        let mut texte = vec![];
        for (i, e) in alle.iter().enumerate() {
            let text = g.vorgang(&self.site, e).map_err(|m| {
                if alle.len() > 1 {
                    format!("Schritt {} · {m}", i + 1)
                } else {
                    m
                }
            })?;
            g.nummerieren();
            texte.push(text);
        }
        g.pruefen()?;
        f.garten = Some(g);
        let neu = Self::prepare(base, &f)?;
        Ok((f, neu, texte))
    }
}
