//! LAND-12 · Lageplan als ASCII-DXF in Metern, Ost und Nord im Lagebezug.
//!
//! Das Gelände ist nur einmal enthalten, mit Planung die Planung. Zwei Netze
//! übereinander kann ein Programm beim Einlesen nicht trennen. Was keine Höhe
//! hat, liegt auf einem eigenen Layer und auf 0.
use super::lagebild::Lagebild;
use super::*;
use crate::aussenleitungen::Zustand;
use crate::export::{dxf_anfang, DXF_ENDE};
use std::fmt::Write;

const LAYER: [(&str, u8); 14] = [
    ("GELAENDE_NETZ", 8),
    ("GELAENDE_GRENZE", 8),
    ("GEBAEUDE_AUSSENFLUCHT", 7),
    ("WEG_ACHSE", 1),
    ("WEG_RAND", 30),
    ("STELLPLATZ", 30),
    ("LEITUNG_GEPLANT", 5),
    ("LEITUNG_VORHANDEN", 9),
    ("LEITUNG_OHNE_HOEHE", 6),
    ("SCHNITTLINIE", 4),
    ("ABSTECKPUNKT", 1),
    ("ABSTECKPUNKT_OHNE_HOEHE", 6),
    ("ABSTECKPUNKT_NUMMER", 7),
    ("HINWEIS", 7),
];

/// Reines ASCII, alle anderen Zeichen als `\U+XXXX`.
fn ascii(t: &str) -> String {
    let mut out = String::new();
    for c in t.chars().take(200) {
        if (c.is_ascii_graphic() || c == ' ') && !matches!(c, '\\' | '^' | '%') {
            out.push(c);
        } else if !c.is_control() {
            for u in c.encode_utf16(&mut [0; 2]) {
                write!(out, "\\U+{u:04X}").unwrap();
            }
        }
    }
    out
}

struct Blatt<'a> {
    out: String,
    nummer: u32,
    l: &'a Lagebild,
}
impl Blatt<'_> {
    fn xyz(&self, p: [f64; 3]) -> [f64; 3] {
        let [e, n] = self.l.rahmen.gitter(Pt::new(p[0], p[1]));
        [e, n, p[2]]
    }
    fn objekt(&mut self, art: &str, layer: &str) {
        writeln!(self.out, "0\n{art}\n5\n{:X}\n100\nAcDbEntity\n8\n{layer}", self.nummer).unwrap();
        self.nummer += 1;
    }
    fn ort(&mut self, nr: usize, [x, y, z]: [f64; 3]) {
        writeln!(self.out, "{}\n{x:.5}\n{}\n{y:.5}\n{}\n{z:.4}", 10 + nr, 20 + nr, 30 + nr).unwrap();
    }
    fn ring(&mut self, layer: &str, punkte: &[Pt]) {
        self.objekt("LWPOLYLINE", layer);
        writeln!(self.out, "100\nAcDbPolyline\n90\n{}\n70\n1", punkte.len()).unwrap();
        for p in punkte {
            let [x, y] = self.l.rahmen.gitter(*p);
            writeln!(self.out, "10\n{x:.5}\n20\n{y:.5}").unwrap();
        }
    }
    fn linie(&mut self, layer: &str, a: [f64; 3], b: [f64; 3]) {
        let (a, b) = (self.xyz(a), self.xyz(b));
        self.objekt("LINE", layer);
        self.out.push_str("100\nAcDbLine\n");
        self.ort(0, a);
        self.ort(1, b);
    }
    fn dreieck(&mut self, layer: &str, d: [[f64; 3]; 3]) {
        let v = d.map(|p| self.xyz(p));
        self.objekt("3DFACE", layer);
        self.out.push_str("100\nAcDbFace\n");
        // Der vierte Punkt wiederholt den dritten.
        for (i, p) in [v[0], v[1], v[2], v[2]].into_iter().enumerate() {
            self.ort(i, p);
        }
    }
    fn punkt(&mut self, layer: &str, p: [f64; 3]) {
        let p = self.xyz(p);
        self.objekt("POINT", layer);
        self.out.push_str("100\nAcDbPoint\n");
        self.ort(0, p);
    }
    /// Einzeiliger Text ab dem Ort nach rechts.
    fn text(&mut self, layer: &str, p: [f64; 3], hoehe: f64, t: &str) {
        let p = self.xyz(p);
        self.objekt("TEXT", layer);
        self.out.push_str("100\nAcDbText\n");
        self.ort(0, p);
        writeln!(self.out, "40\n{hoehe}\n1\n{}\n100\nAcDbText", ascii(t)).unwrap();
    }
}
fn v(p: Pt, z: f64) -> [f64; 3] {
    [p.x, p.y, z]
}

pub(super) fn schreiben(l: &Lagebild) -> R<String> {
    l.ausgabe_pruefen()?;
    let alle: Vec<Pt> = l
        .grenze
        .iter()
        .copied()
        .chain(l.punkte.iter().map(|p| p.ort))
        .chain(l.leitungen.iter().flat_map(|z| z.punkte.iter().map(|p| p.0)))
        .chain(l.schaechte.iter().map(|s| s.ort))
        .chain(l.schnitte.iter().flat_map(|s| [s.von, s.bis]))
        .collect();
    let Some(erst) = alle.first() else { return Err("Es gibt weder Gelände noch Absteckpunkte.".into()) };
    let g = |p: &Pt| l.rahmen.gitter(*p);
    let [lo, hi] = alle.iter().map(g).fold([g(erst); 2], |[lo, hi], p| {
        [[lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]]
    });
    // Der gemeinsame Kopf zählt Y nach unten.
    let kopf = dxf_anfang(Pt::new(lo[0], -hi[1]), Pt::new(hi[0], -lo[1]), &LAYER, &[]);
    let mut b = Blatt { out: String::new(), nummer: 256, l };
    let r = &l.rahmen;
    for t in [
        "KIONOV.plan, Lageplan und Absteckung".to_owned(),
        format!("Lagebezug {}, Achsen Ost und Nord, Einheit Meter", r.lage),
        format!("Höhenbezug {}", r.hoehenname()),
        format!("Planstand {}", stand::kurz(l)),
    ] {
        writeln!(b.out, "999\n{}", ascii(&t)).unwrap();
    }
    b.out.push_str(&kopf);
    if let Some(n) = l.gelaende().filter(|_| r.hoehen) {
        for d in n.ecken() {
            b.dreieck("GELAENDE_NETZ", d);
        }
    }
    if !l.grenze.is_empty() {
        b.ring("GELAENDE_GRENZE", &l.grenze);
    }
    for g in &l.gebaeude {
        b.ring("GEBAEUDE_AUSSENFLUCHT", &g.ring);
    }
    for w in &l.wege {
        for q in w.querschnitte.windows(2) {
            for (layer, p, q) in [
                ("WEG_ACHSE", q[0].achse, q[1].achse),
                ("WEG_RAND", q[0].links, q[1].links),
                ("WEG_RAND", q[0].rechts, q[1].rechts),
            ] {
                b.linie(layer, p, q);
            }
        }
    }
    for s in &l.stellflaechen {
        for i in 0..4 {
            b.linie("STELLPLATZ", s.ecken[i], s.ecken[(i + 1) % 4]);
        }
    }
    for z in &l.leitungen {
        for w in z.punkte.windows(2) {
            let ((p, a), (q, c)) = (w[0], w[1]);
            match a.zip(c) {
                Some((a, c)) => {
                    let layer = if z.zustand == Zustand::Geplant { "LEITUNG_GEPLANT" } else { "LEITUNG_VORHANDEN" };
                    b.linie(layer, v(p, a.z), v(q, c.z));
                }
                None => b.linie("LEITUNG_OHNE_HOEHE", v(p, 0.), v(q, 0.)),
            }
        }
    }
    for s in &l.schnitte {
        b.linie("SCHNITTLINIE", v(s.von, 0.), v(s.bis, 0.));
        b.text("SCHNITTLINIE", v(s.von, 0.), 0.4, &s.name);
    }
    for p in &l.punkte {
        let layer = if p.hoehe.is_some() { "ABSTECKPUNKT" } else { "ABSTECKPUNKT_OHNE_HOEHE" };
        b.punkt(layer, v(p.ort, p.hoehe.unwrap_or(0.)));
        let z = p.hoehe.map_or("Höhe offen".into(), |z| de(z, 3));
        b.text("ABSTECKPUNKT_NUMMER", v(p.ort, 0.), 0.15, &format!("{}  {z}", p.nummer));
    }
    // Hinweise für Menschen, unterhalb der Zeichnung.
    let mut texte = vec![format!("Lagebezug {}, Höhenbezug {}", r.lage, r.hoehenname())];
    texte.extend(l.offen.iter().cloned());
    for (i, t) in texte.iter().enumerate() {
        let p = r.lokal([lo[0], lo[1] - 1. - 0.6 * i as f64]);
        b.text("HINWEIS", v(p, 0.), 0.3, t);
    }
    b.out.push_str(DXF_ENDE);
    Ok(b.out.replace('\n', "\r\n"))
}
