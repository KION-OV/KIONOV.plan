//! PLN-17 · Deckenplan je Geschoss: Bekleidung mit Unterkante, Raster,
//! Revisionsöffnungen, Leuchten und Luftauslässe mit Lagemaßen.
use super::bodenplan::{lesen, offene_flaeche};
use super::geruest::*;
use super::hoehe::{self, Angabe, Stand};
use super::mass::Kette;
use super::raumflaechen::{enthaelt, Geschoss, Raum, Stueck};
use super::stift::{schrift, Stift, Strichart, ANGABE, GRAU, PAPIER, TINTE};
use super::Stil;
use crate::ausbau::ansicht::komma;
use crate::ausbau::felder::{Felder, Luke};
use crate::ausbau::geometrie::{inhalt, raender, Flaeche};
use crate::ausbau::{Art, Ausbau};
use crate::kern::{Item, Kind, Pt};
use crate::planblatt::{width, Drawing};
use crate::planbuch::blattangaben::Gruppe;
use crate::planbuch::blattarten::{Angebot, Blattart, Vorlage, Zeichnung};
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};

pub(crate) static BLATTART: Blattart = Blattart {
    name: "deckenplan",
    kuerzel: "DP",
    massstaebe: &[50, 20, 100],
    titel: |m, b, o| geschosstitel(m.t("Deckenplan", "Pianta dei soffitti", "Reflected ceiling plan", "Plan des plafonds"), b, o),
    angebot: |doc, b| geschosse(doc, b).into_iter().map(|objekt| Angebot { objekt, massstab: 50, im_satz: false }).collect(),
    zeichnen,
    ausfuehrung: true,
};

/// Abstand der Maßketten vom Rand des Raums auf dem Papier.
const KETTE: f32 = 6.;

fn zeichnen(v: &Vorlage<'_>) -> Result<Zeichnung, String> {
    let (g, d) = lesen(v)?;
    let mitte = kasten(d.items.iter().flat_map(|i| [i.a, i.b])).map_or(Pt::default(), |k| (k[0] + k[1]) * 0.5);
    let mut b = Blatt::neu(v, mitte);
    b.grundriss(g.ix);
    b.waende(d);
    let punkte: Vec<&Item> = d.items.iter().filter(|i| matches!(i.kind, Kind::Light | Kind::Air)).collect();
    for r in &g.raeume {
        for s in &r.decke.stuecke {
            b.rand(&s.flaeche, Strichart::Voll, Stift::Ansicht, TINTE);
            raster(&mut b, &g, s);
        }
        offene_flaeche(&mut b, &r.decke, "decke-offen", "Decke ohne festgelegte Bekleidung");
    }
    for r in &g.raeume {
        let hier: Vec<&Item> = punkte.iter().copied().filter(|i| enthaelt(&r.form, i.a)).collect();
        auslaesse(&mut b, r, &hier);
    }
    for r in &g.raeume {
        stempel(&mut b, &g, r);
    }
    for i in punkte.iter().filter(|i| !g.raeume.iter().any(|r| enthaelt(&r.form, i.a))) {
        b.offen(format!("Eine {} bei x {} / y {} m liegt in keinem Raum.", wort(i), komma(i.a.x, 2), komma(i.a.y, 2)));
    }
    summen(&mut b, &g, &punkte);
    for m in &g.meldungen {
        b.offen(m.clone());
    }
    luecken(&mut b, &g);
    let hinweise = [
        "Lage wie im Grundriss, Blick nach oben an die Decke.",
        "Maße in den Räumen ab verputzter Wand, bei Bekleidungen ab deren Oberfläche.",
        "Flächen netto nach Raumbuch.",
    ];
    Ok(b.fertig(&hinweise))
}

fn wort(i: &Item) -> &'static str {
    if i.kind == Kind::Light { "Leuchte" } else { "Luftöffnung" }
}

/// Raster mit Randfeldern und Revisionsöffnungen.
fn raster(b: &mut Blatt, g: &Geschoss, s: &Stueck) {
    let Some(l) = g.lage(s.ausbau) else { return };
    if let Some(f) = &l.felder {
        for (p, q) in &f.fugen {
            b.linie(*p, *q, Strichart::Voll, Stift::Fein, GRAU);
        }
        b.erklaeren(Gruppe::Linie, "deckenraster", "Deckenraster", |d, stil| {
            let w = Stift::Fein.mm(stil.massstab);
            for x in [0., 5., 10.] {
                d.line(pos2(x, 0.), pos2(x, 5.), w, GRAU);
            }
            for y in [0., 5.] {
                d.line(pos2(0., y), pos2(10., y), w, GRAU);
            }
        });
        rasterkette(b, &l.umriss, f, s.ausbau);
    }
    for (i, k) in l.luken.iter().enumerate() {
        luke(b, &l.umriss, k, &format!("revision:{}:{i}", s.ausbau));
    }
}

/// Randfeld, ganze Felder, Randfeld in beiden Richtungen, an der unteren und
/// rechten Seite des Raums.
fn rasterkette(b: &mut Blatt, f: &Flaeche, felder: &Felder, id: u32) {
    let u = laengsrichtung(f);
    let v = Pt::new(-u.y, u.x);
    for (n, (laengs, quer)) in [(u, v), (v, u)].into_iter().enumerate() {
        // Fugen quer zur Messrichtung.
        let mut an: Vec<f64> = felder
            .fugen
            .iter()
            .filter(|(p, q)| dot(richtung(*p, *q), laengs).abs() < 1e-3)
            .map(|(p, _)| dot(*p, laengs))
            .collect();
        an.sort_by(f64::total_cmp);
        let (Some(&erste), Some(&letzte)) = (an.first(), an.last()) else { continue };
        let ende = raender(f).iter().map(|(p, _)| dot(*p, quer)).fold(f64::NEG_INFINITY, f64::max);
        let zeile = ende - papier(b, KETTE);
        let k = b.kennung.ausbau(id).map_or("Decke".to_owned(), |a| a.kuerzel.clone());
        let was = format!("Raster {k}, Randfeld");
        let ziele = [erste, letzte].map(|x| (x, None, b.messen(laengs * x + quer * zeile, laengs, &was, None)));
        kette(b, f, laengs, quer, zeile, &ziele, &format!("raster:{id}:{n}"), &format!("Raster {k}"));
    }
}
/// Papiermillimeter in Metern.
fn papier(b: &Blatt, mm: f32) -> f64 {
    f64::from(mm) * f64::from(b.stil.massstab) / 1000.
}

/// Maßkette durch den Raum auf der Höhe `zeile` quer zu `laengs`. Sie beginnt
/// und endet an den Raumrändern. Ein Ziel nennt seine Lage, das Ende seiner
/// Hilfslinie und die Nummer aus [`Blatt::messen`].
#[allow(clippy::too_many_arguments)]
fn kette(b: &mut Blatt, f: &Flaeche, laengs: Pt, quer: Pt, zeile: f64, ziele: &[(f64, Option<f64>, u32)], key: &str, name: &str) -> bool {
    let Some(&(x0, ..)) = ziele.first() else { return true };
    let kanten = raender(f);
    let ort = |x: f64| laengs * x + quer * zeile;
    let (Some(l), Some(r)) = (strahl(&kanten, ort(x0), laengs * -1.), strahl(&kanten, ort(x0), laengs)) else { return false };
    let mut st: Vec<(f64, Option<f64>)> = vec![(x0 - l, None), (x0 + r, None)];
    if ziele.iter().any(|z| z.0 < x0 - l - 1e-6 || z.0 > x0 + r + 1e-6) {
        return false;
    }
    st.extend(ziele.iter().map(|z| (z.0, z.1)));
    st.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut fertig: Vec<(f64, Option<f64>)> = Vec::new();
    for s in st {
        match fertig.last_mut() {
            // Dieselbe Kante, die nähere Hilfslinie reicht.
            Some(k) if s.0 - k.0 < 0.0005 => {
                if s.1.is_some_and(|n| k.1.is_none_or(|a| (n - zeile).abs() < (a - zeile).abs())) {
                    k.1 = s.1;
                }
            }
            _ => fertig.push(s),
        }
    }
    let null = fertig[0].0;
    let stationen: Vec<f64> = fertig.iter().map(|s| s.0 - null).collect();
    let hilfe: Vec<Vec2> = fertig.iter().map(|s| s.1.map_or(Vec2::ZERO, |z| vek(quer) * b.stil.mm(z - zeile))).collect();
    let (p, q) = (b.at(ort(null)), b.at(ort(fertig[fertig.len() - 1].0)));
    let teile: Vec<(f64, u32)> = ziele.iter().map(|z| (z.0, z.2)).collect();
    b.kette(&Kette::neu(p, vek(laengs), &stationen, key).hilfslinien(hilfe), laengs, name, &teile);
    b.belegt.push(Rect::from_two_pos(p, q).expand(3.6));
    true
}

fn luke(b: &mut Blatt, f: &Flaeche, l: &Luke, key: &str) {
    let p = l.ecken.map(|p| b.at(p));
    let w = b.breite(Stift::Schnitt);
    super::stift::umriss(&mut b.bild, &p, Strichart::Voll, w, TINTE);
    let fein = b.breite(Stift::Fein);
    b.bild.line(p[0], p[2], fein, TINTE);
    b.erklaeren(Gruppe::Zeichen, "revision", "Revisionsöffnung", |d, stil| {
        let r = Rect::from_min_size(pos2(2.5, 0.), Vec2::splat(5.));
        d.border(r, TINTE, Stift::Schnitt.mm(stil.massstab));
        d.line(r.left_top(), r.right_bottom(), Stift::Fein.mm(stil.massstab), TINTE);
    });
    let kasten = Rect::from_points(&p);
    b.belegt.push(kasten.expand(1.));
    let m = l.ecken.iter().fold(Pt::default(), |s, p| s + *p * 0.25);
    let kanten = raender(f);
    for (n, u) in [richtung(l.ecken[0], l.ecken[1]), richtung(l.ecken[1], l.ecken[2])].into_iter().enumerate() {
        b.abstand(&kanten, m, u, &format!("{key}:mass{n}"), "Revisionsöffnung", None);
    }
    let von = b.bild.marks.len();
    let t = format!("Rev. {} × {} cm", komma(l.mass[0] * 100., 1), komma(l.mass[1] * 100., 1)).replace(",0", "");
    let ort = pos2(kasten.center().x, kasten.bottom() + 2.4);
    schrift(&mut b.bild, ort, t, ANGABE, false, 0.);
    b.bild.benennen(von, key, Some(kasten.center()));
}

/// Leuchten und Luftöffnungen eines Raums mit einer Kette je Richtung.
fn auslaesse(b: &mut Blatt, r: &Raum, punkte: &[&Item]) {
    if punkte.is_empty() {
        return;
    }
    let u = laengsrichtung(&r.form);
    let v = Pt::new(-u.y, u.x);
    for (n, (laengs, quer)) in [(u, v), (v, u)].into_iter().enumerate() {
        let anfang = raender(&r.form).iter().map(|(p, _)| dot(*p, quer)).fold(f64::INFINITY, f64::min);
        let zeile = anfang + papier(b, KETTE);
        let ziele: Vec<_> = punkte.iter().map(|i| (dot(i.a, laengs), Some(dot(i.a, quer)), i.id)).collect();
        let name = format!("Deckenauslässe in {}", r.name());
        if kette(b, &r.form, laengs, quer, zeile, &ziele, &format!("auslass:{}:{n}", r.schluessel), &name) {
            for i in punkte {
                b.messen(i.a, laengs, wort(i), Some(i.id));
            }
        } else {
            // Einspringender Raum: jeder Punkt für sich.
            let kanten = raender(&r.form);
            for i in punkte {
                b.abstand(&kanten, i.a, laengs, &format!("auslass:{}:{n}", i.id), wort(i), Some(i.id));
            }
        }
    }
    for i in punkte {
        let p = b.at(i.a);
        let w = b.breite(Stift::Schnitt);
        zeichen(&mut b.bild, i.kind, p, w);
        b.bild.freihalten(Rect::from_center_size(p, Vec2::splat(4.4)));
        b.belegt.push(Rect::from_center_size(p, Vec2::splat(5.)));
        let art = i.kind;
        let (k, t) = if art == Kind::Light { ("leuchte", "Leuchte an der Decke") } else { ("luft", "Luftöffnung in der Decke") };
        b.erklaeren(Gruppe::Zeichen, k, t, |d, stil| zeichen(d, art, pos2(5., 2.5), Stift::Schnitt.mm(stil.massstab)));
    }
}
fn zeichen(d: &mut Drawing, art: Kind, p: Pos2, w: f32) {
    if art == Kind::Light {
        d.circle(p, 2., PAPIER, 0.);
        d.circle(p, 2., TINTE, w);
        let k = 1.42;
        d.line(p + vec2(-k, -k), p + vec2(k, k), w, TINTE);
        d.line(p + vec2(-k, k), p + vec2(k, -k), w, TINTE);
    } else {
        let r = Rect::from_center_size(p, Vec2::splat(4.));
        d.fill(r, PAPIER);
        d.border(r, TINTE, w);
        d.border(r.shrink(0.8), TINTE, w * 0.6);
        d.line(r.left_top(), r.right_bottom(), w * 0.6, TINTE);
    }
}

fn stempel(b: &mut Blatt, g: &Geschoss, r: &Raum) {
    let mut titel = Some(r.titel()).filter(|t| !t.is_empty());
    // Der größte Fußboden im Raum bestimmt die lichte Höhe.
    let boden = r.boden.stuecke.iter().max_by(|x, y| x.m2().total_cmp(&y.m2())).and_then(|s| g.fertig(s.ausbau));
    let okff = boden.unwrap_or(g.hoehen.ffb);
    let mut stuecke: Vec<&Stueck> = r.decke.stuecke.iter().collect();
    stuecke.sort_by(|x, y| y.m2().total_cmp(&x.m2()).then(x.ausbau.cmp(&y.ausbau)));
    let roh = (r.unter_decke > 0.99).then_some(g.hoehen.decke);
    for s in stuecke {
        let Some(a) = b.v.book.ausbau.get(s.ausbau).cloned() else { continue };
        let k = b.kennung.ausbau(a.id).cloned();
        let k = b.aufbau(k);
        let mut z: Vec<Zeile> = titel.take().map(gross).into_iter().collect();
        z.push(fett(k));
        z.push(klein(a.typ.name.clone()));
        z.push(klein(b.m2(s.m2())));
        if let Some(f) = a.feld {
            z.push(klein(format!("Raster {} × {} mm", komma(f[0] * 1000., 0), komma(f[1] * 1000., 0))));
        }
        let uk = g.fertig(a.id);
        if let Some(uk) = uk {
            z.push(klein(format!("lichte Höhe {}", b.mass(uk - okff))));
            if let Some(h) = abhaengung(&a, g.hoehen.decke - uk) {
                z.push(klein(format!("abgehängt {}", b.mass(h))));
            }
        }
        block(b, &s.flaeche, r.mitte, &z, uk, roh);
    }
    if r.decke.offen_m2() > 0.005 {
        let mut z: Vec<Zeile> = titel.take().map(gross).into_iter().collect();
        z.push(fett("Decke offen"));
        z.push(klein(b.m2(r.decke.offen_m2())));
        if let Some(roh) = roh {
            z.push(klein(format!("Rohbau licht {}", b.mass(roh - okff))));
        } else {
            z.push(klein("keine Rohdecke darüber"));
        }
        block(b, &r.decke.offen, r.mitte, &z, None, roh);
        b.offen(format!("Deckenbekleidung offen: {}, {}.", r.name(), b.m2(r.decke.offen_m2())));
    }
}
/// Abstand der Unterkante von der Rohdecke, nur bei einem Hohlraum.
fn abhaengung(a: &Ausbau, ab: f64) -> Option<f64> {
    a.typ.einstellbar().then_some(ab)
}

/// Fester Block im Raum, darunter Unterkante der fertigen und der rohen Decke.
fn block(b: &mut Blatt, f: &Flaeche, mitte: Pt, z: &[Zeile], fertig: Option<f64>, roh: Option<f64>) {
    let s = b.stil.sprachraum;
    let koten: Vec<(Stand, Angabe, f64)> = [(Stand::Fertig, Angabe::FertigdeckeUnten, fertig), (Stand::Roh, Angabe::RohdeckeUnten, roh)]
        .into_iter()
        .filter_map(|(st, a, h)| Some((st, a, h?)))
        .collect();
    let text: f32 = z.iter().map(|z| z.groesse * 1.4).sum();
    let unten = 3.6 * koten.len() as f32 + 0.8;
    let texte: Vec<String> = koten.iter().map(|(_, a, h)| format!("{} {}", a.kuerzel(s), b.v.kote(*h))).collect();
    let breit = z.iter().map(|z| width(&z.text, z.groesse, z.fett)).chain(texte.iter().map(|t| width(t, ANGABE, false) + 4.)).fold(20., f32::max);
    let ort = b.stelle(f, mitte, vec2(breit, text + unten));
    let oben = ort.y - (text + unten) * 0.5;
    b.fest(pos2(ort.x, oben + text * 0.5), z);
    let von = b.bild.marks.len();
    let stil: Stil = b.stil;
    for (i, ((stand, a, _), t)) in koten.iter().zip(&texte).enumerate() {
        let y = oben + text + 0.8 + 3.6 * (i as f32 + 0.5);
        let w = width(t, ANGABE, false) + 4.;
        let links = ort.x - w * 0.5;
        // Die Unterkante liegt an der Spitze, das Dreieck hängt darunter.
        hoehe::dreieck(&mut b.bild, &stil, pos2(links + 1.5, y - 1.3), *stand, false);
        schrift(&mut b.bild, pos2(links + 4. + (w - 4.) * 0.5, y), t.as_str(), ANGABE, false, 0.);
        let (stand, k) = (*stand, a.kuerzel(s));
        b.erklaeren(Gruppe::Zeichen, k, format!("{k} {}", a.erklaerung(s)), |d, stil| hoehe::dreieck(d, stil, pos2(5., 1.), stand, false));
    }
    b.bild.feststellen(von);
    b.belegt.push(Rect::from_center_size(ort, vec2(breit, text + unten)));
}

fn summen(b: &mut Blatt, g: &Geschoss, punkte: &[&Item]) {
    let mut je = std::collections::BTreeMap::<String, (String, f64)>::new();
    for (id, m2) in g.summe(Art::Decke) {
        let Some(a) = b.v.book.ausbau.get(id) else { continue };
        let k = b.kennung.ausbau(id).map_or("offen".to_owned(), |a| a.kuerzel.clone());
        je.entry(k).or_insert_with(|| (a.typ.name.clone(), 0.)).1 += m2;
    }
    let mut zeilen: Vec<Vec<String>> = je.into_iter().map(|(k, (t, m2))| vec![k, t, b.v.zahl(m2, 2)]).collect();
    let rest = [
        ("Decke offen", g.raeume.iter().map(|r| r.decke.offen_m2()).sum::<f64>()),
        ("Öffnung in der Rohdecke", g.raeume.iter().map(|r| inhalt(&r.decke.loch)).sum()),
        ("unter Wandbekleidung", g.raeume.iter().map(|r| r.bekleidung).sum()),
    ];
    for (t, m2) in rest.into_iter().filter(|(_, m)| *m > 0.005) {
        zeilen.push(vec!["–".into(), t.into(), b.v.zahl(m2, 2)]);
    }
    zeilen.push(vec![String::new(), "Alle Räume".into(), b.v.zahl(g.raeume.iter().map(|r| r.m2).sum(), 2)]);
    let t = tabelle("Deckenflächen", &[links("Aufbau", 16.), links("Bekleidung", 48.), rechts("m²", 18.)], &zeilen, &b.stil);
    b.tabellen.push(t);
    let mut zeilen = Vec::new();
    for r in &g.raeume {
        let zahl = |k: Kind| punkte.iter().filter(|i| i.kind == k && enthaelt(&r.form, i.a)).count();
        let (l, a) = (zahl(Kind::Light), zahl(Kind::Air));
        if l + a > 0 {
            zeilen.push(vec![r.name(), l.to_string(), a.to_string()]);
        }
    }
    if !zeilen.is_empty() {
        let t = tabelle("Leuchten und Luftöffnungen", &[links("Raum", 44.), rechts("Leuchten", 19.), rechts("Luft", 19.)], &zeilen, &b.stil);
        b.tabellen.push(t);
    }
}

fn luecken(b: &mut Blatt, g: &Geschoss) {
    let liste = |f: &dyn Fn(&Raum) -> bool| {
        let n: Vec<String> = g.raeume.iter().filter(|r| f(r)).map(Raum::name).collect();
        (!n.is_empty()).then(|| n.join(", "))
    };
    let mut neu = Vec::new();
    if let Some(n) = liste(&|r| r.unter_decke <= 0.99 && r.decke.stuecke.is_empty()) {
        neu.push(format!("Keine Rohdecke im Modell über: {n}. Raumhöhe im Schnitt festlegen."));
    }
    if let Some(n) = liste(&|r| r.unter_decke <= 0.99 && !r.decke.stuecke.is_empty()) {
        neu.push(format!("Die Deckenbekleidung liegt nicht ganz unter einer Rohdecke: {n}."));
    }
    if let Some(n) = liste(&|r| r.boden.stuecke.is_empty()) {
        neu.push(format!("Lichte Höhe ab Vorgabe des Geschosses, Fußboden offen: {n}."));
    }
    for t in neu {
        b.offen(t);
    }
}
