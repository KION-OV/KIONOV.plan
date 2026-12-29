//! Angaben eines Installationsblatts aus den vorhandenen Modulen. Nichts wird
//! gespeichert. Was das Modell nicht kennt, steht in [`Blattdaten::offen`].
//!
//! | Angabe | Quelle |
//! |---|---|
//! | Lage, Höhe, Verlauf, Außenmaß | Leitungsnetz |
//! | Leuchten und Auslässe ohne Netzpunkt | Grundriss und Technikplanung |
//! | Stromkreis, Verteiler, Leitungstyp | Elektroverteilung |
//! | Nennweite, Kennzeichen, Medium, Dämmdicke | Strangschema |
//! | Innendurchmesser für die Sohle | Schmutzwasser |
//! | runder Kanal | Kanäle und Formteile |
//! | Rohrkreise, Verteiler, Bodenaufbau | Fußbodenheizung |
use super::super::mass::{klartext, mm};
use super::super::{hoehe, Stil};
use crate::detail::Book;
use crate::fussbodenheizung::{verlegung, Verlegung};
use crate::kern::{Doc, Item, Kind, Pt};
use crate::lueftung::kanaele::Querschnitt;
use crate::netze::installation::{netzbild, Medium, Netzbild, Punkt, Rolle, Strecke};
use crate::planbuch::blattarten::zahl;
use crate::strangschema::Schema;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gewerk {
    Elektro,
    Sanitaer,
    Heizung,
    Lueftung,
}
impl Gewerk {
    pub fn fuehrt(self, m: Medium) -> bool {
        use Medium::*;
        match self {
            Self::Elektro => m == Strom,
            Self::Sanitaer => matches!(m, Wasser | Abwasser),
            Self::Heizung => matches!(m, HeizungVor | HeizungRueck | KaelteVor | KaelteRueck),
            Self::Lueftung => matches!(m, Zuluft | Abluft | Ueberstroemung),
        }
    }
}

/// Punkt auf dem Blatt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Element {
    /// Dauerhafter Schlüssel für die Lage der Beschriftung.
    pub schluessel: String,
    pub netz: Option<u32>,
    pub medium: Medium,
    pub rolle: Rolle,
    pub name: String,
    pub ort: Pt,
    /// Über Oberkante Fertigfußboden. `None` heißt nicht angegeben.
    pub hoehe: Option<f64>,
    pub kreis: Option<u16>,
    /// Führt eine Leitung ins Geschoss darunter oder darüber?
    pub nach_unten: bool,
    pub nach_oben: bool,
    /// Gilt die Lage? Ein verlorener Bezug wird gemeldet und nicht eingemessen.
    pub gueltig: bool,
    /// Beschriftung neben dem Zeichen.
    pub zeilen: Vec<String>,
}
/// Leitung auf dem Blatt, in Fließrichtung.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Leitung {
    pub id: u32,
    pub medium: Medium,
    /// Warmes Trinkwasser.
    pub warm: bool,
    pub von: Pt,
    pub nach: Pt,
    /// Breite eines Kanals im Grundriss in m, sonst `None`.
    pub breite: Option<f64>,
    pub zeilen: Vec<String>,
    /// Gefälle in Prozent, nur bei Abwasser und flacher als 1:1.
    pub gefaelle: Option<f64>,
}
/// Zeile der Stückliste.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Posten {
    pub name: String,
    pub stueck: usize,
    /// Summe der wahren Längen in m.
    pub laenge: Option<f64>,
}
/// Zeile der Stromkreisliste.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kreiszeile {
    pub kreis: String,
    pub name: String,
    pub verteiler: String,
    pub leitung: String,
    pub stueck: usize,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Blattdaten {
    pub elemente: Vec<Element>,
    pub leitungen: Vec<Leitung>,
    /// Schalter und Leuchte als Stellen in `elemente`.
    pub schaltungen: Vec<(usize, usize)>,
    pub posten: Vec<Posten>,
    pub kreise: Vec<Kreiszeile>,
    /// Fußbodenheizung in diesem Geschoss, nur auf dem Heizungsblatt.
    pub boden: Verlegung,
    pub offen: Vec<String>,
}

pub(crate) fn kreisname(nr: u16) -> String {
    format!("E-{nr:02}")
}
/// Namen in lesbarer Länge.
pub(super) fn aufzaehlen<'a>(namen: impl IntoIterator<Item = &'a str>) -> String {
    let alle: Vec<&str> = namen.into_iter().collect();
    let kurz = alle[..alle.len().min(6)].join(", ");
    match alle.len().saturating_sub(6) {
        0 => kurz,
        n => format!("{kurz} und {n} weitere"),
    }
}
fn rund(v: f64) -> String {
    let t = format!("{v:.1}");
    t.strip_suffix(".0").unwrap_or(&t).replace('.', ",")
}
/// „h 1,05 m“ über Oberkante Fertigfußboden.
fn hoehentext(h: f64, stil: &Stil) -> String {
    format!("h {}", klartext(mm(h), stil))
}

/// Alles für ein Gewerk in einem Geschoss.
pub(crate) fn lesen(d: &Doc, b: &Book, ix: usize, gewerk: Gewerk, stil: &Stil) -> Blattdaten {
    let plan = b.house.as_ref().map_or(d, |h| h.doc(d, ix));
    let netz = netzbild(d, b);
    let mut l = Leser { b, stil, ix, gewerk, netz: &netz, schema: None, out: Blattdaten::default(), stelle: BTreeMap::new() };
    if gewerk == Gewerk::Sanitaer {
        l.schema = Some(Schema::neu(d, b));
    }
    if gewerk == Gewerk::Heizung {
        l.out.boden = verlegung(d, b);
        l.out.boden.raeume.retain(|r| r.ebene == ix);
        l.out.boden.verteiler.retain(|v| v.ebene == ix);
    }
    l.punkte();
    l.zeichenpunkte(plan);
    match gewerk {
        Gewerk::Elektro => l.elektro(),
        Gewerk::Sanitaer => l.sanitaer(),
        Gewerk::Heizung => l.heizung(),
        Gewerk::Lueftung => l.lueftung(),
    }
    l.stueckliste();
    l.out
}
/// Geschosse, in denen das Gewerk etwas zeichnet.
pub(crate) fn vorhanden(d: &Doc, b: &Book, gewerk: Gewerk) -> BTreeSet<usize> {
    let ebenen = b.house.as_ref().map_or(1, |h| h.levels.len());
    let netz = netzbild(d, b);
    let mut out: BTreeSet<usize> = netz.punkte.values().filter(|p| gewerk.fuehrt(p.medium) && p.ix < ebenen).map(|p| p.ix).collect();
    if gewerk == Gewerk::Heizung {
        let f = &b.fussbodenheizung;
        out.extend(f.raeume.values().map(|r| r.ebene).chain(f.verteiler.values().map(|v| v.ebene)).filter(|ix| *ix < ebenen));
    }
    let Some(art) = zeichenart(gewerk) else { return out };
    for ix in 0..ebenen {
        let plan = b.house.as_ref().map_or(d, |h| h.doc(d, ix));
        if plan.items.iter().any(|i| i.kind == art) {
            out.insert(ix);
        }
    }
    out
}
fn zeichenart(g: Gewerk) -> Option<Kind> {
    match g {
        Gewerk::Elektro => Some(Kind::Light),
        Gewerk::Lueftung => Some(Kind::Air),
        _ => None,
    }
}

struct Leser<'a> {
    b: &'a Book,
    stil: &'a Stil,
    ix: usize,
    gewerk: Gewerk,
    netz: &'a Netzbild,
    /// Nur für Trinkwasser und Abwasser.
    schema: Option<Schema>,
    out: Blattdaten,
    /// Stelle in `elemente` je Netzpunkt.
    stelle: BTreeMap<u32, usize>,
}
impl Leser<'_> {
    fn offen(&mut self, text: String) {
        self.out.offen.push(text);
    }
    /// Meldet eine fehlende Angabe mit den betroffenen Namen, sonst nichts.
    fn fehlt(&mut self, was: &str, namen: &[String]) {
        if !namen.is_empty() {
            let text = format!("{was}: {}.", aufzaehlen(namen.iter().map(String::as_str)));
            self.offen(text);
        }
    }

    fn punkte(&mut self) {
        let mut ungueltig = Vec::new();
        for p in self.netz.punkte.values().filter(|p| p.ix == self.ix && self.gewerk.fuehrt(p.medium)) {
            if let Some(h) = &p.hinweis {
                ungueltig.push(format!("{} ({})", p.name, h.trim_end_matches('.')));
                // Ohne gültiges Geschoss gibt es keine Stelle auf dem Blatt.
                if h.starts_with("Das Geschoss") {
                    continue;
                }
            }
            let (mut unten, mut oben) = (false, false);
            for s in self.netz.strecken.values().filter(|s| s.von == p.id || s.nach == p.id) {
                let ende = if s.von == p.id { s.nach } else { s.von };
                if let Some(q) = self.netz.punkte.get(&ende) {
                    unten |= q.ix < self.ix;
                    oben |= q.ix > self.ix;
                }
            }
            self.stelle.insert(p.id, self.out.elemente.len());
            self.out.elemente.push(Element {
                schluessel: format!("net/{}", p.id),
                netz: Some(p.id),
                medium: p.medium,
                rolle: p.rolle,
                name: p.name.clone(),
                ort: p.ort,
                hoehe: Some(p.hoehe),
                kreis: None,
                nach_unten: unten,
                nach_oben: oben,
                gueltig: p.hinweis.is_none(),
                zeilen: Vec::new(),
            });
        }
        self.fehlt("Lage im Leitungsnetz prüfen", &ungueltig);
    }

    /// Leuchten und Auslässe der Zeichnung, denen kein Netzpunkt folgt.
    fn zeichenpunkte(&mut self, plan: &Doc) {
        let Some(art) = zeichenart(self.gewerk) else { return };
        let gebunden: BTreeMap<u32, u32> = self.netz.punkte.values().filter_map(|p| Some((p.bauteil?, p.id))).collect();
        let mut ohne_hoehe = Vec::new();
        for i in plan.items.iter().filter(|i| i.kind == art) {
            let schluessel = self.b.identity.key(&format!("item/{}", i.id));
            if let Some(&e) = gebunden.get(&i.id).and_then(|id| self.stelle.get(id)) {
                // Der Stromkreis hängt am Bauteil, nicht am Netzpunkt.
                self.out.elemente[e].schluessel = schluessel;
                continue;
            }
            let e = self.zeichenpunkt(i, schluessel);
            ohne_hoehe.push(e.name.clone());
            self.out.elemente.push(e);
        }
        self.fehlt("Höhe fehlt, kein Punkt im Leitungsnetz", &ohne_hoehe);
    }
    fn zeichenpunkt(&self, i: &Item, schluessel: String) -> Element {
        let leuchte = i.kind == Kind::Light;
        let wert = self.b.tech.design_data(i.id);
        let zeilen = match wert {
            Some((nr, w)) if !leuchte => vec![format!("L-{nr:02} · {} m³/h", rund(w)), "h offen".into()],
            _ => vec!["h offen".into()],
        };
        Element {
            schluessel,
            netz: None,
            // Die Zeichnung unterscheidet Zu- und Abluft nicht.
            medium: if leuchte { Medium::Strom } else { Medium::Ueberstroemung },
            rolle: if leuchte { Rolle::Leuchte } else { Rolle::Auslass },
            name: format!("{} {}", if leuchte { "Leuchte" } else { "Luftauslass" }, i.id),
            ort: i.a,
            hoehe: None,
            kreis: None,
            nach_unten: false,
            nach_oben: false,
            gueltig: true,
            zeilen,
        }
    }

    /// Strecken, deren Enden beide auf diesem Blatt liegen.
    fn strecken(&self) -> Vec<(&Strecke, &Punkt, &Punkt)> {
        let netz = self.netz;
        let dabei = |s: &&Strecke| self.gewerk.fuehrt(s.medium) && self.stelle.contains_key(&s.von) && self.stelle.contains_key(&s.nach);
        netz.strecken.values().filter(dabei).filter_map(|s| Some((s, netz.punkte.get(&s.von)?, netz.punkte.get(&s.nach)?))).collect()
    }
    fn achse(&self, a: &Punkt, z: &Punkt) -> String {
        let (x, y) = (mm(a.hoehe), mm(z.hoehe));
        if x == y {
            hoehentext(a.hoehe, self.stil)
        } else {
            format!("h {} bis {}", klartext(x, self.stil), klartext(y, self.stil))
        }
    }
    fn leitung(&self, s: &Strecke, a: &Punkt, z: &Punkt, zeilen: Vec<String>) -> Leitung {
        Leitung { id: s.id, medium: s.medium, warm: false, von: a.ort, nach: z.ort, breite: None, zeilen, gefaelle: None }
    }

    // ---- Elektro ----

    fn elektro(&mut self) {
        let (b, netz, stil) = (self.b, self.netz, self.stil);
        let e = &b.elektro;
        let mut ohne = Vec::new();
        for el in &mut self.out.elemente {
            if matches!(el.rolle, Rolle::Leuchte | Rolle::Steckdose | Rolle::Verbraucher) {
                el.kreis = e.verbraucher.get(&el.schluessel).map(|z| z.kreis).filter(|nr| e.kreise.contains_key(nr));
                if el.kreis.is_none() {
                    ohne.push(el.name.clone());
                }
            }
        }
        self.fehlt("Stromkreis fehlt", &ohne);
        // Ein Schalter gehört zum Stromkreis seiner Leuchten.
        let (mut ungeschaltet, mut leer, mut gemischt) = (BTreeMap::new(), Vec::new(), Vec::new());
        for (i, el) in self.out.elemente.iter().enumerate().filter(|(_, e)| e.rolle == Rolle::Leuchte) {
            ungeschaltet.insert(i, el.name.clone());
        }
        let mut fremd = Vec::new();
        for (schalter, leuchten) in &netz.schaltungen {
            let Some(&s) = self.stelle.get(schalter) else { continue };
            if leuchten.is_empty() {
                leer.push(self.out.elemente[s].name.clone());
            }
            let mut kreise = BTreeSet::new();
            for l in leuchten {
                match self.stelle.get(l) {
                    Some(&l) => {
                        ungeschaltet.remove(&l);
                        kreise.insert(self.out.elemente[l].kreis);
                        self.out.schaltungen.push((s, l));
                    }
                    // Etwa Treppenlicht: Die Leuchte hängt in einem anderen Geschoss.
                    None => {
                        let ziel = netz.punkte.get(l).map_or("?".into(), |p| format!("{} · {}", b.level_name(p.ix), p.name));
                        fremd.push((s, ziel));
                    }
                }
            }
            match kreise.len() {
                1 => self.out.elemente[s].kreis = kreise.into_iter().next().flatten(),
                0 => {}
                _ => gemischt.push(self.out.elemente[s].name.clone()),
            }
        }
        // Wird eine Leuchte aus einem anderen Geschoss geschaltet, ist sie nicht offen.
        for l in netz.schaltungen.values().flatten() {
            if let Some(i) = self.stelle.get(l) {
                ungeschaltet.remove(i);
            }
        }
        let ungeschaltet: Vec<String> = ungeschaltet.into_values().collect();
        self.fehlt("Schalter fehlt im Leitungsnetz für", &ungeschaltet);
        self.fehlt("Schalter ohne Leuchte", &leer);
        self.fehlt("Schalter mit Leuchten aus mehreren Stromkreisen", &gemischt);
        for (i, el) in self.out.elemente.iter_mut().enumerate().filter(|(_, el)| el.netz.is_some()) {
            let h = el.hoehe.map(|h| hoehentext(h, stil));
            el.zeilen = match el.rolle {
                Rolle::Bogen => Vec::new(),
                Rolle::Zentrale => {
                    let name = e.verteiler.values().find(|v| v.netzpunkt == el.netz).map(|v| v.name.clone());
                    vec![name.unwrap_or_else(|| el.name.clone())]
                }
                Rolle::Verbraucher => vec![el.name.clone(), el.kreis.map_or("E-?".into(), kreisname)],
                Rolle::Leuchte | Rolle::Steckdose | Rolle::Schalter => vec![el.kreis.map_or("E-?".into(), kreisname)],
                _ => Vec::new(),
            };
            el.zeilen.extend(h.filter(|_| el.rolle != Rolle::Bogen));
            el.zeilen.extend(fremd.iter().filter(|f| f.0 == i).map(|f| format!("schaltet {}", f.1)));
        }
        for el in self.out.elemente.iter_mut().filter(|el| el.netz.is_none()) {
            el.zeilen.insert(0, el.kreis.map_or("E-?".into(), kreisname));
        }
        self.out.leitungen = self.strecken().into_iter().map(|(s, a, z)| self.leitung(s, a, z, Vec::new())).collect();
        self.kreise();
    }
    fn kreise(&mut self) {
        let e = &self.b.elektro;
        let mut zahl = BTreeMap::<u16, usize>::new();
        for el in self.out.elemente.iter().filter(|el| el.rolle != Rolle::Schalter) {
            if let Some(nr) = el.kreis {
                *zahl.entry(nr).or_default() += 1;
            }
        }
        let mut offen = Vec::new();
        for (nr, stueck) in zahl {
            let Some(k) = e.kreise.get(&nr) else { continue };
            let typ = k.leitung.typ.as_ref().map(|t| t.text.trim().to_string());
            let quer = k.leitung.querschnitt.as_ref().map(|q| format!("{} mm²", rund(q.wert)));
            if typ.is_none() || quer.is_none() {
                offen.push(kreisname(nr));
            }
            let teile: Vec<String> = typ.into_iter().chain(quer).collect();
            self.out.kreise.push(Kreiszeile {
                kreis: kreisname(nr),
                name: k.name.trim().to_string(),
                verteiler: e.verteiler.get(&k.verteiler).map_or("offen".into(), |v| v.name.clone()),
                leitung: if teile.is_empty() { "offen".into() } else { teile.join(" · ") },
                stueck,
            });
        }
        self.fehlt("Leitungstyp oder Querschnitt fehlt für Stromkreis", &offen);
    }

    // ---- Sanitär ----

    fn sanitaer(&mut self) {
        let Some(schema) = self.schema.take() else { return };
        let (b, stil) = (self.b, self.stil);
        let dn = |id: u32| schema.leitungen.get(&id).map_or("DN offen".into(), |l| l.mass.kurz());
        let daemm = |id: u32| b.strangschema.strecken.get(&id).and_then(|s| s.wert("daemmung"));
        // Sohle an beiden Enden einer liegenden Leitung, nur mit belegtem
        // Innendurchmesser.
        let innen = |s: &Strecke| {
            let strang = self.netz.punkte.get(&s.von)?.strang;
            b.abwasser.straenge.get(&strang)?.innen(s.id).map(|a| a.wert)
        };
        let mut sohlen = BTreeMap::<u32, BTreeSet<(i64, String)>>::new();
        let (mut ohne_dn, mut ohne_daemm, mut ohne_innen, mut gegen) = (0, 0, 0, Vec::new());
        let mut leitungen = Vec::new();
        for (s, a, z) in self.strecken() {
            let mass = dn(s.id);
            ohne_dn += usize::from(mass == "DN offen");
            let kanal = s.medium == Medium::Abwasser;
            let mut erste = mass.clone();
            let mut l = self.leitung(s, a, z, Vec::new());
            if kanal {
                let weit = a.ort.dist(z.ort);
                let fall = a.kote - z.kote;
                if fall < 0.0005 {
                    gegen.push(format!("{} bis {}", a.name, z.name));
                }
                if fall.abs() < weit {
                    let g = fall / weit * 100.;
                    l.gefaelle = Some(g);
                    erste.push_str(&format!(" · {} %", zahl(g, 1, stil.zahlen)));
                    match innen(s) {
                        Some(d) => {
                            for p in [a, z] {
                                sohlen.entry(p.id).or_default().insert((mm(p.kote - d * 0.0005), mass.clone()));
                            }
                        }
                        None => ohne_innen += 1,
                    }
                }
            }
            l.warm = schema.leitungen.get(&s.id).and_then(|l| schema.netze.get(l.netz)).is_some_and(|n| n.medium.name() == "Trinkwasser warm");
            l.zeilen.push(erste);
            match daemm(s.id) {
                Some(0.) => l.zeilen[0].push_str(" · ohne Dämmung"),
                Some(d) => l.zeilen[0].push_str(&format!(" · Dämmung {}", rund(d))),
                None if kanal => {}
                None => ohne_daemm += 1,
            }
            if !kanal {
                let h = self.achse(a, z);
                l.zeilen.push(h);
            }
            leitungen.push(l);
        }
        self.out.leitungen = leitungen;
        // Kennzeichen und Maß der Stränge, Anschlussmaß der Entnahmestellen.
        for el in &mut self.out.elemente {
            let Some(id) = el.netz else { continue };
            let eigene: Vec<&Strecke> = self.netz.strecken.values().filter(|s| s.von == id || s.nach == id).collect();
            match el.rolle {
                Rolle::Steigzone => {
                    let steigend = eigene.iter().find(|s| schema.leitungen.get(&s.id).is_some_and(|l| l.strang.is_some()));
                    if let Some((s, strang)) = steigend.and_then(|s| Some((s, schema.straenge.get(schema.leitungen.get(&s.id)?.strang?)?))) {
                        let vorlaeufig = if strang.fest { "" } else { " (vorläufig)" };
                        el.zeilen.push(format!("{}{vorlaeufig}", strang.kennzeichen));
                        el.zeilen.push(dn(s.id));
                    } else {
                        el.zeilen.push(el.name.clone());
                    }
                }
                Rolle::Entnahme => {
                    el.zeilen.push(el.name.clone());
                    let mass = eigene.first().map(|s| dn(s.id));
                    let h = el.hoehe.map(|h| hoehentext(h, stil));
                    el.zeilen.push(mass.into_iter().chain(h).collect::<Vec<_>>().join(" · "));
                }
                Rolle::Zentrale | Rolle::Offen => el.zeilen.push(el.name.clone()),
                _ => {}
            }
            let s = sohlen.get(&id);
            let mehrere = s.is_some_and(|s| s.iter().map(|x| x.0).collect::<BTreeSet<_>>().len() > 1);
            for (z, mass) in s.into_iter().flatten() {
                let zusatz = if mehrere { format!(" ({mass})") } else { String::new() };
                let zeile = format!("S {}{zusatz}", hoehe::text(*z as f64 / 1000., stil));
                if !el.zeilen.contains(&zeile) {
                    el.zeilen.push(zeile);
                }
            }
        }
        let anzahl = |n: usize| if n == 1 { "1 Leitung".to_string() } else { format!("{n} Leitungen") };
        for (n, was) in [
            (ohne_dn, "Nennweite fehlt an"),
            (ohne_innen, "Sohlhöhe fehlt ohne belegten Innendurchmesser an"),
            (ohne_daemm, "Dämmdicke fehlt an"),
        ] {
            if n > 0 {
                self.offen(format!("{was} {}.", anzahl(n)));
            }
        }
        self.fehlt("Gefälle fehlt oder fällt zur falschen Seite", &gegen);
        let bogen = |r: Rolle| matches!(r, Rolle::Steigzone);
        let vorlaeufig: Vec<String> =
            self.out.elemente.iter().filter(|e| bogen(e.rolle)).filter_map(|e| e.zeilen.first()?.strip_suffix(" (vorläufig)").map(String::from)).collect();
        self.fehlt("Kennzeichen ist nur vorläufig", &vorlaeufig);
        self.schema = Some(schema);
    }

    // ---- Heizung und Lüftung ----

    fn heizung(&mut self) {
        self.out.leitungen = self
            .strecken()
            .into_iter()
            .map(|(s, a, z)| self.leitung(s, a, z, vec![format!("da {}", rund(s.mass[0])), self.achse(a, z)]))
            .collect();
        let stil = self.stil;
        for el in &mut self.out.elemente {
            if !matches!(el.rolle, Rolle::Bogen | Rolle::Abzweig) {
                el.zeilen = vec![el.name.clone()];
                el.zeilen.extend(el.hoehe.map(|h| hoehentext(h, stil)));
            }
        }
        if !self.out.leitungen.is_empty() {
            self.offen("Nennweite und Dämmung der Heizungsleitungen fehlen im Modell. „da“ ist das gezeichnete Außenmaß in mm.".into());
        }
        if self.out.elemente.iter().any(|e| e.rolle == Rolle::Anschluss) {
            self.offen("Lage und Maße der Heizflächen fehlen im Modell. Gezeichnet sind ihre Anschlüsse.".into());
        }
        self.fussboden();
    }
    /// Verteiler als Punkte zum Einmessen, Befunde der Verlegung als offen.
    fn fussboden(&mut self) {
        let boden = std::mem::take(&mut self.out.boden);
        for v in &boden.verteiler {
            let summe = v.umriss.iter().fold(Pt::default(), |a, p| a + *p);
            let kreise = if v.kreise == 1 { "Kreis" } else { "Kreise" };
            self.out.elemente.push(Element {
                schluessel: format!("fussbodenheizung/{}", v.id),
                netz: None,
                medium: Medium::HeizungVor,
                rolle: Rolle::Zentrale,
                name: v.titel.clone(),
                ort: summe * (v.umriss.len().max(1) as f64).recip(),
                hoehe: None,
                kreis: None,
                nach_unten: false,
                nach_oben: false,
                gueltig: true,
                zeilen: vec![v.titel.clone(), format!("{} {kreise}", v.kreise), "h offen".into()],
            });
        }
        if !boden.verteiler.is_empty() {
            self.offen("Einbauhöhe der Heizkreisverteiler ist nicht festgelegt.".into());
        }
        for b in boden.befunde() {
            self.offen(b.satz());
        }
        self.out.boden = boden;
    }

    fn lueftung(&mut self) {
        let stil = self.stil;
        let mut ohne_menge = 0;
        let mut leitungen = Vec::new();
        for (s, a, z) in self.strecken() {
            let (mass, h) = self.kanalmass(s);
            let unten = |p: &Punkt| klartext(mm(p.hoehe - h * 0.0005), stil);
            let uk = if mm(a.hoehe) == mm(z.hoehe) { unten(a) } else { format!("{} bis {}", unten(a), unten(z)) };
            let mut zeilen = vec![mass];
            match s.menge {
                Some(m) => zeilen[0].push_str(&format!(" · {} m³/h", rund(m))),
                None => {
                    zeilen[0].push_str(" · Luftmenge offen");
                    ohne_menge += 1;
                }
            }
            zeilen.push(format!("UK {uk}"));
            let mut l = self.leitung(s, a, z, zeilen);
            l.breite = Some(s.mass[0] / 1000.);
            leitungen.push(l);
        }
        self.out.leitungen = leitungen;
        let mut ohne_wert = Vec::new();
        for i in 0..self.out.elemente.len() {
            let Some(id) = self.out.elemente[i].netz else { continue };
            let wert = self.netz.punkte.get(&id).and_then(|p| p.wert);
            let mass = self.netz.strecken.values().find(|s| s.von == id || s.nach == id).map(|s| self.kanalmass(s).0);
            let el = &mut self.out.elemente[i];
            let h = el.hoehe.map(|h| hoehentext(h, stil));
            match el.rolle {
                Rolle::Bogen | Rolle::Abzweig => {}
                Rolle::Auslass => {
                    el.zeilen = vec![el.name.clone()];
                    let menge = wert.map_or("Luftmenge offen".into(), |w| format!("{} m³/h", rund(w)));
                    el.zeilen.push(std::iter::once(menge).chain(h).collect::<Vec<_>>().join(" · "));
                    // Ohne Kanal, etwa bei Überströmung, fehlt das Maß der Öffnung.
                    el.zeilen.extend(mass.is_none().then(|| "Maß offen".to_string()));
                    if wert.is_none() {
                        ohne_wert.push(el.name.clone());
                    }
                }
                Rolle::Steigzone => el.zeilen = std::iter::once(el.name.clone()).chain(mass).collect(),
                _ => el.zeilen = std::iter::once(el.name.clone()).chain(h).collect(),
            }
        }
        self.fehlt("Luftmenge fehlt für", &ohne_wert);
        if ohne_menge > 0 {
            self.offen(format!("Luftmenge offen in {ohne_menge} Kanälen, dahinter fehlt die Angabe eines Auslasses."));
        }
        if self.out.elemente.iter().any(|e| e.netz.is_none()) {
            self.offen("Auslässe aus dem Grundriss sind nicht als Zu- oder Abluft bestimmt.".into());
        }
    }
    /// Außenmaß als Text und Höhe in mm. Rund nur mit eingetragener Form.
    fn kanalmass(&self, s: &Strecke) -> (String, f64) {
        let innen = self.b.lueftung.kanaele.strecken.get(&s.id).and_then(|k| k.innen.as_ref());
        if matches!(innen.map(|i| i.form), Some(Querschnitt::Rund { .. })) {
            (format!("Ø {}", rund(s.mass[0])), s.mass[0])
        } else {
            (format!("{} × {}", rund(s.mass[0]), rund(s.mass[1])), s.mass[1])
        }
    }

    // ---- Stückliste ----

    fn stueckliste(&mut self) {
        let mut posten = BTreeMap::<(u8, String), (usize, Option<f64>)>::new();
        // Ein Richtungswechsel im Leitungsweg ist kein Bauteil.
        for el in self.out.elemente.iter().filter(|e| (e.medium, e.rolle) != (Medium::Strom, Rolle::Bogen)) {
            posten.entry((0, benennung(el))).or_default().0 += 1;
        }
        // Jede Strecke steht auf genau einem Blatt: dem ihres oberen Endes.
        for s in self.netz.strecken.values().filter(|s| self.gewerk.fuehrt(s.medium)) {
            let ebenen = [s.von, s.nach].map(|p| self.netz.punkte.get(&p).map(|p| p.ix));
            let [Some(x), Some(y)] = ebenen else { continue };
            if x.max(y) != self.ix {
                continue;
            }
            let steigend = if x == y { "" } else { ", Leitung ins Geschoss darunter" };
            let name = match self.gewerk {
                Gewerk::Elektro => format!("Leitungsweg{steigend}"),
                Gewerk::Sanitaer => {
                    let l = self.schema.as_ref().and_then(|k| k.leitungen.get(&s.id));
                    let medium = l.and_then(|l| self.schema.as_ref()?.netze.get(l.netz)).map_or(medientitel(s.medium), |n| n.medium.name());
                    format!("{medium}, {}{steigend}", l.map_or("DN offen".into(), |l| l.mass.kurz()))
                }
                Gewerk::Heizung => format!("{}, da {}{steigend}", medientitel(s.medium), rund(s.mass[0])),
                Gewerk::Lueftung => format!("{}, {}{steigend}", medientitel(s.medium), self.kanalmass(s).0),
            };
            let p = posten.entry((1, name)).or_default();
            p.0 += 1;
            p.1 = Some(p.1.unwrap_or(0.) + s.laenge);
        }
        // Rohr je Bezeichnung. Mit einer offenen Anbindung bleibt die Länge offen.
        for r in &self.out.boden.raeume {
            let rohr = r.rohr.as_ref().map_or("Rohr offen", |x| x.bezeichnung.as_str());
            let offen = if r.rohrlaenge().is_none() { ", Anbindung offen" } else { "" };
            let p = posten.entry((2, format!("Heizkreis, {rohr}{offen}"))).or_default();
            p.0 += r.kreise.len();
            p.1 = r.rohrlaenge().map(|l| p.1.unwrap_or(0.) + l);
        }
        self.out.posten = posten.into_iter().map(|((_, name), (stueck, laenge))| Posten { name, stueck, laenge }).collect();
    }
}

pub(crate) fn medientitel(m: Medium) -> &'static str {
    match m {
        Medium::Strom => "Elektro",
        Medium::Zuluft => "Zuluft",
        Medium::Abluft => "Abluft",
        Medium::Ueberstroemung => "Überströmung",
        Medium::HeizungVor => "Heizung Vorlauf",
        Medium::HeizungRueck => "Heizung Rücklauf",
        Medium::KaelteVor => "Kühlung Vorlauf",
        Medium::KaelteRueck => "Kühlung Rücklauf",
        Medium::Wasser => "Trinkwasser",
        Medium::Abwasser => "Schmutzwasser",
    }
}
/// Name in Legende und Stückliste.
pub(crate) fn benennung(e: &Element) -> String {
    let m = medientitel(e.medium);
    match (e.medium, e.rolle) {
        (Medium::Strom, r) => match r {
            Rolle::Zentrale => "Verteiler",
            Rolle::Leuchte => "Leuchte",
            Rolle::Schalter => "Schalter",
            Rolle::Steckdose => "Steckdose",
            Rolle::Verbraucher => "Verbraucher, fester Anschluss",
            Rolle::Abzweig => "Abzweigdose",
            Rolle::Steigzone => "Steigleitung",
            Rolle::Bogen => "Richtungswechsel der Leitung",
            _ => "Offenes Ende",
        }
        .into(),
        (Medium::HeizungVor, Rolle::Zentrale) if e.netz.is_none() => "Verteiler Fußbodenheizung".into(),
        (Medium::Abwasser, Rolle::Entnahme) => "Entwässerungsgegenstand".into(),
        (Medium::Abwasser, Rolle::Zentrale) => "Kanalanschluss".into(),
        (Medium::Ueberstroemung, Rolle::Auslass) if e.netz.is_none() => "Luftauslass aus dem Grundriss".into(),
        (_, Rolle::Zentrale) => match e.medium {
            Medium::Wasser => "Hausanschluss oder Verteiler Trinkwasser".into(),
            Medium::Zuluft | Medium::Abluft | Medium::Ueberstroemung => format!("Gerät {m}"),
            _ => format!("Verteiler {m}"),
        },
        (_, Rolle::Entnahme) => "Entnahmestelle Trinkwasser".into(),
        (_, Rolle::Anschluss) => format!("Anschluss {m}"),
        (_, Rolle::Auslass) => format!("Auslass {m}"),
        (_, Rolle::Steigzone) => format!("Strang {m}"),
        (_, Rolle::Abzweig) => format!("Abzweig {m}"),
        (_, Rolle::Bogen) => format!("Bogen {m}"),
        _ => format!("Offenes Ende {m}"),
    }
}
