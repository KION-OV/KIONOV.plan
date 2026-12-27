//! Belegung einer Dachfläche und Prüfung am aktuellen Dach.
//!
//! [`verlegen`] füllt die Fläche mit einem durchgehenden Raster. Neun Lagen
//! kommen infrage, je Achse bündig unten, mittig und bündig oben. Es gilt die
//! Lage mit den meisten Modulen, bei Gleichstand die mittige.
//! [`auswerten`] prüft jeden gespeicherten Platz neu.
use super::flaeche::{blick, grund, planwinkel, Grund, Kasten};
use super::*;
use crate::baukoerper::dach::{daecher, wand, Dach};
use crate::detail::Book;
use crate::kern::Pt;

/// Rasterplätze je Lage, die höchstens geprüft werden.
const RASTER_MAX: usize = 40_000;

/// Reihenabstand aufgeständerter Module, von Vorderkante zu Vorderkante.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reihen {
    pub abstand: f64,
    /// Freie Tiefe zwischen zwei Reihen.
    pub gasse: f64,
    /// Höhe der Oberkante über der Vorderkante.
    pub hoehe: f64,
    /// Tiefe eines Moduls im Grundriss.
    pub tiefe: f64,
}
/// Der Schatten der Oberkante endet bei der Sonnenhöhe `sonne` genau an der
/// Vorderkante der nächsten Reihe. `anstieg` ist das Gefälle des Dachs in
/// Schattenrichtung, positiv wenn es nach hinten ansteigt.
pub(crate) fn reihen(laenge: f64, neigung: f64, sonne: f64, anstieg: f64) -> R<Reihen> {
    let (sin, cos) = neigung.to_radians().sin_cos();
    let (hoehe, tiefe) = (laenge * sin, laenge * cos);
    if neigung.to_radians().tan() <= anstieg {
        return Err("Die Modulneigung ist flacher als das Dach dahinter. Neigung oder Ausrichtung ändern.".into());
    }
    let tan = sonne.to_radians().tan();
    let nenner = tan + anstieg;
    let abstand = (hoehe + tiefe * tan) / nenner;
    if nenner <= 1e-6 || abstand > 200. {
        return Err("Bei dieser Sonnenhöhe verschattet das Dachgefälle jede weitere Reihe. Sonnenhöhe oder Ausrichtung ändern.".into());
    }
    Ok(Reihen { abstand, gasse: abstand - tiefe, hoehe, tiefe })
}

/// Raster eines Felds im Achsenkreuz der Dachfläche.
struct Raster {
    g: Grund,
    /// Modul entlang der Reihe und quer dazu, wie es auf dem Dach steht.
    mass: (f64, f64),
    schritt: (f64, f64),
    reihen: Option<Reihen>,
}
impl Raster {
    fn neu(b: &Book, d: &Dach, a: &Angabe, m: &Modul) -> R<Self> {
        let g = grund(d, a, &crate::gruendach::durchdringungen(b, &d.id))?;
        let (breit, lang) = m.mass(a.format);
        let fuge = a.fuge / 1000.;
        let (reihen, tief, schritt) = match a.aufstellung {
            Aufstellung::Dachparallel {} => (None, lang, lang + fuge),
            Aufstellung::Aufgestaendert { neigung, ausrichtung, sonnenhoehe } => {
                let nach_hinten = blick(ausrichtung) * -1.;
                let r = reihen(lang, neigung, sonnenhoehe, g.hoehe(nach_hinten) - g.hoehe(Pt::default()))?;
                (Some(r), r.tiefe, r.abstand)
            }
        };
        Ok(Self { g, mass: (breit, tief), schritt: (breit + fuge, schritt), reihen })
    }
    fn kasten(&self, o: [f64; 2], [spalte, reihe]: [u32; 2]) -> Kasten {
        let s = o[0] + self.schritt.0 * spalte as f64;
        let t = o[1] + self.schritt.1 * reihe as f64;
        [s, t, s + self.mass.0, t + self.mass.1]
    }
    /// Höhen der vier Ecken über dem Bezugsgeschoss.
    fn hoehen(&self, e: &[Pt; 4]) -> [f64; 4] {
        let z = e.map(|p| self.g.hoehe(p));
        match self.reihen {
            None => z,
            // Hinten steht das Modul um seine Höhe über der Vorderkante.
            Some(r) => [z[0], z[1], z[1] + r.hoehe, z[0] + r.hoehe],
        }
    }
}

/// Überdecken sich zwei Module im Grundriss? Berühren ist erlaubt.
fn ueberdeckt(a: &[Pt; 4], b: &[Pt; 4]) -> bool {
    let trennt = |x: &[Pt; 4], y: &[Pt; 4]| {
        (0..4).any(|i| {
            let d = x[(i + 1) % 4] - x[i];
            let l = d.dist(Pt::default());
            let n = Pt::new(-d.y / l, d.x / l);
            let bereich = |r: &[Pt; 4]| {
                r.iter().map(|p| p.x * n.x + p.y * n.y).fold((f64::MAX, f64::MIN), |(u, o), v| (u.min(v), o.max(v)))
            };
            let ((u1, o1), (u2, o2)) = (bereich(x), bereich(y));
            o1 <= u2 + 1e-4 || o2 <= u1 + 1e-4
        })
    };
    // Weit entfernte Module scheiden ohne Achsentest aus.
    a[0].dist(b[0]) <= a[0].dist(a[2]) + b[0].dist(b[2]) && !trennt(a, b) && !trennt(b, a)
}

fn dach<'a>(b: &'a Book, id: &str) -> R<&'a Dach> {
    daecher(b).iter().find(|d| d.id == id).ok_or_else(|| "Das Dach fehlt.".into())
}

/// Belegt die Dachfläche neu. Module anderer Felder auf demselben Dach bleiben
/// frei. `feld` ist die eigene Kennung.
pub(super) fn verlegen(b: &Book, feld: &str, a: &Angabe) -> R<([f64; 2], Vec<[u32; 2]>)> {
    let m = b.solar.modul(&a.modul).ok_or("Das Modul fehlt.")?;
    let d = dach(b, &a.dach)?;
    let r = Raster::neu(b, d, a, m)?;
    let fremd: Vec<[Pt; 4]> = auswerten(b)
        .felder
        .iter()
        .filter(|f| f.id != feld && f.dach == a.dach)
        .flat_map(|f| f.plaetze.iter().map(|p| p.ecken))
        .collect();
    let rahmen = r.g.rahmen();
    // Freie Länge je Achse, Zahl der Plätze und Rest für die drei Lagen.
    let achse = |von: f64, bis: f64, mass: f64, schritt: f64| {
        let (von, bis) = (von + a.abstand.rand, bis - a.abstand.rand);
        let frei = bis - von;
        if frei < mass - 1e-9 {
            return None;
        }
        let n = ((frei - mass) / schritt + 1e-9).floor() as usize + 1;
        let rest = (frei - mass - schritt * (n - 1) as f64).max(0.);
        Some((n, [von + rest * 0.5, von, von + rest]))
    };
    let kein_platz = || format!("Auf {} passt kein Modul in die freie Fläche.", d.teilname((a.teil, a.kante)));
    let (ns, ss) = achse(rahmen[0], rahmen[2], r.mass.0, r.schritt.0).ok_or_else(kein_platz)?;
    let (nt, ts) = achse(rahmen[1], rahmen[3], r.mass.1, r.schritt.1).ok_or_else(kein_platz)?;
    if ns.saturating_mul(nt) > RASTER_MAX {
        return Err("Die Dachfläche ist für dieses Modul zu groß. Größeres Modul wählen oder das Dach teilen.".into());
    }
    let mut beste = ([0.; 2], Vec::new());
    for t in ts {
        for s in ss {
            let o = [s, t];
            let mut liste = Vec::new();
            for reihe in 0..nt as u32 {
                for spalte in 0..ns as u32 {
                    let k = r.kasten(o, [spalte, reihe]);
                    if r.g.grund(k).is_some() {
                        continue;
                    }
                    let e = r.g.kreuz.ecken(k);
                    if !fremd.iter().any(|f| ueberdeckt(&e, f)) {
                        liste.push([spalte, reihe]);
                    }
                }
            }
            if liste.len() > beste.1.len() {
                beste = (o, liste);
            }
        }
    }
    if beste.1.is_empty() {
        return Err(kein_platz());
    }
    if beste.1.len() > MODULE_MAX {
        return Err(format!("Mehr als {MODULE_MAX} Module je Feld gehen nicht."));
    }
    Ok(beste)
}

/// Ein Modul auf dem aktuellen Dach.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Platz {
    pub platz: [u32; 2],
    /// Grundriss, ab der linken unteren Ecke reihum.
    pub ecken: [Pt; 4],
    /// Unterkante des Moduls auf der Dachhaut, über dem Bezugsgeschoss.
    pub hoehen: [f64; 4],
    /// Warum das Modul hier nicht liegen darf.
    pub grund: Option<String>,
}

/// Ergebnis eines Felds. Summen zählen nur gültige Module.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Feldstand {
    pub id: String,
    pub name: String,
    pub art: Art,
    pub dach: String,
    pub dachname: String,
    pub modul: String,
    /// Geschossindex des Dachs.
    pub ebene: Option<usize>,
    pub plaetze: Vec<Platz>,
    /// Gültige Module.
    pub anzahl: usize,
    /// Fläche aller Module in m².
    pub modulflaeche: f64,
    /// Fläche, die die Module auf dem Dach einnehmen, in m². Dachparallel in
    /// der Dachfläche gemessen, aufgeständert im Grundriss.
    pub belegt: f64,
    /// Neigung der Module gegen die Waagerechte in Grad.
    pub neigung: f64,
    /// Blickrichtung im Plan in Grad, ab oben im Uhrzeigersinn.
    pub plan: f64,
    /// Azimut ab Nord. Fehlt ohne belegte Nordrichtung.
    pub azimut: Option<f64>,
    pub reihen: Option<Reihen>,
    /// Installierte Leistung in kWp. Fehlt ohne belegte Modulleistung.
    pub leistung: Option<f64>,
    /// Eigenlast der Module in kN.
    pub last_module: Option<f64>,
    /// Eigenlast der Unterkonstruktion in kN.
    pub last_unterbau: Option<f64>,
    /// Dicke des Moduls in Metern.
    pub dicke: Option<f64>,
    /// Das ganze Feld ist nicht prüfbar, zum Beispiel ohne Dach.
    pub fehler: Option<String>,
    /// Fehlende Angaben.
    pub offen: Vec<String>,
}
impl Feldstand {
    pub fn ungueltig(&self) -> usize {
        self.plaetze.len() - self.anzahl
    }
    pub fn last(&self) -> Option<f64> {
        Some(self.last_module? + self.last_unterbau?)
    }
    /// Gründe ungültiger Module mit Anzahl, häufige zuerst.
    pub fn gruende(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        for g in self.plaetze.iter().filter_map(|p| p.grund.as_ref()) {
            match out.iter_mut().find(|x| x.0 == *g) {
                Some(x) => x.1 += 1,
                None => out.push((g.clone(), 1)),
            }
        }
        out.sort_by(|a, b| b.1.cmp(&a.1));
        out
    }
    /// Zustand in einem Satz, `None` ohne Befund.
    pub fn meldung(&self) -> Option<String> {
        if let Some(f) = &self.fehler {
            return Some(format!("{}: {f}", self.name));
        }
        let gruende = self.gruende();
        let (erster, _) = gruende.first()?;
        let mehr = match gruende.len() - 1 {
            0 => String::new(),
            1 => " und ein weiterer Grund".into(),
            n => format!(" und {n} weitere Gründe"),
        };
        Some(format!("{}: {} von {} Modulen ungültig, {erster}{mehr}", self.name, self.ungueltig(), self.plaetze.len()))
    }
    pub fn richtung(&self) -> String {
        let plan = format!("{}° im Plan", zahl(self.plan, 0));
        match self.azimut {
            Some(a) => format!("{} ({}°)", himmelsrichtung(a), zahl(a, 0)),
            None => format!("{plan}, Himmelsrichtung offen"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Auswertung {
    pub felder: Vec<Feldstand>,
}
impl Auswertung {
    pub fn module(&self, art: Art) -> usize {
        self.felder.iter().filter(|f| f.art == art).map(|f| f.anzahl).sum()
    }
    pub fn ungueltig(&self) -> usize {
        self.felder.iter().map(Feldstand::ungueltig).sum()
    }
    pub fn modulflaeche(&self) -> f64 {
        self.felder.iter().map(|f| f.modulflaeche).sum()
    }
    /// Leistung aller PV-Felder. Fehlt, sobald eine Modulleistung fehlt.
    pub fn leistung(&self) -> Option<f64> {
        let pv: Vec<_> = self.felder.iter().filter(|f| f.art == Art::Photovoltaik).collect();
        if pv.is_empty() {
            return None;
        }
        pv.iter().map(|f| f.leistung).sum()
    }
}

/// Himmelsrichtung zum Azimut ab Nord im Uhrzeigersinn.
pub(super) fn himmelsrichtung(a: f64) -> &'static str {
    const N: [&str; 8] = ["Nord", "Nordost", "Ost", "Südost", "Süd", "Südwest", "West", "Nordwest"];
    N[(a / 45.).round().rem_euclid(8.) as usize]
}

/// Prüft alle Felder am aktuellen Dach. Ein späteres Feld weicht einem
/// früheren, deshalb trägt das spätere die Meldung.
pub(crate) fn auswerten(b: &Book) -> Auswertung {
    let nord = b.analysis.nordwinkel();
    let mut out: Vec<Feldstand> = Vec::with_capacity(b.solar.felder.len());
    for f in &b.solar.felder {
        let mut x = leer(b, f);
        if let Err(e) = pruefen(b, f, nord, &out, &mut x) {
            x.fehler = Some(e);
        }
        out.push(x);
    }
    Auswertung { felder: out }
}

fn leer(b: &Book, f: &Feld) -> Feldstand {
    let m = b.solar.modul(&f.angabe.modul);
    let d = daecher(b).iter().find(|d| d.id == f.angabe.dach);
    Feldstand {
        id: f.id.clone(),
        name: f.name.clone(),
        art: m.map_or(Art::default(), |m| m.art),
        dach: f.angabe.dach.clone(),
        dachname: d.map_or("Dach fehlt".into(), |d| d.name.clone()),
        modul: m.map_or("Modul fehlt".into(), |m| m.name.clone()),
        ebene: d.and_then(|d| wand::ebene_von(b, d)),
        plaetze: Vec::new(),
        anzahl: 0,
        modulflaeche: 0.,
        belegt: 0.,
        neigung: 0.,
        plan: 0.,
        azimut: None,
        reihen: None,
        leistung: None,
        last_module: None,
        last_unterbau: None,
        dicke: m.and_then(|m| m.dicke).map(|d| d / 1000.),
        fehler: None,
        offen: Vec::new(),
    }
}

fn pruefen(b: &Book, f: &Feld, nord: Option<f64>, vorher: &[Feldstand], x: &mut Feldstand) -> R<()> {
    let a = &f.angabe;
    let m = b.solar.modul(&a.modul).ok_or("Das Modul fehlt.")?;
    let r = Raster::neu(b, dach(b, &a.dach)?, a, m)?;
    let fremd: Vec<_> = vorher.iter().filter(|v| v.dach == a.dach).collect();
    for p in &f.plaetze {
        let k = r.kasten(f.ursprung, *p);
        let ecken = r.g.kreuz.ecken(k);
        let grund = r.g.grund(k).or_else(|| {
            let v = fremd.iter().find(|v| v.plaetze.iter().any(|q| ueberdeckt(&ecken, &q.ecken)))?;
            Some(format!("überdeckt {}", v.name))
        });
        x.plaetze.push(Platz { platz: *p, hoehen: r.hoehen(&ecken), ecken, grund });
    }
    // BIM-23: Über einer Begrünung steht das ganze Feld auf deren Oberkante.
    let gruen = crate::gruendach::hoehe_unter(b, &a.dach, x.plaetze.iter().map(|p| &p.ecken));
    for p in &mut x.plaetze {
        p.hoehen = p.hoehen.map(|h| h + gruen);
    }
    x.anzahl = x.plaetze.iter().filter(|p| p.grund.is_none()).count();
    let n = x.anzahl as f64;
    x.modulflaeche = n * m.flaeche();
    x.belegt = n * r.mass.0 * r.mass.1;
    x.reihen = r.reihen;
    (x.neigung, x.plan) = match a.aufstellung {
        Aufstellung::Dachparallel {} => (r.g.neigung, planwinkel(r.g.gefaelle)),
        Aufstellung::Aufgestaendert { neigung, ausrichtung, .. } => (neigung, ausrichtung.rem_euclid(360.)),
    };
    x.azimut = nord.map(|n| (x.plan - n).rem_euclid(360.));
    x.leistung = m.leistung.map(|l| n * l / 1000.);
    x.last_module = m.masse.map(|m| n * m * G / 1000.);
    x.last_unterbau = a.unterbau.as_ref().map(|u| n * u.wert * G / 1000.);
    let mut offen = |fehlt: bool, t: &str| {
        if fehlt {
            x.offen.push(t.into());
        }
    };
    offen(m.art == Art::Photovoltaik && m.leistung.is_none(), "Modulleistung fehlt, installierte Leistung offen");
    offen(m.masse.is_none(), "Modulmasse fehlt, Eigenlast offen");
    offen(a.unterbau.is_none(), "Masse der Unterkonstruktion fehlt, Eigenlast unvollständig");
    offen(a.brandschutz.is_none(), "Brandschutzabstand nicht belegt");
    offen(nord.is_none(), "Nordrichtung nicht belegt, Himmelsrichtung offen");
    Ok(())
}

/// Hinweis für eine Dachänderung: welche Felder danach nicht mehr passen.
/// Leer, wenn alles passt oder sich nichts verschlechtert hat.
pub(crate) fn pruefhinweis(alt: &Book, neu: &Book) -> String {
    if neu.solar.is_empty() {
        return String::new();
    }
    let vorher = auswerten(alt);
    let mut s = String::new();
    for f in auswerten(neu).felder {
        let gleich = vorher
            .felder
            .iter()
            .any(|v| v.id == f.id && v.fehler == f.fehler && v.gruende() == f.gruende());
        if gleich {
            continue;
        }
        if let Some(m) = f.meldung() {
            s += &format!(" · Solaranlage prüfen: {m}");
        }
    }
    s
}
