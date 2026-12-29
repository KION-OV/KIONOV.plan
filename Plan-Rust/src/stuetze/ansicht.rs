//! Darstellung von Stützen und Trägern außerhalb des Grundrisses: Dreiecke
//! für 3D und IFC, Schnittflächen für den Gebäudeschnitt und eine eigene
//! Mengentabelle (Stück, Länge, Volumen, Masse).
use super::{stoff, Art, Hoehen, Querschnitt, Schraffur, Stuetze, Traeger, Tragwerk};
use crate::detail::Book;
use crate::kern::Pt;
use std::collections::BTreeMap;

/// Farbe nach Baustoff als RGB.
pub(crate) fn rgb(stoff_schluessel: &str) -> [u8; 3] {
    match stoff(stoff_schluessel).map(|s| s.schraffur) {
        Some(Schraffur::Beton) => [178, 178, 172],
        Some(Schraffur::Holz) => [198, 162, 112],
        Some(Schraffur::Stahl) => [96, 104, 116],
        _ => [190, 150, 130],
    }
}

/// Konvexe Teilflächen des Querschnitts in lokalen Koordinaten. Ein
/// Stahlprofil zerfällt in zwei Flansche und den Steg.
pub(crate) fn teile(q: &Querschnitt) -> Vec<Vec<Pt>> {
    if q.konvex() {
        return vec![q.kontur_lokal()];
    }
    let k = q.kontur_lokal();
    if k.len() != 12 {
        return vec![];
    }
    let r = |a: Pt, b: Pt| vec![a, Pt::new(b.x, a.y), b, Pt::new(a.x, b.y)];
    vec![
        r(k[0], k[2]),        // unterer Flansch
        r(k[10], k[4]),       // Steg
        r(k[8], k[6]),        // oberer Flansch
    ]
}

type Dreieck = [(Pt, f64); 3];

/// Extrudiert ein konvexes Polygon (3D) um `t` und liefert alle Dreiecke.
fn prisma(p: &[[f64; 3]], t: [f64; 3], f: &mut impl FnMut(Dreieck)) {
    let n = p.len();
    if n < 3 {
        return;
    }
    let q: Vec<[f64; 3]> = p.iter().map(|a| [a[0] + t[0], a[1] + t[1], a[2] + t[2]]).collect();
    let v = |a: [f64; 3]| (Pt::new(a[0], a[1]), a[2]);
    for i in 1..n - 1 {
        f([v(p[0]), v(p[i + 1]), v(p[i])]);
        f([v(q[0]), v(q[i]), v(q[i + 1])]);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        f([v(p[i]), v(p[j]), v(q[j])]);
        f([v(p[i]), v(q[j]), v(q[i])]);
    }
}

pub(crate) fn stuetze_dreiecke(s: &Stuetze, h: &Hoehen, dz: f64, mut f: impl FnMut(Dreieck)) {
    let (u, o) = s.z(h);
    for teil in teile(&s.querschnitt) {
        let p: Vec<[f64; 3]> = teil
            .iter()
            .map(|a| {
                let w = s.fuss + super::drehe(*a, s.drehung);
                [w.x, w.y, u + dz]
            })
            .collect();
        prisma(&p, [0., 0., o - u], &mut f);
    }
}

pub(crate) fn traeger_dreiecke(t: &Traeger, h: &Hoehen, dz: f64, mut f: impl FnMut(Dreieck)) {
    let (u, o) = t.z(h);
    let l = t.laenge().max(1e-9);
    let d = Pt::new((t.b.x - t.a.x) / l, (t.b.y - t.a.y) / l);
    let n = Pt::new(-d.y, d.x);
    let mitte = (u + o) / 2. + dz;
    for teil in teile(&t.querschnitt) {
        // Lokales x quer zur Achse, lokales y nach oben.
        let p: Vec<[f64; 3]> = teil
            .iter()
            .map(|a| [t.a.x + n.x * a.x, t.a.y + n.y * a.x, mitte + a.y])
            .collect();
        prisma(&p, [t.b.x - t.a.x, t.b.y - t.a.y, 0.], &mut f);
    }
}

/// KOD-06: Träger mit Durchbrüchen aus geraden Stücken.
fn stueck_dreiecke(t: &Traeger, stuecke: &[([f64; 2], Vec<Pt>)], h: &Hoehen, dz: f64, mut f: impl FnMut(Dreieck)) {
    let (u, o) = t.z(h);
    let d = (t.b - t.a) * (1. / t.laenge().max(1e-9));
    let n = Pt::new(-d.y, d.x);
    let mitte = (u + o) / 2. + dz;
    for ([von, bis], profil) in stuecke {
        let ort = |a: &Pt| {
            let q = t.a + d * *von + n * a.x;
            [q.x, q.y, mitte + a.y]
        };
        let p: Vec<[f64; 3]> = profil.iter().map(ort).collect();
        prisma(&p, [d.x * (bis - von), d.y * (bis - von), 0.], &mut f);
    }
}

/// Dreiecke aller Stützen und Träger mit absoluter Höhe. Bei der
/// Explosionsansicht rückt jede Ebene um `gap` nach oben. `single` zeigt nur
/// eine Ebene.
pub(crate) fn flaechen(book: &Book, gap: f64, single: Option<usize>, mut f: impl FnMut(Dreieck, [u8; 3])) {
    let h = Hoehen::aus(book);
    let t = &book.tragwerk;
    for s in t.stuetzen.values().filter(|s| single.is_none_or(|e| e == s.ebene)) {
        let c = rgb(&s.stoff);
        stuetze_dreiecke(s, &h, gap * s.ebene as f64, |d| f(d, c));
    }
    for r in t.traeger.values().filter(|r| single.is_none_or(|e| e == r.ebene)) {
        let c = rgb(&r.stoff);
        let dz = gap * r.ebene as f64;
        match crate::durchbruch::traegerstuecke(book, r, &h) {
            Some(stuecke) => stueck_dreiecke(r, &stuecke, &h, dz, |d| f(d, c)), // KOD-06
            None => traeger_dreiecke(r, &h, dz, |d| f(d, c)),
        }
    }
}

/// Abschnitt der Geraden a→b (Parameter in Metern ab A), der im Polygon liegt.
pub(crate) fn durchgang(k: &[Pt], a: Pt, b: Pt) -> Option<(f64, f64)> {
    let l = a.dist(b);
    if l < 1e-9 || k.len() < 3 {
        return None;
    }
    let d = Pt::new((b.x - a.x) / l, (b.y - a.y) / l);
    let n = Pt::new(-d.y, d.x);
    let mut s: Vec<f64> = Vec::new();
    for i in 0..k.len() {
        let (p, q) = (k[i], k[(i + 1) % k.len()]);
        let (hp, hq) = ((p.x - a.x) * n.x + (p.y - a.y) * n.y, (q.x - a.x) * n.x + (q.y - a.y) * n.y);
        if (hp > 0.) != (hq > 0.) {
            let t = hp / (hp - hq);
            let x = Pt::new(p.x + t * (q.x - p.x), p.y + t * (q.y - p.y));
            s.push((x.x - a.x) * d.x + (x.y - a.y) * d.y);
        }
    }
    let (lo, hi) = s.iter().fold((f64::MAX, f64::MIN), |(x, y), v| (x.min(*v), y.max(*v)));
    (s.len() >= 2 && hi - lo > 1e-6 && hi > 0. && lo < l).then_some((lo.max(0.), hi.min(l)))
}

/// Geschnittene Stützen und Träger als Vierecke (Abstand ab A, Höhe) mit
/// Füllfarbe im Format des Schnittbilds (0xRRGGBB).
pub(crate) fn schnitt(book: &Book, a: Pt, b: Pt) -> Vec<([[f64; 2]; 4], u32)> {
    let h = Hoehen::aus(book);
    let farbe = |k: &str| {
        let [r, g, bl] = rgb(k);
        (r as u32) << 16 | (g as u32) << 8 | bl as u32
    };
    let mut out = Vec::new();
    let mut viereck = |(s0, s1): (f64, f64), (u, o): (f64, f64), c: u32| {
        out.push(([[s0, u], [s1, u], [s1, o], [s0, o]], c));
    };
    for s in book.tragwerk.stuetzen.values() {
        if let Some(x) = durchgang(&s.kontur(), a, b) {
            viereck(x, s.z(&h), farbe(&s.stoff));
        }
    }
    for t in book.tragwerk.traeger.values() {
        if let Some((von, bis)) = durchgang(&t.kontur(), a, b) {
            // KOD-06: Durchbrüche bleiben im Schnitt offen.
            for [s0, s1, u, o] in crate::durchbruch::schnittstuecke(book, t, &h, [a, b], [von, bis]) {
                viereck((s0, s1), (u, o), farbe(&t.stoff));
            }
        }
    }
    out
}

/// Eine zusammengefasste Mengenzeile je Geschoss, Art, Typ, Querschnitt und
/// Baustoff.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Menge {
    pub(crate) ebene: usize,
    pub(crate) art: Art,
    pub(crate) typ: String,
    pub(crate) querschnitt: String,
    pub(crate) stoff: String,
    pub(crate) stueck: usize,
    pub(crate) laenge: f64,
    pub(crate) volumen: f64,
    /// Masse in Tonnen aus der Rohdichte.
    pub(crate) masse: f64,
}

#[cfg(test)]
pub(crate) fn mengen(t: &Tragwerk, h: &Hoehen) -> Vec<Menge> {
    mengen_ohne(t, h, &|_| 0.)
}
/// `abzug` nennt das Volumen der Durchbrüche je Träger (KOD-06).
fn mengen_ohne(t: &Tragwerk, h: &Hoehen, abzug: &dyn Fn(&Traeger) -> f64) -> Vec<Menge> {
    let mut m: BTreeMap<(usize, u8, String, String, String), Menge> = BTreeMap::new();
    let mut add = |ebene, art: Art, typ: &str, q: &Querschnitt, k: &str, laenge: f64, offen: f64| {
        let st = stoff(k);
        let name = st.as_ref().map_or(k.to_owned(), |s| s.name.clone());
        let e = m
            .entry((ebene, art as u8, typ.to_owned(), q.text(), k.to_owned()))
            .or_insert_with(|| Menge {
                ebene,
                art,
                typ: typ.into(),
                querschnitt: q.text(),
                stoff: name,
                stueck: 0,
                laenge: 0.,
                volumen: 0.,
                masse: 0.,
            });
        let v = q.flaeche() * laenge - offen;
        e.stueck += 1;
        e.laenge += laenge;
        e.volumen += v;
        e.masse += v * st.map_or(0., |s| s.rho) / 1000.;
    };
    for s in t.stuetzen.values() {
        add(s.ebene, Art::Stuetze, &s.typ, &s.querschnitt, &s.stoff, s.laenge(h), 0.);
    }
    for r in t.traeger.values() {
        add(r.ebene, Art::Traeger, &r.typ, &r.querschnitt, &r.stoff, r.laenge(), abzug(r));
    }
    m.into_values().collect()
}

/// Mengentabelle „Stützen und Träger“ für den Mengenauszug. `None`, wenn
/// das Projekt keine hat.
pub(crate) fn tabelle(book: &Book, m: &crate::ausgabe::Meta) -> Option<crate::mengen::Table> {
    if book.tragwerk.is_empty() {
        return None;
    }
    let h = Hoehen::aus(book);
    let zahl = |v: f64, n: usize| {
        let s = format!("{v:.n$}");
        if m.lang == 2 {
            s
        } else {
            s.replace('.', ",")
        }
    };
    let rows = mengen_ohne(&book.tragwerk, &h, &|t| crate::durchbruch::traegerabzug(book, t, &h))
        .into_iter()
        .map(|z| {
            let art = match z.art {
                Art::Stuetze => m.t("Stütze", "Pilastro", "Column", "Poteau"),
                Art::Traeger => m.t("Träger", "Trave", "Beam", "Poutre"),
            };
            vec![
                book.level_label(z.ebene, m.lang, false),
                format!("{art} · {}", z.stoff),
                format!("{} · {}", z.typ, z.querschnitt),
                z.stueck.to_string(),
                zahl(z.laenge, 2),
                zahl(z.volumen, 4),
                zahl(z.masse, 3),
                String::new(),
            ]
        })
        .collect();
    let s = |a: &'static str, b: &'static str, c: &'static str, d: &'static str| m.t(a, b, c, d).to_owned();
    Some(crate::mengen::Table {
        title: s("Stützen und Träger", "Pilastri e travi", "Columns and beams", "Poteaux et poutres"),
        columns: vec![
            s("Ebene", "Piano", "Level", "Niveau"),
            s("Bauteil", "Elemento", "Element", "Élément"),
            s("Typ · Querschnitt", "Tipo · Sezione", "Type · Section", "Type · Section"),
            s("Stück", "Pezzi", "Pieces", "Pièces"),
            s("Länge m", "Lunghezza m", "Length m", "Longueur m"),
            s("Volumen m³", "Volume m³", "Volume m³", "Volume m³"),
            s("Masse t", "Massa t", "Mass t", "Masse t"),
            String::new(),
        ],
        rows,
        info: s(
            "Stützenlänge von Unter- bis Oberkante, Trägerlänge zwischen den Achspunkten. Masse aus der Rohdichte der Bauteilbibliothek, Stahl mit 7850 kg/m³.",
            "Lunghezza pilastri da quota inferiore a superiore, travi tra i punti d'asse. Massa dalla densità della libreria, acciaio 7850 kg/m³.",
            "Column length from bottom to top, beam length between axis points. Mass from library density, steel 7850 kg/m³.",
            "Longueur des poteaux du bas au haut, poutres entre les points d'axe. Masse selon la masse volumique de la bibliothèque, acier 7850 kg/m³.",
        ),
    })
}
