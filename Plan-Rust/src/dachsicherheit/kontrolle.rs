//! Geometrische Kontrolle am aktuellen Dach: Randabstand, erreichbare
//! Bereiche, offene Dachränder, unterbrochene Wartungswege und die Lage der
//! Schneefänge. Kein Nachweis und keine Bemessung.
use super::flaeche::*;
use super::*;
use crate::baukoerper::dach::{daecher, innen, signed, wand, Dach, Kante};
use crate::detail::Book;
use crate::kern::{Doc, Kind};
use crate::platte::strecken;

/// Prüfstellen am Dachrand. Die Grenzen je Anschlagpunkt werden danach genau
/// bestimmt.
const SCHRITT: f64 = 0.1;
/// Strahlen für den erreichbaren Bereich.
const STRAHLEN: usize = 180;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stufe {
    /// Die Lage passt nicht zum Dach oder zu den Grenzwerten.
    Mangel,
    /// Eine Angabe fehlt.
    Offen,
    Hinweis,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Befund {
    pub stufe: Stufe,
    pub text: String,
    pub bauteil: Option<String>,
}

/// Dachrand mit den Abschnitten, die nichts abdeckt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Randstand {
    pub a: Pt,
    pub b: Pt,
    pub name: &'static str,
    pub laenge: f64,
    /// Durch Geländer, Attika und vom Seil aus abgedeckt. Überschneidungen
    /// zählen mehrfach.
    pub gelaender: f64,
    pub attika: f64,
    pub seil: f64,
    /// Anfang, Ende und wahre Länge.
    pub offen: Vec<(Pt, Pt, f64)>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Punktstand {
    pub id: String,
    pub name: String,
    pub ort: Pt,
    /// Liegt frei auf der Dachhaut.
    pub gueltig: bool,
    pub randabstand: Option<f64>,
    /// Vom Punkt aus erreichbar, ohne Seillänge leer.
    pub bereich: Vec<Pt>,
    /// Grundfläche des Bereichs in m².
    pub flaeche: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Seilstand {
    pub id: String,
    pub name: String,
    pub ecken: Vec<Pt>,
    pub laenge: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gelaenderstand {
    pub id: String,
    pub name: String,
    pub hoehe: f64,
    pub strecken: Vec<Strecke>,
    pub laenge: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Unterbrechung {
    pub von: Pt,
    pub bis: Pt,
    pub laenge: f64,
    pub grund: String,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wegstand {
    pub id: String,
    pub name: String,
    pub breite: f64,
    pub laenge: f64,
    /// Band je Wegstück, an Knicken um die halbe Breite verlängert.
    pub baender: Vec<[Pt; 4]>,
    pub unterbrechungen: Vec<Unterbrechung>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fangstand {
    pub id: String,
    pub name: String,
    pub von: Pt,
    pub bis: Pt,
    pub laenge: f64,
    /// Zur Traufe, in der Dachfläche gemessen.
    pub abstand: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Dachstand {
    pub id: String,
    pub name: String,
    pub ebene: Option<usize>,
    /// Das Dach fehlt oder hat keine Fläche.
    pub fehler: Option<String>,
    pub rand: Vec<Randstand>,
    /// Es gibt Anschlagpunkte, ein Seilsystem oder ein Geländer.
    pub sichert: bool,
    /// Der Dachrand ist vollständig bewertet. Ohne Seillänge bleibt er offen.
    pub geprueft: bool,
    pub punkte: Vec<Punktstand>,
    pub seile: Vec<Seilstand>,
    pub gelaender: Vec<Gelaenderstand>,
    pub wege: Vec<Wegstand>,
    pub faenge: Vec<Fangstand>,
    pub befunde: Vec<Befund>,
}
impl Dachstand {
    pub fn maengel(&self) -> usize {
        self.fehler.is_some() as usize + self.befunde.iter().filter(|b| b.stufe == Stufe::Mangel).count()
    }
    pub fn randlaenge(&self) -> f64 {
        self.rand.iter().map(|r| r.laenge).sum()
    }
    pub fn rand_offen(&self) -> f64 {
        self.rand.iter().flat_map(|r| &r.offen).map(|o| o.2).sum()
    }
    /// Nicht abgedeckter Dachrand, solange nichts fehlt.
    pub fn luecke(&self) -> Option<f64> {
        self.geprueft.then(|| self.rand_offen())
    }
    fn melden(&mut self, stufe: Stufe, bauteil: Option<&str>, text: String) {
        self.befunde.push(Befund { stufe, text, bauteil: bauteil.map(str::to_owned) });
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Auswertung {
    /// Nur Dächer mit Angaben zur Dachsicherheit.
    pub daecher: Vec<Dachstand>,
}
impl Auswertung {
    pub fn maengel(&self) -> usize {
        self.daecher.iter().map(Dachstand::maengel).sum()
    }
    pub fn dach(&self, id: &str) -> Option<&Dachstand> {
        self.daecher.iter().find(|d| d.id == id)
    }
}

pub(crate) fn auswerten(doc: &Doc, b: &Book) -> Auswertung {
    let s = &b.dachsicherheit;
    if s.is_empty() {
        return Auswertung::default();
    }
    let mut ids: Vec<&str> = Vec::new();
    for id in s.vorgaben.iter().map(|v| v.dach.as_str()).chain(s.bauteile.iter().map(|b| b.dach.as_str())) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let module = module(b);
    let stand = |id: &str| {
        let d = daecher(b).iter().find(|d| d.id == id);
        let mut x = Dachstand {
            id: id.into(),
            name: d.map_or("Dach fehlt".into(), |d| d.name.clone()),
            ebene: d.and_then(|d| wand::ebene_von(b, d)),
            ..Default::default()
        };
        let ergebnis = d.ok_or("Das Dach fehlt.".to_owned()).and_then(|d| pruefen(doc, b, d, &module, &mut x));
        x.fehler = ergebnis.err();
        x.befunde.sort_by_key(|b| b.stufe);
        x
    };
    Auswertung { daecher: ids.into_iter().map(stand).collect() }
}

/// Solarmodule je Dach mit dem Namen ihres Felds. Nur gelesen.
pub(super) struct Modul {
    pub dach: String,
    pub feld: String,
    pub ecken: [Pt; 4],
}
pub(super) fn module(b: &Book) -> Vec<Modul> {
    if b.solar.felder.is_empty() {
        return Vec::new();
    }
    let felder = crate::solar::auswerten(b).felder;
    felder
        .iter()
        .flat_map(|f| {
            let modul = |ecken| Modul { dach: f.dach.clone(), feld: f.name.clone(), ecken };
            f.plaetze.iter().map(move |p| modul(p.ecken))
        })
        .collect()
}

/// Wovon aus eine Person gesichert arbeitet.
enum Quelle {
    Punkt(Pt),
    Seil(Vec<Pt>),
}
impl Quelle {
    /// Abstand im Grundriss, nie größer als der wahre Weg.
    fn mindestens(&self, r: &Rand) -> f64 {
        let punkte = match self {
            Self::Punkt(p) => std::slice::from_ref(p),
            Self::Seil(v) => v,
        };
        let zum_rand = punkte.iter().map(|p| abstand_plan(*p, r.a, r.b)).fold(f64::MAX, f64::min);
        let vom_seil = punkte
            .windows(2)
            .flat_map(|w| [abstand_plan(r.a, w[0], w[1]), abstand_plan(r.b, w[0], w[1])])
            .fold(f64::MAX, f64::min);
        // Zwei Strecken, die sich kreuzen, gibt es zwischen Seil und Rand nicht.
        zum_rand.min(vom_seil)
    }
    fn erreicht(&self, h: &Haut, q: Pt, l: f64) -> bool {
        let nah = |p: Pt| p.dist(q) <= l + 1e-9 && h.weg(p, q).is_some_and(|w| w <= l + 1e-9);
        match self {
            Self::Punkt(p) => nah(*p),
            // Die nächste Stelle des Seils im Raum und beide Enden.
            Self::Seil(v) => v.windows(2).any(|w| {
                let (Some(a), Some(b), Some(z)) = (h.raum(w[0]), h.raum(w[1]), h.raum(q)) else { return false };
                let sk = |x: [f64; 3], y: [f64; 3]| -> f64 { (0..3).map(|i| (x[i] - a[i]) * (y[i] - a[i])).sum() };
                let t = (sk(z, b) / sk(b, b).max(1e-18)).clamp(0., 1.);
                nah(w[0] + (w[1] - w[0]) * t) || nah(w[0]) || nah(w[1])
            }),
        }
    }
}

/// Bereiche von 0 bis `l`, in denen `test` gilt. Die Grenzen sind auf weit
/// unter einem Millimeter bestimmt.
fn bereiche(l: f64, test: impl Fn(f64) -> bool) -> Vec<(f64, f64)> {
    let n = (l / SCHRITT).ceil().max(1.) as usize;
    let t = |i: usize| l * i as f64 / n as f64;
    let grenze = |mut ja: f64, mut nein: f64| {
        for _ in 0..40 {
            let m = (ja + nein) * 0.5;
            if test(m) {
                ja = m;
            } else {
                nein = m;
            }
        }
        ja
    };
    let mut out = Vec::new();
    let mut start: Option<f64> = None;
    let mut vorher = false;
    for i in 0..=n {
        let gut = test(t(i));
        if gut && !vorher {
            start = Some(if i == 0 { 0. } else { grenze(t(i), t(i - 1)) });
        }
        if !gut && vorher {
            out.push((start.take().unwrap_or(0.), grenze(t(i - 1), t(i))));
        }
        vorher = gut;
    }
    if let Some(s) = start {
        out.push((s, l));
    }
    out
}

/// Teil der Strecke p → q, den ein konvexes Vieleck im Band mit halber Breite
/// `h` versperrt.
fn versperrt(ring: &[Pt], p: Pt, q: Pt, h: f64) -> Option<(f64, f64)> {
    let u = richtung(p, q);
    let lokal: Vec<(f64, f64)> = ring.iter().map(|x| (dot(*x - p, u), cross(u, *x - p))).collect();
    let mut x = Vec::new();
    for (i, a) in lokal.iter().enumerate() {
        let b = lokal[(i + 1) % lokal.len()];
        if a.1.abs() <= h {
            x.push(a.0);
        }
        for rand in [-h, h] {
            if (a.1 - rand) * (b.1 - rand) < 0. {
                x.push(a.0 + (b.0 - a.0) * (rand - a.1) / (b.1 - a.1));
            }
        }
    }
    let lo = x.iter().copied().fold(f64::MAX, f64::min).max(0.);
    let hi = x.iter().copied().fold(f64::MIN, f64::max).min(p.dist(q));
    (hi - lo > 1e-6).then_some((lo, hi))
}

/// Halbe Breite eines Wegs im Grundriss an dieser Stelle.
fn halbe(h: &Haut, p: Pt, q: Pt, breite: f64) -> f64 {
    let u = richtung(p, q);
    let g = h.flaeche_an((p + q) * 0.5).map_or(0., |f| dot(f.ebene.steigung(), Pt::new(-u.y, u.x)));
    breite * 0.5 / 1f64.hypot(g)
}
/// Bänder eines Wegs. An Knicken laufen sie weiter, damit die Ecke zählt.
pub(super) fn baender(h: &Haut, punkte: &[Pt], breite: f64) -> Vec<[Pt; 4]> {
    let n = punkte.len();
    punkte
        .windows(2)
        .enumerate()
        .map(|(i, w)| {
            let (u, b) = (richtung(w[0], w[1]), halbe(h, w[0], w[1], breite));
            let q = Pt::new(-u.y, u.x) * b;
            let p0 = if i > 0 { w[0] - u * b } else { w[0] };
            let p1 = if i + 2 < n { w[1] + u * b } else { w[1] };
            [p0 - q, p1 - q, p1 + q, p0 + q]
        })
        .collect()
}

/// Unterbrechungen eines Wegstücks: Dachrand, Gauben, Dacheinbauten und
/// Solarmodule.
fn unterbrechungen(h: &Haut, module: &[&Modul], p: Pt, q: Pt, breite: f64) -> Vec<Unterbrechung> {
    let l = p.dist(q);
    let u = richtung(p, q);
    // Ein Weg genau am Hindernis entlang ist frei.
    let b = halbe(h, p, q, breite) - 1e-6;
    let quer = Pt::new(-u.y, u.x);
    let mut stellen: Vec<(f64, f64, String)> = Vec::new();
    for seite in [-b, 0., b] {
        let (a, e) = (p + quer * seite, q + quer * seite);
        let auf = h.f.iter().flat_map(|f| strecken(&f.ring, a, e)).collect();
        stellen.extend(luecken(0., l, auf).into_iter().map(|(x, y)| (x, y, "außerhalb der Dachfläche".to_owned())));
    }
    for (ring, art) in &h.gauben {
        stellen.extend(versperrt(ring, p, q, b).map(|(x, y)| (x, y, art.to_string())));
    }
    for (ring, name) in &h.einbauten {
        stellen.extend(versperrt(ring, p, q, b).map(|(x, y)| (x, y, name.clone())));
    }
    for m in module {
        stellen.extend(versperrt(&m.ecken, p, q, b).map(|(x, y)| (x, y, format!("Solarmodule {}", m.feld))));
    }
    stellen.sort_by(|a, b| a.2.cmp(&b.2).then(a.0.total_cmp(&b.0)));
    // Zwischen zwei Hindernissen derselben Art muss der Weg so lang sein wie
    // er breit ist, sonst zählt die Lücke zur Unterbrechung.
    let mut ganz: Vec<(f64, f64, String)> = Vec::new();
    for s in stellen {
        match ganz.last_mut() {
            Some(x) if x.2 == s.2 && s.0 <= x.1 + breite => x.1 = x.1.max(s.1),
            _ => ganz.push(s),
        }
    }
    let wahr = |x: f64, y: f64| {
        let (a, e) = (p + u * x, p + u * y);
        let g = h.flaeche_an((a + e) * 0.5).map_or(0., |f| dot(f.ebene.steigung(), u));
        (y - x) * 1f64.hypot(g)
    };
    ganz.into_iter()
        .map(|(x, y, grund)| Unterbrechung { von: p + u * x, bis: p + u * y, laenge: wahr(x, y), grund })
        .collect()
}

/// Länge eines Wegstücks. Wo es das Dach verlässt, zählt der Grundriss.
fn weglaenge(h: &Haut, p: Pt, q: Pt) -> f64 {
    if let Some(l) = h.weg(p, q) {
        return l;
    }
    let u = richtung(p, q);
    let auf: f64 = h
        .f
        .iter()
        .flat_map(|f| strecken(&f.ring, p, q).into_iter().map(move |s| (s, dot(f.ebene.steigung(), u))))
        .map(|((x, y), g)| (y - x) * (1f64.hypot(g) - 1.))
        .sum();
    p.dist(q) + auf
}

/// Länge am Dachrand und Länge daneben. Reste bis 2 cm zählen nicht.
pub(super) fn am_rand(h: &Haut, s: &Strecke) -> (f64, f64) {
    let (mut auf, mut plan) = (0., 0.);
    for r in &h.rand {
        if let Some((u, v)) = r.anteil(s.von, s.bis) {
            plan += v - u;
            auf += (v - u) * r.laenge() / r.plan();
        }
    }
    let fehlt = s.von.dist(s.bis) - plan;
    (auf, if fehlt > 2. * TOLERANZ { fehlt } else { 0. })
}

/// Was einen Anschlagpunkt an dieser Stelle stört.
pub(super) fn hindernis(h: &Haut, module: &[&Modul], p: Pt, frei: Option<f64>) -> Option<String> {
    if let Some(m) = module.iter().find(|m| innen(&m.ecken, p)) {
        return Some(format!("liegt unter einem Modul von {}", m.feld));
    }
    let (frei, raum) = (frei?, h.raum(p)?);
    let nah = |m: &&&Modul| {
        let e = m.ecken.map(|q| h.raum(q));
        (0..4).any(|i| matches!((e[i], e[(i + 1) % 4]), (Some(a), Some(b)) if abstand(raum, a, b) < frei - 1e-6))
    };
    let m = module.iter().find(nah)?;
    Some(format!("hat im Freiraum von {} ein Modul von {}", meter(frei), m.feld))
}

fn meter(v: f64) -> String {
    format!("{} m", zahl(v, 2))
}

fn pruefen(doc: &Doc, b: &Book, d: &Dach, module: &[Modul], x: &mut Dachstand) -> R<()> {
    let s = &b.dachsicherheit;
    let h = Haut::mit_einbauten(b, d)?;
    let grenze = |g: Grenze| s.grenze(&d.id, g);
    let seil = grenze(Grenze::Seillaenge);
    let module: Vec<&Modul> = module.iter().filter(|m| m.dach == d.id).collect();
    let teile: Vec<&Bauteil> = s.bauteile.iter().filter(|t| t.dach == d.id).collect();
    x.sichert = teile.iter().any(|t| t.lage.sichert());

    for t in &teile {
        if let Lage::Anschlagpunkt { ort } = &t.lage {
            punkt(&h, &module, t, ort.ort, &grenze, x);
        }
    }
    let gueltig = |x: &Dachstand, id: &str| x.punkte.iter().find(|p| p.id == id).filter(|p| p.gueltig).map(|p| p.ort);
    let mut quellen: Vec<Quelle> = x.punkte.iter().filter(|p| p.gueltig).map(|p| Quelle::Punkt(p.ort)).collect();
    let mut gelaender: Vec<Strecke> = Vec::new();
    for t in &teile {
        match &t.lage {
            Lage::Anschlagpunkt { .. } => {}
            Lage::Seilsystem { punkte } => {
                let ecken: Vec<Pt> = punkte.iter().filter_map(|p| s.punkt(p)).collect();
                let frei = punkte.iter().all(|p| gueltig(x, p).is_some());
                let mut laenge = 0.;
                let mut quert = false;
                for w in ecken.windows(2) {
                    quert |= h.weg(w[0], w[1]).is_none();
                    if let (Some(a), Some(e)) = (h.raum(w[0]), h.raum(w[1])) {
                        laenge += abstand(a, e, e);
                    }
                }
                if !frei {
                    x.melden(Stufe::Mangel, Some(&t.id), format!("{}: Ein Anschlagpunkt des Seils liegt nicht frei auf dem Dach.", t.name));
                } else if quert {
                    x.melden(
                        Stufe::Mangel,
                        Some(&t.id),
                        format!("{}: Das Seil quert eine Gaube, einen Höhenversatz oder verlässt das Dach.", t.name),
                    );
                } else {
                    quellen.push(Quelle::Seil(ecken.clone()));
                }
                x.seile.push(Seilstand { id: t.id.clone(), name: t.name.clone(), ecken, laenge });
            }
            Lage::Gelaender { hoehe, strecken } => {
                let mut laenge = 0.;
                let mut daneben = 0.;
                for r in strecken {
                    let (auf, fehlt) = am_rand(&h, r);
                    laenge += auf + fehlt;
                    daneben += fehlt;
                }
                if daneben > 0. {
                    x.melden(
                        Stufe::Mangel,
                        Some(&t.id),
                        format!("{}: {} stehen nicht am Dachrand. Geländer neu anlegen.", t.name, meter(daneben)),
                    );
                }
                match grenze(Grenze::Umwehrung) {
                    Some(min) if *hoehe < min - 1e-9 => x.melden(
                        Stufe::Mangel,
                        Some(&t.id),
                        format!("{}: {} hoch, gefordert {}. Das Geländer zählt nicht als Umwehrung.", t.name, meter(*hoehe), meter(min)),
                    ),
                    _ => gelaender.extend(strecken),
                }
                x.gelaender.push(Gelaenderstand {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    hoehe: *hoehe,
                    strecken: strecken.clone(),
                    laenge,
                });
            }
            Lage::Wartungsweg { breite, punkte } => weg(&h, &module, t, *breite, punkte, x),
            Lage::Schneefang { von, bis } => fang(&h, &module, d, t, von, bis, x),
        }
    }
    raender(&h, d, &quellen, &gelaender, seil, grenze(Grenze::Umwehrung), x);
    offene_angaben(d, &grenze, x);
    if x.sichert && h.versatz > 0.01 {
        x.melden(Stufe::Offen, None, format!("Höhenversatz zwischen Dachteilen auf {} ist nicht bewertet.", meter(h.versatz)));
    }
    tueren(doc, b, d, &h, x);
    Ok(())
}

fn punkt(h: &Haut, module: &[&Modul], t: &Bauteil, p: Pt, grenze: &impl Fn(Grenze) -> Option<f64>, x: &mut Dachstand) {
    let id = Some(t.id.as_str());
    let mut neu = Punktstand {
        id: t.id.clone(),
        name: t.name.clone(),
        ort: p,
        gueltig: false,
        randabstand: None,
        bereich: Vec::new(),
        flaeche: 0.,
    };
    if h.raum(p).is_none() {
        x.melden(Stufe::Mangel, id, format!("{} liegt nicht auf dem Dach.", t.name));
        x.punkte.push(neu);
        return;
    }
    neu.randabstand = h.randabstand(p);
    if let (Some(ist), Some(soll)) = (neu.randabstand, grenze(Grenze::Randabstand)) {
        if ist < soll - 1e-6 {
            x.melden(Stufe::Mangel, id, format!("{}: {} zum Dachrand, gefordert {}.", t.name, meter(ist), meter(soll)));
        }
    }
    if let Some(g) = hindernis(h, module, p, grenze(Grenze::Freiraum)) {
        x.melden(Stufe::Mangel, id, format!("{} {g}.", t.name));
    }
    let gaube = h.gaube_an(p).map(|g| format!("der {g}"));
    let einbau = || h.einbauten.iter().find(|e| innen(&e.0, p)).map(|e| e.1.clone());
    if let Some(g) = gaube.or_else(einbau) {
        x.melden(Stufe::Mangel, id, format!("{} liegt auf {g}.", t.name));
    } else {
        neu.gueltig = true;
        if let Some(l) = grenze(Grenze::Seillaenge) {
            neu.bereich = (0..STRAHLEN)
                .map(|i| {
                    let w = std::f64::consts::TAU * i as f64 / STRAHLEN as f64;
                    let u = Pt::new(w.cos(), w.sin());
                    p + u * h.reichweite(p, u, l)
                })
                .collect();
            neu.flaeche = signed(&neu.bereich).abs();
        }
    }
    x.punkte.push(neu);
}

fn weg(h: &Haut, module: &[&Modul], t: &Bauteil, breite: f64, punkte: &[Ort], x: &mut Dachstand) {
    let achse: Vec<Pt> = punkte.iter().map(|p| p.ort).collect();
    let u: Vec<Unterbrechung> =
        achse.windows(2).flat_map(|w| unterbrechungen(h, module, w[0], w[1], breite)).collect();
    if !u.is_empty() {
        let mut gruende: Vec<&str> = Vec::new();
        for g in &u {
            if !gruende.contains(&g.grund.as_str()) {
                gruende.push(&g.grund);
            }
        }
        let zahl = if u.len() == 1 { "1 Unterbrechung".into() } else { format!("{} Unterbrechungen", u.len()) };
        let summe = meter(u.iter().map(|u| u.laenge).sum());
        x.melden(Stufe::Mangel, Some(&t.id), format!("{}: {zahl}, zusammen {summe} ({}).", t.name, gruende.join(", ")));
    }
    x.wege.push(Wegstand {
        id: t.id.clone(),
        name: t.name.clone(),
        breite,
        laenge: achse.windows(2).map(|w| weglaenge(h, w[0], w[1])).sum(),
        baender: baender(h, &achse, breite),
        unterbrechungen: u,
    });
}

fn fang(h: &Haut, module: &[&Modul], d: &Dach, t: &Bauteil, von: &Ort, bis: &Ort, x: &mut Dachstand) {
    let (p, q) = (von.ort, bis.ort);
    let mitte = (p + q) * 0.5;
    let mut neu = Fangstand { id: t.id.clone(), name: t.name.clone(), von: p, bis: q, laenge: p.dist(q), abstand: None };
    let grund = match h.flaeche_an(mitte) {
        None => Some("liegt nicht auf dem Dach".to_owned()),
        Some(f) => {
            neu.abstand = Rahmen::neu(d, &h.f, f.teil, f.kante).ok().map(|r| r.lokal(mitte).1);
            if f.neigung <= FLACH_BIS {
                Some("liegt auf einer flachen Dachfläche".into())
            } else if (f.ebene.at(p) - f.ebene.at(q)).abs() > TOLERANZ {
                Some("läuft nicht parallel zur Traufe".into())
            } else if h.f.iter().filter(|g| (g.teil, g.kante) == (f.teil, f.kante)).flat_map(|g| strecken(&g.ring, p, q)).map(|s| s.1 - s.0).sum::<f64>() < neu.laenge - 2. * TOLERANZ {
                Some("ragt über seine Dachfläche hinaus".into())
            } else if let Some(g) = h.gauben.iter().find(|g| strecken(&g.0, p, q).iter().any(|s| s.1 - s.0 > 1e-6)) {
                Some(format!("quert die {}", g.1))
            } else {
                let m = module.iter().find(|m| strecken(&m.ecken, p, q).iter().any(|s| s.1 - s.0 > 1e-6));
                m.map(|m| format!("quert Module von {}", m.feld))
            }
        }
    };
    if let Some(g) = grund {
        x.melden(Stufe::Mangel, Some(&t.id), format!("{} {g}.", t.name));
    }
    x.faenge.push(neu);
}

fn raender(
    h: &Haut,
    d: &Dach,
    quellen: &[Quelle],
    gelaender: &[Strecke],
    seil: Option<f64>,
    umwehrung: Option<f64>,
    x: &mut Dachstand,
) {
    let attika = d.attika_oben().zip(umwehrung);
    for r in &h.rand {
        let plan = r.plan();
        let wahr = r.laenge() / plan;
        let g: Vec<_> = gelaender.iter().filter_map(|s| r.anteil(s.von, s.bis)).collect();
        let a = attika.map_or(Vec::new(), |(oben, min)| bereiche(plan, |t| oben - r.hoehe(t) >= min - 1e-9));
        let mut s = Vec::new();
        if let Some(l) = seil {
            for q in quellen.iter().filter(|q| q.mindestens(r) <= l) {
                s.extend(bereiche(plan, |t| q.erreicht(h, r.punkt(t), l)));
            }
        }
        let summe = |v: &Vec<(f64, f64)>| vereinen(v.clone()).iter().map(|x| x.1 - x.0).sum::<f64>() * wahr;
        x.rand.push(Randstand {
            a: r.a,
            b: r.b,
            name: r.name,
            laenge: r.laenge(),
            gelaender: summe(&g),
            attika: summe(&a),
            seil: summe(&s),
            offen: luecken(0., plan, [g, a, s].concat())
                .into_iter()
                .map(|(u, v)| (r.punkt(u), r.punkt(v), (v - u) * wahr))
                .collect(),
        });
    }
    // Ohne Seillänge steht die offene Angabe da und kein Mangel.
    x.geprueft = x.sichert && (seil.is_some() || x.punkte.is_empty());
    let offen = x.rand_offen();
    if x.geprueft && offen > 0. {
        let n = x.rand.iter().map(|r| r.offen.len()).sum::<usize>();
        let was = if n == 1 { "1 Abschnitt".into() } else { format!("{n} Abschnitte") };
        let t = format!("Dachrand nicht abgedeckt: {was} mit zusammen {} von {}.", meter(offen), meter(x.randlaenge()));
        x.melden(Stufe::Mangel, None, t);
    }
}

fn offene_angaben(d: &Dach, grenze: &impl Fn(Grenze) -> Option<f64>, x: &mut Dachstand) {
    let mut offen = Vec::new();
    if !x.punkte.is_empty() {
        if grenze(Grenze::Randabstand).is_none() {
            offen.push("Randabstand der Anschlagpunkte ist nicht belegt.");
        }
        if grenze(Grenze::Seillaenge).is_none() {
            offen.push("Seillänge ist nicht belegt. Erreichbare Bereiche und Dachrand bleiben offen.");
        }
    }
    if grenze(Grenze::Umwehrung).is_none() {
        if !x.gelaender.is_empty() {
            offen.push("Mindesthöhe der Umwehrung ist nicht belegt. Das Geländer zählt ohne Prüfung der Höhe.");
        }
        if x.sichert && d.attika.is_some() {
            offen.push("Die Attika zählt erst mit belegter Mindesthöhe als Umwehrung.");
        }
    }
    for t in offen {
        x.melden(Stufe::Offen, None, t.into());
    }
}

/// Türen in der Außenwand unter einer geneigten Traufe, über denen kein
/// Schneefang liegt. Nur ein Hinweis.
fn tueren(doc: &Doc, b: &Book, d: &Dach, h: &Haut, x: &mut Dachstand) {
    let ebenen = b.house.as_ref().map_or(1, |x| x.levels.len()).min(x.ebene.map_or(usize::MAX, |i| i + 1));
    for (i, t) in d.teile.iter().enumerate().filter(|(_, t)| t.neigung > FLACH_BIS) {
        for k in (0..t.ring.len()).filter(|k| t.kanten[*k] == Kante::Traufe) {
            if !h.f.iter().any(|f| (f.teil, f.kante) == (i, k)) {
                continue;
            }
            let (a, u, m) = t.innen_normale(k);
            let lang = a.dist(t.ring[(k + 1) % t.ring.len()]);
            let faenge: Vec<(f64, f64)> = x
                .faenge
                .iter()
                .filter(|f| h.flaeche_an((f.von + f.bis) * 0.5).is_some_and(|f| (f.teil, t.basis(f.kante)) == (i, k)))
                .map(|f| (dot(f.von - a, u), dot(f.bis - a, u)))
                .map(|(p, q)| (p.min(q), p.max(q)))
                .collect();
            for ix in 0..ebenen {
                let plan = b.house.as_ref().map_or(doc, |x| x.doc(doc, ix));
                for z in plan.items.iter().filter(|z| z.kind == Kind::Door) {
                    let (p, q) = (dot(z.a - a, u), dot(z.b - a, u));
                    let (p, q) = (p.min(q), p.max(q));
                    let tief = dot((z.a + z.b) * 0.5 - a, m).abs();
                    let schraeg = cross(richtung(z.a, z.b), u).abs() > 0.02;
                    if schraeg || tief > z.thick + 0.05 || p < -0.05 || q > lang + 0.05 {
                        continue;
                    }
                    let ohne: f64 = luecken(p, q, faenge.clone()).iter().map(|l| l.1 - l.0).sum();
                    if ohne > TOLERANZ {
                        let ort = b.level_label(ix, 0, false);
                        let text = format!(
                            "Über der Tür #{} ({ort}) fehlt ein Schneefang auf {}. Nur ein Hinweis, der Bedarf ist fachlich zu klären.",
                            z.id,
                            meter(ohne)
                        );
                        x.melden(Stufe::Hinweis, None, text);
                    }
                }
            }
        }
    }
}
