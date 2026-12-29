//! LAND-12 · Lageplan als LandXML 1.2: Punkte, Geländenetze und Wegachsen.
//!
//! LandXML ordnet Koordinaten als Nord, Ost, Höhe. Alle Werte stehen im
//! Lagebezug des Plans. Längen und Radien der Achsen sind deshalb mit dem
//! Maßstab des Gitters gerechnet.
use super::lagebild::Lagebild;
use super::*;
use crate::gelaende::erdarbeit::hanghaus::formen::lageplan::{Element, Weg};
use std::fmt::Write;

fn xml(t: &str) -> String {
    let mut out = String::new();
    for c in t.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

struct Datei<'a> {
    out: String,
    l: &'a Lagebild,
}
impl Datei<'_> {
    fn zeile(&mut self, tiefe: usize, t: &str) {
        writeln!(self.out, "{:1$}{t}", "", tiefe * 2).unwrap();
    }
    fn lage(&self, p: Pt) -> String {
        let [e, n] = self.l.rahmen.gitter(p);
        format!("{n:.5} {e:.5}")
    }
    /// `name` ist zugleich die Kennung der Fläche.
    fn netz(&mut self, name: &str, beschreibung: &str, n: &Netz) {
        let z = |f: fn(f64, f64) -> f64, start| n.punkte.iter().map(|p| p[2]).fold(start, f);
        let (lo, hi) = (z(f64::min, f64::INFINITY), z(f64::max, f64::NEG_INFINITY));
        self.zeile(2, &format!("<Surface name=\"{name}\" desc=\"{beschreibung}\">"));
        self.zeile(3, &format!("<Definition surfType=\"TIN\" elevMin=\"{lo:.4}\" elevMax=\"{hi:.4}\">"));
        self.zeile(4, "<Pnts>");
        for (i, p) in n.punkte.iter().enumerate() {
            let t = format!("<P id=\"{}\">{} {:.4}</P>", i + 1, self.lage(Pt::new(p[0], p[1])), p[2]);
            self.zeile(5, &t);
        }
        self.zeile(4, "</Pnts>");
        self.zeile(4, "<Faces>");
        for d in &n.dreiecke {
            // Nord zeigt nach oben, die Zeichnung nach unten. Damit wechselt der
            // Umlaufsinn und die Dreiecke bleiben von oben gesehen gleich.
            self.zeile(5, &format!("<F>{} {} {}</F>", d[0] + 1, d[2] + 1, d[1] + 1));
        }
        self.zeile(4, "</Faces>");
        self.zeile(3, "</Definition>");
        self.zeile(2, "</Surface>");
    }
    fn achse(&mut self, w: &Weg) {
        let k = self.l.rahmen.massstab();
        self.zeile(2, &format!("<Alignment name=\"{}\" desc=\"{}\" length=\"{:.4}\" staStart=\"0\">", xml(&w.name), xml(w.art), w.laenge * k));
        self.zeile(3, "<CoordGeom>");
        for e in &w.elemente {
            match *e {
                Element::Gerade { a, b } => {
                    let t = format!("<Line length=\"{:.4}\"><Start>{}</Start><End>{}</End></Line>", a.dist(b) * k, self.lage(a), self.lage(b));
                    self.zeile(4, &t);
                }
                Element::Bogen { a, m, b, rechts } => {
                    let t = format!(
                        "<Curve rot=\"{}\" crvType=\"arc\" radius=\"{:.4}\"><Start>{}</Start><Center>{}</Center><End>{}</End></Curve>",
                        if rechts { "cw" } else { "ccw" },
                        a.dist(m) * k,
                        self.lage(a),
                        self.lage(m),
                        self.lage(b)
                    );
                    self.zeile(4, &t);
                }
            }
        }
        self.zeile(3, "</CoordGeom>");
        if self.l.rahmen.hoehen {
            self.zeile(3, "<Profile>");
            self.zeile(4, &format!("<ProfAlign name=\"{}\">", xml(&w.name)));
            let mut vorher = f64::NEG_INFINITY;
            for g in &w.gradiente {
                // Eine Stufe braucht im Format zwei verschiedene Stationen.
                let s = (g[0] * k).max(vorher + 0.001);
                vorher = s;
                self.zeile(5, &format!("<PVI>{s:.4} {:.4}</PVI>", g[1]));
            }
            self.zeile(4, "</ProfAlign>");
            self.zeile(3, "</Profile>");
        }
        self.zeile(2, "</Alignment>");
    }
}

/// `datum` ist der Tag der Ausgabe.
pub(super) fn schreiben(l: &Lagebild, datum: &str) -> R<String> {
    l.ausgabe_pruefen()?;
    let mut d = Datei { out: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"), l };
    d.zeile(
        0,
        &format!("<LandXML xmlns=\"http://www.landxml.org/schema/LandXML-1.2\" version=\"1.2\" date=\"{datum}\" time=\"00:00:00\" language=\"German\" readOnly=\"false\">"),
    );
    d.zeile(1, "<Units>");
    d.zeile(2, "<Metric areaUnit=\"squareMeter\" linearUnit=\"meter\" volumeUnit=\"cubicMeter\" temperatureUnit=\"celsius\" pressureUnit=\"HPA\" angularUnit=\"decimal degrees\" directionUnit=\"decimal degrees\"/>");
    d.zeile(1, "</Units>");
    let r = &l.rahmen;
    let mut bezug = format!("<CoordinateSystem desc=\"{}\"", xml(&r.lage));
    if let Some(e) = r.epsg {
        write!(bezug, " epsgCode=\"{e}\"").unwrap();
    }
    if let Some(h) = &r.hoehenbezug {
        write!(bezug, " verticalDatum=\"{}\"", xml(h)).unwrap();
    }
    d.zeile(1, &format!("{bezug}/>"));
    d.zeile(1, &format!("<Project name=\"{}\" desc=\"Planstand {}\"/>", xml(&l.projekt), stand::kurz(l)));
    d.zeile(1, "<Application name=\"KIONOV.plan\"/>");
    if !l.punkte.is_empty() {
        d.zeile(1, "<CgPoints name=\"Absteckung\">");
        for p in &l.punkte {
            let z = p.hoehe.map(|z| format!(" {z:.4}")).unwrap_or_default();
            let was = xml(&format!("{} · {}", p.beschreibung, if p.hoehe.is_some() { p.bezug } else { "Höhe offen" }));
            let t = format!("<CgPoint name=\"{}\" desc=\"{was}\">{}{z}</CgPoint>", xml(&p.nummer), d.lage(p.ort));
            d.zeile(2, &t);
        }
        d.zeile(1, "</CgPoints>");
    }
    if let (Some(b), true) = (&l.bestand, r.hoehen) {
        d.zeile(1, "<Surfaces>");
        // Programme, die nur eine Fläche lesen, sollen die Planung bekommen.
        if let Some(p) = &l.planung {
            d.netz("Planung", "Geplantes Gelände", p);
        }
        d.netz("Bestand", "Aufgenommenes Gelände", b);
        d.zeile(1, "</Surfaces>");
    }
    if !l.wege.is_empty() {
        d.zeile(1, "<Alignments>");
        for w in &l.wege {
            d.achse(w);
        }
        d.zeile(1, "</Alignments>");
    }
    d.zeile(0, "</LandXML>");
    Ok(d.out)
}
