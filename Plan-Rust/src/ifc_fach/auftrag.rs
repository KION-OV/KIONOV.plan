//! IFC-10 · Gemeinsame Fachoperation. Der Dialog und der KI-Agent senden
//! denselben Auftrag. Er wird vollständig vorbereitet und geht als ein
//! Schritt in den Verlauf.
use super::einsetzen::{ebene, Ergebnis, Werk};
use super::*;
use crate::app::Plan;
use crate::netze::fremd::Dienst;
use crate::stuetze::Querschnitt;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stoffwahl {
    /// Name des Baustoffs in der Datei.
    pub name: String,
    /// Schlüssel eines Tragbaustoffs in PLAN.
    pub schluessel: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Anlagenwahl {
    /// Name der Anlage in der Datei.
    pub name: String,
    /// Leitungsart, etwa `supply` oder `water`.
    pub art: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profilwahl {
    /// Name des Profils in der Datei.
    pub name: String,
    pub querschnitt: Querschnitt,
}
/// Entscheidungen zu Angaben, die PLAN nicht selbst deutet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Zuordnung {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stoffe: Vec<Stoffwahl>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub anlagen: Vec<Anlagenwahl>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub profile: Vec<Profilwahl>,
}
impl Zuordnung {
    pub fn is_empty(&self) -> bool {
        self.stoffe.is_empty() && self.anlagen.is_empty() && self.profile.is_empty()
    }
    pub fn stoff(&self, name: &str) -> Option<String> {
        self.stoffe.iter().find(|s| s.name == name).map(|s| s.schluessel.clone())
    }
    pub fn anlage(&self, name: &str) -> Option<Dienst> {
        self.anlagen.iter().find(|a| a.name == name).and_then(|a| Dienst::aus_schluessel(&a.art))
    }
    pub fn querschnitt(&self, name: &str) -> Option<Querschnitt> {
        self.profile.iter().find(|p| !name.is_empty() && p.name == name).map(|p| p.querschnitt.clone())
    }
    fn pruefe(&self) -> R<()> {
        for s in &self.stoffe {
            if !crate::stuetze::tragstoffe().iter().any(|v| v.schluessel == s.schluessel) {
                return Err(format!("Den Baustoff „{}“ gibt es in PLAN nicht.", s.schluessel));
            }
        }
        for a in &self.anlagen {
            if Dienst::aus_schluessel(&a.art).is_none() {
                return Err(format!("Die Leitungsart „{}“ gibt es nicht.", a.art));
            }
        }
        self.profile.iter().try_for_each(|p| p.querschnitt.pruefe().map_err(|e| format!("Profil „{}“: {e}", p.name)))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "vorgang", deny_unknown_fields)]
pub(crate) enum Auftrag {
    /// Bauteile der geöffneten Datei übernehmen.
    Uebernehmen {
        bauteile: Vec<String>,
        #[serde(default, skip_serializing_if = "Zuordnung::is_empty")]
        zuordnung: Zuordnung,
    },
    /// Offene Bauteile mit einer Zuordnung zu eigenen Bauteilen machen.
    Zuordnen { bauteile: Vec<String>, zuordnung: Zuordnung },
    /// Offene Bauteile aus dem Projekt nehmen.
    Entfernen { bauteile: Vec<String> },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeile {
    pub guid: String,
    pub titel: String,
    pub ergebnis: Option<Ergebnis>,
}
impl Zeile {
    /// Was aus dem Bauteil wird, in einem Satz.
    pub fn text(&self, b: &Book) -> String {
        match &self.ergebnis {
            None => "wird entfernt".into(),
            Some(Ergebnis::Bauteil(k)) => match schluessel(k) {
                Some(("item", nr)) => format!("wird Wand {nr}"),
                Some(("column", nr)) => b.tragwerk.stuetzen.get(&nr).map_or_else(String::new, |s| format!("wird Stütze {}", s.kennung())),
                Some(("beam", nr)) => b.tragwerk.traeger.get(&nr).map_or_else(String::new, |s| format!("wird Träger {}", s.kennung())),
                Some((_, nr)) => format!("kommt in Strang {}", b.network.fremd_strang(nr).unwrap_or_default()),
                None => String::new(),
            },
            Some(Ergebnis::Offen(g)) => format!("bleibt offen. {}", g.join(" ")),
            Some(Ergebnis::Referenz(g)) => format!("nicht übernommen. {g}"),
        }
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Folge {
    pub doc: Doc,
    pub book: Book,
    pub zeilen: Vec<Zeile>,
    pub text: String,
}
impl Folge {
    /// Übersicht der Bauteile dieses Auftrags, samt ihrer Fenster und Türen.
    pub fn uebersicht(&self) -> Vec<uebersicht::Teil> {
        let mut out = Vec::new();
        for z in &self.zeilen {
            match &z.ergebnis {
                Some(Ergebnis::Bauteil(k)) => {
                    out.extend(uebersicht::teil(&self.doc, &self.book, k));
                    let Some(("item", nr)) = schluessel(k) else { continue };
                    let innen = plaene(&self.doc, &self.book).into_iter().flat_map(|p| &p.items).filter(|i| i.host == nr && i.kind.is_opening());
                    for i in innen {
                        out.extend(uebersicht::teil(&self.doc, &self.book, &format!("cut/{}", i.id)));
                        out.extend(uebersicht::teil(&self.doc, &self.book, &format!("item/{}", i.id)));
                    }
                }
                Some(Ergebnis::Offen(_)) => out.extend(self.book.fachbauteile.offen.get(&z.guid).map(uebersicht::offenes)),
                _ => {}
            }
        }
        out
    }
    /// Bauteile, offene Bauteile und nicht übernommene.
    pub fn zahlen(&self) -> [usize; 3] {
        self.zeilen.iter().fold([0; 3], |mut n, z| {
            match z.ergebnis {
                Some(Ergebnis::Bauteil(_)) => n[0] += 1,
                Some(Ergebnis::Offen(_)) => n[1] += 1,
                Some(Ergebnis::Referenz(_)) => n[2] += 1,
                None => {}
            }
            n
        })
    }
}

/// Alle GlobalIds, die unser Export für dieses Projekt vergibt.
fn vergeben(d: &Doc, b: &Book) -> HashSet<String> {
    let mut out: HashSet<String> = b.fachbauteile.kennungen().cloned().collect();
    for i in plaene(d, b).into_iter().flat_map(|p| &p.items) {
        let kind = match i.kind {
            Kind::Wall => "WALL",
            Kind::Window => "WINDOW",
            Kind::Door => "DOOR",
            _ => continue,
        };
        out.insert(kennung(b, kind, &format!("item/{}", i.id)));
        if i.kind.is_opening() {
            out.insert(kennung(b, "OPENINGELEMENT", &format!("cut/{}", i.id)));
        }
    }
    out.extend(b.tragwerk.stuetzen.keys().map(|i| kennung(b, "COLUMN", &format!("column/{i}"))));
    out.extend(b.tragwerk.traeger.keys().map(|i| kennung(b, "BEAM", &format!("beam/{i}"))));
    out.extend(b.network.products(d, b).unwrap_or_default().iter().map(|p| kennung(b, p.kind, &p.key)));
    out
}
/// Reihenfolge: Träger finden ihre Stützen, Geräte die Leitungsenden.
fn rang(klasse: &str) -> u8 {
    match klasse {
        k if leser::ist_wand(k) => 0,
        k if k.starts_with("IFCCOLUMN") => 1,
        k if k.starts_with("IFCBEAM") => 2,
        k if k.ends_with("SEGMENT") => 3,
        _ => 4,
    }
}

impl Auftrag {
    pub fn bauteile(&self) -> &[String] {
        match self {
            Self::Uebernehmen { bauteile, .. } | Self::Zuordnen { bauteile, .. } | Self::Entfernen { bauteile } => bauteile,
        }
    }
    pub fn zuordnung(&self) -> Option<&Zuordnung> {
        match self {
            Self::Uebernehmen { zuordnung, .. } | Self::Zuordnen { zuordnung, .. } => Some(zuordnung),
            Self::Entfernen { .. } => None,
        }
    }
    /// Reine Fachoperation ohne Seiteneffekt.
    pub fn anwenden(&self, d: &Doc, b: &Book, quelle: Option<(&Quelle, &Ausrichtung)>) -> R<Folge> {
        let wahl: BTreeSet<&String> = self.bauteile().iter().collect();
        if wahl.is_empty() {
            return Err("Mindestens ein Bauteil auswählen.".into());
        }
        if wahl.len() > HOECHSTENS {
            return Err(format!("Höchstens {HOECHSTENS} Bauteile auf einmal übernehmen."));
        }
        let leer = Zuordnung::default();
        let zuordnung = self.zuordnung().unwrap_or(&leer);
        zuordnung.pruefe()?;
        let mut w = Werk { doc: d.clone(), book: b.clone(), zuordnung, belegt: vergeben(d, b) };
        let mut zeilen = Vec::new();
        match self {
            Self::Uebernehmen { .. } => {
                let (q, a) = quelle.ok_or("Zuerst die IFC-Datei unter Referenzmodelle öffnen.")?;
                let mut teile = Vec::new();
                for guid in wahl {
                    q.kandidat(guid).ok_or_else(|| format!("Bauteil {guid} gibt es in der geöffneten Datei nicht."))?;
                    teile.push((guid, q.rohteil(guid, a)));
                }
                teile.sort_by_key(|(guid, t)| (t.as_ref().map_or(9, |t| rang(&t.klasse)), (*guid).clone()));
                for (guid, t) in teile {
                    zeilen.push(w.uebernehmen(q, guid, t));
                }
            }
            Self::Zuordnen { .. } => {
                let mut teile = Vec::new();
                for guid in wahl {
                    let o = w.book.fachbauteile.offen.get(guid).ok_or_else(|| format!("{guid} ist kein offenes Bauteil."))?;
                    teile.push(o.clone());
                }
                teile.sort_by_key(|o| (rang(&o.teil.klasse), o.teil.guid.clone()));
                for o in teile {
                    zeilen.push(w.zuordnen(o));
                }
            }
            Self::Entfernen { .. } => {
                for guid in wahl {
                    let o = w.book.fachbauteile.offen.remove(guid).ok_or_else(|| format!("{guid} ist kein offenes Bauteil."))?;
                    zeilen.push(Zeile { guid: guid.clone(), titel: o.teil.titel(), ergebnis: None });
                }
            }
        }
        let Werk { doc, mut book, .. } = w;
        let hilf = book.fachbauteile.hilfspunkte.clone();
        book.network.fremd_hilfspunkte_ordnen(&hilf);
        let mut f = Folge { doc, book, zeilen, text: String::new() };
        f.text = self.text(&f);
        if f.doc == *d && f.book == *b {
            // Ohne Änderung sagt der erste Grund, woran es liegt.
            let grund = f.zeilen.iter().find_map(|z| match &z.ergebnis {
                Some(Ergebnis::Referenz(g)) => Some(format!("{}: {g}", z.titel)),
                Some(Ergebnis::Offen(g)) => Some(format!("{}: {}", z.titel, g.join(" "))),
                _ => None,
            });
            return Err(grund.unwrap_or_else(|| "Es gibt nichts zu ändern.".into()));
        }
        f.book.fachbauteile.pruefe()?;
        Ok(f)
    }
    fn text(&self, f: &Folge) -> String {
        let [n, offen, rest] = f.zahlen();
        let je = |n: usize, eins: &str, viele: &str| if n == 1 { format!("1 {eins}") } else { format!("{n} {viele}") };
        if matches!(self, Self::Entfernen { .. }) {
            return format!("{} entfernt", je(f.zeilen.len(), "offenes Bauteil", "offene Bauteile"));
        }
        let mut t = format!("{} aus IFC übernommen", je(n, "Bauteil", "Bauteile"));
        if offen > 0 {
            t.push_str(&format!(", {offen} offen"));
        }
        if rest > 0 {
            t.push_str(&format!(", {rest} nicht übernommen"));
        }
        t
    }

    /// Führt den Auftrag als einen Schritt aus.
    pub fn ausfuehren(&self, p: &mut Plan) -> R<String> {
        let quelle = p.fachquelle();
        let f = self.anwenden(&p.doc, &p.book, quelle.as_ref().map(|(q, a)| (q.as_ref(), a)))?;
        p.try_commit_all(f.doc, f.book, false)?;
        Ok(f.text)
    }
}

impl Werk<'_> {
    fn uebernehmen(&mut self, q: &Quelle, guid: &str, t: R<Rohteil>) -> Zeile {
        let titel = |k: &str, n: &str| Rohteil { klasse: k.into(), name: Some(n.into()), ..Default::default() }.titel();
        let kandidat = q.kandidat(guid).map_or(String::new(), |k| titel(&k.klasse, &k.name));
        let zeile = |ergebnis| Zeile { guid: guid.into(), titel: kandidat.clone(), ergebnis: Some(ergebnis) };
        let t = match t {
            Ok(t) => t,
            Err(e) => return zeile(Ergebnis::Referenz(e)),
        };
        if self.belegt.contains(guid) || self.book.references.kennt(guid) {
            return zeile(Ergebnis::Referenz("Das Bauteil ist bereits im Projekt.".into()));
        }
        // Zwei Bauteile dürfen sich auch über ihre Öffnungen keine Kennung teilen.
        let innen: Vec<&str> = t
            .oeffnungen
            .iter()
            .flat_map(|o| std::iter::once(&o.teil).chain(&o.fuellungen))
            .map(|x| x.guid.as_str())
            .collect();
        let mut alle = HashSet::from([guid]);
        if innen.iter().any(|g| self.belegt.contains(*g) || !alle.insert(*g)) {
            return zeile(Ergebnis::Referenz("Eine Öffnung dieses Bauteils ist bereits im Projekt.".into()));
        }
        let ix = match ebene(&self.book, t.geschoss_z) {
            Ok(ix) => ix,
            Err(e) => return zeile(Ergebnis::Referenz(e)),
        };
        let ergebnis = self.einsetzen(&t, ix, &q.sha);
        if let Ergebnis::Offen(gruende) = &ergebnis {
            if t.koerper.is_none() {
                let grund = format!("{} Der Originalkörper lässt sich nicht weitergeben.", gruende.join(" "));
                return zeile(Ergebnis::Referenz(grund));
            }
            let ebene = self.book.identity.key(&format!("storey/{ix}"));
            self.belegt.insert(t.guid.clone());
            let o = Offen { teil: t, ebene, gruende: gruende.clone(), quelle: q.sha.clone() };
            self.book.fachbauteile.offen.insert(guid.into(), o);
        }
        zeile(ergebnis)
    }
    fn zuordnen(&mut self, o: Offen) -> Zeile {
        let (guid, titel) = (o.teil.guid.clone(), o.teil.titel());
        let ix = geschoss(&self.book, &o.ebene);
        // Die Lage kam mit der Geschosshöhe von damals. Heute muss sie noch passen.
        let ergebnis = match ix {
            Some(ix) if ebene(&self.book, o.teil.geschoss_z) == Ok(ix) => self.einsetzen(&o.teil, ix, &o.quelle),
            Some(_) => Ergebnis::Offen(vec!["Die Geschosshöhe hat sich seit dem Einlesen geändert. Das Bauteil neu übernehmen.".into()]),
            None => Ergebnis::Offen(vec!["Das Geschoss dieses Bauteils gibt es nicht mehr.".into()]),
        };
        match &ergebnis {
            Ergebnis::Bauteil(_) => {
                self.book.fachbauteile.offen.remove(&guid);
            }
            Ergebnis::Offen(g) => {
                self.book.fachbauteile.offen.insert(guid.clone(), Offen { gruende: g.clone(), ..o });
            }
            Ergebnis::Referenz(_) => {}
        }
        Zeile { guid, titel, ergebnis: Some(ergebnis) }
    }
}
/// Heutige Nummer eines Geschosses nach seinem dauerhaften Schlüssel.
pub(crate) fn geschoss(b: &Book, schluessel: &str) -> Option<usize> {
    (0..b.house.as_ref().map_or(1, |h| h.levels.len())).find(|i| b.identity.key(&format!("storey/{i}")) == schluessel)
}
