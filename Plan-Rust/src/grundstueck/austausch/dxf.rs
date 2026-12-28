//! LAND-15 · Flurstücke, Entwürfe und Umgebung als ASCII-DXF in Metern.
//!
//! Grenzen sind geschlossene Polylinien, amtliche Flurstücke und Entwürfe
//! liegen auf getrennten Layern. Jede Linie trägt ihre Angaben als Zusatzdaten
//! (XDATA). DXF kennt kein Feld für das Bezugssystem, es steht deshalb als
//! Text in der Zeichnung. Den Projektstand liest nur PLAN, er steht in
//! Kommentaren (Gruppencode 999) am Anfang der Datei.
use super::*;
use crate::export::{dxf_anfang, DXF_ENDE};
use crate::grundstueck::umgebung::Ebenenart;
use std::fmt::Write;

const APP: &str = "KIONOV_PLAN";
const STAND: &str = "KIONOV-STAND ";
/// Zusatzdaten dürfen höchstens 255 Bytes je Zeile haben.
const ZEILE: usize = 200;

const AMTLICH: [&str; 3] = ["FLURSTUECK_AMTLICH", "FLURSTUECK_AMTLICH_INNENRING", "FLURSTUECK_AMTLICH_NAME"];
const ENTWURF: [&str; 3] = ["FLURSTUECK_ENTWURF", "FLURSTUECK_ENTWURF_INNENRING", "FLURSTUECK_ENTWURF_NAME"];
const UMGEBUNG_NAME: &str = "UMGEBUNG_NAME";
const HINWEIS: &str = "KIONOV_HINWEIS";

fn layer(a: Ebenenart) -> (&'static str, u8) {
    match a {
        Ebenenart::Strasse => ("UMGEBUNG_STRASSE", 8),
        Ebenenart::Nachbar => ("UMGEBUNG_NACHBAR", 34),
        Ebenenart::Baum => ("UMGEBUNG_BAUM", 3),
        Ebenenart::Gewaesser => ("UMGEBUNG_GEWAESSER", 5),
        Ebenenart::Luftbild => ("UMGEBUNG_LUFTBILD", 6),
        Ebenenart::Vermessung => ("UMGEBUNG_VERMESSUNG", 4),
    }
}

// ---------------------------------------------------------------- Texte

/// Zerlegt einen Text in Zeilen aus reinem ASCII. Alle anderen Zeichen stehen
/// als `\U+XXXX`, wie es DXF vorsieht. Auch Leerzeichen am Rand einer Zeile
/// werden so geschrieben, sonst gingen sie beim Lesen verloren.
fn zeilen(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for c in text.chars() {
        let mut code = String::new();
        if (c.is_ascii_graphic() || c == ' ') && !matches!(c, '\\' | '^' | '%') {
            code.push(c);
        } else {
            for u in c.encode_utf16(&mut [0; 2]) {
                write!(code, "\\U+{u:04X}").unwrap();
            }
        }
        if out[out.len() - 1].len() + code.len() > ZEILE {
            out.push(String::new());
        }
        let letzte = out.len() - 1;
        out[letzte].push_str(&code);
    }
    for z in &mut out {
        if let Some(rest) = z.strip_prefix(' ') {
            *z = format!("\\U+0020{rest}");
        }
        if let Some(rest) = z.strip_suffix(' ') {
            *z = format!("{rest}\\U+0020");
        }
    }
    out
}
fn klartext(text: &str) -> R<String> {
    let mut out: Vec<u16> = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("\\U+") {
        out.extend(rest[..i].encode_utf16());
        let zeichen = rest.get(i + 3..i + 7).and_then(|h| u16::from_str_radix(h, 16).ok());
        out.push(zeichen.ok_or("DXF: Sonderzeichen nicht lesbar.")?);
        rest = &rest[i + 7..];
    }
    out.extend(rest.encode_utf16());
    String::from_utf16(&out).map_err(|_| "DXF: Sonderzeichen nicht lesbar.".into())
}

// ------------------------------------------------------------- Schreiben

struct Blatt {
    out: String,
    nummer: u32,
}
impl Blatt {
    fn objekt(&mut self, art: &str, layer: &str) {
        writeln!(self.out, "0\n{art}\n5\n{:X}\n100\nAcDbEntity\n8\n{layer}", self.nummer).unwrap();
        self.nummer += 1;
    }
    fn linie(&mut self, layer: &str, punkte: &[XY], geschlossen: bool) {
        self.objekt("LWPOLYLINE", layer);
        writeln!(self.out, "100\nAcDbPolyline\n90\n{}\n70\n{}", punkte.len(), geschlossen as u8).unwrap();
        for [x, y] in punkte {
            writeln!(self.out, "10\n{x}\n20\n{y}").unwrap();
        }
    }
    fn punkt(&mut self, layer: &str, [x, y]: XY) {
        self.objekt("POINT", layer);
        writeln!(self.out, "100\nAcDbPoint\n10\n{x}\n20\n{y}\n30\n0").unwrap();
    }
    /// Einzeiliger Text, mittig um den Ort.
    fn text(&mut self, layer: &str, [x, y]: XY, hoehe: f64, text: &str) {
        self.objekt("TEXT", layer);
        let t = &zeilen(text)[0];
        writeln!(self.out, "100\nAcDbText\n10\n{x}\n20\n{y}\n30\n0\n40\n{hoehe}\n1\n{t}\n72\n1\n11\n{x}\n21\n{y}\n31\n0\n100\nAcDbText\n73\n2").unwrap();
    }
    /// Angaben zum zuletzt geschriebenen Objekt.
    fn zusatz(&mut self, angaben: &Angaben) {
        writeln!(self.out, "1001\n{APP}").unwrap();
        for (k, v) in angaben {
            for (i, z) in zeilen(&format!("{k}={v}")).iter().enumerate() {
                writeln!(self.out, "1000\n{}{z}", if i == 0 { "" } else { "+" }).unwrap();
            }
        }
    }
}

/// Ort für die Beschriftung, innerhalb der Grenze und außerhalb der
/// Innenringe: die Mitte des breitesten waagrechten Streifens.
fn schriftort(f: &Flurstueck) -> XY {
    let Some([unten, oben]) = pruefung::rahmen(f.aussen.iter()) else { return f.aussen[0] };
    let mut best = (0., f.aussen[0]);
    for i in [4, 3, 5, 2, 6, 1, 7] {
        let y = unten[1] + (oben[1] - unten[1]) * i as f64 / 8.;
        let mut xs: Vec<f64> = f
            .ringe()
            .flat_map(|r| flurstuecke::kanten(r))
            .filter(|(a, b)| (a[1] > y) != (b[1] > y))
            .map(|(a, b)| a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]))
            .collect();
        xs.sort_by(f64::total_cmp);
        for p in xs.chunks_exact(2) {
            if p[1] - p[0] > best.0 + 1e-6 {
                best = (p[1] - p[0], [(p[0] + p[1]) * 0.5, y]);
            }
        }
    }
    best.1
}
fn hoehentext(o: &Objekt, system: &str) -> String {
    let h: Vec<String> = [("Gelände", o.hoehen.gelaende), ("Traufe", o.hoehen.traufe), ("oben", o.hoehen.oben)]
        .into_iter()
        .filter_map(|(t, h)| h.map(|h| format!("{t} {} m", de(h, 2))))
        .collect();
    if h.is_empty() { o.name.clone() } else { format!("{} · {} ({system})", o.name, h.join(", ")) }
}

pub(super) fn schreiben(i: &Inhalt) -> R<String> {
    let alle = i.merkmale.iter().flat_map(|m| match m {
        Merkmal::Flur(p, _) => &p.flurstueck.aussen,
        Merkmal::Umgebung(_, o) => &o.punkte,
    });
    let [lo, hi] = pruefung::rahmen(alle).ok_or(OHNE_KATASTER)?;
    let hinweise = i.kopf.hinweise();
    let unten = lo[1] - 4. - 1.5 * hinweise.len() as f64;

    let mut layers: Vec<(&str, u8)> = AMTLICH.map(|l| (l, 7)).into_iter().chain(ENTWURF.map(|l| (l, 30))).collect();
    layers.extend(Ebenenart::ALLE.map(layer));
    layers.extend([(UMGEBUNG_NAME, 8), (HINWEIS, 7)]);

    let mut out = String::new();
    for h in &hinweise {
        writeln!(out, "999\n{}", zeilen(h)[0]).unwrap();
    }
    let stand = serde_json::to_string(&i.kopf).map_err(|e| e.to_string())?;
    for z in zeilen(&stand) {
        writeln!(out, "999\n{STAND}{z}").unwrap();
    }
    // Der gemeinsame Kopf zählt Y nach unten.
    out.push_str(&dxf_anfang(Pt::new(lo[0], -hi[1]), Pt::new(hi[0], -unten), &layers, &[APP]));
    let mut b = Blatt { out, nummer: 256 };
    for m in &i.merkmale {
        let a = angaben(&i.kopf, m);
        match m {
            Merkmal::Flur(p, _) => {
                let f = &p.flurstueck;
                let l = if p.entwurf { ENTWURF } else { AMTLICH };
                for (n, r) in f.ringe().enumerate() {
                    b.linie(l[n.min(1)], r, true);
                    let mut a = a.clone();
                    a.push(("ring".into(), n.to_string()));
                    b.zusatz(&a);
                }
                let name = if p.entwurf { format!("{} · Entwurf", f.kennung) } else { f.kennung.clone() };
                b.text(l[2], schriftort(f), 1., &name);
            }
            Merkmal::Umgebung(ebene, o) => {
                let e = i.kopf.ebenen.iter().find(|e| e.name == *ebene).ok_or_else(|| format!("Ebene {ebene} fehlt."))?;
                let l = layer(e.art).0;
                let ort = match o.form {
                    Form::Punkt => {
                        b.punkt(l, o.punkte[0]);
                        [o.punkte[0][0], o.punkte[0][1] + 1.]
                    }
                    Form::Linie => {
                        b.linie(l, &o.punkte, false);
                        o.punkte[o.punkte.len() / 2]
                    }
                    Form::Flaeche => {
                        b.linie(l, &o.punkte, true);
                        pruefung::mitte(o.punkte.iter())
                    }
                };
                b.zusatz(&a);
                b.text(UMGEBUNG_NAME, ort, 0.6, &hoehentext(o, &e.hoehensystem));
            }
        }
    }
    for (n, h) in hinweise.iter().enumerate() {
        b.text(HINWEIS, [(lo[0] + hi[0]) * 0.5, lo[1] - 4. - 1.5 * n as f64], 0.8, h);
    }
    b.out.push_str(DXF_ENDE);
    Ok(b.out.replace('\n', "\r\n"))
}

// ----------------------------------------------------------------- Lesen

/// Auch ohne Kommentare erkennbar, etwa nach dem Speichern in einem anderen
/// Programm. Sonst käme ein Entwurf als amtliches Kataster zurück.
pub(super) fn erkannt(text: &str) -> bool {
    text.contains(APP) || text.contains(ENTWURF[0])
}

pub(super) fn lesen(text: &str) -> R<Inhalt> {
    if !erkannt(text) {
        return Err(FREMD.into());
    }
    let paare = einlesen::dxf_paare(text)?;
    let stand: String = paare.iter().filter(|p| p.0 == 999).filter_map(|p| p.1.strip_prefix(STAND)).collect();
    if stand.is_empty() {
        return Err("Der Datei fehlt der Projektstand mit den Entwurfsschritten. Vermutlich hat ein anderes Programm sie neu gespeichert. Bitte die Datei direkt aus PLAN verwenden.".into());
    }
    if !paare.windows(2).any(|w| w[0] == (9, "$INSUNITS") && w[1] == (70, "6")) {
        return Err("Die Einheit der Datei wurde geändert. PLAN schreibt und liest den Austausch in Metern.".into());
    }
    let stand: Value = serde_json::from_str(&klartext(&stand)?).map_err(|e| format!("Der Projektstand in der Datei ist nicht lesbar: {e}"))?;
    let kopf = Kopf::lesen(&stand)?;
    let anfaenge: Vec<usize> = (0..paare.len()).filter(|&i| paare[i].0 == 0).chain([paare.len()]).collect();
    let mut merkmale: Vec<Merkmal> = Vec::new();
    for w in anfaenge.windows(2) {
        let (art, teil) = (paare[w[0]].1, &paare[w[0] + 1..w[1]]);
        if !matches!(art, "LWPOLYLINE" | "POLYLINE" | "LINE" | "POINT") {
            continue;
        }
        objekt(&kopf, art, teil, &mut merkmale)?;
    }
    Ok(Inhalt { kopf, merkmale })
}

fn objekt(kopf: &Kopf, art: &str, teil: &[(i32, &str)], merkmale: &mut Vec<Merkmal>) -> R<()> {
    let mut roh: Vec<String> = Vec::new();
    let (mut ebene, mut geschlossen, mut x) = ("", false, None);
    let mut punkte: Vec<XY> = Vec::new();
    let zahl = |t: &str| t.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or("DXF: Koordinate nicht lesbar.");
    let eigen = teil.contains(&(1001, APP));
    for &(k, v) in teil {
        match k {
            8 => ebene = v,
            70 => geschlossen = v == "1",
            10 => x = Some(zahl(v)?),
            20 => punkte.push([x.take().ok_or("DXF: Koordinate nicht lesbar.")?, zahl(v)?]),
            42 if zahl(v)? != 0. => return Err("Die Datei enthält Bögen, die nicht aus PLAN stammen.".into()),
            1000 => match (v.strip_prefix('+'), roh.last_mut()) {
                (Some(rest), Some(letzte)) => letzte.push_str(rest),
                _ => roh.push(v.to_owned()),
            },
            _ => {}
        }
    }
    if !eigen || art == "LINE" || art == "POLYLINE" {
        return Err(format!("Auf dem Layer {ebene} liegt eine Linie ohne Angaben aus PLAN. Die Datei wurde verändert."));
    }
    let mut a: Angaben = Vec::new();
    for z in &roh {
        let z = klartext(z)?;
        let (k, v) = z.split_once('=').ok_or("DXF: Zusatzdaten nicht lesbar.")?;
        a.push((k.to_owned(), v.to_owned()));
    }
    let ring = a.iter().position(|x| x.0 == "ring").map(|i| a.remove(i).1);
    let form = match (art, geschlossen) {
        ("POINT", _) => Form::Punkt,
        (_, false) => Form::Linie,
        _ => Form::Flaeche,
    };
    if form == Form::Punkt && punkte.len() != 1 {
        return Err("DXF: Punkt ohne Lage.".into());
    }
    let m = merkmal_lesen(&a, form, vec![punkte])?;
    // Status und Layer müssen dasselbe sagen.
    let soll = match &m {
        Merkmal::Flur(p, _) => {
            let l = if p.entwurf { ENTWURF } else { AMTLICH };
            l[usize::from(ring.as_deref() != Some("0"))]
        }
        Merkmal::Umgebung(e, _) => kopf.ebenen.iter().find(|x| x.name == *e).map_or("", |x| layer(x.art).0),
    };
    if ebene != soll {
        return Err(format!("Ein Objekt auf dem Layer {ebene} gehört laut seinen Angaben nicht dorthin. Die Datei wurde verändert."));
    }
    match (m, ring.as_deref()) {
        // Innenringe folgen direkt auf ihre Außengrenze.
        (Merkmal::Flur(neu, _), Some(n)) if n != "0" => match merkmale.last_mut() {
            Some(Merkmal::Flur(p, _))
                if p.flurstueck.kennung == neu.flurstueck.kennung && p.entwurf == neu.entwurf && n.parse::<usize>() == Ok(p.flurstueck.innen.len() + 1) =>
            {
                p.flurstueck.innen.push(neu.flurstueck.aussen)
            }
            _ => return Err(format!("{}: Ein Innenring steht ohne seine Außengrenze.", neu.flurstueck.kennung)),
        },
        (m, _) => merkmale.push(m),
    }
    Ok(())
}
