//! PLN-14 · Geschnittene Geometrie für die Ausführungspläne.
//!
//! Der Ausführungsschnitt zeichnet mit eigenen Strichstärken und Schraffuren.
//! Was geschnitten ist, entscheidet weiter allein der Gebäudeschnitt: Seine
//! Zellen, Stufen und Körper kommen hier in Modellmetern heraus, Lage entlang
//! der Schnittlinie und Höhe über Projekt-Null.
pub(crate) use super::zellen::Art;
use super::*;

/// Zellen kommen aus einer Zeichnung mit einfacher Genauigkeit. Kanten, die
/// näher beieinanderliegen, sind dieselbe Kante.
const GLEICH: f64 = 5e-5;

/// Geschnittenes Stück einer Schicht.
#[derive(Clone, Debug)]
pub(crate) struct Schicht {
    pub x: [f64; 2],
    /// Oberkante an beiden Enden.
    pub oben: [f64; 2],
    pub unten: [f64; 2],
    pub art: Art,
    /// Name der Dachschicht aus dem Dachtyp.
    pub name: Option<&'static str>,
    pub wand: Option<u32>,
}

/// Fasst fast gleiche Werte zusammen, damit Nachbarn ohne Haarfuge aneinander
/// liegen.
struct Raster(Vec<f64>);
impl Raster {
    fn neu(mut w: Vec<f64>) -> Self {
        w.sort_by(f64::total_cmp);
        w.dedup_by(|a, b| (*a - *b).abs() < GLEICH);
        Self(w)
    }
    fn auf(&self, w: f64) -> f64 {
        let i = self.0.partition_point(|x| *x <= w);
        let nah = [i.checked_sub(1), Some(i)].into_iter().flatten().filter_map(|i| self.0.get(i));
        nah.min_by(|a, b| (**a - w).abs().total_cmp(&(**b - w).abs())).copied().unwrap_or(w)
    }
}

/// Alle geschnittenen Schichten des Gebäudes. Leer ohne Gebäude oder wenn die
/// Linie nichts trifft. `p` gehört zum aktiven Geschoss.
pub(crate) fn schichten(doc: &Doc, book: &Book, p: &Profil) -> Vec<Schicht> {
    let mut view = ModelView::default();
    let (bild, _) = drawing(doc, book, p, None, true, Some(&mut view));
    let k = f64::from(bild.units_per_mm) * 1000.;
    let Some(null) = bild.nullpunkt.filter(|_| k > 0.) else { return Vec::new() };
    let x = |q: f32| (f64::from(q) - f64::from(null[0])) / k;
    let z = |q: f32| (f64::from(null[1]) - f64::from(q)) / k;
    let spuren = dachschnitt::spuren(book, p.a, p.b);
    let im_dach = |x: f64, z: f64| {
        spuren.iter().any(|s| !s.keil && s.x0 < x && x < s.x1 && s.unterseite(x) < z && z < s.oben(x))
    };
    let mut out: Vec<Schicht> = view
        .zellen
        .iter()
        .map(|c| Schicht {
            x: [x(c.l), x(c.r)],
            oben: [z(c.t), z(c.t + c.st)],
            unten: [z(c.u), z(c.u + c.su)],
            art: c.art,
            name: None,
            wand: c.wand,
        })
        .filter(|s| !im_dach((s.x[0] + s.x[1]) * 0.5, (s.oben[0] + s.oben[1] + s.unten[0] + s.unten[1]) * 0.25))
        .collect();
    // Dachschichten mit ihrem Namen. Die Zellen kennen nur eine Klasse.
    for s in spuren.iter().filter(|s| !s.keil) {
        let summe: f64 = s.typ.schichten.iter().map(|q| q.1).sum::<f64>().max(1e-6);
        let mut tiefe = 0.;
        for &(name, mm) in s.typ.schichten {
            let an = |x: f64, t: f64| s.oben(x) - (s.oben(x) - s.unterseite(x)) * t;
            let bis = tiefe + mm / summe;
            out.push(Schicht {
                x: [s.x0, s.x1],
                oben: [an(s.x0, tiefe), an(s.x1, tiefe)],
                unten: [an(s.x0, bis), an(s.x1, bis)],
                art: dachschnitt::art(name),
                name: Some(name),
                wand: None,
            });
            tiefe = bis;
        }
    }
    let quer = Raster::neu(out.iter().flat_map(|s| s.x).collect());
    let hoch = Raster::neu(out.iter().flat_map(|s| s.oben.into_iter().chain(s.unten)).collect());
    for s in &mut out {
        s.x = s.x.map(|q| quer.auf(q));
        s.oben = s.oben.map(|q| hoch.auf(q));
        s.unten = s.unten.map(|q| hoch.auf(q));
    }
    out.retain(|s| s.x[1] - s.x[0] > GLEICH && (0..2).any(|i| s.oben[i] - s.unten[i] > GLEICH));
    out
}

/// Körper im Schnitt ohne die Dächer, die schon als Schichten vorliegen.
pub(crate) fn koerper(book: &Book, p: &Profil) -> Vec<crate::baukoerper::Span> {
    let dach = dachschnitt::spuren(book, p.a, p.b);
    book.volumes.sections(book, p.a, p.b).into_iter().filter(|s| !dach.iter().any(|d| d.gleich(s))).collect()
}
/// Unterseite des Dachaufbaus an der Stelle `x`.
pub(crate) fn dachunterseite(book: &Book, p: &Profil, x: f64) -> Option<f64> {
    dachschnitt::unterseite(&dachschnitt::spuren(book, p.a, p.b), x)
}

/// Geschnittene Stufe in Laufrichtung.
#[derive(Clone, Debug)]
pub(crate) struct Stufe {
    /// Zahl der Steigungen bis zu diesem Auftritt.
    pub nr: usize,
    /// Lage im Schnitt, von der Vorderkante zur Hinterkante.
    pub x: [f64; 2],
    pub oben: f64,
    /// Unterseite von Laufplatte oder Podest an beiden Enden.
    pub unten: [f64; 2],
    pub podest: bool,
}
#[derive(Clone, Debug)]
pub(crate) struct Lauf<'a> {
    pub geschoss: usize,
    pub treppe: &'a Stair,
    pub steigung: f64,
    pub stufen: Vec<Stufe>,
}

/// Dicke der Laufplatte lotrecht gemessen. Die Bauart gibt sie senkrecht zur
/// Schräge vor.
pub(crate) fn laufplatte(s: &Stair, steigung: f64) -> f64 {
    let going = s.going().max(1e-6);
    s.art.bauart.laufplatte() * going.hypot(steigung) / going
}

/// Alle Treppen, die die Linie schneidet.
pub(crate) fn laeufe<'a>(house: &'a House, p: &Profil) -> Vec<Lauf<'a>> {
    let mut out = Vec::new();
    for i in 0..house.levels.len().saturating_sub(1) {
        let z = house.z(i);
        for s in house.laeufe(i) {
            let hoehe = s.height(house);
            let steigung = hoehe / s.rises.max(1) as f64;
            let going = s.going().max(1e-6);
            let platte = laufplatte(s, steigung);
            let stufen: Vec<_> = steps(s, hoehe, p)
                .into_iter()
                .map(|t| {
                    let unten = |q: f64| {
                        let u = if t.podest {
                            t.top - s.art.bauart.laufplatte().max(0.04)
                        } else {
                            t.top - steigung + q / going * steigung - platte
                        };
                        z + u.max(0.)
                    };
                    Stufe { nr: t.j + 1, x: [t.a, t.b], oben: z + t.top, unten: [unten(t.u), unten(t.w)], podest: t.podest }
                })
                .collect();
            if !stufen.is_empty() {
                out.push(Lauf { geschoss: i, treppe: s, steigung, stufen });
            }
        }
    }
    out
}

/// Sichtbares Stück einer Treppe hinter der Schnittebene, absolute Höhen.
pub(crate) struct Sichtstufe {
    pub ecken: Vec<[f64; 2]>,
    pub kanten: Vec<[[f64; 2]; 2]>,
}
pub(crate) fn treppen_dahinter(house: &House, doc: &Doc, book: &Book, p: &Profil) -> Vec<Sichtstufe> {
    let mut out = Vec::new();
    for i in 0..house.levels.len() {
        let z = house.z(i);
        let teile = treppenansicht::sichtbar_mit(house, doc, book, p, i, (0., p.len), laufplatte);
        out.extend(teile.into_iter().map(|t| Sichtstufe {
            ecken: t.ecken.iter().map(|q| [q[0], q[1] + z]).collect(),
            kanten: t.kanten.iter().map(|k| k.map(|q| [q[0], q[1] + z])).collect(),
        }));
    }
    out
}
