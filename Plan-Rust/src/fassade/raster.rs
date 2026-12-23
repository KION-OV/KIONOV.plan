//! Raster der Fassade: Spalten und Reihen, Platten oder Füllungen je Feld.
//! Jede Zelle wird an Wandkopf und Öffnungen beschnitten. Zerfällt sie dabei,
//! ist jeder Teil ein eigenes Stück mit eigenem Zuschnitt.
use super::geometrie::{lauf, Feld, Lauf, Loch, EPS};
use super::staebe::Stab;
use super::*;
use crate::ausbau::geometrie::{abziehen, aus_kontur, inhalt, raender, schneiden, Flaeche};
use crate::detail::Book;
use crate::kern::{Doc, Pt};

/// Kleinere Reste entstehen nur aus Rundung und werden nicht ausgegeben.
pub(crate) const REST: f64 = 0.001;
/// Obergrenze je Fassade, damit ein Eingabefehler die Ansicht nicht anhält.
pub(crate) const MAX_ZELLEN: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Form {
    /// Regelmaß des Rasters ohne Zuschnitt.
    Ganz,
    /// Rechteckig, aber schmaler oder niedriger als das Regelmaß.
    Passstueck,
    /// Rechtwinklig ausgeklinkt oder mit Ausschnitt.
    Ausgeklinkt,
    /// Mit schräger Kante am Wandkopf.
    Schraeg,
}
impl Form {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ganz => "ganze Platte",
            Self::Passstueck => "Passstück",
            Self::Ausgeklinkt => "ausgeklinkt",
            Self::Schraeg => "schräg geschnitten",
        }
    }
}

/// Ein Zuschnitt. Die Fläche liegt in der Fassadenebene mit x = s und y = z.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stueck {
    pub ebene: usize,
    pub spalte: usize,
    pub zeile: usize,
    pub form: Form,
    /// Umschließendes Rechteck.
    pub x: [f64; 2],
    pub z: [f64; 2],
    pub flaeche: Flaeche,
    /// Fläche ohne Ausschnitte in m².
    pub inhalt: f64,
}
impl Stueck {
    pub fn mass(&self) -> [f64; 2] {
        [self.x[1] - self.x[0], self.z[1] - self.z[0]]
    }
}

/// Reihe mit dem Geschoss, in dem ihre Unterkante liegt, und dem Regelmaß.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reihe {
    pub ebene: usize,
    pub z: [f64; 2],
    pub regel: f64,
}

/// Vollständige Auswertung einer Fassade.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lage {
    pub lauf: Lauf,
    pub spalten: Vec<[f64; 2]>,
    pub reihen: Vec<Reihe>,
    pub stuecke: Vec<Stueck>,
    pub staebe: Vec<Stab>,
}
impl Lage {
    pub fn anzahl(&self, form: Form) -> usize {
        self.stuecke.iter().filter(|s| s.form == form).count()
    }
    pub fn flaeche(&self) -> f64 {
        self.stuecke.iter().map(|s| s.inhalt).sum()
    }
}

/// Teilt die Länge `l` in Felder mit der Fuge `f`. Liefert die Felder und ihr
/// Regelmaß. Bei fester Ausrichtung entstehen Passstücke nur am Rand.
pub(crate) fn teilung(l: f64, f: f64, modul: f64, a: Ausrichtung) -> (Vec<[f64; 2]>, f64) {
    let regel = modul - f;
    if l <= REST || regel <= REST {
        return (vec![], regel);
    }
    // Felder ab einem Startpunkt links des Rands, am Rand beschnitten.
    let ab = |start: f64| {
        let n = ((l - start) / modul).ceil().max(0.) as usize + 1;
        (0..n)
            .map(|k| start + k as f64 * modul)
            .map(|x| [x.max(0.), (x + regel).min(l)])
            .filter(|x| x[1] - x[0] > REST)
            .collect::<Vec<_>>()
    };
    match a {
        Ausrichtung::Gleich => {
            let n = ((l + f) / modul - 1e-9).ceil().max(1.);
            let p = (l + f) / n - f;
            ((0..n as usize).map(|k| k as f64 * (p + f)).map(|x| [x, x + p]).collect(), p)
        }
        Ausrichtung::Anfang => (ab(0.), regel),
        Ausrichtung::Ende => {
            let mut v: Vec<_> = ab(0.).into_iter().map(|[a, b]| [l - b, l - a]).collect();
            v.reverse();
            (v, regel)
        }
        Ausrichtung::Mitte => {
            // Fuge oder Platte auf der Mitte, je nachdem, was die breiteren
            // Randstücke ergibt.
            let zurueck = |erste: f64| erste - ((erste + regel) / modul).ceil().max(0.) * modul;
            let fuge = ab(zurueck((l + f) * 0.5));
            let platte = ab(zurueck((l - regel) * 0.5));
            let rand = |v: &Vec<[f64; 2]>| v.first().map_or(0., |x| x[1] - x[0]);
            (if rand(&fuge) >= rand(&platte) { fuge } else { platte }, regel)
        }
    }
}

/// Randprofile einer Pfosten-Riegel-Fassade nehmen den Rest hinter dem letzten
/// Feld auf, der schmaler als ein Profil ist.
fn schliessen(v: &mut [[f64; 2]], l: f64, f: f64) {
    if let Some(x) = v.first_mut().filter(|x| x[0] <= f + REST) {
        x[0] = 0.;
    }
    if let Some(x) = v.last_mut().filter(|x| l - x[1] <= f + REST) {
        x[1] = l;
    }
}

fn reihen(lauf: &Lauf, f: &Fassade) -> Vec<Reihe> {
    let fuge = f.typ.aufbau.fuge()[1];
    let pr = f.typ.aufbau.pfosten_riegel();
    let rand = if pr { fuge } else { 0. };
    let schraeg = lauf.schraeg();
    let mut out = Vec::new();
    let mut lege = |unten: f64, oben: f64, a: Ausrichtung, ebene: &dyn Fn(f64) -> usize| {
        let (mut v, regel) = teilung(oben - unten, fuge, f.raster[1], a);
        if pr {
            schliessen(&mut v, oben - unten, fuge);
        }
        out.extend(v.into_iter().map(|[a, b]| Reihe { ebene: ebene(unten + a), z: [unten + a, unten + b], regel }));
    };
    match f.hoehenbezug {
        Hoehenbezug::Durchlaufend => {
            let unten = lauf.felder.first().map_or(0., |f| f.unten) + rand;
            let oben = lauf.felder.iter().map(|f| f.oben).fold(f64::MIN, f64::max) - rand;
            lege(unten, oben, Ausrichtung::Anfang, &|z| {
                lauf.felder.iter().rev().find(|f| f.unten <= z + EPS).or(lauf.felder.first()).map_or(0, |f| f.ebene)
            });
        }
        Hoehenbezug::Geschoss => {
            for (i, feld) in lauf.felder.iter().enumerate() {
                let folgt = lauf.felder.get(i + 1).filter(|n| n.ebene == feld.ebene + 1);
                let davor = i > 0 && lauf.felder[i - 1].ebene + 1 == feld.ebene;
                let unten = feld.unten + if davor { 0. } else { rand };
                let oben = match folgt {
                    Some(n) => (feld.oben - rand).min(n.unten - fuge),
                    None => feld.oben - rand,
                };
                // Unter einem schrägen Kopf bleibt das Rastermaß von unten
                // erhalten, erst die Kopfreihe wird geschnitten.
                let a = if schraeg && feld.strecken.iter().any(|s| (s.oben[0] - s.oben[1]).abs() > EPS) {
                    Ausrichtung::Anfang
                } else {
                    Ausrichtung::Gleich
                };
                lege(unten, oben, a, &|_| feld.ebene);
            }
        }
    }
    out
}

fn viereck(x: [f64; 2], z: [f64; 2]) -> Flaeche {
    aus_kontur(&[Pt::new(x[0], z[0]), Pt::new(x[1], z[0]), Pt::new(x[1], z[1]), Pt::new(x[0], z[1])])
}

/// Zelle liegt vollständig vor einer einzigen Wand.
fn frei(felder: &[Feld], x: [f64; 2], z: [f64; 2]) -> bool {
    felder.iter().any(|f| {
        f.unten <= z[0] + EPS
            && f.strecken
                .iter()
                .any(|s| s.von <= x[0] + EPS && s.bis >= x[1] - EPS && s.oben_bei(x[0]).min(s.oben_bei(x[1])) >= z[1] - EPS)
    })
}

/// Wandflächen im Bereich der Zelle.
fn feldflaeche(felder: &[Feld], x: [f64; 2]) -> Flaeche {
    let mut out = Vec::new();
    for f in felder {
        for s in f.strecken.iter().filter(|s| s.von < x[1] - EPS && s.bis > x[0] + EPS) {
            // Ein Kopf, der unter die Unterkante fällt, endet dort spitz.
            let [a, b] = s.oben;
            let mut k = vec![Pt::new(s.von, f.unten), Pt::new(s.bis, f.unten)];
            let null = |a: f64, b: f64| s.von + (s.bis - s.von) * (f.unten - a) / (b - a);
            if a > f.unten && b > f.unten {
                k.extend([Pt::new(s.bis, b), Pt::new(s.von, a)]);
            } else if b > f.unten {
                k[0].x = null(a, b);
                k.push(Pt::new(s.bis, b));
            } else {
                k[1].x = null(a, b);
                k.push(Pt::new(s.von, a));
            }
            out.extend(aus_kontur(&k));
        }
    }
    out
}

fn form(flaeche: &Flaeche, mass: [f64; 2], inhalt: f64, regel: [f64; 2]) -> Form {
    if raender(flaeche).iter().any(|(a, b)| (a.x - b.x).abs() > 1e-5 && (a.y - b.y).abs() > 1e-5) {
        Form::Schraeg
    } else if (mass[0] * mass[1] - inhalt).abs() > 1e-6 {
        Form::Ausgeklinkt
    } else if (mass[0] - regel[0]).abs() < 5e-4 && (mass[1] - regel[1]).abs() < 5e-4 {
        Form::Ganz
    } else {
        Form::Passstueck
    }
}

/// Zerlegt eine Zelle an Wandkopf und Öffnungen.
fn zelle(lauf: &Lauf, loecher: &[Loch], x: [f64; 2], z: [f64; 2]) -> Flaeche {
    let mut out = viereck(x, z);
    if !frei(&lauf.felder, x, z) {
        out = schneiden(&out, &feldflaeche(&lauf.felder, x));
    }
    let schnitt: Flaeche = loecher
        .iter()
        .filter(|l| l.x[0] < x[1] - EPS && l.x[1] > x[0] + EPS && l.z[0] < z[1] - EPS && l.z[1] > z[0] + EPS)
        .flat_map(|l| viereck(l.x, l.z))
        .collect();
    if out.is_empty() || schnitt.is_empty() {
        return out;
    }
    abziehen(&out, &schnitt)
}

/// Berechnet Feld, Raster, Stücke und Profile einer Fassade aus dem Modell.
pub(crate) fn berechnen(doc: &Doc, book: &Book, f: &Fassade) -> R<Lage> {
    f.pruefe()?;
    let lauf = lauf(doc, book, f)?;
    let fuge = f.typ.aufbau.fuge();
    let pr = f.typ.aufbau.pfosten_riegel();
    if pr {
        if lauf.schraeg() {
            return Err("Pfosten und Riegel unter einem schrägen Wandkopf sind noch nicht möglich.".into());
        }
        let voll = |f: &Feld| {
            f.strecken.first().is_some_and(|s| s.von <= lauf.von + EPS)
                && f.strecken.last().is_some_and(|s| s.bis >= lauf.bis - EPS)
                && f.strecken.windows(2).all(|w| (w[1].von - w[0].bis).abs() <= EPS)
                && f.strecken.iter().all(|s| (s.oben[0] - f.oben).abs() <= EPS)
        };
        if !lauf.felder.iter().all(voll) || lauf.felder.windows(2).any(|w| w[0].ebene + 1 != w[1].ebene) {
            return Err(
                "Eine Pfosten-Riegel-Fassade braucht in jedem Geschoss über die ganze Länge gleich hohe, bündige Wände.".into()
            );
        }
    }
    let rand = if pr { fuge[0] } else { 0. };
    let (mut spalten, breite) = teilung(lauf.laenge() - 2. * rand, fuge[0], f.raster[0], f.ausrichtung);
    if pr {
        schliessen(&mut spalten, lauf.laenge() - 2. * rand, fuge[0]);
    }
    for s in &mut spalten {
        *s = s.map(|x| x + lauf.von + rand);
    }
    let reihen = reihen(&lauf, f);
    if spalten.len().saturating_mul(reihen.len()) > MAX_ZELLEN {
        return Err(format!("Das Raster ergibt mehr als {MAX_ZELLEN} Felder. Rastermaß vergrößern oder die Fassade teilen."));
    }
    // Um Öffnungen liegt bei Pfosten und Riegeln zusätzlich ein Rahmen.
    let loecher: Vec<Loch> = lauf.loecher.iter().map(|l| if pr { l.groesser(fuge[0], fuge[1]) } else { *l }).collect();
    let mut stuecke = Vec::new();
    for (zeile, r) in reihen.iter().enumerate() {
        for (spalte, x) in spalten.iter().enumerate() {
            for shape in zelle(&lauf, &loecher, *x, r.z) {
                let (mut bx, mut bz) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
                for p in shape.iter().flatten() {
                    bx = [bx[0].min(p[0]), bx[1].max(p[0])];
                    bz = [bz[0].min(p[1]), bz[1].max(p[1])];
                }
                let mass = [bx[1] - bx[0], bz[1] - bz[0]];
                if mass[0] <= REST || mass[1] <= REST {
                    continue;
                }
                let flaeche: Flaeche = vec![shape];
                let inhalt = inhalt(&flaeche);
                stuecke.push(Stueck {
                    ebene: r.ebene,
                    spalte,
                    zeile,
                    form: form(&flaeche, mass, inhalt, [breite, r.regel]),
                    x: bx,
                    z: bz,
                    flaeche,
                    inhalt,
                });
            }
        }
    }
    let staebe = staebe::berechnen(&lauf, f, &spalten, &reihen);
    Ok(Lage { lauf, spalten, reihen, stuecke, staebe })
}
