//! LAND-09 · Flächenbilanz ohne Doppelzählung, Mengen und Pflanzliste.
//!
//! Jede Stelle des Grundstücks gehört zu genau einem Feld. Die Rangfolge ist
//! Gebäude, Stützmauern aus LAND-07, Mauern, Wege und Stellplätze aus LAND-08,
//! dann die Flächen des Gartens: geplante vor bestehenden und darin Terrasse,
//! Belag, Pflanzfläche, Rasen. Was übrig bleibt, hat keine Angabe. Alle
//! Flächen gelten im Grundriss, Schichtdicken lotrecht.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in super::super) enum Feldart {
    Gebaeude,
    Stuetzmauer,
    Mauer,
    Weg,
    Stellplatz,
    Terrasse,
    Belag,
    Pflanzflaeche,
    Rasen,
}
impl Feldart {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Gebaeude => "Gebäude",
            Self::Stuetzmauer => "Stützmauer",
            Self::Mauer => "Mauer",
            Self::Weg => "Weg oder Zufahrt",
            Self::Stellplatz => "Stellplatz",
            Self::Terrasse => "Terrasse",
            Self::Belag => "Belag",
            Self::Pflanzflaeche => "Pflanzfläche",
            Self::Rasen => "Rasen",
        }
    }
    pub fn pflege(self) -> bool {
        matches!(self, Self::Pflanzflaeche | Self::Rasen)
    }
    /// Braucht einen Aufbau aus Schichten.
    pub fn befestigt(self) -> bool {
        matches!(
            self,
            Self::Weg | Self::Stellplatz | Self::Terrasse | Self::Belag
        )
    }
    /// Gehört zu den Außenanlagen. Gebäude und Stützmauern rechnen andere.
    pub fn aussen(self) -> bool {
        !matches!(self, Self::Gebaeude | Self::Stuetzmauer)
    }
}
#[derive(Clone, Debug)]
pub(in super::super) struct Feld {
    /// Leer, solange ein Weg aus LAND-08 noch keinen Aufbau hat.
    pub kennung: String,
    pub id: u32,
    pub name: String,
    pub art: Feldart,
    pub zustand: Zustand,
    /// Gezeichnete Fläche in m².
    pub brutto: f64,
    /// Wirksame Fläche in m².
    pub m2: f64,
    pub netto: bau::Flaeche,
    pub schichten: Vec<Schicht>,
    pub versiegelung: Option<Angabe>,
    pub pflege: String,
    pub pflanzen: Vec<Pflanze>,
}
impl Feld {
    fn neu(name: &str, art: Feldart) -> Self {
        Self {
            kennung: String::new(),
            id: 0,
            name: name.into(),
            art,
            zustand: Zustand::Planung,
            brutto: 0.,
            m2: 0.,
            netto: vec![],
            schichten: vec![],
            versiegelung: None,
            pflege: String::new(),
            pflanzen: vec![],
        }
    }
    /// Versiegelter Anteil in m², offen ohne Angabe.
    pub fn versiegelt(&self) -> Option<f64> {
        self.versiegelung.as_ref().map(|a| self.m2 * a.wert / 100.)
    }
}
impl Pflanze {
    /// Eine Dichte wird je Fläche auf ganze Pflanzen aufgerundet.
    pub fn anzahl(&self, m2: f64) -> Option<u32> {
        let dicht = |a: &Angabe| (m2 * a.wert - 1e-6).ceil().max(0.) as u32;
        self.stueck.or_else(|| self.dichte.as_ref().map(dicht))
    }
}
#[derive(Clone, Debug, Default)]
pub(in super::super) struct Bilanz {
    /// Grundstück ohne Aussparungen in m².
    pub grundstueck: f64,
    pub felder: Vec<Feld>,
    /// Grundstück ohne Feld in m².
    pub ohne: f64,
}
/// Menge eines Bauteils oder einer Schicht mit dauerhafter Kennung.
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Menge {
    pub kennung: String,
    pub name: String,
    pub zustand: Zustand,
    /// Baustoff oder Art.
    pub stoff: String,
    pub dicke: Option<f64>,
    pub stueck: Option<u32>,
    pub laenge: Option<f64>,
    pub flaeche: Option<f64>,
    pub volumen: Option<f64>,
    /// Maßgebende Einheit.
    pub einheit: &'static str,
}
impl Menge {
    fn neu(kennung: String, name: &str, zustand: Zustand, stoff: &str, einheit: &'static str) -> Self {
        Self {
            kennung,
            name: name.into(),
            zustand,
            stoff: stoff.into(),
            dicke: None,
            stueck: None,
            laenge: None,
            flaeche: None,
            volumen: None,
            einheit,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Pflanzzeile {
    pub kennung: String,
    pub art: String,
    pub groesse: String,
    pub zustand: Zustand,
    /// Pflanzfläche oder Name des Baums.
    pub ort: String,
    pub stueck: Option<u32>,
    /// Pflegefläche in m². Sie steht nur in der ersten Zeile einer Fläche,
    /// damit die Summe stimmt.
    pub pflege: Option<f64>,
    pub pflegeart: String,
    pub quelle: String,
}
/// Grundfläche einer Mauer ohne die Tore.
fn grundriss(l: &Linie) -> bau::Flaeche {
    l.zerlegt().0.into_iter().fold(vec![], |f, (a, b)| {
        bau::vereinigen(&f, &bau::aus_kontur(&streifen(a, b, l.dicke)))
    })
}
pub(super) fn streifen(a: Pt, b: Pt, dicke: f64) -> [Pt; 4] {
    let n = verkehr::rechts((b - a) * (dicke / 2. / a.dist(b).max(1e-9)));
    [a - n, b - n, b + n, a + n]
}
impl Bilanz {
    pub fn neu(
        forms: &Forms,
        t: &Terrain,
        wege: &verkehr::Stand,
        gebaeude: &[Vec<Pt>],
    ) -> Self {
        let mut frei = bau::aus_kontur(&t.plot());
        for h in t.hole_rings() {
            frei = bau::abziehen(&frei, &bau::aus_kontur(&h));
        }
        let mut b = Self {
            grundstueck: bau::inhalt(&frei),
            ..Self::default()
        };
        let mut nimm = |mut feld: Feld, ganz: bau::Flaeche| {
            feld.brutto = bau::inhalt(&ganz);
            feld.netto = bau::schneiden(&frei, &ganz);
            feld.m2 = bau::inhalt(&feld.netto);
            frei = bau::abziehen(&frei, &ganz);
            b.felder.push(feld);
        };
        let haus = gebaeude.iter().fold(vec![], |f, r| {
            bau::vereinigen(&f, &bau::aus_kontur(r))
        });
        if !haus.is_empty() {
            nimm(Feld::neu("Gebäude", Feldart::Gebaeude), haus);
        }
        for (i, w) in forms.wall.iter().enumerate() {
            let name = format!("Stützmauer {}", i + 1);
            let ring = streifen(w.a, w.b, w.width);
            nimm(
                Feld::neu(&name, Feldart::Stuetzmauer),
                bau::aus_kontur(&ring),
            );
        }
        let leer = Garten::default();
        let g = forms.garten.as_deref().unwrap_or(&leer);
        for l in &g.linien {
            if l.art == Linienart::Mauer && l.zustand != Zustand::Entfall {
                let feld = Feld {
                    kennung: kennung(l.id),
                    id: l.id,
                    zustand: l.zustand,
                    versiegelung: l.versiegelung.clone(),
                    ..Feld::neu(&l.name, Feldart::Mauer)
                };
                nimm(feld, grundriss(l));
            }
        }
        if let Some(v) = &forms.verkehr {
            let strecken = v.strecken.iter().zip(&wege.achsen);
            let strecken = strecken.map(|(s, a)| (&s.name, Feldart::Weg, a.ring()));
            let platz = v.stellplaetze.iter();
            let platz = platz.map(|s| (&s.name, Feldart::Stellplatz, s.ecken().to_vec()));
            for (name, art, ring) in strecken.chain(platz) {
                let mut feld = Feld::neu(name, art);
                if let Some(b) = g.belaege.iter().find(|b| b.weg == *name) {
                    if b.zustand == Zustand::Entfall {
                        continue;
                    }
                    feld.kennung = kennung(b.id);
                    feld.id = b.id;
                    feld.zustand = b.zustand;
                    feld.schichten = b.schichten.clone();
                    feld.versiegelung = b.versiegelung.clone();
                }
                nimm(feld, bau::aus_kontur(&ring));
            }
        }
        let mut garten = g
            .flaechen
            .iter()
            .filter(|f| f.zustand != Zustand::Entfall)
            .collect::<Vec<_>>();
        // Stabil sortiert, bei gleichem Rang gilt die Reihenfolge der Anlage.
        garten.sort_by_key(|f| (f.zustand != Zustand::Planung, f.art as u8));
        for f in garten {
            let art = match f.art {
                Flaechenart::Terrasse => Feldart::Terrasse,
                Flaechenart::Belag => Feldart::Belag,
                Flaechenart::Pflanzflaeche => Feldart::Pflanzflaeche,
                Flaechenart::Rasen => Feldart::Rasen,
            };
            let feld = Feld {
                kennung: kennung(f.id),
                id: f.id,
                zustand: f.zustand,
                schichten: f.schichten.clone(),
                versiegelung: f.versiegelung.clone(),
                pflege: f.pflege.clone(),
                pflanzen: f.pflanzen.clone(),
                ..Feld::neu(&f.name, art)
            };
            nimm(feld, bau::aus_kontur(&f.ring));
        }
        b.ohne = bau::inhalt(&frei);
        b
    }
    pub fn feld(&self, name: &str) -> Option<&Feld> {
        self.felder.iter().find(|f| f.name == name)
    }
    /// Außenanlagen ohne Gebäude und Stützmauern.
    pub fn aussen(&self) -> impl Iterator<Item = &Feld> {
        self.felder.iter().filter(|f| f.art.aussen())
    }
    /// Versiegelte Außenfläche in m², soweit angegeben.
    pub fn versiegelt(&self) -> f64 {
        self.aussen().filter_map(Feld::versiegelt).sum()
    }
    /// Außenfläche in m², für die der Versiegelungsgrad fehlt.
    pub fn versiegelung_offen(&self) -> f64 {
        let v = self.aussen().filter(|f| f.versiegelung.is_none());
        v.map(|f| f.m2).sum::<f64>() + self.ohne
    }
    /// Pflegefläche in m².
    pub fn pflege(&self) -> f64 {
        let v = self.felder.iter().filter(|f| f.art.pflege());
        v.map(|f| f.m2).sum()
    }
    /// Flächen, Schichten, Mauern, Zäune, Tore und Ausstattung. Pflanzen und
    /// Bäume stehen nur in der Pflanzliste.
    pub fn mengen(&self, g: &Garten) -> Vec<Menge> {
        let mut out = vec![];
        for f in self.aussen() {
            if f.art == Feldart::Mauer || f.id == 0 {
                continue;
            }
            out.push(Menge {
                flaeche: Some(f.m2),
                ..Menge::neu(f.kennung.clone(), &f.name, f.zustand, f.art.titel(), "m²")
            });
            for s in &f.schichten {
                out.push(Menge {
                    dicke: Some(s.dicke),
                    volumen: Some(f.m2 * s.dicke),
                    ..Menge::neu(unter(f.id, s.id), &f.name, f.zustand, &s.baustoff, "m³")
                });
            }
        }
        for f in g.flaechen.iter().filter(|f| f.zustand == Zustand::Entfall) {
            out.push(Menge {
                flaeche: Some(crate::platte::flaeche(&f.ring)),
                ..Menge::neu(kennung(f.id), &f.name, f.zustand, f.art.titel(), "m²")
            });
        }
        for l in &g.linien {
            let laenge = l.laenge();
            let mauer = l.art == Linienart::Mauer;
            out.push(Menge {
                dicke: Some(l.dicke),
                laenge: Some(laenge),
                volumen: mauer.then_some(laenge * l.dicke * l.hoehe),
                ..Menge::neu(
                    kennung(l.id),
                    &l.name,
                    l.zustand,
                    &l.baustoff,
                    if mauer { "m³" } else { "m" },
                )
            });
            for t in &l.tore {
                out.push(Menge {
                    stueck: Some(1),
                    laenge: Some(t.breite),
                    ..Menge::neu(unter(l.id, t.id), &l.name, l.zustand, &t.baustoff, "Stück")
                });
            }
        }
        for d in &g.dinge {
            out.push(Menge {
                stueck: Some(1),
                ..Menge::neu(kennung(d.id), &d.name, d.zustand, &d.baustoff, "Stück")
            });
        }
        out
    }
    pub fn pflanzliste(&self, g: &Garten) -> Vec<Pflanzzeile> {
        let baeume = g.baeume.iter().map(|b| Pflanzzeile {
            kennung: kennung(b.id),
            art: b.art.clone(),
            groesse: b.groesse.clone(),
            zustand: b.zustand,
            ort: b.name.clone(),
            stueck: Some(1),
            pflege: None,
            pflegeart: String::new(),
            quelle: b.umgebung.as_ref().map_or(String::new(), |h| h.ebene.clone()),
        });
        let mut out = baeume.collect::<Vec<_>>();
        for f in self.felder.iter().filter(|f| f.art.pflege()) {
            let zeile = |id: String, art: &str| Pflanzzeile {
                kennung: id,
                art: art.into(),
                groesse: String::new(),
                zustand: f.zustand,
                ort: f.name.clone(),
                stueck: None,
                pflege: Some(f.m2),
                pflegeart: f.pflege.clone(),
                quelle: String::new(),
            };
            if f.pflanzen.is_empty() {
                out.push(zeile(f.kennung.clone(), f.art.titel()));
            }
            for (i, p) in f.pflanzen.iter().enumerate() {
                out.push(Pflanzzeile {
                    groesse: p.groesse.clone(),
                    stueck: p.anzahl(f.m2),
                    pflege: (i == 0).then_some(f.m2),
                    quelle: p.dichte.as_ref().map_or(String::new(), |a| a.quelle.clone()),
                    ..zeile(unter(f.id, p.id), &p.art)
                });
            }
        }
        out
    }
}
/// Eine Angabe des Gartens für den Vergleich zweier Stände.
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Eintrag {
    schluessel: String,
    titel: String,
    text: String,
}
impl Bilanz {
    /// Mengen, Pflanzen, Lage und Summen in Worten.
    pub fn beschreiben(&self, g: &Garten) -> Vec<Eintrag> {
        use netz::meter;
        let mut out = vec![];
        let mut neu = |schluessel: String, titel: String, text: String| {
            out.push(Eintrag {
                schluessel,
                titel,
                text,
            });
        };
        for q in self.mengen(g) {
            let menge = match q.einheit {
                "m²" => q.flaeche.map(|x| format!("{} m²", meter(x))),
                "m³" => q.volumen.map(|x| format!("{} m³", meter(x))),
                "m" => q.laenge.map(|x| format!("{} m", meter(x))),
                _ => q.stueck.map(|n| format!("{n} Stück")),
            };
            let dicke = q.dicke.map(|d| format!("{} m dick", meter(d)));
            let teile = [menge, dicke, Some(q.zustand.titel().to_owned())];
            let teile = teile.into_iter().flatten().collect::<Vec<_>>();
            let titel = format!("{} · {}", q.name, q.stoff);
            neu(q.kennung, titel, teile.join(" · "));
        }
        for p in self.pflanzliste(g) {
            if self.felder.iter().any(|f| f.kennung == p.kennung) {
                continue;
            }
            let n = p.stueck;
            let n = n.map_or("Stückzahl offen".to_owned(), |n| format!("{n} Stück"));
            let mut text = format!("{n} · {}", p.zustand.titel());
            if !p.groesse.is_empty() {
                text += &format!(" · {}", p.groesse);
            }
            neu(p.kennung, format!("{} · {}", p.ort, p.art), text);
        }
        for (id, name, orte) in g.orte() {
            let x = orte.iter().map(|p| p.x);
            let y = orte.iter().map(|p| p.y);
            let spanne = |v: &mut dyn Iterator<Item = f64>| {
                let (lo, hi) = v.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
                    (a.min(x), b.max(x))
                });
                if hi - lo < 1e-9 {
                    meter(lo)
                } else {
                    format!("{} bis {}", meter(lo), meter(hi))
                }
            };
            let text = format!("X {} · Y {}", spanne(&mut x.clone()), spanne(&mut y.clone()));
            neu(format!("{id} Lage"), format!("{name} · Lage"), text);
        }
        for (id, name, text) in g.angaben() {
            neu(format!("{id} Angaben"), format!("{name} · Angaben"), text);
        }
        if !g.leer() {
            for (titel, wert) in [
                ("Pflegefläche", self.pflege()),
                ("Versiegelt, soweit angegeben", self.versiegelt()),
                ("Versiegelungsgrad offen", self.versiegelung_offen()),
            ] {
                neu(titel.into(), titel.into(), format!("{} m²", meter(wert)));
            }
        }
        out
    }
}
/// Unterschiede zweier Stände als Titel, vorher und nachher.
pub(in super::super) fn aenderungen(
    alt: Vec<Eintrag>,
    neu: Vec<Eintrag>,
) -> Vec<(String, Option<String>, Option<String>)> {
    let mut out = vec![];
    for a in &alt {
        let b = neu.iter().find(|b| b.schluessel == a.schluessel);
        if b.map(|b| &b.text) != Some(&a.text) {
            let titel = b.map_or(&a.titel, |b| &b.titel).clone();
            out.push((titel, Some(a.text.clone()), b.map(|b| b.text.clone())));
        }
    }
    for b in neu {
        if !alt.iter().any(|a| a.schluessel == b.schluessel) {
            out.push((b.titel, None, Some(b.text)));
        }
    }
    out
}
impl Garten {
    /// Kennung, Name und Punkte aller Teile mit eigener Lage.
    fn orte(&self) -> Vec<(u32, &str, &[Pt])> {
        let ein = std::slice::from_ref::<Pt>;
        let a = self.flaechen.iter().map(|t| (t.id, &*t.name, &t.ring[..]));
        let b = self.linien.iter().map(|t| (t.id, &*t.name, &t.punkte[..]));
        let c = self.baeume.iter().map(|t| (t.id, &*t.name, ein(&t.ort)));
        let d = self.dinge.iter().map(|t| (t.id, &*t.name, ein(&t.ort)));
        a.chain(b).chain(c).chain(d).collect()
    }
    /// Kennung, Name und Angaben, die in keiner Menge stehen.
    fn angaben(&self) -> Vec<(u32, &str, String)> {
        use netz::meter;
        let grad = |a: &Option<Angabe>| {
            a.as_ref().map_or("Versiegelung offen".to_owned(), |a| {
                format!("versiegelt {} % ({})", meter(a.wert), a.quelle)
            })
        };
        let mut out = vec![];
        for t in &self.flaechen {
            let mut text = grad(&t.versiegelung);
            if !t.pflege.is_empty() {
                text += &format!(" · {}", t.pflege);
            }
            out.push((t.id, &*t.name, text));
        }
        for t in &self.belaege {
            out.push((t.id, &*t.weg, grad(&t.versiegelung)));
        }
        for t in &self.linien {
            let hoehe = format!("{} m hoch", meter(t.hoehe));
            let text = match t.art {
                Linienart::Mauer => format!("{hoehe} · {}", grad(&t.versiegelung)),
                Linienart::Zaun => hoehe,
            };
            out.push((t.id, &*t.name, text));
        }
        for t in &self.baeume {
            let mut text = vec![];
            if let Some(h) = t.hoehe {
                text.push(format!("{} m hoch", meter(h)));
            }
            for (was, a) in [
                ("Krone", &t.krone),
                ("Wurzelbereich", &t.wurzel),
                ("Schutzabstand", &t.schutz),
            ] {
                if let Some(a) = a {
                    text.push(format!("{was} {} m ({})", meter(a.wert), a.quelle));
                }
            }
            if text.is_empty() {
                text.push("offen".into());
            }
            out.push((t.id, &*t.name, text.join(" · ")));
        }
        for t in &self.dinge {
            let [b, l, h] = [t.breite, t.tiefe, t.hoehe].map(meter);
            let text = format!("{b} × {l} × {h} m · {}° gedreht", meter(t.winkel));
            out.push((t.id, &*t.name, text));
        }
        out
    }
}
/// Umrisse, die im Gelände als Gebäude zählen: die Geschossplatte im EG und
/// freie Platten höchstens 1 m über oder unter dem EG. Dächer und Decken
/// darüber lassen den Boden frei. Bei mehreren Häusern zählen alle, jedes an
/// seiner Lage auf dem Grundstück (BIM-47).
pub(in super::super) fn gebaeude(book: &crate::detail::Book) -> Vec<Vec<Pt>> {
    crate::hausgruppe::umrisse(book, ein_gebaeude)
}
fn ein_gebaeude(book: &crate::detail::Book) -> Vec<Vec<Pt>> {
    let mut out = vec![];
    if let Some(h) = &book.house {
        out.extend(
            h.levels
                .get(h.datum.ground)
                .map(|f| f.plate.outline.clone()),
        );
    }
    for b in &book.volumes.bodies {
        if b.kind == crate::baukoerper::Kind::Slab && b.z(book).abs() <= 1. {
            out.push(b.ring.clone());
        }
    }
    out.retain(|r| r.len() > 2);
    out
}
impl Study {
    pub(in super::super) fn garten_bilanz(&self, gebaeude: &[Vec<Pt>]) -> Bilanz {
        Bilanz::neu(&self.site.forms(), &self.surface, &self.verkehr, gebaeude)
    }
}
/// Teil der Außenanlagen für die Regenwasserrechnung und den Oberflächen-
/// abfluss (LAND-11). `grad` in Prozent mit Quelle, offen ohne Angabe.
#[derive(Clone, Debug)]
#[allow(dead_code)] // LAND-11 und die Regenwasserrechnung lesen hier.
pub(crate) struct Aussenflaeche {
    pub kennung: String,
    pub name: String,
    /// Umriss im Grundriss, lokale Meter.
    pub flaeche: bau::Flaeche,
    pub m2: f64,
    pub grad: Option<(f64, String)>,
}
/// Alle Außenflächen ohne Gebäude und Stützmauern, jede Stelle einmal. Dazu
/// der Rest des Grundstücks ohne Angabe in m². `None` ohne Freianlagen.
#[allow(dead_code)] // LAND-11 und die Regenwasserrechnung lesen hier.
pub(crate) fn versiegelung(book: &crate::detail::Book) -> Option<(Vec<Aussenflaeche>, f64)> {
    let (_, b) = auswertung(book)?;
    let felder = b.aussen().map(|f| Aussenflaeche {
        kennung: f.kennung.clone(),
        name: f.name.clone(),
        flaeche: f.netto.clone(),
        m2: f.m2,
        grad: f.versiegelung.as_ref().map(|a| (a.wert, a.quelle.clone())),
    });
    Some((felder.collect(), b.ohne))
}
/// LAND-12 · Garten und Bilanz für die Mengen im Lageplan.
pub(in super::super) fn gespeichert(book: &crate::detail::Book) -> Option<(Garten, Bilanz)> {
    auswertung(book)
}
/// Garten und Bilanz des gespeicherten Projekts.
pub(super) fn auswertung(book: &crate::detail::Book) -> Option<(Garten, Bilanz)> {
    let forms = book.site.forms();
    let g = forms.garten.as_deref().filter(|g| !g.leer())?.clone();
    let t = book.site.visible_surface()?;
    let tin = t.triangulate().ok()?;
    let wege = verkehr::Stand::neu(&forms, &t, &tin).ok()?;
    let b = Bilanz::neu(&forms, &t, &wege, &gebaeude(book));
    Some((g, b))
}
