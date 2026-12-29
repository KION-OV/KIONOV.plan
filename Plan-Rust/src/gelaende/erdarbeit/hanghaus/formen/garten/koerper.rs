//! LAND-09 · Freianlagen als Bild und Körper: gefärbtes Gelände, Mauern,
//! Zäune, Tore, Bäume, Leuchten und Ausstattung. 3D-Editor, Hausmodell,
//! Schnitt, Ansicht und IFC lesen dieselben Dreiecke.
//!
//! Stamm und Krone sind Sinnbilder. Die Höhe und der Durchmesser der Krone
//! stimmen, der Stammdurchmesser ist nur gezeichnet.
use super::{
    bilanz::{Bilanz, Feldart},
    *,
};
use crate::detail::Book;

const HOLZ: [u8; 3] = [150, 112, 76];
const LAUB: [u8; 3] = [92, 134, 84];
const METALL: [u8; 3] = [120, 128, 136];

/// Farbe einer Gartenfläche. Wege und Stellplätze färbt LAND-08.
pub(super) fn farbe(art: Feldart) -> Option<[u8; 3]> {
    match art {
        Feldart::Terrasse => Some(verkehr::belag::TERRASSE),
        Feldart::Belag => Some([188, 182, 172]),
        Feldart::Pflanzflaeche => Some([124, 156, 98]),
        Feldart::Rasen => Some([146, 190, 126]),
        _ => None,
    }
}
fn linienfarbe(art: Linienart) -> [u8; 3] {
    match art {
        Linienart::Mauer => [224, 221, 208],
        Linienart::Zaun => HOLZ,
    }
}
fn xy(q: V) -> Pt {
    Pt::new(q[0], q[1])
}
fn kreuz(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}

struct Farbfeld {
    netto: bau::Flaeche,
    rahmen: [f64; 4],
    rgb: [u8; 3],
}
fn rahmen(p: impl Iterator<Item = Pt>) -> [f64; 4] {
    p.fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |r, p| {
            [
                r[0].min(p.x),
                r[1].min(p.y),
                r[2].max(p.x),
                r[3].max(p.y),
            ]
        },
    )
}
fn getrennt(a: [f64; 4], b: [f64; 4]) -> bool {
    a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1]
}
/// Teil des Geländedreiecks in der Fläche, in der Ebene des Dreiecks und mit
/// seinem Umlaufsinn.
fn ausschnitt(tri: [V; 3], f: &bau::Flaeche) -> Vec<[V; 3]> {
    let [a, b, c] = tri.map(xy);
    let doppelt = kreuz(b - a, c - a);
    if doppelt.abs() < 1e-12 {
        return vec![];
    }
    let hoch = |p: Pt| {
        let u = kreuz(b - p, c - p) / doppelt;
        let w = kreuz(c - p, a - p) / doppelt;
        v(p, u * tri[0][2] + w * tri[1][2] + (1. - u - w) * tri[2][2])
    };
    let teile = bau::dreiecke(f).into_iter();
    teile
        .map(|mut d| {
            if doppelt < 0. {
                d.swap(1, 2);
            }
            d.map(hoch)
        })
        .collect()
}

/// Gartenflächen im Geländebild.
#[derive(Default)]
pub(in crate::gelaende) struct Bild {
    felder: Vec<Farbfeld>,
}
impl Bild {
    fn neu(b: &Bilanz) -> Self {
        let felder = b.felder.iter().filter(|f| f.m2 > 1e-6);
        let felder = felder.filter_map(|f| {
            let ecken = f.netto.iter().flatten().flatten();
            Some(Farbfeld {
                rahmen: rahmen(ecken.map(|q| Pt::new(q[0], q[1]))),
                netto: f.netto.clone(),
                rgb: farbe(f.art)?,
            })
        });
        Self {
            felder: felder.collect(),
        }
    }
    /// Teilt ein Geländedreieck an den Rändern der Flächen. `None` als Farbe
    /// ist das übrige Gelände.
    pub(in crate::gelaende) fn teilen(&self, tri: [V; 3]) -> Vec<([V; 3], Option<[u8; 3]>)> {
        let hier = rahmen(tri.iter().map(|q| xy(*q)));
        let mut rest = None;
        let mut out = vec![];
        for f in self.felder.iter().filter(|f| !getrennt(f.rahmen, hier)) {
            let ganz = rest.get_or_insert_with(|| bau::aus_kontur(&tri.map(xy)));
            let teil = bau::schneiden(ganz, &f.netto);
            if bau::inhalt(&teil) < 1e-9 {
                continue;
            }
            *ganz = bau::abziehen(ganz, &f.netto);
            out.extend(ausschnitt(tri, &teil).into_iter().map(|t| (t, Some(f.rgb))));
        }
        if out.is_empty() {
            return vec![(tri, None)];
        }
        let rest = rest.unwrap_or_default();
        out.extend(ausschnitt(tri, &rest).into_iter().map(|t| (t, None)));
        out
    }
}
impl Forms {
    fn garten_bilanz(&self, t: &Terrain, stand: &verkehr::Stand) -> Bilanz {
        // Das Haus verdeckt seine Grundfläche selbst.
        Bilanz::neu(self, t, stand, &[])
    }
    pub(in super::super) fn garten_bild(&self, t: &Terrain, stand: &verkehr::Stand) -> Bild {
        match &self.garten {
            Some(g) if !g.flaechen.is_empty() => Bild::neu(&self.garten_bilanz(t, stand)),
            _ => Bild::default(),
        }
    }
    /// Alles, was auf dem Gelände steht. Prüft zugleich, ob es im Grundstück
    /// liegt und auf dem Gelände Halt findet.
    pub(in super::super) fn garten_koerper(
        &self,
        t: &Terrain,
        tin: &[[usize; 3]],
    ) -> R<Vec<Facet>> {
        let Some(g) = &self.garten else {
            return Ok(vec![]);
        };
        g.pruefen()?;
        g.lage_pruefen(t)?;
        let mut out = vec![];
        for l in &g.linien {
            for k in l.koerper(t, tin)? {
                if l.zustand != Zustand::Entfall {
                    out.extend(k);
                }
            }
        }
        for b in g.baeume.iter().filter(|b| b.zustand != Zustand::Entfall) {
            out.extend(b.koerper(t, tin));
        }
        for d in &g.dinge {
            let k = d.koerper(t, tin)?;
            if d.zustand != Zustand::Entfall {
                out.extend(k);
            }
        }
        Ok(out)
    }
}
impl Site {
    /// Gartenflächen auf dem sichtbaren Gelände am Haus.
    pub(in crate::gelaende) fn garten_flaechen(&self, t: &Terrain, tin: &[[usize; 3]]) -> Bild {
        if !self.garten_sichtbar() {
            return Bild::default();
        }
        let forms = self.forms();
        let stand = verkehr::Stand::neu(&forms, t, tin).unwrap_or_default();
        forms.garten_bild(t, &stand)
    }
    pub(in crate::gelaende) fn garten_faces(&self, t: &Terrain, tin: &[[usize; 3]]) -> Vec<Face> {
        if !self.garten_sichtbar() {
            return vec![];
        }
        let k = self.forms().garten_koerper(t, tin).unwrap_or_default();
        k.into_iter().map(|f| f.face(self.datum)).collect()
    }
    /// LAND-13 · Übernommene Bäume, die der Garten im Bild selbst zeigt oder
    /// entfallen lässt: Ebene, Objekt und Ort. Die Umgebung lässt sie weg.
    pub(crate) fn garten_statt_umgebung(&self) -> Vec<(String, String, Pt)> {
        if !self.show_land || !self.garten_sichtbar() {
            return vec![];
        }
        let forms = self.work.as_ref().and_then(|w| w.forms.as_ref());
        let Some(g) = forms.and_then(|f| f.garten.as_ref()) else {
            return vec![];
        };
        let Some(t) = self.visible_surface() else {
            return vec![];
        };
        let tin = t.triangulate().unwrap_or_default();
        g.baeume
            .iter()
            .filter(|b| b.zustand == Zustand::Entfall || !b.koerper(&t, &tin).is_empty())
            .filter_map(|b| {
                let h = b.umgebung.as_ref()?;
                Some((h.ebene.clone(), h.objekt.clone(), b.ort))
            })
            .collect()
    }
    /// Sichtbar mit dem geplanten Gelände.
    fn garten_sichtbar(&self) -> bool {
        self.work.as_ref().is_some_and(|w| {
            w.design_3d && w.forms.as_ref().is_some_and(|f| f.garten.is_some())
        })
    }
}
impl Facet {
    fn face(self, datum: f64) -> Face {
        Face {
            points: self.v.map(|q| (xy(q), q[2] - datum)),
            color: self.rgb,
        }
    }
}
/// Körper aus Unterseite und Oberseite mit gleich vielen Ecken, im Umlauf mit
/// positivem Inhalt.
fn prisma(unten: &[V], oben: &[V], rgb: [u8; 3], out: &mut Vec<Facet>) {
    let n = unten.len();
    let mut tri = |v| out.push(Facet { v, rgb });
    for i in 0..n {
        let j = (i + 1) % n;
        tri([unten[i], unten[j], oben[j]]);
        tri([unten[i], oben[j], oben[i]]);
        if i > 0 && j > 0 {
            tri([oben[0], oben[i], oben[j]]);
            tri([unten[0], unten[j], unten[i]]);
        }
    }
}
/// Regelmäßiges Achteck, waagrecht.
fn achteck(m: Pt, r: f64, z: f64) -> Vec<V> {
    (0..8)
        .map(|i| {
            let (s, c) = (f64::from(i) * std::f64::consts::TAU / 8.).sin_cos();
            v(m + Pt::new(c, s) * r, z)
        })
        .collect()
}
impl Linie {
    /// Je Abschnitt und danach je Tor ein Körper.
    fn koerper(&self, t: &Terrain, tin: &[[usize; 3]]) -> R<Vec<Vec<Facet>>> {
        let (voll, tore) = self.zerlegt();
        let tore = tore.iter().zip(&self.tore);
        let voll = voll.iter().map(|s| (s, self.hoehe, linienfarbe(self.art)));
        voll.chain(tore.map(|(s, q)| (s, q.hoehe, METALL)))
            .map(|(&(a, b), height, rgb)| {
                if !t.clear_of_holes(&[a, b]) {
                    return Err(format!(
                        "„{}“ führt durch eine Aussparung im Gelände.",
                        self.name
                    ));
                }
                let wand = Wall {
                    a,
                    b,
                    height,
                    width: self.dicke,
                    bauphase: None,
                };
                let mut k = wand.koerper(t, tin)?;
                for f in &mut k {
                    // Die Mauer ist je Seite abgetönt, das bleibt erhalten.
                    let hell = f64::from(f.rgb[1]) / 221.;
                    let hell = 0.45 + 0.55 * hell;
                    f.rgb = rgb.map(|c| (f64::from(c) * hell).min(255.) as u8);
                }
                Ok(k)
            })
            .collect()
    }
}
impl Baum {
    /// Nur mit Höhe und Krone und nur auf dem eigenen Gelände. Sonst zeigt
    /// allein der Lageplan den Baum.
    fn koerper(&self, t: &Terrain, tin: &[[usize; 3]]) -> Vec<Facet> {
        let (Some(h), Some(krone), Some(z)) = (self.hoehe, &self.krone, t.height(tin, self.ort))
        else {
            return vec![];
        };
        let mut out = vec![];
        let stamm = (h * 0.02).clamp(0.04, 0.3);
        let ab = 0.25 * h;
        prisma(
            &achteck(self.ort, stamm, z),
            &achteck(self.ort, stamm, z + ab),
            HOLZ,
            &mut out,
        );
        let r = krone.wert / 2.;
        let ringe = [(0., 0.55), (0.35, 1.), (0.7, 0.8), (1., 0.25)];
        let ringe = ringe.map(|(u, k)| achteck(self.ort, r * k, z + ab + u * (h - ab)));
        let n = ringe.len();
        let mut tri = |v| out.push(Facet { v, rgb: LAUB });
        for w in ringe.windows(2) {
            for i in 0..8 {
                let j = (i + 1) % 8;
                tri([w[0][i], w[0][j], w[1][j]]);
                tri([w[0][i], w[1][j], w[1][i]]);
            }
        }
        for i in 1..7 {
            tri([ringe[0][0], ringe[0][i + 1], ringe[0][i]]);
            tri([ringe[n - 1][0], ringe[n - 1][i], ringe[n - 1][i + 1]]);
        }
        out
    }
}
impl Ding {
    /// Quader ab der Geländehöhe in seiner Mitte.
    fn koerper(&self, t: &Terrain, tin: &[[usize; 3]]) -> R<Vec<Facet>> {
        let z = t
            .height(tin, self.ort)
            .ok_or_else(|| format!("„{}“ steht nicht auf dem Gelände.", self.name))?;
        let rgb = match self.art {
            Dingart::Leuchte => METALL,
            Dingart::Ausstattung => HOLZ,
        };
        let e = self.ecken();
        let mut out = vec![];
        prisma(
            &e.map(|p| v(p, z)),
            &e.map(|p| v(p, z + self.hoehe)),
            rgb,
            &mut out,
        );
        Ok(out)
    }
}

/// Klasse eines Bauteils im IFC-Export.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Klasse {
    Belag,
    Pflanzflaeche,
    Mauer,
    Zaun,
    Tor,
    Baum,
    Leuchte,
    Ausstattung,
}
/// Außenbauteil mit Körper und Angaben für den IFC-Export. Die Dreiecke
/// zählen in der Höhe ab dem EG.
#[derive(Clone, Debug)]
pub(crate) struct Teil {
    pub kennung: String,
    pub name: String,
    pub klasse: Klasse,
    /// Art in Worten, zum Beispiel „Terrasse“.
    pub art: &'static str,
    pub zustand: &'static str,
    pub stoff: String,
    pub faces: Vec<Face>,
    pub rgb: [u8; 3],
    /// Dicke, Höhe, Breite, Länge in Metern.
    pub laengen: Vec<(&'static str, f64)>,
    pub flaeche: Option<f64>,
    pub volumen: Option<f64>,
    /// Kennung, Baustoff und Dicke von oben nach unten.
    pub schichten: Vec<(String, String, f64)>,
    /// Weitere Angaben als Text.
    pub texte: Vec<(&'static str, String)>,
}
/// Geschlossener Körper unter der Oberfläche. Ohne Dicke nur die Oberfläche.
fn deckel(t: &Terrain, tin: &[[usize; 3]], f: &bau::Flaeche, dicke: f64) -> Vec<[V; 3]> {
    let feld = rahmen(f.iter().flatten().flatten().map(|q| Pt::new(q[0], q[1])));
    let mut oben = vec![];
    for &i in tin {
        let mut tri = t.xyz(i);
        let [a, b, c] = tri.map(xy);
        if getrennt(rahmen([a, b, c].into_iter()), feld) {
            continue;
        }
        // Alle Dreiecke mit demselben Umlauf, sonst passen die Ränder nicht.
        if kreuz(b - a, c - a) < 0. {
            tri.swap(1, 2);
        }
        let teil = bau::schneiden(&bau::aus_kontur(&tri.map(xy)), f);
        oben.extend(ausschnitt(tri, &teil));
    }
    if dicke <= 0. {
        return oben;
    }
    let unten = |q: V| [q[0], q[1], q[2] - dicke];
    let ecke = |q: V| q.map(|x| (x * 1e5).round() as i64);
    let kanten = |d: &[V; 3]| [[d[0], d[1]], [d[1], d[2]], [d[2], d[0]]];
    let da = oben
        .iter()
        .flat_map(kanten)
        .map(|[a, b]| [ecke(a), ecke(b)])
        .collect::<HashSet<_>>();
    let mut out = oben.clone();
    out.extend(oben.iter().map(|&[a, b, c]| [a, c, b].map(unten)));
    for [a, b] in oben.iter().flat_map(kanten) {
        if !da.contains(&[ecke(b), ecke(a)]) {
            out.push([unten(a), unten(b), b]);
            out.push([unten(a), b, a]);
        }
    }
    out
}
/// Alle Bauteile der Freianlagen, die stehen bleiben oder neu entstehen.
pub(crate) fn teile(book: &Book) -> Vec<Teil> {
    let Some((g, b)) = bilanz::auswertung(book) else {
        return vec![];
    };
    let Some((t, tin)) = book
        .site
        .visible_surface()
        .and_then(|t| t.triangulate().ok().map(|tin| (t, tin)))
    else {
        return vec![];
    };
    let datum = book.site.datum;
    let flach = |v: Vec<Facet>| v.into_iter().map(|f| f.face(datum)).collect::<Vec<_>>();
    let leer = |kennung: String, name: &str, klasse, z: Zustand| Teil {
        kennung,
        name: name.into(),
        klasse,
        art: "",
        zustand: z.titel(),
        stoff: String::new(),
        faces: vec![],
        rgb: [190; 3],
        laengen: vec![],
        flaeche: None,
        volumen: None,
        schichten: vec![],
        texte: vec![],
    };
    let mut out = vec![];
    for f in b.aussen().filter(|f| f.id > 0 && f.art != Feldart::Mauer) {
        let dicke = f.schichten.iter().map(|s| s.dicke).sum::<f64>();
        let rgb = farbe(f.art).unwrap_or([176, 182, 178]);
        let faces = deckel(&t, &tin, &f.netto, dicke);
        let mut texte = vec![];
        if let Some(a) = &f.versiegelung {
            texte.push(("SealingPercent", netz::meter(a.wert)));
            texte.push(("SealingSource", a.quelle.clone()));
        }
        if !f.pflege.is_empty() {
            texte.push(("Maintenance", f.pflege.clone()));
        }
        for p in &f.pflanzen {
            let n = p.anzahl(f.m2).map_or("offen".into(), |n| n.to_string());
            texte.push(("Plants", format!("{n} × {} {}", p.art, p.groesse).trim().into()));
        }
        let mut q = Teil {
            art: f.art.titel(),
            rgb,
            flaeche: Some(f.m2),
            volumen: (dicke > 0.).then_some(f.m2 * dicke),
            schichten: f
                .schichten
                .iter()
                .map(|s| (unter(f.id, s.id), s.baustoff.clone(), s.dicke))
                .collect(),
            texte,
            ..leer(
                f.kennung.clone(),
                &f.name,
                if f.art.pflege() {
                    Klasse::Pflanzflaeche
                } else {
                    Klasse::Belag
                },
                f.zustand,
            )
        };
        q.faces = flach(faces.into_iter().map(|v| Facet { v, rgb }).collect());
        if dicke > 0. {
            q.laengen.push(("Thickness", dicke));
        }
        out.push(q);
    }
    for l in g.linien.iter().filter(|l| l.zustand != Zustand::Entfall) {
        let Ok(k) = l.koerper(&t, &tin) else {
            continue;
        };
        let n = k.len() - l.tore.len();
        let mut k = k.into_iter();
        let faces = flach(k.by_ref().take(n).flatten().collect());
        let laenge = l.laenge();
        let klasse = match l.art {
            Linienart::Mauer => Klasse::Mauer,
            Linienart::Zaun => Klasse::Zaun,
        };
        out.push(Teil {
            art: l.art.titel(),
            stoff: l.baustoff.clone(),
            faces,
            rgb: linienfarbe(l.art),
            laengen: vec![
                ("Length", laenge),
                ("Height", l.hoehe),
                ("Thickness", l.dicke),
            ],
            volumen: (klasse == Klasse::Mauer).then_some(laenge * l.hoehe * l.dicke),
            ..leer(kennung(l.id), &l.name, klasse, l.zustand)
        });
        for (q, k) in l.tore.iter().zip(k) {
            out.push(Teil {
                art: "Tor",
                stoff: q.baustoff.clone(),
                faces: flach(k),
                rgb: METALL,
                laengen: vec![("Height", q.hoehe), ("Width", q.breite)],
                texte: vec![("Host", kennung(l.id))],
                ..leer(
                    unter(l.id, q.id),
                    &format!("Tor in {}", l.name),
                    Klasse::Tor,
                    l.zustand,
                )
            });
        }
    }
    for q in g.baeume.iter().filter(|q| q.zustand != Zustand::Entfall) {
        let mut texte = vec![("Species", q.art.clone())];
        if !q.groesse.is_empty() {
            texte.push(("PlantSize", q.groesse.clone()));
        }
        let mut laengen = vec![];
        if let Some(h) = q.hoehe {
            laengen.push(("Height", h));
        }
        for (name, quelle, a) in [
            ("CrownDiameter", "CrownDiameterSource", &q.krone),
            ("RootZoneRadius", "RootZoneRadiusSource", &q.wurzel),
            ("ProtectionDistance", "ProtectionDistanceSource", &q.schutz),
        ] {
            if let Some(a) = a {
                laengen.push((name, a.wert));
                texte.push((quelle, a.quelle.clone()));
            }
        }
        out.push(Teil {
            art: "Baum",
            faces: flach(q.koerper(&t, &tin)),
            rgb: LAUB,
            laengen,
            texte,
            ..leer(kennung(q.id), &q.name, Klasse::Baum, q.zustand)
        });
    }
    for d in g.dinge.iter().filter(|d| d.zustand != Zustand::Entfall) {
        let Ok(k) = d.koerper(&t, &tin) else {
            continue;
        };
        let (klasse, rgb) = match d.art {
            Dingart::Leuchte => (Klasse::Leuchte, METALL),
            Dingart::Ausstattung => (Klasse::Ausstattung, HOLZ),
        };
        out.push(Teil {
            art: d.art.titel(),
            stoff: d.baustoff.clone(),
            faces: flach(k),
            rgb,
            laengen: vec![("Width", d.breite), ("Depth", d.tiefe), ("Height", d.hoehe)],
            ..leer(kennung(d.id), &d.name, klasse, d.zustand)
        });
    }
    out
}
